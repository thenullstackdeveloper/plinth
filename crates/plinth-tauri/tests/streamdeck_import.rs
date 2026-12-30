//! Importing a Stream Deck profile, without the dialogs or the window: the
//! largest grid of the panel, the template a profile makes as the panel
//! checks it, and the work folder and the folder the user picks as
//! `prepare_import`, `finish_import` and `cancel_import` leave them, with
//! `launchers.json`. Every profile is made here with `ProfileBuilder`, and
//! so is the demonstration profile kept with the sources, which a test
//! compares with what it builds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use plinth_application::ports::{KeySize, Layout};
use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
use plinth_application::GameKeybindProvider;
use plinth_domain::template::{ImportApp, ImportedFrom};
use plinth_domain::theme::PanelSize;
use plinth_domain::{ImageOrigin, LanguageTag, Template};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::launchers::{
    default_launchers, read_launchers, LaunchTarget, LauncherEntry, LAUNCHERS_FILE,
};
use plinth_infra::streamdeck::testing::{
    action, back_to_parent, delay, folder_uuid, go_to_page, hotkey, hotkey_on_windows,
    hotkey_slots, hotkey_switch, multi_action, next_page, open_folder, png, png_of_len, titled,
    with_image, with_plugin, with_settings, with_state, with_titles, PageBuilder, ProfileBuilder,
    Slot,
};
use plinth_infra::streamdeck::{
    read_profile, translate, ImportOptions, LaunchKind, NoteReason, ProposedLauncher, SdOs,
};
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_tauri_lib::import::{
    cancel_import, finish_import, import_key, import_summary_of, max_grid, prepare, prepare_import,
    save_report_with, ImportError, ImportReady, PendingImport, ProfilePicker, REPORT_FILE,
};
use plinth_tauri_lib::panel::{NavIntentDto, Panel, PANEL_SIZE};
use plinth_tauri_lib::say::UiLanguage;
use plinth_tauri_lib::templates::{check_template, TemplateFolders};
use serde_json::{json, Value};

/// A fresh folder for `test` under the system's temp folder, with
/// `profiles/`, `staging/`, `my templates/` and `elsewhere/` in it.
struct Folders {
    root: PathBuf,
}

