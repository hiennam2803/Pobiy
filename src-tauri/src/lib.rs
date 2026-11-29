mod physics;

use physics::{clamp, limit_speed, step, Body, Bounds, Config, Surface, SurfaceMode};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, RunEvent, State, WebviewWindow,
};

#[cfg(windows)]
use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWINDOWATTRIBUTE,
    },
};

#[cfg(windows)]
mod native_overlay;

// ====== Cấu hình chỉnh tại đây ======
const FOOT_OFFSET: f64 = 0.0;
const START_Y_MARGIN: f64 = 0.0;
const THROW_WINDOW_MS: u128 = 80;
const THROW_SCALE: f64 = 1.0;
const TICK: Duration = Duration::from_millis(8);
const IDLE_TICK: Duration = Duration::from_millis(30);
const INSET_MIN: f64 = -400.0; // cho phép nới vùng ra ngoài màn hình tối đa 400px
const INSET_MAX: f64 = 1500.0;
const SIZE_MIN: f64 = 24.0;
const SIZE_MAX: f64 = 200.0;
const SIZE_DEFAULT: f64 = 40.0;

// --- Hành vi đi lại ---
const REST_MIN_S: f64 = 2.0; // nghỉ giữa các lần đi (giây)
const REST_MAX_S: f64 = 6.0;
const WALK_MIN_S: f64 = 1.5; // mỗi lần đi kéo dài (giây)
const WALK_MAX_S: f64 = 4.0;
const WALK_CHANCE: f64 = 0.7; // xác suất đi sau khi nghỉ xong (còn lại nghỉ tiếp)
const WALK_SPEED_PER_SIZE: f64 = 1.2; // tốc độ = cỡ pet × hệ số này (px/s)
const EDGE_MARGIN: f64 = 30.0; // gần mép hơn mức này thì chọn hướng ra xa mép
const WEB_SWING_CHANCE_DEFAULT: u8 = 5;
const WEB_SWING_DAMPING: f64 = 0.03;
const WEB_SWING_LAUNCH_MARGIN: f64 = 1.2; // khi bắn tơ, chiều cao release_y phải cao hơn anchor_y × margin
const WEB_SWING_RELEASE_ANGLES: [f64; 7] = [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8];
// =====================================

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ActivityLevel {
    High,
    Normal,
    Lazy,
}

impl Default for ActivityLevel {
    fn default() -> Self {
        Self::High
    }
}

