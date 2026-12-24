// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[allow(dead_code)] // Used by the UI in the next step.
mod audio;

use laika_core::Speaker;
use serde::Serialize;

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    os: &'static str,
    speakers: [Speaker; 2],
}

#[tauri::command]
fn app_info() -> AppInfo {
    println!("app_info requested by the UI");
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        speakers: [Speaker::Me, Speaker::Others],
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("failed to start Laika");
}
