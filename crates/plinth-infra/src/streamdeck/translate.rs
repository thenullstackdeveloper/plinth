//! [`translate`]: a profile as a template. The pages of `Pages.Pages`
//! become `page_1`, `page_2`… by their place in it, and each key a button
//! `<page>_r<row>_c<col>` in the same cell. A shortcut becomes `keys`, and
//! the keys that move through pages and folders the panel's own actions;
//! any other action is left out, and so is a page left with nothing. Each
//! page a key opens as a folder becomes `folder_<N>`, numbered breadth
//! first. A multi action of shortcuts and waits becomes `steps`, and a
//! shortcut of two states a button of two states (`self.toggle`). A page
//! larger than the panel is split into parts that fit. The image of each
//! key is copied as it is to `images/<button id>.<ext>`, checked as the
//! loader checks a button's image and within the template's limits, and a
//! hidden title or a coloured one becomes `hide_label` or `style`. A key
//! that opens a web link or a program on a Windows drive opens a launcher
//! (`app.launch:<name>`): the user's own when they have one for its target,
//! or one the translation proposes, which the user accepts or not. Every
//! button left out or changed is a [`Note`], with its action as the profile
//! wrote it. The sidebar is always the same five buttons, in every language.

use std::collections::BTreeMap;
use std::time::Duration;

use plinth_domain::{
    limits, ImagePath, ImagePolicy, ImageProblem, ImageUse, InvalidCode, KeyMacro, LauncherName,
    Sequence, Step,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::keys::{hotkey_keys, UnknownKey};
use super::model::{SdAction, SdOs, SdPage, SdPlaced, SdProfile, SdState};
use super::words::{self, Word};
use super::yaml::{
    to_yaml, ButtonYaml, FaceYaml, FolderYaml, GridYaml, ImportedFromYaml, MetadataYaml, PageYaml,
    PositionYaml, ShowYaml, SidebarYaml, StepYaml, TemplateYaml, TextYaml,
};
use super::{
    ImageRejection, ImportOptions, LaunchKind, Note, NoteReason, ProfileError, ProposedLauncher,
    ReportOnly, StepsProblem, Translation,
};
use crate::image_check::{describe, ImageError};
use crate::key_names::parse_chord;
use crate::launchers::{LaunchTarget, LauncherEntry};

/// The action of a keyboard shortcut.
const HOTKEY: &str = "com.elgato.streamdeck.system.hotkey";

/// The action of a shortcut of two states: the first slot in the first
/// state, the second slot in the second.
const HOTKEY_SWITCH: &str = "com.elgato.streamdeck.system.hotkeyswitch";

/// The action that runs other actions in order, and the one that waits
/// `Settings.delay` milliseconds among them.
const MULTI_ACTION: &str = "com.elgato.streamdeck.multiactions.routine";
const DELAY: &str = "com.elgato.streamdeck.multiactions.delay";

/// The action that opens a folder, `Settings.ProfileUUID`.
const OPEN_FOLDER: &str = "com.elgato.streamdeck.profile.openchild";

/// The action that closes a folder.
const BACK_TO_PARENT: &str = "com.elgato.streamdeck.profile.backtoparent";

/// The actions that go to the next and the previous page.
const NEXT_PAGE: &str = "com.elgato.streamdeck.page.next";
const PREVIOUS_PAGE: &str = "com.elgato.streamdeck.page.previous";

/// The action that goes to the page `Settings.PageIndex`, from 1.
const GO_TO_PAGE: &str = "com.elgato.streamdeck.page.goto";

/// The actions that open a website (`Settings.path`), a file or a program
/// (`Settings.path`, in literal quotes) and an application
/// (`Settings.exec`, with its `Settings.args`).
const WEBSITE: &str = "com.elgato.streamdeck.system.website";
const OPEN: &str = "com.elgato.streamdeck.system.open";
const OPEN_APP: &str = "com.elgato.streamdeck.system.openapp";

/// What the actions of the app itself start with; any other is a plugin's.
const BUILT_IN: &str = "com.elgato.streamdeck.";

/// The name of a profile that has none, and the template's author.
const STREAM_DECK: &str = "Stream Deck";

/// The longest template folder name a profile's name gives.
const MAX_FOLDER_CHARS: usize = 56;

/// The longest name a proposed launcher takes from its target, before any
/// `-2`, `-3`…, and the name of one whose target gives none.
const MAX_LAUNCHER_CHARS: usize = 30;
const LAUNCHER: &str = "launcher";

/// The longest name a folder takes from the key that opens it.
const MAX_FOLDER_NAME_CHARS: usize = 24;

/// The controller of a page's keys; any other is dials or a touch strip.
const KEYPAD: &str = "Keypad";

/// The most image files a template may bring, and the most bytes between
/// them: the loader's own limits (`template_fs.rs`, `MAX_TEMPLATE_IMAGES`
/// and `MAX_TEMPLATE_IMAGE_BYTES`), which a template past them breaks.
const MAX_TEMPLATE_IMAGES: usize = 64;
const MAX_TEMPLATE_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

/// The colour of a title the app writes when it was never changed, which
/// is the theme's own: no `style` for it.
const WHITE: &str = "#ffffff";

/// The token of a button's text colour in its `style`.
const TEXT_COLOR: &str = "color.button.text.rest";

/// The sidebar of every imported template: id, label, action and the icon
/// that is shown instead of the label.
const SIDEBAR: [(&str, Word, &str, Option<&str>); 5] = [
    (
        "side_back",
        words::BACK,
        "app.back",
        Some("lucide:arrow-left"),
    ),
    ("side_home", words::HOME, "app.home", Some("lucide:house")),
    (
        "side_lock",
        words::LOCK,
        "app.toggle_lock",
        Some("lucide:lock"),
    ),
    (
        "side_mouse",
        words::MOUSE,
        "app.toggle_mouse_guard",
        Some("lucide:mouse-pointer-ban"),
    ),
    ("side_quit", words::QUIT, "app.quit", None),
];

/// A page of the profile that a key of the template opens as a folder.
struct Folder<'a> {
    /// Its UUID, in lower case.
    uuid: String,
    /// Its name: the first line of the title of the first key that opens
    /// it, or `Folder <N>` in each language.
    name: TextYaml,
    page: &'a SdPage,
}

/// What a key does, once translated.
enum Does {
    Keys(String),
    Action(String),
    Steps(Vec<StepYaml>),
    /// `app.go_to_page` to the page of `Pages.Pages` at this place, from 0,
    /// whose id is known once every page is split.
    GoTo(usize),
}

/// A key translated, in the cell it has in the profile.
struct Key {
    row: u8,
    col: u8,
    label: String,
    does: Does,
    /// Its faces, for a button of two states.
    show: Option<ShowYaml>,
    /// The image of its first state, and of its second for a button of two
    /// states, checked; each is written once the key's id is known.
    image: Option<Picture>,
    on_image: Option<Picture>,
    /// Whether its first state hides its title.
    title_hidden: bool,
    /// The colour of its title, `#rrggbb`, when it is not white.
    text_color: Option<String>,
    /// The action, for a note about its image.
    action: Option<Box<SdAction>>,
}

/// An image of a key that a button can have: its extension, in lower
/// case and `jpg` for `jpeg`, and its bytes.
struct Picture {
    extension: String,
    bytes: Vec<u8>,
}

/// The images of the template, as they are written into it: in order, each
/// file once, within the template's limits. Images of the same bytes are one
/// file, named after its first use, and the limits count the files. `notes`
/// has one for each image left out by them.
#[derive(Default)]
struct ImageSet {
    files: Vec<(String, Vec<u8>)>,
    /// The path of each file written, by its bytes.
    paths: BTreeMap<Vec<u8>, String>,
    bytes: u64,
    notes: Vec<Note>,
}

impl ImageSet {
    /// The path of the file of `picture`'s bytes, when one is already
    /// written; otherwise `picture` as the file `images/<id>.<extension>`,
    /// and its path; none, with a note about `key` on the page `page`, when
    /// the template would pass its limits with it.
    fn add(&mut self, picture: Picture, id: &str, page: &str, key: &Key) -> Option<String> {
        if let Some(path) = self.paths.get(&picture.bytes) {
            return Some(path.clone());
        }
        let size = u64::try_from(picture.bytes.len()).unwrap_or(u64::MAX);
        let total = self.bytes.saturating_add(size);
        if self.files.len() + 1 > MAX_TEMPLATE_IMAGES || total > MAX_TEMPLATE_IMAGE_BYTES {
            self.notes.push(Note {
                kind: NoteReason::ImageLimit.kind(),
                page: page.to_string(),
                position: Some((key.row, key.col)),
                title: key.label.clone(),
                reason: NoteReason::ImageLimit,
                action: key.action.as_deref().cloned(),
            });
            return None;
        }
        let path = format!("images/{id}.{}", picture.extension);
        self.bytes = total;
        self.paths.insert(picture.bytes.clone(), path.clone());
        self.files.push((path.clone(), picture.bytes));
        Some(path)
    }
}

/// Which pages of `Pages.Pages`, and which folders, by their place, the
/// template has: those with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    pages: Vec<bool>,
    folders: Vec<bool>,
}

/// What a key needs to know to be translated: the system of the profile,
/// the pages and folders it can go to, and the user's launchers.
struct Context<'a> {
    os: SdOs,
    kept: &'a Kept,
    /// The place of each folder, by its UUID.
    folders: &'a BTreeMap<String, usize>,
    launchers: &'a [LauncherEntry],
}

/// Every page and folder translated, the notes of what was left out or
/// changed in them, and the launchers their keys need.
struct Translated {
    pages: Vec<Vec<Key>>,
    folders: Vec<Vec<Key>>,
    notes: Vec<Note>,
    launchers: Vec<ProposedLauncher>,
}

/// The launchers the keys of a template open: the user's own, `current`,
/// when they have one for a key's target, and those it proposes, in the
/// order of the keys, for the rest.
struct LauncherSet<'a> {
    current: &'a [LauncherEntry],
    proposed: Vec<ProposedLauncher>,
}

impl LauncherSet<'_> {
    /// The name of the launcher that opens `target`: one of the user's with
    /// the same target, the one already proposed for it, or a new one,
    /// proposed. A link is the same only as it is written; a program, in
    /// any case. A new name is made from the target and, if the user or
    /// another proposed launcher has it, followed by `-2`, `-3`…
    fn name_for(&mut self, target: &str, kind: LaunchKind) -> String {
        let same = |other: &str| match kind {
            LaunchKind::Link => other == target,
            LaunchKind::Program => other.eq_ignore_ascii_case(target),
        };
        let mine = self
            .current
            .iter()
            .find(|entry| match (&entry.target, kind) {
                (LaunchTarget::Link(other), LaunchKind::Link)
                | (LaunchTarget::Program(other), LaunchKind::Program) => same(other),
                _ => false,
            });
        if let Some(entry) = mine {
            return entry.name.to_string();
        }
        if let Some(launcher) = self
            .proposed
            .iter()
            .find(|launcher| launcher.kind == kind && same(&launcher.target))
        {
            return launcher.name.clone();
        }
        let base = launcher_name(target, kind);
        let taken = |name: &str| {
            self.current.iter().any(|entry| entry.name.as_str() == name)
                || self.proposed.iter().any(|launcher| launcher.name == name)
        };
        let name = std::iter::once(base.clone())
            .chain((2u32..).map(|n| {
                let suffix = format!("-{n}");
                let room = LauncherName::MAX_LEN - suffix.len();
                format!("{}{suffix}", base.chars().take(room).collect::<String>())
            }))
            .find(|name| !taken(name))
            .expect("a free name");
        self.proposed.push(ProposedLauncher {
            name: name.clone(),
            target: target.to_string(),
            kind,
        });
        name
    }
}

/// The name a launcher of `target` takes: a link's host without `www.`,
/// its dots as `-`, or a program's file name without its extension; in
/// lower case, anything but `a-z`, `0-9`, `_` and `-` as `-`, from its first
/// letter or digit, at most 30 characters, and `launcher` when nothing is
/// left.
fn launcher_name(target: &str, kind: LaunchKind) -> String {
    let raw = match kind {
        LaunchKind::Link => {
            let rest = target.split_once("://").map_or(target, |(_, rest)| rest);
            let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
            let host = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            let host = host.split(':').next().unwrap_or_default().to_lowercase();
            host.strip_prefix("www.").unwrap_or(&host).replace('.', "-")
        }
        LaunchKind::Program => {
            let file = target.rsplit(['\\', '/']).next().unwrap_or_default();
            file.rsplit_once('.')
                .map_or(file, |(stem, _)| stem)
                .to_lowercase()
        }
    };
    let name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .skip_while(|c| !c.is_ascii_alphanumeric())
        .take(MAX_LAUNCHER_CHARS)
        .collect();
    if name.is_empty() {
        LAUNCHER.into()
    } else {
        name
    }
}

/// What the key of `action` opens, as a launcher's target and its kind: a
/// website's `http` or `https` link, or a program on a Windows drive
/// (`C:\…`), the path of `system.open` without its literal quotes or the
/// `exec` of `system.openapp`. Anything else, or an application opened with
/// arguments, is what it opens, for the note of why it is left out.
fn launch_target(action: &SdAction) -> Result<(String, LaunchKind), String> {
    let settings = action.settings.as_ref();
    let text = |key: &str| {
        settings
            .and_then(|settings| settings.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
    };
    let program = |path: &str| {
        let bytes = path.as_bytes();
        let on_a_drive = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\';
        if on_a_drive {
            Ok((path.to_string(), LaunchKind::Program))
        } else {
            Err(path.to_string())
        }
    };
    match action.uuid() {
        WEBSITE => {
            let link = text("path");
            let lower = link.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                Ok((link.to_string(), LaunchKind::Link))
            } else {
                Err(link.to_string())
            }
        }
        OPEN => program(unquoted(text("path"))),
        _ => {
            let exec = unquoted(text("exec"));
            let args = match settings.and_then(|settings| settings.get("args")) {
                Some(Value::String(args)) => args.trim().to_string(),
                Some(Value::Array(args)) => args
                    .iter()
                    .map(|arg| arg.as_str().map_or_else(|| arg.to_string(), str::to_string))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => String::new(),
            };
            if args.is_empty() {
                program(exec)
            } else {
                Err(format!("{exec} {args}"))
            }
        }
    }
}

