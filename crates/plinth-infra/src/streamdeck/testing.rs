//! [`ProfileBuilder`]: Stream Deck profiles made in a test, so no profile
//! of anyone else is ever kept with Plinth. It writes only the fields a test
//! asks for, as the app would lay them out, and every entry of the ZIP has
//! the same date, so the same profile is always the same bytes.

use std::io::{Cursor, Write};

use ::zip::write::SimpleFileOptions;
use ::zip::{CompressionMethod, DateTime, ZipWriter};
use serde_json::{json, Map, Value};

use super::model::QT_KEY_UNKNOWN;

/// The date of every entry: 2026-12-13 00:00:00.
fn fixed_date() -> DateTime {
    DateTime::from_date_and_time(2026, 12, 13, 0, 0, 0).expect("a date ZIP can hold")
}

/// The UUID of the `n`th page a builder makes, in lower case.
pub fn page_uuid(n: usize) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// A profile to build: its format, name, system, device and pages.
#[derive(Debug, Clone)]
pub struct ProfileBuilder {
    version: String,
    name: Option<String>,
    os: Option<String>,
    model: Option<String>,
    pages: Vec<PageBuilder>,
    default_page: Option<PageBuilder>,
    manifest: bool,
    extra: Vec<(String, Vec<u8>)>,
}

impl ProfileBuilder {
    /// A profile of format `3.0` with no page.
    pub fn v3() -> Self {
        Self {
            version: "3.0".into(),
            name: None,
            os: None,
            model: None,
            pages: Vec::new(),
            default_page: None,
            manifest: true,
            extra: Vec::new(),
        }
    }

    /// The profile's `Version`. Any but `3.0` is laid out as the older
    /// formats are: the `.sdProfile` folder at the root, no `package.json`.
    pub fn version(mut self, version: &str) -> Self {
        self.version = version.into();
        self
    }

    /// The profile's `Name`.
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The `OSType` of `package.json` (`"Windows"`, `"macOS"`).
    pub fn os(mut self, os: &str) -> Self {
        self.os = Some(os.into());
        self
    }

    /// The device: `Device.Model` of the manifest, and `DeviceModel` of
    /// `package.json`.
    pub fn model(mut self, model: &str) -> Self {
        self.model = Some(model.into());
        self
    }

    /// One more page of `Pages.Pages`.
    pub fn page(mut self, page: PageBuilder) -> Self {
        self.pages.push(page);
        self
    }

    /// The page of `Pages.Default`. Without one, `Pages.Default` names an
    /// empty page, as the app writes it.
    pub fn default_page(mut self, page: PageBuilder) -> Self {
        self.default_page = Some(page);
        self
    }

    /// Leaves the root manifest out.
    pub fn without_manifest(mut self) -> Self {
        self.manifest = false;
        self
    }

    /// One more entry, at `path` from the archive's root, with `bytes`.
    pub fn entry(mut self, path: &str, bytes: Vec<u8>) -> Self {
        self.extra.push((path.into(), bytes));
        self
    }

    /// The folder of the profile in the archive, `/` at its end.
    pub fn root(&self) -> String {
        let folder = "5a6b7c8d-0000-4000-8000-00000000abcd".to_uppercase();
        if self.version == "3.0" {
            format!("Profiles/{folder}.sdProfile/")
        } else {
            format!("{folder}.sdProfile/")
        }
    }

    /// The folder of a page in the archive, from the profile's root.
    pub fn page_folder(&self, uuid: &str) -> String {
        format!("{}Profiles/{}/", self.root(), uuid.to_uppercase())
    }

    /// The profile as the bytes of a `.streamDeckProfile`.
    pub fn build(&self) -> Vec<u8> {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let json_bytes = |value: &Value| serde_json::to_vec(value).expect("JSON");
        if self.version == "3.0" {
            let mut package = Map::new();
            if let Some(os) = &self.os {
                package.insert("OSType".into(), json!(os));
            }
            if let Some(model) = &self.model {
                package.insert("DeviceModel".into(), json!(model));
            }
            files.push(("package.json".into(), json_bytes(&Value::Object(package))));
        }
        let uuids: Vec<String> = (1..=self.pages.len()).map(page_uuid).collect();
        let default_uuid = page_uuid(0);
        if self.manifest {
            let mut manifest = Map::new();
            if let Some(model) = &self.model {
                manifest.insert("Device".into(), json!({ "Model": model }));
            }
            if let Some(name) = &self.name {
                manifest.insert("Name".into(), json!(name));
            }
            manifest.insert(
                "Pages".into(),
                json!({ "Current": page_uuid(0), "Default": default_uuid, "Pages": uuids }),
            );
            manifest.insert("Version".into(), json!(self.version));
            files.push((
                format!("{}manifest.json", self.root()),
                json_bytes(&Value::Object(manifest)),
            ));
        }
        let default_page = self.default_page.clone().unwrap_or_default();
        let pages = std::iter::once((default_uuid, &default_page))
            .chain(uuids.into_iter().zip(&self.pages));
        for (uuid, page) in pages {
            files.push((
                format!("{}manifest.json", self.page_folder(&uuid)),
                json_bytes(&page.manifest()),
            ));
        }
        files.extend(self.extra.iter().cloned());
        zip_of(&files)
    }
}

