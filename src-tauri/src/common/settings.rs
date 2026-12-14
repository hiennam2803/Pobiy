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
        Self::Normal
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

/// Các thông số chỉnh được của tơ kéo con trỏ (hiện ở trang Kỹ năng → Đu tơ). Lưu trong settings.json
/// và gửi sang giao diện cùng một dạng (camelCase). Giá trị mặc định lấy từ `config.rs`.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PullTuning {
    /// Tốc độ kéo chuẩn (px/s).
    pub(crate) speed_px_s: f64,
    /// Thời gian kéo tối thiểu / tối đa (giây); quãng ngắn vẫn kéo đủ `min_s`.
    pub(crate) min_s: f64,
    pub(crate) max_s: f64,
    /// Thời gian bắn tơ lên dính con trỏ trước khi kéo (ms).
    pub(crate) shoot_ms: f64,
    /// Thời gian tăng tốc lúc đầu (giây) và quãng chậm dần khi gần tới (px).
    pub(crate) ramp_s: f64,
    pub(crate) slow_zone_px: f64,
    /// Giật chuột lệch ≥ `break_px` và nhanh ≥ `break_speed` (px/s) thì tơ đứt.
    pub(crate) break_px: f64,
    pub(crate) break_speed: f64,
    /// Vận tốc quăng pet = vận tốc tay giật × hệ số này (0 = đứt tơ nhưng pet không bị quăng).
    pub(crate) fling_scale: f64,
    /// Lúc đang bắn tơ (chưa dính): chuột né xa ≥ chừng này (px) thì tơ trượt.
    pub(crate) dodge_px: f64,
    /// Chỉ bắt đầu kéo khi chuột đang di chuyển chậm hơn mức này (px/s).
    pub(crate) start_max_speed: f64,
    /// Độ cứng của dây (0..1). Người dùng kéo chuột ra khỏi đường tơ thì dây giữ lại một phần tương ứng:
    /// 0 = chuột đi theo tay hoàn toàn, 1 = dây giữ chặt, chuột gần như không nhúc nhích cho tới khi tơ đứt.
    pub(crate) stiffness: f64,
}

impl Default for PullTuning {
    fn default() -> Self {
        PullTuning {
            speed_px_s: PULL_SPEED_PX_S,
            min_s: PULL_MIN_MS / 1000.0,
            max_s: PULL_MAX_MS / 1000.0,
            shoot_ms: PULL_SHOOT_MS as f64,
            ramp_s: PULL_RAMP_S,
            slow_zone_px: PULL_SLOW_ZONE_PX,
            break_px: PULL_BREAK_MIN_PX,
            break_speed: PULL_BREAK_SPEED,
            fling_scale: PULL_FLING_SCALE,
            dodge_px: PULL_DODGE_PX,
            start_max_speed: PULL_START_MAX_SPEED,
            stiffness: PULL_STIFFNESS_DEFAULT,
        }
    }
}

