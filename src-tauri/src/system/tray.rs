//! System tray: menu Cài đặt / Ẩn-Hiện / Kiểm tra cập nhật / Thoát.

use crate::commands::models::reroll_current;
use crate::commands::settings::open_settings_window;
use crate::common::events::emit_anim;
use crate::skills::swing::overlay::hide_swing_overlay;
use crate::sim::PetState;
#[cfg(windows)]
use crate::system::window_frame::remove_dwm_frame;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

fn toggle_pet(app: &AppHandle, item: &MenuItem<tauri::Wry>) {
    let Some(w) = app.get_webview_window("main") else { return };
    let state = app.state::<PetState>();
    if w.is_visible().unwrap_or(true) {
        let _ = w.hide();
        {
            let mut s = state.0.lock().unwrap();
            s.remember_position(); // nhớ chỗ đang đứng để hiện lại đúng chỗ đó
            s.active = false; // ẩn thì ngừng mô phỏng, đỡ tốn CPU
            s.paused = true;
            s.walk_dir = 0.0;
            s.swing = None;
            s.ceiling_web = None;
        }
        hide_swing_overlay(app);
        let _ = item.set_text("Hiện POBIY");
    } else {
        reroll_current(app); // mỗi lần hiện lại: random có trọng số model mới
        let _ = w.show();
        let _ = w.set_shadow(false);
        #[cfg(windows)]
        remove_dwm_frame(&w, "sau hiện lại");
        {
            let mut s = state.0.lock().unwrap();
            s.paused = false;
            s.auto_paused = false;
            s.reappear(); // xuất hiện đúng chỗ cũ, không rơi từ trên xuống
        }
        hide_swing_overlay(app);
        emit_anim(&w, "idle");
        let _ = item.set_text("Ẩn POBIY");
    }
}

pub(crate) fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Cài đặt", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Ẩn POBIY", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "Kiểm tra cập nhật", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &toggle, &update, &quit])?;

    let toggle_item = toggle.clone();
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("POBIY")
        .menu(&menu)
        .show_menu_on_left_click(false) // chuột trái = mở cài đặt, chuột phải = menu
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "settings" => {
                if let Err(e) = open_settings_window(app) {
                    eprintln!("[POBIY] mở cài đặt lỗi: {e}");
                }
            }
            "toggle" => toggle_pet(app, &toggle_item),
            "update" => crate::system::updater::spawn_manual_check(app.clone()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = open_settings_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}