impl Folders {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "plinth-streamdeck-import-{}-{test}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["profiles", "staging", "my templates", "elsewhere"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        Self { root }
    }

    fn profiles(&self) -> PathBuf {
        self.root.join("profiles")
    }

    fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn my_templates(&self) -> PathBuf {
        self.root.join("my templates")
    }

    /// The two folders of templates: `my templates/`, and none of Plinth's.
    fn templates(&self) -> TemplateFolders {
        TemplateFolders {
            builtin: TemplateDir::new(self.root.join("builtin")),
            user: TemplateDir::new(self.my_templates()),
        }
    }

    fn elsewhere(&self) -> PathBuf {
        self.root.join("elsewhere")
    }

    /// Writes `bytes` as `profiles/<name>` and gives its path.
    fn profile(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.profiles().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A Stream Deck of 3×5 keys, every key a shortcut, and a plugin's key on
/// a second page with a shortcut.
fn mesh() -> ProfileBuilder {
    let mut full = PageBuilder::new();
    for row in 0..3u8 {
        for col in 0..5u8 {
            full = full.key(col, row, hotkey(Slot::qt(0x41 + i64::from(row * 5 + col))));
        }
    }
    let weather = with_settings(
        with_plugin(
            titled(action("com.example.weather.now", "Weather"), "Sky"),
            "Weather",
            "com.example.weather",
        ),
        json!({ "city": "Madrid" }),
    );
    ProfileBuilder::v3()
        .name("MESH")
        .model("20GBA9901")
        .page(full)
        .page(
            PageBuilder::new()
                .key(0, 0, titled(hotkey(Slot::qt(68).ctrl()), "Dash"))
                .key(1, 0, weather),
        )
}

/// A Stream Deck of 3×5 keys in format 2.0, made on Windows: letters on
/// the first two rows and the numpad on the third, by their virtual keys.
fn lights() -> ProfileBuilder {
    let mut full = PageBuilder::new();
    for row in 0..3u8 {
        for col in 0..5u8 {
            let slot = if row < 2 {
                let letter = 0x41 + i64::from(row * 5 + col);
                Slot::qt(letter).vk(letter)
            } else {
                // `Key_0`… for Qt, `VK_NUMPAD0`… for Windows.
                Slot::qt(0x30 + i64::from(col)).vk(96 + i64::from(col))
            };
            full = full.key(col, row, hotkey_on_windows(slot));
        }
    }
    ProfileBuilder::v2()
        .name("Lights")
        .model("20GAA9901")
        .page(full)
}

/// A page of `rows` by `cols` keys, every key a letter.
fn full_page(rows: u8, cols: u8) -> PageBuilder {
    let mut page = PageBuilder::new();
    for row in 0..rows {
        for col in 0..cols {
            page = page.key(
                col,
                row,
                hotkey(Slot::qt(0x41 + i64::from(row * cols + col) % 26)),
            );
        }
    }
    page
}

/// Why `package` does not load as the panel loads it, or does not fit it with
/// keys of `key`, which the panel's own check, made with the smallest ones,
/// does not say.
fn fits_keys(package: &TemplatePackage, key: KeySize) -> Result<(), String> {
    check_template(package, PANEL_SIZE).map_err(|e| e.to_string())?;
    FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(package)
        .unwrap()
        .check_fit_keys(PANEL_SIZE, key.px())
        .map_err(|e| e.to_string())
}

/// `profile` translated for the panel with `key` and checked as the panel
/// checks a template, and with keys of `key`; once it passes, the ids of its pages, those of
/// `pages` and then those of each folder.
fn checked(profile: &ProfileBuilder, key: KeySize) -> Result<Vec<String>, String> {
    let (max_rows, max_cols) = max_grid(PANEL_SIZE, key);
    let options = ImportOptions {
        max_rows,
        max_cols,
        launchers: Vec::new(),
    };
    let translation = translate(&read_profile(&profile.build()).unwrap(), &options).unwrap();
    let pages = translation.pages as usize;
    let package = TemplatePackage::single_file(translation.yaml);
    fits_keys(&package, key)?;
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    let ids: Vec<String> = template
        .pages()
        .iter()
        .chain(template.folders().iter().flat_map(|folder| folder.pages()))
        .map(|page| page.id().as_str().to_string())
        .collect();
    assert_eq!(ids.len(), pages);
    Ok(ids)
}

/// A Stream Deck XL: its first page full, a key on the second that opens a
/// full folder, whose only way back is its first key.
fn four_by_eight() -> ProfileBuilder {
    ProfileBuilder::v3()
        .model("20GAT9902")
        .page(full_page(4, 8))
        .page(
            PageBuilder::new()
                .key(0, 0, titled(open_folder(&folder_uuid(1)), "Tools"))
                .key(7, 3, go_to_page(1)),
        )
        .folder(full_page(4, 8).key(0, 0, back_to_parent()))
}

#[test]
fn a_profile_is_split_for_the_keys_the_layout_uses() {
    // `Large` keys saved: they only count with `Fixed keys`.
    let folders = Folders::new("layouts");
    let path = folders.profile("XL.streamDeckProfile", &four_by_eight().build());
    for (layout, key, pages) in [
        (Layout::Fill, KeySize::Small, 3),
        (Layout::FixedKeys, KeySize::Large, 10),
    ] {
        let pending = prepare_import(
            &path,
            PANEL_SIZE,
            import_key(layout, KeySize::Large),
            Vec::new(),
            &folders.staging(),
        )
        .unwrap();
        assert_eq!(pending.translation.pages, pages, "{layout:?}");
        let package = TemplatePackage::single_file(pending.translation.yaml.as_str());
        assert_eq!(fits_keys(&package, key), Ok(()), "{layout:?}");
        cancel_import(pending);
    }
}

#[test]
fn a_profile_of_four_by_eight_with_a_folder_loads_split_with_every_key_size() {
    let profile = four_by_eight();
    let s = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let two_parts = s(&[
        "page_1a",
        "page_1b",
        "page_2a",
        "page_2b",
        "folder_1_p1a",
        "folder_1_p1b",
    ]);
    // With small keys, 4×10, every page fits whole.
    assert_eq!(
        checked(&profile, KeySize::Small),
        Ok(s(&["page_1", "page_2", "folder_1_p1"]))
    );
    // With medium keys, 3×8: two parts of each page, three rows and one.
    assert_eq!(checked(&profile, KeySize::Medium), Ok(two_parts));
    // With large keys, 2×7: four parts of each full page, and the folder's
    // last three have the sidebar's `Back` and `Home` as their way back.
    assert_eq!(
        checked(&profile, KeySize::Large),
        Ok(s(&[
            "page_1a",
            "page_1b",
            "page_1c",
            "page_1d",
            "page_2a",
            "page_2b",
            "folder_1_p1a",
            "folder_1_p1b",
            "folder_1_p1c",
            "folder_1_p1d",
        ]))
    );
}

#[test]
fn a_profile_of_eight_by_eight_loads_split_with_every_key_size() {
    // A Stream Deck Mobile: 8×8 keys.
    let profile = ProfileBuilder::v3()
        .model("VSD2/WiFi")
        .page(full_page(8, 8));
    let ids = |n: usize| -> Vec<String> {
        (0..n)
            .map(|part| format!("page_1{}", char::from(b'a' + u8::try_from(part).unwrap())))
            .collect()
    };
    // Bands of 4 rows (4 + 4) by one block of 10 columns.
    assert_eq!(checked(&profile, KeySize::Small), Ok(ids(2)));
    // Bands of 3 rows (3 + 3 + 2) by one block of 8 columns.
    assert_eq!(checked(&profile, KeySize::Medium), Ok(ids(3)));
    // Bands of 2 rows (four) by blocks of 7 and 1 columns.
    assert_eq!(checked(&profile, KeySize::Large), Ok(ids(8)));
}

#[test]
fn multi_actions_and_buttons_of_two_states_load_with_every_key_size() {
    let ctrl = |qt: i64| hotkey(Slot::qt(qt).ctrl());
    let (c, v, m) = (67, 86, 77);
    let copy_wait_paste = |ms: i64| multi_action(vec![ctrl(c), delay(ms), ctrl(v)]);
    let weather = with_plugin(
        action("com.example.weather.now", "Weather"),
        "Weather",
        "com.example.weather",
    );
    let many: Vec<Value> = (0..17).map(|n| hotkey(Slot::qt(0x41 + n))).collect();
    let profile = ProfileBuilder::v3().model("20GBA9901").page(
        PageBuilder::new()
            .key(0, 0, copy_wait_paste(200))
            .key(1, 0, multi_action(vec![hotkey(Slot::qt(68)), delay(500)]))
            // Two chords of 120 ms and 2760 ms: 3000 ms, as long as a press
            // may take; with 2761 ms, the panel would refuse the template.
            .key(2, 0, copy_wait_paste(2760))
            .key(3, 0, copy_wait_paste(2761))
            .key(4, 0, copy_wait_paste(11_300))
            .key(0, 1, multi_action(vec![ctrl(c), weather]))
            .key(1, 1, multi_action(vec![ctrl(c), next_page()]))
            .key(2, 1, multi_action(many))
            .key(
                3,
                1,
                multi_action(vec![ctrl(c), delay(1450), delay(1450), ctrl(v)]),
            )
            .key(
                4,
                1,
                with_titles(
                    hotkey_switch(Slot::qt(m), Slot::qt(m)),
                    &[Some("Walk"), Some("Mount")],
                ),
            )
            .key(
                0,
                2,
                with_titles(
                    hotkey_switch(Slot::qt(m), Slot::qt(78)),
                    &[Some("Walk"), None],
                ),
            ),
    );
    let translation = translate(
        &read_profile(&profile.build()).unwrap(),
        &ImportOptions {
            max_rows: 3,
            max_cols: 10,
            launchers: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(translation.buttons, 5);
    assert!(translation.yaml.contains("wait_ms: 2760"));
    assert!(!translation.yaml.contains("wait_ms: 2761"));
    let left_out = translation
        .notes
        .iter()
        .filter(|note| matches!(note.reason, NoteReason::StepsDontFit { .. }))
        .count();
    assert_eq!(left_out, 6, "{:?}", translation.notes);
    for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
        assert!(
            checked(&profile, key).is_ok(),
            "{key:?}: {:?}",
            checked(&profile, key)
        );
    }
}

fn prepared(folders: &Folders, key: KeySize) -> PendingImport {
    let path = folders.profile("MESH.streamDeckProfile", &mesh().build());
    prepare_import(&path, PANEL_SIZE, key, Vec::new(), &folders.staging()).unwrap()
}

#[test]
fn the_largest_grid_of_the_panel_follows_the_key_size() {
    assert_eq!(max_grid(PANEL_SIZE, KeySize::Small), (4, 10));
    assert_eq!(max_grid(PANEL_SIZE, KeySize::Medium), (3, 8));
    assert_eq!(max_grid(PANEL_SIZE, KeySize::Large), (2, 7));
}

#[test]
fn a_profile_of_three_by_five_loads_with_small_and_medium_keys() {
    let profile = read_profile(&mesh().build()).unwrap();
    for key in [KeySize::Small, KeySize::Medium] {
        let (max_rows, max_cols) = max_grid(PANEL_SIZE, key);
        let options = ImportOptions {
            max_rows,
            max_cols,
            launchers: Vec::new(),
        };
        let translation = translate(&profile, &options).unwrap();
        let package = TemplatePackage::single_file(translation.yaml);
        assert_eq!(fits_keys(&package, key), Ok(()), "{key:?}");
    }
}

#[test]
fn a_v2_profile_of_five_by_three_loads_with_small_and_medium_keys() {
    let profile = read_profile(&lights().build()).unwrap();
    assert_eq!(profile.os, SdOs::Windows);
    for key in [KeySize::Small, KeySize::Medium] {
        let (max_rows, max_cols) = max_grid(PANEL_SIZE, key);
        let options = ImportOptions {
            max_rows,
            max_cols,
            launchers: Vec::new(),
        };
        let translation = translate(&profile, &options).unwrap();
        assert_eq!((translation.pages, translation.buttons), (1, 15), "{key:?}");
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert!(
            translation.yaml.contains("keys: num4"),
            "{}",
            translation.yaml
        );
        let package = TemplatePackage::single_file(translation.yaml);
        assert_eq!(fits_keys(&package, key), Ok(()), "{key:?}");
        let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
            .unwrap()
            .load_package(&package)
            .unwrap();
        assert_eq!(
            template.metadata().imported_from,
            Some(ImportedFrom {
                app: ImportApp::StreamDeck,
                format: "2.0".into(),
                profile: "Lights".into(),
            })
        );
    }
}

#[test]
fn preparing_writes_only_the_work_folder() {
    let folders = Folders::new("prepare");
    let pending = prepared(&folders, KeySize::Small);
    assert_eq!(pending.file_name, "MESH.streamDeckProfile");
    assert_eq!(pending.staging, folders.staging().join("MESH"));
    assert_eq!(names(&pending.staging), ["template.yaml"]);
    assert_eq!(
        std::fs::read_to_string(pending.staging.join("template.yaml")).unwrap(),
        pending.translation.yaml
    );
    assert_eq!(
        (pending.translation.pages, pending.translation.buttons),
        (2, 16)
    );
    // Nothing is written where templates go before the user accepts.
    assert!(names(&folders.my_templates()).is_empty());
    assert!(names(&folders.elsewhere()).is_empty());
}

#[test]
fn importing_writes_a_template_that_loads_and_its_report() {
    let folders = Folders::new("finish");
    let pending = prepared(&folders, KeySize::Medium);
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    let written = folders.my_templates().join("MESH");
    assert_eq!(done.path, Some(written.display().to_string()));
    assert!(done.in_my_templates);
    assert_eq!(done.launchers_error, None);
    // No hidden folder of the import is left.
    assert_eq!(names(&folders.my_templates()), ["MESH"]);
    assert_eq!(names(&written), [REPORT_FILE, "template.yaml"]);

    let package = TemplateDir::new(folders.my_templates())
        .read("MESH/")
        .unwrap();
    assert_eq!(fits_keys(&package, KeySize::Medium), Ok(()));
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    assert_eq!(
        template.metadata().imported_from,
        Some(ImportedFrom {
            app: ImportApp::StreamDeck,
            format: "3.0".into(),
            profile: "MESH".into(),
        })
    );

    // The plugin's key is not in the template, and the report has it whole.
    assert!(!package.yaml.contains("Sky"));
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(written.join(REPORT_FILE)).unwrap()).unwrap();
    assert_eq!(report["profile"], "MESH");
    assert_eq!(report["version"], "3.0");
    let notes = report["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["kind"], "lost");
    assert_eq!(notes[0]["page"], "page_2");
    assert_eq!(notes[0]["position"], "0,1");
    assert_eq!(notes[0]["action"]["UUID"], "com.example.weather.now");
    assert_eq!(notes[0]["action"]["Settings"], json!({ "city": "Madrid" }));
    assert_eq!(notes[0]["action"]["Plugin"]["UUID"], "com.example.weather");
}

#[test]
fn importing_elsewhere_is_not_in_my_templates() {
    let folders = Folders::new("elsewhere");
    let pending = prepared(&folders, KeySize::Small);
    let done = finish_import(
        &pending,
        &folders.elsewhere(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    assert!(!done.in_my_templates);
    assert_eq!(names(&folders.elsewhere()), ["MESH"]);
    assert!(names(&folders.my_templates()).is_empty());
}

#[test]
fn importing_never_writes_over_a_folder() {
    let folders = Folders::new("taken");
    let pending = prepared(&folders, KeySize::Small);
    let taken = folders.my_templates().join("MESH");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("template.yaml"), "mine").unwrap();

    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(
        done.path,
        Some(folders.my_templates().join("MESH 2").display().to_string())
    );
    let again = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(
        again.path,
        Some(folders.my_templates().join("MESH 3").display().to_string())
    );
    assert_eq!(names(&folders.my_templates()), ["MESH", "MESH 2", "MESH 3"]);
    assert_eq!(
        std::fs::read_to_string(taken.join("template.yaml")).unwrap(),
        "mine"
    );
}

#[test]
fn cancelling_deletes_the_work_folder() {
    let folders = Folders::new("cancel");
    let pending = prepared(&folders, KeySize::Small);
    assert_eq!(names(&folders.staging()), ["MESH"]);
    cancel_import(pending);
    assert!(names(&folders.staging()).is_empty());
    assert!(names(&folders.my_templates()).is_empty());
}

/// Two folders with no template in them, for what is said of a profile that makes
/// none.
fn nowhere() -> TemplateFolders {
    let nowhere = PathBuf::from("no-such-folder");
    TemplateFolders {
        builtin: TemplateDir::new(nowhere.join("builtin")),
        user: TemplateDir::new(nowhere.join("user")),
    }
}

/// Why `refused` cannot be imported, as the window says it in `language`.
fn why_not(refused: ImportError, language: UiLanguage) -> String {
    import_summary_of(&Err(refused), &nowhere(), language)
        .error
        .expect("it says why")
}

#[test]
fn a_profile_refused_leaves_nothing() {
    let folders = Folders::new("refused");
    let english = |refused: ImportError| why_not(refused, UiLanguage::English);
    let prepare = |name: &str, bytes: &[u8], key: KeySize| {
        let path = folders.profile(name, bytes);
        english(prepare_import(&path, PANEL_SIZE, key, Vec::new(), &folders.staging()).unwrap_err())
    };
    assert_eq!(
        prepare("notes.streamDeckProfile", b"not a zip", KeySize::Small),
        "`notes.streamDeckProfile` is not a Stream Deck profile"
    );
    let nothing = ProfileBuilder::v3()
        .page(PageBuilder::new().key(0, 0, action("com.example.x", "X")))
        .build();
    assert_eq!(
        prepare("empty.streamDeckProfile", &nothing, KeySize::Small),
        "`empty.streamDeckProfile` has nothing Plinth can import"
    );
    // The window gets it as its report.
    assert!(matches!(
        plinth_tauri_lib::import::prepare(
            &folders.profiles().join("empty.streamDeckProfile"),
            PANEL_SIZE,
            KeySize::Small,
            Vec::new(),
            &folders.staging(),
        ),
        Ok(ImportReady::ReportOnly { .. })
    ));
    // Not even one key fits a panel this small: the template is
    // translated, checked, refused, and its work folder goes.
    let path = folders.profile("MESH.streamDeckProfile", &mesh().build());
    let tiny = PanelSize {
        width: 60,
        height: 40,
    };
    let too_small = english(
        prepare_import(&path, tiny, KeySize::Large, Vec::new(), &folders.staging()).unwrap_err(),
    );
    assert!(
        too_small.starts_with("`MESH.streamDeckProfile` does not make a template that loads: "),
        "{too_small}"
    );
    let missing = english(
        prepare_import(
            &folders.profiles().join("gone.streamDeckProfile"),
            PANEL_SIZE,
            KeySize::Small,
            Vec::new(),
            &folders.staging(),
        )
        .unwrap_err(),
    );
    assert!(
        missing.starts_with("`gone.streamDeckProfile` could not be read: "),
        "{missing}"
    );
    assert!(names(&folders.staging()).is_empty());
    assert!(names(&folders.my_templates()).is_empty());
}

/// A profile of one page with only the keys of two plugins.
fn plugins_only() -> ProfileBuilder {
    ProfileBuilder::v3().name("Live: Plugins!").page(
        PageBuilder::new()
            .key(
                0,
                0,
                with_plugin(
                    action("com.example.weather.now", "Sky"),
                    "Weather",
                    "com.example.weather",
                ),
            )
            .key(
                1,
                0,
                with_plugin(
                    action("com.example.timer.start", "Timer"),
                    "Timer",
                    "com.example.timer",
                ),
            ),
    )
}

/// The profile of `plugins_only`, prepared in `folders`.
fn ready_as_report(folders: &Folders) -> ImportReady {
    let path = folders.profile("plugins.streamDeckProfile", &plugins_only().build());
    prepare(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    )
    .unwrap()
}

/// The file dialogs of a test: the report goes to `report_file`, or the
/// dialog is cancelled when it is `None`; each question is kept.
struct SaveTo {
    report_file: Option<PathBuf>,
    asked: Mutex<Vec<(Option<PathBuf>, String)>>,
}

impl SaveTo {
    fn new(report_file: Option<PathBuf>) -> Self {
        Self {
            report_file,
            asked: Mutex::new(Vec::new()),
        }
    }

    fn asked(&self) -> Vec<(Option<PathBuf>, String)> {
        self.asked.lock().unwrap().clone()
    }
}

impl ProfilePicker for SaveTo {
    fn pick_profile(&self) -> Option<PathBuf> {
        panic!("no profile is picked here")
    }

    fn pick_folder(&self, _start: Option<&Path>) -> Option<PathBuf> {
        panic!("no folder is picked here")
    }

    fn pick_report_file(&self, start: Option<&Path>, name: &str) -> Option<PathBuf> {
        self.asked
            .lock()
            .unwrap()
            .push((start.map(Path::to_path_buf), name.to_string()));
        self.report_file.clone()
    }
}

#[test]
fn a_profile_of_plugins_only_is_ready_as_a_report() {
    let folders = Folders::new("report-ready");
    let ready = ready_as_report(&folders);
    let ImportReady::ReportOnly { file_name, report } = &ready else {
        panic!("not ready as a report: {ready:?}");
    };
    assert_eq!(file_name, "plugins.streamDeckProfile");
    assert_eq!(report.folder_name, "Live Plugins");
    // No template, so no work folder.
    assert!(names(&folders.staging()).is_empty());

    let summary = import_summary_of(&Ok(ready.clone()), &nowhere(), UiLanguage::English);
    assert!(summary.report_only);
    assert_eq!(summary.error, None);
    assert_eq!(summary.profile, "Live: Plugins!");
    assert_eq!(summary.folder_name, "Live Plugins");
    assert_eq!((summary.pages, summary.buttons), (0, 0));
    let notes: Vec<(&str, &str, Option<&str>, &str)> = summary
        .notes
        .iter()
        .map(|n| {
            (
                n.kind.as_str(),
                n.page.as_str(),
                n.position.as_deref(),
                n.title.as_str(),
            )
        })
        .collect();
    assert_eq!(
        notes,
        [
            ("lost", "page_1", Some("0,0"), "Sky"),
            ("lost", "page_1", Some("0,1"), "Timer"),
            ("lost", "page_1", None, ""),
        ]
    );
    assert!(summary.notes[0]
        .reason
        .contains("Plinth does not run plugins"));
    assert!(summary.launchers.is_empty());
}

#[test]
fn saving_the_report_writes_only_that_file() {
    let folders = Folders::new("report-save");
    let ready = ready_as_report(&folders);
    let ImportReady::ReportOnly { report, .. } = &ready else {
        panic!("not ready as a report: {ready:?}");
    };
    let file = folders.elsewhere().join("Live Plugins.import-report.json");
    let picker = SaveTo::new(Some(file.clone()));
    let saved = save_report_with(
        &picker,
        &ready,
        Some(&folders.elsewhere()),
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(saved, Some(file.clone()));
    assert_eq!(
        picker.asked(),
        [(
            Some(folders.elsewhere()),
            "Live Plugins.import-report.json".to_string()
        )]
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), report.report_json);
    assert_eq!(
        names(&folders.elsewhere()),
        ["Live Plugins.import-report.json"]
    );
    // The same report as an import writes next to a template.
    let written: Value = serde_json::from_str(&report.report_json).unwrap();
    assert_eq!(written["profile"], "Live: Plugins!");
    assert_eq!(written["version"], "3.0");
    assert_eq!(written["notes"].as_array().unwrap().len(), 3);
    assert_eq!(
        written["notes"][0]["action"]["UUID"],
        "com.example.weather.now"
    );
    // Nothing goes where templates go, nor to the work folder.
    assert!(names(&folders.my_templates()).is_empty());
    assert!(names(&folders.staging()).is_empty());

    // A profile that makes a template is imported, never saved this way.
    let pending = prepared(&folders, KeySize::Small);
    let asked_before = picker.asked().len();
    let template = ImportReady::Template(pending);
    for (language, why) in [
        (
            UiLanguage::English,
            "This profile makes a template: its report goes next to it.",
        ),
        (
            UiLanguage::Spanish,
            "Con este perfil sale una plantilla: su informe va junto a ella.",
        ),
    ] {
        assert_eq!(
            save_report_with(&picker, &template, None, language),
            Err(why.to_string())
        );
    }
    assert_eq!(picker.asked().len(), asked_before);
}

#[test]
fn cancelling_the_report_writes_nothing() {
    let folders = Folders::new("report-cancel");
    let ready = ready_as_report(&folders);
    let picker = SaveTo::new(None);
    assert_eq!(
        save_report_with(
            &picker,
            &ready,
            Some(&folders.elsewhere()),
            UiLanguage::English
        ),
        Ok(None)
    );
    assert_eq!(picker.asked().len(), 1);
    assert!(names(&folders.elsewhere()).is_empty());
    assert!(names(&folders.my_templates()).is_empty());
    assert!(names(&folders.staging()).is_empty());
}

/// A valid SVG of 72×72.
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72"/>"#;

/// How many of the images of `template` are files of its folder: the others are
/// icons of Plinth's, as those of its sidebar.
fn files_of(template: &Template) -> usize {
    template
        .images()
        .iter()
        .filter(|image| matches!(image.origin, ImageOrigin::File(_)))
        .count()
}

/// The files under `dir/images`, sorted, with their bytes.
fn images_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let images = dir.join("images");
    names(&images)
        .into_iter()
        .map(|name| {
            let bytes = std::fs::read(images.join(&name)).unwrap();
            (name, bytes)
        })
        .collect()
}

#[test]
fn importing_writes_the_images_and_what_is_written_loads() {
    let folders = Folders::new("images");
    // Three different PNGs, so each is a file of its own.
    let (key_png, off, on) = (png(72, 72), png(64, 64), png(36, 36));
    let switch = with_state(
        with_image(
            with_titles(
                hotkey_switch(Slot::qt(77), Slot::qt(77)),
                &[Some("Walk"), Some("Mount")],
            ),
            "Images/OFF.png",
        ),
        1,
        "Image",
        json!("Images/ON.png"),
    );
    let hidden = with_state(
        with_image(titled(hotkey(Slot::qt(68)), "Dash"), "Images/DASH.png"),
        0,
        "ShowTitle",
        json!(false),
    );
    let red = with_state(
        with_image(titled(hotkey(Slot::qt(69)), "Use"), "Images/USE.svg"),
        0,
        "TitleColor",
        json!("#EF7063"),
    );
    let profile = ProfileBuilder::v3()
        .name("Pictures")
        .model("20GBA9901")
        .page(
            PageBuilder::new()
                .key(0, 0, hidden)
                .key(1, 0, red)
                .key(2, 0, switch)
                .image("Images/DASH.png", key_png.clone())
                .image("Images/USE.svg", SVG.to_vec())
                .image("Images/OFF.png", off.clone())
                .image("Images/ON.png", on.clone()),
        );
    let path = folders.profile("Pictures.streamDeckProfile", &profile.build());
    let pending = prepare_import(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    );
    assert!(pending.is_ok(), "{pending:?}");
    let pending = pending.unwrap();
    let expected = vec![
        ("page_1_r0_c0.png".to_string(), key_png),
        ("page_1_r0_c1.svg".to_string(), SVG.to_vec()),
        ("page_1_r0_c2.png".to_string(), off),
        ("page_1_r0_c2_on.png".to_string(), on),
    ];
    // The work folder has them, so the template was checked with them.
    assert_eq!(images_in(&pending.staging), expected);

    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    let written = folders.my_templates().join("Pictures");
    assert_eq!(done.path, Some(written.display().to_string()));
    assert_eq!(names(&written), ["images", REPORT_FILE, "template.yaml"]);
    assert_eq!(images_in(&written), expected);
    let package = TemplateDir::new(folders.my_templates())
        .read("Pictures/")
        .unwrap();
    assert_eq!(check_template(&package, PANEL_SIZE), Ok(()));
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    assert_eq!(files_of(&template), 4);
    assert!(package.yaml.contains("hide_label: true"));
    assert!(package.yaml.contains("color.button.text.rest: '#ef7063'"));
}

#[test]
fn the_image_limits_are_the_loader_s() {
    let folders = Folders::new("limits");
    let prepare = |name: &str, profile: &ProfileBuilder| {
        let path = folders.profile(name, &profile.build());
        prepare_import(
            &path,
            PANEL_SIZE,
            KeySize::Small,
            Vec::new(),
            &folders.staging(),
        )
    };
    // 65 keys with an image of their own, each `n` pixels wide: the
    // template takes 64, and loads with them.
    let mut full = PageBuilder::new();
    for row in 0..8u8 {
        for col in 0..8u8 {
            let image = format!("Images/K{row}{col}.png");
            full = full
                .key(col, row, with_image(hotkey(Slot::qt(65)), &image))
                .image(&image, png(u32::from(row * 8 + col + 1), 1));
        }
    }
    let many = ProfileBuilder::v3()
        .name("Many")
        .model("VSD2/WiFi")
        .page(full)
        .page(
            PageBuilder::new()
                .key(0, 0, with_image(hotkey(Slot::qt(66)), "Images/LAST.png"))
                .image("Images/LAST.png", png(65, 1)),
        );
    let pending = prepare("Many.streamDeckProfile", &many);
    assert!(pending.is_ok(), "{pending:?}");
    let pending = pending.unwrap();
    assert_eq!(pending.translation.images.len(), 64);
    assert_eq!(names(&pending.staging.join("images")).len(), 64);

    // Images of a million bytes, each its own width: the template takes 16,
    // 16 000 000 bytes, and loads with them.
    let mut page = PageBuilder::new();
    for n in 0..17u8 {
        let image = format!("Images/B{n}.png");
        let big = png_of_len(72 + u32::from(n), 72, 1_000_000);
        assert_eq!(big.len(), 1_000_000);
        page = page
            .key(n % 10, n / 10, with_image(hotkey(Slot::qt(65)), &image))
            .image(&image, big);
    }
    let heavy = ProfileBuilder::v3()
        .name("Heavy")
        .model("20GBA9901")
        .page(page);
    let pending = prepare("Heavy.streamDeckProfile", &heavy);
    assert!(pending.is_ok(), "{pending:?}");
    assert_eq!(pending.unwrap().translation.images.len(), 16);
}

#[test]
fn a_deck_of_many_keys_and_few_images_keeps_them_all() {
    let folders = Folders::new("few-images");
    // 74 keys on five pages of 3×5, their images 8 distinct ones in turn.
    let pictures: Vec<Vec<u8>> = (0..8).map(|n| png(72 - n, 72)).collect();
    let mut profile = ProfileBuilder::v3().name("Few").model("20GBA9901");
    for p in 0..5u8 {
        let mut page = PageBuilder::new();
        for i in 0..15u8 {
            let n = p * 15 + i;
            if n == 74 {
                break;
            }
            let image = format!("Images/K{n}.png");
            page = page
                .key(i % 5, i / 5, with_image(hotkey(Slot::qt(65)), &image))
                .image(&image, pictures[usize::from(n % 8)].clone());
        }
        profile = profile.page(page);
    }
    let path = folders.profile("Few.streamDeckProfile", &profile.build());
    let pending = prepare_import(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    );
    assert!(pending.is_ok(), "{pending:?}");
    let pending = pending.unwrap();
    let limits = pending
        .translation
        .notes
        .iter()
        .filter(|note| note.reason == NoteReason::ImageLimit)
        .count();
    assert_eq!(limits, 0, "{:?}", pending.translation.notes);
    assert_eq!(names(&pending.staging.join("images")).len(), 8);

    let package = TemplateDir::new(folders.staging()).read("Few/").unwrap();
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    assert_eq!(files_of(&template), 8);
    let with_image = template
        .pages()
        .iter()
        .chain(template.folders().iter().flat_map(|folder| folder.pages()))
        .flat_map(|page| page.components())
        .filter(|button| button.visual.image.is_some())
        .count();
    assert_eq!(with_image, 74);
}

/// A Stream Deck of 3×5 keys, made on Windows, whose keys copy, open a
/// website and open Notepad.
fn launching() -> ProfileBuilder {
    ProfileBuilder::v3()
        .name("Launching")
        .os("Windows")
        .model("20GBA9901")
        .page(
            PageBuilder::new()
                .key(0, 0, hotkey_on_windows(Slot::qt(67).vk(67).ctrl()))
                .key(1, 0, website("https://example.com"))
                .key(2, 0, open_program(r"C:\Windows\notepad.exe")),
        )
}

fn website(link: &str) -> Value {
    with_settings(
        action("com.elgato.streamdeck.system.website", "Website"),
        json!({ "openInBrowser": true, "path": link }),
    )
}

/// `system.open` of `path`, in the literal quotes the app writes.
fn open_program(path: &str) -> Value {
    with_settings(
        action("com.elgato.streamdeck.system.open", "Open"),
        json!({ "path": format!("\"{path}\"") }),
    )
}

/// `launching()` prepared with Plinth's own launchers.
fn prepared_launching(folders: &Folders) -> PendingImport {
    let path = folders.profile("Launching.streamDeckProfile", &launching().build());
    prepare_import(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        default_launchers(),
        &folders.staging(),
    )
    .unwrap()
}

/// Where `launchers.json` goes in `folders`: a folder of its own, which
/// does not exist yet.
fn launchers_file(folders: &Folders) -> PathBuf {
    folders.root.join("config").join(LAUNCHERS_FILE)
}

fn entry(name: &str, target: &str, show: bool) -> LauncherEntry {
    LauncherEntry {
        name: plinth_domain::LauncherName::new(name).unwrap(),
        target: LaunchTarget::parse(target).unwrap(),
        args: Vec::new(),
        show,
    }
}

#[test]
fn accepting_launchers_writes_them_to_launchers_json() {
    let folders = Folders::new("launchers");
    let pending = prepared_launching(&folders);
    assert_eq!(
        pending.translation.launchers,
        [
            ProposedLauncher {
                name: "example-com".into(),
                target: "https://example.com".into(),
                kind: LaunchKind::Link,
            },
            ProposedLauncher {
                name: "notepad".into(),
                target: r"C:\Windows\notepad.exe".into(),
                kind: LaunchKind::Program,
            },
        ]
    );
    let file = launchers_file(&folders);

    // Without a file: Plinth's own list, then the proposed ones, the
    // ticked one shown.
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &["notepad".to_string()],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(done.launchers_error, None);
    assert!(done.path.is_some());
    let mut expected = default_launchers();
    expected.push(entry("example-com", "https://example.com", false));
    expected.push(entry("notepad", r"C:\Windows\notepad.exe", true));
    assert_eq!(read_launchers(&file).unwrap(), Some(expected));
    // Written next to it first, and renamed: nothing else is left there.
    assert_eq!(names(file.parent().unwrap()), [LAUNCHERS_FILE]);

    // With a file: what it has, then the proposed ones.
    std::fs::write(
        &file,
        r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe", "args": ["a.txt"] } ] }"#,
    )
    .unwrap();
    finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &["example-com".to_string(), "notepad".to_string()],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    let mut notes = entry("notes", "notepad.exe", true);
    notes.args = vec!["a.txt".into()];
    assert_eq!(
        read_launchers(&file).unwrap(),
        Some(vec![
            notes,
            entry("example-com", "https://example.com", true),
            entry("notepad", r"C:\Windows\notepad.exe", true),
        ])
    );
}

#[test]
fn without_launchers_proposed_launchers_json_is_not_touched() {
    let folders = Folders::new("no-launchers");
    let pending = prepared(&folders, KeySize::Small);
    assert!(pending.translation.launchers.is_empty());
    let file = launchers_file(&folders);
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &["anything".to_string()],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(done.launchers_error, None);
    assert!(!file.parent().unwrap().exists());

    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mine = r#"{ "launchers": [] }"#;
    std::fs::write(&file, mine).unwrap();
    finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), mine);
}

