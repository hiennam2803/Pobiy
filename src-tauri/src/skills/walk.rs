//! Đi dọc các mặt (sàn / tường / trần) và vòng qua góc.

use crate::common::config::WALK_SPEED_PER_SIZE;
use crate::sim::geometry::Geo;
use crate::sim::physics::{Body, Bounds, Surface};
use crate::sim::Sim;
use crate::common::events::TickEvents;

pub(crate) fn advance_walk(
    body: &mut Body,
    walk_dir: &mut f64,
    distance: f64,
    bounds: &Bounds,
    follow_corners: bool,
) -> Option<Surface> {
    let surface = body.surface.unwrap_or(Surface::Floor);
    let (position, min, max) = match surface {
        Surface::Floor | Surface::Ceiling => (body.x, bounds.min_x, bounds.max_x),
        Surface::Left | Surface::Right => (body.y, bounds.min_y, bounds.floor_y),
    };
    let next = position + *walk_dir * distance;

    if follow_corners && (next < min || next > max) {
        let crossed_max = next > max;
        let overrun = if crossed_max { next - max } else { min - next };
        let (next_surface, next_dir, x, y) = match (surface, crossed_max) {
            (Surface::Floor, true) => (
                Surface::Right,
                -1.0,
                bounds.max_x,
                bounds.floor_y - overrun,
            ),
            (Surface::Floor, false) => (
                Surface::Left,
                -1.0,
                bounds.min_x,
                bounds.floor_y - overrun,
            ),
            (Surface::Right, true) => (
                Surface::Floor,
                -1.0,
                bounds.max_x - overrun,
                bounds.floor_y,
            ),
            (Surface::Right, false) => (
                Surface::Ceiling,
                -1.0,
                bounds.max_x - overrun,
                bounds.min_y,
            ),
            (Surface::Ceiling, true) => (
                Surface::Right,
                1.0,
                bounds.max_x,
                bounds.min_y + overrun,
            ),
            (Surface::Ceiling, false) => (
                Surface::Left,
                1.0,
                bounds.min_x,
                bounds.min_y + overrun,
            ),
            (Surface::Left, true) => (
                Surface::Floor,
                1.0,
                bounds.min_x + overrun,
                bounds.floor_y,
            ),
            (Surface::Left, false) => (
                Surface::Ceiling,
                1.0,
                bounds.min_x + overrun,
                bounds.min_y,
            ),
        };
        body.x = x;
        body.y = y;
        body.surface = Some(next_surface);
        *walk_dir = next_dir;
        return Some(next_surface);
    }

    let next = next.clamp(min, max);
    if next <= min {
        *walk_dir = 1.0;
    } else if next >= max {
        *walk_dir = -1.0;
    }
    match surface {
        Surface::Floor => {
            body.x = next;
            body.y = bounds.floor_y;
        }
        Surface::Ceiling => {
            body.x = next;
            body.y = bounds.min_y;
        }
        Surface::Left => {
            body.x = bounds.min_x;
            body.y = next;
        }
        Surface::Right => {
            body.x = bounds.max_x;
            body.y = next;
        }
    }
    None
}

/// Hướng nhìn của sprite khi đi theo `walk_dir` trên mặt `surface`: +1 = sang phải, -1 = sang trái,
/// tính theo hệ trục của CHÍNH sprite. Sprite đã được xoay theo mặt bám (sàn 0°, tường trái 90°,
/// tường phải -90°, trần 180°) nên lật ngang trong hệ trục này là đúng trên cả 4 mặt.
/// Đi hết một góc thì mặt và `walk_dir` cùng đổi, hướng nhìn vẫn giữ nguyên (không bị lật giữa chừng).
pub(crate) fn facing_for(surface: Surface, walk_dir: f64) -> f64 {
    let d = if walk_dir < 0.0 { -1.0 } else { 1.0 };
    match surface {
        Surface::Floor | Surface::Left => d,
        Surface::Right | Surface::Ceiling => -d,
    }
}

