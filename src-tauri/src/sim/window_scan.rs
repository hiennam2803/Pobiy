//! Quét danh sách cửa sổ đang mở để tìm các "kệ" (mép trên cửa sổ) cho pet đứng.
//! Chỉ có tác dụng trên Windows; nền tảng khác trả danh sách rỗng (pet vẫn chạy bình thường).

use crate::sim::perch::Platform;

#[cfg(windows)]
mod imp {
    use crate::sim::perch::{platforms_from_rects, Platform, Rect};
    use std::ffi::c_void;
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM, RECT},
            Graphics::Dwm::{
                DwmGetWindowAttribute, DWMWA_CAPTION_BUTTON_BOUNDS, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindowLongW, GetWindowTextLengthW,
                GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
            },
        },
    };

    /// Lớp cửa sổ của shell/nền: không phải cửa sổ người dùng.
    const SKIP_CLASSES: [&str; 5] = [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow",
    ];

    unsafe fn window_rect(hwnd: HWND) -> Option<Rect> {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        // cửa sổ công cụ / overlay không nhận focus / click xuyên qua (của app khác) không phải kệ
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 {
            return None;
        }
        // bỏ cửa sổ của chính POBIY (pet, overlay tơ, cài đặt)
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(std::ptr::addr_of_mut!(pid)));
        if pid == std::process::id() {
            return None;
        }
        if GetWindowTextLengthW(hwnd) == 0 {
            return None; // cửa sổ nền không tiêu đề
        }
        // cửa sổ "bị che" của Windows (desktop ảo khác, app Store treo)
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            std::ptr::addr_of_mut!(cloaked) as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if SKIP_CLASSES.contains(&class.as_str()) {
            return None;
        }
        // khung nhìn thấy thật (không tính viền bóng vô hình của Windows 10/11)
        let mut r = RECT::default();
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            std::ptr::addr_of_mut!(r) as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?;
        if r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        Some(Rect {
            hwnd: hwnd.0 as isize,
            left: f64::from(r.left),
            top: f64::from(r.top),
            right: f64::from(r.right),
            bottom: f64::from(r.bottom),
        })
    }

    /// Chỉ hỏi riêng một cửa sổ (rẻ hơn nhiều so với `scan`): còn nhìn thấy không, mép trên ở đâu.
    pub(super) fn window_top(hwnd: isize, scale: f64) -> Option<Platform> {
        let r = unsafe { window_rect(HWND(hwnd as *mut c_void)) }?;
        Some(Platform {
            hwnd,
            left: r.left / scale,
            right: r.right / scale,
            top: r.top / scale,
        })
    }

    /// Nút thu nhỏ (–) của ứng dụng đang phóng to ở tiền cảnh: hwnd + tâm nút (logical px).
    pub(super) fn minimize_target(scale: f64) -> Option<super::MinTarget> {
        unsafe { foreground_target(scale) }
    }

    unsafe fn foreground_target(scale: f64) -> Option<super::MinTarget> {
        use windows::Win32::UI::Shell::SHQueryUserNotificationState;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowRect, IsZoomed, GWL_STYLE, WS_CAPTION, WS_MINIMIZEBOX,
        };
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        // chỉ ứng dụng đang PHÓNG TO (có thanh tiêu đề) — không phải toàn màn hình kiểu F11/game/trình chiếu
        if !IsZoomed(hwnd).as_bool() {
            return None;
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 || style & WS_MINIMIZEBOX.0 == 0 {
            return None; // toàn màn hình thường gỡ thanh tiêu đề; hoặc ứng dụng không cho thu nhỏ
        }
        if let Ok(state) = SHQueryUserNotificationState() {
            if matches!(state.0, 1 | 2 | 3 | 4 | 7) {
                return None; // đang toàn màn hình / trình chiếu / khóa máy
            }
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(std::ptr::addr_of_mut!(pid)));
        if pid == std::process::id() {
            return None; // không tự thu nhỏ cửa sổ của chính POBIY
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
        if SKIP_CLASSES.contains(&String::from_utf16_lossy(&class[..n]).as_str()) {
            return None; // màn hình nền / thanh tác vụ
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            std::ptr::addr_of_mut!(cloaked) as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return None;
        }

        // Ba nút liền nhau (thu nhỏ, phóng to, đóng): Windows cho biết khung của cả cụm, tính từ góc trên-trái
        // cửa sổ. Nút thu nhỏ là nút ngoài cùng bên trái = 1/6 chiều rộng cụm (tâm của nút đầu trong ba nút).
        let mut win = RECT::default();
        GetWindowRect(hwnd, &mut win).ok()?;
        let mut cb = RECT::default();
        let have_bounds = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            std::ptr::addr_of_mut!(cb) as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
            && cb.right > cb.left
            && cb.bottom > cb.top;
        let (cx, cy) = if have_bounds {
            (
                f64::from(win.left) + f64::from(cb.left) + f64::from(cb.right - cb.left) / 6.0,
                f64::from(win.top) + f64::from(cb.top + cb.bottom) / 2.0,
            )
        } else {
            // ứng dụng tự vẽ thanh tiêu đề: ước lượng theo cỡ nút chuẩn của Windows (46×32 ở 100%)
            let mut ext = RECT::default();
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                std::ptr::addr_of_mut!(ext) as *mut c_void,
                std::mem::size_of::<RECT>() as u32,
            )
            .ok()?;
            (f64::from(ext.right) - 115.0 * scale, f64::from(ext.top) + 16.0 * scale)
        };
        if scale <= 0.0 {
            return None;
        }
        Some(super::MinTarget { hwnd: hwnd.0 as isize, x: cx / scale, y: cy / scale })
    }

    /// "Bấm" nút thu nhỏ: yêu cầu cửa sổ thu nhỏ xuống (không đợi, không treo nếu ứng dụng đang bận).
    pub(super) fn minimize(hwnd: isize) {
        use windows::Win32::UI::WindowsAndMessaging::{ShowWindowAsync, SW_MINIMIZE};
        unsafe {
            let _ = ShowWindowAsync(HWND(hwnd as *mut c_void), SW_MINIMIZE);
        }
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam.0 as *mut Vec<Rect>);
        if let Some(r) = window_rect(hwnd) {
            out.push(r);
        }
        true.into() // tiếp tục liệt kê
    }

    pub(super) fn scan(scale: f64, min_width: f64) -> Vec<Platform> {
        let mut rects: Vec<Rect> = Vec::new();
        // EnumWindows liệt kê từ cửa sổ trên cùng xuống dưới cùng (z-order)
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(std::ptr::addr_of_mut!(rects) as isize));
        }
        for r in &mut rects {
            // px vật lý → logical (cùng hệ với Body)
            r.left /= scale;
            r.top /= scale;
            r.right /= scale;
            r.bottom /= scale;
        }
        platforms_from_rects(&rects, min_width)
    }
}

