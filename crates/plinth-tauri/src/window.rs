//! The panel window. Its one hard requirement: clicking it must never take
//! keyboard focus from the game. On Windows `focusable(false)` becomes
//! `WS_EX_NOACTIVATE`, and `focused(false)` shows it without activating it.
//!
//! It also places the panel on the display the user chose ([`placement`]),
//! opens the settings window where they choose it, and the window of a
//! Stream Deck profile being imported.

use std::sync::{Mutex, MutexGuard, PoisonError};

use plinth_application::ports::DisplayPrefs;
use plinth_domain::PanelSize;
use plinth_infra::data_dir::DataDir;
use tauri::{
    AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

use crate::panel::PANEL_SIZE;
use crate::say::{language_now, Label, UiLanguage};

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
    /// Tauri's window shadow. On Windows an undecorated window with a
    /// shadow keeps an invisible resize frame around the page.
    pub shadow: bool,
    pub resizable: bool,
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
        // Without a shadow the page fills the whole window: full screen
        // covers the display exactly, with no border or rounded corners.
        shadow: false,
        resizable: false,
    }
}

/// The page of a window: the interface on `section` (`settings`, or nothing
/// for the panel), told its `language` in the address, which it reads before
/// it draws anything.
fn page_url(section: &str, language: UiLanguage) -> WebviewUrl {
    let hash = if section.is_empty() { "" } else { "#" };
    WebviewUrl::App(format!("index.html?lang={}{hash}{section}", language.tag()).into())
}

/// The start of every window of Plinth: its page, with the webview's data in
/// the managed [`DataDir`] when it has a place for it.
fn window_builder<'a, R: Runtime, M: Manager<R>>(
    manager: &'a M,
    label: &str,
    section: &str,
) -> WebviewWindowBuilder<'a, R, M> {
    let page = page_url(section, language_now(manager));
    let builder = WebviewWindowBuilder::new(manager, label, page);
    let webview = manager
        .try_state::<DataDir>()
        .and_then(|data| data.webview_dir());
    match webview {
        Some(dir) => builder.data_directory(dir),
        None => builder,
    }
}

/// Creates the panel window, applying every field of [`panel_window_spec`]; not
/// `on_screen`, it is as ready as any other, but hidden.
pub fn build_panel_window<R: Runtime, M: Manager<R>>(
    manager: &M,
    on_screen: bool,
) -> tauri::Result<WebviewWindow<R>> {
    let spec = panel_window_spec();
    window_builder(manager, spec.label, "")
        .title(spec.title)
        .position(spec.x, spec.y)
        .inner_size(spec.width, spec.height)
        .decorations(spec.decorations)
        .always_on_top(spec.always_on_top)
        .focusable(spec.focusable)
        .focused(spec.focused)
        .skip_taskbar(spec.skip_taskbar)
        .shadow(spec.shadow)
        .resizable(spec.resizable)
        .visible(on_screen)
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
    match chosen_monitor(choice, monitors) {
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
        None => match main_monitor(monitors) {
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
        },
    }
}

/// The display the panel is on for `choice` among `monitors`, as
/// [`placement`] says.
pub fn monitor_of<'a>(
    choice: &DisplayPrefs,
    monitors: &'a [MonitorInfo],
) -> Option<&'a MonitorInfo> {
    chosen_monitor(choice, monitors).or_else(|| main_monitor(monitors))
}

/// The primary display, or the first one, when none is the primary.
fn main_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.first())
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

/// `width`×`height` physical pixels in logical ones at `scale`: divided and
/// rounded down, so the panel never counts on a pixel it does not have, and
/// capped at `u16::MAX` (a cast from a float saturates).
pub fn logical_size(width: u32, height: u32, scale: f64) -> PanelSize {
    let logical = |physical: u32| (f64::from(physical) / scale).floor() as u16;
    PanelSize {
        width: logical(width),
        height: logical(height),
    }
}

