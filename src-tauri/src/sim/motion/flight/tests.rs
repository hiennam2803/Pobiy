use super::*;
use crate::sim::geometry::Geo;
use std::time::Duration;

fn sim_on_floor(x: f64) -> Sim {
    let mut s = Sim::new(7);
    s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 });
    let b = s.bounds().unwrap();
    s.body.x = x;
    s.body.y = b.floor_y;
    s.body.settled = true;
    s.skill = SpecialSkill::Fly;
    s
}

#[test]
fn only_flies_when_the_skill_is_fly_and_standing_still() {
    let now = Instant::now();
    let mut s = sim_on_floor(480.0);
    s.skill = SpecialSkill::Swing;
    assert!(!s.try_start_fly(now), "kỹ năng khác thì không bay");
    s.skill = SpecialSkill::Fly;
    s.body.settled = false;
    assert!(!s.try_start_fly(now), "đang rơi thì không bay");
    s.body.settled = true;
    assert!(s.try_start_fly(now));
    assert!(s.flight.is_some() && !s.body.settled && s.active);
}

#[test]
fn cursor_orbit_chance_activates_without_general_fly_chance() {
    let now = Instant::now();
    let mut s = sim_on_floor(480.0);
    s.sleep_enabled = false;
    s.night_sleep = false;
    s.chase_enabled = false;
    s.minimize_enabled = false;
    s.fly_chance = 0;
    s.fly_cursor_orbit_chance = 100;
    s.cursor.note(now, 500.0, 280.0);
    s.next_change = now;
    assert!(s.wants_cursor());
    assert_eq!(s.behavior_tick(now), Some("fly"));
    assert_eq!(s.flight.unwrap().style, FlyStyle::CursorOrbit);
}

#[test]
fn normal_flight_does_not_use_cursor_orbit_chance() {
    let now = Instant::now();
    let mut s = sim_on_floor(480.0);
    s.fly_cursor_orbit_chance = 100;
    assert!(s.try_start_fly(now));
    assert_ne!(s.flight.unwrap().style, FlyStyle::CursorOrbit);
}

#[test]
fn flies_to_a_different_edge_along_an_arc_then_lands_there() {
    let mut s = sim_on_floor(480.0);
    let b = s.bounds().unwrap();
    let t0 = Instant::now();
    assert!(s.try_start_fly(t0));
    let f = s.flight.unwrap();
    assert_ne!(f.to, Surface::Floor);

    let mut now = t0;
    let mut prev = (s.body.x, s.body.y);
    let mut pose_events = 0;
    let mut ticks = 0;
    let mut off_line = 0.0_f64;
    let mut landed = None;
    for _ in 0..2000 {
        now += Duration::from_millis(16);
        ticks += 1;
        let mut ev = TickEvents::default();
        let flight = s.flight.take().expect("còn đang bay");
        step_flight(&mut s, flight, now, None, &mut ev);
        assert!(s.body.x >= b.min_x - 1e-6 && s.body.x <= b.max_x + 1e-6, "ra ngoài ngang: {}", s.body.x);
        assert!(s.body.y >= b.min_y - 1e-6 && s.body.y <= b.floor_y + 1e-6, "ra ngoài dọc: {}", s.body.y);
        // bước đi mỗi tick nhỏ (không "dịch chuyển tức thời")
        assert!((s.body.x - prev.0).hypot(s.body.y - prev.1) < 60.0);
        prev = (s.body.x, s.body.y);
        if ev.fly_pose.is_some() {
            pose_events += 1;
        }
        // độ lệch khỏi đường thẳng p0→p2: chứng tỏ có vòng cung
        let (dx, dy) = (f.p2.0 - f.p0.0, f.p2.1 - f.p0.1);
        let chord = dx.hypot(dy);
        off_line = off_line.max(((s.body.x - f.p0.0) * -dy + (s.body.y - f.p0.1) * dx).abs() / chord);
        if let Some(sf) = ev.settled_surface {
            landed = Some(sf);
            break;
        }
    }
    assert_eq!(landed, Some(Some(f.to.as_str())), "phải đáp xuống mặt đích");
    assert!(s.flight.is_none() && s.body.settled && !s.active);
    assert_eq!((s.body.x, s.body.y), f.p2);
    assert!(off_line > 2.0, "đường bay phải cong, lệch tối đa chỉ {off_line:.1}px");
    // góc xoay được báo nhiều lần (bám sát đường cong) nhưng không phải mọi tick
    assert!(pose_events > 5 && pose_events < ticks, "{pose_events} lần báo góc trong {ticks} tick");
}

