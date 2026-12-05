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
    assert!(validate_upload(Slot::IdleGif(2), SEED_IDLE_GIF).is_ok());

    let e = validate_upload(Slot::IdlePng, SEED_WALK).unwrap_err();
    assert!(e.contains("chỉ nhận file PNG") && e.contains("file GIF"), "{e}");
    let e = validate_upload(Slot::Roll, SEED_IDLE_PNG).unwrap_err();
    assert!(e.contains("chỉ nhận file GIF") && e.contains("file PNG"), "{e}");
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
    c.weight = 999_999;
    c.scale = 99.0;
    c.scale_walk = f64::NAN;
    c.scale_roll = 0.0;
    c.idle_gif_scales = vec![10.0, 0.1, 1.0, 1.0];
    c.idle_wait_min_s = 50.0;
    c.idle_wait_max_s = 5.0;
    c.sanitize(2);
    assert_eq!(c.name, "Model 5");
    assert_eq!(c.weight, WEIGHT_MAX);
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
    assert_eq!(c.weight, 1);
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
    assert_eq!(f.idle_count, 1);
    assert_eq!(st.models[0].idle_gif_scales.len(), 1);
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

    // models.json đọc lại được
    st.save();
    let again = ModelStore::load(root.clone(), 999);
    assert_eq!(again.models.len(), 1);
    assert_eq!(again.models[0].id, 1);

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
    assert_eq!(m.window_ratio, 1.0);
    assert!(m.idle_png.as_deref().unwrap().ends_with("idle.png"));
    assert_eq!(m.idle_gifs.len(), 1);
    let json = serde_json::to_value(&v).unwrap();
    assert_eq!(json["models"][0]["scaleWalk"], 1.0);
    assert_eq!(json["models"][0]["windowRatio"], 1.0);
    assert_eq!(json["current"], 1);
    let _ = fs::remove_dir_all(&root);
}
