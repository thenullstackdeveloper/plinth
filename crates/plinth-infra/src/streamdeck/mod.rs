//! Stream Deck profiles (`.streamDeckProfile`) as Plinth templates: an
//! adapter of a foreign format. [`read_profile`] reads the ZIP, which is
//! untrusted input, within limits of size and number of files; [`translate`]
//! turns what it read into a template's YAML and says, note by note, what
//! was left out or changed. Neither writes anything: the template is
//! written, and checked with the loader, by whoever imports it.

mod keys;
pub mod model;
pub mod testing;
mod translate;
mod words;
mod yaml;
mod zip;

use std::fmt;

use plinth_application::TemplateError;
use plinth_domain::InvalidCode;

use crate::launchers::LauncherEntry;

pub use model::{SdAction, SdHotkey, SdOs, SdPage, SdProfile};
pub use translate::translate;
pub use zip::{read_profile, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_JSON_BYTES, MAX_PROFILE_BYTES};

/// Why a profile cannot be imported. Each message starts with a verb, so
/// the file's name goes before it: "`x.streamDeckProfile` is not a Stream
/// Deck profile".
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    /// Not a ZIP, or a ZIP without a profile's manifest.
    NotAProfile,
    /// A profile of a format Plinth does not read (`"1.0"`).
    Version(String),
    /// An entry whose path leaves the archive's folder (`../x`).
    OutsideFolder,
    /// More than [`MAX_ENTRIES`] entries.
    TooManyFiles,
    /// More than [`MAX_PROFILE_BYTES`], packed or unpacked.
    TooLarge,
    /// An entry of more than [`MAX_ENTRY_BYTES`], or a manifest of more
    /// than [`MAX_JSON_BYTES`].
    FileTooLarge,
    /// A file of the profile Plinth reads but cannot make sense of.
    BadFile { path: String, why: String },
    /// No page has a button Plinth can translate: `report` says what was
    /// left out, and why.
    NothingToImport { report: ReportOnly },
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::NotAProfile => write!(f, "is not a Stream Deck profile"),
            ProfileError::Version(version) => write!(
                f,
                "is a Stream Deck profile of version {version}, which Plinth cannot import yet"
            ),
            ProfileError::OutsideFolder => write!(f, "has a file outside its folder"),
            ProfileError::TooManyFiles => write!(f, "has too many files"),
            ProfileError::TooLarge => write!(f, "is too large to import"),
            ProfileError::FileTooLarge => write!(f, "has a file too large to import"),
            ProfileError::BadFile { path, why } => {
                write!(f, "has a file Plinth cannot read, `{path}`: {why}")
            }
            ProfileError::NothingToImport { .. } => write!(f, "has nothing Plinth can import"),
        }
    }
}

impl std::error::Error for ProfileError {}

/// What a translation is made for: the largest grid the panel takes, and
/// the launchers the user has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOptions {
    pub max_rows: u8,
    pub max_cols: u8,
    pub launchers: Vec<LauncherEntry>,
}

/// A profile as a template: the folder it goes in, its YAML and images,
/// what was left out or changed, the launchers it proposes, and the report
/// that goes next to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Translation {
    /// The template folder's name, from the profile's.
    pub folder_name: String,
    /// The template's title, from the profile's name.
    pub title: String,
    pub yaml: String,
    /// Each image's path in the folder and its bytes.
    pub images: Vec<(String, Vec<u8>)>,
    pub notes: Vec<Note>,
    pub launchers: Vec<ProposedLauncher>,
    /// `import-report.json`: the profile, its format and every note, with
    /// the action each one is about as the profile wrote it.
    pub report_json: String,
    /// The pages of the template.
    pub pages: u32,
    /// The buttons of its pages, the sidebar's left out.
    pub buttons: u32,
}

/// A profile with nothing to import, as its report: there is no template,
/// only what was left out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportOnly {
    /// The profile's name, or `Stream Deck` when it has none, as the
    /// report writes it.
    pub profile: String,
    /// The profile's name as a file's: the folder a template of it would
    /// go in.
    pub folder_name: String,
    pub notes: Vec<Note>,
    /// `import-report.json`, as an import writes it next to a template.
    pub report_json: String,
}

