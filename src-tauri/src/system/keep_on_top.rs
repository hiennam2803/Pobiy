//! Giữ pet luôn nằm trên cùng các cửa sổ khác.
//!
//! `alwaysOnTop` trong `tauri.conf.json` chỉ được áp dụng MỘT LẦN lúc khởi động. Về sau Windows có thể
//! làm cửa sổ rơi khỏi nhóm "topmost" (ẩn rồi hiện lại, đổi kiểu cửa sổ, ứng dụng khác chiếm topmost,
//! explorer khởi động lại...), khi đó mở ứng dụng khác sẽ đè lên pet và pet biến mất khỏi màn hình.
//! Luồng này cứ vài trăm ms lại đặt lại "topmost" cho cửa sổ pet đang hiện.
//!
//! - Windows: gọi thẳng `SetWindowPos(HWND_TOPMOST, NOACTIVATE)` (không cướp focus, không đổi vị trí/kích thước).
//!   Không dùng `set_always_on_top(true)` của Tauri vì nó bỏ qua khi tưởng cờ đã bật sẵn.
//! - Nền tảng khác: gọi lại `set_always_on_top(true)`.
//! Pet đang ẩn (tray / tự ẩn khi toàn màn hình) thì không làm gì, tránh nổi lên đè game/video toàn màn hình.

use crate::sim::PetState;
use std::{thread, time::Duration};
use tauri::{AppHandle, Manager, WebviewWindow};

const POLL: Duration = Duration::from_millis(800);

#[cfg(windows)]
fn assert_topmost(w: &WebviewWindow) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE},
    };
    let Ok(h) = w.hwnd() else { return };
    let hwnd = HWND(h.0 as _);
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

#[cfg(not(windows))]
fn assert_topmost(w: &WebviewWindow) {
    let _ = w.set_always_on_top(true);
}

pub(crate) fn spawn(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(POLL);
        let Some(w) = app.get_webview_window("main") else { continue };
        let hidden = {
            let state = app.state::<PetState>();
            let s = state.0.lock().unwrap();
            s.paused || s.auto_paused
        };
        if hidden || !w.is_visible().unwrap_or(false) {
            continue;
        }
        assert_topmost(&w);
    });
}