#[test]
fn a_launchers_json_not_valid_is_left_as_it_is() {
    let folders = Folders::new("bad-launchers");
    let pending = prepared_launching(&folders);
    let file = launchers_file(&folders);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let broken = r#"{ "launchers": [ "#;
    std::fs::write(&file, broken).unwrap();
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &["notepad".to_string()],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    // The template is written all the same.
    assert_eq!(names(&folders.my_templates()), ["Launching"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
    assert_eq!(names(file.parent().unwrap()), [LAUNCHERS_FILE]);
    let error = done.launchers_error.unwrap_or_default();
    assert!(error.starts_with("launchers.json is not valid:"), "{error}");
    assert!(
        error.ends_with("so the template's launchers were not added to it."),
        "{error}"
    );
}

/// The demonstration profile kept with the sources, for trying the import
/// on Windows: Notepad's shortcuts, a folder, a multi action, a button of
/// two states, an image, a website and Notepad itself.
const DEMO: &str = "../plinth-infra/src/fixtures/streamdeck/demo-v3.streamDeckProfile";

/// Set it to write [`DEMO`] again from [`demo`].
const UPDATE_VAR: &str = "PLINTH_UPDATE_FIXTURES";

fn demo_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(DEMO)
}

/// The demonstration profile: a Stream Deck MK.2 of 3×5 keys, made on
/// Windows. Every entry of its ZIP has the builder's fixed date.
fn demo() -> ProfileBuilder {
    let key = |vk: i64| Slot::qt(vk).vk(vk);
    let ctrl = |letter: char| hotkey_on_windows(key(letter as i64).ctrl());
    let caps = Slot::qt(0x0100_0024).vk(20);
    let f5 = Slot::qt(0x0100_0034).vk(116);
    let notepad = PageBuilder::new()
        .name("Notepad")
        .key(
            0,
            0,
            with_image(titled(ctrl('A'), "Select all"), "Images/SELECT.png"),
        )
        .key(1, 0, titled(ctrl('C'), "Copy"))
        .key(2, 0, titled(ctrl('V'), "Paste"))
        .key(
            3,
            0,
            with_state(titled(ctrl('Z'), "Undo"), 0, "TitleColor", json!("#EF7063")),
        )
        .key(4, 0, titled(ctrl('Y'), "Redo"))
        .key(
            0,
            1,
            titled(
                multi_action(vec![ctrl('A'), delay(100), ctrl('C')]),
                "Copy all",
            ),
        )
        .key(
            1,
            1,
            with_titles(
                hotkey_switch(caps, caps),
                &[Some("Caps off"), Some("Caps on")],
            ),
        )
        .key(2, 1, titled(open_folder(&folder_uuid(1)), "More"))
        .key(3, 1, titled(website("https://example.com"), "Example"))
        .key(
            4,
            1,
            titled(open_program(r"C:\Windows\notepad.exe"), "Notepad"),
        )
        .image("Images/SELECT.png", png(72, 72));
    let more = PageBuilder::new()
        .name("More")
        .key(0, 0, back_to_parent())
        .key(1, 0, titled(ctrl('F'), "Find"))
        .key(2, 0, titled(ctrl('H'), "Replace"))
        .key(3, 0, titled(hotkey_on_windows(f5), "Time and date"));
    ProfileBuilder::v3()
        .name("Plinth Demo")
        .os("Windows")
        .model("20GBA9901")
        .page(notepad)
        .folder(more)
}

#[test]
fn the_demo_profile_is_the_one_built_here() {
    let built = demo().build();
    let path = demo_path();
    if std::env::var_os(UPDATE_VAR).is_some() {
        std::fs::write(&path, &built).unwrap();
    }
    let kept = std::fs::read(&path).unwrap_or_default();
    assert!(
        kept == built,
        "`{DEMO}` is not the profile `demo()` builds ({} bytes kept, {} built): run \
         `{UPDATE_VAR}=1 cargo test -p plinth-tauri --test streamdeck_import the_demo` and \
         review it",
        kept.len(),
        built.len()
    );
}

#[test]
fn the_demo_profile_imports_with_everything_and_loads() {
    let folders = Folders::new("demo");
    let pending = prepare_import(
        &demo_path(),
        PANEL_SIZE,
        KeySize::Small,
        default_launchers(),
        &folders.staging(),
    )
    .unwrap();
    assert!(
        pending.translation.notes.is_empty(),
        "{:?}",
        pending.translation.notes
    );
    assert_eq!(
        (pending.translation.pages, pending.translation.buttons),
        (2, 14)
    );
    let file = launchers_file(&folders);
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &["example-com".to_string()],
        Some(&file),
        UiLanguage::English,
    )
    .unwrap();
    assert_eq!(done.launchers_error, None);
    let written = folders.my_templates().join("Plinth Demo");
    assert_eq!(names(&written), ["images", REPORT_FILE, "template.yaml"]);
    assert_eq!(names(&written.join("images")), ["page_1_r0_c0.png"]);

    let package = TemplateDir::new(folders.my_templates())
        .read("Plinth Demo/")
        .unwrap();
    assert_eq!(check_template(&package, PANEL_SIZE), Ok(()));
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    assert_eq!(template.folders().len(), 1);
    for needed in [
        "action: app.open_folder:folder_1",
        "action: app.back",
        "- keys: ctrl+a\n",
        "- wait_ms: 100\n",
        "source: self.toggle",
        "keys: capslock",
        "image: images/page_1_r0_c0.png",
        "color.button.text.rest: '#ef7063'",
        "action: app.launch:example-com",
        "action: app.launch:notepad",
        "keys: f5",
    ] {
        assert!(package.yaml.contains(needed), "{needed}:\n{}", package.yaml);
    }
    let mut expected = default_launchers();
    expected.push(entry("example-com", "https://example.com", true));
    expected.push(entry("notepad", r"C:\Windows\notepad.exe", false));
    assert_eq!(read_launchers(&file).unwrap(), Some(expected));

    // Prepared for the other key sizes, it loads too.
    for key in [KeySize::Medium, KeySize::Large] {
        let other = prepare_import(
            &demo_path(),
            PANEL_SIZE,
            key,
            default_launchers(),
            &folders.staging(),
        )
        .unwrap_or_else(|e| panic!("{key:?}: {e:?}"));
        let package = TemplateDir::new(folders.staging())
            .read(&format!("{}/", other.translation.folder_name))
            .unwrap();
        assert_eq!(fits_keys(&package, key), Ok(()), "{key:?}");
    }
}