/// `text` without the double quotes around it, if it has them.
fn unquoted(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .unwrap_or(text)
}

/// `profile` as a template for a panel that takes `options.max_rows` by
/// `options.max_cols` keys, or why it has nothing to import.
pub fn translate(
    profile: &SdProfile,
    options: &ImportOptions,
) -> Result<Translation, ProfileError> {
    let name = if profile.name.is_empty() {
        STREAM_DECK
    } else {
        profile.name.as_str()
    };
    let folders = number_folders(profile);
    let places: BTreeMap<String, usize> = folders
        .iter()
        .enumerate()
        .map(|(place, folder)| (folder.uuid.clone(), place))
        .collect();

    // A key that goes to a page or a folder the template does not have is
    // left out, which can leave its own page with nothing: translate again
    // until what the template has stays the same. Each round only leaves
    // more out, so it ends.
    let mut kept = Kept {
        pages: vec![true; profile.pages.len()],
        folders: vec![true; folders.len()],
    };
    let translated = loop {
        let context = Context {
            os: profile.os,
            kept: &kept,
            folders: &places,
            launchers: &options.launchers,
        };
        let translated = translate_all(profile, &folders, &context);
        let now = Kept {
            pages: translated
                .pages
                .iter()
                .map(|keys| !keys.is_empty())
                .collect(),
            folders: translated
                .folders
                .iter()
                .map(|keys| !keys.is_empty())
                .collect(),
        };
        if now == kept {
            break translated;
        }
        kept = now;
    };
    let Translated {
        pages: page_keys,
        folders: folder_keys,
        mut notes,
        launchers,
    } = translated;

    if let Some(default) = &profile.default_page {
        if has_actions(default) {
            notes.push(page_note(
                "profile",
                &default.name,
                NoteReason::DefaultPageIgnored,
            ));
        }
    }
    for page in &profile.other_pages {
        if !places.contains_key(&page.uuid) {
            notes.push(page_note("profile", &page.name, NoteReason::OrphanFolder));
        }
    }

    let cut = Cut {
        rows: options.max_rows.max(1),
        cols: options.max_cols.max(1),
    };
    let page_parts: Vec<Vec<Part>> = page_keys
        .into_iter()
        .zip(1..)
        .map(|(keys, n)| cut.split(&format!("page_{n}"), keys))
        .collect();
    let folder_parts: Vec<Vec<Part>> = folder_keys
        .into_iter()
        .zip(1..)
        .map(|(keys, n)| cut.split(&format!("folder_{n}_p1"), keys))
        .collect();
    if page_parts.iter().all(Vec::is_empty) {
        // No template, so the notes keep the ids of their pages before
        // any is split, and the report is all there is.
        return Err(ProfileError::NothingToImport {
            report: ReportOnly {
                profile: name.into(),
                folder_name: folder_name(&profile.name),
                report_json: report_json(name, &profile.version, &notes),
                notes,
            },
        });
    }
    for note in &mut notes {
        let parts = page_parts
            .iter()
            .chain(&folder_parts)
            .find(|parts| parts.first().is_some_and(|part| part.of_page == note.page));
        if let (Some(parts), Some((row, col))) = (parts, note.position) {
            if let Some((id, row, col)) = cut.place(parts, row, col) {
                note.page = id;
                note.position = Some((row, col));
            }
        }
    }
    let first_parts: Vec<Option<String>> = page_parts
        .iter()
        .map(|parts| parts.first().map(|part| part.id.clone()))
        .collect();
    // The images go in the order of the template: its pages, then its
    // folders, so the ones past its limits are the last.
    let mut images = ImageSet::default();
    let mut pages_yaml = |parts: Vec<Vec<Part>>| -> Vec<PageYaml> {
        parts
            .into_iter()
            .flatten()
            .map(|part| part.into_yaml(&first_parts, &mut images))
            .collect()
    };
    let root_pages = pages_yaml(page_parts);
    let folders_yaml: Vec<FolderYaml> = folders
        .iter()
        .zip(folder_parts)
        .zip(1..)
        .filter(|((_, parts), _)| !parts.is_empty())
        .map(|((folder, parts), n)| FolderYaml {
            id: format!("folder_{n}"),
            name: folder.name.clone(),
            after_press: "stay".into(),
            pages: pages_yaml(vec![parts]),
        })
        .collect();
    notes.append(&mut images.notes);

    let (rows, cols) = profile_grid(profile);
    let template = TemplateYaml {
        schema_version: "1".into(),
        metadata: MetadataYaml {
            game: name.into(),
            version: "1".into(),
            author: STREAM_DECK.into(),
            imported_from: ImportedFromYaml {
                app: "streamdeck".into(),
                format: profile.version.clone(),
                profile: name.into(),
            },
        },
        grid: GridYaml {
            rows: rows.min(cut.rows),
            cols: cols.min(cut.cols),
        },
        pages: root_pages,
        sidebar: SidebarYaml {
            default_side: "right".into(),
            components: SIDEBAR
                .iter()
                .zip(0u8..)
                .map(|(&(id, label, action, icon), row)| ButtonYaml {
                    id: id.into(),
                    position: PositionYaml { row, col: 0 },
                    label: words::text(label),
                    keys: None,
                    action: Some(action.into()),
                    steps: None,
                    icon: icon.map(str::to_string),
                    image: None,
                    hide_label: icon.map(|_| true),
                    style: None,
                    show: None,
                })
                .collect(),
        },
        folders: folders_yaml,
    };
    let all_pages = template
        .pages
        .iter()
        .chain(template.folders.iter().flat_map(|folder| &folder.pages));
    let (pages, buttons) = all_pages.fold((0usize, 0usize), |(pages, buttons), page| {
        (pages + 1, buttons + page.components.len())
    });
    Ok(Translation {
        folder_name: folder_name(&profile.name),
        yaml: to_yaml(&template),
        images: images.files,
        report_json: report_json(name, &profile.version, &notes),
        notes,
        launchers,
        pages: u32::try_from(pages).unwrap_or(u32::MAX),
        buttons: u32::try_from(buttons).unwrap_or(u32::MAX),
    })
}

/// The folders of `profile`: each page a key of the template opens,
/// breadth first. First those the pages of `Pages.Pages` open, in their
/// order and, on each page, by row and then by column; then those these
/// folders open, the same way, and so on.
fn number_folders(profile: &SdProfile) -> Vec<Folder<'_>> {
    let mut folders = Vec::new();
    for page in &profile.pages {
        open_from(profile, page, &mut folders);
    }
    let mut next = 0;
    while let Some(page) = folders.get(next).map(|folder: &Folder<'_>| folder.page) {
        open_from(profile, page, &mut folders);
        next += 1;
    }
    folders
}

/// Adds to `folders` each page of `profile` that a key of `page` opens and
/// that is not in them yet, by row and then by column.
fn open_from<'a>(profile: &'a SdProfile, page: &SdPage, folders: &mut Vec<Folder<'a>>) {
    for placed in keys_of(page) {
        let Some(uuid) = folder_opened(&placed.action) else {
            continue;
        };
        if folders.iter().any(|folder| folder.uuid == uuid) {
            continue;
        }
        let Some(opened) = profile.other_pages.iter().find(|page| page.uuid == uuid) else {
            continue;
        };
        let number = folders.len() + 1;
        folders.push(Folder {
            uuid,
            name: folder_name_of(&placed.action)
                .map_or_else(|| words::folder(number), TextYaml::from),
            page: opened,
        });
    }
}

/// The keys of `page`, by row and then by column.
fn keys_of(page: &SdPage) -> impl Iterator<Item = &SdPlaced> {
    page.controllers
        .iter()
        .filter(|controller| controller.kind == KEYPAD)
        .flat_map(|controller| &controller.actions)
}

/// The UUID, in lower case, of the folder `action` opens, if it opens one.
fn folder_opened(action: &SdAction) -> Option<String> {
    if action.uuid() != OPEN_FOLDER {
        return None;
    }
    action
        .settings
        .as_ref()?
        .get("ProfileUUID")?
        .as_str()
        .map(str::to_lowercase)
}

/// A folder's name from the key that opens it: the first line of its
/// title with text, at most 24 characters.
fn folder_name_of(action: &SdAction) -> Option<String> {
    let title = action.first_state()?.title.as_deref()?;
    let line = title.lines().map(str::trim).find(|line| !line.is_empty())?;
    let name: String = line.chars().take(MAX_FOLDER_NAME_CHARS).collect();
    Some(name.trim_end().to_string())
}

