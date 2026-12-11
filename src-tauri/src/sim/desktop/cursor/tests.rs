use super::*;
use crate::skills::walk::{advance_walk, step_walk};
use std::time::Duration;

fn bounds() -> Bounds {
    Bounds { min_x: 0.0, max_x: 960.0, min_y: 0.0, floor_y: 560.0 }
}

fn geo() -> Geo {
    Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 }
}

/// Sim đứng yên trên sàn giữa màn hình 1000×600, không ngủ, con trỏ nằm yên ở `cursor` đã 6 giây.
fn sim_at(x: f64, cursor: (f64, f64)) -> (Sim, Instant) {
    let mut s = Sim::new(42);
    s.geo = Some(geo());
    s.body = Body { x, y: 560.0, vx: 0.0, vy: 0.0, settled: true, surface: Some(Surface::Floor) };
    s.sleep_enabled = false;
    s.night_sleep = false;
    s.chase_enabled = true;
    s.chase_chance = 100;
    s.chase_max_s = 60;
    s.cursor_zone_pct = 100; // các test cũ dùng cả màn hình; vùng giữa có test riêng
    let t0 = Instant::now();
    s.cursor.note(t0, 100.0, 100.0);
    s.cursor.note(t0 + Duration::from_millis(20), cursor.0, cursor.1); // dừng ở đây
    for i in 1..=6 {
        s.cursor.note(t0 + Duration::from_secs(i), cursor.0, cursor.1); // và đứng yên
    }
    let now = t0 + Duration::from_secs(6);
    s.next_change = now;
    (s, now)
}

// ----- hình học -----
#[test]
fn walk_dir_matches_perimeter_direction_everywhere() {
    // Đi theo chiều +p (hoặc -p) thì p phải thật sự tăng (hoặc giảm), kể cả khi vòng qua góc.
    let b = bounds();
    let len = perimeter_len(&b);
    let starts = [
        (Surface::Floor, 500.0, 560.0),
        (Surface::Floor, 950.0, 560.0), // sát góc phải-dưới
        (Surface::Right, 960.0, 300.0),
        (Surface::Right, 960.0, 10.0), // sát góc phải-trên
        (Surface::Ceiling, 500.0, 0.0),
        (Surface::Ceiling, 10.0, 0.0), // sát góc trái-trên
        (Surface::Left, 0.0, 300.0),
        (Surface::Left, 0.0, 550.0), // sát góc trái-dưới
    ];
    for (surface, x, y) in starts {
        for dir_p in [1.0, -1.0] {
            let mut body = Body { x, y, vx: 0.0, vy: 0.0, settled: true, surface: Some(surface) };
            let mut walk_dir = walk_dir_for(surface, dir_p);
            let p0 = perimeter_pos(surface, x, y, &b);
            advance_walk(&mut body, &mut walk_dir, 30.0, &b, true);
            let p1 = perimeter_pos(body.surface.unwrap(), body.x, body.y, &b);
            let moved = signed_dist(p0, p1, len);
            assert!(
                (moved - dir_p * 30.0).abs() < 1e-6,
                "{surface:?} ({x},{y}) dir {dir_p}: đi được {moved}"
            );
        }
    }
}

#[test]
fn signed_dist_takes_the_short_way_round() {
    assert_eq!(signed_dist(10.0, 30.0, 100.0), 20.0);
    assert_eq!(signed_dist(30.0, 10.0, 100.0), -20.0);
    assert_eq!(signed_dist(10.0, 90.0, 100.0), -20.0); // qua điểm 0 gần hơn
    assert_eq!(signed_dist(90.0, 10.0, 100.0), 20.0);
}

#[test]
fn nearest_surface_follows_the_closest_edge() {
    let b = bounds();
    assert_eq!(nearest_surface(480.0, 540.0, &b, None), Surface::Floor);
    assert_eq!(nearest_surface(480.0, 10.0, &b, None), Surface::Ceiling);
    assert_eq!(nearest_surface(10.0, 300.0, &b, None), Surface::Left);
    assert_eq!(nearest_surface(950.0, 300.0, &b, None), Surface::Right);
}

#[test]
fn nearest_surface_has_hysteresis() {
    let b = bounds();
    // gần trần (100) hơn tường trái (110) nhưng chưa vượt độ trễ → giữ tường trái đang đuổi
    assert_eq!(nearest_surface(110.0, 100.0, &b, None), Surface::Ceiling);
    assert_eq!(nearest_surface(110.0, 100.0, &b, Some(Surface::Left)), Surface::Left);
    // trần gần hơn hẳn → đổi
    assert_eq!(nearest_surface(300.0, 5.0, &b, Some(Surface::Left)), Surface::Ceiling);
}

