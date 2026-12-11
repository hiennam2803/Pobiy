//! Lệnh cài đặt: đọc/ghi cấu hình, cửa sổ Cài đặt.

use crate::common::config::*;
use crate::common::events::{emit_anim, emit_upright};
use crate::sim::geometry::{apply_size, measure_size, put};
use crate::models::ModelState;
use crate::skills::swing::overlay::hide_swing_overlay;
use crate::sim::physics::{clamp, SurfaceMode};
use crate::common::settings::{
    normalize_fly_chances, normalize_fly_circle_radii, save, ActivityLevel, Insets, PullTuning, Saved,
};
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
    fly_chance: u8,
    fly_speed_pct: u16,
    fly_orbit_loops: u8,
    fly_trail_style: u8,
    fly_trail_color: u32,
    throw_wall_stop: bool,
    fly_arc_chance: u8,
    fly_sine_chance: u8,
    fly_circle_chance: u8,
    fly_cursor_orbit_chance: u8,
    fly_circle_radius_min_px: u16,
    fly_circle_radius_max_px: u16,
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
    greet_enabled: bool,
    greet_away_min: u16,
    minimize_enabled: bool,
    minimize_chance: u8,
    minimize_cd_s: u16,
    chase_enabled: bool,
    chase_chance: u8,
    chase_min_s: u16,
    chase_max_s: u16,
    chase_still_s: u16,
    startle_enabled: bool,
    web_pull_enabled: bool,
    web_pull_chance: u8,
    cursor_zone_pct: u8,
    pull_tune: PullTuning,
    reaction_cd_min_s: u16,
    reaction_cd_max_s: u16,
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
        fly_chance: s.fly_chance,
        fly_speed_pct: s.fly_speed_pct,
        fly_orbit_loops: s.fly_orbit_loops,
        fly_trail_style: s.fly_trail_style,
        fly_trail_color: s.fly_trail_color,
        throw_wall_stop: s.throw_wall_stop,
        fly_arc_chance: s.fly_arc_chance,
        fly_sine_chance: s.fly_sine_chance,
        fly_circle_chance: s.fly_circle_chance,
        fly_cursor_orbit_chance: s.fly_cursor_orbit_chance,
        fly_circle_radius_min_px: s.fly_circle_radius_min_px,
        fly_circle_radius_max_px: s.fly_circle_radius_max_px,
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
        greet_enabled: s.greet_enabled,
        greet_away_min: s.greet_away_min,
        minimize_enabled: s.minimize_enabled,
        minimize_chance: s.minimize_chance,
        minimize_cd_s: s.minimize_cd_s,
        chase_enabled: s.chase_enabled,
        chase_chance: s.chase_chance,
        chase_min_s: s.chase_min_s,
        chase_max_s: s.chase_max_s,
        chase_still_s: s.chase_still_s,
        startle_enabled: s.startle_enabled,
        web_pull_enabled: s.web_pull_enabled,
        web_pull_chance: s.web_pull_chance,
        cursor_zone_pct: s.cursor_zone_pct,
        pull_tune: s.pull_tune,
        reaction_cd_min_s: s.reaction_cd_min_s,
        reaction_cd_max_s: s.reaction_cd_max_s,
    }
}

/// Chào khi mở app / khi quay lại sau `away_min` phút không chạm (0 = không chào khi quay lại).
#[tauri::command]
pub fn set_greet_settings(app: AppHandle, state: State<PetState>, enabled: bool, away_min: u16) {
    let mut s = state.0.lock().unwrap();
    s.greet_enabled = enabled;
    s.greet_away_min = away_min.min(GREET_AWAY_MIN_MAX);
    if !enabled {
        s.greet_at = None; // tắt thì bỏ lời chào đang chờ
    }
    save(&app, &s);
}

/// Chạy tới nút thu nhỏ (–) của ứng dụng đang phóng to rồi bấm: công tắc, xác suất % mỗi lần hết thời gian nghỉ,
/// và thời gian hồi cố định (giây) sau mỗi lần bấm (0 = không hồi).
/// Tắt thì bỏ ngay lần đang chạy dở (nếu có).
#[tauri::command]
pub fn set_minimize_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    cd_s: u16,
) {
    let mut s = state.0.lock().unwrap();
    s.minimize_enabled = enabled;
    s.minimize_chance = chance.min(100);
    s.minimize_cd_s = cd_s.min(MINIMIZE_CD_S_MAX);
    if !enabled {
        s.cancel_minimize();
    }
    save(&app, &s);
}