/// The pages of `Pages.Pages` and the folders of `folders`, each as its
/// keys, with the notes of each in that order.
fn translate_all(profile: &SdProfile, folders: &[Folder<'_>], context: &Context<'_>) -> Translated {
    let mut notes = Vec::new();
    let mut launchers = LauncherSet {
        current: context.launchers,
        proposed: Vec::new(),
    };
    let mut deck = |id: String, page: &SdPage, notes: &mut Vec<Note>| {
        let keys = translate_page(&id, page, context, &mut launchers, notes);
        if keys.is_empty() {
            notes.push(page_note(&id, &page.name, NoteReason::EmptyPage));
        }
        keys
    };
    let pages = profile
        .pages
        .iter()
        .zip(1..)
        .map(|(page, n)| deck(format!("page_{n}"), page, &mut notes))
        .collect();
    let folders = folders
        .iter()
        .zip(1..)
        .map(|(folder, n)| deck(format!("folder_{n}_p1"), folder.page, &mut notes))
        .collect();
    Translated {
        pages,
        folders,
        notes,
        launchers: launchers.proposed,
    }
}

/// The keys of `page`, whose id is `id`, with a note in `notes` for each
/// key left out or changed, and one for each controller of dials or of a
/// touch strip that has actions.
fn translate_page(
    id: &str,
    page: &SdPage,
    context: &Context<'_>,
    launchers: &mut LauncherSet<'_>,
    notes: &mut Vec<Note>,
) -> Vec<Key> {
    let mut keys = Vec::new();
    for controller in &page.controllers {
        if controller.kind != KEYPAD {
            if !controller.actions.is_empty() {
                notes.push(page_note(id, &controller.kind, NoteReason::Dial));
            }
            continue;
        }
        for placed in &controller.actions {
            match translate_key(id, placed, context, launchers, &page.images) {
                Ok((key, changes)) => {
                    keys.push(key);
                    notes.extend(changes);
                }
                Err(lost) => notes.push(*lost),
            }
        }
    }
    keys
}

/// The key `placed` of the page `page`, with the images of its states from
/// `images` and the look of its title, and the notes of what changed in
/// it; or the note of why it is left out.
fn translate_key(
    page: &str,
    placed: &SdPlaced,
    context: &Context<'_>,
    launchers: &mut LauncherSet<'_>,
    images: &BTreeMap<String, Vec<u8>>,
) -> Result<(Key, Vec<Note>), Box<Note>> {
    let (mut key, mut changes) = translate_action(page, placed, context, launchers)?;
    let action = &placed.action;
    let states = action.states.as_deref().unwrap_or_default();
    let first = states.first();
    let mut picture_of = |state: Option<&SdState>| {
        picture(state, images).unwrap_or_else(|why| {
            let reason = NoteReason::ImageRejected { why };
            changes.push(Note {
                kind: reason.kind(),
                page: page.to_string(),
                position: Some((placed.row, placed.col)),
                title: key.label.clone(),
                reason,
                action: Some(action.clone()),
            });
            None
        })
    };
    let image = picture_of(first);
    let on_image = if key.show.is_some() {
        picture_of(states.get(1))
    } else {
        None
    };
    key.image = image;
    key.on_image = on_image;
    key.title_hidden = first.and_then(|state| state.show_title) == Some(false);
    key.text_color = first.and_then(|state| text_color(state.title_color.as_deref()?));
    if key.image.is_some() || key.on_image.is_some() {
        key.action = Some(Box::new(action.clone()));
    }
    Ok((key, changes))
}

/// The image `state` uses, from `images`, if a button can have it: none
/// when it uses none, or why it cannot.
fn picture(
    state: Option<&SdState>,
    images: &BTreeMap<String, Vec<u8>>,
) -> Result<Option<Picture>, ImageRejection> {
    let Some(source) = state
        .and_then(|state| state.image.as_deref())
        .filter(|image| !image.is_empty())
    else {
        return Ok(None);
    };
    let named = source.to_string();
    let not_a_format = || ImageRejection::UnknownFormat {
        path: named.clone(),
    };
    let extension = source
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .ok_or_else(not_a_format)?;
    let extension = if extension == "jpeg" {
        "jpg".to_string()
    } else {
        extension
    };
    let path =
        ImagePath::parse(&format!("images/image.{extension}")).map_err(|_| not_a_format())?;
    let bytes = images
        .get(source)
        .ok_or_else(|| ImageRejection::NotInTheProfile {
            path: named.clone(),
        })?;
    let facts = describe(bytes).map_err(|error| {
        ImageRejection::Rule(match error {
            ImageError::NotAnImage => InvalidCode::ImageFormatMismatch {
                path: named.clone(),
                kind: path.kind(),
            },
            ImageError::Malformed(reason) => InvalidCode::ImageNotSupported {
                path: named.clone(),
                reason,
            },
        })
    })?;
    ImagePolicy::check(&path, &facts, ImageUse::ButtonImage).map_err(|problem| {
        ImageRejection::Rule(match problem {
            ImageProblem::FormatMismatch { expected } => InvalidCode::ImageFormatMismatch {
                path: named.clone(),
                kind: expected,
            },
            ImageProblem::TooLarge { measured, limit } => InvalidCode::ImageTooLarge {
                path: named.clone(),
                use_: ImageUse::ButtonImage,
                measured,
                limit,
            },
        })
    })?;
    Ok(Some(Picture {
        extension,
        bytes: bytes.clone(),
    }))
}

/// A title's colour as a button's text colour, `#rrggbb` in lower case:
/// none for white, which is the theme's, or for anything but `#rgb` or
/// `#rrggbb`.
fn text_color(raw: &str) -> Option<String> {
    let digits = raw.strip_prefix('#')?;
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = digits.to_ascii_lowercase();
    let color = match digits.len() {
        3 => format!(
            "#{}",
            digits.chars().flat_map(|c| [c, c]).collect::<String>()
        ),
        6 => format!("#{digits}"),
        _ => return None,
    };
    (color != WHITE).then_some(color)
}

/// The key `placed` of the page `page` as what it does, and the notes of
/// what changed in it; or the note of why it is left out. A key that opens
/// something takes its launcher's name from `launchers`.
fn translate_action(
    page: &str,
    placed: &SdPlaced,
    context: &Context<'_>,
    launchers: &mut LauncherSet<'_>,
) -> Result<(Key, Vec<Note>), Box<Note>> {
    let action = &placed.action;
    let uuid = action.uuid();
    let note = |title: &str, reason: NoteReason| Note {
        kind: reason.kind(),
        page: page.to_string(),
        position: Some((placed.row, placed.col)),
        title: title.to_string(),
        reason,
        action: Some(action.clone()),
    };
    let titled = title_of(action);
    let shown = titled.clone().unwrap_or_else(|| action.name().to_string());
    let key = |label: String, does: Does| Key {
        row: placed.row,
        col: placed.col,
        label,
        does,
        show: None,
        image: None,
        on_image: None,
        title_hidden: false,
        text_color: None,
        action: None,
    };
    let panel = |does: &str| Ok((key(shown.clone(), Does::Action(does.into())), Vec::new()));
    match uuid {
        HOTKEY | HOTKEY_SWITCH => {}
        MULTI_ACTION => {
            return match multi_action_steps(action, context.os) {
                Ok((steps, changed)) => {
                    let changes = changed
                        .into_iter()
                        .map(|reason| note(&shown, reason))
                        .collect();
                    Ok((key(shown.clone(), Does::Steps(steps)), changes))
                }
                Err(why) => Err(Box::new(note(&shown, NoteReason::StepsDontFit { why }))),
            };
        }
        WEBSITE | OPEN | OPEN_APP => {
            return match launch_target(action) {
                Ok((target, kind)) => {
                    panel(&format!("app.launch:{}", launchers.name_for(&target, kind)))
                }
                Err(target) => Err(Box::new(note(
                    &shown,
                    NoteReason::NotAWindowsTarget { target },
                ))),
            };
        }
        BACK_TO_PARENT => return panel("app.back"),
        NEXT_PAGE => return panel("app.next_page"),
        PREVIOUS_PAGE => return panel("app.prev_page"),
        GO_TO_PAGE => {
            let index = page_index(action);
            let place = usize::try_from(index).ok().and_then(|n| n.checked_sub(1));
            return match place.filter(|&place| context.kept.pages.get(place) == Some(&true)) {
                Some(place) => Ok((key(shown.clone(), Does::GoTo(place)), Vec::new())),
                None => Err(Box::new(note(&shown, NoteReason::GoToMissing { index }))),
            };
        }
        OPEN_FOLDER => {
            let place = folder_opened(action).and_then(|uuid| context.folders.get(&uuid).copied());
            return match place {
                Some(place) if context.kept.folders[place] => {
                    panel(&format!("app.open_folder:folder_{}", place + 1))
                }
                // The folder's page has nothing to import.
                Some(_) => Err(Box::new(note(&shown, NoteReason::EmptyPage))),
                None => Err(Box::new(note(
                    &shown,
                    NoteReason::Unsupported {
                        action: uuid.to_string(),
                    },
                ))),
            };
        }
        _ => {
            let reason = if uuid.is_empty() || uuid.starts_with(BUILT_IN) {
                NoteReason::Unsupported {
                    action: uuid.to_string(),
                }
            } else {
                NoteReason::Plugin {
                    plugin: plugin_name(action),
                    action: uuid.to_string(),
                }
            };
            return Err(Box::new(note(&shown, reason)));
        }
    }
    let slots = action.hotkeys();
    let first = slots.first().copied().unwrap_or_default();
    let chord = hotkey_keys(&first, context.os).map_err(|UnknownKey { qt, vk }| {
        Box::new(note(&shown, NoteReason::UnknownKey { qt, vk }))
    })?;
    let label = titled.unwrap_or_else(|| chord.keys.clone());
    let mut changes = Vec::new();
    // A shortcut of two states presses its second slot in its second state.
    let switch = uuid == HOTKEY_SWITCH;
    if switch {
        let second = slots.get(1).copied().unwrap_or_default();
        let second = hotkey_keys(&second, context.os).map(|chord| chord.keys);
        if second.as_deref() != Ok(chord.keys.as_str()) {
            changes.push(note(&label, NoteReason::ToggleSecondKey));
        }
    }
    let extra = if switch { 2 } else { 1 };
    if slots.iter().skip(extra).any(|slot| !slot.is_empty()) {
        changes.push(note(&label, NoteReason::ExtraHotkeys));
    }
    if let Some(original) = chord.cmd_became_ctrl {
        changes.push(note(&label, NoteReason::CmdBecameCtrl { original }));
    }
    let show = switch.then(|| {
        let face = |state: usize, value: &str| FaceYaml {
            value: value.into(),
            image: None,
            label: action
                .states
                .as_ref()
                .and_then(|states| states.get(state))
                .and_then(state_title)
                .unwrap_or_else(|| chord.keys.clone()),
        };
        ShowYaml {
            source: "self.toggle".into(),
            states: vec![face(0, "off"), face(1, "on")],
        }
    });
    let mut button = key(label, Does::Keys(chord.keys.clone()));
    button.show = show;
    Ok((button, changes))
}

/// The `steps` of the multi action `action` of a profile made on `os`, and
/// what changed in its shortcuts; or why it does not fit in a button's
/// `steps`. Only shortcuts and waits are steps, and the waits
/// at its end, which do nothing, are left out; the rest is the panel's
/// own rules: `Sequence::new` and `Sequence::min_duration`.
fn multi_action_steps(
    action: &SdAction,
    os: SdOs,
) -> Result<(Vec<StepYaml>, Vec<NoteReason>), StepsProblem> {
    let children = action
        .children
        .as_ref()
        .and_then(|groups| groups.get(0))
        .and_then(|group| group.get("Actions"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut written = Vec::new();
    let mut steps = Vec::new();
    let mut changes = Vec::new();
    for child in children {
        let child = SdAction::deserialize(child).map_err(|_| StepsProblem::UnreadableAction)?;
        match child.uuid() {
            HOTKEY => {
                let slots = child.hotkeys();
                let first = slots.first().copied().unwrap_or_default();
                let chord = hotkey_keys(&first, os)
                    .map_err(|UnknownKey { qt, vk }| StepsProblem::UnknownKey { qt, vk })?;
                if slots.iter().skip(1).any(|slot| !slot.is_empty()) {
                    changes.push(NoteReason::ExtraHotkeys);
                }
                if let Some(original) = chord.cmd_became_ctrl {
                    changes.push(NoteReason::CmdBecameCtrl { original });
                }
                let parsed = parse_chord(&chord.keys).map_err(StepsProblem::NotSendable)?;
                steps.push(Step::Keys {
                    keys: KeyMacro::new(vec![parsed]).expect("one chord is a macro"),
                    hold: Duration::ZERO,
                });
                written.push(StepYaml::Keys { keys: chord.keys });
            }
            DELAY => {
                let ms = child
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.get("delay"))
                    .and_then(Value::as_u64)
                    .ok_or(StepsProblem::UnreadableWait)?;
                steps.push(Step::Wait(Duration::from_millis(ms)));
                written.push(StepYaml::Wait { wait_ms: ms });
            }
            other => {
                return Err(StepsProblem::OtherAction {
                    action: other.to_string(),
                })
            }
        }
    }
    while matches!(written.last(), Some(StepYaml::Wait { .. })) {
        written.pop();
        steps.pop();
    }
    if steps.is_empty() {
        return Err(StepsProblem::NoKeys);
    }
    let sequence = Sequence::new(steps).map_err(StepsProblem::Rule)?;
    let took = sequence.min_duration();
    if took > limits::MAX_PLAN {
        let ms = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        return Err(StepsProblem::Rule(InvalidCode::SequenceTooSlow {
            ms: ms(took),
            max: ms(limits::MAX_PLAN),
        }));
    }
    Ok((written, changes))
}

/// The page a `page.goto` goes to, `Settings.PageIndex`, from 1; 0 when it
/// has none, or one below 0.
fn page_index(action: &SdAction) -> u32 {
    action
        .settings
        .as_ref()
        .and_then(|settings| settings.get("PageIndex"))
        .and_then(Value::as_i64)
        .map_or(0, |index| u32::try_from(index.max(0)).unwrap_or(u32::MAX))
}

/// How a page is cut to fit the panel: bands of `rows` rows from the top
/// and, in each band, blocks of `cols` columns from the left.
#[derive(Debug, Clone, Copy)]
struct Cut {
    rows: u8,
    cols: u8,
}

/// One part of a page cut to fit the panel, with its keys in its own cells.
struct Part {
    /// The id of the page it is a part of.
    of_page: String,
    /// Its own id: the page's when the page is in one part, and the page's
    /// with `a`, `b`, `c`… when it is in more.
    id: String,
    /// Its band and its block.
    band: u8,
    block: u8,
    keys: Vec<Key>,
}

impl Cut {
    /// The band and the block of the cell at `row`, `col`.
    fn part_of(self, row: u8, col: u8) -> (u8, u8) {
        (row / self.rows, col / self.cols)
    }

    /// The parts of the page `id` with `keys`, in order: by band from the
    /// top, and in each band by block from the left. A part with no key is
    /// not there.
    fn split(self, id: &str, keys: Vec<Key>) -> Vec<Part> {
        let mut parts: BTreeMap<(u8, u8), Vec<Key>> = BTreeMap::new();
        for mut key in keys {
            let part = self.part_of(key.row, key.col);
            key.row %= self.rows;
            key.col %= self.cols;
            parts.entry(part).or_default().push(key);
        }
        let several = parts.len() > 1;
        parts
            .into_iter()
            .enumerate()
            .map(|(index, ((band, block), mut keys))| {
                keys.sort_by_key(|key| (key.row, key.col));
                Part {
                    of_page: id.to_string(),
                    id: if several {
                        format!("{id}{}", part_suffix(index))
                    } else {
                        id.to_string()
                    },
                    band,
                    block,
                    keys,
                }
            })
            .collect()
    }

    /// The part of `parts` the cell at `row`, `col` of their page falls in,
    /// and the cell in it; none when that part is not there.
    fn place(self, parts: &[Part], row: u8, col: u8) -> Option<(String, u8, u8)> {
        let (band, block) = self.part_of(row, col);
        parts
            .iter()
            .find(|part| (part.band, part.block) == (band, block))
            .map(|part| (part.id.clone(), row % self.rows, col % self.cols))
    }
}

/// The suffix of the part at `index`, from 0: `a` to `z`, then `aa`, `ab`…
fn part_suffix(index: usize) -> String {
    let mut suffix = Vec::new();
    let mut n = index + 1;
    while n > 0 {
        n -= 1;
        suffix.push(b'a' + u8::try_from(n % 26).expect("below 26"));
        n /= 26;
    }
    suffix.reverse();
    String::from_utf8(suffix).expect("ASCII")
}

impl Part {
    /// The part as a page, its `app.go_to_page` keys going to the first
    /// part of their page, as `first_parts` gives it, and their images
    /// added to `images`.
    fn into_yaml(self, first_parts: &[Option<String>], images: &mut ImageSet) -> PageYaml {
        let id = self.id;
        let components =
            self.keys
                .into_iter()
                .map(|mut key| {
                    let button = format!("{id}_r{}_c{}", key.row, key.col);
                    let image = key
                        .image
                        .take()
                        .and_then(|picture| images.add(picture, &button, &id, &key));
                    let on_image = key.on_image.take().and_then(|picture| {
                        images.add(picture, &format!("{button}_on"), &id, &key)
                    });
                    if let Some(show) = &mut key.show {
                        for face in &mut show.states {
                            face.image = match face.value.as_str() {
                                "on" => on_image.clone(),
                                _ => image.clone(),
                            };
                        }
                    }
                    let hide_label = (key.title_hidden && image.is_some()).then_some(true);
                    let style = key
                        .text_color
                        .take()
                        .map(|color| BTreeMap::from([(TEXT_COLOR.to_string(), color)]));
                    let (keys, action, steps) = match key.does {
                        Does::Keys(keys) => (Some(keys), None, None),
                        Does::Action(action) => (None, Some(action), None),
                        Does::Steps(steps) => (None, None, Some(steps)),
                        Does::GoTo(place) => {
                            let target = first_parts[place]
                                .as_deref()
                                .expect("a page the template keeps has a part");
                            (None, Some(format!("app.go_to_page:{target}")), None)
                        }
                    };
                    ButtonYaml {
                        id: button,
                        position: PositionYaml {
                            row: key.row,
                            col: key.col,
                        },
                        label: key.label.into(),
                        keys,
                        action,
                        steps,
                        icon: None,
                        image,
                        hide_label,
                        style,
                        show: key.show,
                    }
                })
                .collect();
        PageYaml { id, components }
    }
}

/// A note about a whole page, or a part of it, that has no cell.
fn page_note(page: &str, title: &str, reason: NoteReason) -> Note {
    Note {
        kind: reason.kind(),
        page: page.to_string(),
        position: None,
        title: title.to_string(),
        reason,
        action: None,
    }
}

/// The title of the action's first state, its lines and runs of spaces
/// each one space: `"Screen\n\n\n\nShot"` is `"Screen Shot"`. `None` when
/// it has none, or only spaces.
fn title_of(action: &SdAction) -> Option<String> {
    state_title(action.first_state()?)
}

/// The title of `state` on one line, as [`title_of`] writes it.
fn state_title(state: &SdState) -> Option<String> {
    let title = state.title.as_deref()?;
    let joined = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!joined.is_empty()).then_some(joined)
}

/// The plugin an action belongs to: its name, or its UUID, or what the
/// action's UUID starts with.
fn plugin_name(action: &SdAction) -> String {
    let field = |key: &str| {
        action
            .plugin
            .as_ref()
            .and_then(|plugin| plugin.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    field("Name").or_else(|| field("UUID")).unwrap_or_else(|| {
        let uuid = action.uuid();
        uuid.rsplit_once('.')
            .map_or(uuid, |(plugin, _)| plugin)
            .to_string()
    })
}

/// Whether any controller of `page` has an action.
fn has_actions(page: &SdPage) -> bool {
    page.controllers.iter().any(|c| !c.actions.is_empty())
}

/// The keys of the profile's device, rows by columns: by its model, or the
/// last row and column its pages use.
fn profile_grid(profile: &SdProfile) -> (u8, u8) {
    match profile.device_model.as_str() {
        "20GAA9901" | "20GAA9902" | "20GBA9901" | "20GBL9901" => (3, 5),
        "20GAI9901" | "20GAI9902" => (2, 3),
        "20GAT9901" | "20GAT9902" => (4, 8),
        "20GBJ9901" | "20GBD9901" => (2, 4),
        "20GBX9901" => (4, 9),
        "VSD2/WiFi" | "VSD/WiFi" => (8, 8),
        _ => {
            let cells = profile
                .pages
                .iter()
                .chain(&profile.other_pages)
                .flat_map(|page| &page.controllers)
                .filter(|controller| controller.kind == KEYPAD)
                .flat_map(|controller| &controller.actions);
            cells.fold((1, 1), |(rows, cols), placed| {
                (
                    rows.max(placed.row.saturating_add(1)),
                    cols.max(placed.col.saturating_add(1)),
                )
            })
        }
    }
}

/// The template folder's name for a profile named `name`: only
/// `A-Z a-z 0-9 . _ -` and spaces, from its first letter or digit, at most
/// 56 characters; `Stream Deck` when nothing is left.
pub(crate) fn folder_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .skip_while(|c| !c.is_ascii_alphanumeric())
        .take(MAX_FOLDER_CHARS)
        .collect();
    if kept.is_empty() {
        STREAM_DECK.into()
    } else {
        kept
    }
}

/// `import-report.json`: the profile, its format and every note, with its
/// action as the profile wrote it, and its `Actions` when it has them.
fn report_json(profile: &str, version: &str, notes: &[Note]) -> String {
    let notes: Vec<Value> = notes
        .iter()
        .map(|note| {
            json!({
                "kind": note.kind.as_str(),
                "page": note.page,
                "position": note.position.map(|(row, col)| format!("{row},{col}")),
                "title": note.title,
                "reason": note.reason.to_string(),
                "action": note.action.as_ref().map(|action| {
                    let mut written = json!({
                        "UUID": action.uuid,
                        "Name": action.name,
                        "Plugin": action.plugin,
                        "Settings": action.settings,
                    });
                    // The actions of a multi action, only when it has them.
                    if let Some(children) = &action.children {
                        written["Actions"] = children.clone();
                    }
                    written
                }),
            })
        })
        .collect();
    let report = json!({ "profile": profile, "version": version, "notes": notes });
    let mut text = serde_json::to_string_pretty(&report).expect("a report is JSON");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launchers::LauncherEntry;
    use crate::streamdeck::read_profile;
    use crate::streamdeck::testing::{
        action, back_to_parent, delay, folder_uuid, go_to_page, hotkey, hotkey_on_windows,
        hotkey_slots, hotkey_switch, multi_action, next_page, open_folder, previous_page, titled,
        with_image, with_plugin, with_settings, with_state, with_titles, PageBuilder,
        ProfileBuilder, Slot,
    };
    use crate::streamdeck::{LaunchKind, NoteKind, ProposedLauncher};
    use plinth_domain::{ImageKind, ImageMeasure, UnsupportedImage};

    const CTRL_C: i64 = 67;

    fn options() -> ImportOptions {
        ImportOptions {
            max_rows: 3,
            max_cols: 10,
            launchers: Vec::new(),
        }
    }

    fn translated(builder: ProfileBuilder) -> Translation {
        translate(&read_profile(&builder.build()).unwrap(), &options()).unwrap()
    }

    fn yaml(translation: &Translation) -> serde_yaml_ng::Value {
        serde_yaml_ng::from_str(&translation.yaml).unwrap()
    }

    fn report(translation: &Translation) -> Value {
        serde_json::from_str(&translation.report_json).unwrap()
    }

    /// The `(id, row, col, label, keys)` of each button of the page `page`.
    fn buttons(doc: &serde_yaml_ng::Value, page: usize) -> Vec<(String, u64, u64, String, String)> {
        doc["pages"][page]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["id"].as_str().unwrap().to_string(),
                    b["position"]["row"].as_u64().unwrap(),
                    b["position"]["col"].as_u64().unwrap(),
                    b["label"].as_str().unwrap().to_string(),
                    b["keys"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn reasons(translation: &Translation) -> Vec<NoteReason> {
        translation.notes.iter().map(|n| n.reason.clone()).collect()
    }

    #[test]
    fn shortcuts_on_two_pages_become_a_template() {
        let translation = translated(
            ProfileBuilder::v3()
                .name("MESH")
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, titled(hotkey(Slot::qt(68)), "Dash"))
                        .key(4, 2, titled(hotkey(Slot::qt(69).ctrl()), "Use")),
                )
                .page(PageBuilder::new().key(2, 1, hotkey(Slot::qt(CTRL_C).ctrl()))),
        );
        let doc = yaml(&translation);
        assert_eq!(doc["schema_version"].as_str(), Some("1"));
        let metadata: serde_yaml_ng::Value = serde_yaml_ng::from_str(
            "{ game: MESH, version: '1', author: Stream Deck, \
               imported_from: { app: streamdeck, format: '3.0', profile: MESH } }",
        )
        .unwrap();
        assert_eq!(doc["metadata"], metadata);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(3));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(5));
        assert_eq!(doc["pages"][0]["id"].as_str(), Some("page_1"));
        assert_eq!(doc["pages"][1]["id"].as_str(), Some("page_2"));
        // `"col,row"` in the profile, `{row, col}` in the template.
        let s = |text: &str| text.to_string();
        assert_eq!(
            buttons(&doc, 0),
            [
                (s("page_1_r0_c0"), 0, 0, s("Dash"), s("d")),
                (s("page_1_r2_c4"), 2, 4, s("Use"), s("ctrl+e")),
            ]
        );
        assert_eq!(
            buttons(&doc, 1),
            [(s("page_2_r1_c2"), 1, 2, s("ctrl+c"), s("ctrl+c"))]
        );
        let text = |value: &serde_yaml_ng::Value| value.as_str().unwrap_or("-").to_string();
        let sidebar: Vec<[String; 5]> = doc["sidebar"]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| {
                [
                    text(&b["id"]),
                    text(&b["label"]["en"]),
                    text(&b["label"]["es"]),
                    text(&b["action"]),
                    text(&b["icon"]),
                ]
            })
            .collect();
        // The mouse button where the one that switched the side was.
        assert_eq!(
            sidebar,
            [
                [
                    "side_back",
                    "Back",
                    "Atrás",
                    "app.back",
                    "lucide:arrow-left"
                ],
                ["side_home", "Home", "Inicio", "app.home", "lucide:house"],
                [
                    "side_lock",
                    "Lock",
                    "Bloquear",
                    "app.toggle_lock",
                    "lucide:lock"
                ],
                [
                    "side_mouse",
                    "Mouse",
                    "Ratón",
                    "app.toggle_mouse_guard",
                    "lucide:mouse-pointer-ban"
                ],
                ["side_quit", "Quit", "Salir", "app.quit", "-"],
            ]
        );
        // As in the templates of Plinth, only `Quit` shows its text.
        let hidden: Vec<Option<bool>> = doc["sidebar"]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| b["hide_label"].as_bool())
            .collect();
        assert_eq!(
            hidden,
            [Some(true), Some(true), Some(true), Some(true), None]
        );
        // What the author of the profile wrote is a text as it was.
        assert_eq!(
            doc["pages"][0]["components"][0]["label"].as_str(),
            Some("Dash")
        );
        assert_eq!(doc["sidebar"]["default_side"].as_str(), Some("right"));
        assert_eq!((translation.pages, translation.buttons), (2, 3));
        assert_eq!(translation.folder_name, "MESH");
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert_eq!(report(&translation)["profile"], "MESH");
        assert_eq!(report(&translation)["version"], "3.0");
    }

    #[test]
    fn a_v2_profile_of_windows_becomes_a_template_by_its_virtual_keys() {
        let translation = translated(
            ProfileBuilder::v2().name("Lights").model("20GAA9901").page(
                PageBuilder::new()
                    // The numpad's 0: `Key_0` for Qt, `VK_NUMPAD0` for Windows.
                    .key(0, 0, titled(hotkey_on_windows(Slot::qt(48).vk(96)), "Zero"))
                    .key(1, 0, hotkey_on_windows(Slot::qt(49).vk(49).ctrl().cmd())),
            ),
        );
        let doc = yaml(&translation);
        let metadata: serde_yaml_ng::Value = serde_yaml_ng::from_str(
            "{ game: Lights, version: '1', author: Stream Deck, \
               imported_from: { app: streamdeck, format: '2.0', profile: Lights } }",
        )
        .unwrap();
        assert_eq!(doc["metadata"], metadata);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(3));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(5));
        let s = |text: &str| text.to_string();
        assert_eq!(
            buttons(&doc, 0),
            [
                (s("page_1_r0_c0"), 0, 0, s("Zero"), s("num0")),
                (s("page_1_r0_c1"), 0, 1, s("ctrl+win+1"), s("ctrl+win+1")),
            ]
        );
        // Cmd is the Windows key on Windows: nothing changed.
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert_eq!(report(&translation)["version"], "2.0");
    }

    #[test]
    fn what_cannot_be_translated_is_left_out_with_its_data() {
        let plugin = with_settings(
            with_plugin(
                titled(action("com.example.weather.now", "Weather"), "Sky"),
                "Weather",
                "com.example.weather",
            ),
            json!({ "city": "Madrid", "units": ["c"] }),
        );
        let text = with_settings(
            action("com.elgato.streamdeck.system.text", "Text"),
            json!({ "pastedText": "typed words", "isSendingEnter": true }),
        );
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(1, 0, plugin)
                    .key(2, 1, text),
            ),
        );
        let doc = yaml(&translation);
        assert_eq!(
            doc["pages"][0]["components"].as_sequence().unwrap().len(),
            1
        );
        assert!(!translation.yaml.contains("Sky"));
        assert!(!translation.yaml.contains("typed words"));
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::Plugin {
                    plugin: "Weather".into(),
                    action: "com.example.weather.now".into(),
                },
                NoteReason::Unsupported {
                    action: "com.elgato.streamdeck.system.text".into(),
                },
            ]
        );
        assert!(translation.notes.iter().all(|n| n.kind == NoteKind::Lost));
        let report = report(&translation);
        assert_eq!(
            report["notes"][0],
            json!({
                "kind": "lost",
                "page": "page_1",
                "position": "0,1",
                "title": "Sky",
                "reason": "An action of the plugin Weather (com.example.weather.now): Plinth does not run plugins.",
                "action": {
                    "UUID": "com.example.weather.now",
                    "Name": "Weather",
                    "Plugin": { "Name": "Weather", "UUID": "com.example.weather", "Version": "1.0" },
                    "Settings": { "city": "Madrid", "units": ["c"] },
                },
            })
        );
        assert_eq!(report["notes"][1]["position"], "1,2");
        assert_eq!(report["notes"][1]["title"], "Text");
        assert_eq!(
            report["notes"][1]["action"]["Settings"],
            json!({ "pastedText": "typed words", "isSendingEnter": true })
        );
        assert_eq!(report["notes"][1]["action"]["Plugin"], Value::Null);
    }

    #[test]
    fn a_page_with_nothing_to_import_is_left_out_but_keeps_its_number() {
        let translation = translated(
            ProfileBuilder::v3()
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))))
                .page(PageBuilder::new().name("Weather").key(
                    0,
                    0,
                    action("com.example.weather.now", "Weather"),
                ))
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(69)))),
        );
        let doc = yaml(&translation);
        let ids: Vec<&str> = doc["pages"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["page_1", "page_3"]);
        let empty = translation.notes.last().unwrap();
        assert_eq!(empty.reason, NoteReason::EmptyPage);
        assert_eq!(
            (empty.page.as_str(), empty.position, empty.title.as_str()),
            ("page_2", None, "Weather")
        );
        assert_eq!(empty.kind, NoteKind::Lost);
    }

    #[test]
    fn a_profile_with_nothing_to_import_is_refused() {
        let profile = read_profile(
            &ProfileBuilder::v3()
                .page(PageBuilder::new().key(0, 0, action("com.example.x", "X")))
                .build(),
        )
        .unwrap();
        let error = translate(&profile, &options()).unwrap_err();
        assert_eq!(error.to_string(), "has nothing Plinth can import");
    }

    #[test]
    fn a_profile_with_nothing_to_import_keeps_its_report() {
        let profile = read_profile(
            &ProfileBuilder::v3()
                .name("Live: Plugins!")
                .page(
                    PageBuilder::new()
                        .key(
                            0,
                            0,
                            with_plugin(
                                action("com.example.weather.now", "Sky"),
                                "Weather",
                                "com.example.weather",
                            ),
                        )
                        .key(
                            1,
                            0,
                            with_plugin(
                                action("com.example.timer.start", "Timer"),
                                "Timer",
                                "com.example.timer",
                            ),
                        ),
                )
                .build(),
        )
        .unwrap();
        let error = translate(&profile, &options()).unwrap_err();
        assert_eq!(error.to_string(), "has nothing Plinth can import");
        let ProfileError::NothingToImport { report } = error else {
            panic!("not NothingToImport: {error:?}");
        };
        assert_eq!(report.profile, "Live: Plugins!");
        assert_eq!(report.folder_name, "Live Plugins");
        let notes: Vec<_> = report
            .notes
            .iter()
            .map(|n| (n.page.as_str(), n.position, n.reason.clone()))
            .collect();
        assert_eq!(
            notes,
            [
                (
                    "page_1",
                    Some((0, 0)),
                    NoteReason::Plugin {
                        plugin: "Weather".into(),
                        action: "com.example.weather.now".into(),
                    }
                ),
                (
                    "page_1",
                    Some((0, 1)),
                    NoteReason::Plugin {
                        plugin: "Timer".into(),
                        action: "com.example.timer.start".into(),
                    }
                ),
                ("page_1", None, NoteReason::EmptyPage),
            ]
        );
        assert_eq!(
            report.report_json,
            report_json("Live: Plugins!", "3.0", &report.notes)
        );
    }

    #[test]
    fn the_default_page_is_not_imported_and_says_so_when_it_has_buttons() {
        let builder = ProfileBuilder::v3().page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))));
        // An empty default page, as the app writes it, tells nothing.
        assert!(translated(builder.clone()).notes.is_empty());
        let translation = translated(builder.default_page(PageBuilder::new().name("Start").key(
            3,
            0,
            titled(hotkey(Slot::qt(77)), "Secret"),
        )));
        assert!(!translation.yaml.contains("Secret"));
        assert_eq!(translation.pages, 1);
        let note = &translation.notes[0];
        assert_eq!(note.reason, NoteReason::DefaultPageIgnored);
        assert_eq!(
            (note.page.as_str(), note.position, note.title.as_str()),
            ("profile", None, "Start")
        );
    }

    #[test]
    fn a_title_is_one_line_and_a_shortcut_without_one_shows_its_keys() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, titled(hotkey(Slot::qt(80)), "Screen\n\n\n\nShot"))
                    .key(1, 0, hotkey(Slot::qt(CTRL_C).ctrl()))
                    .key(2, 0, titled(hotkey(Slot::qt(81)), " \n ")),
            ),
        );
        let labels: Vec<String> = buttons(&yaml(&translation), 0)
            .into_iter()
            .map(|b| b.3)
            .collect();
        assert_eq!(labels, ["Screen Shot", "ctrl+c", "q"]);
    }

    #[test]
    fn extra_slots_and_cmd_are_changes() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(
                        0,
                        0,
                        hotkey_slots([Slot::qt(68), Slot::qt(69), Slot::empty(), Slot::empty()]),
                    )
                    .key(1, 0, titled(hotkey(Slot::qt(CTRL_C).cmd()), "Copy")),
            ),
        );
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::ExtraHotkeys,
                NoteReason::CmdBecameCtrl {
                    original: "cmd+c".into()
                },
            ]
        );
        assert!(translation
            .notes
            .iter()
            .all(|n| n.kind == NoteKind::Changed));
        assert_eq!(translation.notes[1].title, "Copy");
        assert_eq!(translation.notes[1].position, Some((0, 1)));
        assert_eq!(buttons(&yaml(&translation), 0)[1].4, "ctrl+c");
        // On Windows, Cmd is the Windows key, and nothing changed.
        let windows = translated(
            ProfileBuilder::v3()
                .os("Windows")
                .page(PageBuilder::new().key(1, 0, hotkey(Slot::qt(CTRL_C).cmd()))),
        );
        assert!(windows.notes.is_empty());
        assert_eq!(buttons(&yaml(&windows), 0)[0].4, "win+c");
    }

    #[test]
    fn an_unknown_key_and_a_dial_are_left_out() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(1, 0, hotkey(Slot::empty()))
                    .controller(
                        "Encoder",
                        json!({ "0,0": action("com.elgato.streamdeck.dial.stack", "Stack") }),
                    )
                    .controller("Neo", json!({})),
            ),
        );
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::UnknownKey {
                    qt: 33_554_431,
                    vk: -1
                },
                NoteReason::Dial,
            ]
        );
        assert_eq!(translation.notes[1].title, "Encoder");
        assert_eq!(translation.buttons, 1);
    }

    #[test]
    fn the_grid_is_the_device_cut_to_the_panel() {
        let one_key = |model: Option<&str>| {
            let mut builder = ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(6, 1, hotkey(Slot::qt(69))),
            );
            if let Some(model) = model {
                builder = builder.model(model);
            }
            let doc = yaml(&translated(builder));
            (
                doc["grid"]["rows"].as_u64().unwrap(),
                doc["grid"]["cols"].as_u64().unwrap(),
            )
        };
        assert_eq!(one_key(Some("20GAI9901")), (2, 3));
        assert_eq!(one_key(Some("20GBX9901")), (3, 9));
        assert_eq!(one_key(Some("VSD2/WiFi")), (3, 8));
        // A device Plinth does not know: the last row and column used.
        assert_eq!(one_key(None), (2, 7));
    }

    /// A note's cell, `(row, col)`.
    type Cell = Option<(u8, u8)>;

    fn translated_for(builder: ProfileBuilder, max_rows: u8, max_cols: u8) -> Translation {
        let options = ImportOptions {
            max_rows,
            max_cols,
            launchers: Vec::new(),
        };
        translate(&read_profile(&builder.build()).unwrap(), &options).unwrap()
    }

    /// The ids of the items of `list` (`pages`, or a folder's `pages`).
    fn ids(list: &serde_yaml_ng::Value) -> Vec<String> {
        list.as_sequence()
            .map(|items| {
                items
                    .iter()
                    .map(|item| item["id"].as_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Each button of `page` as `(id, row, col, label, what it does)`, what
    /// it does being its `keys` or its `action`.
    fn does(page: &serde_yaml_ng::Value) -> Vec<(String, u64, u64, String, String)> {
        page["components"]
            .as_sequence()
            .map(|buttons| {
                buttons
                    .iter()
                    .map(|b| {
                        (
                            b["id"].as_str().unwrap().to_string(),
                            b["position"]["row"].as_u64().unwrap(),
                            b["position"]["col"].as_u64().unwrap(),
                            b["label"].as_str().unwrap().to_string(),
                            b["keys"]
                                .as_str()
                                .or(b["action"].as_str())
                                .unwrap()
                                .to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Of every button of the root pages, the page, row and column of the
    /// one whose keys are `keys`.
    fn where_is(doc: &serde_yaml_ng::Value, keys: &str) -> Option<(String, u64, u64)> {
        doc["pages"].as_sequence()?.iter().find_map(|page| {
            does(page)
                .into_iter()
                .find(|b| b.4 == keys)
                .map(|b| (page["id"].as_str().unwrap().to_string(), b.1, b.2))
        })
    }

    #[test]
    fn a_key_that_opens_a_folder_opens_it_and_its_back_goes_back() {
        let translation = translated(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))).key(
                    1,
                    0,
                    titled(open_folder(&folder_uuid(1)), "Tools\nand more"),
                ))
                .folder(PageBuilder::new().key(0, 0, back_to_parent()).key(
                    1,
                    0,
                    hotkey(Slot::qt(72)),
                )),
        );
        let doc = yaml(&translation);
        let s = |text: &str| text.to_string();
        assert_eq!(
            does(&doc["pages"][0]),
            [
                (s("page_1_r0_c0"), 0, 0, s("d"), s("d")),
                (
                    s("page_1_r0_c1"),
                    0,
                    1,
                    s("Tools and more"),
                    s("app.open_folder:folder_1")
                ),
            ]
        );
        assert_eq!(ids(&doc["folders"]), ["folder_1"]);
        let folder = &doc["folders"][0];
        assert_eq!(folder["name"].as_str(), Some("Tools"));
        assert_eq!(folder["after_press"].as_str(), Some("stay"));
        assert_eq!(ids(&folder["pages"]), ["folder_1_p1"]);
        assert_eq!(
            does(&folder["pages"][0]),
            [
                (
                    s("folder_1_p1_r0_c0"),
                    0,
                    0,
                    s("Parent Folder"),
                    s("app.back")
                ),
                (s("folder_1_p1_r0_c1"), 0, 1, s("h"), s("h")),
            ]
        );
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert_eq!((translation.pages, translation.buttons), (2, 4));
    }

    #[test]
    fn folders_are_numbered_breadth_first_by_row_and_column() {
        let (outer, first, nested, later) = (
            folder_uuid(1),
            folder_uuid(2),
            "abcdef03-0000-4000-9000-00000000000c".to_string(),
            folder_uuid(4),
        );
        let translation = translated(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        // Row 0, column 3 is written before row 0, column 1.
                        .key(3, 0, titled(open_folder(&outer), "Outer"))
                        .key(1, 0, titled(open_folder(&first), "First")),
                )
                .page(PageBuilder::new().key(0, 0, titled(open_folder(&later), "Later")))
                .folder(PageBuilder::new().key(0, 0, back_to_parent()))
                .folder(PageBuilder::new().key(0, 0, back_to_parent()).key(
                    1,
                    0,
                    // The app writes the UUID in lower case; any case opens it.
                    titled(open_folder(&nested.to_uppercase()), "Nested"),
                ))
                .folder(PageBuilder::new().uuid(&nested).key(0, 0, back_to_parent()))
                .folder(PageBuilder::new().key(0, 0, back_to_parent())),
        );
        let doc = yaml(&translation);
        assert_eq!(
            ids(&doc["folders"]),
            ["folder_1", "folder_2", "folder_3", "folder_4"]
        );
        let names: Vec<&str> = doc["folders"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|folder| folder["name"].as_str().unwrap())
            .collect();
        // The pages first, by row and column, then the folders they open.
        assert_eq!(names, ["First", "Outer", "Later", "Nested"]);
        let opens = |page: &serde_yaml_ng::Value| -> Vec<String> {
            does(page).into_iter().map(|b| b.4).collect()
        };
        assert_eq!(
            opens(&doc["pages"][0]),
            ["app.open_folder:folder_1", "app.open_folder:folder_2"]
        );
        assert_eq!(opens(&doc["pages"][1]), ["app.open_folder:folder_3"]);
        // The folder inside a folder is opened by it.
        assert_eq!(
            opens(&doc["folders"][0]["pages"][0]),
            ["app.back", "app.open_folder:folder_4"]
        );
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
    }

    #[test]
    fn a_folder_no_key_opens_is_left_out() {
        let translation = translated(
            ProfileBuilder::v3()
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))))
                .folder(
                    PageBuilder::new()
                        .name("Lonely")
                        .key(0, 0, back_to_parent())
                        .key(1, 0, open_folder(&folder_uuid(2))),
                )
                // Only the lonely folder opens it: no key of the template does.
                .folder(
                    PageBuilder::new()
                        .name("Deeper")
                        .key(0, 0, back_to_parent()),
                )
                .default_page(PageBuilder::new().key(0, 0, open_folder(&folder_uuid(3))))
                .folder(
                    PageBuilder::new()
                        .name("Default's")
                        .key(0, 0, back_to_parent()),
                ),
        );
        let doc = yaml(&translation);
        assert_eq!(ids(&doc["folders"]), Vec::<String>::new());
        assert!(doc.get("folders").is_none(), "{}", translation.yaml);
        let orphans: Vec<(&str, Cell, &str, NoteKind)> = translation
            .notes
            .iter()
            .filter(|note| note.reason == NoteReason::OrphanFolder)
            .map(|note| {
                (
                    note.page.as_str(),
                    note.position,
                    note.title.as_str(),
                    note.kind,
                )
            })
            .collect();
        let mut titles: Vec<&str> = orphans.iter().map(|orphan| orphan.2).collect();
        titles.sort_unstable();
        assert_eq!(titles, ["Deeper", "Default's", "Lonely"]);
        assert!(orphans
            .iter()
            .all(|orphan| (orphan.0, orphan.1, orphan.3) == ("profile", None, NoteKind::Lost)));
        assert_eq!(
            NoteReason::OrphanFolder.to_string(),
            "No key of the template opens this folder, so it is left out."
        );
    }

    #[test]
    fn a_folder_is_named_by_the_first_line_of_its_key_or_by_its_number() {
        let translation = translated(
            ProfileBuilder::v3()
                .page(
                    PageBuilder::new()
                        .key(0, 0, open_folder(&folder_uuid(1)))
                        .key(
                            1,
                            0,
                            titled(
                                open_folder(&folder_uuid(2)),
                                "\nA very long folder titles here\nand more",
                            ),
                        )
                        .key(2, 0, open_folder(&folder_uuid(3))),
                )
                .folder(PageBuilder::new().key(0, 0, back_to_parent()))
                .folder(PageBuilder::new().key(0, 0, back_to_parent()))
                .folder(PageBuilder::new().key(0, 0, back_to_parent())),
        );
        let doc = yaml(&translation);
        // The name Plinth gives is in each language; the author's, as it was.
        assert_eq!(doc["folders"][0]["name"]["en"].as_str(), Some("Folder 1"));
        assert_eq!(doc["folders"][0]["name"]["es"].as_str(), Some("Carpeta 1"));
        assert_eq!(
            doc["folders"][1]["name"].as_str(),
            Some("A very long folder title")
        );
        // Its number is its place among them all.
        assert_eq!(doc["folders"][2]["name"]["es"].as_str(), Some("Carpeta 3"));
        // A key without a title is named by its action.
        assert_eq!(does(&doc["pages"][0])[0].3, "Create Folder");
    }

    #[test]
    fn a_folder_with_nothing_to_import_is_left_out_with_its_key() {
        let translation = translated(
            ProfileBuilder::v3()
                .page(
                    PageBuilder::new()
                        .key(0, 0, hotkey(Slot::qt(68)))
                        .key(1, 0, titled(open_folder(&folder_uuid(1)), "Weather"))
                        .key(
                            2,
                            0,
                            titled(open_folder("abcdef01-0000-4000-8000-0000000000ff"), "Gone"),
                        ),
                )
                .folder(PageBuilder::new().key(0, 0, action("com.example.weather.now", "Sky"))),
        );
        let doc = yaml(&translation);
        assert!(doc.get("folders").is_none(), "{}", translation.yaml);
        assert_eq!(does(&doc["pages"][0]).len(), 1);
        let notes: Vec<(&str, Cell, &str, NoteReason)> = translation
            .notes
            .iter()
            .map(|n| {
                (
                    n.page.as_str(),
                    n.position,
                    n.title.as_str(),
                    n.reason.clone(),
                )
            })
            .collect();
        assert_eq!(
            notes,
            [
                // The key of the folder, whose page has nothing to import.
                ("page_1", Some((0, 1)), "Weather", NoteReason::EmptyPage),
                // A key of a folder the profile does not have.
                (
                    "page_1",
                    Some((0, 2)),
                    "Gone",
                    NoteReason::Unsupported {
                        action: "com.elgato.streamdeck.profile.openchild".into()
                    }
                ),
                (
                    "folder_1_p1",
                    Some((0, 0)),
                    "Sky",
                    NoteReason::Plugin {
                        plugin: "com.example.weather".into(),
                        action: "com.example.weather.now".into()
                    }
                ),
                ("folder_1_p1", None, "", NoteReason::EmptyPage),
            ]
        );
    }

    #[test]
    fn next_previous_and_go_to_page_become_panel_actions() {
        let translation = translated(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, next_page())
                        .key(1, 0, previous_page())
                        .key(2, 0, titled(go_to_page(2), "Two"))
                        .key(3, 0, titled(go_to_page(9), "Nine")),
                )
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68)))),
        );
        let doc = yaml(&translation);
        let s = |text: &str| text.to_string();
        assert_eq!(
            does(&doc["pages"][0]),
            [
                (s("page_1_r0_c0"), 0, 0, s("Next Page"), s("app.next_page")),
                (
                    s("page_1_r0_c1"),
                    0,
                    1,
                    s("Previous Page"),
                    s("app.prev_page")
                ),
                (
                    s("page_1_r0_c2"),
                    0,
                    2,
                    s("Two"),
                    s("app.go_to_page:page_2")
                ),
            ]
        );
        assert_eq!(
            reasons(&translation),
            [NoteReason::GoToMissing { index: 9 }]
        );
        let missing = &translation.notes[0];
        assert_eq!(
            (
                missing.page.as_str(),
                missing.position,
                missing.title.as_str()
            ),
            ("page_1", Some((0, 3)), "Nine")
        );
        assert_eq!(missing.kind, NoteKind::Lost);
        assert_eq!(
            missing.reason.to_string(),
            "It went to page 9, which the template does not have."
        );
    }

    #[test]
    fn going_to_a_page_left_out_or_split_goes_to_what_the_template_has() {
        let translation = translated_for(
            ProfileBuilder::v3()
                .model("20GAT9902")
                .page(
                    PageBuilder::new()
                        .key(0, 0, go_to_page(2))
                        .key(1, 0, go_to_page(3))
                        .key(2, 0, go_to_page(0)),
                )
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))).key(
                    0,
                    3,
                    hotkey(Slot::qt(69)),
                ))
                // Its only key goes to a page with nothing: it has nothing.
                .page(PageBuilder::new().key(0, 0, go_to_page(4)))
                .page(PageBuilder::new().key(0, 0, action("com.example.x", "X"))),
            3,
            10,
        );
        let doc = yaml(&translation);
        assert_eq!(ids(&doc["pages"]), ["page_1", "page_2a", "page_2b"]);
        let actions: Vec<String> = does(&doc["pages"][0]).into_iter().map(|b| b.4).collect();
        assert_eq!(actions, ["app.go_to_page:page_2a"]);
        let missing: Vec<NoteReason> = reasons(&translation)
            .into_iter()
            .filter(|reason| matches!(reason, NoteReason::GoToMissing { .. }))
            .collect();
        assert_eq!(
            missing,
            [
                NoteReason::GoToMissing { index: 3 },
                NoteReason::GoToMissing { index: 0 },
                NoteReason::GoToMissing { index: 4 },
            ]
        );
    }

    /// A page of 4×8 keys, each sending its own key: `a` to `z` and then
    /// `0` to `5`, row by row.
    fn four_by_eight() -> PageBuilder {
        let mut page = PageBuilder::new();
        for row in 0..4u8 {
            for col in 0..8u8 {
                page = page.key(col, row, hotkey(Slot::qt(cell_qt(row, col))));
            }
        }
        page
    }

    fn cell_qt(row: u8, col: u8) -> i64 {
        let n = i64::from(row * 8 + col);
        if n < 26 {
            0x41 + n
        } else {
            0x30 + n - 26
        }
    }

    fn cell_keys(row: u8, col: u8) -> String {
        char::from(u8::try_from(cell_qt(row, col)).unwrap())
            .to_ascii_lowercase()
            .to_string()
    }

    #[test]
    fn a_page_larger_than_the_panel_is_split_in_bands_then_blocks() {
        let profile = || {
            ProfileBuilder::v3()
                .model("20GAT9902")
                .page(four_by_eight())
        };
        let three = translated_for(profile(), 3, 10);
        let doc = yaml(&three);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(3));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(8));
        assert_eq!(ids(&doc["pages"]), ["page_1a", "page_1b"]);
        for row in 0..4u8 {
            for col in 0..8u8 {
                let expected = if row < 3 {
                    ("page_1a".to_string(), u64::from(row), u64::from(col))
                } else {
                    ("page_1b".to_string(), 0, u64::from(col))
                };
                assert_eq!(where_is(&doc, &cell_keys(row, col)), Some(expected));
            }
        }
        assert_eq!(does(&doc["pages"][1])[0].0, "page_1b_r0_c0");
        assert_eq!((three.pages, three.buttons), (2, 32));

        let two = translated_for(profile(), 2, 7);
        let doc = yaml(&two);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(2));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(7));
        assert_eq!(
            ids(&doc["pages"]),
            ["page_1a", "page_1b", "page_1c", "page_1d"]
        );
        for row in 0..4u8 {
            for col in 0..8u8 {
                let page = match (row < 2, col < 7) {
                    (true, true) => "page_1a",
                    (true, false) => "page_1b",
                    (false, true) => "page_1c",
                    (false, false) => "page_1d",
                };
                assert_eq!(
                    where_is(&doc, &cell_keys(row, col)),
                    Some((page.to_string(), u64::from(row % 2), u64::from(col % 7)))
                );
            }
        }
        let sizes: Vec<usize> = (0..4).map(|page| does(&doc["pages"][page]).len()).collect();
        assert_eq!(sizes, [14, 2, 14, 2]);
    }

    #[test]
    fn an_empty_part_of_a_page_does_not_exist() {
        // On 4×8 keys cut to 2×7, the four parts are rows 0-1 and 2-3 by
        // columns 0-6 and 7; only the first and the last have keys.
        let translation = translated_for(
            ProfileBuilder::v3().model("20GAT9902").page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(7, 3, hotkey(Slot::qt(69)))
                    .key(6, 3, titled(action("com.example.x", "X"), "Plugin"))
                    .key(0, 2, titled(action("com.example.y", "Y"), "Alone"))
                    .key(7, 2, titled(action("com.example.z", "Z"), "Moved")),
            ),
            2,
            7,
        );
        let doc = yaml(&translation);
        assert_eq!(ids(&doc["pages"]), ["page_1a", "page_1b"]);
        assert_eq!(where_is(&doc, "e"), Some(("page_1b".into(), 1, 0)));
        let notes: Vec<(&str, Cell, &str)> = translation
            .notes
            .iter()
            .map(|n| (n.page.as_str(), n.position, n.title.as_str()))
            .collect();
        // A key left out of a part that is there names the part and its
        // cell in it; one of a part that is not there keeps the page's id
        // and its cell in the profile.
        assert_eq!(
            notes,
            [
                ("page_1", Some((2, 0)), "Alone"),
                ("page_1b", Some((0, 0)), "Moved"),
                ("page_1", Some((3, 6)), "Plugin")
            ]
        );

        // A single part with keys keeps the page's id.
        let one = translated_for(
            ProfileBuilder::v3().model("20GAT9902").page(
                PageBuilder::new()
                    .key(7, 3, hotkey(Slot::qt(68)))
                    .key(7, 2, hotkey(Slot::qt(69))),
            ),
            2,
            7,
        );
        let doc = yaml(&one);
        assert_eq!(ids(&doc["pages"]), ["page_1"]);
        assert_eq!(where_is(&doc, "d"), Some(("page_1".into(), 1, 0)));
        assert_eq!(does(&doc["pages"][0])[1].0, "page_1_r1_c0");
    }

    #[test]
    fn a_split_folder_keeps_every_part_as_its_pages() {
        let mut folder = four_by_eight();
        folder = folder.key(0, 0, back_to_parent());
        let translation = translated_for(
            ProfileBuilder::v3()
                .model("20GAT9902")
                .page(PageBuilder::new().key(0, 0, open_folder(&folder_uuid(1))))
                .folder(folder),
            2,
            7,
        );
        let doc = yaml(&translation);
        assert_eq!(ids(&doc["pages"]), ["page_1"]);
        assert_eq!(
            ids(&doc["folders"][0]["pages"]),
            [
                "folder_1_p1a",
                "folder_1_p1b",
                "folder_1_p1c",
                "folder_1_p1d"
            ]
        );
        let first = does(&doc["folders"][0]["pages"][0]);
        assert_eq!(first[0].0, "folder_1_p1a_r0_c0");
        assert_eq!(first[0].4, "app.back");
        let d = does(&doc["folders"][0]["pages"][3]);
        assert_eq!(
            (d[1].0.as_str(), d[1].4.clone()),
            ("folder_1_p1d_r1_c0", cell_keys(3, 7))
        );
        assert_eq!((translation.pages, translation.buttons), (5, 33));
    }

    #[test]
    fn the_folder_name_comes_from_the_profile_name() {
        assert_eq!(folder_name("MESH LIVE TTDM 2026"), "MESH LIVE TTDM 2026");
        assert_eq!(folder_name("  ~My: Deck/2!"), "My Deck2");
        assert_eq!(folder_name("--_x.y"), "x.y");
        assert_eq!(folder_name("¡¿?"), "Stream Deck");
        assert_eq!(folder_name(""), "Stream Deck");
        assert_eq!(folder_name(&"a".repeat(80)).len(), 56);
    }

    /// `text` as YAML.
    fn yaml_of(text: &str) -> serde_yaml_ng::Value {
        serde_yaml_ng::from_str(text).unwrap()
    }

    const CTRL_V: i64 = 86;

    /// A second page with a shortcut, so a profile always has something
    /// to import.
    fn and_a_page(builder: ProfileBuilder) -> ProfileBuilder {
        builder.page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(88))))
    }

    #[test]
    fn a_multi_action_of_shortcuts_and_waits_becomes_steps() {
        let copy_paste = multi_action(vec![
            hotkey(Slot::qt(CTRL_C).ctrl()),
            delay(200),
            hotkey(Slot::qt(CTRL_V).ctrl()),
        ]);
        let translation = translated(and_a_page(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, titled(copy_paste, "Copy\nPaste"))
                    // The waits at its end do nothing, and are left out.
                    .key(
                        1,
                        0,
                        multi_action(vec![hotkey(Slot::qt(68)), delay(500), delay(300)]),
                    )
                    .key(
                        2,
                        0,
                        multi_action(vec![hotkey(Slot::qt(CTRL_C).cmd()), delay(100)]),
                    ),
            ),
        ));
        let doc = yaml(&translation);
        let page = &doc["pages"][0]["components"];
        assert_eq!(page[0]["id"].as_str(), Some("page_1_r0_c0"));
        assert_eq!(page[0]["label"].as_str(), Some("Copy Paste"));
        assert_eq!(
            page[0]["steps"],
            yaml_of("[{keys: ctrl+c}, {wait_ms: 200}, {keys: ctrl+v}]")
        );
        assert!(page[0]["keys"].is_null() && page[0]["action"].is_null());
        assert_eq!(page[1]["label"].as_str(), Some("Multi Action"));
        assert_eq!(page[1]["steps"], yaml_of("[{keys: d}]"));
        assert_eq!(page[2]["steps"], yaml_of("[{keys: ctrl+c}]"));
        // A shortcut in it whose Cmd became Ctrl says so, as on a key.
        assert_eq!(
            reasons(&translation),
            [NoteReason::CmdBecameCtrl {
                original: "cmd+c".into()
            }]
        );
        assert_eq!(translation.notes[0].position, Some((0, 2)));
        assert_eq!(translation.buttons, 4);
    }

    #[test]
    fn a_multi_action_that_does_not_fit_in_steps_is_left_out() {
        let ctrl = |qt: i64| hotkey(Slot::qt(qt).ctrl());
        let weather = with_plugin(
            action("com.example.weather.now", "Weather"),
            "Weather",
            "com.example.weather",
        );
        let many: Vec<Value> = (0..17).map(|n| hotkey(Slot::qt(0x41 + n))).collect();
        let translation = translated(and_a_page(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(
                        0,
                        0,
                        titled(
                            multi_action(vec![ctrl(CTRL_C), delay(11_300), ctrl(CTRL_V)]),
                            "Slow",
                        ),
                    )
                    .key(1, 0, multi_action(vec![ctrl(CTRL_C), weather]))
                    .key(2, 0, multi_action(vec![ctrl(CTRL_C), next_page()]))
                    .key(3, 0, multi_action(many))
                    // Two chords of 120 ms each and 2900 ms of waits: 3140 ms.
                    .key(
                        4,
                        0,
                        multi_action(vec![ctrl(CTRL_C), delay(1450), delay(1450), ctrl(CTRL_V)]),
                    )
                    // Two bare keys take no time: 2900 ms, which fits.
                    .key(
                        0,
                        1,
                        multi_action(vec![
                            hotkey(Slot::qt(68)),
                            delay(1450),
                            delay(1450),
                            hotkey(Slot::qt(69)),
                        ]),
                    ),
            ),
        ));
        let why = |why: StepsProblem| NoteReason::StepsDontFit { why };
        let other = |action: &str| StepsProblem::OtherAction {
            action: action.into(),
        };
        assert_eq!(
            reasons(&translation),
            [
                why(StepsProblem::Rule(InvalidCode::StepOutOfRange {
                    field: "wait_ms",
                    ms: 11_300,
                })),
                why(other("com.example.weather.now")),
                why(other("com.elgato.streamdeck.page.next")),
                why(StepsProblem::Rule(InvalidCode::SequenceTooLong {
                    len: 17,
                    max: 16,
                })),
                why(StepsProblem::Rule(InvalidCode::SequenceTooSlow {
                    ms: 3140,
                    max: 3000,
                })),
            ]
        );
        assert!(translation.notes.iter().all(|n| n.kind == NoteKind::Lost));
        let cells: Vec<Cell> = translation.notes.iter().map(|n| n.position).collect();
        assert_eq!(
            cells,
            [
                Some((0, 0)),
                Some((0, 1)),
                Some((0, 2)),
                Some((0, 3)),
                Some((0, 4))
            ]
        );
        assert_eq!(translation.notes[0].title, "Slow");
        assert_eq!(translation.notes[1].title, "Multi Action");
        let report = report(&translation);
        assert_eq!(
            report["notes"][0]["reason"],
            "Its multi action does not fit in a button's steps: it has `wait_ms: 11300`; \
             it must be from 1 to 3000."
        );
        assert_eq!(
            report["notes"][0]["action"]["UUID"],
            "com.elgato.streamdeck.multiactions.routine"
        );
        let doc = yaml(&translation);
        let page = &doc["pages"][0]["components"];
        assert_eq!(page.as_sequence().unwrap().len(), 1);
        assert_eq!(page[0]["id"].as_str(), Some("page_1_r1_c0"));
        assert_eq!(
            page[0]["steps"],
            yaml_of("[{keys: d}, {wait_ms: 1450}, {wait_ms: 1450}, {keys: e}]")
        );
    }

    #[test]
    fn a_multi_action_left_out_keeps_its_actions_in_the_report() {
        let weather = with_settings(
            with_plugin(
                action("com.example.weather.now", "Weather"),
                "Weather",
                "com.example.weather",
            ),
            json!({ "city": "Madrid" }),
        );
        let routine = multi_action(vec![hotkey(Slot::qt(CTRL_C).ctrl()), delay(200), weather]);
        let written = routine["Actions"].clone();
        let translation = translated(and_a_page(
            ProfileBuilder::v3().page(PageBuilder::new().key(0, 0, routine)),
        ));
        let report = report(&translation);
        let note = &report["notes"][0];
        assert_eq!(
            note["action"]["UUID"],
            "com.elgato.streamdeck.multiactions.routine"
        );
        // Its actions as the profile wrote them, the plugin's settings too.
        assert_eq!(note["action"]["Actions"], written);
        assert_eq!(
            note["action"]["Actions"][0]["Actions"][2]["Settings"],
            json!({ "city": "Madrid" })
        );
        // An action without `Actions` has no such key.
        let plain = translated(and_a_page(ProfileBuilder::v3().page(
            PageBuilder::new().key(0, 0, action("com.elgato.streamdeck.system.text", "Text")),
        )));
        let note = &self::report(&plain)["notes"][0]["action"];
        assert!(note.get("Actions").is_none(), "{note}");
    }

    #[test]
    fn a_hotkey_switch_becomes_a_button_of_two_states() {
        const M: i64 = 77;
        let translation = translated(and_a_page(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(
                        0,
                        0,
                        with_titles(
                            hotkey_switch(Slot::qt(M), Slot::qt(M)),
                            &[Some("Walk"), Some("Mount")],
                        ),
                    )
                    // Another key in its second slot; no title in its second
                    // state.
                    .key(
                        1,
                        0,
                        with_titles(
                            hotkey_switch(Slot::qt(M), Slot::qt(78)),
                            &[Some("Walk"), None],
                        ),
                    ),
            ),
        ));
        let doc = yaml(&translation);
        let page = &doc["pages"][0]["components"];
        assert_eq!(page[0]["keys"].as_str(), Some("m"));
        assert_eq!(page[0]["label"].as_str(), Some("Walk"));
        assert_eq!(
            page[0]["show"],
            yaml_of(
                "{ source: self.toggle, states: [{ value: 'off', label: Walk }, \
                   { value: 'on', label: Mount }] }"
            )
        );
        assert_eq!(page[1]["keys"].as_str(), Some("m"));
        assert_eq!(
            page[1]["show"],
            yaml_of(
                "{ source: self.toggle, states: [{ value: 'off', label: Walk }, \
                   { value: 'on', label: m }] }"
            )
        );
        assert_eq!(reasons(&translation), [NoteReason::ToggleSecondKey]);
        let note = &translation.notes[0];
        assert_eq!(note.kind, NoteKind::Changed);
        assert_eq!((note.position, note.title.as_str()), (Some((0, 1)), "Walk"));
        assert_eq!(
            report(&translation)["notes"][0]["reason"],
            "Its second state pressed another key: both states press the first one."
        );
    }

    /// A valid SVG of 72×72.
    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72"/>"#;

    /// The `image` of each button of `page`, in order; `-` for none.
    fn images_of(page: &serde_yaml_ng::Value) -> Vec<String> {
        page["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| b["image"].as_str().unwrap_or("-").to_string())
            .collect()
    }

    #[test]
    fn a_key_s_image_is_copied_as_it_is_with_its_extension() {
        use crate::image_check::test_images::{gif, jpeg, png};
        let (p, j, g) = (png(72, 72), jpeg(0xC0, 8, 72, 72), gif(72, 72, 1));
        let key = |qt: i64, image: &str| with_image(hotkey(Slot::qt(qt)), image);
        // An XL of 4×8 keys on a panel of 3×10: the fourth row is `page_1b`.
        let translation = translated(
            ProfileBuilder::v3().model("20GAT9902").page(
                PageBuilder::new()
                    .key(0, 0, key(65, "Images/ABC.png"))
                    .key(1, 0, key(66, "Images/J.jpeg"))
                    .key(2, 0, key(67, "Images/G.GIF"))
                    .key(3, 0, key(68, "Images/S.svg"))
                    .key(4, 0, hotkey(Slot::qt(69)))
                    .key(0, 3, key(70, "Images/ABC.png"))
                    .image("Images/ABC.png", p.clone())
                    .image("Images/J.jpeg", j.clone())
                    .image("Images/G.GIF", g.clone())
                    .image("Images/S.svg", SVG.to_vec()),
            ),
        );
        let doc = yaml(&translation);
        assert_eq!(
            images_of(&doc["pages"][0]),
            [
                "images/page_1a_r0_c0.png",
                "images/page_1a_r0_c1.jpg",
                "images/page_1a_r0_c2.gif",
                "images/page_1a_r0_c3.svg",
                "-",
            ]
        );
        // The same bytes on `page_1b` are the file of their first use.
        assert_eq!(images_of(&doc["pages"][1]), ["images/page_1a_r0_c0.png"]);
        let s = |text: &str| text.to_string();
        assert_eq!(
            translation.images,
            [
                (s("images/page_1a_r0_c0.png"), p),
                (s("images/page_1a_r0_c1.jpg"), j),
                (s("images/page_1a_r0_c2.gif"), g),
                (s("images/page_1a_r0_c3.svg"), SVG.to_vec()),
            ]
        );
        assert_eq!(reasons(&translation), []);
    }

    #[test]
    fn an_image_missing_too_large_or_not_what_it_says_is_left_out() {
        use crate::image_check::test_images::{chunk, gif, ihdr, png_from};
        let key = |qt: i64, image: &str| {
            with_state(
                with_image(titled(hotkey(Slot::qt(qt)), "Key"), image),
                0,
                "ShowTitle",
                json!(false),
            )
        };
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, key(65, "Images/GONE.png"))
                    .key(1, 0, key(66, "Images/BIG.png"))
                    .key(2, 0, key(67, "Images/GIF.png"))
                    .key(3, 0, key(68, "Images/OLD.bmp"))
                    .key(4, 0, key(69, "Images/BAD.png"))
                    .image(
                        "Images/BIG.png",
                        png_from(&[ihdr(2000, 2000), chunk(b"IEND", &[])]),
                    )
                    .image("Images/GIF.png", gif(72, 72, 1))
                    .image("Images/OLD.bmp", b"BM".to_vec())
                    .image("Images/BAD.png", b"\x89PNG\r\n\x1a\n".to_vec()),
            ),
        );
        let doc = yaml(&translation);
        let page = &doc["pages"][0];
        // Every key is kept, without its image, and its title shows.
        assert_eq!(images_of(page), ["-", "-", "-", "-", "-"]);
        for button in page["components"].as_sequence().unwrap() {
            assert_eq!(button["label"].as_str(), Some("Key"));
            assert!(button["hide_label"].is_null(), "{button:?}");
        }
        assert!(translation.images.is_empty());
        let why = |why: ImageRejection| NoteReason::ImageRejected { why };
        let path = |name: &str| format!("Images/{name}");
        let pixels = |side: u32| ImageMeasure::Pixels {
            width: side,
            height: side,
        };
        assert_eq!(
            reasons(&translation),
            [
                why(ImageRejection::NotInTheProfile {
                    path: path("GONE.png"),
                }),
                why(ImageRejection::Rule(InvalidCode::ImageTooLarge {
                    path: path("BIG.png"),
                    use_: ImageUse::ButtonImage,
                    measured: pixels(2000),
                    limit: pixels(1024),
                })),
                why(ImageRejection::Rule(InvalidCode::ImageFormatMismatch {
                    path: path("GIF.png"),
                    kind: ImageKind::Png,
                })),
                why(ImageRejection::UnknownFormat {
                    path: path("OLD.bmp"),
                }),
                why(ImageRejection::Rule(InvalidCode::ImageNotSupported {
                    path: path("BAD.png"),
                    reason: UnsupportedImage::Truncated,
                })),
            ]
        );
        let note = &translation.notes[1];
        assert_eq!(note.kind, NoteKind::Changed);
        assert_eq!(
            (note.page.as_str(), note.position),
            ("page_1", Some((0, 1)))
        );
        assert_eq!(note.title, "Key");
        assert_eq!(
            report(&translation)["notes"][0]["reason"],
            "Its image is left out: `Images/GONE.png` is not in the profile."
        );
    }

    #[test]
    fn images_past_the_template_s_limits_are_left_out() {
        use crate::image_check::test_images::png;
        // 65 keys of an image of their own, each `n` pixels wide: 64 on an
        // 8×8 page and one on the next.
        let mut full = PageBuilder::new();
        for row in 0..8u8 {
            for col in 0..8u8 {
                let image = format!("Images/K{row}{col}.png");
                full = full
                    .key(col, row, with_image(hotkey(Slot::qt(65)), &image))
                    .image(&image, png(u32::from(row * 8 + col + 1), 1));
            }
        }
        let translation = translated(
            ProfileBuilder::v3().model("VSD2/WiFi").page(full).page(
                PageBuilder::new()
                    .key(0, 0, with_image(hotkey(Slot::qt(66)), "Images/LAST.png"))
                    .image("Images/LAST.png", png(65, 1)),
            ),
        );
        assert_eq!(translation.images.len(), 64);
        assert_eq!(reasons(&translation), [NoteReason::ImageLimit]);
        let note = &translation.notes[0];
        assert_eq!(note.kind, NoteKind::Changed);
        assert_eq!(
            (note.page.as_str(), note.position),
            ("page_2", Some((0, 0)))
        );
        let doc = yaml(&translation);
        let last = doc["pages"].as_sequence().unwrap().last().unwrap();
        assert_eq!(last["id"].as_str(), Some("page_2"));
        assert_eq!(images_of(last), ["-"]);
        assert_eq!(
            report(&translation)["notes"][0]["reason"],
            "Its image is left out: the template's images would exceed 64 files or 16 MiB."
        );

        // 17 images of a million bytes, each its own width: the seventeenth
        // would pass 16 MiB, and a small one after it still fits.
        let mut page = PageBuilder::new();
        for n in 0..17u8 {
            let image = format!("Images/B{n}.png");
            let big = crate::streamdeck::testing::png_of_len(72 + u32::from(n), 72, 1_000_000);
            assert_eq!(big.len(), 1_000_000);
            page = page
                .key(n % 10, n / 10, with_image(hotkey(Slot::qt(65)), &image))
                .image(&image, big);
        }
        page = page
            .key(9, 2, with_image(hotkey(Slot::qt(66)), "Images/SMALL.png"))
            .image("Images/SMALL.png", png(1, 1));
        let translation = translated(ProfileBuilder::v3().model("20GBA9901").page(page));
        let doc = yaml(&translation);
        let images = images_of(&doc["pages"][0]);
        assert_eq!(images.len(), 18);
        assert_eq!(images[15], "images/page_1_r1_c5.png");
        assert_eq!(images[16], "-");
        assert_eq!(images[17], "images/page_1_r2_c9.png");
        assert_eq!(translation.images.len(), 17);
        assert_eq!(reasons(&translation), [NoteReason::ImageLimit]);
        assert_eq!(translation.notes[0].position, Some((1, 6)));
    }

    #[test]
    fn a_repeated_image_is_copied_once() {
        use crate::image_check::test_images::png;
        let (same, other) = (png(72, 72), png(36, 36));
        let key = |qt: i64, image: &str| with_image(hotkey(Slot::qt(qt)), image);
        // Three files of the profile with the same bytes, and one other.
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, key(65, "Images/A.png"))
                    .key(1, 0, key(66, "Images/B.png"))
                    .key(2, 0, key(67, "Images/C.png"))
                    .key(3, 0, key(68, "Images/D.png"))
                    .image("Images/A.png", same.clone())
                    .image("Images/B.png", same.clone())
                    .image("Images/C.png", same.clone())
                    .image("Images/D.png", other.clone()),
            ),
        );
        let doc = yaml(&translation);
        assert_eq!(
            images_of(&doc["pages"][0]),
            [
                "images/page_1_r0_c0.png",
                "images/page_1_r0_c0.png",
                "images/page_1_r0_c0.png",
                "images/page_1_r0_c3.png",
            ]
        );
        let s = |text: &str| text.to_string();
        assert_eq!(
            translation.images,
            [
                (s("images/page_1_r0_c0.png"), same),
                (s("images/page_1_r0_c3.png"), other),
            ]
        );
        assert_eq!(reasons(&translation), []);
    }

    #[test]
    fn the_limits_count_distinct_images() {
        use crate::image_check::test_images::png;
        use crate::streamdeck::testing::png_of_len;
        // A key for each of `pictures`, in order, 8 to a row, on pages of
        // `model` of `per_page` keys.
        let deck = |model: &str, per_page: usize, pictures: &[Vec<u8>]| {
            let mut profile = ProfileBuilder::v3().model(model);
            for (p, chunk) in pictures.chunks(per_page).enumerate() {
                let mut page = PageBuilder::new();
                for (i, bytes) in chunk.iter().enumerate() {
                    let (row, col) = (u8::try_from(i / 8).unwrap(), u8::try_from(i % 8).unwrap());
                    let image = format!("Images/P{p}K{i}.png");
                    page = page
                        .key(col, row, with_image(hotkey(Slot::qt(65)), &image))
                        .image(&image, bytes.clone());
                }
                profile = profile.page(page);
            }
            translated(profile)
        };
        // The same image on 70 keys: one first, then 63 others `n` pixels
        // wide, then 69 more with it; then `more` others. 64 to an 8×8 page.
        let images = |more: u32| -> Vec<Vec<u8>> {
            std::iter::once(png(72, 72))
                .chain((1..=63).map(|n| png(n, 1)))
                .chain(std::iter::repeat_n(png(72, 72), 69))
                .chain((64..64 + more).map(|n| png(n, 1)))
                .collect()
        };

        // 64 distinct: the image of the 70 keys and 63 others, its keys after
        // the 64th still with it.
        let translation = deck("VSD2/WiFi", 64, &images(0));
        assert_eq!(translation.images.len(), 64);
        assert_eq!(reasons(&translation), []);

        // 65 distinct: the last is left out, on the third page.
        let translation = deck("VSD2/WiFi", 64, &images(1));
        assert_eq!(translation.images.len(), 64);
        assert_eq!(reasons(&translation), [NoteReason::ImageLimit]);
        let note = &translation.notes[0];
        assert_eq!(
            (note.page.as_str(), note.position),
            ("page_3", Some((0, 5)))
        );

        // The same image of a million bytes on 17 keys: one first, then 15
        // others of a million bytes, then 16 more with it; then a small
        // one. 16 000 000 bytes and the small one, all kept.
        let big = |n: u32| png_of_len(72 + n, 72, 1_000_000);
        let heavy: Vec<Vec<u8>> = std::iter::once(big(0))
            .chain((1..=15).map(big))
            .chain(std::iter::repeat_n(big(0), 16))
            .chain(std::iter::once(png(1, 1)))
            .collect();
        assert!(heavy[..32].iter().all(|bytes| bytes.len() == 1_000_000));
        let translation = deck("20GAT9902", 32, &heavy);
        assert_eq!(translation.images.len(), 17);
        assert_eq!(reasons(&translation), []);
    }

    #[test]
    fn the_two_faces_of_a_hotkey_switch_have_their_own_images() {
        use crate::image_check::test_images::png;
        const M: i64 = 77;
        let switch = with_state(
            with_image(
                with_titles(
                    hotkey_switch(Slot::qt(M), Slot::qt(M)),
                    &[Some("Walk"), Some("Mount")],
                ),
                "Images/OFF.png",
            ),
            1,
            "Image",
            json!("Images/ON.png"),
        );
        let (off, on) = (png(72, 72), png(36, 36));
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, switch)
                    .image("Images/OFF.png", off.clone())
                    .image("Images/ON.png", on.clone()),
            ),
        );
        let doc = yaml(&translation);
        let button = &doc["pages"][0]["components"][0];
        assert_eq!(button["image"].as_str(), Some("images/page_1_r0_c0.png"));
        assert_eq!(
            button["show"],
            yaml_of(
                "{ source: self.toggle, states: [\
                   { value: 'off', label: Walk, image: images/page_1_r0_c0.png }, \
                   { value: 'on', label: Mount, image: images/page_1_r0_c0_on.png }] }"
            )
        );
        let s = |text: &str| text.to_string();
        assert_eq!(
            translation.images,
            [
                (s("images/page_1_r0_c0.png"), off),
                (s("images/page_1_r0_c0_on.png"), on),
            ]
        );
    }

    #[test]
    fn a_hotkey_switch_face_shares_a_repeated_image() {
        use crate::image_check::test_images::png;
        const M: i64 = 77;
        let switch = with_state(
            with_image(hotkey_switch(Slot::qt(M), Slot::qt(M)), "Images/OFF.png"),
            1,
            "Image",
            json!("Images/ON.png"),
        );
        // The `on` face has the bytes of the key before it.
        let (key, off) = (png(36, 36), png(72, 72));
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, with_image(hotkey(Slot::qt(65)), "Images/KEY.png"))
                    .key(1, 0, switch)
                    .image("Images/KEY.png", key.clone())
                    .image("Images/OFF.png", off.clone())
                    .image("Images/ON.png", key.clone()),
            ),
        );
        let doc = yaml(&translation);
        let button = &doc["pages"][0]["components"][1];
        assert_eq!(button["image"].as_str(), Some("images/page_1_r0_c1.png"));
        let faces: Vec<&str> = button["show"]["states"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|face| face["image"].as_str().unwrap())
            .collect();
        assert_eq!(
            faces,
            ["images/page_1_r0_c1.png", "images/page_1_r0_c0.png"]
        );
        let s = |text: &str| text.to_string();
        assert_eq!(
            translation.images,
            [
                (s("images/page_1_r0_c0.png"), key),
                (s("images/page_1_r0_c1.png"), off),
            ]
        );
        assert_eq!(reasons(&translation), []);
    }

    #[test]
    fn a_hidden_title_and_its_colour_become_hide_label_and_style() {
        use crate::image_check::test_images::png;
        let key = |qt: i64| titled(hotkey(Slot::qt(qt)), "Key");
        let hidden = |action: Value| with_state(action, 0, "ShowTitle", json!(false));
        let shown = |action: Value| with_state(action, 0, "ShowTitle", json!(true));
        let colour =
            |action: Value, colour: &str| with_state(action, 0, "TitleColor", json!(colour));
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, hidden(with_image(key(65), "Images/A.png")))
                    .key(1, 0, hidden(key(66)))
                    .key(2, 0, shown(with_image(key(67), "Images/A.png")))
                    .key(3, 0, colour(key(68), "#EF7063"))
                    .key(4, 0, colour(key(69), "#ffffff"))
                    .key(0, 1, colour(key(70), "#FFF"))
                    .key(1, 1, colour(key(71), "#AbC"))
                    .key(2, 1, colour(key(72), ""))
                    .key(3, 1, colour(key(73), "red"))
                    .key(4, 1, colour(key(74), "#12345"))
                    .image("Images/A.png", png(72, 72)),
            ),
        );
        let doc = yaml(&translation);
        let page = doc["pages"][0]["components"].as_sequence().unwrap();
        let hide: Vec<Option<bool>> = page.iter().map(|b| b["hide_label"].as_bool()).collect();
        assert_eq!(
            hide,
            [
                Some(true),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
        let styles: Vec<serde_yaml_ng::Value> = page.iter().map(|b| b["style"].clone()).collect();
        let none = serde_yaml_ng::Value::Null;
        assert_eq!(
            styles,
            [
                none.clone(),
                none.clone(),
                none.clone(),
                yaml_of("{ color.button.text.rest: '#ef7063' }"),
                none.clone(),
                none.clone(),
                yaml_of("{ color.button.text.rest: '#aabbcc' }"),
                none.clone(),
                none.clone(),
                none,
            ]
        );
        // The label stays: a hidden title is still the button's name.
        assert_eq!(page[0]["label"].as_str(), Some("Key"));
        assert_eq!(reasons(&translation), []);
    }

    fn website(path: &str) -> Value {
        with_settings(
            action(WEBSITE, "Website"),
            json!({ "openInBrowser": true, "path": path }),
        )
    }

    /// `system.open` of `path`, which the app writes in literal quotes.
    fn open(path: &str) -> Value {
        with_settings(
            action(OPEN, "Open"),
            json!({ "path": format!("\"{path}\"") }),
        )
    }

    fn open_app(exec: &str, args: &str) -> Value {
        with_settings(
            action(OPEN_APP, "Open Application"),
            json!({ "app_name": "App", "args": args, "bundle_id": exec, "exec": exec }),
        )
    }

    fn translated_with(builder: ProfileBuilder, launchers: Vec<LauncherEntry>) -> Translation {
        let options = ImportOptions {
            launchers,
            ..options()
        };
        translate(&read_profile(&builder.build()).unwrap(), &options).unwrap()
    }

    /// The `(id, action)` of each button of the page `page`.
    fn actions(doc: &serde_yaml_ng::Value, page: usize) -> Vec<(String, String)> {
        doc["pages"][page]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["id"].as_str().unwrap().to_string(),
                    b["action"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect()
    }

    fn link(name: &str, target: &str) -> ProposedLauncher {
        ProposedLauncher {
            name: name.into(),
            target: target.into(),
            kind: LaunchKind::Link,
        }
    }

    fn program(name: &str, target: &str) -> ProposedLauncher {
        ProposedLauncher {
            name: name.into(),
            target: target.into(),
            kind: LaunchKind::Program,
        }
    }

    #[test]
    fn links_and_programs_become_launchers_to_propose() {
        let translation = translated(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, titled(website("https://elgato.com"), "Elgato"))
                        .key(1, 0, open(r"C:\Tools\obs64.exe"))
                        .key(2, 0, open_app(r"D:\Games\Steam\steam.exe", "")),
                )
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(CTRL_C).ctrl()))),
        );
        let s = |text: &str| text.to_string();
        assert_eq!(
            actions(&yaml(&translation), 0),
            [
                (s("page_1_r0_c0"), s("app.launch:elgato-com")),
                (s("page_1_r0_c1"), s("app.launch:obs64")),
                (s("page_1_r0_c2"), s("app.launch:steam")),
            ]
        );
        assert_eq!(
            translation.launchers,
            [
                link("elgato-com", "https://elgato.com"),
                program("obs64", r"C:\Tools\obs64.exe"),
                program("steam", r"D:\Games\Steam\steam.exe"),
            ]
        );
        let doc = yaml(&translation);
        let labels: Vec<&str> = doc["pages"][0]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| b["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, ["Elgato", "Open", "Open Application"]);
        assert_eq!(reasons(&translation), []);
    }

    #[test]
    fn what_no_launcher_can_open_is_left_out() {
        let translation = translated(
            ProfileBuilder::v3().model("20GBA9901").page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(CTRL_C).ctrl()))
                    .key(1, 0, open("/Applications/Safari.app"))
                    .key(2, 0, open_app(r"C:\Tools\obs64.exe", "--startreplaybuffer"))
                    .key(3, 0, website("elgato.com"))
                    .key(4, 0, open(r"\\server\share\tool.exe")),
            ),
        );
        let lost = |target: &str| NoteReason::NotAWindowsTarget {
            target: target.into(),
        };
        assert_eq!(
            reasons(&translation),
            [
                lost("/Applications/Safari.app"),
                lost(r"C:\Tools\obs64.exe --startreplaybuffer"),
                lost("elgato.com"),
                lost(r"\\server\share\tool.exe"),
            ]
        );
        assert!(translation
            .notes
            .iter()
            .all(|note| note.kind == NoteKind::Lost));
        assert_eq!(translation.notes[0].position, Some((0, 1)));
        assert_eq!(
            translation.notes[0].reason.to_string(),
            "It opens `/Applications/Safari.app`, and a launcher opens only a web link or a \
             program on a Windows drive, without arguments."
        );
        assert!(translation.launchers.is_empty());
        assert_eq!(actions(&yaml(&translation), 0).len(), 1);
        // The report keeps the action as the profile wrote it.
        assert_eq!(
            report(&translation)["notes"][0]["action"]["Settings"]["path"],
            "\"/Applications/Safari.app\""
        );
    }

    #[test]
    fn a_target_the_user_has_uses_their_launcher() {
        let mut launchers = crate::launchers::default_launchers();
        launchers.push(LauncherEntry {
            name: plinth_domain::LauncherName::new("obs").unwrap(),
            target: crate::launchers::LaunchTarget::Program(r"C:\Tools\OBS64.exe".into()),
            args: Vec::new(),
            show: false,
        });
        let translation = translated_with(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, website("https://www.google.com"))
                        .key(1, 0, open(r"c:\tools\obs64.exe"))
                        // A link is the same only as it is written.
                        .key(2, 0, website("https://WWW.google.com"))
                        // `discord` is taken by a launcher of the list.
                        .key(3, 0, open(r"C:\Apps\Discord.exe")),
                )
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(CTRL_C).ctrl()))),
            launchers,
        );
        let s = |text: &str| text.to_string();
        assert_eq!(
            actions(&yaml(&translation), 0),
            [
                (s("page_1_r0_c0"), s("app.launch:browser")),
                (s("page_1_r0_c1"), s("app.launch:obs")),
                (s("page_1_r0_c2"), s("app.launch:google-com")),
                (s("page_1_r0_c3"), s("app.launch:discord-2")),
            ]
        );
        assert_eq!(
            translation.launchers,
            [
                link("google-com", "https://WWW.google.com"),
                program("discord-2", r"C:\Apps\Discord.exe"),
            ]
        );
    }

    #[test]
    fn launchers_get_names_of_their_own() {
        let long = format!(r"C:\Tools\{}.exe", "x".repeat(40));
        let translation = translated(
            ProfileBuilder::v3()
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, website("https://elgato.com/a"))
                        .key(1, 0, website("https://elgato.com/b"))
                        .key(2, 0, website("https://elgato.com/a"))
                        .key(3, 0, website("http://www.Help.Example.org:8080/x?y#z"))
                        .key(4, 0, open(r"C:\My Tools\Big App (x86).EXE"))
                        .key(0, 1, open(&long))
                        .key(1, 1, open(r"C:\Tools\.exe"))
                        .key(2, 1, open(r"C:\Tools\_dev_tool.exe"))
                        .key(3, 1, open(r"C:\Tools\notes"))
                        .key(4, 1, website("https://elgato.com")),
                )
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(CTRL_C).ctrl()))),
        );
        let names: Vec<String> = translation
            .launchers
            .iter()
            .map(|launcher| launcher.name.clone())
            .collect();
        assert_eq!(
            names,
            [
                "elgato-com".to_string(),
                "elgato-com-2".into(),
                "help-example-org".into(),
                "big-app--x86-".into(),
                "x".repeat(30),
                "launcher".into(),
                "dev_tool".into(),
                "notes".into(),
                "elgato-com-3".into(),
            ]
        );
        // The same target twice is one launcher.
        let doc = yaml(&translation);
        assert_eq!(actions(&doc, 0)[2].1, "app.launch:elgato-com");
        for name in &names {
            assert!(
                plinth_domain::LauncherName::new(name).is_some(),
                "{name} is a launcher name"
            );
        }
    }
}
