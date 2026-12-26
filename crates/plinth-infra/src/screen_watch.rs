//! Screen watching: tells the panel when nobody can see any display, so it
//! can stop drawing meanwhile.
//!
//! Windows tells the state of the displays only to a window registered for
//! `GUID_CONSOLE_DISPLAY_STATE`, with `WM_POWERBROADCAST`, and what happens
//! to the session, locked or unlocked, only to one registered for that, with
//! `WM_WTSSESSION_CHANGE`. [`WindowsScreenWatcher`] therefore keeps a hidden window of its own, on a
//! thread of its own with its message loop, for the life of the process.
//! Elsewhere [`NoopScreenWatcher`] never calls.

use plinth_application::{ScreenNotice, ScreenWatcher, WatchError};

/// What a state of `GUID_CONSOLE_DISPLAY_STATE` says: 0 is off, 1 on and 2
/// dimmed. Only 0 is off: a dimmed display is seen, and so is one in a state
/// this does not know.
pub fn display_notice(state: u32) -> ScreenNotice {
    ScreenNotice::DisplaysOff(state == 0)
}

/// What an event of `WM_WTSSESSION_CHANGE` says, or nothing if it is not
/// about who can see the panel.
///
/// 7 and 8 are the lock and the unlock; 1 and 3, somebody connecting at the
/// console or from another computer. A disconnection says nothing: whoever
/// leaves without locking may still be looking.
pub fn session_notice(event: u32) -> Option<ScreenNotice> {
    match event {
        7 => Some(ScreenNotice::Locked(true)),
        8 => Some(ScreenNotice::Locked(false)),
        1 | 3 => Some(ScreenNotice::Connected),
        _ => None,
    }
}

