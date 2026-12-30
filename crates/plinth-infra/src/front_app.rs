//! Which application the user has in front. Only Windows is asked: it is read
//! which window is in front and which program it belongs to, nothing of what
//! that program has inside.
//!
//! It is read again and again instead of asking Windows to tell. A program
//! that closes behind the taskbar is told to nobody, so it has to be looked
//! at anyway, and reading the window in front costs next to nothing.

use plinth_application::{AppName, Front, FrontApp, FrontAppReader, Run};

/// The program of the shell: the taskbar, the switcher of Alt+Tab, the
/// desktop and the folders are all its windows.
pub const EXPLORER: &str = "explorer.exe";

/// The windows of the shell that are a place to be, not a way through.
const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];
const FOLDER_CLASS: &str = "CabinetWClass";

/// The programs of Windows the user goes through: the Start menu and its
/// search, the panels of the taskbar, the touch keyboard, the lock screen and
/// the Game Bar.
const PASSING: [&str; 6] = [
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "lockapp.exe",
    "gamebar.exe",
];

/// The frame around a store application, which is another program's window
/// inside it. A window still without one belongs to nobody yet.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const STORE_FRAME: &str = "applicationframehost.exe";

/// What a window in front is: `own` says it is Plinth's, `exe` is the path or
/// the file name of its program, if it could be read, `class` the class of
/// the window and `run` that run of the program. What cannot be named passes,
/// so the panel stays as it is.
pub fn classify(own: bool, exe: Option<&str>, class: &str, run: Run) -> Front {
    let Some(name) = exe.and_then(AppName::new).filter(|_| !own) else {
        return Front::Passing;
    };
    match name.as_str() {
        EXPLORER if DESKTOP_CLASSES.contains(&class) => Front::Desktop,
        EXPLORER if class != FOLDER_CLASS => Front::Passing,
        STORE_FRAME => Front::Passing,
        program if PASSING.contains(&program) => Front::Passing,
        _ => Front::App(FrontApp { name, run }),
    }
}

/// A `FrontAppReader` that never names anything: the systems without a real
/// one.
#[derive(Default)]
pub struct NoFrontApp;

impl FrontAppReader for NoFrontApp {
    fn front(&mut self) -> Front {
        Front::Passing
    }

    fn is_running(&self, _run: &Run) -> bool {
        true
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsFrontApp;
#[cfg(target_os = "windows")]
pub(crate) use win::{class_of, name_window, pid_of};

/// Held by each test that opens a program or looks at the window in front:
/// there is one front, and one at a time.
#[cfg(all(test, target_os = "windows"))]
pub(crate) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ALONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(target_os = "windows")]
mod win {
    use std::mem::size_of;

    use plinth_application::{Front, FrontAppReader, Run};
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, STILL_ACTIVE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
    };

    use super::{classify, STORE_FRAME};

    /// Reads the window in front of Windows. What a window is, is asked once,
    /// while it stays in front.
    #[derive(Default)]
    pub struct WindowsFrontApp {
        last: Option<(isize, u32, Front)>,
    }

    impl WindowsFrontApp {
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl FrontAppReader for WindowsFrontApp {
        fn front(&mut self) -> Front {
            // SAFETY: it takes nothing; no window in front is a null one.
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.is_invalid() {
                self.last = None;
                return Front::Passing;
            }
            let pid = pid_of(hwnd);
            let key = (hwnd.0 as isize, pid);
            if let Some((window, process, front)) = &self.last {
                if (*window, *process) == key {
                    return front.clone();
                }
            }
            let (front, program) = name_window(hwnd, pid);
            // A frame gets its application a moment later: it is asked again.
            self.last = program.is_some().then(|| (key.0, key.1, front.clone()));
            front
        }

        fn is_running(&self, run: &Run) -> bool {
            match open(run.pid) {
                Some(process) => {
                    process.is_active() && (run.started == 0 || process.started() == run.started)
                }
                // It cannot be asked: either it is gone or it does not let itself be.
                None => snapshot_name(run.pid).is_some(),
            }
        }
    }

