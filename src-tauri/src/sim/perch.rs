//! Đáp lên mép trên của cửa sổ đang mở (như đứng trên một cái kệ).
//!
//! - `Rect` / `Platform` / `visible_segments` / `find_landing` / `revalidate`: logic thuần,
//!   không phụ thuộc Windows nên test được bằng `cargo test perch`.
//! - `impl Sim`: nối logic đó vào mô phỏng (rơi → đáp, đi trên kệ, rơi xuống khi cửa sổ biến mất).
//!
//! Quy ước: mọi toạ độ là logical px, cùng hệ với `Body` (y hướng xuống). Kệ là MỘT CHIỀU: chỉ
//! đáp khi pet đang rơi từ phía trên xuống; ở dưới mép thì đi xuyên qua như cũ.

use crate::sim::physics::{Body, Bounds, Surface, SurfaceMode};
use crate::sim::Sim;
use crate::sim::window_scan;
use std::time::{Duration, Instant};

/// Khung cửa sổ (logical px), `hwnd` để nhận ra cùng một cửa sổ ở lần quét sau.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub(crate) hwnd: isize,
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
}

/// Một đoạn mép trên cửa sổ mà pet đứng được (đoạn không bị cửa sổ nào ở trên che).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Platform {
    pub(crate) hwnd: isize,
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) top: f64,
}

/// Mép kệ phải cách sàn thật ít nhất chừng này (px) mới tính là "kệ".
const MIN_CLEARANCE: f64 = 24.0;
/// Cho phép lệch chừng này (px) khi so mép/so cửa sổ giữa hai lần quét.
const TOLERANCE: f64 = 2.0;

fn subtract(seg: (f64, f64), cover: (f64, f64)) -> Vec<(f64, f64)> {
    let (l, r) = seg;
    let (cl, cr) = cover;
    if cr <= l || cl >= r {
        return vec![seg];
    }
    let mut out = Vec::new();
    if cl > l {
        out.push((l, cl));
    }
    if cr < r {
        out.push((cr, r));
    }
    out
}

/// Phần mép trên của `rect` không bị các cửa sổ nằm trên nó (`above`) che.
pub(crate) fn visible_segments(rect: &Rect, above: &[Rect]) -> Vec<(f64, f64)> {
    let mut segs = vec![(rect.left, rect.right)];
    for a in above {
        // `a` che đường ngang y = rect.top khi đường đó nằm trong chiều cao của `a`
        if a.top <= rect.top && rect.top < a.bottom {
            segs = segs.into_iter().flat_map(|s| subtract(s, (a.left, a.right))).collect();
        }
    }
    segs
}

/// `rects` xếp từ cửa sổ trên cùng xuống dưới cùng (thứ tự của EnumWindows).
pub(crate) fn platforms_from_rects(rects: &[Rect], min_width: f64) -> Vec<Platform> {
    let mut out = Vec::new();
    for (i, r) in rects.iter().enumerate() {
        for (l, rr) in visible_segments(r, &rects[..i]) {
            if rr - l >= min_width {
                out.push(Platform { hwnd: r.hwnd, left: l, right: rr, top: r.top });
            }
        }
    }
    out
}

/// Tâm pet vừa đi từ `prev` tới `next` (góc trên-trái của cửa sổ pet): có cắt xuống qua mép nào không?
/// Trả về kệ (mép cao nhất trong số các mép bị cắt) và x đáp (đã kẹp cho pet nằm trọn trên kệ).
pub(crate) fn find_landing(
    platforms: &[Platform],
    prev: (f64, f64),
    next: (f64, f64),
    pw: f64,
    ph: f64,
    b: &Bounds,
) -> Option<(Platform, f64)> {
    let mut best: Option<(Platform, f64)> = None;
    for p in platforms {
        let y = p.top - ph; // y của pet khi đứng trên kệ
        if y < b.min_y || y > b.floor_y - MIN_CLEARANCE {
            continue;
        }
        if prev.1 > y + 0.5 || next.1 < y {
            continue; // đã ở dưới mép (một chiều) / chưa tới mép
        }
        let cx = next.0 + pw / 2.0;
        if cx < p.left || cx > p.right {
            continue;
        }
        let x = next.0.clamp(p.left, (p.right - pw).max(p.left)).clamp(b.min_x, b.max_x);
        if best.map_or(true, |(q, _)| p.top < q.top) {
            best = Some((*p, x));
        }
    }
    best
}

/// Kệ cũ còn dùng được không? Cùng cửa sổ, mép không dời, tâm pet vẫn nằm trên một đoạn nhìn thấy.
/// Trả về đoạn mới (có thể đổi `left`/`right`), hoặc `None` nếu phải rơi xuống.
pub(crate) fn revalidate(old: &Platform, fresh: &[Platform], pet_x: f64, pw: f64) -> Option<Platform> {
    let cx = pet_x + pw / 2.0;
    fresh
        .iter()
        .find(|p| {
            p.hwnd == old.hwnd
                && (p.top - old.top).abs() <= TOLERANCE
                && cx >= p.left - TOLERANCE
                && cx <= p.right + TOLERANCE
        })
        .copied()
}

