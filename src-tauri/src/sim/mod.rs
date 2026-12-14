//! Trạng thái mô phỏng của pet (`Sim`) và các tiện ích dùng chung (random, lập lịch nghỉ, wake).

pub(crate) mod behavior;
pub(crate) mod runner;

mod motion;
pub(crate) use motion::physics;
pub(crate) use motion::flight;
pub(crate) use motion::teleport;
pub(crate) use motion::geometry;
mod reactions;
pub(crate) use reactions::sleep;
pub(crate) use reactions::dizzy;
mod desktop;
pub(crate) use desktop::cursor;
pub(crate) use desktop::window_scan;
pub(crate) use desktop::perch;
pub(crate) use desktop::minimize;
use crate::skills::swing::ceiling::CeilingWeb;
use crate::common::config::*;
use crate::sim::geometry::Geo;
use crate::sim::physics::{Body, Bounds, Config, Pad};
use crate::sim::perch::Platform;
use crate::common::settings::{ActivityLevel, Insets};
use crate::sim::cursor::{Chase, CursorTrack, Pull};
use crate::sim::dizzy::SpinTracker;
use crate::sim::minimize::MinHunt;
use crate::sim::sleep::SleepStage;
use crate::skills::fly::Flight;
use crate::skills::teleport::{Flash, Teleport};
use crate::skills::swing::wall::WebSwing;
use crate::skills::SpecialSkill;
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

