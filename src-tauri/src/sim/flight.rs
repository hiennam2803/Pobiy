//! Bay (phần nối vào `Sim`): bắt đầu một chuyến bay, mỗi tick đặt pet lên đúng điểm của đường cong, báo góc xoay
//! cho frontend, và đáp xuống mặt đích khi hết chuyến. Hình học thuần nằm ở `skills/fly.rs`.

use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::physics::{Bounds, Surface, SurfaceMode};
use crate::sim::Sim;
use crate::skills::fly::{plan_cursor_orbit, plan_flight_with_distribution, Flight, FlyStyle};
use crate::skills::SpecialSkill;
use std::time::Instant;

impl Sim {
    /// Thử bắt đầu một chuyến bay thường sang cạnh khác.
    pub(crate) fn try_start_fly(&mut self, now: Instant) -> bool {
        if self.skill != SpecialSkill::Fly || !self.body.settled || self.platform.is_some() {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else { return false };
        // chế độ nảy: đứng trên sàn thì `surface` là None (xem `SurfaceMode`)
        let from = self.body.surface.unwrap_or(Surface::Floor);
        for _ in 0..FLY_PLAN_TRIES {
            let style_roll = self.rnd();
            let r = [self.rnd(), self.rnd(), self.rnd(), self.rnd()];
            let weights = [self.fly_arc_chance, self.fly_sine_chance, self.fly_circle_chance];
            if let Some(flight) = plan_flight_with_distribution(
                &b,
                from,
                (self.body.x, self.body.y),
                geo.pw,
                weights,
                (self.fly_circle_radius_min_px, self.fly_circle_radius_max_px),
                style_roll,
                r,
                now,
            ) {
                self.start_flight(flight, now);
                return true;
            }
        }
        false
    }

    /// Thử bắt đầu chế độ bay vòng quanh chuột với xác suất riêng do bộ lập lịch quyết định.
    pub(crate) fn try_start_cursor_orbit(&mut self, now: Instant) -> bool {
        if self.skill != SpecialSkill::Fly || !self.body.settled || self.platform.is_some() {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else { return false };
        // chuột là nơi nhân vật muốn đặt TÂM của mình, nên chỉ cần chuột nằm trong màn hình (kể cả sát mép)
        let Some(cursor) = self.cursor.pos().filter(|(x, y)| {
            x.is_finite()
                && y.is_finite()
                && *x >= geo.left
                && *x <= geo.left + geo.width
                && *y >= geo.top
                && *y <= geo.top + geo.height
        }) else {
            return false;
        };
        let Some(flight) = plan_cursor_orbit(
            &b,
            (self.body.x, self.body.y),
            cursor,
            (geo.pw, geo.ph),
            (self.fly_circle_radius_min_px, self.fly_circle_radius_max_px),
            [self.rnd(), self.rnd()],
            now,
        ) else {
            return false;
        };
        self.start_flight(flight, now);
        true
    }

    fn start_flight(&mut self, flight: Flight, now: Instant) {
        self.flight = Some(flight);
        self.fly_sent = (f64::NAN, f64::NAN, 0.0);
        self.body.settled = false;
        self.body.vx = 0.0;
        self.body.vy = 0.0;
        self.body.surface = None;
        self.walk_dir = 0.0;
        self.chase = None;
        self.active = true;
        self.last_tick = now;
    }
}

/// Một tick của chuyến bay. Đặt pet lên điểm của đường cong ứng với thời gian đã bay; hết giờ thì đáp xuống.
pub(crate) fn step_flight(
    s: &mut Sim,
    mut flight: Flight,
    now: Instant,
    cursor: Option<(f64, f64)>,
    ev: &mut TickEvents,
) {
    let elapsed = now.saturating_duration_since(flight.started_at).as_secs_f64();
    let mut t = if flight.duration > 0.0 {
        (elapsed / flight.duration).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let bounds = s.bounds();
    let ((x, y), pose) = if flight.style == FlyStyle::CursorOrbit {
        if let Some(b) = bounds.as_ref() {
            flight.at_cursor(elapsed, cursor, b)
        } else {
            flight.at(t)
        }
    } else {
        flight.at(t)
    };
    t = if flight.duration > 0.0 {
        (elapsed / flight.duration).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let checks_boundaries = matches!(flight.style, FlyStyle::Circle | FlyStyle::CursorOrbit);
    let contact = if checks_boundaries {
        bounds.as_ref().and_then(|b| first_boundary_contact(b, (s.body.x, s.body.y), (x, y)))
    } else {
        None
    };

    if let Some((surface, (x, y))) = contact {
        s.flight = None;
        s.body.x = x;
        s.body.y = y;
        s.body.vx = 0.0;
        s.body.vy = 0.0;
        s.body.settled = true;
        s.body.surface =
            (surface != Surface::Floor || s.cfg.surface_mode == SurfaceMode::Stick).then_some(surface);
        s.active = false;
        s.walk_dir = 0.0;
        s.schedule_rest(now);
        ev.settled_surface = Some(Some(surface.as_str()));
        ev.flight_bumped = true;
        return;
    }

    let (x, y) = if checks_boundaries {
        bounds.as_ref().map_or((x, y), |b| (x.clamp(b.min_x, b.max_x), y.clamp(b.min_y, b.floor_y)))
    } else {
        (x, y)
    };
    s.body.x = x;
    s.body.y = y;
    s.body.vx = 0.0;
    s.body.vy = 0.0;
    s.body.settled = false;

    // chỉ báo frontend khi góc xoay đổi đủ nhiều (đỡ phát sự kiện 60 lần/giây vô ích)
    let changed = |a: f64, b: f64| !((a - b).abs() < FLY_POSE_EPS_DEG); // NaN (chuyến mới) cũng tính là đổi
    if changed(pose.side, s.fly_sent.0) || changed(pose.lean, s.fly_sent.1) || pose.dir != s.fly_sent.2 {
        s.fly_sent = (pose.side, pose.lean, pose.dir);
        ev.fly_pose = Some(pose);
    }

    if t < 1.0 {
        s.flight = Some(flight);
        return;
    }
    // đáp xuống: đứng đúng điểm đến, nghỉ một lát rồi mới đi tiếp
    s.body.x = flight.p2.0;
    s.body.y = flight.p2.1;
    s.body.settled = true;
    s.body.surface = (flight.to != Surface::Floor || s.cfg.surface_mode == SurfaceMode::Stick).then_some(flight.to);
    s.active = false;
    s.schedule_rest(now);
    ev.settled_surface = Some(Some(flight.to.as_str()));
}

fn first_boundary_contact(b: &Bounds, from: (f64, f64), to: (f64, f64)) -> Option<(Surface, (f64, f64))> {
    const BOUNDARY_EPSILON: f64 = 1e-6;
    let from = (from.0.clamp(b.min_x, b.max_x), from.1.clamp(b.min_y, b.floor_y));
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let mut earliest: Option<(f64, Surface)> = None;
    let mut consider = |t: f64, surface: Surface| {
        if (0.0..=1.0).contains(&t) && earliest.map_or(true, |(best, _)| t < best) {
            earliest = Some((t, surface));
        }
    };

    if to.0 < b.min_x - BOUNDARY_EPSILON && dx < 0.0 {
        consider((b.min_x - from.0) / dx, Surface::Left);
    }
    if to.0 > b.max_x + BOUNDARY_EPSILON && dx > 0.0 {
        consider((b.max_x - from.0) / dx, Surface::Right);
    }
    if to.1 < b.min_y - BOUNDARY_EPSILON && dy < 0.0 {
        consider((b.min_y - from.1) / dy, Surface::Ceiling);
    }
    if to.1 > b.floor_y + BOUNDARY_EPSILON && dy > 0.0 {
        consider((b.floor_y - from.1) / dy, Surface::Floor);
    }

    let (t, surface) = earliest?;
    let point = (from.0 + dx * t, from.1 + dy * t);
    Some((surface, (point.0.clamp(b.min_x, b.max_x), point.1.clamp(b.min_y, b.floor_y))))
}

#[cfg(test)]
mod tests {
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
}