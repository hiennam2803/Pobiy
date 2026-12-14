//! Dịch chuyển: biến mất ở điểm A (nháy sáng), hiện ra ở điểm B (nháy sáng). Phần THUẦN (không đụng tới `Sim`):
//! chọn điểm đến và dựng các chấm sáng của hiệu ứng. Phần nối vào mô phỏng nằm ở `sim/motion/teleport.rs`.
//!
//! Có bốn kiểu (mỗi kiểu một xác suất riêng, chỉnh trong Cài đặt → Kỹ năng):
//! - `Normal`   tới một điểm bất kỳ trên cạnh màn hình (sàn, hai tường, trần);
//! - `Combo`    liên hoàn: nhảy n lần khắp màn hình rồi đáp xuống một cạnh;
//! - `ToCursor` tới con trỏ rồi lơ lửng theo nó một lúc (vị trí con trỏ được lấy lại theo chu kỳ), sau đó rơi;
//! - `Carry`    mang con trỏ đi: dịch chuyển tới con trỏ, nắm lấy nó rồi cùng dịch chuyển tới một chỗ khác (mặc định tắt).

use crate::sim::physics::{Bounds, Surface};
use std::time::Instant;

/// Nhân vật mờ đi (và thu nhỏ) tại điểm xuất phát.
pub(crate) const OUT_MS: u64 = 140;
/// Hiện lại ở điểm đến (lần nhảy cuối): bằng đúng đời của chớp sáng để hiệu ứng tắt hẳn rồi mới nghỉ.
pub(crate) const IN_MS: u64 = 450;
/// Hiện lại ở các lần nhảy giữa của combo: ngắn để nhảy dồn dập.
pub(crate) const IN_HOP_MS: u64 = 120;
/// Thời gian mờ hiện (frontend) trong khoảng `IN_MS`.
pub(crate) const FADE_IN_MS: u64 = 180;
/// Nghỉ giữa hai lần nhảy của combo.
pub(crate) const HOP_GAP_MS: u64 = 40;
/// Kiểu `Carry`: khoảng "nắm lấy con trỏ" giữa lúc tới nơi và lúc dịch chuyển đi cùng nó.
pub(crate) const CARRY_GRAB_MS: u64 = 350;
/// Ảnh Dịch chuyển (sk_teleport) dài nhất được chờ: phát đủ một vòng nhưng không kéo quá lâu.
pub(crate) const ART_MAX_MS: u64 = 1200;
/// Đời của một chớp sáng (giây).
pub(crate) const FLASH_LIFE_S: f64 = 0.45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TeleKind {
    Normal,
    Combo,
    ToCursor,
    Carry,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TeleStage {
    /// Đang mờ đi ở điểm xuất phát.
    Out,
    /// Đã tới điểm đến, đang hiện lại.
    In,
    /// Nghỉ ngắn giữa hai lần nhảy của combo.
    Gap,
    /// Lơ lửng theo con trỏ (chỉ kiểu `ToCursor`).
    Hover,
}

/// Một chớp sáng: tâm (logical px), lúc bắt đầu và (nếu là điểm xuất phát) đầu kia của vệt sáng.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flash {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) start: Instant,
    pub(crate) to: Option<(f64, f64)>,
}

/// Một lần dịch chuyển đang diễn ra. Toạ độ `from`/`to` là góc trên-trái của cửa sổ pet (cùng hệ với `Body`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Teleport {
    pub(crate) kind: TeleKind,
    pub(crate) stage: TeleStage,
    pub(crate) stage_at: Instant,
    /// Giai đoạn vừa bắt đầu và chưa báo cho giao diện.
    pub(crate) announce: bool,
    pub(crate) from: (f64, f64),
    pub(crate) to: (f64, f64),
    /// Số lần nhảy còn lại SAU lần nhảy hiện tại (combo).
    pub(crate) hops_left: u8,
    /// Lần nhảy này mang theo con trỏ (kiểu `Carry`, chặng 2): con trỏ bị giữ ở nhân vật rồi tới chỗ mới cùng nó.
    pub(crate) carry: bool,
    pub(crate) hover_until: Instant,
    pub(crate) next_poll: Instant,
    pub(crate) hover_target: (f64, f64),
    /// Vị trí lơ lửng đang trượt dần tới `hover_target` (cộng thêm dao động nhẹ khi hiển thị).
    pub(crate) hover_pos: (f64, f64),
    /// Đã tới con trỏ và đang trong thời gian lơ lửng (kiểu `ToCursor`); các lần cập nhật vị trí sau đó cũng là dịch chuyển.
    pub(crate) hovering: bool,
}