#[test]
fn projection_lands_on_the_surface() {
    let b = bounds();
    assert_eq!(project_on(Surface::Floor, 300.0, 100.0, &b), (300.0, 560.0));
    assert_eq!(project_on(Surface::Ceiling, 300.0, 100.0, &b), (300.0, 0.0));
    assert_eq!(project_on(Surface::Left, 300.0, 100.0, &b), (0.0, 100.0));
    assert_eq!(project_on(Surface::Right, 300.0, 100.0, &b), (960.0, 100.0));
}

// ----- theo dõi con trỏ & giật mình -----
#[test]
fn cursor_speed_and_recent_motion() {
    let mut c = CursorTrack::default();
    let t = Instant::now();
    c.note(t, 0.0, 0.0);
    for i in 1..=10 {
        c.note(t + Duration::from_millis(50 * i), 100.0 * i as f64, 0.0); // 2000 px/s
    }
    assert!(c.speed() > 1500.0, "tốc độ {}", c.speed());
    let end = t + Duration::from_millis(500);
    assert!(c.moved_within(end, 1.0));
    assert!(!c.moved_within(end + Duration::from_secs(10), 5.0));
    // đứng yên một lúc thì tốc độ rơi về ~0
    for i in 1..=6 {
        c.note(end + Duration::from_millis(50 * i), 1000.0, 0.0);
    }
    assert!(c.speed() < 100.0, "tốc độ {}", c.speed());
}

#[test]
fn startle_needs_speed_distance_and_direction() {
    let pet = (500.0, 500.0);
    // lao nhanh thẳng về phía pet, trong tầm
    assert!(startle_hit((2500.0, 0.0), (350.0, 500.0), pet));
    // quá chậm
    assert!(!startle_hit((800.0, 0.0), (350.0, 500.0), pet));
    // quá xa
    assert!(!startle_hit((2500.0, 0.0), (100.0, 500.0), pet));
    // nhanh nhưng đi ra xa pet
    assert!(!startle_hit((-2500.0, 0.0), (350.0, 500.0), pet));
    // nhanh nhưng đi ngang qua (vuông góc)
    assert!(!startle_hit((0.0, 2500.0), (350.0, 400.0), pet));
    // đè sát lên pet
    assert!(startle_hit((0.0, 2500.0), (500.0, 500.0), pet));
}

#[test]
fn startle_has_cooldown_and_stops_the_pet() {
    let (mut s, t0) = sim_at(480.0, (0.0, 0.0));
    s.startle_enabled = true;
    // chuột lao nhanh vào pet (pet ở tâm ~ (500, 580))
    let mut c = CursorTrack::default();
    c.note(t0, 200.0, 580.0);
    c.note(t0 + Duration::from_millis(50), 400.0, 580.0);
    c.note(t0 + Duration::from_millis(100), 600.0 - 100.0, 580.0);
    s.cursor = c;
    let now = t0 + Duration::from_millis(110);
    assert!(s.startle_due(now));
    s.walk_dir = 1.0;
    s.startle(now);
    assert_eq!(s.walk_dir, 0.0);
    assert!(!s.active);
    assert!(!s.startle_due(now + Duration::from_secs(1)), "đang trong thời gian chờ");
    // Hết thời gian nghỉ tối đa (+ thời lượng giữ) thì giật mình lại được.
    let later = now + Duration::from_secs(u64::from(s.reaction_cd_max_s) + 3);
    let mut c = CursorTrack::default();
    c.note(later, 200.0, 580.0);
    c.note(later + Duration::from_millis(50), 400.0, 580.0);
    c.note(later + Duration::from_millis(100), 600.0 - 100.0, 580.0);
    s.cursor = c;
    assert!(s.startle_due(later + Duration::from_millis(110)), "hết thời gian nghỉ");
}

