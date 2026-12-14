use super::*;
use crate::sim::geometry::Geo;
use crate::sim::physics::Surface;

fn sim() -> Sim {
    let mut s = Sim::new(5);
    s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 });
    let b = s.bounds().unwrap();
    s.body = Body::at(480.0, b.floor_y, 0.0, 0.0);
    s.body.settled = true;
    s.skill = SpecialSkill::Teleport;
    // chỉ bật những kiểu mà từng test cần
    s.tele_normal_chance = 0;
    s.tele_combo_chance = 0;
    s.tele_cursor_chance = 0;
    s.tele_carry_enabled = false;
    s.tele_carry_chance = 0;
    s
}

/// Chạy lần dịch chuyển tới khi xong, mỗi tick 16ms. Trả danh sách pha đã phát và tick cuối.
fn run(s: &mut Sim, t0: Instant, max_ms: u64) -> (Vec<(&'static str, u64)>, TickEvents, Instant) {
    let mut phases = Vec::new();
    let mut now = t0;
    let mut last = TickEvents::default();
    for _ in 0..(max_ms / 16) {
        let Some(t) = s.teleport.take() else { break };
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        step_teleport(s, t, now, 0.016, &mut ev);
        if let Some(p) = ev.tele_phase {
            phases.push(p);
        }
        let done = s.teleport.is_none();
        let cursor_set = ev.cursor_set;
        let flash_seen = ev.flash.is_some();
        let settled = ev.settled_surface;
        let anim = ev.recall_anim;
        // giữ lại thông tin quan trọng của tick cuối / tick có sự kiện
        if done || cursor_set.is_some() || settled.is_some() || anim.is_some() || flash_seen {
            if done || last.cursor_set.is_none() {
                last.cursor_set = cursor_set.or(last.cursor_set);
            }
            last.settled_surface = settled.or(last.settled_surface);
            last.recall_anim = anim.or(last.recall_anim);
            if flash_seen {
                last.flash = ev.flash;
            }
        }
        if done {
            break;
        }
    }
    (phases, last, now)
}

fn on_an_edge(s: &Sim) -> bool {
    let b = s.bounds().unwrap();
    let (x, y) = (s.body.x, s.body.y);
    (x - b.min_x).abs() < 1.6 || (x - b.max_x).abs() < 1.6 || (y - b.min_y).abs() < 1.6 || (y - b.floor_y).abs() < 1.6
}

#[test]
fn only_the_teleport_skill_starts_a_teleport() {
    let now = Instant::now();
    let mut s = sim();
    s.tele_normal_chance = 100;
    s.skill = SpecialSkill::Fly;
    assert!(!s.try_start_teleport(now));
    s.skill = SpecialSkill::Teleport;
    s.body.settled = false;
    assert!(!s.try_start_teleport(now), "đang rơi thì không dịch chuyển");
    s.body.settled = true;
    assert!(s.try_start_teleport(now));
    assert!(s.teleport.is_some() && s.active);
}

#[test]
fn zero_chances_never_teleport() {
    let now = Instant::now();
    let mut s = sim();
    s.cursor.note(now, 300.0, 300.0);
    for _ in 0..200 {
        assert!(!s.try_start_teleport(now));
    }
}

#[test]
fn normal_teleport_vanishes_then_lands_on_an_edge_and_rests() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_normal_chance = 100;
    let from = (s.body.x, s.body.y);
    assert!(s.try_start_teleport(t0));
    assert_eq!(s.teleport.unwrap().kind, TeleKind::Normal);
    let (phases, last, _) = run(&mut s, t0, 2000);
    assert_eq!(phases.iter().map(|p| p.0).collect::<Vec<_>>(), ["out", "in"], "mờ đi rồi hiện lại đúng một lần");
    assert_eq!(phases[0].1, OUT_MS);
    assert!(s.teleport.is_none(), "xong thì không còn trạng thái dịch chuyển");
    assert!(on_an_edge(&s), "phải đáp trên cạnh màn hình, đang ở ({}, {})", s.body.x, s.body.y);
    assert!((s.body.x - from.0).hypot(s.body.y - from.1) > 100.0, "phải đi xa chỗ cũ");
    assert!(s.body.settled && !s.active, "đứng yên nghỉ sau khi tới");
    assert!(last.settled_surface.is_some(), "phải báo giao diện mặt đang bám");
    assert!(s.next_change > t0, "đã hẹn giờ nghỉ");
}

