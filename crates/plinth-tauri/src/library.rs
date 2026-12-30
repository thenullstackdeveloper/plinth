//! What Plinth settings does with whole templates: files, and at once. What
//! is inside one is changed in [`crate::editor`].

use std::sync::{Mutex, PoisonError};

use plinth_application::{Change, EditError, TemplateError};
use plinth_domain::{TemplateTitle, TitleProblem};
use plinth_infra::template_edit::{edited, retitled, Revision};
use plinth_infra::template_head::head_of;
use plinth_infra::template_text::EditLanguages;
use tauri::{AppHandle, Emitter, Manager};

use crate::applications::tell_question;
use crate::commands::{is_listed, AppPanel, SETTINGS_CHANGED_EVENT};
use crate::displays::in_turn;
use crate::editor::{not_written, write_over, OpenedTemplates};
use crate::import::start_import_over_settings;
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{parse_template_key, same_title, TemplateFolders, TemplateSource};
use crate::tray::{open_templates_folder, rebuild_templates_menu, reload_templates};

/// Why something was not done to a whole template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryError {
    /// It is not one of those listed in their folders.
    NotListed,
    /// It is one of Plinth's, which are never written.
    Builtin,
    /// What was written in it could not be.
    Edit(EditError),
    /// It could not be read to copy it.
    Read(TemplateError),
    /// What was asked for cannot be a title.
    BadTitle(TitleProblem),
    /// Another one of the user's has that title.
    TitleTaken(String),
}

/// Copies the template `key` of `folders` to the user's, with its images and a
/// title of its own, and gives the key of the copy.
pub fn duplicate_on(
    folders: &TemplateFolders,
    key: &str,
    language: UiLanguage,
) -> Result<String, LibraryError> {
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let package = folders.read(key).map_err(LibraryError::Read)?;
    let free = folders.free_title_of_copy(Some(key), language);
    let yaml = retitled(&package.yaml, &free.title).map_err(LibraryError::Edit)?;
    folders
        .user
        .copy_from(&package, &yaml, &free.folder)
        .map_err(|error| LibraryError::Edit(not_written(error)))
}

/// Copies the template `key`, as its file is now, and answers with the key of
/// the copy. The panel keeps the one it has, and the applications theirs.
#[tauri::command]
pub async fn duplicate_template(key: String, app: AppHandle) -> Result<String, ReasonDto> {
    in_turn(|| {
        let copy = duplicate_on(&app.state::<TemplateFolders>(), &key, language_now(&app))
            .map_err(|error| not_done(&app, &key, &error))?;
        tell_templates_changed(&app);
        Ok(copy)
    })
}

/// Why `error` left the template `key` as it was, for who asked.
fn not_done(app: &AppHandle, key: &str, error: &LibraryError) -> ReasonDto {
    let language = language_now(app);
    let folders = app.state::<TemplateFolders>();
    language.reason(&Failure::Library {
        name: &folders.title_of(Some(key), language),
        error,
    })
}

/// Tells the tray and Plinth settings that the templates are others, or are
/// called in another way.
fn tell_templates_changed(app: &AppHandle) {
    {
        let panel = app.state::<Mutex<AppPanel>>();
        let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        rebuild_templates_menu(app, &panel);
    }
    if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the settings the templates changed: {e}");
    }
}