impl ActivityLevel {
    fn rest_multiplier(self) -> f64 {
        match self {
            Self::High => 1.0,
            Self::Normal => 2.0,
            Self::Lazy => 4.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SwingStep {
    Tethered,
    Released,
    Attached(Surface),
}

#[derive(Clone, Copy)]
struct WebSwing {
    anchor_x: f64,
    anchor_y: f64,
    length: f64,
    angle: f64,
    angular_velocity: f64,
    release_angle: f64,
    target_surface: Surface,
    target_x: f64,
    target_y: f64,
    target_length: f64,
    reel_speed: f64,
}

#[derive(Clone, Copy)]
struct CeilingWeb {
    anchor_x: f64,
    anchor_y: f64,
    x: f64,
    top_y: f64,
    bottom_y: f64,
    started_at: Instant,
    travel_time: Duration,
    hang_time: Duration,
    breaks: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct SwingLine {
    anchor_x: f64,
    anchor_y: f64,
    pet_x: f64,
    pet_y: f64,
}

/// Lề vùng hoạt động (logical px). Dương = thu hẹp vào trong, âm = nới ra ngoài màn hình.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct Insets {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    mode: String,
    insets: Insets,
    size: f64,
    wander: bool,
    activity_level: ActivityLevel,
    web_swing_enabled: bool,
    web_swing_chance: u8,
    ceiling_web_enabled: bool,
    ceiling_web_chance: u8,
    ceiling_web_break_chance: u8,
    ceiling_edge_swing_enabled: bool,
    ceiling_edge_swing_chance: u8,
}
impl Default for Saved {
    fn default() -> Self {
        Saved {
            mode: "bounce".into(),
            insets: Insets::default(),
            size: SIZE_DEFAULT,
            wander: true,
            activity_level: ActivityLevel::High,
            web_swing_enabled: true,
            web_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_enabled: true,
            ceiling_web_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_break_chance: 10,
            ceiling_edge_swing_enabled: true,
            ceiling_edge_swing_chance: WEB_SWING_CHANCE_DEFAULT,
        }
    }
}

/// Số đo màn hình, đo MỘT LẦN rồi cache (logical px).
#[derive(Clone, Copy)]
struct Geo {
    scale: f64,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    pw: f64, // kích thước thật của cửa sổ pet
    ph: f64,
}

impl Geo {
    fn bounds(&self, i: &Insets) -> Bounds {
        let min_x = self.left + i.left - FOOT_OFFSET;
        let min_y = self.top + i.top - FOOT_OFFSET;
        let max_x = (self.left + self.width - self.pw - i.right + FOOT_OFFSET).max(min_x);
        let floor_y = (self.top + self.height - self.ph - i.bottom + FOOT_OFFSET).max(min_y);
        Bounds { min_x, max_x, min_y, floor_y }
    }
}

fn geometry(w: &WebviewWindow) -> Option<Geo> {
    let scale = w.scale_factor().ok()?;
    let size = w.outer_size().ok()?;
    let wa = w.primary_monitor().ok()??.work_area().clone();
    Some(Geo {
        scale,
        left: wa.position.x as f64 / scale,
        top: wa.position.y as f64 / scale,
        width: wa.size.width as f64 / scale,
        height: wa.size.height as f64 / scale,
        pw: size.width as f64 / scale,
        ph: size.height as f64 / scale,
    })
}

fn put(w: &WebviewWindow, scale: f64, x: f64, y: f64) {
    let _ = w.set_position(PhysicalPosition::new(
        (x * scale).round() as i32,
        (y * scale).round() as i32,
    ));
}

/// Đổi kích thước cửa sổ pet. Đặt min_size = size để Windows không ép cửa sổ to hơn.
fn apply_size(w: &WebviewWindow, size: f64) {
    let _ = w.set_min_size(Some(LogicalSize::new(size, size)));
    let _ = w.set_size(LogicalSize::new(size, size));
}

/// Kích thước THẬT của cửa sổ sau khi đổi (logical px).
fn measure_size(w: &WebviewWindow, scale: f64) -> Option<(f64, f64)> {
    let s = w.outer_size().ok()?;
    Some((s.width as f64 / scale, s.height as f64 / scale))
}

struct Sim {
    cfg: Config,
    geo: Option<Geo>,
    insets: Insets,
    size: f64,
    body: Body,
    active: bool,
    dragging: bool,
    drag_offset: (f64, f64),
    samples: VecDeque<(Instant, f64, f64)>,
    last_tick: Instant,
    // --- hành vi ---
    wander: bool,         // bật/tắt tự đi lại
    activity_level: ActivityLevel,
    web_swing_enabled: bool,
    web_swing_chance: u8,
    ceiling_web_enabled: bool,
    ceiling_web_chance: u8,
    ceiling_web_break_chance: u8,
    ceiling_edge_swing_enabled: bool,
    ceiling_edge_swing_chance: u8,
    paused: bool,         // pet đang ẩn trong tray
    walk_dir: f64,        // 0 = đứng yên, ±1 = hướng dọc theo mặt đang bám
    swing: Option<WebSwing>,
    ceiling_web: Option<CeilingWeb>,
    next_change: Instant, // thời điểm đổi hành vi kế tiếp
    rng: u64,
}

impl Sim {
    fn bounds(&self) -> Option<Bounds> {
        self.geo.map(|g| g.bounds(&self.insets))
    }

    /// Số ngẫu nhiên [0,1) bằng xorshift64 (không cần thêm thư viện).
    fn rnd(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    fn rand_dur(&mut self, min_s: f64, max_s: f64) -> Duration {
        let r = self.rnd();
        Duration::from_secs_f64(min_s + r * (max_s - min_s))
    }

    fn schedule_rest(&mut self, now: Instant) {
        let multiplier = self.activity_level.rest_multiplier();
        let d = self.rand_dur(REST_MIN_S * multiplier, REST_MAX_S * multiplier);
        self.next_change = now + d;
    }

    fn try_start_web_swing(&mut self, now: Instant) -> bool {
        let Some(surface @ (Surface::Left | Surface::Right)) = self.body.surface else {
            return false;
        };
        let (Some(geo), Some(bounds)) = (self.geo, self.bounds()) else {
            return false;
        };

        let center_y = self.body.y + geo.ph / 2.0;
        let wall_fraction = (center_y - bounds.min_y) / (bounds.floor_y - bounds.min_y).max(1.0);
        if !(0.3..=0.7).contains(&wall_fraction) {
            return false;
        }

        let wall_span = bounds.max_x - bounds.min_x;
        let anchor_x = match surface {
            Surface::Left => bounds.min_x + geo.pw / 2.0 + wall_span / 3.0,
            Surface::Right => bounds.max_x + geo.pw / 2.0 - wall_span / 3.0,
            Surface::Floor | Surface::Ceiling => return false,
        };
        let anchor_y = bounds.min_y;
        let center_x = self.body.x + geo.pw / 2.0;
        let dx = center_x - anchor_x;
        let dy = center_y - anchor_y;
        let length = dx.hypot(dy);
        let max_center_y = bounds.floor_y + geo.ph / 2.0;
        if length <= 0.0 || anchor_y + length > max_center_y {
            return false;
        }
        let release_y = geo.top + geo.height / 3.0;
        if release_y <= anchor_y {
            return false;
        }
        let launch_speed = web_swing_initial_speed(self.cfg.gravity, center_y, release_y);
        let direction = if surface == Surface::Left { 1.0 } else { -1.0 };
        let release_angle = WEB_SWING_RELEASE_ANGLES
            [(self.rnd() * WEB_SWING_RELEASE_ANGLES.len() as f64) as usize];

        self.swing = Some(WebSwing {
            anchor_x,
            anchor_y,
            length,
            angle: dx.atan2(dy),
            angular_velocity: direction * launch_speed / length,
            release_angle,
            target_surface: if surface == Surface::Left { Surface::Right } else { Surface::Left },
            target_x: 0.0,
            target_y: 0.0,
            target_length: 0.0,
            reel_speed: 0.0,
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.active = true;
        self.last_tick = now;
        true
    }

    fn try_start_ceiling_web(&mut self, now: Instant) -> bool {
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
        let max_drop = (geo.height * 2.0 / 5.0).min((bounds.floor_y - top_y).max(0.0));
        let min_drop = (geo.height / 5.0).min(max_drop);
        let drop = min_drop + self.rnd() * (max_drop - min_drop);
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
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.active = true;
        self.last_tick = now;
        true
    }

    fn try_start_floor_edge_swing(&mut self, now: Instant) -> bool {
        let on_floor = self.body.settled
            && matches!(self.body.surface, None | Some(Surface::Floor));
        if !on_floor {
            return false;
        }
        let (Some(geo), Some(bounds)) = (self.geo, self.bounds()) else {
            return false;
        };

        let center_x = self.body.x + geo.pw / 2.0;
        let center_y = self.body.y + geo.ph / 2.0;
        let target_surface = Surface::Ceiling;
        let min_center_x = bounds.min_x + geo.pw / 2.0;
        let max_center_x = bounds.max_x + geo.pw / 2.0;
        let center_x_span = max_center_x - min_center_x;
        let safe_min_x = min_center_x + center_x_span / 6.0;
        let safe_max_x = max_center_x - center_x_span / 6.0;
        let mut target_x = safe_min_x + self.rnd() * (safe_max_x - safe_min_x);
        if (target_x - center_x).abs() < geo.pw {
            target_x = if target_x < (safe_min_x + safe_max_x) / 2.0 {
                (target_x - geo.pw * 2.0).max(safe_min_x)
            } else {
                (target_x + geo.pw * 2.0).min(safe_max_x)
            };
        }
        let target_y = bounds.min_y + geo.ph / 2.0;

        let dx = center_x - target_x;
        let dy = center_y - target_y;
        let length = dx.hypot(dy);
        let target_length = (geo.pw * 0.3).min(length * 0.5);
        if length <= target_length {
            return false;
        }
        let reel_time = self.rand_dur(2.5, 4.5).as_secs_f64();
        let reel_speed = (length - target_length) / reel_time;
        let angular_velocity = if dx.abs() > 0.001 {
            dx.signum() * 250.0 / length
        } else {
            0.0
        };
        let release_angle = WEB_SWING_RELEASE_ANGLES
            [(self.rnd() * WEB_SWING_RELEASE_ANGLES.len() as f64) as usize];
        self.swing = Some(WebSwing {
            anchor_x: target_x,
            anchor_y: target_y,
            length,
            angle: dx.atan2(dy),
            angular_velocity,
            release_angle,
            target_surface,
            target_x,
            target_y,
            target_length,
            reel_speed,
        });
        self.body.settled = false;
        self.walk_dir = 0.0;
        self.active = true;
        self.last_tick = now;
        true
    }

    /// Cho pet rơi lại từ vị trí hiện tại (sau khi đổi chế độ / vùng / size / hiện lại).
    fn wake(&mut self) {
        if self.dragging {
            return;
        }
        self.swing = None;
        self.ceiling_web = None;
        self.body = Body::at(self.body.x, self.body.y, 0.0, 0.0);
        self.active = true;
        self.walk_dir = 0.0;
        let now = Instant::now();
        self.last_tick = now;
        self.schedule_rest(now);
    }

    /// Bộ lập lịch hành vi. Trả về tên animation cần đổi (nếu có).
    fn behavior_tick(&mut self, now: Instant) -> Option<&'static str> {
        if !self.wander || self.paused || self.dragging {
            return None;
        }
        if self.swing.is_some() || self.ceiling_web.is_some() {
            return None;
        }
        let grounded = self.body.settled;
        if !grounded {
            self.walk_dir = 0.0;
            return None;
        }
        if now < self.next_change {
            return None;
        }
        if self.walk_dir != 0.0 {
            // hết giờ đi → dừng lại nghỉ
            self.walk_dir = 0.0;
            self.active = false;
            self.schedule_rest(now);
            return Some("idle");
        }
        // hết giờ nghỉ → đi hoặc nghỉ tiếp
        if self.body.settled
            && matches!(self.body.surface, None | Some(Surface::Floor))
            && self.ceiling_edge_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_edge_swing_chance)
            && self.try_start_floor_edge_swing(now)
        {
            return Some("swing");
        }
        if self.body.surface == Some(Surface::Ceiling)
            && self.ceiling_web_enabled
            && self.rnd() * 100.0 < f64::from(self.ceiling_web_chance)
            && self.try_start_ceiling_web(now)
        {
            return Some("swing");
        }
        if self.web_swing_enabled
            && self.rnd() * 100.0 < f64::from(self.web_swing_chance)
            && self.try_start_web_swing(now)
        {
            return Some("swing");
        }
        if self.rnd() < WALK_CHANCE {
            let b = self.bounds()?;
            let surface = self.body.surface.unwrap_or(Surface::Floor);
            let (position, min, max) = match surface {
                Surface::Floor | Surface::Ceiling => (self.body.x, b.min_x, b.max_x),
                Surface::Left | Surface::Right => (self.body.y, b.min_y, b.floor_y),
            };
            let dir = if position - min < EDGE_MARGIN {
                1.0
            } else if max - position < EDGE_MARGIN {
                -1.0
            } else if self.rnd() < 0.5 {
                -1.0
            } else {
                1.0
            };
            self.walk_dir = dir;
            self.active = true;
            self.last_tick = now;
            let d = self.rand_dur(WALK_MIN_S, WALK_MAX_S);
            self.next_change = now + d;
            Some("walk")
        } else {
            self.schedule_rest(now);
            None
        }
    }
}

struct PetState(Mutex<Sim>);

fn emit_surface(w: &WebviewWindow, s: Option<&str>) {
    let _ = w.emit("pet-surface", s);
}

/// "idle" | "roll" | "walk": frontend dùng để đổi animation.
fn emit_anim(w: &WebviewWindow, a: &str) {
    let _ = w.emit("pet-anim", a);
}

fn emit_upright(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        emit_surface(&w, None);
        emit_anim(&w, "idle");
    }
}

// ---------------- Lưu / đọc cài đặt ----------------
fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.json"))
}

fn load_saved(app: &AppHandle) -> Saved {
    settings_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, s: &Sim) {
    let saved = Saved {
        mode: s.cfg.surface_mode.as_str().into(),
        insets: s.insets,
        size: s.size,
        wander: s.wander,
        activity_level: s.activity_level,
        web_swing_enabled: s.web_swing_enabled,
        web_swing_chance: s.web_swing_chance,
        ceiling_web_enabled: s.ceiling_web_enabled,
        ceiling_web_chance: s.ceiling_web_chance,
        ceiling_web_break_chance: s.ceiling_web_break_chance,
        ceiling_edge_swing_enabled: s.ceiling_edge_swing_enabled,
        ceiling_edge_swing_chance: s.ceiling_edge_swing_chance,
    };
    if let (Some(p), Ok(t)) = (settings_path(app), serde_json::to_string_pretty(&saved)) {
        let _ = std::fs::write(p, t);
    }
}

// ---------------- Windows: tắt viền / bo góc DWM ----------------
#[cfg(windows)]
unsafe fn set_attr<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: &T, name: &str, when: &str) {
    match DwmSetWindowAttribute(
        hwnd,
        attr,
        value as *const T as *const _,
        std::mem::size_of::<T>() as u32,
    ) {
        Ok(()) => eprintln!("[POBIY] ({when}) DWM {name}: OK"),
        Err(e) => eprintln!("[POBIY] ({when}) DWM {name}: LỖI {e}"),
    }
}

#[cfg(windows)]
fn remove_dwm_frame(window: &WebviewWindow, when: &str) {
    let h = match window.hwnd() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("[POBIY] không lấy được HWND: {e}");
            return;
        }
    };
    let hwnd = HWND(h.0 as _);
    unsafe {
        set_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND, "CORNER", when);
        let no_border: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        set_attr(hwnd, DWMWA_BORDER_COLOR, &no_border, "BORDER", when);
    }
}