/// Something of the profile that the template leaves out or changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    /// The id of the template page where it was (`page_2`), or `"profile"`
    /// for the profile as a whole. With no template ([`ReportOnly`]), the
    /// id of its page before a page larger than the panel is split
    /// (`page_1`, `folder_1_p1`).
    pub page: String,
    /// Its cell in Plinth, `(row, col)`, when it was a button.
    pub position: Option<(u8, u8)>,
    /// What the user sees on it: its title, or the name of its action.
    pub title: String,
    pub reason: NoteReason,
    /// The action, as the profile wrote it, when it was one.
    pub action: Option<SdAction>,
}

/// Whether a note is about something left out or something changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    Lost,
    Changed,
}

impl NoteKind {
    /// `"lost"` or `"changed"`, as the report and the window write it.
    pub fn as_str(self) -> &'static str {
        match self {
            NoteKind::Lost => "lost",
            NoteKind::Changed => "changed",
        }
    }
}

/// Why something was left out or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteReason {
    /// An action of a plugin, which Plinth does not run (lost).
    Plugin { plugin: String, action: String },
    /// A Stream Deck action Plinth does not translate (lost).
    Unsupported { action: String },
    /// A shortcut whose key Plinth does not know (lost).
    UnknownKey { qt: i64, vk: i64 },
    /// A shortcut with more than one key combination: the first is kept
    /// (changed).
    ExtraHotkeys,
    /// A shortcut whose Cmd became Ctrl (changed).
    CmdBecameCtrl { original: String },
    /// The profile's default page, which had buttons (lost).
    DefaultPageIgnored,
    /// A page left with nothing to import (lost).
    EmptyPage,
    /// A controller of dials or of a touch strip, with actions (lost).
    Dial,
    /// A folder no key of the template opens (lost).
    OrphanFolder,
    /// A key that went to the page `index` of the profile, from 1, which
    /// the template does not have (lost).
    GoToMissing { index: u32 },
    /// A multi action that cannot be a button's `steps`, and `why` (lost).
    StepsDontFit { why: StepsProblem },
    /// A shortcut of two states whose second state pressed another key:
    /// both press the first one (changed).
    ToggleSecondKey,
    /// An image the button cannot have, and `why`: it is not in the
    /// profile, or not an image a button takes (changed).
    ImageRejected { why: ImageRejection },
    /// An image past the template's 64 images or 16 MiB (changed).
    ImageLimit,
    /// A key that opens `target`, which is not a web link or a program on a
    /// Windows drive without arguments, so no launcher can open it (lost).
    NotAWindowsTarget { target: String },
}

/// Why a multi action cannot be the `steps` of a button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepsProblem {
    /// One of its actions is not written as an action.
    UnreadableAction,
    /// A shortcut whose key Plinth does not know.
    UnknownKey { qt: i64, vk: i64 },
    /// A shortcut Plinth knows and cannot send.
    NotSendable(TemplateError),
    /// A wait that does not say how long it is.
    UnreadableWait,
    /// `action` is not a shortcut or a wait.
    OtherAction { action: String },
    /// Nothing in it sends a key.
    NoKeys,
    /// What the panel refuses of any `steps`.
    Rule(InvalidCode),
}

/// Why a button cannot have the image its key had. `path` is as the profile
/// writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageRejection {
    NotInTheProfile {
        path: String,
    },
    /// Its name is not the one of an image a button takes.
    UnknownFormat {
        path: String,
    },
    /// What the panel refuses of any image.
    Rule(InvalidCode),
}

/// After "it": "it sends no keys".
impl fmt::Display for StepsProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StepsProblem::UnreadableAction => write!(f, "has an action Plinth cannot read"),
            StepsProblem::UnknownKey { qt, vk } => write!(
                f,
                "has a shortcut whose key Plinth does not know (Qt key {qt}, virtual key {vk})"
            ),
            StepsProblem::NotSendable(why) => {
                write!(f, "has a shortcut Plinth cannot send ({why})")
            }
            StepsProblem::UnreadableWait => write!(f, "has a wait Plinth cannot read"),
            StepsProblem::OtherAction { action } => {
                write!(
                    f,
                    "has an action that is not a shortcut or a wait ({action})"
                )
            }
            StepsProblem::NoKeys => write!(f, "sends no keys"),
            StepsProblem::Rule(code) => write!(f, "{code}"),
        }
    }
}

