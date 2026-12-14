use super::files::{detect_kind, FileKind};
use super::*;
use crate::skills::swing::style::THICKNESS_MAX;

/// GIF tối thiểu 1x1 với các delay (đơn vị 1/100 s) cho từng frame.
fn tiny_gif(delays: &[u16]) -> Vec<u8> {
    let mut b = b"GIF89a".to_vec();
    b.extend_from_slice(&[1, 0, 1, 0, 0, 0, 0]); // màn hình logic 1x1, không bảng màu toàn cục
    for d in delays {
        b.extend_from_slice(&[0x21, 0xF9, 0x04, 0x00, (*d & 0xFF) as u8, (*d >> 8) as u8, 0, 0]);
        b.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]); // image descriptor
        b.extend_from_slice(&[0x02, 0x02, 0x44, 0x01, 0x00]); // LZW + 1 sub-block + kết thúc
    }
    b.push(0x3B);
    b
}

#[test]
fn default_model_seeds_requested_artwork_into_each_slot() {
    let root = temp_root("default_art");
    let store = ModelStore::load(root.clone(), 42);
    let dir = store.model_dir(DEFAULT_MODEL_ID);
    let mut expected = vec![
        (Slot::IdlePng, SEED_IDLE_PNG),
        (Slot::Walk, SEED_WALK),
        (Slot::Roll, SEED_ROLL),
        (Slot::Puzzled, SEED_PUZZLED),
        (Slot::Angry, SEED_ANGRY),
        (Slot::Drowsy, SEED_DROWSY),
        (Slot::Sleep, SEED_SLEEP),
        (Slot::Extra(ExtraSlot::Wave), SEED_WAVE),
        (Slot::Extra(ExtraSlot::Jump), SEED_JUMP),
        (Slot::Extra(ExtraSlot::Dizzy), SEED_DIZZY),
        (Slot::Extra(ExtraSlot::SkillSwing), SEED_SK_SWING),
        (Slot::Extra(ExtraSlot::SkillTeleport), SEED_SK_TELEPORT),
        (Slot::Extra(ExtraSlot::SkillFly), SEED_SK_FLY),
        (Slot::Extra(ExtraSlot::Wake), SEED_WAKE),
    ];
    expected.extend(SEED_IDLE_GIFS.iter().enumerate().map(|(index, bytes)| {
        (Slot::IdleGif(index as u32 + 1), *bytes)
    }));
    expected.push((Slot::Scare, SEED_SCARE));

    for (slot, bytes) in expected {
        assert_eq!(fs::read(dir.join(slot.file_name())).unwrap().as_slice(), bytes, "{slot:?}");
    }

    let _ = fs::remove_dir_all(&root);
}

fn temp_root(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("pobiy_test_{tag}_{nanos}"))
}

#[test]
fn detects_png_and_gif_by_magic_bytes() {
    assert_eq!(detect_kind(SEED_IDLE_PNG), Some(FileKind::Png));
    assert_eq!(detect_kind(SEED_IDLE_GIF), Some(FileKind::Gif));
    assert_eq!(detect_kind(b"GIF87a...."), Some(FileKind::Gif));
    assert_eq!(detect_kind(b"\xFF\xD8\xFF\xE0 jpeg"), None);
    assert_eq!(detect_kind(b""), None);
}

#[test]
fn upload_validation_reports_clear_errors() {
    assert!(validate_upload(Slot::IdlePng, SEED_IDLE_PNG).is_ok());
    assert!(validate_upload(Slot::Walk, SEED_WALK).is_ok());
    assert!(validate_upload(Slot::IdleGif(1), SEED_IDLE_GIF).is_ok());
    assert!(validate_upload(Slot::IdleGif(2), SEED_IDLE_GIF).is_ok());

    let e = validate_upload(Slot::IdlePng, SEED_WALK).unwrap_err();
    assert!(e.contains("chỉ nhận file PNG") && e.contains("file GIF"), "{e}");
    // ô ảnh động nhận cả PNG (ảnh tĩnh)
    assert!(validate_upload(Slot::Roll, SEED_IDLE_PNG).is_ok());
    assert!(validate_upload(Slot::Roll, b"khong phai anh").is_err());
    assert!(validate_upload(Slot::Roll, b"").is_err());

    let mut big = b"GIF89a".to_vec();
    big.resize(MAX_FILE_BYTES + 1, 0);
    assert!(validate_upload(Slot::Roll, &big).unwrap_err().contains("quá lớn"));
}