// ---------------- Lệnh: pet ----------------
#[tauri::command]
fn pet_ready(window: WebviewWindow, state: State<PetState>) -> Result<(), String> {
    let size = state.0.lock().unwrap().size;
    apply_size(&window, size);

    let geo = geometry(&window).ok_or("không đọc được kích thước cửa sổ/màn hình")?;
    eprintln!(
        "[POBIY] đo 1 lần: scale={} cửa sổ={:.1}x{:.1} work_area={:.0}x{:.0}",
        geo.scale, geo.pw, geo.ph, geo.width, geo.height
    );
    let b = geo.bounds(&state.0.lock().unwrap().insets);
    let (x, y) = (b.min_x + (b.max_x - b.min_x) / 2.0, b.min_y + START_Y_MARGIN);
    put(&window, geo.scale, x, y);
    window.show().map_err(|e| e.to_string())?;
    let _ = window.set_shadow(false);
    #[cfg(windows)]
    remove_dwm_frame(&window, "sau show");

    {
        let mut s = state.0.lock().unwrap();
        s.geo = Some(geo);
        s.body = Body::at(x, y, 0.0, 0.0);
        s.dragging = false;
        s.active = true;
        s.walk_dir = 0.0;
        let now = Instant::now();
        s.last_tick = now;
        s.schedule_rest(now);
    }
    emit_surface(&window, None);
    emit_anim(&window, "idle");
    Ok(())
}

