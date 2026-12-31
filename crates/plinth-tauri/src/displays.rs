//! Following the displays while Plinth runs. When the system says they
//! changed, the panel makes the startup decision again with what is saved
//! and the displays connected now ([`follow_displays`]): its display gone,
//! it becomes the 900×300 window on the primary one; back, it returns to its
//! saved mode and template. Nothing is saved.

use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use plinth_application::{
    AppFollow, Clock, ConfigStore, CursorKeeper, DisplayNames, DisplayWatcher, GameKeybindProvider,
    InputSender, PlacementError, WindowPlacement,
};
use plinth_infra::window_guard::{Display, Note, Pause};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

use crate::applications::{follow_of, settle_now, tell_question};
use crate::commands::{
    system_monitors, AppPanel, PlacedDto, PANEL_CHANGED_EVENT, SETTINGS_CHANGED_EVENT,
};
use crate::panel::Panel;
use crate::templates::Refusal;
use crate::templates::{follow_with_app, TemplateFolders};
use crate::tray::{put_menu_again, rebuild_templates_menu};
use crate::visibility::{on_change, Unseen};
use crate::window::{apply_placement, MonitorInfo, Placement};

/// The display watcher of the running platform. Only Windows has a real
/// one; elsewhere the panel does not follow the displays.
#[cfg(target_os = "windows")]
pub type DisplayWatcherImpl = plinth_infra::display_watch::WindowsDisplayWatcher;
#[cfg(not(target_os = "windows"))]
pub type DisplayWatcherImpl = plinth_infra::display_watch::NoopDisplayWatcher;

#[cfg(target_os = "windows")]
pub fn platform_display_watcher() -> DisplayWatcherImpl {
    plinth_infra::display_watch::WindowsDisplayWatcher::new()
}

#[cfg(not(target_os = "windows"))]
pub fn platform_display_watcher() -> DisplayWatcherImpl {
    plinth_infra::display_watch::NoopDisplayWatcher::new()
}

/// How the running platform names its displays. Only Windows is asked.
#[cfg(target_os = "windows")]
pub fn platform_display_names() -> impl DisplayNames {
    plinth_infra::display_names::WindowsDisplayNames
}

#[cfg(not(target_os = "windows"))]
pub fn platform_display_names() -> impl DisplayNames {
    plinth_infra::display_names::NoDisplayNames
}