// ----- đuổi theo -----
#[test]
fn chase_reaches_the_projection_on_the_nearest_surface() {
    // Con trỏ gần trần (y=40) và lệch phải: pet phải bò lên tường phải rồi đi dọc trần tới dưới con trỏ.
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    let g = geo();
    let b = s.bounds().unwrap();
    let mut now = t0;
    let mut started = false;
    let dt = 1.0 / 30.0;
    let mut finished = false;
    for _ in 0..(60 * 30) {
        now += Duration::from_secs_f64(dt);
        let anim = s.behavior_tick(now);
        if anim == Some("walk") {
            started = true;
        }
        if s.walk_dir != 0.0 && s.body.settled {
            let mut ev = TickEvents::default();
            step_walk(&mut s, &g, &b, dt, &mut ev);
        }
        if started && s.chase.is_none() {
            finished = true;
            break;
        }
    }
    assert!(started, "phải bắt đầu đuổi");
    assert!(finished, "phải tới nơi trong 60 giây");
    assert_eq!(s.body.surface, Some(Surface::Ceiling));
    assert!((s.body.x + 20.0 - 900.0).abs() <= 45.0, "dừng tại x = {}", s.body.x);
    assert_eq!(s.walk_dir, 0.0);
}

#[test]
fn chase_gives_up_when_deadline_passes() {
    let (mut s, t0) = sim_at(0.0, (950.0, 580.0));
    s.chase_max_s = CHASE_MAX_S_MIN; // 1 giây: không thể tới được
    s.chase_min_s = CHASE_MAX_S_MIN;
    let g = geo();
    let b = s.bounds().unwrap();
    let mut now = t0;
    let dt = 1.0 / 30.0;
    let mut started = false;
    let mut gave_up = false;
    for _ in 0..(10 * 30) {
        now += Duration::from_secs_f64(dt);
        let anim = s.behavior_tick(now);
        if anim == Some("walk") {
            started = true;
        }
        if started && anim == Some("idle") {
            gave_up = true;
            break;
        }
        if s.walk_dir != 0.0 && s.body.settled {
            let mut ev = TickEvents::default();
            step_walk(&mut s, &g, &b, dt, &mut ev);
        }
    }
    assert!(started && gave_up);
    assert!(s.chase.is_none());
    assert_eq!(s.walk_dir, 0.0);
    assert!(s.body.x < 400.0, "chỉ đi được một đoạn ngắn, x = {}", s.body.x);
}

#[test]
fn chase_does_not_start_when_disabled_idle_or_already_close() {
    // tắt
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    s.chase_enabled = false;
    assert!(!s.try_start_chase(t0));
    // con trỏ đang di chuyển: không chạy lại gần
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    s.cursor.note(t0 + Duration::from_millis(50), 700.0, 100.0);
    s.cursor.note(t0 + Duration::from_millis(100), 650.0, 120.0);
    assert!(!s.try_start_chase(t0 + Duration::from_millis(150)));
    // mới dừng chưa tới 5 giây: vẫn chưa chạy
    s.cursor.note(t0 + Duration::from_secs(3), 650.0, 120.0);
    assert!(!s.try_start_chase(t0 + Duration::from_secs(3)));
    // đứng yên đủ 5 giây: chạy
    s.cursor.note(t0 + Duration::from_secs(5), 650.0, 120.0);
    assert!(s.try_start_chase(t0 + Duration::from_millis(5200)));
    // đang đứng sát điểm chiếu
    let (mut s, t0) = sim_at(480.0, (500.0, 580.0));
    assert!(!s.try_start_chase(t0));
    // đứng trên mép cửa sổ
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    s.platform = Some(crate::sim::perch::Platform { hwnd: 1, left: 100.0, right: 300.0, top: 300.0 });
    assert!(!s.try_start_chase(t0));
}

#[test]
fn slow_creep_still_counts_as_standing_still() {
    // nhích 1 px mỗi 100 ms (rất chậm, tổng chưa tới ngưỡng) vẫn là đứng yên
    let mut c = CursorTrack::default();
    let t = Instant::now();
    for i in 0..40 {
        c.note(t + Duration::from_millis(100 * i), 300.0 + (i as f64) * 0.1, 300.0);
    }
    assert!(c.still_for(t + Duration::from_millis(4000)) >= 3.9);
    // nhích xa hơn ngưỡng thì mốc dời đi
    c.note(t + Duration::from_millis(4100), 300.0 + 2.0 * CURSOR_STILL_PX, 300.0);
    assert!(c.still_for(t + Duration::from_millis(4150)) < 0.2);
}

