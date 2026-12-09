//! Hành động tự phát của pet, chỉ phần điều kiện/thời điểm; chọn ảnh nằm ở `models`:
//! - chào (vẫy tay / nhảy cẫng) khi mở app và khi người dùng quay lại sau một lúc không chạm;
//! - động tác khi đứng yên (`idle_N.gif`), do frontend gọi qua `next_idle_action`.
//!
//! "Không chạm" dùng lại `last_touch` và `sleep_stage` của `sleep.rs` (không có bộ đếm thứ hai).
//! Các hành động này KHÔNG chạy khi pet đang bị kéo, đu tơ, ngủ/buồn ngủ, ẩn (tray hoặc focus_guard),
//! đang rơi hoặc đang đi: xem `can_play_action`.

use crate::common::config::*;
use crate::sim::sleep::SleepStage;
use crate::sim::Sim;
use std::time::{Duration, Instant};

/// Có nên chào khi người dùng chạm vào pet không.
/// `away` = thời gian đã không ai chạm; `was_sleeping` = pet đang buồn ngủ/ngủ trước cú chạm.
/// `away_min == 0` tắt hẳn việc chào khi quay lại.
pub(crate) fn should_greet(away: Duration, was_sleeping: bool, away_min: u16) -> bool {
    away_min > 0 && (was_sleeping || away >= Duration::from_secs(u64::from(away_min) * 60))
}

/// Lời chào hẹn lúc `at` đã quá hạn (chờ mãi không phát được) thì bỏ.
pub(crate) fn greet_expired(now: Instant, at: Instant) -> bool {
    now > at + Duration::from_secs(GREET_EXPIRE_S)
}

/// Chờ một nhịp ngắn sau khi tỉnh rồi mới phát ảnh Thức dậy (cho ảnh ngủ kịp chuyển sang đứng yên).
const WAKE_DELAY_MS: u64 = 400;

impl Sim {
    /// Pet có đang ở trạng thái cho phép tự chạy một hành động (chào, động tác đứng yên) không.
    pub(crate) fn can_play_action(&self) -> bool {
        !self.paused
            && !self.auto_paused
            && !self.dragging
            && self.sleep_stage == SleepStage::Awake
            && self.body.settled
            && self.swing.is_none()
            && self.ceiling_web.is_none()
            && self.walk_dir == 0.0
    }

    /// Giữ pet đứng yên ít nhất `ms` (+ một chút) để hành động vừa bắt đầu chạy trọn một vòng GIF.
    pub(crate) fn hold_for(&mut self, now: Instant, ms: u64) {
        let until = now + Duration::from_millis(ms.saturating_add(ACTION_HOLD_EXTRA_MS));
        self.next_change = self.next_change.max(until);
    }

    /// Đã hết thời gian nghỉ giữa các phản ứng chưa (ngạc nhiên khi bấm, giật mình).
    pub(crate) fn reaction_ready(&self, now: Instant) -> bool {
        now >= self.reaction_ready_at
    }

    /// Bắt đầu thời gian nghỉ: phản ứng vừa chạy `effect_ms` (một vòng GIF), sau khi nó xong còn phải chờ
    /// ngẫu nhiên trong [reaction_cd_min_s, reaction_cd_max_s] giây mới được phản ứng tiếp. Gọi lại thì ghi đè
    /// (dùng khi biết thời lượng GIF thật sau lúc đặt tạm).
    pub(crate) fn start_reaction_cooldown(&mut self, now: Instant, effect_ms: u64) {
        let lo = f64::from(self.reaction_cd_min_s);
        let hi = f64::from(self.reaction_cd_max_s).max(lo);
        let wait = self.rand_dur(lo, hi);
        self.reaction_ready_at = now + Duration::from_millis(effect_ms) + wait;
    }

    /// Người dùng chạm vào pet (bấm / cầm lên). Như `touch`, nhưng trước đó xem có phải vừa quay lại
    /// (lâu không chạm, hoặc pet đang ngủ) để hẹn một lời chào. Đổi cài đặt / hiện lại pet (`wake`)
    /// vẫn chỉ gọi `touch`, không chào.
    pub(crate) fn note_user_touch(&mut self, now: Instant) {
        self.dwell_fired = true; // bấm / cầm pet = không cần chào kiểu "để chuột gần" nữa
        self.dwell_pending = false;
        let away = now.saturating_duration_since(self.last_touch);
        let was_sleeping = self.sleep_stage != SleepStage::Awake;
        if self.greet_enabled && should_greet(away, was_sleeping, self.greet_away_min) {
            self.greet_at = Some(now + Duration::from_millis(GREET_TOUCH_DELAY_MS));
        }
        // đang buồn ngủ hay ngủ (giao diện đã chuyển sang ảnh Ngủ sau vài vòng buồn ngủ) đều phát ảnh Thức dậy
        if was_sleeping {
            self.queue_wake(now);
        }
        self.cancel_minimize(); // bị chạm giữa chừng thì thôi không chạy tới nút thu nhỏ nữa
        self.touch(now);
    }