#[tauri::command]
fn drag_start(app: AppHandle, window: WebviewWindow, state: State<PetState>) {
    let (Ok(cur), Ok(pos)) = (window.cursor_position(), window.outer_position()) else {
        return;
    };
    {
        let mut s = state.0.lock().unwrap();
        let Some(geo) = s.geo else { return }; // dùng số đo đã cache, không đo lại
        let (px, py) = (pos.x as f64 / geo.scale, pos.y as f64 / geo.scale);
        s.drag_offset = (cur.x / geo.scale - px, cur.y / geo.scale - py);
        s.body = Body::at(px, py, 0.0, 0.0);
        s.samples.clear();
        s.samples.push_back((Instant::now(), px, py));
        s.dragging = true;
        s.active = true;
        s.walk_dir = 0.0; // đang đi mà bị cầm thì thôi đi
        s.swing = None;
        s.ceiling_web = None;
        s.last_tick = Instant::now();
    }
    hide_swing_overlay(&app);
    emit_surface(&window, None);
    emit_anim(&window, "idle"); // đang bị cầm thì đứng yên
}

#[tauri::command]
fn drag_end(window: WebviewWindow, state: State<PetState>) {
    {
        let mut s = state.0.lock().unwrap();
        if !s.dragging {
            return;
        }
        let now = Instant::now();
        let (mut vx, mut vy) = (0.0, 0.0);
        if s.samples.len() >= 2 {
            let (t0, x0, y0) = *s.samples.front().unwrap();
            let (t1, x1, y1) = *s.samples.back().unwrap();
            let fresh = now.duration_since(t1).as_millis() <= THROW_WINDOW_MS;
            let dt = t1.duration_since(t0).as_secs_f64();
            if fresh && dt > 0.008 {
                vx = (x1 - x0) / dt * THROW_SCALE;
                vy = (y1 - y0) / dt * THROW_SCALE;
            }
        }
        (vx, vy) = limit_speed(vx, vy, s.cfg.max_speed);
        s.body = Body::at(s.body.x, s.body.y, vx, vy);
        s.samples.clear();
        s.dragging = false;
        s.active = true;
        s.last_tick = now;
    }
    emit_surface(&window, None);
    emit_anim(&window, "roll"); // buông ra thì lăn
}

// ---------------- Cài đặt ----------------
fn open_settings_window(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(
        app,
        "settings",
        tauri::WebviewUrl::App("index.html#settings".into()),
    )
    .title("POBIY – Cài đặt")
    .inner_size(480.0, 640.0)
    .resizable(false)
    .always_on_top(true)
    .center()
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn setup_swing_overlay(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let main = app.get_webview_window("main").ok_or(tauri::Error::WindowNotFound)?;
        let geo = geometry(&main).ok_or(tauri::Error::WindowNotFound)?;
        native_overlay::show(
            geo.left * geo.scale,
            geo.top * geo.scale,
            geo.width * geo.scale,
            geo.height * geo.scale,
        );
        Ok(())
    }
    #[cfg(not(windows))]
    {
    if app.get_webview_window("swing-overlay").is_some() {
        return Ok(());
    }
    let main = app.get_webview_window("main").ok_or(tauri::Error::WindowNotFound)?;
    let geo = geometry(&main).ok_or(tauri::Error::WindowNotFound)?;
    let overlay = tauri::WebviewWindowBuilder::new(
        app,
        "swing-overlay",
        tauri::WebviewUrl::App("index.html#swing-overlay".into()),
    )
    .title("POBIY web")
    .position(geo.left, geo.top)
    .inner_size(geo.width, geo.height)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .focused(false)
    .visible(false)
    .build()?;
    overlay.set_ignore_cursor_events(true)?;
    #[cfg(windows)]
    remove_dwm_frame(&overlay, "web overlay");
    Ok(())
    }
}

fn hide_swing_overlay(app: &AppHandle) {
    #[cfg(windows)]
    {
        let _ = app;
        native_overlay::hide();
    }
    #[cfg(not(windows))]
    {
    if let Some(overlay) = app.get_webview_window("swing-overlay") {
        if let Err(e) = overlay.close() {
            eprintln!("[POBIY] đóng overlay sợi tơ lỗi: {e}");
        }
    }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    mode: String,
    insets: Insets,
    screen_w: f64,
    screen_h: f64,
    pet_w: f64,
    pet_h: f64,
    pet_size: f64,
    wander: bool,
    activity_level: ActivityLevel,
    web_swing_enabled: bool,
    web_swing_chance: u8,
    ceiling_web_enabled: bool,
    ceiling_web_chance: u8,
    ceiling_web_break_chance: u8,
    ceiling_edge_swing_enabled: bool,
    ceiling_edge_swing_chance: u8,
}

#[tauri::command]
fn get_settings(state: State<PetState>) -> SettingsView {
    let s = state.0.lock().unwrap();
    SettingsView {
        mode: s.cfg.surface_mode.as_str().into(),
        insets: s.insets,
        screen_w: s.geo.map_or(1920.0, |g| g.width),
        screen_h: s.geo.map_or(1040.0, |g| g.height),
        pet_w: s.geo.map_or(s.size, |g| g.pw),
        pet_h: s.geo.map_or(s.size, |g| g.ph),
        pet_size: s.size,
        wander: s.wander,
        activity_level: s.activity_level,
        web_swing_enabled: s.web_swing_enabled,
        web_swing_chance: s.web_swing_chance,
        ceiling_web_enabled: s.ceiling_web_enabled,
        ceiling_web_chance: s.ceiling_web_chance,
        ceiling_web_break_chance: s.ceiling_web_break_chance,
        ceiling_edge_swing_enabled: s.ceiling_edge_swing_enabled,
        ceiling_edge_swing_chance: s.ceiling_edge_swing_chance,
    }
}

#[tauri::command]
fn set_mode(app: AppHandle, state: State<PetState>, mode: String) {
    {
        let mut s = state.0.lock().unwrap();
        s.cfg.surface_mode = SurfaceMode::parse(&mode);
        s.wake();
        save(&app, &s);
    }
    hide_swing_overlay(&app);
    emit_upright(&app);
}

/// Bật/tắt hành vi tự đi lại.
#[tauri::command]
fn set_wander(app: AppHandle, state: State<PetState>, enabled: bool) {
    {
        let mut s = state.0.lock().unwrap();
        s.wander = enabled;
        if !enabled {
            s.walk_dir = 0.0;
            s.swing = None;
            s.ceiling_web = None;
            if s.body.settled {
                s.active = false;
            }
        } else {
            let now = Instant::now();
            s.schedule_rest(now);
        }
        save(&app, &s);
    }
    if !enabled {
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
    }
}

#[tauri::command]
fn set_activity_level(app: AppHandle, state: State<PetState>, activity_level: ActivityLevel) {
    let mut s = state.0.lock().unwrap();
    s.activity_level = activity_level;
    if s.walk_dir == 0.0 && s.body.settled && s.wander {
        s.schedule_rest(Instant::now());
    }
    save(&app, &s);
}

#[tauri::command]
fn set_web_swing_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.web_swing_enabled = enabled;
    s.web_swing_chance = chance.min(100);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
fn set_ceiling_web_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    break_chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.ceiling_web_enabled = enabled;
    s.ceiling_web_chance = chance.min(100);
    s.ceiling_web_break_chance = break_chance.min(100);
    let cancel_drop = !enabled && s.ceiling_web.take().is_some();
    if commit {
        save(&app, &s);
    }
    if cancel_drop {
        s.body.surface = None;
        s.body.settled = false;
        s.active = true;
        drop(s);
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
        return;
    }
}

