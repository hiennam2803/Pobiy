//! Vòng lặp mô phỏng chạy ở thread nền: mỗi tick chọn đúng một pha (kéo / thả dây / đu tơ /
//! đi bộ / vật lý), rồi phát sự kiện + vẽ overlay sau khi đã nhả khoá.

use crate::skills::swing::ceiling::step_ceiling_web;
use crate::common::config::*;
use crate::common::perf;
use crate::common::events::{
    emit_anim, emit_facing, emit_flight_bump, emit_fly_pose, emit_greet, emit_startle, emit_surface,
    emit_swing_dir, emit_teleport, TickEvents,
};
use crate::sim::geometry::{put, Geo};
use crate::skills::swing::overlay::{hide_swing_overlay, setup_swing_overlay};
use crate::models::ModelState;
use crate::sim::physics::{clamp, step, Bounds};
use crate::sim::{PetState, Sim};
use crate::sim::flight::step_flight;
use crate::sim::teleport::step_teleport;
use crate::skills::teleport::ART_MAX_MS;
use crate::skills::walk::step_walk;
use crate::skills::swing::anchor::WebAnchor;
use crate::skills::swing::wall::step_swing;
use crate::skills::swing::native_overlay;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};

/// Pet đang bị cầm: bám theo con trỏ, ghi mẫu để tính lực ném, và xem người dùng có đang
/// quay vòng tròn (→ chóng mặt) không.
fn step_drag(
    s: &mut Sim,
    geo: &Geo,
    b: &Bounds,
    now: Instant,
    cursor: Option<PhysicalPosition<f64>>,
    ev: &mut TickEvents,
) {
    if let Some(c) = cursor {
        let (cx, cy) = (c.x / geo.scale, c.y / geo.scale);
        let nx = clamp(cx - s.drag_offset.0, b.min_x, b.max_x);
        let ny = clamp(cy - s.drag_offset.1, b.min_y, b.floor_y);
        s.body.x = nx;
        s.body.y = ny;
        s.samples.push_back((now, nx, ny));
        while s.samples.len() > 2
            && now.duration_since(s.samples.front().unwrap().0).as_millis() > THROW_WINDOW_MS
        {
            s.samples.pop_front();
        }
        // dùng toạ độ con trỏ (không phải vị trí pet đã bị kẹp trong màn hình) để vòng tròn không méo ở mép
        s.spin.push(now, cx, cy);
    }
    // gọi cả khi con trỏ đứng yên để dừng quay một lúc thì tự hết chóng mặt
    ev.dizzy_changed = s.spin.update(now);
}

