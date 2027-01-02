//! What only a test build does (the `test-mode` feature, never in the
//! published program): it keeps its data in the folder `PLINTH_TEST_DIR`
//! names, never in the user's; writes the keys and the launchers down in the
//! file `PLINTH_TEST_RECORD` names, if there is one, instead of sending and
//! opening them; waits before it deletes anything while a file says so; runs a script in its pages if it is given one; and closes when whoever started it goes.

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use plinth_application::{Bin, BinError, Binned};
use plinth_domain::LanguageTag;
use plinth_infra::cursor::Rect;
use plinth_infra::data_dir::DataDir;
use plinth_infra::record::Record;
use plinth_infra::window_guard::{Display, Note};
use tauri::{plugin, AppHandle, Builder, Manager, Runtime};

use crate::commands::Outputs;
use crate::tray::{self, TrayMenu, TrayTemplateItems};

/// The folder of a test: an absolute path that exists.
pub const DIR_VARIABLE: &str = "PLINTH_TEST_DIR";
/// The file that takes the keys and the launchers instead of the system.
pub const RECORD_VARIABLE: &str = "PLINTH_TEST_RECORD";
/// With `1`, Plinth settings opens as Plinth starts: a test cannot reach the
/// tray's menu.
pub const SETTINGS_VARIABLE: &str = "PLINTH_TEST_SETTINGS";

/// The languages of the system, in the order of the user (`es-ES,en-US`), in
/// place of those of the machine that runs the test.
pub const LANGUAGE_VARIABLE: &str = "PLINTH_TEST_LANGUAGE";

/// The two displays the window guard takes for those of the computer, that of
/// the panel and the main one, with the panel taken for full screen on the
/// first: the computer of the tests has only one.
/// `panel=0,0,1024,300;main=0,300,1024,468`: the corner of each, its width and
/// its height.
pub const DISPLAYS_VARIABLE: &str = "PLINTH_TEST_DISPLAYS";

/// The file of a script that each page runs before anything of its own: a
/// measure looks at the panel as it would be with something changed.
pub const SCRIPT_VARIABLE: &str = "PLINTH_TEST_SCRIPT";

/// What the file `path`, the one of [`SCRIPT_VARIABLE`], says, if it is set.
pub fn page_script(path: Option<OsString>) -> Result<Option<String>, String> {
    let read = |path| std::fs::read_to_string(path).map_err(|e| format!("{SCRIPT_VARIABLE}: {e}"));
    path.map(read).transpose()
}

/// `builder` with the script of [`page_script`] in its pages, if there is
/// one. If it cannot be read the process ends here, with code 2: without it
/// another thing would be measured.
pub fn with_page_script<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    match page_script(std::env::var_os(SCRIPT_VARIABLE)) {
        Ok(None) => builder,
        Ok(Some(script)) => {
            let plugin = plugin::Builder::<R>::new("plinth-test-page");
            builder.plugin(plugin.js_init_script(script).build())
        }
        Err(e) => {
            eprintln!("plinth: {e}");
            std::process::exit(2);
        }
    }
}

/// The displays `value`, the one of [`DISPLAYS_VARIABLE`], names.
pub fn made_up_displays(value: &str) -> Option<Vec<Display>> {
    let display = |text: &str, name: &str, primary: bool| {
        let numbers = text.strip_prefix(name)?.strip_prefix('=')?;
        let numbers: Vec<i32> = numbers
            .split(',')
            .map(|number| number.parse().ok())
            .collect::<Option<_>>()?;
        let [left, top, width, height] = numbers[..] else {
            return None;
        };
        if width <= 0 || height <= 0 {
            return None;
        }
        let rect = Rect {
            left,
            top,
            right: left.checked_add(width)?,
            bottom: top.checked_add(height)?,
        };
        Some(Display {
            rect,
            work: rect,
            primary,
            dpi: 96,
        })
    };
    let (panel, main) = value.split_once(';')?;
    Some(vec![
        display(panel, "panel", false)?,
        display(main, "main", true)?,
    ])
}