impl Sim {
    /// Hướng nhìn mới (±1) cần báo cho frontend: `Some` khi đang đi và khác lần báo trước,
    /// `None` khi đứng yên (giữ hướng cũ) hoặc hướng không đổi.
    pub(crate) fn facing_change(&mut self) -> Option<f64> {
        if self.walk_dir == 0.0 {
            return None;
        }
        let surface = self.body.surface.unwrap_or(Surface::Floor);
        let facing = facing_for(surface, self.walk_dir);
        if facing == self.facing_sent {
            return None;
        }
        self.facing_sent = facing;
        Some(facing)
    }
}

/// Một tick đi bộ: tiến theo `walk_dir`, báo lại nếu vừa vòng qua góc sang mặt khác.
pub(crate) fn step_walk(s: &mut Sim, geo: &Geo, b: &Bounds, dt: f64, ev: &mut TickEvents) {
    let step_px = s.walk_dir * geo.pw * WALK_SPEED_PER_SIZE * s.walk_speed_mult * dt.min(s.cfg.max_dt);
    // đứng trên mép cửa sổ thì không vòng góc sang "tường": tới mép kệ là quay đầu.
    // Ở cả chế độ Nảy lẫn Bám, pet đang ở sàn thật đều được bò lên tường/trần (trước đây chế độ
    // Nảy có `surface == None` nên tới góc là quay đầu, không bò lên viền được).
    let follow_corners = s.platform.is_none();
    let changed_surface = {
        let Sim { body, walk_dir, .. } = &mut *s;
        advance_walk(body, walk_dir, step_px.abs(), b, follow_corners)
    };
    if let Some(surface) = changed_surface {
        ev.walked_surface = Some(surface.as_str());
    }
}

#[cfg(test)]
mod walk_tests {
    use super::*;

