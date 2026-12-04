//! Mô hình nhân vật: dữ liệu `models.json`, thư mục `models/model_N/`, kiểm tra và ghi file.
//!
//! Mỗi model gồm (CHỈ PNG và GIF):
//! `idle.png` (bắt buộc), `idle_1.gif`, `idle_2.gif`... (động tác đứng yên, đánh số liên tục),
//! `walk.gif`, `roll.gif`, `puzzled.gif`, `angry.gif`, `scare.gif`, `drowsy.gif`, `sleep.gif`.
//! Module này không đụng tới cửa sổ; chỉ `init` dùng `AppHandle` để tìm thư mục cấu hình.

use crate::config::SIZE_MIN;
use crate::model_select::{pick_weighted, IdlePicker};
use crate::skills::swing::style::{
    fix_opacity, fix_thickness, normalize_hex, WebPaint, WebShape, COLOR_DEFAULT, OPACITY_DEFAULT,
    THICKNESS_DEFAULT,
};
use serde::{Deserialize, Serialize};
use std::{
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
pub(crate) const WEIGHT_MAX: u32 = 10_000;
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
/// Thời lượng dự phòng khi không đọc được GIF (ms) và giới hạn an toàn.
const GIF_FALLBACK_MS: u64 = 2_000;
const GIF_MIN_MS: u64 = 100;
const GIF_MAX_MS: u64 = 600_000;

// Dữ liệu mặc định của model_1 (đóng gói sẵn trong file chạy, chép ra đĩa lần đầu).
const SEED_IDLE_PNG: &[u8] = include_bytes!("../../public/idle.png");
const SEED_IDLE_GIF: &[u8] = include_bytes!("../../public/idle.gif");
const SEED_WALK: &[u8] = include_bytes!("../../public/walk.gif");
const SEED_ROLL: &[u8] = include_bytes!("../../public/roll.gif");
const SEED_PUZZLED: &[u8] = include_bytes!("../../public/puzzled.gif");
const SEED_ANGRY: &[u8] = include_bytes!("../../public/angry.gif");
#[cfg(has_scare_seed)]
const SEED_SCARE: &[u8] = include_bytes!("../../public/scare.gif");

// ---------------- Loại file & ô ảnh ----------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileKind {
    Png,
    Gif,
}

impl FileKind {
    fn name(self) -> &'static str {
        match self {
            FileKind::Png => "PNG",
            FileKind::Gif => "GIF",
        }
    }
}

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Nhận diện loại file bằng magic bytes (không tin phần mở rộng).
pub(crate) fn detect_kind(bytes: &[u8]) -> Option<FileKind> {
    if bytes.starts_with(&PNG_MAGIC) {
        Some(FileKind::Png)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(FileKind::Gif)
    } else {
        None
    }
}

/// Một ô ảnh của model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slot {
    IdlePng,
    /// `idle_k.gif`, k tính từ 1.
    IdleGif(u32),
    Walk,
    Roll,
    Puzzled,
    Angry,
    /// Sợ hãi: chạy khi người dùng nhấc/cầm pet lên.
    Scare,
    /// Buồn ngủ: lâu không ai chạm vào pet.
    Drowsy,
    /// Ngủ: ban đêm.
    Sleep,
}

impl Slot {
    /// `name` = idle_png | idle_gif | walk | roll | puzzled | angry | scare | drowsy | sleep; `index` chỉ cần cho idle_gif.
    pub(crate) fn parse(name: &str, index: Option<u32>) -> Result<Slot, String> {
        match name {
            "idle_png" => Ok(Slot::IdlePng),
            "idle_gif" => match index {
                Some(k) if k >= 1 => Ok(Slot::IdleGif(k)),
                _ => Err("Thiếu số thứ tự động tác (idle_N.gif).".into()),
            },
            "walk" => Ok(Slot::Walk),
            "roll" => Ok(Slot::Roll),
            "puzzled" => Ok(Slot::Puzzled),
            "angry" => Ok(Slot::Angry),
            "scare" => Ok(Slot::Scare),
            "drowsy" => Ok(Slot::Drowsy),
            "sleep" => Ok(Slot::Sleep),
            other => Err(format!("Ô ảnh không tồn tại: {other}")),
        }
    }

    pub(crate) fn file_name(self) -> String {
        match self {
            Slot::IdlePng => "idle.png".into(),
            Slot::IdleGif(k) => format!("idle_{k}.gif"),
            Slot::Walk => "walk.gif".into(),
            Slot::Roll => "roll.gif".into(),
            Slot::Puzzled => "puzzled.gif".into(),
            Slot::Angry => "angry.gif".into(),
            Slot::Scare => "scare.gif".into(),
            Slot::Drowsy => "drowsy.gif".into(),
            Slot::Sleep => "sleep.gif".into(),
        }
    }

    fn kind(self) -> FileKind {
        match self {
            Slot::IdlePng => FileKind::Png,
            _ => FileKind::Gif,
        }
    }

