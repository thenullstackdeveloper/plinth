//! Writes down what the panel would do, instead of doing it: a line for
//! every key event and for every launcher opened. A test build measures and
//! presses buttons with it on a computer somebody is using.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::ports::{LaunchError, Launchers};
use plinth_application::{InputError, InputSender, KeyEvent, KeyValue};
use plinth_domain::LauncherName;

use crate::launchers::{not_shown, TableLaunchers};

/// The file everything is written to, shared by all that write.
#[derive(Clone, Debug)]
pub struct Record(Arc<Mutex<File>>);

impl Record {
    /// Opens the file at `path`, an absolute one, or creates it. What it
    /// already holds stays.
    pub fn open(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        if path.as_os_str().is_empty() {
            return Err("the record is empty".into());
        }
        if !path.is_absolute() {
            return Err(format!("`{shown}` is not an absolute path"));
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("`{shown}` could not be opened: {e}"))?;
        Ok(Self(Arc::new(Mutex::new(file))))
    }

    /// Writes whole lines at once, so those of two writers never mix. The
    /// file has no buffer: whoever reads it sees them at once.
    fn write(&self, lines: &str) -> std::io::Result<()> {
        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        file.write_all(lines.as_bytes())
    }
}

impl InputSender for Record {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        let lines: String = events
            .iter()
            .map(|event| {
                let value = match event.value {
                    KeyValue::Down => "down",
                    KeyValue::Up => "up",
                };
                format!("key {} {value}\n", event.code.0)
            })
            .collect();
        self.write(&lines)
            .map_err(|e| InputError::System(format!("could not write the record: {e}")))
    }
}

/// Launchers that show the same buttons as `inner` and only write down which
/// one would open.
pub struct RecordedLaunchers {
    inner: TableLaunchers,
    record: Record,
}

impl RecordedLaunchers {
    pub fn new(inner: TableLaunchers, record: Record) -> Self {
        Self { inner, record }
    }
}

impl Launchers for RecordedLaunchers {
    fn shows(&self, name: &LauncherName) -> bool {
        self.inner.shows(name)
    }

    fn names(&self) -> Vec<LauncherName> {
        self.inner.names()
    }

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        if !self.inner.shows(name) {
            return Err(not_shown(name));
        }
        self.record
            .write(&format!("open {name}\n"))
            .map_err(|e| LaunchError::NotOpened {
                name: name.clone(),
                why: format!("could not write the record: {e}"),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launchers::{LaunchTarget, LauncherEntry, TableLaunchers};
    use plinth_application::{InputSender, KeyEvent, Launchers};
    use plinth_domain::{LauncherName, ScanCode};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};

    const M: ScanCode = ScanCode(50);
    const SHIFT: ScanCode = ScanCode(42);

    /// An empty folder of its own for a test, deleted when it ends, passed
    /// or not.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("plinth-record-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn record(&self) -> PathBuf {
            self.0.join("record.txt")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    /// Why `path` is refused.
    fn refusal(path: &Path) -> String {
        Record::open(path).expect_err("the record is refused")
    }

    #[test]
    fn a_key_event_is_a_line() {
        let folder = Folder::new("lines");
        let record = Record::open(&folder.record()).unwrap();
        assert_eq!(read(&folder.record()), "", "opening it writes nothing");

        record
            .emit(&[KeyEvent::down(SHIFT), KeyEvent::down(M)])
            .unwrap();
        // The record is still open: whoever reads the file sees it already.
        assert_eq!(read(&folder.record()), "key 42 down\nkey 50 down\n");

        record
            .emit(&[KeyEvent::up(M), KeyEvent::up(SHIFT)])
            .unwrap();
        assert_eq!(
            read(&folder.record()),
            "key 42 down\nkey 50 down\nkey 50 up\nkey 42 up\n"
        );
    }

    #[test]
    fn a_record_that_is_there_is_kept_and_added_to() {
        let folder = Folder::new("kept");
        std::fs::write(folder.record(), "key 1 up\n").unwrap();

        let record = Record::open(&folder.record()).unwrap();
        record.emit(&[KeyEvent::down(M)]).unwrap();

        assert_eq!(read(&folder.record()), "key 1 up\nkey 50 down\n");
    }

    #[test]
    fn a_batch_never_mixes_with_another() {
        const SENDERS: u16 = 4;
        const BATCHES: usize = 200;
        const PRESSES: usize = 8;
        let folder = Folder::new("batches");
        let record = Record::open(&folder.record()).unwrap();
        let start = Barrier::new(usize::from(SENDERS));

        std::thread::scope(|scope| {
            for code in 1..=SENDERS {
                let (record, start) = (record.clone(), &start);
                scope.spawn(move || {
                    let code = ScanCode(code);
                    let batch = [KeyEvent::down(code), KeyEvent::up(code)].repeat(PRESSES);
                    start.wait();
                    for _ in 0..BATCHES {
                        record.emit(&batch).unwrap();
                        // Lets the others in between one batch and the next.
                        std::thread::yield_now();
                    }
                });
            }
        });

        let text = read(&folder.record());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines.len(),
            usize::from(SENDERS) * BATCHES * PRESSES * 2,
            "no line is lost"
        );
        for batch in lines.chunks(PRESSES * 2) {
            let code = batch[0].split(' ').nth(1).unwrap();
            let press = [format!("key {code} down"), format!("key {code} up")];
            assert_eq!(batch.join("\n"), vec![press.join("\n"); PRESSES].join("\n"));
        }
    }

