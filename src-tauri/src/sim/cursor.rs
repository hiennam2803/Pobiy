//! Con trỏ chuột: theo dõi vị trí/tốc độ, chạy lại gần con trỏ đang đứng yên (dọc viền màn hình),
//! giật mình, và tơ kéo con trỏ (bắn tơ dính con trỏ rồi kéo từ từ; bị giật mạnh thì tơ đứt và pet bị quăng theo quán tính).
//!
//! Pet bò trên 4 mặt (sàn, tường phải, trần, tường trái) nên mọi thứ tính trên "chu vi" của vùng đi
//! lại: vị trí trên viền là một số `p` chạy theo chiều sàn → tường phải → trần → tường trái. Đuổi theo
//! = chọn mặt gần con trỏ nhất, lấy điểm chiếu của con trỏ lên mặt đó, rồi bò theo hướng ngắn nhất
//! quanh chu vi (vòng qua góc có sẵn trong `advance_walk`). Phần thuần (không đụng cửa sổ) có test.

use crate::common::config::*;
use crate::common::events::TickEvents;
use crate::sim::geometry::Geo;
use crate::sim::physics::{clamp, limit_speed, Body, Bounds, Surface};
use crate::sim::sleep::SleepStage;
use crate::sim::Sim;
use crate::skills::swing::wall::SwingLine;
use crate::skills::SpecialSkill;
use std::time::{Duration, Instant};

// ---------------- Theo dõi con trỏ ----------------
/// Vị trí (logical px) và tốc độ làm mượt của con trỏ, từ các mẫu đọc mỗi `CURSOR_POLL`.
#[derive(Default)]
pub(crate) struct CursorTrack {
    last: Option<(Instant, f64, f64)>,
    vx: f64,
    vy: f64,
    moved_at: Option<Instant>,
    /// Điểm mốc "đứng yên": con trỏ lệch khỏi đây ≥ `CURSOR_STILL_PX` thì mốc dời tới vị trí mới.
    anchor: Option<(Instant, f64, f64)>,
}

impl CursorTrack {
    pub(crate) fn note(&mut self, now: Instant, x: f64, y: f64) {
        if let Some((t, lx, ly)) = self.last {
            let dt = now.saturating_duration_since(t).as_secs_f64();
            if dt < 0.01 {
                return; // quá sát mẫu trước, chia cho dt nhỏ sẽ ra tốc độ ảo
            }
            let (dx, dy) = (x - lx, y - ly);
            if dt > 0.5 {
                // mẫu cũ đã lâu (ví dụ vừa ngưng đọc lúc pet ngủ): không suy ra được tốc độ
                self.vx = 0.0;
                self.vy = 0.0;
            } else {
                self.vx = 0.5 * self.vx + 0.5 * dx / dt;
                self.vy = 0.5 * self.vy + 0.5 * dy / dt;
            }
            if dx.hypot(dy) >= 2.0 {
                self.moved_at = Some(now);
            }
        }
        match self.anchor {
            Some((_, ax, ay)) if (x - ax).hypot(y - ay) < CURSOR_STILL_PX => {}
            _ => self.anchor = Some((now, x, y)),
        }
        self.last = Some((now, x, y));
    }

    /// Con trỏ đã đứng yên (không lệch khỏi một điểm quá `CURSOR_STILL_PX`) được bao nhiêu giây.
    pub(crate) fn still_for(&self, now: Instant) -> f64 {
        self.anchor.map_or(0.0, |(t, _, _)| now.saturating_duration_since(t).as_secs_f64())
    }

    pub(crate) fn pos(&self) -> Option<(f64, f64)> {
        self.last.map(|(_, x, y)| (x, y))
    }

    pub(crate) fn velocity(&self) -> (f64, f64) {
        (self.vx, self.vy)
    }

    pub(crate) fn speed(&self) -> f64 {
        self.vx.hypot(self.vy)
    }

    /// Con trỏ có dời đáng kể trong `secs` giây gần nhất không.
    pub(crate) fn moved_within(&self, now: Instant, secs: f64) -> bool {
        self.moved_at
            .is_some_and(|t| now.saturating_duration_since(t).as_secs_f64() <= secs)
    }
}

// ---------------- Hình học trên chu vi ----------------
pub(crate) fn perimeter_len(b: &Bounds) -> f64 {
    2.0 * ((b.max_x - b.min_x) + (b.floor_y - b.min_y))
}

/// Vị trí `p` trên chu vi của điểm (x, y) (toạ độ góc trên-trái của cửa sổ pet) đang bám `surface`.
/// Chiều tăng: đi sang phải trên sàn → đi lên trên tường phải → đi sang trái trên trần → đi xuống tường trái.
pub(crate) fn perimeter_pos(surface: Surface, x: f64, y: f64, b: &Bounds) -> f64 {
    let (w, h) = (b.max_x - b.min_x, b.floor_y - b.min_y);
    match surface {
        Surface::Floor => x - b.min_x,
        Surface::Right => w + (b.floor_y - y),
        Surface::Ceiling => w + h + (b.max_x - x),
        Surface::Left => 2.0 * w + h + (y - b.min_y),
    }
}

/// `walk_dir` (±1 dọc theo mặt) tương ứng với chiều `dir_p` (±1) trên chu vi.
pub(crate) fn walk_dir_for(surface: Surface, dir_p: f64) -> f64 {
    match surface {
        Surface::Floor | Surface::Left => dir_p,
        Surface::Right | Surface::Ceiling => -dir_p,
    }
}

/// Khoảng cách có dấu ngắn nhất trên vòng chu vi từ `a` đến `b` (dương = đi theo chiều tăng `p`).
pub(crate) fn signed_dist(a: f64, b: f64, len: f64) -> f64 {
    let mut d = (b - a) % len;
    if d > len / 2.0 {
        d -= len;
    } else if d < -len / 2.0 {
        d += len;
    }
    d
}

/// Mặt gần điểm (tx, ty) nhất. Đang đuổi một mặt (`prev`) thì chỉ đổi khi mặt khác gần hơn
/// ít nhất `CHASE_SURFACE_HYSTERESIS_PX`, tránh đổi qua đổi lại khi con trỏ nằm giữa hai cạnh.
pub(crate) fn nearest_surface(tx: f64, ty: f64, b: &Bounds, prev: Option<Surface>) -> Surface {
    let cands = [
        (Surface::Floor, b.floor_y - ty),
        (Surface::Right, b.max_x - tx),
        (Surface::Ceiling, ty - b.min_y),
        (Surface::Left, tx - b.min_x),
    ];
    let mut best = cands[0];
    for c in cands {
        if c.1 < best.1 {
            best = c;
        }
    }
    if let Some(p) = prev {
        if let Some(cur) = cands.iter().find(|c| c.0 == p) {
            if cur.1 <= best.1 + CHASE_SURFACE_HYSTERESIS_PX {
                return p;
            }
        }
    }
    best.0
}

/// Điểm chiếu của (tx, ty) lên `surface`, ở toạ độ góc trên-trái của cửa sổ pet.
pub(crate) fn project_on(surface: Surface, tx: f64, ty: f64, b: &Bounds) -> (f64, f64) {
    match surface {
        Surface::Floor => (tx, b.floor_y),
        Surface::Ceiling => (tx, b.min_y),
        Surface::Left => (b.min_x, ty),
        Surface::Right => (b.max_x, ty),
    }
}

