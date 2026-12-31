//! The applications that are open, for the user to pick one: those with a
//! window the user could go to. Only Windows is asked.

use std::path::Path;

use plinth_application::{OpenApp, OpenApps};

/// The file name `file` without its `.exe`, which is how a program that does
/// not say its name is called.
pub fn name_without_exe(file: &str) -> String {
    let split = file.len().saturating_sub(4);
    match file.get(split..) {
        Some(end) if split > 0 && end.eq_ignore_ascii_case(".exe") => file[..split].to_string(),
        _ => file.to_string(),
    }
}

/// How the program at `path` is called when nothing better is known.
fn file_label(path: &Path) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    name_without_exe(&file)
}

/// None open: the systems Plinth does not ask.
#[derive(Default)]
pub struct NoOpenApps;

impl OpenApps for NoOpenApps {
    fn open(&self) -> Vec<OpenApp> {
        Vec::new()
    }

    fn label_of(&self, path: &Path) -> String {
        file_label(path)
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsOpenApps;
#[cfg(target_os = "windows")]
pub(crate) use win::{is_cloaked, windows};

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use plinth_application::{Front, OpenApp, OpenApps};
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowTextW, IsWindowVisible, GWL_EXSTYLE,
        GW_OWNER, WS_EX_TOOLWINDOW,
    };

    use super::file_label;
    use crate::front_app::{name_window, pid_of, EXPLORER};

    /// The windows Windows has open.
    #[derive(Default)]
    pub struct WindowsOpenApps;

    impl OpenApps for WindowsOpenApps {
        /// One for each program, by its first window, the one in front
        /// before, and in the order of their names.
        fn open(&self) -> Vec<OpenApp> {
            let mut open: Vec<OpenApp> = Vec::new();
            for hwnd in windows() {
                let Some(title) = title_of(hwnd).filter(|_| is_for_the_user(hwnd)) else {
                    continue;
                };
                let (front, path) = name_window(hwnd, pid_of(hwnd));
                let Front::App(front) = front else {
                    continue;
                };
                if front.name.as_str() == EXPLORER || open.iter().any(|o| o.app == front.name) {
                    continue;
                }
                let label = path.map_or_else(
                    || super::name_without_exe(front.name.as_str()),
                    |path| self.label_of(Path::new(&path)),
                );
                open.push(OpenApp {
                    app: front.name,
                    label,
                    title,
                });
            }
            open.sort_by_key(|o| (o.label.to_lowercase(), o.app.clone()));
            open
        }

        fn label_of(&self, path: &Path) -> String {
            description_of(path).unwrap_or_else(|| file_label(path))
        }
    }

    /// Every window there is, the one in front first.
    pub(crate) fn windows() -> Vec<HWND> {
        unsafe extern "system" fn each(hwnd: HWND, all: LPARAM) -> BOOL {
            // SAFETY: `EnumWindows` hands back the pointer given to it below,
            // to a list that lives until it returns, on this thread.
            unsafe { &mut *(all.0 as *mut Vec<HWND>) }.push(hwnd);
            true.into()
        }
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: `each` only uses `all`, which outlives the call.
        let _ = unsafe { EnumWindows(Some(each), LPARAM(std::ptr::from_mut(&mut all) as isize)) };
        all
    }

    /// Whether the user can go to the window `hwnd`: it is seen, it is no
    /// part of another, no tool and not hidden by the system, as a suspended
    /// store application is.
    fn is_for_the_user(hwnd: HWND) -> bool {
        // SAFETY: the three only read a window, which may be gone: they say so.
        unsafe {
            IsWindowVisible(hwnd).as_bool()
                && !is_cloaked(hwnd)
                && GetWindow(hwnd, GW_OWNER).map_or(true, |owner| owner.is_invalid())
                && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
        }
    }

