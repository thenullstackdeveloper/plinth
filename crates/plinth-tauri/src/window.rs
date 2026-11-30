//! The panel window. Its one hard requirement: clicking it must never take
//! keyboard focus from the game. On Windows `focusable(false)` becomes
//! `WS_EX_NOACTIVATE`, and `focused(false)` shows it without activating it.
//!
//! It also places the panel on the display the user chose ([`placement`])
//! and opens the settings window where they choose it.

use plinth_application::ports::DisplayPrefs;
use tauri::{
    Manager, Monitor, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::panel::PANEL_SIZE;

pub struct PanelWindowSpec {
    pub label: &'static str,
    pub title: &'static str,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub decorations: bool,
    pub always_on_top: bool,
    pub focusable: bool,
    pub focused: bool,
    pub skip_taskbar: bool,
}

pub fn panel_window_spec() -> PanelWindowSpec {
    PanelWindowSpec {
        label: "main",
        // Same title as the Phase 0 spike window.
        title: "Plinth",
        x: 100.0,
        y: 100.0,
        // Room for the sidebar and a page; every template is checked against it.
        width: f64::from(PANEL_SIZE.width),
        height: f64::from(PANEL_SIZE.height),
        decorations: false,
        always_on_top: true,
        focusable: false,
        focused: false,
        skip_taskbar: true,
    }
}

/// Creates the panel window, applying every field of [`panel_window_spec`].
pub fn build_panel_window<R: Runtime, M: Manager<R>>(
    manager: &M,
) -> tauri::Result<WebviewWindow<R>> {
    let spec = panel_window_spec();
    WebviewWindowBuilder::new(manager, spec.label, WebviewUrl::App("index.html".into()))
        .title(spec.title)
        .position(spec.x, spec.y)
        .inner_size(spec.width, spec.height)
        .decorations(spec.decorations)
        .always_on_top(spec.always_on_top)
        .focusable(spec.focusable)
        .focused(spec.focused)
        .skip_taskbar(spec.skip_taskbar)
        .build()
}

/// A display as the placement sees it, in physical pixels. Built from the
/// system's monitors by [`monitor_infos`], or by hand in a test.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    /// The system's name for it (`\\.\DISPLAY2` on Windows), if it has one.
    pub id: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
}

/// The displays of the system. Tauri does not say which one is the primary,
/// so each one is compared with `primary` by name and position.
pub fn monitor_infos(monitors: &[Monitor], primary: Option<&Monitor>) -> Vec<MonitorInfo> {
    monitors
        .iter()
        .map(|monitor| MonitorInfo {
            id: monitor.name().cloned(),
            x: monitor.position().x,
            y: monitor.position().y,
            width: monitor.size().width,
            height: monitor.size().height,
            scale: monitor.scale_factor(),
            primary: primary
                .is_some_and(|p| p.name() == monitor.name() && p.position() == monitor.position()),
        })
        .collect()
}

/// Where the panel window goes and how big it is, in physical pixels.
/// `monitor` is the chosen display when the panel is on it, or `None` when
/// it is the window on the primary one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub monitor: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where the panel goes for `choice` among `monitors`:
/// - with `full_screen`, the whole chosen display;
/// - without it, the 900×300 window, 100×100 from its corner, in that
///   display's scale;
/// - with no display chosen, or one that is not connected, that window on the
///   primary display (or on the first one, when none is the primary).
pub fn placement(choice: &DisplayPrefs, monitors: &[MonitorInfo]) -> Placement {
    let chosen = choice
        .monitor
        .as_deref()
        .and_then(|id| monitors.iter().find(|m| m.id.as_deref() == Some(id)));
    match chosen {
        Some(monitor) if choice.full_screen => Placement {
            monitor: monitor.id.clone(),
            x: monitor.x,
            y: monitor.y,
            width: monitor.width,
            height: monitor.height,
        },
        Some(monitor) => Placement {
            monitor: monitor.id.clone(),
            ..window_on(monitor)
        },
        None => {
            let base = monitors
                .iter()
                .find(|m| m.primary)
                .or_else(|| monitors.first());
            match base {
                Some(monitor) => window_on(monitor),
                None => window_on(&MonitorInfo {
                    id: None,
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                    scale: 1.0,
                    primary: true,
                }),
            }
        }
    }
}

/// The panel window of [`panel_window_spec`] on `monitor`, in its scale:
/// 900×300 logical pixels, 100×100 from its corner. `monitor` is left `None`.
fn window_on(monitor: &MonitorInfo) -> Placement {
    let spec = panel_window_spec();
    let physical = |logical: f64| logical * monitor.scale;
    Placement {
        monitor: None,
        x: monitor.x + physical(spec.x).round() as i32,
        y: monitor.y + physical(spec.y).round() as i32,
        width: physical(spec.width).round() as u32,
        height: physical(spec.height).round() as u32,
    }
}