#[test]
fn chase_stops_when_the_cursor_moves_again() {
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    assert!(s.try_start_chase(t0));
    assert!(s.chase.is_some() && s.walk_dir != 0.0);
    // một lúc sau, người dùng di chuyển chuột
    let now = t0 + Duration::from_secs(2);
    s.cursor.note(now, 900.0 - 3.0 * CURSOR_STILL_PX, 40.0);
    let anim = s.behavior_tick(now + Duration::from_millis(50));
    assert_eq!(anim, Some("idle"));
    assert!(s.chase.is_none());
    assert_eq!(s.walk_dir, 0.0);
}

#[test]
fn chase_chance_zero_never_starts() {
    let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
    s.chase_chance = 0;
    for _ in 0..50 {
        assert!(!s.try_start_chase(t0));
    }
}

// ----- tơ kéo con trỏ -----
fn sim_pulling() -> (Sim, Instant) {
    let (mut s, t0) = sim_at(480.0, (200.0, 300.0));
    s.skill = SpecialSkill::Swing;
    s.web_pull_enabled = true;
    s.web_pull_chance = 100;
    // con trỏ đứng yên một lúc → tốc độ làm mượt rơi về gần 0
    for i in 1..=8 {
        s.cursor.note(t0 + Duration::from_millis(50 * i), 200.0, 300.0);
    }
    let now = t0 + Duration::from_millis(420);
    assert!(s.try_start_pull(now));
    (s, now)
}

#[test]
fn pull_only_in_swing_mode_when_enabled_and_cursor_calm() {
    let (mut s, t0) = sim_at(480.0, (200.0, 300.0));
    s.web_pull_enabled = true;
    s.web_pull_chance = 100;
    s.skill = SpecialSkill::None;
    assert!(!s.try_start_pull(t0)); // không phải Đu tơ
    s.skill = SpecialSkill::Swing;
    s.web_pull_enabled = false;
    assert!(!s.try_start_pull(t0)); // công tắc tắt
    s.web_pull_enabled = true;
    // chuột đang lao nhanh → không giành quyền
    s.cursor.note(t0 + Duration::from_millis(50), 600.0, 300.0);
    s.cursor.note(t0 + Duration::from_millis(100), 1000.0, 300.0);
    assert!(!s.try_start_pull(t0 + Duration::from_millis(100)));
}

#[test]
fn pull_drags_cursor_toward_the_pet_then_finishes() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let (cx, cy) = (200.0, 300.0);
    let (px, py) = (s.body.x + 20.0, s.body.y + 20.0);
    let mut last_dist = (px - cx).hypot(py - cy);
    let mut cursor = (cx, cy);
    let mut now = t0;
    let mut done = false;
    for _ in 0..1000 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some(cursor), &mut ev);
        assert!(!ev.flung, "không bị giật thì không được quăng");
        if let Some(c) = ev.cursor_set {
            let d = (px - c.0).hypot(py - c.1);
            assert!(d <= last_dist + 1e-6, "con trỏ phải tiến dần về pet");
            last_dist = d;
            cursor = c; // con trỏ thật đúng bằng chỗ mình đặt
        }
        assert!(ev.swing_line.is_some() || ev.pull_finished);
        if ev.pull_finished {
            done = true;
            break;
        }
    }
    assert!(done, "kéo xong trước 1000 khung × 16 ms");
    assert!(last_dist <= PULL_ARRIVE_PX + 1.0, "con trỏ dừng sát tâm pet, còn cách {last_dist}");
    assert!(s.pull.is_none() && !s.active);
}

#[test]
fn pull_is_slow_and_scales_with_distance() {
    // Không khung hình nào được dời con trỏ quá nhanh: ngay cả lúc nhanh nhất (giữa đường, easing)
    // vẫn dưới ~2× tốc độ trung bình, tức xa mức "vọt" của 1 giây trước đây.
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let mut now = t0;
    let mut cursor = (200.0, 300.0);
    let mut max_step = 0.0_f64;
    let mut frames = 0;
    for _ in 0..800 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some(cursor), &mut ev);
        if let Some(c) = ev.cursor_set {
            max_step = max_step.max((c.0 - cursor.0).hypot(c.1 - cursor.1));
            cursor = c;
        }
        frames += 1;
        if ev.pull_finished {
            break;
        }
    }
    let secs = frames as f64 * 0.016;
    assert!(secs >= PULL_MIN_MS / 1000.0, "kéo quá nhanh: {secs} giây");
    let peak_speed = max_step / 0.016;
    assert!(peak_speed <= 2.0 * PULL_SPEED_PX_S, "đỉnh tốc độ {peak_speed} px/s");
}

