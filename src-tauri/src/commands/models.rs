//! Lệnh Tauri cho mô hình nhân vật: liệt kê, thêm/xóa model, import file, cập nhật thông số,
//! chọn model hiện tại, chọn động tác đứng yên.
//! Sau mỗi thay đổi ảnh hưởng tới pet: nới/thu cửa sổ (dùng lại `resize_window`) rồi
//! phát sự kiện `models-changed` để cửa sổ pet tự cập nhật, không cần khởi động lại.

use crate::commands::settings::resize_window;
use crate::models::{IdleAction, ModelConfig, ModelState, ModelView, ModelsView, Slot};
use crate::sim::PetState;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

fn view_of(app: &AppHandle) -> ModelsView {
    let pet = app.state::<PetState>();
    let size = pet.0.lock().unwrap().size;
    let models = app.state::<ModelState>();
    let view = models.0.lock().unwrap().view(size);
    view
}

/// Cửa sổ pet có cạnh = cỡ gốc × scale lớn nhất của model hiện tại; đổi thì chỉnh lại
/// (giữ vị trí chân và tâm ngang như `set_size`).
fn refit_window(app: &AppHandle) {
    let pet = app.state::<PetState>();
    let models = app.state::<ModelState>();
    let size = pet.0.lock().unwrap().size;
    let side = models.0.lock().unwrap().window_side(size);
    let current_w = pet.0.lock().unwrap().geo.map(|g| g.pw);
    if let Some(pw) = current_w {
        if (pw - side).abs() < 1.0 {
            return; // cửa sổ đã đúng cỡ, khỏi làm pet rơi lại
        }
    }
    resize_window(app, &pet, size, side, false);
}

/// Tính lại khe trong suốt của ảnh nhân vật (xem `Pad`) theo model và cỡ cửa sổ hiện tại.
pub(crate) fn refresh_sprite_pads(app: &AppHandle) {
    let pet = app.state::<PetState>();
    let models = app.state::<ModelState>();
    let Some(side) = pet.0.lock().unwrap().geo.map(|g| g.pw) else { return };
    let (held, air) = models.0.lock().unwrap().sprite_pads(side);
    pet.0.lock().unwrap().set_sprite_pads(held, air);
}

fn after_change(app: &AppHandle) {
    refit_window(app);
    refresh_sprite_pads(app); // cửa sổ đã đúng cỡ thì refit không làm gì, nhưng ảnh/scale có thể đã đổi
    let models = app.state::<ModelState>();
    let current = models.0.lock().unwrap().current;
    let _ = app.emit("models-changed", current);
}

#[tauri::command]
pub fn list_models(app: AppHandle) -> ModelsView {
    view_of(&app)
}

/// Model đang dùng (cho cửa sổ pet). `None` nếu chưa có model hợp lệ nào.
#[tauri::command]
pub fn get_current_model(app: AppHandle) -> Option<ModelView> {
    view_of(&app).models.into_iter().find(|m| m.is_current)
}

#[tauri::command]
pub fn add_model(app: AppHandle) -> Result<ModelsView, String> {
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.add_model()?;
        st.save();
    }
    Ok(view_of(&app))
}

#[tauri::command]
pub fn delete_model(app: AppHandle, id: u32) -> Result<ModelsView, String> {
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.delete_model(id)?;
        st.save();
    }
    after_change(&app);
    Ok(view_of(&app))
}

/// Nhận file thả vào một ô. Dữ liệu file đi thẳng dạng nhị phân (không qua JSON);
/// thông tin ô nằm ở header: `x-model-id`, `x-slot` (idle_png | idle_gif | walk | roll |
/// puzzled | angry | scare | drowsy | sleep), `x-index` (chỉ với idle_gif; = số hiện có + 1 là thêm động tác mới).
#[tauri::command]
pub fn import_model_file(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<ModelsView, String> {
    let header = |name: &str| -> Option<String> {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string())
    };
    let id: u32 = header("x-model-id")
        .and_then(|s| s.parse().ok())
        .ok_or("Thiếu hoặc sai x-model-id.")?;
    let slot_name = header("x-slot").ok_or("Thiếu x-slot.")?;
    let index = header("x-index").and_then(|s| s.parse::<u32>().ok());
    let slot = Slot::parse(&slot_name, index)?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Dữ liệu file không hợp lệ.".into());
    };
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.import(id, slot, bytes)?;
        st.save();
    }
    after_change(&app);
    Ok(view_of(&app))
}

/// Xóa ảnh của một ô (về hình dự phòng). `index` chỉ cần với `idle_gif`.
#[tauri::command]
pub fn remove_model_file(
    app: AppHandle,
    id: u32,
    slot: String,
    index: Option<u32>,
) -> Result<ModelsView, String> {
    let slot = Slot::parse(&slot, index)?;
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.remove_file(id, slot)?;
        st.save();
    }
    after_change(&app);
    Ok(view_of(&app))
}

/// Cập nhật thông số một model. `commit = false` khi đang kéo thanh trượt (chỉ xem trước),
/// `true` khi thả (lưu `models.json`) — giống các lệnh cài đặt khác.
#[tauri::command]
pub fn update_model(app: AppHandle, params: ModelConfig, commit: bool) -> Result<(), String> {
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.update(params)?;
        if commit {
            st.save();
        }
    }
    after_change(&app);
    Ok(())
}

#[tauri::command]
pub fn set_current_model(app: AppHandle, id: u32) -> Result<ModelsView, String> {
    {
        let models = app.state::<ModelState>();
        let mut st = models.0.lock().unwrap();
        st.set_current(id)?;
        st.save(); // nhớ nhân vật đang dùng cho lần mở sau
    }
    after_change(&app);
    Ok(view_of(&app))
}

/// Cửa sổ pet gọi mỗi khi hết thời gian chờ: chọn `idle_N.gif` kế tiếp + thời lượng một vòng.
/// Chỉ phát khi pet thật sự đứng yên (không kéo/ngủ/ẩn/đu tơ/đang đi); lúc đó giữ pet đứng yên
/// đúng một vòng GIF để động tác không bị cắt ngang khi pet bắt đầu đi. Không phát được thì trả
/// `None` và frontend tự hẹn lần sau.
/// Hai khoá (pet, models) luôn lấy lần lượt, không giữ cùng lúc.
#[tauri::command]
pub fn next_idle_action(app: AppHandle) -> Option<IdleAction> {
    if !app.state::<PetState>().0.lock().unwrap().can_play_action() {
        return None;
    }
    let action = app.state::<ModelState>().0.lock().unwrap().next_idle()?;
    // Chốt lại điều kiện (pet có thể vừa đổi trạng thái) rồi giữ pet đứng yên.
    let pet = app.state::<PetState>();
    let mut s = pet.0.lock().unwrap();
    if !s.can_play_action() {
        return None;
    }
    s.hold_for(Instant::now(), action.duration_ms);
    Some(action)
}