#[tauri::command]
fn set_ceiling_edge_swing_settings(
    app: AppHandle,
    state: State<PetState>,
    enabled: bool,
    chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.ceiling_edge_swing_enabled = enabled;
    s.ceiling_edge_swing_chance = chance.min(100);
    let cancel = !enabled
        && s.swing
            .as_ref()
            .is_some_and(|swing| swing.reel_speed > 0.0);
    if commit {
        save(&app, &s);
    }
    if cancel {
        s.swing = None;
        s.body.surface = None;
        s.body.settled = false;
        s.active = true;
        drop(s);
        hide_swing_overlay(&app);
        if let Some(w) = app.get_webview_window("main") {
            emit_anim(&w, "idle");
        }
    }
}

/// `commit = false` khi đang kéo (chỉ xem trước), `true` khi thả chuột (lưu file).
#[tauri::command]
fn set_insets(app: AppHandle, state: State<PetState>, insets: Insets, commit: bool) {
    {
        let mut s = state.0.lock().unwrap();
        s.insets = Insets {
            left: insets.left.clamp(INSET_MIN, INSET_MAX),
            right: insets.right.clamp(INSET_MIN, INSET_MAX),
            top: insets.top.clamp(INSET_MIN, INSET_MAX),
            bottom: insets.bottom.clamp(INSET_MIN, INSET_MAX),
        };
        if let Some(b) = s.bounds() {
            s.body.x = clamp(s.body.x, b.min_x, b.max_x);
            s.body.y = clamp(s.body.y, b.min_y, b.floor_y);
        }
        s.wake();
        if commit {
            save(&app, &s);
        }
    }
    hide_swing_overlay(&app);
    emit_upright(&app);
}

/// Trả về kích thước THẬT (w, h) của cửa sổ sau khi đổi, để UI vẽ đúng khung.
#[tauri::command]
fn set_size(app: AppHandle, state: State<PetState>, size: f64, commit: bool) -> (f64, f64) {
    let size = size.clamp(SIZE_MIN, SIZE_MAX).round();
    let Some(win) = app.get_webview_window("main") else {
        return (size, size);
    };
    apply_size(&win, size);

    let out;
    {
        let mut s = state.0.lock().unwrap();
        s.size = size;
        if let Some(mut g) = s.geo {
            if let Some((pw, ph)) = measure_size(&win, g.scale) {
                // giữ nguyên tâm ngang và vị trí chân
                s.body.x += (g.pw - pw) / 2.0;
                s.body.y += g.ph - ph;
                g.pw = pw;
                g.ph = ph;
                s.geo = Some(g);
            }
            if let Some(b) = s.bounds() {
                s.body.x = clamp(s.body.x, b.min_x, b.max_x);
                s.body.y = clamp(s.body.y, b.min_y, b.floor_y);
            }
            s.wake();
            put(&win, g.scale, s.body.x, s.body.y);
        }
        if commit {
            save(&app, &s);
        }
        out = s.geo.map_or((size, size), |g| (g.pw, g.ph));
    }
    hide_swing_overlay(&app);
    emit_upright(&app);
    out
}

fn advance_walk(
    body: &mut Body,
    walk_dir: &mut f64,
    distance: f64,
    bounds: &Bounds,
    follow_corners: bool,
) -> Option<Surface> {
    let surface = body.surface.unwrap_or(Surface::Floor);
    let (position, min, max) = match surface {
        Surface::Floor | Surface::Ceiling => (body.x, bounds.min_x, bounds.max_x),
        Surface::Left | Surface::Right => (body.y, bounds.min_y, bounds.floor_y),
    };
    let next = position + *walk_dir * distance;

    if follow_corners && (next < min || next > max) {
        let crossed_max = next > max;
        let overrun = if crossed_max { next - max } else { min - next };
        let (next_surface, next_dir, x, y) = match (surface, crossed_max) {
            (Surface::Floor, true) => (
                Surface::Right,
                -1.0,
                bounds.max_x,
                bounds.floor_y - overrun,
            ),
            (Surface::Floor, false) => (
                Surface::Left,
                -1.0,
                bounds.min_x,
                bounds.floor_y - overrun,
            ),
            (Surface::Right, true) => (
                Surface::Floor,
                -1.0,
                bounds.max_x - overrun,
                bounds.floor_y,
            ),
            (Surface::Right, false) => (
                Surface::Ceiling,
                -1.0,
                bounds.max_x - overrun,
                bounds.min_y,
            ),
            (Surface::Ceiling, true) => (
                Surface::Right,
                1.0,
                bounds.max_x,
                bounds.min_y + overrun,
            ),
            (Surface::Ceiling, false) => (
                Surface::Left,
                1.0,
                bounds.min_x,
                bounds.min_y + overrun,
            ),
            (Surface::Left, true) => (
                Surface::Floor,
                1.0,
                bounds.min_x + overrun,
                bounds.floor_y,
            ),
            (Surface::Left, false) => (
                Surface::Ceiling,
                1.0,
                bounds.min_x + overrun,
                bounds.min_y,
            ),
        };
        body.x = x;
        body.y = y;
        body.surface = Some(next_surface);
        *walk_dir = next_dir;
        return Some(next_surface);
    }

    let next = next.clamp(min, max);
    if next <= min {
        *walk_dir = 1.0;
    } else if next >= max {
        *walk_dir = -1.0;
    }
    match surface {
        Surface::Floor => {
            body.x = next;
            body.y = bounds.floor_y;
        }
        Surface::Ceiling => {
            body.x = next;
            body.y = bounds.min_y;
        }
        Surface::Left => {
            body.x = bounds.min_x;
            body.y = next;
        }
        Surface::Right => {
            body.x = bounds.max_x;
            body.y = next;
        }
    }
    None
}

