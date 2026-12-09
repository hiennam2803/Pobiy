//! Khả năng nghịch ngợm: khi ứng dụng người dùng đang dùng được PHÓNG TO (không phải toàn màn hình F11/game),
//! nhân vật lao thật nhanh lên trần tới nút thu nhỏ (–) của nó rồi "bấm" — ứng dụng bị thu nhỏ xuống thanh tác vụ.
//! Chỉ là dấu trừ, không bao giờ đụng tới nút đóng (X). Bật/tắt và chỉnh xác suất ở Cài đặt → Hành vi.
//!
//! Chạy được trên Windows (nền tảng khác không có ứng dụng mục tiêu nên không bao giờ bắt đầu).
//! Nhân vật không điều khiển chuột thật: tới nơi thì yêu cầu hệ điều hành thu nhỏ cửa sổ đó (`ShowWindowAsync`).

use crate::common::config::*;
use crate::sim::cursor::{perimeter_len, perimeter_pos, project_on, signed_dist, walk_dir_for};
use crate::sim::geometry::Geo;
use crate::sim::physics::{clamp, Bounds, Surface};
use crate::sim::window_scan;
use crate::sim::Sim;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MinPhase {
    /// Đang chạy tới nút.
    Run,
    /// Đã tới nơi, đang "bấm" (đứng yên trên nút) tới lúc `until` thì thu nhỏ cửa sổ.
    Press { until: Instant },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MinHunt {
    /// Cửa sổ mục tiêu và tâm nút thu nhỏ của nó (logical px, cùng hệ với `Body`).
    pub(crate) hwnd: isize,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) deadline: Instant,
    pub(crate) next_check: Instant,
    pub(crate) phase: MinPhase,
}

impl Sim {
    /// Kế hoạch tới nút: (chiều ±1 trên chu vi, quãng còn lại). Pet phải đứng trên TRẦN, ngay dưới nút.
    fn minimize_plan(&self, geo: &Geo, b: &Bounds, button_x: f64) -> Option<(f64, f64)> {
        let len = perimeter_len(b);
        if len < 1.0 {
            return None;
        }
        let tx = clamp(button_x - geo.pw / 2.0, b.min_x, b.max_x);
        let (px, py) = project_on(Surface::Ceiling, tx, b.min_y, b);
        let here = self.body.surface.unwrap_or(Surface::Floor);
        let d = signed_dist(
            perimeter_pos(here, self.body.x, self.body.y, b),
            perimeter_pos(Surface::Ceiling, px, py, b),
            len,
        );
        Some((if d < 0.0 { -1.0 } else { 1.0 }, d.abs()))
    }

    /// Hết giờ nghỉ: nếu bật và có ứng dụng đang phóng to thì có xác suất lao tới nút thu nhỏ của nó.
    /// `true` nếu đã bắt đầu (cần phát anim đi bộ).
    pub(crate) fn try_start_minimize(&mut self, now: Instant) -> bool {
        if !self.minimize_enabled || self.platform.is_some() || !self.body.settled {
            return false;
        }
        if self.min_cooldown_until.is_some_and(|t| now < t) {
            return false;
        }
        if self.rnd() * 100.0 >= f64::from(self.minimize_chance) {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else {
            return false;
        };
        let Some(target) = window_scan::minimize_target(geo.scale) else {
            return false;
        };
        // nút phải nằm trong vùng làm việc của pet (ví dụ ứng dụng ở màn hình thứ hai thì bỏ qua)
        if target.x < b.min_x || target.x > b.max_x + geo.pw || target.y > b.min_y + geo.ph {
            return false;
        }
        self.start_minimize(now, target.hwnd, target.x, target.y)
    }

    fn start_minimize(&mut self, now: Instant, hwnd: isize, x: f64, y: f64) -> bool {
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else {
            return false;
        };
        let Some((dir, _)) = self.minimize_plan(&geo, &b, x) else {
            return false;
        };
        let deadline = now + Duration::from_secs_f64(MINIMIZE_MAX_RUN_S);
        self.min_hunt = Some(MinHunt {
            hwnd,
            x,
            y,
            deadline,
            next_check: now + Duration::from_millis(MINIMIZE_CHECK_MS),
            phase: MinPhase::Run,
        });
        self.walk_dir = walk_dir_for(self.body.surface.unwrap_or(Surface::Floor), dir);
        self.walk_speed_mult = MINIMIZE_RUN_SPEED;
        self.active = true;
        self.last_tick = now;
        self.next_change = deadline;
        true
    }

    /// Bỏ dở (bị chạm, ngủ, rơi, tắt tính năng...). Không đặt thời gian nghỉ; chỗ gọi lo việc đó nếu cần.
    pub(crate) fn cancel_minimize(&mut self) {
        if self.min_hunt.take().is_some() {
            self.walk_speed_mult = 1.0;
        }
    }

    fn end_minimize(&mut self, now: Instant, pressed: bool) -> Option<&'static str> {
        self.cancel_minimize();
        self.walk_speed_mult = 1.0;
        self.walk_dir = 0.0;
        self.active = false;
        let rest = if pressed {
            Duration::from_secs(u64::from(self.minimize_cd_s.min(MINIMIZE_CD_S_MAX)))
        } else {
            Duration::from_secs_f64(MINIMIZE_ABORT_COOLDOWN_S)
        };
        self.min_cooldown_until = Some(now + rest);
        self.schedule_rest(now);
        Some("idle")
    }

