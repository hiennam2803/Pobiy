//! Mô hình nhân vật: dữ liệu `models.json`, thư mục `models/model_N/`, kiểm tra và ghi file.
//!
//! Mỗi model gồm (CHỈ PNG và GIF):
//! `idle.png` (bắt buộc), `idle_1.gif`, `idle_2.gif`... (động tác đứng yên, đánh số liên tục),
//! `walk.gif`, `roll.gif`, `puzzled.gif`, `angry.gif`, `scare.gif`, `drowsy.gif`, `sleep.gif`,
//! và 7 ảnh bổ sung `wave/jump/dizzy/sk_swing/sk_teleport/sk_fly/wake.gif` (map `extra`).
//! Module này không đụng tới cửa sổ; chỉ `init` dùng `AppHandle` để tìm thư mục cấu hình.
//!
//! - `files`  loại file, ô ảnh (`Slot`), kiểm tra file thả vào, thời lượng GIF
//! - `select` chọn động tác đứng yên
//! - `tests`  unit test của cả module

mod files;
pub(crate) mod select;

use crate::common::config::SIZE_MIN;
use crate::models::select::{pick_one, IdlePicker};
pub(crate) use files::{ExtraSlot, Slot};
use files::{gif_duration_ms, image_dims, validate_upload, GIF_FALLBACK_MS, GIF_MAX_MS, GIF_MIN_MS};
use crate::sim::physics::Pad;
use crate::skills::swing::anchor::WebAnchor;
use crate::skills::swing::style::{
    fix_opacity, fix_thickness, normalize_hex, parse_hex, WebPaint, WebShape, COLOR_DEFAULT, OPACITY_DEFAULT,
    THICKNESS_DEFAULT,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

/// Dung lượng tối đa mỗi file người dùng thả vào.
pub(crate) const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// Scale cho phép: 50% – 300%.
pub(crate) const SCALE_MIN: f64 = 0.5;
pub(crate) const SCALE_MAX: f64 = 3.0;
/// Khoảng chờ giữa hai lần làm động tác (giây).
pub(crate) const WAIT_MIN_S: f64 = 0.5;
pub(crate) const WAIT_MAX_S: f64 = 600.0;
pub(crate) const WAIT_DEFAULT_MIN_S: f64 = 4.0;
pub(crate) const WAIT_DEFAULT_MAX_S: f64 = 10.0;
/// Cạnh tối đa của cửa sổ pet (logical px) khi nới theo scale.
pub(crate) const WINDOW_SIDE_MAX: f64 = 1000.0;
pub(crate) const NAME_MAX_CHARS: usize = 40;
/// model_1 = POBIY mặc định: sửa được, không xóa được.
pub(crate) const DEFAULT_MODEL_ID: u32 = 1;
/// Cỡ mặc định của ảnh ngạc nhiên (`puzzled.gif`) đi kèm model_1.
pub(crate) const PUZZLED_DEFAULT_SCALE: f64 = 1.07;
const DEFAULT_MODEL_IDLE_GIF_SCALES: [f64; 8] = [1.0, 1.0, 1.04, 1.0, 1.0, 1.15, 1.0, 1.0];

// Dữ liệu mặc định của model_1 (đóng gói sẵn trong file chạy, chép ra đĩa lần đầu).
const SEED_IDLE_PNG: &[u8] = include_bytes!("../../../public/model.png");
const SEED_IDLE_GIFS: [&[u8]; 8] = [
    include_bytes!("../../../public/blinkeyes.gif"),
    include_bytes!("../../../public/lookaround.gif"),
    include_bytes!("../../../public/sneeze.gif"),
    include_bytes!("../../../public/buzzled.gif"),
    include_bytes!("../../../public/sleepy.gif"),
    include_bytes!("../../../public/wakeup.gif"),
    include_bytes!("../../../public/babble.gif"),
    include_bytes!("../../../public/hello.gif"),
];
#[cfg(test)]
const SEED_IDLE_GIF: &[u8] = SEED_IDLE_GIFS[0];
const SEED_WALK: &[u8] = include_bytes!("../../../public/walk.gif");
const SEED_ROLL: &[u8] = include_bytes!("../../../public/roll.gif");
const SEED_PUZZLED: &[u8] = include_bytes!("../../../public/surprise.gif");
const SEED_ANGRY: &[u8] = include_bytes!("../../../public/angry.gif");
const SEED_SCARE: &[u8] = include_bytes!("../../../public/scare.gif");
const SEED_DROWSY: &[u8] = include_bytes!("../../../public/sleepy.gif");
const SEED_SLEEP: &[u8] = include_bytes!("../../../public/sleeping.gif");
const SEED_WAVE: &[u8] = include_bytes!("../../../public/hello.gif");
const SEED_JUMP: &[u8] = include_bytes!("../../../public/exult.gif");
const SEED_DIZZY: &[u8] = include_bytes!("../../../public/dizzy.gif");
const SEED_SK_SWING: &[u8] = include_bytes!("../../../public/climb.gif");
const SEED_SK_TELEPORT: &[u8] = include_bytes!("../../../public/teleport.gif");
const SEED_SK_FLY: &[u8] = include_bytes!("../../../public/fly.gif");
const SEED_WAKE: &[u8] = include_bytes!("../../../public/wakeup.gif");

// ---------------- Cấu hình model (models.json) ----------------
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelConfig {
    pub(crate) id: u32,
    pub(crate) name: String,
    /// Scale chung của model; scale cuối = cỡ gốc × scale model × scale animation.
    pub(crate) scale: f64,
    /// Scale riêng: PNG đứng yên (cũng là hình dự phòng) và từng animation.
    pub(crate) scale_idle: f64,
    pub(crate) scale_walk: f64,
    pub(crate) scale_roll: f64,
    pub(crate) scale_puzzled: f64,
    pub(crate) scale_angry: f64,
    pub(crate) scale_scare: f64,
    pub(crate) scale_drowsy: f64,
    pub(crate) scale_sleep: f64,
    /// Scale riêng của từng `idle_N.gif` (phần tử i ứng với idle_{i+1}.gif).
    pub(crate) idle_gif_scales: Vec<f64>,
    pub(crate) idle_wait_min_s: f64,
    pub(crate) idle_wait_max_s: f64,
    /// Túi xáo: mỗi động tác ra đủ một lượt rồi mới xáo lại.
    pub(crate) shuffle: bool,
    /// Kiểu sợi tơ của model này: màu "#rrggbb", độ dày (px), độ đậm (0,2–1) và hình dáng.
    pub(crate) web_color: String,
    pub(crate) web_thickness: f64,
    pub(crate) web_opacity: f64,
    pub(crate) web_shape: WebShape,
    /// Scale riêng của các ảnh bổ sung, khóa = `ExtraSlot::key()`.
    /// Khóa của ảnh đã bỏ ("eat"...) trong file cũ sẽ bị loại khi `sanitize`.
    /// Thưa: khóa thiếu = 100%. File `models.json` cũ không có trường này vẫn đọc được.
    #[serde(default)]
    pub(crate) extra_scales: BTreeMap<String, f64>,
    /// Xoay / lật riêng của từng ảnh, khóa = tên ô ảnh: "idle_png", "walk", "roll", "puzzled", "angry",
    /// "scare", "drowsy", "sleep", "wave", "jump", "dizzy" và "idle_1", "idle_2"... cho `idle_N.gif`.
    /// Thưa: khóa thiếu = không xoay, không lật. File `models.json` cũ không có trường này vẫn đọc được.
    #[serde(default)]
    pub(crate) looks: BTreeMap<String, Look>,
    /// Góc nhìn dùng chung (đi bộ, đu dây, kỹ năng khác): chính diện (mặc định) hoặc mặt bên. File `models.json` cũ không có trường này → chính diện.
    #[serde(default)]
    pub(crate) walk_style: WalkStyle,
    /// Chỉ dùng khi `walk_style = Side`: ảnh gốc đang nhìn sang TRÁI (false = nhìn sang phải).
    #[serde(default)]
    pub(crate) side_faces_left: bool,
    /// Điểm sợi tơ dính vào nhân vật khi đu dây, dời so với chỗ mặc định (giữa ngang, cao ~43% cửa sổ), tính bằng %
    /// cạnh ảnh đu dây: X dương = sang phải (góc nhìn "mặt bên" thì = về phía nhân vật nhìn), Y dương = lên trên.
    /// Kẹp trong [-SKILL_FX_OFFSET_MAX, SKILL_FX_OFFSET_MAX]; File cũ không có → 0 (đúng chỗ cũ).
    pub(crate) swing_anchor_x: f64,
    pub(crate) swing_anchor_y: f64,
    /// Hiệu ứng ngủ: chữ "Z z z" bay lên ở góc trên bên phải nhân vật khi đang ngủ. Mặc định bật.
    /// File `models.json` cũ không có trường này → bật (nhờ `Default` của cả struct).
    pub(crate) sleep_fx: bool,
    /// Cỡ chữ hiệu ứng ngủ (1.0 = 100%), kẹp trong [SLEEP_FX_MIN, SLEEP_FX_MAX].
    pub(crate) sleep_fx_size: f64,
    /// Chữ của hiệu ứng ngủ; các phần cách nhau bằng dấu cách bay lên lần lượt (mặc định "Z z z").
    pub(crate) sleep_fx_text: String,
    /// Màu chữ và màu viền ("#rrggbb").
    pub(crate) sleep_fx_color: String,
    pub(crate) sleep_fx_outline_color: String,
    /// Độ dày viền (px), 0 = không viền.
    pub(crate) sleep_fx_outline: f64,
    /// Dịch vị trí hiệu ứng ngủ so với góc trên bên phải của ảnh nhân vật, tính bằng % cạnh ảnh,
    /// theo hệ trục của nhân vật (xoay cùng mặt bám): X dương = sang phải, Y dương = lên trên.
    /// Kẹp trong [-SLEEP_FX_OFFSET_MAX, SLEEP_FX_OFFSET_MAX]; File `models.json` cũ không có → 0.
    pub(crate) sleep_fx_x: f64,
    pub(crate) sleep_fx_y: f64,
}

pub(crate) const SLEEP_FX_MIN: f64 = 0.5;
pub(crate) const SLEEP_FX_MAX: f64 = 2.0;
pub(crate) const SLEEP_FX_TEXT_DEFAULT: &str = "Z z z";
pub(crate) const SLEEP_FX_TEXT_MAX_CHARS: usize = 20;
pub(crate) const SLEEP_FX_COLOR_DEFAULT: &str = "#ffffff";
pub(crate) const SLEEP_FX_OUTLINE_COLOR_DEFAULT: &str = "#3b3f8f";
pub(crate) const SLEEP_FX_OUTLINE_DEFAULT: f64 = 1.0;
pub(crate) const SLEEP_FX_OUTLINE_MAX: f64 = 4.0;
pub(crate) const SLEEP_FX_OFFSET_MAX: f64 = 100.0;

/// "#rrggbb" hợp lệ thì chuẩn hoá về chữ thường, sai thì dùng `fallback`.
fn fix_hex_or(s: &str, fallback: &str) -> String {
    match parse_hex(s) {
        Some(_) => normalize_hex(s),
        None => fallback.to_string(),
    }
}

/// Xoay (độ, -180..180, dương = theo chiều kim đồng hồ) và lật ngang của một ảnh.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub(crate) rotation: f64,
    pub(crate) flip: bool,
}