impl PullTuning {
    /// Kẹp mọi giá trị vào khoảng hợp lý (file sửa tay hoặc giao diện gửi bậy cũng không làm hỏng).
    pub(crate) fn sanitized(self) -> Self {
        let min_s = self.min_s.clamp(0.5, 30.0);
        PullTuning {
            speed_px_s: self.speed_px_s.clamp(10.0, 1000.0),
            min_s,
            max_s: self.max_s.clamp(min_s, 60.0),
            shoot_ms: self.shoot_ms.clamp(100.0, 3000.0),
            ramp_s: self.ramp_s.clamp(0.05, 5.0),
            slow_zone_px: self.slow_zone_px.clamp(1.0, 500.0),
            break_px: self.break_px.clamp(5.0, 500.0),
            break_speed: self.break_speed.clamp(100.0, 10_000.0),
            fling_scale: self.fling_scale.clamp(0.0, 3.0),
            dodge_px: self.dodge_px.clamp(10.0, 1000.0),
            start_max_speed: self.start_max_speed.clamp(0.0, 5000.0),
            stiffness: self.stiffness.clamp(0.0, 1.0),
        }
    }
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
    pub(crate) fly_chance: u8,
    pub(crate) fly_speed_pct: u16,
    pub(crate) fly_orbit_loops: u8,
    pub(crate) fly_trail_style: u8,
    pub(crate) fly_trail_color: u32,
    pub(crate) tele_normal_chance: u8,
    pub(crate) tele_combo_chance: u8,
    pub(crate) tele_combo_hops: u8,
    pub(crate) tele_cursor_chance: u8,
    pub(crate) tele_hover_s: u8,
    pub(crate) tele_poll_s: u8,
    pub(crate) tele_carry_enabled: bool,
    pub(crate) tele_carry_chance: u8,
    pub(crate) tele_flash_style: u8,
    pub(crate) tele_flash_color: u32,
    pub(crate) throw_wall_stop: bool,
    pub(crate) fly_arc_chance: u8,
    pub(crate) fly_sine_chance: u8,
    pub(crate) fly_circle_chance: u8,
    pub(crate) fly_cursor_orbit_chance: u8,
    pub(crate) fly_circle_radius_min_px: u16,
    pub(crate) fly_circle_radius_max_px: u16,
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
    // --- chào hỏi. `Saved` có #[serde(default)] ở cấp struct nên file cũ thiếu các trường này
    // sẽ lấy giá trị từ `Saved::default()` bên dưới; khóa thừa trong file cũ (ví dụ
    // `extra_idle_*` của nhóm ăn/uống/gãi/vươn vai đã bỏ) được serde bỏ qua ---
    pub(crate) greet_enabled: bool,
    pub(crate) greet_away_min: u16,
    // --- chạy tới nút thu nhỏ (–) của ứng dụng đang phóng to rồi bấm (mặc định tắt) ---
    pub(crate) minimize_enabled: bool,
    pub(crate) minimize_chance: u8,
    pub(crate) minimize_cd_s: u16,
    // --- con trỏ chuột ---
    pub(crate) chase_enabled: bool,
    pub(crate) chase_chance: u8,
    pub(crate) chase_min_s: u16,
    pub(crate) chase_max_s: u16,
    pub(crate) chase_still_s: u16,
    pub(crate) startle_enabled: bool,
    pub(crate) web_pull_enabled: bool,
    pub(crate) web_pull_chance: u8,
    pub(crate) cursor_zone_pct: u8,
    pub(crate) pull_tune: PullTuning,
    // --- nghỉ giữa các phản ứng (ngạc nhiên khi bấm, giật mình), giây ---
    pub(crate) reaction_cd_min_s: u16,
    pub(crate) reaction_cd_max_s: u16,
    // --- vị trí cuối cùng của nhân vật (logical px, góc trên-trái cửa sổ pet); None = chưa có ---
    pub(crate) last_x: Option<f64>,
    pub(crate) last_y: Option<f64>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            mode: "bounce".into(),
            insets: Insets::default(),
            size: SIZE_DEFAULT,
            wander: true,
            skill: SpecialSkill::default(),
            activity_level: ActivityLevel::Normal,
            web_swing_enabled: true,
            web_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            fly_chance: FLY_CHANCE_DEFAULT,
            fly_speed_pct: FLY_SPEED_PCT_DEFAULT,
            fly_orbit_loops: 1,
            fly_trail_style: 0,
            fly_trail_color: 0xFFD54A,
            tele_normal_chance: TELE_NORMAL_CHANCE_DEFAULT,
            tele_combo_chance: TELE_COMBO_CHANCE_DEFAULT,
            tele_combo_hops: TELE_COMBO_HOPS_DEFAULT,
            tele_cursor_chance: TELE_CURSOR_CHANCE_DEFAULT,
            tele_hover_s: TELE_HOVER_S_DEFAULT,
            tele_poll_s: TELE_POLL_S_DEFAULT,
            tele_carry_enabled: false,
            tele_carry_chance: TELE_CARRY_CHANCE_DEFAULT,
            tele_flash_style: TELE_FLASH_STYLE_DEFAULT,
            tele_flash_color: TELE_FLASH_COLOR_DEFAULT,
            throw_wall_stop: true,
            fly_arc_chance: FLY_ARC_CHANCE_DEFAULT,
            fly_sine_chance: FLY_SINE_CHANCE_DEFAULT,
            fly_circle_chance: FLY_CIRCLE_CHANCE_DEFAULT,
            fly_cursor_orbit_chance: FLY_CURSOR_ORBIT_CHANCE_DEFAULT,
            fly_circle_radius_min_px: FLY_CIRCLE_RADIUS_MIN_PX,
            fly_circle_radius_max_px: FLY_CIRCLE_RADIUS_MAX_PX,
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
            greet_enabled: true,
            greet_away_min: GREET_AWAY_MIN_DEFAULT,
            minimize_enabled: false,
            minimize_chance: MINIMIZE_CHANCE_DEFAULT,
            minimize_cd_s: MINIMIZE_CD_S_DEFAULT,
            chase_enabled: true,
            chase_chance: CHASE_CHANCE_DEFAULT,
            chase_min_s: CHASE_MIN_S_DEFAULT,
            chase_max_s: CHASE_MAX_S_DEFAULT,
            chase_still_s: CHASE_STILL_S_DEFAULT,
            startle_enabled: true,
            web_pull_enabled: false,
            web_pull_chance: WEB_PULL_CHANCE_DEFAULT,
            cursor_zone_pct: CURSOR_ZONE_PCT_DEFAULT,
            pull_tune: PullTuning::default(),
            reaction_cd_min_s: REACTION_CD_MIN_S_DEFAULT,
            reaction_cd_max_s: REACTION_CD_MAX_S_DEFAULT,
            last_x: None,
            last_y: None,
        }
    }
}

