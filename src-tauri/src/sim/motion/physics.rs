//! Vật lý thuần (không phụ thuộc Tauri) để dễ test: `cargo test physics`.
//! Đơn vị: logical pixel, giây. Trục y hướng xuống.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceMode {
    /// Chạm tường/trần/sàn là dính luôn.
    #[allow(dead_code)]
    Stick,
    /// Nảy như bóng.
    Bounce,
}

impl SurfaceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SurfaceMode::Stick => "stick",
            SurfaceMode::Bounce => "bounce",
        }
    }
    pub fn parse(s: &str) -> SurfaceMode {
        if s == "stick" { SurfaceMode::Stick } else { SurfaceMode::Bounce }
    }
}

/// Mặt mà nhện đang bám (chỉ có ở chế độ Stick).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Floor,
    Left,
    Right,
    Ceiling,
}

impl Surface {
    pub fn as_str(self) -> &'static str {
        match self {
            Surface::Floor => "floor",
            Surface::Left => "left",
            Surface::Right => "right",
            Surface::Ceiling => "ceiling",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub surface_mode: SurfaceMode,
    pub gravity: f64,         // px/s^2
    pub bounce: f64,          // độ nảy khi chạm sàn, 0..1
    pub wall_bounce: f64,     // độ nảy khi chạm tường/trần, 0..1
    pub air_drag: f64,        // cản không khí (1/s)
    pub floor_friction: f64,  // ma sát trượt trên sàn (1/s)
    pub min_bounce_speed: f64, // vy dưới ngưỡng này thì thôi nảy (px/s)
    pub min_slide_speed: f64,  // vx dưới ngưỡng này thì dừng hẳn (px/s)
    pub max_speed: f64,       // giới hạn tốc độ khi ném (px/s)
    pub max_dt: f64,          // chặn dt để tránh "nhảy cóc" khi lag
}

impl Default for Config {
    fn default() -> Self {
        Config {
            surface_mode: SurfaceMode::Bounce,
            gravity: 2200.0,
            bounce: 0.45,
            wall_bounce: 0.6,
            air_drag: 0.15,
            floor_friction: 4.0,
            min_bounce_speed: 120.0,
            min_slide_speed: 20.0,
            max_speed: 3500.0,
            max_dt: 0.05,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,   // trần
    pub floor_y: f64, // sàn (cạnh trên của cửa sổ khi đứng trên sàn)
}

/// Phần trong suốt (px) giữa mép cửa sổ pet và hình nhân vật đang hiện, ở hai bên và phía trên.
/// Cửa sổ được nới theo ảnh LỚN nhất của model còn ảnh đang hiện thường nhỏ hơn và căn đáy–giữa, nên sàn không có
/// khe còn hai bên và trần thì có. Vùng kéo/quăng được nới ra ngoài màn hình đúng bằng khe này để HÌNH chạm mép.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub left: f64,
    pub right: f64,
    pub top: f64,
}

impl Bounds {
    /// Vùng cho CỬA SỔ khi hình nhân vật cần chạm đúng mép màn hình: lấn ra ngoài `pad` ở hai bên và trần (sàn giữ nguyên).
    pub fn padded(&self, pad: Pad) -> Bounds {
        Bounds { min_x: self.min_x - pad.left, max_x: self.max_x + pad.right, min_y: self.min_y - pad.top, floor_y: self.floor_y }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub x: f64,
    pub y: f64, // cạnh trên của cửa sổ
    pub vx: f64,
    pub vy: f64,
    pub settled: bool,
    pub surface: Option<Surface>,
}

impl Body {
    pub fn at(x: f64, y: f64, vx: f64, vy: f64) -> Body {
        Body { x, y, vx, vy, settled: false, surface: None }
    }
}

/// Một bước mô phỏng. Trả về Body mới.
pub fn step(body: &Body, dt_raw: f64, b: &Bounds, cfg: &Config) -> Body {
    if body.settled {
        return *body;
    }
    let dt = dt_raw.max(0.0).min(cfg.max_dt);

    let drag = (-cfg.air_drag * dt).exp();
    let mut vx = body.vx * drag;
    let mut vy = (body.vy + cfg.gravity * dt) * drag;
    let mut x = body.x + vx * dt;
    let mut y = body.y + vy * dt;

    let hit_left = x < b.min_x;
    let hit_right = x > b.max_x;
    let hit_ceil = y < b.min_y;
    let hit_floor = y >= b.floor_y;
    if hit_left {
        x = b.min_x;
    } else if hit_right {
        x = b.max_x;
    }
    if hit_ceil {
        y = b.min_y;
    }
    if hit_floor {
        y = b.floor_y;
    }

    if cfg.surface_mode == SurfaceMode::Stick && (hit_left || hit_right || hit_ceil || hit_floor) {
        let surface = if hit_left {
            Surface::Left
        } else if hit_right {
            Surface::Right
        } else if hit_ceil {
            Surface::Ceiling
        } else {
            Surface::Floor
        };
        return Body { x, y, vx: 0.0, vy: 0.0, settled: true, surface: Some(surface) };
    }

    if hit_left || hit_right {
        vx = -vx * cfg.wall_bounce;
    }
    if hit_ceil {
        vy = -vy * cfg.wall_bounce;
    }

    let mut on_floor = false;
    if hit_floor {
        if vy > cfg.min_bounce_speed {
            vy = -vy * cfg.bounce;
        } else {
            vy = 0.0;
            on_floor = true;
        }
    }

    if on_floor {
        vx *= (-cfg.floor_friction * dt).exp();
        if vx.abs() < cfg.min_slide_speed {
            return Body { x, y, vx: 0.0, vy: 0.0, settled: true, surface: None };
        }
    }
    Body { x, y, vx, vy, settled: false, surface: None }
}

pub fn clamp(v: f64, min: f64, max: f64) -> f64 {
    v.max(min).min(max)
}

/// Giới hạn độ lớn vector vận tốc (dùng khi ném).
pub fn limit_speed(vx: f64, vy: f64, max: f64) -> (f64, f64) {
    let s = vx.hypot(vy);
    if s <= max || s == 0.0 {
        return (vx, vy);
    }
    let k = max / s;
    (vx * k, vy * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: f64 = 800.0;
    fn bounds() -> Bounds {
        Bounds { min_x: 0.0, max_x: 800.0, min_y: 0.0, floor_y: FLOOR }
    }

    #[test]
    fn falls_bounces_and_settles_on_floor() {
        let cfg = Config::default();
        let mut b = Body::at(0.0, 0.0, 0.0, 0.0);
        let (mut max_y, mut bounced, mut prev_vy, mut frames) = (0.0f64, false, 0.0f64, 0);
        while !b.settled && frames < 100_000 {
            b = step(&b, 1.0 / 60.0, &bounds(), &cfg);
            max_y = max_y.max(b.y);
            if prev_vy > 0.0 && b.vy < 0.0 {
                bounced = true;
            }
            prev_vy = b.vy;
            frames += 1;
        }
        assert!(b.settled);
        assert_eq!(b.y, FLOOR);
        assert!(max_y <= FLOOR);
        assert!(bounced);
        assert!(frames < 600);
    }

    #[test]
    fn huge_dt_never_tunnels_through_floor() {
        let cfg = Config::default();
        let b = step(&Body::at(400.0, 799.0, 0.0, 5000.0), 10.0, &bounds(), &cfg);
        assert!(b.y <= FLOOR);
    }

    #[test]
    fn never_leaves_horizontal_bounds() {
        let cfg = Config::default();
        for vx in [-3500.0, 3500.0] {
            let mut b = Body::at(400.0, 100.0, vx, 0.0);
            for _ in 0..2000 {
                b = step(&b, 1.0 / 60.0, &bounds(), &cfg);
                assert!(b.x >= 0.0 && b.x <= 800.0);
            }
        }
    }

    #[test]
    fn stick_mode_sticks_to_right_wall() {
        let cfg = Config { surface_mode: SurfaceMode::Stick, ..Config::default() };
        let b = step(&Body::at(799.0, 100.0, 2000.0, 0.0), 1.0 / 60.0, &bounds(), &cfg);
        assert!(b.settled);
        assert_eq!(b.x, 800.0);
        assert_eq!(b.surface, Some(Surface::Right));
    }

    #[test]
    fn clamp_and_limit_speed() {
        assert_eq!(clamp(5.0, 0.0, 3.0), 3.0);
        assert_eq!(clamp(-1.0, 0.0, 3.0), 0.0);
        let (vx, vy) = limit_speed(6000.0, 8000.0, 5000.0);
        assert!((vx.hypot(vy) - 5000.0).abs() < 1e-6);
    }
}