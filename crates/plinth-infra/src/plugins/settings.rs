//! What the user chose of the plugins, in `plugins.json`, next to `prefs.json`: which are off
//! and their settings, and only what is not as it comes, so a new value of a plugin reaches
//! whoever did not touch it.
//!
//! ```json
//! { "plugins": { "performance-meter": { "off": true, "settings": { "cpu_warn": 60 } } } }
//! ```
//!
//! What this Plinth does not know there, as a later one may write, stays as it is.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;

use plinth_application::{
    OnePlugin, PluginPrefs, PluginStore, Stopped, StoreError, StoreProblem, WidgetError,
};
use plinth_domain::{ParamValue, WidgetName, Word};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::data_dir::DataDir;

pub const PLUGINS_FILE: &str = "plugins.json";

/// Where one that cannot be understood is put aside.
pub const BROKEN_PLUGINS_FILE: &str = "plugins.broken.json";

/// The file as it is written, with all there is in it.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct FileDto {
    plugins: BTreeMap<String, PluginDto>,
    /// What this Plinth does not know.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct PluginDto {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    off: bool,
    /// Why it stopped by itself, in one word.
    #[serde(skip_serializing_if = "Option::is_none")]
    stopped: Option<String>,
    /// Nobody has been told that it did.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    untold: bool,
    #[serde(skip_serializing_if = "Map::is_empty")]
    settings: Map<String, Value>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl PluginDto {
    /// What this Plinth knows of it.
    fn known(&self) -> OnePlugin {
        let settings = self.settings.iter();
        OnePlugin {
            off: self.off,
            stopped: self.stopped.as_deref().map(stopped_by),
            untold: self.untold,
            settings: settings
                .filter_map(|(id, value)| Some((Word::new(id)?, value_of(value)?)))
                .collect(),
        }
    }

    /// Puts `one` in the place of what this Plinth knows of it.
    fn put(&mut self, one: &OnePlugin) {
        self.off = one.off;
        // One it has still for the same reason keeps its word, which may be of a later version.
        if self.stopped.as_deref().map(stopped_by) != one.stopped {
            self.stopped = one.stopped.as_ref().map(|stopped| word_for(&stopped.why));
        }
        self.untold = one.untold;
        self.settings
            .retain(|id, value| Word::new(id).is_none() || value_of(value).is_none());
        for (id, value) in &one.settings {
            let value = match value {
                ParamValue::Number(n) => Value::from(*n),
                ParamValue::Flag(on) => Value::from(*on),
                ParamValue::Choice(word) => Value::from(word.as_str()),
            };
            self.settings.insert(id.as_str().to_string(), value);
        }
    }

    /// Whether it is as it comes, and there is nothing else to keep of it.
    fn is_empty(&self) -> bool {
        self.known() == OnePlugin::default() && self.settings.is_empty() && self.rest.is_empty()
    }
}

