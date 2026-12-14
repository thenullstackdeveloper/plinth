//! [`read_profile`]: a `.streamDeckProfile` read from its bytes. It is a
//! ZIP from anywhere, so it is read within limits: the whole file and what
//! it unpacks to, the number of entries and the size of each one. An entry
//! whose path leaves the archive is refused, and macOS's `__MACOSX/` and
//! `.DS_Store` are skipped. Only the manifests are read, and the images
//! their keys use.
//!
//! Format 3.0 has `package.json` at the root and the profile in
//! `Profiles/<UUID>.sdProfile/`; the older formats have the profile's
//! folder at the root. Inside it, `manifest.json` names the pages, and each
//! page is `Profiles/<folder>/manifest.json`. In format 3.0 the folder is
//! the page's UUID in upper case; in format 2.0 it is the UUID's 16 bytes in
//! base32 with the app's alphabet, which has no `U`, without the padding
//! and with a `Z` after it.
//!
//! The system a profile was made on is the `OSType` of `package.json` in
//! format 3.0. Format 2.0 does not say it: a profile made on Windows writes
//! the empty slots of its shortcuts with `NativeCode` 146, and one made on
//! macOS with `-1`; with no empty slot to tell by, it is read as macOS.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ::zip::ZipArchive;
use serde::Deserialize;
use serde_json::Value;

use super::model::{
    SdAction, SdController, SdOs, SdPage, SdPlaced, SdProfile, WINDOWS_EMPTY_NATIVE,
};
use super::ProfileError;

/// The largest profile, as a file and unpacked: 64 MiB.
pub const MAX_PROFILE_BYTES: u64 = 64 * 1024 * 1024;

/// The most entries a profile may have.
pub const MAX_ENTRIES: usize = 4096;

/// The largest entry, unpacked: 16 MiB.
pub const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

/// The largest manifest: 1 MiB.
pub const MAX_JSON_BYTES: u64 = 1024 * 1024;

/// The format with `package.json` and pages' folders named by UUID.
const FORMAT_3: &str = "3.0";

/// The formats this Plinth reads.
const FORMATS: [&str; 2] = ["2.0", FORMAT_3];

/// The base32 alphabet of format 2.0's folders: no `U`.
const FOLDER_BASE32: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTVW";

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// The profile in `bytes`, a `.streamDeckProfile`, or why it cannot be
/// imported.
pub fn read_profile(bytes: &[u8]) -> Result<SdProfile, ProfileError> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PROFILE_BYTES {
        return Err(ProfileError::TooLarge);
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ProfileError::NotAProfile)?;
    if archive.len() > MAX_ENTRIES {
        return Err(ProfileError::TooManyFiles);
    }
    let files = list_files(&mut archive)?;

    let root = ["Profiles/", ""]
        .into_iter()
        .find_map(|prefix| {
            files.keys().find(|path| {
                path.strip_prefix(prefix)
                    .and_then(|rest| rest.strip_suffix(".sdProfile/manifest.json"))
                    .is_some_and(|folder| !folder.is_empty() && !folder.contains('/'))
            })
        })
        .map(|path| path.trim_end_matches("manifest.json").to_string())
        .ok_or(ProfileError::NotAProfile)?;
    let manifest: RawRoot = read_json(&mut archive, &files, &format!("{root}manifest.json"))?
        .ok_or(ProfileError::NotAProfile)?;
    let version = manifest.version.ok_or(ProfileError::NotAProfile)?;
    if !FORMATS.contains(&version.as_str()) {
        return Err(ProfileError::Version(version));
    }

    let package: Option<RawPackage> = read_json(&mut archive, &files, "package.json")?;
    let device_model = manifest
        .device
        .and_then(|device| device.model)
        .or_else(|| package.as_ref().and_then(|p| p.device_model.clone()))
        .unwrap_or_default();

    // Each page's manifest, by the page's UUID in lower case. A folder whose
    // name is no UUID is no page.
    let manifests: BTreeMap<String, String> = files
        .keys()
        .filter_map(|path| {
            let folder = path
                .strip_prefix(&format!("{root}Profiles/"))?
                .strip_suffix("/manifest.json")
                .filter(|folder| !folder.contains('/'))?;
            let uuid = if version == FORMAT_3 {
                folder.to_lowercase()
            } else {
                folder_uuid(folder)?
            };
            Some((uuid, path.clone()))
        })
        .collect();

    let listed = manifest.pages.unwrap_or_default();
    let page_uuids = listed.pages.unwrap_or_default();
    let default_uuid = listed.default.filter(|uuid| !uuid.is_empty());
    let mut pages = Vec::with_capacity(page_uuids.len());
    for uuid in &page_uuids {
        pages.push(read_page(&mut archive, &files, &manifests, uuid)?);
    }
    let default_page = match &default_uuid {
        Some(uuid) => Some(read_page(&mut archive, &files, &manifests, uuid)?),
        None => None,
    };
    let known: Vec<String> = page_uuids
        .iter()
        .chain(&default_uuid)
        .map(|uuid| uuid.to_lowercase())
        .collect();
    let others: Vec<&String> = manifests
        .keys()
        .filter(|uuid| !known.contains(uuid))
        .collect();
    let mut other_pages = Vec::with_capacity(others.len());
    for uuid in others {
        other_pages.push(read_page(&mut archive, &files, &manifests, uuid)?);
    }

    let os = if version == FORMAT_3 {
        match package.as_ref().and_then(|p| p.os_type.as_deref()) {
            Some("Windows") => SdOs::Windows,
            _ => SdOs::MacOs,
        }
    } else {
        os_of_empty_slots(pages.iter().chain(&default_page).chain(&other_pages))
    };

    Ok(SdProfile {
        version,
        name: manifest.name.unwrap_or_default(),
        os,
        device_model,
        pages,
        default_page,
        other_pages,
    })
}

