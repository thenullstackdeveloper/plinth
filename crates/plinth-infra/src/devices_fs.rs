//! The devices that were paired, in `devices.json`, next to `prefs.json`, and
//! what the panel of each one keeps in it. One that cannot be read is never
//! written over.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
use plinth_application::{
    ConfigStore, Device, DeviceId, DevicePrefs, DeviceStore, Devices, Prefs, StoreError,
    StoreProblem, UprightBar,
};
use plinth_domain::SidebarSide;
use serde::{Deserialize, Serialize};

use crate::data_dir::DataDir;

pub const DEVICES_FILE: &str = "devices.json";

/// Where one that cannot be read is put aside.
pub const BROKEN_DEVICES_FILE: &str = "devices.broken.json";

/// A name of a choice, as it is written. One that is not known is an error, and
/// not the default as in `prefs.json`: the file is written again, and what a
/// later version wrote would be lost.
macro_rules! names {
    ($dto:ident of $choice:ident { $($name:literal => $value:ident),+ $(,)? }) => {
        #[derive(Serialize, Deserialize)]
        enum $dto {
            $(#[serde(rename = $name)] $value),+
        }

        impl From<$choice> for $dto {
            fn from(choice: $choice) -> Self {
                match choice {
                    $($choice::$value => Self::$value),+
                }
            }
        }

        impl From<$dto> for $choice {
            fn from(name: $dto) -> Self {
                match name {
                    $($dto::$value => Self::$value),+
                }
            }
        }
    };
}

names!(SideDto of SidebarSide { "left" => Left, "right" => Right });
names!(UprightBarDto of UprightBar { "bottom" => Bottom, "top" => Top });
names!(LayoutDto of Layout { "fill" => Fill, "fixed" => FixedKeys });
names!(KeySizeDto of KeySize { "small" => Small, "medium" => Medium, "large" => Large });
names!(MotionDto of Motion { "always" => Always, "system" => System, "reduced" => Reduced });

/// The file as it is written. What is missing is as in a new one, except who a
/// device is.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct DevicesDto {
    on: bool,
    port: u16,
    pc_id: String,
    public_networks: bool,
    paired: Vec<DeviceDto>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceDto {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    os: String,
    /// 32 bytes, in hexadecimal.
    token_hash: String,
    #[serde(default)]
    paired_at: u64,
    #[serde(default)]
    last_seen: u64,
    #[serde(default)]
    prefs: DevicePrefsDto,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct DevicePrefsDto {
    template: Option<String>,
    follows_apps: bool,
    sidebar_side: SideDto,
    upright_bar: UprightBarDto,
    layout: LayoutDto,
    key_size: KeySizeDto,
    motion: MotionDto,
}

impl Default for DevicesDto {
    fn default() -> Self {
        Self::from(&Devices::default())
    }
}

impl Default for DevicePrefsDto {
    fn default() -> Self {
        Self::from(&DevicePrefs::default())
    }
}

impl From<&Devices> for DevicesDto {
    fn from(all: &Devices) -> Self {
        Self {
            on: all.on,
            port: all.port,
            pc_id: all.pc_id.clone(),
            public_networks: all.public_networks,
            paired: all.paired.iter().map(DeviceDto::from).collect(),
        }
    }
}

impl From<&Device> for DeviceDto {
    fn from(device: &Device) -> Self {
        Self {
            id: device.id.as_str().to_string(),
            name: device.name.clone(),
            model: device.model.clone(),
            os: device.os.clone(),
            token_hash: device
                .token_hash
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            paired_at: device.paired_at,
            last_seen: device.last_seen,
            prefs: DevicePrefsDto::from(&device.prefs),
        }
    }
}

impl From<&DevicePrefs> for DevicePrefsDto {
    fn from(prefs: &DevicePrefs) -> Self {
        Self {
            template: prefs.template.clone(),
            follows_apps: prefs.follows_apps,
            sidebar_side: prefs.sidebar_side.into(),
            upright_bar: prefs.upright_bar.into(),
            layout: prefs.layout.into(),
            key_size: prefs.key_size.into(),
            motion: prefs.motion.into(),
        }
    }
}

impl From<DevicePrefsDto> for DevicePrefs {
    fn from(dto: DevicePrefsDto) -> Self {
        Self {
            template: dto.template,
            follows_apps: dto.follows_apps,
            sidebar_side: dto.sidebar_side.into(),
            upright_bar: dto.upright_bar.into(),
            layout: dto.layout.into(),
            key_size: dto.key_size.into(),
            motion: dto.motion.into(),
        }
    }
}

impl DeviceDto {
    /// The device it is; if nobody knows which one, what is wrong.
    fn device(self) -> Result<Device, StoreError> {
        let not_valid = |what: &str| {
            let why = format!("`{}` has no valid {what}", self.name);
            problem(StoreProblem::NotValid(why))
        };
        Ok(Device {
            id: DeviceId::new(&self.id).ok_or_else(|| not_valid("id"))?,
            token_hash: hash_of(&self.token_hash).ok_or_else(|| not_valid("token_hash"))?,
            name: self.name,
            model: self.model,
            os: self.os,
            paired_at: self.paired_at,
            last_seen: self.last_seen,
            prefs: self.prefs.into(),
        })
    }
}

/// The 32 bytes `text` has in hexadecimal.
fn hash_of(text: &str) -> Option<[u8; 32]> {
    let digits: Vec<u8> = text
        .chars()
        .map(|digit| digit.to_digit(16).and_then(|n| u8::try_from(n).ok()))
        .collect::<Option<_>>()?;
    let bytes: Vec<u8> = digits
        .chunks(2)
        .map(|pair| pair.iter().fold(0, |byte, digit| byte << 4 | digit))
        .collect();
    // An odd one out would pass for a byte.
    (digits.len() == 64).then(|| bytes.try_into().ok())?
}

/// What is wrong with the file of the devices.
fn problem(problem: StoreProblem) -> StoreError {
    StoreError {
        file: DEVICES_FILE,
        problem,
    }
}

fn not_written(e: std::io::Error) -> StoreError {
    problem(StoreProblem::NotWritten(e.to_string()))
}

/// The `devices.json` of a data folder.
pub struct FsDeviceStore {
    path: PathBuf,
}

impl FsDeviceStore {
    pub fn in_dir(data: &DataDir) -> Self {
        Self {
            path: data.path().join(DEVICES_FILE),
        }
    }
}

impl DeviceStore for FsDeviceStore {
    /// A byte-order mark at the start is skipped.
    fn load(&self) -> Result<Devices, StoreError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Devices::default()),
            Err(e) => return Err(problem(StoreProblem::Unreadable(e.to_string()))),
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let file: DevicesDto = serde_json::from_str(text)
            .map_err(|e| problem(StoreProblem::NotValid(e.to_string())))?;
        let paired = file.paired.into_iter().map(DeviceDto::device);
        Ok(Devices {
            on: file.on,
            port: file.port,
            pc_id: file.pc_id,
            public_networks: file.public_networks,
            paired: paired.collect::<Result<_, _>>()?,
        })
    }

    /// The file is written apart and then takes its place, so a write that
    /// stops half way leaves the one there was.
    fn save(&self, all: &Devices) -> Result<(), StoreError> {
        // What cannot be read is of the user, who may mend it.
        self.load()?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(not_written)?;
        }
        let mut text = serde_json::to_string_pretty(&DevicesDto::from(all))
            .map_err(|e| not_written(e.into()))?;
        text.push('\n');
        let written = self.path.with_extension("json.new");
        std::fs::write(&written, text).map_err(not_written)?;
        std::fs::rename(&written, &self.path).map_err(not_written)
    }

    /// To [`BROKEN_DEVICES_FILE`], or, if there is one already, to the first
    /// name with a number that is free: the one of another time stays too.
    fn set_aside(&self) -> Result<(), StoreError> {
        let first = self.path.with_file_name(BROKEN_DEVICES_FILE);
        let others = (2..).map(|n| self.path.with_file_name(format!("devices.broken-{n}.json")));
        let is_free = |path: &PathBuf| std::fs::symlink_metadata(path).is_err();
        let free = std::iter::once(first).chain(others).find(is_free);
        match free.map(|free| std::fs::rename(&self.path, free)) {
            Some(Err(e)) if e.kind() != ErrorKind::NotFound => Err(not_written(e)),
            _ => Ok(()),
        }
    }
}

