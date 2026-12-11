use super::*;

/// Chỉnh các thông số tơ kéo con trỏ (tốc độ, thời gian, độ nhạy giật, độ mạnh khi quăng...).
/// Kéo slider chỉ áp dụng ngay; ghi file khi thả tay (`commit`). Trả về giá trị đã kẹp hợp lệ.
#[tauri::command]
pub fn set_pull_tuning(app: AppHandle, state: State<PetState>, tune: PullTuning, commit: bool) -> PullTuning {
    let mut s = state.0.lock().unwrap();
    s.pull_tune = tune.sanitized();
    if commit {
        save(&app, &s);
    }
    s.pull_tune
}

#[tauri::command]
pub fn set_web_swing_settings(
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
pub fn set_ceiling_web_settings(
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
    }
}

#[tauri::command]
pub fn set_ceiling_edge_swing_settings(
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
