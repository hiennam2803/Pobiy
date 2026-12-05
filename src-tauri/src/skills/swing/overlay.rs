//! Overlay trong suốt để vẽ sợi tơ (native trên Windows, webview ở nền tảng khác).

use crate::sim::geometry::geometry;
#[cfg(windows)]
use crate::skills::swing::native_overlay;
use tauri::{AppHandle, Manager};

pub(crate) fn setup_swing_overlay(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let main = app.get_webview_window("main").ok_or(tauri::Error::WindowNotFound)?;
        let geo = geometry(&main).ok_or(tauri::Error::WindowNotFound)?;
        native_overlay::show(
            geo.left * geo.scale,
            geo.top * geo.scale,
            geo.width * geo.scale,
            geo.height * geo.scale,
        );
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if app.get_webview_window("swing-overlay").is_some() {
            return Ok(());
        }
        let main = app.get_webview_window("main").ok_or(tauri::Error::WindowNotFound)?;
        let geo = geometry(&main).ok_or(tauri::Error::WindowNotFound)?;
        let overlay = tauri::WebviewWindowBuilder::new(
            app,
            "swing-overlay",
            tauri::WebviewUrl::App("index.html#swing-overlay".into()),
        )
        .title("POBIY web")
        .position(geo.left, geo.top)
        .inner_size(geo.width, geo.height)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(false)
        .build()?;
        overlay.set_ignore_cursor_events(true)?;
        Ok(())
    }
}

pub(crate) fn hide_swing_overlay(app: &AppHandle) {
    #[cfg(windows)]
    {
        let _ = app;
        native_overlay::hide();
    }
    #[cfg(not(windows))]
    {
        if let Some(overlay) = app.get_webview_window("swing-overlay") {
            if let Err(e) = overlay.close() {
                eprintln!("[POBIY] đóng overlay sợi tơ lỗi: {e}");
            }
        }
    }
}
