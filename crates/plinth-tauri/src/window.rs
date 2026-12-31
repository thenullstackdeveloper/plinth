//! The panel window. Its one hard requirement: clicking it must never take
//! keyboard focus from the game. On Windows `focusable(false)` becomes
//! `WS_EX_NOACTIVATE`, and `focused(false)` shows it without activating it.
//!
//! It also places the panel on the display the user chose ([`placement`]),
//! opens the settings window where they choose it, and the window of a
//! Stream Deck profile being imported.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use plinth_application::ports::DisplayPrefs;
use plinth_domain::PanelSize;
use plinth_infra::data_dir::DataDir;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, Runtime,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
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
        // side. The UI asks for what each section needs over it, both ways
        // ([`grow_settings_window`]).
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
/// it does not fit ([`settings_size`]), and shown and focused once its page
/// has asked for the size it needs, so nobody sees it change, or after
/// [`WAIT_FOR_ITS_PAGE`]. If it is already open, it is shown and focused as it
/// is, also if it was minimized; and if it is being opened, whoever does it
/// shows it. Not from the main thread, which it waits for.
pub fn build_settings_window<R: Runtime, M: Manager<R>>(manager: &M) -> tauri::Result<()> {
    let size = manager.state::<SettingsWindowSize>();
    let Some(_opening) = size.opening.start() else {
        return Ok(());
    };
    if let Some(window) = manager.get_webview_window(SETTINGS_WINDOW_LABEL) {
        // Minimized, showing it or giving it the focus leaves it so.
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    // The size of the window that was closed is not that of this one.
    let turn = size.lock().begin();
    *size.lock_place() = Place::default();
    size.is_fitted.lower();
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
    let asked = size.open_with(|| inner_size(&window).ok());
    if let Some(content) = asked {
        match grow_settings_window(&window, turn, content) {
            // The page was answered before there was a window: what it needs down is of
            // another width, so it has to ask again. It does too once it listens for this.
            Ok(Some(_)) => ask_again(manager.app_handle()),
            Ok(None) => {}
            Err(e) => eprintln!("plinth: could not make the settings window larger: {e}"),
        }
    }
    size.is_fitted.then(WAIT_FOR_ITS_PAGE, || window.show())?;
    // Only this window takes the focus; the panel never does.
    if let Err(e) = window.set_focus() {
        eprintln!("plinth: could not focus the settings window: {e}");
    }
    Ok(())
}

/// The most the settings window stays hidden for its page to say the size it
/// needs: a page that is late, or that fails, is seen all the same.
const WAIT_FOR_ITS_PAGE: Duration = Duration::from_secs(1);

/// Something that has happened or not, for a thread to wait for it.
#[derive(Default)]
struct Flag {
    is_up: Mutex<bool>,
    raised: Condvar,
}

impl Flag {
    fn raise(&self) {
        *self.is_up.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.raised.notify_all();
    }

    fn lower(&self) {
        *self.is_up.lock().unwrap_or_else(PoisonError::into_inner) = false;
    }

    /// Does `what` once it is up, or once `most` has passed.
    fn then<T>(&self, most: Duration, what: impl FnOnce() -> T) -> T {
        self.wait(most);
        what()
    }

    /// Waits for it for `most`, and says whether it is up.
    fn wait(&self, most: Duration) -> bool {
        let is_up = self.is_up.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self.raised.wait_timeout_while(is_up, most, |is_up| !*is_up);
        *waited.unwrap_or_else(PoisonError::into_inner).0
    }
}

/// Something only one does at a time: who comes while it is being done leaves it to them.
#[derive(Default)]
struct OneAtATime(AtomicBool);

impl OneAtATime {
    /// Nothing if another has started it, or what ends it as it goes.
    fn start(&self) -> Option<Started<'_>> {
        (!self.0.swap(true, Ordering::AcqRel)).then_some(Started(&self.0))
    }
}

struct Started<'a>(&'a AtomicBool);

impl Drop for Started<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// What is known of the size of the settings window. Neither `given` nor `place` is
/// ever locked while the window is asked for something: that waits for the main thread,
/// which locks both. `growing` is, so two sizes asked for at once are taken one after the
/// other; nothing on the main thread locks it, and nothing is waited for under it but
/// what the window says of itself. `is_fitted` goes up once the window has the size its
/// page asked for, or keeps the one it had: only who opens the window waits for it, on a
/// thread of its own.
#[derive(Default)]
pub struct SettingsWindowSize {
    given: Mutex<SizeGiven>,
    place: Mutex<Place>,
    growing: Mutex<()>,
    opening: OneAtATime,
    dropping: OneAtATime,
    is_fitted: Flag,
}

