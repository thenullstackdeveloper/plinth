//! The folder Plinth keeps its things in, and what goes with it: the user's,
//! or a folder of its own for a test build, so that Plinth never meets the
//! user's settings, templates, launchers or running panel.
//!
//! Nothing here reads the environment: who starts Plinth says which one it is.

use std::path::{Path, PathBuf};

/// The mutex of the user's Plinth. `Local\` keeps it to the user's session:
/// another Windows session can have its own Plinth.
pub const PLINTH_MUTEX: &str = "Local\\Plinth.SingleInstance";

/// Where one Plinth keeps its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    path: PathBuf,
    import: PathBuf,
    test: bool,
}

impl DataDir {
    /// The user's: `dirs::config_dir()/plinth`, which is under
    /// `$XDG_CONFIG_HOME` on Linux, `~/Library/Application Support` on macOS
    /// and `%APPDATA%` on Windows. An import is prepared in the cache folder,
    /// or in this one on a system without it. `None` when the system has no
    /// config folder.
    pub fn user() -> Option<Self> {
        let path = dirs::config_dir()?.join("plinth");
        let import = dirs::cache_dir()
            .map_or_else(|| path.clone(), |cache| cache.join("plinth"))
            .join("import");
        Some(Self {
            path,
            import,
            test: false,
        })
    }

    /// `dir`, the folder of a test: it has to be there, so that a misspelled
    /// one is told instead of made. However it is written, one folder is one
    /// `DataDir`.
    pub fn test(dir: &Path) -> Result<Self, String> {
        let shown = dir.display();
        if dir.as_os_str().is_empty() {
            return Err("the test folder is empty".into());
        }
        if !dir.is_absolute() {
            return Err(format!("`{shown}` is not an absolute path"));
        }
        let path = match dir.canonicalize() {
            Ok(path) => without_verbatim_prefix(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(format!("`{shown}` does not exist"));
            }
            Err(e) => return Err(format!("`{shown}` could not be read: {e}")),
        };
        if !path.is_dir() {
            return Err(format!("`{shown}` is not a folder"));
        }
        Ok(Self {
            import: path.join("import"),
            path,
            test: true,
        })
    }

    /// The folder itself: `prefs.json`, `launchers.json` and `templates/`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where a Stream Deck profile is prepared before the user accepts it.
    pub fn import_dir(&self) -> &Path {
        &self.import
    }

    /// Where what the user deletes goes on a system whose bin Plinth does not
    /// use ([`crate::recycle_bin::FolderBin`]).
    pub fn deleted_dir(&self) -> PathBuf {
        self.path.join("deleted")
    }

    /// Where the webview keeps its own data. `None` for the user's: the
    /// webview's default place.
    pub fn webview_dir(&self) -> Option<PathBuf> {
        self.test.then(|| self.path.join("webview"))
    }

    /// The name of the mutex only one Plinth on this folder can hold.
    pub fn mutex_name(&self) -> String {
        if self.test {
            let hash = fnv1a(self.path.as_os_str().as_encoded_bytes());
            format!("Local\\Plinth.Test.{hash:016x}")
        } else {
            PLINTH_MUTEX.into()
        }
    }
}

