//! Keeping the windows of other applications off the panel.
//!
//! With the panel full screen on a display that is not the main one, the
//! window of another application that opens or falls on that display goes to
//! the main one: under the panel it could be neither seen nor dragged. It does
//! not take the focus, and stays behind what it was behind.
//!
//! The decisions are pure functions ([`display_of`], [`landing`], [`fills`],
//! [`movable`], [`of_an_application`], [`Looks`]), and when there is a panel to
//! guard is the mouse's ([`crate::mouse_guard::guard_rect`]). On Windows [`WindowsWindowGuard`] runs
//! them on a thread of its own, that looks at the windows again and again
//! instead of asking Windows to tell: a look costs next to nothing, and sees
//! what moves however it moved.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::{AppName, Front};

use crate::cursor::Rect;
use crate::front_app::EXPLORER;

/// The windows of the taskbar, one on the main display and one on each other.
const TASKBAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// How many times a window that stays on the panel is asked to leave it, and
/// how many times one that comes back is taken off it in [`A_WHILE`].
const TRIES: usize = 3;
const VISITS: usize = 3;

/// How long the visits of a window count, and how long one that keeps coming
/// back is left where it is.
const A_WHILE: Duration = Duration::from_secs(60);

/// How long the displays have to be left as they are before any window is
/// moved: Windows puts its own back in the meantime, and a program may take a
/// few seconds more to go back to where it was.
pub const QUIET: Duration = Duration::from_secs(4);

/// Takes what is heard and done, a line each: only a test build has where to
/// write it.
pub type Note = Option<Box<dyn Fn(&str) + Send>>;

/// Whether the windows are left alone for now, and until when: for [`QUIET`]
/// after the displays change or can be seen again, and for as long as nobody
/// can see them. Whoever hears of it tells, and the guard asks.
#[derive(Default)]
pub struct Pause {
    waits: Mutex<Waits>,
    note: Mutex<Note>,
}

#[derive(Default)]
struct Waits {
    off: bool,
    locked: bool,
    /// The last thing there is to wait for.
    since: Option<Instant>,
}

impl Pause {
    /// The displays changed `now`.
    pub fn changed(&self, now: Instant) {
        self.wait_since(now);
        self.note(|| "the displays changed".into());
    }

    /// The displays were switched off, or on, `now`.
    pub fn displays_off(&self, on: bool, now: Instant) {
        if self.unseen(|waits| &mut waits.off, on, now) {
            let how = if on { "off" } else { "on" };
            self.note(|| format!("the displays are {how}"));
        }
    }

    /// The session was locked, or unlocked, `now`.
    pub fn locked(&self, on: bool, now: Instant) {
        if self.unseen(|waits| &mut waits.locked, on, now) {
            let how = if on { "locked" } else { "unlocked" };
            self.note(|| format!("the session is {how}"));
        }
    }

    /// Whether the windows may be moved `now`.
    pub fn clear(&self, now: Instant) -> bool {
        let waits = self.waits();
        !waits.off && !waits.locked && waits.since.is_none_or(|since| now >= since + QUIET)
    }

    /// Nothing is moved for [`QUIET`] from `now`.
    fn wait_since(&self, now: Instant) {
        let mut waits = self.waits();
        waits.since = waits.since.max(Some(now));
    }

    /// Takes note that `why` nobody can see the displays holds, or no longer
    /// does, and gives whether that is new. Only what did hold is waited for:
    /// Windows says that the displays are on as Plinth starts.
    fn unseen(&self, why: fn(&mut Waits) -> &mut bool, on: bool, now: Instant) -> bool {
        let was = std::mem::replace(why(&mut self.waits()), on);
        if was && !on {
            self.wait_since(now);
        }
        was != on
    }

    fn waits(&self) -> MutexGuard<'_, Waits> {
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives `note` what is heard and done from now on.
    #[cfg(any(target_os = "windows", test))]
    fn note_in(&self, note: Note) {
        *self.note.lock().unwrap_or_else(PoisonError::into_inner) = note;
    }

    /// Notes the line `text` gives, which is not asked for if nobody notes.
    fn note(&self, text: impl FnOnce() -> String) {
        let note = self.note.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(note) = note.as_ref() {
            note(&text());
        }
    }
}

/// A display: its rectangle and its work area on the virtual screen, in
/// physical pixels, whether it is the main one, and its scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub rect: Rect,
    pub work: Rect,
    pub primary: bool,
    pub dpi: u32,
}

/// The display `window` covers most of, if it is on any. In a tie it is on the
/// main one: it is left where it was dropped.
pub fn display_of(window: Rect, displays: &[Display]) -> Option<&Display> {
    let shared = |display: &Display| {
        let length = |from: i32, to: i32| (i64::from(to) - i64::from(from)).max(0);
        let rect = display.rect;
        length(window.left.max(rect.left), window.right.min(rect.right))
            * length(window.top.max(rect.top), window.bottom.min(rect.bottom))
    };
    displays
        .iter()
        .filter(|display| shared(display) > 0)
        .max_by_key(|display| (shared(display), display.primary))
}

/// Where `window`, on the display `from`, goes on the display `to`: as far
/// from the corner of the work area as it was, with the size it has at the
/// scale of `to`, and only as much aside as it takes to be seen whole. One
/// larger than the work area is cut to it if it is `resizable`, and else goes
/// to its corner.
pub fn landing(window: Rect, resizable: bool, from: &Display, to: &Display) -> Rect {
    // One side: where it starts and ends, from which corner, and between what.
    let side = |start: i32, end: i32, corner: i32, low: i32, high: i32| {
        let [start, end, corner, low, high] = [start, end, corner, low, high].map(i64::from);
        let mut length = (end - start) * i64::from(to.dpi) / i64::from(from.dpi.max(1));
        if resizable {
            length = length.min(high - low);
        }
        // The start wins over the end when both cannot be in.
        let start = (low + start - corner).min(high - length).max(low);
        (start as i32, (start + length) as i32)
    };
    let (left, right) = side(
        window.left,
        window.right,
        from.work.left,
        to.work.left,
        to.work.right,
    );
    let (top, bottom) = side(
        window.top,
        window.bottom,
        from.work.top,
        to.work.top,
        to.work.bottom,
    );
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

/// How a window is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Normal,
    Maximized,
    /// Snapped to a side of its display.
    Arranged,
    Minimized,
    /// It fills its display without being maximized ([`fills`]).
    FullScreen,
    /// The user is moving or sizing it now.
    Dragged,
}

/// What is seen of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub rect: Rect,
    pub shape: Shape,
    /// It belongs to another window, as a dialog does.
    pub owned: bool,
    /// It has a title bar.
    pub caption: bool,
    /// It has a border to size it by.
    pub sizable: bool,
    /// It is a palette of tools.
    pub tool: bool,
    /// It asks for a place in the taskbar.
    pub app_window: bool,
    /// The system hides it.
    pub cloaked: bool,
    /// It is always on top.
    pub topmost: bool,
}

/// Whether a window at `rect` fills `display`, as a game or a video does. One
/// with a title bar only does with the very size of the display: a larger one
/// is a common window that does not fit.
pub fn fills(rect: Rect, display: Rect, caption: bool) -> bool {
    if caption {
        return rect == display;
    }
    rect.left <= display.left
        && rect.top <= display.top
        && rect.right >= display.right
        && rect.bottom >= display.bottom
}

/// Whether a window may be moved off the panel: one of the user's, with a
/// title, a border or a place in the taskbar. One that belongs to another
/// needs the title, which a dialog has and a menu has not. One always on top
/// is left where it is: it is seen over the panel.
pub fn movable(seen: &Seen) -> bool {
    matches!(
        seen.shape,
        Shape::Normal | Shape::Maximized | Shape::Arranged
    ) && !seen.tool
        && !seen.cloaked
        && !seen.topmost
        && (seen.caption || !seen.owned && (seen.sizable || seen.app_window))
}

/// Whether a window is one of an application, given what `front` says of it,
/// its program, its class and whether it has a title bar. The dialogs of the
/// Explorer are, though being in one is not being in an application; the
/// taskbar and the desktop are not.
pub fn of_an_application(front: &Front, exe: Option<&str>, class: &str, caption: bool) -> bool {
    match front {
        Front::App(_) => true,
        Front::Desktop => false,
        Front::Passing => {
            caption
                && !TASKBAR_CLASSES.contains(&class)
                && exe
                    .and_then(AppName::new)
                    .is_some_and(|name| name.as_str() == EXPLORER)
        }
    }
}

/// `rect`, on the screen, as `SetWindowPlacement` takes it for a window on the
/// display `to`: counted from its work area, except for a palette of tools.
pub fn placement_rect(rect: Rect, to: &Display, tool: bool) -> Rect {
    let (x, y) = work_offset(to, tool);
    moved(rect, -x, -y)
}

/// The other way round: where on the screen is `rect`, the normal place that
/// `GetWindowPlacement` gives of a window.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn screen_rect(rect: Rect, displays: &[Display], tool: bool) -> Rect {
    let (x, y) = display_of(rect, displays).map_or((0, 0), |on| work_offset(on, tool));
    moved(rect, x, y)
}

/// How far the work area of `display` starts from its corner.
fn work_offset(display: &Display, tool: bool) -> (i32, i32) {
    if tool {
        return (0, 0);
    }
    (
        display.work.left - display.rect.left,
        display.work.top - display.rect.top,
    )
}

fn moved(rect: Rect, x: i32, y: i32) -> Rect {
    Rect {
        left: rect.left + x,
        top: rect.top + y,
        right: rect.right + x,
        bottom: rect.bottom + y,
    }
}

/// Whether the windows may be looked at: not while a game has the display for
/// itself.
pub fn may_look(game_has_display: bool) -> bool {
    !game_has_display
}

/// A window and its process: Windows gives the number of a window that is
/// gone to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId {
    pub hwnd: isize,
    pub pid: u32,
}

/// What the looks at the panel have seen. A window is moved at the second look
/// in a row that finds it there: one that is opening is often put in its place
/// after it is shown. One that stays is left after [`TRIES`], until it leaves;
/// one that keeps coming back on its own, after [`VISITS`], for [`A_WHILE`].
#[derive(Debug, Default)]
pub struct Looks {
    /// The windows of the last look, with how many times each was moved since
    /// it came.
    last: Vec<(WindowId, usize)>,
    /// When each visit of a window was first answered.
    visits: Vec<(WindowId, Instant)>,
    /// The windows left where they are, and since when.
    left: Vec<(WindowId, Instant)>,
    /// The window the user is dragging, or has just dropped on the panel.
    dragged: Option<WindowId>,
}

impl Looks {
    /// Takes the windows that are on the panel `now`, and gives those to move.
    pub fn look(&mut self, on_panel: &[WindowId], now: Instant) -> Vec<WindowId> {
        for times in [&mut self.visits, &mut self.left] {
            times.retain(|(_, since)| now.duration_since(*since) < A_WHILE);
        }
        // Dropped somewhere else: if it comes later, it comes on its own.
        self.dragged = self.dragged.filter(|window| on_panel.contains(window));
        let last = std::mem::take(&mut self.last);
        let mut to_move = Vec::new();
        for &window in on_panel {
            let before = last.iter().find(|(known, _)| *known == window);
            let mut tries = before.map_or(0, |(_, tries)| *tries);
            if before.is_some() && tries < TRIES && (tries > 0 || self.answers(window, now)) {
                tries += 1;
                to_move.push(window);
            }
            self.last.push((window, tries));
        }
        to_move
    }

    /// Takes the window the user is dragging, if there is one, after each look.
    /// One dropped on the panel always leaves: that visit is not of its own.
    pub fn drag(&mut self, window: Option<WindowId>) {
        self.dragged = window.or(self.dragged);
    }

    /// Whether the visit of `window` that starts `now` is answered, which is
    /// written down.
    fn answers(&mut self, window: WindowId, now: Instant) -> bool {
        if self.dragged == Some(window) {
            return true;
        }
        let of_it = |(known, _): &&(WindowId, Instant)| *known == window;
        if self.left.iter().any(|left| of_it(&left)) {
            return false;
        }
        let answered = self.visits.iter().filter(of_it).count() < VISITS;
        let list = if answered {
            &mut self.visits
        } else {
            &mut self.left
        };
        list.push((window, now));
        answered
    }

    /// Forgets every look.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(target_os = "windows")]
pub use win::{displays, is_held, WindowsWindowGuard};

#[cfg(target_os = "windows")]
mod win {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use windows::core::{s, w, BOOL};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindow, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, SetWindowPlacement,
        SetWindowPos, GUITHREADINFO, GUI_INMOVESIZE, GWL_EXSTYLE, GWL_STYLE, GW_HWNDPREV, GW_OWNER,
        MONITORINFOF_PRIMARY, SHOW_WINDOW_CMD, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE,
        WINDOWPLACEMENT, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_THICKFRAME,
    };

    use super::{
        display_of, fills, landing, may_look, movable, of_an_application, placement_rect,
        screen_rect, Display, Looks, Note, Pause, Rect, Seen, Shape, WindowId,
    };
    use crate::front_app::{class_of, name_window, pid_of};
    use crate::mouse_guard::{each_monitor, guard_rect, rect_of as rect_from, Screen};
    use crate::open_apps::{is_cloaked, windows};

    /// How often the guard looks. A window leaves at the second look that
    /// finds it on the panel.
    const LOOK_EVERY: Duration = Duration::from_millis(250);

    /// No palette of tools is moved ([`movable`]).
    const NO_TOOL: bool = false;

    /// The scale of a display that does not say its own: 100 %.
    const PLAIN_DPI: u32 = 96;