    /// What the window `hwnd` of the process `pid` is, and the path of its
    /// program, or its file name. Without either there is more to know of it
    /// than could be read now.
    pub(crate) fn name_window(hwnd: HWND, pid: u32) -> (Front, Option<String>) {
        let mut pid = pid;
        let mut exe = program_of(pid);
        if exe.as_deref().is_some_and(is_store_frame) {
            match inner_process(hwnd, pid) {
                Some(inner) => {
                    pid = inner;
                    exe = program_of(inner);
                }
                None => return (Front::Passing, None),
            }
        }
        let started = open(pid).map_or(0, |process| process.started());
        let own = pid == std::process::id();
        let run = Run { pid, started };
        (classify(own, exe.as_deref(), &class_of(hwnd), run), exe)
    }

    fn is_store_frame(exe: &str) -> bool {
        exe.rsplit('\\')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(STORE_FRAME))
    }

    /// The process of the window `hwnd`; 0 if the window is gone.
    pub(crate) fn pid_of(hwnd: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: `pid` is ours and outlives the call; a window that is gone
        // leaves it at 0.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid
    }

    /// The class of the window `hwnd`; empty if the window is gone.
    pub(crate) fn class_of(hwnd: HWND) -> String {
        let mut name = [0u16; 256];
        // SAFETY: the buffer is ours, and its length goes with it.
        let length = unsafe { GetClassNameW(hwnd, &mut name) };
        String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
    }

    /// The first process other than `frame` with a window inside `hwnd`.
    fn inner_process(hwnd: HWND, frame: u32) -> Option<u32> {
        struct Search {
            frame: u32,
            found: Option<u32>,
        }
        unsafe extern "system" fn each(child: HWND, search: LPARAM) -> BOOL {
            // SAFETY: `EnumChildWindows` hands back the pointer given to it
            // below, to a `Search` that lives until it returns, on this thread.
            let search = unsafe { &mut *(search.0 as *mut Search) };
            let pid = pid_of(child);
            if pid != 0 && pid != search.frame {
                search.found = Some(pid);
            }
            search.found.is_none().into()
        }
        let mut search = Search { frame, found: None };
        // SAFETY: `each` only uses `search`, which outlives the call.
        unsafe {
            let _ = EnumChildWindows(
                Some(hwnd),
                Some(each),
                LPARAM(std::ptr::from_mut(&mut search) as isize),
            );
        }
        search.found
    }

    /// The path of the program of `pid`, or only its file name when Windows
    /// does not let its process be asked.
    fn program_of(pid: u32) -> Option<String> {
        open(pid)
            .and_then(|process| process.path())
            .or_else(|| snapshot_name(pid))
    }

    /// A process Windows lets us ask about, closed when it goes.
    struct Process(HANDLE);

    fn open(pid: u32) -> Option<Process> {
        // SAFETY: it takes only values; the handle is closed by `Process`.
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            .ok()
            .map(Process)
    }

    impl Process {
        fn path(&self) -> Option<String> {
            let mut path = [0u16; 1024];
            let mut length = path.len() as u32;
            // SAFETY: the handle is open, and the buffer is ours with its length.
            unsafe {
                QueryFullProcessImageNameW(
                    self.0,
                    PROCESS_NAME_WIN32,
                    PWSTR(path.as_mut_ptr()),
                    &mut length,
                )
            }
            .ok()?;
            Some(String::from_utf16_lossy(&path[..length as usize]))
        }

        /// When it started, in the units of Windows; 0 if it does not say.
        fn started(&self) -> u64 {
            let mut times = [FILETIME::default(); 4];
            let [created, exited, kernel, user] = &mut times;
            // SAFETY: the handle is open and the four times are ours.
            let read = unsafe { GetProcessTimes(self.0, created, exited, kernel, user) };
            match read {
                Ok(()) => {
                    u64::from(times[0].dwHighDateTime) << 32 | u64::from(times[0].dwLowDateTime)
                }
                Err(_) => 0,
            }
        }

