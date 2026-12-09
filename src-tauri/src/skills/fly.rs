//! Bay: nhân vật rời mặt đang bám, bay theo một vòng cung nhẹ sang một mặt KHÁC (sàn / tường trái /
//! tường phải / trần) rồi đáp xuống đó. Chọn điểm xuất phát (chỗ đang đứng), chọn điểm đến, rồi uốn một
//! đường cong bậc hai nối hai điểm, cong lên hoặc cong xuống ngẫu nhiên.
//!
//! File này chỉ có phần thuần (hình học + hướng sprite) để test độc lập; phần nối vào `Sim` ở `sim/flight.rs`.
//!
//! **Hướng sprite theo đúng đường cong:** mỗi tick, hướng bay (tiếp tuyến của đường cong) được đổi thành góc
//! xoay của sprite (`pose`), nên nhân vật uốn theo vòng cung chứ không trượt cứng đờ.

use crate::common::config::*;
use crate::sim::physics::{Bounds, Surface};
use serde::Serialize;
use std::time::Instant;

/// Một chuyến bay: đường cong Bézier bậc hai `p0 → p1 → p2` (vị trí = góc trên-trái cửa sổ pet, logical px).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flight {
    pub(crate) p0: (f64, f64),
    /// điểm điều khiển: kéo đường bay cong lên hoặc xuống
    pub(crate) p1: (f64, f64),
    pub(crate) p2: (f64, f64),
    /// mặt sẽ đáp xuống
    pub(crate) to: Surface,
    /// hướng nhìn trên MÀN HÌNH (+1 phải / -1 trái), cố định cả chuyến để ảnh không lật giữa trời
    pub(crate) dir: f64,
    pub(crate) started_at: Instant,
    /// thời gian cả chuyến (giây)
    pub(crate) duration: f64,
}

/// Góc xoay gửi cho frontend (độ, theo chiều kim đồng hồ). Frontend chọn `side` (ảnh nhìn nghiêng: mũi hướng
/// theo đường bay) hoặc `lean` (ảnh chính diện: chỉ nghiêng nhẹ theo hướng bay) tùy góc nhìn của model.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct FlyPose {
    pub(crate) side: f64,
    pub(crate) lean: f64,
    /// hướng nhìn trên màn hình (±1) để lật ảnh
    pub(crate) dir: f64,
}

/// Làm mượt: cất cánh và hạ cánh nhẹ nhàng (tốc độ 0 ở hai đầu), giữa chuyến bay nhanh nhất.
pub(crate) fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Flight {
    /// Vị trí tại tham số đường cong `s` ∈ [0, 1].
    pub(crate) fn point(&self, s: f64) -> (f64, f64) {
        let (a, b, c) = ((1.0 - s) * (1.0 - s), 2.0 * (1.0 - s) * s, s * s);
        (
            a * self.p0.0 + b * self.p1.0 + c * self.p2.0,
            a * self.p0.1 + b * self.p1.1 + c * self.p2.1,
        )
    }

    /// Hướng bay (tiếp tuyến, chưa chuẩn hoá) tại `s`; suy biến thì lấy hướng dây cung.
    pub(crate) fn heading(&self, s: f64) -> (f64, f64) {
        let h = (
            2.0 * (1.0 - s) * (self.p1.0 - self.p0.0) + 2.0 * s * (self.p2.0 - self.p1.0),
            2.0 * (1.0 - s) * (self.p1.1 - self.p0.1) + 2.0 * s * (self.p2.1 - self.p1.1),
        );
        if h.0.hypot(h.1) < 1e-9 {
            (self.p2.0 - self.p0.0, self.p2.1 - self.p0.1)
        } else {
            h
        }
    }

    /// Tiến độ `t` ∈ [0, 1] (theo thời gian) → (vị trí, góc xoay sprite).
    pub(crate) fn at(&self, t: f64) -> ((f64, f64), FlyPose) {
        let s = ease(t);
        let h = self.heading(s);
        (self.point(s), pose(self.dir, h.0, h.1))
    }
}