impl SettingsWindowSize {
    fn lock(&self) -> MutexGuard<'_, SizeGiven> {
        self.given.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window is open, with the size that `measure` says: what its page asked for
    /// meanwhile, if it did. It is measured first and locked then: the main thread, which
    /// is asked for it, may be waiting for the lock to say of the window what it hears.
    fn open_with(&self, measure: impl FnOnce() -> Option<(f64, f64)>) -> Option<(f64, f64)> {
        let size = measure();
        self.lock().opened(size)
    }

    fn lock_place(&self) -> MutexGuard<'_, Place> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The inner size, in logical pixels, that Plinth last gave a window, and the size its page
/// asked for before it had one. A window of another size is of the user's hand, and stays.
#[derive(Debug, Default, PartialEq)]
struct SizeGiven {
    given: Option<(f64, f64)>,
    asked: Option<(f64, f64)>,
    /// The size it was last seen with.
    seen: Option<(f64, f64)>,
    /// It has another scale and not yet the size that Windows gives it for that.
    is_rescaled: bool,
    /// Which window it is of: each one that opens has the next.
    turn: u64,
}

impl SizeGiven {
    /// Another window opens, and nothing of the last one is of it.
    fn begin(&mut self) -> u64 {
        let turn = self.turn + 1;
        *self = Self {
            turn,
            ..Self::default()
        };
        turn
    }

    /// The page of the window `turn` asks for `size`: the size to grow from, or nothing if the
    /// window is still being opened, which then takes it. One that is closed asks for nothing.
    fn ask(&mut self, turn: u64, size: (f64, f64)) -> Option<(f64, f64)> {
        if turn != self.turn {
            return None;
        }
        if self.given.is_none() {
            self.asked = Some(size);
        }
        self.given
    }

    /// The window is open with this size, if it could be measured: the one its page asked for
    /// meanwhile, if it did.
    fn opened(&mut self, size: Option<(f64, f64)>) -> Option<(f64, f64)> {
        self.given = size;
        self.seen = size;
        self.asked.take()
    }

    /// Plinth gives the window `turn` this size.
    fn give(&mut self, turn: u64, size: (f64, f64)) {
        if turn == self.turn {
            self.given = Some(size);
            self.seen = Some(size);
        }
    }

    /// The window has another scale. The frame has other pixels in it, so the size that
    /// Windows gives it is not the one it had to a pixel, and is nobody's choice: unless
    /// the user had chosen one, it is the one it is given.
    fn rescaled(&mut self) {
        let is_theirs = match (self.given, self.seen) {
            (Some(given), Some(seen)) => is_by_hand(given, seen),
            _ => false,
        };
        self.is_rescaled |= !is_theirs;
    }

    /// The window has this size now.
    fn resized(&mut self, now: (f64, f64)) {
        if std::mem::take(&mut self.is_rescaled) && self.given.is_some() {
            self.given = Some(now);
        }
        self.seen = Some(now);
    }
}

/// Once Windows is done with another scale, which it is before anything else is heard of, the
/// size the settings have is taken for that of the scale: from then on, another is of the
/// user, also if this one was the same as before and nothing was said of it.
fn settle_scale<R: Runtime>(window: &Window<R>) {
    let window = window.clone();
    // From another thread: on the main one it would be now, before Windows sizes it.
    std::thread::spawn(move || {
        let rescaled = window.clone();
        let asked = window.run_on_main_thread(move || {
            if rescaled.is_maximized().unwrap_or(true) || rescaled.is_minimized().unwrap_or(true) {
                return;
            }
            if let (Ok(now), Ok(scale)) = (rescaled.inner_size(), rescaled.scale_factor()) {
                let now = now.to_logical::<f64>(scale);
                let size = rescaled.state::<SettingsWindowSize>();
                size.lock().resized((now.width, now.height));
            }
        });
        if let Err(e) = asked {
            eprintln!("plinth: could not look at the size of the settings: {e}");
        }
    });
}

/// What tells a display from another, or from itself once it changes: its corner, its size and its
/// scale.
type DisplayKey = ((i32, i32), (u32, u32), f64);

/// Where the settings window was last seen: whether it was maximized, and its display.
#[derive(Debug, Default, Clone, PartialEq)]
struct Place {
    is_maximized: bool,
    display: Option<DisplayKey>,
}

impl Place {
    /// It is `now` there. Whether it may have room it did not have: it is no longer
    /// maximized, or it is on another display or on one that changed. A window that is
    /// only sized by hand has the same.
    fn go(&mut self, now: Place) -> bool {
        let was = std::mem::replace(self, now);
        let is_another = was.display.is_some() && was.display != self.display;
        !self.is_maximized && (was.is_maximized || is_another)
    }
}

/// Sent to the settings when their window may have room it did not have: its page asks
/// for its size again. Same name in `ui/src/adapters/panelApi.ts`.
pub const SETTINGS_ROOM_EVENT: &str = "settings-room";

fn ask_again<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = app.emit_to(SETTINGS_WINDOW_LABEL, SETTINGS_ROOM_EVENT, ()) {
        eprintln!("plinth: could not tell the settings of their room: {e}");
    }
}

