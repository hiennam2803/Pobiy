//! Tự cập nhật từ GitHub Releases (tauri-plugin-updater).
//!
//! Luồng: đọc `latest.json` ở bản release mới nhất → nếu version cao hơn thì hỏi
//! người dùng "Cập nhật / Để sau" → tải, kiểm tra chữ ký, cài → khởi động lại.
//! Endpoint và public key nằm trong `tauri.conf.json` (mục `plugins.updater`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// Chặn chạy hai lượt kiểm tra cùng lúc (tự động + bấm tay).
static BUSY: AtomicBool = AtomicBool::new(false);

/// Hỏi người dùng bằng hộp thoại hệ thống, chờ bấm mà không chặn luồng chính.
async fn ask(app: &AppHandle, title: &str, msg: String, ok: &str, cancel: &str) -> bool {
    let (tx, mut rx) = tauri::async_runtime::channel::<bool>(1);
    app.dialog()
        .message(msg)
        .title(title)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(ok.into(), cancel.into()))
        .show(move |accepted| {
            let _ = tx.try_send(accepted);
        });
    rx.recv().await.unwrap_or(false)
}

fn notify(app: &AppHandle, kind: MessageDialogKind, msg: String) {
    app.dialog()
        .message(msg)
        .title("POBIY – Cập nhật")
        .kind(kind)
        .buttons(MessageDialogButtons::Ok)
        .show(|_| {});
}

/// Kết quả một lượt kiểm tra, trả về cho giao diện Cài đặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    UpToDate,
    Declined,
    Failed,
    Busy,
}

impl Outcome {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Outcome::UpToDate => "up_to_date",
            Outcome::Declined => "declined",
            Outcome::Failed => "failed",
            Outcome::Busy => "busy",
        }
    }
}

/// `manual = true`: báo cả khi đã là bản mới nhất hoặc khi lỗi.
/// `manual = false` (tự động lúc mở app): im lặng trừ khi có bản mới.
pub(crate) async fn check_and_prompt(app: &AppHandle, manual: bool) -> Outcome {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Outcome::Busy;
    }
    let outcome = run(app, manual).await;
    BUSY.store(false, Ordering::SeqCst);
    outcome
}

async fn run(app: &AppHandle, manual: bool) -> Outcome {
    let fail = |what: &str, e: String| {
        eprintln!("[POBIY] cập nhật: {what}: {e}");
        if manual {
            notify(app, MessageDialogKind::Error, format!("{what}.\n\n{e}"));
        }
        Outcome::Failed
    };

    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => return fail("Không khởi tạo được bộ cập nhật", e.to_string()),
    };
    let update = match updater.check().await {
        Ok(Some(u)) => u,
        Ok(None) => {
            if manual {
                let v = app.package_info().version.to_string();
                notify(app, MessageDialogKind::Info, format!("Bạn đang dùng bản mới nhất (v{v})."));
            }
            return Outcome::UpToDate;
        }
        Err(e) => return fail("Không kiểm tra được bản mới", e.to_string()),
    };

    let notes = update.body.clone().unwrap_or_default();
    let mut msg = format!(
        "Có bản POBIY mới: v{} (bạn đang dùng v{}).",
        update.version, update.current_version
    );
    if !notes.trim().is_empty() {
        msg.push_str(&format!("\n\nCó gì mới:\n{}", notes.trim()));
    }
    msg.push_str("\n\nCập nhật ngay? POBIY sẽ tự khởi động lại sau khi cài xong.");

    if !ask(app, "POBIY – Có bản cập nhật", msg, "Cập nhật", "Để sau").await {
        return Outcome::Declined;
    }

    // Tải + kiểm tra chữ ký + cài. Trên Windows, trình cài đặt có thể tự đóng app.
    if let Err(e) = update.download_and_install(|_chunk, _total| {}, || {}).await {
        return fail("Cập nhật thất bại", e.to_string());
    }
    app.restart() // không trả về
}

/// Kiểm tra tự động một lần sau khi mở app (bỏ qua ở `tauri dev`).
pub(crate) fn spawn_startup_check(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8)); // đợi pet khởi động xong, mạng sẵn sàng
        tauri::async_runtime::block_on(check_and_prompt(&app, false));
    });
}

/// Bấm tay từ tray.
pub(crate) fn spawn_manual_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        check_and_prompt(&app, true).await;
    });
}

/// Kiểm tra bản mới (bấm tay ở Cài đặt → Hệ thống). Hộp thoại do Rust hiển thị; trả về
/// `up_to_date` | `declined` | `failed` | `busy` (nếu cài xong thì app tự khởi động lại).
/// Phải là `async` để không chặn luồng chính trong lúc chờ người dùng bấm hộp thoại.
#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> String {
    check_and_prompt(&app, true).await.as_str().to_string()
}
