//! Keeping the windows of other applications off the panel.
//!
//! With the panel full screen on a display that is not the main one, the
//! window of another application that opens or falls on that display goes to
//! the main one: under the panel it could be neither seen nor dragged. It does
//! not take the focus, and stays behind what it was behind.
//!
//! The decisions are pure functions ([`display_of`], [`landing`], [`fills`],
//! [`movable`], [`Looks`]), and when there is a panel to guard is the mouse's
//! ([`crate::mouse_guard::guard_rect`]). On Windows [`WindowsWindowGuard`] runs
//! them on a thread of its own, that looks at the windows again and again
//! instead of asking Windows to tell: a look costs next to nothing, and sees
//! what moves however it moved.

use std::time::Instant;

use crate::cursor::Rect;

/// A display: its rectangle and its work area on the virtual screen, in
/// physical pixels, whether it is the main one, and its scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub rect: Rect,
    pub work: Rect,
    pub primary: bool,
    pub dpi: u32,
}

/// The display `window` covers most of, if it is on any.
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
        .max_by_key(|display| shared(display))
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

/// Whether a window may be moved off the panel: a plain one of the user's,
/// with a title, a border or a place in the taskbar. One always on top is left
/// where it is: it is seen over the panel.
pub fn movable(seen: &Seen) -> bool {
    seen.shape == Shape::Normal
        && !seen.owned
        && !seen.tool
        && !seen.cloaked
        && !seen.topmost
        && (seen.caption || seen.sizable || seen.app_window)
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
/// after it is shown.
#[derive(Debug, Default)]
pub struct Looks {
    last: Vec<WindowId>,
}

impl Looks {
    /// Takes the windows that are on the panel `now`, and gives those to move.
    pub fn look(&mut self, on_panel: &[WindowId], _now: Instant) -> Vec<WindowId> {
        let again = on_panel
            .iter()
            .filter(|window| self.last.contains(window))
            .copied()
            .collect();
        self.last = on_panel.to_vec();
        again
    }

    /// Forgets every look.
    pub fn reset(&mut self) {
        self.last.clear();
    }
}

#[cfg(target_os = "windows")]
pub use win::{displays, WindowsWindowGuard};

#[cfg(target_os = "windows")]
mod win {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, Instant};

    use plinth_application::Front;
    use windows::core::{s, w, BOOL};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, IsZoomed, SetWindowPos, GUITHREADINFO, GUI_INMOVESIZE,
        GWL_EXSTYLE, GWL_STYLE, GW_OWNER, MONITORINFOF_PRIMARY, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
        SWP_NOZORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_THICKFRAME,
    };

    use super::{display_of, fills, landing, movable, Display, Looks, Rect, Seen, Shape, WindowId};
    use crate::front_app::{name_window, pid_of};
    use crate::mouse_guard::{each_monitor, guard_rect, rect_of as rect_from, Screen};
    use crate::open_apps::{is_cloaked, windows};

    /// How often the guard looks. A window leaves at the second look that
    /// finds it on the panel.
    const LOOK_EVERY: Duration = Duration::from_millis(250);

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

    /// Keeps the windows of other applications off the panel while its thread
    /// runs, for as long as the process does.
    pub struct WindowsWindowGuard {
        _started: (),
    }

    impl WindowsWindowGuard {
        /// Starts the `plinth-window-guard` thread, which looks every
        /// [`LOOK_EVERY`]. `panel_hwnd` holds the panel window's handle as an
        /// integer, 0 until the window exists; `enabled` is the user's switch;
        /// `displays` gives those there are now.
        pub fn start(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
        ) -> Self {
            Self::run(Watch::new(panel_hwnd, enabled, displays))
        }

        /// As [`Self::start`], with the panel taken for full screen on the
        /// first of `displays`, wherever its window is: for a test, on a
        /// computer with a single display.
        pub fn start_over_the_first(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
        ) -> Self {
            Self::run(Watch {
                over_the_first: true,
                ..Watch::new(panel_hwnd, enabled, displays)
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
    #[derive(PartialEq)]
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
        over_the_first: bool,
        /// That of the last look; none while there was nothing to guard.
        scene: Option<Scene>,
        looks: Looks,
        /// Whether each window on the panel is one of an application, asked
        /// once while it stays: it opens its process.
        apps: HashMap<WindowId, bool>,
    }

    impl Watch {
        fn new(
            panel_hwnd: Arc<AtomicIsize>,
            enabled: Arc<AtomicBool>,
            displays: Box<dyn Fn() -> Vec<Display> + Send>,
        ) -> Self {
            Self {
                panel_hwnd,
                enabled,
                displays,
                over_the_first: false,
                scene: None,
                looks: Looks::default(),
                apps: HashMap::new(),
            }
        }

        /// One look: moves the windows that were on the panel at the last one
        /// too. With nothing to guard no window is looked at.
        fn look(&mut self) {
            let scene = self.scene_now();
            if scene != self.scene {
                // What was seen was of another panel or of other displays.
                self.looks.reset();
                self.scene = scene;
            }
            let Some(scene) = &self.scene else {
                self.apps.clear();
                return;
            };
            let on_panel = on_panel(scene, &mut self.apps);
            for window in self.looks.look(&on_panel, Instant::now()) {
                // Asked again for each one: moving the ones before took time.
                if self.scene_now().as_ref() != Some(scene) {
                    self.looks.reset();
                    return;
                }
                let hwnd = HWND(window.hwnd as *mut _);
                if let Some(seen) =
                    see(hwnd, scene).filter(|seen| movable(seen) && pid_of(hwnd) == window.pid)
                {
                    let to = landing(seen.rect, seen.sizable, &scene.from, &scene.to);
                    place(window.hwnd, to);
                }
            }
        }

        /// What there is to guard now, if there is.
        fn scene_now(&self) -> Option<Scene> {
            let enabled = self.enabled.load(Ordering::Relaxed);
            let hwnd = self.panel_hwnd.load(Ordering::Acquire);
            if !enabled || hwnd == 0 {
                return None;
            }
            let window = window_rect(HWND(hwnd as *mut _))?;
            let displays = (self.displays)();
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
            let panel = guard_rect(enabled, panel, screen)?;
            let to = *displays.iter().find(|display| display.primary)?;
            Some(Scene {
                panel,
                from,
                to,
                displays,
            })
        }
    }

    /// The windows of applications on the panel that may be moved.
    fn on_panel(scene: &Scene, apps: &mut HashMap<WindowId, bool>) -> Vec<WindowId> {
        let mut known = HashMap::new();
        let mut found = Vec::new();
        for hwnd in windows() {
            if !see(hwnd, scene).is_some_and(|seen| movable(&seen)) {
                continue;
            }
            let window = WindowId {
                hwnd: hwnd.0 as isize,
                pid: pid_of(hwnd),
            };
            let app = apps.get(&window).copied().or_else(|| {
                let (front, program) = name_window(hwnd, window.pid);
                // A frame gets its application a moment later: asked again.
                program.is_some().then_some(matches!(front, Front::App(_)))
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
        if thread == 0 {
            return false;
        }
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid GUITHREADINFO with its size set.
        unsafe { GetGUIThreadInfo(thread, &mut info) }.is_ok()
            && info.flags.contains(GUI_INMOVESIZE)
            && info.hwndMoveSize == hwnd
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
        use std::process::{Child, Command};
        use std::sync::atomic::Ordering;
        use std::sync::{mpsc, Mutex, MutexGuard, PoisonError};
        use std::time::{Duration, Instant};

        use windows::core::{w, PCWSTR};
        use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentThread;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
            GetWindowRect, IsWindowVisible, PeekMessageW, RegisterClassW, SetWindowPos, MSG,
            PM_REMOVE, SWP_NOACTIVATE, SWP_NOZORDER, WA_ACTIVE, WA_CLICKACTIVE, WINDOW_STYLE,
            WM_ACTIVATE, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
            WS_POPUP, WS_VISIBLE,
        };

        use crate::front_app::pid_of;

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

        /// Raised when a window of [`class`] is activated.
        static ACTIVATED: AtomicBool = AtomicBool::new(false);

        unsafe extern "system" fn window_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            if msg == WM_ACTIVATE {
                let state = (wparam.0 & 0xFFFF) as u32;
                if state == WA_ACTIVE || state == WA_CLICKACTIVE {
                    ACTIVATED.store(true, Ordering::SeqCst);
                }
            }
            // SAFETY: the arguments are the ones the system passed in.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        /// A window of this process, on the thread that opens it, which is
        /// the one that has to close it.
        struct OwnWindow(HWND);

        impl OwnWindow {
            /// One with a title and a border, whose activation is written down.
            fn watched(class_name: PCWSTR, at: Rect) -> Self {
                // SAFETY: a null name asks for the module of the running executable.
                let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.expect("the module");
                let class = WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: instance.into(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                // SAFETY: `class` is fully initialised and its strings are static.
                assert_ne!(unsafe { RegisterClassW(&class) }, 0, "the class registers");
                Self::open(class_name, WS_OVERLAPPEDWINDOW, at)
            }

            /// The panel, over the whole of its display.
            fn panel() -> Self {
                Self::open(w!("STATIC"), WS_POPUP, PANEL)
            }

            fn open(class_name: PCWSTR, style: WINDOW_STYLE, at: Rect) -> Self {
                // SAFETY: the class is one of Windows or registered above, the
                // strings are constants, and the window is top-level.
                let window = unsafe {
                    CreateWindowExW(
                        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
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

        #[test]
        fn moving_a_window_does_not_activate_it() {
            let window = OwnWindow::watched(w!("PlinthGuardMoveTest"), rect(100, 20, 500, 220));
            attend(Duration::from_millis(100), || false);
            ACTIVATED.store(false, Ordering::SeqCst);

            let to = rect(100, 320, 500, 520);
            place(window.id(), to);

            assert!(
                attend(Duration::from_secs(5), || rect_of(window.id()) == to),
                "it is at {:?}",
                rect_of(window.id())
            );
            // The activation would come with the move or right after it.
            attend(Duration::from_millis(200), || false);
            assert!(!ACTIVATED.load(Ordering::SeqCst), "it was not activated");
        }

        /// A window that hangs is asked to move and nobody waits for it: were
        /// it waited for, a single one would stop the looks at all the others.
        #[test]
        fn a_window_that_does_not_answer_does_not_stop_the_look() {
            let to = rect(100, 320, 500, 520);
            let (opened, window) = mpsc::channel();
            let (answer, wait) = mpsc::channel::<()>();
            let hung = std::thread::spawn(move || {
                let window =
                    OwnWindow::open(w!("STATIC"), WS_OVERLAPPEDWINDOW, rect(100, 20, 500, 220));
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

        /// A guard moves every window there is on the panel: one at a time.
        static ONE_GUARD: Mutex<()> = Mutex::new(());

        /// A guard on a panel over [`PANEL`], off again when it goes: its
        /// thread lasts as long as the process.
        struct Guarded {
            enabled: Arc<AtomicBool>,
            _guard: WindowsWindowGuard,
            _panel: OwnWindow,
            _alone: MutexGuard<'static, ()>,
        }

        impl Guarded {
            fn start(displays: Box<dyn Fn() -> Vec<Display> + Send>) -> Self {
                let alone = ONE_GUARD.lock().unwrap_or_else(PoisonError::into_inner);
                let panel = OwnWindow::panel();
                let enabled = Arc::new(AtomicBool::new(true));
                let guard = WindowsWindowGuard::start(
                    Arc::new(AtomicIsize::new(panel.id())),
                    Arc::clone(&enabled),
                    displays,
                );
                Self {
                    enabled,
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
            let _alone = ONE_GUARD.lock().unwrap_or_else(PoisonError::into_inner);
            let panel = OwnWindow::panel();
            let mut watch = Watch::new(
                Arc::new(AtomicIsize::new(panel.id())),
                Arc::new(AtomicBool::new(true)),
                Box::new(two_displays),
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
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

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
    fn a_window_keeps_its_size_at_the_scale_of_its_new_display() {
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

    #[test]
    fn only_a_plain_window_moves_yet() {
        assert!(movable(&PLAIN));
        for shape in [
            Shape::Maximized,
            Shape::Arranged,
            Shape::Minimized,
            Shape::FullScreen,
            Shape::Dragged,
        ] {
            assert!(!movable(&Seen { shape, ..PLAIN }), "{shape:?}");
        }
        for (what, seen) in [
            (
                "one with an owner",
                Seen {
                    owned: true,
                    ..PLAIN
                },
            ),
            (
                "one always on top",
                Seen {
                    topmost: true,
                    ..PLAIN
                },
            ),
            (
                "a palette of tools",
                Seen {
                    tool: true,
                    ..PLAIN
                },
            ),
            (
                "one the system hides",
                Seen {
                    cloaked: true,
                    ..PLAIN
                },
            ),
        ] {
            assert!(!movable(&seen), "{what}");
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
}