/// Every file of the archive, by path, with its index. Folders and what
/// macOS adds are left out. Refuses an entry outside the archive's folder,
/// one larger than [`MAX_ENTRY_BYTES`], and more than [`MAX_PROFILE_BYTES`]
/// in all, as their headers say: reading one stops at the size its header
/// gives.
fn list_files(archive: &mut Archive<'_>) -> Result<BTreeMap<String, usize>, ProfileError> {
    let mut files = BTreeMap::new();
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|_| ProfileError::NotAProfile)?;
        let path = entry
            .name()
            .map_err(|_| ProfileError::NotAProfile)?
            .into_owned();
        if entry.enclosed_name().is_none() {
            return Err(ProfileError::OutsideFolder);
        }
        if entry.is_dir() || is_skipped(&path) {
            continue;
        }
        let size = entry.size();
        if size > MAX_ENTRY_BYTES {
            return Err(ProfileError::FileTooLarge);
        }
        total = total.saturating_add(size);
        if total > MAX_PROFILE_BYTES {
            return Err(ProfileError::TooLarge);
        }
        files.insert(path, index);
    }
    Ok(files)
}

/// What macOS adds to a folder it zips: `__MACOSX/` and `.DS_Store`.
fn is_skipped(path: &str) -> bool {
    path.split('/')
        .enumerate()
        .any(|(i, part)| (i == 0 && part == "__MACOSX") || part == ".DS_Store")
}

/// The JSON file at `path`, if the archive has it, read as `T`.
fn read_json<T: for<'de> Deserialize<'de>>(
    archive: &mut Archive<'_>,
    files: &BTreeMap<String, usize>,
    path: &str,
) -> Result<Option<T>, ProfileError> {
    let Some(&index) = files.get(path) else {
        return Ok(None);
    };
    let bad = |why: String| ProfileError::BadFile {
        path: path.to_string(),
        why,
    };
    let mut entry = archive.by_index(index).map_err(|e| bad(e.to_string()))?;
    let mut bytes = Vec::new();
    (&mut entry)
        .take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| bad(e.to_string()))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_JSON_BYTES {
        return Err(ProfileError::FileTooLarge);
    }
    // Some files of the app start with a byte order mark.
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(text)
        .map(Some)
        .map_err(|e| bad(e.to_string()))
}

