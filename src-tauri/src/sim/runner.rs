//! Vòng lặp mô phỏng chạy ở thread nền: mỗi tick chọn đúng một pha (kéo / thả dây / đu tơ /
//! đi bộ / vật lý), rồi phát sự kiện + vẽ overlay sau khi đã nhả khoá.

use crate::skills::swing::ceiling::step_ceiling_web;
use crate::common::config::*;
use crate::common::perf;
use crate::common::events::{emit_anim, emit_surface, TickEvents};
use crate::sim::geometry::{put, Geo};
use crate::skills::swing::overlay::{hide_swing_overlay, setup_swing_overlay};
use crate::models::ModelState;
use crate::sim::physics::{clamp, step, Bounds};
use crate::sim::{PetState, Sim};
use crate::skills::walk::step_walk;
use crate::skills::swing::wall::step_swing;
#[cfg(windows)]
use crate::skills::swing::native_overlay;
use std::time::{Duration, Instant};
#[cfg(not(windows))]
use tauri::Emitter;
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};

/// Pet đang bị cầm: bám theo con trỏ và ghi mẫu để tính lực ném.
fn step_drag(
    s: &mut Sim,
    geo: &Geo,
    b: &Bounds,
    now: Instant,
    cursor: Option<PhysicalPosition<f64>>,
) {
    if let Some(c) = cursor {
        let nx = clamp(c.x / geo.scale - s.drag_offset.0, b.min_x, b.max_x);
        let ny = clamp(c.y / geo.scale - s.drag_offset.1, b.min_y, b.floor_y);
        s.body.x = nx;
        s.body.y = ny;
        s.samples.push_back((now, nx, ny));
        while s.samples.len() > 2
            && now.duration_since(s.samples.front().unwrap().0).as_millis() > THROW_WINDOW_MS
        {
            s.samples.pop_front();
        }
    }
}

/// Rơi / nảy / trượt theo vật lý.
fn step_physics(s: &mut Sim, b: &Bounds, now: Instant, dt: f64, ev: &mut TickEvents) {
    let prev = (s.body.x, s.body.y);
    let was_settled = s.body.settled;
    s.body = step(&s.body, dt, b, &s.cfg);
    // vừa rơi cắt qua mép trên một cửa sổ đang mở → đáp lên đó
    let landed_on_window = s.try_land_on_window(prev, now);
    if s.body.settled {
        if !was_settled && !landed_on_window {
            s.platform = None; // vừa đáp xuống sàn thật
        }
        s.active = false;
        s.schedule_rest(now); // vừa đáp xuống → nghỉ một lát rồi mới đi
        ev.settled_surface = Some(s.body.surface.map(|f| f.as_str()));
    }
}

/// Một khung sợi tơ gửi cho overlay webview (nền tảng không phải Windows): đoạn dây + kiểu vẽ.
#[cfg(not(windows))]
#[derive(Clone, serde::Serialize)]
struct SwingFrame {
    #[serde(flatten)]
    line: crate::skills::swing::wall::SwingLine,
    #[serde(flatten)]
    paint: crate::skills::swing::style::WebPaint,
}

/// Phát animation/overlay sau tick (đã nhả khoá).
fn publish(
    app: &AppHandle,
    win: &WebviewWindow,
    scale: f64,
    swing_started: bool,
    draw_web: bool,
    ev: TickEvents,
) {
    if swing_started {
        if let Err(e) = setup_swing_overlay(app) {
            eprintln!("[POBIY] tạo overlay sợi tơ lỗi: {e}");
        }
        #[cfg(not(windows))]
        if let Some(overlay) = app.get_webview_window("swing-overlay") {
            if let Err(e) = overlay.show() {
                eprintln!("[POBIY] hiện overlay sợi tơ lỗi: {e}");
            }
        }
    }
    if let Some(line) = ev.swing_line.filter(|_| draw_web) {
        // Kiểu tơ của model đang dùng (khoá models chỉ giữ trong chớp mắt, pet đã nhả khoá).
        let paint = app.state::<ModelState>().0.lock().unwrap().web_paint();
        #[cfg(windows)]
        native_overlay::draw(line, scale, paint);
        #[cfg(not(windows))]
        {
            let _ = scale;
            if let Some(overlay) = app.get_webview_window("swing-overlay") {
                if let Err(e) = overlay.emit("swing-line", SwingFrame { line, paint }) {
                    eprintln!("[POBIY] cập nhật sợi tơ lỗi: {e}");
                }
            }
        }
    }
    if ev.swing_finished {
        hide_swing_overlay(app);
        emit_anim(win, "roll");
    }
    if ev.swing_attached {
        hide_swing_overlay(app);
        emit_anim(win, "idle");
    }
    if ev.ceiling_web_finished {
        hide_swing_overlay(app);
        emit_anim(win, "idle");
    }
    if ev.ceiling_web_broken {
        hide_swing_overlay(app);
        emit_surface(win, None);
        if let Some(animation) = ev.ceiling_web_break_anim {
            emit_anim(win, animation);
        }
    }
    if let Some(surface) = ev.walked_surface {
        emit_surface(win, Some(surface));
    }
    if let Some(surface) = ev.settled_surface {
        emit_surface(win, surface);
        emit_anim(win, "idle"); // đứng yên thì về idle
    }
}