/// A value of a setting, by how it is written; `None` if it is of no type this Plinth has.
fn value_of(value: &Value) -> Option<ParamValue> {
    match value {
        Value::Number(n) => i32::try_from(n.as_i64()?).ok().map(ParamValue::Number),
        Value::Bool(on) => Some(ParamValue::Flag(*on)),
        Value::String(text) => Word::new(text).map(ParamValue::Choice),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

const OUT_OF_TIME: &str = "out_of_time";
const OUT_OF_MEMORY: &str = "out_of_memory";
const BAD_ANSWER: &str = "bad_answer";
const CRASHED: &str = "crashed";

/// Why a plugin stopped, in the word of the file: what its brain said is for the log alone.
fn word_for(why: &WidgetError) -> String {
    let word = match why {
        WidgetError::OutOfTime => OUT_OF_TIME,
        WidgetError::OutOfMemory => OUT_OF_MEMORY,
        WidgetError::BadAnswer(_) => BAD_ANSWER,
        // The last two stop nothing.
        WidgetError::Crashed(_) | WidgetError::Off | WidgetError::Unknown => CRASHED,
    };
    word.to_string()
}

/// The same, read. With a word of a later version it stopped all the same.
fn stopped_by(word: &str) -> Stopped {
    let why = match word {
        OUT_OF_TIME => WidgetError::OutOfTime,
        OUT_OF_MEMORY => WidgetError::OutOfMemory,
        BAD_ANSWER => WidgetError::BadAnswer(String::new()),
        other => WidgetError::Crashed(other.to_string()),
    };
    Stopped { why }
}

/// What is wrong with the file of the plugins.
fn problem(problem: StoreProblem) -> StoreError {
    StoreError {
        file: PLUGINS_FILE,
        problem,
    }
}

fn not_written(e: std::io::Error) -> StoreError {
    problem(StoreProblem::NotWritten(e.to_string()))
}

/// The `plugins.json` of a data folder.
pub struct FsPluginStore {
    path: PathBuf,
}

impl FsPluginStore {
    pub fn in_dir(data: &DataDir) -> Self {
        Self {
            path: data.path().join(PLUGINS_FILE),
        }
    }

    /// All there is in the file, and nothing without one. One that cannot be understood is put
    /// aside, and there is nothing either.
    fn read(&self) -> Result<FileDto, StoreError> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(FileDto::default()),
            Err(e) => return Err(problem(StoreProblem::Unreadable(e.to_string()))),
        };
        let text = bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(&bytes);
        serde_json::from_slice(text).or_else(|why| {
            eprintln!("plinth: `{PLUGINS_FILE}` is put aside, as it is not valid: {why}");
            self.set_aside()?;
            Ok(FileDto::default())
        })
    }

    /// To [`BROKEN_PLUGINS_FILE`], or, if there is one already, to the first name with a number
    /// that is free: the one of another time stays too.
    fn set_aside(&self) -> Result<(), StoreError> {
        let first = self.path.with_file_name(BROKEN_PLUGINS_FILE);
        let others = (2..).map(|n| self.path.with_file_name(format!("plugins.broken-{n}.json")));
        let is_free = |path: &PathBuf| std::fs::symlink_metadata(path).is_err();
        let free = std::iter::once(first).chain(others).find(is_free);
        match free.map(|free| std::fs::rename(&self.path, free)) {
            Some(Err(e)) if e.kind() != ErrorKind::NotFound => Err(not_written(e)),
            _ => Ok(()),
        }
    }
}

impl PluginStore for FsPluginStore {
    fn load(&self) -> Result<PluginPrefs, StoreError> {
        let plugins = self.read()?.plugins;
        let known = plugins
            .iter()
            .filter_map(|(name, one)| Some((WidgetName::new(name)?, one.known())));
        Ok(PluginPrefs {
            plugins: known.collect(),
        })
    }

