use super::*;
use crate::sim::geometry::Geo;
use crate::sim::physics::{Body, Pad, Surface, SurfaceMode};

fn sim(mode: SurfaceMode) -> Sim {
    let mut s = Sim::new(3);
    s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 100.0, ph: 100.0 });
    s.cfg.surface_mode = mode;
    s.set_sprite_pads(Pad { left: 20.0, right: 20.0, top: 30.0 }, Pad { left: 18.0, right: 18.0, top: 28.0 });
    s
}

fn throw(s: &mut Sim, x: f64, y: f64, vx: f64, vy: f64) -> Vec<(f64, f64)> {
    let b = s.bounds().unwrap();
    s.body = Body::at(x, y, vx, vy);
    let now = Instant::now();
    let mut path = Vec::new();
    for i in 0..400 {
        step_physics(s, &b, now + Duration::from_millis(16 * i), 0.016, &mut TickEvents::default());
        path.push((s.body.x, s.body.y));
        if s.body.settled {
            break;
        }
    }
    path
}

#[test]
fn thrown_pet_touches_the_wall_with_its_picture_not_with_its_empty_window() {
    let mut s = sim(SurfaceMode::Bounce);
    let b = s.bounds().unwrap();
    let path = throw(&mut s, 300.0, 200.0, -1500.0, 0.0);
    let min_x = path.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    assert!(min_x < b.min_x - 10.0, "cửa sổ phải lấn ra ngoài màn hình để hình chạm mép (x nhỏ nhất = {min_x})");
    assert!(min_x >= b.min_x - 18.0 - 1e-6, "nhưng không lấn quá khe trong suốt (18px), x nhỏ nhất = {min_x}");
}

#[test]
fn sticking_to_a_wall_or_the_ceiling_snaps_the_window_flush_with_the_edge() {
    for (x, y, vx, vy, surface) in [
        (300.0, 200.0, -1500.0, 0.0, Surface::Left),
        (700.0, 200.0, 1500.0, 0.0, Surface::Right),
        (400.0, 200.0, 0.0, -2500.0, Surface::Ceiling),
    ] {
        let mut s = sim(SurfaceMode::Stick);
        let b = s.bounds().unwrap();
        let path = throw(&mut s, x, y, vx, vy);
        assert!(s.body.settled && s.body.surface == Some(surface), "{surface:?}: phải dính, đang {:?}", s.body.surface);
        let beyond = path.iter().any(|p| p.0 < b.min_x - 1.0 || p.0 > b.max_x + 1.0 || p.1 < b.min_y - 1.0);
        assert!(beyond || path.len() < 3, "{surface:?}: va chạm tính theo hình (vùng nới ra ngoài)");
        assert!(s.body.x >= b.min_x && s.body.x <= b.max_x && s.body.y >= b.min_y, "{surface:?}: dính xong cửa sổ phải sát mép thật, ({}, {})", s.body.x, s.body.y);
        let edge = match surface {
            Surface::Left => s.body.x == b.min_x,
            Surface::Right => s.body.x == b.max_x,
            _ => s.body.y == b.min_y,
        };
        assert!(edge, "{surface:?}: cửa sổ phải đúng sát mép, đang ở ({}, {})", s.body.x, s.body.y);
    }
}

#[test]
fn a_pet_near_a_wall_does_not_stick_until_its_picture_reaches_it() {
    // cửa sổ đã chạm mép (x = min_x) nhưng hình còn cách tường 18px → chưa dính, vẫn bay tiếp
    let mut s = sim(SurfaceMode::Stick);
    let b = s.bounds().unwrap();
    s.body = Body::at(b.min_x + 2.0, 200.0, -100.0, 0.0);
    step_physics(&mut s, &b, Instant::now(), 0.016, &mut TickEvents::default());
    assert!(!s.body.settled, "chưa chạm bằng hình thì chưa được dính (x = {})", s.body.x);
}

#[test]
fn floor_has_no_gap() {
    let mut s = sim(SurfaceMode::Stick);
    let b = s.bounds().unwrap();
    throw(&mut s, 400.0, 100.0, 0.0, 0.0);
    assert!(s.body.settled && (s.body.y - b.floor_y).abs() < 1e-9, "sàn không có khe nên rơi xuống đúng sàn");
}
