//! Lệnh liên quan trực tiếp tới pet: khởi tạo, kéo, thả.

use crate::common::config::*;
use crate::common::events::{emit_anim, emit_surface};
use crate::sim::sleep::SleepStage;
use crate::sim::geometry::{apply_size, geometry, put};
use crate::models::ModelState;
use crate::skills::swing::overlay::hide_swing_overlay;
use crate::sim::physics::{limit_speed, Body};
use crate::sim::PetState;
use crate::system::window_frame::remove_dwm_frame;
use std::time::Instant;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub fn pet_ready(
    window: WebviewWindow,
    state: State<PetState>,
    models: State<ModelState>,
) -> Result<(), String> {
    let size = state.0.lock().unwrap().size;
    // cửa sổ nới theo scale lớn nhất của model đang dùng để hình không bị cắt
    let side = models.0.lock().unwrap().window_side(size);
    apply_size(&window, side);

    let geo = geometry(&window).ok_or("không đọc được kích thước cửa sổ/màn hình")?;
    eprintln!(
        "[POBIY] đo 1 lần: scale={} cửa sổ={:.1}x{:.1} work_area={:.0}x{:.0}",
        geo.scale, geo.pw, geo.ph, geo.width, geo.height
    );
    let (held_pad, air_pad) = models.0.lock().unwrap().sprite_pads(geo.pw);
    let (b, last_pos) = {
        let s = state.0.lock().unwrap();
        (geo.bounds(&s.insets), s.last_pos)
    };
    // có vị trí đã nhớ thì xuất hiện đúng chỗ đó, không thì thả từ giữa mép trên xuống như cũ
    let (x, y) = match last_pos {
        Some((lx, ly)) => (lx.clamp(b.min_x, b.max_x), ly.clamp(b.min_y, b.floor_y)),
        None => (b.min_x + (b.max_x - b.min_x) / 2.0, b.min_y + START_Y_MARGIN),
    };
    put(&window, geo.scale, x, y);
    window.show().map_err(|e| e.to_string())?;
    let _ = window.set_shadow(false);
    remove_dwm_frame(&window, "sau show");

    let surface = {
        let mut s = state.0.lock().unwrap();
        s.geo = Some(geo);
        s.set_sprite_pads(held_pad, air_pad);
        s.dragging = false;
        let surface = if last_pos.is_some() {
            s.place_at(x, y) // đứng yên tại chỗ cũ nếu là sàn/tường/trần
        } else {
            s.body = Body::at(x, y, 0.0, 0.0);
            s.active = true;
            s.walk_dir = 0.0;
            None
        };
        let now = Instant::now();
        s.last_tick = now;
        s.schedule_rest(now);
        s.schedule_launch_greet(now); // chào khi mở app (nếu bật và model có ảnh chào)
        surface
    };
    emit_surface(&window, surface.map(|f| f.as_str()));
    emit_anim(&window, "idle");
    Ok(())
}

/// Người dùng bấm (không kéo) vào pet: dừng đi lại để phản ứng. Trả thời lượng MỘT vòng GIF phản ứng (ms)
/// để frontend phát đúng một vòng rồi dừng; pet nghỉ đúng chừng đó trước khi hành vi tự động chạy tiếp.
/// Đang ngủ / buồn ngủ thì bấm chỉ đánh thức (trả `None`, không giật mình).
/// Trả `None` nếu không nên phản ứng: model không có GIF đó, đang cầm, đang đu tơ/thả dây, đang rơi, hoặc
/// (chỉ với ngạc nhiên) đang trong thời gian nghỉ giữa các phản ứng. Tức giận (`angry`, bấm dồn dập)
/// không bị thời gian nghỉ chặn; phản ứng nào phát ra cũng bắt đầu lại thời gian nghỉ.
/// Hai khoá (models, pet) lấy lần lượt, không bao giờ giữ cùng lúc.
#[tauri::command]
pub fn pet_poke(
    window: WebviewWindow,
    state: State<PetState>,
    models: State<ModelState>,
    angry: bool,
) -> Option<u64> {
    let duration = models.0.lock().unwrap().reaction_ms(angry);
    let mut woke = false;
    let mut played = None;
    {
        let mut s = state.0.lock().unwrap();
        let now = Instant::now();
        let was_sleeping = s.sleep_stage != SleepStage::Awake;
        // bấm vào pet = có người chạm: đánh thức nếu đang ngủ (và chào nếu vừa quay lại). Làm trước cả việc xét
        // ảnh phản ứng, để model thiếu ảnh Ngạc nhiên vẫn được đánh thức khi bấm.
        s.note_user_touch(now);
        if was_sleeping {
            // đang ngủ / buồn ngủ: bấm chỉ để đánh thức (rồi tới ảnh Thức dậy và lời chào), không giật mình
            s.walk_dir = 0.0;
            s.active = false;
            s.schedule_rest(now);
            woke = true;
        } else if let Some(duration_ms) = duration {
            if s.dragging || s.swing.is_some() || s.ceiling_web.is_some() || !s.body.settled {
                return None;
            }
            if !angry && !s.reaction_ready(now) {
                return None; // đang nghỉ giữa các phản ứng
            }
            s.walk_dir = 0.0;
            s.active = false;
            s.schedule_rest(now);
            s.hold_for(now, duration_ms);
            s.start_reaction_cooldown(now, duration_ms);
            played = Some(duration_ms);
        }
    }
    if woke || played.is_some() {
        emit_anim(&window, "idle");
    }
    played
}