/// Giới hạn đi lại khi đứng trên kệ: chỉ trong phạm vi kệ, sàn là mép cửa sổ.
pub(crate) fn platform_bounds(p: &Platform, pw: f64, ph: f64, base: &Bounds) -> Bounds {
    let min_x = p.left.max(base.min_x);
    let max_x = (p.right - pw).min(base.max_x).max(min_x);
    Bounds { min_x, max_x, min_y: base.min_y, floor_y: p.top - ph }
}

impl Sim {
    /// Giới hạn đang áp dụng: sàn thật, hoặc mép cửa sổ đang đứng.
    pub(crate) fn effective_bounds(&self) -> Option<Bounds> {
        let geo = self.geo?;
        let base = geo.bounds(&self.insets);
        Some(match self.platform {
            Some(p) => platform_bounds(&p, geo.pw, geo.ph, &base),
            None => base,
        })
    }

    /// Quét lại danh sách cửa sổ nếu bản cũ đã quá `max_age`.
    fn refresh_platforms(&mut self, now: Instant, max_age: Duration) {
        let Some(geo) = self.geo else { return };
        if self.platforms_at.map_or(false, |t| now.duration_since(t) < max_age) {
            return;
        }
        self.platforms = window_scan::scan(geo.scale, geo.pw * 2.0);
        self.platforms_at = Some(now);
    }

    /// Gọi ngay sau một bước vật lý: nếu pet vừa rơi cắt qua mép trên một cửa sổ thì đáp lên đó.
    pub(crate) fn try_land_on_window(&mut self, prev: (f64, f64), now: Instant) -> bool {
        if !self.window_perch || self.body.settled || self.body.vy <= 0.0 {
            return false;
        }
        let Some(geo) = self.geo else { return false };
        // đang rơi nên quét thường (100ms/lần) — chỉ tốn khi pet đang bay
        self.refresh_platforms(now, Duration::from_millis(100));
        let base = geo.bounds(&self.insets);
        let next = (self.body.x, self.body.y);
        let Some((p, x)) = find_landing(&self.platforms, prev, next, geo.pw, geo.ph, &base) else {
            return false;
        };
        self.body = Body {
            x,
            y: p.top - geo.ph,
            vx: 0.0,
            vy: 0.0,
            settled: true,
            surface: (self.cfg.surface_mode == SurfaceMode::Stick).then_some(Surface::Floor),
        };
        self.platform = Some(p);
        true
    }

    /// Đang đứng trên kệ: 5 lần/giây kiểm tra cửa sổ còn đó không. Mất (đóng, thu nhỏ, kéo đi, bị che)
    /// thì rơi xuống. Trả về animation cần đổi (rơi = "roll").
    pub(crate) fn check_perch(&mut self, now: Instant) -> Option<&'static str> {
        let p = self.platform?;
        if now.duration_since(self.perch_checked_at) < Duration::from_millis(250) {
            return None;
        }
        self.perch_checked_at = now;
        let geo = self.geo?;
        // Quét ĐẦY ĐỦ (liệt kê mọi cửa sổ, biết cả đoạn bị che) tốn nhiều, nên chỉ 2 giây/lần.
        // Các lần còn lại chỉ hỏi riêng cửa sổ đang đứng (rẻ hơn hàng chục lần).
        let full = now.duration_since(self.perch_scanned_at) >= Duration::from_secs(2);
        let fresh: Vec<Platform> = if !self.window_perch {
            Vec::new()
        } else if full {
            self.perch_scanned_at = now;
            window_scan::scan(geo.scale, geo.pw * 2.0)
        } else {
            window_scan::window_top(p.hwnd, geo.scale).into_iter().collect()
        };
        if let Some(mut np) = revalidate(&p, &fresh, self.body.x, geo.pw) {
            if !full {
                // lần kiểm tra nhanh không biết đoạn bị che → giữ phần giao với đoạn cũ
                np.left = np.left.max(p.left);
                np.right = np.right.min(p.right);
            }
            self.platform = Some(np);
            return None;
        }
        self.platform = None;
        self.body = Body::at(self.body.x, self.body.y, 0.0, 0.0);
        self.walk_dir = 0.0;
        self.active = true;
        self.last_tick = now;
        Some("roll")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(hwnd: isize, l: f64, t: f64, r: f64, b: f64) -> Rect {
        Rect { hwnd, left: l, top: t, right: r, bottom: b }
    }
    fn plat(hwnd: isize, l: f64, r: f64, t: f64) -> Platform {
        Platform { hwnd, left: l, right: r, top: t }
    }
    fn bounds() -> Bounds {
        Bounds { min_x: 0.0, max_x: 1400.0, min_y: 0.0, floor_y: 760.0 }
    }