/// The window placement of the running platform, for the panel `window`.
/// On Windows it restores the panel without activating it; if its `HWND`
/// cannot be had, and on the other systems, it does nothing.
#[cfg(target_os = "windows")]
pub fn platform_window_placement<R: Runtime>(
    window: &WebviewWindow<R>,
) -> Box<dyn WindowPlacement> {
    match panel_hwnd(window) {
        Some(hwnd) => Box::new(plinth_infra::window_placement::WindowsWindowPlacement::new(
            hwnd,
        )),
        None => Box::new(plinth_infra::window_placement::LinuxWindowPlacement::new()),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn platform_window_placement<R: Runtime>(
    _window: &WebviewWindow<R>,
) -> Box<dyn WindowPlacement> {
    Box::new(plinth_infra::window_placement::LinuxWindowPlacement::new())
}

/// The cursor keeper of the running platform. On Windows it watches the
/// pointer and puts it back outside the panel, whose handle `panel_hwnd`
/// gets once the window exists; elsewhere it does nothing.
#[cfg(target_os = "windows")]
pub fn platform_cursor_keeper(panel_hwnd: Arc<AtomicIsize>) -> Arc<dyn CursorKeeper> {
    Arc::new(plinth_infra::cursor::WindowsCursorKeeper::start(panel_hwnd))
}

#[cfg(not(target_os = "windows"))]
pub fn platform_cursor_keeper(_panel_hwnd: Arc<AtomicIsize>) -> Arc<dyn CursorKeeper> {
    Arc::new(plinth_application::NoCursorKeeper)
}

/// What keeps the mouse off the panel, managed by the app so that it lasts
/// as long as Plinth runs.
pub struct MouseGuardHandle {
    #[cfg(target_os = "windows")]
    _guard: plinth_infra::mouse_guard::WindowsMouseGuard,
}

/// Keeps the mouse off the panel on the running platform. On Windows it
/// starts the mouse guard on the panel window, whose handle `panel_hwnd`
/// gets once the window exists, while `switch` is on; elsewhere it does
/// nothing.
#[cfg(target_os = "windows")]
pub fn platform_mouse_guard(
    panel_hwnd: Arc<AtomicIsize>,
    switch: Arc<AtomicBool>,
) -> MouseGuardHandle {
    MouseGuardHandle {
        _guard: plinth_infra::mouse_guard::WindowsMouseGuard::start(panel_hwnd, switch),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn platform_mouse_guard(
    _panel_hwnd: Arc<AtomicIsize>,
    _switch: Arc<AtomicBool>,
) -> MouseGuardHandle {
    MouseGuardHandle {}
}

/// What keeps the windows of other applications off the panel, managed by the
/// app so that it lasts as long as Plinth runs.
pub struct WindowGuardHandle {
    #[cfg(target_os = "windows")]
    _guard: plinth_infra::window_guard::WindowsWindowGuard,
}

/// Keeps the windows of other applications off the panel on the running
/// platform. On Windows it starts the window guard on the panel window, whose
/// handle `panel_hwnd` gets once the window exists, while `switch` is on;
/// elsewhere it does nothing. With `made_up` displays, which only a test build
/// has, it takes them for those of the computer, and the panel for full screen
/// on the first. It moves nothing while `pause` says so, and `note`, which only
/// a test build has too, takes what it hears and does.
#[cfg(target_os = "windows")]
pub fn platform_window_guard(
    panel_hwnd: Arc<AtomicIsize>,
    switch: Arc<AtomicBool>,
    made_up: Option<Vec<Display>>,
    pause: Arc<Pause>,
    note: Note,
) -> WindowGuardHandle {
    use plinth_infra::window_guard::{displays, WindowsWindowGuard};
    let guard = match made_up {
        None => WindowsWindowGuard::start(panel_hwnd, switch, Box::new(displays), pause, note),
        Some(made_up) => WindowsWindowGuard::start_over_the_first(
            panel_hwnd,
            switch,
            Box::new(move || made_up.clone()),
            pause,
            note,
        ),
    };
    WindowGuardHandle { _guard: guard }
}

#[cfg(not(target_os = "windows"))]
pub fn platform_window_guard(
    _panel_hwnd: Arc<AtomicIsize>,
    _switch: Arc<AtomicBool>,
    _made_up: Option<Vec<Display>>,
    _pause: Arc<Pause>,
    _note: Note,
) -> WindowGuardHandle {
    WindowGuardHandle {}
}

/// The panel window's `HWND` as an integer, so that `plinth-infra` needs
/// nothing from Tauri.
#[cfg(target_os = "windows")]
pub(crate) fn panel_hwnd<R: Runtime>(window: &WebviewWindow<R>) -> Option<isize> {
    match window.hwnd() {
        Ok(hwnd) => Some(hwnd.0 as isize),
        Err(e) => {
            eprintln!("plinth: could not get the panel window handle: {e}");
            None
        }
    }
}

/// A window's rectangle now, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// How many times the panel is put back after one placement before Plinth
/// stops insisting.
pub const MAX_PUT_BACKS: u32 = 3;

/// Where Plinth last put the panel, and how many times since then it had to
/// put it back. The user cannot move or resize the panel (no title bar, not
/// resizable), so any other place is the system's doing: on Windows, putting
/// windows back where they were when a display is connected again.
#[derive(Debug, Default)]
pub struct PanelPlace {
    target: Option<Placement>,
    put_backs: u32,
}

impl PanelPlace {
    /// Takes `target` as where the panel goes from now on.
    pub fn set(&mut self, target: Placement) {
        self.target = Some(target);
        self.put_backs = 0;
    }

    /// Where Plinth last put the panel, if it did.
    pub fn target(&self) -> Option<&Placement> {
        self.target.as_ref()
    }

    /// The placement to apply again when the panel is at `now` and that is
    /// not where Plinth put it; none when it is, when Plinth has not placed
    /// it, or after [`MAX_PUT_BACKS`] since the last [`PanelPlace::set`].
    pub fn put_back(&mut self, now: WindowRect) -> Option<Placement> {
        let target = self.target.as_ref()?;
        let there = rect_of(target);
        if now == there || self.put_backs >= MAX_PUT_BACKS {
            return None;
        }
        self.put_backs += 1;
        Some(target.clone())
    }
}

/// Where a panel put at `target` is among `monitors`: on the display its
/// corner is in, and full screen when it covers that display exactly.
/// Nowhere when it is not placed or its corner is in none of them.
pub fn placed(target: Option<&Placement>, monitors: &[MonitorInfo]) -> PlacedDto {
    let inside = |start: i32, length: u32, at: i32| {
        let from_start = i64::from(at) - i64::from(start);
        (0..i64::from(length)).contains(&from_start)
    };
    let found = target.and_then(|p| {
        monitors
            .iter()
            .find(|m| inside(m.x, m.width, p.x) && inside(m.y, m.height, p.y))
            .map(|m| (p, m))
    });
    match found {
        Some((p, m)) => PlacedDto {
            monitor: m.id.clone(),
            full_screen: (p.x, p.y, p.width, p.height) == (m.x, m.y, m.width, m.height),
        },
        None => PlacedDto::default(),
    }
}

fn rect_of(p: &Placement) -> WindowRect {
    WindowRect {
        x: p.x,
        y: p.y,
        width: p.width,
        height: p.height,
    }
}

/// Puts the panel `window` at `target` and remembers it there, so that it
/// is put back if the system moves it ([`PanelPlace`]).
pub(crate) fn place_panel_at<R: Runtime>(
    window: &WebviewWindow<R>,
    target: &Placement,
) -> tauri::Result<()> {
    match window.state::<Mutex<PanelPlace>>().lock() {
        Ok(mut place) => place.set(target.clone()),
        Err(e) => eprintln!("plinth: could not remember the panel's place: {e}"),
    }
    apply_placement(window, target)
}

/// The panel window moved or was resized. Plinth never moves it but through
/// [`place_panel_at`], so if it is not where Plinth put it, it is put back.
/// It runs on a thread of its own, in turn with the display changes, and
/// leaves a minimized panel alone: that is a display going away, which
/// [`on_displays_changed`] follows.
pub(crate) fn on_panel_moved<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || one_at_a_time(&FOLLOWING, || put_panel_back(&app)));
}

fn put_panel_back<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    let now = WindowRect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    let target = match window.state::<Mutex<PanelPlace>>().lock() {
        Ok(mut place) => place.put_back(now),
        Err(_) => None,
    };
    if let Some(target) = target {
        if let Err(e) = apply_placement(&window, &target) {
            eprintln!("plinth: could not put the panel back: {e}");
        }
    }
}

/// Held for the whole of [`on_displays_changed`], so the changes are
/// followed one at a time and the last one always wins. The main thread
/// never takes it.
static FOLLOWING: Mutex<()> = Mutex::new(());

/// Runs `work` while holding `gate`: one call at a time. A call that
/// panicked does not stop the next ones.
fn one_at_a_time<T>(gate: &Mutex<()>, work: impl FnOnce() -> T) -> T {
    let _turn = gate.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work()
}

/// Runs `work` in turn with the changes of the displays: nothing else moves
/// the panel or puts a template on it for the system meanwhile. Never on the
/// main thread, which whoever has the turn may be waiting for.
pub(crate) fn in_turn<T>(work: impl FnOnce() -> T) -> T {
    one_at_a_time(&FOLLOWING, work)
}

/// Makes the panel follow the displays connected now: its size, its
/// template and its window, shown again if the system minimized it, then
/// the templates menu and the UI. If the template it gives does not fit,
/// nothing moves: the template on screen always fits the panel's size.
///
/// The displays are read and the window is moved without the panel's lock,
/// as `commands::set_display_settings` does: both wait for the main thread,
/// which may itself be waiting for that lock. Changes are followed one at a
/// time ([`FOLLOWING`]): two in a row cannot end in the older one's place.
///
/// The settings window is told after that, whatever the panel did: it draws
/// the displays.
pub(crate) fn on_displays_changed<R: Runtime>(app: &AppHandle<R>) {
    let tell = || {
        if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
            eprintln!("plinth: could not tell the settings the displays changed: {e}");
        }
    };
    one_at_a_time(&FOLLOWING, || follow_then_tell(|| follow_now(app), tell));
}