/// Góc nhìn của một model (dùng chung cho đi bộ, đu dây và mọi khả năng đặc biệt; tên cũ "kiểu đi bộ").
/// - `Front` (mặc định): ảnh nhìn chính diện, trái/phải như nhau nên không lật theo hướng đi.
/// - `Side`: ảnh nhìn nghiêng (mặt bên); cả sprite được lật ngang theo hướng đi để không bị đi lùi.
///
/// Giá trị lạ trong `models.json` (sửa tay sai) được coi là `Front` thay vì làm hỏng cả file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WalkStyle {
    Side,
    #[default]
    #[serde(other)]
    Front,
}

/// Giới hạn dời của hiệu ứng khả năng đặc biệt (% cạnh ảnh).
pub(crate) const SKILL_FX_OFFSET_MAX: f64 = 100.0;

/// Giới hạn góc xoay (độ).
pub(crate) const ROTATION_MAX: f64 = 180.0;

/// Các khóa ô ảnh cố định (ngoài `idle_N`) được phép có trong `looks`.
const LOOK_KEYS: [&str; 14] = [
    "idle_png", "walk", "roll", "puzzled", "angry", "scare", "drowsy", "sleep", "wave", "jump", "dizzy", "sk_swing",
    "sk_teleport", "sk_fly",
];