#[test]
fn yanking_the_cursor_snaps_the_web_and_flings_the_pet() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let mut now = t0;
    let mut cursor = (200.0, 300.0);
    for _ in 0..60 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some(cursor), &mut ev);
        cursor = ev.cursor_set.unwrap_or(cursor);
    }
    assert!(s.pull.is_some(), "vẫn đang kéo");
    now += Duration::from_millis(16);
    let yanked = (cursor.0 - 150.0, cursor.1); // giật sang trái 150 px trong một khung hình
    let mut ev = TickEvents::default();
    s.step_pull(&g, now, Some(yanked), &mut ev);
    assert!(ev.flung && ev.cursor_set.is_none());
    assert!(s.pull.is_none() && s.active && !s.body.settled);
    assert!(s.body.vx < 0.0, "quăng theo hướng giật (sang trái), vx = {}", s.body.vx);
    assert!(s.body.vx.hypot(s.body.vy) <= s.cfg.max_speed + 1e-6, "bị chặn bởi max_speed");
}

#[test]
fn pull_never_jerks_the_cursor_even_when_hand_nudges_it() {
    // Tay người dùng nhích chuột vài px mỗi khung: con trỏ vẫn đi tiếp từ chỗ thật, không giật lại.
    let (mut s, t0) = sim_pulling();
    s.pull_tune.stiffness = 0.0; // dây mềm: chuột đi theo tay
    let g = geo();
    let mut now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16);
    let mut cursor = (200.0, 300.0);
    let mut max_step = 0.0_f64;
    for i in 0..400 {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        let nudged = (cursor.0 + if i % 2 == 0 { 6.0 } else { -6.0 }, cursor.1);
        s.step_pull(&g, now, Some(nudged), &mut ev);
        assert!(!ev.flung);
        if let Some(c) = ev.cursor_set {
            max_step = max_step.max((c.0 - nudged.0).hypot(c.1 - nudged.1));
            cursor = c;
        }
        if ev.pull_finished {
            break;
        }
    }
    assert!(max_step <= 3.0, "mỗi khung chỉ dời vài px, thấy {max_step}");
}

#[test]
fn stiff_web_holds_the_cursor_and_soft_web_lets_it_follow_the_hand() {
    // người dùng nhích chuột 15 px sang phải trong một khung (chưa đủ để đứt tơ)
    let offset_after_nudge = |stiffness: f64| {
        let (mut s, t0) = sim_pulling();
        s.pull_tune.stiffness = stiffness;
        let g = geo();
        let now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
        let set = ev.cursor_set.unwrap();
        let mut ev = TickEvents::default();
        s.step_pull(&g, now + Duration::from_millis(16), Some((set.0 + 15.0, set.1)), &mut ev);
        assert!(!ev.flung && ev.cursor_set.is_some());
        ev.cursor_set.unwrap().0 - set.0 // con trỏ được đặt lệch bao nhiêu px so với đường tơ
    };
    let soft = offset_after_nudge(0.0);
    let stiff = offset_after_nudge(1.0);
    assert!(soft > 14.0, "dây mềm: chuột theo tay, lệch {soft}");
    assert!(stiff.abs() < 2.0, "dây cứng: giữ chặt, lệch {stiff}");
}

#[test]
fn web_is_shot_to_the_cursor_before_pulling() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let (px, py) = (s.body.x + 20.0, s.body.y + 20.0);
    let mut last_len = 0.0;
    let mut now = t0;
    // trong 0,6 giây đầu: tơ vươn dài dần tới con trỏ, con trỏ KHÔNG bị dời
    while now < t0 + Duration::from_millis(PULL_SHOOT_MS - 20) {
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
        assert!(ev.cursor_set.is_none(), "chưa được kéo khi tơ chưa dính");
        let l = ev.swing_line.expect("phải vẽ tơ đang vươn");
        let len = (l.pet_x - px).hypot(l.pet_y - py);
        assert!(len >= last_len - 1e-6, "tơ chỉ dài thêm");
        assert_eq!((l.anchor_x, l.anchor_y), (px, py), "đầu tơ gắn ở tâm pet");
        last_len = len;
    }
    let full = (200.0 - px).hypot(300.0 - py);
    assert!(last_len > 0.9 * full, "tơ gần chạm con trỏ ({last_len} / {full})");
    // sau khi dính: bắt đầu kéo
    now += Duration::from_millis(100);
    let mut ev = TickEvents::default();
    s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
    assert!(ev.cursor_set.is_some() && !ev.flung);
}