fn web_swing_initial_speed(gravity: f64, center_y: f64, release_y: f64) -> f64 {
    let rise_needed = (center_y - release_y).max(0.0);
    ((2.0 * gravity * rise_needed).sqrt() * WEB_SWING_LAUNCH_MARGIN).max(120.0)
}

fn advance_web_swing(swing: &mut WebSwing, gravity: f64, dt: f64) -> SwingStep {
    if swing.reel_speed > 0.0 {
        swing.length = (swing.length - swing.reel_speed * dt).max(swing.target_length);
        if swing.length <= swing.target_length + 0.5 {
            return SwingStep::Attached(swing.target_surface);
        }
    }
    let angular_acceleration = -(gravity / swing.length) * swing.angle.sin();
    swing.angular_velocity =
        (swing.angular_velocity + angular_acceleration * dt) * (-WEB_SWING_DAMPING * dt).exp();
    swing.angle += swing.angular_velocity * dt;

    let velocity_x = swing.length * swing.angle.cos() * swing.angular_velocity;
    let velocity_y = -swing.length * swing.angle.sin() * swing.angular_velocity;
    if swing.reel_speed > 0.0 {
        return SwingStep::Tethered;
    }
    let target_direction = if swing.target_surface == Surface::Right { 1.0 } else { -1.0 };
    let moving_toward_target = match swing.target_surface {
        Surface::Right => velocity_x > 0.0,
        Surface::Left => velocity_x < 0.0,
        Surface::Floor | Surface::Ceiling => false,
    };
    if target_direction * swing.angle >= swing.release_angle
        && velocity_y < 0.0
        && moving_toward_target
    {
        return SwingStep::Released;
    }

    SwingStep::Tethered
}

