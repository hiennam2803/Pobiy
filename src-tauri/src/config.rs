//! Các hằng số cấu hình hành vi pet. Chỉnh tại đây.

use std::time::Duration;

pub(crate) const FOOT_OFFSET: f64 = 0.0;
pub(crate) const START_Y_MARGIN: f64 = 0.0;
pub(crate) const THROW_WINDOW_MS: u128 = 80;
pub(crate) const THROW_SCALE: f64 = 1.0;
/// FPS của vòng mô phỏng (cử động nhện) và của việc vẽ tơ — chỉnh được trong Cài đặt.
pub(crate) const PET_FPS_MIN: u16 = 10;
pub(crate) const PET_FPS_MAX: u16 = 144;
pub(crate) const PET_FPS_DEFAULT: u16 = 60;
pub(crate) const WEB_FPS_MIN: u16 = 10;
pub(crate) const WEB_FPS_MAX: u16 = 144;
pub(crate) const WEB_FPS_DEFAULT: u16 = 60;
/// Đi bộ rất chậm (vài px mỗi khung) nên chỉ cần chừng này FPS dù FPS của nhện đặt cao hơn.
/// Các chuyển động nhanh (đu tơ, rơi, bị kéo) vẫn dùng đủ FPS đã đặt.
pub(crate) const WALK_FPS_CAP: u16 = 30;
/// Khi nhện đứng yên, vòng lặp chỉ thức dậy mỗi chừng này để xem có việc mới không.
pub(crate) const IDLE_TICK: Duration = Duration::from_millis(50);

pub(crate) fn pet_frame(fps: u16) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.clamp(PET_FPS_MIN, PET_FPS_MAX)))
}

pub(crate) fn web_frame(fps: u16) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.clamp(WEB_FPS_MIN, WEB_FPS_MAX)))
}
pub(crate) const INSET_MIN: f64 = -400.0; // cho phép nới vùng ra ngoài màn hình tối đa 400px
pub(crate) const INSET_MAX: f64 = 1500.0;
pub(crate) const SIZE_MIN: f64 = 24.0;
pub(crate) const SIZE_MAX: f64 = 200.0;
pub(crate) const SIZE_DEFAULT: f64 = 40.0;

// --- Hành vi đi lại ---
pub(crate) const REST_MIN_S: f64 = 2.0; // nghỉ giữa các lần đi (giây)
pub(crate) const REST_MAX_S: f64 = 6.0;
pub(crate) const WALK_MIN_S: f64 = 1.5; // mỗi lần đi kéo dài (giây)
pub(crate) const WALK_MAX_S: f64 = 4.0;
pub(crate) const WALK_CHANCE: f64 = 0.7; // xác suất đi sau khi nghỉ xong (còn lại nghỉ tiếp)
pub(crate) const WALK_SPEED_PER_SIZE: f64 = 1.2; // tốc độ = cỡ pet × hệ số này (px/s)
pub(crate) const EDGE_MARGIN: f64 = 30.0; // gần mép hơn mức này thì chọn hướng ra xa mép

// --- Ngủ ---
/// Ban đêm, pet chỉ ngủ khi đã không ai chạm ít nhất chừng này giây (bị bấm thức dậy thì không ngủ lại ngay).
pub(crate) const NIGHT_QUIET_S: u64 = 45;
pub(crate) const SLEEP_IDLE_MIN_DEFAULT: u16 = 15; // phút không ai chạm → buồn ngủ (0 = tắt)
pub(crate) const SLEEP_IDLE_MIN_MAX: u16 = 600;
pub(crate) const NIGHT_START_DEFAULT: u8 = 23;
pub(crate) const NIGHT_END_DEFAULT: u8 = 6;

// --- Đu tơ ---
pub(crate) const WEB_SWING_CHANCE_DEFAULT: u8 = 5;
pub(crate) const WEB_SWING_DAMPING: f64 = 0.03;
pub(crate) const WEB_SWING_LAUNCH_MARGIN: f64 = 1.2; // khi bắn tơ, chiều cao release_y phải cao hơn anchor_y × margin
pub(crate) const WEB_SWING_RELEASE_ANGLES: [f64; 7] = [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8];

/// Bắn tơ từ sàn lên trần: điểm neo chỉ được lệch ngang so với pet tối đa
/// (khoảng cách dọc từ pet lên trần) × hệ số này. Dây dài hơn mức đó thì lúc lắc qua phía dưới
/// điểm neo pet bị đẩy xuống dưới sàn (đụng đầu). Đã mô phỏng an toàn cho màn hình cao 250–1300px.
pub(crate) const CEILING_EDGE_MAX_DX_RATIO: f64 = 0.6;

// --- Thả dây từ trần ---
/// Độ dài thả dây tối đa = 1/3 chiều cao màn hình (work area).
pub(crate) const CEILING_DROP_MAX_FRACTION: f64 = 1.0 / 3.0;
/// Độ dài thả dây tối thiểu (tỉ lệ chiều cao màn hình) để dây không bị quá ngắn.
/// Mỗi lần thả, độ dài được random trong khoảng [MIN, MAX].
pub(crate) const CEILING_DROP_MIN_FRACTION: f64 = 0.1;
