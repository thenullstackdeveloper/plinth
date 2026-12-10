//! Display watching: tells the panel when the system's displays change, so it
//! can follow its display when that one is removed or comes back.
//!
//! On Windows the system says so with `WM_DISPLAYCHANGE`, which it only
//! sends to top-level windows: a message-only window (`HWND_MESSAGE`) never
//! gets it. [`WindowsDisplayWatcher`] therefore keeps a hidden top-level
//! window of its own, on a thread of its own with its message loop, for the
//! life of the process. Elsewhere [`NoopDisplayWatcher`] never calls.

use plinth_application::{DisplayWatcher, WatchError};

/// A `DisplayWatcher` that never calls: the systems without a real adapter.
#[derive(Default)]
pub struct NoopDisplayWatcher;

impl NoopDisplayWatcher {
    pub fn new() -> Self {
        Self
    }
}

impl DisplayWatcher for NoopDisplayWatcher {
    fn watch(&self, _on_change: Box<dyn Fn() + Send + 'static>) -> Result<(), WatchError> {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsDisplayWatcher;

#[cfg(target_os = "windows")]
mod win {
    use std::cell::RefCell;
    use std::sync::mpsc;

    use plinth_application::{DisplayWatcher, WatchError};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, MSG,
        WINDOW_EX_STYLE, WM_DISPLAYCHANGE, WNDCLASSW, WS_OVERLAPPED,
    };

    /// The class of the hidden window, registered once per process.
    const CLASS_NAME: PCWSTR = w!("PlinthDisplayWatcher");

    type OnChange = Box<dyn Fn() + Send + 'static>;

    thread_local! {
        /// The `on_change` of the watcher thread, which the window procedure
        /// calls. Only that thread ever sets it.
        static ON_CHANGE: RefCell<Option<OnChange>> = const { RefCell::new(None) };
    }

    /// Watches the displays with a hidden top-level window that gets
    /// `WM_DISPLAYCHANGE`.
    #[derive(Default)]
    pub struct WindowsDisplayWatcher;

    impl WindowsDisplayWatcher {
        pub fn new() -> Self {
            Self
        }
    }

    /// Calls the thread's `on_change` on `WM_DISPLAYCHANGE`, and leaves
    /// every message, that one included, to `DefWindowProcW`.
    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_DISPLAYCHANGE {
            ON_CHANGE.with(|cell| {
                if let Some(on_change) = cell.borrow().as_ref() {
                    on_change();
                }
            });
        }
        // SAFETY: the arguments are the ones the system passed in.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Registers the class and creates the hidden window on the calling
    /// thread. Fails if the class is already registered in this process.
    fn create_window() -> Result<HWND, WatchError> {
        // SAFETY: a null name asks for the module of the running executable.
        let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
            .map_err(|e| WatchError(format!("could not get the module handle: {e}")))?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        // SAFETY: `class` is fully initialised and its strings are static.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(WatchError(format!(
                "could not register the window class: {}",
                windows::core::Error::from_thread()
            )));
        }
        // SAFETY: the class was just registered; without `WS_VISIBLE` and
        // without a parent the window is top-level and never shown.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS_NAME,
                w!("Plinth display watcher"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }
        .map_err(|e| WatchError(format!("could not create the hidden window: {e}")))
    }

    impl DisplayWatcher for WindowsDisplayWatcher {
        fn watch(&self, on_change: Box<dyn Fn() + Send + 'static>) -> Result<(), WatchError> {
            let (ready, started) = mpsc::channel();
            std::thread::Builder::new()
                .name("plinth-display-watch".into())
                .spawn(move || {
                    ON_CHANGE.with(|cell| *cell.borrow_mut() = Some(on_change));
                    if let Err(e) = create_window() {
                        let _ = ready.send(Err(e));
                        return;
                    }
                    let _ = ready.send(Ok(()));
                    let mut msg = MSG::default();
                    // SAFETY: `msg` is a valid MSG the loop owns; `GetMessageW`
                    // gives 0 on `WM_QUIT` and -1 on an error, and both end it.
                    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                        // SAFETY: `msg` was just filled by `GetMessageW`.
                        unsafe { DispatchMessageW(&msg) };
                    }
                })
                .map_err(|e| WatchError(format!("could not start the watcher thread: {e}")))?;
            started
                .recv()
                .map_err(|e| WatchError(format!("the watcher thread ended early: {e}")))?
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, SendMessageW,
        };

        /// The hidden window of this process: a Plinth that is running has
        /// one of the same class, and the message must not go to it.
        fn own_hidden_window() -> Option<HWND> {
            let mut after: Option<HWND> = None;
            loop {
                // SAFETY: the class name is static and `after` is a window
                // this loop found, or none to start from the top.
                let hwnd =
                    unsafe { FindWindowExW(None, after, CLASS_NAME, PCWSTR::null()) }.ok()?;
                let mut process = 0u32;
                // SAFETY: `hwnd` was just found and `process` is a valid out
                // parameter.
                unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
                // SAFETY: it only reads the id of the calling process.
                if process == unsafe { GetCurrentProcessId() } {
                    return Some(hwnd);
                }
                after = Some(hwnd);
            }
        }

        #[test]
        fn the_hidden_window_passes_display_changes_on() {
            let calls = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&calls);
            WindowsDisplayWatcher::new()
                .watch(Box::new(move || {
                    counter.fetch_add(1, Ordering::SeqCst);
                }))
                .expect("the watcher starts");

            // Not the first window of the class: an installed Plinth that is
            // open has one too, and may be found first.
            let hwnd = own_hidden_window().expect("the hidden window exists");
            // SAFETY: `hwnd` is the window just found.
            assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());

            // SAFETY: as above; the call returns once the window procedure has run.
            unsafe { SendMessageW(hwnd, WM_DISPLAYCHANGE, Some(WPARAM(32)), Some(LPARAM(0))) };
            assert_eq!(calls.load(Ordering::SeqCst), 1);

            assert!(WindowsDisplayWatcher::new().watch(Box::new(|| {})).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn the_noop_watcher_never_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);

        let result = NoopDisplayWatcher::new().watch(Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
}