#[test]
fn combo_hops_n_times_then_lands_on_an_edge() {
    for hops in [2u8, 4, 8] {
        let t0 = Instant::now();
        let mut s = sim();
        s.tele_combo_chance = 100;
        s.tele_combo_hops = hops;
        assert!(s.try_start_teleport(t0));
        assert_eq!(s.teleport.unwrap().kind, TeleKind::Combo);
        let (phases, _, _) = run(&mut s, t0, 10_000);
        let outs = phases.iter().filter(|p| p.0 == "out").count();
        let ins = phases.iter().filter(|p| p.0 == "in").count();
        assert_eq!((outs, ins), (usize::from(hops), usize::from(hops)), "combo {hops} lần");
        assert!(s.teleport.is_none() && on_an_edge(&s), "combo kết thúc trên một cạnh");
    }
}

#[test]
fn combo_hop_count_is_clamped() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_combo_chance = 100;
    s.tele_combo_hops = 200;
    assert!(s.try_start_teleport(t0));
    assert_eq!(s.teleport.unwrap().hops_left, crate::common::config::TELE_COMBO_HOPS_MAX - 1);
    s.teleport = None;
    s.tele_combo_hops = 0;
    assert!(s.try_start_teleport(t0));
    assert_eq!(s.teleport.unwrap().hops_left, crate::common::config::TELE_COMBO_HOPS_MIN - 1);
}

#[test]
fn to_cursor_needs_a_cursor_and_falls_back_to_other_modes() {
    let now = Instant::now();
    let mut s = sim();
    s.tele_cursor_chance = 100;
    assert!(!s.try_start_teleport(now), "chưa có mẫu con trỏ thì không tới con trỏ");
    s.cursor.note(now, 5000.0, 5000.0); // ngoài màn hình
    assert!(!s.try_start_teleport(now), "con trỏ ngoài màn hình cũng không");
    s.tele_normal_chance = 100;
    assert!(s.try_start_teleport(now));
    assert_eq!(s.teleport.unwrap().kind, TeleKind::Normal);
}

fn tick(s: &mut Sim, now: &mut Instant) -> TickEvents {
    let t = s.teleport.take().expect("phải còn đang dịch chuyển");
    *now += Duration::from_millis(16);
    let mut ev = TickEvents::default();
    step_teleport(s, t, *now, 0.016, &mut ev);
    ev
}

