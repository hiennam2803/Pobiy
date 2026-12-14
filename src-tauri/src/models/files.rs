//! Loại file (PNG/GIF), ô ảnh của model, kiểm tra file người dùng thả vào và đọc thời lượng GIF.
//! Thuần xử lý byte, không đụng tới đĩa hay cửa sổ.

use super::MAX_FILE_BYTES;

/// Rộng × cao của PNG/GIF, đọc từ phần đầu file (24 byte). `None` nếu không nhận ra.
pub(crate) fn image_dims(head: &[u8]) -> Option<(u32, u32)> {
    if head.len() >= 24 && head.starts_with(&PNG_MAGIC) {
        let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
        let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }
    if head.len() >= 10 && (head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a")) {
        let w = u32::from(u16::from_le_bytes([head[6], head[7]]));
        let h = u32::from(u16::from_le_bytes([head[8], head[9]]));
        return (w > 0 && h > 0).then_some((w, h));
    }
    None
}

/// Thời lượng dự phòng khi không đọc được GIF (ms) và giới hạn an toàn.
pub(super) const GIF_FALLBACK_MS: u64 = 2_000;
pub(super) const GIF_MIN_MS: u64 = 100;
pub(super) const GIF_MAX_MS: u64 = 600_000;

// ---------------- Loại file & ô ảnh ----------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileKind {
    Png,
    Gif,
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

/// 7 ô ảnh bổ sung (không đụng tới các ô cũ). Ảnh nào thiếu thì hành động tương ứng bị bỏ qua.
/// Trong `models.json` và trên frontend chúng nằm chung trong map `extra` (khóa = `key()`).
/// (Nhóm ăn / uống / gãi / vươn vai đã bỏ: động tác khi đứng yên giờ chỉ còn `idle_N.gif`.)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ExtraSlot {
    /// Chào / vẫy tay (khi mở app, khi quay lại).
    Wave,
    /// Nhảy cẫng (cũng là một kiểu chào; sau này dùng cho nhắc việc).
    Jump,
    /// Chóng mặt: người dùng cầm pet rồi quay vòng tròn (hoặc gần tròn). Thiếu thì dùng ảnh sợ hãi.
    Dizzy,
    /// Khả năng đặc biệt, mỗi kỹ năng một ảnh riêng và luôn có sẵn: người dùng chọn kỹ năng nào thì nhân vật
    /// tự dùng ảnh của kỹ năng đó, không phải thêm lại. (Khoá có tiền tố `sk_` để không trùng ảnh Nhảy cẫng.)
    SkillSwing,
    SkillTeleport,
    SkillFly,
    /// Thức dậy: phát một vòng khi nhân vật tỉnh dậy sau khi ngủ (bị chạm hoặc hết đêm), rồi mới chào.
    /// Không nằm trong `GREET` nên không bao giờ bị chọn ngẫu nhiên như một lời chào.
    Wake,
}

impl ExtraSlot {
    pub(crate) const COUNT: usize = 7;
    pub(crate) const ALL: [ExtraSlot; Self::COUNT] = [
        ExtraSlot::Wave,
        ExtraSlot::Jump,
        ExtraSlot::Dizzy,
        ExtraSlot::SkillSwing,
        ExtraSlot::SkillTeleport,
        ExtraSlot::SkillFly,
        ExtraSlot::Wake,
    ];
    /// Các ô được chọn ngẫu nhiên khi chào.
    pub(crate) const GREET: [ExtraSlot; 2] = [ExtraSlot::Wave, ExtraSlot::Jump];

    /// Khóa dùng trong JSON, header `x-slot` và tên file (`{key}.gif`).
    pub(crate) fn key(self) -> &'static str {
        match self {
            ExtraSlot::Wave => "wave",
            ExtraSlot::Jump => "jump",
            ExtraSlot::Dizzy => "dizzy",
            ExtraSlot::SkillSwing => "sk_swing",
            ExtraSlot::SkillTeleport => "sk_teleport",
            ExtraSlot::SkillFly => "sk_fly",
            ExtraSlot::Wake => "wake",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<ExtraSlot> {
        ExtraSlot::ALL.into_iter().find(|s| s.key() == key)
    }

    /// Vị trí trong `ExtraSlot::ALL` (dùng làm chỉ số cho `ModelFiles::extra`).
    pub(crate) fn index(self) -> usize {
        ExtraSlot::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn label(self) -> &'static str {
        match self {
            ExtraSlot::Wave => "Chào / vẫy tay",
            ExtraSlot::Jump => "Nhảy cẫng",
            ExtraSlot::Dizzy => "Chóng mặt",
            ExtraSlot::SkillSwing => "Đu dây",
            ExtraSlot::SkillTeleport => "Dịch chuyển",
            ExtraSlot::SkillFly => "Bay",
            ExtraSlot::Wake => "Thức dậy",
        }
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
    /// Sợ hãi: chạy khi người dùng nhấc/cầm pet lên bình thường.
    Scare,
    /// Buồn ngủ: lâu không ai chạm vào pet.
    Drowsy,
    /// Ngủ: ban đêm.
    Sleep,
    /// Ô bổ sung (chào, nhảy, chóng mặt, 4 ảnh khả năng đặc biệt).
    Extra(ExtraSlot),
}

impl Slot {
    /// `name` = idle_png | idle_gif | walk | roll | puzzled | angry | scare | drowsy | sleep
    /// | wave | jump | dizzy | sk_swing | sk_teleport | sk_fly | wake; `index` chỉ cần cho idle_gif.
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
            other => ExtraSlot::from_key(other)
                .map(Slot::Extra)
                .ok_or_else(|| format!("Ô ảnh không tồn tại: {other}")),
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
            Slot::Extra(e) => format!("{}.gif", e.key()),
        }
    }

    pub(super) fn kind(self) -> FileKind {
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
            Slot::Extra(e) => e.label().into(),
        }
    }
}

/// Kiểm tra file người dùng thả vào: dung lượng + magic bytes khớp với ô.
/// Ô `idle.png` chỉ nhận PNG; mọi ô ảnh động (tên `.gif`) nhận cả GIF lẫn PNG (PNG = ảnh tĩnh, vẫn lưu dưới
/// tên `.gif`; trình duyệt nhận đúng định dạng theo nội dung, thời lượng PNG dùng `GIF_FALLBACK_MS`).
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
    match (detect_kind(bytes), slot.kind()) {
        (None, FileKind::Png) => Err(format!("Ô «{}» chỉ nhận file PNG, nhưng file này không phải PNG hợp lệ.", slot.label())),
        (None, FileKind::Gif) => Err(format!(
            "Ô «{}» chỉ nhận file GIF hoặc PNG, nhưng file này không phải GIF hay PNG hợp lệ.",
            slot.label()
        )),
        (Some(FileKind::Gif), FileKind::Png) => {
            Err(format!("Ô «{}» chỉ nhận file PNG, nhưng bạn đã chọn file GIF.", slot.label()))
        }
        (Some(_), _) => Ok(()),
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