#[test]
fn thrown_pet_balances_then_flies_to_the_cursor() {
    let t0 = Instant::now();
    let mut s = sim_on_floor(100.0);
    s.skill = SpecialSkill::Fly;
    assert!(s.thrown_for_recall(900.0, -600.0) && !s.thrown_for_recall(20.0, 0.0));
    s.body = crate::sim::physics::Body::at(300.0, 200.0, 150.0, -600.0);
    s.recall = Some(t0);
    let b = s.bounds().unwrap();
    let mut now = t0;
    while s.recall.is_some() {
        now += Duration::from_millis(16);
        s.step_recall(&b, now, 0.016, Some((700.0, 250.0)), &mut TickEvents::default());
    }
    assert!(s.flight.is_some());
}

#[test]
fn throwing_into_a_wall_cancels_the_return_only_when_enabled() {
    for enabled in [true, false] {
        let t0 = Instant::now();
        let mut s = sim_on_floor(100.0);
        s.throw_wall_stop = enabled;
        let b = s.bounds().unwrap();
        s.body = crate::sim::physics::Body::at(b.min_x + 5.0, 200.0, -2000.0, 0.0);
        s.recall = Some(t0);
        s.step_recall(&b, t0 + Duration::from_millis(16), 0.016, None, &mut TickEvents::default());
        assert_eq!(s.recall.is_none(), enabled);
    }
}

#[test]
fn thrown_pet_sticks_to_whatever_it_touches_and_does_not_return() {
    use crate::sim::physics::Body;
    // (vị trí x, y theo bù từ biên, vx, vy, mặt dự kiến)
    let cases: [(&str, f64, f64, f64, f64, Surface); 4] = [
        ("trái", 5.0, 200.0, -2000.0, 0.0, Surface::Left),
        ("phải", -5.0, 200.0, 2000.0, 0.0, Surface::Right),
        ("trần", 300.0, 5.0, 0.0, -2000.0, Surface::Ceiling),
        ("sàn", 300.0, -5.0, 0.0, 2000.0, Surface::Floor),
    ];
    for (name, x, y, vx, vy, expected) in cases {
        let t0 = Instant::now();
        let mut s = sim_on_floor(100.0);
        let b = s.bounds().unwrap();
        let x = if x < 0.0 { b.max_x + x } else if x < 10.0 { b.min_x + x } else { x };
        let y = if y < 0.0 { b.floor_y + y } else if y < 10.0 { b.min_y + y } else { y };
        s.body = Body::at(x, y, vx, vy);
        s.recall = Some(t0);
        let mut ev = TickEvents::default();
        s.step_recall(&b, t0 + Duration::from_millis(16), 0.016, None, &mut ev);
        assert!(s.recall.is_none(), "{name}: phải huỷ bay về");
        assert!(s.body.settled && !s.active, "{name}: phải dính tại chỗ, không nảy");
        assert_eq!((s.body.vx, s.body.vy), (0.0, 0.0), "{name}: không còn vận tốc");
        if expected != Surface::Floor {
            assert_eq!(s.body.surface, Some(expected), "{name}");
        }
    }
}

#[test]
fn thrown_pet_that_touches_nothing_still_returns_to_the_cursor() {
    let t0 = Instant::now();
    let mut s = sim_on_floor(100.0);
    let b = s.bounds().unwrap();
    // ném lên nhẹ giữa màn hình, không chạm gì trong 0,7 giây quán tính
    s.body = crate::sim::physics::Body::at(500.0, 400.0, 100.0, -1100.0);
    s.recall = Some(t0);
    let mut now = t0;
    while s.recall.is_some() {
        now += Duration::from_millis(16);
        s.step_recall(&b, now, 0.016, Some((700.0, 250.0)), &mut TickEvents::default());
    }
    assert!(s.flight.is_some(), "không chạm gì thì phải bay về chuột");
}