pub(crate) fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        // Vị trí cửa sổ lần đặt gần nhất (px vật lý): không gọi `set_position` khi không đổi.
        let mut last_pos: Option<(i32, i32)> = None;
        // Lần vẽ tơ gần nhất: giới hạn theo FPS của tơ.
        let mut last_web: Option<Instant> = None;

        loop {
            let Some(win) = app.get_webview_window("main") else {
                std::thread::sleep(IDLE_TICK);
                continue;
            };
            let state = app.state::<PetState>();
            let frame_start = Instant::now();

            // Lập lịch hành vi (kể cả lúc đứng yên) rồi xem có cần chạy tiếp không.
            let mut anim: Option<&'static str> = None;
            let (active, dragging, pet_fps, web_fps) = {
                let mut s = state.0.lock().unwrap();
                anim = anim.or(s.behavior_tick(frame_start));
                (s.active, s.dragging, s.pet_fps, s.web_fps)
            };
            let swing_started = anim == Some("swing");
            if swing_started {
                last_web = None; // dây mới: vẽ ngay khung đầu tiên
            }
            if let Some(a) = anim {
                emit_anim(&win, a);
            }
            if !active {
                last_pos = None; // lúc nghỉ cửa sổ có thể bị nơi khác dời → đặt lại khi chạy tiếp
                last_web = None;
                std::thread::sleep(IDLE_TICK);
                continue;
            }
            let cursor = if dragging { win.cursor_position().ok() } else { None };

            let mut ev = TickEvents::default();
            let mut walking = false;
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
                    step_drag(&mut s, &geo, &b, now, cursor);
                } else if let Some(web) = s.ceiling_web.take() {
                    step_ceiling_web(&mut s, web, &geo, now, &mut ev);
                } else if let Some(swing) = s.swing.take() {
                    step_swing(&mut s, swing, &geo, &b, now, dt, &mut ev);
                } else if s.walk_dir != 0.0 && s.body.settled {
                    // đứng trên mép cửa sổ thì đi trong phạm vi mép đó
                    let wb = s.effective_bounds().unwrap_or(b);
                    walking = true;
                    step_walk(&mut s, &geo, &wb, dt, &mut ev);
                } else {
                    step_physics(&mut s, &b, now, dt, &mut ev);
                }
                (geo.scale, s.body.x, s.body.y)
            };

            let pos = ((x * scale).round() as i32, (y * scale).round() as i32);
            if last_pos != Some(pos) {
                let _t = perf::time(&perf::PUT_US);
                put(&win, scale, x, y);
                last_pos = Some(pos);
            }

            // Tơ chỉ vẽ theo FPS riêng; sự kiện kết thúc/đứt dây thì luôn được xử lý.
            let web_due = last_web.map_or(true, |t| frame_start.duration_since(t) >= web_frame(web_fps));
            let draw_web = ev.swing_line.is_some() && web_due;
            if draw_web {
                last_web = Some(frame_start);
            }
            if ev.swing_finished || ev.swing_attached || ev.ceiling_web_finished || ev.ceiling_web_broken {
                last_web = None;
            }
            publish(&app, &win, scale, swing_started, draw_web, ev);

            perf::add(&perf::LOOP_N, 1);
            perf::add(&perf::LOOP_US, frame_start.elapsed().as_micros() as u64);

            // Ngủ phần còn lại của khung hình (trừ thời gian đã làm việc).
            // chỉ đang đi bộ thì hạ xuống WALK_FPS_CAP: ít lần SetWindowPos hơn, mắt thường không phân biệt
            let fps = if walking { pet_fps.min(WALK_FPS_CAP) } else { pet_fps };
            let frame: Duration = pet_frame(fps);
            let spent = frame_start.elapsed();
            if spent < frame {
                std::thread::sleep(frame - spent);
            }
        }
    });
}
