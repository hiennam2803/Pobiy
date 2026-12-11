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

// ---- Bay theo chuột: nhân vật "lái" như một con chim chứ không bám thẳng vào chuột ----
/// Chuột được làm mượt (bỏ giật / nhiễu) với hằng số thời gian này (giây).
const CURSOR_SMOOTH_S: f64 = 0.10;
/// Vận tốc chuột (để đón đầu) được làm mượt chậm hơn vị trí.
const CURSOR_VEL_SMOOTH_S: f64 = 0.15;
/// Đón đầu: bay tới chỗ chuột sẽ ở sau chừng này giây (tối đa), nhỏ dần khi đã tới gần.
const CHASE_LEAD_S: f64 = 0.5;
/// Gần chuột hơn `ORBIT_CAPTURE_RADII` × bán kính vòng thì vào quỹ đạo.
const ORBIT_CAPTURE_RADII: f64 = 1.7;
/// Hướng nhìn trước trên vòng tròn (rad) để bám quỹ đạo: càng lớn càng "lượn" xa, càng nhỏ càng bám sát.
const ORBIT_LOOKAHEAD_RAD: f64 = 0.6;
/// Tốc độ khi quay vòng so với tốc độ bay thường.
const ORBIT_SPEED_FACTOR: f64 = 0.85;
/// Bán kính cua nhỏ nhất = hệ số này × bán kính vòng: giới hạn tốc độ quay hướng bay (rad/s = v / bán kính cua).
const MIN_TURN_RADIUS_FACTOR: f64 = 0.55;
/// Đuổi chuột ở xa thì được bay nhanh hơn tối đa chừng này (tỉ lệ).
const CHASE_SPEED_BOOST: f64 = 0.3;
/// Tăng tốc: bấy nhiêu lần tốc độ bay thường mỗi giây (từ 0 lên tốc độ thường mất ~0,55 giây: cất cánh êm).
const ACCEL_PER_CRUISE: f64 = 1.8;
/// Đáp xuống: tốc độ tối đa = hệ số × quãng còn lại, nên chậm dần đều khi tới mặt (có sàn tốc độ).
const EXIT_BRAKE_GAIN: f64 = 2.4;
const EXIT_MIN_SPEED: f64 = 35.0;
/// Độ nhạy và độ trễ khi bẻ hướng: bẻ lái mượt, không giật góc khi chuột đổi hướng đột ngột.
const TURN_GAIN: f64 = 5.0;
const TURN_RESPONSE_S: f64 = 0.07;
/// Mũi nhân vật quay quá ~110° so với hướng nhìn thì quay mặt (lật ảnh) thay vì lộn ngược đầu.
const FACING_FLIP_COS: f64 = 0.35;
/// Một tick dài bất thường (giật máy) cũng chỉ được mô phỏng tối đa chừng này giây.
const MAX_STEP_DT: f64 = 0.05;
/// Thời lượng "mở" của chuyến bay theo chuột: kết thúc không biết trước nên luôn để dư (giây).
const OPEN_END_S: f64 = 60.0;

/// Bay theo chuột chạy đều nên trông chậm hơn bay thường (vọt nhanh giữa chuyến): nhân thêm cho ngang nhau.
const CURSOR_SPEED_SYNC: f64 = 1.5;
/// Bước mô phỏng lái dài nhất (giây mô phỏng).
const SUB_STEP_DT: f64 = 0.02;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FlyStyle {
    #[default]
    Arc,
    Sine,
    Circle,
    CursorOrbit,
    Straight,
}

/// Chuột sau khi làm mượt (toạ độ màn hình = nơi nhân vật muốn đặt TÂM của mình).
#[derive(Clone, Copy, Debug)]
struct SmoothedCursor {
    pos: (f64, f64),
    vel: (f64, f64),
}

#[derive(Clone, Copy, Debug)]
struct OrbitExit {
    surface: Surface,
    end: (f64, f64),
}

/// Kết quả một tick của chuyến bay theo chuột.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrbitStep {
    /// góc trên-trái cửa sổ pet
    pub(crate) pos: (f64, f64),
    pub(crate) heading: (f64, f64),
    /// mặt + điểm sẽ đáp xuống (có sau khi bắt đầu rời đi)
    pub(crate) exit: Option<(Surface, (f64, f64))>,
    pub(crate) finished: bool,
}