/// Đưa cài đặt đã lưu (hoặc mặc định) vào `Sim`. Dùng chung cho lúc khởi động và khi "Đặt lại tất cả".
pub(crate) fn apply_saved(s: &mut Sim, saved: &Saved) {
    s.cfg.surface_mode = crate::sim::physics::SurfaceMode::parse(&saved.mode);
    s.insets = saved.insets;
    s.size = saved.size.clamp(SIZE_MIN, SIZE_MAX);
    s.wander = true; // đi bộ luôn bật
    s.skill = saved.skill;
    s.activity_level = saved.activity_level;
    s.web_swing_enabled = saved.web_swing_enabled;
    s.web_swing_chance = saved.web_swing_chance.min(100);
    s.fly_chance = saved.fly_chance.min(100);
    s.fly_speed_pct = saved
        .fly_speed_pct
        .clamp(crate::common::config::FLY_SPEED_PCT_MIN, crate::common::config::FLY_SPEED_PCT_MAX);
    s.fly_orbit_loops = saved.fly_orbit_loops;
    s.fly_trail_style = saved.fly_trail_style;
    s.fly_trail_color = saved.fly_trail_color;
    {
        use crate::common::config::*;
        s.tele_normal_chance = saved.tele_normal_chance.min(100);
        s.tele_combo_chance = saved.tele_combo_chance.min(100);
        s.tele_combo_hops = saved.tele_combo_hops.clamp(TELE_COMBO_HOPS_MIN, TELE_COMBO_HOPS_MAX);
        s.tele_cursor_chance = saved.tele_cursor_chance.min(100);
        s.tele_hover_s = saved.tele_hover_s.clamp(1, TELE_HOVER_S_MAX);
        s.tele_poll_s = saved.tele_poll_s.clamp(1, TELE_POLL_S_MAX);
        s.tele_carry_enabled = saved.tele_carry_enabled;
        s.tele_carry_chance = saved.tele_carry_chance.min(100);
        s.tele_flash_style = saved.tele_flash_style.min(3);
        s.tele_flash_color = saved.tele_flash_color & 0xFF_FFFF;
    }
    s.throw_wall_stop = saved.throw_wall_stop;
    let (fly_arc_chance, fly_sine_chance, fly_circle_chance) = normalize_fly_chances(
        saved.fly_arc_chance.min(100),
        saved.fly_sine_chance.min(100),
        saved.fly_circle_chance.min(100),
    );
    s.fly_arc_chance = fly_arc_chance;
    s.fly_sine_chance = fly_sine_chance;
    s.fly_circle_chance = fly_circle_chance;
    s.fly_cursor_orbit_chance = saved.fly_cursor_orbit_chance.min(100);
    let (fly_circle_radius_min_px, fly_circle_radius_max_px) =
        normalize_fly_circle_radii(
            saved.fly_circle_radius_min_px,
            saved.fly_circle_radius_max_px,
        );
    s.fly_circle_radius_min_px = fly_circle_radius_min_px;
    s.fly_circle_radius_max_px = fly_circle_radius_max_px;
    s.ceiling_web_enabled = saved.ceiling_web_enabled;
    s.ceiling_web_chance = saved.ceiling_web_chance.min(100);
    s.ceiling_web_break_chance = saved.ceiling_web_break_chance.min(100);
    s.ceiling_edge_swing_enabled = saved.ceiling_edge_swing_enabled;
    s.ceiling_edge_swing_chance = saved.ceiling_edge_swing_chance.min(100);
    s.set_fps(saved.pet_fps, saved.web_fps);
    s.auto_pause = saved.auto_pause;
    s.window_perch = saved.window_perch;
    s.sleep_enabled = saved.sleep_enabled;
    s.sleep_idle_min = saved.sleep_idle_min.min(crate::common::config::SLEEP_IDLE_MIN_MAX);
    s.night_sleep = saved.night_sleep;
    s.night_start = saved.night_start.min(23);
    s.night_end = saved.night_end.min(23);
    s.greet_enabled = saved.greet_enabled;
    s.greet_away_min = saved.greet_away_min.min(crate::common::config::GREET_AWAY_MIN_MAX);
    s.minimize_enabled = saved.minimize_enabled;
    s.minimize_chance = saved.minimize_chance.min(100);
    s.minimize_cd_s = saved.minimize_cd_s.min(crate::common::config::MINIMIZE_CD_S_MAX);
    s.chase_enabled = saved.chase_enabled;
    s.chase_chance = saved.chase_chance.min(100);
    s.chase_max_s = saved.chase_max_s.clamp(crate::common::config::CHASE_MAX_S_MIN, crate::common::config::CHASE_MAX_S_MAX);
    s.chase_min_s = saved.chase_min_s.clamp(crate::common::config::CHASE_MAX_S_MIN, s.chase_max_s);
    s.chase_still_s = saved.chase_still_s.clamp(crate::common::config::CHASE_STILL_S_MIN, crate::common::config::CHASE_STILL_S_MAX);
    s.startle_enabled = saved.startle_enabled;
    s.web_pull_enabled = saved.web_pull_enabled;
    s.web_pull_chance = saved.web_pull_chance.min(100);
    s.cursor_zone_pct = saved.cursor_zone_pct.clamp(crate::common::config::CURSOR_ZONE_PCT_MIN, 100);
    s.pull_tune = saved.pull_tune.sanitized();
    // chỉ còn MỘT mức nghỉ chung: file cũ có hai mức thì lấy mức tối thiểu
    s.reaction_cd_min_s = saved.reaction_cd_min_s.min(crate::common::config::REACTION_CD_S_MAX);
    s.reaction_cd_max_s = s.reaction_cd_min_s;
}

