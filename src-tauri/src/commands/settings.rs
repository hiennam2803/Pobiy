//! Lệnh cài đặt: đọc/ghi cấu hình, cửa sổ Cài đặt.

use crate::common::config::*;
use crate::common::events::{emit_anim, emit_upright};
use crate::sim::geometry::{apply_size, measure_size, put};
use crate::models::ModelState;
use crate::skills::swing::overlay::hide_swing_overlay;
use crate::sim::physics::{clamp, SurfaceMode};
use crate::common::settings::{save, ActivityLevel, Insets};
use crate::sim::PetState;
use crate::skills::SpecialSkill;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

pub(crate) fn open_settings_window(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(
        app,
        "settings",
        tauri::WebviewUrl::App("index.html#settings".into()),
    )
    .title("POBIY – Cài đặt")
    .inner_size(860.0, 660.0)
    .min_inner_size(720.0, 520.0)
    .decorations(false)
    .resizable(true)
    .center()
    // Cần để kéo-thả file ảnh (HTML5 drag & drop) trong trang "Mô hình nhân vật" trên Windows.
    .disable_drag_drop_handler()
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    mode: String,
    insets: Insets,
    screen_w: f64,
    screen_h: f64,
    pet_w: f64,
    pet_h: f64,
    pet_size: f64,
    skill: SpecialSkill,
    activity_level: ActivityLevel,
    web_swing_enabled: bool,
    web_swing_chance: u8,
    ceiling_web_enabled: bool,
    ceiling_web_chance: u8,
    ceiling_web_break_chance: u8,
    ceiling_edge_swing_enabled: bool,
    ceiling_edge_swing_chance: u8,
    pet_fps: u16,
    web_fps: u16,
    auto_pause: bool,
    autostart: bool,
    window_perch: bool,
    sleep_enabled: bool,
    sleep_idle_min: u16,
    night_sleep: bool,
    night_start: u8,
    night_end: u8,
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<PetState>) -> SettingsView {
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let s = state.0.lock().unwrap();
    SettingsView {
        mode: s.cfg.surface_mode.as_str().into(),
        insets: s.insets,
        screen_w: s.geo.map_or(1920.0, |g| g.width),
        screen_h: s.geo.map_or(1040.0, |g| g.height),
        pet_w: s.geo.map_or(s.size, |g| g.pw),
        pet_h: s.geo.map_or(s.size, |g| g.ph),
        pet_size: s.size,
        skill: s.skill,
        activity_level: s.activity_level,
        web_swing_enabled: s.web_swing_enabled,
        web_swing_chance: s.web_swing_chance,
        ceiling_web_enabled: s.ceiling_web_enabled,
        ceiling_web_chance: s.ceiling_web_chance,
        ceiling_web_break_chance: s.ceiling_web_break_chance,
        ceiling_edge_swing_enabled: s.ceiling_edge_swing_enabled,
        ceiling_edge_swing_chance: s.ceiling_edge_swing_chance,
        pet_fps: s.pet_fps,
        web_fps: s.web_fps,
        auto_pause: s.auto_pause,
        autostart,
        window_perch: s.window_perch,
        sleep_enabled: s.sleep_enabled,
        sleep_idle_min: s.sleep_idle_min,
        night_sleep: s.night_sleep,
        night_start: s.night_start,
        night_end: s.night_end,
    }
}

/// Bật/tắt việc đáp lên mép cửa sổ đang mở. Tắt thì pet đang đứng trên cửa sổ sẽ rơi xuống sàn.
#[tauri::command]
pub fn set_window_perch(app: AppHandle, state: State<PetState>, enabled: bool) {
    let mut s = state.0.lock().unwrap();
    s.window_perch = enabled; // tắt: lượt kiểm tra kệ kế tiếp (≤ 0,2 giây) tự cho pet rơi xuống
    save(&app, &s);
}

/// Cài đặt ngủ: buồn ngủ sau `idle_min` phút không ai chạm (0 = tắt); ngủ ban đêm từ giờ `night_start`
/// tới `night_end` (0–23, có thể qua nửa đêm).
#[tauri::command]
pub fn set_sleep_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    idle_min: u16,
    night_sleep: bool,
    night_start: u8,
    night_end: u8,
) {
    let mut s = state.0.lock().unwrap();
    s.sleep_enabled = enabled;
    s.sleep_idle_min = idle_min.min(SLEEP_IDLE_MIN_MAX);
    s.night_sleep = night_sleep;
    s.night_start = night_start.min(23);
    s.night_end = night_end.min(23);
    // áp dụng ngay, không chờ nửa giây
    s.sleep_checked_at = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    save(&app, &s);
}

/// Bật/tắt tự khởi động cùng Windows. Trả về trạng thái thật sau khi đổi.
#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|e| e.to_string())?;
    Ok(manager.is_enabled().unwrap_or(enabled))
}

/// Bật/tắt tự ẩn pet khi có ứng dụng toàn màn hình hoặc máy bị khóa.
#[tauri::command]
pub fn set_auto_pause(app: AppHandle, state: State<PetState>, enabled: bool) {
    let mut s = state.0.lock().unwrap();
    s.auto_pause = enabled; // tắt thì luồng giám sát tự hiện lại pet ở lượt kiểm tra kế tiếp
    save(&app, &s);
}

