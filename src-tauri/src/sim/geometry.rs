//! Hình học màn hình + thao tác kích thước/vị trí cửa sổ pet.

use crate::common::config::FOOT_OFFSET;
use crate::sim::physics::Bounds;
use crate::common::settings::Insets;
use tauri::{LogicalSize, PhysicalPosition, WebviewWindow};

/// Số đo màn hình, đo MỘT LẦN rồi cache (logical px).
#[derive(Clone, Copy)]
pub(crate) struct Geo {
    pub(crate) scale: f64,
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) pw: f64, // kích thước thật của cửa sổ pet
    pub(crate) ph: f64,
}

impl Geo {
    pub(crate) fn bounds(&self, i: &Insets) -> Bounds {
        let min_x = self.left + i.left - FOOT_OFFSET;
        let min_y = self.top + i.top - FOOT_OFFSET;
        let max_x = (self.left + self.width - self.pw - i.right + FOOT_OFFSET).max(min_x);
        let floor_y = (self.top + self.height - self.ph - i.bottom + FOOT_OFFSET).max(min_y);
        Bounds { min_x, max_x, min_y, floor_y }
    }
}

pub(crate) fn geometry(w: &WebviewWindow) -> Option<Geo> {
    let scale = w.scale_factor().ok()?;
    let size = w.outer_size().ok()?;
    let wa = w.primary_monitor().ok()??.work_area().clone();
    Some(Geo {
        scale,
        left: wa.position.x as f64 / scale,
        top: wa.position.y as f64 / scale,
        width: wa.size.width as f64 / scale,
        height: wa.size.height as f64 / scale,
        pw: size.width as f64 / scale,
        ph: size.height as f64 / scale,
    })
}

pub(crate) fn put(w: &WebviewWindow, scale: f64, x: f64, y: f64) {
    let _ = w.set_position(PhysicalPosition::new(
        (x * scale).round() as i32,
        (y * scale).round() as i32,
    ));
}

/// Đổi kích thước cửa sổ pet. Đặt min_size = size để Windows không ép cửa sổ to hơn.
pub(crate) fn apply_size(w: &WebviewWindow, size: f64) {
    let _ = w.set_min_size(Some(LogicalSize::new(size, size)));
    let _ = w.set_size(LogicalSize::new(size, size));
}

/// Kích thước THẬT của cửa sổ sau khi đổi (logical px).
pub(crate) fn measure_size(w: &WebviewWindow, scale: f64) -> Option<(f64, f64)> {
    let s = w.outer_size().ok()?;
    Some((s.width as f64 / scale, s.height as f64 / scale))
}
