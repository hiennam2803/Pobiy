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
