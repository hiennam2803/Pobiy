//! Nhận diện "người dùng đang cầm pet rồi quay vòng tròn (hoặc gần tròn)" → pet chóng mặt.
//!
//! Cách làm: giữ các mẫu vị trí con trỏ trong `DIZZY_WINDOW_MS` gần nhất, lấy tâm của chúng,
//! rồi cộng góc quay có dấu của từng đoạn quanh tâm đó. Đi thẳng, kéo qua lại hay lắc ngang
//! chỉ quét tối đa nửa vòng hoặc tự triệt tiêu nhau (đoạn đi xuyên qua tâm bị bỏ, chiều quay phải
//! nhất quán), còn quay tròn thì cộng dồn được nhiều vòng.
//! Hàm thuần (không đụng cửa sổ/đĩa) nên test được bằng `cargo test`.

use crate::common::config::*;
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::time::Instant;

/// Các mẫu con trỏ gần đây và trạng thái chóng mặt hiện tại.
#[derive(Default)]
pub(crate) struct SpinTracker {
    samples: VecDeque<(Instant, f64, f64)>,
    dizzy: bool,
}

impl SpinTracker {
    /// Xóa hết (bắt đầu/kết thúc một lần cầm pet).
    pub(crate) fn reset(&mut self) {
        self.samples.clear();
        self.dizzy = false;
    }

    #[cfg(test)]
    pub(crate) fn is_dizzy(&self) -> bool {
        self.dizzy
    }

    /// Ghi vị trí con trỏ (logical px). Mẫu dời quá ít so với mẫu trước thì bỏ để lọc nhiễu.
    pub(crate) fn push(&mut self, now: Instant, x: f64, y: f64) {
        if let Some(&(_, lx, ly)) = self.samples.back() {
            if (x - lx).hypot(y - ly) < DIZZY_MIN_STEP {
                return;
            }
        }
        self.samples.push_back((now, x, y));
    }

    /// Bỏ mẫu cũ, tính lại trạng thái. Trả `Some(mới)` nếu trạng thái chóng mặt vừa đổi.
    /// Gọi mỗi tick kể cả khi con trỏ đứng yên, để dừng quay một lúc thì tự hết chóng mặt.
    pub(crate) fn update(&mut self, now: Instant) -> Option<bool> {
        while self
            .samples
            .front()
            .is_some_and(|&(t, _, _)| now.saturating_duration_since(t).as_millis() > DIZZY_WINDOW_MS)
        {
            self.samples.pop_front();
        }
        let turns = self.turns();
        let next = if self.dizzy {
            turns >= DIZZY_EXIT_TURNS
        } else {
            turns >= DIZZY_ENTER_TURNS
        };
        (next != self.dizzy).then(|| {
            self.dizzy = next;
            next
        })
    }

    /// Số vòng quay cùng chiều (giá trị tuyệt đối) trong cửa sổ; 0 nếu quỹ đạo quá nhỏ hoặc quá ít mẫu.
    fn turns(&self) -> f64 {
        let n = self.samples.len();
        if n < 6 {
            return 0.0;
        }
        let (sx, sy) = self.samples.iter().fold((0.0, 0.0), |(ax, ay), &(_, x, y)| (ax + x, ay + y));
        let (cx, cy) = (sx / n as f64, sy / n as f64);
        let mean_r = self.samples.iter().map(|&(_, x, y)| (x - cx).hypot(y - cy)).sum::<f64>() / n as f64;
        if mean_r < DIZZY_MIN_RADIUS {
            return 0.0;
        }
        let mut net = 0.0; // tổng góc có dấu (chiều quay ròng)
        let mut swept = 0.0; // tổng góc không dấu (tất cả đã quét)
        let mut prev: Option<f64> = None;
        for &(_, x, y) in &self.samples {
            let a = (y - cy).atan2(x - cx);
            if let Some(p) = prev {
                let mut d = a - p;
                // đưa về (-π, π] để đi qua góc ±π không bị nhảy
                if d > TAU / 2.0 {
                    d -= TAU;
                } else if d <= -TAU / 2.0 {
                    d += TAU;
                }
                // đi xuyên qua tâm (lắc thẳng): chiều quay mơ hồ → bỏ qua đoạn này
                if d.abs() <= DIZZY_MAX_STEP_ANGLE {
                    net += d;
                    swept += d.abs();
                }
            }
            prev = Some(a);
        }
        if swept <= 0.0 || net.abs() / swept < DIZZY_MIN_CONSISTENCY {
            return 0.0;
        }
        net.abs() / TAU
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Đẩy một đường đi vào tracker, mỗi mẫu cách nhau `dt_ms`; trả về thời điểm cuối.
    fn feed(
        tr: &mut SpinTracker,
        t0: Instant,
        dt_ms: u64,
        pts: impl Iterator<Item = (f64, f64)>,
    ) -> Instant {
        let mut t = t0;
        for (x, y) in pts {
            t += Duration::from_millis(dt_ms);
            tr.push(t, x, y);
            tr.update(t);
        }
        t
    }

    /// Điểm trên đường tròn: `turns` vòng chia thành `n` mẫu, tâm (500, 400), bán kính `r`.
    fn circle(turns: f64, n: usize, r: f64, sign: f64) -> impl Iterator<Item = (f64, f64)> {
        (0..=n).map(move |i| {
            let a = sign * TAU * turns * i as f64 / n as f64;
            (500.0 + r * a.cos(), 400.0 + r * a.sin())
        })
    }

    #[test]
    fn two_full_turns_make_dizzy() {
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, circle(2.0, 90, 60.0, 1.0)); // ~1,4 giây
        assert!(tr.is_dizzy());
    }

