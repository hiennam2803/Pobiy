//! Sự kiện gửi sang frontend + gói kết quả của một tick mô phỏng.

use crate::skills::swing::wall::SwingLine;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Những gì xảy ra trong một tick mô phỏng; vòng lặp dùng để phát sự kiện/vẽ sau khi nhả khoá.
#[derive(Default)]
pub(crate) struct TickEvents {
    pub(crate) settled_surface: Option<Option<&'static str>>,
    pub(crate) swing_line: Option<SwingLine>,
    pub(crate) swing_finished: bool,
    pub(crate) swing_attached: bool,
    pub(crate) ceiling_web_finished: bool,
    pub(crate) ceiling_web_broken: bool,
    pub(crate) ceiling_web_break_anim: Option<&'static str>,
    pub(crate) walked_surface: Option<&'static str>,
}

pub(crate) fn emit_surface(w: &WebviewWindow, s: Option<&str>) {
    let _ = w.emit("pet-surface", s);
}

/// "idle" | "roll" | "walk" | ...: frontend dùng để đổi animation.
pub(crate) fn emit_anim(w: &WebviewWindow, a: &str) {
    let _ = w.emit("pet-anim", a);
}

pub(crate) fn emit_upright(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        emit_surface(&w, None);
        emit_anim(&w, "idle");
    }
}