/// The report of [`with_every_note`], as Plinth has always written it.
const EVERY_NOTE: &str = include_str!("fixtures/import-report.json");

/// A profile with something of every kind that is left out or changed.
fn with_every_note() -> ProfileBuilder {
    let ctrl = |letter: char| hotkey(Slot::qt(letter as i64).ctrl());
    let weather = with_settings(
        with_plugin(
            titled(action("com.example.weather.now", "Weather"), "Sky"),
            "Weather",
            "com.example.weather",
        ),
        json!({ "city": "Madrid" }),
    );
    let unknown = || hotkey(Slot::qt(0x0100_ffff).vk(255));
    let steps = |title: &str, actions: Vec<Value>| titled(multi_action(actions), title);
    let picture = |title: &str, image: &str| with_image(titled(ctrl('B'), title), image);
    let dark = with_state(titled(ctrl('D'), "Dim"), 0, "TitleColor", json!("#333333"));
    let many = (0..17).map(|n| hotkey(Slot::qt(0x41 + n))).collect();
    let no_time = action("com.elgato.streamdeck.multiactions.delay", "Delay");
    let keys = PageBuilder::new()
        .name("Keys")
        .key(0, 0, weather.clone())
        .key(
            1,
            0,
            titled(action("com.elgato.streamdeck.system.text", "Text"), "Hello"),
        )
        .key(2, 0, titled(unknown(), "Odd"))
        .key(
            3,
            0,
            titled(
                hotkey_slots([
                    Slot::qt(65).ctrl(),
                    Slot::qt(66).ctrl(),
                    Slot::empty(),
                    Slot::empty(),
                ]),
                "Two",
            ),
        )
        .key(4, 0, titled(hotkey(Slot::qt(67).cmd()), "Copy"))
        .key(5, 0, titled(go_to_page(9), "Far"))
        .key(
            6,
            0,
            with_titles(
                hotkey_switch(Slot::qt(77), Slot::qt(78)),
                &[Some("Walk"), Some("Mount")],
            ),
        )
        .key(7, 0, titled(website("file:///C:/notes.txt"), "Notes"))
        .key(
            0,
            1,
            steps("Slow", vec![ctrl('C'), delay(11_300), ctrl('V')]),
        )
        .key(1, 1, steps("Sky too", vec![ctrl('C'), weather]))
        .key(2, 1, steps("Many", many))
        .key(
            3,
            1,
            steps("Long", vec![ctrl('C'), delay(1450), delay(1450), ctrl('V')]),
        )
        .key(4, 1, steps("Odd too", vec![unknown()]))
        .key(5, 1, steps("Still", vec![delay(100)]))
        .key(6, 1, steps("When", vec![ctrl('C'), no_time]))
        .key(7, 1, steps("What", vec![json!("not an action")]))
        .key(0, 2, picture("Gone", "Images/GONE.png"))
        .key(1, 2, picture("Big", "Images/BIG.png"))
        .key(2, 2, picture("Gif", "Images/GIF.png"))
        .key(3, 2, picture("Old", "Images/OLD.bmp"))
        .key(4, 2, picture("Cut", "Images/CUT.png"))
        .key(5, 2, dark)
        .key(6, 2, titled(open_folder(&folder_uuid(1)), "Empty"))
        .image("Images/BIG.png", png(2000, 2000))
        .image("Images/GIF.png", b"GIF89a\x01\0\x01\0\0\0\0;".to_vec())
        .image("Images/OLD.bmp", b"BM".to_vec())
        .image("Images/CUT.png", b"\x89PNG\r\n\x1a\n".to_vec())
        .controller(
            "Encoder",
            json!({ "0,0": action("com.elgato.streamdeck.system.multimedia", "Volume") }),
        );
    // As many images as a template takes, and one more.
    let mut pictures = PageBuilder::new().name("Pictures");
    for n in 0..65u8 {
        let image = format!("Images/K{n}.png");
        pictures = pictures
            .key(n % 9, n / 9, picture(&format!("Picture {n}"), &image))
            .image(&image, png(u32::from(n) + 1, 1));
    }
    let of_one_key = |name: &str| PageBuilder::new().name(name).key(0, 0, ctrl('Z'));
    ProfileBuilder::v3()
        .name("Everything")
        .model("20GAT9902")
        .page(keys)
        .page(pictures)
        .default_page(of_one_key("Default"))
        .folder(PageBuilder::new().name("Nothing").key(
            0,
            0,
            action("com.example.timer.start", "Timer"),
        ))
        .folder(of_one_key("Lonely"))
}

