//! Đu tơ: hướng đu (để lật ảnh kiểu "mặt bên") và điểm sợi tơ dính vào nhân vật.
//!
//! Hai thứ này chỉ ảnh hưởng chuyện NHÌN: vật lý con lắc vẫn tính theo tâm cửa sổ pet; điểm neo
//! người dùng chỉnh chỉ dời đầu sợi tơ vẽ ra (đầu phía nhân vật) cho khớp với bàn tay trong ảnh.

use crate::common::config::SWING_DIR_MIN_SPEED;
use crate::common::events::TickEvents;
use crate::sim::Sim;
use crate::sim::geometry::Geo;
use crate::sim::physics::clamp;
use crate::skills::swing::wall::SwingLine;

/// Hướng đu (±1, theo màn hình: +1 = đang đi sang phải) sau khi xét vận tốc ngang `vx` (px/s).
/// Vận tốc quá nhỏ (đỉnh biên độ, sắp đổi chiều) thì giữ hướng cũ để ảnh không lật qua lật lại.
/// `prev = 0` nghĩa là chưa biết hướng nào; chỉ trả 0 khi cả hai đều chưa đủ nhanh.
pub(crate) fn next_swing_dir(prev: f64, vx: f64) -> f64 {
    if vx.abs() < SWING_DIR_MIN_SPEED || !vx.is_finite() {
        prev
    } else {
        vx.signum()
    }
}

impl Sim {
    /// Ghi nhận vận tốc ngang `vx` của một tick đu: cập nhật hướng đu, báo `ev.swing_dir_changed` khi vừa đổi
    /// và luôn đặt `ev.swing_dir_now` (chưa biết hướng thì coi là sang phải) để đầu tơ phía nhân vật được dời đúng bên.
    pub(crate) fn note_swing_dir(&mut self, vx: f64, ev: &mut TickEvents) {
        let next = next_swing_dir(self.swing_dir_sent, vx);
        if next != 0.0 && next != self.swing_dir_sent {
            self.swing_dir_sent = next;
            ev.swing_dir_changed = Some(next);
        }
        ev.swing_dir_now = Some(if self.swing_dir_sent == 0.0 { 1.0 } else { self.swing_dir_sent });
    }
}

/// Điểm sợi tơ dính vào nhân vật, tính bằng PHẦN cạnh cửa sổ pet (đã nhân sẵn cỡ ảnh đang hiện).
/// Mặc định (0, 0) là đúng chỗ cũ: giữa ngang, cao 43% cửa sổ (xem `SwingLine::pet_y`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WebAnchor {
    /// Dời ngang: dương = sang phải (hoặc về phía nhân vật nhìn nếu `forward`).
    pub(crate) x: f64,
    /// Dời dọc: dương = lên trên.
    pub(crate) y: f64,
    /// Kiểu "mặt bên": ảnh lật theo hướng đu nên dời ngang cũng lật theo (sợi tơ luôn ở cùng một bên tay).
    pub(crate) forward: bool,
}

impl WebAnchor {
    /// Độ dời (px logic, hệ trục màn hình, y xuống dương) của đầu tơ phía nhân vật.
    pub(crate) fn shift(&self, dir: f64, pw: f64, ph: f64) -> (f64, f64) {
        let sign = if self.forward && dir < 0.0 { -1.0 } else { 1.0 };
        (self.x * pw * sign, -self.y * ph)
    }

    /// Dời đầu tơ phía nhân vật của `line`, rồi kẹp lại trong work area như lúc đầu.
    pub(crate) fn apply(&self, mut line: SwingLine, dir: f64, geo: &Geo) -> SwingLine {
        if *self == WebAnchor::default() {
            return line;
        }
        let (dx, dy) = self.shift(dir, geo.pw, geo.ph);
        line.pet_x = clamp(line.pet_x + dx, 0.0, geo.width);
        line.pet_y = clamp(line.pet_y + dy, 0.0, geo.height);
        line
    }
}