pub(crate) struct Sim {
    pub(crate) cfg: Config,
    pub(crate) geo: Option<Geo>,
    pub(crate) insets: Insets,
    pub(crate) size: f64,
    pub(crate) body: Body,
    pub(crate) active: bool,
    pub(crate) dragging: bool,
    /// Vừa bị ném (đang chọn kỹ năng Bay): lúc buông tay, để bay quán tính rồi quay về chuột.
    pub(crate) recall: Option<Instant>,
    pub(crate) drag_offset: (f64, f64),
    pub(crate) samples: VecDeque<(Instant, f64, f64)>,
    /// Theo dõi con trỏ lúc đang cầm pet: quay vòng tròn (hoặc gần tròn) → chóng mặt.
    pub(crate) spin: SpinTracker,
    pub(crate) last_tick: Instant,
    // --- hành vi ---
    pub(crate) wander: bool, // luôn true: đi bộ luôn bật
    pub(crate) skill: SpecialSkill, // kỹ năng đặc biệt đang dùng (chỉ một)
    pub(crate) activity_level: ActivityLevel,
    pub(crate) web_swing_enabled: bool,
    pub(crate) web_swing_chance: u8,
    pub(crate) fly_chance: u8,                // % mỗi lần hết giờ nghỉ cất cánh (kỹ năng Bay)
    pub(crate) fly_speed_pct: u16, // tốc độ bay (%)
    pub(crate) trail: std::collections::VecDeque<(f64, f64, Instant)>,
    pub(crate) fly_orbit_loops: u8,
    pub(crate) fly_trail_style: u8,
    pub(crate) fly_trail_color: u32,
    pub(crate) throw_wall_stop: bool, // ném trúng tường thì không bay về
    pub(crate) fly_arc_chance: u8,
    pub(crate) fly_sine_chance: u8,
    pub(crate) fly_circle_chance: u8,
    pub(crate) fly_cursor_orbit_chance: u8,
    pub(crate) fly_circle_radius_min_px: u16,
    pub(crate) fly_circle_radius_max_px: u16,
    // --- Dịch chuyển (kỹ năng Teleport) ---
    pub(crate) tele_normal_chance: u8,
    pub(crate) tele_combo_chance: u8,
    pub(crate) tele_combo_hops: u8,
    pub(crate) tele_cursor_chance: u8,
    pub(crate) tele_hover_s: u8,
    pub(crate) tele_poll_s: u8,
    pub(crate) tele_carry_enabled: bool,
    pub(crate) tele_carry_chance: u8,
    pub(crate) tele_flash_style: u8,
    pub(crate) tele_flash_color: u32,
    pub(crate) teleport: Option<Teleport>,     // lần dịch chuyển đang diễn ra
    pub(crate) pad_held: Pad,                  // khe trong suốt của ảnh lúc bị cầm (xem `Pad`)
    pub(crate) pad_air: Pad,                   // khe trong suốt của ảnh lúc bị quăng / rơi
    pub(crate) snap_view: Option<(Instant, f64, f64)>, // vừa dính tường/trần: (lúc dính, x, y cửa sổ trước khi snap) để hiển thị trượt mượt
    pub(crate) tele_art_ms: Option<u64>,       // độ dài một vòng ảnh Dịch chuyển của nhân vật (None = không có ảnh)
    pub(crate) tele_art_pending: bool,         // vừa bắt đầu dịch chuyển: runner cần hỏi lại độ dài ảnh
    pub(crate) tele_art_override: Option<u64>, // độ dài một vòng ảnh Dịch chuyển do giao diện ĐO thật bằng trình duyệt (ưu tiên hơn số Rust tự tính)
    pub(crate) tele_flashes: Vec<Flash>,       // các chớp sáng còn sống
    pub(crate) ceiling_web_enabled: bool,
    pub(crate) ceiling_web_chance: u8,
    pub(crate) ceiling_web_break_chance: u8,
    pub(crate) ceiling_edge_swing_enabled: bool,
    pub(crate) ceiling_edge_swing_chance: u8,
    pub(crate) pet_fps: u16, // FPS vòng mô phỏng (cử động nhện)
    pub(crate) web_fps: u16, // FPS vẽ sợi tơ
    // --- đứng trên mép cửa sổ ---
    pub(crate) window_perch: bool,           // bật/tắt tính năng
    pub(crate) platform: Option<Platform>,   // mép cửa sổ đang đứng (None = đứng trên sàn thật)
    pub(crate) platforms: Vec<Platform>,     // kết quả quét cửa sổ gần nhất (chỉ dùng lúc đang rơi)
    pub(crate) platforms_at: Option<Instant>,
    pub(crate) perch_checked_at: Instant,
    pub(crate) perch_scanned_at: Instant, // lần quét ĐẦY ĐỦ gần nhất (để biết đoạn mép bị che)
    // --- ngủ ---
    pub(crate) sleep_enabled: bool,
    pub(crate) sleep_idle_min: u16,  // phút không ai chạm → buồn ngủ (0 = tắt)
    pub(crate) night_sleep: bool,
    pub(crate) night_start: u8,      // giờ bắt đầu đêm (0–23)
    pub(crate) night_end: u8,        // giờ kết thúc đêm (0–23)
    pub(crate) sleep_stage: SleepStage,
    pub(crate) last_touch: Instant,  // lần cuối người dùng chạm vào pet
    pub(crate) sleep_checked_at: Instant,
    // --- chào hỏi (mở app / quay lại) ---
    pub(crate) greet_enabled: bool,
    pub(crate) greet_away_min: u16,        // phút không chạm → chào khi quay lại (0 = tắt)
    pub(crate) greet_at: Option<Instant>,  // đang chờ chào: sớm nhất lúc này (None = không chờ)
    pub(crate) wake_pending: bool,         // vừa tỉnh dậy sau khi ngủ: phát ảnh Thức dậy trước, rồi mới chào
    // --- con trỏ chuột: đuổi theo, giật mình, tơ kéo con trỏ ---
    pub(crate) chase_enabled: bool,
    pub(crate) chase_chance: u8,       // % mỗi lần hết thời gian nghỉ
    pub(crate) chase_min_s: u16,
    pub(crate) chase_still_s: u16,     // con trỏ đứng yên bao lâu (giây) thì nhân vật mới chạy lại gần
    pub(crate) chase_max_s: u16,       // thời gian đuổi tối đa (giây)
    pub(crate) startle_enabled: bool,
    pub(crate) web_pull_enabled: bool, // chỉ có tác dụng khi kỹ năng là Đu tơ
    pub(crate) web_pull_chance: u8,    // % mỗi lần đuổi tới nơi
    pub(crate) cursor_zone_pct: u8,    // chỉ chạy lại gần/kéo con trỏ khi nó nằm trong vùng giữa này (% rộng và cao màn hình)
    pub(crate) cursor: CursorTrack,
    pub(crate) chase: Option<Chase>,
    pub(crate) pull: Option<Pull>,
    pub(crate) pull_tune: crate::common::settings::PullTuning, // thông số chỉnh được của tơ kéo con trỏ
    // --- chạy tới nút thu nhỏ (–) của ứng dụng đang phóng to rồi bấm ---
    pub(crate) minimize_enabled: bool,
    pub(crate) minimize_chance: u8,                  // % mỗi lần hết thời gian nghỉ
    pub(crate) minimize_cd_s: u16,                   // thời gian hồi sau khi bấm thành công (giây, cố định)
    pub(crate) min_hunt: Option<MinHunt>,            // đang chạy tới / đang bấm
    pub(crate) min_cooldown_until: Option<Instant>,  // trước lúc này không bắt đầu lần mới
    pub(crate) walk_speed_mult: f64,                 // nhân tốc độ đi bộ (1 = bình thường; lao tới nút thì nhanh hơn)
    // --- phản ứng (ngạc nhiên khi bấm, giật mình): nghỉ giữa các lần ---
    pub(crate) reaction_cd_min_s: u16,
    pub(crate) reaction_cd_max_s: u16,
    pub(crate) reaction_ready_at: Instant, // trước thời điểm này không phát phản ứng mới (trừ tức giận)
    pub(crate) auto_pause: bool,   // cho phép tự ẩn khi toàn màn hình / khóa máy
    pub(crate) auto_paused: bool,  // đang tự ẩn vì lý do trên (khác `paused` của tray)
    pub(crate) paused: bool,  // pet đang ẩn trong tray
    pub(crate) walk_dir: f64, // 0 = đứng yên, ±1 = hướng dọc theo mặt đang bám
    pub(crate) facing_sent: f64, // hướng nhìn (±1, theo hệ trục của sprite) đã báo cho frontend lần gần nhất
    pub(crate) swing_dir_sent: f64, // hướng đu (±1, theo màn hình) đã báo lần gần nhất; 0 = đu mới, chưa biết
    pub(crate) swing: Option<WebSwing>,
    pub(crate) flight: Option<Flight>,        // chuyến bay đang diễn ra (kỹ năng Bay)
    pub(crate) fly_sent: (f64, f64, f64),     // (side, lean, dir) đã báo frontend lần gần nhất
    pub(crate) ceiling_web: Option<CeilingWeb>,
    pub(crate) next_change: Instant, // thời điểm đổi hành vi kế tiếp
    pub(crate) rng: u64,
    /// Vị trí đứng yên gần nhất (x, y) để nhớ qua lần mở app sau; `None` = chưa có.
    pub(crate) last_pos: Option<(f64, f64)>,
    // --- để chuột gần nhân vật một lúc → chào ---
    pub(crate) dwell_since: Option<Instant>,
    pub(crate) dwell_last: Option<Instant>,
    pub(crate) dwell_anchor: Option<(f64, f64)>,
    pub(crate) dwell_fired: bool,
    pub(crate) dwell_pending: bool,
}