/// Rơi / nảy / trượt theo vật lý.
pub(crate) fn step_physics(s: &mut Sim, b: &Bounds, now: Instant, dt: f64, ev: &mut TickEvents) {
    let prev = (s.body.x, s.body.y);
    let was_settled = s.body.settled;
    // quăng/rơi: va chạm tính theo HÌNH nhân vật (vùng nới ra ngoài màn hình đúng bằng khe trong suốt của ảnh),
    // nên chạm tường là lúc hình thật sự chạm, không phải lúc cửa sổ chạm mép
    let air = b.padded(s.pad_air);
    s.body = step(&s.body, dt, &air, &s.cfg);
    if s.body.settled {
        s.snap_to_edges(now); // dính vào tường/trần thì cửa sổ về sát mép thật (hình xoay chân về phía mép)
    }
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
    }
    if let Some(line) = ev.swing_line.filter(|_| draw_web) {
        // Kiểu tơ của model đang dùng (khoá models chỉ giữ trong chớp mắt, pet đã nhả khoá).
        let paint = app.state::<ModelState>().0.lock().unwrap().web_paint();
        native_overlay::draw(line, scale, paint);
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
    if ev.pull_finished {
        hide_swing_overlay(app);
        emit_anim(win, "idle");
    }
    if ev.flung {
        // tơ kéo con trỏ bị giật đứt: pet bị quăng đi và lăn như khi bị ném
        hide_swing_overlay(app);
        emit_surface(win, None);
        emit_anim(win, "roll");
    }
    if ev.ceiling_web_broken {
        hide_swing_overlay(app);
        emit_surface(win, None);
        if let Some(animation) = ev.ceiling_web_break_anim {
            emit_anim(win, animation);
        }
    }
    if let Some(dir) = ev.swing_dir_changed {
        emit_swing_dir(win, dir);
    }
    // lấy thăng bằng thì đứng thẳng, rồi chuyển sang ảnh bay
    if let Some(a) = ev.recall_anim {
        emit_anim(win, a);
    }
    if let Some(pose) = ev.fly_pose {
        emit_fly_pose(win, &pose);
    }
    if let Some((phase, ms)) = ev.tele_phase {
        let art_ms = app.state::<PetState>().0.lock().unwrap().tele_art_ms.map(|a| a.clamp(1, ART_MAX_MS));
        emit_teleport(win, phase, ms, art_ms);
    }
    if let Some(frame) = ev.flash {
        // chớp sáng của Dịch chuyển vẽ trên lớp phủ trong suốt (cùng lớp với vệt bay); lớp phủ tự ẩn khi hết khung
        let (x, y, w, h) = frame.area;
        native_overlay::show(x, y, w, h);
        native_overlay::trail(frame.dots, frame.color);
    }
    if let Some(facing) = ev.facing {
        emit_facing(win, facing);
    }
    if let Some(surface) = ev.walked_surface {
        emit_surface(win, Some(surface));
    }
    if let Some(dizzy) = ev.dizzy_changed {
        // "idle" khi đang bị cầm được frontend đổi lại thành sợ hãi (nếu model có)
        emit_anim(win, if dizzy { "dizzy" } else { "idle" });
    }
    if let Some(surface) = ev.settled_surface {
        emit_surface(win, surface);
        if !ev.flight_bumped {
            emit_anim(win, "idle"); // đứng yên thì về idle
        }
    }
    if ev.flight_bumped {
        play_flight_bump(app, win);
    }
}

/// Phát lời chào nếu model hiện tại có ảnh chào (`wave`/`jump`); không có thì bỏ qua, không đổi gì.
/// Vừa tỉnh dậy sau khi ngủ thì phát ảnh Thức dậy (`wake`) trước, rồi hẹn lời chào ngẫu nhiên ngay sau khi nó xong.
/// Model không có ảnh Thức dậy thì bỏ qua bước đó. Giữ pet đứng yên đúng một vòng GIF để không bị đi mất.
/// Hai khoá (models, pet) lấy lần lượt, không bao giờ giữ cùng lúc.
fn play_greet(app: &AppHandle, win: &WebviewWindow) {
    let (wake, greet_on) = {
        let pet = app.state::<PetState>();
        let mut s = pet.0.lock().unwrap();
        (std::mem::take(&mut s.wake_pending), s.greet_enabled)
    };
    if wake {
        let action = app.state::<ModelState>().0.lock().unwrap().wake_pick();
        if let Some(action) = action {
            {
                let now = Instant::now();
                let pet = app.state::<PetState>();
                let mut s = pet.0.lock().unwrap();
                s.hold_for(now, action.duration_ms);
                if s.greet_enabled {
                    // lời chào ngẫu nhiên nối ngay sau khi ảnh Thức dậy xong
                    s.greet_at = Some(now + Duration::from_millis(action.duration_ms.saturating_add(ACTION_HOLD_EXTRA_MS)));
                }
            }
            emit_greet(win, &action);
            return;
        }
    }
    if !greet_on {
        return;
    }
    let action = app.state::<ModelState>().0.lock().unwrap().greet_pick();
    let Some(action) = action else { return };
    {
        let now = Instant::now();
        let pet = app.state::<PetState>();
        let mut s = pet.0.lock().unwrap();
        s.hold_for(now, action.duration_ms);
        s.start_reaction_cooldown(now, action.duration_ms); // chào cũng tính là một phản ứng: dùng chung thời gian nghỉ
    }
    emit_greet(win, &action);
}