// ---------------- Vòng lặp mô phỏng (thread nền) ----------------
fn spawn_sim_loop(app: AppHandle) {
    std::thread::spawn(move || loop {
        let Some(win) = app.get_webview_window("main") else {
            std::thread::sleep(IDLE_TICK);
            continue;
        };
        let state = app.state::<PetState>();

        // Lập lịch hành vi (kể cả lúc đứng yên) rồi xem có cần chạy tiếp không.
        let mut anim: Option<&'static str> = None;
        let (active, dragging) = {
            let mut s = state.0.lock().unwrap();
            anim = anim.or(s.behavior_tick(Instant::now()));
            (s.active, s.dragging)
        };
        let swing_started = anim == Some("swing");
        if let Some(a) = anim {
            emit_anim(&win, a);
        }
        if !active {
            std::thread::sleep(IDLE_TICK);
            continue;
        }
        let cursor = if dragging { win.cursor_position().ok() } else { None };

        let mut settled_surface: Option<Option<&'static str>> = None;
        let mut swing_line: Option<SwingLine> = None;
        let mut swing_finished = false;
        let mut swing_attached = false;
        let mut ceiling_web_finished = false;
        let mut ceiling_web_broken = false;
        let mut ceiling_web_break_anim: Option<&'static str> = None;
        let mut walked_surface: Option<&'static str> = None;
        let (scale, x, y) = {
            let mut s = state.0.lock().unwrap();
            let Some(geo) = s.geo else {
                drop(s);
                std::thread::sleep(IDLE_TICK);
                continue;
            };
            let b = geo.bounds(&s.insets);
            let now = Instant::now();
            let dt = now.duration_since(s.last_tick).as_secs_f64();
            s.last_tick = now;

            if s.dragging {
                if let Some(c) = cursor {
                    let nx = clamp(c.x / geo.scale - s.drag_offset.0, b.min_x, b.max_x);
                    let ny = clamp(c.y / geo.scale - s.drag_offset.1, b.min_y, b.floor_y);
                    s.body.x = nx;
                    s.body.y = ny;
                    s.samples.push_back((now, nx, ny));
                    while s.samples.len() > 2
                        && now.duration_since(s.samples.front().unwrap().0).as_millis()
                            > THROW_WINDOW_MS
                    {
                        s.samples.pop_front();
                    }
                }
            } else if let Some(web) = s.ceiling_web.take() {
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
                    web.bottom_y
                        + (web.top_y - web.bottom_y) * smooth((elapsed - hang_end) / travel)
                };

                s.body.x = web.x;
                s.body.y = y;
                s.body.vx = 0.0;
                s.body.vy = 0.0;
                s.body.settled = false;
                swing_line = Some(SwingLine {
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
                        ceiling_web_broken = true;
                        ceiling_web_break_anim = Some(if s.rnd() < 0.5 { "puzzled" } else { "angry" });
                    } else {
                        s.body.y = web.top_y;
                        s.body.settled = true;
                        s.body.surface = Some(Surface::Ceiling);
                        s.active = false;
                        s.schedule_rest(now);
                        ceiling_web_finished = true;
                        settled_surface = Some(Some(Surface::Ceiling.as_str()));
                    }
                } else {
                    s.ceiling_web = Some(web);
                }
            } else if let Some(mut swing) = s.swing.take() {
                let swing_dt = dt.max(0.0).min(s.cfg.max_dt);
                let previous_angle = swing.angle;
                let previous_angular_velocity = swing.angular_velocity;
                let outcome = advance_web_swing(&mut swing, s.cfg.gravity, swing_dt);
                let mut center_x = swing.anchor_x + swing.length * swing.angle.sin();
                let mut center_y = swing.anchor_y + swing.length * swing.angle.cos();
                if swing.reel_speed > 0.0 {
                    let min_center_x = b.min_x + geo.pw / 2.0;
                    let max_center_x = b.max_x + geo.pw / 2.0;
                    let min_center_y = b.min_y + geo.ph / 2.0;
                    let max_center_y = b.floor_y + geo.ph / 2.0;
                    if center_x < min_center_x
                        || center_x > max_center_x
                        || center_y < min_center_y
                        || center_y > max_center_y
                    {
                        swing.angle = previous_angle;
                        swing.angular_velocity = -previous_angular_velocity * 0.35;
                        center_x = swing.anchor_x + swing.length * swing.angle.sin();
                        center_y = swing.anchor_y + swing.length * swing.angle.cos();
                    }
                }
                s.body.x = center_x - geo.pw / 2.0;
                s.body.y = center_y - geo.ph / 2.0;
                s.body.settled = false;

                match outcome {
                    SwingStep::Released => {
                        s.body.vx = swing.length * swing.angle.cos() * swing.angular_velocity;
                        s.body.vy = -swing.length * swing.angle.sin() * swing.angular_velocity;
                        s.body.surface = None;
                        swing_finished = true;
                    }
                    SwingStep::Attached(surface) => {
                        s.body.x = swing.target_x - geo.pw / 2.0;
                        s.body.y = swing.target_y - geo.ph / 2.0;
                        s.body.vx = 0.0;
                        s.body.vy = 0.0;
                        s.body.settled = true;
                        s.body.surface = Some(surface);
                        s.active = false;
                        s.schedule_rest(now);
                        settled_surface = Some(Some(surface.as_str()));
                        swing_attached = true;
                    }
                    SwingStep::Tethered => s.swing = Some(swing),
                }

                swing_line = Some(SwingLine {
                    // Clip both ends to the work area so the web cannot be drawn
                    // through the taskbar or beyond either side of the monitor.
                    anchor_x: clamp(swing.anchor_x - geo.left, 0.0, geo.width),
                    anchor_y: clamp(swing.anchor_y - geo.top, 0.0, geo.height),
                    pet_x: clamp(s.body.x + geo.pw / 2.0 - geo.left, 0.0, geo.width),
                    // Sprite xoay 180° khi swing; tâm phần hình nhìn thấy nằm hơi cao hơn tâm cửa sổ.
                    pet_y: clamp(s.body.y + geo.ph * 0.43 - geo.top, 0.0, geo.height),
                });
            } else if s.walk_dir != 0.0 && s.body.settled {
                let step_px = s.walk_dir * geo.pw * WALK_SPEED_PER_SIZE * dt.min(s.cfg.max_dt);
                let follow_corners = s.body.surface.is_some();
                let changed_surface = {
                    let Sim { body, walk_dir, .. } = &mut *s;
                    advance_walk(body, walk_dir, step_px.abs(), &b, follow_corners)
                };
                if let Some(surface) = changed_surface {
                    walked_surface = Some(surface.as_str());
                }
            } else {
                s.body = step(&s.body, dt, &b, &s.cfg);
                if s.body.settled {
                    s.active = false;
                    s.schedule_rest(now); // vừa đáp xuống → nghỉ một lát rồi mới đi
                    settled_surface = Some(s.body.surface.map(|f| f.as_str()));
                }
            }
            (geo.scale, s.body.x, s.body.y)
        };

        put(&win, scale, x, y);
        if swing_started {
            if let Err(e) = setup_swing_overlay(&app) {
                eprintln!("[POBIY] tạo overlay sợi tơ lỗi: {e}");
            }
            #[cfg(not(windows))]
            if let Some(overlay) = app.get_webview_window("swing-overlay") {
                if let Err(e) = overlay.show() {
                    eprintln!("[POBIY] hiện overlay sợi tơ lỗi: {e}");
                }
            }
        }
        if let Some(line) = swing_line {
            #[cfg(windows)]
            native_overlay::draw(line, scale);
            #[cfg(not(windows))]
            if let Some(overlay) = app.get_webview_window("swing-overlay") {
                if let Err(e) = overlay.emit("swing-line", line) {
                    eprintln!("[POBIY] cập nhật sợi tơ lỗi: {e}");
                }
            }
        }
        if swing_finished {
            hide_swing_overlay(&app);
            emit_anim(&win, "roll");
        }
        if swing_attached {
            hide_swing_overlay(&app);
            emit_anim(&win, "idle");
        }
        if ceiling_web_finished {
            hide_swing_overlay(&app);
            emit_anim(&win, "idle");
        }
        if ceiling_web_broken {
            hide_swing_overlay(&app);
            emit_surface(&win, None);
            if let Some(animation) = ceiling_web_break_anim {
                emit_anim(&win, animation);
            }
        }
        if let Some(surface) = walked_surface {
            emit_surface(&win, Some(surface));
        }
        if let Some(surface) = settled_surface {
            emit_surface(&win, surface);
            emit_anim(&win, "idle"); // đứng yên thì về idle
        }
        std::thread::sleep(TICK);
    });
}

// ---------------- System tray ----------------
fn toggle_pet(app: &AppHandle, item: &MenuItem<tauri::Wry>) {
    let Some(w) = app.get_webview_window("main") else { return };
    let state = app.state::<PetState>();
    if w.is_visible().unwrap_or(true) {
        let _ = w.hide();
        {
            let mut s = state.0.lock().unwrap();
            s.active = false; // ẩn thì ngừng mô phỏng, đỡ tốn CPU
            s.paused = true;
            s.walk_dir = 0.0;
            s.swing = None;
            s.ceiling_web = None;
        }
        hide_swing_overlay(app);
        let _ = item.set_text("Hiện POBIY");
    } else {
        let _ = w.show();
        let _ = w.set_shadow(false);
        #[cfg(windows)]
        remove_dwm_frame(&w, "sau hiện lại");
        {
            let mut s = state.0.lock().unwrap();
            s.paused = false;
            s.wake(); // rơi lại từ vị trí cũ
        }
        hide_swing_overlay(app);
        emit_anim(&w, "idle");
        let _ = item.set_text("Ẩn POBIY");
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Cài đặt", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Ẩn POBIY", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &toggle, &quit])?;

    let toggle_item = toggle.clone();
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("POBIY")
        .menu(&menu)
        .show_menu_on_left_click(false) // chuột trái = mở cài đặt, chuột phải = menu
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "settings" => {
                if let Err(e) = open_settings_window(app) {
                    eprintln!("[POBIY] mở cài đặt lỗi: {e}");
                }
            }
            "toggle" => toggle_pet(app, &toggle_item),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = open_settings_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