#[test]
fn fly_speed_changes_how_long_flights_take() {
    let t0 = Instant::now();
    let seconds = |pct: u16, orbit: bool| {
        let mut s = sim_on_floor(100.0);
        s.fly_speed_pct = pct;
        s.cursor.note(t0, 700.0, 250.0);
        assert!(if orbit { s.try_start_cursor_orbit(t0) } else { s.try_start_fly(t0) });
        let mut now = t0;
        while let Some(flight) = s.flight.take() {
            now += Duration::from_millis(16);
            assert!(now - t0 < Duration::from_secs(60));
            step_flight(&mut s, flight, now, Some((700.0, 250.0)), &mut TickEvents::default());
        }
        (now - t0).as_secs_f64()
    };
    for orbit in [false, true] {
        let (slow, normal, fast) = (seconds(50, orbit), seconds(100, orbit), seconds(300, orbit));
        assert!(slow > normal * 1.4 && fast < normal * 0.6, "{slow} {normal} {fast}");
    }
}

#[test]
fn a_new_flight_always_reports_its_first_pose() {
    let mut s = sim_on_floor(100.0);
    let t0 = Instant::now();
    assert!(s.try_start_fly(t0));
    let flight = s.flight.take().unwrap();
    let mut ev = TickEvents::default();
    step_flight(&mut s, flight, t0 + Duration::from_millis(16), None, &mut ev);
    assert!(ev.fly_pose.is_some());
}

#[test]
fn circle_keeps_its_radius_and_stops_at_the_wall_with_a_dizzy_event() {
    let mut s = sim_on_floor(480.0);
    let b = s.bounds().unwrap();
    let started_at = Instant::now();
    let flight = plan_flight_with_distribution(
        &b,
        Surface::Floor,
        (s.body.x, s.body.y),
        40.0,
        [0, 0, 100],
        (400, 400),
        0.5,
        [0.0, 0.5, 0.0, 0.0],
        started_at,
    )
    .unwrap();
    assert_eq!(flight.style, FlyStyle::Circle);
    assert_eq!(flight.amplitude, 400.0);
    assert!((0..=100).any(|i| {
        let p = flight.point(i as f64 / 100.0);
        p.0 < b.min_x || p.0 > b.max_x || p.1 < b.min_y || p.1 > b.floor_y
    }));

    s.body.settled = false;
    s.active = true;
    let mut now = started_at;
    let mut bumped = false;
    for _ in 0..2000 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        step_flight(&mut s, flight, now, None, &mut ev);
        if ev.flight_bumped {
            bumped = true;
            assert!(s.body.settled);
            assert!(!s.active);
            assert!(s.flight.is_none());
            assert!(s.body.x >= b.min_x && s.body.x <= b.max_x);
            assert!(s.body.y >= b.min_y && s.body.y <= b.floor_y);
            assert!(ev.settled_surface.is_some());
            break;
        }
    }
    assert!(bumped, "a circle extending beyond the screen should hit its boundary");
}

#[test]
fn successful_circle_landing_at_the_edge_does_not_count_rounding_as_a_bump() {
    let mut s = sim_on_floor(480.0);
    let b = s.bounds().unwrap();
    let started_at = Instant::now();
    let flight = plan_flight_with_distribution(
        &b,
        Surface::Ceiling,
        (830.9061474997878, b.min_y),
        40.0,
        [0, 0, 100],
        (80, 80),
        0.5,
        [0.8, 0.47274908866546683, 0.1, 0.5],
        started_at,
    )
    .unwrap();
    assert_eq!(flight.to, Surface::Right);
    assert!(flight.point(1.0).0 > b.max_x);

    s.body.x = flight.p0.0;
    s.body.y = flight.p0.1;
    s.body.surface = Some(Surface::Ceiling);
    s.body.settled = false;
    s.active = true;
    s.flight = Some(flight);
    let mut now = started_at;
    let mut landed = false;
    for _ in 0..2000 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        let flight = s.flight.take().unwrap();
        step_flight(&mut s, flight, now, None, &mut ev);
        assert!(!ev.flight_bumped, "a valid landing must not trigger dizziness");
        if ev.settled_surface.is_some() {
            landed = true;
            break;
        }
    }
    assert!(landed, "the circular flight should finish normally");
    assert_eq!(s.body.x, b.max_x);
}