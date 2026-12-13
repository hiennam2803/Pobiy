//! Nối kỹ năng Dịch chuyển vào mô phỏng: bắt đầu một lần dịch chuyển (`try_start_teleport`) và chạy từng pha
//! (`step_teleport`: mờ đi → nhảy → hiện lại → [nhảy tiếp | lơ lửng theo con trỏ | đáp xuống]).
//! Phần chọn điểm đến và dựng chớp sáng nằm ở `skills/teleport.rs` (thuần, có test riêng).

use crate::common::events::{FlashFrame, TickEvents};
use crate::sim::physics::Body;
use crate::sim::Sim;
use crate::skills::teleport::{
    flash_dots, pick_edge, pick_inside, top_left_for_center, Flash, TeleKind, TeleStage, Teleport, FADE_IN_MS,
    FLASH_LIFE_S, HOP_GAP_MS, IN_HOP_MS, IN_MS, OUT_MS,
};
use crate::skills::SpecialSkill;
use std::time::{Duration, Instant};

impl Sim {
    fn tele_roll(&mut self, pct: u8) -> bool {
        pct > 0 && self.rnd() * 100.0 < f64::from(pct.min(100))
    }

    /// Vị trí con trỏ nếu nó nằm trong màn hình (nơi nhân vật đặt TÂM của mình, giống Bay quanh chuột).
    fn tele_cursor_pos(&self) -> Option<(f64, f64)> {
        let g = self.geo?;
        let (x, y) = self.cursor.pos()?;
        (x.is_finite() && y.is_finite() && x >= g.left && x <= g.left + g.width && y >= g.top && y <= g.top + g.height).then_some((x, y))
    }