    #[test]
    fn top_edge_is_split_by_windows_above() {
        let back = rect(2, 100.0, 300.0, 900.0, 700.0);
        let front = rect(1, 400.0, 250.0, 600.0, 500.0); // che đoạn 400..600 của mép y=300
        assert_eq!(visible_segments(&back, &[front]), vec![(100.0, 400.0), (600.0, 900.0)]);
        // cửa sổ phía trên nhưng bắt đầu thấp hơn mép → không che
        let low = rect(3, 400.0, 350.0, 600.0, 500.0);
        assert_eq!(visible_segments(&back, &[low]), vec![(100.0, 900.0)]);
    }

    #[test]
    fn narrow_segments_are_dropped() {
        let rects = [rect(1, 400.0, 250.0, 460.0, 500.0), rect(2, 100.0, 300.0, 900.0, 700.0)];
        let p = platforms_from_rects(&rects, 80.0);
        // mép cửa sổ 1 (60px) quá hẹp; mép cửa sổ 2 còn 2 đoạn, đoạn trái 100..400 và phải 460..900
        assert!(p.iter().all(|x| x.hwnd == 2));
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn lands_when_falling_across_the_edge_and_never_from_below() {
        let p = [plat(1, 200.0, 800.0, 400.0)];
        let (pw, ph) = (40.0, 40.0); // pet đứng trên kệ ở y = 360
        // rơi từ y=340 xuống y=380, tâm x=300 nằm trên kệ → đáp
        let hit = find_landing(&p, (290.0, 340.0), (290.0, 380.0), pw, ph, &bounds()).unwrap();
        assert_eq!(hit.0, p[0]);
        // vừa ở dưới mép (y=370 > 360) rồi đi xuống nữa → không đáp (kệ một chiều)
        assert!(find_landing(&p, (290.0, 370.0), (290.0, 390.0), pw, ph, &bounds()).is_none());
        // rơi ngoài phạm vi ngang của kệ
        assert!(find_landing(&p, (900.0, 340.0), (900.0, 380.0), pw, ph, &bounds()).is_none());
        // chưa tới mép
        assert!(find_landing(&p, (290.0, 300.0), (290.0, 330.0), pw, ph, &bounds()).is_none());
    }

    #[test]
    fn landing_x_keeps_the_whole_pet_on_the_ledge() {
        let p = [plat(1, 200.0, 800.0, 400.0)];
        // tâm x = 205 (sát mép trái) → x đáp bị kẹp về 200
        let (_, x) = find_landing(&p, (185.0, 340.0), (185.0, 380.0), 40.0, 40.0, &bounds()).unwrap();
        assert_eq!(x, 200.0);
        // sát mép phải: tâm = 795 → x đáp = 760 (= right - pw)
        let (_, x) = find_landing(&p, (775.0, 340.0), (775.0, 380.0), 40.0, 40.0, &bounds()).unwrap();
        assert_eq!(x, 760.0);
    }

    #[test]
    fn highest_ledge_wins_and_ledges_near_floor_or_ceiling_are_ignored() {
        let ps = [plat(1, 0.0, 1000.0, 500.0), plat(2, 0.0, 1000.0, 300.0)];
        let (hit, _) = find_landing(&ps, (100.0, 200.0), (100.0, 600.0), 40.0, 40.0, &bounds()).unwrap();
        assert_eq!(hit.hwnd, 2); // rơi cắt qua cả hai → gặp mép cao hơn trước
        // mép gần sàn thật (floor_y = 760 → y đứng = 745 > 760 - 24) → bỏ
        let near_floor = [plat(3, 0.0, 1000.0, 785.0)];
        assert!(find_landing(&near_floor, (100.0, 700.0), (100.0, 760.0), 40.0, 40.0, &bounds()).is_none());
        // mép sát trần (y đứng < min_y) → bỏ
        let near_ceiling = [plat(4, 0.0, 1000.0, 20.0)];
        assert!(find_landing(&near_ceiling, (100.0, -50.0), (100.0, 10.0), 40.0, 40.0, &bounds()).is_none());
    }

    #[test]
    fn revalidate_follows_the_same_window_only() {
        let old = plat(1, 200.0, 800.0, 400.0);
        let same = [plat(1, 150.0, 700.0, 401.0)];
        assert_eq!(revalidate(&old, &same, 300.0, 40.0), Some(same[0]));
        // cửa sổ bị kéo lên/xuống nhiều → coi như mất
        assert!(revalidate(&old, &[plat(1, 200.0, 800.0, 450.0)], 300.0, 40.0).is_none());
        // cửa sổ khác
        assert!(revalidate(&old, &[plat(9, 200.0, 800.0, 400.0)], 300.0, 40.0).is_none());
        // đã đóng
        assert!(revalidate(&old, &[], 300.0, 40.0).is_none());
        // tâm pet không còn nằm trên đoạn nhìn thấy
        assert!(revalidate(&old, &[plat(1, 500.0, 800.0, 400.0)], 300.0, 40.0).is_none());
    }

    #[test]
    fn platform_bounds_confine_walking_to_the_ledge() {
        let b = platform_bounds(&plat(1, 200.0, 800.0, 400.0), 40.0, 40.0, &bounds());
        assert_eq!((b.min_x, b.max_x, b.floor_y), (200.0, 760.0, 360.0));
    }
}
