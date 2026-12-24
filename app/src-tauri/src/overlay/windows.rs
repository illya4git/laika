//! Cuts the window with a region, which limits both what's drawn and what can be clicked.

use tauri::WebviewWindow;
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{CreateRectRgn, SetWindowRgn},
    UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOZORDER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    },
};

use super::{physical, Bar};

pub fn prepare() {}

/// Windows limits a window to about the screen's height, which is too low for the headroom on small
/// or strongly scaled screens. Without the "changing" message, that limit isn't applied.
pub fn restore_size(window: &WebviewWindow, width: i32, height: i32) -> tauri::Result<()> {
    let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
    unsafe { SetWindowPos(HWND(window.hwnd()?.0), None, 0, 0, width, height, flags) }
        .map_err(|e| tauri::Error::Io(e.into()))
}

pub fn cut(window: &WebviewWindow, part: Bar) -> tauri::Result<()> {
    let (window, scale) = (HWND(window.hwnd()?.0), window.scale_factor()?);
    let edge = |value| physical(value, scale);
    // Windows owns the region once it's set.
    unsafe {
        let region = CreateRectRgn(
            edge(part.x),
            edge(part.y),
            edge(part.x + part.width),
            edge(part.y + part.height),
        );
        SetWindowRgn(window, Some(region), true);
    }
    Ok(())
}

/// Tool windows appear neither in the taskbar nor in Alt+Tab. Showing the window resets this.
pub fn after_show(window: &WebviewWindow) -> tauri::Result<()> {
    let window = HWND(window.hwnd()?.0);
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let style = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
    }
    Ok(())
}
