//! POBIY – desktop pet. `lib.rs` chỉ khai báo module và khởi chạy app;
//! mỗi file đảm nhiệm một mảng logic riêng:
//!
//! - `config`       hằng số cấu hình hành vi
//! - `physics`      vật lý thuần (rơi, nảy, trượt)
//! - `settings`     cài đặt lưu xuống đĩa
//! - `geometry`     đo màn hình, đặt vị trí/kích thước cửa sổ
//! - `sim`          trạng thái mô phỏng `Sim`
//! - `behavior`     lập lịch hành vi (nghỉ / đi / đu tơ / thả dây)
//! - `skills`       các kỹ năng di chuyển, mỗi kỹ năng một file/thư mục:
//!   `walk` (đi bộ), `swing` (đu tơ: wall / ceiling / overlay), `jump` (nhảy),
//!   `teleport` (dịch chuyển), `fly` (bay)
//! - `sim_loop`     vòng lặp mô phỏng thread nền
//! - `events`       sự kiện gửi sang frontend
//! - `focus_guard`  tự ẩn pet khi toàn màn hình / khóa máy
//! - `perch`        đáp lên mép trên cửa sổ đang mở (`window_scan` quét cửa sổ)
//! - `sleep`        buồn ngủ / ngủ theo giờ và theo thời gian không ai chạm
//! - `models`       mô hình nhân vật: models.json, thư mục models/model_N, kiểm tra file
//! - `model_select` chọn model có trọng số, chọn động tác đứng yên (có test)
//! - `commands`     lệnh Tauri (pet / settings / models)
//! - `tray`         system tray
//! - `updater`      tự cập nhật từ GitHub Releases (hỏi người dùng trước khi cài)
//! - `window_frame` (Windows) tắt viền DWM

mod behavior;
mod commands;
mod config;
mod events;
mod focus_guard;
mod perch;
mod perf;
mod sleep;
mod window_scan;
mod geometry;
mod model_select;
mod models;
mod physics;
mod settings;
mod sim;
mod sim_loop;
mod skills;
mod tray;
mod updater;

#[cfg(windows)]
mod window_frame;

use config::{SIZE_MAX, SIZE_MIN};
use physics::SurfaceMode;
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
            commands::settings::set_ceiling_web_settings,
            commands::settings::set_ceiling_edge_swing_settings,
            commands::settings::set_fps,
            commands::settings::set_autostart,
            commands::settings::set_auto_pause,
            commands::settings::set_window_perch,
            commands::settings::set_sleep_settings,
            commands::pet::pet_poke,
            commands::updater::check_for_updates,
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
            let saved = settings::load_saved(app.handle());
            {
                let st = app.state::<PetState>();
                let mut s = st.0.lock().unwrap();
                s.cfg.surface_mode = SurfaceMode::parse(&saved.mode);
                s.insets = saved.insets;
                s.size = saved.size.clamp(SIZE_MIN, SIZE_MAX);
                s.wander = true; // đi bộ luôn bật
                s.skill = saved.skill;
                s.activity_level = saved.activity_level;
                s.web_swing_enabled = saved.web_swing_enabled;
                s.web_swing_chance = saved.web_swing_chance.min(100);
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
            }
            #[cfg(windows)]
            match app.get_webview_window("main") {
                Some(w) => window_frame::remove_dwm_frame(&w, "setup"),
                None => eprintln!("[POBIY] không tìm thấy cửa sổ 'main'"),
            }
            tray::setup_tray(app)?;
            sim_loop::spawn(app.handle().clone());
            focus_guard::spawn(app.handle().clone());
            perf::spawn_report(); // chỉ chạy khi đặt POBIY_PERF=1
            updater::spawn_startup_check(app.handle().clone()); // hỏi cập nhật nếu có bản mới
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building POBIY")
        .run(|_app, event| {
            // Chạy nền ở tray: không thoát khi hết cửa sổ.
            // Chỉ "Thoát" trong tray (app.exit) mới thoát hẳn.
            match event {
                RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
                #[cfg(windows)]
                RunEvent::Exit => skills::swing::native_overlay::shutdown(),
                _ => {}
            }
        });
}
