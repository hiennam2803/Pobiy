use super::*;

#[test]
fn old_settings_file_gets_new_defaults() {
    // File settings.json cũ (không có trường mới) vẫn đọc được, trường mới lấy mặc định
    let s: Saved = serde_json::from_str(r#"{"size": 60.0, "sleep_idle_min": 20}"#).unwrap();
    assert_eq!(s.size, 60.0);
    assert_eq!(s.sleep_idle_min, 20);
    assert!(s.greet_enabled);
    assert_eq!(s.greet_away_min, GREET_AWAY_MIN_DEFAULT);
    assert_eq!(s.fly_chance, FLY_CHANCE_DEFAULT);
    assert_eq!(s.fly_arc_chance, FLY_ARC_CHANCE_DEFAULT);
    assert_eq!(s.fly_sine_chance, FLY_SINE_CHANCE_DEFAULT);
    assert_eq!(s.fly_circle_chance, FLY_CIRCLE_CHANCE_DEFAULT);
    assert_eq!(s.fly_cursor_orbit_chance, FLY_CURSOR_ORBIT_CHANCE_DEFAULT);
    assert_eq!(s.fly_circle_radius_min_px, FLY_CIRCLE_RADIUS_MIN_PX);
    assert_eq!(s.fly_circle_radius_max_px, FLY_CIRCLE_RADIUS_MAX_PX);
    assert_eq!(FLY_CHANCE_DEFAULT, 20, "mặc định tỷ lệ bay");
    assert!(!s.minimize_enabled, "bấm nút thu nhỏ mặc định tắt");
    assert_eq!(s.minimize_chance, MINIMIZE_CHANCE_DEFAULT);
    assert_eq!(s.minimize_cd_s, MINIMIZE_CD_S_DEFAULT);
    assert_eq!(MINIMIZE_CD_S_DEFAULT, 480, "mặc định hồi 8 phút");
    assert_eq!(MINIMIZE_CHANCE_DEFAULT, 5, "mặc định 5%");
    let empty: Saved = serde_json::from_str("{}").unwrap();
    assert!(empty.greet_enabled);
    assert_eq!(empty.size, 50.0);
    assert!(matches!(empty.activity_level, ActivityLevel::Normal));
    assert_eq!(empty.skill, SpecialSkill::None);
    assert_eq!(empty.fly_arc_chance, FLY_ARC_CHANCE_DEFAULT);
    assert_eq!(empty.fly_sine_chance, FLY_SINE_CHANCE_DEFAULT);
    assert_eq!(empty.fly_circle_chance, FLY_CIRCLE_CHANCE_DEFAULT);
    assert_eq!(empty.fly_cursor_orbit_chance, FLY_CURSOR_ORBIT_CHANCE_DEFAULT);
    assert_eq!(empty.fly_circle_radius_min_px, FLY_CIRCLE_RADIUS_MIN_PX);
    assert_eq!(empty.fly_circle_radius_max_px, FLY_CIRCLE_RADIUS_MAX_PX);
    // nghỉ giữa các phản ứng: file cũ thiếu trường thì lấy 5 giây
    assert_eq!(empty.reaction_cd_min_s, REACTION_CD_MIN_S_DEFAULT);
    assert_eq!(empty.reaction_cd_max_s, REACTION_CD_MAX_S_DEFAULT);
}

#[test]
fn fly_style_chances_are_normalized_to_one_hundred() {
    assert_eq!(normalize_fly_chances(0, 0, 0), (34, 33, 33));
    assert_eq!(normalize_fly_chances(20, 30, 50), (20, 30, 50));
    assert_eq!(normalize_fly_chances(1, 1, 1), (33, 33, 34));
}

#[test]
fn fly_circle_radius_range_is_clamped_and_ordered() {
    assert_eq!(normalize_fly_circle_radii(80, 150), (80, 150));
    assert_eq!(normalize_fly_circle_radii(500, 10), (20, 400));
    assert_eq!(normalize_fly_circle_radii(180, 90), (90, 180));
}

#[test]
fn pull_tuning_defaults_partial_files_and_clamping() {
    let s: Saved = serde_json::from_str(r#"{"pull_tune": {"speedPxS": 33.0}}"#).unwrap();
    assert_eq!(s.pull_tune.speed_px_s, 33.0);
    assert_eq!(s.pull_tune.min_s, PULL_MIN_MS / 1000.0); // trường thiếu lấy mặc định
    let wild = PullTuning { speed_px_s: 1e9, min_s: -5.0, max_s: 0.0, fling_scale: 99.0, ..PullTuning::default() };
    let ok = wild.sanitized();
    assert!(ok.speed_px_s <= 1000.0 && ok.min_s >= 0.5 && ok.max_s >= ok.min_s && ok.fling_scale <= 3.0);
    assert_eq!(PullTuning::default().sanitized(), PullTuning::default());
}

#[test]
fn cursor_settings_default_and_partial_files() {
    // File cũ (chưa có nhóm con trỏ): đuổi và giật mình bật, tơ kéo con trỏ TẮT
    let s: Saved = serde_json::from_str(r#"{"size": 60.0}"#).unwrap();
    assert!(s.chase_enabled && s.startle_enabled && !s.web_pull_enabled);
    assert_eq!(s.chase_chance, CHASE_CHANCE_DEFAULT);
    assert_eq!(s.chase_max_s, CHASE_MAX_S_DEFAULT);
    assert_eq!(s.chase_still_s, CHASE_STILL_S_DEFAULT);
    assert_eq!(s.web_pull_chance, WEB_PULL_CHANCE_DEFAULT);
    let s: Saved = serde_json::from_str(r#"{"chase_max_s": 20, "web_pull_enabled": true}"#).unwrap();
    assert_eq!((s.chase_max_s, s.web_pull_enabled), (20, true));
    assert!(s.chase_enabled);
}

#[test]
fn leftover_extra_idle_keys_are_ignored() {
    // File cũ còn khóa của nhóm ăn/uống/gãi/vươn vai (đã bỏ) vẫn đọc được bình thường
    let s: Saved = serde_json::from_str(
        r#"{"size": 70.0, "extra_idle_enabled": false, "extra_idle_chance": 40,
            "extra_idle_weights": {"eat": 5, "drink": 0}}"#,
    )
    .unwrap();
    assert_eq!(s.size, 70.0);
    assert!(s.greet_enabled);
}