/// Con trỏ (cx, cy) có nằm trong vùng giữa màn hình rộng `pct`% × cao `pct`% không (căn giữa).
/// Chỉ khi nằm trong vùng này pet mới chạy lại gần và kéo con trỏ.
pub(crate) fn in_cursor_zone(geo: &Geo, pct: u8, cx: f64, cy: f64) -> bool {
    let f = f64::from(pct.clamp(CURSOR_ZONE_PCT_MIN, 100)) / 100.0;
    let (mx, my) = (geo.width * (1.0 - f) / 2.0, geo.height * (1.0 - f) / 2.0);
    cx >= geo.left + mx && cx <= geo.left + geo.width - mx && cy >= geo.top + my && cy <= geo.top + geo.height - my
}

/// Con trỏ có đang lao về phía pet đủ nhanh và đủ gần để pet giật mình không.
/// `v` = vận tốc con trỏ (px/s), `cursor` và `pet` = vị trí con trỏ và tâm pet.
pub(crate) fn startle_hit(v: (f64, f64), cursor: (f64, f64), pet: (f64, f64)) -> bool {
    let speed = v.0.hypot(v.1);
    if speed < STARTLE_SPEED {
        return false;
    }
    let (dx, dy) = (pet.0 - cursor.0, pet.1 - cursor.1);
    let d = dx.hypot(dy);
    if d > STARTLE_RADIUS {
        return false;
    }
    if d < 1.0 {
        return true; // chuột nhanh đã đè lên pet
    }
    (v.0 * dx + v.1 * dy) / (speed * d) >= STARTLE_MIN_COS
}

// ---------------- Trạng thái đuổi / kéo ----------------
#[derive(Clone, Copy)]
pub(crate) struct Chase {
    pub(crate) deadline: Instant,
    /// Mặt đang đuổi (để so với mặt gần nhất khi tính độ trễ).
    pub(crate) target: Surface,
}

/// Một lần tơ kéo con trỏ về phía pet.
#[derive(Clone, Copy)]
pub(crate) struct Pull {
    start: Instant,
    from: (f64, f64),
    /// Vị trí con trỏ mình vừa đặt (và lúc đặt): lệch xa khỏi đó nhanh = bị giật.
    last_set: (f64, f64),
    last_set_at: Instant,
    /// Vị trí "ảo" (số lẻ) của con trỏ do mình tính; không đọc ngược từ hệ điều hành (đã làm tròn px)
    /// nên không bị kẹt hay nhảy. Chỉ dời theo tay người dùng khi họ nhích chuột.
    pos: (f64, f64),
    /// Vận tốc (px/s, làm mượt) của tay người dùng, để quăng pet khi giật đứt tơ.
    vel: (f64, f64),
    /// Tốc độ chạy đều (px/s) của lần kéo này = quãng / thời gian kéo, nên quãng ngắn cũng kéo đủ lâu.
    speed: f64,
    /// Tổng thời gian kéo (giây), tính từ quãng đường lúc bắt đầu.
    secs: f64,
}

impl Sim {
    /// Có cần đọc vị trí con trỏ trong vòng lặp này không (tắt hết hoặc pet ngủ/ẩn/bị cầm thì không đọc).
    pub(crate) fn wants_cursor(&self) -> bool {
        let cursor_orbit = (self.skill == SpecialSkill::Fly && self.fly_cursor_orbit_chance > 0)
            || self.flight.map_or(false, |flight| flight.style == crate::skills::fly::FlyStyle::CursorOrbit);
        (self.chase_enabled || self.startle_enabled || self.greet_enabled || cursor_orbit)
            && !self.paused
            && !self.auto_paused
            && !self.dragging
            && self.sleep_stage == SleepStage::Awake
    }

    pub(crate) fn note_cursor(&mut self, now: Instant, x: f64, y: f64) {
        self.cursor.note(now, x, y);
        self.note_dwell(now, x, y);
    }