/// The `ConfigStore` of the panel of a device: it reads and keeps its
/// `DevicePrefs`. Whoever changes `devices.json` reads it again first, with
/// `turn` taken, so nobody loses what another one kept.
pub struct DeviceConfig {
    id: DeviceId,
    store: Arc<dyn DeviceStore>,
    turn: Arc<Mutex<()>>,
}

impl DeviceConfig {
    pub fn new(id: DeviceId, store: Arc<dyn DeviceStore>, turn: Arc<Mutex<()>>) -> Self {
        Self { id, store, turn }
    }

    /// Where the device is in `all`; one that is not paired any more has nothing.
    fn place_in(&self, all: &Devices) -> Result<usize, StoreError> {
        let place = all.paired.iter().position(|device| device.id == self.id);
        place.ok_or_else(|| {
            let why = format!("the device {} is not in it", self.id.as_str());
            problem(StoreProblem::NotValid(why))
        })
    }
}

impl ConfigStore for DeviceConfig {
    /// What is of the screen of this computer says nothing here: the display and
    /// the guards are off, and the panel is there. No choice is kept of how much its
    /// pictures move: they move as they are drawn.
    fn load(&self) -> Result<Prefs, StoreError> {
        let mut all = self.store.load()?;
        let prefs = all.paired.swap_remove(self.place_in(&all)?).prefs;
        Ok(Prefs {
            sidebar_side: prefs.sidebar_side,
            last_template: prefs.template,
            display: DisplayPrefs::default(),
            key_size: prefs.key_size,
            layout: prefs.layout,
            motion: prefs.motion,
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: false,
            keep_windows_off: false,
            panel_on_screen: true,
            upright_bar: prefs.upright_bar,
            language: None,
        })
    }

