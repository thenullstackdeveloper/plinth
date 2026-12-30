//! Keeping the mouse off the panel.
//!
//! With the panel full screen on a display that is not the main one, a mouse
//! move that would enter it is stopped and the pointer is left at the
//! nearest point outside it, on a display. Touch and pen, clicks and the
//! wheel pass, and so does every move while the pointer is hidden, as games
//! hide it to turn the camera.
//!
//! The decisions are pure functions ([`guard_rect`], [`decide`]). On Windows
//! [`WindowsMouseGuard`] runs them: a watcher thread works out the rectangle
//! to keep the mouse out of and the displays, and publishes them
//! ([`publish`]); a low-level mouse hook reads them without ever waiting
//! ([`snapshot`]) and stops the moves [`decide`] blocks.

use std::sync::RwLock;

use crate::cursor::{Point, Rect};

/// A display: its rectangle on the virtual screen, in physical pixels, and
/// whether it is the main one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub rect: Rect,
    pub primary: bool,
}

/// The rectangle to keep the mouse out of: the panel's, if the guard is
/// `enabled`, the panel covers the whole of `screen`, the display it is on,
/// and that display is not the main one. Otherwise none.
pub fn guard_rect(enabled: bool, panel: Rect, screen: Screen) -> Option<Rect> {
    // "Contains", not "equals": a full-screen window a pixel larger than its
    // display still covers it.
    let covers = panel.left <= screen.rect.left
        && panel.top <= screen.rect.top
        && panel.right >= screen.rect.right
        && panel.bottom >= screen.rect.bottom;
    (enabled && covers && !screen.primary).then_some(panel)
}

/// Whether a mouse event comes from touch or a pen: Windows marks those with
/// a signature in the upper 24 bits of its extra information.
pub fn is_touch_or_pen(extra_info: usize) -> bool {
    extra_info & 0xFFFF_FF00 == 0xFF51_5700
}

/// Whether `at` is inside `rect`, right and bottom excluded, as in
/// `CursorMemory::observe`.
fn contains(rect: Rect, at: Point) -> bool {
    (rect.left..rect.right).contains(&at.x) && (rect.top..rect.bottom).contains(&at.y)
}

/// What a low-level mouse event is, as far as the guard cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEvent {
    /// The pointer moved.
    Move,
    /// A click, the wheel or anything else.
    Other,
}

/// What the hook does with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The event goes on as usual.
    Pass,
    /// The event is stopped and the pointer goes to `to`.
    Block { to: Point },
}

/// Decides on one mouse event at `at`. Only a mouse move into `guard`
/// (right and bottom excluded) with the pointer shown is blocked, and the
/// pointer goes to the nearest point just outside `guard` that is on one of
/// `monitors`. With no such point next to an edge, it goes to the nearest
/// point of a display outside `guard`; with none at all, the move passes:
/// the pointer is never frozen.
pub fn decide(
    event: MouseEvent,
    at: Point,
    extra_info: usize,
    cursor_shown: bool,
    guard: Option<Rect>,
    monitors: &[Rect],
) -> Verdict {
    if event != MouseEvent::Move || is_touch_or_pen(extra_info) || !cursor_shown {
        return Verdict::Pass;
    }
    let Some(guard) = guard.filter(|guard| contains(*guard, at)) else {
        return Verdict::Pass;
    };
    // Just outside each edge: above, below, left and right. On a tie the
    // first in this order wins (`min_by_key` keeps the first minimum).
    let candidates = [
        Point {
            x: at.x,
            y: guard.top - 1,
        },
        Point {
            x: at.x,
            y: guard.bottom,
        },
        Point {
            x: guard.left - 1,
            y: at.y,
        },
        Point {
            x: guard.right,
            y: at.y,
        },
    ];
    let distance = |point: &Point| {
        let dx = i64::from(point.x) - i64::from(at.x);
        let dy = i64::from(point.y) - i64::from(at.y);
        dx * dx + dy * dy
    };
    let edge = candidates
        .into_iter()
        .filter(|point| monitors.iter().any(|monitor| contains(*monitor, *point)))
        .min_by_key(distance);
    // No edge next to a display: `at` clamped to each display, if that
    // leaves it outside `guard`. On a tie the first display wins. Not
    // `clamp`, which panics on an empty rectangle: the hook must not.
    let to = edge.or_else(|| {
        monitors
            .iter()
            .map(|monitor| Point {
                x: at.x.min(monitor.right - 1).max(monitor.left),
                y: at.y.min(monitor.bottom - 1).max(monitor.top),
            })
            .filter(|point| !contains(guard, *point))
            .min_by_key(distance)
    });
    match to {
        Some(to) => Verdict::Block { to },
        None => Verdict::Pass,
    }
}

