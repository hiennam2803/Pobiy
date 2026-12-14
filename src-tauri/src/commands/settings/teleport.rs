use super::*;
use crate::common::config::{TELE_COMBO_HOPS_MAX, TELE_COMBO_HOPS_MIN, TELE_HOVER_S_MAX, TELE_POLL_S_MAX};

/// Cài đặt kỹ năng Dịch chuyển (xác suất từng kiểu, số lần combo, thời gian lơ lửng, mang con trỏ đi, hiệu ứng chớp sáng).
/// `commit = false` khi đang kéo thanh trượt (chỉ đổi trong bộ nhớ), `true` khi thả mới lưu.
#[tauri::command]
pub fn set_teleport_settings(
    app: AppHandle,
    state: State<PetState>,
    normal_chance: u8,
    combo_chance: u8,
    combo_hops: u8,
    cursor_chance: u8,
    hover_s: u8,
    poll_s: u8,
    carry_enabled: bool,
    carry_chance: u8,
    flash_style: u8,
    flash_color: u32,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.tele_normal_chance = normal_chance.min(100);
    s.tele_combo_chance = combo_chance.min(100);
    s.tele_combo_hops = combo_hops.clamp(TELE_COMBO_HOPS_MIN, TELE_COMBO_HOPS_MAX);
    s.tele_cursor_chance = cursor_chance.min(100);
    s.tele_hover_s = hover_s.clamp(1, TELE_HOVER_S_MAX);
    s.tele_poll_s = poll_s.clamp(1, TELE_POLL_S_MAX);
    s.tele_carry_enabled = carry_enabled;
    s.tele_carry_chance = carry_chance.min(100);
    s.tele_flash_style = flash_style.min(3);
    s.tele_flash_color = flash_color & 0xFF_FFFF;
    if commit {
        save(&app, &s);
    }
}