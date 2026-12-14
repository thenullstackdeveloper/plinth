//! Importing a Stream Deck profile, without the dialogs or the window: the
//! largest grid of the panel, the template a profile makes as the panel
//! checks it, and the work folder and the folder the user picks as
//! `prepare_import`, `finish_import` and `cancel_import` leave them. Every
//! profile is made here with `ProfileBuilder`.

use std::path::{Path, PathBuf};

use plinth_application::ports::KeySize;
use plinth_application::GameKeybindProvider;
use plinth_domain::template::{ImportApp, ImportedFrom};
use plinth_domain::theme::PanelSize;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::streamdeck::testing::{
    action, back_to_parent, delay, folder_uuid, go_to_page, hotkey, hotkey_on_windows,
    hotkey_switch, multi_action, next_page, open_folder, png, png_of_len, titled, with_image,
    with_plugin, with_settings, with_state, with_titles, PageBuilder, ProfileBuilder, Slot,
};
use plinth_infra::streamdeck::{read_profile, translate, ImportOptions, NoteReason, SdOs};
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_tauri_lib::import::{
    cancel_import, finish_import, max_grid, prepare_import, PendingImport, REPORT_FILE,
};
use plinth_tauri_lib::panel::PANEL_SIZE;
use plinth_tauri_lib::templates::check_with_wow_catalog;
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

/// `profile` translated for the panel with `key` and checked as the panel
/// checks a template; once it passes, the ids of its pages, those of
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
    check_with_wow_catalog(&package, PANEL_SIZE, key)?;
    let template = FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog())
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

#[test]
fn a_profile_of_four_by_eight_with_a_folder_loads_split_with_every_key_size() {
    // A Stream Deck XL: its first page full, a key on the second that
    // opens a full folder, whose only way back is its first key.
    let profile = ProfileBuilder::v3()
        .model("20GAT9902")
        .page(full_page(4, 8))
        .page(
            PageBuilder::new()
                .key(0, 0, titled(open_folder(&folder_uuid(1)), "Tools"))
                .key(7, 3, go_to_page(1)),
        )
        .folder(full_page(4, 8).key(0, 0, back_to_parent()));
    let s = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let two_parts = s(&[
        "page_1a",
        "page_1b",
        "page_2a",
        "page_2b",
        "folder_1_p1a",
        "folder_1_p1b",
    ]);
    assert_eq!(checked(&profile, KeySize::Small), Ok(two_parts.clone()));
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
    // Bands of 3 rows (3 + 3 + 2) by one block of 8 or 10 columns.
    assert_eq!(checked(&profile, KeySize::Small), Ok(ids(3)));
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
    assert_eq!(max_grid(PANEL_SIZE, KeySize::Small), (3, 10));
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
        assert_eq!(
            check_with_wow_catalog(&package, PANEL_SIZE, key),
            Ok(()),
            "{key:?}"
        );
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
        assert_eq!(
            check_with_wow_catalog(&package, PANEL_SIZE, key),
            Ok(()),
            "{key:?}"
        );
        let template = FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog())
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
        &folders.my_templates(),
        &[],
        None,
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
    assert_eq!(
        check_with_wow_catalog(&package, PANEL_SIZE, KeySize::Medium),
        Ok(())
    );
    let template = FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog())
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
        &folders.my_templates(),
        &[],
        None,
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
        &folders.my_templates(),
        &[],
        None,
    )
    .unwrap();
    assert_eq!(
        done.path,
        Some(folders.my_templates().join("MESH 2").display().to_string())
    );
    let again = finish_import(
        &pending,
        &folders.my_templates(),
        &folders.my_templates(),
        &[],
        None,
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

#[test]
fn a_profile_refused_leaves_nothing() {
    let folders = Folders::new("refused");
    let prepare = |name: &str, bytes: &[u8], key: KeySize| {
        let path = folders.profile(name, bytes);
        prepare_import(&path, PANEL_SIZE, key, Vec::new(), &folders.staging()).unwrap_err()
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
    // Not even one key fits a panel this small: the template is
    // translated, checked, refused, and its work folder goes.
    let path = folders.profile("MESH.streamDeckProfile", &mesh().build());
    let tiny = PanelSize {
        width: 60,
        height: 40,
    };
    let too_small =
        prepare_import(&path, tiny, KeySize::Large, Vec::new(), &folders.staging()).unwrap_err();
    assert!(
        too_small.starts_with("`MESH.streamDeckProfile` does not make a template that loads: "),
        "{too_small}"
    );
    let missing = prepare_import(
        &folders.profiles().join("gone.streamDeckProfile"),
        PANEL_SIZE,
        KeySize::Small,
        Vec::new(),
        &folders.staging(),
    )
    .unwrap_err();
    assert!(
        missing.starts_with("`gone.streamDeckProfile` could not be read: "),
        "{missing}"
    );
    assert!(names(&folders.staging()).is_empty());
    assert!(names(&folders.my_templates()).is_empty());
}

/// A valid SVG of 72×72.
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72"/>"#;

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
    let (key_png, off, on) = (png(72, 72), png(72, 72), png(36, 36));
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
        &folders.my_templates(),
        &[],
        None,
    )
    .unwrap();
    let written = folders.my_templates().join("Pictures");
    assert_eq!(done.path, Some(written.display().to_string()));
    assert_eq!(names(&written), ["images", REPORT_FILE, "template.yaml"]);
    assert_eq!(images_in(&written), expected);
    let package = TemplateDir::new(folders.my_templates())
        .read("Pictures/")
        .unwrap();
    assert_eq!(
        check_with_wow_catalog(&package, PANEL_SIZE, KeySize::Small),
        Ok(())
    );
    let template = FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog())
        .unwrap()
        .load_package(&package)
        .unwrap();
    assert_eq!(template.images().len(), 4);
    assert!(package.yaml.contains("hide_label: true"));
    assert!(package.yaml.contains("color.button.text: '#ef7063'"));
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
    // 65 keys with an image: the template takes 64, and loads with them.
    let mut full = PageBuilder::new();
    for row in 0..8u8 {
        for col in 0..8u8 {
            let image = format!("Images/K{row}{col}.png");
            full = full
                .key(col, row, with_image(hotkey(Slot::qt(65)), &image))
                .image(&image, png(1, 1));
        }
    }
    let many = ProfileBuilder::v3()
        .name("Many")
        .model("VSD2/WiFi")
        .page(full)
        .page(
            PageBuilder::new()
                .key(0, 0, with_image(hotkey(Slot::qt(66)), "Images/LAST.png"))
                .image("Images/LAST.png", png(1, 1)),
        );
    let pending = prepare("Many.streamDeckProfile", &many);
    assert!(pending.is_ok(), "{pending:?}");
    let pending = pending.unwrap();
    assert_eq!(pending.translation.images.len(), 64);
    assert_eq!(names(&pending.staging.join("images")).len(), 64);

    // Images of a million bytes: the template takes 16, 16 000 000 bytes,
    // and loads with them.
    let big = png_of_len(72, 72, 1_000_000);
    let mut page = PageBuilder::new();
    for n in 0..17u8 {
        let image = format!("Images/B{n}.png");
        page = page
            .key(n % 10, n / 10, with_image(hotkey(Slot::qt(65)), &image))
            .image(&image, big.clone());
    }
    let heavy = ProfileBuilder::v3()
        .name("Heavy")
        .model("20GBA9901")
        .page(page);
    let pending = prepare("Heavy.streamDeckProfile", &heavy);
    assert!(pending.is_ok(), "{pending:?}");
    assert_eq!(pending.unwrap().translation.images.len(), 16);
}
