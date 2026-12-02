//! Đo thời gian các phần nặng để tìm chỗ tốn CPU. CHỈ chạy khi đặt biến môi trường `POBIY_PERF=1`
//! (PowerShell: `$env:POBIY_PERF=1; npm run tauri dev`); không đặt thì gần như không tốn gì.
//! Mỗi giây in một dòng ra terminal. "ms/s" là số mili-giây thực tế đã dùng trong 1 giây,
//! nên 15 ms/s ≈ 1,5% của một nhân CPU.
#![allow(dead_code)]

use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    OnceLock,
};
use std::time::{Duration, Instant};

pub(crate) static LOOP_N: AtomicU64 = AtomicU64::new(0); // số khung của vòng mô phỏng
pub(crate) static LOOP_US: AtomicU64 = AtomicU64::new(0); // tổng thời gian làm việc của vòng
pub(crate) static PUT_US: AtomicU64 = AtomicU64::new(0); // riêng việc dời cửa sổ nhện
pub(crate) static DRAW_N: AtomicU64 = AtomicU64::new(0); // số lần vẽ lại sợi tơ
pub(crate) static DRAW_SKIP: AtomicU64 = AtomicU64::new(0); // số lần bỏ qua vì giống khung trước
pub(crate) static DRAW_US: AtomicU64 = AtomicU64::new(0); // tổng thời gian vẽ tơ
pub(crate) static ULW_US: AtomicU64 = AtomicU64::new(0); // riêng lệnh UpdateLayeredWindow
pub(crate) static DRAW_ALLOC: AtomicU64 = AtomicU64::new(0); // số lần cấp lại bitmap
pub(crate) static DRAW_PX: AtomicU64 = AtomicU64::new(0); // tổng số pixel của các bitmap đã vẽ

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("POBIY_PERF").is_some())
}

pub(crate) fn add(target: &AtomicU64, value: u64) {
    if enabled() {
        target.fetch_add(value, Relaxed);
    }
}

/// Đo từ lúc tạo đến lúc bị hủy (hết phạm vi), cộng vào `target` theo micro-giây.
pub(crate) struct Timer {
    target: &'static AtomicU64,
    start: Option<Instant>,
}

pub(crate) fn time(target: &'static AtomicU64) -> Timer {
    Timer { target, start: enabled().then(Instant::now) }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            self.target.fetch_add(start.elapsed().as_micros() as u64, Relaxed);
        }
    }
}

pub(crate) fn spawn_report() {
    if !enabled() {
        return;
    }
    eprintln!("[POBIY perf] đang đo. Mỗi giây một dòng; ms/s ≈ 10 × %CPU của nhân.");
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(1));
        let loops = LOOP_N.swap(0, Relaxed);
        let loop_us = LOOP_US.swap(0, Relaxed);
        let put_us = PUT_US.swap(0, Relaxed);
        let draws = DRAW_N.swap(0, Relaxed);
        let skips = DRAW_SKIP.swap(0, Relaxed);
        let draw_us = DRAW_US.swap(0, Relaxed);
        let draw_px = DRAW_PX.swap(0, Relaxed);
        let ulw_us = ULW_US.swap(0, Relaxed);
        let allocs = DRAW_ALLOC.swap(0, Relaxed);
        if loops == 0 && draws == 0 {
            continue; // đứng yên: không có gì để báo
        }
        let avg_px = if draws > 0 { draw_px / draws } else { 0 };
        eprintln!(
            "[POBIY perf] vòng lặp {loops} khung/s, {:.1} ms/s | dời cửa sổ {:.1} ms/s | vẽ tơ {draws} lần/s (bỏ qua {skips}), {:.1} ms/s (riêng UpdateLayeredWindow {:.1} ms/s, cấp bitmap {allocs} lần), TB {avg_px} px/bitmap",
            loop_us as f64 / 1000.0,
            put_us as f64 / 1000.0,
            draw_us as f64 / 1000.0,
            ulw_us as f64 / 1000.0,
        );
    });
}