    /// The displays there are.
    pub fn displays() -> Vec<Display> {
        each_monitor()
            .into_iter()
            .filter_map(|(monitor, _)| {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                // SAFETY: `info` is a valid MONITORINFO with its size set; a
                // display that is gone makes the call fail.
                if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
                    return None;
                }
                let (mut dpi, mut dpi_y) = (0, 0);
                // SAFETY: both numbers are ours; it fails as the call above.
                let read =
                    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) };
                Some(Display {
                    rect: rect_from(info.rcMonitor),
                    work: rect_from(info.rcWork),
                    primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                    dpi: if read.is_ok() && dpi > 0 {
                        dpi
                    } else {
                        PLAIN_DPI
                    },
                })
            })
            .collect()
    }

    /// Asks for `window` to be put at `rect`, without the focus and behind
    /// what it is behind, and waits for nobody: its program may hang. What
    /// Windows answers says nothing: the next look sees where it is.
    pub(crate) fn place(window: isize, rect: Rect) {
        // SAFETY: it takes only values; a window that is gone makes it fail.
        let _ = unsafe {
            SetWindowPos(
                HWND(window as *mut _),
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER,
            )
        };
    }

    /// Asks for `window` to be shown as `how` says, with its normal place at
    /// `normal`, on the screen, which is on the display `to`. It waits for the
    /// window to be shown: asked without waiting (`WPF_ASYNCWINDOWPLACEMENT`),
    /// one that is maximized is activated too.
    fn show(window: HWND, how: SHOW_WINDOW_CMD, normal: Rect, to: &Display) {
        let Some(placement) = placement_of(window) else {
            return;
        };
        let normal = placement_rect(normal, to, NO_TOOL);
        let placement = WINDOWPLACEMENT {
            flags: Default::default(),
            showCmd: how.0 as u32,
            rcNormalPosition: RECT {
                left: normal.left,
                top: normal.top,
                right: normal.right,
                bottom: normal.bottom,
            },
            ..placement
        };
        // SAFETY: `placement` is ours and says its size; a window that is gone
        // makes the call fail.
        let _ = unsafe { SetWindowPlacement(window, &placement) };
    }

    /// How the window `window` is shown, with its normal place.
    fn placement_of(window: HWND) -> Option<WINDOWPLACEMENT> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: `placement` is ours and says its size; a window that is gone
        // makes the call fail.
        unsafe { GetWindowPlacement(window, &mut placement) }.ok()?;
        Some(placement)
    }

    /// The window `window` is right behind of, not counting those always on
    /// top: behind one of them it would be always on top too.
    fn in_front_of(window: HWND) -> Option<HWND> {
        // SAFETY: both only read a window, which may be gone: they say so.
        unsafe {
            let above = GetWindow(window, GW_HWNDPREV).ok()?;
            let topmost = GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            (!topmost).then_some(above)
        }
    }

    /// Asks for `window` to be right behind `above`, and nothing else of it.
    fn put_behind(window: HWND, above: HWND) {
        // SAFETY: it takes only values; if either is gone it fails.
        let _ = unsafe {
            SetWindowPos(
                window,
                Some(above),
                0,
                0,
                0,
                0,
                SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
            )
        };
    }

    /// Shows `window`, which was `seen` maximized or snapped, on the main
    /// display: maximized, or with its normal size if it was snapped. What goes
    /// is its normal place: restored, it does not come back. It has to be
    /// waited for ([`show`]), and its program may hang: a thread of its own
    /// does it. By the time it answers the window may have to stay: after each
    /// wait `goes_on` is asked, and without it no other order is given. The one
    /// Windows already has cannot be taken back. Gives the thread, and the
    /// normal place.
    fn show_on_the_main(
        window: WindowId,
        seen: &Seen,
        scene: &Scene,
        goes_on: impl Fn() -> bool + Send + 'static,
    ) -> Option<(JoinHandle<()>, Rect)> {
        let hwnd = HWND(window.hwnd as *mut _);
        let normal = rect_from(placement_of(hwnd)?.rcNormalPosition);
        let normal = screen_rect(normal, &scene.displays, NO_TOOL);
        // It may be on the main display already.
        let from = display_of(normal, &scene.displays).unwrap_or(&scene.from);
        let normal = landing(normal, seen.sizable, from, &scene.to);
        let (to, maximized) = (scene.to, seen.shape == Shape::Maximized);
        let shows = move || {
            let hwnd = HWND(window.hwnd as *mut _);
            // To show a window another way may bring it over those before it.
            let above = in_front_of(hwnd);
            show(hwnd, SW_SHOWNOACTIVATE, normal, &to);
            if maximized && goes_on() {
                show(hwnd, SW_SHOWMAXIMIZED, normal, &to);
            }
            if let Some(above) = above.filter(|_| goes_on()) {
                put_behind(hwnd, above);
            }
        };
        let thread = std::thread::Builder::new()
            .name("plinth-window-show".into())
            .spawn(shows)
            .ok()?;
        Some((thread, normal))
    }

    /// Whether a game has a display for itself, as Windows tells it.
    fn game_has_display() -> bool {
        // SAFETY: it takes nothing.
        unsafe { SHQueryUserNotificationState() }
            .is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
    }

    /// Keeps the windows of other applications off the panel while its thread
    /// runs, for as long as the process does.
    pub struct WindowsWindowGuard {
        _started: (),
    }

    impl WindowsWindowGuard {
        /// Starts the `plinth-window-guard` thread, which looks every
        /// [`LOOK_EVERY`]. `panel_hwnd` holds the panel window's handle as an
        /// integer, 0 until the window exists; `enabled` is the user's switch;
        /// `displays` gives those there are now; `pause` says when the windows
        /// are left alone; `note` takes what it hears and does.
        pub fn start(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
            pause: Arc<Pause>,
            note: Note,
        ) -> Self {
            pause.note_in(note);
            Self::run(Watch::new(panel_hwnd, enabled, displays, pause))
        }

        /// As [`Self::start`], with the panel taken for full screen on the
        /// first of `displays`, wherever its window is: for a test, on a
        /// computer with a single display.
        pub fn start_over_the_first(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
            pause: Arc<Pause>,
            note: Note,
        ) -> Self {
            pause.note_in(note);
            Self::run(Watch {
                over_the_first: true,
                ..Watch::new(panel_hwnd, enabled, displays, pause)
            })
        }

        fn run(mut watch: Watch) -> Self {
            let thread = std::thread::Builder::new()
                .name("plinth-window-guard".into())
                .spawn(move || loop {
                    watch.look();
                    std::thread::sleep(LOOK_EVERY);
                });
            if let Err(e) = thread {
                eprintln!("plinth: could not start the window guard: {e}");
            }
            Self { _started: () }
        }
    }

    /// Where the windows are kept off, and where they go.
    #[derive(Clone, PartialEq)]
    struct Scene {
        /// The panel, over the whole of the display `from`.
        panel: Rect,
        from: Display,
        /// The main display.
        to: Display,
        displays: Vec<Display>,
    }

    /// What the thread of the guard goes on.
    struct Watch {
        panel_hwnd: Arc<AtomicIsize>,
        enabled: Arc<AtomicBool>,
        displays: Box<dyn Fn() -> Vec<Display> + Send>,
        /// Whether a game has a display for itself.
        game: Box<dyn Fn() -> bool + Send>,
        pause: Arc<Pause>,
        /// Whether it was waiting at the last look.
        waiting: bool,
        over_the_first: bool,
        /// The displays there were when they were last read; none with the
        /// switch off: those there are as it is turned on are not new.
        known: Option<Vec<Display>>,
        /// That of the last look; none while there was nothing to guard.
        scene: Option<Scene>,
        looks: Looks,
        /// Where the windows moved at the last look were asked to be.
        asked: Vec<(WindowId, Rect)>,
        /// The windows being shown another way: each is asked once at a time.
        showing: Vec<(WindowId, JoinHandle<()>)>,
        /// How many times the windows being shown were called off.
        called_off: Arc<AtomicUsize>,
        /// Whether each window on the panel is one of an application, asked
        /// once while it stays: it opens its process.
        apps: HashMap<WindowId, bool>,
    }

    impl Watch {
        fn new(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
            pause: Arc<Pause>,
        ) -> Self {
            Self {
                panel_hwnd,
                enabled,
                displays,
                game: Box::new(game_has_display),
                pause,
                waiting: false,
                over_the_first: false,
                known: None,
                scene: None,
                looks: Looks::default(),
                asked: Vec::new(),
                showing: Vec::new(),
                called_off: Arc::default(),
                apps: HashMap::new(),
            }
        }

        /// One look: moves the windows that were on the panel at the last one
        /// too. With nothing to guard, or in a pause, no window is looked at.
        fn look(&mut self) {
            let scene = self.read();
            let waiting = !self.pause.clear(Instant::now());
            if self.waiting && !waiting {
                self.pause.note(|| "the wait is over".into());
            }
            self.waiting = waiting;
            if waiting || scene != self.scene {
                // What was seen was before Windows put its windows back, or of
                // another panel or other displays.
                self.forget();
            }
            self.scene = scene;
            let Some(scene) = self.scene.clone() else {
                self.apps.clear();
                return;
            };
            if waiting {
                return;
            }
            if !may_look((self.game)()) {
                self.call_off();
                return;
            }
            let mut asked = std::mem::take(&mut self.asked);
            asked.retain(|(window, at)| took_another_size(*window, *at, &scene));
            self.showing.retain(|(_, thread)| !thread.is_finished());
            // Before the windows: one dropped in between is known to have been.
            let dragged = dragged();
            let on_panel = on_panel(&scene, &mut self.apps);
            let to_move = self.looks.look(&on_panel, Instant::now());
            self.looks.drag(dragged);
            // Asked again for each one: moving the ones before took time.
            for (window, at) in asked {
                if !self.is_still(&scene) {
                    return;
                }
                place(window.hwnd, at);
                self.note_move("placed once more", window, None, at);
            }
            for window in to_move {
                if !self.is_still(&scene) {
                    return;
                }
                // Whatever it looks like: halfway, one that was maximized is a
                // common one.
                if self.showing.iter().any(|(shown, _)| *shown == window) {
                    continue;
                }
                let hwnd = HWND(window.hwnd as *mut _);
                let Some(seen) =
                    see(hwnd, &scene).filter(|seen| movable(seen) && pid_of(hwnd) == window.pid)
                else {
                    continue;
                };
                let at = if seen.shape == Shape::Normal {
                    let at = landing(seen.rect, seen.sizable, &scene.from, &scene.to);
                    place(window.hwnd, at);
                    self.asked.push((window, at));
                    at
                } else {
                    let shown = show_on_the_main(window, &seen, &scene, self.goes_on());
                    let Some((thread, normal)) = shown else {
                        continue;
                    };
                    self.showing.push((window, thread));
                    if seen.shape == Shape::Arranged {
                        self.asked.push((window, normal));
                    }
                    normal
                };
                self.note_move("moved", window, Some(&seen), at);
            }
        }

        /// Whether `scene` is still what there is, with nothing to wait for.
        /// If not, what was seen is forgotten.
        fn is_still(&mut self, scene: &Scene) -> bool {
            let still = self.read().as_ref() == Some(scene) && self.pause.clear(Instant::now());
            if !still {
                self.forget();
            }
            still
        }

        fn forget(&mut self) {
            self.looks.reset();
            self.asked.clear();
            self.call_off();
        }

        /// The windows being shown get no other order.
        fn call_off(&self) {
            self.called_off.fetch_add(1, Ordering::Relaxed);
        }

        /// Whether a window that is shown from now on still has to be: what
        /// can be asked from its thread is asked there, and the rest is known
        /// by the next look.
        fn goes_on(&self) -> impl Fn() -> bool + Send + 'static {
            let called_off = Arc::clone(&self.called_off);
            let (enabled, pause) = (Arc::clone(&self.enabled), Arc::clone(&self.pause));
            let times = called_off.load(Ordering::Relaxed);
            move || {
                called_off.load(Ordering::Relaxed) == times
                    && enabled.load(Ordering::Relaxed)
                    && pause.clear(Instant::now())
            }
        }

        /// Notes that `window` was asked to be at `to`: its class and its
        /// program, and never its title, which says what the user is doing.
        fn note_move(&self, what: &str, window: WindowId, seen: Option<&Seen>, to: Rect) {
            self.pause.note(|| {
                let hwnd = HWND(window.hwnd as *mut _);
                let program = name_window(hwnd, window.pid).1.unwrap_or_default();
                let program = program.rsplit('\\').next().unwrap_or_default();
                let from = seen.map_or(String::new(), |seen| {
                    format!(", {:?}, from {}", seen.shape, place_text(seen.rect))
                });
                let (class, to) = (class_of(hwnd), place_text(to));
                format!("{what}: {class} of {program}{from} to {to}")
            });
        }

        /// What there is to guard now, if there is. Displays that are not those
        /// there were are waited for, though nobody has told of them.
        fn read(&mut self) -> Option<Scene> {
            let now = self.panel_and_displays();
            let displays = now.as_ref().map(|(_, displays)| displays);
            if let (Some(known), Some(displays)) = (&self.known, displays) {
                if known != displays {
                    self.pause.wait_since(Instant::now());
                    self.pause.note(|| "the list of displays is another".into());
                }
            }
            self.known = displays.cloned();
            let (window, displays) = now?;
            self.scene_of(window, displays)
        }

        /// What there is to guard now, if there is.
        #[cfg(test)]
        fn scene_now(&self) -> Option<Scene> {
            let (window, displays) = self.panel_and_displays()?;
            self.scene_of(window, displays)
        }

        /// Where the window of the panel is, and the displays there are; none
        /// with the switch off.
        fn panel_and_displays(&self) -> Option<(Rect, Vec<Display>)> {
            let hwnd = self.panel_hwnd.load(Ordering::Acquire);
            if !self.enabled.load(Ordering::Relaxed) || hwnd == 0 {
                return None;
            }
            let window = window_rect(HWND(hwnd as *mut _))?;
            Some((window, (self.displays)()))
        }

        /// What there is to guard with the window of the panel at `window`.
        fn scene_of(&self, window: Rect, displays: Vec<Display>) -> Option<Scene> {
            let (panel, from) = if self.over_the_first {
                let first = *displays.first()?;
                (first.rect, first)
            } else {
                (window, *display_of(window, &displays)?)
            };
            let screen = Screen {
                rect: from.rect,
                primary: from.primary,
            };
            // With the switch off the displays are not even read.
            let panel = guard_rect(true, panel, screen)?;
            let to = *displays.iter().find(|display| display.primary)?;
            Some(Scene {
                panel,
                from,
                to,
                displays,
            })
        }
    }

    /// Where `rect` is, for a note: its corner and its size.
    fn place_text(rect: Rect) -> String {
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        format!("{},{} {width}x{height}", rect.left, rect.top)
    }

    /// The windows of applications on the panel that may be moved.
    fn on_panel(scene: &Scene, apps: &mut HashMap<WindowId, bool>) -> Vec<WindowId> {
        let mut known = HashMap::new();
        let mut found = Vec::new();
        for hwnd in windows() {
            let Some(seen) = see(hwnd, scene).filter(movable) else {
                continue;
            };
            let window = WindowId {
                hwnd: hwnd.0 as isize,
                pid: pid_of(hwnd),
            };
            let app = apps.get(&window).copied().or_else(|| {
                let (front, program) = name_window(hwnd, window.pid);
                // A frame gets its application a moment later: asked again.
                let program = program?;
                let class = class_of(hwnd);
                Some(of_an_application(
                    &front,
                    Some(&program),
                    &class,
                    seen.caption,
                ))
            });
            if let Some(app) = app {
                known.insert(window, app);
            }
            if app == Some(true) {
                found.push(window);
            }
        }
        // Those that left are forgotten.
        *apps = known;
        found
    }

    /// Whether `window`, asked to be at `at`, left the panel with another size:
    /// as it comes to another scale, a program may choose its own. One that
    /// the user has taken since is left alone.
    fn took_another_size(window: WindowId, at: Rect, scene: &Scene) -> bool {
        let hwnd = HWND(window.hwnd as *mut _);
        let size = |rect: Rect| (rect.right - rect.left, rect.bottom - rect.top);
        window_rect(hwnd).is_some_and(|rect| {
            size(rect) != size(at)
                && display_of(rect, &scene.displays) == Some(&scene.to)
                && pid_of(hwnd) == window.pid
                && shape_of(hwnd, false) == Shape::Normal
        })
    }

    fn window_rect(hwnd: HWND) -> Option<Rect> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is ours; a window that is gone makes the call fail.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some(rect_from(rect))
    }

    /// What is seen of the window `hwnd` if it is in view on the display of
    /// the panel. The rest is asked only of those there: of the others, which
    /// are nearly all, two things are.
    fn see(hwnd: HWND, scene: &Scene) -> Option<Seen> {
        // SAFETY: any handle is accepted.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return None;
        }
        let rect = window_rect(hwnd)?;
        display_of(rect, &scene.displays).filter(|display| **display == scene.from)?;
        // SAFETY: the three only read a window, which may be gone: they say so.
        let (style, ex_style, owned) = unsafe {
            (
                GetWindowLongPtrW(hwnd, GWL_STYLE) as u32,
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
                GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()),
            )
        };
        // Two bits, and each alone is another thing.
        let caption = style & WS_CAPTION.0 == WS_CAPTION.0;
        Some(Seen {
            rect,
            shape: shape_of(hwnd, fills(rect, scene.from.rect, caption)),
            owned,
            caption,
            sizable: style & WS_THICKFRAME.0 != 0,
            tool: ex_style & WS_EX_TOOLWINDOW.0 != 0,
            app_window: ex_style & WS_EX_APPWINDOW.0 != 0,
            cloaked: is_cloaked(hwnd),
            topmost: ex_style & WS_EX_TOPMOST.0 != 0,
        })
    }

    /// How the window `hwnd` is shown; `fills` says whether it fills its
    /// display.
    fn shape_of(hwnd: HWND, fills: bool) -> Shape {
        // SAFETY: both take any handle.
        let (minimized, maximized) =
            unsafe { (IsIconic(hwnd).as_bool(), IsZoomed(hwnd).as_bool()) };
        if minimized {
            Shape::Minimized
        } else if is_dragged(hwnd) {
            Shape::Dragged
        } else if maximized {
            Shape::Maximized
        } else if fills {
            Shape::FullScreen
        } else if is_arranged(hwnd) {
            Shape::Arranged
        } else {
            Shape::Normal
        }
    }

    /// Whether the user is moving or sizing the window `hwnd` now.
    fn is_dragged(hwnd: HWND) -> bool {
        // SAFETY: a window that is gone gives the thread 0.
        let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
        thread != 0 && dragged_in(thread) == Some(hwnd)
    }

    /// The window the user is moving or sizing now, on any display: it is the
    /// one in front.
    fn dragged() -> Option<WindowId> {
        const IN_FRONT: u32 = 0;
        dragged_in(IN_FRONT).map(|hwnd| WindowId {
            hwnd: hwnd.0 as isize,
            pid: pid_of(hwnd),
        })
    }

    /// The window of `thread` that is being moved or sized; with 0, of the
    /// thread of the window in front.
    fn dragged_in(thread: u32) -> Option<HWND> {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid GUITHREADINFO with its size set.
        unsafe { GetGUIThreadInfo(thread, &mut info) }.ok()?;
        info.flags
            .contains(GUI_INMOVESIZE)
            .then_some(info.hwndMoveSize)
    }

    /// Whether the user is moving or sizing the window `hwnd` with the mouse: until they
    /// let go of it Windows puts it where the mouse says, whatever another gives it.
    pub fn is_held(hwnd: isize) -> bool {
        is_dragged(HWND(hwnd as *mut _))
    }

    /// Whether the window `hwnd` is snapped to a side of its display. Windows
    /// has the question since the version 1903 of Windows 10, and in no
    /// library to link with: before it, none is.
    fn is_arranged(hwnd: HWND) -> bool {
        type IsWindowArranged = unsafe extern "system" fn(HWND) -> BOOL;
        static ASK: OnceLock<Option<IsWindowArranged>> = OnceLock::new();
        let ask = ASK.get_or_init(|| {
            // SAFETY: both names are constants, and `user32.dll` is loaded for
            // as long as the process lasts.
            let found = unsafe {
                GetProcAddress(
                    GetModuleHandleW(w!("user32.dll")).ok()?,
                    s!("IsWindowArranged"),
                )
            }?;
            // SAFETY: it is how Windows documents this function.
            Some(unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, IsWindowArranged>(found)
            })
        });
        // SAFETY: any handle is accepted.
        ask.is_some_and(|ask| unsafe { ask(hwnd) }.as_bool())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::cell::{Cell, RefCell};
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Child, Command, Stdio};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{mpsc, MutexGuard, Once};
        use std::time::{Duration, Instant};

        use windows::core::{w, PCWSTR};
        use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentThread;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
            KEYEVENTF_KEYUP, VIRTUAL_KEY,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
            GetForegroundWindow, GetWindowPlacement, GetWindowRect, IsWindowVisible, IsZoomed,
            PeekMessageW, RegisterClassW, SetForegroundWindow, SetWindowPlacement, SetWindowPos,
            ShowWindowAsync, SystemParametersInfoW, MSG, PM_REMOVE, SHOW_WINDOW_CMD,
            SPI_GETFOREGROUNDLOCKTIMEOUT, SPI_SETFOREGROUNDLOCKTIMEOUT, SWP_NOACTIVATE, SWP_NOSIZE,
            SWP_NOZORDER, SW_RESTORE, SW_SHOWMAXIMIZED, SW_SHOWNA, SW_SHOWNOACTIVATE, WA_ACTIVE,
            WA_CLICKACTIVE, WINDOWPLACEMENT, WINDOWPLACEMENT_FLAGS, WINDOWPOS, WINDOW_EX_STYLE,
            WINDOW_STYLE, WM_ACTIVATE, WM_WINDOWPOSCHANGING, WNDCLASSW, WPF_ASYNCWINDOWPLACEMENT,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
        };

        use crate::front_app::{alone, pid_of};
        use crate::window_guard::QUIET;

        /// How often the guard looks.
        const EVERY: Duration = Duration::from_millis(250);

        /// Two displays made up on the one of the computer of the tests: the
        /// panel's above, and the main one below.
        const PANEL: Rect = rect(0, 0, 1024, 300);
        const MAIN: Rect = rect(0, 300, 1024, 768);

        const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
            Rect {
                left,
                top,
                right,
                bottom,
            }
        }

        fn two_displays() -> Vec<Display> {
            [(PANEL, false), (MAIN, true)]
                .map(|(rect, primary)| Display {
                    rect,
                    work: rect,
                    primary,
                    dpi: 96,
                })
                .to_vec()
        }

        thread_local! {
            /// How many times a window of this thread, of those
            /// [`OwnWindow::watched`] opens, was activated.
            static ACTIVATED: Cell<usize> = const { Cell::new(0) };
            /// How many times one was asked to be somewhere.
            static PLACED: Cell<usize> = const { Cell::new(0) };
            /// How many of the next sizes it is given it does not take, as
            /// one that has yet to learn of its new scale: it stays 300 wide.
            static REFUSES: Cell<usize> = const { Cell::new(0) };
            /// Whether they stay where they are, whatever they are asked.
            static STAYS: Cell<bool> = const { Cell::new(false) };
            /// What happens as the next one is asked to be somewhere else.
            static AS_IT_GOES: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
        }

        unsafe extern "system" fn window_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_ACTIVATE => {
                    let state = (wparam.0 & 0xFFFF) as u32;
                    if state == WA_ACTIVE || state == WA_CLICKACTIVE {
                        ACTIVATED.set(ACTIVATED.get() + 1);
                    }
                }
                WM_WINDOWPOSCHANGING => {
                    PLACED.set(PLACED.get() + 1);
                    // SAFETY: with this message Windows lends a WINDOWPOS, to
                    // be changed, for as long as it lasts.
                    let place = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
                    if !place.flags.contains(SWP_NOMOVE) {
                        if let Some(happens) = AS_IT_GOES.take() {
                            happens();
                        }
                    }
                    if REFUSES.get() > 0 && !place.flags.contains(SWP_NOSIZE) {
                        REFUSES.set(REFUSES.get() - 1);
                        place.cx = 300;
                    }
                    if STAYS.get() {
                        place.flags |= SWP_NOMOVE | SWP_NOSIZE;
                    }
                }
                _ => {}
            }
            // SAFETY: the arguments are the ones the system passed in.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        /// A window of this process, on the thread that opens it, which is
        /// the one that has to close it.
        struct OwnWindow(HWND);

        impl OwnWindow {
            /// A common one, that can be activated, with a title and a border:
            /// what happens to it is written down.
            fn watched(at: Rect) -> Self {
                const CLASS: PCWSTR = w!("PlinthGuardTest");
                static REGISTERED: Once = Once::new();
                REGISTERED.call_once(|| {
                    // SAFETY: a null name asks for the module of the running executable.
                    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) };
                    let class = WNDCLASSW {
                        lpfnWndProc: Some(window_proc),
                        hInstance: instance.expect("the module").into(),
                        lpszClassName: CLASS,
                        ..Default::default()
                    };
                    // SAFETY: `class` is fully initialised and its strings are static.
                    assert_ne!(unsafe { RegisterClassW(&class) }, 0, "the class registers");
                });
                Self::open(CLASS, WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE::default(), at)
            }

            /// The panel, over the whole of its display.
            fn panel() -> Self {
                Self::panel_at(PANEL)
            }

            fn panel_at(at: Rect) -> Self {
                Self::open(
                    w!("STATIC"),
                    WS_POPUP,
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    at,
                )
            }

            fn open(
                class_name: PCWSTR,
                style: WINDOW_STYLE,
                ex_style: WINDOW_EX_STYLE,
                at: Rect,
            ) -> Self {
                // SAFETY: the class is one of Windows or registered above, the
                // strings are constants, and the window is top-level.
                let window = unsafe {
                    CreateWindowExW(
                        ex_style,
                        class_name,
                        w!("A window of this test"),
                        style | WS_VISIBLE,
                        at.left,
                        at.top,
                        at.right - at.left,
                        at.bottom - at.top,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                Self(window.expect("the window opens"))
            }

            fn id(&self) -> isize {
                self.0 .0 as isize
            }
        }

        impl Drop for OwnWindow {
            fn drop(&mut self) {
                // SAFETY: the window is ours, made on this thread.
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }

        fn rect_of(window: isize) -> Rect {
            let mut found = RECT::default();
            // SAFETY: `found` is ours; a window that is gone makes it fail.
            unsafe { GetWindowRect(HWND(window as *mut _), &mut found) }.expect("it has a place");
            rect(found.left, found.top, found.right, found.bottom)
        }

        /// Answers what Windows asks of the windows of this thread, until
        /// `done` or for `limit`. Gives whether it was done.
        fn attend(limit: Duration, done: impl Fn() -> bool) -> bool {
            let end = Instant::now() + limit;
            loop {
                let mut msg = MSG::default();
                // SAFETY: `msg` is ours, and the messages are of this thread.
                while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                    // SAFETY: the message just taken.
                    unsafe { DispatchMessageW(&msg) };
                }
                if done() {
                    return true;
                }
                if Instant::now() > end {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        #[test]
        fn the_displays_of_the_computer_have_one_main_with_its_work_area_and_scale() {
            let displays = displays();
            assert_eq!(displays.iter().filter(|display| display.primary).count(), 1);
            for Display {
                rect, work, dpi, ..
            } in displays
            {
                assert!(rect.left < rect.right && rect.top < rect.bottom, "{rect:?}");
                assert!(
                    work.left >= rect.left && work.right <= rect.right,
                    "{work:?}"
                );
                assert!(
                    work.top >= rect.top && work.bottom <= rect.bottom,
                    "{work:?}"
                );
                assert!(work.left < work.right && work.top < work.bottom, "{work:?}");
                assert!(dpi >= 96, "{dpi}");
            }
        }

        fn in_front() -> isize {
            // SAFETY: it takes nothing; no window in front is a null one.
            unsafe { GetForegroundWindow() }.0 as isize
        }

        /// Presses a key that is nobody's: the window in front gets it.
        fn press() {
            let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0xE8),
                        dwFlags: flags,
                        ..Default::default()
                    },
                },
            };
            let keys = [key(KEYBD_EVENT_FLAGS::default()), key(KEYEVENTF_KEYUP)];
            // SAFETY: the two are valid keyboard INPUTs, and their size is told.
            let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
            assert_eq!(sent, 2, "Windows takes the key");
        }

        /// Brings `window` to the front. Windows only lets whoever pressed
        /// something last do it.
        fn to_front(window: isize) {
            let end = Instant::now() + Duration::from_secs(10);
            while in_front() != window {
                assert!(Instant::now() < end, "it did not come to the front");
                press();
                // SAFETY: any handle is accepted.
                let _ = unsafe { SetForegroundWindow(HWND(window as *mut _)) };
                attend(Duration::from_millis(100), || in_front() == window);
            }
        }

        /// The window is behind another one of its own thread, which is in
        /// front: Windows is free to activate it.
        #[test]
        fn moving_a_window_does_not_activate_it() {
            let _alone = alone();
            let window = OwnWindow::watched(rect(100, 20, 500, 220));
            let other = OwnWindow::watched(rect(600, 20, 1000, 220));
            to_front(other.id());
            attend(Duration::from_millis(200), || false);
            ACTIVATED.set(0);

            let to = rect(100, 320, 500, 520);
            place(window.id(), to);

            assert!(
                attend(Duration::from_secs(5), || rect_of(window.id()) == to),
                "it is at {:?}",
                rect_of(window.id())
            );
            // The activation would come with the move or right after it.
            attend(Duration::from_millis(200), || false);
            assert_eq!(ACTIVATED.get(), 0, "it was activated");
            assert_eq!(in_front(), other.id());

            // The same move without SWP_NOACTIVATE does activate it: the test
            // would have seen it.
            // SAFETY: it takes only values, and the window is ours.
            unsafe { SetWindowPos(window.0, None, 100, 330, 400, 200, SWP_NOZORDER) }
                .expect("it can be moved");
            assert!(
                attend(Duration::from_secs(2), || ACTIVATED.get() > 0),
                "a move that activates is not seen"
            );
        }

        /// A window that hangs is asked to move and nobody waits for it: were
        /// it waited for, a single one would stop the looks at all the others.
        #[test]
        fn a_window_that_does_not_answer_does_not_stop_the_look() {
            let _alone = alone();
            let to = rect(100, 320, 500, 520);
            let (opened, window) = mpsc::channel();
            let (answer, wait) = mpsc::channel::<()>();
            let hung = std::thread::spawn(move || {
                let window = OwnWindow::watched(rect(100, 20, 500, 220));
                opened.send(window.id()).expect("the test waits for it");
                // It attends to nothing until it is told.
                let _ = wait.recv();
                attend(Duration::from_secs(5), || rect_of(window.id()) == to);
                rect_of(window.id())
            });
            let window = window.recv().expect("the window opens");

            let (done, moved) = mpsc::channel();
            std::thread::spawn(move || {
                let start = Instant::now();
                place(window, to);
                let _ = done.send(start.elapsed());
            });
            let took = moved.recv_timeout(Duration::from_secs(2));

            // Whatever happened, the thread of the window ends.
            let _ = answer.send(());
            let at = hung.join().expect("the window attends again");
            let took = took.expect("nobody waits for a window that hangs");
            assert!(took < EVERY, "asking took {took:?}, more than a look has");
            assert_eq!(at, to, "it goes where it was asked once it answers");
        }

        /// A guard on a panel over [`PANEL`], off again when it goes: its
        /// thread lasts as long as the process.
        struct Guarded {
            enabled: Arc<AtomicBool>,
            pause: Arc<Pause>,
            _guard: WindowsWindowGuard,
            _panel: OwnWindow,
            _alone: MutexGuard<'static, ()>,
        }

        impl Guarded {
            fn start(displays: Box<dyn Fn() -> Vec<Display> + Send>) -> Self {
                Self::noting(displays, None)
            }

            fn noting(displays: Box<dyn Fn() -> Vec<Display> + Send>, note: Note) -> Self {
                let alone = alone();
                let panel = OwnWindow::panel();
                let enabled = Arc::new(AtomicBool::new(true));
                let pause = Arc::new(Pause::default());
                let guard = WindowsWindowGuard::start(
                    Arc::new(AtomicIsize::new(panel.id())),
                    Arc::clone(&enabled),
                    displays,
                    Arc::clone(&pause),
                    note,
                );
                Self {
                    enabled,
                    pause,
                    _guard: guard,
                    _panel: panel,
                    _alone: alone,
                }
            }
        }

        impl Drop for Guarded {
            fn drop(&mut self) {
                self.enabled.store(false, Ordering::Relaxed);
            }
        }

        /// A Character Map, closed when it goes.
        struct Charmap(Child);

        impl Charmap {
            /// It, and its window once it is there.
            fn open() -> (Self, isize) {
                let charmap = Self(Command::new("charmap.exe").spawn().expect("charmap opens"));
                let end = Instant::now() + Duration::from_secs(20);
                loop {
                    if let Some(window) = window_of(charmap.0.id()) {
                        return (charmap, window);
                    }
                    assert!(Instant::now() < end, "charmap never came up");
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }

        impl Drop for Charmap {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        /// The window in view of the process `pid`, if it has one yet.
        fn window_of(pid: u32) -> Option<isize> {
            let mut last = None;
            // SAFETY: null names ask for any window, and each call goes on from the last.
            while let Ok(window) =
                unsafe { FindWindowExW(None, last, PCWSTR::null(), PCWSTR::null()) }
            {
                // SAFETY: it only reads the state of `window`.
                if pid_of(window) == pid && unsafe { IsWindowVisible(window) }.as_bool() {
                    return Some(window.0 as isize);
                }
                last = Some(window);
            }
            None
        }

        /// Puts the window of another program at `at`, as the user would.
        fn put(window: isize, at: Rect) {
            // SAFETY: it takes only values; a window that is gone makes it fail.
            unsafe {
                SetWindowPos(
                    HWND(window as *mut _),
                    None,
                    at.left,
                    at.top,
                    at.right - at.left,
                    at.bottom - at.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            }
            .expect("the window can be put there");
        }

        /// While the displays are never the ones of the look before, nothing
        /// is moved; once they stay, the window goes as far from the corner
        /// of the main one as it was from that of the panel's.
        #[test]
        fn displays_that_changed_since_the_last_look_move_nothing() {
            let steady = Arc::new(AtomicBool::new(false));
            let guarded = Guarded::start(Box::new({
                let steady = Arc::clone(&steady);
                let asked = AtomicIsize::new(0);
                move || {
                    let mut displays = two_displays();
                    if !steady.load(Ordering::SeqCst) {
                        // Another width of the main one each time it is asked.
                        let narrower = asked.fetch_add(1, Ordering::SeqCst) as i32 % 100;
                        displays[1].rect.right -= 1 + narrower;
                        displays[1].work.right -= 1 + narrower;
                    }
                    displays
                }
            }));
            let (_charmap, window) = Charmap::open();
            let on_panel = rect(100, 20, 500, 220);
            put(window, on_panel);

            attend(Duration::from_secs(3), || false);
            assert_eq!(rect_of(window), on_panel, "it was moved meanwhile");

            steady.store(true, Ordering::SeqCst);
            let to = rect(100, 320, 500, 520);
            // After a change of displays it takes a moment more.
            attend(Duration::from_secs(5), || rect_of(window) == to);
            assert_eq!(rect_of(window), to);
            drop(guarded);
        }

        /// A guard whose looks are taken one by one, on `window`, which is of
        /// this process and is told to be of an application.
        struct ByHand {
            watch: Watch,
            window: WindowId,
            _panel: OwnWindow,
        }

        impl ByHand {
            /// With the panel over the whole of the first of `displays`.
            fn new(window: isize, displays: Box<dyn Fn() -> Vec<Display> + Send>) -> Self {
                let panel = OwnWindow::panel_at(displays()[0].rect);
                let watch = Watch::new(
                    Arc::new(AtomicIsize::new(panel.id())),
                    Arc::new(AtomicBool::new(true)),
                    displays,
                    Arc::new(Pause::default()),
                );
                assert!(watch.scene_now().is_some(), "there is a panel to guard");
                Self {
                    watch,
                    window: WindowId {
                        hwnd: window,
                        pid: std::process::id(),
                    },
                    _panel: panel,
                }
            }

            /// One look, and what it asks of the windows of this thread.
            fn look(&mut self) {
                // One that is off the panel is forgotten.
                self.watch.apps.insert(self.window, true);
                self.watch.look();
                attend(Duration::from_millis(20), || false);
            }

            /// Looks until the window goes from where it is, for `limit`.
            /// Gives when it was seen gone.
            fn leaves(&mut self, limit: Duration) -> Option<Instant> {
                let (end, from) = (Instant::now() + limit, rect_of(self.window.hwnd));
                while Instant::now() < end {
                    self.look();
                    if rect_of(self.window.hwnd) != from {
                        return Some(Instant::now());
                    }
                }
                None
            }

            /// It leaves for `to` once [`QUIET`] has gone by since `since`,
            /// and not before.
            fn expect_leaves_after_the_quiet(&mut self, since: Instant, to: Rect, what: &str) {
                let left = self.leaves(QUIET + Duration::from_secs(1));
                let took = left.map(|at| at.duration_since(since));
                let took = took.unwrap_or_else(|| panic!("{what}: it stays"));
                assert!(took >= QUIET, "{what}: it left after {took:?}");
                assert_eq!(rect_of(self.window.hwnd), to, "{what}");
            }
        }

        /// The panel in a window of 400×200, on a display that is not the
        /// main one: there is nothing to guard.
        #[test]
        fn a_panel_in_a_window_guards_nothing() {
            let _alone = alone();
            let guards = |panel: Rect| {
                let panel = OwnWindow::panel_at(panel);
                Watch::new(
                    Arc::new(AtomicIsize::new(panel.id())),
                    Arc::new(AtomicBool::new(true)),
                    Box::new(two_displays),
                    Arc::new(Pause::default()),
                )
                .scene_now()
                .is_some()
            };
            assert!(!guards(rect(100, 20, 500, 220)));
            // A row short of its display, and the whole of it.
            assert!(!guards(rect(0, 0, 1024, 299)));
            assert!(guards(PANEL));
        }

        /// The displays with the main one `narrower` pixels less wide.
        fn narrowed(narrower: i32) -> Vec<Display> {
            let mut displays = two_displays();
            displays[1].rect.right -= narrower;
            displays[1].work.right -= narrower;
            displays
        }

        /// Where the windows of these tests are put on the panel, and where
        /// they arrive.
        const ON_PANEL: Rect = rect(100, 20, 500, 220);
        const ARRIVED: Rect = rect(100, 320, 500, 520);

        /// The displays change after a look and stay so, and nobody tells:
        /// what was seen before does not count, and they are waited for.
        #[test]
        fn a_new_list_of_displays_waits_without_being_told() {
            let _alone = alone();
            let window = OwnWindow::watched(ON_PANEL);
            let changed = Arc::new(AtomicBool::new(false));
            let mut guard = ByHand::new(
                window.id(),
                Box::new({
                    let changed = Arc::clone(&changed);
                    move || narrowed(changed.load(Ordering::SeqCst).into())
                }),
            );

            guard.look();
            let since = Instant::now();
            changed.store(true, Ordering::SeqCst);
            guard.expect_leaves_after_the_quiet(since, ARRIVED, "another main display");

            // The list it goes on with is no new one: nothing to wait for.
            put(window.id(), ON_PANEL);
            guard.look();
            guard.look();
            assert_eq!(rect_of(window.id()), ARRIVED, "the same list");
        }

        /// They changed while the setting was off, and that is long past: a
        /// window leaves as soon as it is on.
        #[test]
        fn displays_that_changed_with_the_setting_off_are_not_waited_for() {
            let _alone = alone();
            let window = OwnWindow::watched(ON_PANEL);
            let changed = Arc::new(AtomicBool::new(false));
            let mut guard = ByHand::new(
                window.id(),
                Box::new({
                    let changed = Arc::clone(&changed);
                    move || narrowed(changed.load(Ordering::SeqCst).into())
                }),
            );

            guard.look();
            guard.watch.enabled.store(false, Ordering::SeqCst);
            guard.look();
            changed.store(true, Ordering::SeqCst);
            guard.look();
            assert_eq!(rect_of(window.id()), ON_PANEL, "the setting is off");
            guard.watch.enabled.store(true, Ordering::SeqCst);
            guard.look();
            guard.look();
            assert_eq!(rect_of(window.id()), ARRIVED);
        }

        /// The display of the panel is left alone, and so it is the main one:
        /// nothing is moved, however long. The other comes back, with the very
        /// list there was before: it is waited for too.
        #[test]
        fn the_only_display_moves_nothing() {
            let _alone = alone();
            let window = OwnWindow::watched(ON_PANEL);
            let only = Arc::new(AtomicBool::new(false));
            let mut guard = ByHand::new(
                window.id(),
                Box::new({
                    let only = Arc::clone(&only);
                    move || {
                        let mut displays = two_displays();
                        if only.load(Ordering::SeqCst) {
                            displays.truncate(1);
                            displays[0].primary = true;
                        }
                        displays
                    }
                }),
            );

            guard.look();
            only.store(true, Ordering::SeqCst);
            let left = guard.leaves(QUIET + Duration::from_secs(1));
            assert!(left.is_none(), "it left the only display");

            let since = Instant::now();
            only.store(false, Ordering::SeqCst);
            guard.expect_leaves_after_the_quiet(since, ARRIVED, "the other is back");
        }

        /// What `Pause` is told reaches the looks: a window on the panel stays
        /// while it lasts, and one that Windows takes back is not touched.
        #[test]
        fn a_pause_leaves_the_windows_where_they_are() {
            type Tell = fn(&Pause, bool, Instant);
            let _alone = alone();
            let causes: [(&str, Tell); 3] = [
                ("the displays changed", |pause, begins, now| {
                    if begins {
                        pause.changed(now);
                    }
                }),
                ("the displays were off", Pause::displays_off),
                ("the session was locked", Pause::locked),
            ];
            for (what, tell) in causes {
                let window = OwnWindow::watched(ON_PANEL);
                let other = OwnWindow::watched(rect(520, 20, 920, 220));
                let mut guard = ByHand::new(window.id(), Box::new(two_displays));
                let pause = Arc::clone(&guard.watch.pause);
                guard.watch.apps.insert(own(&other), true);
                // Seen once: the next look would move both.
                guard.look();
                attend(Duration::from_millis(50), || false);
                PLACED.set(0);

                let mut since = Instant::now();
                tell(&pause, true, since);
                for _ in 0..10 {
                    guard.look();
                }
                assert_eq!(PLACED.get(), 0, "{what}: they are asked nothing");
                let taken_back = rect(520, 400, 920, 600);
                put(other.id(), taken_back);
                if what != "the displays changed" {
                    since = Instant::now();
                    tell(&pause, false, since);
                }
                guard.expect_leaves_after_the_quiet(since, ARRIVED, what);
                assert_eq!(rect_of(other.id()), taken_back, "{what}: it was back");
            }
        }

        /// The window, as the guard knows it.
        fn own(window: &OwnWindow) -> WindowId {
            WindowId {
                hwnd: window.id(),
                pid: std::process::id(),
            }
        }

        /// Two windows are to be moved at the same look, and as the first goes
        /// something happens: the second stays.
        #[test]
        fn what_happens_between_two_moves_stops_the_second() {
            type Happens = fn(&Pause, &AtomicBool);
            let _alone = alone();
            let causes: [(&str, Happens, usize); 5] = [
                ("nothing", |_, _| {}, 2),
                (
                    "the setting is off",
                    |_, enabled| enabled.store(false, Ordering::SeqCst),
                    1,
                ),
                (
                    "the displays change",
                    |pause, _| pause.changed(Instant::now()),
                    1,
                ),
                (
                    "the displays go off",
                    |pause, _| pause.displays_off(true, Instant::now()),
                    1,
                ),
                (
                    "the session is locked",
                    |pause, _| pause.locked(true, Instant::now()),
                    1,
                ),
            ];
            for (what, happens, expected) in causes {
                let places = [ON_PANEL, rect(520, 20, 920, 220)];
                let windows = places.map(OwnWindow::watched);
                let mut guard = ByHand::new(windows[0].id(), Box::new(two_displays));
                guard.watch.apps.insert(own(&windows[1]), true);
                guard.look();
                attend(Duration::from_millis(50), || false);

                let pause = Arc::clone(&guard.watch.pause);
                let enabled = Arc::clone(&guard.watch.enabled);
                // Not in the window procedure if it fails: a panic cannot
                // leave it.
                let failed = Arc::new(AtomicBool::new(false));
                AS_IT_GOES.set(Some(Box::new({
                    let failed = Arc::clone(&failed);
                    move || {
                        let run = std::panic::AssertUnwindSafe(|| happens(&pause, &enabled));
                        failed.store(std::panic::catch_unwind(run).is_err(), Ordering::SeqCst);
                    }
                })));
                guard.look();

                assert!(AS_IT_GOES.take().is_none(), "{what}: none was moved");
                assert!(!failed.load(Ordering::SeqCst), "{what}: it cannot be told");
                let moved = windows.iter().zip(places);
                let moved = moved.filter(|(window, at)| rect_of(window.id()) != *at);
                assert_eq!(moved.count(), expected, "{what}");
            }
        }

        /// It left with another size, and is to be placed once more at the next
        /// look: that waits too.
        #[test]
        fn a_window_is_not_placed_once_more_in_a_pause() {
            let _alone = alone();
            let window = OwnWindow::watched(ON_PANEL);
            let mut guard = ByHand::new(window.id(), Box::new(two_displays));
            attend(Duration::from_millis(100), || false);
            PLACED.set(0);
            REFUSES.set(1);
            guard.look();
            guard.look();
            REFUSES.set(0);
            assert_eq!(rect_of(window.id()), rect(100, 320, 400, 520));
            assert_eq!(PLACED.get(), 1);

            guard.watch.pause.changed(Instant::now());
            for _ in 0..10 {
                guard.look();
            }
            assert_eq!(PLACED.get(), 1, "it was asked again");
        }

        /// The displays change in the middle of the look that would move the
        /// window: it asks for them, and again before moving each one.
        #[test]
        fn displays_that_change_during_a_look_stop_it() {
            let _alone = alone();
            let on_panel = rect(100, 20, 500, 220);
            let window = OwnWindow::watched(on_panel);
            // How many more times they are the ones of before.
            let left = Arc::new(AtomicUsize::new(usize::MAX));
            let mut guard = ByHand::new(
                window.id(),
                Box::new({
                    let left = Arc::clone(&left);
                    move || {
                        let before = left
                            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
                        narrowed(before.is_err().into())
                    }
                }),
            );

            guard.look();
            let since = Instant::now();
            left.store(1, Ordering::SeqCst);
            guard.look();
            assert_eq!(left.load(Ordering::SeqCst), 0, "it asked for them");
            assert_eq!(rect_of(window.id()), on_panel, "it was moved all the same");
            // The new ones are waited for, as in the test above.
            guard.expect_leaves_after_the_quiet(since, ARRIVED, "the new displays");
        }

        /// It does not go, as nobody answers for it: what it was asked is
        /// counted once it does.
        #[test]
        fn a_window_that_hangs_is_tried_three_times() {
            let _alone = alone();
            let (opened, window) = mpsc::channel();
            let (answer, wait) = mpsc::channel::<()>();
            let hung = std::thread::spawn(move || {
                let window = OwnWindow::watched(rect(100, 20, 500, 220));
                attend(Duration::from_millis(200), || false);
                PLACED.set(0);
                opened.send(window.id()).expect("the test waits for it");
                let _ = wait.recv();
                attend(Duration::from_secs(1), || false);
                PLACED.get()
            });
            let mut guard = ByHand::new(
                window.recv().expect("the window opens"),
                Box::new(two_displays),
            );
            // Far less than Windows takes to give one that hangs for lost.
            for _ in 0..20 {
                guard.look();
            }
            let _ = answer.send(());
            assert_eq!(hung.join().expect("the window attends again"), 3);
        }

        /// With a game that has the display nothing is asked of a window on
        /// the panel, and it keeps the tries it had left.
        #[test]
        fn a_game_with_the_display_stops_the_looks() {
            let _alone = alone();
            let window = OwnWindow::watched(rect(100, 20, 500, 220));
            let playing = Arc::new(AtomicBool::new(true));
            let mut guard = ByHand::new(window.id(), Box::new(two_displays));
            guard.watch.game = Box::new({
                let playing = Arc::clone(&playing);
                move || playing.load(Ordering::SeqCst)
            });
            attend(Duration::from_millis(100), || false);
            PLACED.set(0);
            STAYS.set(true);
            let mut asked_after = |plays: bool, looks: usize| {
                playing.store(plays, Ordering::SeqCst);
                for _ in 0..looks {
                    guard.look();
                }
                PLACED.get()
            };

            assert_eq!(asked_after(true, 10), 0, "it plays from the start");
            assert_eq!(asked_after(false, 2), 1, "it does not play");
            assert_eq!(asked_after(true, 10), 1, "it plays again");
            assert_eq!(asked_after(false, 10), 3, "the two tries left");
            STAYS.set(false);
        }

        /// A window that comes to another scale may end with a size of its
        /// own: it is put in its place once more, at the next look, and no
        /// more than that.
        #[test]
        fn a_window_that_did_not_take_its_size_is_placed_once_more() {
            let _alone = alone();
            let to = rect(100, 320, 500, 520);
            let narrow = rect(100, 320, 400, 520);
            for (refuses, placed, ends) in [(0, 1, to), (1, 2, to), (usize::MAX, 2, narrow)] {
                let window = OwnWindow::watched(rect(100, 20, 500, 220));
                let mut guard = ByHand::new(window.id(), Box::new(two_displays));
                attend(Duration::from_millis(100), || false);
                PLACED.set(0);
                REFUSES.set(refuses);
                for _ in 0..10 {
                    guard.look();
                }
                REFUSES.set(0);
                assert_eq!(rect_of(window.id()), ends, "it refuses {refuses}");
                assert_eq!(PLACED.get(), placed, "it refuses {refuses}");
            }
        }

        /// The one in front: it stays maximized, and restored it is on the
        /// main display. The computer has one display, so where it is while
        /// maximized says nothing.
        #[test]
        fn a_maximized_window_is_restored_on_the_main_display() {
            let _alone = alone();
            // The panel has most of the display, or a maximized window would
            // not be on it.
            let halves = || {
                let mut displays = two_displays();
                for (display, at) in displays
                    .iter_mut()
                    .zip([rect(0, 0, 1024, 500), rect(0, 500, 1024, 768)])
                {
                    (display.rect, display.work) = (at, at);
                }
                displays
            };
            let window = OwnWindow::watched(rect(100, 20, 500, 220));
            let mut guard = ByHand::new(window.id(), Box::new(halves));
            // SAFETY: any handle is accepted, here and below.
            let _ = unsafe { ShowWindowAsync(window.0, SW_SHOWMAXIMIZED) };
            to_front(window.id());
            assert!(is_maximized(window.id()));

            for _ in 0..10 {
                guard.look();
            }

            // With one display it is still on the panel once it is maximized, and
            // it is shown each of its three times: until the last one ends, it
            // would be maximized again after it is restored.
            let shown = || {
                let mut showing = guard.watch.showing.iter();
                showing.all(|(_, thread)| thread.is_finished())
            };
            assert!(attend(Duration::from_secs(5), shown), "it is being shown");
            assert!(is_maximized(window.id()), "it is still maximized");
            assert_eq!(in_front(), window.id(), "and still in front");
            // SAFETY: as above.
            let _ = unsafe { ShowWindowAsync(window.0, SW_RESTORE) };
            attend(Duration::from_millis(500), || false);
            assert_eq!(rect_of(window.id()), rect(100, 520, 500, 720));
        }

        /// One of another program, behind the one in front, which is of the
        /// process of the guard: Windows would let it choose another. It
        /// arrives maximized, and neither takes the focus nor comes over it.
        #[test]
        fn a_maximized_window_behind_another_stays_behind_it() {
            let _alone = alone();
            let halves = || {
                let mut displays = two_displays();
                for (display, at) in displays
                    .iter_mut()
                    .zip([rect(0, 0, 1024, 500), rect(0, 500, 1024, 768)])
                {
                    (display.rect, display.work) = (at, at);
                }
                displays
            };
            let speaker = Speaker::open();
            let window = speaker.window;
            let front = OwnWindow::watched(rect(600, 520, 1000, 720));
            let _lock = FrontLock::common(front.id());
            // Maximized from behind it would be active for its own program and
            // for nobody else, and nothing would be heard as it comes to the
            // front.
            to_front(window);
            let mut guard = ByHand::new(window, Box::new(halves));
            guard.window.pid = pid_of(HWND(window as *mut _));
            // SAFETY: any handle is accepted.
            let _ = unsafe { ShowWindowAsync(HWND(window as *mut _), SW_SHOWMAXIMIZED) };
            assert!(attend(Duration::from_secs(5), || is_maximized(window)));
            to_front(front.id());
            attend(Duration::from_millis(500), || false);
            speaker.activations();
            to_front(window);
            attend(Duration::from_millis(500), || false);
            assert_ne!(speaker.activations(), 0, "its activation is not heard");
            to_front(front.id());
            press();
            attend(Duration::from_millis(500), || false);
            speaker.activations();
            assert!(is_over(front.id(), window), "it begins behind");

            for _ in 0..10 {
                guard.look();
            }

            attend(Duration::from_millis(500), || false);
            assert_eq!(speaker.activations(), 0, "it was activated");
            assert_eq!(in_front(), front.id());
            assert!(is_over(front.id(), window), "it came over the other");
            assert!(is_maximized(window), "it is still maximized");
            let RECT {
                left,
                top,
                right,
                bottom,
            } = placement_of(window).rcNormalPosition;
            assert_eq!(rect(left, top, right, bottom), rect(100, 520, 500, 720));
        }

        /// Two displays with most of the computer for the panel: a maximized
        /// window is on it.
        fn halves() -> Vec<Display> {
            let mut displays = two_displays();
            for (display, at) in displays
                .iter_mut()
                .zip([rect(0, 0, 1024, 500), rect(0, 500, 1024, 768)])
            {
                (display.rect, display.work) = (at, at);
            }
            displays
        }

        /// The normal place of a window at [`ON_PANEL`] once it is on the main
        /// one of [`halves`].
        const ARRIVED_BELOW: Rect = rect(100, 520, 500, 720);

        /// A maximized window of another thread that attends to nothing.
        struct Hung {
            id: isize,
            answer: mpsc::Sender<()>,
            thread: JoinHandle<(usize, bool, Rect)>,
        }

        impl Hung {
            /// One behind `front`, of this thread, which comes to the front.
            fn behind(front: &OwnWindow) -> Self {
                let (opened, window) = mpsc::channel();
                let (answer, wait) = mpsc::channel::<()>();
                let thread = std::thread::spawn(move || {
                    let window = OwnWindow::watched(ON_PANEL);
                    // SAFETY: any handle is accepted.
                    let _ = unsafe { ShowWindowAsync(window.0, SW_SHOWMAXIMIZED) };
                    attend(Duration::from_millis(500), || false);
                    opened.send(window.id()).expect("the test waits for it");
                    // Until it is behind: then it attends to nothing.
                    attend(Duration::from_secs(20), || wait.try_recv().is_ok());
                    ACTIVATED.set(0);
                    opened.send(0).expect("the test waits for it");
                    let _ = wait.recv();
                    attend(Duration::from_secs(1), || false);
                    (
                        ACTIVATED.get(),
                        is_maximized(window.id()),
                        rect_from(placement_of(window.id()).rcNormalPosition),
                    )
                });
                let id = window.recv().expect("the window opens");
                to_front(front.id());
                attend(Duration::from_millis(300), || false);
                let _ = answer.send(());
                window.recv().expect("it attends no more");
                Self { id, answer, thread }
            }

            /// It attends again. Gives how many times it was activated since
            /// it did not, whether it is maximized, and its normal place.
            fn attends(self) -> (usize, bool, Rect) {
                let _ = self.answer.send(());
                self.thread.join().expect("the window attends again")
            }
        }

        /// The looks go on and ask it once: it arrives when it answers,
        /// maximized and without being activated.
        #[test]
        fn a_maximized_window_that_hangs_stops_nothing() {
            let _alone = alone();
            let front = OwnWindow::watched(rect(600, 520, 1000, 720));
            let hung = Hung::behind(&front);
            let id = hung.id;

            // The looks are of another thread, so that one that waits for the
            // window is seen.
            let (done, looked) = mpsc::channel();
            std::thread::spawn(move || {
                let mut guard = ByHand::new(id, Box::new(halves));
                let after_each: Vec<_> = (0..5)
                    .map(|_| {
                        guard.look();
                        let watch = &guard.watch;
                        let scene = watch.scene.as_ref();
                        let shape = scene.and_then(|scene| see(HWND(id as *mut _), scene));
                        (
                            watch.showing.len(),
                            watch.asked.len(),
                            shape.map(|seen| seen.shape),
                        )
                    })
                    .collect();
                let _ = done.send(after_each);
            });
            let asked = RefCell::new(None);
            attend(Duration::from_secs(5), || {
                let mut asked = asked.borrow_mut();
                *asked = asked.take().or(looked.try_recv().ok());
                asked.is_some()
            });

            let (activated, maximized, normal) = hung.attends();
            let asked = asked.take();
            let asked = asked.expect("the looks wait for a window that hangs");
            // As soon as Windows takes the order it may be maximized no more.
            note(&format!(
                "hung: being shown, asked to be somewhere, and its shape after each look: {asked:?}"
            ));
            for (index, (showing, placed, _)) in asked.iter().enumerate().skip(1) {
                assert_eq!(*showing, 1, "it is asked once at a time: look {index}");
                assert_eq!(*placed, 0, "and nothing else meanwhile: look {index}");
            }
            assert_eq!(activated, 0, "it was activated");
            assert!(maximized, "it is still maximized");
            assert_eq!(normal, ARRIVED_BELOW);
        }

        /// While a thread shows a window it is asked nothing more, whatever it
        /// looks like by then: a maximized one is a common one halfway.
        #[test]
        fn a_window_being_shown_is_asked_nothing_else() {
            let _alone = alone();
            for maximized in [true, false] {
                let window = OwnWindow::watched(ON_PANEL);
                if maximized {
                    // SAFETY: any handle is accepted.
                    let _ = unsafe { ShowWindowAsync(window.0, SW_SHOWMAXIMIZED) };
                }
                attend(Duration::from_millis(300), || false);
                assert_eq!(is_maximized(window.id()), maximized);
                let mut guard = ByHand::new(window.id(), Box::new(halves));
                let (end, wait) = mpsc::channel::<()>();
                let shows = std::thread::spawn(move || {
                    let _ = wait.recv();
                });
                guard.watch.showing.push((guard.window, shows));

                for look in 0..5 {
                    guard.look();
                    let what = format!("maximized: {maximized}, look {look}");
                    assert_eq!(guard.watch.showing.len(), 1, "shown again: {what}");
                    assert!(guard.watch.asked.is_empty(), "placed: {what}");
                }
                assert_eq!(is_maximized(window.id()), maximized);
                let normal = rect_from(placement_of(window.id()).rcNormalPosition);
                assert_eq!(normal, ON_PANEL, "maximized: {maximized}");
                drop(end);
            }
        }

        /// What happens while the thread that shows a window waits for it.
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum Meanwhile {
            Nothing,
            SettingOff,
            OtherDisplays,
            Game,
            Notice,
        }

        /// The window hangs, and answers once it should not go any more. What
        /// is inside Windows by then cannot be taken back: it may leave the
        /// window on the main display with its normal size. No order comes
        /// after that one, so it is not maximized there.
        #[test]
        fn a_window_that_answers_late_is_asked_nothing_more() {
            let _alone = alone();
            for meanwhile in [
                Meanwhile::Nothing,
                Meanwhile::SettingOff,
                Meanwhile::OtherDisplays,
                Meanwhile::Game,
                Meanwhile::Notice,
            ] {
                let front = OwnWindow::watched(rect(600, 520, 1000, 720));
                let hung = Hung::behind(&front);
                let id = hung.id;
                let (done, happened) = mpsc::channel();
                let (end, ended) = mpsc::channel::<()>();
                let looks = std::thread::spawn(move || {
                    let changed = Arc::new(AtomicBool::new(false));
                    let playing = Arc::new(AtomicBool::new(false));
                    let mut guard = ByHand::new(
                        id,
                        Box::new({
                            let changed = Arc::clone(&changed);
                            move || {
                                let mut displays = halves();
                                let narrower = i32::from(changed.load(Ordering::SeqCst));
                                displays[1].rect.right -= narrower;
                                displays[1].work.right -= narrower;
                                displays
                            }
                        }),
                    );
                    guard.watch.game = Box::new({
                        let playing = Arc::clone(&playing);
                        move || playing.load(Ordering::SeqCst)
                    });
                    guard.look();
                    guard.look();
                    let asked = guard.watch.showing.len();
                    // By now it waits inside Windows.
                    attend(Duration::from_millis(200), || false);
                    match meanwhile {
                        Meanwhile::Nothing => {}
                        Meanwhile::SettingOff => {
                            guard.watch.enabled.store(false, Ordering::SeqCst);
                        }
                        Meanwhile::OtherDisplays => changed.store(true, Ordering::SeqCst),
                        Meanwhile::Game => playing.store(true, Ordering::SeqCst),
                        Meanwhile::Notice => guard.watch.pause.changed(Instant::now()),
                    }
                    guard.look();
                    let _ = done.send(asked);
                    // The panel is there until it is all over.
                    let _ = ended.recv();
                });
                let asked = Cell::new(None);
                attend(Duration::from_secs(5), || {
                    asked.set(asked.get().or(happened.try_recv().ok()));
                    asked.get().is_some()
                });

                let (_, maximized, normal) = hung.attends();
                drop(end);
                let looked = looks.join();
                note(&format!(
                    "late: {meanwhile:?}: maximized {maximized}, its normal place {normal:?}"
                ));
                assert!(looked.is_ok(), "{meanwhile:?}: the looks failed");
                assert_eq!(asked.get(), Some(1), "{meanwhile:?}: it was asked to go");
                let there = (maximized, normal);
                if meanwhile == Meanwhile::Nothing {
                    assert_eq!(there, (true, ARRIVED_BELOW), "it arrives");
                } else {
                    let untouched = (true, ON_PANEL);
                    let only_the_first = (false, ARRIVED_BELOW);
                    assert!(
                        [untouched, only_the_first].contains(&there),
                        "{meanwhile:?}: it was asked more: maximized {maximized}, {normal:?}"
                    );
                }
            }
        }

        /// Whether the window `one` is before `other`, from the front.
        fn is_over(one: isize, other: isize) -> bool {
            let all = windows();
            let place = |window: isize| all.iter().position(|w| w.0 as isize == window);
            place(one).expect("it is there") < place(other).expect("it is there")
        }

        fn is_maximized(window: isize) -> bool {
            // SAFETY: any handle is accepted.
            unsafe { IsZoomed(HWND(window as *mut _)) }.as_bool()
        }

        /// How the window `window` is shown, with its normal place.
        fn placement_of(window: isize) -> WINDOWPLACEMENT {
            let mut placement = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            // SAFETY: `placement` is ours and says its size.
            unsafe { GetWindowPlacement(HWND(window as *mut _), &mut placement) }
                .expect("it has a place");
            placement
        }

        /// Says `text` in the output of the tests, also when they pass: what
        /// `println!` and `eprintln!` say is then kept back.
        fn note(text: &str) {
            let _ = writeln!(std::io::stderr(), "{text}");
        }

        /// The command that runs only the test `name` of these, which is
        /// ignored: as a program of its own.
        fn only(name: &str) -> (std::path::PathBuf, [String; 5]) {
            let (_, module) = module_path!().split_once("::").expect("a crate");
            (
                std::env::current_exe().expect("the tests are a program"),
                [
                    format!("{module}::{name}"),
                    "--exact".into(),
                    "--ignored".into(),
                    "--nocapture".into(),
                    "--test-threads=1".into(),
                ],
            )
        }

        /// Set for [`a_program_that_says_when_it_is_activated`].
        const SPEAKS: &str = "PLINTH_GUARD_TEST_SPEAKS";
        /// Set too for one that stays where it is, whatever it is asked.
        const STAYS_PUT: &str = "PLINTH_GUARD_TEST_STAYS_PUT";
        /// What goes before each thing it says.
        const SAYS: &str = "plinth-says ";

        #[test]
        #[ignore = "it is the other program of `maximizing_elsewhere_does_not_take_the_foreground`"]
        fn a_program_that_says_when_it_is_activated() {
            if std::env::var_os(SPEAKS).is_none() {
                return;
            }
            let say = |text: &str| {
                let mut out = std::io::stdout();
                let _ = writeln!(out, "{SAYS}{text}").and_then(|()| out.flush());
            };
            let window = OwnWindow::watched(rect(100, 20, 500, 220));
            STAYS.set(std::env::var_os(STAYS_PUT).is_some());
            say(&window.id().to_string());
            // Closed by who opened it, or by itself if that one is gone.
            let end = Instant::now() + Duration::from_secs(60);
            while Instant::now() < end {
                if attend(Duration::from_millis(200), || ACTIVATED.get() > 0) {
                    ACTIVATED.set(0);
                    say("activated");
                }
            }
        }

        /// That program, closed when it goes.
        struct Speaker {
            child: Child,
            window: isize,
            said: mpsc::Receiver<String>,
        }

        impl Speaker {
            fn open() -> Self {
                Self::open_with(&[SPEAKS])
            }

            /// One that nobody moves from the panel.
            fn that_stays() -> Self {
                Self::open_with(&[SPEAKS, STAYS_PUT])
            }

            fn open_with(variables: &[&str]) -> Self {
                let (program, args) = only("a_program_that_says_when_it_is_activated");
                let mut child = Command::new(program)
                    .args(args)
                    .envs(variables.iter().map(|variable| (variable, "1")))
                    .stdout(Stdio::piped())
                    .spawn()
                    .expect("the tests open again");
                let lines = BufReader::new(child.stdout.take().expect("its output")).lines();
                let (say, said) = mpsc::channel();
                std::thread::spawn(move || {
                    for line in lines.map_while(Result::ok) {
                        // The name of the test may go before, on the same line.
                        if let Some((_, text)) = line.split_once(SAYS) {
                            let _ = say.send(text.to_string());
                        }
                    }
                });
                let mut speaker = Self {
                    child,
                    window: 0,
                    said,
                };
                let window = speaker.said.recv_timeout(Duration::from_secs(20));
                speaker.window = window
                    .expect("it opens its window")
                    .parse()
                    .expect("a number");
                speaker
            }

            /// How many times it was activated since this was asked last.
            fn activations(&self) -> usize {
                self.said.try_iter().count()
            }
        }

        impl Drop for Speaker {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }

        /// The ways there are to give a maximized window another normal place
        /// and leave it maximized on another display.
        #[derive(Debug, Clone, Copy)]
        enum Order {
            /// `SW_SHOWNOACTIVATE` with the new place, and `SW_SHOWMAXIMIZED`.
            RestoreAndMaximize,
            /// `SW_SHOWNA` with the new place, and `SetWindowPos`.
            KeepAndMove,
            /// The first one, without waiting for the window.
            RestoreAndMaximizeAsync,
        }

        impl Order {
            fn run(self, window: isize, normal: Rect, area: Rect) {
                let hwnd = HWND(window as *mut _);
                let show = |how: SHOW_WINDOW_CMD, flags: WINDOWPLACEMENT_FLAGS| {
                    let placement = WINDOWPLACEMENT {
                        flags,
                        showCmd: how.0 as u32,
                        rcNormalPosition: RECT {
                            left: normal.left,
                            top: normal.top,
                            right: normal.right,
                            bottom: normal.bottom,
                        },
                        ..placement_of(window)
                    };
                    // SAFETY: `placement` is ours and says its size.
                    if let Err(e) = unsafe { SetWindowPlacement(hwnd, &placement) } {
                        note(&format!("maximizing: {self:?}: {how:?} failed: {e}"));
                    }
                };
                match self {
                    Self::RestoreAndMaximize => {
                        show(SW_SHOWNOACTIVATE, WINDOWPLACEMENT_FLAGS::default());
                        show(SW_SHOWMAXIMIZED, WINDOWPLACEMENT_FLAGS::default());
                    }
                    Self::KeepAndMove => {
                        show(SW_SHOWNA, WINDOWPLACEMENT_FLAGS::default());
                        place(window, area);
                    }
                    Self::RestoreAndMaximizeAsync => {
                        show(SW_SHOWNOACTIVATE, WPF_ASYNCWINDOWPLACEMENT);
                        show(SW_SHOWMAXIMIZED, WPF_ASYNCWINDOWPLACEMENT);
                    }
                }
            }
        }

        /// How long Windows keeps another program from the front after a key,
        /// as it comes in Windows, while a test measures who takes it. The
        /// computers of GitHub have the longest there is.
        struct FrontLock {
            before: u32,
            ours: isize,
        }

        impl FrontLock {
            const COMMON_MS: u32 = 200_000;

            /// Windows takes it only from who may choose the window in front:
            /// `ours`, of this process, goes there first.
            fn common(ours: isize) -> Self {
                let before = Self::read();
                to_front(ours);
                Self::write(Self::COMMON_MS);
                note(&format!(
                    "maximizing: Windows keeps the front for {} ms, and before for {before}",
                    Self::read()
                ));
                Self { before, ours }
            }

            fn read() -> u32 {
                let mut lock_ms = 0u32;
                // SAFETY: it writes a number, in ours.
                unsafe {
                    SystemParametersInfoW(
                        SPI_GETFOREGROUNDLOCKTIMEOUT,
                        0,
                        Some((&raw mut lock_ms).cast()),
                        Default::default(),
                    )
                }
                .expect("Windows says it");
                lock_ms
            }

            fn write(lock_ms: u32) {
                // SAFETY: this one takes the number itself in place of the
                // pointer. It is not kept for the next session.
                let written = unsafe {
                    SystemParametersInfoW(
                        SPI_SETFOREGROUNDLOCKTIMEOUT,
                        0,
                        Some(lock_ms as usize as *mut _),
                        Default::default(),
                    )
                };
                if let Err(e) = written {
                    note(&format!("maximizing: {lock_ms} ms were NOT SET: {e}"));
                }
            }
        }

        impl Drop for FrontLock {
            /// It has to be as it was, or the test fails: it lasts as long as
            /// the session of the user.
            fn drop(&mut self) {
                let failed = std::thread::panicking();
                if failed {
                    // Nothing here may fail once more.
                    // SAFETY: any handle is accepted.
                    let _ = unsafe { SetForegroundWindow(HWND(self.ours as *mut _)) };
                } else {
                    to_front(self.ours);
                }
                Self::write(self.before);
                if !failed {
                    assert_eq!(Self::read(), self.before, "how long the front is kept");
                }
            }
        }

        /// What came of an order.
        #[derive(Debug)]
        struct Outcome {
            maximized: bool,
            /// Where it was then: here there is nowhere else to maximize it.
            #[allow(dead_code)] // It is written down.
            at: Rect,
            /// Its normal place, and where it is once restored.
            normal: Rect,
            restored: Rect,
            activations: usize,
            /// The windows that were in front, if it was ever another one.
            others_in_front: Vec<isize>,
        }

        impl Outcome {
            fn is_right(&self, normal: Rect) -> bool {
                self.maximized
                    && self.normal == normal
                    && self.restored == normal
                    && self.activations == 0
                    && self.others_in_front.is_empty()
            }
        }

        /// Runs `order` on a maximized window of another program, with
        /// `front`, of a third one, in front, and the last key pressed on
        /// `ours`, or on `front` without it.
        fn try_order(order: Order, front: isize, ours: Option<isize>, normal: Rect) -> Outcome {
            let speaker = Speaker::open();
            let window = speaker.window;
            // SAFETY: any handle is accepted.
            let _ = unsafe { ShowWindowAsync(HWND(window as *mut _), SW_SHOWMAXIMIZED) };
            assert!(
                attend(Duration::from_secs(5), || is_maximized(window)),
                "it is maximized"
            );
            // It has to be behind, and to be heard when it is activated.
            to_front(front);
            attend(Duration::from_millis(300), || false);
            speaker.activations();
            to_front(window);
            attend(Duration::from_millis(500), || false);
            assert_ne!(speaker.activations(), 0, "its activation is not heard");

            if let Some(ours) = ours {
                to_front(ours);
                press();
                attend(Duration::from_millis(100), || false);
                // This process is in front: it may choose the next one, with
                // no other key.
                // SAFETY: any handle is accepted.
                let _ = unsafe { SetForegroundWindow(HWND(front as *mut _)) };
                assert!(
                    attend(Duration::from_secs(5), || in_front() == front),
                    "the other program comes to the front"
                );
            } else {
                to_front(front);
                press();
            }
            attend(Duration::from_millis(500), || false);
            speaker.activations();

            let area = displays()
                .into_iter()
                .find(|display| display.primary)
                .expect("a main display")
                .work;
            let others = RefCell::new(Vec::new());
            let look = || {
                let now = in_front();
                if now != front && !others.borrow().contains(&now) {
                    others.borrow_mut().push(now);
                }
                false
            };
            order.run(window, normal, area);
            look();
            // An order that does not wait takes a moment.
            attend(Duration::from_millis(1500), look);

            let (maximized, at) = (is_maximized(window), rect_of(window));
            let RECT {
                left,
                top,
                right,
                bottom,
            } = placement_of(window).rcNormalPosition;
            let activations = speaker.activations();
            // SAFETY: any handle is accepted.
            let _ = unsafe { ShowWindowAsync(HWND(window as *mut _), SW_SHOWNOACTIVATE) };
            attend(Duration::from_millis(500), || false);
            Outcome {
                maximized,
                at,
                normal: rect(left, top, right, bottom),
                restored: rect_of(window),
                activations,
                others_in_front: others.into_inner(),
            }
        }

        /// Measures the three orders, each with the last key on the program in
        /// front and on this one, which may then be allowed to choose the
        /// window in front, and says what came of each. One has to be right
        /// both times.
        #[test]
        fn maximizing_elsewhere_does_not_take_the_foreground() {
            let _alone = alone();
            let (_charmap, front) = Charmap::open();
            let ours = OwnWindow::watched(rect(600, 20, 1000, 220));
            let _lock = FrontLock::common(ours.id());
            // The taskbar is at the bottom: a place on the screen is the same
            // counted from the work area.
            let normal = rect(100, 320, 500, 520);

            let mut right = Vec::new();
            for order in [
                Order::RestoreAndMaximize,
                Order::KeepAndMove,
                Order::RestoreAndMaximizeAsync,
            ] {
                let mut both = true;
                for (last_key, ours) in [("in front", None), ("on this one", Some(ours.id()))] {
                    let outcome = try_order(order, front, ours, normal);
                    let is_right = outcome.is_right(normal);
                    note(&format!(
                        "maximizing: {order:?}, last key {last_key}: {}: {outcome:?}",
                        if is_right { "RIGHT" } else { "WRONG" }
                    ));
                    both &= is_right;
                }
                if both {
                    right.push(order);
                }
            }
            note(&format!("maximizing: right both times: {right:?}"));
            assert!(
                !right.is_empty(),
                "no order maximizes a window and leaves the front alone: one that is not in \
                 front has to arrive filling the work area instead"
            );
        }

        /// Where [`a_guard_with_fewer_rights`] finds the window to look at,
        /// and the file for its answer: Windows may not give it the
        /// variables of who opens it.
        fn question() -> std::path::PathBuf {
            std::env::current_exe()
                .expect("the tests are a program")
                .with_extension("fewer-rights.txt")
        }

        #[test]
        #[ignore = "it is the other program of `a_window_of_an_administrator_is_left_where_it_is`"]
        fn a_guard_with_fewer_rights() {
            let Ok(question) = std::fs::read_to_string(question()) else {
                return;
            };
            let (window, answer) = question.split_once('\n').expect("two lines");
            let window: isize = window.parse().expect("a number");
            let at = rect_of(window);
            // SAFETY: it takes only values. It is asked to stay where it is.
            let refused = unsafe {
                SetWindowPos(
                    HWND(window as *mut _),
                    None,
                    at.left,
                    at.top,
                    at.right - at.left,
                    at.bottom - at.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            }
            .is_err();
            if refused {
                let guarded = Guarded::start(Box::new(two_displays));
                attend(Duration::from_secs(3), || false);
                drop(guarded);
            }
            let said = if refused { "refused" } else { "allowed" };
            std::fs::write(answer, said).expect("it can answer");
        }

        /// The tests of GitHub run as administrator, and so do the programs
        /// they open: the guard is opened with the rights of a common user. If
        /// Windows does not let it, it says so and nothing is looked at.
        #[test]
        fn a_window_of_an_administrator_is_left_where_it_is() {
            let _alone = alone();
            let (_charmap, window) = Charmap::open();
            let on_panel = rect(100, 20, 500, 220);
            put(window, on_panel);
            let answer =
                std::env::temp_dir().join(format!("plinth-guard-{}.txt", std::process::id()));
            let asked = format!("{window}\n{}", answer.display());
            std::fs::write(question(), asked).expect("it can ask");
            let (program, args) = only("a_guard_with_fewer_rights");
            let ran = Command::new("runas")
                .arg("/trustlevel:0x20000")
                .arg(format!("\"{}\" {}", program.display(), args.join(" ")))
                .stdin(Stdio::null())
                .output();

            let answered = || std::fs::read_to_string(&answer).is_ok_and(|said| !said.is_empty());
            attend(Duration::from_secs(20), answered);
            let said = std::fs::read_to_string(&answer).unwrap_or_default();
            let _ = std::fs::remove_file(question());
            let _ = std::fs::remove_file(&answer);
            if said == "refused" {
                note("administrator: the guard with fewer rights was refused, and lives on");
                assert_eq!(rect_of(window), on_panel);
            } else {
                note(&format!(
                    "administrator: NOT LOOKED AT: it answered {said:?}, and runas {ran:?}"
                ));
            }
        }

        // Not in the features of `windows` this crate has.
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> i32;
        }

        /// The cycles of processor this thread has used.
        fn cycles() -> u64 {
            let mut cycles = 0;
            // SAFETY: the handle is that of this thread, and `cycles` is ours.
            let read = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
            assert_ne!(read, 0, "Windows counts the cycles of a thread");
            cycles
        }

        /// How many of them go in a millisecond: the most of several tries,
        /// as another thread may take the processor in one.
        fn cycles_in_a_millisecond() -> f64 {
            (0..5)
                .map(|_| {
                    let (start, before) = (Instant::now(), cycles());
                    while start.elapsed() < Duration::from_millis(50) {
                        std::hint::spin_loop();
                    }
                    (cycles() - before) as f64 / (start.elapsed().as_secs_f64() * 1000.0)
                })
                .fold(0.0, f64::max)
        }

        /// 200 looks in a row, on a thread that does nothing else.
        #[test]
        fn a_look_is_cheap() {
            const LOOKS: usize = 200;
            let _alone = alone();
            let panel = OwnWindow::panel();
            let mut watch = Watch::new(
                Arc::new(AtomicIsize::new(panel.id())),
                Arc::new(AtomicBool::new(true)),
                Box::new(two_displays),
                Arc::new(Pause::default()),
            );
            assert!(watch.scene_now().is_some(), "there is a panel to guard");

            let before = cycles();
            for _ in 0..LOOKS {
                watch.look();
            }
            let used = (cycles() - before) as f64 / LOOKS as f64;
            let mean = used / cycles_in_a_millisecond();
            eprintln!("a look takes {mean:.3} ms on average");
            assert!(mean < 1.0, "a look takes {mean:.3} ms on average");
        }

        /// Ten windows of ten programs that stay on the panel: each is asked
        /// everything at every look. What counts is the time that goes by, and
        /// not only the processor of this thread: Windows and the other
        /// programs work for it while it waits.
        #[test]
        fn a_look_at_ten_windows_is_cheap() {
            const LOOKS: usize = 200;
            const WINDOWS: usize = 10;
            let _alone = alone();
            let programs: Vec<_> = (0..WINDOWS).map(|_| Speaker::that_stays()).collect();
            let panel = OwnWindow::panel();
            let mut watch = Watch::new(
                Arc::new(AtomicIsize::new(panel.id())),
                Arc::new(AtomicBool::new(true)),
                Box::new(two_displays),
                Arc::new(Pause::default()),
            );
            let ms = |time: Duration| time.as_secs_f64() * 1000.0;

            // The first one opens every process, and the next ones ask each
            // window to leave, three times.
            let start = Instant::now();
            watch.look();
            let first = ms(start.elapsed());
            for _ in 0..10 {
                watch.look();
                attend(Duration::from_millis(20), || false);
            }

            let (start, before) = (Instant::now(), cycles());
            for _ in 0..LOOKS {
                watch.look();
            }
            let mean = ms(start.elapsed()) / LOOKS as f64;
            let used = (cycles() - before) as f64 / LOOKS as f64;
            let processor = used / cycles_in_a_millisecond();

            note(&format!(
                "a look at {WINDOWS} windows of others: {mean:.3} ms on average, {processor:.3} of \
                 them of processor; the first one, {first:.3} ms"
            ));
            let scene = watch.scene.as_ref().expect("there is a panel to guard");
            let seen = on_panel(scene, &mut watch.apps);
            for program in &programs {
                let there = seen.iter().any(|window| window.hwnd == program.window);
                assert!(there, "one was not looked at: {seen:?}");
            }
            assert!(mean < 1.0, "a look takes {mean:.3} ms on average");
        }

        /// A test build writes down each notice and each move, to see how long
        /// Windows takes to put its windows back. Nothing else is said.
        #[test]
        fn the_guard_notes_what_it_hears_and_what_it_moves() {
            let (say, said) = mpsc::channel();
            let guarded = Guarded::noting(
                Box::new(two_displays),
                Some(Box::new(move |text: &str| {
                    let _ = say.send(text.to_string());
                })),
            );
            let (_charmap, window) = Charmap::open();
            put(window, ARRIVED);
            let said_in = |time: Duration| {
                attend(time, || false);
                let lines: Vec<String> = said.try_iter().collect();
                note(&format!("noted: {lines:?}"));
                lines
            };
            // It may have opened on the panel.
            said_in(Duration::from_secs(3));
            let nothing: [String; 0] = [];
            assert_eq!(said_in(Duration::from_secs(1)), nothing, "nothing happens");

            put(window, ON_PANEL);
            assert!(attend(Duration::from_secs(2), || rect_of(window) == ARRIVED));
            let moved = said_in(Duration::from_millis(300));
            assert_ne!(moved, nothing, "it was moved");

            guarded.pause.changed(Instant::now());
            let told = said_in(Duration::from_secs(1));
            assert_ne!(told, nothing, "the displays changed");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use plinth_application::Run;

    use super::*;
    use crate::front_app::classify;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    /// A 1920×480 panel full screen below a 5120×1440 main display, whose
    /// taskbar takes 48 pixels.
    const PANEL: Display = Display {
        rect: rect(1528, 1440, 3448, 1920),
        work: rect(1528, 1440, 3448, 1920),
        primary: false,
        dpi: 96,
    };
    const MAIN: Display = Display {
        rect: rect(0, 0, 5120, 1440),
        work: rect(0, 0, 5120, 1392),
        primary: true,
        dpi: 96,
    };

    /// A window of `width` by `height`, `x` and `y` from the corner of the panel.
    const fn on_panel(x: i32, y: i32, width: i32, height: i32) -> Rect {
        let (left, top) = (PANEL.rect.left + x, PANEL.rect.top + y);
        rect(left, top, left + width, top + height)
    }

    #[test]
    fn a_window_belongs_to_the_display_it_covers_most() {
        // 400×100, across the edge between the two: a row is 1 % of it.
        let with_rows_on_the_panel = |rows: i32| rect(2000, 1340 + rows, 2400, 1440 + rows);
        for displays in [[PANEL, MAIN], [MAIN, PANEL]] {
            assert_eq!(
                display_of(with_rows_on_the_panel(51), &displays),
                Some(&PANEL)
            );
            assert_eq!(
                display_of(with_rows_on_the_panel(49), &displays),
                Some(&MAIN)
            );
            // Out of both, and beside the panel with only its edge in common.
            for out in [
                rect(6000, 3000, 6400, 3100),
                rect(3448, 1500, 3848, 1600),
                rect(-32000, -32000, -31840, -31972),
            ] {
                assert_eq!(display_of(out, &displays), None, "{out:?}");
            }
        }
        assert_eq!(display_of(with_rows_on_the_panel(51), &[]), None);
    }

    /// What is out of every display does not count, and a tie leaves the
    /// window where it was dropped, whatever the order of the displays.
    #[test]
    fn what_is_seen_decides_a_drop() {
        // 700×100 over the lower left corner of the panel: 40 % on it, 30 %
        // on the main one and 30 % on none.
        let dropped = rect(1228, 1410, 1928, 1510);
        // 400×100, 50 rows on each.
        let tie = rect(2000, 1390, 2400, 1490);
        let a_row_lower = rect(2000, 1391, 2400, 1491);
        for displays in [[PANEL, MAIN], [MAIN, PANEL]] {
            assert_eq!(display_of(dropped, &displays), Some(&PANEL));
            assert_eq!(display_of(tie, &displays), Some(&MAIN), "a tie");
            assert_eq!(display_of(a_row_lower, &displays), Some(&PANEL));
        }
    }

    #[test]
    fn a_window_lands_whole_in_the_work_area() {
        // As far from the corner as it was.
        assert_eq!(
            landing(on_panel(100, 20, 800, 400), true, &PANEL, &MAIN),
            rect(100, 20, 900, 420)
        );
        // Off the right edge, only as much as it takes: 1500 + 4000 is 380
        // more than there is.
        assert_eq!(
            landing(on_panel(1500, 20, 4000, 400), true, &PANEL, &MAIN),
            rect(1120, 20, 5120, 420)
        );
        // On a main display narrower than the panel, a common window too.
        let narrow = Display {
            rect: rect(0, 0, 1280, 720),
            work: rect(0, 0, 1280, 672),
            ..MAIN
        };
        assert_eq!(
            landing(on_panel(1100, 300, 800, 400), true, &PANEL, &narrow),
            rect(480, 272, 1280, 672)
        );
        // Out of the panel by the top and the left, whole all the same.
        assert_eq!(
            landing(on_panel(-200, -50, 800, 400), true, &PANEL, &MAIN),
            rect(0, 0, 800, 400)
        );
        // One that does not fit is cut to the work area if it can be, or else
        // goes to its corner as it is.
        let large = on_panel(100, 20, 6000, 2000);
        assert_eq!(landing(large, true, &PANEL, &MAIN), rect(0, 0, 5120, 1392));
        assert_eq!(landing(large, false, &PANEL, &MAIN), rect(0, 0, 6000, 2000));
        // A taskbar at the top or the left moves the corner.
        let bar_at_the_top = Display {
            work: rect(0, 48, 5120, 1440),
            ..MAIN
        };
        assert_eq!(
            landing(on_panel(100, 20, 800, 400), true, &PANEL, &bar_at_the_top),
            rect(100, 68, 900, 468)
        );
    }

    #[test]
    fn the_normal_place_counts_from_the_work_area() {
        let at = rect(100, 68, 900, 468);
        for (bar, work, expected) in [
            (
                "at the top",
                rect(0, 48, 5120, 1440),
                rect(100, 20, 900, 420),
            ),
            (
                "at the left",
                rect(62, 0, 5120, 1440),
                rect(38, 68, 838, 468),
            ),
            ("at the bottom", rect(0, 0, 5120, 1392), at),
        ] {
            let to = Display { work, ..MAIN };
            assert_eq!(placement_rect(at, &to, false), expected, "{bar}");
            assert_eq!(placement_rect(at, &to, true), at, "a palette, {bar}");
        }
        // What counts is how far the work area is from its own display.
        let apart = Display {
            rect: rect(200, 300, 1224, 768),
            work: rect(200, 340, 1224, 768),
            ..MAIN
        };
        assert_eq!(
            placement_rect(rect(300, 360, 700, 560), &apart, false),
            rect(300, 320, 700, 520)
        );
    }

    #[test]
    fn a_normal_place_is_read_from_the_display_it_is_on() {
        let main = Display {
            work: rect(62, 48, 5120, 1440),
            ..MAIN
        };
        let at = rect(100, 68, 900, 468);
        for displays in [[PANEL, main], [main, PANEL]] {
            for tool in [false, true] {
                let given = placement_rect(at, &main, tool);
                assert_eq!(screen_rect(given, &displays, tool), at, "{tool}");
            }
            // The panel has no taskbar: there is nothing to count.
            let there = on_panel(100, 20, 800, 400);
            assert_eq!(screen_rect(there, &displays, false), there);
        }
    }

    #[test]
    fn the_size_follows_the_scale() {
        let size = |from: u32, to: u32| {
            let at = landing(
                on_panel(100, 20, 800, 400),
                true,
                &Display { dpi: from, ..PANEL },
                &Display { dpi: to, ..MAIN },
            );
            (at.right - at.left, at.bottom - at.top)
        };
        assert_eq!(size(96, 96), (800, 400));
        assert_eq!(size(96, 144), (1200, 600));
        assert_eq!(size(192, 96), (400, 200));
    }

    #[test]
    fn a_window_fills_its_display_as_a_game_does() {
        let display = PANEL.rect;
        let larger = on_panel(-8, -8, 1936, 496);
        let smaller = on_panel(0, 0, 1920, 479);
        // Without a title a pixel more still fills it...
        assert!(fills(display, display, false));
        assert!(fills(larger, display, false));
        assert!(!fills(smaller, display, false));
        // ...and with one it is a common window that does not fit.
        assert!(fills(display, display, true));
        assert!(!fills(larger, display, true));
        assert!(!fills(smaller, display, true));
    }

    const ONE: WindowId = WindowId { hwnd: 1, pid: 10 };
    const OTHER: WindowId = WindowId { hwnd: 2, pid: 20 };

    /// The moment of the look `index`, from 0.
    fn at(start: Instant, index: u32) -> Instant {
        start + Duration::from_millis(250) * index
    }

    #[test]
    fn two_looks_in_a_row_move_a_window() {
        let start = Instant::now();

        let mut looks = Looks::default();
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);
        assert_eq!(looks.look(&[ONE], at(start, 1)), [ONE]);

        // Gone in between: it begins again.
        let mut looks = Looks::default();
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);
        assert_eq!(looks.look(&[], at(start, 1)), []);
        assert_eq!(looks.look(&[ONE], at(start, 2)), []);
        assert_eq!(looks.look(&[ONE], at(start, 3)), [ONE]);

        // Each window has its own looks...
        let mut looks = Looks::default();
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);
        assert_eq!(looks.look(&[OTHER, ONE], at(start, 1)), [ONE]);

        // ...and one of another process with the same number is another.
        let mut looks = Looks::default();
        let again = WindowId { pid: 11, ..ONE };
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);
        assert_eq!(looks.look(&[again], at(start, 1)), []);
        assert_eq!(looks.look(&[again], at(start, 2)), [again]);
    }

    /// What the guard does when the panel or the list of displays changes:
    /// it forgets its looks. That it notices is looked at on Windows, in
    /// `displays_that_changed_since_the_last_look_move_nothing`.
    #[test]
    fn the_panel_moved_between_looking_and_moving() {
        let start = Instant::now();
        let mut looks = Looks::default();
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);

        looks.reset();

        assert_eq!(looks.look(&[ONE], at(start, 1)), []);
        assert_eq!(looks.look(&[ONE], at(start, 2)), [ONE]);
    }

    /// Just before a limit.
    const A_MOMENT: Duration = Duration::from_millis(1);

    #[test]
    fn nothing_moves_until_the_displays_are_quiet() {
        // A program was seen to go back to its display 3.4 s after the last change.
        assert!(QUIET >= Duration::from_secs(4), "{QUIET:?}");
        let start = Instant::now();
        let pause = Pause::default();
        assert!(pause.clear(start), "nothing has happened yet");

        pause.changed(start);
        let second = start + Duration::from_millis(1500);
        assert!(!pause.clear(second));
        pause.changed(second);

        // It counts from the last one, and not from the first.
        assert!(!pause.clear(start + QUIET), "since the first");
        assert!(!pause.clear(second + QUIET - A_MOMENT));
        assert!(pause.clear(second + QUIET));
        assert!(pause.clear(second + QUIET * 10), "and from then on");

        // Asked with a moment of just before the notice.
        let third = second + QUIET * 20;
        pause.changed(third);
        assert!(!pause.clear(third - A_MOMENT));
        assert!(!pause.clear(third + QUIET - A_MOMENT));
        assert!(pause.clear(third + QUIET));
    }

    #[test]
    fn nothing_moves_while_nobody_can_see() {
        type Tell = fn(&Pause, bool, Instant);
        let (off, locked): (Tell, Tell) = (Pause::displays_off, Pause::locked);
        let hour = Duration::from_secs(3600);
        let start = Instant::now();
        for (what, tell) in [("off", off), ("locked", locked)] {
            let pause = Pause::default();
            tell(&pause, true, start);
            for after in [Duration::ZERO, QUIET, hour] {
                assert!(!pause.clear(start + after), "{what}, {after:?}");
            }
            // The displays change meanwhile: that wait is over long before.
            pause.changed(start + QUIET);
            assert!(!pause.clear(start + hour), "{what}, and changed");

            let back = start + hour;
            tell(&pause, false, back);
            assert!(!pause.clear(back), "{what}, and back");
            assert!(!pause.clear(back + QUIET - A_MOMENT), "{what}, and back");
            assert!(pause.clear(back + QUIET), "{what}, and back");
        }

        // Both, and either is the first to end: the last one counts.
        for (first, last) in [(off, locked), (locked, off)] {
            let pause = Pause::default();
            first(&pause, true, start);
            last(&pause, true, start);
            first(&pause, false, start + hour);
            assert!(!pause.clear(start + hour * 2), "one is left");
            last(&pause, false, start + hour * 2);
            assert!(!pause.clear(start + hour * 2 + QUIET - A_MOMENT));
            assert!(pause.clear(start + hour * 2 + QUIET));
        }
    }

    /// Windows says that the displays are on as Plinth starts, and as often as
    /// it likes: nobody waits for what was on already.
    #[test]
    fn displays_that_were_on_already_are_not_waited_for() {
        let start = Instant::now();
        let pause = Pause::default();
        pause.displays_off(false, start);
        pause.locked(false, start);
        assert!(pause.clear(start));

        // Nor does it make a wait there is any longer, or shorter.
        pause.changed(start);
        let later = start + QUIET - A_MOMENT;
        pause.displays_off(false, later);
        pause.locked(false, later);
        assert!(!pause.clear(later));
        assert!(pause.clear(start + QUIET));

        // Told twice that they are off, once is enough to be back.
        pause.displays_off(true, start + QUIET);
        pause.displays_off(true, start + QUIET * 2);
        pause.displays_off(false, start + QUIET * 3);
        assert!(!pause.clear(start + QUIET * 4 - A_MOMENT));
        assert!(pause.clear(start + QUIET * 4));
    }

    /// A line for each thing that is heard, as it is heard: nothing for what
    /// was known already.
    #[test]
    fn what_is_heard_is_noted_once() {
        let (say, said) = std::sync::mpsc::channel();
        let pause = Pause::default();
        let now = Instant::now();
        pause.changed(now);
        pause.note_in(Some(Box::new(move |text: &str| {
            let _ = say.send(text.to_string());
        })));
        let lines = || said.try_iter().collect::<Vec<_>>();
        assert!(lines().is_empty(), "nobody noted yet");

        pause.displays_off(false, now);
        pause.locked(false, now);
        assert!(lines().is_empty(), "it was so already");

        pause.displays_off(true, now);
        pause.displays_off(true, now);
        pause.locked(true, now);
        pause.changed(now);
        pause.changed(now);
        pause.displays_off(false, now);
        pause.locked(false, now);
        assert_eq!(
            lines(),
            [
                "the displays are off",
                "the session is locked",
                "the displays changed",
                "the displays changed",
                "the displays are on",
                "the session is unlocked",
            ]
        );
    }

    /// The window of a common program: a Notepad.
    const PLAIN: Seen = Seen {
        rect: on_panel(100, 20, 800, 400),
        shape: Shape::Normal,
        owned: false,
        caption: true,
        sizable: true,
        tool: false,
        app_window: false,
        cloaked: false,
        topmost: false,
    };

    /// How many of the looks from `first` to `last` move `ONE`, on the panel
    /// at all of them.
    fn tries(looks: &mut Looks, start: Instant, first: u32, last: u32) -> usize {
        (first..=last)
            .filter(|index| looks.look(&[ONE], at(start, *index)) == [ONE])
            .count()
    }

    #[test]
    fn a_window_that_stays_is_left_after_three_tries() {
        let start = Instant::now();
        let mut looks = Looks::default();
        assert_eq!(looks.look(&[ONE], at(start, 0)), []);
        assert_eq!(tries(&mut looks, start, 1, 40), 3);
        // Never more while it stays, however long: 100 s.
        assert_eq!(tries(&mut looks, start, 41, 400), 0);

        // It is only that one: another has its own tries, and so does one of
        // another process with the same number.
        for (first, other) in [(401, OTHER), (441, WindowId { pid: 11, ..ONE })] {
            let moved = (first..first + 40)
                .map(|index| looks.look(&[ONE, other], at(start, index)))
                .inspect(|moved| assert!(!moved.contains(&ONE), "{moved:?}"))
                .filter(|moved| moved == &[other])
                .count();
            assert_eq!(moved, 3, "{other:?}");
        }

        // The displays change: three again, and no more.
        looks.reset();
        assert_eq!(tries(&mut looks, start, 481, 520), 3);
        assert_eq!(tries(&mut looks, start, 521, 560), 0);
    }

    /// Once off the panel a window has all its tries again.
    #[test]
    fn a_window_that_leaves_has_its_tries_again() {
        let start = Instant::now();
        let mut looks = Looks::default();
        assert_eq!(tries(&mut looks, start, 0, 40), 3);
        assert_eq!(looks.look(&[], at(start, 41)), []);
        assert_eq!(tries(&mut looks, start, 42, 80), 3);
    }

    /// A window that goes when it is moved and comes back on its own `times`
    /// times, each `apart` from the one before. Gives whether each was moved.
    fn visits(looks: &mut Looks, start: Instant, times: u32, apart: Duration) -> Vec<bool> {
        let look = Duration::from_millis(250);
        (0..times)
            .map(|index| {
                let came = start + apart * index;
                assert_eq!(looks.look(&[ONE], came), [], "the first look");
                let moved = looks.look(&[ONE], came + look) == [ONE];
                assert_eq!(looks.look(&[], came + look * 2), [], "it is off");
                moved
            })
            .collect()
    }

    #[test]
    fn one_that_comes_back_is_left_for_a_minute() {
        let start = Instant::now();
        // The fourth comes 57 s after the first, and 63 s after it.
        let within = visits(&mut Looks::default(), start, 4, Duration::from_secs(19));
        assert_eq!(within, [true, true, true, false]);
        let slower = visits(&mut Looks::default(), start, 4, Duration::from_secs(21));
        assert_eq!(slower, [true; 4]);

        // It is left at the fourth, 30 s after the first, for a minute from
        // then, and moved after it though it never went.
        let mut looks = Looks::default();
        let three = visits(&mut looks, start, 3, Duration::from_secs(10));
        assert_eq!(three, [true; 3]);
        let fourth = start + Duration::from_secs(30);
        let looks_in = |from: u32, to: u32| from * 4..to * 4;
        for index in looks_in(0, 59) {
            assert_eq!(looks.look(&[ONE], at(fourth, index)), [], "{index}");
        }
        let after = looks_in(59, 63)
            .filter(|index| looks.look(&[ONE], at(fourth, *index)) == [ONE])
            .count();
        assert!(after > 0, "it is moved again after the minute");
    }

    /// A window the user drags over the panel and drops there `times` times,
    /// each `apart` from the one before. Gives whether each was moved.
    fn drops(looks: &mut Looks, start: Instant, times: u32, apart: Duration) -> Vec<bool> {
        let look = Duration::from_millis(250);
        (0..times)
            .map(|index| {
                let began = start + apart * index;
                // Two looks see it dragged.
                for index in 0..2 {
                    assert_eq!(looks.look(&[], began + look * index), []);
                    looks.drag(Some(ONE));
                }
                assert_eq!(looks.look(&[ONE], began + look * 2), [], "the first look");
                looks.drag(None);
                let moved = looks.look(&[ONE], began + look * 3) == [ONE];
                looks.drag(None);
                assert_eq!(looks.look(&[], began + look * 4), [], "it is off");
                moved
            })
            .collect()
    }

    #[test]
    fn one_the_user_drops_leaves_every_time() {
        let start = Instant::now();
        let seconds = Duration::from_secs;
        let mut looks = Looks::default();
        assert_eq!(drops(&mut looks, start, 10, seconds(3)), [true; 10]);
        // None of them was a visit of its own: it has its three.
        let own = visits(&mut looks, start + seconds(30), 4, seconds(3));
        assert_eq!(own, [true, true, true, false]);
        // Left where it was, it leaves if it is the user who drops it, and is
        // left again if it comes back.
        let dropped = drops(&mut looks, start + seconds(45), 1, seconds(1));
        assert_eq!(dropped, [true]);
        let own = visits(&mut looks, start + seconds(48), 1, seconds(1));
        assert_eq!(own, [false]);
    }

    /// Dropped off the panel, it comes to it later on its own.
    #[test]
    fn a_drag_that_ends_elsewhere_says_nothing_of_the_next_visit() {
        let start = Instant::now();
        let seconds = Duration::from_secs;
        let mut looks = Looks::default();
        assert_eq!(visits(&mut looks, start, 3, seconds(3)), [true; 3]);
        looks.drag(Some(ONE));
        assert_eq!(looks.look(&[], start + seconds(10)), []);
        let next = visits(&mut looks, start + seconds(11), 1, seconds(1));
        assert_eq!(next, [false]);
    }

    /// Dragged on the panel once it was left there, it has its tries again.
    #[test]
    fn a_drag_gives_the_tries_back() {
        let start = Instant::now();
        let mut looks = Looks::default();
        assert_eq!(tries(&mut looks, start, 0, 40), 3);
        assert_eq!(looks.look(&[], at(start, 41)), []);
        looks.drag(Some(ONE));
        assert_eq!(tries(&mut looks, start, 42, 80), 3);
    }

    /// As the thread does: with the game it does not look at all.
    #[test]
    fn a_game_with_the_display_moves_nothing() {
        assert!(!may_look(true));
        assert!(may_look(false));

        let start = Instant::now();
        let mut looks = Looks::default();
        let mut moved = |playing: bool, first: u32, last: u32| {
            (first..=last)
                .filter(|index| may_look(playing) && looks.look(&[ONE], at(start, *index)) == [ONE])
                .count()
        };
        assert_eq!(moved(false, 0, 1), 1);
        assert_eq!(moved(true, 2, 100), 0);
        // The game has used none of the two that were left.
        assert_eq!(moved(false, 101, 140), 2);
    }

    #[test]
    fn what_is_moved_and_what_is_left() {
        let dialog = Seen {
            owned: true,
            sizable: false,
            ..PLAIN
        };
        let shaped = |shape| Seen { shape, ..PLAIN };
        for (what, seen, moves) in [
            ("a plain window", PLAIN, true),
            (
                "a palette of tools",
                Seen {
                    tool: true,
                    ..PLAIN
                },
                false,
            ),
            (
                "one the system hides",
                Seen {
                    cloaked: true,
                    ..PLAIN
                },
                false,
            ),
            (
                "a menu: it has an owner and no title",
                Seen {
                    caption: false,
                    ..dialog
                },
                false,
            ),
            (
                "one with an owner and a border, and no title",
                Seen {
                    caption: false,
                    sizable: true,
                    app_window: true,
                    ..dialog
                },
                false,
            ),
            ("a dialog: it has an owner and a title", dialog, true),
            (
                "one without borders that fills the display",
                Seen {
                    rect: PANEL.rect,
                    caption: false,
                    ..shaped(Shape::FullScreen)
                },
                false,
            ),
            (
                "a maximized one, which fills it too",
                Seen {
                    rect: on_panel(-8, -8, 1936, 496),
                    ..shaped(Shape::Maximized)
                },
                true,
            ),
            ("one snapped to a side", shaped(Shape::Arranged), true),
            ("a minimized one", shaped(Shape::Minimized), false),
            ("one being dragged", shaped(Shape::Dragged), false),
            (
                "one always on top",
                Seen {
                    topmost: true,
                    ..PLAIN
                },
                false,
            ),
            (
                "a maximized one always on top",
                Seen {
                    topmost: true,
                    ..shaped(Shape::Maximized)
                },
                false,
            ),
        ] {
            assert_eq!(movable(&seen), moves, "{what}");
        }
        // A title, a border to size it by or a place in the taskbar: any of
        // them makes it a window of the user, and none of them, not.
        let bare = Seen {
            caption: false,
            sizable: false,
            ..PLAIN
        };
        assert!(!movable(&bare), "neither title nor border");
        for (what, seen) in [
            (
                "a title",
                Seen {
                    caption: true,
                    ..bare
                },
            ),
            (
                "a border",
                Seen {
                    sizable: true,
                    ..bare
                },
            ),
            (
                "a place in the taskbar",
                Seen {
                    app_window: true,
                    ..bare
                },
            ),
        ] {
            assert!(movable(&seen), "only {what}");
        }
    }

    #[test]
    fn the_dialogs_of_the_explorer_are_moved_and_the_shell_is_not() {
        const EXPLORER: &str = r"C:\Windows\explorer.exe";
        let run = Run {
            pid: 10,
            started: 7,
        };
        // As the guard learns it, except for what is Plinth's.
        let asked = |exe: Option<&str>, class: &str, caption: bool| {
            of_an_application(&classify(false, exe, class, run), exe, class, caption)
        };
        for exe in [EXPLORER, "explorer.exe", r"C:\WINDOWS\Explorer.EXE"] {
            for dialog in ["OperationStatusWindow", "#32770"] {
                assert!(asked(Some(exe), dialog, true), "{exe}, {dialog}");
                assert!(!asked(Some(exe), dialog, false), "{exe}, {dialog}, bare");
            }
            // A folder is an application by itself.
            assert!(asked(Some(exe), "CabinetWClass", true), "{exe}, a folder");
            for shell in [
                "Shell_TrayWnd",
                "Shell_SecondaryTrayWnd",
                "Progman",
                "WorkerW",
            ] {
                for caption in [false, true] {
                    assert!(!asked(Some(exe), shell, caption), "{exe}, {shell}");
                }
            }
        }
        // The title is asked only of the Explorer: an application has done
        // with being one, and the rest of the shell never is.
        for caption in [false, true] {
            assert!(asked(Some("notepad.exe"), "Notepad", caption));
            assert!(!asked(Some("SearchHost.exe"), "#32770", caption));
            assert!(!asked(None, "#32770", caption));
        }
        let own = Some(r"C:\Plinth\plinth-tauri.exe");
        let front = classify(true, own, "#32770", run);
        assert!(!of_an_application(&front, own, "#32770", true), "Plinth's");
    }
}
