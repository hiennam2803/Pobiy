//! Overlay trong suốt để vẽ sợi tơ (vẽ native bằng GDI).

use crate::sim::geometry::geometry;
use crate::skills::swing::native_overlay;
use tauri::{AppHandle, Manager};

pub(crate) fn setup_swing_overlay(app: &AppHandle) -> tauri::Result<()> {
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
}

pub(crate) fn hide_swing_overlay(app: &AppHandle) {
    {
        let _ = app;
        native_overlay::hide();
    }
}