#[test]
fn cursor_dodging_the_shot_cancels_without_fling() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let now = t0 + Duration::from_millis(100);
    // người dùng giật chuột đi chỗ khác thật nhanh khi tơ mới bắn (tơ chưa dính nên không quăng)
    let mut ev = TickEvents::default();
    s.step_pull(&g, now, Some((600.0, 300.0)), &mut ev);
    assert!(ev.pull_finished && !ev.flung);
    assert!(s.pull.is_none() && !s.active);
}

#[test]
fn slow_nudge_does_not_break_the_web() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    let mut now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16); // đã qua pha bắn tơ
    let mut ev = TickEvents::default();
    s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
    let set = ev.cursor_set.unwrap();
    // lệch 30 px nhưng trong 100 ms (300 px/s): chậm hơn ngưỡng giật
    now += Duration::from_millis(100);
    let mut ev = TickEvents::default();
    s.step_pull(&g, now, Some((set.0 + 30.0, set.1)), &mut ev);
    assert!(!ev.flung);
}

#[test]
fn pull_is_cancelled_when_pet_is_hidden_or_leaves_the_surface() {
    let (mut s, t0) = sim_pulling();
    let g = geo();
    s.paused = true;
    let mut ev = TickEvents::default();
    s.step_pull(&g, t0 + Duration::from_millis(16), Some((200.0, 300.0)), &mut ev);
    assert!(ev.pull_finished && s.pull.is_none());

    let (mut s, t0) = sim_pulling();
    s.body.settled = false;
    let mut ev = TickEvents::default();
    s.step_pull(&g, t0 + Duration::from_millis(16), Some((200.0, 300.0)), &mut ev);
    assert!(ev.pull_finished && s.pull.is_none());
}

#[test]
fn cursor_zone_is_the_centered_fraction_of_the_screen() {
    let g = geo(); // 1000 × 600
    // 67% → x từ 165 tới 835, y từ 99 tới 501
    assert!(in_cursor_zone(&g, 67, 500.0, 300.0));
    assert!(in_cursor_zone(&g, 67, 170.0, 105.0));
    assert!(!in_cursor_zone(&g, 67, 100.0, 300.0), "quá sát mép trái");
    assert!(!in_cursor_zone(&g, 67, 900.0, 300.0), "quá sát mép phải");
    assert!(!in_cursor_zone(&g, 67, 500.0, 40.0), "quá sát mép trên");
    assert!(!in_cursor_zone(&g, 67, 500.0, 560.0), "quá sát mép dưới");
    assert!(in_cursor_zone(&g, 100, 1.0, 1.0), "100% = cả màn hình");
}

#[test]
fn chase_and_pull_only_start_when_cursor_is_in_the_center_zone() {
    // ngoài vùng giữa: không chạy lại gần
    let (mut s, t0) = sim_at(480.0, (900.0, 300.0));
    s.cursor_zone_pct = 67;
    assert!(!s.try_start_chase(t0));
    // trong vùng giữa: chạy
    let (mut s, t0) = sim_at(480.0, (700.0, 300.0));
    s.cursor_zone_pct = 67;
    assert!(s.try_start_chase(t0));
    // đang chạy mà chuột bị dời ra ngoài vùng giữa: bỏ cuộc
    let mut now = t0 + Duration::from_millis(100);
    s.cursor.note(now, 900.0, 300.0);
    now += Duration::from_secs(CHASE_ABORT_STILL_S as u64 + 1);
    s.cursor.note(now, 900.0, 300.0);
    s.behavior_tick(now);
    assert!(s.chase.is_none());
    // kéo con trỏ: cũng chỉ khi trong vùng giữa
    let (mut s, t0) = sim_at(480.0, (900.0, 300.0));
    s.skill = SpecialSkill::Swing;
    s.web_pull_enabled = true;
    s.web_pull_chance = 100;
    s.cursor_zone_pct = 67;
    assert!(!s.try_start_pull(t0), "chuột ngoài vùng giữa");
    s.cursor_zone_pct = 100;
    assert!(s.try_start_pull(t0), "cùng vị trí nhưng vùng là cả màn hình thì kéo được");
}

#[test]
fn perimeter_len_is_two_sides_sum() {
    assert_eq!(perimeter_len(&bounds()), 2.0 * (960.0 + 560.0));
}