/// Vừa lăn xong và đứng yên: frontend phát ảnh Chóng mặt một vòng rồi mới về idle.
/// Trả thời lượng một vòng GIF (ms) và giữ pet đứng yên chừng đó; `None` nếu model không có ảnh chóng mặt
/// (hoặc pet không còn đứng yên) thì frontend về idle luôn. Hai khoá (models, pet) lấy lần lượt.
#[tauri::command]
pub fn pet_dizzy_ms(state: State<PetState>, models: State<ModelState>) -> Option<u64> {
    let ms = models.0.lock().unwrap().dizzy_ms()?;
    let mut s = state.0.lock().unwrap();
    if s.dragging || s.swing.is_some() || s.ceiling_web.is_some() || !s.body.settled {
        return None;
    }
    s.walk_dir = 0.0;
    s.active = false;
    s.hold_for(Instant::now(), ms);
    Some(ms)
}

/// Thời lượng MỘT vòng `drowsy.gif` (ms) để frontend phát đúng vài vòng buồn ngủ rồi chuyển sang ảnh ngủ.
/// `None` nếu model không có ảnh buồn ngủ (frontend chuyển thẳng sang ngủ). Không đụng tới trạng thái pet.
#[tauri::command]
pub fn pet_drowsy_ms(models: State<ModelState>) -> Option<u64> {
    models.0.lock().unwrap().drowsy_ms()
}

#[tauri::command]
pub fn drag_start(app: AppHandle, window: WebviewWindow, state: State<PetState>) {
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
        s.spin.reset(); // mỗi lần cầm là một lần đếm vòng quay mới
        s.chase = None;
        s.pull = None; // đang bị tơ kéo con trỏ mà cầm pet thì thôi (overlay bị ẩn ngay bên dưới)
        s.dragging = true;
        s.recall = None;
        s.active = true;
        s.platform = None; // nhấc lên khỏi mép cửa sổ (nếu đang đứng trên đó)
        s.note_user_touch(Instant::now()); // bị cầm = có người chạm: đánh thức nếu đang ngủ (và chào nếu vừa quay lại)
        s.walk_dir = 0.0; // đang đi mà bị cầm thì thôi đi
        s.swing = None;
        s.flight = None; // cầm pet đang bay thì thôi bay: buông ra là rơi như bình thường
        s.teleport = None;
        s.ceiling_web = None;
        s.last_tick = Instant::now();
    }
    hide_swing_overlay(&app);
    emit_surface(&window, None);
    emit_anim(&window, "idle"); // đang bị cầm thì đứng yên
}

/// Giao diện đo được độ dài MỘT vòng ảnh Dịch chuyển thật sự (ms) bằng bộ giải mã của trình duyệt; 0 = bỏ số đo.
#[tauri::command]
pub fn pet_set_tele_art_ms(state: State<PetState>, ms: u64) {
    state.0.lock().unwrap().tele_art_override = (ms > 0).then_some(ms);
}

/// Giao diện đã vẽ xong ảnh bám tường/trần: dời cửa sổ về sát mép thật ngay (xem `Sim::display_pos`).
#[tauri::command]
pub fn pet_snap_ready(window: WebviewWindow, state: State<PetState>) {
    let mut s = state.0.lock().unwrap();
    if s.snap_view.take().is_some() && !s.dragging && s.body.settled {
        if let Some(geo) = s.geo {
            put(&window, geo.scale, s.body.x, s.body.y);
        }
    }
}

#[tauri::command]
pub fn drag_end(window: WebviewWindow, state: State<PetState>) {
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
        s.spin.reset(); // buông ra thì hết chóng mặt, quay về lăn như cũ
        s.dragging = false;
        s.active = true;
        s.last_tick = now;
        s.recall = s.thrown_for_recall(vx, vy).then_some(now);
    }
    emit_surface(&window, None);
    emit_anim(&window, "roll"); // buông ra thì lăn
}