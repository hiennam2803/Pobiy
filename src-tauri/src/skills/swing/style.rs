//! Kiểu dáng sợi tơ: màu, độ dày, độ đậm và hình dáng. Mỗi model có bộ riêng (xem `ModelConfig`).
//!
//! Phần hình học (`for_each_segment`) thuần tuý và có test; native_overlay chỉ việc tô từng đoạn.
//! Bản webview (`src/webStyle.ts`) tính cùng công thức nên hai nơi vẽ giống nhau.

use serde::{Deserialize, Serialize, Serializer};

pub(crate) const THICKNESS_MIN: f64 = 1.0;
pub(crate) const THICKNESS_MAX: f64 = 6.0;
pub(crate) const THICKNESS_DEFAULT: f64 = 2.0;
pub(crate) const OPACITY_MIN: f64 = 0.2;
pub(crate) const OPACITY_MAX: f64 = 1.0;
pub(crate) const OPACITY_DEFAULT: f64 = 1.0;
pub(crate) const COLOR_DEFAULT: &str = "#fff5f5";

/// Lề tối đa quanh khung bao của sợi tơ (px vật lý, kể cả màn hình DPI cao) để nét dày hoặc
/// lượn sóng không bị cắt.
pub(crate) const MAX_PAD: i32 = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebShape {
    /// Đường thẳng liền.
    #[default]
    Solid,
    /// Nét đứt.
    Dashed,
    /// Hàng chấm tròn.
    Dotted,
    /// Lượn sóng, hai đầu thẳng.
    Wavy,
}

/// Bộ thông số vẽ đã được xử lý, gửi cho overlay (Copy để đi qua channel).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebPaint {
    #[serde(rename = "color", serialize_with = "ser_hex")]
    pub(crate) rgb: [u8; 3],
    pub(crate) thickness: f32,
    pub(crate) opacity: f32,
    pub(crate) shape: WebShape,
}

fn ser_hex<S: Serializer>(rgb: &[u8; 3], s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
}

impl Default for WebPaint {
    fn default() -> Self {
        WebPaint {
            rgb: parse_hex(COLOR_DEFAULT).unwrap_or([255, 245, 245]),
            thickness: THICKNESS_DEFAULT as f32,
            opacity: OPACITY_DEFAULT as f32,
            shape: WebShape::default(),
        }
    }
}

impl WebPaint {
    pub(crate) fn new(color: &str, thickness: f64, opacity: f64, shape: WebShape) -> Self {
        WebPaint {
            rgb: parse_hex(color).unwrap_or_else(|| WebPaint::default().rgb),
            thickness: fix_thickness(thickness) as f32,
            opacity: fix_opacity(opacity) as f32,
            shape,
        }
    }

    /// Lề cần chừa quanh khung bao: nửa độ dày + biên độ sóng + 3px khử răng cưa.
    pub(crate) fn pad(&self) -> i32 {
        let wave = if self.shape == WebShape::Wavy { wave_amp(self.thickness) } else { 0.0 };
        ((self.thickness / 2.0 + wave).ceil() as i32 + 3).min(MAX_PAD)
    }
}

pub(crate) fn fix_thickness(v: f64) -> f64 {
    if v.is_finite() { v.clamp(THICKNESS_MIN, THICKNESS_MAX) } else { THICKNESS_DEFAULT }
}

pub(crate) fn fix_opacity(v: f64) -> f64 {
    if v.is_finite() { v.clamp(OPACITY_MIN, OPACITY_MAX) } else { OPACITY_DEFAULT }
}

