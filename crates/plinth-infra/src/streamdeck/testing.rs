//! [`ProfileBuilder`]: Stream Deck profiles made in a test, so no profile
//! of anyone else is ever kept with Plinth. It writes only the fields a test
//! asks for, as the app would lay them out, and every entry of the ZIP has
//! the same date, so the same profile is always the same bytes.
//!
//! Format 3.0 names a page's folder by its UUID in upper case; format 2.0
//! by the UUID's 16 bytes in base32, with the alphabet the app uses, which
//! has no `U`, its padding left out and a `Z` added.

use std::io::{Cursor, Write};

use ::zip::write::SimpleFileOptions;
use ::zip::{CompressionMethod, DateTime, ZipWriter};
use serde_json::{json, Map, Value};

use super::model::QT_KEY_UNKNOWN;

/// The date of every entry: 2026-12-13 00:00:00.
fn fixed_date() -> DateTime {
    DateTime::from_date_and_time(2026, 12, 13, 0, 0, 0).expect("a date ZIP can hold")
}

/// The base32 alphabet of the app's format 2.0 folders: no `U`.
const APP_BASE32: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTVW";

/// The standard base32hex alphabet, which the app does not use.
const BASE32HEX: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

/// The UUID of the `n`th page a builder makes, in lower case.
pub fn page_uuid(n: usize) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// The UUID of the `n`th folder a builder makes, in lower case.
pub fn folder_uuid(n: usize) -> String {
    format!("{n:08x}-0000-4000-9000-{n:012x}")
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
    folders: Vec<PageBuilder>,
    manifest: bool,
    extra: Vec<(String, Vec<u8>)>,
    alphabet: &'static [u8; 32],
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
            folders: Vec::new(),
            manifest: true,
            extra: Vec::new(),
            alphabet: APP_BASE32,
        }
    }

    /// A profile of format `2.0` with no page: the `.sdProfile` folder at
    /// the root, no `package.json`, and each page's folder in base32.
    pub fn v2() -> Self {
        Self::v3().version("2.0")
    }

    /// Names the folders of a format 2.0 profile in the standard base32hex,
    /// which the app does not use, instead of the app's base32.
    pub fn base32hex_folders(mut self) -> Self {
        self.alphabet = BASE32HEX;
        self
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

    /// One more page that `Pages.Pages` does not list: a folder, which a
    /// key opens with [`open_folder`]. Its UUID is the page's own, or
    /// [`folder_uuid`] of its place among the folders, from 1.
    pub fn folder(mut self, page: PageBuilder) -> Self {
        self.folders.push(page);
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

    /// The folder of a page in the archive, from the profile's root: the
    /// UUID in upper case in format 3.0, and in base32 and `Z` in the
    /// others.
    pub fn page_folder(&self, uuid: &str) -> String {
        let folder = if self.version == "3.0" {
            uuid.to_uppercase()
        } else {
            format!("{}Z", base32(&uuid_bytes(uuid), self.alphabet))
        };
        format!("{}Profiles/{folder}/", self.root())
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
        let uuids: Vec<String> = self
            .pages
            .iter()
            .zip(1..)
            .map(|(page, n)| page.uuid.clone().unwrap_or_else(|| page_uuid(n)))
            .collect();
        let default_uuid = self
            .default_page
            .as_ref()
            .and_then(|page| page.uuid.clone())
            .unwrap_or_else(|| page_uuid(0));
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
                json!({ "Current": default_uuid, "Default": default_uuid, "Pages": uuids }),
            );
            manifest.insert("Version".into(), json!(self.version));
            files.push((
                format!("{}manifest.json", self.root()),
                json_bytes(&Value::Object(manifest)),
            ));
        }
        let default_page = self.default_page.clone().unwrap_or_default();
        let folders = self
            .folders
            .iter()
            .zip(1..)
            .map(|(page, n)| (page.uuid.clone().unwrap_or_else(|| folder_uuid(n)), page));
        let pages = std::iter::once((default_uuid, &default_page))
            .chain(uuids.into_iter().zip(&self.pages))
            .chain(folders);
        for (uuid, page) in pages {
            let folder = self.page_folder(&uuid);
            files.push((
                format!("{folder}manifest.json"),
                json_bytes(&page.manifest()),
            ));
            for (path, bytes) in &page.files {
                files.push((format!("{folder}{path}"), bytes.clone()));
            }
        }
        files.extend(self.extra.iter().cloned());
        zip_of(&files)
    }
}

