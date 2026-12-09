//! Bay (phần nối vào `Sim`): bắt đầu một chuyến bay, mỗi tick đặt pet lên đúng điểm của đường cong, báo góc xoay
//! cho frontend, và đáp xuống mặt đích khi hết chuyến. Hình học thuần nằm ở `skills/fly.rs`.

use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::physics::{Surface, SurfaceMode};
use crate::sim::Sim;
use crate::skills::fly::{plan_flight, Flight};
use crate::skills::SpecialSkill;
use std::time::Instant;

impl Sim {
    /// Thử bắt đầu một chuyến bay sang cạnh khác. Chỉ khi kỹ năng là Bay và pet đang đứng yên trên một mặt
    /// của màn hình (không phải mép cửa sổ khác). Trả `true` nếu đã cất cánh (runner sẽ phát animation "fly").
    pub(crate) fn try_start_fly(&mut self, now: Instant) -> bool {
        if self.skill != SpecialSkill::Fly || !self.body.settled || self.platform.is_some() {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else { return false };
        // chế độ nảy: đứng trên sàn thì `surface` là None (xem `SurfaceMode`)
        let from = self.body.surface.unwrap_or(Surface::Floor);
        for _ in 0..FLY_PLAN_TRIES {
            let r = [self.rnd(), self.rnd(), self.rnd(), self.rnd()];
            if let Some(flight) = plan_flight(&b, from, (self.body.x, self.body.y), geo.pw, r, now) {
                self.flight = Some(flight);
                self.fly_sent = (f64::NAN, f64::NAN, 0.0); // chuyến mới: tick đầu luôn báo góc xoay
                self.body.settled = false;
                self.body.vx = 0.0;
                self.body.vy = 0.0;
                self.body.surface = None;
                self.walk_dir = 0.0;
                self.chase = None;
                self.active = true;
                self.last_tick = now;
                return true;
            }
        }
        false
    }
}

/// Một tick của chuyến bay. Đặt pet lên điểm của đường cong ứng với thời gian đã bay; hết giờ thì đáp xuống.
pub(crate) fn step_flight(s: &mut Sim, flight: Flight, now: Instant, ev: &mut TickEvents) {
    let t = if flight.duration > 0.0 {
        (now.saturating_duration_since(flight.started_at).as_secs_f64() / flight.duration).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let ((x, y), pose) = flight.at(t);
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
            step_flight(&mut s, flight, now, &mut ev);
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
        step_flight(&mut s, flight, t0 + Duration::from_millis(16), &mut ev);
        assert!(ev.fly_pose.is_some());
    }
}