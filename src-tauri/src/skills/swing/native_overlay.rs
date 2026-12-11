//! Overlay Windows vẽ sợi tơ.
//!
//! Cách làm cũ (cửa sổ phủ cả màn hình + xoá đen + vẽ GDI thẳng lên cửa sổ, luồng thức dậy mỗi 8ms)
//! gây chớp tơ và tốn CPU. Cách mới:
//! - cửa sổ layered chỉ to bằng khung bao của sợi tơ (vài chục nghìn pixel thay vì cả màn hình);
//! - sợi tơ được vẽ vào bitmap 32-bit (alpha, khử răng cưa) rồi đưa lên màn hình MỘT LẦN bằng
//!   `UpdateLayeredWindow` → không bao giờ có khung nửa vẽ nên không chớp;
//! - cửa sổ chỉ hiện sau khi khung đầu tiên đã vẽ xong (không chớp lúc sinh tơ);
//! - luồng ngủ hẳn khi không có việc, và gộp các lệnh vẽ dồn ứ (chỉ vẽ khung mới nhất).

use crate::common::perf;
use crate::skills::swing::style::{for_each_segment, WebPaint, MAX_PAD};
use crate::skills::swing::wall::SwingLine;
use std::{
    ffi::c_void,
    sync::{
        mpsc::{self, Sender},
        OnceLock,
    },
    thread,
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::Gdi::{
            CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
            SelectObject, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
            HDC, HGDIOBJ,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
            RegisterClassW, ShowWindow, TranslateMessage, UpdateLayeredWindow, MSG, PM_REMOVE,
            SW_HIDE, SW_SHOWNA, ULW_ALPHA, WM_QUIT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
};

enum Command {
    /// Gốc và kích thước (px vật lý) của work area; tơ được vẽ theo toạ độ tương đối với gốc này.
    Area { x: i32, y: i32, w: i32, h: i32 },
    Draw(SwingLine, WebPaint),
    /// Vệt bay: các chấm [x, y, bán kính, độ đậm] và màu 0xRRGGBB.
    Trail(Vec<[f32; 4]>, u32),
    Hide,
    Exit,
}

static COMMANDS: OnceLock<Sender<Command>> = OnceLock::new();

fn commands() -> &'static Sender<Command> {
    COMMANDS.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || run_overlay(rx));
        tx
    })
}

/// Báo gốc work area (không hiện cửa sổ; cửa sổ chỉ hiện khi có khung tơ đầu tiên).
pub fn show(x: f64, y: f64, width: f64, height: f64) {
    let _ = commands().send(Command::Area {
        x: x.round() as i32,
        y: y.round() as i32,
        w: width.round() as i32,
        h: height.round() as i32,
    });
}

pub(crate) fn draw(mut line: SwingLine, scale: f64, mut paint: WebPaint) {
    line.anchor_x *= scale;
    line.anchor_y *= scale;
    line.pet_x *= scale;
    line.pet_y *= scale;
    paint.thickness *= scale as f32; // độ dày tính theo px logic → đổi sang px vật lý
    let _ = commands().send(Command::Draw(line, paint));
}

pub(crate) fn trail(dots: Vec<[f32; 4]>, color: u32) {
    let _ = commands().send(Command::Trail(dots, color));
}

pub fn hide() {
    if let Some(tx) = COMMANDS.get() {
        let _ = tx.send(Command::Hide);
    }
}

pub fn shutdown() {
    if let Some(tx) = COMMANDS.get() {
        let _ = tx.send(Command::Exit);
    }
}

/// Bitmap 32-bit (BGRA, premultiplied) dùng lại giữa các khung; chỉ cấp lại khi cần to hơn.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    cap_w: i32,
    cap_h: i32,
}

impl Canvas {
    unsafe fn new(w: i32, h: i32) -> Option<Canvas> {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0, // BI_RGB
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let bitmap = match bitmap {
            Ok(b) if !bits.is_null() => b,
            _ => {
                let _ = DeleteDC(dc);
                return None;
            }
        };
        let old = SelectObject(dc, HGDIOBJ(bitmap.0));
        Some(Canvas { dc, bitmap, old, bits: bits as *mut u32, cap_w: w, cap_h: h })
    }

