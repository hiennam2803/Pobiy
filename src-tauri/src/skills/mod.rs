//! Các kỹ năng di chuyển của pet. Mỗi kỹ năng nằm trong một file (hoặc thư mục) riêng:
//!
//! - `walk`      đi bộ dọc sàn–tường–trần
//! - `swing`     đu tơ: `wall` (đu giữa hai tường, co dây lên trần), `ceiling` (thả dây từ trần),
//!               `overlay` / `native_overlay` (vẽ sợi tơ)
//! - `planned`   dịch chuyển / bay (chưa làm)

use serde::{Deserialize, Serialize};

/// Kỹ năng đặc biệt đang dùng. Đi bộ luôn bật nên không nằm ở đây; người dùng chỉ chọn MỘT
/// trong các kỹ năng này (hoặc `None` nếu nhân vật chỉ đi bộ, ví dụ con bò).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SpecialSkill {
    None,
    Teleport,
    Fly,
    /// Kỹ năng mặc định. Đứng cuối + `serde(other)`: giá trị lạ trong `settings.json` (ví dụ `"jump"` của bản cũ,
    /// kỹ năng Nhảy đã bị gỡ) được đọc thành Đu tơ thay vì làm hỏng cả file cài đặt.
    #[default]
    #[serde(other)]
    Swing,
}

pub(crate) mod planned;
pub(crate) mod swing;
pub(crate) mod walk;

#[cfg(test)]
mod tests {
    use super::SpecialSkill;

    #[test]
    fn skill_defaults_to_swing_and_round_trips() {
        assert_eq!(SpecialSkill::default(), SpecialSkill::Swing);
        assert_eq!(serde_json::to_string(&SpecialSkill::Teleport).unwrap(), "\"teleport\"");
        assert_eq!(serde_json::from_str::<SpecialSkill>("\"none\"").unwrap(), SpecialSkill::None);
        // kỹ năng Nhảy đã gỡ: file cài đặt cũ còn "jump" vẫn đọc được, rơi về Đu tơ
        assert_eq!(serde_json::from_str::<SpecialSkill>("\"jump\"").unwrap(), SpecialSkill::Swing);
        assert_eq!(serde_json::to_string(&SpecialSkill::Swing).unwrap(), "\"swing\"");
    }
}