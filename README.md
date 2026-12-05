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

Mở **Cài đặt → Nhân vật** (chuột trái vào icon tray) rồi kéo-thả ảnh vào từng ô; xem mục 9.

`public/idle.png`, `idle.gif`, `walk.gif`, `roll.gif`, `puzzled.gif`, `angry.gif` chỉ là **dữ liệu mặc định của `model_1`** (POBIY): lần chạy đầu chúng được đóng gói vào file chạy rồi chép ra thư mục cấu hình. Muốn đổi nhân vật mặc định ngay từ bản build, thay các file này trước khi build; còn người chơi thì tự đổi trong Cài đặt. Ảnh bị ép vào khung vuông và căn đáy – giữa nên chân luôn chạm sàn.

## 4. Chỉnh thông số

| Thông số | File |
|---|---|
| `gravity`, `bounce`, `surface_mode` (`Bounce`/`Stick`)... | `src-tauri/src/sim/physics.rs` (`Config::default`) |
| `FOOT_OFFSET`, `START_Y_MARGIN`, lực ném, tần số mô phỏng, `CEILING_DROP_*` | `src-tauri/src/common/config.rs` |
| Cấu hình cửa sổ (transparent, always on top, skip taskbar) | `src-tauri/tauri.conf.json` |

## 5. Test physics

```powershell
npm run test:physics
```

## 6. Cấu trúc

```
src-tauri/src/
  lib.rs             # chỉ khai báo module + khởi chạy app
  main.rs
  common/            # dùng chung
    config.rs        #   hằng số cấu hình hành vi (kể cả giới hạn thả dây từ trần)
    settings.rs      #   cài đặt lưu settings.json (Saved, Insets, ActivityLevel)
    events.rs        #   sự kiện gửi sang frontend + TickEvents
    perf.rs          #   đo hiệu năng (chỉ khi đặt POBIY_PERF=1)
  sim/               # mô phỏng
    mod.rs           #   trạng thái mô phỏng Sim, random, lập lịch nghỉ, wake
    physics.rs       #   vật lý thuần, có unit test (cargo test)
    geometry.rs      #   đo màn hình, đặt vị trí/kích thước cửa sổ
    behavior.rs      #   lập lịch hành vi: nghỉ / đi / đu tơ / thả dây
    sleep.rs         #   buồn ngủ / ngủ
    perch.rs, window_scan.rs  # đáp lên mép trên cửa sổ đang mở (quét cửa sổ chỉ chạy trên Windows)
    runner.rs        #   vòng lặp mô phỏng thread nền, phát sự kiện sau mỗi tick
  skills/            # mỗi kỹ năng di chuyển một file/thư mục
    mod.rs           #   enum SpecialSkill
    walk.rs          #   đi bộ dọc sàn–tường–trần, vòng qua góc (có test)
    swing/           #   đu tơ, gom mọi thứ về sợi tơ
      wall.rs        #     đu giữa hai tường + co dây từ sàn lên trần (có test)
      ceiling.rs     #     thả dây từ trần xuống (tối đa 1/3 màn hình, có test)
      style.rs       #     màu, độ dày, độ đậm, hình dáng sợi tơ (có test)
      overlay.rs     #     overlay vẽ sợi tơ
      native_overlay.rs #   (Windows) overlay vẽ native
    planned.rs       #   nhảy / dịch chuyển / bay (chưa làm)
  models/            # mô hình nhân vật
    mod.rs           #   models.json, thư mục models/model_N, kho model (ModelStore)
    files.rs         #   loại file PNG/GIF, ô ảnh (Slot), kiểm tra file thả vào, thời lượng GIF
    select.rs        #   chọn model có trọng số + chọn động tác đứng yên (có test)
    tests.rs         #   unit test của module models
  commands/          # lệnh Tauri: pet.rs (khởi tạo, kéo/thả), settings.rs (cài đặt), models.rs (model)
  system/            # tích hợp hệ thống
    tray.rs          #   system tray
    updater.rs       #   tự cập nhật + lệnh check_for_updates
    focus_guard.rs   #   tự ẩn khi toàn màn hình / khóa máy
    window_frame.rs  #   (Windows) tắt viền DWM
src/
  main.tsx           # chọn cửa sổ theo URL hash: pet / #settings / #swing-overlay
  windows/           # mỗi cửa sổ một thư mục
    pet/PetWindow.tsx             # hiển thị model đang chọn, xoay theo mặt bám, báo kéo/thả
    swing-overlay/SwingOverlay.tsx # vẽ sợi tơ
    settings/
      Settings.tsx       # thanh điều hướng ngang phía trên + các trang
      ModelSettings.tsx  # trang "Mô hình nhân vật" (tab model, kéo-thả ảnh, scale, tỷ lệ)
      SkillsPage.tsx     # trang Kỹ năng (kèm SkillArt: hình minh họa động từng kỹ năng)
      WebStyleCard.tsx   # thẻ chỉnh kiểu sợi tơ theo model (kèm WebPreview: xem trước)
  components/ui.tsx  # component dùng chung: Card, Row, Toggle, Slider, NumberField, TextField, ChoiceCards
  lib/
    models.ts        # kiểu dữ liệu + tiện ích dùng chung cho model
    webStyle.ts      # hình học sợi tơ ở giao diện (khớp style.rs)
    settingsTypes.ts # kiểu dữ liệu của trang Cài đặt
  styles/            # pet.css (nền transparent, pet) + settings.css (cửa sổ cài đặt)
  assets/            # pobiycolor.png, pobiygray.png
public/              # idle.png, idle.gif, walk.gif, roll.gif, puzzled.gif, angry.gif = dữ liệu mặc định của model_1
src-tauri/tauri.conf.json, capabilities/default.json
```