    #[test]
    fn an_empty_path_is_not_a_record() {
        assert_eq!(refusal(Path::new("")), "the record is empty");
    }

    #[test]
    fn a_relative_path_is_not_a_record() {
        // In a folder that is not there, so that one that took it would leave no file.
        let path = Path::new("no-such-folder/record.txt");
        assert_eq!(
            refusal(path),
            "`no-such-folder/record.txt` is not an absolute path"
        );
    }

    #[test]
    fn a_record_that_cannot_be_opened_says_why() {
        let folder = Folder::new("closed");
        let missing = folder.0.join("missing");
        let path = missing.join("record.txt");
        // What the system says of such a file.
        let why = std::fs::File::create(&path).unwrap_err();

        assert_eq!(
            refusal(&path),
            format!("`{}` could not be opened: {why}", path.display())
        );
        assert!(!missing.exists(), "refusing it does not create its folder");
        // A folder is not a file to write in.
        let said = refusal(&folder.0);
        let start = format!("`{}` could not be opened: ", folder.0.display());
        assert!(
            said.len() > start.len() && said.starts_with(&start),
            "{said}"
        );
    }

    fn name(name: &str) -> LauncherName {
        LauncherName::new(name).unwrap()
    }

    /// `notes`, which opens, `hidden`, which the user hides, and `gone`,
    /// whose program is not there; and how many were opened.
    fn table() -> (TableLaunchers, Arc<AtomicUsize>) {
        let entry = |launcher: &str, target: &str, show| LauncherEntry {
            name: name(launcher),
            target: LaunchTarget::parse(target).unwrap(),
            args: vec!["a.txt".into()],
            show,
        };
        let opened = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&opened);
        let table = TableLaunchers::new(
            vec![
                entry("notes", "notepad.exe", true),
                entry("hidden", "calc.exe", false),
                entry("gone", "gone.exe", true),
            ],
            Box::new(move |_, _| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }),
            Box::new(|target| target.as_str() != "gone.exe"),
        );
        (table, opened)
    }

    #[test]
    fn a_launch_is_a_line_and_opens_nothing() {
        let folder = Folder::new("launch");
        let record = Record::open(&folder.record()).unwrap();
        let (table, opened) = table();
        let launchers = RecordedLaunchers::new(table, record.clone());

        // With the keys, in the order they came.
        record.emit(&[KeyEvent::down(M)]).unwrap();
        launchers.launch(&name("notes")).unwrap();
        record.emit(&[KeyEvent::up(M)]).unwrap();

        // Its name and nothing of its target.
        assert_eq!(
            read(&folder.record()),
            "key 50 down\nopen notes\nkey 50 up\n"
        );
        assert_eq!(opened.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_launcher_shows_with_a_record_as_without_it() {
        let folder = Folder::new("shows");
        let launchers = RecordedLaunchers::new(table().0, Record::open(&folder.record()).unwrap());
        let plain = table().0;

        assert!(launchers.shows(&name("notes")));
        for hidden in ["hidden", "gone", "unknown"] {
            let hidden = name(hidden);
            assert!(!launchers.shows(&hidden), "{hidden}");
            // The same error as without a record, and no line.
            let why = plain.launch(&hidden).unwrap_err().to_string();
            assert_eq!(launchers.launch(&hidden).unwrap_err().to_string(), why);
        }
        assert_eq!(read(&folder.record()), "");
    }
}