    fn label(self) -> String {
        match self {
            Slot::IdlePng => "Đứng yên (PNG)".into(),
            Slot::IdleGif(k) => format!("Động tác đứng yên idle_{k}.gif"),
            Slot::Walk => "Đi".into(),
            Slot::Roll => "Lăn".into(),
            Slot::Puzzled => "Ngạc nhiên".into(),
            Slot::Angry => "Tức giận".into(),
            Slot::Scare => "Sợ hãi".into(),
            Slot::Drowsy => "Buồn ngủ".into(),
            Slot::Sleep => "Ngủ".into(),
        }
    }
}

/// Kiểm tra file người dùng thả vào: dung lượng + magic bytes khớp với ô.
pub(crate) fn validate_upload(slot: Slot, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("File rỗng.".into());
    }
    if bytes.len() > MAX_FILE_BYTES {
        return Err(format!(
            "File quá lớn ({:.1} MB), tối đa {} MB.",
            bytes.len() as f64 / 1_048_576.0,
            MAX_FILE_BYTES / 1_048_576
        ));
    }
    match detect_kind(bytes) {
        None => Err(format!(
            "Ô «{}» chỉ nhận file {}, nhưng file này không phải PNG hay GIF hợp lệ.",
            slot.label(),
            slot.kind().name()
        )),
        Some(kind) if kind != slot.kind() => Err(format!(
            "Ô «{}» chỉ nhận file {}, nhưng bạn đã chọn file {}.",
            slot.label(),
            slot.kind().name(),
            kind.name()
        )),
        Some(_) => Ok(()),
    }
}

// ---------------- Thời lượng GIF ----------------
fn skip_sub_blocks(b: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        let len = *b.get(pos)? as usize;
        pos += 1;
        if len == 0 {
            return Some(pos);
        }
        pos += len;
        if pos > b.len() {
            return None;
        }
    }
}

/// Tổng thời lượng một vòng GIF (ms), cộng delay của từng frame như trình duyệt:
/// delay ≤ 1/100 s được coi là 10/100 s. `None` nếu không đọc được frame nào.
pub(crate) fn gif_duration_ms(b: &[u8]) -> Option<u64> {
    if b.len() < 13 || !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return None;
    }
    let flags = b[10];
    let mut pos = 13;
    if flags & 0x80 != 0 {
        pos += 3 * (1usize << ((flags & 0x07) + 1));
    }
    let mut pending_cs: Option<u64> = None;
    let mut total_cs: u64 = 0;
    let mut frames = 0u32;
    while pos < b.len() {
        match b[pos] {
            0x3B => break,
            0x21 => {
                let label = *b.get(pos + 1)?;
                pos += 2;
                if label == 0xF9 && *b.get(pos)? == 4 {
                    let lo = *b.get(pos + 2)?;
                    let hi = *b.get(pos + 3)?;
                    pending_cs = Some(u64::from(u16::from_le_bytes([lo, hi])));
                }
                pos = skip_sub_blocks(b, pos)?;
            }
            0x2C => {
                let packed = *b.get(pos + 9)?;
                pos += 10;
                if packed & 0x80 != 0 {
                    pos += 3 * (1usize << ((packed & 0x07) + 1));
                }
                pos += 1; // LZW minimum code size
                pos = skip_sub_blocks(b, pos)?;
                let delay = pending_cs.take().unwrap_or(0);
                total_cs += if delay <= 1 { 10 } else { delay };
                frames += 1;
            }
            _ => return None,
        }
    }
    if frames == 0 {
        None
    } else {
        Some(total_cs * 10)
    }
}

// ---------------- Cấu hình model (models.json) ----------------
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelConfig {
    pub(crate) id: u32,
    pub(crate) name: String,
    /// Trọng số xuất hiện (tỉ lệ % = trọng số / tổng của các model hợp lệ).
    pub(crate) weight: u32,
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
}