## 7. Giới hạn đã biết (Phase 01)

- Chỉ hỗ trợ **màn hình chính**; chưa xử lý multi-monitor.
- Vùng cửa sổ 40×40 vẫn nhận chuột kể cả phần ảnh trong suốt (chưa click-through theo pixel).
- GIF chỉ có alpha 1-bit nên viền có thể răng cưa; nếu xấu, cân nhắc APNG/WebP.
- Physics và di chuyển cửa sổ chạy trong Rust (thread nền ~120Hz); frontend chỉ hiển thị và báo bắt đầu/kết thúc kéo.
- Vòng lặp tự dừng khi nhân vật đứng yên nên CPU khi idle gần như chỉ còn GIF.
- **FPS** (Cài đặt → Hệ thống → Hiệu năng): FPS của nhện (10–144, mặc định 60) và FPS vẽ tơ (10–144, mặc định 60), lưu trong `settings.json` (`pet_fps`, `web_fps`).
- Bắn tơ từ sàn lên trần: điểm neo ở bất cứ đâu trên trần nhưng lệch ngang tối đa 0,6 × khoảng cách dọc từ pet lên trần (`CEILING_EDGE_MAX_DX_RATIO` trong `config.rs`) để dây không kéo pet xuống dưới sàn.
- **Bấm vào nhện** (không kéo): ngạc nhiên (`puzzled.gif`); bấm dồn dập ≥ 3 lần trong ~1,2 giây thì tức giận (`angry.gif`). Nhện dừng đi lại trong lúc phản ứng (lệnh `pet_poke`). Giữ > 180ms hoặc di chuyển > 4px thì tính là kéo.
- **Nhấc nhện lên**: chạy `scare.gif` (ô "Sợ hãi" trong Cài đặt → Mô hình nhân vật). Muốn đóng gói sẵn cho model_1: đặt file vào `public/scare.gif` rồi build (`build.rs` tự nhận; không có file vẫn build bình thường).
- **Tự ẩn khi toàn màn hình / khóa máy** (`focus_guard.rs`, Windows, dùng `SHQueryUserNotificationState`, kiểm tra mỗi 1,5 giây). Có công tắc trong Cài đặt → Hệ thống. Ẩn thủ công từ tray thì không bị can thiệp.
- **Tự khởi động cùng Windows**: công tắc trong Cài đặt → Hệ thống (plugin `tauri-plugin-autostart`). Chỉ đúng với bản đã build/cài, không phải `tauri dev`.
- **Đáp lên cửa sổ** (`perch.rs`, `window_scan.rs`, Windows): rơi xuống (sau khi đu tơ hoặc bị ném) cắt qua mép trên cửa sổ đang mở thì đứng lên đó và đi lại trong phạm vi mép; cửa sổ đóng/thu nhỏ/kéo đi/bị che thì rơi xuống. Mép là một chiều (chỉ đáp từ trên xuống). Có công tắc trong Cài đặt → Hành vi.
- **Buồn ngủ / ngủ** (`sim/sleep.rs`): ban đêm (mặc định 23h → 6h) pet ngủ (`sleep.gif`); lâu không ai chạm (mặc định 15 phút) pet buồn ngủ (`drowsy.gif`) và đứng yên. Bấm hoặc nhấc pet lên là tỉnh. Cài trong Cài đặt → Hành vi → Giấc ngủ.
- **Đo CPU** (`perf.rs`): đặt `POBIY_PERF=1` rồi chạy (PowerShell: `$env:POBIY_PERF=1; npm run tauri dev`) thì mỗi giây in thời gian vòng mô phỏng / dời cửa sổ / vẽ tơ. `ms/s` ≈ 10 × %CPU. Không đặt biến này thì không đo gì.
- Tơ trên Windows (`skills/swing/native_overlay.rs`) vẽ bằng `UpdateLayeredWindow` vào bitmap alpha nhỏ đúng bằng khung bao sợi tơ, nên không chớp và nhẹ hơn cửa sổ phủ cả màn hình.

