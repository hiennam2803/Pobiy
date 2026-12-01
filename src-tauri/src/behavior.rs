//! Bộ lập lịch hành vi: khi nào nghỉ, đi, đu tơ, thả dây...

use crate::config::*;
use crate::physics::Surface;
use crate::sim::Sim;
use std::time::Instant;

impl Sim {
    /// Bộ lập lịch hành vi. Trả về tên animation cần đổi (nếu có).
    pub(crate) fn behavior_tick(&mut self, now: Instant) -> Option<&'static str> {
        if !self.wander || self.paused || self.auto_paused || self.dragging {
            return None;
        }
        if self.swing.is_some() || self.ceiling_web.is_some() {
            return None;
        }
        let grounded = self.body.settled;
        if !grounded {
            self.walk_dir = 0.0;
            return None;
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
        // hết giờ nghỉ → đi hoặc nghỉ tiếp
        if self.body.settled
            && matches!(self.body.surface, None | Some(Surface::Floor))
            && self.ceiling_edge_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_edge_swing_chance)
            && self.try_start_floor_edge_swing(now)
        {
            return Some("swing");
        }
        if self.body.surface == Some(Surface::Ceiling)
            && self.ceiling_web_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_web_chance)
            && self.try_start_ceiling_web(now)
        {
            return Some("swing");
        }
        if self.web_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.web_swing_chance)
            && self.try_start_web_swing(now)
        {
            return Some("swing");
        }
        if self.rnd() < WALK_CHANCE {
            let b = self.bounds()?;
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
