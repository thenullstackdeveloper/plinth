//! The template of each application, in `applications.json`, next to
//! `prefs.json`. Plinth settings writes it, and the user can too: it is read
//! again before anything is written, and one that is not valid is never
//! written over.

use std::path::PathBuf;

use plinth_application::{AppName, ApplicationsStore, Association, StoreError, StoreProblem};
use serde::{Deserialize, Serialize};

use crate::data_dir::DataDir;

pub const APPLICATIONS_FILE: &str = "applications.json";

/// The file as it is written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplicationsDto {
    applications: Vec<ApplicationDto>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplicationDto {
    /// The file name of the program: `enshrouded.exe`.
    program: String,
    name: String,
    /// The template's key, as `last_template` in `prefs.json`.
    template: String,
}

/// The `applications.json` of a data folder.
pub struct FsApplicationsStore {
    path: PathBuf,
}

impl FsApplicationsStore {
    pub fn in_dir(data: &DataDir) -> Self {
        Self {
            path: data.path().join(APPLICATIONS_FILE),
        }
    }
}

/// What is wrong with the file of the applications.
fn problem(problem: StoreProblem) -> StoreError {
    StoreError {
        file: APPLICATIONS_FILE,
        problem,
    }
}

impl ApplicationsStore for FsApplicationsStore {
    /// None without the file. A program that is there twice keeps the first.
    /// A byte-order mark at the start is skipped.
    fn load(&self) -> Result<Vec<Association>, StoreError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(problem(StoreProblem::Unreadable(e.to_string()))),
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let file: ApplicationsDto = serde_json::from_str(text)
            .map_err(|e| problem(StoreProblem::NotValid(e.to_string())))?;
        let mut all: Vec<Association> = Vec::with_capacity(file.applications.len());
        for dto in file.applications {
            let app = AppName::new(&dto.program).ok_or_else(|| {
                problem(StoreProblem::NoProgram {
                    name: dto.name.clone(),
                })
            })?;
            if all.iter().all(|a| a.app != app) {
                all.push(Association {
                    app,
                    label: dto.name,
                    template: dto.template,
                });
            }
        }
        Ok(all)
    }

    /// The file is written apart and then takes its place, so a write that
    /// stops half way leaves the one there was.
    fn save(&self, all: &[Association]) -> Result<(), StoreError> {
        let failed = |e: std::io::Error| problem(StoreProblem::NotWritten(e.to_string()));
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        let file = ApplicationsDto {
            applications: all
                .iter()
                .map(|a| ApplicationDto {
                    program: a.app.as_str().to_string(),
                    name: a.label.clone(),
                    template: a.template.clone(),
                })
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&file).map_err(|e| failed(e.into()))?;
        text.push('\n');
        let written = self.path.with_extension("json.new");
        std::fs::write(&written, text).map_err(failed)?;
        std::fs::rename(&written, &self.path).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::AppName;

    /// A folder of its own for `test`, without a file in it, and the store
    /// on it.
    fn store_for(test: &str) -> (PathBuf, FsApplicationsStore) {
        let dir =
            std::env::temp_dir().join(format!("plinth-applications-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = FsApplicationsStore::in_dir(&DataDir::test(&dir).unwrap());
        (dir, store)
    }

    fn association(program: &str, label: &str, template: &str) -> Association {
        Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        }
    }

    /// What the folder `dir` holds.
    fn files(dir: &std::path::Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    #[test]
    fn roundtrip() {
        let (dir, store) = store_for("roundtrip");
        let all = [
            association("enshrouded.exe", "Enshrouded", "mist/"),
            association("chat.exe", r#"The "chat" ñ"#, "builtin:desktop/"),
        ];

        store.save(&all).unwrap();

        assert_eq!(store.load().unwrap(), all);
        let text = std::fs::read_to_string(dir.join("applications.json")).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            serde_json::json!({ "applications": [
                { "program": "enshrouded.exe", "name": "Enshrouded", "template": "mist/" },
                { "program": "chat.exe", "name": "The \"chat\" ñ", "template": "builtin:desktop/" },
            ] })
        );

        // Another save takes the place of the first, and what it was written
        // in is not left behind.
        store.save(&all[1..]).unwrap();
        assert_eq!(store.load().unwrap(), all[1..]);
        assert_eq!(files(&dir), ["applications.json"]);
        store.save(&[]).unwrap();
        assert_eq!(store.load().unwrap(), []);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_file_has_no_applications() {
        let (dir, store) = store_for("missing");
        assert_eq!(store.load().unwrap(), []);
        // Reading does not write one.
        assert_eq!(files(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Windows PowerShell 5 and Notepad's "UTF-8 with BOM" start the file
    /// with a byte-order mark: it is read as if it were not there.
    #[test]
    fn a_file_with_a_byte_order_mark_is_read() {
        let (dir, store) = store_for("bom");
        std::fs::write(
            dir.join(APPLICATIONS_FILE),
            "\u{feff}{ \"applications\": [ { \"program\": \"game.exe\", \"name\": \"The game\", \"template\": \"mist/\" } ] }",
        )
        .unwrap();

        assert_eq!(
            store.load().unwrap(),
            [association("game.exe", "The game", "mist/")]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_invalid_file_is_an_error_and_stays_as_it_was() {
        let (dir, store) = store_for("invalid");
        let path = dir.join(APPLICATIONS_FILE);
        for text in [
            "",
            r#"{ "applications": [ "#,
            r#"{ "apps": [] }"#,
            r#"{ "applications": [], "version": 1 }"#,
            r#"{ "applications": [ { "program": "a.exe", "name": "A" } ] }"#,
            r#"{ "applications": [ { "program": "a.exe", "name": "A", "template": "a/", "icon": "a.png" } ] }"#,
            // A program without a name is no application.
            r#"{ "applications": [ { "program": "", "name": "A", "template": "a/" } ] }"#,
        ] {
            std::fs::write(&path, text).unwrap();
            let why = store.load().expect_err(text).to_string();
            assert!(
                why.starts_with("applications.json is not valid: "),
                "{text}: {why}"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            assert_eq!(files(&dir), ["applications.json"], "{text}");
        }

        // One that is there and cannot be read is not a missing one.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let system = std::fs::read_to_string(&path).unwrap_err();
        let read = store.load().map_err(|e| e.to_string());
        assert_eq!(
            read,
            Err(format!("applications.json cannot be read: {system}"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_application_without_a_program_is_told_by_its_name() {
        let (dir, store) = store_for("no-program");
        std::fs::write(
            dir.join(APPLICATIONS_FILE),
            r#"{ "applications": [
                { "program": "game.exe", "name": "The game", "template": "mist/" },
                { "program": "", "name": "Map", "template": "a/" }
            ] }"#,
        )
        .unwrap();
        assert_eq!(
            store.load().map_err(|e| e.to_string()),
            Err("applications.json is not valid: `Map` has no program".to_string())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_list_that_cannot_be_written_says_what_the_system_says() {
        let (dir, store) = store_for("unwritable");
        // The file it is written in first is a folder.
        let taken = dir.join("applications.json.new");
        std::fs::create_dir(&taken).unwrap();
        let system = std::fs::write(&taken, "").unwrap_err();
        assert_eq!(
            store.save(&[]).map_err(|e| e.to_string()),
            Err(format!("applications.json could not be written: {system}"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_first_of_a_repeated_app_counts() {
        let (dir, store) = store_for("repeated");
        std::fs::write(
            dir.join(APPLICATIONS_FILE),
            r#"{ "applications": [
                { "program": "game.exe", "name": "The game", "template": "mist/" },
                { "program": "chat.exe", "name": "The chat", "template": "chat/" },
                { "program": "Game.EXE", "name": "Again", "template": "fog/" }
            ] }"#,
        )
        .unwrap();

        assert_eq!(
            store.load().unwrap(),
            [
                association("game.exe", "The game", "mist/"),
                association("chat.exe", "The chat", "chat/"),
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