    /// Whether the system hides the window `hwnd`, visible as it says it is.
    pub(crate) fn is_cloaked(hwnd: HWND) -> bool {
        let mut cloaked = 0u32;
        // SAFETY: it only reads a window, which may be gone: it says so and
        // leaves `cloaked`, which is ours and as large as told, at 0.
        let _ = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloaked).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        };
        cloaked != 0
    }

    /// What is written on the window `hwnd`, if anything is.
    fn title_of(hwnd: HWND) -> Option<String> {
        let mut title = [0u16; 512];
        // SAFETY: the buffer is ours, and its length goes with it.
        let length = unsafe { GetWindowTextW(hwnd, &mut title) };
        let title = String::from_utf16_lossy(&title[..usize::try_from(length).ok()?]);
        let title = title.trim();
        (!title.is_empty()).then(|| title.to_string())
    }

    /// The `FileDescription` of the program at `path`, in the first language
    /// it has: what the Task Manager calls it.
    fn description_of(path: &Path) -> Option<String> {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let path = PCWSTR(path.as_ptr());
        // SAFETY: `path` ends in a zero and outlives both calls, and `info`
        // is as large as Windows says it needs.
        let info = unsafe {
            let size = GetFileVersionInfoSizeW(path, None);
            let mut info = vec![0u8; usize::try_from(size).ok().filter(|size| *size > 0)?];
            GetFileVersionInfoW(path, None, size, info.as_mut_ptr().cast()).ok()?;
            info
        };
        let language = value_of(&info, w!("\\VarFileInfo\\Translation"), 4)?;
        let [language, code_page] =
            [0, 2].map(|at| u16::from_le_bytes([language[at], language[at + 1]]));
        let key: Vec<u16> =
            format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription\0")
                .encode_utf16()
                .collect();
        let text = value_of(&info, PCWSTR(key.as_ptr()), 0)?;
        let text: Vec<u16> = text
            .as_chunks()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|c| *c != 0)
            .collect();
        let text = String::from_utf16_lossy(&text);
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_string())
    }

    /// The bytes of the value `key` of a version `info`: `size` of them, or,
    /// with 0, those of a text, which Windows counts in characters.
    fn value_of(info: &[u8], key: PCWSTR, size: usize) -> Option<&[u8]> {
        let (mut value, mut length) = (std::ptr::null_mut(), 0u32);
        // SAFETY: `info` is what `GetFileVersionInfoW` filled, `key` ends in a
        // zero, and both results are ours.
        let found = unsafe { VerQueryValueW(info.as_ptr().cast(), key, &mut value, &mut length) };
        if !found.as_bool() || value.is_null() {
            return None;
        }
        let length = usize::try_from(length).ok()?;
        let bytes = if size == 0 {
            length * 2
        } else {
            size.min(length)
        };
        let start = (value as usize).checked_sub(info.as_ptr() as usize)?;
        info.get(start..start.checked_add(bytes)?)
            .filter(|bytes| bytes.len() >= size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_called_without_its_exe() {
        for (file, name) in [
            ("enshrouded.exe", "enshrouded"),
            ("Enshrouded.EXE", "Enshrouded"),
            // Only the end goes, and only that one.
            ("my.game.exe", "my.game"),
            ("game.exe.exe", "game.exe"),
            ("setup.executable", "setup.executable"),
            ("notexe", "notexe"),
            ("ñu.exe", "ñu"),
        ] {
            assert_eq!(name_without_exe(file), name, "{file}");
        }
    }

    #[test]
    fn without_a_reader_none_is_open() {
        assert_eq!(NoOpenApps.open(), []);
    }

    #[cfg(target_os = "windows")]
    mod windows_only {
        use super::*;
        use std::process::{Child, Command};
        use std::time::{Duration, Instant};

        use windows::core::w;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        };

        /// A Notepad, closed when it goes.
        struct Notepad(Child);

        impl Notepad {
            fn open() -> Self {
                Self(Command::new("notepad.exe").spawn().expect("Notepad opens"))
            }
        }

        impl Drop for Notepad {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        /// A window of this process in view, as those of Plinth.
        struct OwnWindow(HWND);

        impl OwnWindow {
            fn open() -> Self {
                // SAFETY: the class is one of Windows, the strings are
                // constants, and the window is destroyed on this thread.
                let window = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        w!("A window of this test"),
                        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                        0,
                        0,
                        200,
                        100,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                Self(window.expect("the window opens"))
            }
        }

        impl Drop for OwnWindow {
            fn drop(&mut self) {
                // SAFETY: the window is ours, made on this thread.
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }

        fn notepad_path() -> std::path::PathBuf {
            let windows = std::env::var_os("SystemRoot").expect("Windows has a folder");
            Path::new(&windows).join("System32").join("notepad.exe")
        }

        #[test]
        fn an_open_program_is_there_once_and_the_shell_and_plinth_are_not() {
            let _alone = crate::front_app::alone();
            // Two windows of one program are still one application.
            let _notepads = [Notepad::open(), Notepad::open()];
            let _own = OwnWindow::open();

            let limit = Instant::now() + Duration::from_secs(20);
            let is_notepad = |open: &OpenApp| open.app.as_str() == "notepad.exe";
            while !WindowsOpenApps.open().iter().any(is_notepad) {
                assert!(Instant::now() < limit, "Notepad never came up");
                std::thread::sleep(Duration::from_millis(100));
            }
            // The second one may take a little longer.
            std::thread::sleep(Duration::from_secs(1));

            let open = WindowsOpenApps.open();
            let notepads: Vec<_> = open.iter().filter(|open| is_notepad(open)).collect();
            assert_eq!(notepads.len(), 1, "{open:?}");
            assert_ne!(notepads[0].label, "");
            assert_ne!(notepads[0].title, "");

            // The desktop is a window of the shell with a title.
            let own = std::env::current_exe().unwrap();
            let own = own.file_name().unwrap().to_string_lossy().to_lowercase();
            for program in ["explorer.exe", own.as_str()] {
                assert!(
                    open.iter().all(|open| open.app.as_str() != program),
                    "{program}: {open:?}"
                );
            }
        }

        #[test]
        fn a_program_is_called_as_its_file_says() {
            let label = WindowsOpenApps.label_of(&notepad_path());
            assert_ne!(label, "");
            // What the file says, not its name.
            assert_ne!(label, "notepad");
            // One that says nothing is called by its name.
            assert_eq!(
                WindowsOpenApps.label_of(Path::new(r"C:\nowhere\somegame.exe")),
                "somegame"
            );
        }
    }
}