/// Hệ số nới cửa sổ để ảnh vuông xoay `deg` độ không bị cắt góc (1 khi xoay bội số của 90°, tối đa √2).
pub(crate) fn rotation_factor(deg: f64) -> f64 {
    let r = deg.to_radians();
    (r.sin().abs() + r.cos().abs()).max(1.0)
}

fn look_key_valid(key: &str, idle_count: usize) -> bool {
    LOOK_KEYS.contains(&key)
        || key
            .strip_prefix("idle_")
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|n| (1..=idle_count).contains(&n))
}

fn default_model_config() -> ModelConfig {
    let mut config = ModelConfig::new(DEFAULT_MODEL_ID, "POBIY");
    config.scale_puzzled = PUZZLED_DEFAULT_SCALE;
    config.scale_scare = 1.05;
    config.idle_gif_scales = DEFAULT_MODEL_IDLE_GIF_SCALES.to_vec();
    config.walk_style = WalkStyle::Side;
    config.extra_scales.extend([
        ("jump".to_string(), 1.35),
        ("sk_fly".to_string(), 1.25),
        ("wake".to_string(), 1.15),
        ("wave".to_string(), 1.08),
    ]);
    config
}

impl Default for ModelConfig {
    fn default() -> Self {
        ModelConfig {
            id: 0,
            name: String::new(),
            scale: 1.0,
            scale_idle: 1.0,
            scale_walk: 1.0,
            scale_roll: 1.0,
            scale_puzzled: 1.0,
            scale_angry: 1.0,
            scale_scare: 1.0,
            scale_drowsy: 1.0,
            scale_sleep: 1.0,
            idle_gif_scales: Vec::new(),
            idle_wait_min_s: WAIT_DEFAULT_MIN_S,
            idle_wait_max_s: WAIT_DEFAULT_MAX_S,
            shuffle: false,
            web_color: COLOR_DEFAULT.to_string(),
            web_thickness: THICKNESS_DEFAULT,
            web_opacity: OPACITY_DEFAULT,
            web_shape: WebShape::default(),
            extra_scales: BTreeMap::new(),
            looks: BTreeMap::new(),
            walk_style: WalkStyle::default(),
            side_faces_left: false,
            swing_anchor_x: 0.0,
            swing_anchor_y: 0.0,
            sleep_fx: true,
            sleep_fx_size: 1.0,
            sleep_fx_text: SLEEP_FX_TEXT_DEFAULT.to_string(),
            sleep_fx_color: SLEEP_FX_COLOR_DEFAULT.to_string(),
            sleep_fx_outline_color: SLEEP_FX_OUTLINE_COLOR_DEFAULT.to_string(),
            sleep_fx_outline: SLEEP_FX_OUTLINE_DEFAULT,
            sleep_fx_x: 0.0,
            sleep_fx_y: 0.0,
        }
    }
}

fn fix_scale(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(SCALE_MIN, SCALE_MAX)
    } else {
        1.0
    }
}

fn fix_offset(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-SLEEP_FX_OFFSET_MAX, SLEEP_FX_OFFSET_MAX)
    } else {
        0.0
    }
}

fn fix_skill_offset(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-SKILL_FX_OFFSET_MAX, SKILL_FX_OFFSET_MAX)
    } else {
        0.0
    }
}

fn fix_wait(v: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(WAIT_MIN_S, WAIT_MAX_S)
    } else {
        fallback
    }
}

impl ModelConfig {
    pub(crate) fn new(id: u32, name: &str) -> Self {
        ModelConfig { id, name: name.to_string(), ..Default::default() }
    }