/// Điểm ở khoảng `u` ∈ [0,1) dọc chu vi vùng hoạt động: sàn (trái→phải), tường phải (dưới→trên),
/// trần (phải→trái), tường trái (trên→dưới). Trả luôn mặt đang bám.
pub(crate) fn perimeter_point(b: &Bounds, u: f64) -> (f64, f64, Surface) {
    let w = (b.max_x - b.min_x).max(0.0);
    let h = (b.floor_y - b.min_y).max(0.0);
    let total = 2.0 * (w + h);
    if total <= 0.0 {
        return (b.min_x, b.floor_y, Surface::Floor);
    }
    let d = u.rem_euclid(1.0) * total;
    if d < w {
        (b.min_x + d, b.floor_y, Surface::Floor)
    } else if d < w + h {
        (b.max_x, b.floor_y - (d - w), Surface::Right)
    } else if d < 2.0 * w + h {
        (b.max_x - (d - w - h), b.min_y, Surface::Ceiling)
    } else {
        (b.min_x, b.min_y + (d - 2.0 * w - h), Surface::Left)
    }
}

/// Điểm trên cạnh màn hình, cách `from` ít nhất `min_dist` (thử vài lần; không được thì lấy điểm xa nhất đã thử).
pub(crate) fn pick_edge(b: &Bounds, from: (f64, f64), min_dist: f64, rnd: &mut dyn FnMut() -> f64) -> (f64, f64, Surface) {
    let mut best = perimeter_point(b, rnd());
    let mut best_d = (best.0 - from.0).hypot(best.1 - from.1);
    for _ in 0..8 {
        if best_d >= min_dist {
            break;
        }
        let p = perimeter_point(b, rnd());
        let d = (p.0 - from.0).hypot(p.1 - from.1);
        if d > best_d {
            best = p;
            best_d = d;
        }
    }
    best
}

/// Điểm bất kỳ trong vùng hoạt động, cách `from` ít nhất `min_dist`.
pub(crate) fn pick_inside(b: &Bounds, from: (f64, f64), min_dist: f64, rnd: &mut dyn FnMut() -> f64) -> (f64, f64) {
    let mut best = (b.min_x + rnd() * (b.max_x - b.min_x), b.min_y + rnd() * (b.floor_y - b.min_y));
    let mut best_d = (best.0 - from.0).hypot(best.1 - from.1);
    for _ in 0..8 {
        if best_d >= min_dist {
            break;
        }
        let p = (b.min_x + rnd() * (b.max_x - b.min_x), b.min_y + rnd() * (b.floor_y - b.min_y));
        let d = (p.0 - from.0).hypot(p.1 - from.1);
        if d > best_d {
            best = p;
            best_d = d;
        }
    }
    best
}

/// Góc trên-trái của cửa sổ pet khi tâm của nó đặt đúng ở `center` (đã kẹp trong vùng hoạt động).
pub(crate) fn top_left_for_center(b: &Bounds, center: (f64, f64), pw: f64, ph: f64) -> (f64, f64) {
    ((center.0 - pw / 2.0).clamp(b.min_x, b.max_x), (center.1 - ph / 2.0).clamp(b.min_y, b.floor_y))
}

/// Các chấm sáng (x, y, bán kính, độ đậm) của mọi chớp còn sống, theo toạ độ logical px.
/// `style`: 1 chớp (lõi + vòng tia), 2 vệt sáng (chớp + vệt nối A→B), 3 lấp lánh. `size` = cỡ pet (px).
pub(crate) fn flash_dots(flashes: &[Flash], now: Instant, style: u8, size: f64) -> Vec<(f64, f64, f64, f64)> {
    let mut out = Vec::new();
    if style == 0 {
        return out;
    }
    for f in flashes {
        let t = now.saturating_duration_since(f.start).as_secs_f64() / FLASH_LIFE_S;
        if !(0.0..1.0).contains(&t) {
            continue;
        }
        let fade = 1.0 - t;
        match style {
            3 => {
                // lấp lánh: các tia lệch cố định theo chỉ số, bay ra xa dần
                for i in 0..14 {
                    let k = (f.x * 0.37 + f.y * 0.11 + f64::from(i) * 2.399_963).sin_cos();
                    let reach = size * (0.15 + 0.75 * t) * (0.55 + 0.45 * ((f64::from(i) * 1.7).sin() * 0.5 + 0.5));
                    let a = if i % 2 == 0 { fade } else { fade * 0.6 };
                    out.push((f.x + k.1 * reach, f.y + k.0 * reach, size * 0.045 * fade + 1.0, a));
                }
            }
            _ => {
                // lõi sáng thu nhỏ dần + vòng 8 tia toả ra
                out.push((f.x, f.y, size * (0.1 + 0.5 * fade), 0.9 * fade));
                for i in 0..8 {
                    let ang = f64::from(i) * std::f64::consts::FRAC_PI_4;
                    let reach = size * (0.25 + 0.7 * t);
                    out.push((f.x + ang.cos() * reach, f.y + ang.sin() * reach, size * 0.07 * fade + 0.5, fade));
                }
                if style == 2 {
                    if let Some((tx, ty)) = f.to {
                        // vệt nối A→B: đầu gần B sáng hơn, cả vệt mờ dần theo thời gian
                        const N: i32 = 18;
                        for i in 0..=N {
                            let u = f64::from(i) / f64::from(N);
                            out.push((f.x + (tx - f.x) * u, f.y + (ty - f.y) * u, size * 0.09 * fade * (0.4 + 0.6 * u) + 0.5, fade * (0.35 + 0.65 * u)));
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;