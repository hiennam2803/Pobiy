//! Overlay Windows vẽ sợi tơ.
//!
//! Cách làm cũ (cửa sổ phủ cả màn hình + xoá đen + vẽ GDI thẳng lên cửa sổ, luồng thức dậy mỗi 8ms)
//! gây chớp tơ và tốn CPU. Cách mới:
//! - cửa sổ layered chỉ to bằng khung bao của sợi tơ (vài chục nghìn pixel thay vì cả màn hình);
//! - sợi tơ được vẽ vào bitmap 32-bit (alpha, khử răng cưa) rồi đưa lên màn hình MỘT LẦN bằng
//!   `UpdateLayeredWindow` → không bao giờ có khung nửa vẽ nên không chớp;
//! - cửa sổ chỉ hiện sau khi khung đầu tiên đã vẽ xong (không chớp lúc sinh tơ);
//! - luồng ngủ hẳn khi không có việc, và gộp các lệnh vẽ dồn ứ (chỉ vẽ khung mới nhất).

use crate::web_swing::SwingLine;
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

/// Lề quanh khung bao để nét tơ không bị cắt.
const PAD: i32 = 3;

enum Command {
    /// Gốc (px vật lý) của work area; tơ được vẽ theo toạ độ tương đối với gốc này.
    Area { x: i32, y: i32 },
    Draw(SwingLine),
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
pub fn show(x: f64, y: f64, _width: f64, _height: f64) {
    let _ = commands().send(Command::Area {
        x: x.round() as i32,
        y: y.round() as i32,
    });
}

pub fn draw(mut line: SwingLine, scale: f64) {
    line.anchor_x *= scale;
    line.anchor_y *= scale;
    line.pet_x *= scale;
    line.pet_y *= scale;
    let _ = commands().send(Command::Draw(line));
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
    canvas: Option<Canvas>,
    visible: bool,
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
    }

    fn draw(&mut self, line: SwingLine) {
        let (ax, ay) = (line.anchor_x as f32, line.anchor_y as f32);
        let (bx, by) = (line.pet_x as f32, line.pet_y as f32);
        let min_x = ax.min(bx).floor() as i32 - PAD;
        let min_y = ay.min(by).floor() as i32 - PAD;
        let w = ax.max(bx).ceil() as i32 + PAD - min_x + 1;
        let h = ay.max(by).ceil() as i32 + PAD - min_y + 1;
        if w <= 0 || h <= 0 {
            return;
        }

        unsafe {
            // Cấp lại bitmap (dư một chút) khi khung bao lớn hơn sức chứa.
            let need_new = self.canvas.as_ref().map_or(true, |c| w > c.cap_w || h > c.cap_h);
            if need_new {
                let (cw, ch) = self
                    .canvas
                    .as_ref()
                    .map_or((w + 64, h + 64), |c| ((w + 64).max(c.cap_w), (h + 64).max(c.cap_h)));
                if let Some(old) = self.canvas.take() {
                    old.free();
                }
                self.canvas = Canvas::new(cw, ch);
            }
            let Some(canvas) = self.canvas.as_ref() else { return };

            let stride = canvas.cap_w as usize;
            let pixels = std::slice::from_raw_parts_mut(canvas.bits, stride * canvas.cap_h as usize);
            for row in 0..h as usize {
                pixels[row * stride..row * stride + w as usize].fill(0);
            }
            draw_line(
                pixels,
                stride,
                w,
                h,
                ax - min_x as f32,
                ay - min_y as f32,
                bx - min_x as f32,
                by - min_y as f32,
            );

            let dst = POINT { x: self.area.0 + min_x, y: self.area.1 + min_y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: 0,             // AC_SRC_OVER
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,         // AC_SRC_ALPHA (bitmap premultiplied)
            };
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
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNA); // hiện sau khi khung đầu đã vẽ xong
                self.visible = true;
            }
        }
    }
}

/// Vẽ đoạn thẳng dày ~2px, khử răng cưa, vào bộ đệm premultiplied BGRA.
fn draw_line(px: &mut [u32], stride: usize, w: i32, h: i32, x0: f32, y0: f32, x1: f32, y1: f32) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = dx.hypot(dy);
    let steps = ((len * 2.0).ceil() as i32).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let (cx, cy) = (x0 + dx * t, y0 + dy * t);
        let (fx, fy) = (cx.floor() as i32, cy.floor() as i32);
        for yy in (fy - 1)..=(fy + 2) {
            for xx in (fx - 1)..=(fx + 2) {
                if xx < 0 || yy < 0 || xx >= w || yy >= h {
                    continue;
                }
                let d = (xx as f32 + 0.5 - cx).hypot(yy as f32 + 0.5 - cy);
                let a = ((1.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
                let idx = yy as usize * stride + xx as usize;
                if a > (px[idx] >> 24) {
                    // màu tơ (255, 245, 245), nhân sẵn alpha
                    px[idx] = (a << 24) | (a << 16) | ((a * 245 / 255) << 8) | (a * 245 / 255);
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
    let mut ov = Overlay { hwnd, area: (0, 0), canvas: None, visible: false };
    let mut next: Option<Command> = None;

    loop {
        let cmd = match next.take() {
            Some(c) => c,
            None => {
                // Không có việc → ngủ lâu (chỉ thức để bơm message hệ thống thỉnh thoảng).
                let wait = if ov.visible { Duration::from_millis(250) } else { Duration::from_secs(2) };
                match rx.recv_timeout(wait) {
                    Ok(c) => c,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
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
            Command::Area { x, y } => ov.area = (x, y),
            Command::Draw(mut line) => {
                // Gộp lệnh vẽ dồn ứ: chỉ vẽ khung mới nhất.
                loop {
                    match rx.try_recv() {
                        Ok(Command::Draw(l)) => line = l,
                        Ok(other) => {
                            next = Some(other);
                            break;
                        }
                        Err(_) => break,
                    }
                }
                ov.draw(line);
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