    /// Ép mọi giá trị về khoảng hợp lệ; `idle_count` = số `idle_N.gif` thật sự có trên đĩa.
    fn sanitize(&mut self, idle_count: usize) {
        let name: String = self.name.trim().chars().take(NAME_MAX_CHARS).collect();
        self.name = if name.is_empty() { format!("Model {}", self.id) } else { name };
        self.scale = fix_scale(self.scale);
        self.scale_idle = fix_scale(self.scale_idle);
        self.scale_walk = fix_scale(self.scale_walk);
        self.scale_roll = fix_scale(self.scale_roll);
        self.scale_puzzled = fix_scale(self.scale_puzzled);
        self.scale_angry = fix_scale(self.scale_angry);
        self.scale_scare = fix_scale(self.scale_scare);
        self.scale_drowsy = fix_scale(self.scale_drowsy);
        self.scale_sleep = fix_scale(self.scale_sleep);
        self.sleep_fx_size = if self.sleep_fx_size.is_finite() {
            self.sleep_fx_size.clamp(SLEEP_FX_MIN, SLEEP_FX_MAX)
        } else {
            1.0
        };
        // chữ: gộp khoảng trắng thừa, cắt độ dài; trống thì về mặc định
        let text = self.sleep_fx_text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text: String = text.chars().take(SLEEP_FX_TEXT_MAX_CHARS).collect::<String>().trim().to_string();
        self.sleep_fx_text = if text.is_empty() { SLEEP_FX_TEXT_DEFAULT.to_string() } else { text };
        self.sleep_fx_color = fix_hex_or(&self.sleep_fx_color, SLEEP_FX_COLOR_DEFAULT);
        self.sleep_fx_outline_color = fix_hex_or(&self.sleep_fx_outline_color, SLEEP_FX_OUTLINE_COLOR_DEFAULT);
        self.sleep_fx_outline = if self.sleep_fx_outline.is_finite() {
            self.sleep_fx_outline.clamp(0.0, SLEEP_FX_OUTLINE_MAX)
        } else {
            SLEEP_FX_OUTLINE_DEFAULT
        };
        self.sleep_fx_x = fix_offset(self.sleep_fx_x);
        self.sleep_fx_y = fix_offset(self.sleep_fx_y);
        self.swing_anchor_x = fix_skill_offset(self.swing_anchor_x);
        self.swing_anchor_y = fix_skill_offset(self.swing_anchor_y);
        self.idle_gif_scales.resize(idle_count, 1.0);
        for s in &mut self.idle_gif_scales {
            *s = fix_scale(*s);
        }
        self.idle_wait_min_s = fix_wait(self.idle_wait_min_s, WAIT_DEFAULT_MIN_S);
        self.idle_wait_max_s =
            fix_wait(self.idle_wait_max_s, WAIT_DEFAULT_MAX_S).max(self.idle_wait_min_s);
        self.web_color = normalize_hex(&self.web_color);
        self.web_thickness = fix_thickness(self.web_thickness);
        self.web_opacity = fix_opacity(self.web_opacity);
        // chỉ giữ khóa của ảnh có thật, ép góc xoay về khoảng hợp lệ, bỏ mục mặc định cho gọn file
        self.looks.retain(|k, _| look_key_valid(k, idle_count));
        for l in self.looks.values_mut() {
            l.rotation = if l.rotation.is_finite() {
                l.rotation.clamp(-ROTATION_MAX, ROTATION_MAX).round()
            } else {
                0.0
            };
        }
        self.looks.retain(|_, l| *l != Look::default());
        // chỉ giữ khóa của ô bổ sung có thật; giá trị ép về khoảng hợp lệ
        self.extra_scales.retain(|k, _| ExtraSlot::from_key(k).is_some());
        for v in self.extra_scales.values_mut() {
            *v = fix_scale(*v);
        }
    }

    /// Xoay / lật của ảnh `key` (mặc định: không xoay, không lật).
    pub(crate) fn look(&self, key: &str) -> Look {
        self.looks.get(key).copied().unwrap_or_default()
    }

    /// Scale riêng của một ảnh bổ sung (mặc định 100%).
    pub(crate) fn extra_scale(&self, slot: ExtraSlot) -> f64 {
        self.extra_scales.get(slot.key()).copied().unwrap_or(1.0)
    }

    /// Bộ thông số vẽ sợi tơ của model này.
    pub(crate) fn web_paint(&self) -> WebPaint {
        WebPaint::new(&self.web_color, self.web_thickness, self.web_opacity, self.web_shape)
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ModelsFile {
    models: Vec<ModelConfig>,
    /// Nhân vật đang dùng (chọn bằng “Dùng ngay”); nhớ qua các lần mở app. Thiếu/không hợp lệ → model đầu tiên hợp lệ.
    current: Option<u32>,
}

/// Những file thật sự có trên đĩa của một model.
#[derive(Clone, Copy, Default)]
struct ModelFiles {
    has_png: bool,
    idle_count: usize,
    has_walk: bool,
    has_roll: bool,
    has_puzzled: bool,
    has_angry: bool,
    has_scare: bool,
    has_drowsy: bool,
    has_sleep: bool,
    /// Ảnh bổ sung nào đang có (chỉ số theo `ExtraSlot::index`).
    extra: [bool; ExtraSlot::COUNT],
}

/// Scale tổng lớn nhất trong các hình model thật sự dùng (PNG luôn tính vì là hình dự phòng).
/// Khe giữa cửa sổ (vuông, cạnh `window_side`) và hình nhìn thấy: hình nằm trong ô `side` × `side` (phần cạnh cửa sổ),
/// khớp theo tỉ lệ ảnh (`object-fit: contain`), căn đáy–giữa. Không biết tỉ lệ ảnh thì coi như vuông.
pub(crate) fn sprite_pad(side: f64, dims: Option<(u32, u32)>, window_side: f64) -> Pad {
    let b = side.clamp(0.0, 1.0) * window_side;
    let (w, h) = dims.map_or((1.0, 1.0), |(w, h)| (f64::from(w), f64::from(h)));
    let (vw, vh) = if h > w { (b * w / h, b) } else { (b, b * h / w) };
    let lr = ((window_side - vw) / 2.0).max(0.0);
    Pad { left: lr, right: lr, top: (window_side - vh).max(0.0) }
}

fn max_total_scale(c: &ModelConfig, f: &ModelFiles) -> f64 {
    // Mỗi ảnh chiếm scale × hệ số nới theo góc xoay riêng của nó.
    let mut m = c.scale_idle * rotation_factor(c.look("idle_png").rotation);
    let mut take = |present: bool, scale: f64, key: &str| {
        if present {
            m = m.max(scale * rotation_factor(c.look(key).rotation));
        }
    };
    take(f.has_walk, c.scale_walk, "walk");
    take(f.has_roll, c.scale_roll, "roll");
    take(f.has_puzzled, c.scale_puzzled, "puzzled");
    take(f.has_angry, c.scale_angry, "angry");
    take(f.has_scare, c.scale_scare, "scare");
    take(f.has_drowsy, c.scale_drowsy, "drowsy");
    take(f.has_sleep, c.scale_sleep, "sleep");
    for (i, s) in c.idle_gif_scales.iter().take(f.idle_count).enumerate() {
        take(true, *s, &format!("idle_{}", i + 1));
    }
    for slot in ExtraSlot::ALL {
        take(f.extra[slot.index()], c.extra_scale(slot), slot.key());
    }
    c.scale * m
}

// ---------------- Dữ liệu gửi sang frontend ----------------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    #[serde(flatten)]
    pub(crate) config: ModelConfig,
    /// Có PNG đứng yên → mới được chọn.
    pub(crate) valid: bool,
    pub(crate) deletable: bool,
    pub(crate) is_current: bool,
    /// Cạnh cửa sổ pet / cỡ gốc: ảnh có scale tổng s chiếm s / window_ratio cạnh cửa sổ.
    pub(crate) window_ratio: f64,
    /// Đổi mỗi khi file thay đổi; frontend gắn `?v=rev` để webview không dùng ảnh cũ.
    pub(crate) rev: u64,
    pub(crate) idle_png: Option<String>,
    pub(crate) idle_gifs: Vec<String>,
    pub(crate) walk: Option<String>,
    pub(crate) roll: Option<String>,
    pub(crate) puzzled: Option<String>,
    pub(crate) angry: Option<String>,
    pub(crate) scare: Option<String>,
    pub(crate) drowsy: Option<String>,
    pub(crate) sleep: Option<String>,
    /// Đường dẫn các ảnh bổ sung ĐANG CÓ (khóa = `ExtraSlot::key()`); model cũ → map rỗng.
    pub(crate) extra: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsView {
    pub(crate) models: Vec<ModelView>,
    pub(crate) current: Option<u32>,
    pub(crate) max_file_mb: usize,
}

/// Động tác được chọn: `idle_N.gif` (số thứ tự 1-based) hoặc ảnh chào (`extra` = khóa,
/// `number` = 0), kèm thời lượng một vòng GIF.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct IdleAction {
    pub(crate) number: u32,
    pub(crate) duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) extra: Option<String>,
}