        /// A process that has ended can still be opened while somebody holds
        /// a handle to it: its exit code tells.
        fn is_active(&self) -> bool {
            let mut code = 0;
            // SAFETY: the handle is open and `code` is ours.
            unsafe { GetExitCodeProcess(self.0, &mut code) }.is_ok()
                && code == STILL_ACTIVE.0 as u32
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: the handle is ours, and closed only here.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// The file name of the program of `pid` in the list of processes, which
    /// has those that cannot be asked too.
    fn snapshot_name(pid: u32) -> Option<String> {
        // SAFETY: it takes only values; the handle is closed by `Process`.
        let list = Process(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: the list is open, and `entry` is ours and says its size.
        let mut next = unsafe { Process32FirstW(list.0, &mut entry) };
        while next.is_ok() {
            if entry.th32ProcessID == pid {
                let name = &entry.szExeFile;
                let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                return Some(String::from_utf16_lossy(&name[..end]));
            }
            // SAFETY: as above.
            next = unsafe { Process32NextW(list.0, &mut entry) };
        }
        None
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::windows::io::AsRawHandle;
        use std::process::{Child, Command, Stdio};
        use std::time::{Duration, Instant};

        use plinth_application::{AppName, FrontApp};
        use windows::core::BOOL;
        use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, LPARAM};
        use windows::Win32::System::Threading::GetProcessTimes;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
            ShowWindow, SW_MINIMIZE, SW_RESTORE,
        };

        /// A program a test opened, closed when the test ends, passed or not.
        struct Program(Child);

        impl Program {
            /// Its handle stays open until the test ends, so its `pid` is not
            /// given to another meanwhile.
            fn open(program: &str) -> Self {
                Self(
                    Command::new(program)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .unwrap_or_else(|e| panic!("{program} opens: {e}")),
                )
            }

            /// Its run, with the time Windows says it started, in the units
            /// of 100 ns Windows counts it in.
            fn run(&self) -> Run {
                let mut times = [FILETIME::default(); 4];
                let [started, ended, kernel, user] = &mut times;
                // SAFETY: the handle is the child's, open while `self` lives,
                // and the four are valid out parameters.
                unsafe {
                    GetProcessTimes(HANDLE(self.0.as_raw_handle()), started, ended, kernel, user)
                }
                .expect("the times of a child can be read");
                Run {
                    pid: self.0.id(),
                    started: u64::from(started.dwHighDateTime) << 32
                        | u64::from(started.dwLowDateTime),
                }
            }

            fn close(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        impl Drop for Program {
            fn drop(&mut self) {
                self.close();
            }
        }

        /// The visible window of the process `pid`, if it has one yet.
        fn window_of(pid: u32) -> Option<HWND> {
            /// The process looked for, and its window once found.
            struct Search(u32, Option<HWND>);

            unsafe extern "system" fn look(hwnd: HWND, search: LPARAM) -> BOOL {
                // SAFETY: `search` is the `Search` `window_of` lends for the
                // whole of `EnumWindows`, on this same thread.
                let search = unsafe { &mut *(search.0 as *mut Search) };
                let mut pid = 0u32;
                // SAFETY: `hwnd` comes from Windows and `pid` is a valid out
                // parameter.
                unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
                // SAFETY: it only reads the state of `hwnd`.
                if pid == search.0 && unsafe { IsWindowVisible(hwnd) }.as_bool() {
                    search.1 = Some(hwnd);
                }
                search.1.is_none().into()
            }

            let mut search = Search(pid, None);
            // SAFETY: `look` has the signature `EnumWindows` asks for, and
            // `search` outlives the call. Stopping early is an `Err` too.
            let _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut search as isize)) };
            search.1
        }