    /// Con trỏ nằm trong vùng quanh nhân vật và đứng yên liên tục `DWELL_GREET_S` giây (rung tay nhẹ vẫn tính là yên)
    /// thì hẹn một lời chào. Mỗi lần vào vùng chỉ chào tối đa một lần; ra khỏi vùng mới được chào lại.
    fn note_dwell(&mut self, now: Instant, x: f64, y: f64) {
        let Some(geo) = self.geo else { return };
        let m = (geo.pw.min(geo.ph) * DWELL_MARGIN_FRAC).max(DWELL_MARGIN_MIN_PX);
        let inside = x >= self.body.x - m && x <= self.body.x + geo.pw + m && y >= self.body.y - m && y <= self.body.y + geo.ph + m;
        if !self.greet_enabled || !inside {
            self.dwell_since = None;
            self.dwell_last = None;
            self.dwell_anchor = None;
            self.dwell_fired = false;
            return;
        }
        // mẫu bị đứt quãng (đang cầm pet, ngủ...): tính lại từ đầu
        if self.dwell_last.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(400)) {
            self.dwell_since = None;
        }
        self.dwell_last = Some(now);
        // phải đứng yên: cử động quá `DWELL_STILL_PX` thì dời mốc và đếm lại 3 giây
        let moved = self.dwell_anchor.map_or(true, |(ax, ay)| (x - ax).hypot(y - ay) > DWELL_STILL_PX);
        if moved {
            self.dwell_anchor = Some((x, y));
            self.dwell_since = None;
        }
        if self.dwell_fired {
            return;
        }
        let since = *self.dwell_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= Duration::from_secs(DWELL_GREET_S) {
            self.dwell_since = None;
            self.dwell_fired = true;
            self.dwell_pending = true;
        }
    }

    /// Người dùng đã để chuột gần đủ lâu và nhân vật rảnh để chào (không đang nghỉ giữa các phản ứng,
    /// ngủ, bị cầm, đu tơ...)? Dùng một lần cho mỗi lượt. Chia sẻ thời gian nghỉ với các phản ứng khác.
    pub(crate) fn dwell_due(&mut self, now: Instant) -> bool {
        if !std::mem::take(&mut self.dwell_pending) {
            return false;
        }
        if !self.greet_enabled
            || self.dragging
            || !self.body.settled
            || self.swing.is_some()
            || self.ceiling_web.is_some()
            || self.pull.is_some()
            || self.sleep_stage != SleepStage::Awake
            || !self.reaction_ready(now)
        {
            return false;
        }
        // Tạm tính nghỉ ngay; runner đặt lại theo thời lượng GIF chào thật (`play_greet`).
        self.start_reaction_cooldown(now, 0);
        self.chase = None;
        self.walk_dir = 0.0;
        self.active = false;
        self.schedule_rest(now);
        true
    }

    fn pet_center(&self, geo: &Geo) -> (f64, f64) {
        (self.body.x + geo.pw / 2.0, self.body.y + geo.ph / 2.0)
    }

    fn stop_dist(geo: &Geo) -> f64 {
        (geo.pw * CHASE_STOP_FACTOR).max(CHASE_STOP_MIN_PX)
    }

    /// Kế hoạch đuổi: (mặt cần tới, chiều ±1 trên chu vi, quãng còn lại). `None` nếu không có
    /// con trỏ hợp lệ (chưa đọc được hoặc nằm ngoài vùng làm việc, ví dụ màn hình thứ hai).
    fn chase_plan(&self, geo: &Geo, b: &Bounds, prev: Option<Surface>) -> Option<(Surface, f64, f64)> {
        let (cx, cy) = self.cursor.pos()?;
        if cx < geo.left || cx > geo.left + geo.width || cy < geo.top || cy > geo.top + geo.height {
            return None;
        }
        if !in_cursor_zone(geo, self.cursor_zone_pct, cx, cy) {
            return None; // con trỏ ngoài vùng giữa màn hình: không chạy lại gần (đang chạy thì bỏ cuộc)
        }
        let tx = clamp(cx - geo.pw / 2.0, b.min_x, b.max_x);
        let ty = clamp(cy - geo.ph / 2.0, b.min_y, b.floor_y);
        let target = nearest_surface(tx, ty, b, prev);
        let (px, py) = project_on(target, tx, ty, b);
        let len = perimeter_len(b);
        if len < 1.0 {
            return None;
        }
        let here = self.body.surface.unwrap_or(Surface::Floor);
        let d = signed_dist(
            perimeter_pos(here, self.body.x, self.body.y, b),
            perimeter_pos(target, px, py, b),
            len,
        );
        Some((target, if d < 0.0 { -1.0 } else { 1.0 }, d.abs()))
    }

    /// Hết giờ nghỉ: nếu con trỏ đã đứng yên đủ lâu thì có xác suất chạy lại gần. `true` nếu đã bắt đầu (cần phát anim đi bộ).
    pub(crate) fn try_start_chase(&mut self, now: Instant) -> bool {
        if !self.chase_enabled || self.platform.is_some() || !self.body.settled {
            return false;
        }
        if self.rnd() * 100.0 >= f64::from(self.chase_chance) {
            return false;
        }
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else {
            return false;
        };
        if self.cursor.still_for(now) < f64::from(self.chase_still_s.clamp(CHASE_STILL_S_MIN, CHASE_STILL_S_MAX)) {
            return false; // con trỏ đang di chuyển (hoặc mới dừng): chưa chạy lại gần
        }
        let Some((target, dir, dist)) = self.chase_plan(&geo, &b, None) else {
            return false;
        };
        if dist <= Self::stop_dist(&geo) {
            return false; // con trỏ đã ở sát rồi
        }
        let max_s = f64::from(self.chase_max_s.clamp(CHASE_MAX_S_MIN, CHASE_MAX_S_MAX));
        let min_s = f64::from(self.chase_min_s.clamp(CHASE_MAX_S_MIN, CHASE_MAX_S_MAX)).min(max_s);
        let d = self.rand_dur(min_s, max_s);
        self.chase = Some(Chase { deadline: now + d, target });
        self.walk_dir = walk_dir_for(self.body.surface.unwrap_or(Surface::Floor), dir);
        self.active = true;
        self.last_tick = now;
        self.next_change = now + d;
        true
    }

    /// Mỗi tick khi đang đuổi: chỉnh hướng đi, dừng khi tới gần hoặc bỏ cuộc khi hết hạn.
    /// Trả về anim cần đổi ("idle" khi dừng, "pull" nếu vừa tới nơi và bắn tơ kéo con trỏ).
    pub(crate) fn chase_tick(&mut self, now: Instant) -> Option<&'static str> {
        let ch = self.chase?;
        let (Some(geo), Some(b)) = (self.geo, self.bounds()) else {
            return self.end_chase(now, false);
        };
        if self.platform.is_some() || self.swing.is_some() || self.ceiling_web.is_some() {
            return self.end_chase(now, false);
        }
        if now >= ch.deadline {
            return self.end_chase(now, false); // bỏ cuộc
        }
        if self.cursor.still_for(now) < CHASE_ABORT_STILL_S {
            return self.end_chase(now, false); // chuột động đậy lại: thôi không chạy lại gần nữa
        }
        let Some((target, dir, dist)) = self.chase_plan(&geo, &b, Some(ch.target)) else {
            return self.end_chase(now, false);
        };
        if dist <= Self::stop_dist(&geo) {
            return self.end_chase(now, true);
        }
        self.chase = Some(Chase { target, ..ch });
        self.walk_dir = walk_dir_for(self.body.surface.unwrap_or(Surface::Floor), dir);
        None
    }

    fn end_chase(&mut self, now: Instant, arrived: bool) -> Option<&'static str> {
        self.chase = None;
        self.walk_dir = 0.0;
        self.active = false;
        self.schedule_rest(now);
        if arrived && self.try_start_pull(now) {
            return Some("pull");
        }
        Some("idle")
    }

    // ----- giật mình -----
    /// Con trỏ vừa lao nhanh về phía pet (và đã qua thời gian chờ từ lần giật mình trước).
    pub(crate) fn startle_due(&self, now: Instant) -> bool {
        if !self.startle_enabled
            || !self.body.settled
            || self.swing.is_some()
            || self.ceiling_web.is_some()
            || self.pull.is_some()
        {
            return false;
        }
        if !self.reaction_ready(now) {
            return false; // đang nghỉ giữa các phản ứng
        }
        let (Some(geo), Some((cx, cy))) = (self.geo, self.cursor.pos()) else {
            return false;
        };
        self.cursor.moved_within(now, 0.3)
            && startle_hit(self.cursor.velocity(), (cx, cy), self.pet_center(&geo))
    }

    /// Dừng mọi việc đang làm, đứng yên một nhịp (frontend phát ảnh ngạc nhiên).
    pub(crate) fn startle(&mut self, now: Instant) {
        self.dwell_fired = true; // vừa giật mình thì không chào nữa cho tới khi chuột rời vùng
        self.chase = None;
        self.walk_dir = 0.0;
        self.active = false;
        self.schedule_rest(now);
        self.hold_for(now, STARTLE_HOLD_MS);
        // Tạm tính theo STARTLE_HOLD_MS; runner đặt lại theo thời lượng GIF thật (`play_startle`).
        self.start_reaction_cooldown(now, STARTLE_HOLD_MS);
    }

    // ----- tơ kéo con trỏ -----
    fn try_start_pull(&mut self, now: Instant) -> bool {
        if !self.web_pull_enabled || self.skill != SpecialSkill::Swing {
            return false;
        }
        if self.rnd() * 100.0 >= f64::from(self.web_pull_chance) {
            return false;
        }
        let (Some(geo), Some((cx, cy))) = (self.geo, self.cursor.pos()) else {
            return false;
        };
        if !in_cursor_zone(&geo, self.cursor_zone_pct, cx, cy) {
            return false; // chỉ kéo con trỏ đang nằm trong vùng giữa màn hình
        }
        if self.cursor.speed() > self.pull_tune.start_max_speed {
            return false; // bạn đang di chuột nhanh: đừng giành quyền con trỏ
        }
        let (px, py) = self.pet_center(&geo);
        if (px - cx).hypot(py - cy) < 30.0 {
            return false; // con trỏ đã ở trên pet
        }
        // Kéo với tốc độ thấp và đều: quãng càng xa thì càng lâu (kẹp trong [MIN, MAX]).
        let t = self.pull_tune;
        let secs = ((px - cx).hypot(py - cy) / t.speed_px_s).clamp(t.min_s, t.max_s);
        let dist = (px - cx).hypot(py - cy);
        eprintln!("[POBIY] kéo con trỏ: quãng {dist:.0} px, dự kiến {secs:.1} giây");
        self.pull = Some(Pull {
            start: now,
            from: (cx, cy),
            last_set: (cx, cy),
            last_set_at: now,
            pos: (cx, cy),
            vel: (0.0, 0.0),
            speed: dist / secs,
            secs,
        });
        self.active = true;
        self.last_tick = now;
        true
    }

    /// Một tick của tơ kéo con trỏ, gồm hai pha:
    /// 1. **Bắn tơ** (`PULL_SHOOT_MS`): sợi tơ vươn từ pet tới vị trí con trỏ. Con trỏ nhích đi chỗ khác
    ///    trong lúc này thì tơ trượt, huỷ lượt kéo (không quăng vì tơ chưa dính).
    /// 2. **Kéo**: con trỏ trôi từ từ về tâm pet. Con trỏ bị giật mạnh khỏi vị trí vừa đặt
    ///    thì tơ đứt và pet bị quăng theo hướng/quán tính của cú giật.
    pub(crate) fn step_pull(
        &mut self,
        geo: &Geo,
        now: Instant,
        cursor: Option<(f64, f64)>,
        ev: &mut TickEvents,
    ) {
        let Some(mut p) = self.pull else { return };
        if self.paused || self.auto_paused || !self.body.settled || self.swing.is_some() {
            self.finish_pull(now, ev);
            return;
        }
        let (px, py) = self.pet_center(geo);
        let line = |tip: (f64, f64)| SwingLine {
            anchor_x: clamp(px - geo.left, 0.0, geo.width),
            anchor_y: clamp(py - geo.top, 0.0, geo.height),
            pet_x: clamp(tip.0 - geo.left, 0.0, geo.width),
            pet_y: clamp(tip.1 - geo.top, 0.0, geo.height),
        };
        let elapsed = now.saturating_duration_since(p.start).as_secs_f64();
        let tune = self.pull_tune;
        let shoot = tune.shoot_ms / 1000.0;

        // ----- pha 1: bắn tơ lên dính con trỏ -----
        if elapsed < shoot {
            if let Some((cx, cy)) = cursor {
                if (cx - p.from.0).hypot(cy - p.from.1) >= tune.dodge_px {
                    self.finish_pull(now, ev); // con trỏ né được: tơ trượt
                    return;
                }
            }
            let f = (elapsed / shoot).clamp(0.0, 1.0);
            let f = 1.0 - (1.0 - f) * (1.0 - f); // vươn nhanh rồi chậm dần
            ev.swing_line = Some(line((px + (p.from.0 - px) * f, py + (p.from.1 - py) * f)));
            p.last_set = p.from;
            p.last_set_at = now;
            p.pos = p.from;
            self.pull = Some(p);
            return;
        }

        // ----- pha 2: kéo con trỏ từ từ về phía pet -----
        // Mỗi tick dời con trỏ THẬT một đoạn nhỏ theo hướng tâm pet, bắt đầu từ chỗ nó đang đứng
        // (không theo quỹ đạo định sẵn) nên con trỏ không bao giờ bị giật lại. Tốc độ tăng dần
        // lúc đầu và chậm dần khi gần tới. Người dùng giật mạnh chuột thì tơ đứt và pet bị quăng
        // theo hướng/quán tính của cú giật; chỉ nhích nhẹ thì kéo tiếp từ chỗ con trỏ đang đứng.
        let read = cursor.unwrap_or(p.last_set);
        let (dx, dy) = (read.0 - p.last_set.0, read.1 - p.last_set.1);
        let dev = dx.hypot(dy);
        // Vận tốc tay người dùng = quãng con trỏ bị lệch khỏi chỗ mình vừa đặt / thời gian (làm mượt).
        let dt_raw = now.saturating_duration_since(p.last_set_at).as_secs_f64().max(0.008);
        let (ivx, ivy) = (dx / dt_raw, dy / dt_raw);
        let (vx, vy) = (0.3 * p.vel.0 + 0.7 * ivx, 0.3 * p.vel.1 + 0.7 * ivy);
        p.vel = (vx, vy);
        // Giật mạnh (lệch đủ xa VÀ đủ nhanh): tơ đứt, pet bị quăng theo quán tính của cú giật.
        if dev >= tune.break_px && dev / dt_raw >= tune.break_speed {
            let (fx, fy) = limit_speed(vx * tune.fling_scale, vy * tune.fling_scale, self.cfg.max_speed);
            self.body = Body::at(self.body.x, self.body.y, fx, fy);
            self.platform = None;
            self.pull = None;
            self.active = true;
            self.last_tick = now;
            ev.flung = true;
            eprintln!("[POBIY] tơ đứt do giật chuột: quăng pet với vận tốc ({fx:.0}, {fy:.0}) px/s");
            return;
        }
        if dev > PULL_NUDGE_PX {
            // Tay người dùng kéo chuột ra khỏi đường tơ: dây cứng thì giữ lại phần lớn (con trỏ ít nhúc
            // nhích), dây mềm thì chuột đi theo tay. Luôn đi tiếp từ chỗ mới này, không kéo giật lại.
            let free = 1.0 - tune.stiffness;
            p.pos = (p.last_set.0 + dx * free, p.last_set.1 + dy * free);
        }
        let base = p.pos;
        let dt = dt_raw.min(0.05);
        let pulled = elapsed - shoot;
        if pulled > p.secs * 1.5 + 1.0 {
            self.finish_pull(now, ev); // quá lâu mà chưa tới (bị cản): bỏ
            return;
        }
        let (rx, ry) = (px - base.0, py - base.1);
        let rem = rx.hypot(ry);
        if rem <= PULL_ARRIVE_PX {
            self.finish_pull(now, ev);
            return;
        }
        let ramp = (pulled / tune.ramp_s).clamp(0.0, 1.0);
        let ramp = ramp * ramp * (3.0 - 2.0 * ramp); // tăng tốc mượt
        let slow = (rem / tune.slow_zone_px).clamp(PULL_MIN_SLOW, 1.0); // chậm dần khi gần pet
        let step = (p.speed * ramp.max(0.15) * slow * dt).min(rem).min(PULL_MAX_STEP_PX);
        let (nx, ny) = (base.0 + rx / rem * step, base.1 + ry / rem * step);
        p.pos = (nx, ny);
        ev.cursor_set = Some((nx, ny));
        ev.swing_line = Some(line((nx, ny)));
        p.last_set = (nx, ny);
        p.last_set_at = now;
        self.pull = Some(p);
    }

    fn finish_pull(&mut self, now: Instant, ev: &mut TickEvents) {
        if let Some(p) = self.pull {
            eprintln!("[POBIY] kết thúc kéo sau {:.1} giây", now.saturating_duration_since(p.start).as_secs_f64());
        }
        self.pull = None;
        self.active = false;
        self.schedule_rest(now);
        ev.pull_finished = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::walk::{advance_walk, step_walk};
    use std::time::Duration;

    fn bounds() -> Bounds {
        Bounds { min_x: 0.0, max_x: 960.0, min_y: 0.0, floor_y: 560.0 }
    }

    fn geo() -> Geo {
        Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 }
    }

    /// Sim đứng yên trên sàn giữa màn hình 1000×600, không ngủ, con trỏ nằm yên ở `cursor` đã 6 giây.
    fn sim_at(x: f64, cursor: (f64, f64)) -> (Sim, Instant) {
        let mut s = Sim::new(42);
        s.geo = Some(geo());
        s.body = Body { x, y: 560.0, vx: 0.0, vy: 0.0, settled: true, surface: Some(Surface::Floor) };
        s.sleep_enabled = false;
        s.night_sleep = false;
        s.chase_enabled = true;
        s.chase_chance = 100;
        s.chase_max_s = 60;
        s.cursor_zone_pct = 100; // các test cũ dùng cả màn hình; vùng giữa có test riêng
        let t0 = Instant::now();
        s.cursor.note(t0, 100.0, 100.0);
        s.cursor.note(t0 + Duration::from_millis(20), cursor.0, cursor.1); // dừng ở đây
        for i in 1..=6 {
            s.cursor.note(t0 + Duration::from_secs(i), cursor.0, cursor.1); // và đứng yên
        }
        let now = t0 + Duration::from_secs(6);
        s.next_change = now;
        (s, now)
    }

    // ----- hình học -----
    #[test]
    fn walk_dir_matches_perimeter_direction_everywhere() {
        // Đi theo chiều +p (hoặc -p) thì p phải thật sự tăng (hoặc giảm), kể cả khi vòng qua góc.
        let b = bounds();
        let len = perimeter_len(&b);
        let starts = [
            (Surface::Floor, 500.0, 560.0),
            (Surface::Floor, 950.0, 560.0), // sát góc phải-dưới
            (Surface::Right, 960.0, 300.0),
            (Surface::Right, 960.0, 10.0), // sát góc phải-trên
            (Surface::Ceiling, 500.0, 0.0),
            (Surface::Ceiling, 10.0, 0.0), // sát góc trái-trên
            (Surface::Left, 0.0, 300.0),
            (Surface::Left, 0.0, 550.0), // sát góc trái-dưới
        ];
        for (surface, x, y) in starts {
            for dir_p in [1.0, -1.0] {
                let mut body = Body { x, y, vx: 0.0, vy: 0.0, settled: true, surface: Some(surface) };
                let mut walk_dir = walk_dir_for(surface, dir_p);
                let p0 = perimeter_pos(surface, x, y, &b);
                advance_walk(&mut body, &mut walk_dir, 30.0, &b, true);
                let p1 = perimeter_pos(body.surface.unwrap(), body.x, body.y, &b);
                let moved = signed_dist(p0, p1, len);
                assert!(
                    (moved - dir_p * 30.0).abs() < 1e-6,
                    "{surface:?} ({x},{y}) dir {dir_p}: đi được {moved}"
                );
            }
        }
    }

    #[test]
    fn signed_dist_takes_the_short_way_round() {
        assert_eq!(signed_dist(10.0, 30.0, 100.0), 20.0);
        assert_eq!(signed_dist(30.0, 10.0, 100.0), -20.0);
        assert_eq!(signed_dist(10.0, 90.0, 100.0), -20.0); // qua điểm 0 gần hơn
        assert_eq!(signed_dist(90.0, 10.0, 100.0), 20.0);
    }

    #[test]
    fn nearest_surface_follows_the_closest_edge() {
        let b = bounds();
        assert_eq!(nearest_surface(480.0, 540.0, &b, None), Surface::Floor);
        assert_eq!(nearest_surface(480.0, 10.0, &b, None), Surface::Ceiling);
        assert_eq!(nearest_surface(10.0, 300.0, &b, None), Surface::Left);
        assert_eq!(nearest_surface(950.0, 300.0, &b, None), Surface::Right);
    }

    #[test]
    fn nearest_surface_has_hysteresis() {
        let b = bounds();
        // gần trần (100) hơn tường trái (110) nhưng chưa vượt độ trễ → giữ tường trái đang đuổi
        assert_eq!(nearest_surface(110.0, 100.0, &b, None), Surface::Ceiling);
        assert_eq!(nearest_surface(110.0, 100.0, &b, Some(Surface::Left)), Surface::Left);
        // trần gần hơn hẳn → đổi
        assert_eq!(nearest_surface(300.0, 5.0, &b, Some(Surface::Left)), Surface::Ceiling);
    }

    #[test]
    fn projection_lands_on_the_surface() {
        let b = bounds();
        assert_eq!(project_on(Surface::Floor, 300.0, 100.0, &b), (300.0, 560.0));
        assert_eq!(project_on(Surface::Ceiling, 300.0, 100.0, &b), (300.0, 0.0));
        assert_eq!(project_on(Surface::Left, 300.0, 100.0, &b), (0.0, 100.0));
        assert_eq!(project_on(Surface::Right, 300.0, 100.0, &b), (960.0, 100.0));
    }

    // ----- theo dõi con trỏ & giật mình -----
    #[test]
    fn cursor_speed_and_recent_motion() {
        let mut c = CursorTrack::default();
        let t = Instant::now();
        c.note(t, 0.0, 0.0);
        for i in 1..=10 {
            c.note(t + Duration::from_millis(50 * i), 100.0 * i as f64, 0.0); // 2000 px/s
        }
        assert!(c.speed() > 1500.0, "tốc độ {}", c.speed());
        let end = t + Duration::from_millis(500);
        assert!(c.moved_within(end, 1.0));
        assert!(!c.moved_within(end + Duration::from_secs(10), 5.0));
        // đứng yên một lúc thì tốc độ rơi về ~0
        for i in 1..=6 {
            c.note(end + Duration::from_millis(50 * i), 1000.0, 0.0);
        }
        assert!(c.speed() < 100.0, "tốc độ {}", c.speed());
    }

    #[test]
    fn startle_needs_speed_distance_and_direction() {
        let pet = (500.0, 500.0);
        // lao nhanh thẳng về phía pet, trong tầm
        assert!(startle_hit((2500.0, 0.0), (350.0, 500.0), pet));
        // quá chậm
        assert!(!startle_hit((800.0, 0.0), (350.0, 500.0), pet));
        // quá xa
        assert!(!startle_hit((2500.0, 0.0), (100.0, 500.0), pet));
        // nhanh nhưng đi ra xa pet
        assert!(!startle_hit((-2500.0, 0.0), (350.0, 500.0), pet));
        // nhanh nhưng đi ngang qua (vuông góc)
        assert!(!startle_hit((0.0, 2500.0), (350.0, 400.0), pet));
        // đè sát lên pet
        assert!(startle_hit((0.0, 2500.0), (500.0, 500.0), pet));
    }

    #[test]
    fn startle_has_cooldown_and_stops_the_pet() {
        let (mut s, t0) = sim_at(480.0, (0.0, 0.0));
        s.startle_enabled = true;
        // chuột lao nhanh vào pet (pet ở tâm ~ (500, 580))
        let mut c = CursorTrack::default();
        c.note(t0, 200.0, 580.0);
        c.note(t0 + Duration::from_millis(50), 400.0, 580.0);
        c.note(t0 + Duration::from_millis(100), 600.0 - 100.0, 580.0);
        s.cursor = c;
        let now = t0 + Duration::from_millis(110);
        assert!(s.startle_due(now));
        s.walk_dir = 1.0;
        s.startle(now);
        assert_eq!(s.walk_dir, 0.0);
        assert!(!s.active);
        assert!(!s.startle_due(now + Duration::from_secs(1)), "đang trong thời gian chờ");
        // Hết thời gian nghỉ tối đa (+ thời lượng giữ) thì giật mình lại được.
        let later = now + Duration::from_secs(u64::from(s.reaction_cd_max_s) + 3);
        let mut c = CursorTrack::default();
        c.note(later, 200.0, 580.0);
        c.note(later + Duration::from_millis(50), 400.0, 580.0);
        c.note(later + Duration::from_millis(100), 600.0 - 100.0, 580.0);
        s.cursor = c;
        assert!(s.startle_due(later + Duration::from_millis(110)), "hết thời gian nghỉ");
    }

    // ----- đuổi theo -----
    #[test]
    fn chase_reaches_the_projection_on_the_nearest_surface() {
        // Con trỏ gần trần (y=40) và lệch phải: pet phải bò lên tường phải rồi đi dọc trần tới dưới con trỏ.
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        let g = geo();
        let b = s.bounds().unwrap();
        let mut now = t0;
        let mut started = false;
        let dt = 1.0 / 30.0;
        let mut finished = false;
        for _ in 0..(60 * 30) {
            now += Duration::from_secs_f64(dt);
            let anim = s.behavior_tick(now);
            if anim == Some("walk") {
                started = true;
            }
            if s.walk_dir != 0.0 && s.body.settled {
                let mut ev = TickEvents::default();
                step_walk(&mut s, &g, &b, dt, &mut ev);
            }
            if started && s.chase.is_none() {
                finished = true;
                break;
            }
        }
        assert!(started, "phải bắt đầu đuổi");
        assert!(finished, "phải tới nơi trong 60 giây");
        assert_eq!(s.body.surface, Some(Surface::Ceiling));
        assert!((s.body.x + 20.0 - 900.0).abs() <= 45.0, "dừng tại x = {}", s.body.x);
        assert_eq!(s.walk_dir, 0.0);
    }

    #[test]
    fn chase_gives_up_when_deadline_passes() {
        let (mut s, t0) = sim_at(0.0, (950.0, 580.0));
        s.chase_max_s = CHASE_MAX_S_MIN; // 1 giây: không thể tới được
        s.chase_min_s = CHASE_MAX_S_MIN;
        let g = geo();
        let b = s.bounds().unwrap();
        let mut now = t0;
        let dt = 1.0 / 30.0;
        let mut started = false;
        let mut gave_up = false;
        for _ in 0..(10 * 30) {
            now += Duration::from_secs_f64(dt);
            let anim = s.behavior_tick(now);
            if anim == Some("walk") {
                started = true;
            }
            if started && anim == Some("idle") {
                gave_up = true;
                break;
            }
            if s.walk_dir != 0.0 && s.body.settled {
                let mut ev = TickEvents::default();
                step_walk(&mut s, &g, &b, dt, &mut ev);
            }
        }
        assert!(started && gave_up);
        assert!(s.chase.is_none());
        assert_eq!(s.walk_dir, 0.0);
        assert!(s.body.x < 400.0, "chỉ đi được một đoạn ngắn, x = {}", s.body.x);
    }

    #[test]
    fn chase_does_not_start_when_disabled_idle_or_already_close() {
        // tắt
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        s.chase_enabled = false;
        assert!(!s.try_start_chase(t0));
        // con trỏ đang di chuyển: không chạy lại gần
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        s.cursor.note(t0 + Duration::from_millis(50), 700.0, 100.0);
        s.cursor.note(t0 + Duration::from_millis(100), 650.0, 120.0);
        assert!(!s.try_start_chase(t0 + Duration::from_millis(150)));
        // mới dừng chưa tới 5 giây: vẫn chưa chạy
        s.cursor.note(t0 + Duration::from_secs(3), 650.0, 120.0);
        assert!(!s.try_start_chase(t0 + Duration::from_secs(3)));
        // đứng yên đủ 5 giây: chạy
        s.cursor.note(t0 + Duration::from_secs(5), 650.0, 120.0);
        assert!(s.try_start_chase(t0 + Duration::from_millis(5200)));
        // đang đứng sát điểm chiếu
        let (mut s, t0) = sim_at(480.0, (500.0, 580.0));
        assert!(!s.try_start_chase(t0));
        // đứng trên mép cửa sổ
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        s.platform = Some(crate::sim::perch::Platform { hwnd: 1, left: 100.0, right: 300.0, top: 300.0 });
        assert!(!s.try_start_chase(t0));
    }

    #[test]
    fn slow_creep_still_counts_as_standing_still() {
        // nhích 1 px mỗi 100 ms (rất chậm, tổng chưa tới ngưỡng) vẫn là đứng yên
        let mut c = CursorTrack::default();
        let t = Instant::now();
        for i in 0..40 {
            c.note(t + Duration::from_millis(100 * i), 300.0 + (i as f64) * 0.1, 300.0);
        }
        assert!(c.still_for(t + Duration::from_millis(4000)) >= 3.9);
        // nhích xa hơn ngưỡng thì mốc dời đi
        c.note(t + Duration::from_millis(4100), 300.0 + 2.0 * CURSOR_STILL_PX, 300.0);
        assert!(c.still_for(t + Duration::from_millis(4150)) < 0.2);
    }

    #[test]
    fn chase_stops_when_the_cursor_moves_again() {
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        assert!(s.try_start_chase(t0));
        assert!(s.chase.is_some() && s.walk_dir != 0.0);
        // một lúc sau, người dùng di chuyển chuột
        let now = t0 + Duration::from_secs(2);
        s.cursor.note(now, 900.0 - 3.0 * CURSOR_STILL_PX, 40.0);
        let anim = s.behavior_tick(now + Duration::from_millis(50));
        assert_eq!(anim, Some("idle"));
        assert!(s.chase.is_none());
        assert_eq!(s.walk_dir, 0.0);
    }

    #[test]
    fn chase_chance_zero_never_starts() {
        let (mut s, t0) = sim_at(480.0, (900.0, 40.0));
        s.chase_chance = 0;
        for _ in 0..50 {
            assert!(!s.try_start_chase(t0));
        }
    }

    // ----- tơ kéo con trỏ -----
    fn sim_pulling() -> (Sim, Instant) {
        let (mut s, t0) = sim_at(480.0, (200.0, 300.0));
        s.skill = SpecialSkill::Swing;
        s.web_pull_enabled = true;
        s.web_pull_chance = 100;
        // con trỏ đứng yên một lúc → tốc độ làm mượt rơi về gần 0
        for i in 1..=8 {
            s.cursor.note(t0 + Duration::from_millis(50 * i), 200.0, 300.0);
        }
        let now = t0 + Duration::from_millis(420);
        assert!(s.try_start_pull(now));
        (s, now)
    }

    #[test]
    fn pull_only_in_swing_mode_when_enabled_and_cursor_calm() {
        let (mut s, t0) = sim_at(480.0, (200.0, 300.0));
        s.web_pull_enabled = true;
        s.web_pull_chance = 100;
        s.skill = SpecialSkill::None;
        assert!(!s.try_start_pull(t0)); // không phải Đu tơ
        s.skill = SpecialSkill::Swing;
        s.web_pull_enabled = false;
        assert!(!s.try_start_pull(t0)); // công tắc tắt
        s.web_pull_enabled = true;
        // chuột đang lao nhanh → không giành quyền
        s.cursor.note(t0 + Duration::from_millis(50), 600.0, 300.0);
        s.cursor.note(t0 + Duration::from_millis(100), 1000.0, 300.0);
        assert!(!s.try_start_pull(t0 + Duration::from_millis(100)));
    }

    #[test]
    fn pull_drags_cursor_toward_the_pet_then_finishes() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let (cx, cy) = (200.0, 300.0);
        let (px, py) = (s.body.x + 20.0, s.body.y + 20.0);
        let mut last_dist = (px - cx).hypot(py - cy);
        let mut cursor = (cx, cy);
        let mut now = t0;
        let mut done = false;
        for _ in 0..1000 {
            now += Duration::from_millis(16);
            let mut ev = TickEvents::default();
            s.step_pull(&g, now, Some(cursor), &mut ev);
            assert!(!ev.flung, "không bị giật thì không được quăng");
            if let Some(c) = ev.cursor_set {
                let d = (px - c.0).hypot(py - c.1);
                assert!(d <= last_dist + 1e-6, "con trỏ phải tiến dần về pet");
                last_dist = d;
                cursor = c; // con trỏ thật đúng bằng chỗ mình đặt
            }
            assert!(ev.swing_line.is_some() || ev.pull_finished);
            if ev.pull_finished {
                done = true;
                break;
            }
        }
        assert!(done, "kéo xong trước 1000 khung × 16 ms");
        assert!(last_dist <= PULL_ARRIVE_PX + 1.0, "con trỏ dừng sát tâm pet, còn cách {last_dist}");
        assert!(s.pull.is_none() && !s.active);
    }

    #[test]
    fn pull_is_slow_and_scales_with_distance() {
        // Không khung hình nào được dời con trỏ quá nhanh: ngay cả lúc nhanh nhất (giữa đường, easing)
        // vẫn dưới ~2× tốc độ trung bình, tức xa mức "vọt" của 1 giây trước đây.
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let mut now = t0;
        let mut cursor = (200.0, 300.0);
        let mut max_step = 0.0_f64;
        let mut frames = 0;
        for _ in 0..800 {
            now += Duration::from_millis(16);
            let mut ev = TickEvents::default();
            s.step_pull(&g, now, Some(cursor), &mut ev);
            if let Some(c) = ev.cursor_set {
                max_step = max_step.max((c.0 - cursor.0).hypot(c.1 - cursor.1));
                cursor = c;
            }
            frames += 1;
            if ev.pull_finished {
                break;
            }
        }
        let secs = frames as f64 * 0.016;
        assert!(secs >= PULL_MIN_MS / 1000.0, "kéo quá nhanh: {secs} giây");
        let peak_speed = max_step / 0.016;
        assert!(peak_speed <= 2.0 * PULL_SPEED_PX_S, "đỉnh tốc độ {peak_speed} px/s");
    }

    #[test]
    fn yanking_the_cursor_snaps_the_web_and_flings_the_pet() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let mut now = t0;
        let mut cursor = (200.0, 300.0);
        for _ in 0..60 {
            now += Duration::from_millis(16);
            let mut ev = TickEvents::default();
            s.step_pull(&g, now, Some(cursor), &mut ev);
            cursor = ev.cursor_set.unwrap_or(cursor);
        }
        assert!(s.pull.is_some(), "vẫn đang kéo");
        now += Duration::from_millis(16);
        let yanked = (cursor.0 - 150.0, cursor.1); // giật sang trái 150 px trong một khung hình
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some(yanked), &mut ev);
        assert!(ev.flung && ev.cursor_set.is_none());
        assert!(s.pull.is_none() && s.active && !s.body.settled);
        assert!(s.body.vx < 0.0, "quăng theo hướng giật (sang trái), vx = {}", s.body.vx);
        assert!(s.body.vx.hypot(s.body.vy) <= s.cfg.max_speed + 1e-6, "bị chặn bởi max_speed");
    }

    #[test]
    fn pull_never_jerks_the_cursor_even_when_hand_nudges_it() {
        // Tay người dùng nhích chuột vài px mỗi khung: con trỏ vẫn đi tiếp từ chỗ thật, không giật lại.
        let (mut s, t0) = sim_pulling();
        s.pull_tune.stiffness = 0.0; // dây mềm: chuột đi theo tay
        let g = geo();
        let mut now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16);
        let mut cursor = (200.0, 300.0);
        let mut max_step = 0.0_f64;
        for i in 0..400 {
            now += Duration::from_millis(16);
            let mut ev = TickEvents::default();
            let nudged = (cursor.0 + if i % 2 == 0 { 6.0 } else { -6.0 }, cursor.1);
            s.step_pull(&g, now, Some(nudged), &mut ev);
            assert!(!ev.flung);
            if let Some(c) = ev.cursor_set {
                max_step = max_step.max((c.0 - nudged.0).hypot(c.1 - nudged.1));
                cursor = c;
            }
            if ev.pull_finished {
                break;
            }
        }
        assert!(max_step <= 3.0, "mỗi khung chỉ dời vài px, thấy {max_step}");
    }

    #[test]
    fn stiff_web_holds_the_cursor_and_soft_web_lets_it_follow_the_hand() {
        // người dùng nhích chuột 15 px sang phải trong một khung (chưa đủ để đứt tơ)
        let offset_after_nudge = |stiffness: f64| {
            let (mut s, t0) = sim_pulling();
            s.pull_tune.stiffness = stiffness;
            let g = geo();
            let now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16);
            let mut ev = TickEvents::default();
            s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
            let set = ev.cursor_set.unwrap();
            let mut ev = TickEvents::default();
            s.step_pull(&g, now + Duration::from_millis(16), Some((set.0 + 15.0, set.1)), &mut ev);
            assert!(!ev.flung && ev.cursor_set.is_some());
            ev.cursor_set.unwrap().0 - set.0 // con trỏ được đặt lệch bao nhiêu px so với đường tơ
        };
        let soft = offset_after_nudge(0.0);
        let stiff = offset_after_nudge(1.0);
        assert!(soft > 14.0, "dây mềm: chuột theo tay, lệch {soft}");
        assert!(stiff.abs() < 2.0, "dây cứng: giữ chặt, lệch {stiff}");
    }

    #[test]
    fn web_is_shot_to_the_cursor_before_pulling() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let (px, py) = (s.body.x + 20.0, s.body.y + 20.0);
        let mut last_len = 0.0;
        let mut now = t0;
        // trong 0,6 giây đầu: tơ vươn dài dần tới con trỏ, con trỏ KHÔNG bị dời
        while now < t0 + Duration::from_millis(PULL_SHOOT_MS - 20) {
            now += Duration::from_millis(16);
            let mut ev = TickEvents::default();
            s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
            assert!(ev.cursor_set.is_none(), "chưa được kéo khi tơ chưa dính");
            let l = ev.swing_line.expect("phải vẽ tơ đang vươn");
            let len = (l.pet_x - px).hypot(l.pet_y - py);
            assert!(len >= last_len - 1e-6, "tơ chỉ dài thêm");
            assert_eq!((l.anchor_x, l.anchor_y), (px, py), "đầu tơ gắn ở tâm pet");
            last_len = len;
        }
        let full = (200.0 - px).hypot(300.0 - py);
        assert!(last_len > 0.9 * full, "tơ gần chạm con trỏ ({last_len} / {full})");
        // sau khi dính: bắt đầu kéo
        now += Duration::from_millis(100);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
        assert!(ev.cursor_set.is_some() && !ev.flung);
    }

    #[test]
    fn cursor_dodging_the_shot_cancels_without_fling() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let now = t0 + Duration::from_millis(100);
        // người dùng giật chuột đi chỗ khác thật nhanh khi tơ mới bắn (tơ chưa dính nên không quăng)
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((600.0, 300.0)), &mut ev);
        assert!(ev.pull_finished && !ev.flung);
        assert!(s.pull.is_none() && !s.active);
    }

    #[test]
    fn slow_nudge_does_not_break_the_web() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        let mut now = t0 + Duration::from_millis(PULL_SHOOT_MS + 16); // đã qua pha bắn tơ
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((200.0, 300.0)), &mut ev);
        let set = ev.cursor_set.unwrap();
        // lệch 30 px nhưng trong 100 ms (300 px/s): chậm hơn ngưỡng giật
        now += Duration::from_millis(100);
        let mut ev = TickEvents::default();
        s.step_pull(&g, now, Some((set.0 + 30.0, set.1)), &mut ev);
        assert!(!ev.flung);
    }

    #[test]
    fn pull_is_cancelled_when_pet_is_hidden_or_leaves_the_surface() {
        let (mut s, t0) = sim_pulling();
        let g = geo();
        s.paused = true;
        let mut ev = TickEvents::default();
        s.step_pull(&g, t0 + Duration::from_millis(16), Some((200.0, 300.0)), &mut ev);
        assert!(ev.pull_finished && s.pull.is_none());

        let (mut s, t0) = sim_pulling();
        s.body.settled = false;
        let mut ev = TickEvents::default();
        s.step_pull(&g, t0 + Duration::from_millis(16), Some((200.0, 300.0)), &mut ev);
        assert!(ev.pull_finished && s.pull.is_none());
    }

    #[test]
    fn cursor_zone_is_the_centered_fraction_of_the_screen() {
        let g = geo(); // 1000 × 600
        // 67% → x từ 165 tới 835, y từ 99 tới 501
        assert!(in_cursor_zone(&g, 67, 500.0, 300.0));
        assert!(in_cursor_zone(&g, 67, 170.0, 105.0));
        assert!(!in_cursor_zone(&g, 67, 100.0, 300.0), "quá sát mép trái");
        assert!(!in_cursor_zone(&g, 67, 900.0, 300.0), "quá sát mép phải");
        assert!(!in_cursor_zone(&g, 67, 500.0, 40.0), "quá sát mép trên");
        assert!(!in_cursor_zone(&g, 67, 500.0, 560.0), "quá sát mép dưới");
        assert!(in_cursor_zone(&g, 100, 1.0, 1.0), "100% = cả màn hình");
    }

    #[test]
    fn chase_and_pull_only_start_when_cursor_is_in_the_center_zone() {
        // ngoài vùng giữa: không chạy lại gần
        let (mut s, t0) = sim_at(480.0, (900.0, 300.0));
        s.cursor_zone_pct = 67;
        assert!(!s.try_start_chase(t0));
        // trong vùng giữa: chạy
        let (mut s, t0) = sim_at(480.0, (700.0, 300.0));
        s.cursor_zone_pct = 67;
        assert!(s.try_start_chase(t0));
        // đang chạy mà chuột bị dời ra ngoài vùng giữa: bỏ cuộc
        let mut now = t0 + Duration::from_millis(100);
        s.cursor.note(now, 900.0, 300.0);
        now += Duration::from_secs(CHASE_ABORT_STILL_S as u64 + 1);
        s.cursor.note(now, 900.0, 300.0);
        s.behavior_tick(now);
        assert!(s.chase.is_none());
        // kéo con trỏ: cũng chỉ khi trong vùng giữa
        let (mut s, t0) = sim_at(480.0, (900.0, 300.0));
        s.skill = SpecialSkill::Swing;
        s.web_pull_enabled = true;
        s.web_pull_chance = 100;
        s.cursor_zone_pct = 67;
        assert!(!s.try_start_pull(t0), "chuột ngoài vùng giữa");
        s.cursor_zone_pct = 100;
        assert!(s.try_start_pull(t0), "cùng vị trí nhưng vùng là cả màn hình thì kéo được");
    }

    #[test]
    fn perimeter_len_is_two_sides_sum() {
        assert_eq!(perimeter_len(&bounds()), 2.0 * (960.0 + 560.0));
    }
}