/// Góc xoay sprite từ hướng bay `(hx, hy)` (trục y hướng xuống) khi nhân vật nhìn về `dir` (±1 trên màn hình).
/// - `side`: mũi nhân vật chỉ đúng hướng bay. Ảnh nhìn trái đã được frontend lật thành nhìn phải trước khi xoay
///   nên với `dir < 0` công thức đối xứng qua trục dọc.
/// - `lean`: ảnh chính diện không có "mũi": chỉ nghiêng về phía đang bay ngang, tối đa `FLY_LEAN_DEG`.
pub(crate) fn pose(dir: f64, hx: f64, hy: f64) -> FlyPose {
    let len = hx.hypot(hy);
    let side = if dir >= 0.0 { hy.atan2(hx) } else { (-hy).atan2(-hx) }.to_degrees();
    let lean = if len < 1e-9 { 0.0 } else { FLY_LEAN_DEG * (hx / len).clamp(-1.0, 1.0) };
    FlyPose { side, lean, dir: if dir >= 0.0 { 1.0 } else { -1.0 } }
}

/// Điểm (góc trên-trái cửa sổ) nằm ở vị trí `along` ∈ [0, 1] dọc mặt `surface`.
fn surface_point(b: &Bounds, surface: Surface, along: f64) -> (f64, f64) {
    let along = along.clamp(0.0, 1.0);
    match surface {
        Surface::Floor => (b.min_x + (b.max_x - b.min_x) * along, b.floor_y),
        Surface::Ceiling => (b.min_x + (b.max_x - b.min_x) * along, b.min_y),
        Surface::Left => (b.min_x, b.min_y + (b.floor_y - b.min_y) * along),
        Surface::Right => (b.max_x, b.min_y + (b.floor_y - b.min_y) * along),
    }
}

fn inside(b: &Bounds, p: (f64, f64)) -> bool {
    p.0 >= b.min_x && p.0 <= b.max_x && p.1 >= b.min_y && p.1 <= b.floor_y
}

