//! Where a template the user deletes goes: the Recycle Bin of Windows
//! ([`WindowsBin`]), or a folder of Plinth's own on the other systems
//! ([`FolderBin`]).
//!
//! Windows destroys what it cannot recycle: with the bin turned off for the
//! volume, or on a drive without one. [`WindowsBin`] stops it before anything
//! is deleted and says so, and Plinth is the one that asks. What is too big for
//! the bin only Windows knows, after that: it asks then, over the window it is
//! given, and a no leaves everything where it was.

use std::path::{Path, PathBuf};

use plinth_application::{Bin, BinError, Binned};

use crate::template_dir::{free_name, is_gone};

#[cfg(target_os = "windows")]
pub use windows_bin::WindowsBin;

/// A folder that does as a bin: what is put in it keeps its name, or takes the
/// first free one. It has to be on the same volume as what it is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderBin {
    pub folder: PathBuf,
}

/// Whether what was at `path` is gone, once a bin says that it has it: what is still
/// there was not deleted, whatever it says.
pub fn has_gone(path: &Path) -> Result<(), BinError> {
    match is_gone(path) {
        true => Ok(()),
        false => Err(BinError("it is still there".into())),
    }
}

impl Bin for FolderBin {
    fn put(&self, path: &Path, _owner: Option<isize>) -> Result<Binned, BinError> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| BinError(format!("`{}` has no name to keep", path.display())))?;
        let failed = |e: std::io::Error| BinError(e.to_string());
        std::fs::create_dir_all(&self.folder).map_err(failed)?;
        let to = self.folder.join(free_name(&self.folder, name));
        std::fs::rename(path, to).map_err(failed)?;
        Ok(Binned::Done)
    }
}

#[cfg(target_os = "windows")]
mod windows_bin {
    use std::cell::Cell;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::rc::Rc;