/// Gives the user's template `key` the title `title`, in `language` if it has
/// it in several, and the game `game`: what is not given is not touched. Its
/// key stays, and with it all that has it; the drafts of `all` go on from what
/// the file says now.
pub fn rename_on(
    folders: &TemplateFolders,
    all: &OpenedTemplates,
    key: &str,
    title: Option<&str>,
    game: Option<&str>,
    language: UiLanguage,
) -> Result<(), LibraryError> {
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let Some((TemplateSource::User, name)) = parse_template_key(key) else {
        return Err(LibraryError::Builtin);
    };
    let package = folders.user.read(name);
    let package = package.map_err(|error| LibraryError::Edit(not_written(error)))?;
    let head = head_of(&package.yaml);
    let mut changes = Vec::new();
    if let Some(title) = title {
        let title = TemplateTitle::new(title.trim()).map_err(LibraryError::BadTitle)?;
        // Another one can have it already, written by hand: that is said too.
        let mine = folders.titles_of_user().into_iter();
        let others = mine.filter(|(other, _)| other != key);
        let mut others = others.flat_map(|(_, titles)| titles);
        if let Some(taken) = others.find(|one| same_title(one) == same_title(title.as_str())) {
            return Err(LibraryError::TitleTaken(taken));
        }
        let (titles, tag) = (head.title.as_ref(), language.language());
        if titles.map(|titles| titles.shown(&tag)) != Some(title.as_str()) {
            changes.push(Change::Title {
                text: title.as_str().to_string(),
                language: titles.and_then(|titles| titles.entry(&tag)),
            });
        }
    }
    if let Some(game) = game.filter(|game| *game != head.game) {
        changes.push(Change::Game(game.to_string()));
    }
    if changes.is_empty() {
        return Ok(());
    }
    let from = Revision::new(&package.yaml);
    let yaml = edited(&from, &changes, &EditLanguages::default()).map_err(LibraryError::Edit)?;
    write_over(&folders.user, name, &from, &yaml).map_err(LibraryError::Edit)?;
    all.rewritten(key, &from, &Revision::new(&yaml), &changes);
    Ok(())
}

/// [`rename_on`], in its turn, told to the tray and to the settings.
#[tauri::command]
pub async fn rename_template(
    key: String,
    title: Option<String>,
    game: Option<String>,
    app: AppHandle,
) -> Result<(), ReasonDto> {
    in_turn(|| {
        let folders = app.state::<TemplateFolders>();
        let (title, game) = (title.as_deref(), game.as_deref());
        rename_on(
            &folders,
            &app.state(),
            &key,
            title,
            game,
            language_now(&app),
        )
        .map_err(|error| not_done(&app, &key, &error))?;
        tell_templates_changed(&app);
        // The panel may be asking about it.
        tell_question(&app);
        Ok(())
    })
}

/// What the tray's `Import Stream Deck profile…` does, asking over Plinth
/// settings.
#[tauri::command]
pub async fn import_profile(app: AppHandle) {
    start_import_over_settings(&app);
}

/// What the tray's `Reload templates` does.
#[tauri::command]
pub async fn reload_library(app: AppHandle) {
    reload_templates(&app);
}