impl fmt::Display for ImageRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageRejection::NotInTheProfile { path } => {
                write!(f, "`{path}` is not in the profile")
            }
            ImageRejection::UnknownFormat { path } => {
                write!(f, "`{path}` is not a PNG, WebP, JPEG, GIF or SVG file")
            }
            ImageRejection::Rule(code) => write!(f, "{code}"),
        }
    }
}

/// A sentence in English, as `import-report.json` keeps it.
impl fmt::Display for NoteReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoteReason::Plugin { plugin, action } => {
                write!(
                    f,
                    "An action of the plugin {plugin} ({action}): Plinth does not run plugins."
                )
            }
            NoteReason::Unsupported { action } => {
                write!(
                    f,
                    "A Stream Deck action Plinth cannot translate yet ({action})."
                )
            }
            NoteReason::UnknownKey { qt, vk } => {
                write!(
                    f,
                    "A key Plinth does not know (Qt key {qt}, virtual key {vk})."
                )
            }
            NoteReason::ExtraHotkeys => {
                write!(
                    f,
                    "It had more than one key combination: only the first is kept."
                )
            }
            NoteReason::CmdBecameCtrl { original } => write!(
                f,
                "Its Cmd became Ctrl (it was {original}): a shortcut of a macOS app may do \
                 something else here."
            ),
            NoteReason::DefaultPageIgnored => {
                write!(f, "The profile's default page is not imported.")
            }
            NoteReason::EmptyPage => {
                write!(
                    f,
                    "The page had nothing Plinth can import, so it is left out."
                )
            }
            NoteReason::Dial => write!(f, "Dials and touch strips are not imported."),
            NoteReason::OrphanFolder => {
                write!(
                    f,
                    "No key of the template opens this folder, so it is left out."
                )
            }
            NoteReason::GoToMissing { index } => {
                write!(
                    f,
                    "It went to page {index}, which the template does not have."
                )
            }
            NoteReason::StepsDontFit { why } => {
                write!(
                    f,
                    "Its multi action does not fit in a button's steps: it {why}."
                )
            }
            NoteReason::ToggleSecondKey => write!(
                f,
                "Its second state pressed another key: both states \
                 press the first one."
            ),
            NoteReason::ImageRejected { why } => write!(f, "Its image is left out: {why}."),
            NoteReason::ImageLimit => write!(
                f,
                "Its image is left out: the template's images would \
                 exceed 64 files or 16 MiB."
            ),
            NoteReason::NotAWindowsTarget { target } => write!(
                f,
                "It opens `{target}`, and a launcher opens only a web link or a program on a \
                 Windows drive, without arguments."
            ),
        }
    }
}

impl NoteReason {
    /// Whether it is about something left out or something changed.
    pub fn kind(&self) -> NoteKind {
        match self {
            NoteReason::ExtraHotkeys
            | NoteReason::CmdBecameCtrl { .. }
            | NoteReason::ToggleSecondKey
            | NoteReason::ImageRejected { .. }
            | NoteReason::ImageLimit => NoteKind::Changed,
            NoteReason::Plugin { .. }
            | NoteReason::Unsupported { .. }
            | NoteReason::UnknownKey { .. }
            | NoteReason::DefaultPageIgnored
            | NoteReason::EmptyPage
            | NoteReason::Dial
            | NoteReason::OrphanFolder
            | NoteReason::GoToMissing { .. }
            | NoteReason::StepsDontFit { .. }
            | NoteReason::NotAWindowsTarget { .. } => NoteKind::Lost,
        }
    }
}

/// A launcher the template needs: a link or a program, which the user
/// accepts one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedLauncher {
    pub name: String,
    pub target: String,
    pub kind: LaunchKind,
}

/// What a proposed launcher opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchKind {
    Link,
    Program,
}