/// Giật mình: phát ảnh Ngạc nhiên đúng một vòng GIF. Pet đã dừng từ `Sim::startle`; ở đây chỉnh thời gian
/// giữ và thời gian nghỉ giữa các phản ứng theo thời lượng GIF thật. Model không có GIF Ngạc nhiên thì
/// không phát gì (pet vẫn đứng yên một nhịp như cũ).
/// Hai khoá (models, pet) lấy lần lượt, không bao giờ giữ cùng lúc.
fn play_startle(app: &AppHandle, win: &WebviewWindow) {
    let ms = app.state::<ModelState>().0.lock().unwrap().reaction_ms(false);
    let Some(ms) = ms else { return };
    {
        let now = Instant::now();
        let pet = app.state::<PetState>(); // giữ State sống lâu hơn MutexGuard bên dưới
        let mut s = pet.0.lock().unwrap();
        s.hold_for(now, ms);
        s.start_reaction_cooldown(now, ms);
    }
    emit_startle(win, ms);
}

/// Giữ pet đứng yên một vòng ảnh Chóng mặt sau khi vòng bay chạm rìa màn hình.
fn play_flight_bump(app: &AppHandle, win: &WebviewWindow) {
    let ms = app.state::<ModelState>().0.lock().unwrap().dizzy_ms();
    let Some(ms) = ms else {
        emit_anim(win, "idle");
        return;
    };
    {
        let now = Instant::now();
        let pet = app.state::<PetState>();
        let mut s = pet.0.lock().unwrap();
        if s.dragging || !s.body.settled {
            return;
        }
        s.hold_for(now, ms);
    }
    emit_flight_bump(win, ms);
}

/// Vừa tới nút thu nhỏ: phát ảnh Nhảy cẫng như một cú "bấm" (nếu model có) và kéo dài thời gian bấm cho ảnh chạy
/// trọn một vòng; không có ảnh thì chỉ đứng yên một nhịp rồi thu nhỏ. Hai khoá (models, pet) lấy lần lượt.
fn play_press(app: &AppHandle, win: &WebviewWindow) {
    let action = app.state::<ModelState>().0.lock().unwrap().jump_pick();
    let Some(action) = action else { return };
    {
        let now = Instant::now();
        let pet = app.state::<PetState>();
        pet.0.lock().unwrap().extend_press(now, action.duration_ms);
    }
    emit_greet(win, &action);
}