    /// Vừa tỉnh dậy sau khi buồn ngủ / ngủ: hẹn phát ảnh Thức dậy (rồi tới lời chào nếu đang bật), cùng đường với lời chào.
    pub(crate) fn queue_wake(&mut self, now: Instant) {
        self.wake_pending = true;
        self.greet_at = Some(now + Duration::from_millis(WAKE_DELAY_MS));
    }

    /// Hẹn chào khi vừa mở app.
    pub(crate) fn schedule_launch_greet(&mut self, now: Instant) {
        self.greet_at = self
            .greet_enabled
            .then(|| now + Duration::from_millis(GREET_START_DELAY_MS));
    }

    /// Tới lúc chào chưa? Chỉ trả `true` một lần cho mỗi lời hẹn, khi pet đứng yên được.
    /// Chưa đứng yên được thì giữ lời hẹn (tới hạn `GREET_EXPIRE_S` thì bỏ).
    pub(crate) fn greet_due(&mut self, now: Instant) -> bool {
        let Some(at) = self.greet_at else { return false };
        if (!self.greet_enabled && !self.wake_pending) || greet_expired(now, at) {
            self.greet_at = None;
            self.wake_pending = false;
            return false;
        }
        if now < at || !self.can_play_action() {
            return false;
        }
        self.greet_at = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing_sim() -> Sim {
        let mut s = Sim::new(1);
        s.body.settled = true;
        s
    }

    #[test]
    fn greet_after_long_away_or_when_woken() {
        let m = |x: u64| Duration::from_secs(x * 60);
        assert!(!should_greet(m(9), false, 10));
        assert!(should_greet(m(10), false, 10));
        assert!(should_greet(Duration::from_secs(1), true, 10)); // vừa tỉnh dậy
        assert!(!should_greet(m(600), true, 0)); // 0 = tắt chào khi quay lại
    }

    #[test]
    fn touch_after_long_away_schedules_greet_and_wakes() {
        let mut s = standing_sim();
        let t0 = Instant::now();
        s.last_touch = t0;
        // chạm sau 3 phút: chưa phải quay lại
        s.note_user_touch(t0 + Duration::from_secs(180));
        assert!(s.greet_at.is_none());
        // chạm sau 11 phút kể từ cú chạm trước: chào
        let t1 = t0 + Duration::from_secs(180 + 11 * 60);
        s.note_user_touch(t1);
        assert_eq!(s.greet_at, Some(t1 + Duration::from_millis(GREET_TOUCH_DELAY_MS)));
        assert_eq!(s.last_touch, t1); // dùng lại last_touch của sleep.rs
    }

    #[test]
    fn waking_from_sleep_greets_and_switch_off_is_respected() {
        let mut s = standing_sim();
        s.sleep_stage = SleepStage::Asleep;
        let now = Instant::now();
        s.note_user_touch(now);
        assert!(s.greet_at.is_some());
        assert_eq!(s.sleep_stage, SleepStage::Awake);

        let mut off = standing_sim();
        off.greet_enabled = false;
        off.sleep_stage = SleepStage::Drowsy;
        off.note_user_touch(now);
        assert!(off.greet_at.is_none());
        off.schedule_launch_greet(now);
        assert!(off.greet_at.is_none());
    }

    #[test]
    fn waking_from_drowsy_or_sleep_queues_wake_even_when_greeting_is_off() {
        let now = Instant::now();
        let mut s = standing_sim();
        s.greet_enabled = false;
        s.sleep_stage = SleepStage::Asleep;
        s.note_user_touch(now);
        assert!(s.wake_pending);
        assert!(s.greet_at.is_some());
        // buồn ngủ cũng có bước thức dậy (giao diện đã hiện ảnh Ngủ sau vài vòng buồn ngủ)
        let mut d = standing_sim();
        d.sleep_stage = SleepStage::Drowsy;
        d.note_user_touch(now);
        assert!(d.wake_pending);
        // đang thức thì không
        let mut a = standing_sim();
        a.note_user_touch(now);
        assert!(!a.wake_pending);
    }

    #[test]
    fn launch_greet_waits_for_delay_then_fires_once() {
        let mut s = standing_sim();
        let t0 = Instant::now();
        s.schedule_launch_greet(t0);
        assert!(!s.greet_due(t0)); // chưa tới giờ
        let t1 = t0 + Duration::from_millis(GREET_START_DELAY_MS);
        assert!(s.greet_due(t1));
        assert!(!s.greet_due(t1)); // chỉ một lần
    }

    #[test]
    fn greet_is_blocked_then_kept_until_standing() {
        let t0 = Instant::now();
        let after = t0 + Duration::from_millis(GREET_START_DELAY_MS);
        let blockers: [fn(&mut Sim); 6] = [
            |s| s.dragging = true,
            |s| s.paused = true,
            |s| s.auto_paused = true,
            |s| s.sleep_stage = SleepStage::Asleep,
            |s| s.body.settled = false,
            |s| s.walk_dir = 1.0,
        ];
        for block in blockers {
            let mut s = standing_sim();
            s.schedule_launch_greet(t0);
            block(&mut s);
            assert!(!s.greet_due(after));
            assert!(s.greet_at.is_some(), "lời chào phải được giữ lại");
        }
        // hết bị chặn thì chào được
        let mut s = standing_sim();
        s.schedule_launch_greet(t0);
        s.dragging = true;
        assert!(!s.greet_due(after));
        s.dragging = false;
        assert!(s.greet_due(after));
    }

    #[test]
    fn stale_greet_is_dropped() {
        let mut s = standing_sim();
        let t0 = Instant::now();
        s.schedule_launch_greet(t0);
        let late = t0 + Duration::from_secs(GREET_EXPIRE_S + 5);
        assert!(!s.greet_due(late));
        assert!(s.greet_at.is_none());
    }

    #[test]
    fn idle_action_is_blocked_unless_standing() {
        let blockers: [fn(&mut Sim); 7] = [
            |s| s.dragging = true,
            |s| s.paused = true,
            |s| s.auto_paused = true,
            |s| s.sleep_stage = SleepStage::Drowsy,
            |s| s.sleep_stage = SleepStage::Asleep,
            |s| s.body.settled = false,
            |s| s.walk_dir = -1.0,
        ];
        assert!(standing_sim().can_play_action());
        for (i, block) in blockers.iter().enumerate() {
            let mut s = standing_sim();
            block(&mut s);
            assert!(!s.can_play_action(), "blocker #{i} phải chặn động tác đứng yên");
        }
    }

    #[test]
    fn reaction_cooldown_starts_after_the_effect_and_stays_in_range() {
        let mut s = standing_sim();
        s.reaction_cd_min_s = 5;
        s.reaction_cd_max_s = 10;
        let now = Instant::now();
        assert!(s.reaction_ready(now));
        for _ in 0..50 {
            s.start_reaction_cooldown(now, 1_200);
            // tính từ lúc phản ứng KẾT THÚC (now + 1,2 s), cộng thêm 5–10 giây
            assert!(!s.reaction_ready(now + Duration::from_millis(1_200 + 4_900)));
            assert!(s.reaction_ready(now + Duration::from_millis(1_200 + 10_001)));
        }
    }

    #[test]
    fn reaction_cooldown_zero_means_no_wait_and_min_above_max_is_safe() {
        let mut s = standing_sim();
        s.reaction_cd_min_s = 0;
        s.reaction_cd_max_s = 0;
        let now = Instant::now();
        s.start_reaction_cooldown(now, 1_000);
        assert!(!s.reaction_ready(now + Duration::from_millis(900)), "vẫn chờ phản ứng đang phát xong");
        assert!(s.reaction_ready(now + Duration::from_millis(1_001)));
        // min > max (không nên xảy ra): không panic, dùng min
        s.reaction_cd_min_s = 8;
        s.reaction_cd_max_s = 3;
        s.start_reaction_cooldown(now, 0);
        assert!(!s.reaction_ready(now + Duration::from_millis(7_900)));
        assert!(s.reaction_ready(now + Duration::from_millis(8_001)));
    }

    #[test]
    fn hold_only_extends_never_shortens() {
        let mut s = standing_sim();
        let now = Instant::now();
        s.next_change = now + Duration::from_secs(10);
        s.hold_for(now, 1_000);
        assert_eq!(s.next_change, now + Duration::from_secs(10));
        s.hold_for(now, 20_000);
        assert_eq!(s.next_change, now + Duration::from_millis(20_000 + ACTION_HOLD_EXTRA_MS));
    }
}