    #[test]
    fn both_directions_count() {
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, circle(2.0, 90, 60.0, -1.0));
        assert!(tr.is_dizzy());
    }

    #[test]
    fn nearly_round_path_still_counts() {
        // "gần tròn": hình elip dẹt (rộng 120, cao 50), 1,5 vòng
        let mut tr = SpinTracker::default();
        let pts = (0..=60).map(|i| {
            let a = TAU * 1.5 * i as f64 / 60.0;
            (500.0 + 60.0 * a.cos(), 400.0 + 25.0 * a.sin())
        });
        feed(&mut tr, Instant::now(), 16, pts);
        assert!(tr.is_dizzy());
    }

    #[test]
    fn straight_drag_is_not_dizzy() {
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, (0..200).map(|i| (100.0 + 8.0 * i as f64, 300.0)));
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn back_and_forth_shake_is_not_dizzy() {
        // lắc ngang qua lại nhiều lần: góc cộng dồn triệt tiêu nhau
        let mut tr = SpinTracker::default();
        let pts = (0..240).map(|i| {
            let a = TAU * 6.0 * i as f64 / 240.0;
            (500.0 + 80.0 * a.sin(), 400.0)
        });
        feed(&mut tr, Instant::now(), 16, pts);
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn noisy_shake_through_center_is_not_dizzy() {
        // lắc qua lại, lệch lên/xuống ngẫu nhiên nên mỗi lần đi qua tâm một phía khác nhau
        let mut tr = SpinTracker::default();
        let mut x = 12_345_u64;
        let mut rnd = move || {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (x >> 11) as f64 / (1u64 << 53) as f64
        };
        let pts: Vec<(f64, f64)> = (0..300)
            .map(|i| {
                let a = TAU * 8.0 * i as f64 / 300.0;
                (500.0 + 90.0 * a.sin(), 400.0 + (rnd() - 0.5) * 16.0)
            })
            .collect();
        feed(&mut tr, Instant::now(), 16, pts.into_iter());
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn half_circle_or_single_arc_is_not_dizzy() {
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, circle(0.6, 40, 80.0, 1.0));
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn tiny_jitter_is_not_dizzy() {
        // tay run quanh một điểm: bán kính ~3px, không đủ bước dời tối thiểu / bán kính tối thiểu
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, circle(8.0, 200, 3.0, 1.0));
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn very_slow_circling_is_not_dizzy() {
        // 1,5 vòng nhưng rải ra ~9 giây: quá lâu so với cửa sổ nên không đủ vòng trong cửa sổ
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 100, circle(1.5, 90, 60.0, 1.0));
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn dizzy_ends_after_user_stops_spinning() {
        let mut tr = SpinTracker::default();
        let t = feed(&mut tr, Instant::now(), 16, circle(2.0, 90, 60.0, 1.0));
        assert!(tr.is_dizzy());
        // vẫn cầm yên không quay: sau khi cửa sổ trôi hết thì hết chóng mặt, và báo đúng một lần
        let mut changes = Vec::new();
        for ms in (0..4000).step_by(100) {
            if let Some(c) = tr.update(t + Duration::from_millis(ms)) {
                changes.push(c);
            }
        }
        assert_eq!(changes, vec![false]);
        assert!(!tr.is_dizzy());
    }

    #[test]
    fn keeps_dizzy_while_still_spinning_and_reports_change_once() {
        let mut tr = SpinTracker::default();
        let t0 = Instant::now();
        let mut changes = Vec::new();
        let mut t = t0;
        for (x, y) in circle(5.0, 220, 60.0, 1.0) {
            t += Duration::from_millis(16);
            tr.push(t, x, y);
            if let Some(c) = tr.update(t) {
                changes.push(c);
            }
        }
        assert_eq!(changes, vec![true]); // bật đúng một lần, không chớp tắt giữa chừng
        assert!(tr.is_dizzy());
    }

    #[test]
    fn reset_clears_state() {
        let mut tr = SpinTracker::default();
        feed(&mut tr, Instant::now(), 16, circle(2.0, 90, 60.0, 1.0));
        assert!(tr.is_dizzy());
        tr.reset();
        assert!(!tr.is_dizzy());
        assert_eq!(tr.turns(), 0.0);
    }
}