    unsafe fn free(self) {
        SelectObject(self.dc, self.old);
        let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
        let _ = DeleteDC(self.dc);
    }
}

struct Overlay {
    hwnd: HWND,
    area: (i32, i32),
    /// Kích thước work area: giới hạn trên của bitmap (bitmap thực tế chỉ cấp vừa đủ).
    work: (i32, i32),
    canvas: Option<Canvas>,
    visible: bool,
    /// Chỉ số các pixel đã tô ở khung trước: khung sau chỉ xoá đúng những pixel này
    /// (thay vì xoá cả khung bao hàng trăm nghìn pixel).
    touched: Vec<u32>,
    /// Đầu mút (làm tròn px) của sợi tơ vừa vẽ: khung mới giống hệt thì khỏi vẽ lại.
    last_key: Option<(i32, i32, i32, i32)>,
}

impl Overlay {
    fn hide(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if let Some(c) = self.canvas.take() {
                c.free(); // trả bộ nhớ khi không vẽ tơ
            }
        }
        self.visible = false;
        self.last_key = None;
        self.touched.clear();
        self.touched.shrink_to_fit();
    }

    fn draw(&mut self, line: SwingLine, paint: WebPaint) {
        let _t = perf::time(&perf::DRAW_US);
        let (ax, ay) = (line.anchor_x as f32, line.anchor_y as f32);
        let (bx, by) = (line.pet_x as f32, line.pet_y as f32);
        let key = (ax.round() as i32, ay.round() as i32, bx.round() as i32, by.round() as i32);
        if self.visible && self.last_key == Some(key) {
            perf::add(&perf::DRAW_SKIP, 1);
            return; // sợi tơ không đổi ở mức px → không cần cập nhật cửa sổ
        }
        self.last_key = Some(key);

        let pad = paint.pad();
        let min_x = ax.min(bx).floor() as i32 - pad;
        let min_y = ay.min(by).floor() as i32 - pad;
        let w = ax.max(bx).ceil() as i32 + pad - min_x + 1;
        let h = ay.max(by).ceil() as i32 + pad - min_y + 1;
        self.render(min_x, min_y, w, h, |pixels, stride, touched| {
            for_each_segment(
                (ax - min_x as f32, ay - min_y as f32),
                (bx - min_x as f32, by - min_y as f32),
                paint.shape,
                paint.thickness,
                |x0, y0, x1, y1| draw_segment(pixels, stride, w, h, (x0, y0), (x1, y1), paint.thickness / 2.0, &paint, touched),
            );
        });
    }

    fn draw_trail(&mut self, dots: &[[f32; 4]], color: u32) {
        if dots.is_empty() {
            return;
        }
        let pad = dots.iter().fold(0.0_f32, |m, d| m.max(d[2])).ceil() as i32 + 2;
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for d in dots {
            lo = (lo.0.min(d[0]), lo.1.min(d[1]));
            hi = (hi.0.max(d[0]), hi.1.max(d[1]));
        }
        let (min_x, min_y) = (lo.0.floor() as i32 - pad, lo.1.floor() as i32 - pad);
        let (w, h) = (hi.0.ceil() as i32 + pad - min_x + 1, hi.1.ceil() as i32 + pad - min_y + 1);
        let [_, r, g, b] = color.to_be_bytes();
        self.last_key = None;
        self.render(min_x, min_y, w, h, |pixels, stride, touched| {
            for d in dots.iter().filter(|d| d[3] > 0.02) {
                let p = (d[0] - min_x as f32, d[1] - min_y as f32);
                draw_dot(pixels, stride, (w, h), p, d[2], [r, g, b], d[3], touched);
            }
        });
    }

    fn render(&mut self, min_x: i32, min_y: i32, w: i32, h: i32, paint_into: impl FnOnce(&mut [u32], usize, &mut Vec<u32>)) {
        if w <= 0 || h <= 0 {
            return;
        }
        perf::add(&perf::DRAW_N, 1);
        perf::add(&perf::DRAW_PX, (w as u64) * (h as u64));

        unsafe {
            // Bitmap có dư 50% nên hiếm khi phải cấp lại khi sợi tơ dài ra.
            let fits = self.canvas.as_ref().map_or(false, |c| w <= c.cap_w && h <= c.cap_h);
            if !fits {
                if let Some(old) = self.canvas.take() {
                    old.free();
                }
                self.touched.clear(); // bitmap mới toàn số 0
                perf::add(&perf::DRAW_ALLOC, 1);
                // Cấp vừa đủ (nới 50%, làm tròn 128) thay vì cả work area (~8 MB): dây thường chỉ
                // vài trăm px. Dây dài ra thì cấp lại lớn hơn; tối đa bằng work area.
                let grow = |need: i32, limit: i32| (((need * 3 / 2) + 127) / 128 * 128).min(limit).max(need);
                self.canvas = Canvas::new(
                    grow(w, self.work.0 + 2 * MAX_PAD + 8),
                    grow(h, self.work.1 + 2 * MAX_PAD + 8),
                );
            }
            let Some(canvas) = self.canvas.as_ref() else { return };

            let stride = canvas.cap_w as usize;
            let pixels = std::slice::from_raw_parts_mut(canvas.bits, stride * canvas.cap_h as usize);
            // Xoá đúng các pixel của khung trước (vài nghìn) thay vì cả khung bao.
            for idx in self.touched.drain(..) {
                pixels[idx as usize] = 0;
            }
            paint_into(pixels, stride, &mut self.touched);

            let dst = POINT { x: self.area.0 + min_x, y: self.area.1 + min_y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: 0,             // AC_SRC_OVER
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,         // AC_SRC_ALPHA (bitmap premultiplied)
            };
            {
                let _u = perf::time(&perf::ULW_US);
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    None,
                    Some(&dst as *const POINT),
                    Some(&size as *const SIZE),
                    Some(canvas.dc),
                    Some(&src as *const POINT),
                    COLORREF(0),
                    Some(&blend as *const BLENDFUNCTION),
                    ULW_ALPHA,
                );
            }
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNA); // hiện sau khi khung đầu đã vẽ xong
                self.visible = true;
            }
        }
    }
}