/// The 16 bytes of `uuid`, written with or without its dashes.
fn uuid_bytes(uuid: &str) -> [u8; 16] {
    let hex: Vec<u8> = uuid
        .chars()
        .filter(|c| *c != '-')
        .map(|c| u8::try_from(c.to_digit(16).expect("a UUID is hexadecimal")).expect("a digit"))
        .collect();
    assert_eq!(hex.len(), 32, "a UUID has 32 digits: {uuid}");
    let mut bytes = [0u8; 16];
    for (byte, pair) in bytes.iter_mut().zip(hex.chunks(2)) {
        *byte = pair[0] << 4 | pair[1];
    }
    bytes
}

/// `bytes` in base32 with `alphabet`, five bits a character, the last
/// one padded with zeros, and no `=`.
fn base32(bytes: &[u8], alphabet: &[u8; 32]) -> String {
    let bits: Vec<u8> = bytes
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |shift| byte >> shift & 1))
        .collect();
    bits.chunks(5)
        .map(|chunk| {
            let value = (0..5).fold(0usize, |value, i| {
                value << 1 | usize::from(chunk.get(i).copied().unwrap_or(0))
            });
            char::from(alphabet[value])
        })
        .collect()
}

/// A ZIP of `files`, by path: every folder above a file first, stored,
/// then the files, deflated, all with the same date. Every entry says it was
/// made on Unix, whatever system builds it: left to the default, `zip` marks
/// the entries made on Windows as DOS ones, with the DOS folder bit, and the
/// same profile would not come out byte for byte the same everywhere.
pub fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let dated = SimpleFileOptions::default()
        .last_modified_time(fixed_date())
        .system(::zip::System::Unix);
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
    uuid: Option<String>,
    name: Option<String>,
    keys: Vec<(u8, u8, Value)>,
    controllers: Vec<(String, Value)>,
    files: Vec<(String, Vec<u8>)>,
}

impl PageBuilder {
    /// A page with no name and no action.
    pub fn new() -> Self {
        Self::default()
    }