/// What the size of the settings `window` has to know of its `event`s. On the main thread.
pub fn on_settings_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let size = window.state::<SettingsWindowSize>();
    if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
        size.lock().rescaled();
        settle_scale(window);
    }
    let is_placed = matches!(
        event,
        WindowEvent::Resized(_) | WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }
    );
    // Minimized it has no size, and is nowhere.
    if !is_placed || window.is_minimized().unwrap_or(true) {
        return;
    }
    let is_maximized = window.is_maximized().unwrap_or(false);
    if let (WindowEvent::Resized(now), false, Ok(scale)) =
        (event, is_maximized, window.scale_factor())
    {
        let now = now.to_logical::<f64>(scale);
        size.lock().resized((now.width, now.height));
    }
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let (at, of) = (monitor.position(), monitor.size());
    let now = Place {
        is_maximized,
        display: Some(((at.x, at.y), (of.width, of.height), monitor.scale_factor())),
    };
    if size.lock_place().go(now) {
        ask_again(window.app_handle());
    }
}

/// Whether a window that was `given` a size has another one `now`: the user
/// gave it. A pixel is what a scale rounds.
fn is_by_hand(given: (f64, f64), now: (f64, f64)) -> bool {
    (given.0 - now.0).abs() > 1.0 || (given.1 - now.1).abs() > 1.0
}

/// The inner size the settings window grows to for a page that needs `content`,
/// with `room` for it on its display, each across and down, in logical pixels: as
/// much as it needs of each, up to the room there is. `None` if it is large enough
/// both ways, or if `now` is not the size it was `given`: the user changed it. It
/// never gets smaller, neither way.
pub fn grown_size(
    given: (f64, f64),
    now: (f64, f64),
    content: (f64, f64),
    room: (f64, f64),
) -> Option<(f64, f64)> {
    let width = content.0.min(room.0).max(now.0);
    let height = content.1.min(room.1).max(now.1);
    let grows = width > now.0 || height > now.1;
    (!is_by_hand(given, now) && grows).then_some((width, height))
}

/// The top left corner of a window that was at `corner`, grows `by` and is then of
/// `size`, so its middle stays where it was, inside `area`, the work area from its top
/// left corner to its bottom right one. What does not fit goes out at the right and at
/// the bottom. All in physical pixels, across and down.
pub fn grown_corner(
    corner: (i32, i32),
    by: (i32, i32),
    size: (i32, i32),
    area: ((i32, i32), (i32, i32)),
) -> (i32, i32) {
    let ((left, top), (right, bottom)) = area;
    (
        centred_top(corner.0, by.0, size.0, (left, right)),
        centred_top(corner.1, by.1, size.1, (top, bottom)),
    )
}

/// [`grown_corner`], one way, said of the top: where a window that grows `by` and is
/// then `height` tall begins, inside `area`, from its top to its bottom.
pub fn centred_top(top: i32, by: i32, height: i32, area: (i32, i32)) -> i32 {
    (top - by / 2).min(area.1 - height).max(area.0)
}

/// The width a window that has `now` can have for a page that asks for `content`, if it
/// is less than that: what its display has room for, or what it has if the user gave it.
/// What the page needs down depends on it, so it asks again before anything changes.
pub fn narrower(given: (f64, f64), now: (f64, f64), content: f64, room: f64) -> Option<f64> {
    let most = if is_by_hand(given, now) {
        now.0
    } else {
        room.max(now.0)
    };
    // The page counts whole pixels.
    (content > most.ceil()).then_some(most.floor())
}

