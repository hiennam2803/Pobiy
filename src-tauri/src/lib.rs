//! POBIY – desktop pet. `lib.rs` chỉ khai báo module và khởi chạy app. Cây module:
//!
//! - `common/`   dùng chung: `config` (hằng số hành vi), `settings` (lưu xuống đĩa),
//!               `events` (sự kiện gửi frontend + `TickEvents`), `perf` (đo hiệu năng)
//! - `sim/`      mô phỏng: `mod.rs` (trạng thái `Sim`), `physics` (rơi, nảy, trượt),
//!               `geometry` (đo màn hình, đặt cửa sổ), `behavior` (lập lịch nghỉ / đi / đu tơ / thả dây),
//!               `sleep` (buồn ngủ / ngủ), `perch` + `window_scan` (đáp lên mép cửa sổ đang mở),
//!               `runner` (vòng lặp mô phỏng thread nền)
//! - `skills/`   kỹ năng di chuyển: `walk` (đi bộ), `swing/` (đu tơ: wall / ceiling / style / overlay),
//!               `fly` (bay vòng cung), `planned` (dịch chuyển – chưa làm)
//! - `models/`   mô hình nhân vật: `mod.rs` (models.json, thư mục models/model_N, kiểm tra file),
//!               `select` (chọn model có trọng số, chọn động tác đứng yên; có test)
//! - `commands/` lệnh Tauri: `pet`, `settings`, `models`
//! - `system/`   `tray`, `updater` (tự cập nhật + lệnh kiểm tra), `focus_guard`
//!               (tự ẩn khi toàn màn hình / khóa máy), `keep_on_top` (đặt lại topmost định kỳ),
//!               `window_frame` (Windows: tắt viền DWM)

mod commands;
mod common;
mod models;
mod sim;
mod skills;
mod system;

use common::config::{self, SIZE_MAX, SIZE_MIN};
use sim::physics::SurfaceMode;
use sim::{PetState, Sim};
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, RunEvent};