#[cfg(test)]
mod dwell_tests {
    use super::*;

    fn sim() -> Sim {
        let mut s = Sim::new(1);
        s.geo = Some(Geo { scale: 1.0, left: 0.0, top: 0.0, width: 1000.0, height: 600.0, pw: 40.0, ph: 40.0 });
        s.body = Body::at(300.0, 500.0, 0.0, 0.0);
        s.body.settled = true;
        s.greet_enabled = true;
        s
    }

    /// Đưa các mẫu con trỏ đều đặn mỗi 50 ms trong `secs` giây tại (x, y); trả `true` nếu có hẹn chào.
    fn hover(s: &mut Sim, t0: Instant, from_ms: u64, secs: f64, x: f64, y: f64) -> bool {
        let n = (secs * 20.0) as u64;
        for i in 0..=n {
            s.note_cursor(t0 + Duration::from_millis(from_ms + i * 50), x, y);
        }
        s.dwell_pending
    }

    #[test]
    fn staying_near_for_three_seconds_triggers_a_greeting() {
        let mut s = sim();
        let t0 = Instant::now();
        assert!(!hover(&mut s, t0, 0, 2.5, 330.0, 520.0), "chưa đủ 3 giây");
        assert!(hover(&mut s, t0, 2_550, 1.0, 330.0, 520.0));
    }