/// Whoever looks for a fault reads the report, so it is in English whatever
/// the language of Plinth, and it does not change by a letter.
#[test]
fn the_report_of_an_import_does_not_change_by_a_letter() {
    let folders = Folders::new("every-note");
    let path = folders.profile("Everything.streamDeckProfile", &with_every_note().build());
    let pending = prepare_import(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    )
    .unwrap();
    let done = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::English,
    )
    .unwrap();
    let written =
        std::fs::read_to_string(PathBuf::from(done.path.unwrap()).join(REPORT_FILE)).unwrap();
    assert_eq!(written, EVERY_NOTE);
}

/// Checks that `said` starts and ends so: between them is what the system says.
fn assert_around(said: &str, (start, end): (&str, &str)) {
    assert!(
        said.starts_with(start) && said.ends_with(end) && said.len() > start.len() + end.len(),
        "{said}"
    );
}

#[test]
fn a_profile_that_is_refused_says_why_in_each_language() {
    let folders = Folders::new("refused-languages");
    let mesh = folders.profile("MESH.streamDeckProfile", &mesh().build());
    let not_one = folders.profile("notes.streamDeckProfile", b"not a zip");
    let gone = folders.profiles().join("gone.streamDeckProfile");
    let tiny = PanelSize {
        width: 60,
        height: 40,
    };
    // A file where the work folders go: none can be made in it.
    let blocked = folders.root.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    let staging = folders.staging();
    for (path, size, staging, english, spanish) in [
        (
            &not_one,
            PANEL_SIZE,
            &staging,
            ("`notes.streamDeckProfile` is not a", " Deck profile"),
            ("`notes.streamDeckProfile` no es un perfil", " Deck"),
        ),
        (
            &gone,
            PANEL_SIZE,
            &staging,
            ("`gone.streamDeckProfile` could not be read: ", ""),
            ("No se pudo leer `gone.streamDeckProfile`: ", ""),
        ),
        (
            &mesh,
            PANEL_SIZE,
            &blocked,
            ("`MESH.streamDeckProfile` could not be prepared: ", ""),
            ("No se pudo preparar `MESH.streamDeckProfile`: ", ""),
        ),
        (
            &mesh,
            tiny,
            &staging,
            (
                "`MESH.streamDeckProfile` does not make a template that loads: \
                 the theme does not fit the panel: ",
                " are available",
            ),
            (
                "Con `MESH.streamDeckProfile` no sale una plantilla que se cargue: \
                 el tema no cabe en el panel: ",
                "",
            ),
        ),
    ] {
        // Once for each: the error is kept, and the language may change.
        let refused = prepare(path, size, KeySize::Small, Vec::new(), staging);
        for (language, expected) in [
            (UiLanguage::English, english),
            (UiLanguage::Spanish, spanish),
            (UiLanguage::English, english),
        ] {
            let summary = import_summary_of(&refused, &nowhere(), language);
            let Some(said) = &summary.error else {
                panic!("{} is refused: {summary:?}", path.display());
            };
            assert_around(said, expected);
        }
    }
}