## 8. Cửa sổ trong suốt hoàn toàn (Windows 11)

`transparent: true` + `shadow: false` chưa đủ: Windows 11 vẫn vẽ viền/bo góc/bóng DWM quanh cửa sổ không viền. `src-tauri/src/lib.rs` tắt cả ba qua `DwmSetWindowAttribute` (crate `windows`, chỉ biên dịch trên Windows).

## 9. Mô hình nhân vật (model)

Người chơi tự thay nhân vật trong **Cài đặt → Mô hình nhân vật**: mỗi model là một tab `model_1`, `model_2`... (nút ＋ để thêm, không giới hạn số lượng). `model_1` là POBIY mặc định: sửa được, không xóa được.

**Chỉ dùng PNG và GIF** (kiểm tra bằng magic bytes, tối đa 10 MB mỗi file, sai loại thì báo lỗi rõ ràng):

| Ô | File | Khi nào dùng | Thiếu thì |
|---|---|---|---|
| Đứng yên | `idle.png` (**bắt buộc**) | đứng yên | model không hợp lệ, không được chọn |
| Động tác đứng yên | `idle_1.gif`, `idle_2.gif`... (0 đến nhiều) | hết thời gian chờ | chỉ đứng yên với PNG |
| Đi | `walk.gif` | đi bộ và đu tơ (xoay 180°) | PNG đứng yên |
| Lăn | `roll.gif` | bị ném | PNG đứng yên |
| Ngạc nhiên / Tức giận | `puzzled.gif` / `angry.gif` | dây trần bị đứt | PNG đứng yên |

Xóa một `idle_N.gif` thì các file sau tự đánh số lại liên tục.

**Thông số mỗi model:** tên hiển thị; trọng số xuất hiện (UI hiện % = trọng số / tổng các model hợp lệ); scale chung và scale riêng từng ảnh (50%–300%); khoảng chờ giữa 2 lần làm động tác (mặc định 4–10 giây); công tắc "túi xáo" (mặc định tắt).

**Scale:** scale cuối = "Kích thước pet" × scale model × scale animation. Cửa sổ pet tự nới theo scale tổng lớn nhất của model (tối đa 1000 px) để ảnh không bị cắt; vị trí chân và tâm ngang được giữ nhờ `set_size`/`measure_size` có sẵn.

**Chọn model:** random có trọng số khi mở app và mỗi lần bấm "Hiện POBIY" ở tray. Chỉ có 1 model hợp lệ thì không random; trọng số 0 không bao giờ được chọn (trừ khi tất cả đều 0 thì chọn đều). Có thể bấm "Dùng ngay" trong Cài đặt.

**Chọn động tác đứng yên** (`models::select::IdlePicker`): random đều trong `idle_1…idle_N`, không lặp liền kề (bỏ qua khi N = 1), túi xáo nếu bật. Mỗi lần hết thời gian chờ pet chạy đúng 1 vòng GIF (Rust đọc tổng delay các frame) rồi quay về PNG.

**Lưu trữ** (thư mục cấu hình app, trên Windows là `%APPDATA%\com.pobiy.app\`):

```
models.json                      # tên, trọng số, scale, khoảng chờ, túi xáo (thiếu field vẫn đọc được)
models/model_N/idle.png, idle_1.gif, idle_2.gif, walk.gif, roll.gif, puzzled.gif, angry.gif
```

File thả vào được chép sang đó; webview đọc qua asset protocol (`convertFileSrc`, phạm vi chỉ `$APPCONFIG/models/**`). Chỉnh trong Cài đặt thì pet cập nhật ngay qua sự kiện `models-changed`, không cần khởi động lại.

Lệnh Tauri mới: `list_models`, `get_current_model`, `add_model`, `delete_model`, `import_model_file` (nhận file dạng nhị phân, thông tin ô ở header), `remove_model_file`, `update_model`, `set_current_model`, `next_idle_action`.

Test: `cargo test --manifest-path src-tauri/Cargo.toml` (gồm `models::select` và `models`).

## Kỹ năng

- **Đi bộ** luôn bật, không tắt được.
- Kỹ năng đặc biệt chỉ chọn **một** (`skill` trong `settings.json`: `none`, `swing`, `jump`, `teleport`, `fly`; mặc định `swing`). Chọn `none` cho nhân vật chỉ đi bộ như con bò.
- Hiện chỉ `swing` có logic; `jump`, `teleport`, `fly` chọn được nhưng chưa có tác dụng.
- Cửa sổ Cài đặt không còn luôn nằm trên cùng.

## Kiểu sợi tơ (theo từng model)

Trang **Kỹ năng → Đu tơ → Sợi tơ** chỉnh kiểu tơ (có thanh chọn model ngay trong thẻ, mặc định là model đang dùng), lưu trong `models.json`:

| Trường | Ý nghĩa | Khoảng |
|---|---|---|
| `webColor` | màu `#rrggbb` | mặc định `#fff5f5` |
| `webThickness` | độ dày (px logic) | 1–6, mặc định 2 |
| `webOpacity` | độ đậm | 0,2–1, mặc định 1 |
| `webShape` | `solid`, `dashed`, `dotted`, `wavy` | mặc định `solid` |

Thêm hình dáng mới: thêm biến thể vào `WebShape` và nhánh trong `for_each_segment` (`skills/swing/style.rs`), thêm cùng công thức vào `webPath` (`src/lib/webStyle.ts`) và một dòng trong `WEB_SHAPES`.


## 10. Tự cập nhật & phát hành bản mới (GitHub Releases)

App tự kiểm tra bản mới 8 giây sau khi mở (bỏ qua ở `tauri dev`), có bản mới thì hiện hộp thoại **Cập nhật / Để sau**; chọn Cập nhật thì tải, kiểm tra chữ ký, cài rồi tự khởi động lại. Cũng bấm tay được ở tray (**Kiểm tra cập nhật**) hoặc Cài đặt → Hệ thống → Cập nhật. Code: `src-tauri/src/system/updater.rs`.

### Thiết lập một lần

1. Tạo cặp khóa ký (giữ file private **bí mật**, mất là không phát hành tiếp được cho người đã cài):
   ```powershell
   npm run tauri signer generate -- -w $HOME\.tauri\pobiy.key
   ```
2. Dán nội dung file `pobiy.key.pub` vào `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json`.
3. Sửa `OWNER` trong `plugins.updater.endpoints` thành tên tài khoản/tổ chức GitHub (và `Pobiy` nếu repo tên khác).
4. Trên GitHub: **Settings → Secrets and variables → Actions** thêm
   - `TAURI_SIGNING_PRIVATE_KEY`: nội dung file `pobiy.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: mật khẩu khi tạo khóa (để trống nếu không đặt)
5. **Settings → Actions → General → Workflow permissions**: chọn *Read and write permissions*.

### Mỗi lần ra bản mới

```powershell
git tag v0.2.0
git push origin v0.2.0
```

Workflow `.github/workflows/release.yml` tự: gán version theo tag → build → ký → tạo Release kèm bộ cài và `latest.json`. Máy người dùng đọc `releases/latest/download/latest.json` nên chỉ cần Release không phải draft/pre-release.

> Build bản cài ở máy mình (`npm run tauri build`) giờ cần đặt biến môi trường `TAURI_SIGNING_PRIVATE_KEY` (và `..._PASSWORD`) vì đã bật `createUpdaterArtifacts`.