/// [`made_up_displays`] for this process, if the variable is set. If it
/// cannot be read the process ends here, with code 2: on the real displays a
/// test would say nothing.
pub fn displays_or_exit() -> Option<Vec<Display>> {
    let value = std::env::var_os(DISPLAYS_VARIABLE)?;
    let displays = value.to_str().and_then(made_up_displays);
    if displays.is_none() {
        eprintln!("plinth: {DISPLAYS_VARIABLE}: {value:?} is not two displays");
        std::process::exit(2);
    }
    displays
}

/// The file, in the folder of the test, that says what the window guard hears
/// and does: how long Windows takes to put its windows back is only seen on a
/// computer with its displays going off and on.
pub const GUARD_LOG: &str = "windows-off.log";

/// Writes each line of the window guard in the [`GUARD_LOG`] of `data`, after
/// the milliseconds since now, as Plinth starts. What the file already holds
/// stays, and the start has a line too. Without the file nothing is noted.
pub fn guard_note(data: &DataDir) -> Note {
    let path = data.path().join(GUARD_LOG);
    let start = Instant::now();
    let opened = OpenOptions::new().create(true).append(true).open(&path);
    let started = opened.and_then(|mut file| {
        write_line(&mut file, start, "started")?;
        Ok(file)
    });
    match started {
        Ok(file) => Some(Box::new(move |text| {
            let _ = write_line(&mut &file, start, text);
        })),
        Err(e) => {
            eprintln!("plinth: could not write in `{}`: {e}", path.display());
            None
        }
    }
}

/// Writes `text` after the milliseconds since `start`, the whole line at once.
fn write_line(file: &mut impl Write, start: Instant, text: &str) -> std::io::Result<()> {
    file.write_all(format!("{} {text}\n", start.elapsed().as_millis()).as_bytes())
}

/// The languages `value`, the one of [`LANGUAGE_VARIABLE`], names, if it is
/// set.
pub fn system_languages(value: Option<&str>) -> Option<Vec<LanguageTag>> {
    Some(
        value?
            .split(',')
            .filter_map(LanguageTag::from_system)
            .collect(),
    )
}

/// The data folder and the outputs for the values of the two variables, or
/// why a test build does not start with them.
pub fn setup(
    dir: Option<OsString>,
    record: Option<OsString>,
) -> Result<(DataDir, Outputs), String> {
    let dir = dir.ok_or_else(|| format!("{DIR_VARIABLE} is not set"))?;
    let data = DataDir::test(Path::new(&dir)).map_err(|e| format!("{DIR_VARIABLE}: {e}"))?;
    let outputs = match record {
        Some(path) => Outputs::recorded(
            Record::open(Path::new(&path)).map_err(|e| format!("{RECORD_VARIABLE}: {e}"))?,
        ),
        None => Outputs::default(),
    };
    Ok((data, outputs))
}

/// [`setup`] for this process. If it cannot be, it ends here, with code 2
/// and the reason: a test build never falls back on the user's data, nor on
/// sending keys it was asked to write down.
pub fn setup_or_exit() -> (DataDir, Outputs) {
    match setup(
        std::env::var_os(DIR_VARIABLE),
        std::env::var_os(RECORD_VARIABLE),
    ) {
        Ok(setup) => setup,
        Err(e) => {
            eprintln!("plinth: {e}");
            std::process::exit(2);
        }
    }
}

/// The file in the data folder that keeps the bin from taking anything while it is
/// there, as the user does while Windows asks them.
pub const HOLD_BIN_FILE: &str = "hold-the-bin";
/// The one that says that the bin is held.
pub const BIN_HELD_FILE: &str = "bin-held";

/// A bin that takes nothing while [`HOLD_BIN_FILE`] is in `folder`.
struct HoldingBin {
    bin: Arc<dyn Bin>,
    folder: PathBuf,
}

impl Bin for HoldingBin {
    fn put(&self, path: &Path, owner: Option<isize>) -> Result<Binned, BinError> {
        let hold = self.folder.join(HOLD_BIN_FILE);
        if hold.exists() {
            let held = self.folder.join(BIN_HELD_FILE);
            std::fs::write(&held, "").map_err(|e| BinError(e.to_string()))?;
            while hold.exists() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = std::fs::remove_file(held);
        }
        self.bin.put(path, owner)
    }
}