pub(crate) struct PetState(pub(crate) Mutex<Sim>);

impl Sim {
    pub(crate) fn new(seed: u64) -> Self {
        Sim {
            cfg: Config::default(),
            geo: None,
            insets: Insets::default(),
            size: SIZE_DEFAULT,
            body: Body::at(0.0, 0.0, 0.0, 0.0),
            active: false,
            dragging: false,
            recall: None,
            drag_offset: (0.0, 0.0),
            samples: VecDeque::new(),
            spin: SpinTracker::default(),
            last_tick: Instant::now(),
            wander: true,
            skill: SpecialSkill::default(),
            activity_level: ActivityLevel::Normal,
            web_swing_enabled: true,
            web_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            fly_chance: FLY_CHANCE_DEFAULT,
            fly_speed_pct: FLY_SPEED_PCT_DEFAULT,
            trail: Default::default(),
            fly_orbit_loops: 1,
            fly_trail_style: 0,
            fly_trail_color: 0xFFD54A,
            throw_wall_stop: true,
            fly_arc_chance: FLY_ARC_CHANCE_DEFAULT,
            fly_sine_chance: FLY_SINE_CHANCE_DEFAULT,
            fly_circle_chance: FLY_CIRCLE_CHANCE_DEFAULT,
            fly_cursor_orbit_chance: FLY_CURSOR_ORBIT_CHANCE_DEFAULT,
            fly_circle_radius_min_px: FLY_CIRCLE_RADIUS_MIN_PX,
            fly_circle_radius_max_px: FLY_CIRCLE_RADIUS_MAX_PX,
            tele_normal_chance: TELE_NORMAL_CHANCE_DEFAULT,
            tele_combo_chance: TELE_COMBO_CHANCE_DEFAULT,
            tele_combo_hops: TELE_COMBO_HOPS_DEFAULT,
            tele_cursor_chance: TELE_CURSOR_CHANCE_DEFAULT,
            tele_hover_s: TELE_HOVER_S_DEFAULT,
            tele_poll_s: TELE_POLL_S_DEFAULT,
            tele_carry_enabled: false,
            tele_carry_chance: TELE_CARRY_CHANCE_DEFAULT,
            tele_flash_style: TELE_FLASH_STYLE_DEFAULT,
            tele_flash_color: TELE_FLASH_COLOR_DEFAULT,
            teleport: None,
            pad_held: Pad::default(),
            pad_air: Pad::default(),
            snap_view: None,
            tele_art_ms: None,
            tele_art_pending: false,
            tele_art_override: None,
            tele_flashes: Vec::new(),
            ceiling_web_enabled: true,
            ceiling_web_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_break_chance: 10,
            ceiling_edge_swing_enabled: true,
            ceiling_edge_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            pet_fps: PET_FPS_DEFAULT,
            web_fps: WEB_FPS_DEFAULT,
            window_perch: true,
            platform: None,
            platforms: Vec::new(),
            platforms_at: None,
            perch_checked_at: Instant::now(),
            perch_scanned_at: Instant::now(),
            sleep_enabled: true,
            sleep_idle_min: SLEEP_IDLE_MIN_DEFAULT,
            night_sleep: true,
            night_start: NIGHT_START_DEFAULT,
            night_end: NIGHT_END_DEFAULT,
            sleep_stage: SleepStage::Awake,
            last_touch: Instant::now(),
            sleep_checked_at: Instant::now(),
            greet_enabled: true,
            greet_away_min: GREET_AWAY_MIN_DEFAULT,
            greet_at: None,
            wake_pending: false,
            chase_enabled: true,
            chase_chance: CHASE_CHANCE_DEFAULT,
            chase_min_s: CHASE_MIN_S_DEFAULT,
            chase_still_s: CHASE_STILL_S_DEFAULT,
            chase_max_s: CHASE_MAX_S_DEFAULT,
            startle_enabled: true,
            web_pull_enabled: false,
            web_pull_chance: WEB_PULL_CHANCE_DEFAULT,
            cursor_zone_pct: CURSOR_ZONE_PCT_DEFAULT,
            cursor: CursorTrack::default(),
            chase: None,
            pull: None,
            pull_tune: crate::common::settings::PullTuning::default(),
            minimize_enabled: false,
            minimize_chance: MINIMIZE_CHANCE_DEFAULT,
            minimize_cd_s: MINIMIZE_CD_S_DEFAULT,
            min_hunt: None,
            min_cooldown_until: None,
            walk_speed_mult: 1.0,
            reaction_cd_min_s: REACTION_CD_MIN_S_DEFAULT,
            reaction_cd_max_s: REACTION_CD_MAX_S_DEFAULT,
            reaction_ready_at: Instant::now(),
            auto_pause: true,
            auto_paused: false,
            paused: false,
            walk_dir: 0.0,
            facing_sent: 1.0,
            swing_dir_sent: 0.0,
            swing: None,
            flight: None,
            fly_sent: (f64::NAN, f64::NAN, 0.0),
            ceiling_web: None,
            next_change: Instant::now(),
            rng: seed,
            last_pos: None,
            dwell_since: None,
            dwell_last: None,
            dwell_anchor: None,
            dwell_fired: false,
            dwell_pending: false,
        }
    }