    #[test]
    fn walking_crosses_each_corner_and_changes_surface() {
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let cases = [
            (Surface::Floor, 99.0, 100.0, 1.0, Surface::Right, 100.0, 99.0, -1.0),
            (Surface::Floor, 1.0, 100.0, -1.0, Surface::Left, 0.0, 99.0, -1.0),
            (Surface::Right, 100.0, 1.0, -1.0, Surface::Ceiling, 99.0, 0.0, -1.0),
            (Surface::Right, 100.0, 99.0, 1.0, Surface::Floor, 99.0, 100.0, -1.0),
            (Surface::Ceiling, 99.0, 0.0, 1.0, Surface::Right, 100.0, 1.0, 1.0),
            (Surface::Ceiling, 1.0, 0.0, -1.0, Surface::Left, 0.0, 1.0, 1.0),
            (Surface::Left, 0.0, 1.0, -1.0, Surface::Ceiling, 1.0, 0.0, 1.0),
            (Surface::Left, 0.0, 99.0, 1.0, Surface::Floor, 1.0, 100.0, 1.0),
        ];

        for (start, x, y, dir, expected, expected_x, expected_y, expected_dir) in cases {
            let mut body = Body {
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                settled: true,
                surface: Some(start),
            };
            let mut walk_dir = dir;
            let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, true);

            assert_eq!(changed, Some(expected));
            assert_eq!(body.surface, Some(expected));
            assert_eq!((body.x, body.y), (expected_x, expected_y));
            assert_eq!(walk_dir, expected_dir);
        }
    }

    #[test]
    fn facing_is_per_surface_and_keeps_through_every_corner() {
        // (mặt, walk_dir) → hướng nhìn theo hệ trục sprite
        let table = [
            (Surface::Floor, 1.0, 1.0),
            (Surface::Floor, -1.0, -1.0),
            (Surface::Left, 1.0, 1.0),
            (Surface::Left, -1.0, -1.0),
            (Surface::Right, 1.0, -1.0),
            (Surface::Right, -1.0, 1.0),
            (Surface::Ceiling, 1.0, -1.0),
            (Surface::Ceiling, -1.0, 1.0),
        ];
        for (surface, dir, expected) in table {
            assert_eq!(facing_for(surface, dir), expected, "{surface:?} dir {dir}");
        }

        // đi qua từng góc (cùng 8 ca với test vòng góc): hướng nhìn trước và sau phải bằng nhau
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let cases = [
            (Surface::Floor, 99.0, 100.0, 1.0),
            (Surface::Floor, 1.0, 100.0, -1.0),
            (Surface::Right, 100.0, 1.0, -1.0),
            (Surface::Right, 100.0, 99.0, 1.0),
            (Surface::Ceiling, 99.0, 0.0, 1.0),
            (Surface::Ceiling, 1.0, 0.0, -1.0),
            (Surface::Left, 0.0, 1.0, -1.0),
            (Surface::Left, 0.0, 99.0, 1.0),
        ];
        for (start, x, y, dir) in cases {
            let mut body = Body { x, y, vx: 0.0, vy: 0.0, settled: true, surface: Some(start) };
            let mut walk_dir = dir;
            let before = facing_for(start, walk_dir);
            let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, true);
            let after = facing_for(changed.expect("phải vòng qua góc"), walk_dir);
            assert_eq!(before, after, "đổi hướng nhìn khi vòng góc từ {start:?}");
        }
    }

    #[test]
    fn facing_change_reports_only_when_walking_and_direction_changed() {
        let mut s = Sim::new(1);
        s.body.surface = Some(Surface::Floor);

        s.walk_dir = 0.0;
        assert_eq!(s.facing_change(), None, "đứng yên thì không báo");

        s.walk_dir = 1.0;
        assert_eq!(s.facing_change(), None, "mặc định đã nhìn sang phải");

        s.walk_dir = -1.0;
        assert_eq!(s.facing_change(), Some(-1.0), "quay đầu sang trái");
        assert_eq!(s.facing_change(), None, "không báo lặp");

        s.walk_dir = 0.0;
        assert_eq!(s.facing_change(), None, "dừng lại: giữ hướng cũ");

        // lên tường phải rồi đi xuống (walk_dir = +1) thì sprite nhìn sang trái (theo hệ trục sprite)
        s.body.surface = Some(Surface::Right);
        s.walk_dir = 1.0;
        assert_eq!(s.facing_change(), None, "vẫn nhìn sang trái");
    }

    #[test]
    fn bounce_mode_pet_with_no_surface_still_climbs_the_wall() {
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let mut body = Body::at(99.0, 100.0, 0.0, 0.0);
        body.settled = true; // đã nảy xong, surface = None
        let mut walk_dir = 1.0;
        let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, true);
        assert_eq!(changed, Some(Surface::Right));
        assert_eq!((body.x, body.y), (100.0, 99.0));
    }

    #[test]
    fn step_walk_climbs_in_bounce_mode_but_not_on_a_window_ledge() {
        use crate::sim::geometry::Geo;
        let geo = Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 };
        let b = Bounds { min_x: 0.0, max_x: 960.0, min_y: 0.0, floor_y: 560.0 };
        let mut s = Sim::new(1);
        s.geo = Some(geo);
        s.body = Body { x: 959.9, y: 560.0, vx: 0.0, vy: 0.0, settled: true, surface: None };
        s.walk_dir = 1.0;
        let mut ev = TickEvents::default();
        step_walk(&mut s, &geo, &b, 0.05, &mut ev);
        assert_eq!(s.body.surface, Some(Surface::Right), "phải bò lên tường phải");
        assert_eq!(ev.walked_surface, Some("right"));
    }

    #[test]
    fn bouncing_pet_reverses_at_floor_edge_without_attaching_to_wall() {
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let mut body = Body::at(99.0, 100.0, 0.0, 0.0);
        body.settled = true;
        let mut walk_dir = 1.0;

        let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, false);

        assert_eq!(changed, None);
        assert_eq!(body.surface, None);
        assert_eq!((body.x, body.y), (100.0, 100.0));
        assert_eq!(walk_dir, -1.0);
    }
}