    #[test]
    fn moving_around_near_the_pet_does_not_count_but_small_tremor_does() {
        let mut s = sim();
        let t0 = Instant::now();
        // đi qua đi lại trong vùng suốt 6 giây: không chào
        for i in 0..=120u64 {
            let x = 290.0 + (i % 10) as f64 * 6.0; // nhích 6 px mỗi mẫu → lệch xa mốc liên tục
            s.note_cursor(t0 + Duration::from_millis(i * 50), x, 510.0);
        }
        assert!(!s.dwell_pending, "cử động thì không chào");
        // đứng gần như yên (rung 3 px) đủ 3 giây: chào
        for i in 0..=70u64 {
            let x = 310.0 + (i % 2) as f64 * 3.0;
            s.note_cursor(t0 + Duration::from_millis(6_100 + i * 50), x, 510.0);
        }
        assert!(s.dwell_pending);
    }

    #[test]
    fn far_cursor_or_leaving_resets_the_timer() {
        let mut s = sim();
        let t0 = Instant::now();
        assert!(!hover(&mut s, t0, 0, 5.0, 700.0, 100.0), "xa nhân vật thì không chào");
        hover(&mut s, t0, 5_000, 2.0, 310.0, 510.0);
        s.note_cursor(t0 + Duration::from_millis(7_050), 900.0, 50.0); // rời vùng
        assert!(!hover(&mut s, t0, 7_100, 2.0, 310.0, 510.0), "vào lại phải đợi đủ 3 giây từ đầu");
    }