pub(crate) fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        // Vị trí cửa sổ lần đặt gần nhất (px vật lý): không gọi `set_position` khi không đổi.
        let mut last_pos: Option<(i32, i32)> = None;
        // Lần vẽ tơ gần nhất: giới hạn theo FPS của tơ.
        let mut last_web: Option<Instant> = None;
        // Điểm tơ dính vào nhân vật của model đang dùng; đọc MỘT lần mỗi khi bắt đầu đu (đọc đĩa để biết cỡ ảnh).
        let mut web_anchor = WebAnchor::default();
        // Lần đọc con trỏ gần nhất (chỉ đọc khi đang bật đuổi/giật mình và pet thức).
        let mut last_cursor: Option<Instant> = None;

        loop {
            let Some(win) = app.get_webview_window("main") else {
                std::thread::sleep(IDLE_TICK);
                continue;
            };
            let state = app.state::<PetState>();
            let frame_start = Instant::now();

            // Lập lịch hành vi (kể cả lúc đứng yên) rồi xem có cần chạy tiếp không.
            let mut anim: Option<&'static str> = None;
            // Đọc con trỏ ngoài khoá (lệnh hệ thống), rồi đưa mẫu vào Sim cùng lượt lập lịch.
            let cursor_now = if last_cursor.map_or(true, |t| frame_start.duration_since(t) >= CURSOR_POLL)
                && state.0.lock().unwrap().wants_cursor()
            {
                last_cursor = Some(frame_start);
                win.cursor_position().ok()
            } else {
                None
            };
            let recalling;
            let tele_art_pending;
            let (active, dragging, pulling, pet_fps, web_fps, facing) = {
                let mut s = state.0.lock().unwrap();
                if let (Some(c), Some(geo)) = (cursor_now, s.geo) {
                    s.note_cursor(frame_start, c.x / geo.scale, c.y / geo.scale);
                }
                anim = anim.or(s.behavior_tick(frame_start));
                tele_art_pending = std::mem::take(&mut s.tele_art_pending);
                // vừa bắt đầu đi (hoặc vừa quay đầu): báo hướng nhìn TRƯỚC khi phát animation đi
                let facing = s.facing_change();
                recalling = s.recall.is_some();
                (s.active, s.dragging, s.pull.is_some(), s.pet_fps, s.web_fps, facing)
            };
            if tele_art_pending {
                // vừa bắt đầu dịch chuyển: hỏi độ dài ảnh Dịch chuyển để phát đủ một vòng (hai khoá lấy lần lượt)
                let ms = app.state::<ModelState>().0.lock().unwrap().teleport_ms();
                let mut s = state.0.lock().unwrap();
                // giao diện đã đo đúng một vòng ảnh bằng trình duyệt thì dùng số đó (khớp tốc độ phát thật)
                let measured = s.tele_art_override;
                s.tele_art_ms = ms.map(|parsed| measured.unwrap_or(parsed));
            }
            if let Some(f) = facing {
                emit_facing(&win, f);
            }
            if anim == Some("greet") {
                anim = None; // "greet" không phải animation: xử lý riêng
                emit_anim(&win, "idle"); // đang đi mà bị chào thì đứng lại trước (lời chào chỉ hiện khi idle)
                play_greet(&app, &win);
            }
            // "pull" (vừa tới nơi và bắn tơ kéo con trỏ) và "startle" (giật mình) cũng không phải animation:
            // pet đứng yên (idle), tơ do overlay vẽ, ảnh ngạc nhiên do frontend phát khi nhận "pet-startle".
            let pull_started = anim == Some("pull");
            let startled = anim == Some("startle");
            let pressed = anim == Some("press"); // vừa tới nút thu nhỏ: đứng yên và "bấm"
            if pull_started || startled || pressed {
                anim = Some("idle");
            }
            let swing_started = pull_started || anim == Some("swing");
            if swing_started {
                last_web = None; // dây mới: vẽ ngay khung đầu tiên
                web_anchor = app.state::<ModelState>().0.lock().unwrap().swing_anchor();
            }
            if let Some(a) = anim {
                emit_anim(&win, a);
            }
            if startled {
                play_startle(&app, &win);
            }
            if pressed {
                play_press(&app, &win);
            }
            if !active {
                // đang nghỉ: nếu đã đứng ở chỗ mới thì ghi nhớ (hiếm khi xảy ra, nên không tốn)
                {
                    let mut s = state.0.lock().unwrap();
                    if s.remember_position() {
                        crate::common::settings::save(&app, &s);
                    }
                    // vừa dính tường/trần: cửa sổ đang được giữ ở chỗ cũ, tới lúc thì dời về sát mép (xem `display_pos`)
                    if s.snap_view.is_some() {
                        let (x, y) = s.display_pos(Instant::now());
                        if let Some(geo) = s.geo {
                            put(&win, geo.scale, x, y);
                        }
                    }
                }
                last_pos = None; // lúc nghỉ cửa sổ có thể bị nơi khác dời → đặt lại khi chạy tiếp
                last_web = None;
                std::thread::sleep(IDLE_TICK);
                continue;
            }
            let following_cursor = state
                .0
                .lock()
                .unwrap()
                .flight
                .map_or(false, |flight| flight.style == crate::skills::fly::FlyStyle::CursorOrbit);
            let cursor = if dragging || pulling || following_cursor || recalling { win.cursor_position().ok() } else { None };

            let mut ev = TickEvents::default();
            let mut walking = false;
            let (scale, x, y, geo_now) = {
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
                    // lúc bị cầm vùng nới ra ngoài màn hình đúng bằng khe trong suốt của ảnh → HÌNH chạm sát mép
                    let held = b.padded(s.pad_held);
                    step_drag(&mut s, &geo, &held, now, cursor, &mut ev);
                } else if s.pull.is_some() {
                    let c = cursor.map(|c| (c.x / geo.scale, c.y / geo.scale));
                    s.step_pull(&geo, now, c, &mut ev);
                } else if let Some(web) = s.ceiling_web.take() {
                    step_ceiling_web(&mut s, web, &geo, now, &mut ev);
                } else if let Some(tele) = s.teleport.take() {
                    step_teleport(&mut s, tele, now, dt, &mut ev);
                } else if let Some(flight) = s.flight.take() {
                    let cursor = cursor.map(|c| (c.x / geo.scale, c.y / geo.scale));
                    step_flight(&mut s, flight, now, cursor, &mut ev);
                } else if let Some(swing) = s.swing.take() {
                    step_swing(&mut s, swing, &geo, &b, now, dt, &mut ev);
                } else if s.walk_dir != 0.0 && s.body.settled {
                    // đứng trên mép cửa sổ thì đi trong phạm vi mép đó
                    let wb = s.effective_bounds().unwrap_or(b);
                    walking = true;
                    step_walk(&mut s, &geo, &wb, dt, &mut ev);
                    // chạm mép quay đầu / vòng góc có thể đổi hướng nhìn ngay trong tick này
                    ev.facing = s.facing_change();
                } else if s.recall.is_some() {
                    let cursor = cursor.map(|c| (c.x / geo.scale, c.y / geo.scale));
                    let air = b.padded(s.pad_air);
                    s.step_recall(&air, now, dt, cursor, &mut ev);
                } else {
                    step_physics(&mut s, &b, now, dt, &mut ev);
                }
                let (dx, dy) = s.display_pos(now);
                (geo.scale, dx, dy, geo)
            };

            // Tơ kéo con trỏ: đặt con trỏ thật (ngoài khoá) theo vị trí tick này tính ra.
            if let Some((cx, cy)) = ev.cursor_set {
                // `set_cursor_position` của Tauri/tao nhận toạ độ TƯƠNG ĐỐI so với góc trên-trái vùng
                // nội dung của cửa sổ (còn `cursor_position` trả toạ độ màn hình). Nếu đưa thẳng toạ độ
                // màn hình vào thì con trỏ nhảy lệch đúng bằng vị trí cửa sổ pet (lỗi con trỏ bắn lung tung),
                // nên phải trừ gốc cửa sổ.
                let (ox, oy) = win
                    .inner_position()
                    .map(|p| (f64::from(p.x), f64::from(p.y)))
                    .unwrap_or((x * scale, y * scale));
                let _ = win.set_cursor_position(PhysicalPosition::new(
                    (cx * scale - ox).round() as i32,
                    (cy * scale - oy).round() as i32,
                ));
            }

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
            if ev.swing_finished
                || ev.swing_attached
                || ev.ceiling_web_finished
                || ev.ceiling_web_broken
                || ev.pull_finished
                || ev.flung
            {
                last_web = None;
            }
            // Đầu tơ phía nhân vật dời theo điểm neo người dùng chỉnh (chỉ khi đầu đó là chính nhân vật, không phải tơ kéo con trỏ).
            if let (Some(dir), Some(line)) = (ev.swing_dir_now, ev.swing_line.as_mut()) {
                *line = if ev.swing_hanging {
                    web_anchor.apply_hanging(*line, dir, &geo_now)
                } else {
                    web_anchor.apply(*line, dir, &geo_now)
                };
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
#[cfg(test)]
mod tests;