/// Thời gian nghỉ giữa các phản ứng (ngạc nhiên khi bấm, giật mình): sau mỗi phản ứng, phản ứng kế tiếp
/// phải chờ ngẫu nhiên trong [min_s, max_s] giây (0 = không nghỉ). min không vượt max.
#[tauri::command]
pub fn set_reaction_settings(app: AppHandle, state: State<PetState>, min_s: u16, max_s: u16) {
    let mut s = state.0.lock().unwrap();
    s.reaction_cd_max_s = max_s.min(REACTION_CD_S_MAX);
    s.reaction_cd_min_s = min_s.min(s.reaction_cd_max_s);
    save(&app, &s);
}

/// Con trỏ chuột: đuổi theo (công tắc, xác suất % mỗi lần hết thời gian nghỉ, thời gian đuổi tối đa),
/// giật mình khi chuột lao tới, và tơ kéo con trỏ (chỉ có tác dụng khi kỹ năng là Đu tơ).
#[tauri::command]
pub fn set_cursor_settings(
    app: AppHandle,
    state: State<PetState>,
    chase_enabled: bool,
    chase_chance: u8,
    chase_min_s: u16,
    chase_max_s: u16,
    chase_still_s: u16,
    startle_enabled: bool,
    web_pull_enabled: bool,
    web_pull_chance: u8,
    cursor_zone_pct: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.chase_enabled = chase_enabled;
    s.chase_chance = chase_chance.min(100);
    s.chase_max_s = chase_max_s.clamp(CHASE_MAX_S_MIN, CHASE_MAX_S_MAX);
    s.chase_min_s = chase_min_s.clamp(CHASE_MAX_S_MIN, s.chase_max_s); // min không vượt max
    s.chase_still_s = chase_still_s.clamp(CHASE_STILL_S_MIN, CHASE_STILL_S_MAX);
    s.startle_enabled = startle_enabled;
    s.web_pull_enabled = web_pull_enabled;
    s.web_pull_chance = web_pull_chance.min(100);
    s.cursor_zone_pct = cursor_zone_pct.clamp(CURSOR_ZONE_PCT_MIN, 100);
    if !chase_enabled {
        s.chase = None; // tắt giữa chừng thì thôi đuổi (pet tự dừng ở tick kế tiếp)
        if s.walk_dir != 0.0 && s.pull.is_none() {
            s.walk_dir = 0.0;
        }
    }
    // Kéo slider chỉ áp dụng ngay; ghi file khi thả tay (commit).
    if commit {
        save(&app, &s);
    }
}

/// Chỉnh các thông số tơ kéo con trỏ (tốc độ, thời gian, độ nhạy giật, độ mạnh khi quăng...).
/// Kéo slider chỉ áp dụng ngay; ghi file khi thả tay (`commit`). Trả về giá trị đã kẹp hợp lệ.
#[tauri::command]
pub fn set_pull_tuning(app: AppHandle, state: State<PetState>, tune: PullTuning, commit: bool) -> PullTuning {
    let mut s = state.0.lock().unwrap();
    s.pull_tune = tune.sanitized();
    if commit {
        save(&app, &s);
    }
    s.pull_tune
}

