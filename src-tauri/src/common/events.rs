//! Sự kiện gửi sang frontend + gói kết quả của một tick mô phỏng.

use crate::models::IdleAction;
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
    /// Đang bị cầm: `Some(true)` vừa bắt đầu chóng mặt (quay vòng), `Some(false)` vừa hết.
    pub(crate) dizzy_changed: Option<bool>,
    /// Tơ kéo con trỏ: vị trí (logical px) cần đặt con trỏ; xong thì `pull_finished`; bị giật đứt thì `flung`.
    pub(crate) cursor_set: Option<(f64, f64)>,
    pub(crate) pull_finished: bool,
    pub(crate) flung: bool,
}

pub(crate) fn emit_surface(w: &WebviewWindow, s: Option<&str>) {
    let _ = w.emit("pet-surface", s);
}

/// "idle" | "roll" | "walk" | ...: frontend dùng để đổi animation.
pub(crate) fn emit_anim(w: &WebviewWindow, a: &str) {
    let _ = w.emit("pet-anim", a);
}

/// Phát lời chào: frontend chạy ảnh bổ sung `action.extra` đúng một vòng (`action.duration_ms`).
pub(crate) fn emit_greet(w: &WebviewWindow, action: &IdleAction) {
    let _ = w.emit("pet-greet", action);
}

/// Pet giật mình vì chuột lao tới: frontend phát ảnh ngạc nhiên một lúc.
pub(crate) fn emit_startle(w: &WebviewWindow) {
    let _ = w.emit("pet-startle", ());
}

pub(crate) fn emit_upright(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        emit_surface(&w, None);
        emit_anim(&w, "idle");
    }
}
