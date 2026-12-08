//! Chọn ngẫu nhiên động tác đứng yên (`idle_N.gif`) của nhân vật.
//! Toàn bộ là hàm thuần (số ngẫu nhiên `r` truyền vào) nên test được bằng `cargo test`.

/// Đưa số ngẫu nhiên về đoạn [0, 1) để không bao giờ chỉ ra ngoài mảng.
fn unit(r: f64) -> f64 {
    if r.is_nan() {
        0.0
    } else {
        r.clamp(0.0, 0.999_999_999)
    }
}

/// Chỉ số trong `0..len` ứng với số ngẫu nhiên `r` (len >= 1).
fn index_from(r: f64, len: usize) -> usize {
    ((unit(r) * len as f64) as usize).min(len.saturating_sub(1))
}

/// Chọn động tác kế tiếp (chỉ số 0-based của `idle_{i+1}.gif`), random đều và không lặp liền kề.
///
/// - `count` = số `idle_N.gif`; `count == 0` → `None`; `count == 1` → luôn 0.
/// - `last` = chỉ số vừa chạy; được loại khỏi lượt chọn khi `count > 1`.
fn pick_idle(count: usize, last: Option<usize>, r: f64) -> Option<usize> {
    match count {
        0 => None,
        1 => Some(0),
        _ => {
            let candidates: Vec<usize> = (0..count).filter(|&i| Some(i) != last).collect();
            Some(candidates[index_from(r, candidates.len())])
        }
    }
}

/// Chọn đều một phần tử trong `0..count`; `None` nếu `count == 0`.
pub(crate) fn pick_one(count: usize, r: f64) -> Option<usize> {
    (count > 0).then(|| index_from(r, count))
}

/// Nhớ động tác vừa chạy và (nếu bật túi xáo) những động tác còn lại trong lượt hiện tại.
#[derive(Default)]
pub(crate) struct IdlePicker {
    last: Option<usize>,
    bag: Vec<usize>,
    count: usize,
}

impl IdlePicker {
    /// Trả về chỉ số 0-based của động tác kế tiếp.
    /// - Tắt túi xáo: random đều, không lặp liền kề.
    /// - Bật túi xáo: mỗi động tác ra đủ một lượt rồi mới xáo lại (vẫn không lặp liền kề
    ///   ở chỗ giáp ranh giữa hai lượt).
    /// Số lượng động tác đổi thì trạng thái cũ bị bỏ.
    pub(crate) fn pick(&mut self, count: usize, shuffle: bool, r: f64) -> Option<usize> {
        if count != self.count {
            self.count = count;
            self.last = None;
            self.bag.clear();
        }
        let next = if shuffle {
            self.pick_from_bag(r)
        } else {
            self.bag.clear();
            pick_idle(count, self.last, r)
        };
        if next.is_some() {
            self.last = next;
        }
        next
    }

    fn pick_from_bag(&mut self, r: f64) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        if self.bag.is_empty() {
            self.bag = (0..self.count).collect();
        }
        let mut candidates: Vec<usize> = if self.count > 1 {
            self.bag.iter().copied().filter(|&i| Some(i) != self.last).collect()
        } else {
            self.bag.clone()
        };
        if candidates.is_empty() {
            candidates = self.bag.clone();
        }
        let pick = candidates[index_from(r, candidates.len())];
        self.bag.retain(|&i| i != pick);
        Some(pick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bộ sinh số giả ngẫu nhiên [0,1) cố định để test lặp lại được.
    fn lcg(seed: u64) -> impl FnMut() -> f64 {
        let mut x = seed;
        move || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn idle_zero_and_one() {
        assert_eq!(pick_idle(0, None, 0.5), None);
        assert_eq!(pick_idle(1, None, 0.5), Some(0));
        assert_eq!(pick_idle(1, Some(0), 0.9), Some(0)); // N = 1: được lặp
    }

    #[test]
    fn idle_excludes_last() {
        assert_eq!(pick_idle(3, Some(1), 0.0), Some(0));
        assert_eq!(pick_idle(3, Some(1), 0.99), Some(2));
        assert_eq!(pick_idle(2, Some(0), 0.0), Some(1));
        assert_eq!(pick_idle(2, Some(1), 0.99), Some(0));
    }

    #[test]
    fn idle_never_repeats_and_covers_all() {
        for count in 2..=6 {
            let mut picker = IdlePicker::default();
            let mut next = lcg(count as u64 * 7919);
            let mut seen = vec![false; count];
            let mut last = None;
            for _ in 0..2000 {
                let i = picker.pick(count, false, next()).unwrap();
                assert!(i < count);
                assert_ne!(Some(i), last, "lặp liền kề với count = {count}");
                seen[i] = true;
                last = Some(i);
            }
            assert!(seen.iter().all(|&s| s), "có động tác không bao giờ ra (count = {count})");
        }
    }

    #[test]
    fn picker_single_may_repeat() {
        let mut picker = IdlePicker::default();
        for _ in 0..5 {
            assert_eq!(picker.pick(1, false, 0.7), Some(0));
            assert_eq!(picker.pick(1, true, 0.7), Some(0));
        }
        assert_eq!(picker.pick(0, false, 0.5), None);
        assert_eq!(picker.pick(0, true, 0.5), None);
    }

    #[test]
    fn shuffle_bag_each_round_has_every_item() {
        for count in 2..=6 {
            let mut picker = IdlePicker::default();
            let mut next = lcg(count as u64 * 104_729);
            let mut last = None;
            for _round in 0..50 {
                let mut round: Vec<usize> = Vec::new();
                for _ in 0..count {
                    let i = picker.pick(count, true, next()).unwrap();
                    assert_ne!(Some(i), last, "lặp liền kề (count = {count})");
                    last = Some(i);
                    round.push(i);
                }
                round.sort_unstable();
                assert_eq!(round, (0..count).collect::<Vec<_>>(), "lượt thiếu/thừa động tác");
            }
        }
    }

    #[test]
    fn picker_resets_when_count_changes() {
        let mut picker = IdlePicker::default();
        let mut next = lcg(5);
        for _ in 0..3 {
            let _ = picker.pick(4, true, next());
        }
        // đổi số lượng → bỏ túi cũ, mọi chỉ số đều nằm trong khoảng mới
        for _ in 0..20 {
            assert!(picker.pick(2, true, next()).unwrap() < 2);
        }
    }
}

#[cfg(test)]
mod pick_one_tests {
    use super::*;

    #[test]
    fn pick_one_stays_in_range() {
        assert_eq!(pick_one(0, 0.5), None);
        assert_eq!(pick_one(1, 0.99), Some(0));
        assert_eq!(pick_one(2, 0.0), Some(0));
        assert_eq!(pick_one(2, 0.5), Some(1));
        assert_eq!(pick_one(2, f64::NAN), Some(0));
        assert_eq!(pick_one(2, 7.0), Some(1));
    }
}