#[test]
fn what_cannot_be_written_is_said_in_each_language() {
    let folders = Folders::new("not-written");
    let pending = prepared_launching(&folders);
    // A file: no folder can be made in it.
    let blocked = folders.root.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    let in_folder = |name: &str| {
        let folder = folders.root.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join(LAUNCHERS_FILE)
    };
    let broken = in_folder("broken");
    std::fs::write(&broken, "{ not json").unwrap();
    // A folder with the name of the file, and one with the name of the file it
    // is written to first.
    let unreadable = in_folder("unreadable");
    std::fs::create_dir_all(&unreadable).unwrap();
    let taken = in_folder("taken");
    std::fs::create_dir_all(taken.with_file_name(format!(".{LAUNCHERS_FILE}.importing"))).unwrap();
    let import = |dest: &Path, launchers: Option<&Path>, language| {
        finish_import(
            &pending,
            dest,
            &folders.templates(),
            &[],
            launchers,
            language,
        )
    };
    let report = ready_as_report(&folders);
    let nowhere = SaveTo::new(Some(folders.root.join("no such folder").join("x.json")));
    for (language, template, no_folder, not_valid, not_read, not_written, no_report) in [
        (
            UiLanguage::English,
            "The template could not be written: ",
            "There is no folder for launchers.json, so the template's launchers were not added.",
            (
                "launchers.json is not valid: ",
                ", so the template's launchers were not added to it.",
            ),
            (
                "launchers.json cannot be read: ",
                ", so the template's launchers were not added to it.",
            ),
            (
                "launchers.json could not be written (",
                "), so the template's launchers were not added.",
            ),
            "The report could not be written: ",
        ),
        (
            UiLanguage::Spanish,
            "No se pudo escribir la plantilla: ",
            "No hay carpeta para launchers.json, así que no se añadieron los programas ni los \
             enlaces de la plantilla.",
            (
                "launchers.json no es válido: ",
                ", así que no se añadieron los programas ni los enlaces de la plantilla.",
            ),
            (
                "No se pudo leer launchers.json: ",
                ", así que no se añadieron los programas ni los enlaces de la plantilla.",
            ),
            (
                "No se pudo escribir launchers.json (",
                "), así que no se añadieron los programas ni los enlaces de la plantilla.",
            ),
            "No se pudo escribir el informe: ",
        ),
    ] {
        let why = import(&blocked, None, language).unwrap_err();
        assert_around(&why, (template, ""));
        // The template is written, and only its launchers are not.
        let launchers = |file: Option<&Path>| {
            import(&folders.elsewhere(), file, language)
                .unwrap()
                .launchers_error
                .unwrap_or_default()
        };
        assert_eq!(launchers(None), no_folder);
        assert_around(&launchers(Some(&broken)), not_valid);
        assert_around(&launchers(Some(&unreadable)), not_read);
        assert_around(&launchers(Some(&taken)), not_written);
        let why = save_report_with(&nowhere, &report, None, language).unwrap_err();
        assert_around(&why, (no_report, ""));
    }
}