/// The size the panel has for `choice` among `monitors`, in logical pixels,
/// which is what every template is checked against: the whole chosen
/// display in full screen, and otherwise the 900×300 window (also when the
/// chosen display is not connected, as [`placement`] does).
pub fn panel_size(choice: &DisplayPrefs, monitors: &[MonitorInfo]) -> PanelSize {
    match chosen_monitor(choice, monitors) {
        Some(monitor) if choice.full_screen => {
            logical_size(monitor.width, monitor.height, monitor.scale)
        }
        _ => PANEL_SIZE,
    }
}

/// The display `choice` names, if it is among `monitors`.
pub(crate) fn chosen_monitor<'a>(
    choice: &DisplayPrefs,
    monitors: &'a [MonitorInfo],
) -> Option<&'a MonitorInfo> {
    choice
        .monitor
        .as_deref()
        .and_then(|id| monitors.iter().find(|m| m.id.as_deref() == Some(id)))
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

/// How the settings window is built: a normal window, with a title bar,
/// that takes the focus and can be resized.
pub struct SettingsWindowSpec {
    pub title: Label<'static>,
    pub width: f64,
    pub height: f64,
    pub decorations: bool,
    pub always_on_top: bool,
    pub centered: bool,
    pub resizable: bool,
}

/// The inner size the settings window opens at, in logical pixels: the one
/// of [`settings_window_spec`], less what does not fit the display. `frame`
/// is what the title bar and the borders add to it; on a display too low or
/// too narrow for both, the work area wins and the content scrolls.
pub fn settings_size(work_area: (f64, f64), frame: (f64, f64)) -> (f64, f64) {
    let spec = settings_window_spec();
    (
        spec.width.min(work_area.0 - frame.0),
        spec.height.min(work_area.1 - frame.1),
    )
}

pub fn settings_window_spec() -> SettingsWindowSpec {
    SettingsWindowSpec {
        title: Label::PlinthSettings,
        // Wide enough for the menu, the displays and the settings side by
        // side, and tall enough for the settings in the ten languages. The UI
        // asks for more when they need it ([`grow_settings_window`]).
        width: 1040.0,
        height: 660.0,
        decorations: true,
        // The panel is always on top; this window opens after it and takes
        // the focus, so it stays above it.
        always_on_top: true,
        centered: true,
        // The user can still make it larger or smaller; it scrolls when
        // smaller than its content.
        resizable: true,
    }
}

/// Opens the settings window as [`settings_window_spec`] says: centred and
/// above the panel. The UI shows the settings on `#settings`. Its frame is
/// not known until it exists, so it is built hidden, cut to the work area if
/// it does not fit ([`settings_size`]), and shown and focused then; if it is
/// already open, it is shown and focused as it is, also if it was minimized.
pub fn build_settings_window<R: Runtime, M: Manager<R>>(
    manager: &M,
) -> tauri::Result<WebviewWindow<R>> {
    if let Some(window) = manager.get_webview_window(SETTINGS_WINDOW_LABEL) {
        // Minimized, showing it or giving it the focus leaves it so.
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(window);
    }
    // The size of the window that was closed is not that of this one.
    let size = manager.state::<SettingsWindowSize>();
    *size.lock() = SizeGiven::default();
    let spec = settings_window_spec();
    let mut builder = window_builder(manager, SETTINGS_WINDOW_LABEL, "settings")
        .title(language_now(manager).say(&spec.title))
        .inner_size(spec.width, spec.height)
        .resizable(spec.resizable)
        .decorations(spec.decorations)
        .always_on_top(spec.always_on_top)
        .visible(false);
    if spec.centered {
        builder = builder.center();
    }
    let window = builder.build()?;
    // A window that cannot be measured still opens, at its full size.
    if let Err(e) = fit_work_area(&window) {
        eprintln!("plinth: could not fit the settings window to its display: {e}");
    }
    let opened = inner_size(&window).ok();
    let asked = size.lock().opened(opened);
    if let Some(height) = asked {
        if let Err(e) = grow_settings_window(manager.app_handle(), height) {
            eprintln!("plinth: could not make the settings window taller: {e}");
        }
    }
    window.show()?;
    // Only this window takes the focus; the panel never does.
    if let Err(e) = window.set_focus() {
        eprintln!("plinth: could not focus the settings window: {e}");
    }
    Ok(window)
}