/// `follow`, then `tell`: the displays changed even when the panel could not
/// follow them.
fn follow_then_tell(follow: impl FnOnce(), tell: impl FnOnce()) {
    follow();
    tell();
}

/// Gives `panel` the size and the template for the displays connected now,
/// `monitors`, with the template the application in use wants, as `apps` says,
/// and says where its window goes. A question about a template that leaves
/// goes with it. A panel off this computer follows no application. A locked
/// panel keeps its template while it fits; if another one would have come up,
/// it is noted, to follow the displays again once it is unlocked.
pub fn follow_panel<I, P, C, S>(
    folders: &TemplateFolders,
    apps: &mut AppFollow,
    panel: &mut Panel<I, P, C, S>,
    monitors: &[MonitorInfo],
) -> Result<Placement, Refusal>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let wanted = apps.wanted().filter(|_| panel.is_on_screen());
    let locked = panel.is_locked();
    let decide = |wanted: Option<&str>| {
        follow_with_app(
            panel.display(),
            monitors,
            folders,
            panel.last_template(),
            wanted,
        )
    };
    let free = decide(wanted);
    // The one on screen stays if it fits; if not, the panel is as if it were
    // not locked.
    let kept = (locked && free.template.name.as_deref() != panel.template_name())
        .then(|| decide(panel.template_name()))
        .filter(|kept| kept.template.name.as_deref() == panel.template_name());
    let follow = kept.unwrap_or_else(|| free.clone());
    panel.show_for_display(
        follow.size,
        follow.template.name.as_deref(),
        &follow.template.package,
    )?;
    if !panel.is_locked() {
        panel.set_for_app(wanted.is_some() && follow.template.name.as_deref() == wanted);
    }
    panel.set_held_back(follow.template.name != free.template.name);
    panel.follow_monitor(monitors);
    apps.drop_question_without(panel.template_name());
    Ok(follow.placement)
}