/// What the tray's `Open templates folder` does.
#[tauri::command]
pub async fn open_library_folder(app: AppHandle) {
    open_templates_folder(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{template_list_of, OnPanel, TemplateChoiceDto, TemplateListDto};
    use crate::panel::{FOLDERS_TEMPLATE, KEYS_TEMPLATE, PANEL_SIZE};
    use crate::templates::{check_template, pick_startup_template, titled};
    use plinth_application::{AppName, Association};
    use plinth_infra::strict_yaml;
    use plinth_infra::template_dir::TemplateDir;
    use plinth_infra::template_head::Titles;
    use serde_json::Value;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// The bytes of a picture: not text, so one that is copied as text is not the same.
    const MIST: &[u8] = b"RIFF\x00\xff\xfe\x0d\x0a\x1aWEBP";
    const WOLF: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x80";

    /// The two folders, of the test alone, which go away with it.
    struct Desk {
        root: PathBuf,
        folders: TemplateFolders,
    }

    impl Desk {
        /// With the files `files`, each by its path from the root: `builtin/…` or `user/…`.
        fn new(test: &str, files: &[(&str, &[u8])]) -> Self {
            let root =
                std::env::temp_dir().join(format!("plinth-library-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for folder in ["builtin", "user"] {
                std::fs::create_dir_all(root.join(folder)).unwrap();
            }
            for (path, bytes) in files {
                let file = root.join(path);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, bytes).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            Self { root, folders }
        }

        /// Every file under the folder `folder`, by its path from there, with its bytes.
        fn files(&self, folder: &str) -> BTreeMap<String, Vec<u8>> {
            fn walk(root: &Path, dir: &Path, all: &mut BTreeMap<String, Vec<u8>>) {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        walk(root, &path, all);
                    } else {
                        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                        all.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
                    }
                }
            }
            let root = self.root.join(folder);
            let mut all = BTreeMap::new();
            walk(&root, &root, &mut all);
            all
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn duplicate(desk: &Desk, key: &str) -> Result<String, LibraryError> {
        duplicate_on(&desk.folders, key, UiLanguage::English)
    }

    /// What `yaml` says.
    fn said(yaml: &str) -> Value {
        strict_yaml::from_str(yaml).unwrap()
    }

    /// What `yaml` says, once it is called `title` in every language.
    fn called(yaml: &str, title: &str) -> Value {
        let mut said = said(yaml);
        said["metadata"]["name"] = title.into();
        said
    }

    /// A copy says its title since they have one, so its text is no longer the
    /// one of the original: the rest of it is.
    #[test]
    fn a_copy_brings_its_images() {
        let desk = Desk::new(
            "images",
            &[
                ("user/raid/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid/mist.webp", MIST),
                ("user/raid/images/wolf.png", WOLF),
                ("user/alone.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        let original = desk.files("user/raid");
        /// Whether the folder of the copy has all of the original, with its title.
        fn is_copy(copy: &Desk, folder: &str, original: &BTreeMap<String, Vec<u8>>) {
            let mut files = copy.files(&format!("user/{folder}"));
            let yaml = files.insert("template.yaml".into(), KEYS_TEMPLATE.into());
            let yaml = String::from_utf8(yaml.expect("it has its template")).unwrap();
            assert_eq!(said(&yaml), called(KEYS_TEMPLATE, folder));
            assert_eq!(files, *original);
        }

        assert_eq!(duplicate(&desk, "raid/"), Ok("raid 2/".to_string()));
        is_copy(&desk, "raid 2", &original);
        assert_eq!(desk.files("user/raid"), original, "the original");
        // Another copy goes over none.
        assert_eq!(duplicate(&desk, "raid/"), Ok("raid 3/".to_string()));
        is_copy(&desk, "raid 2", &original);
        is_copy(&desk, "raid 3", &original);

        // A file alone has no images, and its copy is a folder that can have them.
        assert_eq!(duplicate(&desk, "alone.yaml"), Ok("alone 2/".to_string()));
        assert_eq!(
            desk.files("user/alone 2").into_keys().collect::<Vec<_>>(),
            ["template.yaml"]
        );
        assert_eq!(
            desk.folders.user.list().unwrap(),
            ["alone 2/", "alone.yaml", "raid 2/", "raid 3/", "raid/"]
        );
    }

    /// Those of Plinth have a title now, and the copy is called after it and not
    /// after their folder.
    #[test]
    fn a_copy_of_a_builtin_is_mine() {
        let (desktop, features) = (
            titled(KEYS_TEMPLATE, "Desktop"),
            titled(FOLDERS_TEMPLATE, "{ en: Features, es: Funciones }"),
        );
        let desk = Desk::new(
            "builtin",
            &[
                ("builtin/desktop/template.yaml", desktop.as_bytes()),
                ("builtin/desktop/mist.webp", MIST),
                ("builtin/features.yaml", features.as_bytes()),
            ],
        );
        let builtin = desk.files("builtin");

        for (key, title, yaml, image) in [
            ("builtin:desktop/", "Desktop 2", KEYS_TEMPLATE, Some(MIST)),
            (
                "builtin:features.yaml",
                "Features 2",
                FOLDERS_TEMPLATE,
                None,
            ),
        ] {
            let copy = duplicate(&desk, key).expect("it is copied");
            assert_eq!(copy, format!("{title}/"));
            assert!(desk.folders.user.list().unwrap().contains(&copy), "{copy}");
            let text = desk.folders.read(&copy).unwrap().yaml;
            assert_eq!(said(&text), called(yaml, title), "{copy}");
            let files = desk.files(&format!("user/{copy}"));
            assert_eq!(files.get("mist.webp").map(Vec::as_slice), image, "{copy}");
        }
        assert_eq!(desk.folders.user.list().unwrap().len(), 2);
        assert_eq!(desk.files("builtin"), builtin, "those of Plinth");
    }

    #[test]
    fn a_copy_changes_neither_the_panel_nor_the_applications() {
        let desk = Desk::new(
            "apart",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid.yaml", FOLDERS_TEMPLATE.as_bytes()),
            ],
        );
        let associations = [Association {
            app: AppName::new("enshrouded.exe").unwrap(),
            label: "Enshrouded".into(),
            template: "raid.yaml".into(),
        }];
        let list = || {
            template_list_of(
                &desk.folders,
                &associations,
                OnPanel {
                    active: Some("raid.yaml"),
                    last: Some("builtin:desktop/"),
                    app: Some("Enshrouded"),
                    ..OnPanel::default()
                },
                PANEL_SIZE,
                UiLanguage::English,
            )
        };
        let before = list();
        let copy = duplicate(&desk, "raid.yaml").expect("it is copied");
        let after = list();

        let of = |list: &TemplateListDto, key: &str| -> Option<TemplateChoiceDto> {
            list.user.iter().find(|one| one.key == key).cloned()
        };
        let original = of(&after, "raid.yaml").expect("the original");
        assert_eq!(original.applications, ["Enshrouded"]);
        let applications = of(&after, &copy).expect("the copy").applications;
        assert_eq!(applications, Vec::<String>::new());
        // But for the copy, nothing is other than it was.
        let without = TemplateListDto {
            user: after
                .user
                .iter()
                .filter(|one| one.key != copy)
                .cloned()
                .collect(),
            ..after.clone()
        };
        assert_eq!(without, before);
    }

    #[test]
    fn one_that_is_not_listed_is_refused() {
        let desk = Desk::new(
            "not-listed",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/empty/notes.txt", b"no template"),
                ("outside.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        let before = desk.files("");
        for key in [
            "gone.yaml",
            "gone/",
            "empty/",
            "raid/",
            "desktop/",
            "builtin:raid.yaml",
            "../outside.yaml",
            "",
        ] {
            assert_eq!(
                duplicate(&desk, key),
                Err(LibraryError::NotListed),
                "{key:?}"
            );
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }

    // --- The title and the game ---

    /// `mist/`, with its title in two languages and a picture; `raid.yaml`, that
    /// has it in one text; `plain.yaml`, without one; and one of Plinth.
    const MINE: &str = "# Mine.\nschema_version: \"1\"\nmetadata: { name: { en: \"Mist\", es: \"Niebla\" }, game: \"V Rising\", version: \"1\", author: dev }  # me\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: \"m\", label: \"Map\" }  # the map\nsidebar: { default_side: right, components: [] }\n";

    fn titles(test: &str) -> Desk {
        let raid = titled(KEYS_TEMPLATE, "\"Raid\"");
        let desktop = titled(KEYS_TEMPLATE, "{ en: Desktop, es: Escritorio }");
        Desk::new(
            test,
            &[
                ("builtin/desktop/template.yaml", desktop.as_bytes()),
                ("user/mist/template.yaml", MINE.as_bytes()),
                ("user/mist/mist.webp", MIST),
                ("user/raid.yaml", raid.as_bytes()),
                ("user/plain.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        )
    }

    fn rename(desk: &Desk, key: &str, title: &str, game: &str) -> Result<(), LibraryError> {
        rename_in(desk, key, title, game, UiLanguage::English)
    }

    fn rename_in(
        desk: &Desk,
        key: &str,
        title: &str,
        game: &str,
        language: UiLanguage,
    ) -> Result<(), LibraryError> {
        let all = OpenedTemplates::default();
        rename_on(&desk.folders, &all, key, Some(title), Some(game), language)
    }

    #[test]
    fn renaming_keeps_the_key_the_choice_and_the_applications() {
        let desk = titles("rename");
        let associations = [
            ("vrising.exe", "V Rising", "mist/"),
            ("a.exe", "A", "raid.yaml"),
        ]
        .map(|(program, label, template)| Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        });
        let list = |language| {
            let on_panel = OnPanel {
                active: Some("mist/"),
                last: Some("mist/"),
                app: Some("V Rising"),
                ..OnPanel::default()
            };
            template_list_of(&desk.folders, &associations, on_panel, PANEL_SIZE, language)
        };
        let before = list(UiLanguage::English);
        let files = desk.files("");

        rename(&desk, "mist/", "霧の谷 🐺", "V Rising").expect("it is renamed");

        // The same folder and the same files, but for the title in one of them.
        let mut after = desk.files("");
        let text = after.insert("user/mist/template.yaml".into(), MINE.into());
        assert_eq!(after, files);
        assert_eq!(
            String::from_utf8(text.unwrap()).unwrap(),
            MINE.replace("\"Mist\"", "\"霧の谷 🐺\"")
        );
        // And the same list, with its new label wherever it is named.
        let mut expected = before.clone();
        let named = expected.user.iter_mut().find(|one| one.key == "mist/");
        named.expect("it is listed").label = "霧の谷 🐺".into();
        expected.active.as_mut().unwrap().label = "霧の谷 🐺".into();
        assert_eq!(list(UiLanguage::English), expected);
        assert_eq!(expected.user[0].applications, ["V Rising"]);
        // Plinth starts with it, as it did.
        let startup = pick_startup_template(&desk.folders, Some("mist/"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(
            (startup.name.as_deref(), startup.refused),
            (Some("mist/"), None)
        );

        // It is what is seen in this language that changes, and nothing else.
        let title = |language| list(language).active.unwrap().label;
        assert_eq!(title(UiLanguage::Spanish), "Niebla");
        rename_in(&desk, "mist/", "Bruma", "V Rising", UiLanguage::Spanish).unwrap();
        assert_eq!(title(UiLanguage::Spanish), "Bruma");
        assert_eq!(title(UiLanguage::English), "霧の谷 🐺");
        // In one it does not have, what is seen is the English one.
        rename_in(&desk, "mist/", "Fog", "V Rising", UiLanguage::Japanese).unwrap();
        for (language, seen) in [
            (UiLanguage::Japanese, "Fog"),
            (UiLanguage::English, "Fog"),
            (UiLanguage::Spanish, "Bruma"),
        ] {
            assert_eq!(title(language), seen, "{language:?}");
        }

        // One text goes on being one, and one without a title gets it.
        for (key, name) in [("raid.yaml", "Raid 40"), ("plain.yaml", "Plain")] {
            let game = desk.folders.head(key).game;
            rename_in(&desk, key, name, &game, UiLanguage::Spanish).unwrap();
            assert_eq!(desk.folders.head(key).title, Some(Titles::One(name.into())));
            let text = desk.folders.read(key).unwrap().yaml;
            assert_eq!(said(&text), called(KEYS_TEMPLATE, name));
        }
    }

    #[test]
    fn the_game_is_changed() {
        let desk = titles("game");
        rename(&desk, "mist/", "Mist", "Enshrouded: \"co-op\"").unwrap();
        assert_eq!(
            desk.folders.read("mist/").unwrap().yaml,
            MINE.replace("\"V Rising\"", r#""Enshrouded: \"co-op\"""#)
        );
        assert_eq!(desk.folders.head("mist/").game, "Enshrouded: \"co-op\"");

        // The two at once.
        rename(&desk, "mist/", "Fog", "Palworld").unwrap();
        assert_eq!(
            desk.folders.read("mist/").unwrap().yaml,
            MINE.replace("\"V Rising\"", "\"Palworld\"")
                .replace("\"Mist\"", "\"Fog\"")
        );

        // Nothing asked for, nothing written.
        let before = desk.files("");
        rename(&desk, "mist/", "Fog", "Palworld").unwrap();
        assert_eq!(desk.files(""), before);
    }

    /// Only what was touched is given, so the rest of the file is as it was: one
    /// without a title goes on so, beside another of the same name too, and the
    /// spaces and the line breaks somebody wrote stay.
    #[test]
    fn what_is_not_given_is_not_touched() {
        let long = format!("user/{}/template.yaml", "a".repeat(60));
        let spaced =
            titled(KEYS_TEMPLATE, "\" Mist \"").replace("game: \"Desktop\"", "game: \" A \"");
        assert!(spaced.contains("\" A \""));
        let desk = Desk::new(
            "one-alone",
            &[
                ("user/plain/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/plain.yaml", KEYS_TEMPLATE.as_bytes()),
                (long.as_str(), KEYS_TEMPLATE.as_bytes()),
                ("user/spaced.yaml", spaced.as_bytes()),
                ("user/other.yaml", spaced.as_bytes()),
            ],
        );
        let all = OpenedTemplates::default();
        let give = |key: &str, title, game| {
            rename_on(&desk.folders, &all, key, title, game, UiLanguage::English)
        };
        let long = format!("{}/", "a".repeat(60));
        for key in ["plain/", "plain.yaml", long.as_str()] {
            assert_eq!(give(key, None, Some("Palworld")), Ok(()), "{key}");
            let head = desk.folders.head(key);
            assert_eq!((head.title, head.game.as_str()), (None, "Palworld"));
        }
        give("spaced.yaml", None, Some("Palworld")).unwrap();
        let head = desk.folders.head("spaced.yaml");
        assert_eq!(head.title, Some(Titles::One(" Mist ".into())));
        give("other.yaml", Some("Fog"), None).unwrap();
        assert_eq!(desk.folders.head("other.yaml").game, " A ");
    }

    /// One of Plinth that says no title is copied as its folder or its file.
    #[test]
    fn a_copy_of_a_builtin_without_a_title_goes_by_its_folder() {
        let desk = Desk::new(
            "builtin-untitled",
            &[
                ("builtin/raid/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("builtin/mist.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        for (key, title) in [
            ("builtin:raid/", "raid 2"),
            ("builtin:raid/", "raid 3"),
            ("builtin:mist.yaml", "mist 2"),
        ] {
            assert_eq!(duplicate(&desk, key), Ok(format!("{title}/")));
            let head = desk.folders.head(&format!("{title}/"));
            assert_eq!(head.title, Some(Titles::One(title.into())));
        }
    }

    #[test]
    fn a_builtin_is_not_renamed() {
        let desk = titles("rename-builtin");
        let before = desk.files("");
        for (title, game) in [("Mine", "Desktop"), ("Desktop", "Mine")] {
            assert_eq!(
                rename(&desk, "builtin:desktop/", title, game),
                Err(LibraryError::Builtin)
            );
        }
        for key in ["gone.yaml", "gone/", "mist", "../outside.yaml", ""] {
            assert_eq!(
                rename(&desk, key, "Mine", "Desktop"),
                Err(LibraryError::NotListed),
                "{key:?}"
            );
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }

    #[test]
    fn two_of_mine_cannot_share_a_title() {
        let desk = titles("rename-taken");
        let before = desk.files("");
        for title in ["Raid", "rAID"] {
            match rename(&desk, "mist/", title, "Palworld") {
                Err(LibraryError::TitleTaken(taken)) => {
                    assert!(taken.eq_ignore_ascii_case("raid"), "{taken}");
                }
                other => panic!("{title}: {other:?}"),
            }
        }
        // What cannot be a title is none's.
        for (title, problem) in [
            (String::new(), TitleProblem::Empty),
            ("  ".into(), TitleProblem::Empty),
            ("霧".repeat(41), TitleProblem::TooLong),
            ("Mist\nRaid".into(), TitleProblem::LineBreak),
        ] {
            assert_eq!(
                rename(&desk, "mist/", &title, "Palworld"),
                Err(LibraryError::BadTitle(problem)),
                "{title:?}"
            );
        }
        assert_eq!(
            desk.files(""),
            before,
            "nothing is written, the game either"
        );

        // Its own, with other capitals; one of Plinth's; and one that others had.
        let longest = "霧".repeat(40);
        for title in ["MIST", "Desktop", longest.as_str(), "Mist"] {
            assert_eq!(rename(&desk, "mist/", title, "V Rising"), Ok(()), "{title}");
        }
        rename(&desk, "raid.yaml", "Fog", "Desktop").unwrap();
        assert_eq!(rename(&desk, "mist/", "Raid", "V Rising"), Ok(()));
    }

    /// Written by hand, two of them share it: whoever writes it again is told.
    #[test]
    fn a_title_two_of_mine_have_is_taken() {
        let mist = titled(KEYS_TEMPLATE, "\"Mist\"");
        let desk = Desk::new(
            "rename-shared",
            &[
                ("user/one.yaml", mist.as_bytes()),
                ("user/two.yaml", mist.as_bytes()),
            ],
        );
        let game = desk.folders.head("two.yaml").game;
        assert_eq!(
            rename(&desk, "two.yaml", "Mist", &game),
            Err(LibraryError::TitleTaken("Mist".into()))
        );
        // The title another has in a language that is not the one of now, too.
        let desk = titles("rename-other-language");
        assert_eq!(
            rename(&desk, "raid.yaml", "niebla", "Desktop"),
            Err(LibraryError::TitleTaken("Niebla".into()))
        );
    }

    /// It would be another in more than one place of its file.
    const ALIASED: &str = "schema_version: \"1\"\nmetadata: { name: Mist, game: &game \"V Rising\", version: \"1\", author: *game }\npages: [{ id: main, components: [{ id: map, position: { row: 0, col: 0 }, keys: \"m\", label: \"Map\" }] }]\nsidebar: { default_side: right, components: [] }\n";

    #[test]
    fn one_with_aliases_says_why() {
        let desk = Desk::new("rename-aliases", &[("user/mist.yaml", ALIASED.as_bytes())]);
        let loads = check_template(&desk.folders.read("mist.yaml").unwrap(), PANEL_SIZE);
        assert_eq!(loads, Ok(()), "it can be on the panel");
        for (title, game) in [("Fog", "V Rising"), ("Mist", "Palworld")] {
            let refused = rename(&desk, "mist.yaml", title, game);
            assert_eq!(refused, Err(LibraryError::Edit(EditError::Shortcuts)));
        }
        assert_eq!(desk.folders.read("mist.yaml").unwrap().yaml, ALIASED);
    }

    #[test]
    fn one_with_aliases_is_not_duplicated() {
        let desk = Desk::new(
            "duplicate-aliases",
            &[
                ("user/mist.yaml", ALIASED.as_bytes()),
                ("user/words.yaml", b"pages: ["),
            ],
        );
        let before = desk.files("");
        assert_eq!(
            duplicate(&desk, "mist.yaml"),
            Err(LibraryError::Edit(EditError::Shortcuts))
        );
        assert!(duplicate(&desk, "words.yaml").is_err());
        assert_eq!(desk.files(""), before, "no copy without its title");
    }

    #[test]
    fn a_copy_has_its_title_in_every_language() {
        let desk = titles("copy-languages");
        let spanish = UiLanguage::Spanish;
        for (key, copy) in [
            ("builtin:desktop/", "Escritorio 2"),
            ("builtin:desktop/", "Escritorio 3"),
            ("mist/", "Niebla 2"),
            // Of a copy, another number.
            ("raid.yaml", "Raid 2"),
        ] {
            let made = duplicate_on(&desk.folders, key, spanish).expect("it is copied");
            assert_eq!(made, format!("{copy}/"));
            assert_eq!(
                desk.folders.head(&made).title,
                Some(Titles::One(copy.into()))
            );
            for language in UiLanguage::ALL {
                assert_eq!(desk.folders.title_of(Some(&made), language), copy);
            }
        }
        // Those they were made of go on as they were.
        assert_eq!(desk.folders.read("mist/").unwrap().yaml, MINE);
        let title = desk
            .folders
            .title_of(Some("builtin:desktop/"), UiLanguage::English);
        assert_eq!(title, "Desktop");
    }
}