/// FPS của nhện (vòng mô phỏng) và của tơ nhện (vẽ sợi tơ). `commit = false` khi đang kéo slider.
#[tauri::command]
pub fn set_fps(app: AppHandle, state: State<PetState>, pet_fps: u16, web_fps: u16, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.set_fps(pet_fps, web_fps);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_mode(app: AppHandle, state: State<PetState>, mode: String) {
    {
        let mut s = state.0.lock().unwrap();
        s.cfg.surface_mode = SurfaceMode::parse(&mode);
        s.wake();
        save(&app, &s);
    }
    hide_swing_overlay(&app);
    emit_upright(&app);
}

/// Chọn kỹ năng đặc biệt (chỉ một). Rời khỏi đu tơ thì huỷ sợi tơ đang có.
#[tauri::command]
pub fn set_skill(app: AppHandle, state: State<PetState>, skill: SpecialSkill) {
    let cancelled = {
        let mut s = state.0.lock().unwrap();
        let leaving_swing = s.skill == SpecialSkill::Swing && skill != SpecialSkill::Swing;
        s.skill = skill;
        if leaving_swing {
            s.walk_dir = 0.0;
            s.swing = None;
            s.ceiling_web = None;
            if s.body.settled {
                s.active = false;
            }
            s.schedule_rest(Instant::now());
        }
        save(&app, &s);
        leaving_swing
    };
    if cancelled {
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
    }
}

#[tauri::command]
pub fn set_activity_level(app: AppHandle, state: State<PetState>, activity_level: ActivityLevel) {
    let mut s = state.0.lock().unwrap();
    s.activity_level = activity_level;
    if s.walk_dir == 0.0 && s.body.settled && s.wander {
        s.schedule_rest(Instant::now());
    }
    save(&app, &s);
}

#[tauri::command]
pub fn set_web_swing_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.web_swing_enabled = enabled;
    s.web_swing_chance = chance.min(100);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_ceiling_web_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    break_chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.ceiling_web_enabled = enabled;
    s.ceiling_web_chance = chance.min(100);
    s.ceiling_web_break_chance = break_chance.min(100);
    let cancel_drop = !enabled && s.ceiling_web.take().is_some();
    if commit {
        save(&app, &s);
    }
    if cancel_drop {
        s.body.surface = None;
        s.body.settled = false;
        s.active = true;
        drop(s);
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
    }
}

#[tauri::command]
pub fn set_ceiling_edge_swing_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.ceiling_edge_swing_enabled = enabled;
    s.ceiling_edge_swing_chance = chance.min(100);
    let cancel = !enabled
        && s.swing
            .as_ref()
            .is_some_and(|swing| swing.reel_speed > 0.0);
    if commit {
        save(&app, &s);
    }
    if cancel {
        s.swing = None;
        s.body.surface = None;
        s.body.settled = false;
        s.active = true;
        drop(s);
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
    }
}

/// `commit = false` khi đang kéo (chỉ xem trước), `true` khi thả chuột (lưu file).
#[tauri::command]
pub fn set_insets(app: AppHandle, state: State<PetState>, insets: Insets, commit: bool) {
    {
        let mut s = state.0.lock().unwrap();
        s.insets = Insets {
            left: insets.left.clamp(INSET_MIN, INSET_MAX),
            right: insets.right.clamp(INSET_MIN, INSET_MAX),
            top: insets.top.clamp(INSET_MIN, INSET_MAX),
            bottom: insets.bottom.clamp(INSET_MIN, INSET_MAX),
        };
        if let Some(b) = s.bounds() {
            s.body.x = clamp(s.body.x, b.min_x, b.max_x);
            s.body.y = clamp(s.body.y, b.min_y, b.floor_y);
        }
        s.wake();
        if commit {
            save(&app, &s);
        }
    }
    hide_swing_overlay(&app);
    emit_upright(&app);
}

/// Đổi cửa sổ pet sang cạnh `side` (logical px); `size` là giá trị slider "Kích thước pet".
/// Giữ nguyên tâm ngang và vị trí chân. Trả về kích thước THẬT (w, h) sau khi đổi.
/// Dùng chung cho `set_size` và khi model/scale đổi làm cửa sổ cần nới ra.
pub(crate) fn resize_window(
    app: &AppHandle,
    state: &PetState,
    size: f64,
    side: f64,
    commit: bool,
) -> (f64, f64) {
    let Some(win) = app.get_webview_window("main") else {
        return (side, side);
    };
    apply_size(&win, side);

    let out;
    {
        let mut s = state.0.lock().unwrap();
        s.size = size;
        if let Some(mut g) = s.geo {
            if let Some((pw, ph)) = measure_size(&win, g.scale) {
                // giữ nguyên tâm ngang và vị trí chân
                s.body.x += (g.pw - pw) / 2.0;
                s.body.y += g.ph - ph;
                g.pw = pw;
                g.ph = ph;
                s.geo = Some(g);
            }
            if let Some(b) = s.bounds() {
                s.body.x = clamp(s.body.x, b.min_x, b.max_x);
                s.body.y = clamp(s.body.y, b.min_y, b.floor_y);
            }
            s.wake();
            put(&win, g.scale, s.body.x, s.body.y);
        }
        if commit {
            save(app, &s);
        }
        out = s.geo.map_or((side, side), |g| (g.pw, g.ph));
    }
    hide_swing_overlay(app);
    emit_upright(app);
    out
}

/// Trả về kích thước THẬT (w, h) của cửa sổ sau khi đổi, để UI vẽ đúng khung.
/// Cạnh cửa sổ = cỡ gốc × scale lớn nhất của model hiện tại (xem `ModelStore::window_side`).
#[tauri::command]
pub fn set_size(
    app: AppHandle,
    state: State<PetState>,
    models: State<ModelState>,
    size: f64,
    commit: bool,
) -> (f64, f64) {
    let size = size.clamp(SIZE_MIN, SIZE_MAX).round();
    let side = models.0.lock().unwrap().window_side(size);
    resize_window(&app, &state, size, side, commit)
}
