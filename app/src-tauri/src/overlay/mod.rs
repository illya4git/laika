//! The floating window: a small bar that opens into a panel.
//!
//! The window always has room for the panel and for notices above it. Everything that isn't in use
//! is cut off, so clicks there reach the apps below. Resizing the window instead made it flicker.
//!
//! This file has the parts that every system shares. `system` does the cutting.

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod system;

use std::{collections::HashSet, fs, path::PathBuf, sync::Mutex};

use serde::{Deserialize, Serialize};
use tauri::{
    plugin::TauriPlugin, App, AppHandle, Emitter, Manager, Monitor, PhysicalPosition, State,
    WebviewWindow, Window, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// All sizes are in CSS pixels. The window in `tauri.conf.json` is as wide as the panel, and as high
/// as the panel and the headroom together.
const PANEL: (f64, f64) = (460.0, 640.0);
/// Space above the panel that it can grow into for notices.
const HEADROOM: f64 = 240.0;
const BAR: (f64, f64) = (156.0, 48.0);
/// Between the bar and the bottom of the screen at first.
const MARGIN: f64 = 12.0;

/// Where the bar is inside the window, or another part of the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bar {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

pub struct Layout {
    bar: Bar,
    expanded: bool,
    /// How far the panel has grown for notices.
    extra: f64,
    /// How far that moved the window down, in physical pixels.
    shift: i32,
}

impl Layout {
    /// The part of the window that's in use.
    fn visible(&self) -> Bar {
        if !self.expanded {
            return self.bar;
        }
        Bar {
            x: 0.0,
            y: HEADROOM - self.extra,
            width: PANEL.0,
            height: PANEL.1 + self.extra,
        }
    }
}

/// What the UI needs to draw itself.
#[derive(Debug, Serialize)]
pub struct Place {
    bar: Bar,
    headroom: f64,
}

impl From<Bar> for Place {
    fn from(bar: Bar) -> Self {
        Self {
            bar,
            headroom: HEADROOM,
        }
    }
}

type LayoutState<'a> = State<'a, Mutex<Layout>>;

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

fn physical(value: f64, scale: f64) -> i32 {
    (value * scale).round() as i32
}

impl Area {
    fn work_area(monitor: &Monitor) -> Self {
        let area = monitor.work_area();
        Self {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width as i32,
            height: area.size.height as i32,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    fn first_bar(&self, scale: f64) -> (i32, i32) {
        (
            self.x + (self.width - physical(BAR.0, scale)) / 2,
            self.y + self.height - physical(BAR.1 + MARGIN, scale),
        )
    }

    /// Where the window goes for a bar at `x`, `y`, and where the bar is inside it. The panel opens
    /// upwards from the bar if there's room, and stays on the screen with `extra` above it.
    fn window(&self, x: i32, y: i32, scale: f64, extra: f64) -> ((i32, i32), Bar) {
        let (width, height) = (physical(PANEL.0, scale), physical(PANEL.1, scale));
        let (bar_width, bar_height) = (physical(BAR.0, scale), physical(BAR.1, scale));
        let left = x + (bar_width - width) / 2;
        let left = left.min(self.x + self.width - width).max(self.x);
        let up = y + bar_height - height;
        let top = if up >= self.y { up } else { y };
        let top = top
            .min(self.y + self.height - height)
            .max(self.y + physical(extra, scale));
        let top = top - physical(HEADROOM, scale);
        let bar = Bar {
            x: f64::from(x - left) / scale,
            y: f64::from(y - top) / scale,
            width: BAR.0,
            height: BAR.1,
        };
        ((left, top), bar)
    }
}

/// The bar's place on the screen, in physical pixels.
fn bar_on_screen(window: &WebviewWindow, bar: Bar) -> tauri::Result<(i32, i32)> {
    let (scale, corner) = (window.scale_factor()?, window.outer_position()?);
    Ok((
        corner.x + physical(bar.x, scale),
        corner.y + physical(bar.y, scale),
    ))
}

/// Undoes any limit that the system put on the window's size.
fn restore_size(window: &WebviewWindow) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let height = physical(PANEL.1, scale) + physical(HEADROOM, scale);
    system::restore_size(window, physical(PANEL.0, scale), height)
}

/// Runs before anything else, because some choices can't be changed later.
pub fn prepare() {
    system::prepare();
}

fn position_path(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("position.json"))
}

fn save_position(window: &WebviewWindow) -> tauri::Result<()> {
    let bar = window.state::<Mutex<Layout>>().lock().unwrap().bar;
    let position = bar_on_screen(window, bar)?;
    let path = position_path(window.app_handle())?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, serde_json::to_vec(&position)?)?;
    Ok(())
}

