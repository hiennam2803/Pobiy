use super::*;

/// Xác suất kích hoạt bay và phân bố giữa ba kiểu quỹ đạo (tổng các kiểu được chuẩn hóa về 100%).
/// `commit = false` khi đang kéo thanh trượt (chỉ đổi trong bộ nhớ), `true` khi thả mới lưu.
#[tauri::command]
pub fn set_fly_settings(
    app: AppHandle,
    state: State<PetState>,
    chance: u8,
    arc_chance: u8,
    sine_chance: u8,
    circle_chance: u8,
    commit: bool,
) {
    let mut s = state.0.lock().unwrap();
    s.fly_chance = chance.min(100);
    let (arc_chance, sine_chance, circle_chance) =
        normalize_fly_chances(arc_chance.min(100), sine_chance.min(100), circle_chance.min(100));
    s.fly_arc_chance = arc_chance;
    s.fly_sine_chance = sine_chance;
    s.fly_circle_chance = circle_chance;
    if commit {
        save(&app, &s);
    }
}

/// Tốc độ bay (%) cho mọi kiểu bay; có hiệu lực từ chuyến bay kế tiếp.
#[tauri::command]
pub fn set_fly_speed(app: AppHandle, state: State<PetState>, speed_pct: u16, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_speed_pct = speed_pct.clamp(FLY_SPEED_PCT_MIN, FLY_SPEED_PCT_MAX);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_throw_wall_stop(app: AppHandle, state: State<PetState>, enabled: bool) {
    let mut s = state.0.lock().unwrap();
    s.throw_wall_stop = enabled;
    save(&app, &s);
}

#[tauri::command]
pub fn set_fly_extras(app: AppHandle, state: State<PetState>, loops: u8, trail_style: u8, trail_color: u32, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_orbit_loops = loops.clamp(1, 5);
    s.fly_trail_style = trail_style.min(3);
    s.fly_trail_color = trail_color & 0xFF_FFFF;
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_fly_cursor_orbit_chance(app: AppHandle, state: State<PetState>, chance: u8, commit: bool) {
    let mut s = state.0.lock().unwrap();
    s.fly_cursor_orbit_chance = chance.min(100);
    if commit {
        save(&app, &s);
    }
}

#[tauri::command]
pub fn set_fly_circle_radius(
    app: AppHandle,
    state: State<PetState>,
    min_radius_px: u16,
    max_radius_px: u16,
    commit: bool,
) -> (u16, u16) {
    let mut s = state.0.lock().unwrap();
    let (min_radius_px, max_radius_px) = normalize_fly_circle_radii(min_radius_px, max_radius_px);
    s.fly_circle_radius_min_px = min_radius_px;
    s.fly_circle_radius_max_px = max_radius_px;
    if commit {
        save(&app, &s);
    }
    (min_radius_px, max_radius_px)
}