    /// The page's UUID, instead of the one the profile gives its place.
    pub fn uuid(mut self, uuid: &str) -> Self {
        self.uuid = Some(uuid.into());
        self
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

    /// A file next to the page's manifest, at `path` from its folder
    /// (`Images/ABC.png`), as the app keeps the images of its keys.
    pub fn image(mut self, path: &str, bytes: Vec<u8>) -> Self {
        self.files.push((path.into(), bytes));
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

/// `action` with `field` of its state `state`, from 0, set to `value`; the
/// states before it are made `{}` when it has none.
pub fn with_state(mut action: Value, state: usize, field: &str, value: Value) -> Value {
    if !action["States"].is_array() {
        action["States"] = json!([]);
    }
    let states = action["States"].as_array_mut().expect("an array");
    while states.len() <= state {
        states.push(json!({}));
    }
    states[state][field] = value;
    action
}

/// `action` with `image` (`Images/ABC.png`) as the `Image` of its first
/// state.
pub fn with_image(action: Value, image: &str) -> Value {
    with_state(action, 0, "Image", json!(image))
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

/// A key that opens the folder of `uuid`, as the app writes it.
pub fn open_folder(uuid: &str) -> Value {
    with_settings(
        action("com.elgato.streamdeck.profile.openchild", "Create Folder"),
        json!({ "ProfileUUID": uuid }),
    )
}

/// The key that closes a folder, as the app puts it on each folder's page.
pub fn back_to_parent() -> Value {
    with_settings(
        action(
            "com.elgato.streamdeck.profile.backtoparent",
            "Parent Folder",
        ),
        json!({}),
    )
}

/// The key that goes to the next page.
pub fn next_page() -> Value {
    with_settings(
        action("com.elgato.streamdeck.page.next", "Next Page"),
        json!({}),
    )
}

/// The key that goes to the previous page.
pub fn previous_page() -> Value {
    with_settings(
        action("com.elgato.streamdeck.page.previous", "Previous Page"),
        json!({}),
    )
}

/// The key that goes to the page `index` of `Pages.Pages`, from 1.
pub fn go_to_page(index: i64) -> Value {
    with_settings(
        action("com.elgato.streamdeck.page.goto", "Go to Page"),
        json!({ "PageIndex": index }),
    )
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

    /// An empty slot, as a profile made on Windows writes it: its
    /// `NativeCode` is 146.
    pub fn empty_on_windows() -> Self {
        Self {
            native: 146,
            ..Self::empty()
        }
    }

    /// The Win32 virtual key `vk`, as a profile made on Windows writes it:
    /// its `NativeCode` is the same.
    pub fn vk(mut self, vk: i64) -> Self {
        self.vk = vk;
        self.native = vk;
        self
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

/// A hotkey that presses `slot`, the other three slots empty as a profile
/// made on Windows writes them.
pub fn hotkey_on_windows(slot: Slot) -> Value {
    let empty = Slot::empty_on_windows();
    hotkey_slots([slot, empty, empty, empty])
}

/// A multi action that runs `children` in order, as the app writes it: its
/// actions in the first of two lists, the second one empty.
pub fn multi_action(children: Vec<Value>) -> Value {
    let mut routine = with_settings(
        action("com.elgato.streamdeck.multiactions.routine", "Multi Action"),
        json!({}),
    );
    routine["Actions"] = json!([{ "Actions": children }, { "Actions": [] }]);
    routine
}

/// The step of a multi action that waits `ms` milliseconds.
pub fn delay(ms: i64) -> Value {
    with_settings(
        action("com.elgato.streamdeck.multiactions.delay", "Delay"),
        json!({ "delay": ms }),
    )
}

/// A shortcut of two states that presses `first` in its first state and
/// `second` in its second, the other two slots empty.
pub fn hotkey_switch(first: Slot, second: Slot) -> Value {
    let hotkeys: Vec<Value> = [first, second, Slot::empty(), Slot::empty()]
        .iter()
        .map(Slot::json)
        .collect();
    with_settings(
        action("com.elgato.streamdeck.system.hotkeyswitch", "Hotkey Switch"),
        json!({ "Coalesce": true, "Hotkeys": hotkeys }),
    )
}

/// `action` with one state for each of `titles`: with that `Title`, or
/// `{}` for `None`.
pub fn with_titles(mut action: Value, titles: &[Option<&str>]) -> Value {
    let states: Vec<Value> = titles
        .iter()
        .map(|title| match title {
            Some(title) => json!({ "Title": title }),
            None => json!({}),
        })
        .collect();
    action["States"] = Value::Array(states);
    action
}

/// CRC-32 (ISO-HDLC), as PNG uses it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// A PNG chunk: its length, its type, `data` and its CRC.
fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(data.len())
        .expect("a chunk fits in 4 GiB")
        .to_be_bytes()
        .to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut covered = kind.to_vec();
    covered.extend_from_slice(data);
    out.extend_from_slice(&crc32(&covered).to_be_bytes());
    out
}

/// A valid PNG of `width` by `height` pixels, all opaque grey: 8-bit RGBA,
/// its pixels in one zlib stream of stored blocks.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    png_of_len(width, height, 0)
}

/// [`png`] made `len` bytes long with a `tEXt` chunk of spaces after its
/// header, or as it is when `len` is smaller than it.
pub fn png_of_len(width: u32, height: u32, len: usize) -> Vec<u8> {
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let row: Vec<u8> = std::iter::once(0u8)
        .chain((0..width).flat_map(|_| [128u8, 128, 128, 255]))
        .collect();
    let raw: Vec<u8> = (0..height).flat_map(|_| row.clone()).collect();
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        let size = u16::try_from(block.len()).expect("a block of at most 65535 bytes");
        zlib.extend_from_slice(&size.to_le_bytes());
        zlib.extend_from_slice(&(!size).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend_from_slice(&(b << 16 | a).to_be_bytes());

    let ihdr = png_chunk(b"IHDR", &header);
    let rest = [png_chunk(b"IDAT", &zlib), png_chunk(b"IEND", &[])].concat();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(ihdr);
    // A chunk is 12 bytes and its keyword `Comment` and a zero 8 more.
    let short = len.saturating_sub(out.len() + rest.len());
    if short >= 20 {
        let mut text = b"Comment\0".to_vec();
        text.resize(short - 12, b' ');
        out.extend(png_chunk(b"tEXt", &text));
    }
    out.extend(rest);
    out
}
