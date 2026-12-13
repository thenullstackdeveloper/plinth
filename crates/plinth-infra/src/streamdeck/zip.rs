//! [`read_profile`]: a `.streamDeckProfile` read from its bytes. It is a
//! ZIP from anywhere, so it is read within limits: the whole file and what
//! it unpacks to, the number of entries and the size of each one. An entry
//! whose path leaves the archive is refused, and macOS's `__MACOSX/` and
//! `.DS_Store` are skipped. Only the manifests are read.
//!
//! Format 3.0 has `package.json` at the root and the profile in
//! `Profiles/<UUID>.sdProfile/`; the older formats have the profile's
//! folder at the root. Inside it, `manifest.json` names the pages, and each
//! page is `Profiles/<PAGE UUID>/manifest.json`.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ::zip::ZipArchive;
use serde::Deserialize;
use serde_json::Value;

use super::model::{SdAction, SdController, SdOs, SdPage, SdPlaced, SdProfile};
use super::ProfileError;

/// The largest profile, as a file and unpacked: 64 MiB.
pub const MAX_PROFILE_BYTES: u64 = 64 * 1024 * 1024;

/// The most entries a profile may have.
pub const MAX_ENTRIES: usize = 4096;

/// The largest entry, unpacked: 16 MiB.
pub const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

/// The largest manifest: 1 MiB.
pub const MAX_JSON_BYTES: u64 = 1024 * 1024;

/// The only format this Plinth reads.
const FORMAT_3: &str = "3.0";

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
    if version != FORMAT_3 {
        return Err(ProfileError::Version(version));
    }

    let package: Option<RawPackage> = read_json(&mut archive, &files, "package.json")?;
    let os = match package.as_ref().and_then(|p| p.os_type.as_deref()) {
        Some("Windows") => SdOs::Windows,
        _ => SdOs::MacOs,
    };
    let device_model = manifest
        .device
        .and_then(|device| device.model)
        .or_else(|| package.and_then(|p| p.device_model))
        .unwrap_or_default();

    let listed = manifest.pages.unwrap_or_default();
    let page_uuids = listed.pages.unwrap_or_default();
    let default_uuid = listed.default.filter(|uuid| !uuid.is_empty());
    let mut pages = Vec::with_capacity(page_uuids.len());
    for uuid in &page_uuids {
        pages.push(read_page(&mut archive, &files, &root, uuid)?);
    }
    let default_page = match &default_uuid {
        Some(uuid) => Some(read_page(&mut archive, &files, &root, uuid)?),
        None => None,
    };
    let known: Vec<String> = page_uuids
        .iter()
        .chain(&default_uuid)
        .map(|uuid| uuid.to_lowercase())
        .collect();
    let others: Vec<String> = files
        .keys()
        .filter_map(|path| {
            path.strip_prefix(&format!("{root}Profiles/"))?
                .strip_suffix("/manifest.json")
                .filter(|folder| !folder.contains('/'))
                .map(str::to_lowercase)
        })
        .filter(|uuid| !known.contains(uuid))
        .collect();
    let mut other_pages = Vec::with_capacity(others.len());
    for uuid in &others {
        other_pages.push(read_page(&mut archive, &files, &root, uuid)?);
    }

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

/// The page `uuid` of the profile at `root`. A page the archive does not
/// have is read as an empty one.
fn read_page(
    archive: &mut Archive<'_>,
    files: &BTreeMap<String, usize>,
    root: &str,
    uuid: &str,
) -> Result<SdPage, ProfileError> {
    let path = format!("{root}Profiles/{}/manifest.json", uuid.to_uppercase());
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
    Ok(SdPage {
        uuid: uuid.to_lowercase(),
        name: raw.name.unwrap_or_default(),
        controllers,
    })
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
        action, hotkey, page_uuid, titled, zip_of, PageBuilder, ProfileBuilder, Slot,
    };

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
        assert_eq!(
            message(&ProfileBuilder::v3().version("2.0").build()),
            "is a Stream Deck profile of version 2.0, which Plinth cannot import yet"
        );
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