/// "#rrggbb" (không phân biệt hoa thường) → [r, g, b].
pub(crate) fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Chuẩn hoá màu về "#rrggbb" chữ thường; sai định dạng thì dùng màu mặc định.
pub(crate) fn normalize_hex(s: &str) -> String {
    let rgb = parse_hex(s).unwrap_or_else(|| WebPaint::default().rgb);
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn wave_amp(t: f32) -> f32 {
    2.5 + 0.8 * t
}
fn wave_len(t: f32) -> f32 {
    16.0 + 3.0 * t
}
fn dash_on(t: f32) -> f32 {
    6.0 + 2.0 * t
}
fn dash_gap(t: f32) -> f32 {
    4.0 + 1.5 * t
}
fn dot_step(t: f32) -> f32 {
    3.0 + 2.2 * t
}

/// Gọi `f(x0, y0, x1, y1)` cho từng đoạn thẳng nhỏ tạo nên sợi tơ từ (ax, ay) tới (bx, by).
/// Đoạn có độ dài 0 là một chấm (vẽ thành hình tròn). Hoạ tiết tính từ đầu neo nên không nhấp nháy
/// khi đầu còn lại di chuyển.
pub(crate) fn for_each_segment(
    (ax, ay): (f32, f32),
    (bx, by): (f32, f32),
    shape: WebShape,
    thickness: f32,
    mut f: impl FnMut(f32, f32, f32, f32),
) {
    let (dx, dy) = (bx - ax, by - ay);
    let len = dx.hypot(dy);
    if len < 0.5 {
        f(ax, ay, bx, by);
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let at = |s: f32| (ax + ux * s, ay + uy * s);

    match shape {
        WebShape::Solid => f(ax, ay, bx, by),
        WebShape::Dashed => {
            let (on, gap) = (dash_on(thickness), dash_gap(thickness));
            let mut s = 0.0;
            while s < len {
                let e = (s + on).min(len);
                let (x0, y0) = at(s);
                let (x1, y1) = at(e);
                f(x0, y0, x1, y1);
                s += on + gap;
            }
        }
        WebShape::Dotted => {
            let step = dot_step(thickness);
            let mut s = 0.0;
            while s <= len {
                let (x, y) = at(s);
                f(x, y, x, y);
                s += step;
            }
        }
        WebShape::Wavy => {
            let (amp, wl) = (wave_amp(thickness), wave_len(thickness));
            let (nx, ny) = (-uy, ux);
            let point = |s: f32| {
                // Sóng nhỏ dần về 0 ở hai đầu để đầu neo và pet vẫn khớp.
                let taper = (s / 16.0).min((len - s) / 16.0).clamp(0.0, 1.0);
                let off = amp * taper * (std::f32::consts::TAU * s / wl).sin();
                (ax + ux * s + nx * off, ay + uy * s + ny * off)
            };
            let mut prev = point(0.0);
            let mut s = 0.0;
            while s < len {
                s = (s + 2.0).min(len);
                let cur = point(s);
                f(prev.0, prev.1, cur.0, cur.1);
                prev = cur;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(shape: WebShape, t: f32) -> Vec<(f32, f32, f32, f32)> {
        let mut v = Vec::new();
        for_each_segment((10.0, 10.0), (110.0, 10.0), shape, t, |a, b, c, d| v.push((a, b, c, d)));
        v
    }

    #[test]
    fn solid_is_one_straight_segment() {
        assert_eq!(collect(WebShape::Solid, 2.0), vec![(10.0, 10.0, 110.0, 10.0)]);
    }

    #[test]
    fn dashed_has_gaps_and_stays_inside() {
        let segs = collect(WebShape::Dashed, 2.0);
        assert!(segs.len() > 3);
        let covered: f32 = segs.iter().map(|s| (s.2 - s.0).hypot(s.3 - s.1)).sum();
        assert!(covered < 100.0 * 0.9, "phải có khoảng trống, phủ {covered}");
        assert!(segs.iter().all(|s| s.0 >= 10.0 - 0.01 && s.2 <= 110.0 + 0.01));
    }

    #[test]
    fn dotted_makes_zero_length_dots() {
        let segs = collect(WebShape::Dotted, 2.0);
        assert!(segs.len() > 10);
        assert!(segs.iter().all(|s| s.0 == s.2 && s.1 == s.3));
    }

    #[test]
    fn wavy_keeps_both_ends_on_the_line_and_oscillates() {
        let segs = collect(WebShape::Wavy, 2.0);
        let first = segs.first().unwrap();
        let last = segs.last().unwrap();
        assert!((first.0 - 10.0).abs() < 1e-3 && (first.1 - 10.0).abs() < 1e-3);
        assert!((last.2 - 110.0).abs() < 1e-3 && (last.3 - 10.0).abs() < 1e-3);
        let max_off = segs.iter().map(|s| (s.3 - 10.0).abs()).fold(0.0_f32, f32::max);
        assert!(max_off > 1.0 && max_off <= wave_amp(2.0) + 0.01, "lệch {max_off}");
    }

    #[test]
    fn zero_length_line_draws_a_dot() {
        let mut n = 0;
        for_each_segment((5.0, 5.0), (5.0, 5.0), WebShape::Wavy, 2.0, |_, _, _, _| n += 1);
        assert_eq!(n, 1);
    }

    #[test]
    fn hex_parsing_and_normalising() {
        assert_eq!(parse_hex("#FF5078"), Some([255, 80, 120]));
        assert_eq!(parse_hex("ff5078"), None);
        assert_eq!(parse_hex("#ff50"), None);
        assert_eq!(parse_hex("#gg5078"), None);
        assert_eq!(normalize_hex("#AbCdEf"), "#abcdef");
        assert_eq!(normalize_hex("rác"), COLOR_DEFAULT);
    }

    #[test]
    fn paint_clamps_and_pad_grows_with_wave() {
        let p = WebPaint::new("#000000", 99.0, 0.0, WebShape::Solid);
        assert_eq!(p.thickness, THICKNESS_MAX as f32);
        assert_eq!(p.opacity, OPACITY_MIN as f32);
        let wavy = WebPaint::new("#000000", 6.0, 1.0, WebShape::Wavy);
        assert!(wavy.pad() > p.pad());
        assert!(wavy.pad() <= MAX_PAD);
    }

    #[test]
    fn paint_serialises_color_as_hex() {
        let json = serde_json::to_string(&WebPaint::new("#ff5078", 2.0, 1.0, WebShape::Dashed)).unwrap();
        assert!(json.contains("\"color\":\"#ff5078\""), "{json}");
        assert!(json.contains("\"shape\":\"dashed\""), "{json}");
    }
}