/// Which of the settings windows `window` is, to ask for its size: nothing if it is another one.
pub fn turn_of<R: Runtime>(window: &WebviewWindow<R>) -> Option<u64> {
    let is_settings = window.label() == SETTINGS_WINDOW_LABEL;
    is_settings.then(|| window.state::<SettingsWindowSize>().lock().turn)
}

/// Makes the settings `window`, that of `turn`, as large as its page asks for, `content` across
/// and down in logical pixels, as [`grown_size`] says; or, if it cannot be so wide, changes nothing
/// and gives the width it can have ([`narrower`]). The room is that of the display it is on now,
/// in its own scale. One that is being dragged stays as it is, and its page is told once it is
/// let go of. It waits for nothing but what the window says of itself, which the main thread
/// answers: so not from there, nor where a command would keep others from being answered.
pub fn grow_settings_window<R: Runtime>(
    window: &WebviewWindow<R>,
    turn: u64,
    content: (f64, f64),
) -> tauri::Result<Option<f64>> {
    // The page of a window that is gone can still ask, and there is nothing to grow.
    window.inner_size()?;
    if is_dragged(window) {
        ask_once_dropped(window);
        return Ok(None);
    }
    let size = window.state::<SettingsWindowSize>();
    let _turn = size.growing.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(last) = size.lock().ask(turn, content) else {
        return Ok(None);
    };
    let grown = grow(window, last, content, |given| size.lock().give(turn, given));
    // Whatever came of it: only a width to ask again with is still to come.
    if !matches!(grown, Ok(Some(_))) {
        size.is_fitted.raise();
    }
    grown
}

const LOOK_IF_DRAGGED_EVERY: Duration = Duration::from_millis(50);

/// Has the page of `window` ask again once the user lets go of it, on a thread of its own: only
/// one looks at it, however many times it was asked for.
fn ask_once_dropped<R: Runtime>(window: &WebviewWindow<R>) {
    let window = window.clone();
    std::thread::spawn(move || {
        let size = window.state::<SettingsWindowSize>();
        let Some(_dropping) = size.dropping.start() else {
            return;
        };
        while is_dragged(&window) {
            std::thread::sleep(LOOK_IF_DRAGGED_EVERY);
        }
        ask_again(window.app_handle());
    });
}

/// Whether the user has hold of `window` with the mouse.
#[cfg(target_os = "windows")]
fn is_dragged<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    let hwnd = window.hwnd().map(|hwnd| hwnd.0 as isize);
    hwnd.is_ok_and(plinth_infra::window_guard::is_held)
}

/// Whether the user has hold of `window` with the mouse, which only Windows says.
#[cfg(not(target_os = "windows"))]
fn is_dragged<R: Runtime>(_: &WebviewWindow<R>) -> bool {
    false
}