/// Shows `window`, the panel's, again if the system minimized it, unless the
/// panel is off this computer: `on_screen` says so ([`Panel::is_on_screen`]).
pub fn show_if_on_screen(
    on_screen: bool,
    window: &dyn WindowPlacement,
) -> Result<(), PlacementError> {
    if on_screen {
        window.show_without_focus()
    } else {
        Ok(())
    }
}

/// Takes the panel's `window` out of view. Not with Tauri on Windows: its
/// `show` would give the panel the focus, and, shown without it
/// ([`show_if_on_screen`]), Tauri would still take it for hidden and not hide
/// it a second time.
#[cfg(target_os = "windows")]
fn hide_window<R: Runtime>(window: &WebviewWindow<R>) {
    if let Some(hwnd) = panel_hwnd(window) {
        plinth_infra::window_placement::WindowsWindowPlacement::new(hwnd).hide();
    }
}

#[cfg(not(target_os = "windows"))]
fn hide_window<R: Runtime>(window: &WebviewWindow<R>) {
    if let Err(e) = window.hide() {
        eprintln!("plinth: could not hide the panel: {e}");
    }
}

/// Puts the panel's `window` in view without the focus, wherever it is.
fn show_window<R: Runtime>(window: &WebviewWindow<R>) {
    // The placement does nothing there.
    #[cfg(not(target_os = "windows"))]
    if let Err(e) = window.show() {
        eprintln!("plinth: could not show the panel: {e}");
    }
    if let Err(e) = platform_window_placement(window).show_without_focus() {
        eprintln!("plinth: could not show the panel: {e}");
    }
}

