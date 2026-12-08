//! Thả dây từ trần: pet tụt xuống theo sợi tơ, treo lơ lửng rồi leo lại (hoặc đứt dây).

use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::geometry::Geo;
use crate::sim::physics::Surface;
use crate::sim::Sim;
use crate::skills::swing::wall::SwingLine;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) struct CeilingWeb {
    pub(crate) anchor_x: f64,
    pub(crate) anchor_y: f64,
    pub(crate) x: f64,
    pub(crate) top_y: f64,
    pub(crate) bottom_y: f64,
    pub(crate) started_at: Instant,
    pub(crate) travel_time: Duration,
    pub(crate) hang_time: Duration,
    pub(crate) breaks: bool,
    /// Hướng nhìn lúc thả dây (±1, theo màn hình): hướng nhân vật đang nhìn trên trần trước đó. Dây rơi thẳng đứng nên không có hướng riêng.
    pub(crate) dir: f64,
}

/// Độ dài thả dây ngẫu nhiên: tối đa 1/3 chiều cao màn hình (và không vượt quá sàn),
/// tối thiểu `CEILING_DROP_MIN_FRACTION` chiều cao màn hình.
fn random_drop(rnd: f64, screen_height: f64, room_to_floor: f64) -> f64 {
    let max_drop = (screen_height * CEILING_DROP_MAX_FRACTION).min(room_to_floor.max(0.0));
    let min_drop = (screen_height * CEILING_DROP_MIN_FRACTION).min(max_drop);
    min_drop + rnd * (max_drop - min_drop)
}

impl Sim {
    pub(crate) fn try_start_ceiling_web(&mut self, now: Instant) -> bool {
        if self.body.surface != Some(Surface::Ceiling) {
            return false;
        }
        let (Some(geo), Some(bounds)) = (self.geo, self.bounds()) else {
            return false;
        };

        let travel_time = self.rand_dur(1.0, 2.0);
        let hang_time = self.rand_dur(4.0, 10.0);
        let breaks = self.rnd() * 100.0 < f64::from(self.ceiling_web_break_chance);
        let top_y = bounds.min_y;
        let r = self.rnd();
        let drop = random_drop(r, geo.height, bounds.floor_y - top_y);
        let bottom_y = top_y + drop;
        self.ceiling_web = Some(CeilingWeb {
            anchor_x: self.body.x + geo.pw / 2.0,
            anchor_y: top_y,
            x: self.body.x,
            top_y,
            bottom_y,
            started_at: now,
            travel_time,
            hang_time,
            breaks,
            // trên trần sprite xoay 180° nên hướng nhìn theo hệ trục sprite ngược với hướng trên màn hình
            dir: if self.facing_sent > 0.0 { -1.0 } else { 1.0 },
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.swing_dir_sent = 0.0;
        self.active = true;
        self.last_tick = now;
        true
    }
}

/// Một tick của pha thả dây (đã `take()` web ra khỏi `Sim`; đặt lại nếu chưa xong).
pub(crate) fn step_ceiling_web(
    s: &mut Sim,
    web: CeilingWeb,
    geo: &Geo,
    now: Instant,
    ev: &mut TickEvents,
) {
    let elapsed = now.duration_since(web.started_at).as_secs_f64();
    let travel = web.travel_time.as_secs_f64().max(0.001);
    let hang_end = travel + web.hang_time.as_secs_f64();
    let total = if web.breaks { hang_end } else { hang_end + travel };
    let smooth = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let y = if elapsed < travel {
        web.top_y + (web.bottom_y - web.top_y) * smooth(elapsed / travel)
    } else if elapsed < hang_end || web.breaks {
        web.bottom_y
    } else {
        web.bottom_y + (web.top_y - web.bottom_y) * smooth((elapsed - hang_end) / travel)
    };

    s.body.x = web.x;
    s.body.y = y;
    s.body.vx = 0.0;
    s.body.vy = 0.0;
    s.body.settled = false;
    ev.swing_hanging = true;
    if s.swing_dir_sent == 0.0 {
        s.note_swing_dir(web.dir * SWING_DIR_MIN_SPEED, ev); // chỉ lần đầu: báo hướng nhìn lúc thả dây
    } else {
        s.note_swing_dir(0.0, ev);
    }
    ev.swing_line = Some(SwingLine {
        anchor_x: web.anchor_x - geo.left,
        anchor_y: web.anchor_y - geo.top,
        pet_x: web.anchor_x - geo.left,
        pet_y: y + geo.ph * 0.43 - geo.top,
    });

    if elapsed >= total {
        if web.breaks {
            s.body.surface = None;
            s.body.settled = false;
            s.body.vx = 0.0;
            s.body.vy = 0.0;
            ev.ceiling_web_broken = true;
            ev.ceiling_web_break_anim = Some(if s.rnd() < 0.5 { "puzzled" } else { "angry" });
        } else {
            s.body.y = web.top_y;
            s.body.settled = true;
            s.body.surface = Some(Surface::Ceiling);
            s.active = false;
            s.schedule_rest(now);
            ev.ceiling_web_finished = true;
            ev.settled_surface = Some(Some(Surface::Ceiling.as_str()));
        }
    } else {
        s.ceiling_web = Some(web);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_never_exceeds_one_third_of_screen() {
        let screen = 900.0;
        for i in 0..=100 {
            let d = random_drop(i as f64 / 100.0, screen, 10_000.0);
            assert!(d <= screen / 3.0 + 1e-9, "drop {d} vượt 1/3 màn hình");
            assert!(d >= screen * CEILING_DROP_MIN_FRACTION - 1e-9);
        }
        // rnd = 1.0 chạm đúng mức tối đa
        assert!((random_drop(1.0, screen, 10_000.0) - screen / 3.0).abs() < 1e-9);
    }

    #[test]
    fn drop_is_limited_by_room_to_floor() {
        // vùng hoạt động thấp hơn 1/3 màn hình → không được thả quá sàn
        assert!(random_drop(1.0, 900.0, 120.0) <= 120.0);
        assert_eq!(random_drop(0.5, 900.0, 0.0), 0.0);
        assert_eq!(random_drop(0.5, 900.0, -5.0), 0.0);
    }
}