/// The UUID, in lower case, of the page whose format 2.0 folder is
/// `folder`: 26 characters of [`FOLDER_BASE32`] and a `Z`. The last
/// character holds the UUID's last three bits and two of padding.
fn folder_uuid(folder: &str) -> Option<String> {
    let digits = folder.strip_suffix('Z')?.as_bytes();
    if digits.len() != 26 {
        return None;
    }
    let mut value: u128 = 0;
    for (i, digit) in digits.iter().enumerate() {
        let five = u128::try_from(FOLDER_BASE32.iter().position(|c| c == digit)?).ok()?;
        value = if i < 25 {
            value << 5 | five
        } else {
            value << 3 | five >> 2
        };
    }
    let hex = format!("{value:032x}");
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// The system a profile of format 2.0 was made on, by the empty slots of
/// the shortcuts on its pages: Windows when any has `NativeCode` 146.
fn os_of_empty_slots<'a>(pages: impl Iterator<Item = &'a SdPage>) -> SdOs {
    let windows = pages
        .flat_map(|page| &page.controllers)
        .flat_map(|controller| &controller.actions)
        .flat_map(|placed| placed.action.hotkeys())
        .any(|slot| slot.is_empty() && slot.native_code == Some(WINDOWS_EMPTY_NATIVE));
    if windows {
        SdOs::Windows
    } else {
        SdOs::MacOs
    }
}

/// The page `uuid`, whose manifest `manifests` has by UUID. A page the
/// archive does not have is read as an empty one.
fn read_page(
    archive: &mut Archive<'_>,
    files: &BTreeMap<String, usize>,
    manifests: &BTreeMap<String, String>,
    uuid: &str,
) -> Result<SdPage, ProfileError> {
    let uuid = uuid.to_lowercase();
    let path = manifests.get(&uuid).cloned().unwrap_or_default();
    let raw: RawPage = read_json(archive, files, &path)?.unwrap_or_default();
    let mut controllers = Vec::new();
    for controller in raw.controllers.unwrap_or_default() {
        let mut actions = Vec::new();
        for (cell, action) in controller.actions.unwrap_or_default() {
            let Some((col, row)) = parse_cell(&cell) else {
                continue;
            };
            let action = SdAction::deserialize(&action).map_err(|e| ProfileError::BadFile {
                path: path.clone(),
                why: format!("the action at `{cell}`: {e}"),
            })?;
            actions.push(SdPlaced { col, row, action });
        }
        actions.sort_by_key(|placed| (placed.row, placed.col));
        controllers.push(SdController {
            kind: controller.kind.unwrap_or_default(),
            actions,
        });
    }
    let images = read_images(archive, files, &path, &controllers)?;
    Ok(SdPage {
        uuid,
        name: raw.name.unwrap_or_default(),
        controllers,
        images,
    })
}

/// The images the states of `controllers` use, each read once from next
/// to the page's manifest at `manifest`, by the path the state writes. One
/// the archive does not have is left out.
fn read_images(
    archive: &mut Archive<'_>,
    files: &BTreeMap<String, usize>,
    manifest: &str,
    controllers: &[SdController],
) -> Result<BTreeMap<String, Vec<u8>>, ProfileError> {
    let mut images = BTreeMap::new();
    let Some(folder) = manifest.strip_suffix("manifest.json") else {
        return Ok(images);
    };
    let used = controllers
        .iter()
        .flat_map(|controller| &controller.actions)
        .flat_map(|placed| placed.action.states.iter().flatten())
        .filter_map(|state| state.image.as_deref())
        .filter(|image| !image.is_empty());
    for image in used {
        if images.contains_key(image) {
            continue;
        }
        let path = format!("{folder}{image}");
        let Some(&index) = files.get(&path) else {
            continue;
        };
        let bad = |why: String| ProfileError::BadFile {
            path: path.clone(),
            why,
        };
        let mut entry = archive.by_index(index).map_err(|e| bad(e.to_string()))?;
        let mut bytes = Vec::new();
        (&mut entry)
            .take(MAX_ENTRY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| bad(e.to_string()))?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_ENTRY_BYTES {
            return Err(ProfileError::FileTooLarge);
        }
        images.insert(image.to_string(), bytes);
    }
    Ok(images)
}