/// A profile whose only folder is opened by a key without a title, so Plinth
/// names it.
fn with_a_folder_without_a_name() -> ProfileBuilder {
    ProfileBuilder::v3()
        .name("Folders")
        .model("20GBA9901")
        .page(
            PageBuilder::new()
                .key(0, 0, titled(hotkey(Slot::qt(68)), "Quit"))
                .key(1, 0, open_folder(&folder_uuid(1))),
        )
        .folder(PageBuilder::new().key(0, 0, titled(hotkey(Slot::qt(69)), "Back")))
}

/// The languages Plinth speaks: each one needs the words of the importer too.
fn languages_with_texts() -> BTreeSet<LanguageTag> {
    UiLanguage::ALL.map(UiLanguage::language).into()
}

/// The template `Folders` of [`with_a_folder_without_a_name`], as it is once
/// imported.
fn imported_with_a_folder(folders: &Folders) -> TemplatePackage {
    let profile = with_a_folder_without_a_name().build();
    let path = folders.profile("Folders.streamDeckProfile", &profile);
    let pending = prepare_import(
        &path,
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    )
    .unwrap();
    finish_import(
        &pending,
        &folders.my_templates(),
        &folders.templates(),
        &[],
        None,
        UiLanguage::Spanish,
    )
    .unwrap();
    TemplateDir::new(folders.my_templates())
        .read("Folders/")
        .unwrap()
}

