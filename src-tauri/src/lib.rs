//! POBIY – desktop pet. `lib.rs` chỉ khai báo module và khởi chạy app. Cây module:
//!
//! - `common/`   dùng chung: `config` (hằng số hành vi), `settings` (lưu xuống đĩa),
//!               `events` (sự kiện gửi frontend + `TickEvents`), `perf` (đo hiệu năng)
//! - `sim/`      mô phỏng: `mod.rs` (trạng thái `Sim`), `physics` (rơi, nảy, trượt),
//!               `geometry` (đo màn hình, đặt cửa sổ), `behavior` (lập lịch nghỉ / đi / đu tơ / thả dây),
//!               `sleep` (buồn ngủ / ngủ), `perch` + `window_scan` (đáp lên mép cửa sổ đang mở),
//!               `runner` (vòng lặp mô phỏng thread nền)
//! - `skills/`   kỹ năng di chuyển: `walk` (đi bộ), `swing/` (đu tơ: wall / ceiling / style / overlay),
//!               `fly` (bay vòng cung), `teleport` (dịch chuyển)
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
            commands::pet::pet_snap_ready,
            commands::pet::pet_set_tele_art_ms,
            commands::settings::get_settings,
            commands::settings::set_mode,
            commands::settings::set_insets,
            commands::settings::set_size,
            commands::settings::set_skill,
            commands::settings::set_activity_level,
            commands::settings::swing::set_web_swing_settings,
            commands::settings::fly::set_fly_settings,
            commands::settings::fly::set_fly_speed,
            commands::settings::fly::set_fly_extras,
            commands::settings::teleport::set_teleport_settings,
            commands::settings::fly::set_throw_wall_stop,
            commands::settings::fly::set_fly_cursor_orbit_chance,
            commands::settings::fly::set_fly_circle_radius,
            commands::settings::swing::set_ceiling_web_settings,
            commands::settings::swing::set_ceiling_edge_swing_settings,
            commands::settings::set_fps,
            commands::settings::set_autostart,
            commands::settings::set_auto_pause,
            commands::settings::set_window_perch,
            commands::settings::set_sleep_settings,
            commands::settings::set_greet_settings,
            commands::settings::set_minimize_settings,
            commands::settings::set_cursor_settings,
            commands::settings::set_reaction_settings,
            commands::settings::swing::set_pull_tuning,
            commands::settings::reset_skill_settings,
            commands::settings::reset_all_settings,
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
                s.last_pos = saved.last_x.zip(saved.last_y).filter(|(x, y)| x.is_finite() && y.is_finite());
                common::settings::apply_saved(&mut s, &saved);
            }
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
                    skills::swing::native_overlay::shutdown();
                }
                _ => {}
            }
        });
}