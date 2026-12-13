//! Các kỹ năng di chuyển của pet. Mỗi kỹ năng nằm trong một file (hoặc thư mục) riêng:
//!
//! - `walk`      đi bộ dọc sàn–tường–trần
//! - `swing`     đu tơ: `wall` (đu giữa hai tường, co dây lên trần), `ceiling` (thả dây từ trần),
//!               `overlay` / `native_overlay` (vẽ sợi tơ)
//! - `fly`       bay: từ cạnh màn hình này sang cạnh khác theo vòng cung nhẹ (phần thuần; phần nối vào `Sim` ở `sim/flight.rs`)
//! - `teleport`  dịch chuyển: biến mất ở A, hiện ra ở B (phần thuần; phần nối vào `Sim` ở `sim/motion/teleport.rs`)

use serde::{Deserialize, Serialize};

/// Kỹ năng đặc biệt đang dùng. Đi bộ luôn bật nên không nằm ở đây; người dùng chỉ chọn MỘT
/// trong các kỹ năng này (hoặc `None` nếu nhân vật chỉ đi bộ, ví dụ con bò).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SpecialSkill {
    None,
    /// Kỹ năng mặc định.
    #[default]
    Swing,
    Teleport,
    Fly,
}

pub(crate) mod fly;
pub(crate) mod teleport;
pub(crate) mod trail;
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
        assert_eq!(serde_json::to_string(&SpecialSkill::Swing).unwrap(), "\"swing\"");
    }
}