/// Bay theo chuột: lái có quán tính (tốc độ tăng dần, góc bẻ hướng bị giới hạn nên đường bay luôn là đường cong
/// trơn), đón đầu chuột, bay một vòng quanh chuột rồi lượn ra mặt gần nhất theo đúng hướng đang bay.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CursorOrbit {
    /// nửa cỡ cửa sổ pet: tâm nhân vật = góc trên-trái + `half`
    half: (f64, f64),
    radius: f64,
    /// tốc độ bay thường (px/s)
    cruise: f64,
    /// hệ số tốc độ người dùng chỉnh: mô phỏng lái chạy nhanh/chậm hơn chừng này lần (đường bay giữ nguyên dáng)
    time_scale: f64,
    cursor: Option<SmoothedCursor>,
    /// góc trên-trái hiện tại
    pos: (f64, f64),
    /// hướng bay (rad, trục y xuống), vận tốc góc (rad/s) và tốc độ (px/s) hiện tại
    heading: f64,
    turn_rate: f64,
    speed: f64,
    last_elapsed: Option<f64>,
    /// hết giờ này mà chưa bắt kịp chuột thì bỏ cuộc (giây kể từ lúc cất cánh)
    chase_deadline: f64,
    /// chiều quay quanh chuột (±1); 0 = chưa vào quỹ đạo
    orbit_dir: f64,
    tie_dir: f64,
    captured_at: Option<f64>,
    last_bearing: Option<f64>,
    /// góc đã quét quanh chuột (rad); đủ `loops` vòng thì rời đi
    swept: f64,
    loops: f64,
    exit: Option<OrbitExit>,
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

/// Làm mượt (smootherstep, bậc 5): cất cánh và hạ cánh nhẹ nhàng, cả tốc độ lẫn gia tốc đều bằng 0 ở hai đầu
/// nên không có cú "giật" lúc bắt đầu / dừng; giữa chuyến bay nhanh nhất (đỉnh = 1,875× tốc độ trung bình).
pub(crate) fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// Bù cho đỉnh tốc độ cao hơn của `ease`: giữ tốc độ lúc cao điểm xấp xỉ như trước, chuyến bay chỉ dài ra một chút.
const EASE_DURATION_FACTOR: f64 = 1.25;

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

    /// Áp hệ số tốc độ (1.0 = mặc định), gọi một lần ngay sau khi lên kế hoạch.
    pub(crate) fn with_speed(mut self, factor: f64) -> Self {
        match self.cursor_orbit.as_mut() {
            Some(orbit) => orbit.time_scale = factor * CURSOR_SPEED_SYNC,
            // chia SAU khi đã kẹp MIN/MAX nên chuyến ngắn hay dài đều đổi tốc độ
            None => self.duration /= factor,
        }
        self
    }

    /// Số vòng bay quanh chuột (chỉ có tác dụng với kiểu theo chuột).
    pub(crate) fn with_loops(mut self, loops: u8) -> Self {
        if let Some(orbit) = self.cursor_orbit.as_mut() {
            orbit.loops = f64::from(loops.clamp(1, 5));
        }
        self
    }

    /// Tiến độ `t` ∈ [0, 1] (theo thời gian) → (vị trí, góc xoay sprite).
    pub(crate) fn at(&self, t: f64) -> ((f64, f64), FlyPose) {
        let s = ease(t);
        let h = self.heading(s);
        (self.point(s), pose(self.dir, h.0, h.1))
    }

    /// Bay theo chuột: tiến mô phỏng tới thời điểm `elapsed` (giây từ lúc cất cánh), trả vị trí + góc xoay sprite.
    pub(crate) fn at_cursor(
        &mut self,
        elapsed: f64,
        cursor: Option<(f64, f64)>,
        b: &Bounds,
    ) -> ((f64, f64), FlyPose) {
        let Some(orbit) = self.cursor_orbit.as_mut() else { return self.at(elapsed / self.duration) };
        let step = orbit.step(elapsed, cursor, b);
        if let Some((surface, end)) = step.exit {
            self.to = surface;
            self.p2 = end;
        }
        // kết thúc không biết trước: luôn để dư cho tới lúc thật sự đáp xuống
        self.duration = if step.finished { elapsed } else { elapsed + OPEN_END_S };
        let len = step.heading.0.hypot(step.heading.1);
        // mũi quay hẳn ngược hướng nhìn: quay mặt (frontend lật ảnh) thay vì để nhân vật lộn ngược
        if len > 1e-9 && step.heading.0 * self.dir < -FACING_FLIP_COS * len {
            self.dir = -self.dir;
        }
        (step.pos, pose(self.dir, step.heading.0, step.heading.1))
    }
}