// ---------------- Kho model ----------------
pub(crate) struct ModelStore {
    root: PathBuf, // thư mục cấu hình app; models.json và models/ nằm trong đây
    models: Vec<ModelConfig>,
    pub(crate) current: Option<u32>,
    rev: u64,
    picker: IdlePicker,
    picker_model: u32,
    rng: u64,
}

pub(crate) struct ModelState(pub(crate) Mutex<ModelStore>);

/// Tạo kho model và đăng ký làm state của app. Gọi một lần trong `setup`.
pub(crate) fn init(app: &AppHandle) {
    let root = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("pobiy"));
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x2545_F491_4F6C_DD1D);
    app.manage(ModelState(Mutex::new(ModelStore::load(root, seed))));
}

fn io_err(what: &str, e: std::io::Error) -> String {
    format!("{what}: {e}")
}

fn write_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| io_err("Không ghi được file", e))
}

impl ModelStore {
    /// Đọc `models.json` (thiếu field vẫn được), chỉnh lại giá trị, đảm bảo có model_1.
    pub(crate) fn load(root: PathBuf, seed: u64) -> ModelStore {
        let mut store = ModelStore {
            root,
            models: Vec::new(),
            current: None,
            rev: seed / 1_000_000_000, // đổi theo mỗi lần mở app để bỏ cache ảnh cũ
            picker: IdlePicker::default(),
            picker_model: 0,
            rng: seed | 1, // xorshift không được seed = 0
        };
        let _ = fs::create_dir_all(store.models_dir());

        let path = store.json_path();
        let mut file = ModelsFile::default();
        if let Ok(text) = fs::read_to_string(&path) {
            match serde_json::from_str::<ModelsFile>(&text) {
                Ok(f) => file = f,
                Err(e) => {
                    // File hỏng: giữ lại bản sao thay vì ghi đè mất dữ liệu.
                    eprintln!("[POBIY] models.json hỏng ({e}); sao lưu thành models.json.bak");
                    let _ = fs::rename(&path, store.root.join("models.json.bak"));
                }
            }
        }
        let saved_current = file.current;
        for m in file.models {
            if m.id != 0 && !store.models.iter().any(|x| x.id == m.id) {
                store.models.push(m);
            }
        }
        if !store.models.iter().any(|m| m.id == DEFAULT_MODEL_ID) {
            store.models.insert(0, default_model_config());
            store.seed_default_files();
        }
        for i in 0..store.models.len() {
            let count = store.scan(store.models[i].id).idle_count;
            store.models[i].sanitize(count);
        }
        store.current = saved_current;
        store.ensure_current();
        store.save();
        store
    }

    fn models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    fn model_dir(&self, id: u32) -> PathBuf {
        self.models_dir().join(format!("model_{id}"))
    }

    fn json_path(&self) -> PathBuf {
        self.root.join("models.json")
    }

    pub(crate) fn save(&self) {
        let file = ModelsFile { models: self.models.clone(), current: self.current };
        if let Ok(text) = serde_json::to_string_pretty(&file) {
            let _ = fs::write(self.json_path(), text);
        }
    }