/// [`grow_settings_window`], from the size it was `last` given. The one it gets goes to
/// `give`, before the window has it.
fn grow<R: Runtime>(
    window: &WebviewWindow<R>,
    last: (f64, f64),
    content: (f64, f64),
    give: impl FnOnce((f64, f64)),
) -> tauri::Result<Option<f64>> {
    // To give it a size would take it out of there.
    if window.is_maximized()? || window.is_minimized()? {
        return Ok(None);
    }
    let Some(monitor) = display_of(window)? else {
        return Ok(None);
    };
    let scale = window.scale_factor()?;
    let (outer, inner) = (window.outer_size()?, window.inner_size()?);
    let area = monitor.work_area();
    let frame = (
        outer.width.saturating_sub(inner.width),
        outer.height.saturating_sub(inner.height),
    );
    let room = (
        f64::from(area.size.width.saturating_sub(frame.0)) / scale,
        f64::from(area.size.height.saturating_sub(frame.1)) / scale,
    );
    let now = inner.to_logical::<f64>(scale);
    let now = (now.width, now.height);
    if let Some(width) = narrower(last, now, content.0, room.0) {
        return Ok(Some(width));
    }
    let Some(grown) = grown_size(last, now, content, room) else {
        return Ok(None);
    };
    let physical = |logical: f64| (logical * scale).round() as u32;
    let next = PhysicalSize::new(physical(grown.0), physical(grown.1));
    let position = window.outer_position()?;
    let (x, y) = grown_corner(
        (position.x, position.y),
        (
            next.width as i32 - inner.width as i32,
            next.height as i32 - inner.height as i32,
        ),
        (
            (next.width + frame.0) as i32,
            (next.height + frame.1) as i32,
        ),
        (
            (area.position.x, area.position.y),
            (
                area.position.x + area.size.width as i32,
                area.position.y + area.size.height as i32,
            ),
        ),
    );
    // Both in one go of the main thread, to be seen as one change; and moved first: larger
    // where it was, most of it could be on the display beside, which has another scale.
    give(grown);
    let moved = window.clone();
    window.run_on_main_thread(move || {
        let placed = moved.set_position(PhysicalPosition::new(x, y));
        if let Err(e) = placed.and_then(|()| moved.set_size(next)) {
            eprintln!("plinth: could not make the settings window larger: {e}");
        }
    })?;
    Ok(None)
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
    use std::sync::Arc;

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

    /// What it is given, across and down, as it opens.
    const OPENED: (f64, f64) = (1040.0, 660.0);
    const ROOMY: (f64, f64) = (2544.0, 1361.0);

    #[test]
    fn the_settings_grow_both_ways_to_what_their_content_needs() {
        for (case, now, content, room, grown) in [
            (
                "wider",
                OPENED,
                (1200.0, 660.0),
                ROOMY,
                Some((1200.0, 660.0)),
            ),
            (
                "taller",
                OPENED,
                (1040.0, 800.0),
                ROOMY,
                Some((1040.0, 800.0)),
            ),
            (
                "both",
                OPENED,
                (1200.0, 800.0),
                ROOMY,
                Some((1200.0, 800.0)),
            ),
            // What it needs one way takes nothing from the other.
            (
                "wider, and less tall",
                OPENED,
                (1200.0, 300.0),
                ROOMY,
                Some((1200.0, 660.0)),
            ),
            (
                "taller, and less wide",
                OPENED,
                (300.0, 800.0),
                ROOMY,
                Some((1040.0, 800.0)),
            ),
            // Up to the room there is, each way by itself.
            (
                "just enough",
                OPENED,
                (1200.0, 800.0),
                (1200.0, 800.0),
                Some((1200.0, 800.0)),
            ),
            (
                "less room across",
                OPENED,
                (1600.0, 800.0),
                (1350.0, 900.0),
                Some((1350.0, 800.0)),
            ),
            (
                "less room down",
                OPENED,
                (1200.0, 1200.0),
                (1900.0, 1000.0),
                Some((1200.0, 1000.0)),
            ),
            (
                "less of both",
                OPENED,
                (9000.0, 9000.0),
                (1350.0, 689.0),
                Some((1350.0, 689.0)),
            ),
            (
                "no more room across",
                OPENED,
                (1200.0, 800.0),
                (1040.0, 900.0),
                Some((1040.0, 800.0)),
            ),
            ("no more room", OPENED, (1200.0, 800.0), OPENED, None),
            // Never smaller, whatever is asked for or fits.
            ("less content", OPENED, (500.0, 500.0), ROOMY, None),
            ("the same content", OPENED, OPENED, ROOMY, None),
            (
                "a smaller room",
                OPENED,
                (1200.0, 800.0),
                (900.0, 600.0),
                None,
            ),
            (
                "a narrower room",
                OPENED,
                (1200.0, 800.0),
                (900.0, 1000.0),
                Some((1040.0, 800.0)),
            ),
            // It has grown before.
            (
                "again",
                (1200.0, 800.0),
                (1100.0, 900.0),
                ROOMY,
                Some((1200.0, 900.0)),
            ),
            (
                "less than before",
                (1200.0, 800.0),
                (1100.0, 700.0),
                ROOMY,
                None,
            ),
            // Cut to a small display, it is still the size Plinth gave it.
            (
                "cut to its display",
                (784.0, 521.0),
                (1200.0, 800.0),
                (800.0, 700.0),
                Some((800.0, 700.0)),
            ),
        ] {
            assert_eq!(grown_size(now, now, content, room), grown, "{case}");
        }
    }

    #[test]
    fn the_settings_the_user_resized_do_not_grow_either_way() {
        let content = (1200.0, 800.0);
        for (case, now) in [
            ("taller", (1040.0, 661.5)),
            ("lower", (1040.0, 500.0)),
            ("wider", (1041.5, 660.0)),
            ("narrower", (900.0, 660.0)),
            ("both", (1400.0, 900.0)),
        ] {
            assert_eq!(grown_size(OPENED, now, content, ROOMY), None, "{case}");
        }
        // A pixel is what a scale rounds.
        for now in [(1041.0, 661.0), (1039.0, 659.0), (1040.0, 659.2)] {
            let grown = grown_size(OPENED, now, content, ROOMY);
            assert_eq!(grown, Some(content), "{now:?}");
        }
    }

    /// Windows has whole pixels: what it says of the size it was given is a part of one off.
    #[test]
    fn what_a_scale_rounds_is_not_of_the_user() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.25] {
            let given = (1203.0, 787.0);
            let read = |logical: f64| (logical * scale).round() / scale;
            let now = (read(given.0), read(given.1));
            let grown = grown_size(given, now, (1300.0, 900.0), ROOMY);
            assert_eq!(grown, Some((1300.0, 900.0)), "{scale}");
        }
    }

    #[test]
    fn a_size_asked_for_while_the_window_opens_is_not_lost() {
        let mut size = SizeGiven::default();
        let turn = size.begin();
        assert_eq!(size.ask(turn, (1040.0, 700.0)), None);
        assert_eq!(size.ask(turn, (1200.0, 720.0)), None);
        // The window takes the last one, once.
        assert_eq!(size.opened(Some(OPENED)), Some((1200.0, 720.0)));
        assert_eq!(size.ask(turn, (1200.0, 720.0)), Some(OPENED));
        assert_eq!(size.opened(Some((1200.0, 720.0))), None);
        // One that could not be measured does not grow.
        assert_eq!(size.opened(None), None);
        assert_eq!(size.ask(turn, (1300.0, 800.0)), None);
    }

    /// The most that what does not wait for anything takes, however busy the computer is.
    const AT_ONCE: Duration = Duration::from_secs(2);

    /// What `what` gives, on another thread, or nothing if it is still at it after [`AT_ONCE`].
    fn at_once<T: Send + 'static>(what: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || tell.send(what()));
        told.recv_timeout(AT_ONCE).ok()
    }

    /// A page can ask while its window is being opened, which can take as long as it likes.
    #[test]
    fn a_page_is_answered_at_once_though_its_window_is_not_open() {
        let size = Arc::new(SettingsWindowSize::default());
        let turn = size.lock().begin();
        let asked = Arc::clone(&size);
        let answer = at_once(move || asked.lock().ask(turn, (1200.0, 720.0)));
        assert_eq!(answer, Some(None));
        assert_eq!(size.open_with(|| Some(OPENED)), Some((1200.0, 720.0)));
    }

    /// The main thread says how large the window is, and it may be hearing at that moment that
    /// it was resized, which it writes down: with the lock held it would wait for ever, and all
    /// of Plinth with it, the panel too.
    #[test]
    fn the_window_is_not_measured_with_what_is_known_of_it_locked() {
        let size = Arc::new(SettingsWindowSize::default());
        size.lock().begin();
        let main = Arc::clone(&size);
        let mut heard = None;
        size.open_with(|| {
            heard = at_once(move || main.lock().resized(OPENED));
            Some(OPENED)
        });
        assert_eq!(heard, Some(()), "the main thread had to wait");
    }

    /// The same of everything else here: what is asked of the window waits for the main thread.
    #[test]
    fn nothing_is_asked_of_the_window_in_a_statement_that_locks() {
        const ASKED: [&str; 9] = [
            "inner_size(",
            "outer_size(",
            "outer_position(",
            "scale_factor(",
            "is_maximized(",
            "is_minimized(",
            "current_monitor(",
            "hwnd(",
            "display_of(",
        ];
        let source = include_str!("window.rs");
        let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        let lines = code
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        let code = lines.collect::<Vec<_>>().join("\n");
        assert!(code.contains(".lock()"), "or this says nothing");
        for statement in code.split([';', '{', '}']) {
            let locks = ["lock().", "lock_place()."];
            let first = locks.iter().filter_map(|lock| statement.find(lock)).min();
            let Some(at) = first else {
                continue;
            };
            let asks = ASKED.iter().any(|asked| statement[at..].contains(asked));
            assert!(!asks, "{statement}");
        }
    }

    /// What the page needs down is of the width it gets, so it is told before it grows.
    #[test]
    fn a_page_is_told_the_width_there_is_when_it_asks_for_more() {
        for (case, given, now, content, room, told) in [
            ("room", OPENED, OPENED, 1160.0, 2544.0, None),
            ("just enough", OPENED, OPENED, 1160.0, 1160.0, None),
            ("less", OPENED, OPENED, 1160.0, 1076.8, Some(1076.0)),
            (
                "what it was told, asked for",
                OPENED,
                OPENED,
                1076.0,
                1076.8,
                None,
            ),
            (
                "less than it has",
                OPENED,
                OPENED,
                1160.0,
                900.0,
                Some(1040.0),
            ),
            // Its scale rounded what it has: the page says a whole pixel more.
            (
                "a part of one",
                (1008.4, 560.0),
                (1008.4, 560.0),
                1009.0,
                1008.4,
                None,
            ),
            // The size of the user is all there is.
            (
                "by hand",
                OPENED,
                (1100.0, 660.0),
                1160.0,
                2544.0,
                Some(1100.0),
            ),
        ] {
            assert_eq!(narrower(given, now, content, room), told, "{case}");
        }
    }

    /// On a display of another scale the frame has other pixels, and Windows scales it with the
    /// page inside: the size of the page comes out some pixels off, and it is not of the user.
    #[test]
    fn a_size_that_another_scale_leaves_is_not_of_the_user() {
        const SCALES: [f64; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
        let content = (1300.0, 900.0);
        // What the frame adds, across and down, in whole pixels of each scale.
        let frame = |scale: f64| ((16.0 * scale).floor(), (31.0 * scale).ceil() + 8.0);
        for from in SCALES {
            for to in SCALES.into_iter().filter(|to| *to != from) {
                let given = (1163.0, 746.0);
                let whole = |page: f64, frame: f64| ((page * from).round() + frame) * to / from;
                let after = (
                    (whole(given.0, frame(from).0).round() - frame(to).0) / to,
                    (whole(given.1, frame(from).1).round() - frame(to).1) / to,
                );
                let mut size = SizeGiven::default();
                size.opened(Some(given));
                size.rescaled();
                size.resized(after);
                let last = size.ask(0, content).unwrap();
                let grown = grown_size(last, after, content, ROOMY);
                assert_eq!(grown, Some(content), "{from} to {to}: {after:?}");
                // What is done by hand after it is of the user.
                let theirs = (after.0 - 40.0, after.1);
                size.resized(theirs);
                let last = size.ask(0, content).unwrap();
                assert_eq!(grown_size(last, theirs, content, ROOMY), None);
            }
        }
    }

    /// The size can be the same with another scale, and then nothing says that it is resized: the
    /// next time it is, it is the user who does it.
    #[test]
    fn once_a_scale_is_settled_another_size_is_of_the_user() {
        let mut size = SizeGiven::default();
        size.opened(Some(OPENED));
        size.rescaled();
        // As `settle_scale` says, whether it was heard of or not.
        size.resized(OPENED);
        size.resized((900.0, 600.0));
        assert_eq!(size.ask(0, (1200.0, 800.0)), Some(OPENED));
        let grown = grown_size(OPENED, (900.0, 600.0), (1200.0, 800.0), ROOMY);
        assert_eq!(grown, None);
    }

    #[test]
    fn a_size_of_the_user_is_theirs_on_a_display_of_another_scale_too() {
        let mut size = SizeGiven::default();
        size.opened(Some(OPENED));
        size.resized((900.0, 600.0));
        size.rescaled();
        let after = (903.0, 597.0);
        size.resized(after);
        let last = size.ask(0, (1200.0, 800.0)).unwrap();
        assert_eq!(grown_size(last, after, (1200.0, 800.0), ROOMY), None);
    }

    /// Restored, or on another display, there may be room. Sized by hand, or moved in the same
    /// one, there is the same, and nothing is asked: neither is what Plinth does itself.
    #[test]
    fn the_page_asks_again_when_there_may_be_more_room() {
        let small = Some(((0, 0), (1366, 768), 1.25));
        let large = Some(((1366, 0), (2560, 1440), 1.5));
        let at = |display, is_maximized| Place {
            is_maximized,
            display,
        };
        let mut place = Place::default();
        for (what, now, asks) in [
            ("it opens", at(small, false), false),
            ("it is moved there", at(small, false), false),
            ("maximized", at(small, true), false),
            ("maximized still", at(small, true), false),
            ("restored", at(small, false), true),
            ("and then moved", at(small, false), false),
            ("on another display", at(large, false), true),
            ("maximized there", at(large, true), false),
            ("maximized on the first one", at(small, true), false),
            ("restored on the first one", at(small, false), true),
            (
                "it has another resolution",
                at(Some(((0, 0), (1920, 1080), 1.25)), false),
                true,
            ),
        ] {
            assert_eq!(place.go(now), asks, "{what}");
        }
    }

    #[test]
    fn a_window_that_is_closed_asks_for_nothing_in_the_next_one() {
        let mut size = SizeGiven::default();
        let old = size.begin();
        size.opened(Some(OPENED));
        let new = size.begin();
        // While the next one opens, and once it has.
        assert_eq!(size.ask(old, (1500.0, 900.0)), None);
        assert_eq!(size.opened(Some(OPENED)), None, "it is not kept for it");
        assert_eq!(size.ask(old, (1500.0, 900.0)), None);
        size.give(old, (1500.0, 900.0));
        assert_eq!(size.ask(new, (1200.0, 800.0)), Some(OPENED));
    }

    /// The second one would show it with the size it has while its page is waited for.
    #[test]
    fn only_who_opens_the_window_shows_it() {
        let opening = OneAtATime::default();
        let first = opening.start();
        assert!(first.is_some());
        assert!(opening.start().is_none());
        drop(first);
        assert!(opening.start().is_some());
    }

    #[test]
    fn the_window_is_shown_once_it_has_its_size() {
        let (fitted, shown) = (Flag::default(), AtomicBool::new(false));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                fitted.then(Duration::from_secs(60), || {
                    shown.store(true, Ordering::Release)
                })
            });
            std::thread::sleep(Duration::from_millis(50));
            assert!(!shown.load(Ordering::Acquire), "it has no size yet");
            fitted.raise();
        });
        assert!(shown.load(Ordering::Acquire));
    }

    /// It is shown with its size, and also if its page never says one.
    #[test]
    fn the_window_waits_for_its_page_but_not_for_ever() {
        let flag = Flag::default();
        assert!(!flag.wait(Duration::ZERO), "nothing has been said");
        std::thread::scope(|scope| {
            let waits = scope.spawn(|| flag.wait(Duration::from_secs(60)));
            flag.raise();
            assert!(waits.join().unwrap());
        });
        assert!(flag.wait(Duration::ZERO), "nor is it forgotten");
        // Opened again, it is another page.
        flag.lower();
        assert!(!flag.wait(Duration::ZERO));
    }

    #[test]
    fn a_window_that_grows_both_ways_keeps_its_middle_and_stays_in_the_work_area() {
        // A display of 1920 × 1080, with the taskbar at the bottom.
        let area = ((0, 0), (1920, 1040));
        for (case, corner, by, size, area, moved) in [
            (
                "room all around",
                (440, 190),
                (200, 100),
                (1240, 760),
                area,
                (340, 140),
            ),
            (
                "wider only",
                (440, 190),
                (200, 0),
                (1240, 660),
                area,
                (340, 190),
            ),
            (
                "taller only",
                (440, 190),
                (0, 100),
                (1040, 760),
                area,
                (440, 140),
            ),
            (
                "near the top left",
                (30, 20),
                (200, 100),
                (1240, 760),
                area,
                (0, 0),
            ),
            (
                "near the bottom right",
                (860, 360),
                (200, 100),
                (1240, 760),
                area,
                (680, 280),
            ),
            // The title bar, and what is read first, are what has to be reached.
            (
                "larger than the area",
                (440, 190),
                (960, 440),
                (2000, 1100),
                area,
                (0, 0),
            ),
            (
                "a taskbar at the left",
                (100, 190),
                (200, 100),
                (1240, 760),
                ((62, 0), (1920, 1080)),
                (62, 140),
            ),
            (
                "a display at the left of the main one, and above",
                (-1500, -800),
                (200, 100),
                (1240, 760),
                ((-1920, -1080), (0, -40)),
                (-1600, -850),
            ),
            (
                "near the end of that one",
                (-1060, -720),
                (200, 100),
                (1240, 760),
                ((-1920, -1080), (0, -40)),
                (-1240, -800),
            ),
        ] {
            assert_eq!(grown_corner(corner, by, size, area), moved, "{case}");
        }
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
