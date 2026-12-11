use super::*;
use crate::sim::physics::Surface;

fn sim() -> Sim {
    let mut s = Sim::new(1);
    s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 });
    s
}

#[test]
fn place_on_floor_stands_without_falling() {
    let mut s = sim();
    let b = s.bounds().unwrap();
    let surface = s.place_at(300.0, b.floor_y);
    assert_eq!(surface, Some(Surface::Floor));
    assert!(s.body.settled && !s.active);
}

#[test]
fn place_on_wall_and_midair() {
    let mut s = sim();
    let b = s.bounds().unwrap();
    assert_eq!(s.place_at(b.max_x, 200.0), Some(Surface::Right));
    assert!(s.body.settled);
    assert_eq!(s.place_at(300.0, 200.0), None);
    assert!(!s.body.settled && s.active, "lơ lửng thì phải rơi từ đúng chỗ đó");
}

#[test]
fn remember_only_when_resting() {
    let mut s = sim();
    s.body = Body::at(100.0, 100.0, 0.0, 0.0); // đang rơi
    assert!(!s.remember_position());
    s.body.settled = true;
    assert!(s.remember_position());
    assert_eq!(s.last_pos, Some((100.0, 100.0)));
    assert!(!s.remember_position(), "không đổi thì không báo thay đổi");
}

#[test]
fn reappear_keeps_settled_spot() {
    let mut s = sim();
    s.body = Body { x: 200.0, y: 500.0, vx: 0.0, vy: 0.0, settled: true, surface: None };
    s.reappear();
    assert_eq!((s.body.x, s.body.y), (200.0, 500.0));
    assert!(s.body.settled);
}