/// A ZIP of `files`, by path: every folder above a file first, stored,
/// then the files, deflated, all with the same date.
pub fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let dated = SimpleFileOptions::default().last_modified_time(fixed_date());
    let mut folders: Vec<String> = Vec::new();
    for (path, _) in files {
        let mut end = 0;
        while let Some(slash) = path[end..].find('/') {
            end += slash + 1;
            let folder = path[..end].to_string();
            if !folders.contains(&folder) && !path.starts_with("../") {
                folders.push(folder);
            }
        }
    }
    for folder in &folders {
        writer
            .add_directory(
                folder.as_str(),
                dated.compression_method(CompressionMethod::Stored),
            )
            .expect("a folder");
    }
    for (path, bytes) in files {
        writer
            .start_file(
                path.as_str(),
                dated.compression_method(CompressionMethod::Deflated),
            )
            .expect("a file");
        writer.write_all(bytes).expect("its bytes");
    }
    writer.finish().expect("the archive").into_inner()
}

/// A page to build: its name and the actions of its controllers.
#[derive(Debug, Clone, Default)]
pub struct PageBuilder {
    name: Option<String>,
    keys: Vec<(u8, u8, Value)>,
    controllers: Vec<(String, Value)>,
}

impl PageBuilder {
    /// A page with no name and no action.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page's `Name`.
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.into());
        self
    }

    /// `action` on the key at column `col` and row `row`, written
    /// `"col,row"` as the app does.
    pub fn key(mut self, col: u8, row: u8, action: Value) -> Self {
        self.keys.push((col, row, action));
        self
    }

    /// One more controller after the keys, of `kind` (`"Encoder"`), with
    /// `actions` as written (`{"0,0": …}`).
    pub fn controller(mut self, kind: &str, actions: Value) -> Self {
        self.controllers.push((kind.into(), actions));
        self
    }

    fn manifest(&self) -> Value {
        let mut actions = Map::new();
        for (col, row, action) in &self.keys {
            actions.insert(format!("{col},{row}"), action.clone());
        }
        let mut controllers = vec![json!({ "Actions": actions, "Type": "Keypad" })];
        for (kind, actions) in &self.controllers {
            controllers.push(json!({ "Actions": actions, "Type": kind }));
        }
        let mut page = Map::new();
        page.insert("Controllers".into(), Value::Array(controllers));
        if let Some(name) = &self.name {
            page.insert("Name".into(), json!(name));
        }
        Value::Object(page)
    }
}

/// An action of `uuid` with no state and no settings.
pub fn action(uuid: &str, name: &str) -> Value {
    json!({ "Name": name, "UUID": uuid })
}

/// `action` with one state whose `Title` is `title`.
pub fn titled(mut action: Value, title: &str) -> Value {
    action["States"] = json!([{ "Title": title }]);
    action
}

/// `action` with `Plugin` written as the app writes it.
pub fn with_plugin(mut action: Value, name: &str, uuid: &str) -> Value {
    action["Plugin"] = json!({ "Name": name, "UUID": uuid, "Version": "1.0" });
    action
}

/// `action` with `settings` as its `Settings`.
pub fn with_settings(mut action: Value, settings: Value) -> Value {
    action["Settings"] = settings;
    action
}

/// One slot of a hotkey: a key by its `Qt::Key`, with no modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub qt: i64,
    pub vk: i64,
    pub native: i64,
    pub ctrl: bool,
    pub shift: bool,
    pub option: bool,
    pub cmd: bool,
}

impl Slot {
    /// The key of `Qt::Key` `qt`, with no virtual key.
    pub fn qt(qt: i64) -> Self {
        Self {
            qt,
            vk: -1,
            native: -1,
            ctrl: false,
            shift: false,
            option: false,
            cmd: false,
        }
    }

    /// An empty slot, as a profile made on macOS writes it.
    pub fn empty() -> Self {
        Self::qt(QT_KEY_UNKNOWN)
    }

    pub fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    pub fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    pub fn option(mut self) -> Self {
        self.option = true;
        self
    }

    pub fn cmd(mut self) -> Self {
        self.cmd = true;
        self
    }

    fn json(&self) -> Value {
        let modifiers = i64::from(self.shift)
            | i64::from(self.ctrl) << 1
            | i64::from(self.option) << 2
            | i64::from(self.cmd) << 3;
        json!({
            "KeyCmd": self.cmd,
            "KeyCtrl": self.ctrl,
            "KeyModifiers": modifiers,
            "KeyOption": self.option,
            "KeyShift": self.shift,
            "NativeCode": self.native,
            "QTKeyCode": self.qt,
            "VKeyCode": self.vk,
        })
    }
}

/// A hotkey that presses `slot`, the other three slots empty.
pub fn hotkey(slot: Slot) -> Value {
    hotkey_slots([slot, Slot::empty(), Slot::empty(), Slot::empty()])
}

/// A hotkey with its four slots.
pub fn hotkey_slots(slots: [Slot; 4]) -> Value {
    let hotkeys: Vec<Value> = slots.iter().map(Slot::json).collect();
    with_settings(
        action("com.elgato.streamdeck.system.hotkey", "Hotkey"),
        json!({ "Coalesce": true, "Hotkeys": hotkeys }),
    )
}