fn wrap_pi(a: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let mut a = (a + std::f64::consts::PI) % tau;
    if a < 0.0 {
        a += tau;
    }
    a - std::f64::consts::PI
}

/// Đưa tâm vòng quay vào trong vùng hoạt động sao cho cả vòng tròn (bán kính `r`) nằm gọn trong màn hình;
/// vùng quá hẹp thì lấy giữa. `c` và kết quả là toạ độ TÂM nhân vật.
fn fit_center(b: &Bounds, half: (f64, f64), r: f64, c: (f64, f64)) -> (f64, f64) {
    let axis = |v: f64, lo: f64, hi: f64| if hi - lo >= 2.0 * r { v.clamp(lo + r, hi - r) } else { (lo + hi) / 2.0 };
    (
        axis(c.0, b.min_x + half.0, b.max_x + half.0),
        axis(c.1, b.min_y + half.1, b.floor_y + half.1),
    )
}

impl CursorOrbit {
    fn center(&self) -> (f64, f64) {
        (self.pos.0 + self.half.0, self.pos.1 + self.half.1)
    }

    fn snapshot(&self, exit: Option<OrbitExit>, finished: bool) -> OrbitStep {
        OrbitStep {
            pos: self.pos,
            heading: (self.heading.cos(), self.heading.sin()),
            exit: exit.map(|e| (e.surface, e.end)),
            finished,
        }
    }

    /// Làm mượt vị trí chuột và ước lượng vận tốc của nó (để đón đầu).
    fn track_cursor(&mut self, cursor: Option<(f64, f64)>, dt: f64) {
        let Some((x, y)) = cursor.filter(|(x, y)| x.is_finite() && y.is_finite()) else { return };
        match self.cursor.as_mut() {
            None => self.cursor = Some(SmoothedCursor { pos: (x, y), vel: (0.0, 0.0) }),
            Some(c) if dt > 0.0 => {
                let a = 1.0 - (-dt / CURSOR_SMOOTH_S).exp();
                let next = (c.pos.0 + (x - c.pos.0) * a, c.pos.1 + (y - c.pos.1) * a);
                let inst = ((next.0 - c.pos.0) / dt, (next.1 - c.pos.1) / dt);
                let av = 1.0 - (-dt / CURSOR_VEL_SMOOTH_S).exp();
                let mut vel = (c.vel.0 + (inst.0 - c.vel.0) * av, c.vel.1 + (inst.1 - c.vel.1) * av);
                // chuột vụt đi rất nhanh thì đừng đón đầu quá đà
                let max_v = self.cruise * self.time_scale * 3.0;
                let speed = vel.0.hypot(vel.1);
                if speed > max_v {
                    vel = (vel.0 / speed * max_v, vel.1 / speed * max_v);
                }
                c.pos = next;
                c.vel = vel;
            }
            Some(_) => {}
        }
    }

    pub(crate) fn step(&mut self, elapsed: f64, cursor: Option<(f64, f64)>, b: &Bounds) -> OrbitStep {
        let dt = self
            .last_elapsed
            .replace(elapsed)
            .map(|previous| (elapsed - previous).clamp(0.0, MAX_STEP_DT))
            .unwrap_or(0.0);
        self.track_cursor(cursor, dt);
        if dt <= 0.0 {
            return self.snapshot(self.exit, false);
        }
        // bay nhanh thì chia nhỏ bước để lái vẫn mượt và bám được vòng tròn
        let scaled = dt * self.time_scale;
        let n = (scaled / SUB_STEP_DT).ceil().max(1.0);
        let mut step = self.advance(scaled / n, elapsed, b);
        for _ in 1..n as u32 {
            if step.finished {
                break;
            }
            step = self.advance(scaled / n, elapsed, b);
        }
        step
    }