#[test]
fn to_cursor_hovers_and_follows_the_cursor_by_teleporting_each_second_then_drops() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_cursor_chance = 100;
    s.tele_hover_s = 3;
    s.tele_poll_s = 1;
    s.cursor.note(t0, 300.0, 200.0);
    assert!(s.try_start_teleport(t0));
    assert_eq!(s.teleport.unwrap().kind, TeleKind::ToCursor);

    // tới con trỏ rồi vào chế độ lơ lửng; lúc đó dùng ảnh đứng yên (PNG), KHÔNG dùng ảnh bay
    let mut now = t0;
    let mut hover_anim = None;
    while s.teleport.map_or(false, |t| t.stage != TeleStage::Hover) {
        let ev = tick(&mut s, &mut now);
        hover_anim = ev.recall_anim.or(hover_anim);
    }
    assert_eq!(hover_anim, Some("idle"), "lơ lửng phải gọi ảnh đứng yên, không phải ảnh bay");
    let t = s.teleport.expect("phải đang lơ lửng");
    assert!((s.body.x - 280.0).abs() < 1.0 && (s.body.y - 180.0).abs() < 4.0, "tâm pet phải ở đúng con trỏ, đang ở ({}, {})", s.body.x, s.body.y);
    assert!(!s.body.settled, "lơ lửng: không đứng trên mặt nào");
    let hover_started = now;
    assert_eq!(t.hover_until, hover_started + Duration::from_secs(3));

    // con trỏ dời chỗ: trong chu kỳ 1 giây pet đứng yên tại chỗ, không trượt/bay về phía con trỏ
    s.cursor.note(now, 700.0, 400.0);
    while now < hover_started + Duration::from_millis(900) {
        let ev = tick(&mut s, &mut now);
        assert!(ev.tele_phase.is_none(), "chưa tới kỳ cập nhật thì chưa dịch chuyển");
        assert!((s.body.x - 280.0).abs() < 1.0, "đứng lơ lửng tại chỗ, x = {}", s.body.x);
    }

    // tới kỳ cập nhật: DỊCH CHUYỂN (mờ đi → nhảy → hiện lại), vị trí chỉ có hai giá trị: chỗ cũ hoặc chỗ mới
    let mut phases = Vec::new();
    while now < hover_started + Duration::from_millis(1700) {
        let ev = tick(&mut s, &mut now);
        if let Some(p) = ev.tele_phase {
            phases.push(p.0);
        }
        let near_old = (s.body.x - 280.0).abs() < 1.0;
        let near_new = (s.body.x - 680.0).abs() < 1.0;
        assert!(near_old || near_new, "không được trượt giữa hai chỗ, x = {}", s.body.x);
    }
    assert_eq!(phases, ["out", "in"], "mỗi lần cập nhật vị trí là một lần dịch chuyển có hiệu ứng");
    assert!((s.body.x - 680.0).abs() < 1.0 && (s.body.y - 380.0).abs() < 4.0, "đã dịch chuyển tới con trỏ mới, đang ở ({}, {})", s.body.x, s.body.y);
    assert!(s.teleport.is_some(), "vẫn đang lơ lửng, chưa hết 3 giây");

    // hết 3 giây (tính từ lúc tới con trỏ lần đầu, các lần dịch chuyển theo sau không kéo dài thêm): thả rơi
    let mut last = TickEvents::default();
    while s.teleport.is_some() {
        last = tick(&mut s, &mut now);
    }
    assert!(now >= hover_started + Duration::from_secs(3) && now < hover_started + Duration::from_millis(3100));
    assert!(s.active && !s.body.settled, "hết giờ lơ lửng thì rơi xuống như bình thường");
    assert_eq!(last.recall_anim, Some("idle"), "rơi xuống vẫn dùng ảnh đứng yên");
}

#[test]
fn hovering_does_not_move_when_the_cursor_stayed_put() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_cursor_chance = 100;
    s.cursor.note(t0, 300.0, 200.0);
    assert!(s.try_start_teleport(t0));
    let mut now = t0;
    while s.teleport.map_or(false, |t| t.stage != TeleStage::Hover) {
        tick(&mut s, &mut now);
    }
    let start = now;
    let mut phases = 0;
    while now < start + Duration::from_millis(2500) {
        phases += usize::from(tick(&mut s, &mut now).tele_phase.is_some());
    }
    assert_eq!(phases, 0, "con trỏ không đi đâu thì không cần dịch chuyển lại");
}

#[test]
fn teleport_art_sets_how_long_each_phase_plays() {
    for (art, expect_out, expect_in) in [(None, OUT_MS, FADE_IN_MS), (Some(700u64), 700, 700), (Some(60), OUT_MS, IN_MS), (Some(9000), 1200, 1200)] {
        let t0 = Instant::now();
        let mut s = sim();
        s.tele_normal_chance = 100;
        s.tele_art_ms = art;
        assert!(s.try_start_teleport(t0));
        let mut now = t0;
        let (mut out, mut inn, mut jumped_at) = (None, None, None);
        while s.teleport.is_some() {
            let ev = tick(&mut s, &mut now);
            match ev.tele_phase {
                Some(("out", ms)) => out = Some(ms),
                Some(("in", ms)) => {
                    inn = Some(ms);
                    jumped_at = Some(now.duration_since(t0).as_millis() as u64);
                }
                _ => {}
            }
        }
        assert_eq!((out, inn), (Some(expect_out), Some(expect_in)), "ảnh dài {art:?}");
        assert!(jumped_at.unwrap() >= expect_out, "chỉ nhảy sau khi pha mờ đi xong ({art:?})");
    }
}

#[test]
fn carry_is_off_by_default_and_needs_the_switch() {
    let now = Instant::now();
    let mut s = sim();
    assert!(!s.tele_carry_enabled, "mặc định tắt");
    assert!(!Sim::new(1).tele_carry_enabled);
    s.tele_carry_chance = 100;
    s.cursor.note(now, 300.0, 300.0);
    assert!(!s.try_start_teleport(now), "chưa bật công tắc thì không mang con trỏ đi");
    s.tele_carry_enabled = true;
    assert!(s.try_start_teleport(now));
    assert_eq!(s.teleport.unwrap().kind, TeleKind::Carry);
}