pub(crate) fn normalize_fly_chances(arc: u8, sine: u8, circle: u8) -> (u8, u8, u8) {
    let total = u16::from(arc) + u16::from(sine) + u16::from(circle);
    if total == 0 {
        return (FLY_ARC_CHANCE_DEFAULT, FLY_SINE_CHANCE_DEFAULT, FLY_CIRCLE_CHANCE_DEFAULT);
    }
    if total == 100 {
        return (arc, sine, circle);
    }
    let arc = (u16::from(arc) * 100 / total) as u8;
    let sine = (u16::from(sine) * 100 / total) as u8;
    (arc, sine, 100 - arc - sine)
}

pub(crate) fn normalize_fly_circle_radii(min_radius: u16, max_radius: u16) -> (u16, u16) {
    let min_radius = min_radius.clamp(FLY_CIRCLE_RADIUS_LIMIT_MIN_PX, FLY_CIRCLE_RADIUS_LIMIT_MAX_PX);
    let max_radius = max_radius.clamp(FLY_CIRCLE_RADIUS_LIMIT_MIN_PX, FLY_CIRCLE_RADIUS_LIMIT_MAX_PX);
    (min_radius.min(max_radius), min_radius.max(max_radius))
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

/// Ảnh chụp cài đặt hiện tại của `Sim` ở dạng ghi xuống đĩa.
pub(crate) fn saved_from(s: &Sim) -> Saved {
    Saved {
        mode: s.cfg.surface_mode.as_str().into(),
        insets: s.insets,
        size: s.size,
        wander: true,
        skill: s.skill,
        activity_level: s.activity_level,
        web_swing_enabled: s.web_swing_enabled,
        web_swing_chance: s.web_swing_chance,
        fly_chance: s.fly_chance,
        fly_speed_pct: s.fly_speed_pct,
        fly_orbit_loops: s.fly_orbit_loops,
        fly_trail_style: s.fly_trail_style,
        fly_trail_color: s.fly_trail_color,
        tele_normal_chance: s.tele_normal_chance,
        tele_combo_chance: s.tele_combo_chance,
        tele_combo_hops: s.tele_combo_hops,
        tele_cursor_chance: s.tele_cursor_chance,
        tele_hover_s: s.tele_hover_s,
        tele_poll_s: s.tele_poll_s,
        tele_carry_enabled: s.tele_carry_enabled,
        tele_carry_chance: s.tele_carry_chance,
        tele_flash_style: s.tele_flash_style,
        tele_flash_color: s.tele_flash_color,
        throw_wall_stop: s.throw_wall_stop,
        fly_arc_chance: s.fly_arc_chance,
        fly_sine_chance: s.fly_sine_chance,
        fly_circle_chance: s.fly_circle_chance,
        fly_cursor_orbit_chance: s.fly_cursor_orbit_chance,
        fly_circle_radius_min_px: s.fly_circle_radius_min_px,
        fly_circle_radius_max_px: s.fly_circle_radius_max_px,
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
        greet_enabled: s.greet_enabled,
        greet_away_min: s.greet_away_min,
        minimize_enabled: s.minimize_enabled,
        minimize_chance: s.minimize_chance,
        minimize_cd_s: s.minimize_cd_s,
        chase_enabled: s.chase_enabled,
        chase_chance: s.chase_chance,
        chase_min_s: s.chase_min_s,
        chase_max_s: s.chase_max_s,
        chase_still_s: s.chase_still_s,
        startle_enabled: s.startle_enabled,
        web_pull_enabled: s.web_pull_enabled,
        web_pull_chance: s.web_pull_chance,
        cursor_zone_pct: s.cursor_zone_pct,
        pull_tune: s.pull_tune,
        reaction_cd_min_s: s.reaction_cd_min_s,
        reaction_cd_max_s: s.reaction_cd_max_s,
        last_x: s.current_resting_pos().map(|p| p.0),
        last_y: s.current_resting_pos().map(|p| p.1),
    }
}

pub(crate) fn save(app: &AppHandle, s: &Sim) {
    let saved = saved_from(s);
    if let (Some(p), Ok(t)) = (settings_path(app), serde_json::to_string_pretty(&saved)) {
        let _ = std::fs::write(p, t);
    }
}

#[cfg(test)]
mod tests;