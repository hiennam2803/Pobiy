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

/// Một tick đi bộ: tiến theo `walk_dir`, báo lại nếu vừa vòng qua góc sang mặt khác.
pub(crate) fn step_walk(s: &mut Sim, geo: &Geo, b: &Bounds, dt: f64, ev: &mut TickEvents) {
    let step_px = s.walk_dir * geo.pw * WALK_SPEED_PER_SIZE * dt.min(s.cfg.max_dt);
    // đứng trên mép cửa sổ thì không vòng góc sang "tường": tới mép kệ là quay đầu
    let follow_corners = s.body.surface.is_some() && s.platform.is_none();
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
