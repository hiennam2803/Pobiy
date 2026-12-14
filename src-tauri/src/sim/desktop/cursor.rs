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
        let cursor_teleport = self.teleport.is_some()
            || (self.skill == SpecialSkill::Teleport
                && (self.tele_cursor_chance > 0 || (self.tele_carry_enabled && self.tele_carry_chance > 0)));
        (self.chase_enabled || self.startle_enabled || self.greet_enabled || cursor_orbit || cursor_teleport)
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
mod tests;

#[cfg(test)]
mod dwell_tests;