/// `bin`, held while a test wants it to be.
pub fn holding(bin: Arc<dyn Bin>, data: &DataDir) -> Arc<dyn Bin> {
    Arc::new(HoldingBin {
        bin,
        folder: data.path().to_path_buf(),
    })
}

/// Whether `value`, the one of [`SETTINGS_VARIABLE`], asks for the settings.
pub fn wants_settings(value: Option<OsString>) -> bool {
    value.is_some_and(|value| value == "1")
}

/// What a test asks of the tray, which it cannot reach: one line each.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    /// `pick <id>`: pick that item of its menu.
    Pick(String),
    /// `menu`: say the templates in its menu, with `tray: ` before them: the
    /// name of each, whether it is checked and whether it can be picked. Then,
    /// with `tray items: ` before them, the id and the text of the others, and
    /// with `tray submenu: `, the text of the submenu and of each line in it.
    Menu,
}

/// What `line` asks for, or none if it says nothing known.
pub fn parse_ask(line: &str) -> Option<Ask> {
    match line.trim_end().split_once(' ') {
        Some(("pick", id)) => Some(Ask::Pick(id.to_string())),
        None if line.trim_end() == "menu" => Some(Ask::Menu),
        _ => None,
    }
}

/// Does what a test asks of the tray, on the main thread, where the menu's
/// own events come.
fn do_ask<R: Runtime>(app: &AppHandle<R>, ask: Ask) {
    let handle = app.clone();
    let done = app.run_on_main_thread(move || match ask {
        Ask::Pick(id) => tray::on_picked(&handle, &id),
        Ask::Menu => {
            let state = handle.state::<TrayTemplateItems<R>>();
            let Ok(items) = state.0.lock() else { return };
            let said: Vec<(String, bool, bool)> = items
                .iter()
                .map(|item| {
                    let text = item.text().unwrap_or_default();
                    let checked = item.is_checked().unwrap_or(false);
                    (text, checked, item.is_enabled().unwrap_or(true))
                })
                .collect();
            eprintln!("tray: {}", serde_json::json!(said));
            let state = handle.state::<TrayMenu<R>>();
            let Ok(menu) = state.0.lock() else { return };
            let others: Vec<(String, String)> = menu
                .items()
                .unwrap_or_default()
                .iter()
                .filter_map(|item| item.as_menuitem())
                .map(|item| (item.id().0.clone(), item.text().unwrap_or_default()))
                .collect();
            eprintln!("tray items: {}", serde_json::json!(others));
            let submenu = menu.items().unwrap_or_default().into_iter();
            for submenu in submenu.filter_map(|item| item.as_submenu().cloned()) {
                let lines = submenu.items().unwrap_or_default();
                let texts: Vec<String> = std::iter::once(submenu.text())
                    .chain(lines.iter().filter_map(|line| {
                        let plain = line.as_menuitem().map(|item| item.text());
                        plain.or_else(|| line.as_check_menuitem().map(|item| item.text()))
                    }))
                    .map(Result::unwrap_or_default)
                    .collect();
                eprintln!("tray submenu: {}", serde_json::json!(texts));
            }
        }
    });
    if let Err(e) = done {
        eprintln!("plinth: could not reach the tray: {e}");
    }
}