// ---------------- Khởi chạy ----------------
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1; // xorshift không được seed = 0

    tauri::Builder::default()
        .manage(PetState(Mutex::new(Sim {
            cfg: Config::default(),
            geo: None,
            insets: Insets::default(),
            size: SIZE_DEFAULT,
            body: Body::at(0.0, 0.0, 0.0, 0.0),
            active: false,
            dragging: false,
            drag_offset: (0.0, 0.0),
            samples: VecDeque::new(),
            last_tick: Instant::now(),
            wander: true,
            activity_level: ActivityLevel::High,
            web_swing_enabled: true,
            web_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_enabled: true,
            ceiling_web_chance: WEB_SWING_CHANCE_DEFAULT,
            ceiling_web_break_chance: 10,
            ceiling_edge_swing_enabled: true,
            ceiling_edge_swing_chance: WEB_SWING_CHANCE_DEFAULT,
            paused: false,
            walk_dir: 0.0,
            swing: None,
            ceiling_web: None,
            next_change: Instant::now(),
            rng: seed,
        })))
        .invoke_handler(tauri::generate_handler![
            pet_ready, drag_start, drag_end, get_settings, set_mode, set_insets, set_size,
            set_wander,
            set_activity_level,
            set_web_swing_settings,
            set_ceiling_web_settings,
            set_ceiling_edge_swing_settings
        ])
        .setup(|app| {
            let saved = load_saved(app.handle());
            {
                let st = app.state::<PetState>();
                let mut s = st.0.lock().unwrap();
                s.cfg.surface_mode = SurfaceMode::parse(&saved.mode);
                s.insets = saved.insets;
                s.size = saved.size.clamp(SIZE_MIN, SIZE_MAX);
                s.wander = saved.wander;
                s.activity_level = saved.activity_level;
                s.web_swing_enabled = saved.web_swing_enabled;
                s.web_swing_chance = saved.web_swing_chance.min(100);
                s.ceiling_web_enabled = saved.ceiling_web_enabled;
                s.ceiling_web_chance = saved.ceiling_web_chance.min(100);
                s.ceiling_web_break_chance = saved.ceiling_web_break_chance.min(100);
                s.ceiling_edge_swing_enabled = saved.ceiling_edge_swing_enabled;
                s.ceiling_edge_swing_chance = saved.ceiling_edge_swing_chance.min(100);
            }
            #[cfg(windows)]
            match app.get_webview_window("main") {
                Some(w) => remove_dwm_frame(&w, "setup"),
                None => eprintln!("[POBIY] không tìm thấy cửa sổ 'main'"),
            }
            setup_tray(app)?;
            spawn_sim_loop(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building POBIY")
        .run(|_app, event| {
            // Chạy nền ở tray: không thoát khi hết cửa sổ.
            // Chỉ "Thoát" trong tray (app.exit) mới thoát hẳn.
            match event {
                RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
                #[cfg(windows)]
                RunEvent::Exit => native_overlay::shutdown(),
                _ => {}
            }
        });
}

#[cfg(test)]
mod walk_tests {
    use super::*;

    #[test]
    fn walking_crosses_each_corner_and_changes_surface() {
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let cases = [
            (Surface::Floor, 99.0, 100.0, 1.0, Surface::Right, 100.0, 99.0, -1.0),
            (Surface::Floor, 1.0, 100.0, -1.0, Surface::Left, 0.0, 99.0, -1.0),
            (Surface::Right, 100.0, 1.0, -1.0, Surface::Ceiling, 99.0, 0.0, -1.0),
            (Surface::Right, 100.0, 99.0, 1.0, Surface::Floor, 99.0, 100.0, -1.0),
            (Surface::Ceiling, 99.0, 0.0, 1.0, Surface::Right, 100.0, 1.0, 1.0),
            (Surface::Ceiling, 1.0, 0.0, -1.0, Surface::Left, 0.0, 1.0, 1.0),
            (Surface::Left, 0.0, 1.0, -1.0, Surface::Ceiling, 1.0, 0.0, 1.0),
            (Surface::Left, 0.0, 99.0, 1.0, Surface::Floor, 1.0, 100.0, 1.0),
        ];

        for (start, x, y, dir, expected, expected_x, expected_y, expected_dir) in cases {
            let mut body = Body {
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                settled: true,
                surface: Some(start),
            };
            let mut walk_dir = dir;
            let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, true);

            assert_eq!(changed, Some(expected));
            assert_eq!(body.surface, Some(expected));
            assert_eq!((body.x, body.y), (expected_x, expected_y));
            assert_eq!(walk_dir, expected_dir);
        }
    }

    #[test]
    fn bouncing_pet_reverses_at_floor_edge_without_attaching_to_wall() {
        let bounds = Bounds { min_x: 0.0, max_x: 100.0, min_y: 0.0, floor_y: 100.0 };
        let mut body = Body::at(99.0, 100.0, 0.0, 0.0);
        body.settled = true;
        let mut walk_dir = 1.0;

        let changed = advance_walk(&mut body, &mut walk_dir, 2.0, &bounds, false);

        assert_eq!(changed, None);
        assert_eq!(body.surface, None);
        assert_eq!((body.x, body.y), (100.0, 100.0));
        assert_eq!(walk_dir, -1.0);
    }

    #[test]
    fn web_swing_releases_at_the_highest_point_toward_the_target() {
        let cases: [(f64, Surface, f64); 2] =
            [(-0.5, Surface::Right, 1.0), (0.5, Surface::Left, -1.0)];

        for (angle, target_surface, target_direction) in cases {
            let length = 500.0;
            let center_y = length * angle.cos();
            let release_y = 350.0;
            let mut swing = WebSwing {
                anchor_x: 0.0,
                anchor_y: 0.0,
                length,
                angle,
                angular_velocity: target_direction
                    * web_swing_initial_speed(2200.0, center_y, release_y)
                    / length,
                release_angle: 0.65,
                target_surface,
                target_x: 0.0,
                target_y: 0.0,
                target_length: 0.0,
                reel_speed: 0.0,
            };
            let mut outcome = SwingStep::Tethered;
            for _ in 0..1000 {
                outcome = advance_web_swing(&mut swing, 2200.0, 0.008);
                if outcome != SwingStep::Tethered {
                    break;
                }
            }

            assert_eq!(outcome, SwingStep::Released);
            let velocity_x = swing.length * swing.angle.cos() * swing.angular_velocity;
            let velocity_y = -swing.length * swing.angle.sin() * swing.angular_velocity;
            assert!(target_direction * swing.angle >= swing.release_angle);
            assert!(velocity_x * target_direction > 0.0);
            assert!(velocity_y < 0.0);
            assert_eq!(swing.angle.signum(), target_direction);
        }
    }
}