    /// Số ngẫu nhiên [0,1) bằng xorshift64 (giống `Sim::rnd`).
    fn rnd(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Chép dữ liệu mặc định của model_1 (chỉ lần đầu, khi chưa có model_1 trong models.json).
    fn seed_default_files(&self) {
        let dir = self.model_dir(DEFAULT_MODEL_ID);
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let mut seeds: Vec<(Slot, &[u8])> = vec![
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
        seeds.extend(SEED_IDLE_GIFS.iter().enumerate().map(|(index, bytes)| {
            (Slot::IdleGif(index as u32 + 1), *bytes)
        }));
        seeds.push((Slot::Scare, SEED_SCARE)); // file thiếu thì được chép bổ sung cả ở bản đã cài
        for (slot, bytes) in seeds {
            let p = dir.join(slot.file_name());
            if !p.is_file() {
                let _ = fs::write(p, bytes);
            }
        }
    }

    fn scan(&self, id: u32) -> ModelFiles {
        let dir = self.model_dir(id);
        let mut idle_count = 0usize;
        while dir.join(Slot::IdleGif(idle_count as u32 + 1).file_name()).is_file() {
            idle_count += 1;
        }
        ModelFiles {
            has_png: dir.join(Slot::IdlePng.file_name()).is_file(),
            idle_count,
            has_walk: dir.join(Slot::Walk.file_name()).is_file(),
            has_roll: dir.join(Slot::Roll.file_name()).is_file(),
            has_puzzled: dir.join(Slot::Puzzled.file_name()).is_file(),
            has_angry: dir.join(Slot::Angry.file_name()).is_file(),
            has_scare: dir.join(Slot::Scare.file_name()).is_file(),
            has_drowsy: dir.join(Slot::Drowsy.file_name()).is_file(),
            has_sleep: dir.join(Slot::Sleep.file_name()).is_file(),
            extra: ExtraSlot::ALL.map(|e| dir.join(Slot::Extra(e).file_name()).is_file()),
        }
    }

    fn require(&self, id: u32) -> Result<(), String> {
        if self.models.iter().any(|m| m.id == id) {
            Ok(())
        } else {
            Err(format!("Không tìm thấy model_{id}."))
        }
    }

    fn is_valid(&self, id: u32) -> bool {
        self.model_dir(id).join(Slot::IdlePng.file_name()).is_file()
    }

    fn valid_ids(&self) -> Vec<u32> {
        self.models.iter().filter(|m| self.is_valid(m.id)).map(|m| m.id).collect()
    }

    fn current_model(&self) -> Option<&ModelConfig> {
        self.current.and_then(|id| self.models.iter().find(|m| m.id == id))
    }

    /// Kiểu sợi tơ của model đang dùng (mặc định nếu chưa có model nào).
    pub(crate) fn web_paint(&self) -> WebPaint {
        self.current_model().map(ModelConfig::web_paint).unwrap_or_default()
    }

    /// Điểm sợi tơ dính vào nhân vật của model đang dùng, đã đổi sang phần cạnh cửa sổ pet: nhân với cỡ ảnh đu dây
    /// đang hiện (cùng công thức `percentOf` ở frontend) nên bản xem trước trong Cài đặt khớp với ngoài màn hình.
    /// Có đọc thư mục model → chỉ gọi mỗi lần bắt đầu đu, không gọi mỗi khung hình.
    pub(crate) fn swing_anchor(&self) -> WebAnchor {
        let Some(c) = self.current_model() else { return WebAnchor::default() };
        let forward = c.walk_style == WalkStyle::Side; // góc nhìn dùng chung: mặt bên thì dời ngang theo hướng nhìn
        if c.swing_anchor_x == 0.0 && c.swing_anchor_y == 0.0 {
            return WebAnchor { x: 0.0, y: 0.0, forward };
        }
        let files = self.scan(c.id);
        let ratio = max_total_scale(c, &files).max(0.01);
        let anim_scale = if files.extra[ExtraSlot::SkillSwing.index()] {
            c.extra_scale(ExtraSlot::SkillSwing)
        } else {
            c.scale_idle // chưa có ảnh đu dây thì đang hiện PNG đứng yên (lật ngược)
        };
        let side = (c.scale * anim_scale / ratio).min(1.0);
        WebAnchor { x: c.swing_anchor_x / 100.0 * side, y: c.swing_anchor_y / 100.0 * side, forward }
    }

    // ----- chọn model hiện tại -----
    /// Model hiện tại bị xóa/mất PNG (hoặc chưa có) thì dùng model hợp lệ đầu tiên, ưu tiên model mặc định.
    pub(crate) fn ensure_current(&mut self) {
        let ok = self.current.is_some_and(|id| self.require(id).is_ok() && self.is_valid(id));
        if !ok {
            let ids = self.valid_ids();
            self.current = ids.iter().copied().find(|&id| id == DEFAULT_MODEL_ID).or_else(|| ids.first().copied());
        }
    }

    pub(crate) fn set_current(&mut self, id: u32) -> Result<(), String> {
        self.require(id)?;
        if !self.is_valid(id) {
            return Err(format!(
                "model_{id} chưa có ảnh PNG đứng yên nên không thể chọn."
            ));
        }
        self.current = Some(id);
        Ok(())
    }

    /// Khe trong suốt giữa mép cửa sổ và hình nhân vật (xem `Pad`): `.0` khi đang bị cầm (ảnh Sợ hãi, thiếu thì PNG đứng
    /// yên), `.1` khi bị quăng/rơi (ảnh Lăn, thiếu thì PNG đứng yên). `window_side` = cạnh cửa sổ pet hiện tại (px).
    pub(crate) fn sprite_pads(&self, window_side: f64) -> (Pad, Pad) {
        let Some(c) = self.current_model() else { return (Pad::default(), Pad::default()) };
        let files = self.scan(c.id);
        let ratio = max_total_scale(c, &files).max(0.01);
        let dir = self.model_dir(c.id);
        let pad_for = |present: bool, slot: Slot, scale: f64| -> Pad {
            let (slot, scale) = if present { (slot, scale) } else { (Slot::IdlePng, c.scale_idle) };
            let head = fs::read(dir.join(slot.file_name())).ok().map(|b| b.into_iter().take(24).collect::<Vec<u8>>());
            let dims = head.and_then(|h| image_dims(&h));
            sprite_pad((c.scale * scale / ratio).min(1.0), dims, window_side)
        };
        (pad_for(files.has_scare, Slot::Scare, c.scale_scare), pad_for(files.has_roll, Slot::Roll, c.scale_roll))
    }

    /// Cạnh cửa sổ pet (logical px): cỡ gốc × scale tổng lớn nhất của model hiện tại.
    pub(crate) fn window_side(&self, size: f64) -> f64 {
        let ratio = self
            .current_model()
            .map_or(1.0, |c| max_total_scale(c, &self.scan(c.id)));
        (size * ratio).round().clamp(SIZE_MIN, WINDOW_SIDE_MAX)
    }

    // ----- thêm / xóa model -----
    pub(crate) fn add_model(&mut self) -> Result<u32, String> {
        let id = self.models.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        let dir = self.model_dir(id);
        let _ = fs::remove_dir_all(&dir); // dọn thư mục mồ côi cùng tên (nếu có)
        fs::create_dir_all(&dir).map_err(|e| io_err("Không tạo được thư mục model", e))?;
        let mut config = ModelConfig::new(id, &format!("Model {id}"));
        config.sanitize(0);
        self.models.push(config);
        self.rev += 1;
        Ok(id)
    }

    pub(crate) fn delete_model(&mut self, id: u32) -> Result<(), String> {
        self.require(id)?;
        if id == DEFAULT_MODEL_ID {
            return Err("model_1 là model mặc định, không thể xóa.".into());
        }
        if self.models.len() <= 1 {
            return Err("Không thể xóa model cuối cùng.".into());
        }
        if self.is_valid(id) && self.valid_ids().len() <= 1 {
            return Err("Cần giữ lại ít nhất một model hợp lệ (có PNG đứng yên).".into());
        }
        let _ = fs::remove_dir_all(self.model_dir(id));
        self.models.retain(|m| m.id != id);
        self.rev += 1;
        self.ensure_current();
        Ok(())
    }

    // ----- file của model -----
    /// Ghi file người dùng thả vào ô `slot` (đã kiểm tra magic bytes + dung lượng).
    /// `idle_k.gif` với k = số hiện có + 1 là thêm động tác mới; nhỏ hơn là thay thế.
    pub(crate) fn import(&mut self, id: u32, slot: Slot, bytes: &[u8]) -> Result<(), String> {
        self.require(id)?;
        validate_upload(slot, bytes)?;
        if let Slot::IdleGif(k) = slot {
            let count = self.scan(id).idle_count;
            if k as usize > count + 1 {
                return Err(format!(
                    "Không thể tạo idle_{k}.gif: các động tác phải đánh số liên tục (kế tiếp là idle_{}.gif).",
                    count + 1
                ));
            }
        }
        let dir = self.model_dir(id);
        fs::create_dir_all(&dir).map_err(|e| io_err("Không tạo được thư mục model", e))?;
        write_file(&dir.join(slot.file_name()), bytes)?;
        if let Slot::IdleGif(k) = slot {
            if let Some(c) = self.models.iter_mut().find(|m| m.id == id) {
                if k as usize > c.idle_gif_scales.len() {
                    let scale = if id == DEFAULT_MODEL_ID {
                        DEFAULT_MODEL_IDLE_GIF_SCALES.get(k as usize - 1).copied().unwrap_or(1.0)
                    } else {
                        1.0
                    };
                    c.idle_gif_scales.push(scale);
                }
            }
        }
        self.rev += 1;
        self.ensure_current();
        Ok(())
    }

    /// Xóa file của một ô (về lại hình dự phòng). Xóa `idle_k.gif` thì đánh số lại liên tục.
    pub(crate) fn remove_file(&mut self, id: u32, slot: Slot) -> Result<(), String> {
        self.require(id)?;
        let dir = self.model_dir(id);
        match slot {
            Slot::IdleGif(k) => {
                let count = self.scan(id).idle_count;
                let k = k as usize;
                if k == 0 || k > count {
                    return Err(format!("Không có idle_{k}.gif để xóa."));
                }
                fs::remove_file(dir.join(slot.file_name()))
                    .map_err(|e| io_err("Không xóa được file", e))?;
                for j in (k + 1)..=count {
                    fs::rename(
                        dir.join(Slot::IdleGif(j as u32).file_name()),
                        dir.join(Slot::IdleGif(j as u32 - 1).file_name()),
                    )
                    .map_err(|e| io_err("Không đánh số lại được động tác", e))?;
                }
                if let Some(c) = self.models.iter_mut().find(|m| m.id == id) {
                    if k - 1 < c.idle_gif_scales.len() {
                        c.idle_gif_scales.remove(k - 1);
                    }
                    // đánh số lại xoay/lật của các động tác phía sau cùng với file
                    c.looks.remove(&format!("idle_{k}"));
                    for j in (k + 1)..=count {
                        if let Some(l) = c.looks.remove(&format!("idle_{j}")) {
                            c.looks.insert(format!("idle_{}", j - 1), l);
                        }
                    }
                }
            }
            _ => {
                if slot == Slot::IdlePng && self.is_valid(id) && self.valid_ids().len() <= 1 {
                    return Err(
                        "Đây là model hợp lệ duy nhất: cần giữ PNG đứng yên (hãy thay bằng ảnh khác thay vì xóa)."
                            .into(),
                    );
                }
                match fs::remove_file(dir.join(slot.file_name())) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(io_err("Không xóa được file", e)),
                }
            }
        }
        self.rev += 1;
        self.ensure_current();
        Ok(())
    }

    /// Cập nhật thông số (tên, scale, khoảng chờ, túi xáo...). Chưa ghi đĩa: gọi `save`.
    pub(crate) fn update(&mut self, mut incoming: ModelConfig) -> Result<(), String> {
        self.require(incoming.id)?;
        let count = self.scan(incoming.id).idle_count;
        incoming.sanitize(count);
        if let Some(slot) = self.models.iter_mut().find(|m| m.id == incoming.id) {
            *slot = incoming;
        }
        Ok(())
    }

    // ----- chọn động tác đứng yên -----
    /// Thời lượng một vòng GIF (ms) của file `path`, có giới hạn an toàn.
    fn gif_ms(path: &std::path::Path) -> u64 {
        fs::read(path)
            .ok()
            .and_then(|b| gif_duration_ms(&b))
            .unwrap_or(GIF_FALLBACK_MS)
            .clamp(GIF_MIN_MS, GIF_MAX_MS)
    }

    /// Hành động chạy ảnh bổ sung `slot` của model `id` (một vòng GIF).
    fn extra_action(&self, id: u32, slot: ExtraSlot) -> IdleAction {
        let path = self.model_dir(id).join(Slot::Extra(slot).file_name());
        IdleAction { number: 0, duration_ms: Self::gif_ms(&path), extra: Some(slot.key().to_string()) }
    }

    /// Chọn `idle_N.gif` kế tiếp cho model hiện tại (không lặp liền kề, túi xáo nếu bật)
    /// kèm thời lượng một vòng GIF. `None` nếu model chưa có động tác nào.
    pub(crate) fn next_idle(&mut self) -> Option<IdleAction> {
        let id = self.current?;
        let shuffle = self.models.iter().find(|m| m.id == id)?.shuffle;
        let count = self.scan(id).idle_count;
        if self.picker_model != id {
            self.picker = IdlePicker::default();
            self.picker_model = id;
        }
        let r = self.rnd();
        let index = self.picker.pick(count, shuffle, r)?;
        let number = index as u32 + 1;
        let path = self.model_dir(id).join(Slot::IdleGif(number).file_name());
        Some(IdleAction { number, duration_ms: Self::gif_ms(&path), extra: None })
    }

    /// Thời lượng MỘT vòng GIF phản ứng (ngạc nhiên / tức giận) của model hiện tại, để frontend phát đúng
    /// một vòng rồi dừng (không lặp thêm đoạn lẻ). `None` nếu model không có GIF đó.
    pub(crate) fn reaction_ms(&self, angry: bool) -> Option<u64> {
        let id = self.current?;
        let files = self.scan(id);
        let (has, slot) = if angry { (files.has_angry, Slot::Angry) } else { (files.has_puzzled, Slot::Puzzled) };
        has.then(|| Self::gif_ms(&self.model_dir(id).join(slot.file_name())))
    }

    /// Chọn ngẫu nhiên một ảnh chào (`wave`/`jump`) trong số những ảnh model hiện tại đang có.
    /// `None` nếu model không có ảnh nào → bỏ qua lời chào.
    pub(crate) fn greet_pick(&mut self) -> Option<IdleAction> {
        let id = self.current?;
        let files = self.scan(id);
        let avail: Vec<ExtraSlot> =
            ExtraSlot::GREET.into_iter().filter(|s| files.extra[s.index()]).collect();
        let r = self.rnd();
        let slot = *avail.get(pick_one(avail.len(), r)?)?;
        Some(self.extra_action(id, slot))
    }

    /// Ảnh Thức dậy của model hiện tại kèm thời lượng một vòng; `None` nếu model không có (bỏ qua bước thức dậy).
    pub(crate) fn wake_pick(&self) -> Option<IdleAction> {
        let id = self.current?;
        let files = self.scan(id);
        files.extra[ExtraSlot::Wake.index()].then(|| self.extra_action(id, ExtraSlot::Wake))
    }

    /// Ảnh Nhảy cẫng của model hiện tại kèm thời lượng một vòng (dùng làm động tác "bấm" nút thu nhỏ);
    /// `None` nếu model không có.
    pub(crate) fn jump_pick(&self) -> Option<IdleAction> {
        let id = self.current?;
        let files = self.scan(id);
        files.extra[ExtraSlot::Jump.index()].then(|| self.extra_action(id, ExtraSlot::Jump))
    }

    /// Thời lượng MỘT vòng `dizzy.gif` của model hiện tại; `None` nếu model không có ảnh chóng mặt.
    pub(crate) fn dizzy_ms(&self) -> Option<u64> {
        let id = self.current?;
        let files = self.scan(id);
        files.extra[ExtraSlot::Dizzy.index()]
            .then(|| Self::gif_ms(&self.model_dir(id).join(Slot::Extra(ExtraSlot::Dizzy).file_name())))
    }

    /// Thời lượng MỘT vòng `sk_teleport.gif` của model hiện tại; `None` nếu model không có ảnh Dịch chuyển.
    pub(crate) fn teleport_ms(&self) -> Option<u64> {
        let id = self.current?;
        let files = self.scan(id);
        files.extra[ExtraSlot::SkillTeleport.index()]
            .then(|| Self::gif_ms(&self.model_dir(id).join(Slot::Extra(ExtraSlot::SkillTeleport).file_name())))
    }

    /// Thời lượng MỘT vòng `drowsy.gif` của model hiện tại; `None` nếu model không có ảnh buồn ngủ.
    pub(crate) fn drowsy_ms(&self) -> Option<u64> {
        let id = self.current?;
        let files = self.scan(id);
        files.has_drowsy.then(|| Self::gif_ms(&self.model_dir(id).join(Slot::Drowsy.file_name())))
    }

    // ----- gửi sang frontend -----
    /// `size` = giá trị slider "Kích thước pet" (để tính tỉ lệ cạnh cửa sổ / cỡ gốc).
    pub(crate) fn view(&self, size: f64) -> ModelsView {
        ModelsView {
            models: self.models.iter().map(|c| self.model_view(c, size)).collect(),
            current: self.current,
            max_file_mb: MAX_FILE_BYTES / 1_048_576,
        }
    }

    fn model_view(&self, c: &ModelConfig, size: f64) -> ModelView {
        let files = self.scan(c.id);
        let dir = self.model_dir(c.id);
        let path = |slot: Slot| dir.join(slot.file_name()).to_string_lossy().into_owned();
        let side = (size * max_total_scale(c, &files)).round().clamp(SIZE_MIN, WINDOW_SIDE_MAX);
        ModelView {
            config: c.clone(),
            valid: files.has_png,
            deletable: c.id != DEFAULT_MODEL_ID && self.models.len() > 1,
            is_current: self.current == Some(c.id),
            window_ratio: side / size.max(1.0),
            rev: self.rev,
            idle_png: files.has_png.then(|| path(Slot::IdlePng)),
            idle_gifs: (1..=files.idle_count as u32).map(|k| path(Slot::IdleGif(k))).collect(),
            walk: files.has_walk.then(|| path(Slot::Walk)),
            roll: files.has_roll.then(|| path(Slot::Roll)),
            puzzled: files.has_puzzled.then(|| path(Slot::Puzzled)),
            angry: files.has_angry.then(|| path(Slot::Angry)),
            scare: files.has_scare.then(|| path(Slot::Scare)),
            drowsy: files.has_drowsy.then(|| path(Slot::Drowsy)),
            sleep: files.has_sleep.then(|| path(Slot::Sleep)),
            extra: ExtraSlot::ALL
                .into_iter()
                .filter(|e| files.extra[e.index()])
                .map(|e| (e.key().to_string(), path(Slot::Extra(e))))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests;