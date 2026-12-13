//! Các hằng số cấu hình hành vi pet. Chỉnh tại đây.

use std::time::Duration;

pub(crate) const FOOT_OFFSET: f64 = 0.0;
pub(crate) const START_Y_MARGIN: f64 = 0.0;
pub(crate) const THROW_WINDOW_MS: u128 = 80;
pub(crate) const THROW_SCALE: f64 = 1.0;
/// FPS của vòng mô phỏng (cử động nhện) và của việc vẽ tơ — chỉnh được trong Cài đặt.
pub(crate) const PET_FPS_MIN: u16 = 10;
pub(crate) const PET_FPS_MAX: u16 = 144;
pub(crate) const PET_FPS_DEFAULT: u16 = 60;
pub(crate) const WEB_FPS_MIN: u16 = 10;
pub(crate) const WEB_FPS_MAX: u16 = 144;
pub(crate) const WEB_FPS_DEFAULT: u16 = 60;
/// Đi bộ rất chậm (vài px mỗi khung) nên chỉ cần chừng này FPS dù FPS của nhện đặt cao hơn.
/// Các chuyển động nhanh (đu tơ, rơi, bị kéo) vẫn dùng đủ FPS đã đặt.
pub(crate) const WALK_FPS_CAP: u16 = 30;
/// Khi nhện đứng yên, vòng lặp chỉ thức dậy mỗi chừng này để xem có việc mới không.
pub(crate) const IDLE_TICK: Duration = Duration::from_millis(50);

pub(crate) fn pet_frame(fps: u16) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.clamp(PET_FPS_MIN, PET_FPS_MAX)))
}

pub(crate) fn web_frame(fps: u16) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.clamp(WEB_FPS_MIN, WEB_FPS_MAX)))
}
pub(crate) const INSET_MIN: f64 = -400.0; // cho phép nới vùng ra ngoài màn hình tối đa 400px
pub(crate) const INSET_MAX: f64 = 1500.0;
pub(crate) const SIZE_MIN: f64 = 24.0;
pub(crate) const SIZE_MAX: f64 = 200.0;
pub(crate) const SIZE_DEFAULT: f64 = 40.0;

// --- Hành vi đi lại ---
pub(crate) const REST_MIN_S: f64 = 2.0; // nghỉ giữa các lần đi (giây)
pub(crate) const REST_MAX_S: f64 = 6.0;
pub(crate) const WALK_MIN_S: f64 = 1.5; // mỗi lần đi kéo dài (giây)
pub(crate) const WALK_MAX_S: f64 = 4.0;
pub(crate) const WALK_CHANCE: f64 = 0.7; // xác suất đi sau khi nghỉ xong (còn lại nghỉ tiếp)
pub(crate) const WALK_SPEED_PER_SIZE: f64 = 1.2; // tốc độ = cỡ pet × hệ số này (px/s)
pub(crate) const EDGE_MARGIN: f64 = 30.0; // gần mép hơn mức này thì chọn hướng ra xa mép

// --- Ngủ ---
/// Ban đêm, pet chỉ ngủ khi đã không ai chạm ít nhất chừng này giây (bị bấm thức dậy thì không ngủ lại ngay).
pub(crate) const NIGHT_QUIET_S: u64 = 45;
pub(crate) const SLEEP_IDLE_MIN_DEFAULT: u16 = 15; // phút không ai chạm → buồn ngủ (0 = tắt)
pub(crate) const SLEEP_IDLE_MIN_MAX: u16 = 600;
pub(crate) const NIGHT_START_DEFAULT: u8 = 23;
pub(crate) const NIGHT_END_DEFAULT: u8 = 6;

// --- Đu tơ ---
pub(crate) const WEB_SWING_CHANCE_DEFAULT: u8 = 5;
pub(crate) const WEB_SWING_DAMPING: f64 = 0.03;
pub(crate) const WEB_SWING_LAUNCH_MARGIN: f64 = 1.2; // khi bắn tơ, chiều cao release_y phải cao hơn anchor_y × margin
pub(crate) const WEB_SWING_RELEASE_ANGLES: [f64; 7] = [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8];

/// Bắn tơ từ sàn lên trần: điểm neo chỉ được lệch ngang so với pet tối đa
/// (khoảng cách dọc từ pet lên trần) × hệ số này. Dây dài hơn mức đó thì lúc lắc qua phía dưới
/// điểm neo pet bị đẩy xuống dưới sàn (đụng đầu). Đã mô phỏng an toàn cho màn hình cao 250–1300px.
pub(crate) const CEILING_EDGE_MAX_DX_RATIO: f64 = 0.6;

// --- Thả dây từ trần ---
/// Độ dài thả dây tối đa = 1/3 chiều cao màn hình (work area).
pub(crate) const CEILING_DROP_MAX_FRACTION: f64 = 1.0 / 3.0;
/// Độ dài thả dây tối thiểu (tỉ lệ chiều cao màn hình) để dây không bị quá ngắn.
/// Mỗi lần thả, độ dài được random trong khoảng [MIN, MAX].
pub(crate) const CEILING_DROP_MIN_FRACTION: f64 = 0.1;
/// Vận tốc ngang tối thiểu (px/s) để coi là đang đu về một hướng (lật ảnh "mặt bên"); chậm hơn thì giữ hướng cũ.
pub(crate) const SWING_DIR_MIN_SPEED: f64 = 30.0;

// --- Chào hỏi (mở app / quay lại) ---
/// Bấm/kéo pet sau ít nhất chừng này phút không chạm thì pet chào (0 = tắt chào khi quay lại).
pub(crate) const GREET_AWAY_MIN_DEFAULT: u16 = 10;
pub(crate) const GREET_AWAY_MIN_MAX: u16 = 600;
/// Chào sau khi mở app: chờ chừng này (ms) kể từ lúc cửa sổ pet sẵn sàng (pet cần rơi xuống đã).
pub(crate) const GREET_START_DELAY_MS: u64 = 800;
/// Chào khi quay lại: chờ chừng này (ms) sau cú chạm để phản ứng bấm (ngạc nhiên…) kịp kết thúc.
pub(crate) const GREET_TOUCH_DELAY_MS: u64 = 2_000;

// ---- Bay (kỹ năng Bay): từ cạnh màn hình này sang cạnh khác theo một vòng cung nhẹ ----
pub(crate) const FLY_CHANCE_DEFAULT: u8 = 20; // % mỗi lần hết giờ nghỉ (khi kỹ năng là Bay); chỉnh được trong Cài đặt → Kỹ năng
pub(crate) const FLY_ARC_CHANCE_DEFAULT: u8 = 34;
pub(crate) const FLY_SINE_CHANCE_DEFAULT: u8 = 33;
pub(crate) const FLY_CIRCLE_CHANCE_DEFAULT: u8 = 33;
pub(crate) const FLY_CURSOR_ORBIT_CHANCE_DEFAULT: u8 = 8;
pub(crate) const FLY_SPEED_PER_SIZE: f64 = 5.0; // tốc độ trung bình = cỡ pet × hệ số này (px/s)
pub(crate) const FLY_SPEED_PCT_DEFAULT: u16 = 100; // tốc độ bay người dùng chỉnh (%), áp dụng cho mọi kiểu bay
pub(crate) const FLY_SPEED_PCT_MIN: u16 = 50;
pub(crate) const FLY_SPEED_PCT_MAX: u16 = 300;
pub(crate) const FLY_MIN_S: f64 = 1.2; // chuyến bay ngắn nhất / dài nhất (giây)
pub(crate) const FLY_MAX_S: f64 = 5.0;
pub(crate) const FLY_BOW_MIN: f64 = 0.10; // độ cong: điểm điều khiển lệch khỏi đường thẳng bấy nhiêu lần chiều dài chuyến bay
pub(crate) const FLY_BOW_MAX: f64 = 0.22;
pub(crate) const FLY_CIRCLE_RADIUS_MIN_PX: u16 = 80;
pub(crate) const FLY_CIRCLE_RADIUS_MAX_PX: u16 = 150;
pub(crate) const FLY_CIRCLE_RADIUS_LIMIT_MIN_PX: u16 = 20;
pub(crate) const FLY_CIRCLE_RADIUS_LIMIT_MAX_PX: u16 = 400;
pub(crate) const FLY_SHORT_CHORD_FRACTION: f64 = 0.4; // quãng ngắn hơn tỉ lệ này bay thẳng
pub(crate) const FLY_PLAN_TRIES: usize = 6; // bốc thăm điểm đến tối đa bấy nhiêu lần
pub(crate) const FLY_LEAN_DEG: f64 = 28.0; // góc nghiêng tối đa của nhân vật nhìn chính diện (nghiêng theo hướng bay)
pub(crate) const FLY_POSE_EPS_DEG: f64 = 0.4; // góc đổi ít hơn mức này thì khỏi báo lại frontend
// --- chạy tới nút thu nhỏ (–) của ứng dụng đang phóng to rồi bấm ---
pub(crate) const MINIMIZE_CHANCE_DEFAULT: u8 = 5; // % mỗi lần hết thời gian nghỉ (khi có ứng dụng đang phóng to)
pub(crate) const MINIMIZE_RUN_SPEED: f64 = 2.6; // nhân tốc độ đi bộ khi lao tới nút
pub(crate) const MINIMIZE_MAX_RUN_S: f64 = 25.0; // chạy quá lâu chưa tới thì bỏ cuộc
pub(crate) const MINIMIZE_CHECK_MS: u64 = 250; // cách bao lâu kiểm tra lại cửa sổ mục tiêu còn đó/nút còn ở chỗ cũ
pub(crate) const MINIMIZE_ARRIVE_PX: f64 = 8.0; // cách điểm bấm tối đa chừng này là tới nơi
pub(crate) const MINIMIZE_PRESS_MS: u64 = 700; // thời gian "bấm" tối thiểu (dài hơn nếu ảnh Nhảy cẫng dài hơn)
pub(crate) const MINIMIZE_CD_S_DEFAULT: u16 = 480; // thời gian hồi sau khi bấm thành công: cố định, không random (mặc định 8 phút)
pub(crate) const MINIMIZE_CD_S_MAX: u16 = 3_600;
pub(crate) const MINIMIZE_ABORT_COOLDOWN_S: f64 = 20.0; // nghỉ ngắn sau khi bỏ dở giữa chừng
/// Lời chào chưa phát được (đang đi, đang ngủ…) quá chừng này giây thì bỏ, khỏi chào muộn.
pub(crate) const GREET_EXPIRE_S: u64 = 30;
/// Giữ pet đứng yên thêm chừng này (ms) sau khi hết một vòng GIF hành động mới.
pub(crate) const ACTION_HOLD_EXTRA_MS: u64 = 300;

// --- Chóng mặt: người dùng cầm pet rồi quay vòng tròn (hoặc gần tròn) ---
/// Chỉ xét chuyển động của con trỏ trong khoảng này (ms) gần nhất: quay chậm rải ra quá lâu không tính.
pub(crate) const DIZZY_WINDOW_MS: u128 = 2_500;
/// Số vòng (1 vòng = 360°) tối thiểu trong khoảng trên để bắt đầu chóng mặt. 1,25 vòng = "gần tròn" cũng được.
pub(crate) const DIZZY_ENTER_TURNS: f64 = 1.25;
/// Đang chóng mặt thì chỉ hết khi số vòng trong khoảng trên tụt xuống dưới mức này (tránh chớp tắt).
pub(crate) const DIZZY_EXIT_TURNS: f64 = 0.6;
/// Bán kính quay trung bình tối thiểu (logical px). Nhỏ hơn thì coi là tay run, không phải quay.
pub(crate) const DIZZY_MIN_RADIUS: f64 = 20.0;
/// Chỉ ghi mẫu khi con trỏ dời ít nhất chừng này (logical px) so với mẫu trước, để lọc nhiễu.
pub(crate) const DIZZY_MIN_STEP: f64 = 4.0;
/// Một đoạn giữa hai mẫu quét góc lớn hơn mức này (rad) là đi xuyên qua tâm (lắc thẳng qua lại),
/// chiều quay mơ hồ nên bỏ qua. Quay tròn thật (bán kính ≥ `DIZZY_MIN_RADIUS`) không bao giờ đi xuyên tâm.
pub(crate) const DIZZY_MAX_STEP_ANGLE: f64 = 0.75 * std::f64::consts::PI;
/// Góc quay ròng / tổng góc đã quét phải đạt tỉ lệ này (0–1). Quay tròn ≈ 1; lắc qua lại, ngoáy lung tung thấp hơn nhiều.
pub(crate) const DIZZY_MIN_CONSISTENCY: f64 = 0.6;

// --- Con trỏ chuột: đuổi theo, giật mình, tơ kéo con trỏ ---
/// Chu kỳ đọc vị trí con trỏ (chỉ đọc khi cần: đang bật đuổi/giật mình và pet đang thức).
pub(crate) const CURSOR_POLL: Duration = Duration::from_millis(50);
// --- để chuột gần nhân vật một lúc → chào ---
/// Con trỏ nằm trong vùng quanh nhân vật liên tục chừng này giây thì nhân vật chào.
pub(crate) const DWELL_GREET_S: u64 = 3;
/// Vùng quanh nhân vật = cửa sổ nhân vật nới ra mỗi phía thêm (tỉ lệ cạnh cửa sổ), tối thiểu `DWELL_MARGIN_MIN_PX`.
pub(crate) const DWELL_MARGIN_FRAC: f64 = 0.5;
pub(crate) const DWELL_MARGIN_MIN_PX: f64 = 16.0;
/// Con trỏ phải ĐỨNG YÊN: lệch khỏi điểm mốc quá chừng này (px) thì tính lại 3 giây từ đầu (bỏ qua rung tay nhẹ).
pub(crate) const DWELL_STILL_PX: f64 = 10.0;
/// Chạy lại gần con trỏ. Mỗi lần hết thời gian nghỉ có xác suất `chase_chance`; chỉ chạy khi con trỏ
/// ĐỨNG YÊN ít nhất `chase_still_s` giây (mặc định `CHASE_STILL_S_DEFAULT`). Con trỏ đang di chuyển thì không chạy lại gần, và đang chạy
/// mà con trỏ động đậy lại (đứng yên chưa tới `CHASE_ABORT_STILL_S` giây) thì dừng lại.
pub(crate) const CHASE_CHANCE_DEFAULT: u8 = 20;
/// Thời gian con trỏ phải đứng yên (giây) trước khi nhân vật có thể chạy lại gần; người dùng chỉnh được.
pub(crate) const CHASE_STILL_S_DEFAULT: u16 = 5;
pub(crate) const CHASE_STILL_S_MIN: u16 = 1;
pub(crate) const CHASE_STILL_S_MAX: u16 = 60;
pub(crate) const CHASE_ABORT_STILL_S: f64 = 1.0;
/// Con trỏ chỉ tính là "đã động" khi lệch khỏi điểm mốc ít nhất chừng này (px); nhích chậm dưới mức này vẫn là đứng yên.
pub(crate) const CURSOR_STILL_PX: f64 = 6.0;
/// Thời gian đuổi (giây): mỗi lần đuổi lấy ngẫu nhiên trong [chase_min_s, chase_max_s]; hết hạn mà chưa tới thì bỏ cuộc.
pub(crate) const CHASE_MAX_S_DEFAULT: u16 = 8;
pub(crate) const CHASE_MAX_S_MIN: u16 = 1;
pub(crate) const CHASE_MAX_S_MAX: u16 = 60;
pub(crate) const CHASE_MIN_S_DEFAULT: u16 = 2;
/// Coi là "tới gần" khi cách điểm chiếu của con trỏ lên mặt bám (dọc viền màn hình) ≤ cỡ pet × hệ số này (tối thiểu `CHASE_STOP_MIN_PX`).
pub(crate) const CHASE_STOP_FACTOR: f64 = 1.0;
pub(crate) const CHASE_STOP_MIN_PX: f64 = 40.0;
/// Chọn mặt bám theo cạnh màn hình gần con trỏ nhất; chỉ đổi sang mặt khác khi nó gần hơn mặt đang đuổi thêm chừng này (px), tránh đổi qua đổi lại.
pub(crate) const CHASE_SURFACE_HYSTERESIS_PX: f64 = 80.0;

/// Vùng giữa màn hình (% chiều rộng và % chiều cao) mà con trỏ phải nằm trong thì pet mới chạy lại gần
/// và kéo con trỏ. 67 ≈ 2/3 màn hình ở giữa; 100 = cả màn hình.
pub(crate) const CURSOR_ZONE_PCT_DEFAULT: u8 = 67;
pub(crate) const CURSOR_ZONE_PCT_MIN: u8 = 20;

/// Giật mình: con trỏ lao về phía pet đủ nhanh và đủ gần.
pub(crate) const STARTLE_SPEED: f64 = 1800.0; // px/s
pub(crate) const STARTLE_RADIUS: f64 = 250.0; // px, tính từ tâm pet
pub(crate) const STARTLE_MIN_COS: f64 = 0.7; // hướng di chuyển lệch khỏi hướng về pet không quá ~45°
pub(crate) const STARTLE_HOLD_MS: u64 = 1_500; // đứng yên tối thiểu khi giật mình; frontend phát đúng 1 vòng GIF Ngạc nhiên rồi quay về

/// Nghỉ giữa các phản ứng (ngạc nhiên khi bấm / giật mình khi chuột lao tới): sau khi một phản ứng phát xong,
/// phản ứng kế tiếp phải chờ ngẫu nhiên trong [min, max] giây. Người dùng chỉnh được; 0 = không nghỉ.
/// Tức giận (bấm dồn dập ≥ 3 lần) không bị chặn bởi thời gian nghỉ này, nếu không sẽ không bao giờ xảy ra
/// (lần bấm đầu đã bắt đầu thời gian nghỉ).
pub(crate) const REACTION_CD_MIN_S_DEFAULT: u16 = 5;
pub(crate) const REACTION_CD_MAX_S_DEFAULT: u16 = 5;
pub(crate) const REACTION_CD_S_MAX: u16 = 300;

/// Tơ kéo con trỏ (chỉ khi kỹ năng là Đu tơ, mặc định tắt).
pub(crate) const WEB_PULL_CHANCE_DEFAULT: u8 = 30;
/// Tốc độ kéo con trỏ (px/s): thấp để con trỏ trôi từ từ. Thời gian kéo = quãng / tốc độ, kẹp trong [MIN, MAX].
pub(crate) const PULL_SPEED_PX_S: f64 = 50.0;
pub(crate) const PULL_MIN_MS: f64 = 4_000.0;
/// Bắn tơ lên dính con trỏ (sợi tơ vươn từ pet tới con trỏ) trước khi bắt đầu kéo.
pub(crate) const PULL_SHOOT_MS: u64 = 600;
pub(crate) const PULL_MAX_MS: f64 = 12_000.0;
/// Chỉ bắt đầu kéo khi con trỏ không đang di chuyển nhanh (px/s).
pub(crate) const PULL_START_MAX_SPEED: f64 = 300.0;
/// Con trỏ bị giật lệch khỏi vị trí mình vừa đặt ít nhất chừng này (px) VÀ đủ nhanh (xem dưới) thì tơ đứt, pet bị quăng.
pub(crate) const PULL_BREAK_MIN_PX: f64 = 24.0;
/// ...và nhanh hơn tốc độ này (px/s) trong một khung hình: tay giật thật, không phải nhích nhẹ.
pub(crate) const PULL_BREAK_SPEED: f64 = 1_200.0;
/// Hệ số quăng: vận tốc pet = vận tốc tay giật × hệ số này (rồi bị chặn bởi `max_speed`).
pub(crate) const PULL_FLING_SCALE: f64 = 1.0;
/// Lúc đang bắn tơ (chưa dính): con trỏ né đi xa chừng này (px) thì tơ trượt, huỷ lượt kéo (không quăng).
pub(crate) const PULL_DODGE_PX: f64 = 80.0;
/// Độ cứng của dây (0..1): 0 = dây mềm, chuột đi theo tay người dùng; 1 = dây cứng, giữ chặt con trỏ (chỉ giật đủ mạnh mới đứt).
pub(crate) const PULL_STIFFNESS_DEFAULT: f64 = 0.4;
/// Kéo êm: tăng tốc trong `PULL_RAMP_S` giây đầu, chậm dần trong `PULL_SLOW_ZONE_PX` cuối (không dưới `PULL_MIN_SLOW` × tốc độ), dừng khi còn `PULL_ARRIVE_PX`.
pub(crate) const PULL_RAMP_S: f64 = 0.8;
/// Chuột lệch quá chừng này (px) so với chỗ mình vừa đặt thì coi là tay người dùng nhích; mỗi khung dời tối đa `PULL_MAX_STEP_PX`.
pub(crate) const PULL_NUDGE_PX: f64 = 4.0;
pub(crate) const PULL_MAX_STEP_PX: f64 = 3.0;
pub(crate) const PULL_SLOW_ZONE_PX: f64 = 80.0;
pub(crate) const PULL_MIN_SLOW: f64 = 0.25;
pub(crate) const PULL_ARRIVE_PX: f64 = 6.0;
// --- Dịch chuyển (kỹ năng Teleport) ---
pub(crate) const TELE_NORMAL_CHANCE_DEFAULT: u8 = 10; // % mỗi lần hết giờ nghỉ: dịch chuyển tới một điểm bất kỳ trên cạnh màn hình
pub(crate) const TELE_COMBO_CHANCE_DEFAULT: u8 = 10;  // % mỗi lần hết giờ nghỉ: liên hoàn nhiều lần
pub(crate) const TELE_COMBO_HOPS_DEFAULT: u8 = 4;     // số lần nhảy của một combo
pub(crate) const TELE_COMBO_HOPS_MIN: u8 = 2;
pub(crate) const TELE_COMBO_HOPS_MAX: u8 = 8;
pub(crate) const TELE_CURSOR_CHANCE_DEFAULT: u8 = 8;  // % mỗi lần hết giờ nghỉ: tới con trỏ rồi lơ lửng theo nó
pub(crate) const TELE_HOVER_S_DEFAULT: u8 = 3;        // lơ lửng theo con trỏ bao lâu (giây)
pub(crate) const TELE_HOVER_S_MAX: u8 = 10;
pub(crate) const TELE_POLL_S_DEFAULT: u8 = 1;         // cập nhật lại vị trí con trỏ mỗi bao lâu (giây)
pub(crate) const TELE_POLL_S_MAX: u8 = 5;
pub(crate) const TELE_SWAP_CHANCE_DEFAULT: u8 = 5;    // % mỗi lần hết giờ nghỉ: hoán đổi chỗ với con trỏ (mặc định TẮT)
pub(crate) const TELE_FLASH_STYLE_DEFAULT: u8 = 2;    // 0 tắt, 1 chớp, 2 vệt sáng, 3 lấp lánh
pub(crate) const TELE_FLASH_COLOR_DEFAULT: u32 = 0x7DE3FF;