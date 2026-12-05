//! Loại file (PNG/GIF), ô ảnh của model, kiểm tra file người dùng thả vào và đọc thời lượng GIF.
//! Thuần xử lý byte, không đụng tới đĩa hay cửa sổ.

use super::MAX_FILE_BYTES;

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