/// Whether the watcher has something to tell, from how asking for the state
/// of the `displays` and of the `session` went. One is enough: the other's
/// failure is only said.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn either(
    displays: Result<(), WatchError>,
    session: Result<(), WatchError>,
) -> Result<(), WatchError> {
    match (displays, session) {
        (Err(displays), Err(session)) => Err(WatchError(format!("{}; {}", displays.0, session.0))),
        (Err(e), Ok(())) | (Ok(()), Err(e)) => {
            eprintln!("plinth: {}", e.0);
            Ok(())
        }
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// A `ScreenWatcher` that never calls: the systems without a real adapter.
#[derive(Default)]
pub struct NoopScreenWatcher;

impl NoopScreenWatcher {
    pub fn new() -> Self {
        Self
    }
}

impl ScreenWatcher for NoopScreenWatcher {
    fn watch(
        &self,
        _on_notice: Box<dyn Fn(ScreenNotice) + Send + 'static>,
    ) -> Result<(), WatchError> {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsScreenWatcher;

#[cfg(target_os = "windows")]
mod win {
    use std::cell::RefCell;
    use std::sync::mpsc;

    use plinth_application::{ScreenNotice, ScreenWatcher, WatchError};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        DEVICE_NOTIFY_WINDOW_HANDLE, MSG, PBT_POWERSETTINGCHANGE, WINDOW_EX_STYLE,
        WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPED,
    };

    use super::{display_notice, either, session_notice};

    /// The class of the hidden window, registered once per process.
    const CLASS_NAME: PCWSTR = w!("PlinthScreenWatcher");

    type OnNotice = Box<dyn Fn(ScreenNotice) + Send + 'static>;

    thread_local! {
        /// The `on_notice` of the watcher thread, which the window procedure
        /// calls. Only that thread ever sets it.
        static ON_NOTICE: RefCell<Option<OnNotice>> = const { RefCell::new(None) };
    }

    /// Watches the displays and the session with a hidden window that Windows
    /// tells.
    #[derive(Default)]
    pub struct WindowsScreenWatcher;

    impl WindowsScreenWatcher {
        pub fn new() -> Self {
            Self
        }
    }

    /// The state of the displays that a `WM_POWERBROADCAST` carries, or
    /// nothing if it says something else.
    ///
    /// # Safety
    /// With `PBT_POWERSETTINGCHANGE` in `wparam`, `lparam` is null or points
    /// to a `POWERBROADCAST_SETTING` followed by its `DataLength` bytes.
    unsafe fn display_state(wparam: WPARAM, lparam: LPARAM) -> Option<u32> {
        let setting = lparam.0 as *const POWERBROADCAST_SETTING;
        if wparam.0 != PBT_POWERSETTINGCHANGE as usize || setting.is_null() {
            return None;
        }
        // SAFETY: it is not null, so it points to a setting; its data is read
        // only if it says it has the four bytes, wherever they are aligned.
        unsafe {
            if (*setting).PowerSetting != GUID_CONSOLE_DISPLAY_STATE || (*setting).DataLength < 4 {
                return None;
            }
            Some(
                std::ptr::addr_of!((*setting).Data)
                    .cast::<u32>()
                    .read_unaligned(),
            )
        }
    }

    /// Calls the thread's `on_notice` with what a message says of the
    /// screens, and leaves every message, those included, to
    /// `DefWindowProcW`.
    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let notice = match msg {
            // SAFETY: the arguments are the ones the system passed in.
            WM_POWERBROADCAST => unsafe { display_state(wparam, lparam) }.map(display_notice),
            WM_WTSSESSION_CHANGE => u32::try_from(wparam.0).ok().and_then(session_notice),
            _ => None,
        };
        if let Some(notice) = notice {
            ON_NOTICE.with(|cell| {
                if let Some(on_notice) = cell.borrow().as_ref() {
                    on_notice(notice);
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
        // SAFETY: the class was just registered; without `WS_VISIBLE` the
        // window is never shown.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS_NAME,
                w!("Plinth screen watcher"),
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

    /// Asks Windows to tell `hwnd` the state of the displays, now and every
    /// time it changes, and when the session is locked, unlocked or connected
    /// to. It lasts as long as the process.
    fn register(hwnd: HWND) -> Result<(), WatchError> {
        // SAFETY: `hwnd` is a window of this thread and the GUID is static.
        let displays = unsafe {
            RegisterPowerSettingNotification(
                hwnd.into(),
                &GUID_CONSOLE_DISPLAY_STATE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        }
        .map(|_| ())
        .map_err(|e| WatchError(format!("could not ask for the state of the displays: {e}")));
        // SAFETY: as above.
        let session = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }
            .map_err(|e| WatchError(format!("could not ask for the state of the session: {e}")));
        either(displays, session)
    }

    impl ScreenWatcher for WindowsScreenWatcher {
        fn watch(
            &self,
            on_notice: Box<dyn Fn(ScreenNotice) + Send + 'static>,
        ) -> Result<(), WatchError> {
            let (ready, started) = mpsc::channel();
            std::thread::Builder::new()
                .name("plinth-screen-watch".into())
                .spawn(move || {
                    ON_NOTICE.with(|cell| *cell.borrow_mut() = Some(on_notice));
                    if let Err(e) = create_window().and_then(register) {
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
        use std::sync::mpsc;
        use std::time::Duration;
        use windows::core::GUID;
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::System::SystemServices::{
            GUID_ACDC_POWER_SOURCE, GUID_CONSOLE_DISPLAY_STATE,
        };
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, SendMessageW,
            PBT_APMRESUMEAUTOMATIC, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST,
            WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT,
            WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
        };

        /// `POWERBROADCAST_SETTING` with the four bytes of a display state,
        /// where the crate's has room for the first one.
        #[repr(C)]
        struct Setting {
            power_setting: GUID,
            data_length: u32,
            data: u32,
        }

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

        /// Tells `hwnd` that `power_setting` is now `data`, as Windows does.
        /// Returns once the window procedure has run.
        fn send_setting(hwnd: HWND, power_setting: GUID, data: u32) {
            let setting = Setting {
                power_setting,
                data_length: size_of::<u32>() as u32,
                data,
            };
            // SAFETY: `hwnd` is a window of this process, and `setting` has
            // the layout the message says and outlives the call.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_POWERBROADCAST,
                    Some(WPARAM(PBT_POWERSETTINGCHANGE as usize)),
                    Some(LPARAM(&raw const setting as isize)),
                )
            };
        }

        /// Tells `hwnd` that `event` happened to the session, as Windows
        /// does. Returns once the window procedure has run.
        fn send_session(hwnd: HWND, event: u32) {
            // SAFETY: `hwnd` is a window of this process, and the message
            // carries a number and the id of a session, no pointer.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_WTSSESSION_CHANGE,
                    Some(WPARAM(event as usize)),
                    Some(LPARAM(1)),
                )
            };
        }

        #[test]
        fn the_hidden_window_passes_the_notices_on() {
            let (heard, notices) = mpsc::channel();
            WindowsScreenWatcher::new()
                .watch(Box::new(move |notice| {
                    let _ = heard.send(notice);
                }))
                .expect("the watcher starts");

            // Windows tells the state there is to whoever registers. It is
            // taken out here, so what comes next is only what the test sends.
            notices
                .recv_timeout(Duration::from_secs(10))
                .expect("Windows tells the state of the displays at the start");

            // Not the first window of the class: an installed Plinth that is
            // open has one too, and may be found first.
            let hwnd = own_hidden_window().expect("the hidden window exists");
            // SAFETY: `hwnd` is the window just found.
            assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());

            for state in [0, 1, 0, 2] {
                send_setting(hwnd, GUID_CONSOLE_DISPLAY_STATE, state);
            }
            assert_eq!(
                notices.try_iter().collect::<Vec<_>>(),
                [
                    ScreenNotice::DisplaysOff(true),
                    ScreenNotice::DisplaysOff(false),
                    ScreenNotice::DisplaysOff(true),
                    ScreenNotice::DisplaysOff(false),
                ]
            );

            // Neither another setting nor another power message, which
            // brings no setting at all, says anything of the displays.
            send_setting(hwnd, GUID_ACDC_POWER_SOURCE, 0);
            // SAFETY: as above; this message has no data.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_POWERBROADCAST,
                    Some(WPARAM(PBT_APMRESUMEAUTOMATIC as usize)),
                    Some(LPARAM(0)),
                )
            };
            assert_eq!(notices.try_iter().collect::<Vec<_>>(), []);

            // The session goes through the same window. A disconnection
            // says nothing.
            for event in [
                WTS_SESSION_LOCK,
                WTS_SESSION_UNLOCK,
                WTS_CONSOLE_DISCONNECT,
                WTS_CONSOLE_CONNECT,
                WTS_REMOTE_CONNECT,
            ] {
                send_session(hwnd, event);
            }
            assert_eq!(
                notices.try_iter().collect::<Vec<_>>(),
                [
                    ScreenNotice::Locked(true),
                    ScreenNotice::Locked(false),
                    ScreenNotice::Connected,
                    ScreenNotice::Connected,
                ]
            );

            assert!(WindowsScreenWatcher::new().watch(Box::new(|_| {})).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn only_zero_is_a_display_off() {
        assert_eq!(display_notice(0), ScreenNotice::DisplaysOff(true));
        // On, dimmed, and whatever another Windows may say.
        for state in [1, 2, 3, u32::MAX] {
            assert_eq!(
                display_notice(state),
                ScreenNotice::DisplaysOff(false),
                "state {state}"
            );
        }
    }

    #[test]
    fn a_lock_and_every_way_back() {
        // The numbers Windows gives them: WTS_SESSION_LOCK and _UNLOCK, and
        // the connection to the console and from another computer.
        for (event, notice) in [
            (7, ScreenNotice::Locked(true)),
            (8, ScreenNotice::Locked(false)),
            (1, ScreenNotice::Connected),
            (3, ScreenNotice::Connected),
        ] {
            assert_eq!(session_notice(event), Some(notice), "event {event}");
        }
        // Disconnections, logons, remote control, and what is not known.
        for event in [0, 2, 4, 5, 6, 9, 10, 11, u32::MAX] {
            assert_eq!(session_notice(event), None, "event {event}");
        }
    }

    #[test]
    fn one_of_the_two_is_enough_to_watch() {
        let watch = |displays: Option<&str>, session: Option<&str>| {
            let asked = |failed: Option<&str>| failed.map_or(Ok(()), |e| Err(WatchError(e.into())));
            either(asked(displays), asked(session)).map_err(|e| e.0)
        };
        assert_eq!(watch(None, None), Ok(()));
        assert_eq!(watch(Some("displays"), None), Ok(()));
        assert_eq!(watch(None, Some("session")), Ok(()));
        assert_eq!(
            watch(Some("displays"), Some("session")),
            Err("displays; session".into())
        );
    }

    #[test]
    fn the_noop_watcher_never_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);

        let result = NoopScreenWatcher::new().watch(Box::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
}
