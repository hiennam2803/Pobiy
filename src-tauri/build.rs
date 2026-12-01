fn main() {
    // `public/scare.gif` là tuỳ chọn: có file thì đóng gói vào model_1 mặc định,
    // không có thì vẫn build bình thường (không lỗi).
    println!("cargo:rustc-check-cfg=cfg(has_scare_seed)");
    println!("cargo:rerun-if-changed=../public/scare.gif");
    if std::path::Path::new("../public/scare.gif").is_file() {
        println!("cargo:rustc-cfg=has_scare_seed");
    }
    tauri_build::build()
}