#[test]
fn carry_teleports_to_the_cursor_then_takes_it_to_another_place() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_carry_enabled = true;
    s.tele_carry_chance = 100;
    let b = s.bounds().unwrap();
    let cursor = (300.0, 200.0);
    s.cursor.note(t0, cursor.0, cursor.1);
    assert!(s.try_start_teleport(t0));
    assert_eq!(s.teleport.unwrap().kind, TeleKind::Carry);

    let center = |s: &Sim| (s.body.x + 20.0, s.body.y + 20.0);
    let mut now = t0;
    let mut phases = Vec::new();
    let mut jumps: Vec<(f64, f64)> = Vec::new(); // tâm nhân vật sau mỗi lần nhảy
    let mut cursor_sets: Vec<(f64, f64)> = Vec::new();
    let mut pinned_before_second_jump = false;
    while s.teleport.is_some() {
        let ev = tick(&mut s, &mut now);
        if let Some(p) = ev.tele_phase {
            phases.push(p.0);
            if p.0 == "in" {
                jumps.push(center(&s));
            }
        }
        if let Some(c) = ev.cursor_set {
            if jumps.len() == 1 && phases.last() != Some(&"in") {
                pinned_before_second_jump = true;
                assert_eq!(c, jumps[0], "đang nắm con trỏ: nó phải dính ngay tại nhân vật");
            }
            cursor_sets.push(c);
        }
    }
    assert_eq!(phases, ["out", "in", "out", "in"], "hai lần dịch chuyển liên tiếp: tới con trỏ, rồi mang nó đi");
    assert_eq!(jumps[0], cursor, "chặng 1: nhân vật dịch chuyển tới đúng chỗ con trỏ");
    assert!(pinned_before_second_jump, "giữa hai chặng phải giữ con trỏ dính vào nhân vật");
    let second = jumps[1];
    assert!((second.0 - cursor.0).hypot(second.1 - cursor.1) > 150.0, "chặng 2: tới một chỗ khác, xa chỗ con trỏ cũ");
    assert!(second.0 >= b.min_x && second.0 <= b.max_x + 40.0, "vẫn nằm trong màn hình");
    assert_eq!(cursor_sets.last(), Some(&second), "con trỏ tới chỗ mới cùng nhân vật");
    assert!(s.teleport.is_none());
}

#[test]
fn carry_leaves_the_pet_to_fall_normally_when_the_new_place_is_in_mid_air() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_carry_enabled = true;
    s.tele_carry_chance = 100;
    s.cursor.note(t0, 500.0, 200.0);
    assert!(s.try_start_teleport(t0));
    let mut now = t0;
    let mut last = TickEvents::default();
    while s.teleport.is_some() {
        last = tick(&mut s, &mut now);
    }
    if s.body.settled {
        assert!(last.settled_surface.is_some(), "đáp trên cạnh thì phải đứng yên báo mặt bám");
    } else {
        assert!(s.active, "ở giữa không trung thì rơi xuống như bình thường");
        assert_eq!(last.recall_anim, Some("idle"), "rơi xuống vẫn dùng ảnh đứng yên");
    }
}

#[test]
fn carry_takes_the_cursor_only_while_carrying() {
    // các kiểu khác không bao giờ đụng vào con trỏ
    for kind in 0..3 {
        let t0 = Instant::now();
        let mut s = sim();
        s.cursor.note(t0, 300.0, 200.0);
        match kind {
            0 => s.tele_normal_chance = 100,
            1 => s.tele_combo_chance = 100,
            _ => s.tele_cursor_chance = 100,
        }
        assert!(s.try_start_teleport(t0));
        let mut now = t0;
        while s.teleport.as_ref().map_or(false, |t| t.stage != TeleStage::Hover) {
            assert!(tick(&mut s, &mut now).cursor_set.is_none(), "kiểu {kind} không được dời con trỏ");
        }
    }
}