/// Vẽ một đoạn thẳng (hoặc một chấm nếu hai đầu trùng) dày `2 * half` px, khử răng cưa, vào bộ đệm
/// premultiplied BGRA bằng màu và độ đậm của `paint`.
/// Pixel nào mới được tô (trước đó trong suốt) thì ghi chỉ số vào `touched` để khung sau xoá lại.
/// Chấm tròn mép mềm, mỗi pixel chỉ tính một lần.
fn draw_dot(px: &mut [u32], stride: usize, (w, h): (i32, i32), (cx, cy): (f32, f32), radius: f32, rgb: [u8; 3], opacity: f32, touched: &mut Vec<u32>) {
    let reach = radius + 0.5;
    for y in ((cy - reach) as i32).max(0)..((cy + reach) as i32 + 1).min(h) {
        let dy = y as f32 + 0.5 - cy;
        let half = (reach * reach - dy * dy).max(0.0).sqrt();
        for x in ((cx - half) as i32).max(0)..((cx + half) as i32 + 1).min(w) {
            let dx = x as f32 + 0.5 - cx;
            let cover = (reach - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let a = (cover * opacity * 255.0) as u32;
            let i = y as usize * stride + x as usize;
            if a > px[i] >> 24 {
                if px[i] == 0 {
                    touched.push(i as u32);
                }
                let [r, g, b] = rgb.map(|c| u32::from(c) * a / 255);
                px[i] = a << 24 | r << 16 | g << 8 | b;
            }
        }
    }
}

fn draw_segment(
    px: &mut [u32],
    stride: usize,
    w: i32,
    h: i32,
    (x0, y0): (f32, f32),
    (x1, y1): (f32, f32),
    half: f32,
    paint: &WebPaint,
    touched: &mut Vec<u32>,
) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = dx.hypot(dy);
    let steps = ((len / 0.75).ceil() as i32).max(1);
    let reach = half + 0.5; // xa hơn mức này thì không phủ
    let reach2 = reach * reach;
    let r = half.ceil() as i32 + 1;
    let [cr, cg, cb] = paint.rgb.map(u32::from);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (cx, cy) = (x0 + dx * t, y0 + dy * t);
        let (fx, fy) = (cx.floor() as i32, cy.floor() as i32);
        for yy in (fy - r)..=(fy + r) {
            for xx in (fx - r)..=(fx + r) {
                if xx < 0 || yy < 0 || xx >= w || yy >= h {
                    continue;
                }
                let (ddx, ddy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy);
                let d2 = ddx * ddx + ddy * ddy;
                if d2 >= reach2 {
                    continue; // khỏi tính căn bậc hai cho pixel ở xa
                }
                let cover = (reach - d2.sqrt()).min(1.0);
                let a = (cover * paint.opacity * 255.0) as u32;
                if a == 0 {
                    continue;
                }
                let idx = yy as usize * stride + xx as usize;
                let old = px[idx] >> 24;
                if a > old {
                    if old == 0 {
                        touched.push(idx as u32);
                    }
                    // BGRA premultiplied: màu nhân sẵn alpha
                    px[idx] = (a << 24) | ((a * cr / 255) << 16) | ((a * cg / 255) << 8) | (a * cb / 255);
                }
            }
        }
    }
}