/// Shows the bar where it was last time, or at the bottom centre of the screen.
pub fn show(app: &App) -> tauri::Result<()> {
    let window = app.get_webview_window("main").expect("the only window");
    let saved = position_path(app.handle())
        .ok()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<(i32, i32)>(&bytes).ok());
    let monitors = window.available_monitors()?;
    // The screen it was on may be gone.
    let on_saved = saved.and_then(|(x, y)| {
        let monitor = monitors.iter().find(|m| {
            let half = |size| physical(size, m.scale_factor()) / 2;
            Area::work_area(m).contains(x + half(BAR.0), y + half(BAR.1))
        })?;
        Some((monitor.clone(), (x, y)))
    });
    let first = || {
        let monitor = window.primary_monitor().ok()??;
        let monitor = Some(monitor).or_else(|| monitors.first().cloned())?;
        let bar = Area::work_area(&monitor).first_bar(monitor.scale_factor());
        Some((monitor, bar))
    };
    let mut layout = Layout {
        bar: Bar {
            x: (PANEL.0 - BAR.0) / 2.0,
            y: HEADROOM + PANEL.1 - BAR.1,
            width: BAR.0,
            height: BAR.1,
        },
        expanded: false,
        extra: 0.0,
        shift: 0,
    };
    if let Some((monitor, (x, y))) = on_saved.or_else(first) {
        let (corner, bar) = Area::work_area(&monitor).window(x, y, monitor.scale_factor(), 0.0);
        window.set_position(PhysicalPosition::new(corner.0, corner.1))?;
        layout.bar = bar;
    }
    restore_size(&window)?;
    system::cut(&window, layout.visible())?;
    app.manage(Mutex::new(layout));
    window.show()?;
    system::after_show(&window)
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let Some(webview) = window.get_webview_window(window.label()) else {
        return;
    };
    match event {
        WindowEvent::CloseRequested { .. } => {
            if let Err(e) = save_position(&webview) {
                eprintln!("can't save the position: {e}");
            }
        }
        // The cut is in physical pixels, so a screen with another scale needs a new one.
        WindowEvent::ScaleFactorChanged { .. } => {
            let Some(layout) = window.try_state::<Mutex<Layout>>() else {
                return;
            };
            let visible = layout.lock().unwrap().visible();
            let _ = system::cut(&webview, visible);
        }
        _ => {}
    }
}

#[tauri::command]
pub fn place(layout: LayoutState) -> Place {
    layout.lock().unwrap().bar.into()
}

/// Makes room for the panel, with `extra` above it for notices.
#[tauri::command]
pub fn expand(window: WebviewWindow, layout: LayoutState, extra: f64) -> Result<Place, String> {
    let open = || -> tauri::Result<Place> {
        let extra = extra.clamp(0.0, HEADROOM);
        let old = layout.lock().unwrap().bar;
        let (x, y) = bar_on_screen(&window, old)?;
        let mut bar = old;
        if let Some(monitor) = window.current_monitor()? {
            let area = Area::work_area(&monitor);
            let (corner, inside) = area.window(x, y, window.scale_factor()?, extra);
            window.set_position(PhysicalPosition::new(corner.0, corner.1))?;
            bar = inside;
        }
        let new = Layout {
            bar,
            expanded: true,
            extra,
            shift: 0,
        };
        let visible = new.visible();
        *layout.lock().unwrap() = new;
        // The window may have come from a screen with another scale.
        restore_size(&window)?;
        system::cut(&window, visible)?;
        window.set_focus()?;
        Ok(bar.into())
    };
    open().map_err(|e| e.to_string())
}

/// Changes the room for notices above the open panel. If the screen ends there, the window moves
/// down for as long as it's needed. The bar's place on the screen stays the same.
#[tauri::command]
pub fn set_extra(window: WebviewWindow, layout: LayoutState, extra: f64) -> Result<Place, String> {
    let change = || -> tauri::Result<Place> {
        let extra = extra.clamp(0.0, HEADROOM);
        let scale = window.scale_factor()?;
        let corner = window.outer_position()?;
        let old_shift = layout.lock().unwrap().shift;
        let shift = window.current_monitor()?.map_or(0, |monitor| {
            let top = corner.y - old_shift + physical(HEADROOM - extra, scale);
            (Area::work_area(&monitor).y - top).max(0)
        });
        if shift != old_shift {
            let y = corner.y + shift - old_shift;
            window.set_position(PhysicalPosition::new(corner.x, y))?;
        }
        let (bar, visible) = {
            let mut layout = layout.lock().unwrap();
            layout.bar.y -= f64::from(shift - old_shift) / scale;
            layout.extra = extra;
            layout.shift = shift;
            (layout.bar, layout.visible())
        };
        system::cut(&window, visible)?;
        Ok(bar.into())
    };
    change().map_err(|e| e.to_string())
}

