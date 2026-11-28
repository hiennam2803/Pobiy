# POBIY – Phase 01: Desktop Pet & Physics

> One Pet. Every AI.

Phase 01: nhân vật POBIY trong suốt, không viền, luôn nổi trên cùng, rơi xuống đáy work area (trên taskbar), nảy nhẹ, kéo thả được. Chưa có AI/API/database.

**Stack:** Tauri 2 · Rust · React + TypeScript · Windows

## 1. Cài môi trường (Windows 10/11)

1. **Microsoft C++ Build Tools**: https://visualstudio.microsoft.com/visual-cpp-build-tools/ → chọn workload *Desktop development with C++*.
2. **WebView2 Runtime**: Windows 11 có sẵn; Windows 10 tải tại https://developer.microsoft.com/microsoft-edge/webview2/
3. **Rust**: https://rustup.rs → cài xong mở lại terminal, kiểm tra `rustc --version`.
4. **Node.js LTS (>= 22.6)**: https://nodejs.org → kiểm tra `node -v`.

## 2. Chạy

```powershell
npm install
npm run tauri dev
```

Lần đầu biên dịch Rust mất vài phút. Build bản cài: `npm run tauri build` (file ra ở `src-tauri/target/release/bundle/`).

Thoát app khi dev: nhấn `Ctrl+C` ở terminal (cửa sổ pet không có nút đóng theo thiết kế Phase 01).

## 3. Thay hình nhân vật

`public/idle.gif` hiện là **hình giữ chỗ**. Chép file `idle.gif` thật của bạn đè lên. Nếu chân nhân vật lơ lửng do ảnh có viền trong suốt phía dưới, chỉnh `FOOT_OFFSET` trong `src/App.tsx`.

## 4. Chỉnh thông số

| Thông số | File |
|---|---|
| `gravity`, `bounce`, `surface_mode` (`Bounce`/`Stick`)... | `src-tauri/src/physics.rs` (`Config::default`) |
| `FOOT_OFFSET`, `START_Y_MARGIN`, lực ném, tần số mô phỏng | `src-tauri/src/lib.rs` |
| Cấu hình cửa sổ (transparent, always on top, skip taskbar) | `src-tauri/tauri.conf.json` |

## 5. Test physics

```powershell
npm run test:physics
```

## 6. Cấu trúc

```
src-tauri/src/physics.rs  # vật lý thuần, có unit test (cargo test)
src-tauri/src/lib.rs      # vòng lặp mô phỏng, kéo thả, hình học màn hình
src/App.tsx           # hiển thị, xoay theo mặt bám, báo kéo/thả
src/styles.css        # nền transparent
public/idle.gif
src-tauri/tauri.conf.json, capabilities/default.json
src-tauri/src/lib.rs, main.rs
```

## 7. Giới hạn đã biết (Phase 01)

- Chỉ hỗ trợ **màn hình chính**; chưa xử lý multi-monitor.
- Vùng cửa sổ 40×40 vẫn nhận chuột kể cả phần ảnh trong suốt (chưa click-through theo pixel).
- GIF chỉ có alpha 1-bit nên viền có thể răng cưa; nếu xấu, cân nhắc APNG/WebP.
- Physics và di chuyển cửa sổ chạy trong Rust (thread nền ~120Hz); frontend chỉ hiển thị và báo bắt đầu/kết thúc kéo.
- Vòng lặp tự dừng khi nhân vật đứng yên nên CPU khi idle gần như chỉ còn GIF.

## 8. Cửa sổ trong suốt hoàn toàn (Windows 11)

`transparent: true` + `shadow: false` chưa đủ: Windows 11 vẫn vẽ viền/bo góc/bóng DWM quanh cửa sổ không viền. `src-tauri/src/lib.rs` tắt cả ba qua `DwmSetWindowAttribute` (crate `windows`, chỉ biên dịch trên Windows).