    use plinth_application::{Bin, BinError, Binned};
    use windows::core::{implement, Error, Ref, Result, HRESULT, PCWSTR};
    use windows::Win32::Foundation::{ERROR_CANCELLED, E_ABORT, HWND};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
        IShellItem, SHCreateItemFromParsingName, COPYENGINE_E_USER_CANCELLED, FOFX_ADDUNDORECORD,
        FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, TSF_DELETE_RECYCLE_IF_POSSIBLE,
    };

    /// The Recycle Bin of Windows.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WindowsBin;

    impl Bin for WindowsBin {
        fn put(&self, path: &Path, owner: Option<isize>) -> std::result::Result<Binned, BinError> {
            let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
            // Windows would read the path up to there, which is another one.
            if wide.contains(&0) {
                return Err(BinError(format!("`{}` is not a path", path.display())));
            }
            wide.push(0);
            // A thread of its own: `IFileOperation` only works in a
            // single-threaded apartment, and the caller's can be another.
            std::thread::spawn(move || recycle(&wide, owner))
                .join()
                .map_err(|_| BinError("the thread of the bin failed".into()))?
                .map_err(|e| BinError(e.to_string()))
        }
    }

    /// Recycles what is at `path`, which ends in a nul, on a thread that has
    /// not used COM.
    fn recycle(path: &[u16], owner: Option<isize>) -> Result<Binned> {
        // SAFETY: this thread is this function's, and what it starts here is
        // ended below, once everything made in between is dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        let binned = recycle_in_apartment(path, owner);
        // SAFETY: once for the `CoInitializeEx` above, which did not fail.
        unsafe { CoUninitialize() };
        binned
    }

    fn recycle_in_apartment(path: &[u16], owner: Option<isize>) -> Result<Binned> {
        let refused = Rc::new(Cell::new(false));
        let failed = Rc::new(Cell::new(None));
        let sink: IFileOperationProgressSink = OnlyToTheBin {
            refused: refused.clone(),
            failed: failed.clone(),
        }
        .into();
        // SAFETY: COM is started on this thread. `path` ends in a nul and lives
        // until the call returns; a window that is gone is an error of
        // `SetOwnerWindow`; the interfaces are counted by their wrappers.
        let (performed, aborted) = unsafe {
            let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            operation.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOFX_ADDUNDORECORD
                    | FOF_SILENT
                    | FOF_NOCONFIRMATION
                    | FOF_NOERRORUI
                    | FOFX_EARLYFAILURE
                    // If Windows is to destroy it after all, it asks first; and
                    // with a yes the sink still refuses it.
                    | FOF_WANTNUKEWARNING,
            )?;
            if let Some(owner) = owner {
                operation.SetOwnerWindow(HWND(owner as *mut _))?;
            }
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
            operation.DeleteItem(&item, &sink)?;
            (
                operation.PerformOperations(),
                operation.GetAnyOperationsAborted(),
            )
        };
        trace(|| format!("PerformOperations: {performed:?}"));
        trace(|| format!("GetAnyOperationsAborted: {aborted:?}"));
        let aborted = aborted.map(|aborted| aborted.as_bool());
        came_of(refused.get(), performed, aborted, failed.get())
    }

    /// What came of it all: whether something was not let go (`refused`), what
    /// Windows said of the whole (`performed`, `aborted`), and why something of it
    /// could not be deleted (`failed`), which it may say only of that one.
    fn came_of(
        refused: bool,
        performed: Result<()>,
        aborted: Result<bool>,
        failed: Option<HRESULT>,
    ) -> Result<Binned> {
        if refused {
            return Ok(Binned::NoBin);
        }
        // The no of the user is not a failure, whichever way it is told.
        let said_no = |error: &Error| {
            [
                COPYENGINE_E_USER_CANCELLED,
                HRESULT::from_win32(ERROR_CANCELLED.0),
            ]
            .contains(&error.code())
        };
        match performed {
            Err(error) if said_no(&error) => return Ok(Binned::Kept),
            performed => performed?,
        }
        if aborted? {
            return Ok(Binned::Kept);
        }
        // Some of it is not gone, so it is not done.
        failed.map_or(Ok(Binned::Done), |why| Err(why.into()))
    }

    /// Lets something be deleted only if it goes to the bin.
    #[implement(IFileOperationProgressSink)]
    struct OnlyToTheBin {
        /// Something was not let.
        refused: Rc<Cell<bool>>,
        /// Why something could not be deleted.
        failed: Rc<Cell<Option<HRESULT>>>,
    }

    impl IFileOperationProgressSink_Impl for OnlyToTheBin_Impl {
        /// Before each delete. An error cancels it and those left.
        fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
            trace(|| format!("PreDeleteItem: flags {flags:#x}"));
            if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 {
                return Ok(());
            }
            self.refused.set(true);
            Err(E_ABORT.into())
        }

        fn PostDeleteItem(
            &self,
            flags: u32,
            _: Ref<IShellItem>,
            deleted: HRESULT,
            in_the_bin: Ref<IShellItem>,
        ) -> Result<()> {
            trace(|| {
                let binned = !in_the_bin.is_null();
                format!("PostDeleteItem: flags {flags:#x}, {deleted:?}, in the bin: {binned}")
            });
            if deleted.is_err() {
                self.failed.set(Some(deleted));
            }
            Ok(())
        }

        fn StartOperations(&self) -> Result<()> {
            Ok(())
        }

        fn FinishOperations(&self, _: HRESULT) -> Result<()> {
            Ok(())
        }

        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }

        fn PostRenameItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }

        fn PreMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }

        fn PostMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }

        fn PreCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }

        fn PostCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }

        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }

        fn PostNewItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: &PCWSTR,
            _: u32,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }

        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
            Ok(())
        }

        fn ResetTimer(&self) -> Result<()> {
            Ok(())
        }

        fn PauseTimer(&self) -> Result<()> {
            Ok(())
        }

        fn ResumeTimer(&self) -> Result<()> {
            Ok(())
        }
    }

    /// What Windows says on the way, for whoever reads the output of the tests.
    fn trace(what: impl FnOnce() -> String) {
        if cfg!(test) {
            println!("    {}", what());
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::Foundation::{E_ACCESSDENIED, S_OK};

        /// Windows says of each thing what came of it, and of the whole that it went
        /// well: one that could not be deleted is not lost among those that could.
        #[test]
        fn one_that_could_not_be_deleted_is_kept_in_mind() {
            let recycled = TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32;
            for (told, kept) in [
                (vec![], None),
                (vec![S_OK, S_OK], None),
                (vec![E_ACCESSDENIED], Some(E_ACCESSDENIED)),
                (vec![E_ACCESSDENIED, S_OK], Some(E_ACCESSDENIED)),
                (vec![S_OK, E_ACCESSDENIED, S_OK], Some(E_ACCESSDENIED)),
            ] {
                let (refused, failed) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(None)));
                let sink: IFileOperationProgressSink = OnlyToTheBin {
                    refused: refused.clone(),
                    failed: failed.clone(),
                }
                .into();
                for deleted in &told {
                    // SAFETY: it is of this test, which uses it on this thread alone,
                    // and it reads neither of the two things it is not given.
                    unsafe { sink.PostDeleteItem(recycled, None, *deleted, None) }.unwrap();
                }
                assert_eq!((failed.get(), refused.get()), (kept, false), "{told:?}");
            }
        }

        #[test]
        fn what_could_not_be_deleted_is_not_told_as_done() {
            let denied = || Err(Error::from(E_ACCESSDENIED));
            let no = || Err(Error::from(COPYENGINE_E_USER_CANCELLED));
            for (what, came, wanted) in [
                (
                    "all of it",
                    came_of(false, Ok(()), Ok(false), None),
                    Ok(Binned::Done),
                ),
                (
                    "all but one, and the whole went well",
                    came_of(false, Ok(()), Ok(false), Some(E_ACCESSDENIED)),
                    Err(E_ACCESSDENIED),
                ),
                (
                    "none",
                    came_of(false, denied(), Ok(false), None),
                    Err(E_ACCESSDENIED),
                ),
                (
                    "the user said no",
                    came_of(false, no(), Ok(true), None),
                    Ok(Binned::Kept),
                ),
                (
                    "the user said no, told apart",
                    came_of(false, Ok(()), Ok(true), None),
                    Ok(Binned::Kept),
                ),
                (
                    "there is no bin",
                    came_of(true, denied(), Ok(true), Some(E_ABORT)),
                    Ok(Binned::NoBin),
                ),
            ] {
                assert_eq!(came.map_err(|error| error.code()), wanted, "{what}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// An empty folder of its own for a test, deleted when it ends, passed or
    /// not.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("plinth-bin-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let dir = dir.canonicalize().unwrap();
            // The shell does not take a path that starts with `\\?\`.
            let plain = dir.to_str().unwrap().trim_start_matches(r"\\?\");
            Self(PathBuf::from(plain))
        }

        /// A template folder with its pictures in it, one of them `picture`
        /// bytes long.
        fn template(&self, name: &str, picture: usize) -> PathBuf {
            let dir = self.0.join(name);
            std::fs::create_dir_all(dir.join("images")).unwrap();
            std::fs::write(dir.join("template.yaml"), "metadata: {}\n").unwrap();
            std::fs::write(dir.join("images").join("one.png"), vec![7; picture]).unwrap();
            std::fs::write(dir.join("images").join("two.webp"), [0, 159, 146, 150]).unwrap();
            dir
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Everything at `path`: each file with what it holds, by its path from
    /// there, and each folder with nothing. Empty when nothing is there.
    fn all_in(path: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn add(path: &Path, from: &Path, all: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            let name = path.strip_prefix(from).unwrap().to_path_buf();
            if path.is_dir() {
                all.insert(name, None);
                for entry in std::fs::read_dir(path).unwrap() {
                    add(&entry.unwrap().path(), from, all);
                }
            } else if path.exists() {
                all.insert(name, Some(std::fs::read(path).unwrap()));
            }
        }
        let mut all = BTreeMap::new();
        add(path, path, &mut all);
        all
    }

    #[test]
    fn the_folder_bin_keeps_two_of_the_same_name() {
        let folder = Folder::new("two");
        let bin = FolderBin {
            folder: folder.0.join("deleted"),
        };

        let first = folder.template("Mist", 10);
        let of_the_first = all_in(&first);
        assert_eq!(bin.put(&first, None), Ok(Binned::Done));
        assert!(!first.exists());
        let second = folder.template("Mist", 20);
        let of_the_second = all_in(&second);
        assert_eq!(bin.put(&second, None), Ok(Binned::Done));
        assert!(!second.exists());

        assert_ne!(of_the_first, of_the_second);
        assert_eq!(all_in(&bin.folder.join("Mist")), of_the_first);
        assert_eq!(all_in(&bin.folder.join("Mist 2")), of_the_second);
    }

    #[cfg(target_os = "windows")]
    mod on_windows {
        use super::*;
        use std::os::windows::ffi::OsStrExt;
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::mpsc::{channel, RecvTimeoutError};
        use std::time::{Duration, Instant};

        use windows::core::{BOOL, PCWSTR};
        use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, WIN32_ERROR, WPARAM};
        use windows::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegDeleteKeyValueW, RegDeleteKeyW, RegGetValueW, RegOpenKeyExW,
            RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_DWORD, RRF_RT_REG_DWORD,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible, PostMessageW, BM_CLICK,
        };

        /// How long Windows has to answer: a question nobody can see would keep
        /// it for ever.
        const LIMIT: Duration = Duration::from_secs(60);

        /// [`WindowsBin::put`], which fails the test if it does not answer. When
        /// Windows asks, the button `press` of its question is pressed; without
        /// one it must not ask.
        fn put(path: &Path, press: Option<&str>) -> Result<Binned, BinError> {
            println!("  {}", path.display());
            let (tell, told) = channel();
            let to_bin = path.to_path_buf();
            std::thread::spawn(move || tell.send(WindowsBin.put(&to_bin, None)));
            let started = Instant::now();
            let mut has_asked = false;
            let answer = loop {
                match told.recv_timeout(Duration::from_millis(250)) {
                    Ok(answer) => break answer,
                    Err(RecvTimeoutError::Disconnected) => panic!("the bin failed"),
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let open = open_windows();
                assert!(
                    started.elapsed() < LIMIT,
                    "no answer in {LIMIT:?}; windows of this program: {open:?}"
                );
                // A window that is still being made may not take it: again.
                let buttons = open.iter().flat_map(|asks| &asks.buttons);
                for (button, _) in buttons.filter(|(_, text)| Some(text.as_str()) == press) {
                    if !has_asked {
                        println!("    it asks: {open:?}");
                    }
                    has_asked = true;
                    // SAFETY: a message with nothing in it, to a window that may
                    // be gone, which is an error.
                    let _ = unsafe {
                        PostMessageW(
                            Some(HWND(*button as *mut _)),
                            BM_CLICK,
                            WPARAM(0),
                            LPARAM(0),
                        )
                    };
                }
            };
            println!("    answer: {answer:?}");
            assert_eq!(has_asked, press.is_some(), "whether Windows asked");
            answer
        }

        /// A window this program shows: its title, and its buttons, each with
        /// what it says, without the mark of its letter.
        #[derive(Debug)]
        struct Shown {
            #[allow(dead_code, reason = "it is read in what the tests print")]
            title: String,
            buttons: Vec<(isize, String)>,
        }

        /// The windows this program shows.
        fn open_windows() -> Vec<Shown> {
            unsafe extern "system" fn add(window: HWND, all: LPARAM) -> BOOL {
                // SAFETY: `all` is the list of `each`, which nobody else uses
                // meanwhile.
                unsafe { (*(all.0 as *mut Vec<HWND>)).push(window) };
                true.into()
            }
            /// The windows in `parent`, at any depth, or those of the desktop.
            fn each(parent: Option<HWND>) -> Vec<HWND> {
                let mut all: Vec<HWND> = Vec::new();
                let to = LPARAM(&raw mut all as isize);
                // SAFETY: `add` runs only during the call, while `all` lives.
                unsafe {
                    match parent {
                        Some(_) => drop(EnumChildWindows(parent, Some(add), to)),
                        None => drop(EnumWindows(Some(add), to)),
                    }
                }
                all
            }
            let is_shown = |window: &HWND| {
                let mut process = 0;
                // SAFETY: a window that is gone is of no process, and `process`
                // lives until the call returns.
                unsafe {
                    GetWindowThreadProcessId(*window, Some(&mut process));
                    process == std::process::id() && IsWindowVisible(*window).as_bool()
                }
            };
            let text_of = |read: unsafe fn(HWND, &mut [u16]) -> i32, window: HWND| {
                let mut text = [0; 200];
                // SAFETY: `text` lives until the call returns, which is told
                // its length.
                let length = unsafe { read(window, &mut text) };
                String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
            };
            let buttons = |window: HWND| {
                let inside = each(Some(window)).into_iter().filter(is_shown);
                inside
                    .filter(|one| text_of(GetClassNameW, *one) == "Button")
                    .map(|one| {
                        let text = text_of(GetWindowTextW, one).replace('&', "");
                        (one.0 as isize, text)
                    })
                    .collect()
            };
            each(None)
                .into_iter()
                .filter(is_shown)
                .map(|window| Shown {
                    title: text_of(GetWindowTextW, window),
                    buttons: buttons(window),
                })
                .collect()
        }

        fn wide(text: &str) -> Vec<u16> {
            text.encode_utf16().chain(std::iter::once(0)).collect()
        }

        /// `C:\`, the root of the volume of `path`.
        fn root_of(path: &Path) -> PathBuf {
            path.ancestors().last().unwrap().to_path_buf()
        }

        /// What the bin holds that was at one path. When it is dropped, that is
        /// deleted from the bin, and nothing else is.
        struct InTheBin(Vec<(PathBuf, PathBuf)>);

        impl InTheBin {
            /// Each thing in the bin is two of a folder of its volume:
            /// `$R` and some letters, the thing itself, and `$I` and the same
            /// letters, a file that says where it was. It is looked for without
            /// its drive, which a path of the network writes in another way.
            fn from(path: &Path) -> Self {
                let was: Vec<u8> = path
                    .strip_prefix(root_of(path))
                    .unwrap()
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .flat_map(u16::to_le_bytes)
                    .collect();
                let mut found = Vec::new();
                // Not every folder in it is of this user, nor can be read.
                let bins = std::fs::read_dir(root_of(path).join("$Recycle.Bin"));
                for bin in bins.into_iter().flatten().flatten() {
                    let entries = std::fs::read_dir(bin.path());
                    for entry in entries.into_iter().flatten().flatten() {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        let Some(letters) = name.strip_prefix("$I") else {
                            continue;
                        };
                        let says = std::fs::read(entry.path()).unwrap_or_default();
                        // After its version, size and date, all of even length.
                        if says.windows(was.len()).step_by(2).any(|part| part == was) {
                            let thing = bin.path().join(format!("$R{letters}"));
                            found.push((entry.path(), thing));
                        }
                    }
                }
                println!("    in the bin: {found:?}");
                Self(found)
            }

            /// Everything in the only one there is.
            fn whole(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
                assert_eq!(self.0.len(), 1, "it is once in the bin: {:?}", self.0);
                all_in(&self.0[0].1)
            }
        }

        impl Drop for InTheBin {
            fn drop(&mut self) {
                for (says, thing) in &self.0 {
                    let _ = std::fs::remove_file(says);
                    let _ = if thing.is_dir() {
                        std::fs::remove_dir_all(thing)
                    } else {
                        std::fs::remove_file(thing)
                    };
                }
            }
        }

        #[test]
        fn a_folder_goes_to_the_bin_whole() {
            let folder = Folder::new("folder");
            let template = folder.template("Mist", 5000);
            let tried = Tried::new(&template);
            assert_eq!(tried.before.len(), 5, "its pictures too");
            tried.went();
        }

        #[test]
        fn a_file_goes_to_the_bin() {
            let folder = Folder::new("file");
            let template = folder.0.join("Mist.yaml");
            std::fs::write(&template, "metadata: {}\n").unwrap();
            Tried::new(&template).went();
        }

        #[test]
        fn one_that_another_has_open_stays_whole_and_it_is_told() {
            let folder = Folder::new("open");
            let template = folder.template("Mist", 5000);
            let file = folder.0.join("Mist.yaml");
            std::fs::write(&file, "metadata: {}\n").unwrap();

            let inside = template.join("images").join("one.png");
            let tried = [(&template, &inside), (&file, &file)].map(|(path, open)| {
                // Others can read it meanwhile (`FILE_SHARE_READ`), not move it.
                let held = std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(1)
                    .open(open)
                    .unwrap();
                let tried = Tried::new(path);
                drop(held);
                tried
            });

            for tried in tried {
                tried.stayed();
                assert!(tried.answer.is_err(), "{:?}", tried.answer);
            }
        }

        /// A junction in it goes with it, as the link it is, and what it leads to stays
        /// whole: neither is it in the bin nor is anything of it gone.
        #[test]
        fn what_a_junction_leads_to_stays() {
            let folder = Folder::new("junction");
            let outside = folder.template("Outside", 5000);
            let there = all_in(&outside);
            let template = folder.template("Mist", 5000);
            // `mklink /J` makes one without any privilege.
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(template.join("linked"))
                .arg(&outside)
                .status()
                .unwrap();
            assert!(made.success(), "mklink /J failed");

            assert_eq!(put(&template, None), Ok(Binned::Done));
            assert!(std::fs::symlink_metadata(&template).is_err());
            assert_eq!(all_in(&outside), there);

            // Nor does it go when it is deleted from the bin.
            let bin = InTheBin::from(&template);
            assert_eq!(bin.0.len(), 1, "{:?}", bin.0);
            let link = std::fs::symlink_metadata(bin.0[0].1.join("linked"));
            assert!(link.is_ok_and(|link| link.file_type().is_symlink()));
            drop(bin);
            assert_eq!(all_in(&outside), there);
        }

        /// What was at a path before it was put in the bin, and what came of it.
        struct Tried<'a> {
            path: &'a Path,
            before: BTreeMap<PathBuf, Option<Vec<u8>>>,
            answer: Result<Binned, BinError>,
            bin: InTheBin,
        }

        impl<'a> Tried<'a> {
            fn new(path: &'a Path) -> Self {
                Self::pressing(path, None)
            }

            /// Windows asks, and the button `press` is the answer.
            fn pressing(path: &'a Path, press: Option<&str>) -> Self {
                let before = all_in(path);
                assert!(!before.is_empty());
                let answer = put(path, press);
                Self {
                    path,
                    before,
                    answer,
                    bin: InTheBin::from(path),
                }
            }

            /// All of it is where it was, and none in the bin.
            fn stayed(&self) {
                assert_eq!(all_in(self.path), self.before, "{:?}", self.answer);
                assert!(self.bin.0.is_empty(), "{:?}", self.bin.0);
            }

            /// All of it is in the bin, and none where it was.
            fn went(&self) {
                assert_eq!(self.answer, Ok(Binned::Done));
                assert!(!self.path.exists());
                assert_eq!(self.bin.whole(), self.before);
            }

            /// Whatever the answer is, it is true and nothing is lost.
            fn is_not_lost(&self) {
                if self.answer == Ok(Binned::Done) {
                    self.went();
                } else {
                    self.stayed();
                }
            }
        }

        /// The settings of the bin of a volume, in the registry of the user,
        /// until it is dropped: then they are as they were, passed or not.
        struct BinSettings {
            key: String,
            before: [(&'static str, Option<u32>); 2],
            /// The keys that were not there, the innermost first.
            made: Vec<String>,
        }

        impl BinSettings {
            /// Only on GitHub, whose Windows is thrown away afterwards: these
            /// are the settings of a person anywhere else.
            fn change(path: &Path, nuke_on_delete: u32, max_megabytes: u32) -> Self {
                assert_eq!(
                    std::env::var("GITHUB_ACTIONS").as_deref(),
                    Ok("true"),
                    "this changes the Recycle Bin of the user: it only runs on GitHub"
                );
                let root = wide(root_of(path).to_str().unwrap());
                let mut volume = [0; 64];
                // SAFETY: `root` ends in a nul, and both live until it returns.
                unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut volume) }
                    .unwrap();
                let volume = String::from_utf16_lossy(&volume);
                let id = &volume[volume.find('{').unwrap()..=volume.find('}').unwrap()];

                let explorer = r"Software\Microsoft\Windows\CurrentVersion\Explorer";
                let key = format!(r"{explorer}\BitBucket\Volume\{id}");
                let made = [
                    key.clone(),
                    format!(r"{explorer}\BitBucket\Volume"),
                    format!(r"{explorer}\BitBucket"),
                ]
                .into_iter()
                .filter(|key| !is_key(key))
                .collect();
                let before =
                    ["NukeOnDelete", "MaxCapacity"].map(|name| (name, read_number(&key, name)));
                println!("  {key}, before: {before:?}, made: {made:?}");
                // Made first, so that it puts them back if a write fails.
                let settings = Self { key, before, made };
                for (name, number) in [
                    ("NukeOnDelete", nuke_on_delete),
                    ("MaxCapacity", max_megabytes),
                ] {
                    assert_eq!(settings.write(name, number), ERROR_SUCCESS, "{name}");
                }
                settings.show("set");
                settings
            }

            fn write(&self, name: &str, number: u32) -> WIN32_ERROR {
                let (key, name) = (wide(&self.key), wide(name));
                // SAFETY: both strings end in a nul, `number` has the four
                // bytes that are said, and all live until it returns.
                unsafe {
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        PCWSTR(key.as_ptr()),
                        PCWSTR(name.as_ptr()),
                        REG_DWORD.0,
                        Some((&raw const number).cast()),
                        4,
                    )
                }
            }

            fn show(&self, when: &str) {
                let now = self
                    .before
                    .map(|(name, _)| (name, read_number(&self.key, name)));
                println!("    settings of the bin, {when}: {now:?}");
            }
        }

        impl Drop for BinSettings {
            fn drop(&mut self) {
                self.show("after");
                for (name, number) in self.before {
                    if let Some(number) = number {
                        // `show`, below, says whether it was; a panic here
                        // would leave the rest as it is.
                        let _ = self.write(name, number);
                        continue;
                    }
                    let (key, name) = (wide(&self.key), wide(name));
                    // SAFETY: both end in a nul and live until it returns.
                    let _ = unsafe {
                        RegDeleteKeyValueW(
                            HKEY_CURRENT_USER,
                            PCWSTR(key.as_ptr()),
                            PCWSTR(name.as_ptr()),
                        )
                    };
                }
                for key in &self.made {
                    let key = wide(key);
                    // SAFETY: `key` ends in a nul and lives until it returns.
                    // One with other keys in it is not deleted.
                    let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) };
                }
                self.show("put back");
            }
        }

        fn is_key(key: &str) -> bool {
            let key = wide(key);
            let mut opened = HKEY::default();
            // SAFETY: `key` ends in a nul, and both live until it returns.
            let found = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    None,
                    KEY_QUERY_VALUE,
                    &mut opened,
                )
            } == ERROR_SUCCESS;
            if found {
                // SAFETY: opened above, and closed once.
                let _ = unsafe { RegCloseKey(opened) };
            }
            found
        }

        fn read_number(key: &str, name: &str) -> Option<u32> {
            let (key, name) = (wide(key), wide(name));
            let mut number = 0u32;
            let mut size = 4;
            // SAFETY: both strings end in a nul, `size` is that of `number`,
            // and all live until it returns.
            let read = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(name.as_ptr()),
                    RRF_RT_REG_DWORD,
                    None,
                    Some((&raw mut number).cast()),
                    Some(&mut size),
                )
            };
            (read == ERROR_SUCCESS).then_some(number)
        }

        #[test]
        #[ignore = "changes the Recycle Bin of the user: only on GitHub, on its own"]
        fn without_a_bin_it_is_told_and_stays() {
            let folder = Folder::new("off");
            let _settings = BinSettings::change(&folder.0, 1, 1024);
            let template = folder.template("Mist", 5000);
            let file = folder.0.join("Mist.yaml");
            std::fs::write(&file, "metadata: {}\n").unwrap();

            for tried in [&template, &file].map(|path| Tried::new(path)) {
                tried.stayed();
                assert_eq!(tried.answer, Ok(Binned::NoBin));
            }
        }

        #[test]
        #[ignore = "changes the Recycle Bin of the user: only on GitHub, on its own"]
        fn one_too_big_for_the_bin_stays_with_a_no() {
            let folder = Folder::new("big-no");
            let _settings = BinSettings::change(&folder.0, 0, 1);
            let template = folder.template("Mist", 5 * 1024 * 1024);
            let tried = Tried::pressing(&template, Some("No"));
            tried.stayed();
            assert_eq!(tried.answer, Ok(Binned::Kept));
        }

        /// Windows asks whether to destroy it, and with a yes it comes back to
        /// ask for each thing before deleting any: it is refused there.
        #[test]
        #[ignore = "changes the Recycle Bin of the user: only on GitHub, on its own"]
        fn one_too_big_for_the_bin_stays_after_a_yes_too() {
            let folder = Folder::new("big-yes");
            let _settings = BinSettings::change(&folder.0, 0, 1);
            let template = folder.template("Mist", 5 * 1024 * 1024);
            let tried = Tried::pressing(&template, Some("Yes"));
            tried.stayed();
            assert_eq!(tried.answer, Ok(Binned::NoBin));
        }

        #[test]
        #[ignore = "changes the Recycle Bin of the user: only on GitHub, on its own"]
        fn one_too_big_that_another_has_open_stays_whole_after_a_yes() {
            let folder = Folder::new("big-open");
            let _settings = BinSettings::change(&folder.0, 0, 1);
            let template = folder.template("Mist", 5 * 1024 * 1024);
            // As in `one_that_another_has_open_stays_whole_and_it_is_told`.
            let held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(template.join("images").join("one.png"))
                .unwrap();
            let tried = Tried::pressing(&template, Some("Yes"));
            drop(held);
            tried.stayed();
            assert_ne!(tried.answer, Ok(Binned::Done));
        }

        #[test]
        fn one_with_a_long_path_is_not_lost() {
            let folder = Folder::new("long");
            // The folder has a short path, and what is in it does not.
            let inside = folder.template("Inside", 5000);
            let deep = inside.join("a".repeat(120)).join("b".repeat(120));
            std::fs::create_dir_all(&deep).unwrap();
            std::fs::write(deep.join("three.png"), [1, 2, 3]).unwrap();

            let long = folder.0.join("c".repeat(120)).join("d".repeat(120));
            std::fs::create_dir_all(&long).unwrap();
            std::fs::write(long.join("template.yaml"), "metadata: {}\n").unwrap();

            for tried in [&inside, &long].map(|path| Tried::new(path)) {
                tried.is_not_lost();
            }
        }

        #[test]
        #[ignore = "needs the shares of an administrator, as on GitHub"]
        fn one_on_the_network_is_not_lost() {
            let folder = Folder::new("network");
            let template = folder.template("Mist", 5000);
            // `C:\x` as `\\localhost\C$\x`.
            let shared = template.to_str().unwrap().replacen(':', "$", 1);
            Tried::new(Path::new(&format!(r"\\localhost\{shared}"))).is_not_lost();
        }
    }
}
