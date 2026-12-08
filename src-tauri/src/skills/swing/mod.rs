//! Kỹ năng đu tơ, gom mọi thứ liên quan tới sợi tơ vào một chỗ.
//!
//! - `wall`           đu giữa hai tường và co dây từ sàn lên trần (edge swing)
//! - `anchor`         hướng đu (lật ảnh "mặt bên") + điểm sợi tơ dính vào nhân vật (người dùng chỉnh)
//! - `ceiling`        thả dây từ trần, treo lơ lửng rồi leo lại hoặc đứt dây
//! - `style`          màu, độ dày, độ đậm và hình dáng sợi tơ (theo từng model)
//! - `overlay`        cửa sổ trong suốt vẽ sợi tơ (webview ở nền tảng khác Windows)
//! - `native_overlay` (Windows) overlay vẽ native bằng UpdateLayeredWindow

pub(crate) mod anchor;
pub(crate) mod ceiling;
#[cfg(windows)]
pub(crate) mod native_overlay;
pub(crate) mod overlay;
pub(crate) mod style;
pub(crate) mod wall;