impl WebAnchor {
    /// Như `apply` nhưng cho dây THẢ THẲNG từ trần: dời ngang CẢ đầu trên trần lẫn đầu phía nhân vật cùng một đoạn
    /// nên dây vẫn thẳng đứng (nếu chỉ dời đầu nhân vật thì dây bị xiên); dời dọc chỉ ở đầu nhân vật.
    pub(crate) fn apply_hanging(&self, mut line: SwingLine, dir: f64, geo: &Geo) -> SwingLine {
        if *self == WebAnchor::default() {
            return line;
        }
        let (dx, dy) = self.shift(dir, geo.pw, geo.ph);
        // kẹp dx để cả hai đầu cùng nằm trong work area mà vẫn cùng x
        let dx = clamp(dx, -line.pet_x.min(line.anchor_x), geo.width - line.pet_x.max(line.anchor_x));
        line.anchor_x += dx;
        line.pet_x += dx;
        line.pet_y = clamp(line.pet_y + dy, 0.0, geo.height);
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo() -> Geo {
        Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 800.0, pw: 100.0, ph: 100.0 }
    }

    fn line() -> SwingLine {
        SwingLine { anchor_x: 500.0, anchor_y: 0.0, pet_x: 500.0, pet_y: 300.0 }
    }

    #[test]
    fn dir_keeps_old_value_near_the_turning_point() {
        assert_eq!(next_swing_dir(0.0, 400.0), 1.0);
        assert_eq!(next_swing_dir(1.0, -400.0), -1.0);
        // gần đỉnh biên độ: chưa đủ nhanh thì giữ hướng cũ
        assert_eq!(next_swing_dir(1.0, -SWING_DIR_MIN_SPEED / 2.0), 1.0);
        assert_eq!(next_swing_dir(-1.0, 0.0), -1.0);
        assert_eq!(next_swing_dir(0.0, 0.0), 0.0);
        assert_eq!(next_swing_dir(1.0, f64::NAN), 1.0);
    }

    #[test]
    fn default_anchor_leaves_the_line_untouched() {
        let l = WebAnchor::default().apply(line(), -1.0, &geo());
        assert_eq!((l.pet_x, l.pet_y), (500.0, 300.0));
    }

    #[test]
    fn front_style_moves_the_same_way_in_both_directions() {
        let a = WebAnchor { x: 0.2, y: 0.1, forward: false };
        for dir in [1.0, -1.0] {
            let l = a.apply(line(), dir, &geo());
            assert!((l.pet_x - 520.0).abs() < 1e-9);
            assert!((l.pet_y - 290.0).abs() < 1e-9, "dọc dương = lên trên (y màn hình giảm)");
        }
    }

    #[test]
    fn side_style_mirrors_the_horizontal_shift_with_direction() {
        let a = WebAnchor { x: 0.2, y: 0.0, forward: true };
        assert!((a.apply(line(), 1.0, &geo()).pet_x - 520.0).abs() < 1e-9);
        assert!((a.apply(line(), -1.0, &geo()).pet_x - 480.0).abs() < 1e-9);
        // chưa biết hướng (0) thì coi như sang phải
        assert!((a.apply(line(), 0.0, &geo()).pet_x - 520.0).abs() < 1e-9);
    }

    #[test]
    fn hanging_line_stays_vertical_after_the_shift() {
        let mut l = line();
        l.anchor_x = 500.0; // dây thả thẳng: hai đầu cùng x
        for (a, dir) in [
            (WebAnchor { x: 0.2, y: 0.1, forward: false }, 1.0),
            (WebAnchor { x: 0.3, y: -0.2, forward: true }, -1.0),
            (WebAnchor { x: 9.0, y: 0.0, forward: false }, 1.0), // đòi ra ngoài màn hình
        ] {
            let r = a.apply_hanging(l, dir, &geo());
            assert_eq!(r.anchor_x, r.pet_x, "dây phải thẳng đứng: {a:?}");
            assert!(r.pet_x >= 0.0 && r.pet_x <= 1000.0);
        }
        let r = WebAnchor { x: 0.2, y: 0.1, forward: false }.apply_hanging(l, 1.0, &geo());
        assert!((r.pet_x - 520.0).abs() < 1e-9 && (r.pet_y - 290.0).abs() < 1e-9);
    }

    #[test]
    fn shifted_end_never_leaves_the_work_area() {
        let a = WebAnchor { x: 5.0, y: -9.0, forward: false };
        let l = a.apply(line(), 1.0, &geo());
        assert_eq!(l.pet_x, 1000.0);
        assert_eq!(l.pet_y, 800.0);
        let b = WebAnchor { x: -5.0, y: 9.0, forward: false };
        let l = b.apply(line(), 1.0, &geo());
        assert_eq!((l.pet_x, l.pet_y), (0.0, 0.0));
    }
}