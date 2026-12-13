//! Bộ lập lịch hành vi: khi nào nghỉ, đi, đu tơ, thả dây...

use crate::common::config::*;
use crate::sim::physics::Surface;
use crate::sim::Sim;
use crate::skills::SpecialSkill;
use crate::sim::sleep::SleepStage;
use std::time::Instant;

impl Sim {
    /// Bộ lập lịch hành vi. Trả về tên animation cần đổi (nếu có).
    pub(crate) fn behavior_tick(&mut self, now: Instant) -> Option<&'static str> {
        if self.paused || self.auto_paused || self.dragging {
            return None;
        }
        // đang đứng trên mép cửa sổ mà cửa sổ biến mất → rơi xuống
        if let Some(anim) = self.check_perch(now) {
            return Some(anim);
        }
        // buồn ngủ / ngủ (theo giờ và theo thời gian không ai chạm)
        if let Some(anim) = self.sleep_tick(now) {
            return Some(anim);
        }
        if self.sleep_stage != SleepStage::Awake {
            self.cancel_minimize();
            return None; // đang buồn ngủ/ngủ: đứng yên
        }
        if !self.wander {
            self.cancel_minimize();
            return None;
        }
        if self.swing.is_some() || self.ceiling_web.is_some() || self.flight.is_some() || self.teleport.is_some() {
            return None;
        }
        let grounded = self.body.settled;
        if !grounded {
            self.walk_dir = 0.0;
            self.chase = None;
            self.cancel_minimize();
            return None;
        }
        // đang lao tới nút thu nhỏ (hoặc đang bấm): làm nốt việc đó, không bị chào/giật mình xen vào
        if self.min_hunt.is_some() {
            return self.minimize_tick(now);
        }
        // chuột nằm gần nhân vật đủ lâu → dừng lại chào
        if self.dwell_due(now) {
            return Some("greet");
        }
        // chuột lao nhanh về phía pet → giật mình (dừng mọi việc, phát ảnh ngạc nhiên)
        if self.startle_due(now) {
            self.startle(now);
            return Some("startle");
        }
        if self.pull.is_some() {
            return None; // đang bắn tơ kéo con trỏ: đứng yên
        }
        // lời chào đang chờ (mở app / quay lại) và pet đang đứng yên → phát (runner kiểm tra model có ảnh chào)
        if self.greet_due(now) {
            return Some("greet");
        }
        // đang đuổi con trỏ: chỉnh hướng mỗi tick, tới nơi thì dừng, hết hạn thì bỏ cuộc
        if self.chase.is_some() {
            return self.chase_tick(now);
        }
        if now < self.next_change {
            return None;
        }
        if self.walk_dir != 0.0 {
            // hết giờ đi → dừng lại nghỉ
            self.walk_dir = 0.0;
            self.active = false;
            self.schedule_rest(now);
            return Some("idle");
        }
        // hết giờ nghỉ → có thể đuổi theo con trỏ, nếu không thì đi hoặc nghỉ tiếp
        if self.try_start_chase(now) {
            return Some("walk");
        }
        if self.try_start_minimize(now) {
            return Some("walk");
        }
        // Bay quanh chuột có xác suất độc lập với các chuyến bay thường.
        if self.skill == SpecialSkill::Fly {
            if self.fly_cursor_orbit_chance > 0
                && self.rnd() * 100.0 < f64::from(self.fly_cursor_orbit_chance)
                && self.try_start_cursor_orbit(now)
            {
                return Some("fly");
            }
            // Tỷ lệ bay thường chỉ quyết định các kiểu bay vòng cung, hình sin và vòng tròn.
            if self.rnd() * 100.0 < f64::from(self.fly_chance) && self.try_start_fly(now) {
                return Some("fly");
            }
        }
        if self.skill == SpecialSkill::Teleport && self.try_start_teleport(now) {
            return Some("idle"); // hiệu ứng mờ/hiện do giao diện tự chạy theo sự kiện dịch chuyển
        }
        if self.body.settled
            && matches!(self.body.surface, None | Some(Surface::Floor))
            && self.platform.is_none() // đang đứng trên cửa sổ thì không bắn tơ lên trần
            && self.skill == SpecialSkill::Swing
            && self.ceiling_edge_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_edge_swing_chance)
            && self.try_start_floor_edge_swing(now)
        {
            return Some("swing");
        }
        if self.body.surface == Some(Surface::Ceiling)
            && self.skill == SpecialSkill::Swing
            && self.ceiling_web_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_web_chance)
            && self.try_start_ceiling_web(now)
        {
            return Some("swing");
        }
        if self.skill == SpecialSkill::Swing
            && self.web_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.web_swing_chance)
            && self.try_start_web_swing(now)
        {
            return Some("swing");
        }
        if self.rnd() < WALK_CHANCE {
            let b = self.effective_bounds()?; // đứng trên cửa sổ thì chỉ đi trong phạm vi mép cửa sổ
            let surface = self.body.surface.unwrap_or(Surface::Floor);
            let (position, min, max) = match surface {
                Surface::Floor | Surface::Ceiling => (self.body.x, b.min_x, b.max_x),
                Surface::Left | Surface::Right => (self.body.y, b.min_y, b.floor_y),
            };
            let dir = if position - min < EDGE_MARGIN {
                1.0
            } else if max - position < EDGE_MARGIN {
                -1.0
            } else if self.rnd() < 0.5 {
                -1.0
            } else {
                1.0
            };
            self.walk_dir = dir;
            self.active = true;
            self.last_tick = now;
            let d = self.rand_dur(WALK_MIN_S, WALK_MAX_S);
            self.next_change = now + d;
            Some("walk")
        } else {
            self.schedule_rest(now);
            None
        }
    }
}