fn pump_messages() -> bool {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                return false;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    true
}

fn run_overlay(rx: mpsc::Receiver<Command>) {
    let Some(hwnd) = create_overlay_window() else {
        eprintln!("[POBIY] không tạo được native swing overlay");
        return;
    };
    let mut ov = Overlay {
        hwnd,
        area: (0, 0),
        work: (1920, 1080),
        canvas: None,
        visible: false,
        touched: Vec::new(),
        last_key: None,
    };
    let mut next: Option<Command> = None;

    let mut trailing = false;
    loop {
        let cmd = match next.take() {
            Some(c) => c,
            None => {
                // Không có việc → ngủ lâu (chỉ thức để bơm message hệ thống thỉnh thoảng).
                let wait = if ov.visible { Duration::from_millis(250) } else { Duration::from_secs(2) };
                match rx.recv_timeout(wait) {
                    Ok(c) => c,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if trailing {
                            ov.hide(); // hết khung vệt mới: chuyến bay đã dừng
                            trailing = false;
                        }
                        if !pump_messages() {
                            break;
                        }
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        };
        match cmd {
            Command::Trail(dots, color) => {
                ov.draw_trail(&dots, color);
                trailing = true;
            }
            Command::Area { x, y, w, h } => {
                ov.area = (x, y);
                ov.work = (w.max(1), h.max(1));
                ov.last_key = None; // gốc toạ độ đổi → bắt buộc vẽ lại
            }
            Command::Draw(mut line, mut paint) => {
                trailing = false;
                // Gộp lệnh vẽ dồn ứ: chỉ vẽ khung mới nhất.
                loop {
                    match rx.try_recv() {
                        Ok(Command::Draw(l, p)) => {
                            line = l;
                            paint = p;
                        }
                        Ok(other) => {
                            next = Some(other);
                            break;
                        }
                        Err(_) => break,
                    }
                }
                ov.draw(line, paint);
            }
            Command::Hide => ov.hide(),
            Command::Exit => break,
        }
        if !pump_messages() {
            break;
        }
    }

    ov.hide();
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

fn create_overlay_window() -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let instance = HINSTANCE(module.0);
        let class_name = w!("PobiyNativeSwingOverlay");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return None;
        }
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!(""),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
}