#[test]
fn slot_parse_and_file_names() {
    assert_eq!(Slot::parse("idle_png", None), Ok(Slot::IdlePng));
    assert_eq!(Slot::parse("idle_gif", Some(3)), Ok(Slot::IdleGif(3)));
    assert!(Slot::parse("idle_gif", None).is_err());
    assert!(Slot::parse("idle_gif", Some(0)).is_err());
    assert!(Slot::parse("../evil", None).is_err());
    assert_eq!(Slot::IdleGif(2).file_name(), "idle_2.gif");
    assert_eq!(Slot::IdlePng.file_name(), "idle.png");
    assert_eq!(Slot::Puzzled.file_name(), "puzzled.gif");
    assert_eq!(Slot::parse("scare", None), Ok(Slot::Scare));
    assert_eq!(Slot::Scare.file_name(), "scare.gif");
    assert_eq!(Slot::parse("drowsy", None), Ok(Slot::Drowsy));
    assert_eq!(Slot::Drowsy.file_name(), "drowsy.gif");
    assert_eq!(Slot::parse("sleep", None), Ok(Slot::Sleep));
    assert_eq!(Slot::Sleep.file_name(), "sleep.gif");
}

#[test]
fn gif_duration_sums_frame_delays() {
    assert_eq!(gif_duration_ms(&tiny_gif(&[10, 20])), Some(300));
    assert_eq!(gif_duration_ms(&tiny_gif(&[7])), Some(70));
    // delay 0 hoặc 1 (1/100 s) được coi là 10 (1/10 s) như trình duyệt
    assert_eq!(gif_duration_ms(&tiny_gif(&[0, 1])), Some(200));
    assert_eq!(gif_duration_ms(&tiny_gif(&[])), None);
    assert_eq!(gif_duration_ms(b"not a gif at all"), None);
    assert_eq!(gif_duration_ms(SEED_IDLE_PNG), None);
}

#[test]
fn real_gifs_have_a_duration() {
    for gif in [SEED_IDLE_GIF, SEED_WALK, SEED_ROLL, SEED_PUZZLED, SEED_ANGRY] {
        let ms = gif_duration_ms(gif).expect("GIF mặc định phải đọc được thời lượng");
        assert!(ms >= 10, "thời lượng bất thường: {ms}");
    }
}

#[test]
fn sanitize_clamps_values() {
    let mut c = ModelConfig::new(5, "   ");
    c.scale = 99.0;
    c.scale_walk = f64::NAN;
    c.scale_roll = 0.0;
    c.idle_gif_scales = vec![10.0, 0.1, 1.0, 1.0];
    c.idle_wait_min_s = 50.0;
    c.idle_wait_max_s = 5.0;
    c.sanitize(2);
    assert_eq!(c.name, "Model 5");
    assert_eq!(c.scale, SCALE_MAX);
    assert_eq!(c.scale_walk, 1.0);
    assert_eq!(c.scale_roll, SCALE_MIN);
    assert_eq!(c.idle_gif_scales, vec![SCALE_MAX, SCALE_MIN]);
    assert_eq!(c.idle_wait_min_s, 50.0);
    assert_eq!(c.idle_wait_max_s, 50.0); // max không được nhỏ hơn min
}

