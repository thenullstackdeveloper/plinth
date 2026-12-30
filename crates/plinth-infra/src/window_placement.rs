//! Window placement: showing the panel window without activating it.
//!
//! On Linux/Hyprland it is a **deliberate no-op**: the panel's position,
//! "always-on-top", and "no-focus" are handled by compositor rules
//! (`windowrulev2`), not the app's code, because Tauri does not control the
//! window under Wayland (see `docs/input-linux.md` and `docs/hyprland-rules.md`).
//! On Windows, [`WindowsWindowPlacement`] restores the panel with
//! `ShowWindow(SW_SHOWNOACTIVATE)` when the system minimized it, which a
//! display being removed does. Moving and resizing the window stay with
//! Tauri.

use plinth_application::{PlacementError, WindowPlacement};

#[derive(Default)]
pub struct LinuxWindowPlacement;

impl LinuxWindowPlacement {
    pub fn new() -> Self {
        Self
    }
}

impl WindowPlacement for LinuxWindowPlacement {
    fn show_without_focus(&self) -> Result<(), PlacementError> {
        // No-op: placement lives in the Hyprland rules.
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsWindowPlacement;

#[cfg(target_os = "windows")]
mod win {
    use plinth_application::{PlacementError, WindowPlacement};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};

    /// Shows the panel window, by its `HWND`, without activating it.
    pub struct WindowsWindowPlacement {
        hwnd: isize,
    }

    impl WindowsWindowPlacement {
        /// `hwnd` is the panel window's handle, as an integer so that the
        /// caller needs no Win32 types.
        pub fn new(hwnd: isize) -> Self {
            Self { hwnd }
        }

        /// Takes the window out of view, where it is and with its size, until
        /// [`WindowPlacement::show_without_focus`].
        pub fn hide(&self) {
            // SAFETY: as in `show_without_focus`.
            let _ = unsafe { ShowWindow(HWND(self.hwnd as *mut _), SW_HIDE) };
        }
    }

    impl WindowPlacement for WindowsWindowPlacement {
        /// `SW_SHOWNOACTIVATE` shows the window at its most recent position
        /// and size, restoring it if minimized, and does not activate it;
        /// `SW_RESTORE` and `SW_SHOW` would.
        fn show_without_focus(&self) -> Result<(), PlacementError> {
            // SAFETY: `ShowWindow` accepts any handle; one that is no longer
            // a window is ignored. Its result says whether the window was
            // visible before, not whether the call failed.
            let _ = unsafe { ShowWindow(HWND(self.hwnd as *mut _), SW_SHOWNOACTIVATE) };
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::atomic::{AtomicBool, Ordering};
        use windows::core::{w, PCWSTR};
        use windows::Win32::Foundation::{LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, GetWindowRect,
            IsIconic, IsWindowVisible, RegisterClassW, SW_MINIMIZE, WA_ACTIVE, WA_CLICKACTIVE,
            WM_ACTIVATE, WNDCLASSW, WS_EX_NOACTIVATE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        };

        /// Raised when the test window is activated.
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

        /// A window in view, as the panel's, of a class of its own, `class_name`.
        fn window_in_view(class_name: PCWSTR) -> HWND {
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
            // SAFETY: the class was just registered; the window is top-level.
            unsafe {
                CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    class_name,
                    w!("Plinth placement test"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    100,
                    100,
                    300,
                    200,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )
            }
            .expect("the test window is created")
        }

        #[test]
        fn hides_a_window_and_shows_it_where_it_was_without_activating_it() {
            let _alone = crate::front_app::alone();
            let hwnd = window_in_view(w!("PlinthHiddenTest"));
            let placement = WindowsWindowPlacement::new(hwnd.0 as isize);
            // SAFETY: `hwnd` is the window just created, on this thread.
            let is_visible = || unsafe { IsWindowVisible(hwnd) }.as_bool();
            let place = || {
                let mut rect = RECT::default();
                // SAFETY: as above; `rect` is a valid RECT for the call to fill.
                unsafe { GetWindowRect(hwnd, &mut rect) }.expect("the place of the window");
                rect
            };
            let before = place();
            assert!(is_visible());

            // More than once: it is hidden every time, not only the first.
            let mut seen = Vec::new();
            for _ in 0..2 {
                placement.hide();
                seen.push((is_visible(), place()));
                ACTIVATED.store(false, Ordering::SeqCst);
                placement.show_without_focus().expect("showing never fails");
                seen.push((is_visible(), place()));
            }
            let activated = ACTIVATED.load(Ordering::SeqCst);
            // SAFETY: as above; the window is no longer needed.
            let _ = unsafe { DestroyWindow(hwnd) };

            let [off, on] = [(false, before), (true, before)];
            assert_eq!(seen, [off, on, off, on]);
            assert!(!activated, "the window was not activated");
        }

        #[test]
        fn shows_a_minimized_window_without_activating_it() {
            let _alone = crate::front_app::alone();
            let hwnd = window_in_view(w!("PlinthPlacementTest"));

            // SAFETY: `hwnd` is the window just created, on this thread.
            let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
            // SAFETY: as above.
            assert!(
                unsafe { IsIconic(hwnd) }.as_bool(),
                "the window is minimized"
            );
            ACTIVATED.store(false, Ordering::SeqCst);
            // Which window is in the foreground depends on how the tests
            // are started, and creating and minimizing the test window can
            // change it too, so it is only printed: the activation the
            // window must not get is what the test checks.
            // SAFETY: takes no arguments.
            let before = unsafe { GetForegroundWindow() };

            WindowsWindowPlacement::new(hwnd.0 as isize)
                .show_without_focus()
                .expect("showing never fails");

            // SAFETY: as above.
            let iconic = unsafe { IsIconic(hwnd) }.as_bool();
            let activated = ACTIVATED.load(Ordering::SeqCst);
            // SAFETY: takes no arguments.
            let foreground = unsafe { GetForegroundWindow() };
            // SAFETY: as above; the window is no longer needed.
            let _ = unsafe { DestroyWindow(hwnd) };

            eprintln!("test window {hwnd:?}; foreground before {before:?}, after {foreground:?}");
            assert!(!iconic, "the window is restored");
            assert!(!activated, "the window was not activated");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_linux_placement_does_nothing() {
        assert!(LinuxWindowPlacement::new().show_without_focus().is_ok());
    }
}
