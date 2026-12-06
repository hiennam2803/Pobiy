//! Tích hợp hệ thống: system tray, tự cập nhật, tự ẩn khi toàn màn hình, viền DWM (Windows).

pub(crate) mod focus_guard;
pub(crate) mod keep_on_top;
pub(crate) mod tray;
pub(crate) mod updater;
#[cfg(windows)]
pub(crate) mod window_frame;