#[test]
fn flash_is_drawn_while_teleporting_and_never_when_off() {
    for (style, expect) in [(0u8, false), (1, true), (2, true), (3, true)] {
        let t0 = Instant::now();
        let mut s = sim();
        s.tele_normal_chance = 100;
        s.tele_flash_style = style;
        s.tele_flash_color = 0x123456;
        assert!(s.try_start_teleport(t0));
        let (_, last, _) = run(&mut s, t0, 2000);
        assert_eq!(last.flash.is_some(), expect, "kiểu {style}");
        if let Some(f) = last.flash {
            assert_eq!(f.color, 0x123456);
            assert!(!f.dots.is_empty() && f.area.2 > 0.0);
        }
    }
}

#[test]
fn cancelling_stops_the_teleport() {
    let t0 = Instant::now();
    let mut s = sim();
    s.tele_normal_chance = 100;
    assert!(s.try_start_teleport(t0));
    s.wake();
    assert!(s.teleport.is_none());
}

#[test]
fn wants_the_cursor_only_when_a_cursor_mode_can_fire() {
    let mut s = sim();
    s.chase_enabled = false;
    s.startle_enabled = false;
    s.greet_enabled = false;
    assert!(!s.wants_cursor());
    s.tele_cursor_chance = 8;
    assert!(s.wants_cursor());
    s.tele_cursor_chance = 0;
    s.tele_carry_chance = 5;
    assert!(!s.wants_cursor(), "mang con trỏ đi đang tắt");
    s.tele_carry_enabled = true;
    assert!(s.wants_cursor());
}

#[test]
fn edge_landings_use_real_surfaces() {
    // đáp ngay trên tường/trần/sàn thì phải đứng yên bám đúng mặt đó
    let t0 = Instant::now();
    for (to, expected) in [((0.0_f64, 300.0_f64), Surface::Left), ((960.0_f64, 300.0_f64), Surface::Right), ((400.0_f64, 0.0_f64), Surface::Ceiling)] {
        let mut s = sim();
        let b = s.bounds().unwrap();
        let to = (to.0.clamp(b.min_x, b.max_x), to.1.clamp(b.min_y, b.floor_y));
        s.teleport = Some(Teleport {
            kind: TeleKind::Normal,
            stage: TeleStage::In,
            stage_at: t0,
            announce: false,
            from: (480.0, b.floor_y),
            to,
            hops_left: 0,
            carry: false,
            hover_until: t0,
            next_poll: t0,
            hover_target: to,
            hover_pos: to,
            hovering: false,
        });
        let (_, last, _) = run(&mut s, t0, 2000);
        assert_eq!(last.settled_surface, Some(Some(expected.as_str())));
        assert!(s.body.settled);
    }
}

#[test]
fn defaults_match_the_design() {
    let s = Sim::new(1);
    assert_eq!(
        (s.tele_normal_chance, s.tele_combo_chance, s.tele_cursor_chance, s.tele_carry_chance, s.tele_carry_enabled),
        (10, 10, 8, 5, false)
    );
    assert_eq!((s.tele_hover_s, s.tele_poll_s, s.tele_combo_hops), (3, 1, 4));
    assert_eq!(s.tele_flash_style, 2, "mặc định có vệt sáng");
}

#[test]
fn old_save_files_without_teleport_fields_load_with_the_defaults() {
    let saved: crate::common::settings::Saved = serde_json::from_str("{}").unwrap();
    let mut s = Sim::new(1);
    s.tele_normal_chance = 77; // phải bị ghi đè bằng mặc định
    crate::common::settings::apply_saved(&mut s, &saved);
    assert_eq!((s.tele_normal_chance, s.tele_combo_chance, s.tele_cursor_chance, s.tele_carry_enabled), (10, 10, 8, false));
}

#[test]
fn out_of_range_saved_values_are_clamped() {
    let saved: crate::common::settings::Saved = serde_json::from_str(
        r#"{"tele_normal_chance":250,"tele_combo_hops":99,"tele_hover_s":0,"tele_poll_s":99,"tele_flash_style":9,"tele_flash_color":4294967295}"#,
    )
    .unwrap();
    let mut s = Sim::new(1);
    crate::common::settings::apply_saved(&mut s, &saved);
    assert_eq!(s.tele_normal_chance, 100);
    assert_eq!(s.tele_combo_hops, crate::common::config::TELE_COMBO_HOPS_MAX);
    assert_eq!(s.tele_hover_s, 1);
    assert_eq!(s.tele_poll_s, crate::common::config::TELE_POLL_S_MAX);
    assert_eq!(s.tele_flash_style, 3);
    assert_eq!(s.tele_flash_color, 0xFF_FFFF);
}