/// 64-bit FNV-1a: the same name for the same folder in every build, which
/// the standard hasher does not promise.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// `\\?\C:\…`, as Windows gives a canonical path, as `C:\…`: WebView2 does
/// not take the first for its data folder.
fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    let plain = path
        .to_str()
        .and_then(|path| path.strip_prefix(r"\\?\"))
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
        .map(PathBuf::from);
    plain.unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_fs::FsConfigStore;
    use crate::instance::LockFileInstance;
    use crate::launchers::launchers_path;
    use crate::template_dir::TemplateDir;
    use plinth_application::{ConfigStore, Prefs, SingleInstance};
    use plinth_domain::SidebarSide;

    /// An empty folder of its own for a test, deleted when it ends, passed
    /// or not.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("plinth-data-dir-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// The folder with no link, `.` or short name in its path, and
        /// without the `\\?\` that Windows puts before it.
        fn canonical(&self) -> PathBuf {
            let path = self.0.canonicalize().unwrap();
            match path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
                Some(plain) => PathBuf::from(plain),
                None => path,
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Why `path` is refused.
    fn refusal(path: &Path) -> String {
        DataDir::test(path).expect_err("the folder is refused")
    }

    #[test]
    fn the_user_s_folder_is_where_it_has_always_been() {
        let config = dirs::config_dir().expect("the system has a config folder");
        let cache = dirs::cache_dir().expect("the system has a cache folder");

        let data = DataDir::user().expect("the user has a folder");

        assert_eq!(data.path(), config.join("plinth"));
        assert_eq!(data.import_dir(), cache.join("plinth").join("import"));
        // WebView2 keeps its folder where Tauri puts it.
        assert_eq!(data.webview_dir(), None);
        // Another name would let this Plinth run beside one already installed.
        assert_eq!(data.mutex_name(), "Local\\Plinth.SingleInstance");
        assert_eq!(PLINTH_MUTEX, "Local\\Plinth.SingleInstance");
        assert_eq!(
            TemplateDir::user_in(&data).root(),
            config.join("plinth").join("templates")
        );
        assert_eq!(
            launchers_path(&data),
            config.join("plinth").join("launchers.json")
        );
    }

    #[test]
    fn a_test_folder_has_everything_of_its_own() {
        let folder = Folder::new("own");
        let dir = folder.canonical();

        let data = DataDir::test(&folder.0).unwrap();

        assert_eq!(data.path(), dir);
        assert_eq!(data.import_dir(), dir.join("import"));
        assert_eq!(data.deleted_dir(), dir.join("deleted"));
        assert_eq!(data.webview_dir(), Some(dir.join("webview")));
        assert_eq!(TemplateDir::user_in(&data).root(), dir.join("templates"));
        assert_eq!(launchers_path(&data), dir.join("launchers.json"));

        // The settings and the lock are written in it.
        let prefs = Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: Some("probe/".into()),
            display: Default::default(),
            key_size: Default::default(),
            layout: Default::default(),
            motion: Default::default(),
            moving_pictures: Default::default(),
            keep_mouse_off: false,
            keep_windows_off: false,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
        };
        // Read first: settings found here would be someone else's, and saving
        // would write over them.
        assert!(FsConfigStore::in_dir(&data).load().is_err());
        FsConfigStore::in_dir(&data).save(&prefs).unwrap();
        assert!(dir.join("prefs.json").is_file());
        assert_eq!(FsConfigStore::in_dir(&data).load().ok(), Some(prefs));
        assert!(!dir.join("plinth.lock").exists());
        let lock = LockFileInstance::in_dir(&data).claim();
        assert!(matches!(lock, Ok(Some(_))), "the lock is free");
        assert!(dir.join("plinth.lock").is_file());
        drop(lock);
    }

    #[test]
    fn a_test_folder_has_a_mutex_of_its_own() {
        let (one, other) = (Folder::new("mutex-one"), Folder::new("mutex-other"));

        let name = DataDir::test(&one.0).unwrap().mutex_name();

        let hash = name
            .strip_prefix("Local\\Plinth.Test.")
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(hash.len(), 16, "{name}");
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{name}");
        // The same in every run on the folder, and no other folder's.
        assert_eq!(DataDir::test(&one.0).unwrap().mutex_name(), name);
        assert_ne!(DataDir::test(&other.0).unwrap().mutex_name(), name);
    }

    #[test]
    fn two_spellings_of_a_folder_are_one() {
        let folder = Folder::new("spellings");
        std::fs::create_dir(folder.0.join("inside")).unwrap();
        let data = DataDir::test(&folder.0).unwrap();

        let mut trailing = folder.0.clone().into_os_string();
        trailing.push(std::path::MAIN_SEPARATOR_STR);
        let mut dot = trailing.clone();
        dot.push(".");
        let spellings = [
            PathBuf::from(trailing),
            PathBuf::from(dot),
            folder.0.join("inside").join(".."),
            // Windows does not tell capitals apart.
            #[cfg(target_os = "windows")]
            PathBuf::from(folder.0.to_str().unwrap().to_uppercase()),
        ];
        for spelling in spellings {
            let same = DataDir::test(&spelling).unwrap();
            assert_eq!(same, data, "{}", spelling.display());
            // `Path` skips a final separator when it compares: the text is
            // what the mutex is named after.
            assert_eq!(
                same.path().as_os_str(),
                data.path().as_os_str(),
                "{}",
                spelling.display()
            );
            assert_eq!(
                same.mutex_name(),
                data.mutex_name(),
                "{}",
                spelling.display()
            );
        }
    }

    /// WebView2 does not take a path that starts with `\\?\`.
    #[cfg(target_os = "windows")]
    #[test]
    fn the_path_of_a_test_folder_is_a_plain_one() {
        let folder = Folder::new("plain");
        let data = DataDir::test(&folder.0).unwrap();
        for path in [data.path().to_path_buf(), data.webview_dir().unwrap()] {
            let shown = path.display().to_string();
            assert!(!shown.starts_with(r"\\?\"), "{shown}");
        }
    }

    #[test]
    fn an_empty_path_is_not_a_test_folder() {
        assert_eq!(refusal(Path::new("")), "the test folder is empty");
    }

    #[test]
    fn a_relative_path_is_not_a_test_folder() {
        // `.` exists: what is wrong with it is that it is relative.
        for path in [".", "some/folder"] {
            assert_eq!(
                refusal(Path::new(path)),
                format!("`{path}` is not an absolute path")
            );
        }
    }

    #[test]
    fn a_folder_that_does_not_exist_is_not_a_test_folder() {
        let folder = Folder::new("missing");
        let missing = folder.0.join("missing");
        assert_eq!(
            refusal(&missing),
            format!("`{}` does not exist", missing.display())
        );
        assert!(!missing.exists(), "refusing it does not create it");
    }

    #[test]
    fn a_file_is_not_a_test_folder() {
        let folder = Folder::new("file");
        let file = folder.0.join("prefs.json");
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(
            refusal(&file),
            format!("`{}` is not a folder", file.display())
        );
    }
}