#[test]
fn missing_fields_in_json_use_defaults() {
    let c: ModelConfig = serde_json::from_str(r#"{"id": 2, "name": "Bé Hai"}"#).unwrap();
    assert_eq!(c.id, 2);
    assert_eq!(c.scale, 1.0);
    assert_eq!(c.idle_wait_min_s, WAIT_DEFAULT_MIN_S);
    assert_eq!(c.idle_wait_max_s, WAIT_DEFAULT_MAX_S);
    assert!(!c.shuffle);
    assert_eq!(c.web_color, COLOR_DEFAULT);
    assert_eq!(c.web_thickness, THICKNESS_DEFAULT);
    assert_eq!(c.web_opacity, OPACITY_DEFAULT);
    assert_eq!(c.web_shape, WebShape::Solid);
    let f: ModelsFile = serde_json::from_str("{}").unwrap();
    assert!(f.models.is_empty());
}

#[test]
fn web_style_is_sanitised_and_converted() {
    let mut c = ModelConfig::new(1, "x");
    c.web_color = "đỏ".into();
    c.web_thickness = 50.0;
    c.web_opacity = f64::NAN;
    c.web_shape = WebShape::Wavy;
    c.sanitize(0);
    assert_eq!(c.web_color, COLOR_DEFAULT);
    assert_eq!(c.web_thickness, THICKNESS_MAX);
    assert_eq!(c.web_opacity, OPACITY_DEFAULT);
    c.web_color = "#FF5078".into();
    c.sanitize(0);
    assert_eq!(c.web_color, "#ff5078");
    let p = c.web_paint();
    assert_eq!(p.rgb, [255, 80, 120]);
    assert_eq!(p.shape, WebShape::Wavy);
    let json: ModelConfig =
        serde_json::from_str(r##"{"id":1,"webShape":"dotted","webColor":"#00ff00"}"##).unwrap();
    assert_eq!(json.web_shape, WebShape::Dotted);
    assert_eq!(json.web_color, "#00ff00");
}

#[test]
fn store_lifecycle() {
    let root = temp_root("lifecycle");
    let mut st = ModelStore::load(root.clone(), 12345);

    // model_1 được tạo sẵn, hợp lệ, có đủ file mặc định và là model hiện tại
    assert_eq!(st.models.len(), 1);
    assert!(st.is_valid(1));
    assert_eq!(st.current, Some(1));
    let f = st.scan(1);
    assert!(f.has_png && f.has_walk && f.has_roll && f.has_puzzled && f.has_angry);
    assert_eq!(f.idle_count, 8);
    assert!(f.has_drowsy && f.has_sleep);
    assert_eq!(st.models[0].idle_gif_scales, DEFAULT_MODEL_IDLE_GIF_SCALES.to_vec());
    assert_eq!(st.models[0].scale_puzzled, 1.07);
    assert_eq!(st.models[0].scale_scare, 1.05);
    assert_eq!(st.models[0].extra_scale(ExtraSlot::Jump), 1.35);
    assert_eq!(st.models[0].extra_scale(ExtraSlot::SkillFly), 1.25);
    assert_eq!(st.models[0].extra_scale(ExtraSlot::Wake), 1.15);
    assert_eq!(st.models[0].extra_scale(ExtraSlot::Wave), 1.08);
    assert_eq!(st.models[0].walk_style, WalkStyle::Side);
    assert!(st.delete_model(1).is_err());

    // model mới chưa có PNG → không hợp lệ, không được chọn
    let id = st.add_model().unwrap();
    assert_eq!(id, 2);
    assert!(!st.is_valid(2));
    assert!(st.set_current(2).is_err());
    assert!(st.import(2, Slot::IdlePng, SEED_WALK).is_err()); // GIF thả vào ô PNG
    st.import(2, Slot::IdlePng, SEED_IDLE_PNG).unwrap();
    assert!(st.is_valid(2));

    // idle_N.gif phải đánh số liên tục
    assert!(st.import(2, Slot::IdleGif(2), SEED_IDLE_GIF).is_err());
    st.import(2, Slot::IdleGif(1), SEED_IDLE_GIF).unwrap();
    st.import(2, Slot::IdleGif(2), SEED_WALK).unwrap();
    st.import(2, Slot::IdleGif(3), SEED_ROLL).unwrap();
    assert_eq!(st.scan(2).idle_count, 3);
    assert_eq!(st.models[1].idle_gif_scales.len(), 3);
    st.models[1].idle_gif_scales = vec![1.0, 2.0, 3.0];

    // xóa idle_2.gif → idle_3 thành idle_2, scale đi theo
    st.remove_file(2, Slot::IdleGif(2)).unwrap();
    assert_eq!(st.scan(2).idle_count, 2);
    assert_eq!(st.models[1].idle_gif_scales, vec![1.0, 3.0]);
    let moved = fs::read(st.model_dir(2).join("idle_2.gif")).unwrap();
    assert_eq!(moved, SEED_ROLL);
    assert!(!st.model_dir(2).join("idle_3.gif").exists());

    // chọn động tác: 2 động tác thì luôn đổi qua lại, có thời lượng
    st.set_current(2).unwrap();
    let a = st.next_idle().unwrap();
    let b = st.next_idle().unwrap();
    assert_ne!(a.number, b.number);
    assert!(a.duration_ms >= GIF_MIN_MS);

    // xóa ảnh khác → về fallback; xóa model
    st.remove_file(2, Slot::Walk).unwrap(); // chưa có walk: không lỗi
    st.delete_model(2).unwrap();
    assert!(!st.model_dir(2).exists());
    assert_eq!(st.current, Some(1)); // model hiện tại bị xóa → chọn lại
    assert!(st.delete_model(1).is_err());

    // nhân vật đang dùng được nhớ trong models.json
    st.set_current(1).unwrap();
    st.save();
    let again = ModelStore::load(root.clone(), 999);
    assert_eq!(again.models.len(), 1);
    assert_eq!(again.models[0].id, 1);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn current_model_is_remembered_across_restarts() {
    let root = temp_root("remember");
    let mut st = ModelStore::load(root.clone(), 5);
    let id = st.add_model().unwrap();
    st.import(id, Slot::IdlePng, SEED_IDLE_PNG).unwrap();
    st.set_current(id).unwrap();
    st.save();
    let again = ModelStore::load(root.clone(), 6);
    assert_eq!(again.current, Some(id));

    // file cũ còn trường `weight` và chưa có `current` vẫn đọc được, dùng model mặc định
    fs::write(root.join("models.json"), r#"{"models":[{"id":1,"weight":50},{"id":2,"weight":0}]}"#).unwrap();
    let old = ModelStore::load(root.clone(), 7);
    assert_eq!(old.current, Some(1));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cannot_remove_last_valid_png() {
    let root = temp_root("lastpng");
    let mut st = ModelStore::load(root.clone(), 7);
    assert!(st.remove_file(1, Slot::IdlePng).is_err());
    assert!(st.is_valid(1));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn window_side_follows_largest_scale() {
    let root = temp_root("side");
    let mut st = ModelStore::load(root.clone(), 3);
    for extra in ExtraSlot::ALL {
        st.remove_file(1, Slot::Extra(extra)).unwrap();
    }
    for index in (2..=8).rev() {
        st.remove_file(1, Slot::IdleGif(index)).unwrap();
    }
    st.remove_file(1, Slot::Puzzled).unwrap();
    st.remove_file(1, Slot::Scare).unwrap();
    assert_eq!(st.window_side(40.0), 40.0);

    let mut c = st.models[0].clone();
    c.scale = 1.5;
    c.scale_walk = 2.0; // lớn nhất: 1.5 × 2.0 = 3.0
    st.update(c).unwrap();
    assert_eq!(st.window_side(40.0), 120.0);

    // idle_1.gif cũng được tính vào scale lớn nhất
    let mut c = st.models[0].clone();
    c.scale_walk = 1.0;
    c.scale_angry = 1.0;
    c.idle_gif_scales = vec![2.0];
    st.update(c).unwrap();
    assert_eq!(st.window_side(40.0), 120.0); // 1.5 × 2.0 từ idle_1.gif
    st.remove_file(1, Slot::IdleGif(1)).unwrap();
    assert_eq!(st.window_side(40.0), 60.0); // chỉ còn 1.5 × 1.0

    // scale của animation không có file thì không làm to cửa sổ
    st.remove_file(1, Slot::Walk).unwrap();
    let mut c = st.models[0].clone();
    c.scale_walk = 3.0;
    st.update(c).unwrap();
    assert_eq!(st.window_side(40.0), 60.0);

    // giới hạn cạnh cửa sổ
    let mut c = st.models[0].clone();
    c.scale = 3.0;
    c.scale_idle = 3.0;
    st.update(c).unwrap();
    assert_eq!(st.window_side(200.0), WINDOW_SIDE_MAX);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn view_reports_paths_and_ratio() {
    let root = temp_root("view");
    let st = ModelStore::load(root.clone(), 11);
    let v = st.view(40.0);
    assert_eq!(v.models.len(), 1);
    let m = &v.models[0];
    assert!(m.valid && m.is_current && !m.deletable);
    assert_eq!(m.window_ratio, 1.35);
    assert!(m.idle_png.as_deref().unwrap().ends_with("idle.png"));
    assert_eq!(m.idle_gifs.len(), 8);
    let json = serde_json::to_value(&v).unwrap();
    assert_eq!(json["models"][0]["scaleWalk"], 1.0);
    assert_eq!(json["models"][0]["windowRatio"], 1.35);
    assert_eq!(json["current"], 1);
    let _ = fs::remove_dir_all(&root);
}

// ---------------- 7 ô ảnh bổ sung: chào, nhảy cẫng, chóng mặt, 3 khả năng đặc biệt (đu dây, dịch chuyển, bay), thức dậy ----------------
#[test]
fn extra_slots_parse_and_file_names() {
    let expected = [("wave", "wave.gif"), ("jump", "jump.gif"), ("dizzy", "dizzy.gif"), ("sk_swing", "sk_swing.gif"), ("sk_teleport", "sk_teleport.gif"), ("sk_fly", "sk_fly.gif"), ("wake", "wake.gif")];
    assert_eq!(ExtraSlot::ALL.len(), expected.len());
    for (key, file) in expected {
        let slot = Slot::parse(key, None).unwrap();
        assert!(matches!(slot, Slot::Extra(_)), "{key}");
        assert_eq!(slot.file_name(), file);
        assert_eq!(slot.kind(), FileKind::Gif);
        assert!(validate_upload(slot, SEED_WALK).is_ok(), "{key} nhận GIF");
        assert!(validate_upload(slot, SEED_IDLE_PNG).is_ok(), "{key} nhận cả PNG");
    }
    for (i, e) in ExtraSlot::ALL.iter().enumerate() {
        assert_eq!(e.index(), i);
        assert_eq!(ExtraSlot::from_key(e.key()), Some(*e));
    }
    assert!(Slot::parse("wave.gif", None).is_err());
    assert!(Slot::parse("../wave", None).is_err());
    assert!(Slot::parse("Wave", None).is_err());
    // nhóm ăn / uống / gãi / vươn vai đã bỏ: không còn là ô hợp lệ
    for gone in ["eat", "drink", "scratch", "stretch"] {
        assert!(Slot::parse(gone, None).is_err(), "{gone} phải bị từ chối");
    }
    // các ô cũ không đổi
    assert_eq!(Slot::parse("scare", None), Ok(Slot::Scare));
    assert_eq!(Slot::Sleep.file_name(), "sleep.gif");
}

#[test]
fn wake_is_not_a_greeting_and_is_picked_only_when_present() {
    assert!(!ExtraSlot::GREET.contains(&ExtraSlot::Wake));
    let root = temp_root("wake");
    let mut st = ModelStore::load(root.clone(), 12);
    for extra in [ExtraSlot::Wake, ExtraSlot::Wave, ExtraSlot::Jump] {
        st.remove_file(1, Slot::Extra(extra)).unwrap();
    }
    assert!(st.wake_pick().is_none());
    st.import(1, Slot::Extra(ExtraSlot::Wake), &tiny_gif(&[50, 50])).unwrap();
    let a = st.wake_pick().unwrap();
    assert_eq!(a.extra.as_deref(), Some("wake"));
    // có ảnh Thức dậy mà không có ảnh chào → lời chào vẫn bỏ qua, không lấy nhầm ảnh Thức dậy
    assert!(st.greet_pick().is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extra_scales_are_sanitised_and_old_json_reads() {
    let mut c = ModelConfig::new(3, "x");
    c.extra_scales.insert("jump".into(), 99.0);
    c.extra_scales.insert("dizzy".into(), f64::NAN);
    c.extra_scales.insert("eat".into(), 1.5); // khóa của ảnh đã bỏ: bị loại
    c.extra_scales.insert("ghost".into(), 1.5); // khóa lạ bị bỏ
    c.sanitize(0);
    assert_eq!(c.extra_scales.get("jump"), Some(&SCALE_MAX));
    assert_eq!(c.extra_scales.get("dizzy"), Some(&1.0));
    assert!(!c.extra_scales.contains_key("eat"));
    assert!(!c.extra_scales.contains_key("ghost"));

    // models.json cũ không có extraScales vẫn đọc được
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2, "name": "Cũ", "scaleWalk": 1.5}"#).unwrap();
    assert!(old.extra_scales.is_empty());
    assert_eq!(old.scale_walk, 1.5);
    let new: ModelConfig = serde_json::from_str(r#"{"id": 2, "extraScales": {"dizzy": 1.5}}"#).unwrap();
    assert_eq!(new.extra_scale(ExtraSlot::Dizzy), 1.5);
    assert_eq!(new.extra_scale(ExtraSlot::Wave), 1.0);
}

#[test]
fn leftover_files_of_removed_actions_are_ignored() {
    // Người dùng cũ còn eat.gif... trên đĩa: không hiện, không tính vào kích thước cửa sổ, không bị xóa
    let root = temp_root("leftover");
    let mut st = ModelStore::load(root.clone(), 5);
    let dir = st.model_dir(1);
    for extra in ExtraSlot::ALL {
        st.remove_file(1, Slot::Extra(extra)).unwrap();
    }
    for index in (2..=8).rev() {
        st.remove_file(1, Slot::IdleGif(index)).unwrap();
    }
    st.remove_file(1, Slot::Puzzled).unwrap();
    st.remove_file(1, Slot::Scare).unwrap();
    for name in ["eat", "drink", "scratch", "stretch"] {
        fs::write(dir.join(format!("{name}.gif")), tiny_gif(&[50])).unwrap();
    }
    let mut c = st.models[0].clone();
    c.extra_scales.insert("eat".into(), 3.0);
    st.update(c).unwrap();
    assert!(st.view(40.0).models[0].extra.is_empty());
    assert_eq!(st.window_side(40.0), 40.0);
    assert!(dir.join("eat.gif").is_file());
    // động tác khi đứng yên vẫn chỉ lấy từ idle_N
    for _ in 0..20 {
        let a = st.next_idle().unwrap();
        assert_eq!((a.number, a.extra.is_none()), (1, true));
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extra_actions_via_store() {
    let root = temp_root("extra");
    let mut st = ModelStore::load(root.clone(), 77);
    for extra in ExtraSlot::ALL {
        st.remove_file(1, Slot::Extra(extra)).unwrap();
    }

    // Model chưa có ảnh bổ sung: view có map rỗng, không có lời chào
    let v = st.view(40.0);
    assert!(v.models[0].extra.is_empty());
    let json = serde_json::to_value(&v).unwrap();
    assert!(json["models"][0]["extra"].as_object().unwrap().is_empty());
    assert_eq!(json["models"][0]["extraScales"]["jump"], 1.35);
    assert!(st.greet_pick().is_none());

    // Chóng mặt: nhận GIF, từ chối PNG, hiện trong view dưới khóa "dizzy"
    st.import(1, Slot::Extra(ExtraSlot::Dizzy), &tiny_gif(&[50, 50])).unwrap();
    assert!(st.import(1, Slot::Extra(ExtraSlot::Dizzy), SEED_IDLE_PNG).is_ok());
    st.import(1, Slot::Extra(ExtraSlot::Dizzy), &tiny_gif(&[50, 50])).unwrap();
    assert!(st.view(40.0).models[0].extra["dizzy"].ends_with("dizzy.gif"));

    // Chào chỉ dùng wave/jump (chóng mặt không tính)
    assert!(st.greet_pick().is_none());
    st.import(1, Slot::Extra(ExtraSlot::Jump), &tiny_gif(&[20])).unwrap();
    let g = st.greet_pick().unwrap();
    assert_eq!((g.extra.as_deref(), g.duration_ms), (Some("jump"), 200));

    // Scale của ảnh bổ sung chỉ nới cửa sổ khi ảnh có thật
    let baseline = st.window_side(40.0);
    let mut c = st.models[0].clone();
    c.extra_scales.insert("dizzy".into(), 2.0);
    st.update(c).unwrap();
    assert_eq!(st.window_side(40.0), 80.0);
    st.remove_file(1, Slot::Extra(ExtraSlot::Dizzy)).unwrap();
    assert_eq!(st.window_side(40.0), baseline);
    assert!(st.view(40.0).models[0].extra.get("dizzy").is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn looks_default_clamp_and_window() {
    // File cũ không có `looks`: không xoay, không lật
    let c: ModelConfig = serde_json::from_str(r#"{"id":1}"#).unwrap();
    assert!(c.looks.is_empty());
    assert_eq!(c.look("walk"), Look::default());

    let mut c = ModelConfig::new(1, "x");
    c.looks.insert("walk".into(), Look { rotation: 999.0, flip: true });
    c.looks.insert("idle_3".into(), Look { rotation: 30.0, flip: false }); // chỉ có 2 idle: bị bỏ
    c.looks.insert("idle_2".into(), Look { rotation: f64::NAN, flip: false }); // = mặc định: bị bỏ
    c.looks.insert("eat".into(), Look { rotation: 10.0, flip: true }); // khóa lạ: bị bỏ
    c.sanitize(2);
    assert_eq!(c.look("walk"), Look { rotation: ROTATION_MAX, flip: true });
    assert_eq!(c.looks.len(), 1);

    // bội số của 90° không cần nới cửa sổ; 45° cần nới tối đa ≈ √2
    assert!((rotation_factor(90.0) - 1.0).abs() < 1e-9);
    assert!((rotation_factor(180.0) - 1.0).abs() < 1e-9);
    assert!((rotation_factor(45.0) - 2f64.sqrt()).abs() < 1e-9);
}
#[test]
fn walk_style_defaults_to_front_for_old_models_json() {
    // models.json cũ không có walkStyle / sideFacesLeft
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2, "name": "Cũ"}"#).unwrap();
    assert_eq!(old.walk_style, WalkStyle::Front);
    assert!(!old.side_faces_left);
    assert_eq!(ModelConfig::new(3, "Mới").walk_style, WalkStyle::Front);
}

#[test]
fn sleep_fx_style_is_sanitized() {
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2}"#).unwrap();
    assert_eq!(old.sleep_fx_text, "Z z z");
    assert_eq!(old.sleep_fx_color, "#ffffff");
    let mut c: ModelConfig = serde_json::from_str(
        r##"{"id": 2, "sleepFxText": "   ", "sleepFxColor": "rác", "sleepFxOutlineColor": "#FF5078", "sleepFxOutline": 99}"##,
    )
    .unwrap();
    c.sanitize(0);
    assert_eq!(c.sleep_fx_text, "Z z z");
    assert_eq!(c.sleep_fx_color, "#ffffff");
    assert_eq!(c.sleep_fx_outline_color, "#ff5078");
    assert_eq!(c.sleep_fx_outline, SLEEP_FX_OUTLINE_MAX);
    c.sleep_fx_text = "  zzz   ngủ   ngon ".into();
    c.sanitize(0);
    assert_eq!(c.sleep_fx_text, "zzz ngủ ngon");
}

#[test]
fn sleep_fx_defaults_on_for_old_models_json_and_size_is_clamped() {
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2, "name": "Cũ"}"#).unwrap();
    assert!(old.sleep_fx);
    assert_eq!(old.sleep_fx_size, 1.0);
    let mut c: ModelConfig = serde_json::from_str(r#"{"id": 2, "sleepFx": false, "sleepFxSize": 9}"#).unwrap();
    assert!(!c.sleep_fx);
    c.sanitize(0);
    assert_eq!(c.sleep_fx_size, SLEEP_FX_MAX);
    c.sleep_fx_size = f64::NAN;
    c.sanitize(0);
    assert_eq!(c.sleep_fx_size, 1.0);
}

#[test]
fn sleep_fx_offset_defaults_to_zero_and_is_clamped() {
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2}"#).unwrap();
    assert_eq!(old.sleep_fx_x, 0.0);
    assert_eq!(old.sleep_fx_y, 0.0);
    let mut c: ModelConfig = serde_json::from_str(r#"{"id": 2, "sleepFxX": 999, "sleepFxY": -999}"#).unwrap();
    c.sanitize(0);
    assert_eq!(c.sleep_fx_x, SLEEP_FX_OFFSET_MAX);
    assert_eq!(c.sleep_fx_y, -SLEEP_FX_OFFSET_MAX);
    c.sleep_fx_x = f64::NAN;
    c.sanitize(0);
    assert_eq!(c.sleep_fx_x, 0.0);
}

#[test]
fn walk_style_round_trips_and_tolerates_unknown_values() {
    let side: ModelConfig =
        serde_json::from_str(r#"{"id": 2, "walkStyle": "side", "sideFacesLeft": true}"#).unwrap();
    assert_eq!(side.walk_style, WalkStyle::Side);
    assert!(side.side_faces_left);

    let json = serde_json::to_string(&side).unwrap();
    assert!(json.contains(r#""walkStyle":"side""#), "{json}");
    assert!(json.contains(r#""sideFacesLeft":true"#), "{json}");

    // giá trị lạ → chính diện, không làm hỏng việc đọc cả file
    let weird: ModelConfig = serde_json::from_str(r#"{"id": 2, "walkStyle": "diagonal"}"#).unwrap();
    assert_eq!(weird.walk_style, WalkStyle::Front);
}

#[test]
fn default_model_puzzled_scale_and_reaction_duration() {
    let root = temp_root("puzzled");
    let mut st = ModelStore::load(root.clone(), 5);
    // model_1 mới có cỡ Ngạc nhiên mặc định 107% (khớp với số hiện trong Cài đặt)
    assert_eq!(st.models[0].scale_puzzled, PUZZLED_DEFAULT_SCALE);
    // thời lượng phản ứng = đúng một vòng GIF đi kèm (không phải số cố định)
    let expect = gif_duration_ms(SEED_PUZZLED).unwrap().clamp(GIF_MIN_MS, GIF_MAX_MS);
    assert_eq!(st.reaction_ms(false), Some(expect));
    assert!(st.reaction_ms(true).is_some());
    // người dùng chỉnh về 100% thì lần mở sau không bị đặt lại
    st.models[0].scale_puzzled = 1.0;
    st.save();
    let again = ModelStore::load(root.clone(), 6);
    assert_eq!(again.models[0].scale_puzzled, 1.0);
    let _ = fs::remove_dir_all(&root);
}
#[test]
fn swing_anchor_defaults_to_zero_for_old_models_json() {
    let old: ModelConfig = serde_json::from_str(r#"{"id": 2, "name": "Cũ"}"#).unwrap();
    assert_eq!((old.swing_anchor_x, old.swing_anchor_y), (0.0, 0.0));
}

#[test]
fn swing_anchor_offset_is_clamped() {
    let mut c: ModelConfig =
        serde_json::from_str(r#"{"id": 2, "swingAnchorX": 999, "swingAnchorY": -999}"#).unwrap();
    c.sanitize(0);
    assert_eq!(c.swing_anchor_x, SKILL_FX_OFFSET_MAX);
    assert_eq!(c.swing_anchor_y, -SKILL_FX_OFFSET_MAX);
    c.swing_anchor_x = f64::NAN;
    c.swing_anchor_y = f64::INFINITY;
    c.sanitize(0);
    assert_eq!((c.swing_anchor_x, c.swing_anchor_y), (0.0, 0.0));
}

#[test]
fn swing_anchor_is_scaled_by_the_visible_image_and_follows_the_style() {
    let root = temp_root("swing_anchor");
    let mut st = ModelStore::load(root.clone(), 5);
    // model mặc định là mặt bên; neo mặc định vẫn ở chỗ cũ.
    let default_anchor = st.swing_anchor();
    assert_eq!((default_anchor.x, default_anchor.y), (0.0, 0.0));
    assert!(default_anchor.forward);

    st.models[0].swing_anchor_x = 50.0;
    st.models[0].swing_anchor_y = -20.0;
    let a = st.swing_anchor();
    assert!(a.x > 0.0 && a.x <= 0.5, "{a:?}");
    assert!((a.y / a.x + 0.4).abs() < 1e-9, "tỉ lệ X:Y giữ nguyên sau khi nhân cỡ ảnh: {a:?}");
    assert!(a.forward);

    // Chính diện không dời neo theo hướng nhìn.
    st.models[0].walk_style = WalkStyle::Front;
    assert!(!st.swing_anchor().forward);
    let _ = fs::remove_dir_all(root);
}
#[test]
fn image_dims_reads_png_and_gif_headers() {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    png.extend_from_slice(&120u32.to_be_bytes());
    png.extend_from_slice(&80u32.to_be_bytes());
    assert_eq!(files::image_dims(&png), Some((120, 80)));
    let mut gif = b"GIF89a".to_vec();
    gif.extend_from_slice(&64u16.to_le_bytes());
    gif.extend_from_slice(&96u16.to_le_bytes());
    gif.extend_from_slice(&[0; 14]);
    assert_eq!(files::image_dims(&gif), Some((64, 96)));
    assert_eq!(files::image_dims(b"hello"), None);
    assert_eq!(files::image_dims(&png[..20]), None, "thiếu byte thì không đoán");
}

#[test]
fn sprite_pad_is_the_transparent_gap_around_the_picture() {
    use crate::sim::physics::Pad;
    // ảnh vuông chiếm nửa cạnh cửa sổ 100px: căn đáy-giữa → mỗi bên 25, trên 50, dưới 0
    assert_eq!(sprite_pad(0.5, None, 100.0), Pad { left: 25.0, right: 25.0, top: 50.0 });
    // ảnh vừa khít cửa sổ: không có khe
    assert_eq!(sprite_pad(1.0, Some((50, 50)), 100.0), Pad::default());
    // ảnh cao (1:2) vừa khít ô: hẹp lại hai bên, đầy chiều cao
    assert_eq!(sprite_pad(1.0, Some((50, 100)), 100.0), Pad { left: 25.0, right: 25.0, top: 0.0 });
    // ảnh rộng (2:1): đầy chiều rộng, thấp hơn nên có khe phía trên
    assert_eq!(sprite_pad(1.0, Some((100, 50)), 100.0), Pad { left: 0.0, right: 0.0, top: 50.0 });
    // tỉ lệ ngoài khoảng được kẹp, không ra số âm
    assert_eq!(sprite_pad(3.0, Some((10, 10)), 100.0), Pad::default());
}