    /// Đặt FPS (đã kẹp trong giới hạn). FPS thấp thì cho phép dt lớn hơn để chuyển động
    /// không bị chậm lại (physics vẫn chặn dt tối đa để khỏi "nhảy cóc").
    pub(crate) fn set_fps(&mut self, pet_fps: u16, web_fps: u16) {
        self.pet_fps = pet_fps.clamp(PET_FPS_MIN, PET_FPS_MAX);
        self.web_fps = web_fps.clamp(WEB_FPS_MIN, WEB_FPS_MAX);
        self.cfg.max_dt = (1.5 / f64::from(self.pet_fps)).max(0.05);
    }

    pub(crate) fn bounds(&self) -> Option<Bounds> {
        self.geo.map(|g| g.bounds(&self.insets))
    }

    /// Vừa dính vào tường / trần: đưa CỬA SỔ về sát mép thật (hình xoay chân về phía mép, nên cửa sổ phải sát mép).
    /// Toạ độ logic đổi ngay; cửa sổ thật được dời từ từ qua `display_pos` để không bị giật một cái.
    pub(crate) fn snap_to_edges(&mut self, now: Instant) {
        if let Some(b) = self.bounds() {
            let (ox, oy) = (self.body.x, self.body.y);
            self.body.x = ox.clamp(b.min_x, b.max_x);
            self.body.y = oy.clamp(b.min_y, b.floor_y);
            if (self.body.x - ox).abs() > 0.5 || (self.body.y - oy).abs() > 0.5 {
                self.snap_view = Some((now, ox, oy));
            }
        }
    }

