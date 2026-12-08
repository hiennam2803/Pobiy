//! Đu tơ: đu giữa hai tường, và đu/co dây từ sàn lên trần (edge swing).

use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::geometry::Geo;
use crate::sim::physics::{clamp, Bounds, Surface};
use crate::sim::Sim;
use serde::Serialize;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SwingStep {
    Tethered,
    Released,
    Attached(Surface),
}

#[derive(Clone, Copy)]
pub(crate) struct WebSwing {
    pub(crate) anchor_x: f64,
    pub(crate) anchor_y: f64,
    pub(crate) length: f64,
    pub(crate) angle: f64,
    pub(crate) angular_velocity: f64,
    pub(crate) release_angle: f64,
    pub(crate) target_surface: Surface,
    pub(crate) target_x: f64,
    pub(crate) target_y: f64,
    pub(crate) target_length: f64,
    pub(crate) reel_speed: f64,
}

/// Đoạn dây gửi cho overlay vẽ (toạ độ tương đối với work area).
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SwingLine {
    pub(crate) anchor_x: f64,
    pub(crate) anchor_y: f64,
    pub(crate) pet_x: f64,
    pub(crate) pet_y: f64,
}

impl Sim {
    pub(crate) fn try_start_web_swing(&mut self, now: Instant) -> bool {
        let Some(surface @ (Surface::Left | Surface::Right)) = self.body.surface else {
            return false;
        };
        let (Some(geo), Some(bounds)) = (self.geo, self.bounds()) else {
            return false;
        };

        let center_y = self.body.y + geo.ph / 2.0;
        let wall_fraction = (center_y - bounds.min_y) / (bounds.floor_y - bounds.min_y).max(1.0);
        if !(0.3..=0.7).contains(&wall_fraction) {
            return false;
        }

        let wall_span = bounds.max_x - bounds.min_x;
        let anchor_x = match surface {
            Surface::Left => bounds.min_x + geo.pw / 2.0 + wall_span / 3.0,
            Surface::Right => bounds.max_x + geo.pw / 2.0 - wall_span / 3.0,
            Surface::Floor | Surface::Ceiling => return false,
        };
        let anchor_y = bounds.min_y;
        let center_x = self.body.x + geo.pw / 2.0;
        let dx = center_x - anchor_x;
        let dy = center_y - anchor_y;
        let length = dx.hypot(dy);
        let max_center_y = bounds.floor_y + geo.ph / 2.0;
        if length <= 0.0 || anchor_y + length > max_center_y {
            return false;
        }
        let release_y = geo.top + geo.height / 3.0;
        if release_y <= anchor_y {
            return false;
        }
        let launch_speed = web_swing_initial_speed(self.cfg.gravity, center_y, release_y);
        let direction = if surface == Surface::Left { 1.0 } else { -1.0 };
        let release_angle = WEB_SWING_RELEASE_ANGLES
            [(self.rnd() * WEB_SWING_RELEASE_ANGLES.len() as f64) as usize];

        self.swing = Some(WebSwing {
            anchor_x,
            anchor_y,
            length,
            angle: dx.atan2(dy),
            angular_velocity: direction * launch_speed / length,
            release_angle,
            target_surface: if surface == Surface::Left { Surface::Right } else { Surface::Left },
            target_x: 0.0,
            target_y: 0.0,
            target_length: 0.0,
            reel_speed: 0.0,
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.swing_dir_sent = 0.0; // đu mới: hướng sẽ biết ngay từ tick đầu
        self.active = true;
        self.last_tick = now;
        true
    }

    pub(crate) fn try_start_floor_edge_swing(&mut self, now: Instant) -> bool {
        let on_floor = self.body.settled
            && matches!(self.body.surface, None | Some(Surface::Floor));
        if !on_floor {
            return false;
        }
        let (Some(geo), Some(bounds)) = (self.geo, self.bounds()) else {
            return false;
        };

        let center_x = self.body.x + geo.pw / 2.0;
        let center_y = self.body.y + geo.ph / 2.0;
        let target_surface = Surface::Ceiling;
        let min_center_x = bounds.min_x + geo.pw / 2.0;
        let max_center_x = bounds.max_x + geo.pw / 2.0;
        let target_y = bounds.min_y + geo.ph / 2.0;
        // Điểm neo: bất cứ đâu trên trần, nhưng không lệch ngang quá mức để dây không
        // kéo pet xuống dưới sàn (xem `edge_swing_anchor_range`).
        let Some((lo, hi)) =
            edge_swing_anchor_range(center_x, center_y - target_y, min_center_x, max_center_x)
        else {
            return false;
        };
        let mut target_x = lo + self.rnd() * (hi - lo);
        if (target_x - center_x).abs() < geo.pw {
            // quá gần ngay trên đầu: đẩy ra xa ít nhất 2 bề rộng pet (thử phía còn lại nếu sát mép)
            let go_left = target_x < center_x;
            let left = (center_x - geo.pw * 2.0).max(lo);
            let right = (center_x + geo.pw * 2.0).min(hi);
            let (first, second) = if go_left { (left, right) } else { (right, left) };
            target_x = if (first - center_x).abs() >= geo.pw {
                first
            } else if (second - center_x).abs() >= geo.pw {
                second
            } else {
                return false;
            };
        }

        let dx = center_x - target_x;
        let dy = center_y - target_y;
        let length = dx.hypot(dy);
        let target_length = (geo.pw * 0.3).min(length * 0.5);
        if length <= target_length {
            return false;
        }
        let reel_time = self.rand_dur(2.5, 4.5).as_secs_f64();
        let reel_speed = (length - target_length) / reel_time;
        let angular_velocity = if dx.abs() > 0.001 {
            dx.signum() * 250.0 / length
        } else {
            0.0
        };
        let release_angle = WEB_SWING_RELEASE_ANGLES
            [(self.rnd() * WEB_SWING_RELEASE_ANGLES.len() as f64) as usize];
        self.swing = Some(WebSwing {
            anchor_x: target_x,
            anchor_y: target_y,
            length,
            angle: dx.atan2(dy),
            angular_velocity,
            release_angle,
            target_surface,
            target_x,
            target_y,
            target_length,
            reel_speed,
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.swing_dir_sent = 0.0;
        self.active = true;
        self.last_tick = now;
        true
    }
}

/// Khoảng toạ độ x (tâm) cho phép đặt điểm neo trên trần khi bắn tơ từ sàn lên.
/// `dy` = khoảng cách dọc từ tâm pet lên điểm neo. Lệch ngang tối đa = `dy × CEILING_EDGE_MAX_DX_RATIO`,
/// rồi cắt theo hai mép trần. Trả `None` nếu không còn đoạn nào dùng được.
pub(crate) fn edge_swing_anchor_range(
    center_x: f64,
    dy: f64,
    min_center_x: f64,
    max_center_x: f64,
) -> Option<(f64, f64)> {
    let max_dx = dy.max(0.0) * CEILING_EDGE_MAX_DX_RATIO;
    let lo = (center_x - max_dx).max(min_center_x);
    let hi = (center_x + max_dx).min(max_center_x);
    (hi > lo).then_some((lo, hi))
}

pub(crate) fn web_swing_initial_speed(gravity: f64, center_y: f64, release_y: f64) -> f64 {
    let rise_needed = (center_y - release_y).max(0.0);
    ((2.0 * gravity * rise_needed).sqrt() * WEB_SWING_LAUNCH_MARGIN).max(120.0)
}

pub(crate) fn advance_web_swing(swing: &mut WebSwing, gravity: f64, dt: f64) -> SwingStep {
    if swing.reel_speed > 0.0 {
        swing.length = (swing.length - swing.reel_speed * dt).max(swing.target_length);
        if swing.length <= swing.target_length + 0.5 {
            return SwingStep::Attached(swing.target_surface);
        }
    }
    let angular_acceleration = -(gravity / swing.length) * swing.angle.sin();
    swing.angular_velocity =
        (swing.angular_velocity + angular_acceleration * dt) * (-WEB_SWING_DAMPING * dt).exp();
    swing.angle += swing.angular_velocity * dt;

    let velocity_x = swing.length * swing.angle.cos() * swing.angular_velocity;
    let velocity_y = -swing.length * swing.angle.sin() * swing.angular_velocity;
    if swing.reel_speed > 0.0 {
        return SwingStep::Tethered;
    }
    let target_direction = if swing.target_surface == Surface::Right { 1.0 } else { -1.0 };
    let moving_toward_target = match swing.target_surface {
        Surface::Right => velocity_x > 0.0,
        Surface::Left => velocity_x < 0.0,
        Surface::Floor | Surface::Ceiling => false,
    };
    if target_direction * swing.angle >= swing.release_angle
        && velocity_y < 0.0
        && moving_toward_target
    {
        return SwingStep::Released;
    }

    SwingStep::Tethered
}

/// Một tick của pha đu tơ (đã `take()` swing ra khỏi `Sim`; trả lại nếu vẫn còn đu).
pub(crate) fn step_swing(
    s: &mut Sim,
    mut swing: WebSwing,
    geo: &Geo,
    b: &Bounds,
    now: Instant,
    dt: f64,
    ev: &mut TickEvents,
) {
    let swing_dt = dt.max(0.0).min(s.cfg.max_dt);
    let previous_angle = swing.angle;
    let previous_angular_velocity = swing.angular_velocity;
    let outcome = advance_web_swing(&mut swing, s.cfg.gravity, swing_dt);
    let mut center_x = swing.anchor_x + swing.length * swing.angle.sin();
    let mut center_y = swing.anchor_y + swing.length * swing.angle.cos();
    if swing.reel_speed > 0.0 {
        let min_center_x = b.min_x + geo.pw / 2.0;
        let max_center_x = b.max_x + geo.pw / 2.0;
        let min_center_y = b.min_y + geo.ph / 2.0;
        let max_center_y = b.floor_y + geo.ph / 2.0;
        if center_x < min_center_x
            || center_x > max_center_x
            || center_y < min_center_y
            || center_y > max_center_y
        {
            swing.angle = previous_angle;
            swing.angular_velocity = -previous_angular_velocity * 0.35;
            center_x = swing.anchor_x + swing.length * swing.angle.sin();
            center_y = swing.anchor_y + swing.length * swing.angle.cos();
        }
    }
    s.body.x = center_x - geo.pw / 2.0;
    s.body.y = center_y - geo.ph / 2.0;
    s.body.settled = false;

    match outcome {
        SwingStep::Released => {
            s.body.vx = swing.length * swing.angle.cos() * swing.angular_velocity;
            s.body.vy = -swing.length * swing.angle.sin() * swing.angular_velocity;
            s.body.surface = None;
            ev.swing_finished = true;
        }
        SwingStep::Attached(surface) => {
            s.body.x = swing.target_x - geo.pw / 2.0;
            s.body.y = swing.target_y - geo.ph / 2.0;
            s.body.vx = 0.0;
            s.body.vy = 0.0;
            s.body.settled = true;
            s.body.surface = Some(surface);
            s.active = false;
            s.schedule_rest(now);
            ev.settled_surface = Some(Some(surface.as_str()));
            ev.swing_attached = true;
        }
        SwingStep::Tethered => s.swing = Some(swing),
    }

    // vận tốc ngang của tâm pet (px/s): dương = đang đu sang phải
    s.note_swing_dir(swing.length * swing.angle.cos() * swing.angular_velocity, ev);
    ev.swing_line = Some(SwingLine {
        // Clip both ends to the work area so the web cannot be drawn
        // through the taskbar or beyond either side of the monitor.
        anchor_x: clamp(swing.anchor_x - geo.left, 0.0, geo.width),
        anchor_y: clamp(swing.anchor_y - geo.top, 0.0, geo.height),
        pet_x: clamp(s.body.x + geo.pw / 2.0 - geo.left, 0.0, geo.width),
        // Sprite xoay 180° khi swing; tâm phần hình nhìn thấy nằm hơi cao hơn tâm cửa sổ.
        pet_y: clamp(s.body.y + geo.ph * 0.43 - geo.top, 0.0, geo.height),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_swing_anchor_never_farther_than_limit() {
        let (min_cx, max_cx) = (20.0, 1500.0);
        for dy in [250.0, 500.0, 784.0, 1200.0] {
            for cx in [20.0, 300.0, 760.0, 1200.0, 1500.0] {
                let (lo, hi) = edge_swing_anchor_range(cx, dy, min_cx, max_cx).unwrap();
                assert!(lo >= min_cx && hi <= max_cx, "ra ngoài mép trần");
                for step in 0..=100 {
                    let x = lo + (hi - lo) * step as f64 / 100.0;
                    assert!((x - cx).abs() <= dy * CEILING_EDGE_MAX_DX_RATIO + 1e-9);
                }
            }
        }
        assert_eq!(edge_swing_anchor_range(100.0, 0.0, 0.0, 1000.0), None);
    }

    #[test]
    fn web_swing_releases_at_the_highest_point_toward_the_target() {
        let cases: [(f64, Surface, f64); 2] =
            [(-0.5, Surface::Right, 1.0), (0.5, Surface::Left, -1.0)];

        for (angle, target_surface, target_direction) in cases {
            let length = 500.0;
            let center_y = length * angle.cos();
            let release_y = 350.0;
            let mut swing = WebSwing {
                anchor_x: 0.0,
                anchor_y: 0.0,
                length,
                angle,
                angular_velocity: target_direction
                    * web_swing_initial_speed(2200.0, center_y, release_y)
                    / length,
                release_angle: 0.65,
                target_surface,
                target_x: 0.0,
                target_y: 0.0,
                target_length: 0.0,
                reel_speed: 0.0,
            };
            let mut outcome = SwingStep::Tethered;
            for _ in 0..1000 {
                outcome = advance_web_swing(&mut swing, 2200.0, 0.008);
                if outcome != SwingStep::Tethered {
                    break;
                }
            }

            assert_eq!(outcome, SwingStep::Released);
            let velocity_x = swing.length * swing.angle.cos() * swing.angular_velocity;
            let velocity_y = -swing.length * swing.angle.sin() * swing.angular_velocity;
            assert!(target_direction * swing.angle >= swing.release_angle);
            assert!(velocity_x * target_direction > 0.0);
            assert!(velocity_y < 0.0);
            assert_eq!(swing.angle.signum(), target_direction);
        }
    }
}