impl Default for ModelConfig {
    fn default() -> Self {
        ModelConfig {
            id: 0,
            name: String::new(),
            weight: 1,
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
        self.weight = self.weight.min(WEIGHT_MAX);
        self.scale = fix_scale(self.scale);
        self.scale_idle = fix_scale(self.scale_idle);
        self.scale_walk = fix_scale(self.scale_walk);
        self.scale_roll = fix_scale(self.scale_roll);
        self.scale_puzzled = fix_scale(self.scale_puzzled);
        self.scale_angry = fix_scale(self.scale_angry);
        self.scale_scare = fix_scale(self.scale_scare);
        self.scale_drowsy = fix_scale(self.scale_drowsy);
        self.scale_sleep = fix_scale(self.scale_sleep);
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
}

/// Scale tổng lớn nhất trong các hình model thật sự dùng (PNG luôn tính vì là hình dự phòng).
fn max_total_scale(c: &ModelConfig, f: &ModelFiles) -> f64 {
    let mut m = c.scale_idle;
    if f.has_walk {
        m = m.max(c.scale_walk);
    }
    if f.has_roll {
        m = m.max(c.scale_roll);
    }
    if f.has_puzzled {
        m = m.max(c.scale_puzzled);
    }
    if f.has_angry {
        m = m.max(c.scale_angry);
    }
    if f.has_scare {
        m = m.max(c.scale_scare);
    }
    if f.has_drowsy {
        m = m.max(c.scale_drowsy);
    }
    if f.has_sleep {
        m = m.max(c.scale_sleep);
    }
    for s in c.idle_gif_scales.iter().take(f.idle_count) {
        m = m.max(*s);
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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsView {
    pub(crate) models: Vec<ModelView>,
    pub(crate) current: Option<u32>,
    pub(crate) max_file_mb: usize,
}

/// Động tác đứng yên được chọn: số thứ tự (1-based) và thời lượng một vòng GIF.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleAction {
    pub(crate) number: u32,
    pub(crate) duration_ms: u64,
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
        for m in file.models {
            if m.id != 0 && !store.models.iter().any(|x| x.id == m.id) {
                store.models.push(m);
            }
        }
        if !store.models.iter().any(|m| m.id == DEFAULT_MODEL_ID) {
            store.models.insert(0, ModelConfig::new(DEFAULT_MODEL_ID, "POBIY"));
            store.seed_default_files();
        }
        #[cfg(has_scare_seed)]
        store.seed_scare_once();
        for i in 0..store.models.len() {
            let count = store.scan(store.models[i].id).idle_count;
            store.models[i].sanitize(count);
        }
        store.save();
        store.choose_current();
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
        let file = ModelsFile { models: self.models.clone() };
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
        #[allow(unused_mut)]
        let mut seeds: Vec<(Slot, &[u8])> = vec![
            (Slot::IdlePng, SEED_IDLE_PNG),
            (Slot::IdleGif(1), SEED_IDLE_GIF),
            (Slot::Walk, SEED_WALK),
            (Slot::Roll, SEED_ROLL),
            (Slot::Puzzled, SEED_PUZZLED),
            (Slot::Angry, SEED_ANGRY),
        ];
        #[cfg(has_scare_seed)]
        seeds.push((Slot::Scare, SEED_SCARE)); // file thiếu thì được chép bổ sung cả ở bản đã cài
        for (slot, bytes) in seeds {
            let p = dir.join(slot.file_name());
            if !p.is_file() {
                let _ = fs::write(p, bytes);
            }
        }
    }

    /// Bản đã cài từ trước đã có model_1 nên `seed_default_files` không chạy lại → chưa có
    /// `scare.gif`. Chép bổ sung ĐÚNG MỘT LẦN (đánh dấu bằng file `.scare_seeded`) để nếu người dùng
    /// xóa scare.gif trong Cài đặt thì lần mở sau không bị chép lại.
    #[cfg(has_scare_seed)]
    fn seed_scare_once(&self) {
        let marker = self.root.join(".scare_seeded");
        if marker.is_file() {
            return;
        }
        let dir = self.model_dir(DEFAULT_MODEL_ID);
        let target = dir.join(Slot::Scare.file_name());
        if dir.is_dir() && !target.is_file() {
            let _ = fs::write(&target, SEED_SCARE);
        }
        let _ = fs::write(marker, b"1");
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

    fn valid_pairs(&self) -> Vec<(u32, u32)> {
        self.models
            .iter()
            .filter(|m| self.is_valid(m.id))
            .map(|m| (m.id, m.weight))
            .collect()
    }

    fn current_model(&self) -> Option<&ModelConfig> {
        self.current.and_then(|id| self.models.iter().find(|m| m.id == id))
    }

    /// Kiểu sợi tơ của model đang dùng (mặc định nếu chưa có model nào).
    pub(crate) fn web_paint(&self) -> WebPaint {
        self.current_model().map(ModelConfig::web_paint).unwrap_or_default()
    }

    // ----- chọn model hiện tại -----
    /// Random có trọng số trong các model hợp lệ (mở app, "Hiện POBIY" từ tray).
    pub(crate) fn choose_current(&mut self) {
        let pairs = self.valid_pairs();
        let r = self.rnd();
        self.current = pick_weighted(&pairs, r);
    }

    /// Model hiện tại bị xóa/mất PNG thì chọn lại.
    pub(crate) fn ensure_current(&mut self) {
        let ok = self.current.is_some_and(|id| self.require(id).is_ok() && self.is_valid(id));
        if !ok {
            self.choose_current();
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
        if self.is_valid(id) && self.valid_pairs().len() <= 1 {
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
                    c.idle_gif_scales.push(1.0);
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
                }
            }
            _ => {
                if slot == Slot::IdlePng && self.is_valid(id) && self.valid_pairs().len() <= 1 {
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

    /// Cập nhật thông số (tên, trọng số, scale, khoảng chờ, túi xáo...). Chưa ghi đĩa: gọi `save`.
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
        let duration_ms = fs::read(path)
            .ok()
            .and_then(|b| gif_duration_ms(&b))
            .unwrap_or(GIF_FALLBACK_MS)
            .clamp(GIF_MIN_MS, GIF_MAX_MS);
        Some(IdleAction { number, duration_ms })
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
        }
    }
}

#[cfg(test)]
mod tests {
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
}