    #[test]
    fn greets_once_per_visit_and_touch_cancels() {
        let mut s = sim();
        let t0 = Instant::now();
        assert!(hover(&mut s, t0, 0, 3.2, 310.0, 510.0));
        assert!(s.dwell_due(t0 + Duration::from_millis(3_300)));
        assert!(!hover(&mut s, t0, 3_400, 6.0, 310.0, 510.0), "đứng tiếp trong vùng không chào lại");
        // ra rồi vào lại, nhưng bấm vào nhân vật giữa chừng thì huỷ lượt chào
        s.note_cursor(t0 + Duration::from_millis(10_000), 900.0, 50.0);
        hover(&mut s, t0, 10_100, 1.0, 310.0, 510.0);
        s.note_user_touch(t0 + Duration::from_millis(11_200));
        assert!(!hover(&mut s, t0, 11_300, 4.0, 310.0, 510.0));
    }

    #[test]
    fn respects_the_shared_reaction_cooldown() {
        let mut s = sim();
        let t0 = Instant::now();
        s.reaction_cd_min_s = 20;
        s.reaction_cd_max_s = 20;
        s.start_reaction_cooldown(t0, 0); // vừa phản ứng xong
        assert!(hover(&mut s, t0, 0, 3.2, 310.0, 510.0));
        assert!(!s.dwell_due(t0 + Duration::from_millis(3_300)), "đang nghỉ giữa các phản ứng");
    }
}