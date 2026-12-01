//! Windows: tắt viền / bo góc DWM quanh cửa sổ không viền.

use tauri::WebviewWindow;
use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWINDOWATTRIBUTE,
    },
};

unsafe fn set_attr<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: &T, name: &str, when: &str) {
    match DwmSetWindowAttribute(
        hwnd,
        attr,
        value as *const T as *const _,
        std::mem::size_of::<T>() as u32,
    ) {
        Ok(()) => eprintln!("[POBIY] ({when}) DWM {name}: OK"),
        Err(e) => eprintln!("[POBIY] ({when}) DWM {name}: LỖI {e}"),
    }
}

pub(crate) fn remove_dwm_frame(window: &WebviewWindow, when: &str) {
    let h = match window.hwnd() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("[POBIY] không lấy được HWND: {e}");
            return;
        }
    };
    let hwnd = HWND(h.0 as _);
    unsafe {
        set_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND, "CORNER", when);
        let no_border: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        set_attr(hwnd, DWMWA_BORDER_COLOR, &no_border, "BORDER", when);
    }
}
