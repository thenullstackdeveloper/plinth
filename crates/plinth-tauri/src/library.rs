//! What Plinth settings does with whole templates: files, and at once. What
//! is inside one is changed in [`crate::editor`].

use std::sync::{Mutex, PoisonError};

use plinth_application::{EditError, TemplateError};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{is_listed, AppPanel, SETTINGS_CHANGED_EVENT};
use crate::displays::in_turn;
use crate::editor::{base_name, not_written};
use crate::import::start_import_over_settings;
use crate::say::{language_now, Failure, ReasonDto};
use crate::templates::TemplateFolders;
use crate::tray::{
    open_templates_folder, rebuild_templates_menu, reload_templates, template_label,
};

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
}

/// Copies the template `key` of `folders` to the user's, with its images, and
/// gives the key of the copy.
pub fn duplicate_on(folders: &TemplateFolders, key: &str) -> Result<String, LibraryError> {
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let package = folders.read(key).map_err(LibraryError::Read)?;
    folders
        .user
        .copy_from(&package, &package.yaml, &base_name(Some(key)))
        .map_err(|error| LibraryError::Edit(not_written(error)))
}

/// Copies the template `key`, as its file is now, and answers with the key of
/// the copy. The panel keeps the one it has, and the applications theirs.
#[tauri::command]
pub async fn duplicate_template(key: String, app: AppHandle) -> Result<String, ReasonDto> {
    in_turn(|| {
        let copy = duplicate_on(&app.state::<TemplateFolders>(), &key).map_err(|error| {
            language_now(&app).reason(&Failure::Library {
                name: template_label(&key),
                error: &error,
            })
        })?;
        {
            let panel = app.state::<Mutex<AppPanel>>();
            let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
            rebuild_templates_menu(&app, &panel);
        }
        if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
            eprintln!("plinth: could not tell the settings a template was copied: {e}");
        }
        Ok(copy)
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
    use crate::say::UiLanguage;
    use plinth_application::{AppName, Association};
    use plinth_infra::template_dir::TemplateDir;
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

        assert_eq!(
            duplicate_on(&desk.folders, "raid/"),
            Ok("raid 2/".to_string())
        );
        assert_eq!(desk.files("user/raid 2"), original);
        assert_eq!(desk.files("user/raid"), original, "the original");
        // Another copy goes over none.
        assert_eq!(
            duplicate_on(&desk.folders, "raid/"),
            Ok("raid 3/".to_string())
        );
        assert_eq!(desk.files("user/raid 2"), original);

        // A file alone has no images, and its copy is a folder that can have them.
        assert_eq!(
            duplicate_on(&desk.folders, "alone.yaml"),
            Ok("alone 2/".to_string())
        );
        assert_eq!(
            desk.files("user/alone 2").into_keys().collect::<Vec<_>>(),
            ["template.yaml"]
        );
        assert_eq!(
            desk.folders.user.list().unwrap(),
            ["alone 2/", "alone.yaml", "raid 2/", "raid 3/", "raid/"]
        );
    }

    #[test]
    fn a_copy_of_a_builtin_is_mine() {
        let desk = Desk::new(
            "builtin",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("builtin/desktop/mist.webp", MIST),
                ("builtin/features.yaml", FOLDERS_TEMPLATE.as_bytes()),
            ],
        );
        let builtin = desk.files("builtin");

        for (key, yaml, image) in [
            ("builtin:desktop/", KEYS_TEMPLATE, Some(MIST)),
            ("builtin:features.yaml", FOLDERS_TEMPLATE, None),
        ] {
            let copy = duplicate_on(&desk.folders, key).expect("it is copied");
            assert!(!copy.starts_with("builtin:"), "{copy}");
            assert!(desk.folders.user.list().unwrap().contains(&copy), "{copy}");
            assert_eq!(desk.folders.read(&copy).unwrap().yaml, yaml, "{copy}");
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
        let copy = duplicate_on(&desk.folders, "raid.yaml").expect("it is copied");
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
                duplicate_on(&desk.folders, key),
                Err(LibraryError::NotListed),
                "{key:?}"
            );
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }
}