/// Lên kế hoạch một chuyến bay từ `pos` (đang bám mặt `from`) sang một mặt khác. `r` = 4 số ngẫu nhiên [0, 1):
/// chọn mặt đến, chọn điểm trên mặt đó, chọn cong lên/xuống, chọn độ cong. `None` nếu chuyến này quá ngắn
/// (điểm đến sát góc) hoặc vùng hoạt động quá nhỏ: gọi lại với số ngẫu nhiên khác.
///
/// Đường cong nằm trong bao lồi của ba điểm p0, p1, p2 nên chỉ cần điểm điều khiển ở trong vùng hoạt động là
/// cả chuyến bay không ra ngoài; nếu bên cong đã chọn bị tràn thì thử bên kia, rồi cong ít hơn, cuối cùng là bay thẳng.
pub(crate) fn plan_flight(
    b: &Bounds,
    from: Surface,
    pos: (f64, f64),
    pw: f64,
    r: [f64; 4],
    now: Instant,
) -> Option<Flight> {
    let (w, h) = (b.max_x - b.min_x, b.floor_y - b.min_y);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let others: Vec<Surface> =
        [Surface::Floor, Surface::Left, Surface::Right, Surface::Ceiling].into_iter().filter(|s| *s != from).collect();
    let to = others[((r[0] * others.len() as f64) as usize).min(others.len() - 1)];
    let p0 = pos;
    let p2 = surface_point(b, to, r[1]);

    let (dx, dy) = (p2.0 - p0.0, p2.1 - p0.1);
    let chord = dx.hypot(dy);
    if chord < FLY_MIN_CHORD_FRACTION * w.min(h) {
        return None;
    }
    // pháp tuyến đơn vị của dây cung; r[2] chọn bên cong, r[3] chọn độ cong
    let n = (-dy / chord, dx / chord);
    let side = if r[2] < 0.5 { 1.0 } else { -1.0 };
    let bow = chord * (FLY_BOW_MIN + r[3].clamp(0.0, 1.0) * (FLY_BOW_MAX - FLY_BOW_MIN));
    let mid = ((p0.0 + p2.0) / 2.0, (p0.1 + p2.1) / 2.0);
    let ctrl_for = |k: f64| (mid.0 + n.0 * k, mid.1 + n.1 * k);
    let p1 = [side * bow, -side * bow, side * bow * 0.5, -side * bow * 0.5]
        .into_iter()
        .map(ctrl_for)
        .find(|p| inside(b, *p))
        .unwrap_or(mid); // không bên nào lọt: bay thẳng (vẫn đúng yêu cầu rời mặt này sang mặt khác)

    // hướng nhìn cố định: theo hướng ngang của cả chuyến; chuyến gần thẳng đứng thì theo bên cong ban đầu
    let dir = if dx.abs() >= 0.08 * chord {
        dx.signum()
    } else if (p1.0 - p0.0).abs() > 1e-9 {
        (p1.0 - p0.0).signum()
    } else {
        1.0
    };

    // chiều dài cung ≈ dây cung × (1 + 8/3 · (độ vồng / dây cung)²), độ vồng của Bézier bậc hai = nửa lệch điểm điều khiển
    let sag = ((p1.0 - mid.0).hypot(p1.1 - mid.1)) / 2.0;
    let arc = chord * (1.0 + 8.0 / 3.0 * (sag / chord).powi(2));
    let duration = (arc / (pw.max(1.0) * FLY_SPEED_PER_SIZE)).clamp(FLY_MIN_S, FLY_MAX_S);

    Some(Flight { p0, p1, p2, to, dir, started_at: now, duration })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> Bounds {
        Bounds { min_x: 0.0, max_x: 960.0, min_y: 0.0, floor_y: 560.0 }
    }

    /// Lưới số ngẫu nhiên đều tay để quét nhiều trường hợp mà không cần thư viện random.
    fn grid() -> Vec<[f64; 4]> {
        let v = [0.02, 0.2, 0.37, 0.5, 0.63, 0.8, 0.98];
        let mut out = Vec::new();
        for a in v {
            for b in v {
                for c in [0.1, 0.9] {
                    for d in [0.0, 0.5, 1.0] {
                        out.push([a, b, c, d]);
                    }
                }
            }
        }
        out
    }

    const SURFACES: [Surface; 4] = [Surface::Floor, Surface::Left, Surface::Right, Surface::Ceiling];

    fn start_on(s: Surface, along: f64) -> (f64, f64) {
        surface_point(&bounds(), s, along)
    }

    #[test]
    fn ease_is_smooth_monotonic_and_pinned_at_the_ends() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert_eq!(ease(-3.0), 0.0);
        assert_eq!(ease(9.0), 1.0);
        let mut prev = 0.0;
        for i in 1..=100 {
            let v = ease(i as f64 / 100.0);
            assert!(v >= prev, "phải tăng dần");
            prev = v;
        }
        // cất/hạ cánh nhẹ: sát hai đầu tiến độ rất chậm
        assert!(ease(0.05) < 0.05 && ease(0.95) > 0.95);
    }

    #[test]
    fn never_lands_on_the_surface_it_took_off_from() {
        let b = bounds();
        let now = Instant::now();
        let mut planned = 0;
        for from in SURFACES {
            for along in [0.1, 0.5, 0.9] {
                for r in grid() {
                    if let Some(f) = plan_flight(&b, from, start_on(from, along), 40.0, r, now) {
                        planned += 1;
                        assert_ne!(f.to, from, "phải sang cạnh KHÁC");
                    }
                }
            }
        }
        assert!(planned > 500, "kế hoạch phải ra được thường xuyên, chỉ có {planned}");
    }

    #[test]
    fn flight_is_long_enough_and_never_leaves_the_play_area() {
        let b = bounds();
        let now = Instant::now();
        let min_chord = FLY_MIN_CHORD_FRACTION * 560.0;
        for from in SURFACES {
            for along in [0.0, 0.3, 0.5, 1.0] {
                let p0 = start_on(from, along);
                for r in grid() {
                    let Some(f) = plan_flight(&b, from, p0, 60.0, r, now) else { continue };
                    let chord = (f.p2.0 - f.p0.0).hypot(f.p2.1 - f.p0.1);
                    assert!(chord >= min_chord - 1e-9);
                    assert!(inside(&b, f.p1), "điểm điều khiển phải trong vùng hoạt động: {:?}", f.p1);
                    for i in 0..=200 {
                        let p = f.point(ease(i as f64 / 200.0));
                        assert!(
                            p.0 >= -1e-9 && p.0 <= 960.0 + 1e-9 && p.1 >= -1e-9 && p.1 <= 560.0 + 1e-9,
                            "ra ngoài màn hình tại {p:?}"
                        );
                    }
                    assert!(f.duration >= FLY_MIN_S && f.duration <= FLY_MAX_S);
                }
            }
        }
    }

    #[test]
    fn path_starts_and_ends_exactly_on_the_chosen_points() {
        let b = bounds();
        let p0 = start_on(Surface::Floor, 0.2);
        let f = plan_flight(&b, Surface::Floor, p0, 40.0, [0.99, 0.5, 0.1, 0.5], Instant::now()).unwrap();
        assert_eq!(f.to, Surface::Ceiling);
        let (a, _) = f.at(0.0);
        let (z, _) = f.at(1.0);
        assert!((a.0 - p0.0).abs() < 1e-9 && (a.1 - p0.1).abs() < 1e-9);
        let end = surface_point(&b, Surface::Ceiling, 0.5);
        assert!((z.0 - end.0).abs() < 1e-9 && (z.1 - end.1).abs() < 1e-9);
    }

    #[test]
    fn the_path_really_bows_to_either_side() {
        let b = bounds();
        let p0 = start_on(Surface::Floor, 0.1); // (96, 560)
        let mut sides = [false, false];
        for r2 in [0.1, 0.9] {
            // đích: tường phải giữa chừng (r[0] chọn Right trong danh sách [Left, Right, Ceiling] → 0.4 → Right)
            let f = plan_flight(&b, Surface::Floor, p0, 40.0, [0.4, 0.2, r2, 1.0], Instant::now()).unwrap();
            assert_eq!(f.to, Surface::Right);
            let (dx, dy) = (f.p2.0 - f.p0.0, f.p2.1 - f.p0.1);
            let chord = dx.hypot(dy);
            // độ lệch có dấu của điểm điều khiển so với dây cung
            let off = ((f.p1.0 - f.p0.0) * -dy + (f.p1.1 - f.p0.1) * dx) / chord;
            assert!(off.abs() > 0.05 * chord, "phải cong rõ: {off}");
            assert!(off.abs() < 0.5 * chord, "chỉ cong nhẹ: {off}");
            sides[(off > 0.0) as usize] = true;
        }
        assert_eq!(sides, [true, true], "cả cong lên lẫn cong xuống đều phải xuất hiện");
    }

    #[test]
    fn heading_follows_the_curve_tangent() {
        let f = Flight {
            p0: (0.0, 500.0),
            p1: (300.0, 100.0),
            p2: (600.0, 400.0),
            to: Surface::Right,
            dir: 1.0,
            started_at: Instant::now(),
            duration: 2.0,
        };
        // đầu chuyến hướng theo p0→p1, cuối chuyến hướng theo p1→p2
        let h0 = f.heading(0.0);
        let h1 = f.heading(1.0);
        assert!((h0.0 / h0.1 - 300.0 / -400.0).abs() < 1e-9);
        assert!((h1.0 / h1.1 - 300.0 / 300.0).abs() < 1e-9);
        // hướng bay đổi LIÊN TỤC dọc đường bay (không giật cục): góc giữa hai mẫu kề nhau rất nhỏ
        let mut prev = f.at(0.0).1.side;
        for i in 1..=400 {
            let cur = f.at(i as f64 / 400.0).1.side;
            assert!((cur - prev).abs() < 3.0, "góc nhảy {prev} → {cur} tại {i}/400");
            prev = cur;
        }
        // bay lên rồi xuống: đầu chuyến mũi hướng lên, cuối chuyến mũi hướng xuống
        assert!(f.at(0.0).1.side < -30.0);
        assert!(f.at(1.0).1.side > 30.0);
    }

    #[test]
    fn pose_points_the_nose_along_the_flight_for_both_facings() {
        // nhìn phải, bay chéo lên phải (y màn hình giảm): ngẩng mũi lên = góc âm (ngược chiều kim đồng hồ)
        let p = pose(1.0, 1.0, -1.0);
        assert!((p.side + 45.0).abs() < 1e-9 && p.dir == 1.0);
        // nhìn trái, bay chéo lên trái: đối xứng → góc dương (mũi trái ngẩng lên khi xoay thuận chiều kim đồng hồ)
        let p = pose(-1.0, -1.0, -1.0);
        assert!((p.side - 45.0).abs() < 1e-9 && p.dir == -1.0);
        // bay ngang: không nghiêng
        assert!(pose(1.0, 1.0, 0.0).side.abs() < 1e-9);
        assert!(pose(-1.0, -1.0, 0.0).side.abs() < 1e-9);
        // bay thẳng lên: mũi chỉ lên ở cả hai hướng nhìn
        assert!((pose(1.0, 0.0, -1.0).side + 90.0).abs() < 1e-9);
        assert!((pose(-1.0, 0.0, -1.0).side - 90.0).abs() < 1e-9);
    }

    #[test]
    fn lean_banks_toward_the_horizontal_direction_of_flight() {
        assert!((pose(1.0, 1.0, 0.0).lean - FLY_LEAN_DEG).abs() < 1e-9);
        assert!((pose(-1.0, -1.0, 0.0).lean + FLY_LEAN_DEG).abs() < 1e-9);
        assert!(pose(1.0, 0.0, -1.0).lean.abs() < 1e-9, "bay thẳng đứng thì không nghiêng");
        assert_eq!(pose(1.0, 0.0, 0.0).lean, 0.0, "vector 0 không được ra NaN");
        // nghiêng không bao giờ vượt giới hạn
        for i in 0..360 {
            let a = (i as f64).to_radians();
            assert!(pose(1.0, a.cos(), a.sin()).lean.abs() <= FLY_LEAN_DEG + 1e-9);
        }
    }

    #[test]
    fn facing_is_fixed_by_the_horizontal_direction_of_the_whole_trip() {
        let b = bounds();
        let now = Instant::now();
        // sàn góc trái → tường phải: bay sang phải
        let f = plan_flight(&b, Surface::Floor, start_on(Surface::Floor, 0.0), 40.0, [0.4, 0.2, 0.1, 0.5], now).unwrap();
        assert_eq!((f.to, f.dir), (Surface::Right, 1.0));
        // sàn góc phải → tường trái: bay sang trái
        let f = plan_flight(&b, Surface::Floor, start_on(Surface::Floor, 1.0), 40.0, [0.0, 0.2, 0.1, 0.5], now).unwrap();
        assert_eq!((f.to, f.dir), (Surface::Left, -1.0));
    }

    #[test]
    fn tiny_or_degenerate_play_area_gives_no_flight() {
        let flat = Bounds { min_x: 0.0, max_x: 500.0, min_y: 10.0, floor_y: 10.0 };
        assert!(plan_flight(&flat, Surface::Floor, (0.0, 10.0), 40.0, [0.5; 4], Instant::now()).is_none());
    }
}
