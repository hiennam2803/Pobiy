//! Cài đặt lưu xuống đĩa (settings.json) và các kiểu dữ liệu liên quan.

use crate::common::config::*;
use crate::sim::Sim;
use crate::skills::SpecialSkill;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ActivityLevel {
    High,
    Normal,
    Lazy,
}

impl Default for ActivityLevel {
    fn default() -> Self {
        Self::High
    }
}

impl ActivityLevel {
    pub(crate) fn rest_multiplier(self) -> f64 {
        match self {
            Self::High => 1.0,
            Self::Normal => 2.0,
            Self::Lazy => 4.0,
        }
    }
}

/// Lề vùng hoạt động (logical px). Dương = thu hẹp vào trong, âm = nới ra ngoài màn hình.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Insets {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Saved {
    pub(crate) mode: String,
    pub(crate) insets: Insets,
    pub(crate) size: f64,
    pub(crate) wander: bool, // không còn dùng: đi bộ luôn bật (giữ lại để đọc file cũ)
    pub(crate) skill: SpecialSkill,
    pub(crate) activity_level: ActivityLevel,
    pub(crate) web_swing_enabled: bool,
    pub(crate) web_swing_chance: u8,
    pub(crate) ceiling_web_enabled: bool,
    pub(crate) ceiling_web_chance: u8,
    pub(crate) ceiling_web_break_chance: u8,
    pub(crate) ceiling_edge_swing_enabled: bool,
    pub(crate) ceiling_edge_swing_chance: u8,
    pub(crate) pet_fps: u16,
    pub(crate) web_fps: u16,
    pub(crate) auto_pause: bool,
    pub(crate) window_perch: bool,
    pub(crate) sleep_enabled: bool,
    pub(crate) sleep_idle_min: u16,
    pub(crate) night_sleep: bool,
    pub(crate) night_start: u8,
    pub(crate) night_end: u8,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            mode: "bounce".into(),
            insets: Insets::default(),
            size: SIZE_DEFAULT,
            wander: true,
            skill: SpecialSkill::default(),
            activity_level: ActivityLevel::High,
            web_swing_enabled: true,
            web_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_enabled: true,
            ceiling_web_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_break_chance: 10,
            ceiling_edge_swing_enabled: true,
            ceiling_edge_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            pet_fps: PET_FPS_DEFAULT,
            web_fps: WEB_FPS_DEFAULT,
            auto_pause: true,
            window_perch: true,
            sleep_enabled: true,
            sleep_idle_min: SLEEP_IDLE_MIN_DEFAULT,
            night_sleep: true,
            night_start: NIGHT_START_DEFAULT,
            night_end: NIGHT_END_DEFAULT,
        }
    }
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.json"))
}

pub(crate) fn load_saved(app: &AppHandle) -> Saved {
    settings_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn save(app: &AppHandle, s: &Sim) {
    let saved = Saved {
        mode: s.cfg.surface_mode.as_str().into(),
        insets: s.insets,
        size: s.size,
        wander: true,
        skill: s.skill,
        activity_level: s.activity_level,
        web_swing_enabled: s.web_swing_enabled,
        web_swing_chance: s.web_swing_chance,
        ceiling_web_enabled: s.ceiling_web_enabled,
        ceiling_web_chance: s.ceiling_web_chance,
        ceiling_web_break_chance: s.ceiling_web_break_chance,
        ceiling_edge_swing_enabled: s.ceiling_edge_swing_enabled,
        ceiling_edge_swing_chance: s.ceiling_edge_swing_chance,
        pet_fps: s.pet_fps,
        web_fps: s.web_fps,
        auto_pause: s.auto_pause,
        window_perch: s.window_perch,
        sleep_enabled: s.sleep_enabled,
        sleep_idle_min: s.sleep_idle_min,
        night_sleep: s.night_sleep,
        night_start: s.night_start,
        night_end: s.night_end,
    };
    if let (Some(p), Ok(t)) = (settings_path(app), serde_json::to_string_pretty(&saved)) {
        let _ = std::fs::write(p, t);
    }
}