    fn advance(&mut self, dt: f64, elapsed: f64, b: &Bounds) -> OrbitStep {
        if self.exit.is_some() {
            return self.step_exit(dt, b);
        }
        let Some(cur) = self.cursor else {
            // chưa từng biết chuột ở đâu: thôi, lượn ra mặt gần nhất
            self.begin_exit(b);
            return self.step_exit(dt, b);
        };

        let (radius, cruise) = (self.radius, self.cruise);
        let pet = self.center();
        // Đón đầu: bay tới chỗ chuột sắp tới, giảm dần khi đã gần để vào quỹ đạo quanh chỗ chuột thật sự đứng.
        let d_raw = (pet.0 - cur.pos.0).hypot(pet.1 - cur.pos.1);
        let fade = ((d_raw - radius) / (2.0 * radius)).clamp(0.0, 1.0);
        let lead = (d_raw / cruise).min(CHASE_LEAD_S / 0.6 * 0.8).min(CHASE_LEAD_S) / self.time_scale * fade;
        let predicted = (cur.pos.0 + cur.vel.0 * lead, cur.pos.1 + cur.vel.1 * lead);
        let pad = 0.3 * radius + 12.0;
        let center = fit_center(b, self.half, radius + pad, predicted);
        let rel = (pet.0 - center.0, pet.1 - center.1);
        let d = rel.0.hypot(rel.1);
        let bearing = rel.1.atan2(rel.0);

        // vào quỹ đạo: chọn chiều quay thuận với hướng đang bay để khỏi phải bẻ ngược
        if self.orbit_dir == 0.0 && d < ORBIT_CAPTURE_RADII * radius {
            let h = (self.heading.cos(), self.heading.sin());
            let cross = h.0 * (center.1 - pet.1) - h.1 * (center.0 - pet.0);
            self.orbit_dir = if cross.abs() < 1e-6 { self.tie_dir } else { cross.signum() };
            self.captured_at = Some(elapsed);
            self.last_bearing = None;
            self.swept = 0.0;
        }
        if self.orbit_dir != 0.0 {
            let previous = self.last_bearing.replace(bearing);
            if let Some(previous) = previous.filter(|_| d > 0.5 * radius && d < 1.6 * radius) {
                let swept = wrap_pi(bearing - previous) * self.orbit_dir;
                if swept > 0.0 {
                    self.swept += swept.min(0.5);
                }
            }
        }

        let loop_time = std::f64::consts::TAU * radius / (ORBIT_SPEED_FACTOR * cruise);
        let timed_out = match self.captured_at {
            None => elapsed >= self.chase_deadline,
            Some(at) => elapsed - at > ((self.loops + 2.0) * loop_time + 1.0) / self.time_scale,
        };
        if self.swept >= std::f64::consts::TAU * self.loops || timed_out {
            self.begin_exit(b);
            return self.step_exit(dt, b);
        }

        // hướng mong muốn: chưa vào quỹ đạo thì lao tới chỗ chuột; đã vào thì bám vòng tròn (nhìn trước một đoạn)
        let target = if self.orbit_dir == 0.0 {
            center
        } else {
            let a = bearing + self.orbit_dir * ORBIT_LOOKAHEAD_RAD;
            (center.0 + radius * a.cos(), center.1 + radius * a.sin())
        };
        let mut want = (target.0 - pet.0, target.1 - pet.1);
        let len = want.0.hypot(want.1);
        want = if len > 1e-6 { (want.0 / len, want.1 / len) } else { (self.heading.cos(), self.heading.sin()) };
        // gần mép màn hình thì tự lái ra xa mép từ sớm (êm hơn là đâm vào rồi bị chặn)
        let margin = (0.8 * pad).max(20.0);
        for (dist, n) in [
            (self.pos.0 - b.min_x, (1.0, 0.0)),
            (b.max_x - self.pos.0, (-1.0, 0.0)),
            (self.pos.1 - b.min_y, (0.0, 1.0)),
            (b.floor_y - self.pos.1, (0.0, -1.0)),
        ] {
            let w = ((margin - dist) / margin).clamp(0.0, 1.0);
            want = (want.0 + n.0 * w * w * 1.5, want.1 + n.1 * w * w * 1.5);
        }
        let desired = want.1.atan2(want.0);

        // tốc độ: chuột ở xa thì tăng tốc thêm, tới gần thì về tốc độ quay vòng; luôn tăng/giảm dần
        let far = ((d - ORBIT_CAPTURE_RADII * radius) / (4.0 * radius)).clamp(0.0, 1.0);
        let near_speed = if self.orbit_dir == 0.0 { cruise } else { cruise * ORBIT_SPEED_FACTOR };
        let want_speed = near_speed + cruise * CHASE_SPEED_BOOST * far;
        let accel = ACCEL_PER_CRUISE * cruise;
        self.speed += (want_speed - self.speed).clamp(-accel * 1.5 * dt, accel * dt);

        // bẻ hướng: vận tốc góc bị giới hạn theo bán kính cua nhỏ nhất và đổi dần (không giật góc)
        let max_turn = self.speed / (MIN_TURN_RADIUS_FACTOR * radius) + 0.3;
        let want_turn = (TURN_GAIN * wrap_pi(desired - self.heading)).clamp(-max_turn, max_turn);
        self.turn_rate += (want_turn - self.turn_rate) * (1.0 - (-dt / TURN_RESPONSE_S).exp());
        self.heading = wrap_pi(self.heading + self.turn_rate * dt);

        self.pos.0 = (self.pos.0 + self.speed * self.heading.cos() * dt).clamp(b.min_x, b.max_x);
        self.pos.1 = (self.pos.1 + self.speed * self.heading.sin() * dt).clamp(b.min_y, b.floor_y);
        self.snapshot(None, false)
    }

