//! Limits where the window can be clicked. Everything around the bar or panel is transparent.

use std::env;

use gtk::{
    cairo::{RectangleInt, Region},
    prelude::*,
};
use tauri::WebviewWindow;

use super::Bar;

/// Wayland doesn't let apps place a window, keep it on top or take a hotkey, so use XWayland.
pub fn prepare() {
    if env::var_os("GDK_BACKEND").is_none() && env::var_os("DISPLAY").is_some() {
        env::set_var("GDK_BACKEND", "x11");
    }
}

/// The configured size is enough here.
pub fn restore_size(_: &WebviewWindow, _: i32, _: i32) -> tauri::Result<()> {
    Ok(())
}

pub fn cut(window: &WebviewWindow, part: Bar) -> tauri::Result<()> {
    let target = window.clone();
    // GTK only works on the main thread. It uses CSS pixels too.
    window.run_on_main_thread(move || {
        let Ok(window) = target.gtk_window() else {
            return;
        };
        let region = Region::create_rectangle(&RectangleInt::new(
            part.x.round() as i32,
            part.y.round() as i32,
            part.width.round() as i32,
            part.height.round() as i32,
        ));
        window.input_shape_combine_region(Some(&region));
    })
}

pub fn after_show(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}
