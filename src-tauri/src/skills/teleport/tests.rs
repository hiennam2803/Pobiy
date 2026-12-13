use super::*;
use std::time::Duration;

fn bounds() -> Bounds {
    Bounds { min_x: 0.0, max_x: 1000.0, min_y: 0.0, floor_y: 600.0 }
}

/// Bộ số ngẫu nhiên tất định để test lặp lại được.
fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

#[test]
fn perimeter_points_always_lie_on_the_boundary_of_the_play_area() {
    let b = bounds();
    let mut r = lcg(7);
    for _ in 0..500 {
        let (x, y, surface) = perimeter_point(&b, r());
        assert!(x >= b.min_x - 1e-9 && x <= b.max_x + 1e-9 && y >= b.min_y - 1e-9 && y <= b.floor_y + 1e-9);
        let on = match surface {
            Surface::Floor => y == b.floor_y,
            Surface::Ceiling => y == b.min_y,
            Surface::Left => x == b.min_x,
            Surface::Right => x == b.max_x,
        };
        assert!(on, "{surface:?} tại ({x}, {y}) không nằm đúng trên cạnh");
    }
}

#[test]
fn perimeter_covers_all_four_edges() {
    let b = bounds();
    let mut seen = std::collections::HashSet::new();
    for i in 0..400 {
        seen.insert(format!("{:?}", perimeter_point(&b, f64::from(i) / 400.0).2));
    }
    assert_eq!(seen.len(), 4, "phải có cả sàn, trần, tường trái và tường phải: {seen:?}");
}

#[test]
fn degenerate_play_area_still_returns_a_point() {
    let b = Bounds { min_x: 5.0, max_x: 5.0, min_y: 9.0, floor_y: 9.0 };
    assert_eq!(perimeter_point(&b, 0.5), (5.0, 9.0, Surface::Floor));
}

#[test]
fn edge_pick_keeps_its_distance_from_the_start() {
    let b = bounds();
    let mut r = lcg(3);
    let from = (500.0, 600.0);
    for _ in 0..200 {
        let (x, y, _) = pick_edge(&b, from, 300.0, &mut r);
        assert!((x - from.0).hypot(y - from.1) >= 300.0 - 1e-6, "điểm ({x}, {y}) quá gần điểm xuất phát");
    }
}

#[test]
fn inside_pick_stays_inside_the_play_area() {
    let b = bounds();
    let mut r = lcg(11);
    for _ in 0..200 {
        let (x, y) = pick_inside(&b, (10.0, 10.0), 200.0, &mut r);
        assert!((b.min_x..=b.max_x).contains(&x) && (b.min_y..=b.floor_y).contains(&y));
    }
}

#[test]
fn cursor_destination_centers_the_pet_on_the_cursor_and_clamps() {
    let b = bounds();
    assert_eq!(top_left_for_center(&b, (500.0, 300.0), 80.0, 60.0), (460.0, 270.0));
    assert_eq!(top_left_for_center(&b, (-50.0, 9999.0), 80.0, 60.0), (b.min_x, b.floor_y));
}

fn flash(at: Instant, to: Option<(f64, f64)>) -> Flash {
    Flash { x: 100.0, y: 100.0, start: at, to }
}

#[test]
fn flash_off_draws_nothing() {
    let t0 = Instant::now();
    assert!(flash_dots(&[flash(t0, Some((300.0, 300.0)))], t0, 0, 80.0).is_empty());
}

#[test]
fn flash_fades_out_and_disappears_after_its_life() {
    let t0 = Instant::now();
    for style in 1..=3 {
        let f = [flash(t0, Some((300.0, 200.0)))];
        let early = flash_dots(&f, t0 + Duration::from_millis(30), style, 80.0);
        let late = flash_dots(&f, t0 + Duration::from_millis(400), style, 80.0);
        let gone = flash_dots(&f, t0 + Duration::from_millis(460), style, 80.0);
        assert!(!early.is_empty(), "kiểu {style}: phải có chấm lúc mới nháy");
        let a = |v: &[(f64, f64, f64, f64)]| v.iter().map(|d| d.3).fold(0.0, f64::max);
        assert!(a(&early) > a(&late), "kiểu {style}: phải mờ dần");
        assert!(gone.is_empty(), "kiểu {style}: hết đời thì không còn chấm");
    }
}

#[test]
fn streak_only_exists_in_streak_style_and_reaches_the_destination() {
    let t0 = Instant::now();
    let f = [flash(t0, Some((400.0, 100.0)))];
    let now = t0 + Duration::from_millis(20);
    let burst = flash_dots(&f, now, 1, 80.0).len();
    let streak = flash_dots(&f, now, 2, 80.0);
    assert!(streak.len() > burst, "kiểu vệt sáng phải có thêm chấm nối A→B");
    assert!(streak.iter().any(|d| (d.0 - 400.0).abs() < 1.0), "vệt phải kéo tới điểm đến");
    assert!(flash_dots(&f, now, 3, 80.0).iter().all(|d| d.0.is_finite() && d.1.is_finite() && d.2 > 0.0));
}

#[test]
fn arrival_flash_without_a_destination_has_no_streak() {
    let t0 = Instant::now();
    let now = t0 + Duration::from_millis(20);
    assert_eq!(flash_dots(&[flash(t0, None)], now, 2, 80.0).len(), flash_dots(&[flash(t0, None)], now, 1, 80.0).len());
}