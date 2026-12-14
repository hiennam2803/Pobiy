//! Sự kiện gửi sang frontend + gói kết quả của một tick mô phỏng.

use crate::models::IdleAction;
use crate::skills::fly::FlyPose;
use crate::skills::swing::wall::SwingLine;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Một khung hiệu ứng chớp sáng của Dịch chuyển, đã đổi sang px vật lý trong khung lớp phủ.
pub(crate) struct FlashFrame {
    /// (x, y, rộng, cao) của vùng làm việc, px vật lý.
    pub(crate) area: (f64, f64, f64, f64),
    /// (x, y, bán kính, độ đậm) từng chấm.
    pub(crate) dots: Vec<[f32; 4]>,
    pub(crate) color: u32,
}

/// Những gì xảy ra trong một tick mô phỏng; vòng lặp dùng để phát sự kiện/vẽ sau khi nhả khoá.
#[derive(Default)]
pub(crate) struct TickEvents {
    pub(crate) settled_surface: Option<Option<&'static str>>,
    pub(crate) recall_anim: Option<&'static str>,
    pub(crate) swing_line: Option<SwingLine>,
    /// Hướng đu (±1, theo màn hình) khi đầu tơ phía nhân vật là chính nhân vật (đu/thả dây); `None` với tơ kéo con trỏ.
    pub(crate) swing_dir_now: Option<f64>,
    /// Dây thả thẳng từ trần: điểm neo phải dời cả hai đầu để dây vẫn thẳng đứng.
    pub(crate) swing_hanging: bool,
    /// Hướng đu vừa đổi (chỉ có khi vừa đổi) để báo frontend lật ảnh.
    pub(crate) swing_dir_changed: Option<f64>,
    /// Đang bay: góc xoay mới của sprite (chỉ có khi vừa đổi đủ nhiều).
    pub(crate) fly_pose: Option<FlyPose>,
    /// Pet vừa va vào rìa khi đang bay vòng tròn.
    pub(crate) flight_bumped: bool,
    pub(crate) swing_finished: bool,
    pub(crate) swing_attached: bool,
    pub(crate) ceiling_web_finished: bool,
    pub(crate) ceiling_web_broken: bool,
    pub(crate) ceiling_web_break_anim: Option<&'static str>,
    pub(crate) walked_surface: Option<&'static str>,
    /// Hướng nhìn mới của sprite khi đang đi (+1 phải / -1 trái theo hệ trục sprite); chỉ có khi vừa đổi.
    pub(crate) facing: Option<f64>,
    /// Đang bị cầm: `Some(true)` vừa bắt đầu chóng mặt (quay vòng), `Some(false)` vừa hết.
    pub(crate) dizzy_changed: Option<bool>,
    /// Tơ kéo con trỏ: vị trí (logical px) cần đặt con trỏ; xong thì `pull_finished`; bị giật đứt thì `flung`.
    pub(crate) cursor_set: Option<(f64, f64)>,
    pub(crate) pull_finished: bool,
    pub(crate) flung: bool,
    /// Dịch chuyển: vừa vào pha "out" (mờ đi) hoặc "in" (hiện lại) kéo dài `ms` mili-giây.
    pub(crate) tele_phase: Option<(&'static str, u64)>,
    /// Dịch chuyển: khung chớp sáng của tick này.
    pub(crate) flash: Option<FlashFrame>,
}

pub(crate) fn emit_surface(w: &WebviewWindow, s: Option<&str>) {
    let _ = w.emit("pet-surface", s);
}

/// "idle" | "roll" | "walk" | ...: frontend dùng để đổi animation.
pub(crate) fn emit_anim(w: &WebviewWindow, a: &str) {
    let _ = w.emit("pet-anim", a);
}

/// Hướng nhìn của sprite khi đi bộ: +1 = sang phải, -1 = sang trái (theo hệ trục của sprite, đã tính
/// cả mặt bám). Frontend chỉ lật ảnh theo đó với model có kiểu đi bộ “mặt bên”.
pub(crate) fn emit_facing(w: &WebviewWindow, facing: f64) {
    let _ = w.emit("pet-facing", facing);
}

/// Hướng đu dây: +1 = đang đu sang phải, -1 = sang trái (theo màn hình). Frontend lật ảnh theo đó với
/// kỹ năng có kiểu “mặt bên”.
pub(crate) fn emit_swing_dir(w: &WebviewWindow, dir: f64) {
    let _ = w.emit("pet-swing-dir", dir);
}

/// Đang bay: góc xoay sprite theo đường cong (độ) + hướng nhìn trên màn hình. Frontend xoay/lật ảnh theo đó.
pub(crate) fn emit_fly_pose(w: &WebviewWindow, pose: &FlyPose) {
    let _ = w.emit("pet-fly", pose);
}

/// Dịch chuyển: giao diện mờ/thu nhỏ nhân vật (`out`) rồi hiện lại (`in`) trong `ms` mili-giây.
/// `art_ms` = độ dài MỘT vòng ảnh Dịch chuyển (None = model không có ảnh): giao diện chỉ phát ảnh đúng chừng đó,
/// phần thời gian còn lại của pha (chờ chớp sáng tắt, v.v.) không phát lại ảnh.
pub(crate) fn emit_teleport(w: &WebviewWindow, phase: &str, ms: u64, art_ms: Option<u64>) {
    #[derive(serde::Serialize, Clone)]
    #[serde(rename_all = "camelCase")]
    struct Payload<'a> {
        phase: &'a str,
        ms: u64,
        art_ms: Option<u64>,
    }
    let _ = w.emit("pet-teleport", Payload { phase, ms, art_ms });
}

pub(crate) fn emit_flight_bump(w: &WebviewWindow, duration_ms: u64) {
    let _ = w.emit("pet-flight-bump", duration_ms);
}

/// Phát lời chào: frontend chạy ảnh bổ sung `action.extra` đúng một vòng (`action.duration_ms`).
pub(crate) fn emit_greet(w: &WebviewWindow, action: &IdleAction) {
    let _ = w.emit("pet-greet", action);
}

/// Pet giật mình vì chuột lao tới: frontend phát ảnh ngạc nhiên đúng một vòng GIF (`duration_ms`).
pub(crate) fn emit_startle(w: &WebviewWindow, duration_ms: u64) {
    let _ = w.emit("pet-startle", duration_ms);
}

pub(crate) fn emit_upright(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        emit_surface(&w, None);
        emit_anim(&w, "idle");
    }
}