//! Buồn ngủ / ngủ:
//! - ban đêm (trong khung giờ cài đặt) → ngủ (`sleep`);
//! - lâu không ai chạm vào pet → buồn ngủ (`drowsy`), đứng yên cho tới khi được chạm.
//! Chạm vào pet (bấm / cầm lên) hoặc hết đêm thì tỉnh lại.
//! Khi ngủ/buồn ngủ pet đứng yên hẳn nên vòng mô phỏng nghỉ và CPU gần như về 0.

use crate::common::config::*;
use crate::sim::Sim;
use chrono::{Local, Timelike};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum SleepStage {
    Awake,
    Drowsy,
    Asleep,
}

impl SleepStage {
    /// Tên animation gửi sang frontend.
    pub(crate) fn anim(self) -> &'static str {
        match self {
            SleepStage::Awake => "idle",
            SleepStage::Drowsy => "drowsy",
            SleepStage::Asleep => "sleep",
        }
    }
}

/// Giờ `hour` (0–23) có nằm trong khung đêm [start, end) không.
/// `start > end` nghĩa là qua nửa đêm (vd 23 → 6). `start == end`: không có đêm.
pub(crate) fn is_night(hour: u8, start: u8, end: u8) -> bool {
    if start == end {
        false
    } else if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

/// Trạng thái pet nên ở, theo giờ và thời gian đã không ai chạm.
/// Ban đêm chỉ ngủ khi đã yên được `NIGHT_QUIET_S` giây, để vừa bị bấm thức dậy thì không ngủ lại ngay.
pub(crate) fn stage_for(idle_for: Duration, night: bool, idle_min: u16) -> SleepStage {
    if night && idle_for >= Duration::from_secs(NIGHT_QUIET_S) {
        SleepStage::Asleep
    } else if idle_min > 0 && idle_for >= Duration::from_secs(u64::from(idle_min) * 60) {
        SleepStage::Drowsy
    } else {
        SleepStage::Awake
    }
}

impl Sim {
    /// Animation tương ứng khi pet đang đứng yên (dùng thay cho "idle" cứng ở chỗ nào cần).
    pub(crate) fn rest_anim(&self) -> &'static str {
        self.sleep_stage.anim()
    }

    /// Người dùng chạm vào pet: tính lại thời gian không ai chạm và đánh thức nếu đang ngủ.
    pub(crate) fn touch(&mut self, now: Instant) {
        self.last_touch = now;
        self.sleep_stage = SleepStage::Awake;
        self.chase = None; // bị chạm thì thôi đuổi
    }

    fn set_stage(&mut self, stage: SleepStage) -> Option<&'static str> {
        if self.sleep_stage == stage {
            return None;
        }
        self.sleep_stage = stage;
        Some(stage.anim())
    }

    /// Chuyển sang tỉnh. Nếu vừa buồn ngủ / ngủ thì hẹn phát ảnh Thức dậy.
    fn wake_up(&mut self, now: Instant) -> Option<&'static str> {
        let was_sleeping = self.sleep_stage != SleepStage::Awake;
        let anim = self.set_stage(SleepStage::Awake);
        if was_sleeping {
            self.queue_wake(now);
        }
        anim
    }

    /// Đánh giá lại trạng thái ngủ (mỗi nửa giây). Trả về animation cần đổi nếu trạng thái vừa đổi.
    pub(crate) fn sleep_tick(&mut self, now: Instant) -> Option<&'static str> {
        if now < self.sleep_checked_at + Duration::from_millis(500) {
            return None;
        }
        self.sleep_checked_at = now;

        if !self.sleep_enabled {
            return self.wake_up(now); // tắt tính năng giữa chừng → tỉnh dậy
        }
        let night = self.night_sleep
            && is_night(Local::now().hour() as u8, self.night_start, self.night_end);
        let idle_for = now.saturating_duration_since(self.last_touch);
        let target = stage_for(idle_for, night, self.sleep_idle_min);

        if target > self.sleep_stage {
            // chỉ chìm vào giấc ngủ khi đang đứng yên trên một mặt (không đang bay / đu tơ)
            if !self.body.settled || self.swing.is_some() || self.ceiling_web.is_some() {
                return None;
            }
            self.walk_dir = 0.0;
            self.active = false;
            return self.set_stage(target);
        }
        if target < self.sleep_stage {
            // hết đêm / được chạm → tỉnh (hoặc bớt ngủ)
            return if target == SleepStage::Awake { self.wake_up(now) } else { self.set_stage(target) };
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_window_handles_midnight_wrap() {
        // 23:00 → 06:00
        for h in [23, 0, 3, 5] {
            assert!(is_night(h, 23, 6), "{h}h phải là đêm");
        }
        for h in [6, 12, 22] {
            assert!(!is_night(h, 23, 6), "{h}h không phải đêm");
        }
        // khung trong cùng ngày: 13:00 → 15:00 (ngủ trưa)
        assert!(is_night(13, 13, 15) && is_night(14, 13, 15) && !is_night(15, 13, 15));
        // start == end → không bao giờ
        assert!(!is_night(0, 8, 8) && !is_night(8, 8, 8));
    }

    #[test]
    fn stage_depends_on_night_and_idle_time() {
        let s = Duration::from_secs;
        // ban ngày
        assert_eq!(stage_for(s(60), false, 15), SleepStage::Awake);
        assert_eq!(stage_for(s(15 * 60), false, 15), SleepStage::Drowsy);
        assert_eq!(stage_for(s(24 * 3600), false, 15), SleepStage::Drowsy); // chỉ buồn ngủ, không ngủ hẳn
        assert_eq!(stage_for(s(24 * 3600), false, 0), SleepStage::Awake); // 0 = tắt buồn ngủ
        // ban đêm: ngủ khi đã yên đủ lâu; vừa bị chạm thì chưa ngủ lại
        assert_eq!(stage_for(s(NIGHT_QUIET_S), true, 15), SleepStage::Asleep);
        assert_eq!(stage_for(s(NIGHT_QUIET_S - 1), true, 15), SleepStage::Awake);
    }

    #[test]
    fn stages_are_ordered_awake_to_asleep() {
        assert!(SleepStage::Awake < SleepStage::Drowsy && SleepStage::Drowsy < SleepStage::Asleep);
        assert_eq!(SleepStage::Awake.anim(), "idle");
        assert_eq!(SleepStage::Drowsy.anim(), "drowsy");
        assert_eq!(SleepStage::Asleep.anim(), "sleep");
    }
}