    /// Vị trí để đặt cửa sổ pet. Ngay sau khi dính tường/trần, giữ cửa sổ ở chỗ cũ (ảnh Lăn đang hiện đúng chỗ) cho tới khi
    /// giao diện báo đã vẽ xong ảnh bám (`pet_snap_ready`, xoá `snap_view`) rồi mới dời về sát mép thật; nếu giao diện
    /// không báo thì tự dời sau `SNAP_HOLD_MAX_S`. Nhờ vậy không có khung hình nào ảnh Lăn nhảy vào trong hay thân xuyên qua tường.
    pub(crate) fn display_pos(&mut self, now: Instant) -> (f64, f64) {
        const SNAP_HOLD_MAX_S: f64 = 0.3;
        let Some((at, fx, fy)) = self.snap_view else { return (self.body.x, self.body.y) };
        if self.dragging
            || !self.body.settled
            || now.saturating_duration_since(at).as_secs_f64() >= SNAP_HOLD_MAX_S
        {
            self.snap_view = None;
            return (self.body.x, self.body.y);
        }
        (fx, fy)
    }

    pub(crate) fn set_sprite_pads(&mut self, held: Pad, air: Pad) {
        self.pad_held = held;
        self.pad_air = air;
    }

    /// Số ngẫu nhiên [0,1) bằng xorshift64 (không cần thêm thư viện).
    pub(crate) fn rnd(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(crate) fn rand_dur(&mut self, min_s: f64, max_s: f64) -> Duration {
        let r = self.rnd();
        Duration::from_secs_f64(min_s + r * (max_s - min_s))
    }

    pub(crate) fn schedule_rest(&mut self, now: Instant) {
        let multiplier = self.activity_level.rest_multiplier();
        let d = self.rand_dur(REST_MIN_S * multiplier, REST_MAX_S * multiplier);
        self.next_change = now + d;
    }

    /// Vị trí để nhớ: chỗ đang đứng yên nếu có, không thì vị trí đã nhớ lần trước.
    pub(crate) fn current_resting_pos(&self) -> Option<(f64, f64)> {
        if self.dragging || !self.body.settled || self.swing.is_some() || self.ceiling_web.is_some() || self.pull.is_some() {
            return self.last_pos;
        }
        Some((self.body.x, self.body.y))
    }

    /// Ghi nhớ vị trí nếu nhân vật đang đứng yên trên một mặt (không đang cầm / đu tơ / rơi).
    /// Trả `true` khi vị trí nhớ thay đổi (để biết có cần ghi file không).
    pub(crate) fn remember_position(&mut self) -> bool {
        let Some(p) = self.current_resting_pos() else { return false };
        let changed = self.last_pos.map_or(true, |o| (o.0 - p.0).abs() > 0.5 || (o.1 - p.1).abs() > 0.5);
        if changed {
            self.last_pos = Some(p);
        }
        changed
    }

    /// Mặt (sàn / tường / trần) mà một nhân vật đặt tại (x, y) sẽ bám vào; `None` nếu đang lơ lửng giữa màn hình.
    pub(crate) fn surface_at(&self, x: f64, y: f64) -> Option<crate::sim::physics::Surface> {
        use crate::sim::physics::Surface;
        let b = self.bounds()?;
        let (x, y) = (x.clamp(b.min_x, b.max_x), y.clamp(b.min_y, b.floor_y));
        const EPS: f64 = 1.5;
        if y >= b.floor_y - EPS {
            Some(Surface::Floor)
        } else if x <= b.min_x + EPS {
            Some(Surface::Left)
        } else if x >= b.max_x - EPS {
            Some(Surface::Right)
        } else if y <= b.min_y + EPS {
            Some(Surface::Ceiling)
        } else {
            None
        }
    }

    /// Mặt này có được báo cho giao diện không: chế độ nảy thì đứng trên sàn coi như không bám mặt nào.
    pub(crate) fn shown_surface(&self, sf: crate::sim::physics::Surface) -> bool {
        !(sf == crate::sim::physics::Surface::Floor && self.cfg.surface_mode == crate::sim::physics::SurfaceMode::Bounce)
    }

    /// Đặt nhân vật ngay tại (x, y) (kẹp vào vùng hoạt động). Nếu vị trí nằm đúng trên sàn / tường / trần
    /// thì đứng yên luôn ở đó (không rơi); còn lại (lơ lửng, hoặc đứng trên mép cửa sổ) thì rơi từ đúng chỗ đó.
    /// Trả mặt đang bám (nếu có) để báo cho giao diện.
    pub(crate) fn place_at(&mut self, x: f64, y: f64) -> Option<crate::sim::physics::Surface> {
        use crate::sim::physics::{Surface, SurfaceMode};
        let Some(b) = self.bounds() else {
            self.body = Body::at(x, y, 0.0, 0.0);
            return None;
        };
        let (x, y) = (x.clamp(b.min_x, b.max_x), y.clamp(b.min_y, b.floor_y));
        let surface = self.surface_at(x, y);
        let mut body = Body::at(x, y, 0.0, 0.0);
        let mut shown = None;
        if let Some(sf) = surface {
            body.settled = true;
            // ở chế độ nảy, đứng trên sàn thì không có `surface` (giống lúc vừa nảy xong)
            let keep = !(sf == Surface::Floor && self.cfg.surface_mode == SurfaceMode::Bounce);
            if keep {
                body.surface = Some(sf);
            }
            shown = Some(sf);
        }
        self.body = body;
        self.platform = None;
        self.swing = None;
        self.flight = None;
        self.teleport = None;
        self.ceiling_web = None;
        self.chase = None;
        self.pull = None;
        self.walk_dir = 0.0;
        self.active = surface.is_none(); // đứng yên thì nghỉ, lơ lửng thì cho rơi
        shown
    }

    /// Hiện lại sau khi ẩn: giữ nguyên chỗ đang đứng, KHÔNG rơi từ trên xuống.
    /// Nếu lúc ẩn nhân vật đang lơ lửng / đu tơ thì mới cho rơi như `wake`.
    pub(crate) fn reappear(&mut self) {
        if self.dragging {
            return;
        }
        if !self.body.settled {
            self.wake();
            return;
        }
        self.swing = None;
        self.flight = None;
        self.teleport = None;
        self.ceiling_web = None;
        self.chase = None;
        self.pull = None;
        self.active = false;
        self.walk_dir = 0.0;
        let now = Instant::now();
        self.touch(now);
        self.last_tick = now;
        self.schedule_rest(now);
    }

    /// Cho pet rơi lại từ vị trí hiện tại (sau khi đổi chế độ / vùng / size / hiện lại).
    pub(crate) fn wake(&mut self) {
        if self.dragging {
            return;
        }
        self.recall = None;
        self.swing = None;
        self.flight = None;
        self.teleport = None;
        self.ceiling_web = None;
        self.chase = None;
        self.platform = None; // rơi lại từ vị trí hiện tại (có thể đáp lại lên cửa sổ)
        self.body = Body::at(self.body.x, self.body.y, 0.0, 0.0);
        self.active = true;
        self.walk_dir = 0.0;
        let now = Instant::now();
        self.touch(now); // đổi cài đặt/hiện lại pet → tỉnh dậy
        self.last_tick = now;
        self.schedule_rest(now);
    }
}
#[cfg(test)]
mod position_tests;