/// `"col,row"` as `(col, row)`.
fn parse_cell(cell: &str) -> Option<(u8, u8)> {
    let (col, row) = cell.split_once(',')?;
    Some((col.trim().parse().ok()?, row.trim().parse().ok()?))
}

#[derive(Deserialize)]
struct RawRoot {
    #[serde(rename = "Device", default)]
    device: Option<RawDevice>,
    #[serde(rename = "Name", default)]
    name: Option<String>,
    #[serde(rename = "Pages", default)]
    pages: Option<RawPages>,
    #[serde(rename = "Version", default)]
    version: Option<String>,
}

#[derive(Deserialize)]
struct RawDevice {
    #[serde(rename = "Model", default)]
    model: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawPages {
    #[serde(rename = "Default", default)]
    default: Option<String>,
    #[serde(rename = "Pages", default)]
    pages: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct RawPackage {
    #[serde(rename = "OSType", default)]
    os_type: Option<String>,
    #[serde(rename = "DeviceModel", default)]
    device_model: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawPage {
    #[serde(rename = "Controllers", default)]
    controllers: Option<Vec<RawController>>,
    #[serde(rename = "Name", default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawController {
    #[serde(rename = "Type", default)]
    kind: Option<String>,
    #[serde(rename = "Actions", default)]
    actions: Option<BTreeMap<String, Value>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streamdeck::testing::{
        action, hotkey, hotkey_on_windows, hotkey_slots, hotkey_switch, page_uuid, titled,
        with_image, with_state, zip_of, PageBuilder, ProfileBuilder, Slot,
    };
    use serde_json::json;

    const MIB: usize = 1024 * 1024;

    fn message(bytes: &[u8]) -> String {
        read_profile(bytes).unwrap_err().to_string()
    }

    /// A v3 profile with two pages of one hotkey each.
    fn two_pages() -> ProfileBuilder {
        ProfileBuilder::v3()
            .name("Work")
            .model("20GBA9901")
            .page(
                PageBuilder::new()
                    .name("One")
                    .key(0, 0, hotkey(Slot::qt(68))),
            )
            .page(
                PageBuilder::new()
                    .name("Two")
                    .key(
                        0,
                        1,
                        titled(action("com.elgato.streamdeck.system.text", "Text"), "Hi"),
                    )
                    .key(2, 0, hotkey(Slot::qt(69))),
            )
    }

    #[test]
    fn a_v3_profile_is_read_with_its_pages_in_order() {
        let profile = read_profile(&two_pages().os("Windows").build()).unwrap();
        assert_eq!(profile.version, "3.0");
        assert_eq!(profile.name, "Work");
        assert_eq!(profile.os, SdOs::Windows);
        assert_eq!(profile.device_model, "20GBA9901");
        let names: Vec<&str> = profile.pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["One", "Two"]);
        assert_eq!(profile.pages[0].uuid, page_uuid(1));
        // The cells, `"col,row"` in the file (`"0,1"` before `"2,0"`), sorted
        // by row and then by column.
        let two = &profile.pages[1].controllers[0];
        assert_eq!(two.kind, "Keypad");
        let cells: Vec<(u8, u8)> = two.actions.iter().map(|a| (a.col, a.row)).collect();
        assert_eq!(cells, [(2, 0), (0, 1)]);
        assert_eq!(
            two.actions[1].action.uuid(),
            "com.elgato.streamdeck.system.text"
        );
        assert_eq!(
            two.actions[1]
                .action
                .first_state()
                .unwrap()
                .title
                .as_deref(),
            Some("Hi")
        );
        // The default page is read apart, and is not one of the pages.
        assert_eq!(profile.default_page.unwrap().uuid, page_uuid(0));
        assert!(profile.other_pages.is_empty());
        // Without `OSType`, a profile is read as one of macOS.
        assert_eq!(read_profile(&two_pages().build()).unwrap().os, SdOs::MacOs);
    }

    #[test]
    fn the_images_a_page_uses_are_read_from_next_to_it() {
        let switch = with_state(
            with_image(hotkey_switch(Slot::qt(68), Slot::qt(68)), "Images/OFF.png"),
            1,
            "Image",
            json!("Images/ON.png"),
        );
        let builder = ProfileBuilder::v3()
            .page(
                PageBuilder::new()
                    .key(0, 0, with_image(hotkey(Slot::qt(68)), "Images/ABC.png"))
                    .key(1, 0, switch)
                    // Not in the archive: not read.
                    .key(2, 0, with_image(hotkey(Slot::qt(69)), "Images/GONE.png"))
                    .image("Images/ABC.png", b"abc".to_vec())
                    .image("Images/OFF.png", b"off".to_vec())
                    .image("Images/ON.png", b"on".to_vec())
                    // No state uses it: not read.
                    .image("Images/UNUSED.png", b"unused".to_vec()),
            )
            // The second page's own `Images/ABC.png`, not the first's.
            .page(
                PageBuilder::new()
                    .key(0, 0, with_image(hotkey(Slot::qt(68)), "Images/ABC.png"))
                    .image("Images/ABC.png", b"second".to_vec()),
            );
        let profile = read_profile(&builder.build()).unwrap();
        let images = |page: usize| -> Vec<(String, Vec<u8>)> {
            profile.pages[page]
                .images
                .iter()
                .map(|(path, bytes)| (path.clone(), bytes.clone()))
                .collect()
        };
        assert_eq!(
            images(0),
            [
                ("Images/ABC.png".to_string(), b"abc".to_vec()),
                ("Images/OFF.png".to_string(), b"off".to_vec()),
                ("Images/ON.png".to_string(), b"on".to_vec()),
            ]
        );
        assert_eq!(
            images(1),
            [("Images/ABC.png".to_string(), b"second".to_vec())]
        );
    }

    #[test]
    fn a_page_no_one_lists_is_another_page() {
        let builder = two_pages();
        let folder = format!(
            "{}manifest.json",
            builder.page_folder("ABCDEF01-0000-4000-8000-000000000001")
        );
        let bytes = builder
            .entry(&folder, br#"{"Controllers":[],"Name":"Folder"}"#.to_vec())
            .build();
        let profile = read_profile(&bytes).unwrap();
        assert_eq!(profile.pages.len(), 2);
        assert_eq!(profile.other_pages.len(), 1);
        assert_eq!(
            profile.other_pages[0].uuid,
            "abcdef01-0000-4000-8000-000000000001"
        );
        assert_eq!(profile.other_pages[0].name, "Folder");
    }

    #[test]
    fn what_is_not_a_profile_is_refused() {
        assert_eq!(message(b"not a zip at all"), "is not a Stream Deck profile");
        assert_eq!(
            message(&ProfileBuilder::v3().without_manifest().build()),
            "is not a Stream Deck profile"
        );
        let unrelated = zip_of(&[("notes/readme.txt".into(), b"hello".to_vec())]);
        assert_eq!(message(&unrelated), "is not a Stream Deck profile");
    }

    #[test]
    fn older_formats_are_refused_by_version() {
        assert_eq!(
            message(&ProfileBuilder::v3().version("1.0").build()),
            "is a Stream Deck profile of version 1.0, which Plinth cannot import yet"
        );
    }

    /// A page of the Lights Out sample: in the standard base32hex, its
    /// folder would have a `U` and a `V`.
    const LIGHTS: &str = "cca21b93-64c5-4578-8a58-a6c35df9a5f2";

    /// A v2 profile whose one page is `LIGHTS`, with a hotkey.
    fn v2_lights() -> ProfileBuilder {
        ProfileBuilder::v2().name("Lights").model("20GAA9901").page(
            PageBuilder::new()
                .uuid(LIGHTS)
                .name("Main")
                .key(1, 2, hotkey(Slot::qt(68))),
        )
    }

    #[test]
    fn a_v2_profile_is_read_with_its_pages_as_a_v3_is() {
        let builder = v2_lights();
        // The profile's folder at the root, and the page's in the app's base32.
        assert_eq!(
            builder.page_folder(LIGHTS),
            format!("{}Profiles/PIH1N4R4OL2NH2IOKR1LRVD5V8Z/", builder.root())
        );
        assert!(builder.root().ends_with(".sdProfile/") && !builder.root().contains("Profiles/"));
        let folder = "abcdef01-0000-4000-8000-000000000001";
        let bytes = builder
            .clone()
            .entry(
                &format!("{}manifest.json", builder.page_folder(folder)),
                br#"{"Controllers":[],"Name":"Folder"}"#.to_vec(),
            )
            // A folder whose name is too short for a UUID is no page.
            .entry(
                &format!(
                    "{}Profiles/PIH1N4R4OL2NH2IOKR1LRVD5VZ/manifest.json",
                    builder.root()
                ),
                br#"{"Controllers":[],"Name":"Short"}"#.to_vec(),
            )
            .build();
        let profile = read_profile(&bytes).unwrap();
        assert_eq!(profile.version, "2.0");
        assert_eq!(profile.name, "Lights");
        assert_eq!(profile.device_model, "20GAA9901");
        assert_eq!(profile.pages.len(), 1);
        assert_eq!(profile.pages[0].uuid, LIGHTS);
        assert_eq!(profile.pages[0].name, "Main");
        let cells: Vec<(u8, u8)> = profile.pages[0].controllers[0]
            .actions
            .iter()
            .map(|a| (a.col, a.row))
            .collect();
        assert_eq!(cells, [(1, 2)]);
        assert_eq!(profile.default_page.unwrap().uuid, page_uuid(0));
        // A folder no one lists is another page, by the UUID its name holds.
        assert_eq!(profile.other_pages.len(), 1);
        assert_eq!(profile.other_pages[0].uuid, folder);
        assert_eq!(profile.other_pages[0].name, "Folder");
    }

    #[test]
    fn a_v2_named_in_the_standard_base32hex_does_not_resolve_its_pages() {
        let builder = v2_lights().base32hex_folders();
        assert_eq!(
            builder.page_folder(LIGHTS),
            format!("{}Profiles/PIH1N4R4OL2NH2IOKR1LRUD5U8Z/", builder.root())
        );
        let profile = read_profile(&builder.build()).unwrap();
        assert_eq!(profile.pages[0].uuid, LIGHTS);
        assert!(profile.pages[0].controllers.is_empty());
        assert!(profile.other_pages.is_empty());
    }

    #[test]
    fn the_system_is_the_package_s_in_v3_and_the_empty_slots_in_v2() {
        let os = |builder: ProfileBuilder| read_profile(&builder.build()).unwrap().os;
        let text = PageBuilder::new().key(0, 0, action("com.elgato.streamdeck.system.text", "T"));
        let on_windows = text
            .clone()
            .key(1, 0, hotkey_on_windows(Slot::qt(68).vk(68)));
        let on_macos = text.clone().key(1, 0, hotkey(Slot::qt(68)));
        let full = text
            .clone()
            .key(1, 0, hotkey_slots([Slot::qt(68).vk(68); 4]));
        // v3: what `package.json` says, whatever the slots.
        assert_eq!(
            os(ProfileBuilder::v3().os("Windows").page(on_macos.clone())),
            SdOs::Windows
        );
        assert_eq!(
            os(ProfileBuilder::v3().os("macOS").page(on_windows.clone())),
            SdOs::MacOs
        );
        assert_eq!(
            os(ProfileBuilder::v3().page(on_windows.clone())),
            SdOs::MacOs
        );
        // v2: Windows when an empty slot has `NativeCode` 146, on any page.
        assert_eq!(
            os(ProfileBuilder::v2()
                .page(text.clone())
                .page(on_windows.clone())),
            SdOs::Windows
        );
        assert_eq!(
            os(ProfileBuilder::v2()
                .page(text.clone())
                .default_page(on_windows)),
            SdOs::Windows
        );
        assert_eq!(os(ProfileBuilder::v2().page(on_macos)), SdOs::MacOs);
        // No empty slot to tell by: macOS, even when a key's own code is 146.
        assert_eq!(os(ProfileBuilder::v2().page(full)), SdOs::MacOs);
        let own_146 = Slot {
            native: 146,
            ..Slot::qt(68)
        };
        let own = text.clone().key(1, 0, hotkey_slots([own_146; 4]));
        assert_eq!(os(ProfileBuilder::v2().page(own)), SdOs::MacOs);
        assert_eq!(os(ProfileBuilder::v2().page(text)), SdOs::MacOs);
    }

    #[test]
    fn an_entry_outside_the_folder_is_refused() {
        let bytes = two_pages().entry("../x", b"x".to_vec()).build();
        assert_eq!(message(&bytes), "has a file outside its folder");
    }

    #[test]
    fn too_many_entries_are_refused() {
        // `extras` empty files in `extra/`, after the profile's own entries.
        let with = |extras: usize| {
            let mut builder = two_pages();
            for n in 0..extras {
                builder = builder.entry(&format!("extra/{n}.txt"), Vec::new());
            }
            builder.build()
        };
        let entries = |bytes: &[u8]| ZipArchive::new(Cursor::new(bytes)).unwrap().len();
        let own = entries(&with(1)) - 1;
        // 4096 entries, folders included, read; one more is refused.
        let most = with(4096 - own);
        assert_eq!(entries(&most), 4096);
        assert!(read_profile(&most).is_ok());
        assert_eq!(message(&with(4097 - own)), "has too many files");
    }

    #[test]
    fn a_profile_too_large_is_refused() {
        assert_eq!(message(&vec![0u8; MIB * 64 + 1]), "is too large to import");
        // At the limit, the file is read, and it is no ZIP.
        assert_eq!(
            message(&vec![0u8; MIB * 64]),
            "is not a Stream Deck profile"
        );
        // Entries of zeros up to 64 MiB unpacked, the profile's own files
        // counted: a small file that unpacks to the limit.
        let own: usize = {
            let bytes = two_pages().build();
            let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
            (0..archive.len())
                .map(|i| usize::try_from(archive.by_index_raw(i).unwrap().size()).unwrap())
                .sum()
        };
        let mut builder = two_pages();
        for n in 0..3 {
            builder = builder.entry(&format!("Images/{n}.png"), vec![0; MIB * 16]);
        }
        builder = builder.entry("Images/3.png", vec![0; MIB * 16 - own]);
        let at_limit = builder.clone().build();
        assert!(at_limit.len() < MIB, "{} bytes", at_limit.len());
        assert!(read_profile(&at_limit).is_ok());
        // One byte more, and it is too large.
        let over = builder.entry("Images/last.png", vec![0]).build();
        assert_eq!(message(&over), "is too large to import");
    }

    #[test]
    fn a_file_too_large_is_refused() {
        // 16 MiB and one byte of zeros, packed small.
        let bytes = two_pages()
            .entry("Images/big.png", vec![0u8; MIB * 16 + 1])
            .build();
        assert_eq!(message(&bytes), "has a file too large to import");
    }

    /// A profile whose one page's manifest is `size` bytes long.
    fn page_of(size: usize) -> Vec<u8> {
        let builder = ProfileBuilder::v3();
        let mut page = br#"{"Controllers":[],"Name":""#.to_vec();
        page.resize(size - 2, b'a');
        page.extend(br#""}"#);
        let root = format!(
            r#"{{"Pages":{{"Pages":["{}"]}},"Version":"3.0"}}"#,
            page_uuid(1)
        );
        zip_of(&[
            (
                format!("{}manifest.json", builder.root()),
                root.into_bytes(),
            ),
            (
                format!("{}manifest.json", builder.page_folder(&page_uuid(1))),
                page,
            ),
        ])
    }

    #[test]
    fn a_manifest_too_large_is_refused() {
        let profile = read_profile(&page_of(MIB)).unwrap();
        assert_eq!(profile.pages[0].name.len(), MIB - 28);
        assert_eq!(message(&page_of(MIB + 1)), "has a file too large to import");
    }

    #[test]
    fn what_macos_adds_is_skipped() {
        // Each is over the limit of a file: read, it would refuse the profile.
        let zeros = vec![0u8; MIB * 16 + 1];
        let bytes = two_pages()
            .entry("__MACOSX/Profiles/._manifest.json", zeros.clone())
            .entry("Profiles/.DS_Store", zeros)
            .build();
        let profile = read_profile(&bytes).unwrap();
        assert_eq!(profile.pages.len(), 2);
    }
}