/// What the hook goes on: the rectangle to keep the mouse out of, if any,
/// and the rectangles of the displays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuardState {
    pub guard: Option<Rect>,
    pub monitors: Vec<Rect>,
}

/// The state the watcher publishes and the hook reads.
static STATE: RwLock<GuardState> = RwLock::new(GuardState {
    guard: None,
    monitors: Vec::new(),
});

/// Publishes `state` for the hook, waiting for the lock if it must.
pub fn publish(state: GuardState) {
    // Nothing panics while holding the lock, so it is never poisoned; if it
    // were, the state is replaced whole anyway.
    let mut published = STATE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *published = state;
}

/// The state last published, or `None` if the lock is taken or poisoned:
/// the hook never waits.
pub fn snapshot() -> Option<GuardState> {
    STATE.try_read().ok().map(|state| state.clone())
}

#[cfg(target_os = "windows")]
pub use win::WindowsMouseGuard;
#[cfg(target_os = "windows")]
pub(crate) use win::{each_monitor, rect_of};

#[cfg(target_os = "windows")]
mod win {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetCursorInfo, GetMessageW, GetWindowRect, SetCursorPos, SetWindowsHookExW,
        UnhookWindowsHookEx, CURSORINFO, CURSOR_SHOWING, MONITORINFOF_PRIMARY, MSG, MSLLHOOKSTRUCT,
        WH_MOUSE_LL, WM_MOUSEMOVE,
    };

    use super::{
        contains, decide, guard_rect, publish, snapshot, GuardState, MouseEvent, Point, Rect,
        Screen, Verdict,
    };

    /// How often the watcher works out the state again. A change of the
    /// switch or of the panel acts at most this long after.
    const WATCH_EVERY: Duration = Duration::from_millis(100);

    /// Keeps the mouse off the panel while its threads run, for as long as
    /// the process does.
    pub struct WindowsMouseGuard {
        _started: (),
    }

    impl WindowsMouseGuard {
        /// Starts the `plinth-mouse-guard-watch` thread, which publishes the
        /// state every [`WATCH_EVERY`], and the `plinth-mouse-guard-hook`
        /// thread, which runs the low-level mouse hook. `panel_hwnd` holds
        /// the panel window's handle as an integer, 0 until the window
        /// exists; `enabled` is the user's switch.
        pub fn start(panel_hwnd: Arc<AtomicIsize>, enabled: Arc<AtomicBool>) -> Self {
            let watcher = std::thread::Builder::new()
                .name("plinth-mouse-guard-watch".into())
                .spawn(move || loop {
                    publish(watch_once(&panel_hwnd, &enabled));
                    std::thread::sleep(WATCH_EVERY);
                });
            if let Err(e) = watcher {
                eprintln!("plinth: could not start the mouse guard watcher: {e}");
            }
            let hook = std::thread::Builder::new()
                .name("plinth-mouse-guard-hook".into())
                .spawn(|| {
                    if let Err(e) = run_hook() {
                        eprintln!("plinth: could not keep the mouse off the panel: {e}");
                    }
                });
            if let Err(e) = hook {
                eprintln!("plinth: could not start the mouse guard hook: {e}");
            }
            Self { _started: () }
        }
    }

    pub(crate) fn rect_of(rect: RECT) -> Rect {
        Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    /// One look at the panel window, its display and the displays. Without
    /// a panel window, or with a handle that is no longer one, there is
    /// nothing to guard.
    fn watch_once(panel_hwnd: &AtomicIsize, enabled: &AtomicBool) -> GuardState {
        let hwnd = panel_hwnd.load(Ordering::Acquire);
        if hwnd == 0 {
            return GuardState::default();
        }
        let hwnd = HWND(hwnd as *mut _);
        let mut window = RECT::default();
        // SAFETY: `window` is a valid RECT for the call to fill; a handle
        // that is no longer a window makes the call fail, not crash.
        if unsafe { GetWindowRect(hwnd, &mut window) }.is_err() {
            return GuardState::default();
        }
        // SAFETY: any handle is accepted; the nearest display always exists.
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid MONITORINFO with its size set.
        let guard = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            guard_rect(
                enabled.load(Ordering::Relaxed),
                rect_of(window),
                Screen {
                    rect: rect_of(info.rcMonitor),
                    primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                },
            )
        } else {
            None
        };
        GuardState {
            guard,
            monitors: each_monitor().into_iter().map(|(_, rect)| rect).collect(),
        }
    }

    /// Every display, with its rectangle on the virtual screen.
    pub(crate) fn each_monitor() -> Vec<(HMONITOR, Rect)> {
        let mut found: Vec<(HMONITOR, Rect)> = Vec::new();
        // SAFETY: `found` outlives the call, which hands it back to
        // `add_monitor` through the LPARAM and nowhere else.
        let _ = unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(add_monitor),
                LPARAM(&mut found as *mut Vec<(HMONITOR, Rect)> as isize),
            )
        };
        found
    }

    unsafe extern "system" fn add_monitor(
        monitor: HMONITOR,
        _dc: HDC,
        rect: *mut RECT,
        found: LPARAM,
    ) -> BOOL {
        // SAFETY: `found` is the vector `each_monitor` passed, alive and
        // borrowed by nothing else during the enumeration; `rect` is the
        // display's rectangle or null.
        let (found, rect) =
            unsafe { (&mut *(found.0 as *mut Vec<(HMONITOR, Rect)>), rect.as_ref()) };
        if let Some(rect) = rect {
            found.push((monitor, rect_of(*rect)));
        }
        true.into()
    }

    /// Installs the hook on this thread and runs its message loop, which a
    /// low-level hook needs, until the thread gets `WM_QUIT`. The hook
    /// gets nothing without the process's own module.
    fn run_hook() -> windows::core::Result<()> {
        // SAFETY: `None` asks for the executable's own module.
        let module = unsafe { GetModuleHandleW(None) }?;
        // SAFETY: `on_mouse` is a valid hook procedure for the life of the
        // process.
        let hook =
            unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(module.into()), 0) }?;
        let mut msg = MSG::default();
        // SAFETY: the standard message loop on the hook's thread; 0 is
        // `WM_QUIT` and -1 an error, and both end it.
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {}
        // SAFETY: the hook installed above, on this thread.
        unsafe { UnhookWindowsHookEx(hook) }
    }

    /// Whether the pointer is shown. If it cannot be told, it counts as
    /// shown.
    fn cursor_shown() -> bool {
        let mut info = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` is a valid CURSORINFO with its size set.
        match unsafe { GetCursorInfo(&mut info) } {
            Ok(()) => info.flags.0 & CURSOR_SHOWING.0 != 0,
            Err(_) => true,
        }
    }

    /// The hook procedure. It only reads the published state, without
    /// waiting for it, and lets the event pass when it cannot.
    unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            if let Some(state) = snapshot() {
                // SAFETY: for WH_MOUSE_LL with a code of 0 or more, `lparam`
                // points to an MSLLHOOKSTRUCT.
                let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
                let at = Point {
                    x: event.pt.x,
                    y: event.pt.y,
                };
                let kind = if wparam.0 as u32 == WM_MOUSEMOVE {
                    MouseEvent::Move
                } else {
                    MouseEvent::Other
                };
                let shown = match state.guard {
                    Some(guard) if contains(guard, at) => cursor_shown(),
                    _ => true,
                };
                let verdict = decide(
                    kind,
                    at,
                    event.dwExtraInfo,
                    shown,
                    state.guard,
                    &state.monitors,
                );
                if let Verdict::Block { to } = verdict {
                    // SAFETY: takes two integers, a point on a display.
                    let _ = unsafe { SetCursorPos(to.x, to.y) };
                    return LRESULT(1);
                }
            }
        }
        // SAFETY: passes the event on, as every hook must.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1920×480 panel full screen below a 5120×1440 main display.
    const PANEL: Rect = Rect {
        left: 1528,
        top: 1440,
        right: 3448,
        bottom: 1920,
    };
    const MAIN: Rect = Rect {
        left: 0,
        top: 0,
        right: 5120,
        bottom: 1440,
    };

    fn at(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn the_guard_needs_the_switch_and_a_full_screen_panel_off_the_main_display() {
        let display2 = Screen {
            rect: PANEL,
            primary: false,
        };
        assert_eq!(guard_rect(true, PANEL, display2), Some(PANEL));
        assert_eq!(guard_rect(false, PANEL, display2), None);
        assert_eq!(
            guard_rect(
                true,
                PANEL,
                Screen {
                    rect: PANEL,
                    primary: true
                }
            ),
            None
        );
        let window = Rect {
            left: 100,
            top: 100,
            right: 1000,
            bottom: 400,
        };
        assert_eq!(
            guard_rect(
                true,
                window,
                Screen {
                    rect: MAIN,
                    primary: false
                }
            ),
            None
        );
        let larger = Rect {
            left: PANEL.left - 1,
            top: PANEL.top - 1,
            right: PANEL.right + 1,
            bottom: PANEL.bottom + 1,
        };
        assert_eq!(guard_rect(true, larger, display2), Some(larger));
    }

    #[test]
    fn touch_and_pen_moves_carry_the_signature() {
        assert!(is_touch_or_pen(0xFF51_5780));
        assert!(is_touch_or_pen(0xFF51_5700));
        assert!(!is_touch_or_pen(0));
        assert!(!is_touch_or_pen(0xFF51_5600));
        assert!(!is_touch_or_pen(0x1234_5678));
    }

    #[test]
    fn a_mouse_move_into_the_panel_stops_at_its_edge() {
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(2000, 1500),
                0,
                true,
                Some(PANEL),
                &[MAIN, PANEL]
            ),
            Verdict::Block { to: at(2000, 1439) }
        );
    }

    #[test]
    fn a_move_with_no_screen_beside_the_panel_goes_to_the_nearest_screen() {
        // A 1920×1080 main display and the touch display below it, sticking
        // out to its right: no point just past an edge of the touch display
        // is on a display.
        const SMALL: Rect = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        const TOUCH: Rect = Rect {
            left: 1500,
            top: 1080,
            right: 3420,
            bottom: 1560,
        };
        // (2500, 1200) clamped to SMALL is (1919, 1079), outside TOUCH;
        // clamped to TOUCH it stays inside.
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(2500, 1200),
                0,
                true,
                Some(TOUCH),
                &[SMALL, TOUCH]
            ),
            Verdict::Block { to: at(1919, 1079) }
        );
        // The nearest display wins over one farther away, listed first...
        const FAR: Rect = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(2500, 1200),
                0,
                true,
                Some(TOUCH),
                &[FAR, SMALL, TOUCH]
            ),
            Verdict::Block { to: at(1919, 1079) }
        );
        // ...and on a tie the first display in the list wins: MIRROR's
        // nearest point, (3081, 1079), is as far as SMALL's.
        const MIRROR: Rect = Rect {
            left: 3081,
            top: 0,
            right: 5001,
            bottom: 1080,
        };
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(2500, 1200),
                0,
                true,
                Some(TOUCH),
                &[MIRROR, SMALL, TOUCH]
            ),
            Verdict::Block { to: at(3081, 1079) }
        );
    }

    #[test]
    fn a_move_with_no_screen_outside_the_panel_passes() {
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(2000, 1500),
                0,
                true,
                Some(PANEL),
                &[PANEL]
            ),
            Verdict::Pass
        );
    }

    #[test]
    fn the_nearest_edge_wins() {
        const SIDE: Rect = Rect {
            left: 3448,
            top: 1440,
            right: 5368,
            bottom: 1920,
        };
        let monitors = [MAIN, PANEL, SIDE];
        // Above, (3440, 1439), is 11 px away; right, (3448, 1450), 8.
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(3440, 1450),
                0,
                true,
                Some(PANEL),
                &monitors
            ),
            Verdict::Block { to: at(3448, 1450) }
        );
        // Both 11 px away: the first in order, above, wins.
        assert_eq!(
            decide(
                MouseEvent::Move,
                at(3437, 1450),
                0,
                true,
                Some(PANEL),
                &monitors
            ),
            Verdict::Block { to: at(3437, 1439) }
        );
    }

    #[test]
    fn what_is_not_a_mouse_move_into_the_panel_passes() {
        let monitors = [MAIN, PANEL];
        let inside = at(2000, 1500);
        let pass = |event, at, extra, shown, guard| {
            decide(event, at, extra, shown, guard, &monitors) == Verdict::Pass
        };
        assert!(
            pass(MouseEvent::Other, inside, 0, true, Some(PANEL)),
            "a click"
        );
        assert!(
            pass(MouseEvent::Move, inside, 0xFF51_5780, true, Some(PANEL)),
            "a touch"
        );
        assert!(
            pass(MouseEvent::Move, inside, 0, false, Some(PANEL)),
            "a hidden pointer"
        );
        assert!(
            pass(MouseEvent::Move, at(2000, 1439), 0, true, Some(PANEL)),
            "above the panel"
        );
        assert!(
            pass(MouseEvent::Move, at(3448, 1500), 0, true, Some(PANEL)),
            "on the right edge, outside"
        );
        assert!(pass(MouseEvent::Move, inside, 0, true, None), "no guard");
    }

    #[test]
    fn the_state_is_published_and_read_without_waiting() {
        let state = GuardState {
            guard: Some(PANEL),
            monitors: vec![MAIN, PANEL],
        };

        publish(state.clone());
        assert_eq!(snapshot(), Some(state));

        let _held = STATE.write().unwrap();
        assert_eq!(snapshot(), None);
    }
}