/// What is known of the size of the settings window. `given` is never locked
/// while the window is asked for something: that waits for the main thread.
/// `growing` is, so two heights asked for at once are taken one after the
/// other; nothing on the main thread locks it.
#[derive(Default)]
pub struct SettingsWindowSize {
    given: Mutex<SizeGiven>,
    growing: Mutex<()>,
}

impl SettingsWindowSize {
    fn lock(&self) -> MutexGuard<'_, SizeGiven> {
        self.given.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The inner size, in logical pixels, that Plinth last gave a window, and the
/// height its page asked for before it had one. A window of another size is of
/// the user's hand, and stays.
#[derive(Debug, Default, PartialEq)]
struct SizeGiven {
    given: Option<(f64, f64)>,
    asked: Option<f64>,
}

impl SizeGiven {
    /// The page asks for `height`: the size to grow from, or nothing yet if
    /// the window is still being opened, which then takes it.
    fn ask(&mut self, height: f64) -> Option<(f64, f64)> {
        if self.given.is_none() {
            self.asked = Some(height);
        }
        self.given
    }

    /// The window is open with this size: the height its page asked for
    /// meanwhile, if it did.
    fn opened(&mut self, size: Option<(f64, f64)>) -> Option<f64> {
        self.given = size;
        self.asked.take()
    }
}

/// The inner height the settings window grows to for a page of `content`,
/// with `room` for it on its display, in logical pixels. `None` if it is
/// tall enough, or if `now` is not the size it was `given`: the user changed
/// it. It never gets smaller.
pub fn grown_height(given: (f64, f64), now: (f64, f64), content: f64, room: f64) -> Option<f64> {
    let by_hand = (given.0 - now.0).abs() > 1.0 || (given.1 - now.1).abs() > 1.0;
    let height = content.min(room);
    (!by_hand && height > now.1).then_some(height)
}

/// The top of a window that grows `by` and is then `height` tall, so its
/// middle stays where it was, inside `area`, the work area from its top to
/// its bottom. All in physical pixels.
pub fn centred_top(top: i32, by: i32, height: i32, area: (i32, i32)) -> i32 {
    (top - by / 2).min(area.1 - height).max(area.0)
}

/// Makes the settings window as tall as its page asks for, `content` in
/// logical pixels, as [`grown_height`] says. Not from the main thread, which
/// it waits for.
pub fn grow_settings_window<R: Runtime>(app: &AppHandle<R>, content: f64) -> tauri::Result<()> {
    let size = app.state::<SettingsWindowSize>();
    let _turn = size.growing.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(last) = size.lock().ask(content) else {
        return Ok(());
    };
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW_LABEL) else {
        return Ok(());
    };
    let Some(monitor) = display_of(&window)? else {
        return Ok(());
    };
    let scale = window.scale_factor()?;
    let (outer, inner) = (window.outer_size()?, window.inner_size()?);
    let frame = outer.height.saturating_sub(inner.height);
    let area = monitor.work_area();
    let room = f64::from(area.size.height.saturating_sub(frame)) / scale;
    let now = inner.to_logical::<f64>(scale);
    let Some(height) = grown_height(last, (now.width, now.height), content, room) else {
        return Ok(());
    };
    let position = window.outer_position()?;
    let tall = (height * scale).round() as u32;
    window.set_size(PhysicalSize::new(inner.width, tall))?;
    let top = centred_top(
        position.y,
        tall as i32 - inner.height as i32,
        (tall + frame) as i32,
        (area.position.y, area.position.y + area.size.height as i32),
    );
    window.set_position(PhysicalPosition::new(position.x, top))?;
    size.lock().given = Some((now.width, height));
    Ok(())
}