/// Các đoạn mép trên cửa sổ đứng được (logical px), cửa sổ cao nhất z-order trước.
/// `min_width`: đoạn hẹp hơn mức này bị bỏ.
#[cfg(windows)]
pub(crate) fn scan(scale: f64, min_width: f64) -> Vec<Platform> {
    imp::scan(scale, min_width)
}

/// Mép trên (toàn bộ chiều ngang, chưa trừ phần bị che) của MỘT cửa sổ; `None` nếu cửa sổ
/// đã đóng/thu nhỏ/bị ẩn. Rẻ hơn `scan` nhiều nên dùng cho kiểm tra thường xuyên.
#[cfg(windows)]
pub(crate) fn window_top(hwnd: isize, scale: f64) -> Option<Platform> {
    imp::window_top(hwnd, scale)
}

#[cfg(not(windows))]
pub(crate) fn window_top(_hwnd: isize, _scale: f64) -> Option<Platform> {
    None
}

#[cfg(not(windows))]
pub(crate) fn scan(_scale: f64, _min_width: f64) -> Vec<Platform> {
    Vec::new()
}

/// Nút thu nhỏ (–) của ứng dụng đang phóng to ở tiền cảnh, toạ độ logical px (cùng hệ với `Body`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MinTarget {
    pub(crate) hwnd: isize,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// Ứng dụng tiền cảnh đang phóng to (có thanh tiêu đề, không phải toàn màn hình F11/game) và vị trí nút
/// thu nhỏ của nó; `None` nếu không có ứng dụng nào như vậy.
#[cfg(windows)]
pub(crate) fn minimize_target(scale: f64) -> Option<MinTarget> {
    imp::minimize_target(scale)
}

#[cfg(not(windows))]
pub(crate) fn minimize_target(_scale: f64) -> Option<MinTarget> {
    None
}

/// Thu nhỏ cửa sổ `hwnd` xuống thanh tác vụ (như bấm nút –).
#[cfg(windows)]
pub(crate) fn minimize(hwnd: isize) {
    imp::minimize(hwnd);
}

#[cfg(not(windows))]
pub(crate) fn minimize(_hwnd: isize) {}