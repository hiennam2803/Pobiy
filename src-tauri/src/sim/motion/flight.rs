//! Bay (phần nối vào `Sim`): bắt đầu một chuyến bay, mỗi tick đặt pet lên đúng điểm của đường cong, báo góc xoay
//! cho frontend, và đáp xuống mặt đích khi hết chuyến. Hình học thuần nằm ở `skills/fly.rs`.

use crate::sim::physics::{step, Body};
use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::physics::{Bounds, Config, Surface, SurfaceMode};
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
                let flight = flight.with_speed(f64::from(self.fly_speed_pct) / 100.0);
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
        let flight = flight.with_speed(f64::from(self.fly_speed_pct) / 100.0).with_loops(self.fly_orbit_loops);
        self.start_flight(flight, now);
        true
    }

    /// Ném đủ mạnh khi đang chọn kỹ năng Bay thì luôn quay về (không phụ thuộc tỷ lệ).
    pub(crate) fn thrown_for_recall(&self, vx: f64, vy: f64) -> bool {
        self.skill == SpecialSkill::Fly && vx.hypot(vy) >= THROW_RECALL_MIN_SPEED
    }

    /// Sau cú ném: văng theo quán tính → hãm lại, lấy thăng bằng → bay về con trỏ.
    /// Chỉ bay về khi suốt quãng đó pet KHÔNG chạm gì cả: chạm tường / trần / sàn là dính luôn tại chỗ
    /// (không nảy, không bay về nữa) khi bật `throw_wall_stop`.
    pub(crate) fn step_recall(&mut self, b: &Bounds, now: Instant, dt: f64, cursor: Option<(f64, f64)>, ev: &mut TickEvents) {
        let Some(thrown) = self.recall else { return };
        let t = now.saturating_duration_since(thrown).as_secs_f64();
        self.active = true;
        if t < RECALL_INERTIA_S {
            // bật chặn: dùng chế độ "dính" để chạm bất kỳ mặt nào là dính ngay thay vì nảy
            let cfg = if self.throw_wall_stop {
                Config { surface_mode: SurfaceMode::Stick, ..self.cfg }
            } else {
                self.cfg
            };
            let next = step(&self.body, dt, b, &cfg);
            if self.throw_wall_stop {
                if let (true, Some(surface)) = (next.settled, next.surface) {
                    self.body = next;
                    self.stick_after_throw(surface, now, ev);
                    return;
                }
            }
            self.body = next;
            self.body.settled = false;
            return;
        }
        if t < RECALL_INERTIA_S + RECALL_BALANCE_S {
            let dt = dt.min(0.05);
            let k = (-8.0 * dt).exp();
            let (vx, vy) = (self.body.vx * k, self.body.vy * k);
            let (raw_x, raw_y) = (self.body.x + vx * dt, self.body.y + vy * dt);
            if self.throw_wall_stop {
                if let Some(surface) = boundary_hit(b, raw_x, raw_y) {
                    let x = raw_x.clamp(b.min_x, b.max_x);
                    let y = raw_y.clamp(b.min_y, b.floor_y);
                    self.body = Body::at(x, y, 0.0, 0.0);
                    self.stick_after_throw(surface, now, ev);
                    return;
                }
            }
            let x = raw_x.clamp(b.min_x, b.max_x);
            let y = raw_y.clamp(b.min_y, b.floor_y);
            self.body = Body::at(x, y, vx, vy);
            ev.recall_anim = Some("idle");
            return;
        }
        self.recall = None;
        if let Some((x, y)) = cursor {
            self.cursor.note(now, x, y);
        }
        self.platform = None;
        self.body.settled = true; // điều kiện của chuyến bay; start_flight đặt lại ngay
        if self.try_start_cursor_orbit(now) {
            ev.recall_anim = Some("fly");
        } else {
            self.body.settled = false; // không bay được (chuột ở màn hình khác): rơi như thường
        }
    }

    /// Ném mà chạm mặt (tường / trần / sàn): huỷ việc bay về và dính luôn vào mặt đó.
    fn stick_after_throw(&mut self, surface: Surface, now: Instant, ev: &mut TickEvents) {
        self.recall = None;
        self.snap_to_edges(now); // va chạm tính theo hình nhân vật (vùng nới); dính rồi thì cửa sổ sát mép thật
        self.body.vx = 0.0;
        self.body.vy = 0.0;
        self.body.settled = true;
        // chế độ nảy: đứng trên sàn thì `surface` là None (xem `SurfaceMode`)
        self.body.surface = (surface != Surface::Floor || self.cfg.surface_mode == SurfaceMode::Stick).then_some(surface);
        self.walk_dir = 0.0;
        self.active = false;
        self.schedule_rest(now);
        ev.settled_surface = Some(self.body.surface.map(|f| f.as_str()));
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

const THROW_RECALL_MIN_SPEED: f64 = 250.0; // px/giây; thả nhẹ tay thì coi như đặt xuống
const RECALL_INERTIA_S: f64 = 0.7;
const RECALL_BALANCE_S: f64 = 0.4;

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

    crate::skills::trail::feed(s, now);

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

/// Vị trí (chưa kẹp) có nằm ngoài vùng hoạt động không; nếu có thì chạm mặt nào.
fn boundary_hit(b: &Bounds, x: f64, y: f64) -> Option<Surface> {
    if x < b.min_x {
        Some(Surface::Left)
    } else if x > b.max_x {
        Some(Surface::Right)
    } else if y < b.min_y {
        Some(Surface::Ceiling)
    } else if y >= b.floor_y {
        Some(Surface::Floor)
    } else {
        None
    }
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
mod tests;