    /// Hết giờ nghỉ: thử bắt đầu một lần dịch chuyển. Mỗi kiểu có xác suất riêng, kiểu nào trúng trước thì làm
    /// (thứ tự: hoán đổi → tới con trỏ → liên hoàn → thường). Trả `true` nếu đã bắt đầu.
    pub(crate) fn try_start_teleport(&mut self, now: Instant) -> bool {
        if self.skill != SpecialSkill::Teleport || !self.body.settled || self.teleport.is_some() {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else { return false };
        let from = (self.body.x, self.body.y);
        let cursor = self.tele_cursor_pos();
        let min_d = 0.3 * (b.max_x - b.min_x).min((b.floor_y - b.min_y) * 2.0);

        if let Some(c) = cursor {
            if self.tele_swap_enabled && self.tele_roll(self.tele_swap_chance) {
                let to = top_left_for_center(&b, c, geo.pw, geo.ph);
                let old_center = (from.0 + geo.pw / 2.0, from.1 + geo.ph / 2.0);
                self.start_teleport(TeleKind::Swap, from, to, 0, Some(old_center), now);
                return true;
            }
            if self.tele_roll(self.tele_cursor_chance) {
                let to = top_left_for_center(&b, c, geo.pw, geo.ph);
                self.start_teleport(TeleKind::ToCursor, from, to, 0, None, now);
                return true;
            }
        }
        if self.tele_roll(self.tele_combo_chance) {
            let hops = self.tele_combo_hops.clamp(crate::common::config::TELE_COMBO_HOPS_MIN, crate::common::config::TELE_COMBO_HOPS_MAX);
            let to = self.tele_next_stop(&b, from, hops - 1, min_d);
            self.start_teleport(TeleKind::Combo, from, to, hops - 1, None, now);
            return true;
        }
        if self.tele_roll(self.tele_normal_chance) {
            let to = self.tele_next_stop(&b, from, 0, min_d);
            self.start_teleport(TeleKind::Normal, from, to, 0, None, now);
            return true;
        }
        false
    }

    /// Điểm đến kế tiếp: còn lần nhảy nữa (`hops_left > 0`) thì chỗ bất kỳ trong màn hình, lần cuối thì một điểm trên cạnh.
    fn tele_next_stop(&mut self, b: &crate::sim::physics::Bounds, from: (f64, f64), hops_left: u8, min_d: f64) -> (f64, f64) {
        // `rnd` cần &mut self nên rút trước các số ngẫu nhiên cần dùng rồi đưa qua closure
        let pool: Vec<f64> = (0..40).map(|_| self.rnd()).collect();
        let mut i = 0;
        let mut r = || {
            let v = pool[i % pool.len()];
            i += 1;
            v
        };
        if hops_left > 0 {
            pick_inside(b, from, min_d, &mut r)
        } else {
            let (x, y, _) = pick_edge(b, from, min_d, &mut r);
            (x, y)
        }
    }

    fn start_teleport(&mut self, kind: TeleKind, from: (f64, f64), to: (f64, f64), hops_left: u8, swap_cursor: Option<(f64, f64)>, now: Instant) {
        self.tele_flashes.clear();
        self.push_flash(from, Some(to), now);
        self.teleport = Some(Teleport {
            kind,
            stage: TeleStage::Out,
            stage_at: now,
            announce: true,
            from,
            to,
            hops_left,
            swap_cursor,
            hover_until: now,
            next_poll: now,
            hover_target: to,
            hover_pos: to,
        });
        self.active = true;
        self.walk_dir = 0.0;
        self.chase = None;
        self.platform = None;
    }

    /// Thêm một chớp sáng tại tâm cửa sổ pet đặt ở góc `at`; `to` = đầu kia của vệt sáng (chỉ có ở điểm xuất phát).
    fn push_flash(&mut self, at: (f64, f64), to: Option<(f64, f64)>, now: Instant) {
        if self.tele_flash_style == 0 {
            return;
        }
        let Some(g) = self.geo else { return };
        let center = |p: (f64, f64)| (p.0 + g.pw / 2.0, p.1 + g.ph / 2.0);
        let (x, y) = center(at);
        self.tele_flashes.push(Flash { x, y, start: now, to: to.map(center) });
    }

    /// Khung chớp sáng hiện tại (px vật lý trong lớp phủ); `None` khi tắt hiệu ứng hoặc hết chớp.
    fn flash_frame(&mut self, now: Instant) -> Option<FlashFrame> {
        self.tele_flashes.retain(|f| now.saturating_duration_since(f.start).as_secs_f64() < FLASH_LIFE_S);
        if self.tele_flashes.is_empty() {
            return None;
        }
        let g = self.geo?;
        let dots = flash_dots(&self.tele_flashes, now, self.tele_flash_style, g.pw);
        if dots.is_empty() {
            return None;
        }
        Some(FlashFrame {
            area: (g.left * g.scale, g.top * g.scale, g.width * g.scale, g.height * g.scale),
            dots: dots
                .into_iter()
                .map(|(x, y, r, a)| [((x - g.left) * g.scale) as f32, ((y - g.top) * g.scale) as f32, (r * g.scale) as f32, a as f32])
                .collect(),
            color: self.tele_flash_color,
        })
    }
}

/// Một tick của lần dịch chuyển đang diễn ra (đã `take` khỏi `Sim`; chưa xong thì đặt lại).
pub(crate) fn step_teleport(s: &mut Sim, mut t: Teleport, now: Instant, dt: f64, ev: &mut TickEvents) {
    let ms_since = |since: Instant| now.saturating_duration_since(since).as_millis() as u64;
    s.active = true;
    match t.stage {
        TeleStage::Out => {
            if std::mem::take(&mut t.announce) {
                ev.tele_phase = Some(("out", OUT_MS));
            }
            if ms_since(t.stage_at) >= OUT_MS {
                // nhảy: cửa sổ pet dời tới điểm đến lúc nhân vật đã mờ hẳn, rồi hiện lại
                s.body = Body::at(t.to.0, t.to.1, 0.0, 0.0);
                s.push_flash(t.to, None, now);
                if t.kind == TeleKind::Swap {
                    ev.cursor_set = t.swap_cursor; // con trỏ sang chỗ nhân vật vừa đứng
                }
                // báo mặt bám của điểm đến NGAY bây giờ (nhân vật đang ẩn) để giao diện xoay sẵn theo tường/trần/sàn:
                // hiện ra là đã đúng hướng, chỉ việc đáp xuống. Tới con trỏ thì lơ lửng nên giữ đứng thẳng.
                let landing = if t.kind == TeleKind::ToCursor || t.hops_left > 0 { None } else { s.surface_at(t.to.0, t.to.1) };
                ev.settled_surface = Some(landing.filter(|&sf| s.shown_surface(sf)).map(|sf| sf.as_str()));
                t.stage = TeleStage::In;
                t.stage_at = now;
                let hop_ms = if t.hops_left > 0 { IN_HOP_MS } else { IN_MS };
                ev.tele_phase = Some(("in", FADE_IN_MS.min(hop_ms)));
            }
        }
        TeleStage::In => {
            let hop_ms = if t.hops_left > 0 { IN_HOP_MS } else { IN_MS };
            if ms_since(t.stage_at) >= hop_ms {
                if t.hops_left > 0 {
                    t.hops_left -= 1;
                    let Some(b) = s.bounds() else {
                        s.teleport = None;
                        return;
                    };
                    let min_d = 0.3 * (b.max_x - b.min_x).min((b.floor_y - b.min_y) * 2.0);
                    t.from = t.to;
                    t.to = s.tele_next_stop(&b, t.from, t.hops_left, min_d);
                    s.push_flash(t.from, Some(t.to), now);
                    t.stage = TeleStage::Gap;
                    t.stage_at = now;
                } else {
                    finish_teleport(s, t, now, ev);
                    ev.flash = s.flash_frame(now);
                    return;
                }
            }
        }
        TeleStage::Gap => {
            if ms_since(t.stage_at) >= HOP_GAP_MS {
                t.stage = TeleStage::Out;
                t.stage_at = now;
                t.announce = true;
            }
        }
        TeleStage::Hover => {
            if now >= t.hover_until {
                // hết giờ lơ lửng: thả rơi như bình thường
                s.body = Body::at(t.hover_pos.0, t.hover_pos.1, 0.0, 0.0);
                s.active = true;
                s.schedule_rest(now);
                ev.recall_anim = Some("roll");
                ev.flash = s.flash_frame(now);
                return;
            }
            if now >= t.next_poll {
                t.next_poll = now + Duration::from_secs(u64::from(s.tele_poll_s.max(1)));
                if let (Some(c), Some(g), Some(b)) = (s.tele_cursor_pos(), s.geo, s.bounds()) {
                    t.hover_target = top_left_for_center(&b, c, g.pw, g.ph);
                }
            }
            // trượt mượt về vị trí con trỏ vừa lấy, kèm dao động nhẹ cho có cảm giác lơ lửng
            let k = 1.0 - (-5.0 * dt.max(0.0)).exp();
            t.hover_pos.0 += (t.hover_target.0 - t.hover_pos.0) * k;
            t.hover_pos.1 += (t.hover_target.1 - t.hover_pos.1) * k;
            let bob = (ms_since(t.stage_at) as f64 / 1000.0 * 5.0).sin() * 3.0;
            s.body = Body::at(t.hover_pos.0, t.hover_pos.1 + bob, 0.0, 0.0);
        }
    }
    ev.flash = s.flash_frame(now);
    s.teleport = Some(t);
}

/// Xong lần nhảy cuối: tới con trỏ thì chuyển sang lơ lửng, còn lại đáp xuống điểm đến (không đứng trên mặt nào thì rơi).
fn finish_teleport(s: &mut Sim, t: Teleport, now: Instant, ev: &mut TickEvents) {
    if t.kind == TeleKind::ToCursor {
        let mut t = t;
        t.stage = TeleStage::Hover;
        t.stage_at = now;
        t.hover_until = now + Duration::from_secs(u64::from(s.tele_hover_s.max(1)));
        t.next_poll = now + Duration::from_secs(u64::from(s.tele_poll_s.max(1)));
        t.hover_pos = t.to;
        t.hover_target = t.to;
        s.body = Body::at(t.to.0, t.to.1, 0.0, 0.0);
        ev.recall_anim = Some("fly"); // lơ lửng: dùng ảnh Bay (nếu có)
        s.teleport = Some(t);
        return;
    }
    let surface = s.place_at(t.to.0, t.to.1);
    s.schedule_rest(now);
    match surface {
        Some(sf) => ev.settled_surface = Some(Some(sf.as_str())),
        None => ev.recall_anim = Some("roll"), // đáp giữa không trung: rơi xuống
    }
}

#[cfg(test)]
mod tests;