/// Khôi phục mặc định toàn bộ cài đặt của trang Kỹ năng: chạy theo con trỏ (kể cả thời gian chờ),
/// giật mình, vùng chuột, đu/thả/bắn dây tơ, tơ kéo con trỏ và các thông số tinh chỉnh tơ kéo.
/// Giữ nguyên kỹ năng đặc biệt đang chọn và kiểu dáng dây tơ của từng nhân vật.
/// Mọi giá trị mặc định đều "bật" (trừ tơ kéo con trỏ) nên không cần huỷ hành động đang chạy,
/// ngoại trừ tơ kéo con trỏ: đang kéo thì để kéo xong.
#[tauri::command]
pub fn reset_skill_settings(app: AppHandle, state: State<PetState>) {
    let d = Saved::default();
    let mut s = state.0.lock().unwrap();
    s.web_swing_enabled = d.web_swing_enabled;
    s.web_swing_chance = d.web_swing_chance;
    s.fly_chance = d.fly_chance;
    s.fly_speed_pct = d.fly_speed_pct;
    s.fly_orbit_loops = d.fly_orbit_loops;
    s.fly_trail_style = d.fly_trail_style;
    s.fly_trail_color = d.fly_trail_color;
    s.throw_wall_stop = d.throw_wall_stop;
    s.fly_arc_chance = d.fly_arc_chance;
    s.fly_sine_chance = d.fly_sine_chance;
    s.fly_circle_chance = d.fly_circle_chance;
    s.fly_cursor_orbit_chance = d.fly_cursor_orbit_chance;
    s.fly_circle_radius_min_px = d.fly_circle_radius_min_px;
    s.fly_circle_radius_max_px = d.fly_circle_radius_max_px;
    s.ceiling_web_enabled = d.ceiling_web_enabled;
    s.ceiling_web_chance = d.ceiling_web_chance;
    s.ceiling_web_break_chance = d.ceiling_web_break_chance;
    s.ceiling_edge_swing_enabled = d.ceiling_edge_swing_enabled;
    s.ceiling_edge_swing_chance = d.ceiling_edge_swing_chance;
    s.chase_enabled = d.chase_enabled;
    s.chase_chance = d.chase_chance;
    s.chase_min_s = d.chase_min_s;
    s.chase_max_s = d.chase_max_s;
    s.chase_still_s = d.chase_still_s;
    s.startle_enabled = d.startle_enabled;
    s.web_pull_enabled = d.web_pull_enabled;
    s.web_pull_chance = d.web_pull_chance;
    s.cursor_zone_pct = d.cursor_zone_pct;
    s.pull_tune = d.pull_tune;
    save(&app, &s);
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
        if s.skill == SpecialSkill::Fly && skill != SpecialSkill::Fly && s.flight.take().is_some() {
            s.active = true; // đang bay mà đổi kỹ năng: thả rơi xuống
        }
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

/// Xác suất kích hoạt bay và phân bố giữa ba kiểu quỹ đạo (tổng các kiểu được chuẩn hóa về 100%).
/// `commit = false` khi đang kéo thanh trượt (chỉ đổi trong bộ nhớ), `true` khi thả mới lưu.
#[tauri::command]
pub fn set_fly_settings(
    app: AppHandle,
    state: State<PetState>,
    chance: u8,
    arc_chance: u8,
    sine_chance: u8,
    circle_chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.fly_chance = chance.min(100);
    let (arc_chance, sine_chance, circle_chance) =
        normalize_fly_chances(arc_chance.min(100), sine_chance.min(100), circle_chance.min(100));
    s.fly_arc_chance = arc_chance;
    s.fly_sine_chance = sine_chance;
    s.fly_circle_chance = circle_chance;
    if commit {
        save(&app, &s);
    }
}

/// Tốc độ bay (%) cho mọi kiểu bay; có hiệu lực từ chuyến bay kế tiếp.
#[tauri::command]
pub fn set_fly_speed(app: AppHandle, state: State<PetState>, speed_pct: u16, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_speed_pct = speed_pct.clamp(FLY_SPEED_PCT_MIN, FLY_SPEED_PCT_MAX);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_throw_wall_stop(app: AppHandle, state: State<PetState>, enabled: bool) {
    let mut s = state.0.lock().unwrap();
    s.throw_wall_stop = enabled;
    save(&app, &s);
}

#[tauri::command]
pub fn set_fly_extras(app: AppHandle, state: State<PetState>, loops: u8, trail_style: u8, trail_color: u32, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_orbit_loops = loops.clamp(1, 5);
    s.fly_trail_style = trail_style.min(3);
    s.fly_trail_color = trail_color & 0xFF_FFFF;
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_fly_cursor_orbit_chance(app: AppHandle, state: State<PetState>, chance: u8, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_cursor_orbit_chance = chance.min(100);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_fly_circle_radius(
    app: AppHandle,
    state: State<PetState>,
    min_radius_px: u16,
    max_radius_px: u16,
    commit: bool,
) -> (u16, u16) {
    let mut s = state.0.lock().unwrap();
    let (min_radius_px, max_radius_px) = normalize_fly_circle_radii(min_radius_px, max_radius_px);
    s.fly_circle_radius_min_px = min_radius_px;
    s.fly_circle_radius_max_px = max_radius_px;
    if commit {
        save(&app, &s);
    }
    (min_radius_px, max_radius_px)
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