/// The display `window` is on, or the primary one if that cannot be told.
fn display_of<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Option<Monitor>> {
    match window.current_monitor()? {
        Some(monitor) => Ok(Some(monitor)),
        None => window.primary_monitor(),
    }
}

/// Gives the windows that are open their titles in the language of now.
pub(crate) fn retitle<R: Runtime>(app: &AppHandle<R>) {
    for (label, spec) in [
        (SETTINGS_WINDOW_LABEL, settings_window_spec()),
        (IMPORT_WINDOW_LABEL, import_window_spec()),
    ] {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        if let Err(e) = window.set_title(&language_now(app).say(&spec.title)) {
            eprintln!("plinth: could not change the title of a window: {e}");
        }
    }
}

/// The inner size of `window`, in logical pixels.
fn inner_size<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<(f64, f64)> {
    let size = window.inner_size()?.to_logical(window.scale_factor()?);
    Ok((size.width, size.height))
}

/// Cuts the settings `window` to the work area of its display (the primary
/// one if that cannot be told) when it does not fit there, and centres it.
fn fit_work_area<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let Some(monitor) = display_of(window)? else {
        return Ok(());
    };
    let logical = |size: PhysicalSize<u32>, scale: f64| {
        let size = size.to_logical::<f64>(scale);
        (size.width, size.height)
    };
    let scale = window.scale_factor()?;
    let outer = logical(window.outer_size()?, scale);
    let inner = logical(window.inner_size()?, scale);
    let (width, height) = settings_size(
        logical(monitor.work_area().size, monitor.scale_factor()),
        (outer.0 - inner.0, outer.1 - inner.1),
    );
    if width < inner.0 || height < inner.1 {
        window.set_size(LogicalSize::new(width, height))?;
        window.center()?;
    }
    Ok(())
}

/// Label of the window that shows a Stream Deck profile being imported.
pub const IMPORT_WINDOW_LABEL: &str = "import";

/// How the import window is built: like the settings window, tall and
/// narrow for its notes.
pub fn import_window_spec() -> SettingsWindowSpec {
    SettingsWindowSpec {
        title: Label::ImportProfile,
        width: 560.0,
        height: 640.0,
        ..settings_window_spec()
    }
}

