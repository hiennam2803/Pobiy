//! Lệnh cập nhật cho trang Cài đặt → Hệ thống.

use crate::updater::check_and_prompt;
use tauri::AppHandle;

/// Kiểm tra bản mới (bấm tay). Hộp thoại do Rust hiển thị; trả về
/// `up_to_date` | `declined` | `failed` | `busy` (nếu cài xong thì app tự khởi động lại).
/// Phải là `async` để không chặn luồng chính trong lúc chờ người dùng bấm hộp thoại.
#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> String {
    check_and_prompt(&app, true).await.as_str().to_string()
}
