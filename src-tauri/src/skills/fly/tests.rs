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