#[test]
fn teleport_settings_round_trip_through_the_save_file() {
    let mut s = Sim::new(1);
    s.tele_carry_enabled = true;
    s.tele_flash_color = 0xABCDEF;
    s.tele_hover_s = 7;
    let json = serde_json::to_string(&crate::common::settings::saved_from(&s)).unwrap();
    let back: crate::common::settings::Saved = serde_json::from_str(&json).unwrap();
    let mut t = Sim::new(2);
    crate::common::settings::apply_saved(&mut t, &back);
    assert_eq!((t.tele_carry_enabled, t.tele_flash_color, t.tele_hover_s), (true, 0xABCDEF, 7));
}

/// Tick chuyển từ "mờ đi" sang "hiện lại": trả sự kiện của tick đó.
fn jump_tick(s: &mut Sim, t0: Instant) -> TickEvents {
    let mut now = t0;
    loop {
        let t = s.teleport.take().expect("phải còn đang dịch chuyển");
        now += Duration::from_millis(16);
        let mut ev = TickEvents::default();
        step_teleport(s, t, now, 0.016, &mut ev);
        if matches!(ev.tele_phase, Some(("in", _))) {
            return ev;
        }
    }
}

fn plan_to(s: &mut Sim, kind: TeleKind, to: (f64, f64), hops_left: u8, t0: Instant) {
    s.teleport = Some(Teleport {
        kind,
        stage: TeleStage::Out,
        stage_at: t0,
        announce: true,
        from: (480.0, s.bounds().unwrap().floor_y),
        to,
        hops_left,
        carry: false,
        hover_until: t0,
        next_poll: t0,
        hover_target: to,
        hover_pos: to,
        hovering: false,
    });
}

#[test]
fn landing_surface_is_announced_when_the_pet_reappears_so_it_arrives_already_rotated() {
    let t0 = Instant::now();
    let b = sim().bounds().unwrap();
    for (to, expected) in [((b.min_x, 300.0), Surface::Left), ((b.max_x, 300.0), Surface::Right), ((400.0, b.min_y), Surface::Ceiling)] {
        let mut s = sim();
        plan_to(&mut s, TeleKind::Normal, to, 0, t0);
        let ev = jump_tick(&mut s, t0);
        assert_eq!(ev.settled_surface, Some(Some(expected.as_str())), "phải báo mặt bám ngay lúc hiện ra, trước khi đáp");
        assert!(s.teleport.is_some(), "vẫn đang dịch chuyển: chưa đáp, chỉ mới báo hướng");
    }
}

#[test]
fn mid_air_hops_and_hovering_arrive_upright() {
    let t0 = Instant::now();
    let mut s = sim();
    plan_to(&mut s, TeleKind::Combo, (500.0, 200.0), 2, t0); // còn lần nhảy nữa: điểm giữa màn hình
    assert_eq!(jump_tick(&mut s, t0).settled_surface, Some(None));
    let mut s = sim();
    let b = s.bounds().unwrap();
    plan_to(&mut s, TeleKind::ToCursor, (b.min_x, 250.0), 0, t0); // con trỏ sát tường nhưng nhân vật lơ lửng
    assert_eq!(jump_tick(&mut s, t0).settled_surface, Some(None), "lơ lửng thì đứng thẳng");
}

#[test]
fn bouncing_mode_reports_no_surface_for_the_floor() {
    let t0 = Instant::now();
    let mut s = sim();
    s.cfg.surface_mode = crate::sim::physics::SurfaceMode::Bounce;
    let b = s.bounds().unwrap();
    plan_to(&mut s, TeleKind::Normal, (300.0, b.floor_y), 0, t0);
    assert_eq!(jump_tick(&mut s, t0).settled_surface, Some(None));
    let mut s = sim();
    s.cfg.surface_mode = crate::sim::physics::SurfaceMode::Stick;
    plan_to(&mut s, TeleKind::Normal, (300.0, b.floor_y), 0, t0);
    assert_eq!(jump_tick(&mut s, t0).settled_surface, Some(Some("floor")));
}