    /// Mỗi tick khi đang lao tới nút / đang bấm. Trả về anim cần đổi:
    /// "press" khi vừa tới nơi (runner phát ảnh bấm), "idle" khi kết thúc.
    pub(crate) fn minimize_tick(&mut self, now: Instant) -> Option<&'static str> {
        let h = self.min_hunt?;
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else {
            return self.end_minimize(now, false);
        };
        if !self.minimize_enabled
            || self.platform.is_some()
            || self.swing.is_some()
            || self.ceiling_web.is_some()
            || now >= h.deadline
        {
            return self.end_minimize(now, false);
        }
        match h.phase {
            MinPhase::Press { until } => {
                if now >= until {
                    window_scan::minimize(h.hwnd); // "bấm" xong: ứng dụng thu nhỏ xuống thanh tác vụ
                    return self.end_minimize(now, true);
                }
                None
            }
            MinPhase::Run => {
                let mut h = h;
                if now >= h.next_check {
                    // cửa sổ còn là ứng dụng phóng to ở tiền cảnh không? nút còn ở chỗ cũ không?
                    match window_scan::minimize_target(geo.scale) {
                        Some(t) if t.hwnd == h.hwnd => {
                            h.x = t.x;
                            h.y = t.y;
                        }
                        _ => return self.end_minimize(now, false),
                    }
                    h.next_check = now + Duration::from_millis(MINIMIZE_CHECK_MS);
                }
                let Some((dir, dist)) = self.minimize_plan(&geo, &b, h.x) else {
                    return self.end_minimize(now, false);
                };
                if dist <= MINIMIZE_ARRIVE_PX && self.body.surface == Some(Surface::Ceiling) {
                    self.walk_dir = 0.0;
                    self.walk_speed_mult = 1.0;
                    self.active = false;
                    let until = now + Duration::from_millis(MINIMIZE_PRESS_MS);
                    self.min_hunt = Some(MinHunt { phase: MinPhase::Press { until }, ..h });
                    return Some("press");
                }
                self.min_hunt = Some(h);
                self.walk_dir = walk_dir_for(self.body.surface.unwrap_or(Surface::Floor), dir);
                self.walk_speed_mult = MINIMIZE_RUN_SPEED;
                None
            }
        }
    }

    /// Runner phát ảnh "bấm" dài `ms` (nếu dài hơn thời gian bấm tối thiểu thì kéo dài để ảnh chạy trọn vòng).
    pub(crate) fn extend_press(&mut self, now: Instant, ms: u64) {
        if let Some(h) = self.min_hunt.as_mut() {
            if let MinPhase::Press { until } = h.phase {
                let want = now + Duration::from_millis(ms);
                if want > until {
                    h.phase = MinPhase::Press { until: want };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::events::TickEvents;
    use crate::sim::physics::Body;
    use crate::skills::walk::step_walk;

    fn geo() -> Geo {
        Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 }
    }

    fn sim_on_floor(x: f64) -> (Sim, Instant) {
        let mut s = Sim::new(7);
        s.geo = Some(geo());
        s.body = Body { x, y: 560.0, vx: 0.0, vy: 0.0, settled: true, surface: Some(Surface::Floor) };
        s.sleep_enabled = false;
        s.night_sleep = false;
        s.minimize_enabled = true;
        s.minimize_chance = 100;
        (s, Instant::now())
    }

    #[test]
    fn plan_aims_for_the_ceiling_under_the_button() {
        let (s, _) = sim_on_floor(480.0);
        let g = geo();
        let b = s.bounds().unwrap();
        let (dir, dist) = s.minimize_plan(&g, &b, 900.0).unwrap();
        assert!(dist > 100.0);
        assert!(dir == 1.0 || dir == -1.0);
        // đã đứng trên trần ngay dưới nút thì quãng ≈ 0
        let mut t = s;
        t.body = Body { x: 880.0, y: b.min_y, vx: 0.0, vy: 0.0, settled: true, surface: Some(Surface::Ceiling) };
        let (_, d) = t.minimize_plan(&g, &b, 900.0).unwrap();
        assert!(d <= MINIMIZE_ARRIVE_PX, "d = {d}");
    }

    #[test]
    fn nothing_starts_when_disabled_or_on_cooldown() {
        let (mut s, now) = sim_on_floor(480.0);
        s.minimize_enabled = false;
        assert!(!s.try_start_minimize(now));
        s.minimize_enabled = true;
        s.min_cooldown_until = Some(now + Duration::from_secs(60));
        assert!(!s.try_start_minimize(now));
        assert!(s.min_hunt.is_none());
    }

    #[test]
    fn runs_to_the_button_presses_then_ends_with_a_cooldown() {
        let (mut s, t0) = sim_on_floor(480.0);
        let g = geo();
        let b = s.bounds().unwrap();
        assert!(s.start_minimize(t0, 12345, 900.0, 16.0));
        assert_eq!(s.walk_speed_mult, MINIMIZE_RUN_SPEED);
        let mut now = t0;
        let dt = 1.0 / 30.0;
        let mut pressed_at = None;
        let mut ended = false;
        for _ in 0..(40 * 30) {
            now += Duration::from_secs_f64(dt);
            // `minimize_target` luôn None ngoài Windows (và với hwnd giả); chặn kiểm tra lại cửa sổ để test thuần logic
            if let Some(h) = s.min_hunt.as_mut() {
                h.next_check = now + Duration::from_secs(60);
            }
            let anim = s.minimize_tick(now);
            if anim == Some("press") && pressed_at.is_none() {
                pressed_at = Some(now);
                assert_eq!(s.body.surface, Some(Surface::Ceiling));
                assert!((s.body.x + 20.0 - 900.0).abs() <= MINIMIZE_ARRIVE_PX + 20.0, "x = {}", s.body.x);
            }
            if anim == Some("idle") {
                ended = true;
                break;
            }
            if s.walk_dir != 0.0 && s.body.settled {
                let mut ev = TickEvents::default();
                step_walk(&mut s, &g, &b, dt, &mut ev);
            }
        }
        assert!(pressed_at.is_some(), "phải tới nút và bấm");
        assert!(ended, "bấm xong phải kết thúc");
        assert!(now >= pressed_at.unwrap() + Duration::from_millis(MINIMIZE_PRESS_MS));
        assert!(s.min_hunt.is_none());
        assert_eq!(s.walk_speed_mult, 1.0);
        assert!(s.min_cooldown_until.is_some_and(|t| t > now), "phải nghỉ sau khi bấm");
    }

    #[test]
    fn cooldown_after_pressing_is_exactly_the_configured_seconds() {
        let (mut s, t0) = sim_on_floor(480.0);
        s.minimize_cd_s = 90;
        assert!(s.start_minimize(t0, 1, 900.0, 16.0));
        s.min_hunt = s.min_hunt.map(|h| MinHunt { phase: MinPhase::Press { until: t0 }, ..h });
        assert_eq!(s.minimize_tick(t0), Some("idle"));
        assert_eq!(s.min_cooldown_until, Some(t0 + Duration::from_secs(90)), "cố định, không random");
        // 0 giây = không hồi (chỉ còn tỉ lệ quyết định)
        s.minimize_cd_s = 0;
        s.min_cooldown_until = None;
        assert!(s.start_minimize(t0, 1, 900.0, 16.0));
        s.min_hunt = s.min_hunt.map(|h| MinHunt { phase: MinPhase::Press { until: t0 }, ..h });
        s.minimize_tick(t0);
        assert_eq!(s.min_cooldown_until, Some(t0));
        assert!(!s.min_cooldown_until.is_some_and(|t| t0 < t), "không còn hồi");
    }

    #[test]
    fn touch_cancels_the_run_and_restores_normal_speed() {
        let (mut s, t0) = sim_on_floor(480.0);
        assert!(s.start_minimize(t0, 1, 900.0, 16.0));
        s.note_user_touch(t0 + Duration::from_millis(100));
        assert!(s.min_hunt.is_none());
        assert_eq!(s.walk_speed_mult, 1.0);
    }

    #[test]
    fn lost_target_window_aborts_with_a_short_cooldown() {
        let (mut s, t0) = sim_on_floor(480.0);
        assert!(s.start_minimize(t0, 1, 900.0, 16.0));
        // tới lần kiểm tra lại: ngoài Windows (hoặc cửa sổ giả) không còn mục tiêu → bỏ dở, không bấm
        let later = t0 + Duration::from_millis(MINIMIZE_CHECK_MS + 10);
        assert_eq!(s.minimize_tick(later), Some("idle"));
        assert!(s.min_hunt.is_none());
        assert!(s.min_cooldown_until.is_some());
    }

    #[test]
    fn press_can_be_extended_by_a_longer_animation() {
        let (mut s, t0) = sim_on_floor(480.0);
        assert!(s.start_minimize(t0, 1, 900.0, 16.0));
        s.min_hunt = s.min_hunt.map(|h| MinHunt { phase: MinPhase::Press { until: t0 + Duration::from_millis(700) }, ..h });
        s.extend_press(t0, 1500);
        match s.min_hunt.unwrap().phase {
            MinPhase::Press { until } => assert_eq!(until, t0 + Duration::from_millis(1500)),
            MinPhase::Run => panic!("phải ở pha bấm"),
        }
        s.extend_press(t0, 300); // ngắn hơn thì giữ nguyên
        match s.min_hunt.unwrap().phase {
            MinPhase::Press { until } => assert_eq!(until, t0 + Duration::from_millis(1500)),
            MinPhase::Run => panic!("phải ở pha bấm"),
        }
    }
}