/// Puts the window of the panel in view, or takes it out, as the user has just
/// chosen, `on_screen`, with the turn already taken ([`in_turn`]) and the panel
/// let go. Back, it is up to date before it is seen: its place, its size and its
/// template are those for the displays and the application there are now.
pub(crate) fn follow_switch<R: Runtime>(app: &AppHandle<R>, on_screen: bool) {
    let window = app.get_webview_window("main");
    if !on_screen {
        window.iter().for_each(hide_window);
    }
    on_change(app, Unseen::TurnedOff, !on_screen);
    if on_screen {
        follow_now(app);
    } else {
        // It has just been unlocked, so its templates are no longer greyed.
        put_menu_again(app);
    }
    settle_now(app);
    if on_screen {
        // Also if the displays could not be followed.
        window.iter().for_each(show_window);
    }
}

/// [`on_displays_changed`]'s work, with its turn already taken.
pub(crate) fn follow_now<R: Runtime>(app: &AppHandle<R>) {
    let monitors = match system_monitors(app) {
        Ok(monitors) => monitors,
        Err(e) => {
            eprintln!("plinth: could not read the displays: {e}");
            return;
        }
    };
    let (target, on_screen) = {
        let mut apps = follow_of(app);
        let state = app.state::<Mutex<AppPanel>>();
        let mut panel = match state.lock() {
            Ok(panel) => panel,
            Err(e) => {
                eprintln!("plinth: could not follow the displays: {e}");
                return;
            }
        };
        let folders = app.state::<TemplateFolders>();
        let placement = match follow_panel(&folders, &mut apps, &mut panel, &monitors) {
            Ok(placement) => placement,
            Err(e) => {
                eprintln!("plinth: could not follow the displays: {e}");
                return;
            }
        };
        rebuild_templates_menu(app, &panel);
        (placement, panel.is_on_screen())
    };
    tell_question(app);
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("plinth: the panel window is gone");
        return;
    };
    // The system minimizes the panel when its display is removed: show it
    // again, without the focus, before moving it.
    if let Err(e) = show_if_on_screen(on_screen, platform_window_placement(&window).as_ref()) {
        eprintln!("plinth: could not show the panel: {e}");
    }
    if let Err(e) = place_panel_at(&window, &target) {
        eprintln!("plinth: could not place the panel: {e}");
    }
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the UI the panel changed: {e}");
    }
}

/// Starts watching the displays. Each change runs [`on_displays_changed`]
/// on a thread of its own, so the watcher is answered at once. If watching
/// does not start, Plinth goes on without following the displays.
pub(crate) fn watch_displays<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let pause = Arc::clone(&app.state::<Arc<Pause>>());
    watch_with(&platform_display_watcher(), pause, move || {
        let app = handle.clone();
        std::thread::spawn(move || on_displays_changed(&app));
    });
}

