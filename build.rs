fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" {
        if target_env == "msvc" {
            println!("cargo:rustc-link-arg=/STACK:33554432");
        } else {
            println!("cargo:rustc-link-arg=-Wl,--stack,33554432");
        }
    }
}
