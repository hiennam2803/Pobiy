//! Tự ẩn pet (và dừng mô phỏng, nên CPU gần như về 0) khi:
//! - có ứng dụng/game/video chạy toàn màn hình, hoặc đang trình chiếu;
//! - máy bị khóa / đang bật screensaver.
//! Hết các tình huống đó thì tự hiện lại. Chỉ có tác dụng trên Windows
//! (`SHQueryUserNotificationState`); nền tảng khác không làm gì.
//! Pet đang bị ẩn thủ công từ tray (`paused`) thì không can thiệp.

use crate::common::events::{emit_anim, emit_upright};
use crate::skills::swing::overlay::hide_swing_overlay;
use crate::sim::PetState;
use std::{thread, time::{Duration, Instant}};
use tauri::{AppHandle, Manager};

const POLL: Duration = Duration::from_millis(1500);

#[cfg(windows)]
fn user_busy() -> bool {
    use windows::Win32::UI::Shell::SHQueryUserNotificationState;
    // 1 = máy khóa/screensaver, 2 = ứng dụng toàn màn hình, 3 = Direct3D toàn màn hình,
    // 4 = đang trình chiếu, 7 = ứng dụng Store toàn màn hình.
    #[allow(unused_unsafe)]
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => matches!(state.0, 1 | 2 | 3 | 4 | 7),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn user_busy() -> bool {
    false
}

fn pause(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    {
        let state = app.state::<PetState>();
        let mut s = state.0.lock().unwrap();
        if s.dragging {
            return; // đang cầm thì đợi lượt sau
        }
        s.auto_paused = true;
        s.active = false;
        s.walk_dir = 0.0;
        s.swing = None;
        s.flight = None;
        s.ceiling_web = None;
    }
    hide_swing_overlay(app);
    let _ = w.hide();
}

fn resume(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let (settled, rest) = {
        let state = app.state::<PetState>();
        let mut s = state.0.lock().unwrap();
        s.auto_paused = false;
        if s.paused {
            return; // trong lúc đó người dùng đã ẩn thủ công
        }
        if s.body.settled {
            s.active = false; // đang bám mặt nào thì giữ nguyên, nghỉ rồi đi tiếp
            s.schedule_rest(Instant::now());
            (true, s.rest_anim()) // đang ngủ thì hiện lại vẫn ngủ
        } else {
            s.wake(); // đang lơ lửng (đu tơ/rơi) thì cho rơi lại từ vị trí cũ
            (false, "idle")
        }
    };
    let _ = w.show();
    let _ = w.set_shadow(false);
    #[cfg(windows)]
    crate::system::window_frame::remove_dwm_frame(&w, "sau tự hiện lại");
    if settled {
        emit_anim(&w, rest);
    } else {
        emit_upright(app);
    }
}

pub(crate) fn spawn(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(POLL);
        let (enabled, manual, auto) = {
            let state = app.state::<PetState>();
            let s = state.0.lock().unwrap();
            (s.auto_pause, s.paused, s.auto_paused)
        };
        if manual {
            continue;
        }
        let busy = enabled && user_busy();
        if busy && !auto {
            pause(&app);
        } else if !busy && auto {
            resume(&app);
        }
    });
}