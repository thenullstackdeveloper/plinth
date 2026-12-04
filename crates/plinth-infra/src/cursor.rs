//! Keeping the mouse pointer where it was before a touch.
//!
//! On Windows a touch on the panel moves the pointer to the point touched
//! and leaves it there, so a `[@cursor]` macro sent from the panel would aim
//! at the panel. [`WindowsCursorKeeper`] watches the pointer on its own
//! thread, remembers the last position outside the panel window
//! ([`CursorMemory`]) and puts the pointer back there when asked. Elsewhere
//! the wiring uses the application's `NoCursorKeeper`.

/// A point on the virtual screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// A window's rectangle on the virtual screen, in physical pixels. As in
/// Win32, `right` and `bottom` are just outside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The last pointer position seen outside the panel.
#[derive(Debug, Default)]
pub struct CursorMemory {
    last: Option<Point>,
}

impl CursorMemory {
    /// Remembers `at` unless it falls inside `panel` (right and bottom excluded).
    pub fn observe(&mut self, at: Point, panel: Option<Rect>) {
        let inside = panel.is_some_and(|rect| {
            (rect.left..rect.right).contains(&at.x) && (rect.top..rect.bottom).contains(&at.y)
        });
        if !inside {
            self.last = Some(at);
        }
    }

    /// Where the pointer goes back to: the last position remembered, if any.
    pub fn to_restore(&self) -> Option<Point> {
        self.last
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsCursorKeeper;

#[cfg(target_os = "windows")]
mod win {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use plinth_application::CursorKeeper;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, SetCursorPos};

    use super::{CursorMemory, Point, Rect};

    /// How often the watcher thread looks at the pointer: about one frame.
    const WATCH_EVERY: Duration = Duration::from_millis(16);

    /// Remembers the last pointer position outside the panel window and
    /// puts the pointer back there on [`CursorKeeper::restore`].
    pub struct WindowsCursorKeeper {
        memory: Arc<Mutex<CursorMemory>>,
    }

    impl WindowsCursorKeeper {
        /// Starts the `plinth-cursor-watch` thread. `panel_hwnd` holds the
        /// panel window's handle as an integer; it is filled once the
        /// window exists, and while it is 0 nothing is remembered.
        pub fn start(panel_hwnd: Arc<AtomicIsize>) -> Self {
            let memory = Arc::new(Mutex::new(CursorMemory::default()));
            let watched = Arc::clone(&memory);
            let started = std::thread::Builder::new()
                .name("plinth-cursor-watch".into())
                .spawn(move || loop {
                    watch_once(&panel_hwnd, &watched);
                    std::thread::sleep(WATCH_EVERY);
                });
            if let Err(e) = started {
                eprintln!("plinth: could not start the cursor watcher: {e}");
            }
            Self { memory }
        }
    }

    impl CursorKeeper for WindowsCursorKeeper {
        fn restore(&self) {
            restore_from(&self.memory);
        }
    }

    /// One look at the pointer and at the panel window. A panel handle that
    /// is no longer a window gives no rectangle: the panel is gone, so every
    /// position counts as outside it.
    fn watch_once(panel_hwnd: &AtomicIsize, memory: &Mutex<CursorMemory>) {
        let hwnd = panel_hwnd.load(Ordering::Acquire);
        if hwnd == 0 {
            return;
        }
        let mut at = POINT::default();
        // SAFETY: `at` is a valid POINT for the call to fill.
        if unsafe { GetCursorPos(&mut at) }.is_err() {
            // No pointer to read, as on the secure desktop.
            return;
        }
        let mut rect = RECT::default();
        // SAFETY: `rect` is a valid RECT for the call to fill; a handle that
        // is no longer a window makes the call fail, not crash.
        let panel = unsafe { GetWindowRect(HWND(hwnd as *mut _), &mut rect) }
            .ok()
            .map(|()| Rect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            });
        if let Ok(mut memory) = memory.lock() {
            memory.observe(Point { x: at.x, y: at.y }, panel);
        }
    }

    /// Puts the pointer at the position `memory` remembers, if it has one.
    pub(crate) fn restore_from(memory: &Mutex<CursorMemory>) {
        let Some(to) = memory.lock().ok().and_then(|memory| memory.to_restore()) else {
            return;
        };
        // SAFETY: takes two integers; the system clips them to the screen.
        if let Err(e) = unsafe { SetCursorPos(to.x, to.y) } {
            eprintln!("plinth: could not put the pointer back: {e}");
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn cursor_now() -> Point {
            let mut at = POINT::default();
            // SAFETY: `at` is a valid POINT for the call to fill.
            unsafe { GetCursorPos(&mut at) }.expect("the pointer position");
            Point { x: at.x, y: at.y }
        }

        #[test]
        fn the_keeper_starts_and_restores_without_a_panel() {
            let keeper = WindowsCursorKeeper::start(Arc::new(AtomicIsize::new(0)));
            std::thread::sleep(WATCH_EVERY * 3);

            keeper.restore();

            assert_eq!(keeper.memory.lock().unwrap().to_restore(), None);
        }

        #[test]
        fn a_remembered_point_is_restored() {
            let before = cursor_now();
            // A point on the primary display, different from where the
            // pointer is, so that the test can fail.
            let target = if before == (Point { x: 1, y: 1 }) {
                Point { x: 2, y: 2 }
            } else {
                Point { x: 1, y: 1 }
            };
            let memory = Mutex::new(CursorMemory::default());
            memory.lock().unwrap().observe(target, None);

            restore_from(&memory);
            let after = cursor_now();
            // SAFETY: takes two integers; puts the pointer back for the user.
            let _ = unsafe { SetCursorPos(before.x, before.y) };

            assert_eq!(after, target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: Rect = Rect {
        left: 0,
        top: 1080,
        right: 1920,
        bottom: 1560,
    };

    #[test]
    fn a_position_outside_the_panel_is_remembered() {
        let mut memory = CursorMemory::default();

        memory.observe(Point { x: 700, y: 400 }, Some(PANEL));

        assert_eq!(memory.to_restore(), Some(Point { x: 700, y: 400 }));
    }

    #[test]
    fn a_position_inside_the_panel_is_not_remembered() {
        let mut memory = CursorMemory::default();
        memory.observe(Point { x: 700, y: 400 }, Some(PANEL));

        memory.observe(Point { x: 960, y: 1200 }, Some(PANEL));
        memory.observe(Point { x: 0, y: 1080 }, Some(PANEL));

        assert_eq!(memory.to_restore(), Some(Point { x: 700, y: 400 }));
    }

    #[test]
    fn the_right_and_bottom_edges_are_outside() {
        let mut memory = CursorMemory::default();

        memory.observe(Point { x: 1920, y: 1200 }, Some(PANEL));
        assert_eq!(memory.to_restore(), Some(Point { x: 1920, y: 1200 }));

        memory.observe(Point { x: 960, y: 1560 }, Some(PANEL));
        assert_eq!(memory.to_restore(), Some(Point { x: 960, y: 1560 }));
    }

    #[test]
    fn without_a_panel_rect_every_position_is_remembered() {
        let mut memory = CursorMemory::default();

        memory.observe(Point { x: 960, y: 1200 }, None);

        assert_eq!(memory.to_restore(), Some(Point { x: 960, y: 1200 }));
    }

    #[test]
    fn nothing_to_restore_before_the_first_observation() {
        assert_eq!(CursorMemory::default().to_restore(), None);
    }
}