/// Opens the import window as [`import_window_spec`] says: centred, above
/// the panel and focused. The UI shows the import on `#import`. If it is
/// already open, it is shown and focused.
pub fn build_import_window<R: Runtime, M: Manager<R>>(
    manager: &M,
) -> tauri::Result<WebviewWindow<R>> {
    if let Some(window) = manager.get_webview_window(IMPORT_WINDOW_LABEL) {
        window.show()?;
        window.set_focus()?;
        return Ok(window);
    }
    let spec = import_window_spec();
    let mut builder = window_builder(manager, IMPORT_WINDOW_LABEL, "import")
        .title(language_now(manager).say(&spec.title))
        .inner_size(spec.width, spec.height)
        .resizable(spec.resizable)
        .decorations(spec.decorations)
        .always_on_top(spec.always_on_top);
    if spec.centered {
        builder = builder.center();
    }
    let window = builder.build()?;
    if let Err(e) = window.set_focus() {
        eprintln!("plinth: could not focus the import window: {e}");
    }
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_import_window_keeps_its_size() {
        let spec = import_window_spec();
        assert_eq!(IMPORT_WINDOW_LABEL, "import");
        assert_eq!(spec.title, Label::ImportProfile);
        for (language, title) in [
            (UiLanguage::English, "Import Stream Deck profile"),
            (UiLanguage::Spanish, "Importar perfil de Stream Deck"),
        ] {
            assert_eq!(language.say(&spec.title), title);
        }
        assert_eq!((spec.width, spec.height), (560.0, 640.0));
        assert!(spec.always_on_top);
        assert!(spec.centered);
        assert!(spec.decorations);
        assert!(spec.resizable);
    }

    #[test]
    fn the_language_goes_in_the_url_of_each_window() {
        let page = |url: &str| WebviewUrl::App(url.into());
        for (section, language, url) in [
            ("", UiLanguage::English, "index.html?lang=en"),
            ("", UiLanguage::Spanish, "index.html?lang=es"),
            (
                "settings",
                UiLanguage::Spanish,
                "index.html?lang=es#settings",
            ),
            (
                "import",
                UiLanguage::SimplifiedChinese,
                "index.html?lang=zh-Hans#import",
            ),
        ] {
            assert_eq!(page_url(section, language), page(url));
        }
    }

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
    fn panel_window_has_no_invisible_frame() {
        // On Windows an undecorated window with a shadow keeps an invisible
        // resize frame that insets the page, so full screen came 8px off.
        let spec = panel_window_spec();
        assert!(!spec.shadow);
        assert!(!spec.resizable);
    }

    #[test]
    fn settings_window_stays_above_the_panel() {
        // The panel is always on top: the settings window has to be too, and
        // centred, or it opens under the panel where it cannot be reached.
        // Every setting is in view at 1040×660; the user can still resize it.
        let spec = settings_window_spec();
        assert!(spec.always_on_top);
        assert!(spec.centered);
        assert!(spec.decorations);
        assert!(spec.resizable);
        assert_eq!(UiLanguage::English.say(&spec.title), "Plinth settings");
        assert_eq!((spec.width, spec.height), (1040.0, 660.0));
    }

    #[test]
    fn the_settings_fit_the_work_area() {
        // The frame around the page: the borders, and the title bar.
        let frame = (16.0, 39.0);
        // With room to spare, the size of the spec.
        assert_eq!(settings_size((2560.0, 1400.0), frame), (1040.0, 660.0));
        // Exactly the room it needs is enough.
        assert_eq!(settings_size((1056.0, 699.0), frame), (1040.0, 660.0));
        // A lower display takes height only, and the title bar stays in it.
        assert_eq!(settings_size((1280.0, 560.0), frame), (1040.0, 521.0));
        // A narrower one takes width only.
        assert_eq!(settings_size((800.0, 1400.0), frame), (784.0, 660.0));
        // Lower and narrower.
        assert_eq!(settings_size((800.0, 560.0), frame), (784.0, 521.0));
    }

    #[test]
    fn the_settings_grow_to_their_content_unless_the_user_resized_them() {
        let opened = (1040.0, 660.0);
        for (case, given, now, content, room, grown) in [
            ("room to spare", opened, opened, 800.0, 1000.0, Some(800.0)),
            (
                "just enough room",
                opened,
                opened,
                800.0,
                800.0,
                Some(800.0),
            ),
            ("less room", opened, opened, 1200.0, 1000.0, Some(1000.0)),
            ("no more room", opened, opened, 800.0, 660.0, None),
            // Never smaller, whatever is asked for or fits.
            ("a lower room", opened, opened, 800.0, 600.0, None),
            ("less content", opened, opened, 500.0, 1000.0, None),
            ("the same content", opened, opened, 660.0, 1000.0, None),
            // It has grown before.
            (
                "again",
                (1040.0, 800.0),
                (1040.0, 800.0),
                900.0,
                1000.0,
                Some(900.0),
            ),
            (
                "less than before",
                (1040.0, 800.0),
                (1040.0, 800.0),
                700.0,
                1000.0,
                None,
            ),
            // Cut to a narrow display, it is still the size Plinth gave it.
            (
                "cut to its display",
                (784.0, 521.0),
                (784.0, 521.0),
                800.0,
                700.0,
                Some(700.0),
            ),
            // A pixel is what a scale rounds.
            (
                "a pixel more",
                opened,
                (1041.0, 661.0),
                800.0,
                1000.0,
                Some(800.0),
            ),
            (
                "a pixel less",
                opened,
                (1039.0, 659.0),
                800.0,
                1000.0,
                Some(800.0),
            ),
            // The user made it so.
            ("taller", opened, (1040.0, 661.5), 800.0, 1000.0, None),
            ("lower", opened, (1040.0, 500.0), 800.0, 1000.0, None),
            ("wider", opened, (1041.5, 660.0), 800.0, 1000.0, None),
            ("narrower", opened, (900.0, 660.0), 800.0, 1000.0, None),
        ] {
            assert_eq!(grown_height(given, now, content, room), grown, "{case}");
        }
    }

    #[test]
    fn a_height_asked_for_while_the_window_opens_is_not_lost() {
        let mut size = SizeGiven::default();
        assert_eq!(size.ask(700.0), None);
        assert_eq!(size.ask(720.0), None);
        // The window takes the last one, once.
        assert_eq!(size.opened(Some((1040.0, 660.0))), Some(720.0));
        assert_eq!(size.ask(720.0), Some((1040.0, 660.0)));
        assert_eq!(size.opened(Some((1040.0, 720.0))), None);
        // One that could not be measured does not grow.
        assert_eq!(size.opened(None), None);
        assert_eq!(size.ask(800.0), None);
    }

    #[test]
    fn a_window_that_grows_stays_centred_and_in_the_work_area() {
        // The top and the bottom of the work area, over a taskbar.
        let area = (0, 1040);
        for (case, top, by, height, area, moved) in [
            ("room on both sides", 190, 100, 760, area, 140),
            ("nothing to grow", 190, 0, 660, area, 190),
            ("near the top", 20, 100, 760, area, 0),
            ("near the bottom", 360, 100, 760, area, 280),
            ("as tall as the area", 190, 380, 1040, area, 0),
            // The title bar is what has to be reached.
            ("taller than the area", 190, 440, 1100, area, 0),
            ("a taskbar at the top", 60, 100, 760, (48, 1080), 48),
            (
                "a display above the main one",
                -800,
                100,
                760,
                (-1080, -40),
                -850,
            ),
            (
                "near the bottom of that one",
                -720,
                100,
                760,
                (-1080, -40),
                -800,
            ),
            ("taller than that one", -800, 500, 1160, (-1080, -40), -1080),
        ] {
            assert_eq!(centred_top(top, by, height, area), moved, "{case}");
        }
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
    fn without_a_primary_the_first_monitor_is_used() {
        let not_primary = MonitorInfo {
            primary: false,
            ..display1()
        };
        let p = placement(&choice(None, false), &[display2(), not_primary]);
        assert_eq!(p, at(None, 2070, 150, 1350, 450));
    }

    #[test]
    fn logical_size_divides_by_the_scale_and_rounds_down() {
        let size = |width, height| PanelSize { width, height };
        assert_eq!(logical_size(2560, 1440, 1.5), size(1706, 960));
        assert_eq!(logical_size(1280, 720, 1.5), size(853, 480));
        assert_eq!(logical_size(1920, 1080, 1.0), size(1920, 1080));
        assert_eq!(logical_size(100_000, 70_000, 1.0), size(u16::MAX, u16::MAX));
    }

    #[test]
    fn the_panel_size_is_the_monitor_only_in_full_screen() {
        let monitors = [display1(), display2()];
        let size = |width, height| PanelSize { width, height };
        assert_eq!(
            panel_size(&choice(Some(DISPLAY2), true), &monitors),
            size(1706, 960)
        );
        assert_eq!(
            panel_size(&choice(Some(DISPLAY2), false), &monitors),
            size(900, 300)
        );
        assert_eq!(
            panel_size(&choice(Some(r"\\.\DISPLAY9"), true), &monitors),
            size(900, 300)
        );
        assert_eq!(panel_size(&choice(None, true), &monitors), size(900, 300));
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
