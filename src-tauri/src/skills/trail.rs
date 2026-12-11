//! Vệt bay: nhớ vài vị trí gần nhất rồi đổi thành các chấm (x, y, bán kính, độ đậm).
use crate::sim::Sim;
use std::time::Instant;

const LIFE_S: f64 = 0.3;
/// Chỉ vẽ lại ~30 lần/giây để đỡ tốn CPU.
const FRAME_S: f64 = 0.032;

pub(crate) fn feed(s: &mut Sim, now: Instant) {
    let Some(g) = s.geo.filter(|_| s.fly_trail_style > 0) else { return };
    let age = |t: Instant| now.saturating_duration_since(t).as_secs_f64();
    if s.trail.back().map_or(false, |p| age(p.2) < FRAME_S) {
        return;
    }
    // nghỉ giữa hai chuyến thì bỏ vệt cũ
    if s.trail.back().map_or(false, |p| age(p.2) > 0.2) {
        s.trail.clear();
    }
    s.trail.push_back((s.body.x + g.pw / 2.0, s.body.y + g.ph / 2.0, now));
    while s.trail.front().map_or(false, |p| age(p.2) > LIFE_S) {
        s.trail.pop_front();
    }
    #[cfg(windows)]
    {
        let (style, size) = (s.fly_trail_style, g.pw);
        // tia sáng cần liền nét: chèn thêm điểm giữa
        let mut points: Vec<(f64, f64, Instant)> = Vec::with_capacity(s.trail.len() * 2);
        for &p in &s.trail {
            if let Some(&q) = points.last().filter(|_| style == 3) {
                points.push(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0, p.2));
            }
            points.push(p);
        }
        let dots = points.iter().enumerate().map(|(i, &(x, y, t))| {
            let old = (age(t) / LIFE_S).clamp(0.0, 1.0);
            let (dx, dy, r, a) = match style {
                1 => (0.0, 0.0, size * (0.07 + 0.13 * old), 0.35 * (1.0 - old)), // khói
                2 => {
                    // lấp lánh: lệch giả ngẫu nhiên theo vị trí nên không nhảy giữa các khung
                    let k = x * 12.9 + y * 78.2;
                    (k.sin() * size * 0.25, k.cos() * size * 0.25, size * 0.035, if i % 2 == 0 { 1.0 - old } else { 0.0 })
                }
                _ => (0.0, 0.0, size * 0.09 * (1.0 - old), 0.8 * (1.0 - old)), // tia sáng
            };
            [((x + dx - g.left) * g.scale) as f32, ((y + dy - g.top) * g.scale) as f32, (r * g.scale) as f32, a as f32]
        });
        use crate::skills::swing::native_overlay as o;
        o::show(g.left * g.scale, g.top * g.scale, g.width * g.scale, g.height * g.scale);
        o::trail(dots.collect(), s.fly_trail_color);
    }
}