        #[test]
        fn the_reader_names_a_window_in_front() {
            let _alone = crate::front_app::alone();
            let program = Program::open("charmap.exe");
            let expected = Front::App(FrontApp {
                name: AppName::new("charmap.exe").unwrap(),
                run: program.run(),
            });
            let mut reader = WindowsFrontApp::new();

            // Windows may leave a window just opened behind the others:
            // minimized and restored, it comes to the front.
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                let seen = reader.front();
                if seen == expected {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "charmap never was in front: {seen:?}"
                );
                if let Some(window) = window_of(program.0.id()) {
                    // SAFETY: plain calls on a window of the child; one that
                    // is gone makes them fail and nothing else.
                    unsafe {
                        let _ = ShowWindow(window, SW_MINIMIZE);
                        let _ = ShowWindow(window, SW_RESTORE);
                        let _ = SetForegroundWindow(window);
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            assert!(reader.is_running(&program.run()));
        }

        #[test]
        fn a_run_ends_when_its_program_closes() {
            let _alone = crate::front_app::alone();
            // It waits for what is written to it, so it stays open.
            let mut program = Program::open("cmd.exe");
            let run = program.run();
            assert_ne!(run.started, 0);
            let reader = WindowsFrontApp::new();
            assert!(reader.is_running(&run));
            // Another program that had the same `pid` before.
            assert!(!reader.is_running(&Run {
                started: run.started - 1,
                ..run
            }));

            // Closed, but its handle is still open here, so Windows still
            // knows its `pid`.
            program.close();
            assert!(!reader.is_running(&run));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::{AppName, FrontApp};

    const RUN: Run = Run {
        pid: 42,
        started: 7,
    };

    const EXPLORER: &str = r"C:\Windows\explorer.exe";

    fn app(name: &str) -> Front {
        Front::App(FrontApp {
            name: AppName::new(name).unwrap(),
            run: RUN,
        })
    }

    #[test]
    fn the_shell_passes() {
        // The taskbar, the arrow of its icons and Alt+Tab, of a program that
        // has the desktop and the folders too, and any other it may open.
        for class in [
            "Shell_TrayWnd",
            "TopLevelWindowForOverflowXamlIsland",
            "ForegroundStaging",
            "XamlExplorerHostIslandWindow",
            "Shell_SecondaryTrayWnd",
        ] {
            for exe in [EXPLORER, "explorer.exe", r"C:\WINDOWS\Explorer.EXE"] {
                assert_eq!(
                    classify(false, Some(exe), class, RUN),
                    Front::Passing,
                    "{exe}, {class}"
                );
            }
        }
        // The programs of the Start menu, the notices, the touch keyboard,
        // the lock and the game bar, whatever their window.
        for exe in [
            "SearchHost.exe",
            "StartMenuExperienceHost.exe",
            "ShellExperienceHost.exe",
            "TextInputHost.exe",
            "LockApp.exe",
            "GameBar.exe",
        ] {
            for exe in [
                exe.to_string(),
                exe.to_lowercase(),
                format!(r"C:\Windows\SystemApps\Some.Package_1\{exe}"),
            ] {
                for class in ["Windows.UI.Core.CoreWindow", "AnyOther"] {
                    assert_eq!(
                        classify(false, Some(&exe), class, RUN),
                        Front::Passing,
                        "{exe}, {class}"
                    );
                }
            }
        }
        // Plinth's own windows, whatever they look like.
        for exe in [Some(r"C:\Plinth\plinth-tauri.exe"), None] {
            assert_eq!(classify(true, exe, "Window Class", RUN), Front::Passing);
        }
    }

    #[test]
    fn what_cannot_be_named_passes() {
        for exe in [
            None,
            Some(""),
            // The frame of a store application whose program is not known yet.
            Some("applicationframehost.exe"),
            Some(r"C:\Windows\System32\ApplicationFrameHost.exe"),
        ] {
            assert_eq!(
                classify(false, exe, "ApplicationFrameWindow", RUN),
                Front::Passing,
                "{exe:?}"
            );
        }
        assert_eq!(classify(false, None, "Notepad", RUN), Front::Passing);
        // Once it is known, the program is the application, not its frame.
        assert_eq!(
            classify(
                false,
                Some(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe"),
                "ApplicationFrameWindow",
                RUN
            ),
            app("systemsettings.exe")
        );
    }

    #[test]
    fn folders_and_the_desktop_do_not_pass() {
        for class in ["Progman", "WorkerW"] {
            assert_eq!(
                classify(false, Some(EXPLORER), class, RUN),
                Front::Desktop,
                "{class}"
            );
        }
        // A folder counts as leaving: what rules no longer does.
        let folder = classify(false, Some(EXPLORER), "CabinetWClass", RUN);
        assert_ne!(folder, Front::Passing);
    }

    #[test]
    fn any_other_window_is_its_program() {
        assert_eq!(
            classify(
                false,
                Some(r"C:\Games\Enshrouded\Enshrouded.exe"),
                "SomeGameWindow",
                RUN
            ),
            app("enshrouded.exe")
        );
        assert_eq!(
            classify(false, Some("notepad.exe"), "Notepad", RUN),
            app("notepad.exe")
        );
        // The classes of the shell say nothing of another program.
        assert_eq!(
            classify(false, Some("other.exe"), "Shell_TrayWnd", RUN),
            app("other.exe")
        );
    }

    #[test]
    fn without_a_reader_nothing_is_in_front() {
        let mut reader = NoFrontApp;
        assert_eq!(reader.front(), Front::Passing);
        assert_eq!(reader.front(), Front::Passing);
    }
}
