fn main() {
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if system != "windows" {
        println!("cargo::error=Laika only runs on Windows. To build it from Linux, see docs/development.md.");
        return;
    }
    tauri_build::build()
}
