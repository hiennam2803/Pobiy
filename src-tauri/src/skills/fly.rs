//! Bay: nhân vật rời mặt đang bám, bay sang một mặt KHÁC (sàn / tường trái / tường phải / trần) rồi đáp xuống.
//! Quỹ đạo có thể là Bézier vòng cung, đường lượn sin hoặc cung tròn.
//!
//! File này chỉ có phần thuần (hình học + hướng sprite) để test độc lập; phần nối vào `Sim` ở `sim/flight.rs`.
//!
//! **Hướng sprite theo đúng đường cong:** mỗi tick, hướng bay (tiếp tuyến của đường cong) được đổi thành góc
//! xoay của sprite (`pose`), nên nhân vật uốn theo vòng cung chứ không trượt cứng đờ.

use crate::common::config::*;
use crate::sim::physics::{Bounds, Surface};
use serde::Serialize;
use std::time::Instant;

const CURSOR_ORBIT_TRANSITION_MIN_S: f64 = 0.25;
const CURSOR_ORBIT_ENTRY_ANGLE: f64 = std::f64::consts::FRAC_PI_3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FlyStyle {
    #[default]
    Arc,
    Sine,
    Circle,
    CursorOrbit,
    Straight,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CursorOrbit {
    center: (f64, f64),
    radius: f64,
    start_angle: f64,
    speed: f64,
    approach_position: (f64, f64),
    approach_velocity: (f64, f64),
    last_update_elapsed: Option<f64>,
    chase_duration: f64,
    orbit_started_at: Option<f64>,
    orbit_direction: f64,
    entry_transition_duration: f64,
    entry_transition_end_angle: f64,
    entry_transition_control1: (f64, f64),
    entry_transition_control2: (f64, f64),
    orbit_duration: f64,
    exit_started_at: Option<f64>,
    exit_duration: f64,
    exit_start: Option<(f64, f64)>,
    exit_end: Option<(f64, f64)>,
    exit_surface: Option<Surface>,
}

/// Một chuyến bay: đường cong Bézier bậc hai `p0 → p1 → p2` (vị trí = góc trên-trái cửa sổ pet, logical px).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flight {
    pub(crate) p0: (f64, f64),
    /// điểm điều khiển: kéo đường bay cong lên hoặc xuống
    pub(crate) p1: (f64, f64),
    pub(crate) p2: (f64, f64),
    pub(crate) style: FlyStyle,
    /// Pháp tuyến có hướng dùng cho đường sin và vòng tròn.
    pub(crate) normal: (f64, f64),
    /// Biên độ đường sin hoặc bán kính của vòng tròn.
    pub(crate) amplitude: f64,
    pub(crate) cursor_orbit: Option<CursorOrbit>,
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
        path_point(self.style, self.p0, self.p1, self.p2, self.normal, self.amplitude, s)
    }

    /// Hướng bay (tiếp tuyến, chưa chuẩn hoá) tại `s`; suy biến thì lấy hướng dây cung.
    pub(crate) fn heading(&self, s: f64) -> (f64, f64) {
        let s = s.clamp(0.0, 1.0);
        let chord = (self.p2.0 - self.p0.0, self.p2.1 - self.p0.1);
        let h = match self.style {
            FlyStyle::Arc => (
                2.0 * (1.0 - s) * (self.p1.0 - self.p0.0) + 2.0 * s * (self.p2.0 - self.p1.0),
                2.0 * (1.0 - s) * (self.p1.1 - self.p0.1) + 2.0 * s * (self.p2.1 - self.p1.1),
            ),
            FlyStyle::Sine => (
                chord.0 + self.normal.0 * self.amplitude * sine_wave(s).1,
                chord.1 + self.normal.1 * self.amplitude * sine_wave(s).1,
            ),
            FlyStyle::Circle => circle_loop_heading(chord, self.normal, self.amplitude, s),
            FlyStyle::CursorOrbit => chord,
            FlyStyle::Straight => chord,
        };
        if h.0.hypot(h.1) < 1e-9 {
            chord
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

    pub(crate) fn at_cursor(
        &mut self,
        elapsed: f64,
        cursor: Option<(f64, f64)>,
        b: &Bounds,
    ) -> ((f64, f64), FlyPose) {
        let Some(orbit) = self.cursor_orbit.as_mut() else { return self.at(elapsed / self.duration) };
        let (point, heading, exit_target) = orbit.point_and_heading(elapsed, cursor, b);
        self.duration = orbit.total_duration();
        if let Some((surface, end)) = exit_target {
            self.to = surface;
            self.p2 = end;
        }
        let heading = if heading.0.hypot(heading.1) < 1e-9 {
            (self.p2.0 - self.p0.0, self.p2.1 - self.p0.1)
        } else {
            heading
        };
        (point, pose(self.dir, heading.0, heading.1))
    }
}

impl CursorOrbit {
    pub(crate) fn point_and_heading(
        &mut self,
        elapsed: f64,
        cursor: Option<(f64, f64)>,
        b: &Bounds,
    ) -> ((f64, f64), (f64, f64), Option<(Surface, (f64, f64))>) {
        let dt = self
            .last_update_elapsed
            .replace(elapsed)
            .map(|previous| (elapsed - previous).clamp(0.0, 0.1))
            .unwrap_or(0.0);
        if self.orbit_started_at.is_none() && self.exit_started_at.is_none() {
            if let Some((x, y)) = cursor.filter(|(x, y)| x.is_finite() && y.is_finite()) {
                self.center = (x.clamp(b.min_x, b.max_x), y.clamp(b.min_y, b.floor_y));
            }
        }

        if let Some(orbit_started_at) = self.orbit_started_at {
            let orbit_end = orbit_started_at + self.orbit_duration;
            let transition_end = orbit_started_at + self.entry_transition_duration;
            if elapsed < transition_end {
                let progress = (elapsed - orbit_started_at) / self.entry_transition_duration;
                let (point, heading) = cubic_bezier_point_and_heading(
                    self.approach_position,
                    self.entry_transition_control1,
                    self.entry_transition_control2,
                    self.orbit_point(self.entry_transition_end_angle),
                    progress,
                );
                return (point, heading, None);
            }
            if elapsed < orbit_end {
                let remaining_duration = self.orbit_duration - self.entry_transition_duration;
                let progress = (elapsed - transition_end) / remaining_duration;
                let angle = self.entry_transition_end_angle
                    + self.orbit_direction * (std::f64::consts::TAU - CURSOR_ORBIT_ENTRY_ANGLE) * progress;
                return (
                    self.orbit_point(angle),
                    (-angle.sin() * self.orbit_direction, angle.cos() * self.orbit_direction),
                    None,
                );
            }
            if self.exit_started_at.is_none() {
                let start = self.orbit_point(self.start_angle);
                let tangent = (
                    -self.start_angle.sin() * self.orbit_direction,
                    self.start_angle.cos() * self.orbit_direction,
                );
                self.begin_exit(start, orbit_end, b, tangent);
            }
            return self.exit_point(elapsed);
        }

        if self.exit_started_at.is_some() {
            return self.exit_point(elapsed);
        }

        let previous_position = self.approach_position;
        let target = self.orbit_point(self.start_angle);
        let delta = (target.0 - previous_position.0, target.1 - previous_position.1);
        let distance = delta.0.hypot(delta.1);
        let max_step = self.speed * dt;
        if distance <= max_step {
            self.approach_position = target;
            self.approach_velocity = if dt > 0.0 { (delta.0 / dt, delta.1 / dt) } else { (0.0, 0.0) };
            self.begin_orbit(elapsed);
            return (target, self.approach_velocity, None);
        }
        if max_step > 0.0 {
            let step = (delta.0 / distance * max_step, delta.1 / distance * max_step);
            self.approach_position = (previous_position.0 + step.0, previous_position.1 + step.1);
            self.approach_velocity = (step.0 / dt, step.1 / dt);
        }
        if elapsed >= self.chase_duration {
            self.begin_exit(self.approach_position, elapsed, b, self.approach_velocity);
            return self.exit_point(elapsed);
        }
        let heading = (
            self.approach_position.0 - previous_position.0,
            self.approach_position.1 - previous_position.1,
        );
        (self.approach_position, heading, None)
    }

    fn orbit_point(&self, angle: f64) -> (f64, f64) {
        (
            self.center.0 + self.radius * angle.cos(),
            self.center.1 + self.radius * angle.sin(),
        )
    }

    fn begin_orbit(&mut self, elapsed: f64) {
        let incoming = self.approach_velocity;
        let counterclockwise = (-self.start_angle.sin(), self.start_angle.cos());
        let direction = if incoming.0 * counterclockwise.0 + incoming.1 * counterclockwise.1 >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let start_velocity = if incoming.0.hypot(incoming.1) > 1e-9 {
            incoming
        } else {
            (counterclockwise.0 * direction * self.speed, counterclockwise.1 * direction * self.speed)
        };
        let transition_duration = self.radius * CURSOR_ORBIT_ENTRY_ANGLE / self.speed;
        let end_angle = self.start_angle + direction * CURSOR_ORBIT_ENTRY_ANGLE;
        let end = self.orbit_point(end_angle);
        let end_tangent = (-end_angle.sin() * direction, end_angle.cos() * direction);
        let start = self.approach_position;
        let start_handle = transition_duration / 3.0;
        let end_handle = self.speed * start_handle;

        self.orbit_direction = direction;
        self.entry_transition_duration = transition_duration;
        self.entry_transition_end_angle = end_angle;
        self.entry_transition_control1 =
            (start.0 + start_velocity.0 * start_handle, start.1 + start_velocity.1 * start_handle);
        self.entry_transition_control2 = (end.0 - end_tangent.0 * end_handle, end.1 - end_tangent.1 * end_handle);
        self.orbit_started_at = Some(elapsed);
    }

    fn begin_exit(&mut self, start: (f64, f64), started_at: f64, b: &Bounds, direction: (f64, f64)) {
        let (surface, end) = surface_on_ray(b, start, direction).unwrap_or_else(|| nearest_edge(b, start));
        self.exit_duration =
            ((end.0 - start.0).hypot(end.1 - start.1) / self.speed).clamp(CURSOR_ORBIT_TRANSITION_MIN_S, FLY_MAX_S);
        self.exit_started_at = Some(started_at);
        self.exit_start = Some(start);
        self.exit_end = Some(end);
        self.exit_surface = Some(surface);
    }

    fn exit_point(&self, elapsed: f64) -> ((f64, f64), (f64, f64), Option<(Surface, (f64, f64))>) {
        let start = self.exit_start.unwrap_or(self.approach_position);
        let end = self.exit_end.unwrap_or(start);
        let surface = self.exit_surface.unwrap_or(Surface::Floor);
        let progress =
            ((elapsed - self.exit_started_at.unwrap_or(elapsed)) / self.exit_duration).clamp(0.0, 1.0);
        let point = (start.0 + (end.0 - start.0) * progress, start.1 + (end.1 - start.1) * progress);
        (point, (end.0 - start.0, end.1 - start.1), Some((surface, end)))
    }

    fn total_duration(&self) -> f64 {
        if let Some(exit_started_at) = self.exit_started_at {
            exit_started_at + self.exit_duration
        } else if let Some(orbit_started_at) = self.orbit_started_at {
            orbit_started_at + self.orbit_duration + FLY_MAX_S
        } else {
            self.chase_duration + self.orbit_duration + FLY_MAX_S
        }
    }
}

fn cubic_bezier_point_and_heading(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> ((f64, f64), (f64, f64)) {
    let t = t.clamp(0.0, 1.0);
    let u = 1.0 - t;
    let point = (
        u.powi(3) * p0.0 + 3.0 * u.powi(2) * t * p1.0 + 3.0 * u * t.powi(2) * p2.0 + t.powi(3) * p3.0,
        u.powi(3) * p0.1 + 3.0 * u.powi(2) * t * p1.1 + 3.0 * u * t.powi(2) * p2.1 + t.powi(3) * p3.1,
    );
    let heading = (
        3.0 * u.powi(2) * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t.powi(2) * (p3.0 - p2.0),
        3.0 * u.powi(2) * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t.powi(2) * (p3.1 - p2.1),
    );
    (point, heading)
}

fn surface_on_ray(b: &Bounds, start: (f64, f64), direction: (f64, f64)) -> Option<(Surface, (f64, f64))> {
    let length = direction.0.hypot(direction.1);
    if length <= 1e-9 {
        return None;
    }
    let (dx, dy) = (direction.0 / length, direction.1 / length);
    let candidates = [
        (dx < -1e-9).then_some(((b.min_x - start.0) / dx, Surface::Left)),
        (dx > 1e-9).then_some(((b.max_x - start.0) / dx, Surface::Right)),
        (dy < -1e-9).then_some(((b.min_y - start.1) / dy, Surface::Ceiling)),
        (dy > 1e-9).then_some(((b.floor_y - start.1) / dy, Surface::Floor)),
    ];
    let mut nearest: Option<(f64, Surface, (f64, f64))> = None;
    for (distance, surface) in candidates.into_iter().flatten() {
        if !distance.is_finite() || distance < 0.0 {
            continue;
        }
        let point = (start.0 + dx * distance, start.1 + dy * distance);
        let on_surface = match surface {
            Surface::Left | Surface::Right => point.1 >= b.min_y && point.1 <= b.floor_y,
            Surface::Ceiling | Surface::Floor => point.0 >= b.min_x && point.0 <= b.max_x,
        };
        if on_surface && nearest.map_or(true, |(best, _, _)| distance < best) {
            nearest = Some((distance, surface, point));
        }
    }
    nearest.map(|(_, surface, point)| {
        (surface, (point.0.clamp(b.min_x, b.max_x), point.1.clamp(b.min_y, b.floor_y)))
    })
}

fn nearest_edge(b: &Bounds, p: (f64, f64)) -> (Surface, (f64, f64)) {
    let candidates = [
        (Surface::Floor, (p.0.clamp(b.min_x, b.max_x), b.floor_y), (b.floor_y - p.1).abs()),
        (Surface::Right, (b.max_x, p.1.clamp(b.min_y, b.floor_y)), (b.max_x - p.0).abs()),
        (Surface::Ceiling, (p.0.clamp(b.min_x, b.max_x), b.min_y), (p.1 - b.min_y).abs()),
        (Surface::Left, (b.min_x, p.1.clamp(b.min_y, b.floor_y)), (p.0 - b.min_x).abs()),
    ];
    let mut nearest = candidates[0];
    for candidate in candidates.into_iter().skip(1) {
        if candidate.2 < nearest.2 {
            nearest = candidate;
        }
    }
    (nearest.0, nearest.1)
}

fn path_point(
    style: FlyStyle,
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    normal: (f64, f64),
    amplitude: f64,
    s: f64,
) -> (f64, f64) {
    let s = s.clamp(0.0, 1.0);
    match style {
        FlyStyle::Arc => {
            let (a, b, c) = ((1.0 - s) * (1.0 - s), 2.0 * (1.0 - s) * s, s * s);
            (a * p0.0 + b * p1.0 + c * p2.0, a * p0.1 + b * p1.1 + c * p2.1)
        }
        FlyStyle::Sine => {
            let offset = amplitude * sine_wave(s).0;
            (p0.0 + (p2.0 - p0.0) * s + normal.0 * offset, p0.1 + (p2.1 - p0.1) * s + normal.1 * offset)
        }
        FlyStyle::Circle => circle_loop_point(p0, p2, normal, amplitude, s),
        FlyStyle::CursorOrbit => (p0.0 + (p2.0 - p0.0) * s, p0.1 + (p2.1 - p0.1) * s),
        FlyStyle::Straight => (p0.0 + (p2.0 - p0.0) * s, p0.1 + (p2.1 - p0.1) * s),
    }
}

fn circle_loop_point(
    p0: (f64, f64),
    p2: (f64, f64),
    normal: (f64, f64),
    radius: f64,
    s: f64,
) -> (f64, f64) {
    let chord = (p2.0 - p0.0, p2.1 - p0.1);
    let chord_len = chord.0.hypot(chord.1);
    if radius <= 1e-9 || chord_len <= 1e-9 {
        return (p0.0 + chord.0 * s, p0.1 + chord.1 * s);
    }

    let along = (chord.0 / chord_len, chord.1 / chord_len);
    let lead_len = chord_len / 2.0;
    let loop_len = std::f64::consts::TAU * radius;
    let distance = s.clamp(0.0, 1.0) * (chord_len + loop_len);
    let base = ((p0.0 + p2.0) / 2.0, (p0.1 + p2.1) / 2.0);
    if distance < lead_len {
        return (p0.0 + along.0 * distance, p0.1 + along.1 * distance);
    }
    if distance <= lead_len + loop_len {
        let angle = (distance - lead_len) / radius;
        return (
            base.0 + along.0 * radius * angle.sin() + normal.0 * radius * (1.0 - angle.cos()),
            base.1 + along.1 * radius * angle.sin() + normal.1 * radius * (1.0 - angle.cos()),
        );
    }

    let exit_distance = distance - lead_len - loop_len;
    (base.0 + along.0 * exit_distance, base.1 + along.1 * exit_distance)
}

fn circle_loop_heading(chord: (f64, f64), normal: (f64, f64), radius: f64, s: f64) -> (f64, f64) {
    let chord_len = chord.0.hypot(chord.1);
    if radius <= 1e-9 || chord_len <= 1e-9 {
        return chord;
    }

    let along = (chord.0 / chord_len, chord.1 / chord_len);
    let lead_len = chord_len / 2.0;
    let loop_len = std::f64::consts::TAU * radius;
    let distance = s.clamp(0.0, 1.0) * (chord_len + loop_len);
    if distance < lead_len || distance > lead_len + loop_len {
        return along;
    }

    let angle = (distance - lead_len) / radius;
    (along.0 * angle.cos() + normal.0 * angle.sin(), along.1 * angle.cos() + normal.1 * angle.sin())
}

fn sine_wave(s: f64) -> (f64, f64) {
    let pi = std::f64::consts::PI;
    let (a, b) = ((2.0 * pi * s).sin(), (pi * s).sin());
    let derivative = 2.0 * pi * (2.0 * pi * s).cos() * b + pi * a * (pi * s).cos();
    (a * b, derivative)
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

/// Lên kế hoạch chuyến bay, chọn một trong ba kiểu theo tỷ lệ. Quãng ngắn tự bay thẳng.
pub(crate) fn plan_flight_with_distribution(
    b: &Bounds,
    from: Surface,
    pos: (f64, f64),
    pw: f64,
    weights: [u8; 3],
    circle_radius_px: (u16, u16),
    style_roll: f64,
    r: [f64; 4],
    now: Instant,
) -> Option<Flight> {
    plan_flight_inner(b, from, pos, pw, None, weights, circle_radius_px, style_roll, r, now)
}

pub(crate) fn plan_cursor_orbit(
    b: &Bounds,
    pos: (f64, f64),
    cursor: (f64, f64),
    pw: f64,
    circle_radius_px: (u16, u16),
    r: [f64; 2],
    now: Instant,
) -> Option<Flight> {
    let (w, h) = (b.max_x - b.min_x, b.floor_y - b.min_y);
    if w <= 0.0 || h <= 0.0 || !inside(b, cursor) {
        return None;
    }

    let radius = f64::from(circle_radius_px.0)
        + (f64::from(circle_radius_px.1) - f64::from(circle_radius_px.0)) * r[1].clamp(0.0, 1.0);
    let start_angle = std::f64::consts::TAU * r[0].clamp(0.0, 1.0);
    let center = cursor;
    let entry = (center.0 + radius * start_angle.cos(), center.1 + radius * start_angle.sin());
    let speed = pw.max(1.0) * FLY_SPEED_PER_SIZE;
    let chase_duration = FLY_MAX_S;
    let orbit_duration = (std::f64::consts::TAU * radius / speed).max(FLY_MIN_S);
    let (to, p2) = nearest_edge(b, entry);
    let exit_duration =
        ((p2.0 - entry.0).hypot(p2.1 - entry.1) / speed).clamp(CURSOR_ORBIT_TRANSITION_MIN_S, FLY_MAX_S);
    let dir = if (entry.0 - pos.0).abs() > 1e-9 {
        (entry.0 - pos.0).signum()
    } else if start_angle.cos() >= 0.0 {
        1.0
    } else {
        -1.0
    };

    Some(Flight {
        p0: pos,
        p1: entry,
        p2,
        style: FlyStyle::CursorOrbit,
        normal: (0.0, 0.0),
        amplitude: radius,
        cursor_orbit: Some(CursorOrbit {
            center,
            radius,
            start_angle,
            speed,
            approach_position: pos,
            approach_velocity: (0.0, 0.0),
            last_update_elapsed: None,
            chase_duration,
            orbit_started_at: None,
            orbit_direction: 1.0,
            entry_transition_duration: 0.0,
            entry_transition_end_angle: start_angle,
            entry_transition_control1: entry,
            entry_transition_control2: entry,
            orbit_duration,
            exit_started_at: None,
            exit_duration,
            exit_start: None,
            exit_end: None,
            exit_surface: None,
        }),
        to,
        dir,
        started_at: now,
        duration: chase_duration + orbit_duration + exit_duration,
    })
}

#[cfg(test)]
pub(crate) fn plan_flight(
    b: &Bounds,
    from: Surface,
    pos: (f64, f64),
    pw: f64,
    r: [f64; 4],
    now: Instant,
) -> Option<Flight> {
    plan_flight_with_style(b, from, pos, pw, FlyStyle::Arc, r, now)
}

#[cfg(test)]
pub(crate) fn plan_flight_with_style(
    b: &Bounds,
    from: Surface,
    pos: (f64, f64),
    pw: f64,
    style: FlyStyle,
    r: [f64; 4],
    now: Instant,
) -> Option<Flight> {
    plan_flight_inner(
        b,
        from,
        pos,
        pw,
        Some(style),
        [34, 33, 33],
        (FLY_CIRCLE_RADIUS_MIN_PX, FLY_CIRCLE_RADIUS_MAX_PX),
        0.5,
        r,
        now,
    )
}

fn plan_flight_inner(
    b: &Bounds,
    from: Surface,
    pos: (f64, f64),
    pw: f64,
    forced_style: Option<FlyStyle>,
    weights: [u8; 3],
    circle_radius_px: (u16, u16),
    style_roll: f64,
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
    if chord < pw.max(1.0) * 0.5 {
        return None;
    }
    let style = forced_style.unwrap_or_else(|| {
        if chord < FLY_SHORT_CHORD_FRACTION * w.min(h) {
            FlyStyle::Straight
        } else {
            choose_style(weights, style_roll)
        }
    });
    // pháp tuyến đơn vị của dây cung; r[2] chọn bên cong, r[3] chọn độ cong
    let n = (-dy / chord, dx / chord);
    let side = if r[2] < 0.5 { 1.0 } else { -1.0 };
    let mid = ((p0.0 + p2.0) / 2.0, (p0.1 + p2.1) / 2.0);
    let (p1, normal, amplitude) = match style {
        FlyStyle::Arc => {
            let bow = chord * (FLY_BOW_MIN + r[3].clamp(0.0, 1.0) * (FLY_BOW_MAX - FLY_BOW_MIN));
            let ctrl_for = |k: f64| (mid.0 + n.0 * k, mid.1 + n.1 * k);
            let p1 = [side * bow, -side * bow, side * bow * 0.5, -side * bow * 0.5]
                .into_iter()
                .map(ctrl_for)
                .find(|p| inside(b, *p))
                .unwrap_or(mid);
            (p1, (n.0 * side, n.1 * side), 0.0)
        }
        FlyStyle::Straight => (mid, (n.0 * side, n.1 * side), 0.0),
        FlyStyle::Sine => {
            let base_amplitude = chord * (FLY_BOW_MIN + r[3].clamp(0.0, 1.0) * (FLY_BOW_MAX - FLY_BOW_MIN));
            let mut selected = None;
            for sign in [side, -side] {
                let normal = (n.0 * sign, n.1 * sign);
                let mut amplitude = base_amplitude;
                for _ in 0..12 {
                    let inside_curve = (0..=128).all(|i| {
                        inside(
                            b,
                            path_point(style, p0, p0, p2, normal, amplitude, i as f64 / 128.0),
                        )
                    });
                    if inside_curve {
                        selected = Some((normal, amplitude));
                        break;
                    }
                    amplitude *= 0.5;
                }
                if selected.is_some() {
                    break;
                }
            }
            let (normal, amplitude) = selected.unwrap_or((n, 0.0));
            (mid, normal, amplitude)
        }
        FlyStyle::Circle => {
            let radius = f64::from(circle_radius_px.0)
                + (f64::from(circle_radius_px.1) - f64::from(circle_radius_px.0)) * r[3].clamp(0.0, 1.0);
            (mid, (n.0 * side, n.1 * side), radius)
        }
        FlyStyle::CursorOrbit => unreachable!(),
    };

    // hướng nhìn cố định: theo hướng ngang của cả chuyến; chuyến gần thẳng đứng thì theo bên cong ban đầu
    let dir = if dx.abs() >= 0.08 * chord {
        dx.signum()
    } else if style == FlyStyle::Arc && (p1.0 - p0.0).abs() > 1e-9 {
        (p1.0 - p0.0).signum()
    } else if matches!(style, FlyStyle::Sine | FlyStyle::Circle) && normal.0.abs() > 1e-9 {
        normal.0.signum()
    } else {
        1.0
    };

    let arc = match style {
        FlyStyle::Arc => {
            let sag = ((p1.0 - mid.0).hypot(p1.1 - mid.1)) / 2.0;
            chord * (1.0 + 8.0 / 3.0 * (sag / chord).powi(2))
        }
        FlyStyle::Straight => chord,
        FlyStyle::Sine | FlyStyle::Circle => (1..=64)
            .map(|i| {
                let a = path_point(style, p0, p1, p2, normal, amplitude, (i - 1) as f64 / 64.0);
                let z = path_point(style, p0, p1, p2, normal, amplitude, i as f64 / 64.0);
                (z.0 - a.0).hypot(z.1 - a.1)
            })
            .sum(),
        FlyStyle::CursorOrbit => chord,
    };
    let duration = (arc / (pw.max(1.0) * FLY_SPEED_PER_SIZE)).clamp(FLY_MIN_S, FLY_MAX_S);

    Some(Flight {
        p0,
        p1,
        p2,
        style,
        normal,
        amplitude,
        cursor_orbit: None,
        to,
        dir,
        started_at: now,
        duration,
    })
}

fn choose_style(weights: [u8; 3], roll: f64) -> FlyStyle {
    let total = weights.iter().map(|&weight| u16::from(weight)).sum::<u16>();
    if total == 0 {
        return FlyStyle::Arc;
    }

    let pick = roll.clamp(0.0, 1.0) * f64::from(total);
    if pick < f64::from(weights[0]) {
        FlyStyle::Arc
    } else if pick < f64::from(weights[0]) + f64::from(weights[1]) {
        FlyStyle::Sine
    } else {
        FlyStyle::Circle
    }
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
        let min_chord = 60.0 * 0.5;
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
    fn short_trips_are_straight_even_when_circle_is_the_only_weighted_style() {
        let b = bounds();
        let p0 = (10.0, b.floor_y);
        let f = plan_flight_with_distribution(
            &b,
            Surface::Floor,
            p0,
            10.0,
            [0, 0, 100],
            (FLY_CIRCLE_RADIUS_MIN_PX, FLY_CIRCLE_RADIUS_MAX_PX),
            0.5,
            [0.0, 1.0, 0.5, 0.5],
            Instant::now(),
        )
        .unwrap();
        assert_eq!(f.style, FlyStyle::Straight);
        assert_eq!(f.point(0.5), ((p0.0 + f.p2.0) / 2.0, (p0.1 + f.p2.1) / 2.0));
    }

    #[test]
    fn weighted_style_roll_selects_the_configured_intervals() {
        assert_eq!(choose_style([34, 33, 33], 0.0), FlyStyle::Arc);
        assert_eq!(choose_style([34, 33, 33], 0.35), FlyStyle::Sine);
        assert_eq!(choose_style([34, 33, 33], 0.68), FlyStyle::Circle);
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
    fn sine_and_circle_paths_start_and_end_on_their_planned_points() {
        let b = bounds();
        for from in SURFACES {
            for style in [FlyStyle::Sine, FlyStyle::Circle] {
                let f = plan_flight_with_style(
                    &b,
                    from,
                    start_on(from, 0.3),
                    40.0,
                    style,
                    [0.42, 0.5, 0.1, 0.5],
                    Instant::now(),
                )
                .unwrap();
                assert_eq!(f.style, style);
                assert_ne!(f.to, from);
                let start = f.point(0.0);
                let end = f.point(1.0);
                assert!((start.0 - f.p0.0).hypot(start.1 - f.p0.1) < 1e-8);
                assert!((end.0 - f.p2.0).hypot(end.1 - f.p2.1) < 1e-8);
                assert!(f.amplitude > 0.0, "{style:?} should visibly curve from {from:?}");
                if style == FlyStyle::Sine {
                    let quarter = f.point(0.25);
                    let three_quarters = f.point(0.75);
                    let first_offset = (quarter.0 - f.p0.0 - (f.p2.0 - f.p0.0) * 0.25) * f.normal.0
                        + (quarter.1 - f.p0.1 - (f.p2.1 - f.p0.1) * 0.25) * f.normal.1;
                    let second_offset = (three_quarters.0
                        - f.p0.0
                        - (f.p2.0 - f.p0.0) * 0.75)
                        * f.normal.0
                        + (three_quarters.1 - f.p0.1 - (f.p2.1 - f.p0.1) * 0.75) * f.normal.1;
                    assert!(first_offset * second_offset < 0.0, "sine path should pass to both sides of the chord");
                } else {
                    let chord_len = (f.p2.0 - f.p0.0).hypot(f.p2.1 - f.p0.1);
                    let loop_len = std::f64::consts::TAU * f.amplitude;
                    let total_len = chord_len + loop_len;
                    let entry = f.point((chord_len / 2.0) / total_len);
                    let exit = f.point((chord_len / 2.0 + loop_len) / total_len);
                    assert!((entry.0 - exit.0).hypot(entry.1 - exit.1) < 1e-7);
                    let peak = f.point((chord_len / 2.0 + std::f64::consts::PI * f.amplitude) / total_len);
                    let base = ((f.p0.0 + f.p2.0) / 2.0, (f.p0.1 + f.p2.1) / 2.0);
                    let loop_height = (peak.0 - base.0) * f.normal.0 + (peak.1 - base.1) * f.normal.1;
                    assert!((loop_height - 2.0 * f.amplitude).abs() < 1e-7);
                }
                for i in 0..=200 {
                    let p = f.point(i as f64 / 200.0);
                    assert!(p.0.is_finite() && p.1.is_finite());
                    if style == FlyStyle::Sine {
                        assert!(inside(&b, p), "{style:?} left play area at {p:?}");
                    }
                }
                for s in [0.2, 0.4, 0.6, 0.8] {
                    let delta = 1e-5;
                    let before = f.point(s - delta);
                    let after = f.point(s + delta);
                    let tangent = (after.0 - before.0, after.1 - before.1);
                    let heading = f.heading(s);
                    let cross = tangent.0 * heading.1 - tangent.1 * heading.0;
                    assert!(cross.abs() / tangent.0.hypot(tangent.1) / heading.0.hypot(heading.1) < 1e-5);
                }
            }
        }
    }

    #[test]
    fn circle_radius_uses_the_configured_random_range() {
        let b = Bounds { min_x: 0.0, max_x: 4000.0, min_y: 0.0, floor_y: 3000.0 };
        let p0 = surface_point(&b, Surface::Floor, 0.1);
        let radius_range = (60, 230);
        let small = plan_flight_with_distribution(
            &b,
            Surface::Floor,
            p0,
            40.0,
            [0, 0, 100],
            radius_range,
            0.5,
            [0.4, 0.2, 0.1, 0.0],
            Instant::now(),
        )
        .unwrap();
        let large = plan_flight_with_distribution(
            &b,
            Surface::Floor,
            p0,
            40.0,
            [0, 0, 100],
            radius_range,
            0.5,
            [0.4, 0.2, 0.1, 1.0],
            Instant::now(),
        )
        .unwrap();
        assert_eq!(small.style, FlyStyle::Circle);
        assert_eq!(large.style, FlyStyle::Circle);
        assert!(large.amplitude > small.amplitude);
        assert!(
            (small.amplitude - f64::from(radius_range.0)).abs() < 1e-8,
            "small radius was {}",
            small.amplitude
        );
        assert!(
            (large.amplitude - f64::from(radius_range.1)).abs() < 1e-8,
            "large radius was {}",
            large.amplitude
        );
    }

    #[test]
    fn cursor_orbit_tracks_the_mouse_for_one_loop_then_heads_to_an_edge() {
        let b = bounds();
        let mut flight = plan_cursor_orbit(
            &b,
            (b.min_x, 280.0),
            (480.0, 280.0),
            40.0,
            (100, 100),
            [0.0, 0.0],
            Instant::now(),
        )
        .unwrap();
        flight.at_cursor(0.0, Some((480.0, 280.0)), &b);
        let mut orbit_start = None;
        for frame in 1..=300 {
            let elapsed = frame as f64 / 60.0;
            flight.at_cursor(elapsed, Some((480.0, 280.0)), &b);
            orbit_start = flight.cursor_orbit.unwrap().orbit_started_at;
            if orbit_start.is_some() {
                break;
            }
        }
        let orbit = flight.cursor_orbit.unwrap();
        let orbit_start = orbit_start.expect("pet should reach the cursor");
        let orbit_end = orbit_start + orbit.orbit_duration;

        let (start, start_pose) = flight.at_cursor(orbit_start, Some((480.0, 280.0)), &b);
        assert!((start.0 - 580.0).abs() < 1e-8 && (start.1 - 280.0).abs() < 1e-8);
        let (_, early_pose) = flight.at_cursor(orbit_start + 0.01, Some((480.0, 280.0)), &b);
        assert!((early_pose.side - start_pose.side).abs() < 5.0, "entry should preserve its incoming heading");
        let transition_end = orbit_start + orbit.entry_transition_duration;
        let (_, before_transition_end) = flight.at_cursor(transition_end - 0.01, Some((480.0, 280.0)), &b);
        let (_, after_transition_end) = flight.at_cursor(transition_end, Some((480.0, 280.0)), &b);
        assert!(
            (after_transition_end.side - before_transition_end.side).abs() < 5.0,
            "circle should continue smoothly after entry"
        );
        let (moving, _) = flight.at_cursor(orbit_start + orbit.orbit_duration / 2.0, Some((800.0, 400.0)), &b);
        assert!((moving.0 - 380.0).abs() < 1e-8 && (moving.1 - 280.0).abs() < 1e-8);

        let (exit_start, _) = flight.at_cursor(orbit_end, Some((800.0, 400.0)), &b);
        assert!((exit_start.0 - 580.0).abs() < 1e-8 && (exit_start.1 - 280.0).abs() < 1e-8);
        assert_eq!(flight.to, Surface::Floor);
        let exit_duration = flight.duration - orbit_end;
        assert!((exit_duration - 1.4).abs() < 1e-8, "exit duration should match distance / speed");
        let (exit_moving, _) = flight.at_cursor(orbit_end + 0.1, None, &b);
        assert!(((exit_moving.0 - exit_start.0).hypot(exit_moving.1 - exit_start.1) - 20.0).abs() < 1e-8);
        let (exit_end, _) = flight.at_cursor(flight.duration, Some((800.0, 400.0)), &b);
        assert_eq!(exit_end, flight.p2);
        assert_eq!(flight.p2.1, b.floor_y);
    }

    #[test]
    fn cursor_chase_moves_at_flight_speed_when_mouse_moves() {
        let b = bounds();
        let mut flight = plan_cursor_orbit(
            &b,
            (b.min_x, 280.0),
            (480.0, 280.0),
            40.0,
            (100, 100),
            [0.0, 0.0],
            Instant::now(),
        )
        .unwrap();
        flight.at_cursor(0.0, Some((480.0, 280.0)), &b);
        let (position, _) = flight.at_cursor(1.0 / 60.0, Some((800.0, 280.0)), &b);
        assert!(position.0 > 0.0 && position.0 <= 40.0 / 60.0 * FLY_SPEED_PER_SIZE + 1e-8);
        assert!(flight.cursor_orbit.unwrap().orbit_started_at.is_none());
    }

    #[test]
    fn cursor_that_cannot_be_caught_does_not_start_an_orbit() {
        let b = bounds();
        let mut flight = plan_cursor_orbit(
            &b,
            (b.min_x, 280.0),
            (250.0, 280.0),
            40.0,
            (100, 100),
            [0.0, 0.0],
            Instant::now(),
        )
        .unwrap();
        flight.cursor_orbit.as_mut().unwrap().chase_duration = 0.1;
        for frame in 0..=6 {
            flight.at_cursor(frame as f64 / 60.0, Some((250.0, 280.0)), &b);
        }
        let orbit = flight.cursor_orbit.unwrap();
        assert!(orbit.orbit_started_at.is_none());
        assert!(orbit.exit_started_at.is_some());
    }

    #[test]
    fn orbit_exit_keeps_its_tangent_until_reaching_the_first_surface() {
        let b = bounds();
        let (surface, point) = surface_on_ray(&b, (480.0, 280.0), (1.0, 1.0)).unwrap();
        assert_eq!(surface, Surface::Floor);
        assert!((point.0 - 760.0).abs() < 1e-8);
        assert!((point.1 - b.floor_y).abs() < 1e-8);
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
            style: FlyStyle::Arc,
            normal: (0.0, -1.0),
            amplitude: 0.0,
            cursor_orbit: None,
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