/// Does what each line of its standard input asks ([`Ask`]), and closes
/// Plinth, as Quit does, when it ends: whoever started it holds the other
/// side of the pipe, and the system closes that side however that process
/// ends.
pub fn follow_stdin<R: Runtime>(app: AppHandle<R>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("plinth-test-stdin".into())
        .spawn(move || {
            // An input that cannot be read is one nobody holds.
            for line in std::io::stdin().lines().map_while(Result::ok) {
                if let Some(ask) = parse_ask(&line) {
                    do_ask(&app, ask);
                }
            }
            app.exit(0);
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{answer_button, ButtonInput, Outputs, Sender};
    use crate::panel::{Panel, PANEL_SIZE};
    use crate::press_gate::PressGate;
    use crate::say::UiLanguage;
    use crate::{background::ThreadBackground, watch_once};
    use plinth_application::testing::{FakeClock, InMemoryConfigStore};
    use plinth_application::{InputSender, KeyEvent};
    use plinth_domain::{Gesture, LauncherName, ScanCode};
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::launchers::{LaunchTarget, LauncherEntry, TableLaunchers};
    use plinth_infra::template_dir::TemplatePackage;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Mutex};
    use std::time::Instant;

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

        fn record(&self) -> PathBuf {
            self.0.join("record.txt")
        }

        /// What the record says so far.
        fn recorded(&self) -> String {
            std::fs::read_to_string(self.record()).unwrap()
        }

        /// Where the keys and the launches go with a record in this folder.
        fn outputs(&self) -> Outputs {
            setup(Some(self.0.clone().into()), Some(self.record().into()))
                .map(|(_, outputs)| outputs)
                .unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_languages_of_the_system_are_the_ones_named_in_their_order() {
        let tags = |names: &[&str]| -> Vec<LanguageTag> {
            names
                .iter()
                .map(|name| LanguageTag::from_system(name).unwrap())
                .collect()
        };

        assert_eq!(system_languages(None), None, "those of the machine");
        assert_eq!(
            system_languages(Some("es-ES,en-US")),
            Some(tags(&["es-ES", "en-US"]))
        );
        assert_ne!(
            system_languages(Some("en-US,es-ES")),
            Some(tags(&["es-ES", "en-US"]))
        );
    }

    #[test]
    fn the_script_of_the_page_is_what_its_file_says() {
        let folder = Folder::new("page-script");
        let file = folder.0.join("pace.js");
        std::fs::write(&file, "document.title = 'slow';").unwrap();
        assert_eq!(page_script(None), Ok(None), "the page is as it is");
        let script = page_script(Some(file.clone().into()));
        assert_eq!(script.unwrap().unwrap(), "document.title = 'slow';");
        std::fs::remove_file(&file).unwrap();
        let why = page_script(Some(file.into())).unwrap_err();
        assert!(why.starts_with("PLINTH_TEST_SCRIPT: "), "{why}");
    }

    #[test]
    fn the_displays_made_up_are_that_of_the_panel_and_the_main_one() {
        let display = |left, top, right, bottom, primary| {
            let rect = Rect {
                left,
                top,
                right,
                bottom,
            };
            Display {
                rect,
                work: rect,
                primary,
                dpi: 96,
            }
        };
        assert_eq!(
            made_up_displays("panel=0,0,1024,300;main=0,300,1024,468"),
            Some(vec![
                display(0, 0, 1024, 300, false),
                display(0, 300, 1024, 768, true)
            ])
        );
        assert_eq!(
            made_up_displays("panel=-1920,40,1920,480;main=0,0,5120,1440"),
            Some(vec![
                display(-1920, 40, 0, 520, false),
                display(0, 0, 5120, 1440, true)
            ])
        );
        for wrong in [
            "",
            "panel=0,0,1024,300",
            "main=0,300,1024,468;panel=0,0,1024,300",
            "panel=0,0,1024;main=0,300,1024,468",
            "panel=0,0,1024,300,1;main=0,300,1024,468",
            "panel=0,0,1024,x;main=0,300,1024,468",
            "panel=0,0,0,300;main=0,300,1024,468",
            "panel=0,0,1024,300;main=0,300,1024,-468",
            "panel=2147483647,0,1024,300;main=0,300,1024,468",
        ] {
            assert_eq!(made_up_displays(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_the_window_guard_notes_is_in_the_folder_of_the_test() {
        let folder = Folder::new("guard-note");
        let data = DataDir::test(&folder.0).unwrap();
        // Each line without its milliseconds, which only grow.
        let noted = || {
            let text = std::fs::read_to_string(folder.0.join("windows-off.log")).unwrap();
            assert!(text.ends_with('\n'), "{text}");
            let lines = text.lines().map(|line| {
                let (ms, what) = line.split_once(' ').unwrap();
                (ms.parse::<u64>().unwrap(), what.to_string())
            });
            lines.collect::<Vec<_>>()
        };

        let note = guard_note(&data).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        note("the displays changed");
        note("the wait is over");
        let lines = noted();
        let what: Vec<_> = lines.iter().map(|(_, what)| what.as_str()).collect();
        assert_eq!(
            what,
            ["started", "the displays changed", "the wait is over"]
        );
        assert!(lines[1].0 >= 20, "{lines:?}");
        assert!(lines[2].0 >= lines[1].0, "{lines:?}");

        // Opened again: what it said stays.
        let _again = guard_note(&data).unwrap();
        assert_eq!(noted()[..3], lines);
        assert_eq!(noted().len(), 4);
    }

    #[test]
    fn a_line_asks_for_an_item_or_for_the_menu() {
        let pick = |id: &str| Some(Ask::Pick(id.into()));
        assert_eq!(parse_ask("pick reload\r"), pick("reload"));
        // A template's id can have spaces.
        assert_eq!(
            parse_ask("pick template:my panel.yaml"),
            pick("template:my panel.yaml")
        );
        assert_eq!(parse_ask("menu"), Some(Ask::Menu));
        assert_eq!(parse_ask(""), None);
        assert_eq!(parse_ask("pick"), None);
        assert_eq!(parse_ask("menu now"), None);
    }

    /// A bin that takes all it is given.
    struct Takes;

    impl Bin for Takes {
        fn put(&self, _: &Path, _: Option<isize>) -> Result<Binned, BinError> {
            Ok(Binned::Done)
        }
    }

    #[test]
    fn the_bin_waits_while_its_file_is_there() {
        let folder = Folder::new("bin");
        let data = DataDir::test(&folder.0).unwrap();
        let bin = holding(Arc::new(Takes), &data);
        assert_eq!(bin.put(Path::new("x"), None), Ok(Binned::Done));
        let hold = folder.0.join(HOLD_BIN_FILE);
        let held = folder.0.join(BIN_HELD_FILE);
        std::fs::write(&hold, "").unwrap();
        let (done, wait) = mpsc::channel();
        std::thread::spawn(move || done.send(bin.put(Path::new("x"), None)));
        // It would have ended by then without waiting, and a slow machine only waits longer.
        let early = wait.recv_timeout(Duration::from_millis(300));
        assert_eq!(early, Err(mpsc::RecvTimeoutError::Timeout));
        while !held.exists() {
            std::thread::yield_now();
        }
        std::fs::remove_file(&hold).unwrap();
        assert_eq!(wait.recv().unwrap(), Ok(Binned::Done));
        assert!(!held.exists());
    }

    #[test]
    fn the_settings_open_only_when_asked() {
        assert!(wants_settings(Some("1".into())));
        assert!(!wants_settings(Some("0".into())));
        assert!(!wants_settings(None));
    }

    /// The data folder `setup` gives, or its reason.
    fn data_of(dir: Option<OsString>, record: Option<OsString>) -> Result<DataDir, String> {
        setup(dir, record).map(|(data, _)| data)
    }

    #[test]
    fn a_folder_that_exists_is_the_data_folder() {
        let folder = Folder::new("exists");
        let expected = DataDir::test(&folder.0);
        assert!(expected.is_ok(), "{expected:?}");
        for record in [None, Some(folder.record().into())] {
            let data = data_of(Some(folder.0.clone().into()), record.clone());
            assert_eq!(data, expected, "{record:?}");
        }
    }

    #[test]
    fn without_a_folder_there_is_no_data_folder() {
        let folder = Folder::new("unset");
        // Never the user's, whatever the other variable says.
        for record in [
            None,
            Some("".into()),
            Some("record.txt".into()),
            Some(folder.record().into()),
        ] {
            assert_eq!(
                data_of(None, record.clone()),
                Err("PLINTH_TEST_DIR is not set".into()),
                "{record:?}"
            );
        }
        assert!(!folder.record().exists(), "no record is left behind");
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
            // The folder is looked at first: a record does not hide it, nor is it made.
            for record in [
                None,
                Some("".into()),
                Some("record.txt".into()),
                Some(folder.record().into()),
            ] {
                assert_eq!(
                    data_of(Some(dir.clone().into()), record.clone()),
                    Err(format!("PLINTH_TEST_DIR: {why}")),
                    "{record:?}"
                );
            }
        }
        assert!(!folder.record().exists(), "no record is left behind");
    }

    #[test]
    fn a_record_that_is_refused_says_why() {
        let folder = Folder::new("bad-record");
        let closed = folder.0.join("missing").join("record.txt");
        let system = std::fs::File::create(&closed).unwrap_err();
        for (record, why) in [
            (PathBuf::new(), "the record is empty".to_string()),
            (
                PathBuf::from("no-such-folder/record.txt"),
                "`no-such-folder/record.txt` is not an absolute path".to_string(),
            ),
            (
                closed.clone(),
                format!("`{}` could not be opened: {system}", closed.display()),
            ),
        ] {
            // Never the keys of the system in its place.
            assert_eq!(
                data_of(Some(folder.0.clone().into()), Some(record.into())),
                Err(format!("PLINTH_TEST_RECORD: {why}"))
            );
        }
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    /// The launcher `notes`, and how many times it was opened.
    fn notes() -> (TableLaunchers, Arc<AtomicUsize>) {
        let opened = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&opened);
        let entry = LauncherEntry {
            name: LauncherName::new("notes").unwrap(),
            target: LaunchTarget::Program("notepad.exe".into()),
            args: vec![],
            show: true,
        };
        let table = TableLaunchers::new(
            vec![entry],
            Box::new(move |_, _| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }),
            Box::new(|_| true),
        );
        (table, opened)
    }

    #[test]
    fn without_a_record_the_outputs_are_the_system_s() {
        let folder = Folder::new("system");
        let (_, outputs) = setup(Some(folder.0.clone().into()), None).unwrap();

        // Nothing is sent: the real keys would go to whoever runs the tests.
        assert!(matches!(outputs.sender(), Sender::System(..)));
        assert!(matches!(Outputs::default().sender(), Sender::System(..)));
        // The reader without a keyboard says that every key is down.
        #[cfg(target_os = "windows")]
        assert!(!outputs.key_state().is_down(F));
        let (table, opened) = notes();
        let launchers = outputs.launchers(table);
        launchers
            .launch(&LauncherName::new("notes").unwrap())
            .unwrap();
        assert_eq!(opened.load(Ordering::SeqCst), 1);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    }

    #[cfg(target_os = "windows")]
    const F: ScanCode = ScanCode(33);
    const W: ScanCode = ScanCode(17);

    /// `chord` sends shift+a, `run` holds W, `zoom` repeats Q every 20 ms
    /// and `notes` opens the launcher `notes`.
    const TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "Desktop", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: chord, position: { row: 0, col: 0 }, keys: "shift+a", label: "Chord" }
      - { id: run, position: { row: 0, col: 1 }, hold: "w", label: "Run" }
      - { id: zoom, position: { row: 0, col: 2 }, repeat: { keys: "q", every_ms: 20 }, label: "Zoom" }
      - { id: notes, position: { row: 0, col: 3 }, action: "app.launch:notes", label: "Notes" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    type RecordedPanel =
        Mutex<Panel<Sender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>>;

    /// A panel of `TEMPLATE` with everything it sends and reads from
    /// `outputs`, as the app wires it, and how many times `notes` was opened.
    fn panel_with(outputs: &Outputs) -> (RecordedPanel, Arc<AtomicUsize>) {
        let sender = outputs.sender();
        assert!(
            matches!(sender, Sender::Record(_)),
            "the keys of a test would go to whoever runs it"
        );
        let (table, opened) = notes();
        let mut panel = Panel::new(
            &TemplatePackage::single_file(TEMPLATE),
            StaticKeybindProvider::demo(),
            sender,
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_key_state(outputs.key_state());
        panel.set_launchers(outputs.launchers(table));
        (Mutex::new(panel), opened)
    }

    fn press(panel: &RecordedPanel, id: &str, gesture: Gesture) {
        let seen = panel.lock().unwrap().render().view.key;
        let input = ButtonInput::Press {
            component_id: id,
            view_key: &seen,
            touch: false,
            gesture,
            confirmed: false,
        };
        let answer = answer_button(panel, &PressGate::new(), input, UiLanguage::English).unwrap();
        assert!(answer.is_some(), "the press on {id} is not dropped");
    }

    /// Whether the button `id` shows as running.
    fn is_active(panel: &RecordedPanel, id: &str) -> bool {
        let view = serde_json::to_value(panel.lock().unwrap().render()).unwrap();
        let components = view["view"]["page"]["components"].as_array().unwrap();
        let button = components.iter().find(|c| c["id"] == id).unwrap();
        button.get("active").is_some()
    }

    #[test]
    fn with_a_record_no_key_is_sent() {
        let folder = Folder::new("keys");
        let outputs = folder.outputs();
        let (panel, _) = panel_with(&outputs);
        assert_eq!(folder.recorded(), "");

        press(&panel, "chord", Gesture::Tap);

        let chord = "key 42 down\nkey 30 down\nkey 30 up\nkey 42 up\n";
        assert_eq!(folder.recorded(), chord);
        // Every sender writes in the one record, the ones of a copy too.
        let copy = outputs.clone().sender();
        assert!(matches!(copy, Sender::Record(_)));
        copy.emit(&[KeyEvent::down(W)]).unwrap();
        assert_eq!(folder.recorded(), format!("{chord}key 17 down\n"));
    }

    #[test]
    fn with_a_record_nothing_is_opened() {
        let folder = Folder::new("launch");
        // The button is on the panel, as without a record.
        let (panel, opened) = panel_with(&folder.outputs());

        press(&panel, "notes", Gesture::Tap);

        assert_eq!(folder.recorded(), "open notes\n");
        assert_eq!(opened.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_held_key_stays_held_with_a_record() {
        let folder = Folder::new("hold");
        let (panel, _) = panel_with(&folder.outputs());
        let emitted = std::cell::Cell::new(0);
        let watch = || watch_once(&panel, || emitted.set(emitted.get() + 1));

        press(&panel, "run", Gesture::Tap);

        // The keyboard has the key up all the time, and two looks at it
        // would forget the hold.
        for look in 1..=5 {
            assert!(watch(), "look {look}");
        }
        assert_eq!(emitted.get(), 0);
        assert!(is_active(&panel, "run"));
        assert_eq!(folder.recorded(), "key 17 down\n");

        // The button lets it go, not the watch.
        press(&panel, "run", Gesture::Tap);
        assert_eq!(folder.recorded(), "key 17 down\nkey 17 up\n");
        assert!(!is_active(&panel, "run"));
        assert!(!watch());
    }

    #[test]
    fn a_repeat_is_recorded_too() {
        let folder = Folder::new("repeat");
        let outputs = folder.outputs();
        let (panel, _) = panel_with(&outputs);
        let (failed, failures) = mpsc::channel();
        let background = ThreadBackground::new(move || outputs.sender(), failed, Arc::new(|| {}));
        panel.lock().unwrap().set_background(Arc::new(background));

        press(&panel, "zoom", Gesture::Down);

        let round = "key 16 down\nkey 16 up\n";
        let limit = Instant::now() + Duration::from_secs(5);
        while folder.recorded().len() < round.len() * 3 {
            assert!(Instant::now() < limit, "{}", folder.recorded());
            std::thread::sleep(Duration::from_millis(5));
        }
        let release = ButtonInput::Release {
            component_id: "zoom",
        };
        answer_button(&panel, &PressGate::new(), release, UiLanguage::English).unwrap();
        let background = panel.lock().unwrap().background();
        background.stop_all();

        // Whole rounds and nothing else, with the key up at the end.
        let recorded = folder.recorded();
        let rounds = recorded.len() / round.len();
        assert_eq!(recorded, round.repeat(rounds));
        assert!(failures.try_recv().is_err(), "no send failed");
    }
}