    /// Whether it follows the applications is not of its panel, and stays.
    fn save(&self, prefs: &Prefs) -> Result<(), StoreError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.store.load()?;
        let place = self.place_in(&all)?;
        let kept = &mut all.paired[place].prefs;
        *kept = DevicePrefs {
            template: prefs.last_template.clone(),
            follows_apps: kept.follows_apps,
            sidebar_side: prefs.sidebar_side,
            upright_bar: prefs.upright_bar,
            layout: prefs.layout,
            key_size: prefs.key_size,
            motion: prefs.motion,
        };
        self.store.save(&all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::Path;

    use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
    use plinth_application::testing::InMemoryDevices;
    use plinth_application::{Device, DevicePrefs, StoreProblem, UprightBar};
    use plinth_domain::SidebarSide;
    use serde_json::{json, Value};

    /// A folder of its own for `test`, without a file in it, and the store on it.
    fn store_for(test: &str) -> (PathBuf, FsDeviceStore) {
        let dir =
            std::env::temp_dir().join(format!("plinth-devices-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = FsDeviceStore::in_dir(&DataDir::test(&dir).unwrap());
        (dir, store)
    }

    fn id(n: u8) -> DeviceId {
        DeviceId::new(&format!("{n:032x}")).unwrap()
    }

    fn phone() -> Device {
        Device {
            id: id(1),
            name: r#"The "phone" ñ"#.into(),
            model: "Pixel 9".into(),
            os: "Android 16".into(),
            token_hash: std::array::from_fn(|n| n as u8 * 8),
            paired_at: 1_798_000_000,
            last_seen: 1_798_000_060,
            prefs: DevicePrefs {
                template: Some("mist/".into()),
                follows_apps: true,
                sidebar_side: SidebarSide::Left,
                upright_bar: UprightBar::Top,
                layout: Layout::FixedKeys,
                key_size: KeySize::Large,
                motion: Motion::Reduced,
            },
        }
    }

    /// As it is just paired, written out.
    fn tablet() -> Device {
        Device {
            id: id(2),
            name: "Tablet".into(),
            token_hash: [255; 32],
            prefs: DevicePrefs {
                template: None,
                follows_apps: false,
                sidebar_side: SidebarSide::Right,
                upright_bar: UprightBar::Bottom,
                layout: Layout::Fill,
                key_size: KeySize::Small,
                motion: Motion::System,
            },
            ..phone()
        }
    }

    fn two() -> Devices {
        Devices {
            on: true,
            port: 50000,
            pc_id: "00ff".into(),
            public_networks: true,
            paired: vec![phone(), tablet()],
        }
    }

    /// As when nothing was ever kept.
    fn none() -> Devices {
        Devices {
            on: false,
            port: 47821,
            pc_id: String::new(),
            public_networks: false,
            paired: vec![],
        }
    }

    /// The file with `two` in it, as the user finds it.
    fn written() -> Value {
        let token: String = (0..32).map(|n| format!("{:02x}", n * 8)).collect();
        json!({
            "on": true,
            "port": 50000,
            "pc_id": "00ff",
            "public_networks": true,
            "paired": [
                {
                    "id": "00000000000000000000000000000001",
                    "name": "The \"phone\" ñ",
                    "model": "Pixel 9",
                    "os": "Android 16",
                    "token_hash": token,
                    "paired_at": 1_798_000_000,
                    "last_seen": 1_798_000_060,
                    "prefs": {
                        "template": "mist/",
                        "follows_apps": true,
                        "sidebar_side": "left",
                        "upright_bar": "top",
                        "layout": "fixed",
                        "key_size": "large",
                        "motion": "reduced",
                    },
                },
                {
                    "id": "00000000000000000000000000000002",
                    "name": "Tablet",
                    "model": "Pixel 9",
                    "os": "Android 16",
                    "token_hash": "ff".repeat(32),
                    "paired_at": 1_798_000_000,
                    "last_seen": 1_798_000_060,
                    "prefs": {
                        "template": null,
                        "follows_apps": false,
                        "sidebar_side": "right",
                        "upright_bar": "bottom",
                        "layout": "fill",
                        "key_size": "small",
                        "motion": "system",
                    },
                },
            ],
        })
    }

    fn files(dir: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(dir).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }

    fn text_in(dir: &Path) -> String {
        std::fs::read_to_string(dir.join(DEVICES_FILE)).unwrap()
    }

    #[test]
    fn there_and_back() {
        let (dir, store) = store_for("there");
        store.save(&two()).unwrap();
        assert_eq!(store.load().unwrap(), two());
        let on_disk: Value = serde_json::from_str(&text_in(&dir)).unwrap();
        assert_eq!(on_disk, written());

        // Another takes its place, and what it was written in is not left behind.
        let fewer = Devices {
            paired: vec![tablet()],
            ..two()
        };
        store.save(&fewer).unwrap();
        assert_eq!(store.load().unwrap(), fewer);
        assert_eq!(files(&dir), [DEVICES_FILE]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn without_a_file_there_are_none_and_it_is_off() {
        let (dir, store) = store_for("missing");
        assert_eq!(store.load().unwrap(), none());
        // Reading does not write one.
        assert_eq!(files(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Nor is it written over: what it says is of the user, who may mend it.
    #[test]
    fn one_that_cannot_be_read_is_an_error_and_the_file_stays() {
        let (dir, store) = store_for("broken");
        let path = dir.join(DEVICES_FILE);
        let with = |change: fn(&mut Value)| {
            let mut file = written();
            change(&mut file);
            file.to_string()
        };
        for text in [
            String::new(),
            r#"{ "on": true, "paired": [ "#.into(),
            with(|file| file["port"] = json!("many")),
            with(|file| file["port"] = json!(70000)),
            // Without these nobody knows whose it is.
            with(|file| file["paired"][1]["id"] = json!("2")),
            with(|file| file["paired"][1]["token_hash"] = json!("ff")),
            with(|file| file["paired"][1]["token_hash"] = json!("zz".repeat(32))),
            with(|file| drop(file["paired"][1].as_object_mut().unwrap().remove("id"))),
            with(|file| {
                drop(
                    file["paired"][1]
                        .as_object_mut()
                        .unwrap()
                        .remove("token_hash"),
                )
            }),
        ] {
            std::fs::write(&path, &text).unwrap();
            let why = store.load().expect_err(&text);
            assert_eq!(why.file, DEVICES_FILE, "{text}");
            assert!(
                matches!(why.problem, StoreProblem::NotValid(_)),
                "{text}: {why}"
            );
            assert!(store.save(&two()).is_err(), "{text}: written over");
            assert_eq!(text_in(&dir), text);
            assert_eq!(files(&dir), [DEVICES_FILE], "{text}");
        }

        // One that is there and cannot be read is not a missing one.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let why = store.load().unwrap_err();
        assert!(matches!(why.problem, StoreProblem::Unreadable(_)), "{why}");
        assert!(store.save(&two()).is_err());
        assert!(path.is_dir());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn set_aside_keeps_the_broken_one() {
        let (dir, store) = store_for("aside");
        let broken = r#"{ "on": true, "paired": [ "#;
        std::fs::write(dir.join(DEVICES_FILE), broken).unwrap();
        store.set_aside().unwrap();
        assert_eq!(files(&dir), [BROKEN_DEVICES_FILE]);
        let kept = std::fs::read_to_string(dir.join(BROKEN_DEVICES_FILE)).unwrap();
        assert_eq!(kept, broken);

        // It starts over, and what was put aside stays.
        assert_eq!(store.load().unwrap(), none());
        store.save(&two()).unwrap();
        assert_eq!(store.load().unwrap(), two());
        assert_eq!(files(&dir), [BROKEN_DEVICES_FILE, DEVICES_FILE]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The one of another time may be all there is of the devices of then.
    #[test]
    fn a_second_broken_one_leaves_the_first() {
        let (dir, store) = store_for("aside-twice");
        for broken in ["one", "two", "three"] {
            std::fs::write(dir.join(DEVICES_FILE), broken).unwrap();
            store.set_aside().unwrap();
        }
        let kept = [
            "devices.broken-2.json",
            "devices.broken-3.json",
            BROKEN_DEVICES_FILE,
        ];
        assert_eq!(files(&dir), kept);
        let texts = kept.map(|name| std::fs::read_to_string(dir.join(name)).unwrap());
        assert_eq!(texts, ["two", "three", "one"]);
        // Without a file there is nothing to do.
        store.set_aside().unwrap();
        assert_eq!(files(&dir), kept);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_follows_apps_is_off() {
        let (dir, store) = store_for("no-follows");
        let mut file = written();
        let prefs = file["paired"][0]["prefs"].as_object_mut().unwrap();
        prefs.remove("follows_apps").unwrap();
        std::fs::write(dir.join(DEVICES_FILE), file.to_string()).unwrap();
        let mut expected = two();
        expected.paired[0].prefs.follows_apps = false;
        assert_eq!(store.load().unwrap(), expected);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// As in a file of a version before the field.
    #[test]
    fn what_is_missing_is_as_in_a_new_one() {
        let (dir, store) = store_for("missing-fields");
        type Change = fn(&mut Devices);
        let of_all: [(&str, Change); 5] = [
            ("on", |all| all.on = false),
            ("port", |all| all.port = 47821),
            ("pc_id", |all| all.pc_id.clear()),
            ("public_networks", |all| all.public_networks = false),
            ("paired", |all| all.paired.clear()),
        ];
        let of_prefs: [(&str, Change); 7] = [
            ("template", |all| all.paired[0].prefs.template = None),
            ("follows_apps", |all| {
                all.paired[0].prefs.follows_apps = false
            }),
            ("sidebar_side", |all| {
                all.paired[0].prefs.sidebar_side = SidebarSide::Right
            }),
            ("upright_bar", |all| {
                all.paired[0].prefs.upright_bar = UprightBar::Bottom
            }),
            ("layout", |all| all.paired[0].prefs.layout = Layout::Fill),
            ("key_size", |all| {
                all.paired[0].prefs.key_size = KeySize::Small
            }),
            // Not the one of the panel of this computer.
            ("motion", |all| all.paired[0].prefs.motion = Motion::System),
        ];
        let read_without = |field: &str, is_pref: bool| {
            let mut file = written();
            let object = if is_pref {
                &mut file["paired"][0]["prefs"]
            } else {
                &mut file
            };
            object.as_object_mut().unwrap().remove(field).unwrap();
            std::fs::write(dir.join(DEVICES_FILE), file.to_string()).unwrap();
            store.load().unwrap_or_else(|why| panic!("{field}: {why}"))
        };
        let all = of_all.map(|one| (one, false));
        let prefs = of_prefs.map(|one| (one, true));
        for ((field, change), is_pref) in all.into_iter().chain(prefs) {
            let mut expected = two();
            change(&mut expected);
            assert_eq!(read_without(field, is_pref), expected, "{field}");
        }

        let mut file = written();
        let device = file["paired"][0].as_object_mut().unwrap();
        device.remove("prefs").unwrap();
        std::fs::write(dir.join(DEVICES_FILE), file.to_string()).unwrap();
        let mut expected = two();
        expected.paired[0].prefs = tablet().prefs;
        assert_eq!(store.load().unwrap(), expected);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Going back to this version loses nothing of the file without a word:
    /// either it is not read, and stays, or what is not known is kept.
    #[test]
    fn what_a_later_version_wrote_is_not_lost_in_silence() {
        let (dir, store) = store_for("later");
        type Change = fn(&mut Value);
        let laters: [(&str, Change); 4] = [
            ("/version", |file| file["version"] = json!(2)),
            ("/paired/0/battery", |file| {
                file["paired"][0]["battery"] = json!(80)
            }),
            ("/paired/0/prefs/brightness", |file| {
                file["paired"][0]["prefs"]["brightness"] = json!(5)
            }),
            ("/paired/0/prefs/upright_bar", |file| {
                file["paired"][0]["prefs"]["upright_bar"] = json!("floating")
            }),
        ];
        for (place, change) in laters {
            let mut file = written();
            change(&mut file);
            let text = file.to_string();
            std::fs::write(dir.join(DEVICES_FILE), &text).unwrap();
            match store.load() {
                Err(why) => {
                    assert!(
                        matches!(why.problem, StoreProblem::NotValid(_)),
                        "{place}: {why}"
                    );
                    assert!(store.save(&two()).is_err(), "{place}: written over");
                    assert_eq!(text_in(&dir), text, "{place}");
                }
                Ok(all) => {
                    store.save(&all).unwrap();
                    let after: Value = serde_json::from_str(&text_in(&dir)).unwrap();
                    assert_eq!(after.pointer(place), file.pointer(place), "{place}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A write that stops half way leaves the one there was: it is written apart,
    /// and then takes its place. Another name of the old file still has all of it.
    #[test]
    fn it_is_written_apart_and_takes_the_place_of_the_other() {
        let (dir, store) = store_for("apart");
        store.save(&two()).unwrap();
        let before = text_in(&dir);
        std::fs::hard_link(dir.join(DEVICES_FILE), dir.join("old")).unwrap();
        store.save(&none()).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("old")).unwrap(), before);
        assert_eq!(store.load().unwrap(), none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One that is not written leaves the one there was, and says why.
    #[cfg(unix)]
    #[test]
    fn one_that_cannot_be_written_says_so_and_the_other_stays() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, store) = store_for("unwritable");
        store.save(&two()).unwrap();
        let before = text_in(&dir);
        let allow = |mode| {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o555);
        let why = store.save(&none());
        allow(0o755);
        let problem = why.map_err(|why| (why.file, why.problem));
        assert!(
            matches!(problem, Err((DEVICES_FILE, StoreProblem::NotWritten(_)))),
            "{problem:?}"
        );
        assert_eq!(text_in(&dir), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    // --- What the panel of a device keeps ---

    /// What the panel of `phone` is told.
    fn prefs_of_phone() -> Prefs {
        Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: Some("mist/".into()),
            display: DisplayPrefs::default(),
            key_size: KeySize::Large,
            layout: Layout::FixedKeys,
            motion: Motion::Reduced,
            moving_pictures: MovingPictures::Quality,
            keep_mouse_off: false,
            keep_windows_off: false,
            // Off, no button of it would do anything.
            panel_on_screen: true,
            upright_bar: UprightBar::Top,
            language: None,
        }
    }

    fn config(n: u8, store: &Arc<InMemoryDevices>) -> DeviceConfig {
        let store = Arc::clone(store) as Arc<dyn DeviceStore>;
        DeviceConfig::new(id(n), store, Arc::default())
    }

    #[test]
    fn the_panel_of_a_device_has_what_was_chosen_for_it() {
        let store = Arc::new(InMemoryDevices::new(two()));
        let phones = config(1, &store).load().unwrap();
        // The guards are of the screen of this computer: they say nothing here.
        let read = Prefs {
            keep_mouse_off: false,
            keep_windows_off: false,
            ..phones
        };
        assert_eq!(read, prefs_of_phone());
        let tablets = config(2, &store).load().unwrap();
        assert_eq!(tablets.last_template, None);
        assert_eq!(tablets.motion, Motion::System);
        assert!(tablets.panel_on_screen);
        assert_eq!(store.saves(), 0);
    }

    /// Of the file it changes what its panel changed, as the file is by then.
    #[test]
    fn a_panel_keeps_its_own_and_nothing_else() {
        let store = Arc::new(InMemoryDevices::new(two()));
        let phones = config(1, &store);
        let read = phones.load().unwrap();
        // Meanwhile, from Plinth settings.
        let mut meanwhile = two();
        meanwhile.paired[0].prefs.follows_apps = false;
        meanwhile.paired[0].name = "Another name".into();
        meanwhile.paired[1].last_seen = 5;
        meanwhile.on = false;
        store.save(&meanwhile).unwrap();

        phones
            .save(&Prefs {
                last_template: Some("raid/".into()),
                sidebar_side: SidebarSide::Right,
                upright_bar: UprightBar::Bottom,
                layout: Layout::Fill,
                key_size: KeySize::Medium,
                motion: Motion::Always,
                ..read
            })
            .unwrap();

        let mut expected = meanwhile;
        expected.paired[0].prefs = DevicePrefs {
            template: Some("raid/".into()),
            follows_apps: false,
            sidebar_side: SidebarSide::Right,
            upright_bar: UprightBar::Bottom,
            layout: Layout::Fill,
            key_size: KeySize::Medium,
            motion: Motion::Always,
        };
        assert_eq!(store.kept(), expected);
    }

    /// Its panel knows nothing of it.
    #[test]
    fn one_that_follows_the_applications_goes_on_following_them() {
        let store = Arc::new(InMemoryDevices::new(two()));
        for (n, follows) in [(1, true), (2, false)] {
            let config = config(n, &store);
            config.save(&config.load().unwrap()).unwrap();
            let kept = store.kept().paired[usize::from(n) - 1].clone();
            assert_eq!(kept.prefs.follows_apps, follows, "{n}");
        }
        assert_eq!(store.kept(), two());
    }

    #[test]
    fn a_device_that_is_not_paired_any_more_keeps_nothing() {
        let without = Devices {
            paired: vec![tablet()],
            ..two()
        };
        let store = Arc::new(InMemoryDevices::new(without.clone()));
        let phones = config(1, &store);
        assert!(phones.load().is_err());
        assert!(phones.save(&prefs_of_phone()).is_err());
        assert_eq!(store.kept(), without, "it does not come back");
    }

    #[test]
    fn a_panel_writes_nothing_over_devices_that_cannot_be_read() {
        let store = Arc::new(InMemoryDevices::new(two()));
        let phones = config(1, &store);
        let problem = StoreProblem::NotValid("expected value".into());
        store.set_broken(Some(problem.clone()));
        assert_eq!(phones.load().unwrap_err().problem, problem);
        let why = phones.save(&Prefs {
            last_template: None,
            ..prefs_of_phone()
        });
        assert_eq!(why.unwrap_err().problem, problem);
        assert_eq!(store.kept(), two());
    }

    /// Two panels, or a panel and Plinth settings, write at once: from the read to
    /// the write nobody else may.
    #[test]
    fn it_reads_and_writes_in_one_turn() {
        /// A store that sees whether whoever uses it has the turn.
        struct Watched {
            inside: InMemoryDevices,
            turn: Arc<Mutex<()>>,
            seen: Mutex<Vec<(&'static str, bool)>>,
        }

        impl Watched {
            fn see(&self, what: &'static str) {
                let taken = self.turn.try_lock().is_err();
                self.seen.lock().unwrap().push((what, taken));
            }
        }

        impl DeviceStore for Watched {
            fn load(&self) -> Result<Devices, StoreError> {
                self.see("load");
                self.inside.load()
            }

            fn save(&self, all: &Devices) -> Result<(), StoreError> {
                self.see("save");
                self.inside.save(all)
            }

            fn set_aside(&self) -> Result<(), StoreError> {
                self.inside.set_aside()
            }
        }

        let turn = Arc::new(Mutex::new(()));
        let store = Arc::new(Watched {
            inside: InMemoryDevices::new(two()),
            turn: Arc::clone(&turn),
            seen: Mutex::default(),
        });
        let config = DeviceConfig::new(
            id(1),
            Arc::clone(&store) as Arc<dyn DeviceStore>,
            Arc::clone(&turn),
        );
        config.save(&prefs_of_phone()).unwrap();
        let seen = store.seen.lock().unwrap().clone();
        assert_eq!(seen, [("load", true), ("save", true)]);
        assert!(turn.try_lock().is_ok(), "it lets it go");
    }
}