#[test]
fn every_word_is_in_every_language() {
    let folders = Folders::new("words");
    let template = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
        .unwrap()
        .load_package(&imported_with_a_folder(&folders))
        .unwrap();
    let expected = languages_with_texts();
    assert!(expected.contains(&UiLanguage::Spanish.language()));
    let words = &template.sidebar().components;
    assert_eq!(words.len(), 5);
    for button in words {
        let id = button.id.as_str();
        // Its label is the one in English.
        let mut languages = BTreeSet::from([LanguageTag::english()]);
        for (language, says) in &button.languages {
            assert!(
                says.label
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty()),
                "{id} in {language}"
            );
            languages.insert(language.clone());
        }
        assert_eq!(languages, expected, "{id}");
    }
    // The name of the folder too: no text with a translation lacks another.
    let complete: BTreeMap<LanguageTag, usize> =
        expected.into_iter().map(|language| (language, 0)).collect();
    assert_eq!(template.missing_texts(), complete);
}

#[test]
fn what_plinth_adds_to_the_template_is_in_the_language_of_plinth() {
    let folders = Folders::new("template-language");
    let package = imported_with_a_folder(&folders);
    let mut panel = Panel::new(
        &package,
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        PANEL_SIZE,
    )
    .unwrap();
    for (language, sidebar, folder) in [
        ("en", ["Back", "Home", "Lock", "Mouse", "Quit"], "Folder 1"),
        (
            "es",
            ["Atrás", "Inicio", "Bloquear", "Ratón", "Salir"],
            "Carpeta 1",
        ),
    ] {
        let tag = LanguageTag::parse(language).unwrap();
        panel.set_languages(vec![tag.clone()], Some(tag));
        let view = serde_json::to_value(panel.render()).unwrap();
        let labels = |buttons: &Value| -> Vec<String> {
            buttons
                .as_array()
                .unwrap()
                .iter()
                .map(|button| button["label"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        assert_eq!(labels(&view["sidebar"]), sidebar, "{language}");
        assert_eq!(view["language"], language);
        // What the author wrote stays, even where Plinth has the word.
        assert_eq!(
            labels(&view["view"]["page"]["components"]),
            ["Quit", "Create Folder"],
            "{language}"
        );
        let open = NavIntentDto::OpenFolder {
            folder: "folder_1".into(),
        };
        let inside = serde_json::to_value(panel.answer_navigate(&open).unwrap()).unwrap();
        assert_eq!(
            inside["view"]["location"]["trail"],
            json!([{ "id": "folder_1", "name": folder }]),
            "{language}"
        );
        assert_eq!(
            labels(&inside["view"]["page"]["components"]),
            ["Back"],
            "{language}"
        );
        panel.answer_navigate(&NavIntentDto::Home).unwrap();
    }
}

// --- The title of what is imported ---

/// The profile `profile`, called `name`, ready to be imported.
fn ready_as(folders: &Folders, name: Option<&str>) -> PendingImport {
    let profile = name.map_or_else(
        || {
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(65))))
        },
        |name| mesh().name(name),
    );
    let path = folders.profile("Any.streamDeckProfile", &profile.build());
    let staging = folders.staging();
    prepare_import(&path, PANEL_SIZE, KeySize::Small, Vec::new(), &staging).unwrap()
}

/// Imports `pending` to `dest`: the folder it goes to, and its template there.
fn imported(folders: &Folders, pending: &PendingImport, dest: &Path) -> (String, Template) {
    let all = folders.templates();
    let done = finish_import(pending, dest, &all, &[], None, UiLanguage::English).unwrap();
    let folder = PathBuf::from(done.path.expect("it was written"));
    let folder = folder.file_name().unwrap().to_str().unwrap().to_string();
    let package = TemplateDir::new(dest.to_path_buf())
        .read(&format!("{folder}/"))
        .unwrap();
    assert_eq!(check_template(&package, PANEL_SIZE), Ok(()), "{folder}");
    let source = FsTemplateSource::new(StaticKeybindProvider::none().catalog()).unwrap();
    (folder, source.load_package(&package).unwrap())
}

fn title_of(template: &Template) -> Option<&str> {
    let metadata = template.metadata();
    assert!(metadata.titles.is_empty(), "it is one for every language");
    metadata.title.as_ref().map(|title| title.as_str())
}

#[test]
fn the_same_profile_twice_has_two_titles() {
    let folders = Folders::new("two-titles");
    let pending = ready_as(&folders, Some("MESH"));
    assert_eq!(pending.translation.title, "MESH");
    let summary = |pending: &PendingImport| {
        let ready = Ok(ImportReady::Template(pending.clone()));
        import_summary_of(&ready, &folders.templates(), UiLanguage::English).title
    };
    assert_eq!(summary(&pending), "MESH");

    let mine = folders.my_templates();
    for title in ["MESH", "MESH 2", "MESH 3"] {
        let (folder, template) = imported(&folders, &pending, &mine);
        assert_eq!(title_of(&template), Some(title));
        assert_eq!(folder, title);
        // Where it comes from is what it was.
        let from = template.metadata().imported_from.as_ref().unwrap();
        assert_eq!(from.profile, "MESH");
        assert_eq!(template.metadata().game, "MESH");
    }

    // One of mine has the title, in a folder with another name.
    std::fs::create_dir_all(mine.join("raid")).unwrap();
    let raid = std::fs::read_to_string(mine.join("MESH/template.yaml")).unwrap();
    let raid = plinth_infra::template_edit::retitled(&raid, "Raid").unwrap();
    std::fs::write(mine.join("raid/template.yaml"), raid).unwrap();
    let raid = ready_as(&folders, Some("RAID"));
    let (folder, template) = imported(&folders, &raid, &mine);
    assert_eq!(
        (title_of(&template), folder.as_str()),
        (Some("RAID 2"), "RAID 2")
    );

    // Out of there nobody looks at the titles, and only the folder has a number.
    let elsewhere = folders.elsewhere();
    for expected in ["MESH", "MESH 2"] {
        let (folder, template) = imported(&folders, &pending, &elsewhere);
        assert_eq!(
            (title_of(&template), folder.as_str()),
            (Some("MESH"), expected)
        );
    }
}

/// What the window says before importing is what the file has after, with the
/// number it needs then.
#[test]
fn the_summary_says_the_title_the_file_gets() {
    let folders = Folders::new("summary-title");
    let mine = folders.my_templates();
    let pending = ready_as(&folders, Some("MESH"));
    let ready = Ok(ImportReady::Template(pending.clone()));
    for expected in ["MESH", "MESH 2"] {
        let summary = import_summary_of(&ready, &folders.templates(), UiLanguage::English);
        assert_eq!(summary.title, expected);
        let (folder, template) = imported(&folders, &pending, &mine);
        assert_eq!(title_of(&template), Some(summary.title.as_str()));
        assert_eq!(folder, summary.title);
    }
}

/// Its folder is the one the guide says, in the user's templates and out of them.
#[test]
fn a_profile_without_latin_letters_goes_to_its_folder() {
    let folders = Folders::new("not-latin");
    let pending = ready_as(&folders, Some("霧"));
    for dest in [folders.my_templates(), folders.elsewhere()] {
        for expected in ["Stream Deck", "Stream Deck 2"] {
            assert_eq!(imported(&folders, &pending, &dest).0, expected);
        }
    }
    let mine = TemplateDir::new(folders.my_templates());
    let text = mine.read("Stream Deck 2/").unwrap().yaml;
    assert!(text.contains("name: \"霧 2\""), "{text}");
}

#[test]
fn a_long_profile_name_is_cut_and_loads() {
    let folders = Folders::new("long-title");
    let mine = folders.my_templates();
    for (name, letter) in [("a".repeat(200), "a"), ("霧".repeat(41), "霧")] {
        let pending = ready_as(&folders, Some(&name));
        for title in [letter.repeat(40), letter.repeat(38) + " 2"] {
            let (folder, template) = imported(&folders, &pending, &mine);
            assert_eq!(title_of(&template), Some(title.as_str()));
            assert_eq!(title.ends_with(" 2"), folder.ends_with(" 2"), "{folder}");
            let from = template.metadata().imported_from.as_ref().unwrap();
            assert_eq!(from.profile, name, "it is cut only in the title");
        }
    }
    // The longest that is whole.
    let whole = "霧".repeat(40);
    assert_eq!(ready_as(&folders, Some(&whole)).translation.title, whole);

    // One that says nothing goes by the application it comes from.
    for name in [None, Some("  ")] {
        assert_eq!(ready_as(&folders, name).translation.title, "Stream Deck");
    }
}