/// Moves and resizes `window` to `p`. Windows can rescale a window that
/// crosses to a display of another scale, so the size is set once more if
/// it did not stick.
pub fn apply_placement<R: Runtime>(window: &WebviewWindow<R>, p: &Placement) -> tauri::Result<()> {
    let size = PhysicalSize::new(p.width, p.height);
    window.set_position(PhysicalPosition::new(p.x, p.y))?;
    window.set_size(size)?;
    if window.outer_size()? != size {
        window.set_size(size)?;
    }
    Ok(())
}

/// Label of the settings window.
pub const SETTINGS_WINDOW_LABEL: &str = "settings";

/// Opens the settings window: a normal window, with a title bar, that takes
/// the focus and is not always on top. The UI shows the settings on
/// `#settings`. If it is already open, it is shown and focused.
pub fn build_settings_window<R: Runtime, M: Manager<R>>(
    manager: &M,
) -> tauri::Result<WebviewWindow<R>> {
    if let Some(window) = manager.get_webview_window(SETTINGS_WINDOW_LABEL) {
        window.show()?;
        window.set_focus()?;
        return Ok(window);
    }
    WebviewWindowBuilder::new(
        manager,
        SETTINGS_WINDOW_LABEL,
        WebviewUrl::App("index.html#settings".into()),
    )
    .title("Plinth settings")
    .inner_size(480.0, 360.0)
    .decorations(true)
    .always_on_top(false)
    .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_window_spec_never_takes_focus() {
        let spec = panel_window_spec();
        assert!(!spec.focusable);
        assert!(!spec.focused);
        assert!(spec.always_on_top);
        assert!(!spec.decorations);
        assert!(spec.skip_taskbar);
        assert_eq!(spec.label, "main");
        assert_eq!(spec.title, "Plinth");
    }

    #[test]
    fn panel_window_spec_fits_sidebar_and_page() {
        let spec = panel_window_spec();
        assert_eq!(spec.width, 900.0);
        assert_eq!(spec.height, 300.0);
        assert_eq!(spec.x, 100.0);
        assert_eq!(spec.y, 100.0);
    }

    fn display1() -> MonitorInfo {
        MonitorInfo {
            id: Some(r"\\.\DISPLAY1".into()),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
            primary: true,
        }
    }

    fn display2() -> MonitorInfo {
        MonitorInfo {
            id: Some(r"\\.\DISPLAY2".into()),
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
            scale: 1.5,
            primary: false,
        }
    }

    fn choice(monitor: Option<&str>, full_screen: bool) -> DisplayPrefs {
        DisplayPrefs {
            monitor: monitor.map(str::to_string),
            full_screen,
        }
    }

    fn at(monitor: Option<&str>, x: i32, y: i32, width: u32, height: u32) -> Placement {
        Placement {
            monitor: monitor.map(str::to_string),
            x,
            y,
            width,
            height,
        }
    }

    const DISPLAY2: &str = r"\\.\DISPLAY2";

    #[test]
    fn full_screen_covers_the_chosen_monitor() {
        let p = placement(&choice(Some(DISPLAY2), true), &[display1(), display2()]);
        assert_eq!(p, at(Some(DISPLAY2), 1920, 0, 2560, 1440));
    }

    #[test]
    fn windowed_is_900_by_300_on_the_chosen_monitor() {
        let p = placement(&choice(Some(DISPLAY2), false), &[display1(), display2()]);
        assert_eq!(p, at(Some(DISPLAY2), 2070, 150, 1350, 450));
    }

    #[test]
    fn no_choice_is_the_window_on_the_primary() {
        // The primary is not first, so the first one is not taken for it.
        let p = placement(&choice(None, true), &[display2(), display1()]);
        assert_eq!(p, at(None, 100, 100, 900, 300));
    }

    #[test]
    fn a_missing_monitor_falls_back_to_the_window_on_the_primary() {
        let p = placement(
            &choice(Some(r"\\.\DISPLAY9"), true),
            &[display2(), display1()],
        );
        assert_eq!(p, at(None, 100, 100, 900, 300));
    }

    #[test]
    fn no_monitors_is_the_default_window() {
        let p = placement(&choice(Some(DISPLAY2), true), &[]);
        assert_eq!(p, at(None, 100, 100, 900, 300));
    }

    #[test]
    fn panel_size_matches_the_window_spec() {
        let spec = panel_window_spec();
        assert_eq!(spec.width, f64::from(crate::panel::PANEL_SIZE.width));
        assert_eq!(spec.height, f64::from(crate::panel::PANEL_SIZE.height));
    }
}