    /// The file is written apart and then takes the place of the other, so a write that stops
    /// half way leaves the one there was. What is there and cannot be read is of the user:
    /// nothing is written over it.
    fn save(&self, prefs: &PluginPrefs) -> Result<(), StoreError> {
        let mut file = self.read()?;
        let as_it_comes = OnePlugin::default();
        for (name, one) in &mut file.plugins {
            if let Some(name) = WidgetName::new(name) {
                one.put(prefs.plugins.get(&name).unwrap_or(&as_it_comes));
            }
        }
        for (name, one) in &prefs.plugins {
            let name = name.as_str().to_string();
            file.plugins.entry(name).or_default().put(one);
        }
        file.plugins.retain(|_, one| !one.is_empty());
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(not_written)?;
        }
        let mut text = serde_json::to_string_pretty(&file).map_err(|e| not_written(e.into()))?;
        text.push('\n');
        let written = self.path.with_extension("json.new");
        std::fs::write(&written, text).map_err(not_written)?;
        std::fs::rename(&written, &self.path).map_err(not_written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::Path;

    use plinth_application::{OnePlugin, Stopped, WidgetError};
    use plinth_domain::testing::{choice, values};
    use plinth_domain::{ParamValue, WidgetName};
    use serde_json::{json, Value};

    /// A data folder of the test, which goes away with it, and the store on it.
    struct Data {
        dir: PathBuf,
        store: FsPluginStore,
    }

    impl Data {
        fn new(test: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("plinth-plugins-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let store = FsPluginStore::in_dir(&DataDir::test(&dir).unwrap());
            Self { dir, store }
        }

        /// With `text` as its file.
        fn with(test: &str, text: &str) -> Self {
            let data = Self::new(test);
            data.write(text);
            data
        }

        fn write(&self, text: &str) {
            std::fs::write(self.dir.join(PLUGINS_FILE), text).unwrap();
        }

        fn text(&self, name: &str) -> String {
            std::fs::read_to_string(self.dir.join(name)).unwrap()
        }

        fn on_disk(&self) -> Value {
            serde_json::from_str(&self.text(PLUGINS_FILE)).unwrap()
        }

        fn files(&self) -> Vec<String> {
            files(&self.dir)
        }

        fn load(&self) -> PluginPrefs {
            self.store.load().unwrap_or_else(|why| panic!("{why}"))
        }

        /// What somebody else would read, as Plinth does when it starts again.
        fn load_again(&self) -> PluginPrefs {
            let again = FsPluginStore::in_dir(&DataDir::test(&self.dir).unwrap());
            again.load().unwrap_or_else(|why| panic!("{why}"))
        }
    }

    impl Drop for Data {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(dir).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    fn meter() -> WidgetName {
        WidgetName::new("performance-meter").unwrap()
    }

    /// Only the meter, as `one` says.
    fn of_the_meter(one: OnePlugin) -> PluginPrefs {
        PluginPrefs {
            plugins: [(meter(), one)].into(),
        }
    }

    fn with_settings(settings: &[(&str, ParamValue)]) -> OnePlugin {
        OnePlugin {
            settings: values(settings),
            ..OnePlugin::default()
        }
    }

    #[test]
    fn without_a_file_nothing_was_chosen() {
        let data = Data::new("missing");
        assert_eq!(data.load(), PluginPrefs::default());
        // Reading does not write one.
        assert_eq!(data.files(), Vec::<String>::new());
    }

    /// C28. Only what the user changed: a default written down would never change again.
    #[test]
    fn only_what_changed_is_written() {
        let data = Data::new("changed");
        let chosen = of_the_meter(with_settings(&[("cpu_warn", ParamValue::Number(60))]));
        data.store.save(&chosen).unwrap();
        assert_eq!(
            data.on_disk(),
            json!({ "plugins": { "performance-meter": { "settings": { "cpu_warn": 60 } } } })
        );
        assert_eq!(data.load_again(), chosen);

        let off = of_the_meter(OnePlugin {
            off: true,
            ..OnePlugin::default()
        });
        data.store.save(&off).unwrap();
        assert_eq!(
            data.on_disk(),
            json!({ "plugins": { "performance-meter": { "off": true } } })
        );
        assert_eq!(data.load_again(), off);

        // One that is as it comes again is not there.
        data.store
            .save(&of_the_meter(OnePlugin::default()))
            .unwrap();
        assert_eq!(data.on_disk(), json!({ "plugins": {} }));
        assert_eq!(data.load_again().plugins.get(&meter()), None);
        // And what it was written in is not left behind.
        assert_eq!(data.files(), [PLUGINS_FILE]);
    }

    /// Each type is written as a template writes it.
    #[test]
    fn a_setting_of_each_type_comes_back() {
        let data = Data::new("types");
        let chosen = of_the_meter(with_settings(&[
            ("limit", ParamValue::Number(-7)),
            ("glow", ParamValue::Flag(false)),
            ("unit", choice("gb")),
        ]));
        data.store.save(&chosen).unwrap();
        assert_eq!(
            data.on_disk()["plugins"]["performance-meter"]["settings"],
            json!({ "glow": false, "limit": -7, "unit": "gb" })
        );
        assert_eq!(data.load_again(), chosen);
    }

    /// C16: and why, to say it after a restart. What the interpreter said may not be there,
    /// since it goes to the log.
    #[test]
    fn one_that_stopped_is_still_stopped() {
        let data = Data::new("stopped");
        for why in [
            WidgetError::OutOfTime,
            WidgetError::OutOfMemory,
            WidgetError::BadAnswer("x".into()),
            WidgetError::Crashed("unreachable".into()),
        ] {
            let stopped = Some(Stopped { why: why.clone() });
            let one = OnePlugin {
                stopped,
                ..with_settings(&[("cpu_warn", ParamValue::Number(60))])
            };
            data.store.save(&of_the_meter(one.clone())).unwrap();
            let read = data
                .load_again()
                .plugins
                .remove(&meter())
                .expect("it is there");
            let Some(Stopped { why: read_why }) = &read.stopped else {
                panic!("{why:?}: it is not stopped");
            };
            let kind = std::mem::discriminant::<WidgetError>;
            assert_eq!(kind(read_why), kind(&why));
            assert_eq!(read.settings, one.settings);
        }
        // Turned on, nothing of it stays.
        data.store.save(&PluginPrefs::default()).unwrap();
        assert_eq!(data.on_disk(), json!({ "plugins": {} }));
    }

    /// A later version may stop one for a reason this one has no word for. It is stopped here too,
    /// and the word stays for that version, whatever else is changed meanwhile.
    #[test]
    fn why_a_later_version_stopped_it_is_kept() {
        let data = Data::with(
            "later-stop",
            r#"{ "plugins": { "performance-meter": { "stopped": "too_hungry" } } }"#,
        );
        let stopped = || data.on_disk()["plugins"]["performance-meter"]["stopped"].clone();
        for warn in [60, 65] {
            let mut chosen = data.load_again();
            let meters = chosen.plugins.get_mut(&meter()).expect("it is there");
            assert!(meters.stopped.is_some());
            meters.settings = values(&[("cpu_warn", ParamValue::Number(warn))]);
            data.store.save(&chosen).unwrap();
            assert_eq!(stopped(), "too_hungry", "with the warning at {warn}");
        }
        // Turned on it is forgotten, and if it fails here the reason is the one of now.
        let mut chosen = data.load_again();
        chosen.plugins.get_mut(&meter()).unwrap().stopped = None;
        data.store.save(&chosen).unwrap();
        assert_eq!(stopped(), Value::Null);
        for (why, word) in [
            (WidgetError::Crashed("unreachable".into()), "crashed"),
            (WidgetError::OutOfTime, "out_of_time"),
        ] {
            let one = chosen.plugins.get_mut(&meter()).unwrap();
            one.stopped = Some(Stopped { why });
            data.store.save(&chosen).unwrap();
            assert_eq!(stopped(), word);
        }
    }

    /// Whoever wrote it by hand may mend it: Plinth starts as new, and never on top of it.
    #[test]
    fn a_broken_file_is_put_aside() {
        for (test, text) in [
            ("empty", ""),
            ("half", r#"{ "plugins": { "performance-meter": { "off": tr"#),
            ("list", "[]"),
            ("text", r#"{ "plugins": "none" }"#),
            (
                "off",
                r#"{ "plugins": { "performance-meter": { "off": "yes" } } }"#,
            ),
        ] {
            let data = Data::with(&format!("broken-{test}"), text);
            assert_eq!(data.load(), PluginPrefs::default(), "{test}");
            assert_eq!(data.files(), [BROKEN_PLUGINS_FILE], "{test}");
            assert_eq!(data.text(BROKEN_PLUGINS_FILE), text, "{test}");

            // From then on there is one as any other.
            let chosen = of_the_meter(with_settings(&[("cpu_warn", ParamValue::Number(60))]));
            data.store.save(&chosen).unwrap();
            assert_eq!(data.load_again(), chosen, "{test}");
            assert_eq!(data.text(BROKEN_PLUGINS_FILE), text, "{test}");
        }
    }

    #[test]
    fn a_second_broken_one_leaves_the_first() {
        let data = Data::new("broken-twice");
        for text in ["one", "two", "three"] {
            data.write(text);
            assert_eq!(data.load(), PluginPrefs::default());
        }
        let files = data.files();
        assert_eq!(files.len(), 3, "{files:?}");
        let mut texts: Vec<String> = files.iter().map(|name| data.text(name)).collect();
        texts.sort();
        assert_eq!(texts, ["one", "three", "two"]);
        assert_eq!(data.text(BROKEN_PLUGINS_FILE), "one");
    }

    /// Some editors of Windows start a file with it.
    #[test]
    fn a_mark_at_the_start_is_no_part_of_it() {
        let text = "\u{feff}{ \"plugins\": { \"performance-meter\": { \"off\": true } } }\r\n";
        let data = Data::with("mark", text);
        assert!(data.load().plugins[&meter()].off);
        assert_eq!(data.files(), [PLUGINS_FILE]);
    }

    /// One that is there and nobody can read is not a broken one: nothing is known of it.
    #[test]
    fn one_that_cannot_be_opened_is_not_written_over() {
        let data = Data::new("unopened");
        let path = data.dir.join(PLUGINS_FILE);
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("inside"), "of the user").unwrap();
        // Whether it is put aside or it says so, what was in it is somewhere.
        let _ = data.store.load();
        let _ = data.store.save(&of_the_meter(OnePlugin {
            off: true,
            ..OnePlugin::default()
        }));
        let kept = files(&data.dir).into_iter().any(|name| {
            std::fs::read_to_string(data.dir.join(name).join("inside"))
                .is_ok_and(|text| text == "of the user")
        });
        assert!(kept, "{:?}", data.files());
    }

    /// C28: going back to this Plinth from a later one, or taking a plugin away for a while,
    /// loses nothing of what was chosen.
    #[test]
    fn an_unknown_plugin_is_kept() {
        let text = json!({
            "plugins": {
                "my-clock": { "off": true, "settings": { "seconds": true, "face": "round" } },
                "performance-meter": { "settings": { "cpu_warn": 60, "gpu_warn": 50 } },
            },
        });
        let data = Data::with("unknown", &text.to_string());
        let mut chosen = data.load();
        assert_eq!(chosen.plugins.len(), 2);
        let meters = chosen.plugins.get_mut(&meter()).unwrap();
        *meters = with_settings(&[
            ("cpu_warn", ParamValue::Number(65)),
            (
                "gpu_warn",
                meters.settings[&plinth_domain::testing::word("gpu_warn")].clone(),
            ),
        ]);
        data.store.save(&chosen).unwrap();
        let mut expected = text;
        expected["plugins"]["performance-meter"]["settings"]["cpu_warn"] = json!(65);
        assert_eq!(data.on_disk(), expected);
    }

    /// Whether somebody was told that it stopped is there too, for the next time Plinth opens.
    #[test]
    fn a_stop_nobody_heard_of_comes_back_so() {
        let data = Data::new("untold");
        for untold in [true, false] {
            let one = OnePlugin {
                stopped: Some(Stopped {
                    why: WidgetError::OutOfTime,
                }),
                untold,
                ..OnePlugin::default()
            };
            data.store.save(&of_the_meter(one.clone())).unwrap();
            assert_eq!(data.load_again(), of_the_meter(one));
            let written = data.on_disk();
            let written = &written["plugins"]["performance-meter"];
            assert_eq!(
                written["untold"],
                if untold { json!(true) } else { Value::Null }
            );
        }
    }

    /// What is not of any type this one knows neither: it stays in the file, or in the one put
    /// aside.
    #[test]
    fn what_a_later_version_wrote_is_not_lost_in_silence() {
        let laters = [
            ("/version", json!(2)),
            ("/plugins/performance-meter/allowed", json!(["files"])),
            (
                "/plugins/performance-meter/settings/shade",
                json!("#7dffa0"),
            ),
            ("/plugins/performance-meter/settings/rate", json!(0.5)),
            (
                "/plugins/performance-meter/settings/big",
                json!(1_000_000_000_000_i64),
            ),
        ];
        for (place, value) in laters {
            let mut file = json!({
                "plugins": { "performance-meter": { "settings": { "cpu_warn": 60 } } },
            });
            let (parent, name) = place.rsplit_once('/').unwrap();
            file.pointer_mut(parent).unwrap()[name] = value.clone();
            let data = Data::with(&format!("later-{name}"), &file.to_string());
            let mut chosen = data.load();
            chosen.plugins.entry(meter()).or_default().off = true;
            data.store.save(&chosen).unwrap();
            let all = data.files();
            let kept = all.iter().any(|name| {
                let text: Value = serde_json::from_str(&data.text(name)).unwrap();
                text.pointer(place) == Some(&value)
            });
            assert!(kept, "{place} is in none of {all:?}");
            assert!(data.load_again().plugins[&meter()].off, "{place}");
        }
    }

    /// A write that stops half way leaves the one there was: it is written apart, and then
    /// takes its place. Another name of the old file still has all of it.
    #[test]
    fn it_is_written_apart_and_takes_the_place_of_the_other() {
        let data = Data::new("apart");
        let first = of_the_meter(with_settings(&[("cpu_warn", ParamValue::Number(60))]));
        data.store.save(&first).unwrap();
        let before = data.text(PLUGINS_FILE);
        std::fs::hard_link(data.dir.join(PLUGINS_FILE), data.dir.join("old")).unwrap();
        data.store.save(&PluginPrefs::default()).unwrap();
        assert_eq!(data.text("old"), before);
        assert_eq!(data.load_again(), PluginPrefs::default());
    }

    #[cfg(unix)]
    #[test]
    fn one_that_cannot_be_written_says_so_and_the_other_stays() {
        use std::os::unix::fs::PermissionsExt;
        let data = Data::new("unwritable");
        let first = of_the_meter(with_settings(&[("cpu_warn", ParamValue::Number(60))]));
        data.store.save(&first).unwrap();
        let before = data.text(PLUGINS_FILE);
        let allow = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&data.dir, mode).unwrap();
        };
        allow(0o555);
        let why = data.store.save(&PluginPrefs::default());
        allow(0o755);
        let problem = why.map_err(|why| (why.file, why.problem));
        assert!(
            matches!(problem, Err((PLUGINS_FILE, StoreProblem::NotWritten(_)))),
            "{problem:?}"
        );
        assert_eq!(data.text(PLUGINS_FILE), before);
    }

    /// The folder is not there until something is kept.
    #[test]
    fn the_folder_is_made_when_there_is_something_to_keep() {
        let data = Data::new("no-folder");
        std::fs::remove_dir_all(&data.dir).unwrap();
        assert_eq!(data.load(), PluginPrefs::default());
        let off = of_the_meter(OnePlugin {
            off: true,
            ..OnePlugin::default()
        });
        data.store.save(&off).unwrap();
        assert_eq!(data.load_again(), off);
    }
}