/// Starts `watcher`. Each change is told to `pause` first, at once: `follow`
/// takes its time, and no window may be moved meanwhile.
fn watch_with(watcher: &dyn DisplayWatcher, pause: Arc<Pause>, follow: impl Fn() + Send + 'static) {
    let on_change = Box::new(move || {
        pause.changed(Instant::now());
        follow();
    });
    if let Err(e) = watcher.watch(on_change) {
        eprintln!("plinth: the panel will not follow the displays: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    fn full_screen_on_display6() -> Placement {
        Placement {
            monitor: Some(r"\\.\DISPLAY6".to_string()),
            x: 0,
            y: -1080,
            width: 1920,
            height: 1080,
        }
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> WindowRect {
        WindowRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_change_of_displays_pauses_the_windows_before_the_panel_follows() {
        let watcher = plinth_application::testing::FakeDisplayWatcher::default();
        let pause = Arc::new(Pause::default());
        let (said, followed) = std::sync::mpsc::channel();
        watch_with(&watcher, Arc::clone(&pause), {
            let pause = Arc::clone(&pause);
            move || {
                let _ = said.send(pause.clear(Instant::now()));
            }
        });
        assert!(pause.clear(Instant::now()), "nothing has changed yet");

        watcher.fire();

        assert_eq!(followed.try_iter().collect::<Vec<_>>(), [false]);
        assert!(!pause.clear(Instant::now()));
    }

    /// The window of the panel, which counts how many times it is shown.
    #[derive(Default)]
    struct ShownWindow(std::cell::Cell<usize>);

    impl WindowPlacement for ShownWindow {
        fn show_without_focus(&self) -> Result<(), PlacementError> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn a_display_that_comes_back_does_not_show_it() {
        use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
        let mut panel = Panel::new(
            &plinth_infra::template_dir::TemplatePackage::single_file(crate::panel::KEYS_TEMPLATE),
            plinth_infra::keybinds_static::StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            crate::panel::PANEL_SIZE,
        )
        .unwrap();
        // The display goes, which minimizes the window, and comes back.
        let shown_after = |on_screen: bool| {
            let window = ShownWindow::default();
            for _ in ["goes", "comes back"] {
                show_if_on_screen(on_screen, &window).unwrap();
            }
            window.0.get()
        };

        assert_eq!(
            shown_after(panel.is_on_screen()),
            2,
            "on, each change shows it"
        );
        panel.set_on_screen(false);
        assert_eq!(shown_after(panel.is_on_screen()), 0, "off, none does");
        panel.set_on_screen(true);
        assert_eq!(shown_after(panel.is_on_screen()), 2, "on again");
    }

    #[test]
    fn a_panel_where_plinth_put_it_stays() {
        let mut place = PanelPlace::default();
        place.set(full_screen_on_display6());
        assert_eq!(place.put_back(rect(0, -1080, 1920, 1080)), None);
    }

    #[test]
    fn a_panel_the_system_moved_is_put_back() {
        // Where Windows left it in the test of 2026-12-01: 8px off each side.
        let mut place = PanelPlace::default();
        place.set(full_screen_on_display6());
        assert_eq!(
            place.put_back(rect(-8, -1088, 1936, 1096)),
            Some(full_screen_on_display6())
        );
        // Moved, or only resized.
        assert_eq!(
            place.put_back(rect(0, -1080, 1936, 1096)),
            Some(full_screen_on_display6())
        );
    }

    #[test]
    fn plinth_stops_putting_it_back_after_three_times() {
        let mut place = PanelPlace::default();
        place.set(full_screen_on_display6());
        let moved = rect(-8, -1088, 1936, 1096);
        for _ in 0..MAX_PUT_BACKS {
            assert!(place.put_back(moved).is_some());
        }
        assert_eq!(place.put_back(moved), None);
        // A new placement starts counting again.
        place.set(full_screen_on_display6());
        assert!(place.put_back(moved).is_some());
    }

    #[test]
    fn nothing_is_put_back_before_plinth_places_the_panel() {
        let mut place = PanelPlace::default();
        assert_eq!(place.put_back(rect(-8, -1088, 1936, 1096)), None);
    }

    /// The primary display, one to its right and one above it.
    fn three_monitors() -> [MonitorInfo; 3] {
        let monitor = |id: &str, x, y, width, height, primary| MonitorInfo {
            id: Some(id.to_string()),
            x,
            y,
            width,
            height,
            scale: 1.0,
            primary,
        };
        [
            monitor(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true),
            monitor(r"\\.\DISPLAY2", 1920, 0, 2560, 1440, false),
            monitor(r"\\.\DISPLAY6", 0, -1080, 1920, 1080, false),
        ]
    }

    /// What [`placed`] says of the panel put at that rectangle.
    fn placed_at(x: i32, y: i32, width: u32, height: u32) -> (Option<String>, bool) {
        let target = Placement {
            monitor: None,
            x,
            y,
            width,
            height,
        };
        let placed = placed(Some(&target), &three_monitors());
        (placed.monitor, placed.full_screen)
    }

    #[test]
    fn placed_is_where_the_panel_really_is() {
        let on = |id: &str, full_screen| (Some(id.to_string()), full_screen);
        // Full screen: the corner and the size are the display's.
        assert_eq!(placed_at(1920, 0, 2560, 1440), on(r"\\.\DISPLAY2", true));
        // The window on it, and on the primary display.
        assert_eq!(placed_at(2020, 100, 900, 300), on(r"\\.\DISPLAY2", false));
        assert_eq!(placed_at(100, 100, 900, 300), on(r"\\.\DISPLAY1", false));
        // A display above the primary one has negative coordinates.
        assert_eq!(placed_at(0, -1080, 1920, 1080), on(r"\\.\DISPLAY6", true));
        assert_eq!(placed_at(100, -980, 900, 300), on(r"\\.\DISPLAY6", false));
    }

    #[test]
    fn placed_is_full_screen_only_with_the_corner_and_the_size_of_the_display() {
        let window_on_display1 = (Some(r"\\.\DISPLAY1".to_string()), false);
        // Its corner, but not its size; and its size, but not its corner.
        assert_eq!(placed_at(0, 0, 900, 300), window_on_display1);
        assert_eq!(placed_at(100, 100, 1920, 1080), window_on_display1);
    }

    #[test]
    fn placed_is_no_display_when_the_panel_is_on_none() {
        // Plinth has not placed the panel yet.
        let nowhere = placed(None, &three_monitors());
        assert_eq!((nowhere.monitor, nowhere.full_screen), (None, false));
        // Its corner is outside every display, right past the edge of the last.
        assert_eq!(placed_at(4480, 0, 900, 300), (None, false));
        assert_eq!(placed_at(-1, 0, 1920, 1080), (None, false));
        // There is no display at all.
        let alone = placed(Some(&full_screen_on_display6()), &[]);
        assert_eq!((alone.monitor, alone.full_screen), (None, false));
    }

    #[test]
    fn changes_are_followed_one_at_a_time() {
        let gate = Arc::new(Mutex::new(()));
        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let (gate, inside, most) = (gate.clone(), inside.clone(), most.clone());
                std::thread::spawn(move || {
                    one_at_a_time(&gate, || {
                        let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
                        most.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(30));
                        inside.fetch_sub(1, Ordering::SeqCst);
                    })
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_settings_are_told_even_if_the_panel_could_not_follow() {
        // What each step saw done before it, in the order they ran.
        let steps = std::cell::RefCell::new(Vec::new());
        for could_follow in [true, false] {
            steps.borrow_mut().clear();
            follow_then_tell(
                || {
                    steps.borrow_mut().push("read the displays");
                    // As `follow_now` does: it gives up without a word.
                    if !could_follow {
                        return;
                    }
                    steps.borrow_mut().push("moved the panel");
                },
                || steps.borrow_mut().push("told the settings"),
            );
            // Told last, and once: the settings read where the panel is by then.
            let expected: &[&str] = if could_follow {
                &["read the displays", "moved the panel", "told the settings"]
            } else {
                &["read the displays", "told the settings"]
            };
            assert_eq!(*steps.borrow(), expected, "could follow: {could_follow}");
        }
    }

    #[test]
    fn a_change_that_panicked_does_not_stop_the_next() {
        let gate = Mutex::new(());
        let panicked = std::panic::catch_unwind(|| one_at_a_time(&gate, || panic!("boom")));
        assert!(panicked.is_err());
        assert_eq!(one_at_a_time(&gate, || 7), 7);
    }
}