    /// Rời đi: bay thẳng theo hướng đang bay tới mặt đầu tiên gặp phải, chậm dần khi gần tới.
    fn begin_exit(&mut self, b: &Bounds) {
        let direction = (self.heading.cos(), self.heading.sin());
        let (surface, end) = surface_on_ray(b, self.pos, direction).unwrap_or_else(|| nearest_edge(b, self.pos));
        self.exit = Some(OrbitExit { surface, end });
    }

    fn step_exit(&mut self, dt: f64, b: &Bounds) -> OrbitStep {
        let exit = self.exit.unwrap_or_else(|| {
            let (surface, end) = nearest_edge(b, self.pos);
            OrbitExit { surface, end }
        });
        let to_end = (exit.end.0 - self.pos.0, exit.end.1 - self.pos.1);
        let dist = to_end.0.hypot(to_end.1);
        if dist > 1e-6 {
            // mũi quay dần về phía điểm đáp (thường đã trùng hướng đang bay)
            let err = wrap_pi(to_end.1.atan2(to_end.0) - self.heading);
            let max_turn = 6.0 * dt;
            self.heading = wrap_pi(self.heading + err.clamp(-max_turn, max_turn));
        }
        let accel = ACCEL_PER_CRUISE * self.cruise;
        let want_speed = self.cruise.min((EXIT_BRAKE_GAIN * dist).max(EXIT_MIN_SPEED));
        self.speed += (want_speed - self.speed).clamp(-accel * 4.0 * dt, accel * dt);
        let step = self.speed * dt;
        let finished = step >= dist;
        if finished {
            self.pos = exit.end;
        } else {
            self.pos = (self.pos.0 + to_end.0 / dist * step, self.pos.1 + to_end.1 / dist * step);
        }
        self.snapshot(Some(exit), finished)
    }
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
    size: (f64, f64),
    circle_radius_px: (u16, u16),
    r: [f64; 2],
    now: Instant,
) -> Option<Flight> {
    let (w, h) = (b.max_x - b.min_x, b.floor_y - b.min_y);
    if w <= 0.0 || h <= 0.0 || !cursor.0.is_finite() || !cursor.1.is_finite() {
        return None;
    }
    let half = (size.0.max(1.0) / 2.0, size.1.max(1.0) / 2.0);
    let radius = (f64::from(circle_radius_px.0)
        + (f64::from(circle_radius_px.1) - f64::from(circle_radius_px.0)) * r[1].clamp(0.0, 1.0))
    .max(1.0);
    let cruise = size.0.max(1.0) * FLY_SPEED_PER_SIZE;
    let pet = (pos.0 + half.0, pos.1 + half.1);
    let heading = (cursor.1 - pet.1).atan2(cursor.0 - pet.0);
    let dir = if (cursor.0 - pet.0).abs() > 1e-9 {
        (cursor.0 - pet.0).signum()
    } else {
        1.0
    };
    let (to, p2) = nearest_edge(b, pos);

    Some(Flight {
        p0: pos,
        p1: cursor,
        p2,
        style: FlyStyle::CursorOrbit,
        normal: (0.0, 0.0),
        amplitude: radius,
        cursor_orbit: Some(CursorOrbit {
            half,
            radius,
            cruise,
            time_scale: 1.0,
            cursor: Some(SmoothedCursor { pos: cursor, vel: (0.0, 0.0) }),
            pos,
            heading,
            turn_rate: 0.0,
            speed: 0.0,
            last_elapsed: None,
            chase_deadline: FLY_MAX_S,
            orbit_dir: 0.0,
            tie_dir: if r[0] < 0.5 { 1.0 } else { -1.0 },
            captured_at: None,
            last_bearing: None,
            swept: 0.0,
            loops: 1.0,
            exit: None,
        }),
        to,
        dir,
        started_at: now,
        duration: FLY_MAX_S + OPEN_END_S,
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
    let duration = (arc / (pw.max(1.0) * FLY_SPEED_PER_SIZE) * EASE_DURATION_FACTOR).clamp(FLY_MIN_S, FLY_MAX_S);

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

    // ---- Bay theo chuột ----

    const HZ: f64 = 60.0;
    const PET: (f64, f64) = (40.0, 40.0);

    /// Một khung hình của mô phỏng: trạng thái bên trong chuyến bay tại thời điểm `t`.
    #[derive(Clone, Copy)]
    struct Frame {
        t: f64,
        pos: (f64, f64),
        center_to_cursor: f64,
        pose: FlyPose,
        heading: f64,
        speed: f64,
        swept: f64,
        finished: bool,
    }

    /// Chạy chuyến bay theo chuột tới khi đáp xuống (hoặc hết `max_s`); `cursor_at(t)` là vị trí chuột lúc `t`.
    fn run_cursor_flight(
        mut f: Flight,
        b: &Bounds,
        max_s: f64,
        cursor_at: impl Fn(f64) -> (f64, f64),
    ) -> (Vec<Frame>, Flight) {
        let mut frames = Vec::new();
        for i in 1..=(max_s * HZ) as usize {
            let t = i as f64 / HZ;
            let cursor = cursor_at(t);
            let (pos, pose) = f.at_cursor(t, Some(cursor), b);
            let o = f.cursor_orbit.unwrap();
            let center = (pos.0 + PET.0 / 2.0, pos.1 + PET.1 / 2.0);
            let finished = f.duration <= t + 1e-9;
            frames.push(Frame {
                t,
                pos,
                center_to_cursor: (center.0 - cursor.0).hypot(center.1 - cursor.1),
                pose,
                heading: o.heading,
                speed: o.speed,
                swept: o.swept,
                finished,
            });
            if finished {
                break;
            }
        }
        (frames, f)
    }

    fn orbit_flight(b: &Bounds, start: (f64, f64), cursor: (f64, f64), radius: u16) -> Flight {
        plan_cursor_orbit(b, start, cursor, PET, (radius, radius), [0.0, 0.0], Instant::now()).unwrap()
    }

    /// Kiểm tra toàn bộ chuyển động liên tục: tốc độ, hướng bay và vị trí không có cú nhảy nào.
    fn assert_motion_is_smooth(frames: &[Frame], flight: &Flight, b: &Bounds) {
        let o = flight.cursor_orbit.unwrap();
        let dt = 1.0 / HZ;
        let accel = ACCEL_PER_CRUISE * o.cruise;
        let mut prev: Option<Frame> = None;
        for f in frames {
            assert!(f.pos.0 >= b.min_x - 1e-6 && f.pos.0 <= b.max_x + 1e-6, "ra ngoài ngang: {:?}", f.pos);
            assert!(f.pos.1 >= b.min_y - 1e-6 && f.pos.1 <= b.floor_y + 1e-6, "ra ngoài dọc: {:?}", f.pos);
            if let Some(p) = prev {
                let step = (f.pos.0 - p.pos.0).hypot(f.pos.1 - p.pos.1);
                assert!(step <= o.cruise * (1.0 + CHASE_SPEED_BOOST) * dt * 1.05 + 1e-6, "nhảy vị trí {step:.2}px tại t={:.2}", f.t);
                let dv = (f.speed - p.speed).abs();
                assert!(dv <= accel * 4.0 * dt * 1.01 + 1e-6, "tốc độ đổi đột ngột {dv:.2} tại t={:.2}", f.t);
                let dh = wrap_pi(f.heading - p.heading).abs();
                let max_turn = (o.cruise * (1.0 + CHASE_SPEED_BOOST) / (MIN_TURN_RADIUS_FACTOR * o.radius) + 0.3).max(6.0);
                assert!(dh <= max_turn * dt * 1.05 + 1e-9, "góc bay giật {:.1}° tại t={:.2}", dh.to_degrees(), f.t);
            }
            prev = Some(*f);
        }
    }

    #[test]
    fn cursor_flight_takes_off_gradually_instead_of_at_full_speed() {
        let b = bounds();
        let f = orbit_flight(&b, (b.min_x, 280.0), (480.0, 280.0), 100);
        let cruise = f.cursor_orbit.unwrap().cruise;
        let (frames, _) = run_cursor_flight(f, &b, 1.0, |_| (480.0, 280.0));
        assert!(frames[0].speed <= ACCEL_PER_CRUISE * cruise / HZ * 1.01, "tick đầu đã {:.1}px/s", frames[0].speed);
        assert!(frames[5].speed < 0.35 * cruise, "tăng tốc từ từ");
        assert!(frames.last().unwrap().speed > 0.8 * cruise, "sau ~1s đã bay hết tốc");
    }

    #[test]
    fn motion_stays_continuous_when_the_mouse_zigzags_and_teleports() {
        let b = bounds();
        let f = orbit_flight(&b, (b.min_x, 500.0), (480.0, 280.0), 100);
        // chuột lượn sin nhanh, thỉnh thoảng nhảy vụt sang góc khác
        let cursor_at = |t: f64| {
            if (1.5..1.8).contains(&t) {
                (900.0, 60.0)
            } else if (3.0..3.2).contains(&t) {
                (40.0, 500.0)
            } else {
                (480.0 + 300.0 * (1.7 * t).sin(), 280.0 + 200.0 * (2.3 * t).sin())
            }
        };
        let (frames, f) = run_cursor_flight(f, &b, 20.0, cursor_at);
        assert!(frames.len() > 120, "chuyến bay phải kéo dài");
        assert_motion_is_smooth(&frames, &f, &b);
    }

    #[test]
    fn pet_center_orbits_the_cursor_once_then_glides_out_and_lands() {
        let b = bounds();
        let cursor = (500.0, 300.0);
        let radius = 100.0;
        let f = orbit_flight(&b, (b.min_x, 500.0), cursor, radius as u16);
        let (frames, f) = run_cursor_flight(f, &b, 30.0, |_| cursor);
        let last = *frames.last().unwrap();
        assert!(last.finished, "phải kết thúc bằng việc đáp xuống");
        assert!(last.t < FLY_MAX_S + 8.0, "mất {:.1}s", last.t);
        assert_motion_is_smooth(&frames, &f, &b);

        // trong lúc quay, TÂM nhân vật (không phải góc cửa sổ) cách chuột xấp xỉ bán kính vòng
        let ring: Vec<f64> = frames
            .iter()
            .filter(|f| f.swept > 1.0 && f.swept < 5.5)
            .map(|f| f.center_to_cursor)
            .collect();
        assert!(ring.len() > 20, "phải có đoạn quay vòng");
        let mean = ring.iter().sum::<f64>() / ring.len() as f64;
        assert!((mean - radius).abs() < 0.25 * radius, "bán kính quay trung bình {mean:.1}");

        // đã quét đủ một vòng rồi mới rời đi, và đáp đúng điểm / mặt đã báo, không đâm mép (không "chóng mặt")
        assert!(frames.iter().any(|f| f.swept >= std::f64::consts::TAU));
        assert_eq!(last.pos, f.p2);
        let on_edge = |p: (f64, f64)| {
            p.0 == b.min_x || p.0 == b.max_x || p.1 == b.min_y || p.1 == b.floor_y
        };
        assert!(on_edge(f.p2), "điểm đáp phải nằm trên một mặt: {:?}", f.p2);
    }

    #[test]
    fn orbit_follows_a_slowly_moving_mouse_instead_of_staying_behind() {
        let b = bounds();
        let radius = 100.0;
        // chuột trôi sang phải 70 px/s: vòng quay phải trôi theo chứ không ở lại chỗ cũ
        let cursor_at = |t: f64| (250.0 + 70.0 * t, 300.0);
        let f = orbit_flight(&b, (b.min_x, 500.0), cursor_at(0.0), radius as u16);
        let (frames, f) = run_cursor_flight(f, &b, 30.0, cursor_at);
        assert_motion_is_smooth(&frames, &f, &b);
        let ring: Vec<&Frame> = frames.iter().filter(|f| f.swept > 1.0 && f.swept < 5.5).collect();
        assert!(ring.len() > 20);
        for f in ring {
            assert!(f.center_to_cursor < 1.7 * radius, "tụt lại sau chuột {:.0}px tại t={:.1}", f.center_to_cursor, f.t);
        }
    }

    #[test]
    fn mouse_that_cannot_be_caught_makes_the_pet_give_up_and_land_smoothly() {
        let b = bounds();
        let f = orbit_flight(&b, (b.min_x, 500.0), (480.0, 280.0), 100);
        // chuột quét qua lại với tốc độ ~4000 px/s: không thể bắt kịp
        let cursor_at = |t: f64| (480.0 + 440.0 * (9.0 * t).sin(), 280.0 + 240.0 * (7.0 * t).cos());
        let (frames, f) = run_cursor_flight(f, &b, 30.0, cursor_at);
        let last = *frames.last().unwrap();
        assert!(last.finished, "phải bỏ cuộc và đáp xuống");
        assert!(last.t < FLY_MAX_S + 8.0, "mất {:.1}s", last.t);
        assert_motion_is_smooth(&frames, &f, &b);
    }

    #[test]
    fn cursor_in_a_corner_never_pushes_the_pet_off_screen() {
        let b = bounds();
        for corner in [(2.0, 2.0), (958.0, 2.0), (2.0, 558.0), (958.0, 558.0)] {
            let f = orbit_flight(&b, (480.0, 280.0), corner, 120);
            let (frames, f) = run_cursor_flight(f, &b, 30.0, |_| corner);
            assert!(frames.last().unwrap().finished, "góc {corner:?}");
            assert_motion_is_smooth(&frames, &f, &b);
        }
    }

    #[test]
    fn nose_turns_around_by_flipping_the_facing_not_by_going_upside_down() {
        let b = bounds();
        let f = orbit_flight(&b, (b.min_x, 500.0), (500.0, 300.0), 100);
        let (frames, _) = run_cursor_flight(f, &b, 30.0, |_| (500.0, 300.0));
        let mut flips = 0;
        let mut prev_dir = frames[0].pose.dir;
        for f in &frames {
            // 110° từ hướng nhìn + một chút trễ của một tick là cùng
            assert!(f.pose.side.abs() <= 125.0, "lộn ngược: {:.0}° tại t={:.2}", f.pose.side, f.t);
            if f.pose.dir != prev_dir {
                flips += 1;
                prev_dir = f.pose.dir;
            }
        }
        assert!(flips >= 1, "quay một vòng thì phải quay mặt ít nhất một lần");
    }

    #[test]
    fn without_any_cursor_reading_the_flight_still_ends() {
        let b = bounds();
        let mut f = orbit_flight(&b, (b.min_x, 500.0), (500.0, 300.0), 100);
        let mut landed = false;
        for i in 1..=(30.0 * HZ) as usize {
            let t = i as f64 / HZ;
            f.at_cursor(t, None, &b); // không đọc được chuột: dùng chỗ chuột lúc cất cánh
            if f.duration <= t + 1e-9 {
                landed = true;
                break;
            }
        }
        assert!(landed);
    }

    #[test]
    fn ease_has_zero_velocity_and_acceleration_at_both_ends() {
        // smootherstep: sát hai đầu tiến độ ~ t³ chứ không phải t² → cất / hạ cánh không bị giật
        assert!(ease(0.02) < 1e-4, "{}", ease(0.02));
        assert!(1.0 - ease(0.98) < 1e-4);
        assert!((ease(0.5) - 0.5).abs() < 1e-12);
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