/// Called once the panel has shrunk back to the bar on screen.
#[tauri::command]
pub fn collapse(window: WebviewWindow, layout: LayoutState) -> Result<(), String> {
    let visible = {
        let mut layout = layout.lock().unwrap();
        layout.expanded = false;
        layout.visible()
    };
    system::cut(&window, visible).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn drag(window: WebviewWindow, layout: LayoutState) -> Result<(), String> {
    // Where the user puts it is where it stays.
    layout.lock().unwrap().shift = 0;
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quit(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

/// Lets only one Laika run. Starting it again opens the panel of the one that's running.
pub fn single_instance() -> TauriPlugin<Wry> {
    tauri_plugin_single_instance::init(|app, _, _| {
        let _ = app.emit("open", ());
    })
}

pub fn hotkeys() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new().build()
}

#[derive(Deserialize)]
pub struct Hotkey {
    /// Such as `Ctrl+Alt+Space`. Empty if it's off.
    keys: String,
    /// What the UI gets in the `hotkey` event.
    action: String,
}

/// Replaces all hotkeys. One that can't be used doesn't stop the others from working.
#[tauri::command]
pub fn set_hotkeys(app: AppHandle, hotkeys: Vec<Hotkey>) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;
    let mut used = HashSet::new();
    let mut taken = Vec::new();
    for Hotkey { keys, action } in hotkeys {
        if keys.is_empty() {
            continue;
        }
        if !used.insert(keys.clone()) {
            taken.push(format!("{keys} twice"));
            continue;
        }
        let registered = shortcuts.on_shortcut(keys.as_str(), move |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = app.emit("hotkey", &action);
            }
        });
        if let Err(e) = registered {
            eprintln!("can't register {keys}: {e}");
            taken.push(keys);
        }
    }
    if taken.is_empty() {
        return Ok(());
    }
    let taken = taken.join(", ");
    Err(format!(
        "can't use these hotkeys: {taken}. Another app may be using them."
    ))
}

#[tauri::command]
pub fn set_hidden_from_capture(window: WebviewWindow, hidden: bool) -> Result<(), String> {
    window
        .set_content_protected(hidden)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 2560,
        height: 1380,
    };

    #[test]
    fn opens_upwards_from_the_first_position() {
        let (x, y) = SCREEN.first_bar(1.25);
        let ((left, top), bar) = SCREEN.window(x, y, 1.25, 0.0);
        assert_eq!(top + 1100, y + 60);
        assert_eq!((bar.x, bar.y), (152.0, 832.0));
        assert_eq!(left + 190, x);
    }

    #[test]
    fn opens_downwards_near_the_top() {
        let ((_, top), bar) = SCREEN.window(1000, 20, 1.25, 0.0);
        assert_eq!((top, bar.y), (20 - 300, 240.0));
    }

    #[test]
    fn leaves_room_for_notices_at_the_top() {
        let ((_, top), bar) = SCREEN.window(1000, 20, 1.25, 80.0);
        assert_eq!((top, bar.y), (100 - 300, 176.0));
    }

    #[test]
    fn stays_on_the_screen() {
        let ((left, _), bar) = SCREEN.window(-30, 1300, 1.25, 0.0);
        assert_eq!((left, bar.x), (0, -24.0));
        let ((left, _), _) = SCREEN.window(2500, 1300, 1.25, 0.0);
        assert_eq!(left, 2560 - 575);
    }

    #[test]
    fn opening_and_closing_never_moves_the_bar() {
        for scale in [1.0, 1.25, 1.5, 1.75] {
            for start in [(1001, 1303), (3, 7), (2401, 700)] {
                let mut at = start;
                for _ in 0..5 {
                    let ((left, top), bar) = SCREEN.window(at.0, at.1, scale, 60.0);
                    at = (left + physical(bar.x, scale), top + physical(bar.y, scale));
                }
                assert_eq!(at, start, "at {scale}");
            }
        }
    }
}
