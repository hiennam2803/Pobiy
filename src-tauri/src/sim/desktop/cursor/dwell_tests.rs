use super::*;

fn sim() -> Sim {
    let mut s = Sim::new(1);
    s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 });
    s.body = Body::at(300.0, 500.0, 0.0, 0.0);
    s.body.settled = true;
    s.greet_enabled = true;
    s
}

/// Đưa các mẫu con trỏ đều đặn mỗi 50 ms trong `secs` giây tại (x, y); trả `true` nếu có hẹn chào.
fn hover(s: &mut Sim, t0: Instant, from_ms: u64, secs: f64, x: f64, y: f64) -> bool {
    let n = (secs * 20.0) as u64;
    for i in 0..=n {
        s.note_cursor(t0 + Duration::from_millis(from_ms + i * 50), x, y);
    }
    s.dwell_pending
}

#[test]
fn staying_near_for_three_seconds_triggers_a_greeting() {
    let mut s = sim();
    let t0 = Instant::now();
    assert!(!hover(&mut s, t0, 0, 2.5, 330.0, 520.0), "chưa đủ 3 giây");
    assert!(hover(&mut s, t0, 2_550, 1.0, 330.0, 520.0));
}

#[test]
fn moving_around_near_the_pet_does_not_count_but_small_tremor_does() {
    let mut s = sim();
    let t0 = Instant::now();
    // đi qua đi lại trong vùng suốt 6 giây: không chào
    for i in 0..=120u64 {
        let x = 290.0 + (i % 10) as f64 * 6.0; // nhích 6 px mỗi mẫu → lệch xa mốc liên tục
        s.note_cursor(t0 + Duration::from_millis(i * 50), x, 510.0);
    }
    assert!(!s.dwell_pending, "cử động thì không chào");
    // đứng gần như yên (rung 3 px) đủ 3 giây: chào
    for i in 0..=70u64 {
        let x = 310.0 + (i % 2) as f64 * 3.0;
        s.note_cursor(t0 + Duration::from_millis(6_100 + i * 50), x, 510.0);
    }
    assert!(s.dwell_pending);
}

#[test]
fn far_cursor_or_leaving_resets_the_timer() {
    let mut s = sim();
    let t0 = Instant::now();
    assert!(!hover(&mut s, t0, 0, 5.0, 700.0, 100.0), "xa nhân vật thì không chào");
    hover(&mut s, t0, 5_000, 2.0, 310.0, 510.0);
    s.note_cursor(t0 + Duration::from_millis(7_050), 900.0, 50.0); // rời vùng
    assert!(!hover(&mut s, t0, 7_100, 2.0, 310.0, 510.0), "vào lại phải đợi đủ 3 giây từ đầu");
}

#[test]
fn greets_once_per_visit_and_touch_cancels() {
    let mut s = sim();
    let t0 = Instant::now();
    assert!(hover(&mut s, t0, 0, 3.2, 310.0, 510.0));
    assert!(s.dwell_due(t0 + Duration::from_millis(3_300)));
    assert!(!hover(&mut s, t0, 3_400, 6.0, 310.0, 510.0), "đứng tiếp trong vùng không chào lại");
    // ra rồi vào lại, nhưng bấm vào nhân vật giữa chừng thì huỷ lượt chào
    s.note_cursor(t0 + Duration::from_millis(10_000), 900.0, 50.0);
    hover(&mut s, t0, 10_100, 1.0, 310.0, 510.0);
    s.note_user_touch(t0 + Duration::from_millis(11_200));
    assert!(!hover(&mut s, t0, 11_300, 4.0, 310.0, 510.0));
}

#[test]
fn respects_the_shared_reaction_cooldown() {
    let mut s = sim();
    let t0 = Instant::now();
    s.reaction_cd_min_s = 20;
    s.reaction_cd_max_s = 20;
    s.start_reaction_cooldown(t0, 0); // vừa phản ứng xong
    assert!(hover(&mut s, t0, 0, 3.2, 310.0, 510.0));
    assert!(!s.dwell_due(t0 + Duration::from_millis(3_300)), "đang nghỉ giữa các phản ứng");
}