// ---------------- Khởi chạy ----------------
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1; // xorshift không được seed = 0

    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        None,
    ));
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .manage(PetState(Mutex::new(Sim::new(seed))))
        .invoke_handler(tauri::generate_handler![
            commands::pet::pet_ready,
            commands::pet::drag_start,
            commands::pet::drag_end,
            commands::settings::get_settings,
            commands::settings::set_mode,
            commands::settings::set_insets,
            commands::settings::set_size,
            commands::settings::set_skill,
            commands::settings::set_activity_level,
            commands::settings::set_web_swing_settings,
            commands::settings::set_fly_settings,
            commands::settings::set_fly_speed,
            commands::settings::set_fly_extras,
            commands::settings::set_throw_wall_stop,
            commands::settings::set_fly_cursor_orbit_chance,
            commands::settings::set_fly_circle_radius,
            commands::settings::set_ceiling_web_settings,
            commands::settings::set_ceiling_edge_swing_settings,
            commands::settings::set_fps,
            commands::settings::set_autostart,
            commands::settings::set_auto_pause,
            commands::settings::set_window_perch,
            commands::settings::set_sleep_settings,
            commands::settings::set_greet_settings,
            commands::settings::set_minimize_settings,
            commands::settings::set_cursor_settings,
            commands::settings::set_reaction_settings,
            commands::settings::set_pull_tuning,
            commands::settings::reset_skill_settings,
            commands::pet::pet_poke,
            commands::pet::pet_dizzy_ms,
            commands::pet::pet_drowsy_ms,
            system::updater::check_for_updates,
            commands::models::list_models,
            commands::models::get_current_model,
            commands::models::add_model,
            commands::models::delete_model,
            commands::models::import_model_file,
            commands::models::remove_model_file,
            commands::models::update_model,
            commands::models::set_current_model,
            commands::models::next_idle_action
        ])
        .setup(|app| {
            models::init(app.handle()); // phải có trước khi frontend gọi pet_ready
            let saved = common::settings::load_saved(app.handle());
            {
                let st = app.state::<PetState>();
                let mut s = st.0.lock().unwrap();
                s.cfg.surface_mode = SurfaceMode::parse(&saved.mode);
                s.insets = saved.insets;
                s.last_pos = saved.last_x.zip(saved.last_y).filter(|(x, y)| x.is_finite() && y.is_finite());
                s.size = saved.size.clamp(SIZE_MIN, SIZE_MAX);
                s.wander = true; // đi bộ luôn bật
                s.skill = saved.skill;
                s.activity_level = saved.activity_level;
                s.web_swing_enabled = saved.web_swing_enabled;
                s.web_swing_chance = saved.web_swing_chance.min(100);
                s.fly_chance = saved.fly_chance.min(100);
                s.fly_speed_pct = saved
                    .fly_speed_pct
                    .clamp(common::config::FLY_SPEED_PCT_MIN, common::config::FLY_SPEED_PCT_MAX);
                s.fly_orbit_loops = saved.fly_orbit_loops;
                s.fly_trail_style = saved.fly_trail_style;
                s.fly_trail_color = saved.fly_trail_color;
                s.throw_wall_stop = saved.throw_wall_stop;
                let (fly_arc_chance, fly_sine_chance, fly_circle_chance) = common::settings::normalize_fly_chances(
                    saved.fly_arc_chance.min(100),
                    saved.fly_sine_chance.min(100),
                    saved.fly_circle_chance.min(100),
                );
                s.fly_arc_chance = fly_arc_chance;
                s.fly_sine_chance = fly_sine_chance;
                s.fly_circle_chance = fly_circle_chance;
                s.fly_cursor_orbit_chance = saved.fly_cursor_orbit_chance.min(100);
                let (fly_circle_radius_min_px, fly_circle_radius_max_px) =
                    common::settings::normalize_fly_circle_radii(
                        saved.fly_circle_radius_min_px,
                        saved.fly_circle_radius_max_px,
                    );
                s.fly_circle_radius_min_px = fly_circle_radius_min_px;
                s.fly_circle_radius_max_px = fly_circle_radius_max_px;
                s.ceiling_web_enabled = saved.ceiling_web_enabled;
                s.ceiling_web_chance = saved.ceiling_web_chance.min(100);
                s.ceiling_web_break_chance = saved.ceiling_web_break_chance.min(100);
                s.ceiling_edge_swing_enabled = saved.ceiling_edge_swing_enabled;
                s.ceiling_edge_swing_chance = saved.ceiling_edge_swing_chance.min(100);
                s.set_fps(saved.pet_fps, saved.web_fps);
                s.auto_pause = saved.auto_pause;
                s.window_perch = saved.window_perch;
                s.sleep_enabled = saved.sleep_enabled;
                s.sleep_idle_min = saved.sleep_idle_min.min(config::SLEEP_IDLE_MIN_MAX);
                s.night_sleep = saved.night_sleep;
                s.night_start = saved.night_start.min(23);
                s.night_end = saved.night_end.min(23);
                s.greet_enabled = saved.greet_enabled;
                s.greet_away_min = saved.greet_away_min.min(config::GREET_AWAY_MIN_MAX);
                s.minimize_enabled = saved.minimize_enabled;
                s.minimize_chance = saved.minimize_chance.min(100);
                s.minimize_cd_s = saved.minimize_cd_s.min(config::MINIMIZE_CD_S_MAX);
                s.chase_enabled = saved.chase_enabled;
                s.chase_chance = saved.chase_chance.min(100);
                s.chase_max_s = saved.chase_max_s.clamp(config::CHASE_MAX_S_MIN, config::CHASE_MAX_S_MAX);
                s.chase_min_s = saved.chase_min_s.clamp(config::CHASE_MAX_S_MIN, s.chase_max_s);
                s.chase_still_s = saved.chase_still_s.clamp(config::CHASE_STILL_S_MIN, config::CHASE_STILL_S_MAX);
                s.startle_enabled = saved.startle_enabled;
                s.web_pull_enabled = saved.web_pull_enabled;
                s.web_pull_chance = saved.web_pull_chance.min(100);
                s.cursor_zone_pct = saved.cursor_zone_pct.clamp(config::CURSOR_ZONE_PCT_MIN, 100);
                s.pull_tune = saved.pull_tune.sanitized();
                // chỉ còn MỘT mức nghỉ chung: file cũ có hai mức thì lấy mức tối thiểu
                s.reaction_cd_min_s = saved.reaction_cd_min_s.min(config::REACTION_CD_S_MAX);
                s.reaction_cd_max_s = s.reaction_cd_min_s;
            }
            #[cfg(windows)]
            match app.get_webview_window("main") {
                Some(w) => system::window_frame::remove_dwm_frame(&w, "setup"),
                None => eprintln!("[POBIY] không tìm thấy cửa sổ 'main'"),
            }
            system::tray::setup_tray(app)?;
            sim::runner::spawn(app.handle().clone());
            system::focus_guard::spawn(app.handle().clone());
            system::keep_on_top::spawn(app.handle().clone()); // giữ pet luôn nằm trên cùng
            common::perf::spawn_report(); // chỉ chạy khi đặt POBIY_PERF=1
            system::updater::spawn_startup_check(app.handle().clone()); // hỏi cập nhật nếu có bản mới
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building POBIY")
        .run(|app, event| {
            // Chạy nền ở tray: không thoát khi hết cửa sổ.
            // Chỉ "Thoát" trong tray (app.exit) mới thoát hẳn.
            match event {
                RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
                RunEvent::Exit => {
                    // nhớ chỗ nhân vật đang đứng để lần mở sau xuất hiện đúng chỗ đó
                    let state = app.state::<sim::PetState>();
                    if let Ok(mut s) = state.0.lock() {
                        s.remember_position();
                        common::settings::save(app, &s);
                    }
                    #[cfg(windows)]
                    skills::swing::native_overlay::shutdown();
                }
                _ => {}
            }
        });
}