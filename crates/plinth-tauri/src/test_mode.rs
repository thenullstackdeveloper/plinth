//! What only a test build does (the `test-mode` feature, never in the
//! published program): it keeps its data in the folder `PLINTH_TEST_DIR`
//! names, never in the user's, and closes when whoever started it goes.

use std::ffi::OsString;
use std::path::Path;

use plinth_infra::data_dir::DataDir;
use tauri::{AppHandle, Runtime};

/// The folder of a test: an absolute path that exists.
pub const DIR_VARIABLE: &str = "PLINTH_TEST_DIR";
/// The file that takes the keys and launches instead of the system.
pub const RECORD_VARIABLE: &str = "PLINTH_TEST_RECORD";

/// The data folder for the values of the two variables, or why a test build
/// does not start with them.
pub fn data_dir(dir: Option<OsString>, record: Option<OsString>) -> Result<DataDir, String> {
    let dir = dir.ok_or_else(|| format!("{DIR_VARIABLE} is not set"))?;
    let data = DataDir::test(Path::new(&dir)).map_err(|e| format!("{DIR_VARIABLE}: {e}"))?;
    if record.is_some() {
        return Err(format!("{RECORD_VARIABLE} is not supported yet"));
    }
    Ok(data)
}

/// The data folder of this process. Without a valid one it ends here, with
/// code 2 and the reason: a test build never falls back on the user's data.
pub fn data_dir_or_exit() -> DataDir {
    match data_dir(
        std::env::var_os(DIR_VARIABLE),
        std::env::var_os(RECORD_VARIABLE),
    ) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("plinth: {e}");
            std::process::exit(2);
        }
    }
}

/// Closes Plinth, as Quit does, when its standard input ends: whoever
/// started it holds the other side of the pipe, and the system closes that
/// side however that process ends.
pub fn quit_with_stdin<R: Runtime>(app: AppHandle<R>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("plinth-test-stdin".into())
        .spawn(move || {
            // An input that cannot be read is one nobody holds.
            let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
            app.exit(0);
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// An empty folder of its own for a test, deleted when it ends, passed
    /// or not.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("plinth-test-mode-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_folder_that_exists_is_the_data_folder() {
        let folder = Folder::new("exists");
        let data = data_dir(Some(folder.0.clone().into()), None);
        assert_eq!(data, DataDir::test(&folder.0));
        assert!(data.is_ok(), "{data:?}");
    }

    #[test]
    fn without_a_folder_there_is_no_data_folder() {
        // Never the user's, whatever the other variable says.
        for record in [None, Some("".into()), Some("record.jsonl".into())] {
            assert_eq!(
                data_dir(None, record.clone()),
                Err("PLINTH_TEST_DIR is not set".into()),
                "{record:?}"
            );
        }
    }

    #[test]
    fn a_folder_that_is_refused_says_why() {
        let folder = Folder::new("refused");
        let missing = folder.0.join("missing");
        let file = folder.0.join("file");
        std::fs::write(&file, "").unwrap();
        for (dir, why) in [
            (PathBuf::new(), "the test folder is empty".to_string()),
            (
                PathBuf::from("some/folder"),
                "`some/folder` is not an absolute path".to_string(),
            ),
            (
                missing.clone(),
                format!("`{}` does not exist", missing.display()),
            ),
            (
                file.clone(),
                format!("`{}` is not a folder", file.display()),
            ),
        ] {
            // The folder is looked at first: a record does not hide it.
            for record in [None, Some("".into()), Some("record.jsonl".into())] {
                assert_eq!(
                    data_dir(Some(dir.clone().into()), record.clone()),
                    Err(format!("PLINTH_TEST_DIR: {why}")),
                    "{record:?}"
                );
            }
        }
    }

    #[test]
    fn a_record_is_refused_and_not_written() {
        let folder = Folder::new("record");
        let record = folder.0.join("record.jsonl");
        for record in [OsString::new(), record.into_os_string()] {
            assert_eq!(
                data_dir(Some(folder.0.clone().into()), Some(record.clone())),
                Err("PLINTH_TEST_RECORD is not supported yet".into()),
                "{record:?}"
            );
        }
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }
}
