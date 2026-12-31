//! The section of Plinth settings that changes what the buttons do. The page
//! keeps the draft; here the template is opened, the draft judged, by loading
//! what would be written, and written once it is saved.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::theme_css::{button_vars, theme_vars};
use plinth_application::{
    changes, seem_the_same, tells, AppFollow, ApplicationsStore, Association, Cell, Clock,
    ConfigStore, EditAction, EditButton, EditError, EditFace, EditFolder, EditPage, EditStep,
    EditTemplate, GameKeybindProvider, InputSender, KeyLabels, Launchers, Look, OnPanel, Picture,
    PictureProblem, Place, ReadProblem, Seen, StoreError, TemplateError, ThemeVar,
};
use plinth_domain::theme::Tone;
use plinth_domain::{
    button_failures, needs_the_ground, Action, AppAction, ComponentId, DeckId, Ground, ImageKind,
    ImageOrigin, ImagePath, ImageUse, InvalidCode, LanguageTag, Location, NamedIcon, PanelSize,
    Template, Theme, ThemeOverrides, TokenPath, STYLE_TOKENS,
};
use plinth_infra::icon_library;
use plinth_infra::image_import::{picked, resolve, NewPicture, Resolved};
use plinth_infra::key_labels::labels_of;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateAssets, TemplateDir, TemplatePackage};
use plinth_infra::template_edit::{edited, open, Revision};
use plinth_infra::template_fs::{style_of, FsTemplateSource};
use plinth_infra::template_text::EditLanguages;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::commands::{AppPanel, ContrastFailureDto, PANEL_CHANGED_EVENT, SETTINGS_CHANGED_EVENT};
use crate::data_uri;
use crate::displays::in_turn;
use crate::import::pick_picture_file;
use crate::panel::{Panel, DESKTOP_FALLBACK_TEMPLATE, PANEL_SIZE};
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{parse_template_key, Refusal, TemplateFolders, TemplateSource};
use crate::tray::{choose_template, open_settings_window, rebuild_templates_menu, template_label};
use crate::window::SETTINGS_WINDOW_LABEL;

/// Sent to the settings when something would lose what is not saved, with what
/// comes after ([`AfterClose`]): the page asks first.
pub const CLOSE_ASKED_EVENT: &str = "settings-close-asked";

/// The side of a key where the most of them fit.
const SMALLEST_KEY: u16 = 64;

/// How many templates stay open: the page asks for one at a time, and one it
/// has just left may still be saved.
const KEPT: usize = 4;

/// How many bytes of the texts a template had before are kept, to undo what was
/// saved: hundreds of saves of the largest templates there are. Their pictures
/// are files, and are not in it.
const KEPT_BEFORE: usize = 16 * 1024 * 1024;

/// How many icons the page is given at a time.
const ICONS_AT_A_TIME: usize = 96;

/// Where a button is, as the page has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlaceDto {
    Page {
        folder: Option<String>,
        page: String,
    },
    Sidebar,
}

/// A step of a macro, as the page has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EditStepDto {
    Keys {
        keys: Vec<String>,
        hold_ms: Option<u32>,
    },
    Wait {
        ms: u32,
    },
    App {
        action: String,
    },
    Other {
        action: String,
    },
}

/// What a gesture does, as the page has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EditActionDto {
    Keys {
        keys: Vec<String>,
    },
    Steps {
        steps: Vec<EditStepDto>,
    },
    Hold {
        key: String,
    },
    Repeat {
        keys: Vec<String>,
        every_ms: u32,
    },
    Loop {
        steps: Vec<EditStepDto>,
        as_keys: bool,
        every_ms: u32,
    },
    App {
        action: String,
    },
    Other {
        action: String,
    },
}

/// A picture of a button, as the page has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PictureDto {
    Named { name: String },
    File { path: String },
    New { id: u64 },
}

/// How a button looks, or one of its states, as the page has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookDto {
    pub icon: Option<PictureDto>,
    pub image: Option<PictureDto>,
    pub hide_label: bool,
    pub tone: Option<String>,
    pub style: BTreeMap<String, String>,
    pub sublabel: Option<String>,
}

/// What a button shows and sends in one of its states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditFaceDto {
    pub value: String,
    pub label: Option<String>,
    pub label_language: Option<String>,
    pub tap: Option<EditActionDto>,
    pub look: LookDto,
}

/// Whether the panel shows a button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OnPanelDto {
    Shown,
    NoLauncher { name: String },
    LeadsNowhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditButtonDto {
    pub id: String,
    pub place: PlaceDto,
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
    pub label: String,
    pub label_language: Option<String>,
    pub tap: Option<EditActionDto>,
    pub long_press: Option<EditActionDto>,
    pub double_tap: Option<EditActionDto>,
    pub faces: Vec<EditFaceDto>,
    pub shows: bool,
    pub look: LookDto,
    pub copy_of: Option<String>,
    pub keys_language: Option<String>,
    pub changes_every_language: bool,
    pub on_panel: OnPanelDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPageDto {
    pub place: PlaceDto,
    pub name: Option<String>,
    pub rows: u16,
    pub cols: u16,
    pub min_rows: u16,
    pub min_cols: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditFolderDto {
    pub id: String,
    pub name: Option<String>,
    pub parent: Option<String>,
}

/// A template as the page edits it, and as it gives it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditTemplateDto {
    pub pages: Vec<EditPageDto>,
    pub folders: Vec<EditFolderDto>,
    pub buttons: Vec<EditButtonDto>,
    pub long_press_ms: u32,
    pub double_tap_ms: u32,
}

impl From<Place> for PlaceDto {
    fn from(place: Place) -> Self {
        match place {
            Place::Page { folder, page } => Self::Page { folder, page },
            Place::Sidebar => Self::Sidebar,
        }
    }
}

impl From<PlaceDto> for Place {
    fn from(place: PlaceDto) -> Self {
        match place {
            PlaceDto::Page { folder, page } => Self::Page { folder, page },
            PlaceDto::Sidebar => Self::Sidebar,
        }
    }
}

impl From<EditStep> for EditStepDto {
    fn from(step: EditStep) -> Self {
        match step {
            EditStep::Keys { keys, hold_ms } => Self::Keys { keys, hold_ms },
            EditStep::Wait(ms) => Self::Wait { ms },
            EditStep::App(action) => Self::App { action },
            EditStep::Other(action) => Self::Other { action },
        }
    }
}

impl From<EditStepDto> for EditStep {
    fn from(step: EditStepDto) -> Self {
        match step {
            EditStepDto::Keys { keys, hold_ms } => Self::Keys { keys, hold_ms },
            EditStepDto::Wait { ms } => Self::Wait(ms),
            EditStepDto::App { action } => Self::App(action),
            EditStepDto::Other { action } => Self::Other(action),
        }
    }
}

impl From<Picture> for PictureDto {
    fn from(picture: Picture) -> Self {
        match picture {
            Picture::Named(name) => Self::Named { name },
            Picture::File(path) => Self::File { path },
            Picture::New(id) => Self::New { id },
        }
    }
}

impl From<PictureDto> for Picture {
    fn from(picture: PictureDto) -> Self {
        match picture {
            PictureDto::Named { name } => Self::Named(name),
            PictureDto::File { path } => Self::File(path),
            PictureDto::New { id } => Self::New(id),
        }
    }
}

impl From<Look> for LookDto {
    fn from(look: Look) -> Self {
        Self {
            icon: look.icon.map(Into::into),
            image: look.image.map(Into::into),
            hide_label: look.hide_label,
            tone: look.tone,
            style: look.style,
            sublabel: look.sublabel,
        }
    }
}

impl From<LookDto> for Look {
    fn from(look: LookDto) -> Self {
        Self {
            icon: look.icon.map(Into::into),
            image: look.image.map(Into::into),
            hide_label: look.hide_label,
            tone: look.tone,
            style: look.style,
            sublabel: look.sublabel,
        }
    }
}

/// Each of `all`, as the other side has it.
fn each<A, B: From<A>>(all: Vec<A>) -> Vec<B> {
    all.into_iter().map(B::from).collect()
}

impl From<EditAction> for EditActionDto {
    fn from(action: EditAction) -> Self {
        match action {
            EditAction::Keys(keys) => Self::Keys { keys },
            EditAction::Steps(steps) => Self::Steps { steps: each(steps) },
            EditAction::Hold(key) => Self::Hold { key },
            EditAction::Repeat { keys, every_ms } => Self::Repeat { keys, every_ms },
            EditAction::Loop {
                steps,
                as_keys,
                every_ms,
            } => Self::Loop {
                steps: each(steps),
                as_keys,
                every_ms,
            },
            EditAction::App(action) => Self::App { action },
            EditAction::Other(action) => Self::Other { action },
        }
    }
}

impl From<EditActionDto> for EditAction {
    fn from(action: EditActionDto) -> Self {
        match action {
            EditActionDto::Keys { keys } => Self::Keys(keys),
            EditActionDto::Steps { steps } => Self::Steps(each(steps)),
            EditActionDto::Hold { key } => Self::Hold(key),
            EditActionDto::Repeat { keys, every_ms } => Self::Repeat { keys, every_ms },
            EditActionDto::Loop {
                steps,
                as_keys,
                every_ms,
            } => Self::Loop {
                steps: each(steps),
                as_keys,
                every_ms,
            },
            EditActionDto::App { action } => Self::App(action),
            EditActionDto::Other { action } => Self::Other(action),
        }
    }
}

impl From<EditButton> for EditButtonDto {
    fn from(button: EditButton) -> Self {
        let tag = |language: Option<LanguageTag>| language.map(|tag| tag.as_str().to_string());
        Self {
            id: button.id,
            place: button.place.into(),
            row: button.cell.row,
            col: button.cell.col,
            row_span: button.cell.row_span,
            col_span: button.cell.col_span,
            label: button.label,
            label_language: tag(button.label_language),
            tap: button.tap.map(Into::into),
            long_press: button.long_press.map(Into::into),
            double_tap: button.double_tap.map(Into::into),
            faces: button
                .faces
                .into_iter()
                .map(|face| EditFaceDto {
                    value: face.value,
                    label: face.label,
                    label_language: tag(face.label_language),
                    tap: face.tap.map(Into::into),
                    look: face.look.into(),
                })
                .collect(),
            shows: button.shows,
            look: button.look.into(),
            copy_of: button.copy_of,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            on_panel: match button.on_panel {
                OnPanel::Shown => OnPanelDto::Shown,
                OnPanel::NoLauncher(name) => OnPanelDto::NoLauncher { name },
                OnPanel::LeadsNowhere => OnPanelDto::LeadsNowhere,
            },
        }
    }
}

impl From<EditButtonDto> for EditButton {
    fn from(button: EditButtonDto) -> Self {
        let tag = |tag: Option<String>| tag.and_then(|tag| LanguageTag::parse(&tag).ok());
        Self {
            id: button.id,
            place: button.place.into(),
            cell: Cell {
                row: button.row,
                col: button.col,
                row_span: button.row_span,
                col_span: button.col_span,
            },
            label: button.label,
            label_language: tag(button.label_language),
            tap: button.tap.map(Into::into),
            long_press: button.long_press.map(Into::into),
            double_tap: button.double_tap.map(Into::into),
            faces: button
                .faces
                .into_iter()
                .map(|face| EditFace {
                    value: face.value,
                    label: face.label,
                    label_language: tag(face.label_language),
                    tap: face.tap.map(Into::into),
                    look: face.look.into(),
                })
                .collect(),
            shows: button.shows,
            look: button.look.into(),
            copy_of: button.copy_of,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            on_panel: match button.on_panel {
                OnPanelDto::Shown => OnPanel::Shown,
                OnPanelDto::NoLauncher { name } => OnPanel::NoLauncher(name),
                OnPanelDto::LeadsNowhere => OnPanel::LeadsNowhere,
            },
        }
    }
}

impl From<EditTemplate> for EditTemplateDto {
    fn from(template: EditTemplate) -> Self {
        Self {
            pages: template
                .pages
                .into_iter()
                .map(|page| EditPageDto {
                    place: page.place.into(),
                    name: page.name,
                    rows: page.rows,
                    cols: page.cols,
                    min_rows: page.min_rows,
                    min_cols: page.min_cols,
                })
                .collect(),
            folders: template
                .folders
                .into_iter()
                .map(|folder| EditFolderDto {
                    id: folder.id,
                    name: folder.name,
                    parent: folder.parent,
                })
                .collect(),
            buttons: each(template.buttons),
            long_press_ms: template.long_press_ms,
            double_tap_ms: template.double_tap_ms,
        }
    }
}

impl From<EditTemplateDto> for EditTemplate {
    fn from(template: EditTemplateDto) -> Self {
        Self {
            pages: template
                .pages
                .into_iter()
                .map(|page| EditPage {
                    place: page.place.into(),
                    name: page.name,
                    rows: page.rows,
                    cols: page.cols,
                    min_rows: page.min_rows,
                    min_cols: page.min_cols,
                })
                .collect(),
            folders: template
                .folders
                .into_iter()
                .map(|folder| EditFolder {
                    id: folder.id,
                    name: folder.name,
                    parent: folder.parent,
                })
                .collect(),
            buttons: each(template.buttons),
            long_press_ms: template.long_press_ms,
            double_tap_ms: template.double_tap_ms,
        }
    }
}

/// An image of a button, small: `mask` says it is one Plinth brings, drawn in
/// the colour of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditorImageDto {
    pub uri: String,
    pub mask: bool,
    #[serde(flatten)]
    pub copies: CopiesDto,
}

/// The copy of an image that moves, standing still, which the page draws in its
/// place when the user chose so, as the panel does. One that does not move, or
/// cannot be so, has none. The slowed one is as heavy as the image, so the page
/// asks for it only when it draws it ([`slowed_pictures`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CopiesDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still: Option<String>,
}

impl CopiesDto {
    fn of(kind: ImageKind, animated: bool, bytes: &[u8]) -> Self {
        if !animated {
            return Self::default();
        }
        Self {
            still: data_uri::still_of(kind, bytes),
        }
    }
}

/// The template on the panel, to edit it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorDto {
    /// `None` for the one compiled into Plinth.
    pub key: Option<String>,
    pub label: String,
    /// Whether it is one of the user's, which is written where it is.
    pub own: bool,
    /// How the copy one of Plinth is saved in would be called now.
    pub copy_name: Option<String>,
    pub template: EditTemplateDto,
    /// The most rows and columns a page can have on the panel, and in the
    /// window, and the most buttons its sidebar can.
    pub max_rows: u32,
    pub max_cols: u32,
    pub window_rows: u32,
    pub window_cols: u32,
    pub max_sidebar: u32,
    /// Names the text it was read from.
    pub revision: u64,
    /// The texts a draft can be made of: that one, and those it comes from by
    /// saving here, with nobody else in between.
    pub bases: Vec<u64>,
    /// Those of its buttons, by what the template writes.
    pub images: BTreeMap<String, EditorImageDto>,
    /// What a button can open, in the order of the list.
    pub launchers: Vec<LauncherDto>,
    /// Why it can only be looked at, if so.
    pub read_only: Option<ReasonDto>,
}

/// Something a button can open; it is not `shown` when it is not on this
/// computer, or the user hid it, and then its buttons are not on the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherDto {
    pub name: String,
    pub shown: bool,
}

/// What is wrong with a draft, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProblemDto {
    pub reason: &'static str,
    pub message: String,
    pub original: Option<String>,
    pub button: Option<String>,
    /// The state of the button it is in, counting from 0, as in the draft.
    pub face: Option<usize>,
    pub gesture: Option<&'static str>,
    pub step: Option<usize>,
}

/// What was saved: the template is that one now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDto {
    pub key: String,
    pub label: String,
    pub revision: u64,
    /// Why the panel, which shows another one now, could not show it.
    pub not_shown: Option<ReasonDto>,
    /// The applications that go on with the one it is a copy of.
    pub still: Option<StillDto>,
    /// The file each new picture is now, by its number.
    pub pictures: BTreeMap<u64, String>,
    /// Why the file of a template that is a folder now is still there.
    pub left: Option<ReasonDto>,
}

/// Applications that go on with the template of Plinth a copy was made of, as
/// people call them, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StillDto {
    pub applications: Vec<String>,
    pub reason: ReasonDto,
}

/// Why a draft was not saved; `changed` when its file is not as it was opened,
/// which the user can answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotSavedDto {
    #[serde(flatten)]
    pub reason: ReasonDto,
    pub changed: bool,
    /// The name of the folder the template would be, which the user has to accept.
    pub becomes_folder: Option<String>,
}

impl NotSavedDto {
    fn new(error: &EditError, reason: ReasonDto) -> Self {
        Self {
            reason,
            changed: *error == EditError::Changed,
            becomes_folder: match error {
                EditError::NeedsFolder(folder) => Some(folder.clone()),
                _ => None,
            },
        }
    }
}

/// A template as it was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub key: Option<String>,
    /// What its file has.
    pub revision: Revision,
    /// What a draft is made of and written over: that, or what the file had
    /// before something was saved here, when that is undone.
    pub base: Revision,
    pub assets: TemplateAssets,
    pub languages: EditLanguages,
    /// What the changes of a draft are counted from.
    pub template: EditTemplate,
    /// The one its colours are of: no change here is of it.
    pub theme: Theme,
    /// Whether it has a picture behind the whole panel, its sidebar too.
    pub panel_image: bool,
}

/// A text a template had, with the languages it was shown in.
type Before = Arc<(Revision, EditLanguages)>;

/// A template the page has open, by its number, and the texts it comes from,
/// the oldest first.
#[derive(Debug)]
struct Kept {
    number: u64,
    opened: Arc<Opened>,
    before: Vec<(u64, Before)>,
}

impl Kept {
    /// What comes before the one that follows it: its own text too.
    fn and_itself(&self) -> Vec<(u64, Before)> {
        let Opened {
            revision,
            languages,
            ..
        } = &*self.opened;
        let mut before = self.before.clone();
        before.push((self.number, Arc::new((revision.clone(), languages.clone()))));
        let size = |all: &[(u64, Before)]| -> usize {
            all.iter().map(|(_, text)| text.0.text().len()).sum()
        };
        while before.len() > 1 && size(&before) > KEPT_BEFORE {
            before.remove(0);
        }
        before
    }
}

/// The templates the page has open: the last number given, and those it still
/// has.
#[derive(Debug, Default)]
pub struct OpenedTemplates(Mutex<(u64, Vec<Kept>)>);

impl OpenedTemplates {
    /// Keeps one read from its file. Read again as it was, it is the same one;
    /// if its file is another one now, nothing of before can be gone back to.
    fn read(&self, opened: Opened) -> u64 {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        let latest = all.iter().rposition(|kept| kept.opened.key == opened.key);
        let same = latest.filter(|at| all[*at].opened.revision == opened.revision);
        let Some(at) = same else {
            return Self::push(last, all, opened, Vec::new());
        };
        if all[at].opened.languages != opened.languages {
            let before = all[at].and_itself();
            return Self::push(last, all, opened, before);
        }
        let mut kept = all.remove(at);
        let number = kept.number;
        kept.opened = Arc::new(opened);
        all.push(kept);
        number
    }

    /// Keeps what was saved from the draft of the one of number `from`.
    fn saved(&self, from: u64, opened: Opened) -> u64 {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        let from = all.iter().find(|kept| kept.number == from);
        let before = from.map(Kept::and_itself).unwrap_or_default();
        Self::push(last, all, opened, before)
    }

    fn push(
        last: &mut u64,
        all: &mut Vec<Kept>,
        opened: Opened,
        before: Vec<(u64, Before)>,
    ) -> u64 {
        *last += 1;
        all.push(Kept {
            number: *last,
            opened: Arc::new(opened),
            before,
        });
        if all.len() > KEPT {
            all.remove(0);
        }
        *last
    }

    /// The numbers of the texts a draft of `revision` can be made of.
    fn bases(&self, revision: u64) -> Vec<u64> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = state.1.iter().find(|kept| kept.number == revision);
        let before = kept.into_iter().flat_map(|kept| &kept.before);
        before
            .map(|(number, _)| *number)
            .chain([revision])
            .collect()
    }

    /// The one of number `revision`, of the template `key`, for a draft made of
    /// the text of number `base`.
    fn get(&self, key: Option<&str>, revision: u64, base: u64) -> Result<Arc<Opened>, EditError> {
        let (opened, before) = {
            let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let mut all = state.1.iter();
            let kept = all
                .find(|kept| kept.number == revision && kept.opened.key.as_deref() == key)
                .ok_or(EditError::Changed)?;
            let opened = Arc::clone(&kept.opened);
            if base == revision {
                return Ok(opened);
            }
            let before = kept.before.iter().find(|(number, _)| *number == base);
            let (_, before) = before.ok_or(EditError::OriginalGone)?;
            (opened, Arc::clone(before))
        };
        let (text, languages) = &*before;
        let package = TemplatePackage {
            yaml: text.text().to_string(),
            assets: opened.assets.clone(),
        };
        Ok(Arc::new(Opened {
            template: open(&package, languages)?.template,
            base: text.clone(),
            languages: languages.clone(),
            ..(*opened).clone()
        }))
    }
}

/// What says what is written on the keys, on the running platform. Only Windows
/// is read; elsewhere every key is shown by its name in the format.
#[cfg(target_os = "windows")]
fn platform_key_labels() -> impl KeyLabels {
    plinth_infra::key_labels::WindowsKeyLabels::default()
}

#[cfg(not(target_os = "windows"))]
fn platform_key_labels() -> impl KeyLabels {
    plinth_infra::key_labels::NoKeyLabels
}

/// What is written on the keys of the keyboard in use, by their names in a
/// template.
#[tauri::command]
pub async fn key_labels() -> BTreeMap<String, String> {
    labels_of(&platform_key_labels())
}

/// What would lose the changes that are not saved, and is done once the user
/// has said what to do with them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AfterClose {
    /// The settings close.
    Close,
    /// Plinth ends.
    Quit,
    /// Another template goes on the panel.
    Template { key: String },
}

/// Whether the page has changes that are not saved.
#[derive(Debug, Default)]
pub struct Unsaved(AtomicBool);

impl Unsaved {
    pub fn set(&self, unsaved: bool) {
        self.0.store(unsaved, Ordering::Release);
    }

    /// Whether what would lose them has to be asked first.
    pub fn holds(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Asks what to do with the changes that are not saved before `then`, with the
/// settings in front. Returns whether there are any: with none, nothing is
/// asked, and whoever calls goes on.
pub(crate) fn asks_first<R: Runtime>(app: &AppHandle<R>, then: AfterClose) -> bool {
    if !app.state::<Unsaved>().holds() {
        return false;
    }
    open_settings_window(app);
    if let Err(e) = app.emit(CLOSE_ASKED_EVENT, &then) {
        eprintln!("plinth: could not ask about the unsaved changes: {e}");
    }
    true
}

/// The page says whether it has changes that are not saved.
#[tauri::command]
pub fn editor_unsaved(unsaved: bool, state: State<'_, Unsaved>) {
    state.set(unsaved);
}

/// Nothing is left to save, or it was let go: does `then`.
#[tauri::command]
pub async fn close_settings(then: AfterClose, app: AppHandle) -> Result<(), String> {
    app.state::<Unsaved>().set(false);
    match then {
        AfterClose::Close => {
            if let Some(window) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
                window.close().map_err(|e| e.to_string())?;
            }
        }
        AfterClose::Quit => app.exit(0),
        AfterClose::Template { key } => choose_template(&app, &key),
    }
    Ok(())
}

/// `package` as a template, images included.
fn load(package: &TemplatePackage) -> Result<Template, TemplateError> {
    FsTemplateSource::new(StaticKeybindProvider::none().catalog())?.load_package(package)
}

fn read(folders: &TemplateFolders, key: Option<&str>) -> Result<TemplatePackage, TemplateError> {
    match key {
        Some(key) => folders.read(key),
        None => Ok(TemplatePackage::single_file(DESKTOP_FALLBACK_TEMPLATE)),
    }
}

/// What the panel has to say of a template that is edited, asked at once so
/// that it is let go before anything is read.
pub struct Situation {
    /// The key of the one on it.
    pub on_panel: Option<String>,
    pub size: PanelSize,
    pub locked: bool,
}

impl Situation {
    pub fn of<I, P, C, S>(panel: &Panel<I, P, C, S>) -> Self
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        Self {
            on_panel: panel.template_name().map(str::to_string),
            size: panel.size(),
            locked: panel.is_locked(),
        }
    }
}

/// A draft that can be written.
#[derive(Debug)]
pub struct Checked {
    pub package: TemplatePackage,
    pub template: EditTemplate,
    /// Why the panel could not show it, which only counts if it is not on it.
    pub not_shown: Option<EditError>,
    /// The file each of its new pictures is, by its number.
    pub pictures: BTreeMap<u64, String>,
}

impl Checked {
    /// It is written as the template `name` of `user`: its pictures are read from
    /// there from now on. If it is gone already they are still as they were.
    fn is_in(&mut self, user: &TemplateDir, name: &str) {
        if let Ok(package) = user.read(name) {
            self.package.assets = package.assets;
        }
    }

    /// How it went to put it on the panel. It is written by then, so what the
    /// panel says against it is told along with it, not as a failure to save.
    fn put(&mut self, put: Result<(), Refusal>) {
        if let Err(why) = put {
            self.not_shown = Some(not_put(why));
        }
    }
}

/// What `opened` would be with `draft`, once it says what the draft does,
/// loads and fits the panel. Each of `pictures`, the new ones, has by then the
/// file it would be, and none is written.
pub fn check(
    opened: &Opened,
    draft: &EditTemplate,
    situation: &Situation,
    pictures: &BTreeMap<u64, Arc<NewPicture>>,
) -> Result<Checked, EditError> {
    if let Some(name) = emptied_page(draft) {
        return Err(EditError::EmptyPage(name));
    }
    named_and_with_an_action(&opened.template, draft)?;
    let Resolved {
        template: draft,
        files,
        names,
    } = resolve(draft, &opened.assets, pictures)?;
    let draft = &draft;
    let asked = changes(&opened.template, draft);
    let yaml = edited(&opened.base, &asked, &opened.languages)?;
    let package = TemplatePackage {
        yaml,
        assets: opened.assets.clone().with_new(files),
    };
    let loaded = load(&package).map_err(|error| cut_off(error, draft))?;
    let template = open(&package, &opened.languages)?.template;
    if !changes(&template, draft).is_empty() || !as_dressed_as(&template, draft) {
        return Err(EditError::NotWhatWasAsked);
    }
    let is_on_panel = situation.on_panel == opened.key;
    if is_on_panel && situation.locked && !has_a_lock(&loaded) {
        return Err(EditError::NoUnlock);
    }
    let fits = loaded.check_fit_keys(situation.size, SMALLEST_KEY);
    let not_shown = fits.err().map(|why| EditError::DoesNotFit(Box::new(why)));
    match not_shown {
        Some(why) if is_on_panel => Err(why),
        not_shown => Ok(Checked {
            package,
            template,
            not_shown,
            pictures: names
                .into_iter()
                .map(|(id, path)| (id, path.as_str().to_string()))
                .collect(),
        }),
    }
}

/// Whether each button of `template` looks as the one of `draft`, and each of its
/// states is as there. What has no change of its own to be written with, or was
/// written over another button, would be lost in silence.
fn as_dressed_as(template: &EditTemplate, draft: &EditTemplate) -> bool {
    // A name that was taken away is in no language.
    let faces = |button: &EditButton| -> Vec<EditFace> {
        let mut faces = button.faces.clone();
        for face in &mut faces {
            face.label_language = face.label.as_ref().and(face.label_language.take());
        }
        faces
    };
    draft.buttons.iter().all(|one| {
        let there = template.buttons.iter().find(|button| button.id == one.id);
        there.is_some_and(|there| {
            there.look == one.look
                && there.shows == one.shows
                && there.label_language == one.label_language
                && faces(there) == faces(one)
        })
    })
}

/// The page of `draft` left without buttons, which no template can have, by its
/// name.
fn emptied_page(draft: &EditTemplate) -> Option<String> {
    draft.pages.iter().find_map(|page| {
        let Place::Page { page: id, .. } = &page.place else {
            return None;
        };
        let has_some = draft.buttons.iter().any(|one| one.place == page.place);
        (!has_some).then(|| page.name.clone().unwrap_or_else(|| id.clone()))
    })
}

/// `error` as people understand it when it is that a folder of `draft` cannot
/// be opened or left: by its name, and not by the actions that would do it.
fn cut_off(error: TemplateError, draft: &EditTemplate) -> EditError {
    let named = |id: &str| {
        let folder = draft.folders.iter().find(|folder| folder.id == id);
        let name = folder.and_then(|folder| folder.name.clone());
        name.unwrap_or_else(|| id.to_string())
    };
    if let TemplateError::Invalid(invalid) = &error {
        match &invalid.code {
            InvalidCode::FolderUnreachable(folder) => {
                return EditError::NoWayIn(named(folder.as_str()));
            }
            InvalidCode::FolderWithoutExit(view) => {
                if let DeckId::Folder(folder) = view.deck() {
                    return EditError::NoWayOut(named(folder.as_str()));
                }
            }
            _ => {}
        }
    }
    EditError::Template(error)
}

/// What the format lets through and a button of the editor does not: a new one
/// without a name or an action, and a name left empty. A copy is judged by what
/// it is a copy of.
fn named_and_with_an_action(from: &EditTemplate, draft: &EditTemplate) -> Result<(), EditError> {
    let old = |id: &str| from.buttons.iter().find(|old| old.id == id);
    for button in &draft.buttons {
        let was = old(&button.id).or_else(|| old(button.copy_of.as_deref()?));
        let is_empty = button.label.trim().is_empty();
        if is_empty && was.is_none_or(|was| was.label != button.label) {
            return Err(EditError::NoName(button.id.clone()));
        }
        let had_none = was.is_some_and(|was| was.tap.is_none());
        if button.tap.is_none() && !button.shows && !had_none {
            return Err(EditError::NoAction(button.id.clone()));
        }
    }
    Ok(())
}

fn has_a_lock(template: &Template) -> bool {
    template
        .views()
        .flat_map(|view| view.page().components())
        .chain(&template.sidebar().components)
        .any(|button| matches!(button.action, Some(Action::App(AppAction::ToggleLock))))
}

/// Marks each button of `template` the panel does not show, and gives the icon
/// and the image of each one and of each of its states, by what the template
/// writes.
fn dress(
    template: &mut EditTemplate,
    loaded: &Template,
    launchers: &dyn Launchers,
) -> BTreeMap<String, EditorImageDto> {
    let shown = loaded.shown(|name| launchers.shows(name));
    let mut images = BTreeMap::new();
    for button in &mut template.buttons {
        let id = ComponentId::new(button.id.as_str());
        let Some(component) = loaded.find_component(&id) else {
            continue;
        };
        if shown.find_component(&id).is_none() {
            let gone = component.actions().find_map(|(_, action)| match action {
                Action::App(AppAction::Launch(name)) if !launchers.shows(name) => {
                    Some(OnPanel::NoLauncher(name.as_str().to_string()))
                }
                _ => None,
            });
            button.on_panel = gone.unwrap_or(OnPanel::LeadsNowhere);
        }
        // By the path it writes: one file can be read under another, where
        // `a.png` and `A.png` are the same.
        let visual = &component.visual;
        let own = [
            (&button.look.icon, visual.icon),
            (&button.look.image, visual.image),
        ];
        let faces = component.show.iter().flat_map(|show| &show.faces);
        let faces = button.faces.iter().zip(faces).flat_map(|(face, loaded)| {
            [
                (&face.look.icon, loaded.icon),
                (&face.look.image, loaded.image),
            ]
        });
        for (picture, image) in own.into_iter().chain(faces) {
            let (Some(Picture::Named(name) | Picture::File(name)), Some(image)) = (picture, image)
            else {
                continue;
            };
            let Some(asset) = loaded.images().get(image.0) else {
                continue;
            };
            images
                .entry(name.clone())
                .or_insert_with(|| EditorImageDto {
                    uri: data_uri::of(asset),
                    mask: !matches!(asset.origin, ImageOrigin::File(_)),
                    copies: CopiesDto::of(asset.kind, asset.animated, &asset.bytes),
                });
        }
    }
    images
}

/// How the buttons of a draft look, by the custom properties of the panel: the
/// colours of the template, those of each tone, and those of each button.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LooksDto {
    pub panel: BTreeMap<String, String>,
    pub tones: BTreeMap<String, BTreeMap<String, String>>,
    pub buttons: Vec<ButtonLookDto>,
}

/// The colours of a button, or of its state `face`, and what of it reads badly.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ButtonLookDto {
    pub button: String,
    pub face: Option<usize>,
    pub vars: BTreeMap<String, String>,
    pub failures: Vec<ContrastFailureDto>,
    /// Whether what is behind it is a picture and something of it cannot be measured for that.
    #[serde(rename = "overImage")]
    pub over_image: bool,
    /// Whether nobody would tell it from what the button is while it is off: only of the lock and of
    /// the mouse, with an image, while they are on.
    #[serde(rename = "sameWhenOn")]
    pub same_when_on: bool,
}

/// How the buttons of `draft` look with the colours of `theme`, and with a picture
/// behind the whole panel if `panel_image`; an error if one of them is written as
/// no template can.
pub fn looks_of(
    theme: &Theme,
    panel_image: bool,
    draft: &EditTemplate,
) -> Result<LooksDto, String> {
    let mut buttons = Vec::new();
    for button in &draft.buttons {
        // As `contrast_failures` has it: only the sidebar shows the picture of the whole panel.
        let ground = match button.place {
            Place::Sidebar if panel_image => Ground::Image,
            Place::Sidebar => Ground::Sidebar,
            _ => Ground::Page,
        };
        // The lock and the mouse guard have how they are while they are on, though they write none.
        let states = match button.faces.len() {
            0 if button.is_panel_toggle() => 1,
            many => many,
        };
        let colours = |face: Option<usize>| -> Result<_, String> {
            let tone = shown(button, face)
                .tone
                .as_deref()
                .map(tone_of)
                .transpose()?;
            let own = theme.button_style(quits(button), tone, &shown_style(button, face)?);
            Ok(match button.is_on_in(face) {
                true => (tone, own_while_on(button, &own)),
                false => (tone, own),
            })
        };
        for face in std::iter::once(None).chain((0..states).map(Some)) {
            let look = shown(button, face);
            let (tone, own) = colours(face)?;
            let is_on = button.is_on_in(face);
            let vars = match is_on {
                true => button_vars(theme, &seen_while_on(theme, &own)),
                false => button_vars(theme, &own),
            };
            let same_when_on = is_on && {
                let off = button.off_face();
                let (_, own_off) = colours(off)?;
                seem_the_same(
                    &Seen {
                        look: &shown(button, off),
                        label: name_in(button, off),
                        vars: &button_vars(theme, &own_off),
                    },
                    &Seen {
                        look: &look,
                        label: name_in(button, face),
                        vars: &vars,
                    },
                )
            };
            let failures = button_failures(theme, tone, &own, ground);
            let told = failures.iter().filter(|failure| tells(&look, failure));
            buttons.push(ButtonLookDto {
                button: button.id.clone(),
                face,
                vars: by_name(vars),
                failures: told.map(ContrastFailureDto::from).collect(),
                over_image: ground == Ground::Image && needs_the_ground(theme, &own),
                same_when_on,
            });
        }
    }
    let mut panel = theme_vars(theme);
    // Those of the tones go apart, by the names a button has them with.
    panel.retain(|var| {
        var.name.starts_with("--plinth-color-") && !var.name.starts_with("--plinth-color-tone-")
    });
    let tones = Tone::ALL.map(|tone| {
        let vars = by_name(button_vars(theme, &theme.tone_style(tone)));
        (tone.as_str().to_string(), vars)
    });
    Ok(LooksDto {
        panel: by_name(panel),
        tones: tones.into(),
        buttons,
    })
}

/// Whether a tap on `button` closes Plinth, as [`Component::quits`](plinth_domain::Component::quits).
fn quits(button: &EditButton) -> bool {
    matches!(&button.tap, Some(EditAction::App(action)) if action == AppAction::Quit.reserved_name())
}

/// What `button`, whose colours are `own`, has of its own while what it turns is on, as the panel is sent
/// it: until it writes a state it is as the theme says, but for its border and its shadow, which are painted
/// then too.
fn own_while_on(button: &EditButton, own: &ThemeOverrides) -> ThemeOverrides {
    let on = own.as_toggled();
    if button.shows {
        return on;
    }
    on.iter()
        .filter(|(token, _)| !token.as_str().ends_with(".toggled"))
        .map(|(token, value)| (token.clone(), value.clone()))
        .collect()
}

/// The colours a button that is on is painted with, `own` over those of `theme`, by the names they have at
/// rest: those the page paints with. It does not change as it is touched.
fn seen_while_on(theme: &Theme, own: &ThemeOverrides) -> ThemeOverrides {
    STYLE_TOKENS
        .iter()
        .filter_map(|token| {
            let part = token
                .strip_suffix(".rest")
                .or_else(|| token.strip_suffix(".pressed"));
            let on = part.map_or_else(|| token.to_string(), |part| format!("{part}.toggled"));
            let value = own.get(&on).or_else(|| theme.get(&on))?;
            Some((TokenPath::new(token).ok()?, value.clone()))
        })
        .collect()
}

/// The name `button` has in its state `face`, or by itself.
fn name_in(button: &EditButton, face: Option<usize>) -> &str {
    let face = face.and_then(|face| button.faces.get(face));
    face.and_then(|face| face.label.as_deref())
        .unwrap_or(&button.label)
}

fn by_name(vars: Vec<ThemeVar>) -> BTreeMap<String, String> {
    vars.into_iter().map(|var| (var.name, var.value)).collect()
}

/// The tone called `name`, or that name if there is none.
fn tone_of(name: &str) -> Result<Tone, String> {
    name.parse().map_err(|()| name.to_string())
}

/// What `button` shows in its state `face`, or by itself: what the state does not
/// have is the button's, as [`Component::with_face`](plinth_domain::Component)
/// has it. Its colours are apart, in [`shown_style`].
fn shown(button: &EditButton, face: Option<usize>) -> Look {
    let own = button.look.clone();
    let Some(face) = face.and_then(|face| button.faces.get(face)) else {
        return own;
    };
    let over = face.look.clone();
    Look {
        icon: over.icon.or(own.icon),
        image: over.image.or(own.image),
        tone: over.tone.or(own.tone),
        sublabel: over.sublabel.or(own.sublabel),
        ..own
    }
}

/// The colours of `button`, with those of its state `face` over them. Each is read
/// by itself, as in a file: a text takes the icon of its own layer along.
fn shown_style(button: &EditButton, face: Option<usize>) -> Result<ThemeOverrides, String> {
    let read = |look: &Look| style_of(&look.style).map_err(|error| error.to_string());
    let own = read(&button.look)?;
    match face.and_then(|face| button.faces.get(face)) {
        Some(face) => Ok(own.merged(&read(&face.look)?)),
        None => Ok(own),
    }
}

/// How the buttons of `draft` look, made of the template of number `revision`.
#[tauri::command]
pub async fn look_edit(
    key: Option<String>,
    revision: u64,
    draft: EditTemplateDto,
    app: AppHandle,
) -> Result<LooksDto, String> {
    // Every text it had before has the same theme.
    let opened = app
        .state::<OpenedTemplates>()
        .get(key.as_deref(), revision, revision)
        .map_err(|error| error.to_string())?;
    looks_of(&opened.theme, opened.panel_image, &draft.into())
}

/// Some of the icons Plinth brings that were looked for, and how many there are
/// in all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundIconsDto {
    pub total: usize,
    pub icons: Vec<IconDto>,
}

/// An icon Plinth brings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IconDto {
    pub name: String,
    pub uri: String,
}

/// The icons whose name has `query`, from the number `from`.
#[tauri::command]
pub async fn find_icons(query: String, from: usize) -> FoundIconsDto {
    let found = icon_library::search(&query, from, ICONS_AT_A_TIME);
    let icons = found.names.into_iter().filter_map(|name| {
        let icon = NamedIcon::parse(&name)?.ok()?;
        let uri = data_uri::svg(icon_library::svg(&icon)?);
        Some(IconDto { name, uri })
    });
    FoundIconsDto {
        total: found.total,
        icons: icons.collect(),
    }
}

/// `error` as the page gets it, with the button it is of.
fn problem_of(error: &EditError, name: &str, language: UiLanguage) -> ProblemDto {
    let At { button, face, step } = match error {
        EditError::NoName(id) | EditError::NoAction(id) => At::button(id),
        EditError::Template(error) => place_of(error),
        EditError::DoesNotFit(_)
        | EditError::OriginalGone
        | EditError::Shortcuts
        | EditError::Unreadable
        | EditError::Changed
        | EditError::NotWhatWasAsked
        | EditError::NoUnlock
        | EditError::NoWayIn(_)
        | EditError::NoWayOut(_)
        | EditError::EmptyPage(_)
        | EditError::NeedsFolder(_)
        | EditError::System(_) => At::default(),
    };
    let ReasonDto { message, original } = language.reason(&Failure::Edit { name, error });
    ProblemDto {
        reason: match error {
            EditError::Shortcuts => "shortcuts",
            EditError::Unreadable => "unreadable",
            EditError::Changed => "changed",
            EditError::NotWhatWasAsked => "not-what-was-asked",
            EditError::OriginalGone => "original-gone",
            EditError::NoName(_) => "no-name",
            EditError::NoAction(_) => "no-action",
            EditError::NoUnlock => "no-unlock",
            EditError::NoWayIn(_) => "no-way-in",
            EditError::NoWayOut(_) => "no-way-out",
            EditError::EmptyPage(_) => "empty-page",
            EditError::NeedsFolder(_) => "needs-folder",
            EditError::Template(_) => "template",
            EditError::DoesNotFit(_) => "does-not-fit",
            EditError::System(_) => "system",
        },
        message,
        original,
        button,
        face,
        gesture: None,
        step,
    }
}

/// Where an error is: in a button, in its state `face`, counting from 0, and in
/// the step `step` of its macro, counting from 1.
#[derive(Default)]
struct At {
    button: Option<String>,
    face: Option<usize>,
    step: Option<usize>,
}

impl At {
    fn button(id: &str) -> Self {
        Self {
            button: Some(id.to_string()),
            ..Self::default()
        }
    }
}

/// Where `error` is.
fn place_of(error: &TemplateError) -> At {
    match error {
        TemplateError::InStep { id, step, .. } => At {
            step: Some(*step),
            ..At::button(id)
        },
        TemplateError::InStyle { id, .. } => At::button(id),
        TemplateError::InLanguage { error, .. } => place_of(error),
        TemplateError::InState { state, error } => At {
            face: state.checked_sub(1),
            ..place_of(error)
        },
        TemplateError::Invalid(invalid) => match &invalid.at {
            Location::Component(id) => At {
                face: face_of(&invalid.code),
                ..At::button(id.as_str())
            },
            _ => At::default(),
        },
        _ => At::default(),
    }
}

/// The state of its button `code` is of, counting from 0.
fn face_of(code: &InvalidCode) -> Option<usize> {
    match code {
        InvalidCode::InState { state, .. } => state.checked_sub(1),
        InvalidCode::InLanguage { code, .. } => face_of(code),
        _ => None,
    }
}

/// Which of the user's templates `key` is, by its name in their folder.
fn own_name(key: Option<&str>) -> Option<&str> {
    match parse_template_key(key?)? {
        (TemplateSource::User, name) => Some(name),
        (TemplateSource::Builtin, _) => None,
    }
}

/// What a copy of `key` is named after: its name without `/` or `.yaml`.
fn base_name(key: Option<&str>) -> String {
    let label = label_of(key);
    label.strip_suffix('/').unwrap_or(&label).to_string()
}

fn label_of(key: Option<&str>) -> String {
    key.map_or("desktop", template_label).to_string()
}

/// Opens the template on `panel`, and keeps it in `all`. What it reads of the
/// panel it reads at once; the file and its images, with the panel let go.
pub fn open_on<I, P, C, S>(
    folders: &TemplateFolders,
    panel: &Mutex<Panel<I, P, C, S>>,
    all: &OpenedTemplates,
    language: UiLanguage,
) -> Result<EditorDto, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let lock = || panel.lock().unwrap_or_else(PoisonError::into_inner);
    let Situation { on_panel, size, .. } = Situation::of(&*lock());
    let key = on_panel.as_deref();
    let package = read(folders, key)?;
    let loaded = load(&package)?;
    let (languages, launchers) = {
        let panel = lock();
        (panel.languages_of(&loaded), panel.launchers())
    };
    let opened = open(&package, &languages)?;
    let mut template = opened.template;
    let images = dress(&mut template, &loaded, launchers.as_ref());
    let most = loaded.key_capacity(size, SMALLEST_KEY);
    let window = loaded.key_capacity(PANEL_SIZE, SMALLEST_KEY);
    let label = label_of(key);
    let read_only = opened.read_only.as_ref().map(|error| {
        let name = &label;
        language.reason(&Failure::Edit { name, error })
    });
    let dto = EditTemplateDto::from(template.clone());
    let revision = all.read(Opened {
        key: on_panel.clone(),
        base: opened.revision.clone(),
        revision: opened.revision,
        assets: package.assets,
        languages,
        template,
        theme: loaded.theme().clone(),
        panel_image: loaded.panel_background().is_some(),
    });
    Ok(EditorDto {
        label,
        own: own_name(key).is_some(),
        copy_name: own_name(key)
            .is_none()
            .then(|| folders.user.free_name(&base_name(key))),
        template: dto,
        max_rows: most.rows,
        max_cols: most.cols,
        window_rows: window.rows,
        window_cols: window.cols,
        max_sidebar: loaded.sidebar_capacity(size),
        images,
        launchers: launchers
            .names()
            .into_iter()
            .map(|name| LauncherDto {
                shown: launchers.shows(&name),
                name: name.to_string(),
            })
            .collect(),
        read_only,
        revision,
        bases: all.bases(revision),
        key: on_panel,
    })
}

/// The template on the panel, to edit it.
#[tauri::command]
pub async fn open_editor(app: AppHandle) -> Result<EditorDto, ReasonDto> {
    let language = language_now(&app);
    let panel = app.state::<Mutex<AppPanel>>();
    let opened = open_on(
        &app.state::<TemplateFolders>(),
        &panel,
        &app.state(),
        language,
    );
    opened.map_err(|error| {
        let name = label_of(situation_now(&app).on_panel.as_deref());
        language.reason(&Failure::Edit {
            name: &name,
            error: &error,
        })
    })
}

/// What is wrong with `draft`, made of the text `base`, if anything is: nothing
/// is written.
#[tauri::command]
pub async fn check_edit(
    key: Option<String>,
    revision: u64,
    base: u64,
    draft: EditTemplateDto,
    app: AppHandle,
) -> Result<Option<ProblemDto>, String> {
    let checked = app
        .state::<OpenedTemplates>()
        .get(key.as_deref(), revision, base)
        .and_then(|opened| {
            let pictures = app.state::<NewPictures>().all();
            check(&opened, &draft.into(), &situation_now(&app), &pictures)
        });
    Ok(checked
        .err()
        .map(|error| problem_of(&error, &label_of(key.as_deref()), language_now(&app))))
}

fn situation_now(app: &AppHandle) -> Situation {
    let panel = app.state::<Mutex<AppPanel>>();
    let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
    Situation::of(&*panel)
}

/// What the system says of what cannot be written is of that, and not of reading.
fn not_written(error: TemplateError) -> EditError {
    match error {
        TemplateError::Read(ReadProblem::System { path, detail }) => {
            EditError::System(format!("`{path}`: {detail}"))
        }
        other => EditError::Template(other),
    }
}

/// Where what is saved goes.
pub struct Places<'a, I, P, C, S>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    pub folders: &'a TemplateFolders,
    pub store: &'a dyn ApplicationsStore,
    pub follow: &'a Mutex<AppFollow>,
    pub panel: &'a Mutex<Panel<I, P, C, S>>,
}

/// A draft that was saved, as the template `key`.
#[derive(Debug)]
pub struct SavedAs {
    pub key: String,
    pub checked: Checked,
    /// The applications that go on with the one it is a copy of, as people
    /// call them, and why.
    pub still: Option<(Vec<String>, StoreError)>,
    /// The file each new picture is now, by its number.
    pub pictures: BTreeMap<u64, String>,
    /// Why the file of a template that is a folder now is still there.
    pub left: Option<EditError>,
}

/// The pictures that were chosen and are not saved yet, by their number, and the
/// last one given.
#[derive(Debug, Default)]
pub struct NewPictures(Mutex<(u64, BTreeMap<u64, Arc<NewPicture>>)>);

impl NewPictures {
    /// Keeps `picture` and gives its number: the same bytes have the same one.
    pub fn keep(&self, picture: NewPicture) -> u64 {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        let same = all.iter().find(|(_, one)| one.bytes == picture.bytes);
        if let Some((id, _)) = same {
            return *id;
        }
        *last += 1;
        all.insert(*last, Arc::new(picture));
        *last
    }

    /// Those there are.
    pub fn all(&self) -> BTreeMap<u64, Arc<NewPicture>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone()
    }

    /// The window closed: none is wanted. No number is given again: what still
    /// has one of these would get another picture.
    pub fn forget(&self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.1.clear();
    }
}

/// A picture the user chose, as the page gets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickedDto {
    pub id: u64,
    pub name: String,
    pub uri: String,
    pub width: u32,
    pub height: u32,
    /// The size it had, if it was made smaller.
    pub was: Option<(u32, u32)>,
    #[serde(flatten)]
    pub copies: CopiesDto,
}

impl PickedDto {
    /// `picture`, kept with the number `id`, and its `copies`.
    pub fn of(id: u64, picture: &NewPicture, copies: CopiesDto) -> Self {
        Self {
            id,
            name: picture.name.clone(),
            uri: data_uri::of_bytes(picture.kind, &picture.bytes),
            width: picture.width,
            height: picture.height,
            was: picture.was,
            copies,
        }
    }
}

/// What a picture is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureUseDto {
    Icon,
    Image,
}

impl From<PictureUseDto> for ImageUse {
    fn from(use_: PictureUseDto) -> Self {
        match use_ {
            PictureUseDto::Icon => Self::Icon,
            PictureUseDto::Image => Self::ButtonImage,
        }
    }
}

/// Asks for a picture of the user, and keeps it until the settings close:
/// nothing is written. `None` if they choose none.
#[tauri::command]
pub async fn pick_picture(
    use_: PictureUseDto,
    app: AppHandle,
) -> Result<Option<PickedDto>, ReasonDto> {
    let broke = |why: &str| language_now(&app).reason(&Failure::DialogBroke(why));
    let Some(path) = pick_picture_file(&app).await.map_err(|why| broke(&why))? else {
        return Ok(None);
    };
    // Making a large one smaller takes a while, and a file that breaks its reader
    // breaks only this.
    let name = path.file_name().unwrap_or(path.as_os_str());
    let file = name.to_string_lossy().into_owned();
    let read = move || picked(&path, use_.into()).map(with_copies);
    let (picture, copies) = tauri::async_runtime::spawn_blocking(read)
        .await
        .unwrap_or_else(|e| {
            let detail = e.to_string();
            Err(PictureProblem::Unreadable { file, detail })
        })
        .map_err(|problem| language_now(&app).reason(&Failure::Picture(&problem)))?;
    // The settings may have closed meanwhile, and took with them all there was.
    if app.get_webview_window(SETTINGS_WINDOW_LABEL).is_none() {
        return Ok(None);
    }
    let id = app.state::<NewPictures>().keep(picture.clone());
    Ok(Some(PickedDto::of(id, &picture, copies)))
}

/// `picture`, with what the page draws in its place if it moves.
fn with_copies(picture: NewPicture) -> (NewPicture, CopiesDto) {
    let copies = CopiesDto::of(picture.kind, picture.animated, &picture.bytes);
    (picture, copies)
}

/// The pictures the page calls `pictures` as Balanced draws them: those of the
/// template of number `revision`, and those that are not saved yet. One that
/// cannot be slowed, or is not there any more, is left out.
#[tauri::command]
pub async fn slowed_pictures(
    key: Option<String>,
    revision: u64,
    pictures: Vec<String>,
    app: AppHandle,
) -> Result<BTreeMap<String, String>, String> {
    let opened = app
        .state::<OpenedTemplates>()
        .get(key.as_deref(), revision, revision)
        .map_err(|error| error.to_string())?;
    let chosen = app.state::<NewPictures>().all();
    Ok(slowed_ones(&opened.assets, &chosen, pictures))
}

/// Those of `pictures` that can be slowed, as `data:` URIs: `new:` and its
/// number for one of `chosen`, and its path for one of `assets`.
fn slowed_ones(
    assets: &TemplateAssets,
    chosen: &BTreeMap<u64, Arc<NewPicture>>,
    pictures: Vec<String>,
) -> BTreeMap<String, String> {
    // The most that an image of a template can have.
    let most = ImageUse::Background.limits().max_bytes;
    let slowed = |name: &str| {
        if let Some(id) = name.strip_prefix("new:") {
            let picture = chosen.get(&id.parse().ok()?)?;
            return data_uri::slowed_of(picture.kind, &picture.bytes);
        }
        let path = ImagePath::parse(name).ok()?;
        data_uri::slowed_of(path.kind(), &assets.read(&path, most).ok()?)
    };
    let slowed = |name: String| slowed(&name).map(|uri| (name, uri));
    pictures.into_iter().filter_map(slowed).collect()
}

/// Saves `draft`, made of the template `opened`. One of the user's is written
/// where it is, if its file is as it was. One of Plinth is never written: it
/// goes to a copy, which takes its place on the panel, as the user's choice and
/// in the applications that had it. With `as_copy` one of the user's goes to a
/// copy too, and the applications stay with theirs.
///
/// The copy is made first: if the applications cannot be kept it stays, the
/// panel has it, and it says which ones go on with the other.
///
/// The new ones among `pictures` are written with it. One of the user's that is
/// a file alone has no place for them: it becomes a folder ([`become_folder`]),
/// only if `folder` is the name that one would have, which the user accepted.
pub fn save_on<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    opened: &Opened,
    draft: &EditTemplate,
    as_copy: bool,
    folder: Option<&str>,
    pictures: &BTreeMap<u64, Arc<NewPicture>>,
) -> Result<SavedAs, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let lock = || places.panel.lock().unwrap_or_else(PoisonError::into_inner);
    let user = &places.folders.user;
    let key = opened.key.as_deref();
    let own = own_name(key);
    let situation = Situation::of(&*lock());
    if let Some(name) = own.filter(|_| !as_copy) {
        let as_it_was = || match user.read(name) {
            Ok(package) if package.yaml == opened.revision.text() => Ok(()),
            // Gone, or renamed, is another way to change.
            Ok(_) | Err(TemplateError::Read(_)) => Err(EditError::Changed),
            Err(error) => Err(EditError::Template(error)),
        };
        as_it_was()?;
        let mut checked = check(opened, draft, &situation, pictures)?;
        let new = match &checked.package.assets {
            TemplateAssets::WithNew { new, .. } => Arc::clone(new),
            TemplateAssets::None | TemplateAssets::Folder(_) => Arc::default(),
        };
        let is_alone = opened.assets == TemplateAssets::None;
        let becomes = (is_alone && !new.is_empty()).then(|| user.folder_for(name));
        if becomes.as_deref().is_some_and(|name| folder != Some(name)) {
            return Err(EditError::NeedsFolder(becomes.unwrap_or_default()));
        }
        // Loading it takes a while, if it has large pictures.
        as_it_was()?;
        if becomes.is_some() {
            return become_folder(places, opened, name, checked);
        }
        user.write_with(name, &checked.package.yaml, &new)
            .map_err(not_written)?;
        checked.is_in(user, name);
        let mut panel = lock();
        if panel.template_name() == key {
            checked.put(panel.put_edited(&checked.package));
        }
        return Ok(SavedAs {
            key: name.to_string(),
            pictures: std::mem::take(&mut checked.pictures),
            checked,
            still: None,
            left: None,
        });
    }
    let mut checked = check(opened, draft, &situation, pictures)?;
    let yaml = &checked.package.yaml;
    let copy = user
        .copy_from(&checked.package, yaml, &base_name(key))
        .map_err(not_written)?;
    // From now on its pictures are its own.
    checked.is_in(user, &copy);
    let still = match (own, key) {
        (None, Some(from)) => move_applications(places, from, &copy).err(),
        _ => None,
    };
    // One the user chose that no longer opens gives way to it, too; one that
    // only waits for its display does not.
    let chosen = lock().last_template().map(str::to_string);
    let is_lost = chosen.is_some_and(|chosen| {
        let package = read(places.folders, Some(&chosen));
        package.and_then(|package| load(&package)).is_err()
    });
    let is_choice = as_copy || is_lost;
    checked.put(lock().take_copy(key, &copy, &checked.package, is_choice));
    Ok(SavedAs {
        key: copy,
        pictures: std::mem::take(&mut checked.pictures),
        checked,
        still,
        left: None,
    })
}

/// Makes the user's template `name`, a file alone, a folder with `checked` in
/// it, which is the same template from then on: on the panel, as the user's
/// choice and in its applications. The file goes last, and only if it is still
/// as `opened` has it, so whatever fails before there is a whole template under
/// the name everything has. If its applications cannot be kept they go on with
/// the file, which stays.
fn become_folder<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    opened: &Opened,
    name: &str,
    mut checked: Checked,
) -> Result<SavedAs, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let user = &places.folders.user;
    let new = match &checked.package.assets {
        TemplateAssets::WithNew { new, .. } => Arc::clone(new),
        TemplateAssets::None | TemplateAssets::Folder(_) => Arc::default(),
    };
    let key = user
        .into_folder(name, &checked.package.yaml, &new)
        .map_err(not_written)?;
    checked.is_in(user, &key);
    let still = move_applications(places, name, &key).err();
    let put = {
        let mut panel = places.panel.lock().unwrap_or_else(PoisonError::into_inner);
        panel.take_copy(Some(name), &key, &checked.package, false)
    };
    checked.put(put);
    let left = match &still {
        Some(_) => None,
        None => user.remove_file(name, opened.revision.text()).err(),
    };
    Ok(SavedAs {
        key,
        pictures: std::mem::take(&mut checked.pictures),
        checked,
        still,
        left: left.map(not_written),
    })
}

/// It loads and fits, since it has just been checked: this is for what cannot
/// be.
fn not_put(why: Refusal) -> EditError {
    match why {
        Refusal::DidNotLoad(error) => EditError::Template(error),
        Refusal::DoesNotFit(error) => EditError::DoesNotFit(error),
        Refusal::Gone | Refusal::Locked => EditError::System(why.to_string()),
    }
}

/// Gives the template `to` to every application that has `from`, and keeps it.
/// If it cannot be kept, it says which ones go on with `from`.
fn move_applications<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    from: &str,
    to: &str,
) -> Result<(), (Vec<String>, StoreError)>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let follow = || places.follow.lock().unwrap_or_else(PoisonError::into_inner);
    let mine = |all: &[Association]| -> Vec<String> {
        let having = all.iter().filter(|a| a.template == from);
        having.map(|a| a.label.clone()).collect()
    };
    let moved = places.store.load().and_then(|mut all| {
        if !mine(&all).is_empty() {
            for association in all.iter_mut().filter(|a| a.template == from) {
                association.template = to.to_string();
            }
            places.store.save(&all)?;
        }
        Ok(all)
    });
    let mut follow = follow();
    match moved {
        Ok(all) => {
            follow.rename_template(from, to);
            follow.set_associations(all);
            Ok(())
        }
        Err(error) => {
            follow.rename_kept(from, to);
            // None, if the list was not read: nobody knows which ones.
            Err((mine(follow.associations()), error))
        }
    }
}

/// Saves `draft`, made of the text `base`, in a copy with `as_copy`, and
/// answers with what the template is now. `folder` is the name of the folder the
/// user accepted that it becomes, if it was asked.
#[tauri::command]
pub async fn save_edit(
    key: Option<String>,
    revision: u64,
    base: u64,
    draft: EditTemplateDto,
    as_copy: bool,
    folder: Option<String>,
    app: AppHandle,
) -> Result<SavedDto, NotSavedDto> {
    let all = app.state::<OpenedTemplates>();
    let saved = all.get(key.as_deref(), revision, base).and_then(|opened| {
        let store = app.state::<Arc<dyn ApplicationsStore>>();
        let places = Places {
            folders: &app.state::<TemplateFolders>(),
            store: store.as_ref(),
            follow: &app.state::<Mutex<AppFollow>>(),
            panel: &app.state::<Mutex<AppPanel>>(),
        };
        let (draft, folder) = (draft.into(), folder.as_deref());
        let pictures = app.state::<NewPictures>().all();
        let saved = in_turn(|| save_on(&places, &opened, &draft, as_copy, folder, &pictures))?;
        Ok((opened, saved))
    });
    let (language, label) = (language_now(&app), label_of(key.as_deref()));
    let say = |error: &EditError| {
        language.reason(&Failure::Edit {
            name: &label,
            error,
        })
    };
    let (opened, saved) = saved.map_err(|error| NotSavedDto::new(&error, say(&error)))?;
    if key.as_deref() != Some(&saved.key) {
        // A template more, on the panel and maybe in some applications.
        let panel = app.state::<Mutex<AppPanel>>();
        rebuild_templates_menu(&app, &panel.lock().unwrap_or_else(PoisonError::into_inner));
        tell(&app, SETTINGS_CHANGED_EVENT);
    }
    tell(&app, PANEL_CHANGED_EVENT);
    Ok(SavedDto {
        not_shown: saved.checked.not_shown.as_ref().map(say),
        still: saved.still.map(|(applications, error)| StillDto {
            applications,
            reason: language.reason(&Failure::Store(&error)),
        }),
        label: label_of(Some(&saved.key)),
        revision: keep_saved(&all, revision, &opened, saved.checked, &saved.key),
        key: saved.key,
        pictures: saved.pictures,
        // Everything else was saved: it is only told what the system says.
        left: saved.left.as_ref().map(|error| match error {
            EditError::System(why) => language.reason(&Failure::Technical(why)),
            error => say(error),
        }),
    })
}

/// Keeps `checked`, saved as the template `key` from the draft of `opened`, the
/// one of number `from`.
fn keep_saved(
    all: &OpenedTemplates,
    from: u64,
    opened: &Opened,
    checked: Checked,
    key: &str,
) -> u64 {
    let revision = Revision::new(&checked.package.yaml);
    let saved = Opened {
        key: Some(key.to_string()),
        base: revision.clone(),
        revision,
        assets: checked.package.assets,
        languages: opened.languages.clone(),
        template: checked.template,
        theme: opened.theme.clone(),
        panel_image: opened.panel_image,
    };
    all.saved(from, saved)
}

fn tell(app: &AppHandle, event: &str) {
    if let Err(e) = app.emit(event, ()) {
        eprintln!("plinth: could not tell `{event}`: {e}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Instant;

    use plinth_application::ports::MovingPictures;
    use plinth_application::testing::{
        FakeClock, FakeInputSender, InMemoryApplications, InMemoryConfigStore,
    };
    use plinth_application::{AppName, Change, Front, FrontApp, Run, StoreProblem, STEADY};

    use super::*;
    use super::{check as check_with, save_on as save_with};
    use crate::panel::{slow_pictures, PicturesToSlow};

    /// [`super::check`] of a draft without pictures that are new.
    fn check(
        opened: &Opened,
        draft: &EditTemplate,
        situation: &Situation,
    ) -> Result<Checked, EditError> {
        super::check(opened, draft, situation, &BTreeMap::new())
    }

    /// [`super::save_on`] of one.
    fn save_on<I, P, C, S>(
        places: &Places<'_, I, P, C, S>,
        opened: &Opened,
        draft: &EditTemplate,
        as_copy: bool,
    ) -> Result<SavedAs, EditError>
    where
        I: InputSender,
        P: GameKeybindProvider,
        C: Clock,
        S: ConfigStore,
    {
        super::save_on(places, opened, draft, as_copy, None, &BTreeMap::new())
    }
    use crate::applications::settle_panel;
    use crate::templates::{check_template, pick_startup_template};
    use crate::tray::{templates_menu_for, MenuLine};

    const TEMPLATE: &str = include_str!("../tests/fixtures/templates/editor.yaml");
    const STATES: &str = include_str!("../tests/fixtures/templates/editor-states.yaml");
    const TOGGLES: &str = include_str!("../tests/fixtures/templates/editor-toggles.yaml");

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// The template of the tests in the user's folder, as `mine.yaml`, and on a
    /// panel.
    struct Bench {
        root: std::path::PathBuf,
        folders: TemplateFolders,
        panel: Mutex<TestPanel>,
        all: OpenedTemplates,
        store: Box<dyn ApplicationsStore>,
        follow: Mutex<AppFollow>,
    }

    impl Bench {
        fn new(test: &str, yaml: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("plinth-editor-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("user")).unwrap();
            std::fs::write(root.join("user/mine.yaml"), yaml).unwrap();
            let panel = Panel::new(
                &TemplatePackage::single_file(yaml),
                StaticKeybindProvider::none(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .expect("the template loads")
            .named(Some("mine.yaml".into()));
            Self {
                folders: TemplateFolders {
                    builtin: TemplateDir::new(root.join("builtin")),
                    user: TemplateDir::new(root.join("user")),
                },
                root,
                panel: Mutex::new(panel),
                all: OpenedTemplates::default(),
                store: Box::new(InMemoryApplications::default()),
                follow: Mutex::new(AppFollow::new(Vec::new())),
            }
        }

        fn open(&self) -> (EditorDto, Arc<Opened>) {
            let dto = open_on(&self.folders, &self.panel, &self.all, UiLanguage::English).unwrap();
            let opened = self
                .all
                .get(Some("mine.yaml"), dto.revision, dto.revision)
                .unwrap();
            (dto, opened)
        }

        fn file(&self) -> String {
            std::fs::read_to_string(self.root.join("user/mine.yaml")).unwrap()
        }

        fn save(&self, opened: &Opened, draft: &EditTemplate) -> Result<Checked, EditError> {
            self.save_as(opened, draft, false)
                .map(|saved| saved.checked)
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn button<'a>(template: &'a mut EditTemplate, id: &str) -> &'a mut EditButton {
        let found = template.buttons.iter_mut().find(|button| button.id == id);
        found.expect("the button is there")
    }

    fn key(key: &str) -> Option<EditAction> {
        Some(EditAction::Keys(vec![key.into()]))
    }

    /// A template with everything an editor can have in it.
    fn every_kind() -> EditTemplate {
        let step = |keys: &[&str], hold_ms| EditStep::Keys {
            keys: keys.iter().map(|key| key.to_string()).collect(),
            hold_ms,
        };
        let page = |folder: Option<&str>, page: &str| Place::Page {
            folder: folder.map(str::to_string),
            page: page.into(),
        };
        let steps = vec![
            step(&["shift+m"], Some(800)),
            EditStep::Wait(200),
            step(&["c", "b"], None),
            EditStep::App("app.back".into()),
            EditStep::Other("demo.open_map".into()),
        ];
        let plain = |id: &str, col: u16, tap: Option<EditAction>| EditButton {
            id: id.into(),
            place: page(None, "main"),
            cell: Cell {
                row: 0,
                col,
                row_span: 1,
                col_span: 1,
            },
            label: id.into(),
            label_language: None,
            tap,
            long_press: None,
            double_tap: None,
            faces: Vec::new(),
            shows: false,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            on_panel: OnPanel::Shown,
        };
        let mut all = plain("all", 0, key("m"));
        all.cell.row_span = 2;
        all.label_language = LanguageTag::parse("es").ok();
        all.keys_language = LanguageTag::parse("es").ok();
        all.changes_every_language = true;
        all.long_press = Some(EditAction::Steps(steps.clone()));
        all.double_tap = Some(EditAction::Loop {
            steps,
            as_keys: false,
            every_ms: 2000,
        });
        let token = |token: &str, colour: &str| (token.to_string(), colour.to_string());
        all.look = Look {
            icon: Some(Picture::Named("game:lorc/crossed-swords".into())),
            image: Some(Picture::File("img/fire.png".into())),
            hide_label: true,
            tone: Some("group-3".into()),
            style: BTreeMap::from([
                token("color.button.border", "#80808080"),
                token("color.button.background.rest", "#202020"),
            ]),
            sublabel: Some("Of the world".into()),
        };
        all.copy_of = Some("first".into());
        let mut light = plain("light", 1, Some(EditAction::Other("demo.open_bags".into())));
        light.shows = true;
        light.on_panel = OnPanel::NoLauncher("discord".into());
        light.faces = vec![
            EditFace {
                value: "on".into(),
                label: Some("On".into()),
                label_language: LanguageTag::parse("es").ok(),
                tap: key("l"),
                look: Look {
                    icon: Some(Picture::New(7)),
                    tone: Some("danger".into()),
                    ..Look::default()
                },
            },
            EditFace {
                value: "above 80".into(),
                label: None,
                label_language: None,
                tap: None,
                look: Look::default(),
            },
        ];
        let mut away = plain("away", 0, Some(EditAction::App("app.home".into())));
        away.place = page(Some("raid"), "marks");
        away.on_panel = OnPanel::LeadsNowhere;
        let mut lock = plain("lock", 0, None);
        lock.place = Place::Sidebar;
        EditTemplate {
            pages: vec![
                EditPage {
                    place: page(None, "main"),
                    name: Some("Main".into()),
                    rows: 2,
                    cols: 6,
                    min_rows: 1,
                    min_cols: 6,
                },
                EditPage {
                    place: page(Some("raid"), "marks"),
                    name: None,
                    rows: 1,
                    cols: 1,
                    min_rows: 0,
                    min_cols: 0,
                },
            ],
            folders: vec![EditFolder {
                id: "raid".into(),
                name: Some("Raid".into()),
                parent: Some("outer".into()),
            }],
            buttons: vec![
                all,
                light,
                plain("run", 2, Some(EditAction::Hold("w".into()))),
                plain(
                    "zoom",
                    3,
                    Some(EditAction::Repeat {
                        keys: vec!["shift+z".into()],
                        every_ms: 120,
                    }),
                ),
                plain(
                    "farm",
                    4,
                    Some(EditAction::Loop {
                        steps: vec![step(&["f"], None)],
                        as_keys: true,
                        every_ms: 1500,
                    }),
                ),
                away,
                lock,
            ],
            long_press_ms: 400,
            double_tap_ms: 300,
        }
    }

    /// `ui/src/editorShape.test.ts` has the same, typed as the page has it.
    #[test]
    fn the_draft_goes_and_comes_back() {
        let sent = serde_json::to_value(EditTemplateDto::from(every_kind())).unwrap();
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/testing/fixtures/edit-template.json"
        );
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&sent).unwrap();
            std::fs::write(path, format!("{text}\n")).unwrap();
        }
        let shared: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(sent, shared, "run it with PLINTH_UPDATE_FIXTURES=1");

        let back: EditTemplateDto = serde_json::from_value(shared).unwrap();
        assert_eq!(EditTemplate::from(back), every_kind());
    }

    #[test]
    fn a_change_is_written_and_goes_to_the_panel() {
        let bench = Bench::new("saved", TEMPLATE);
        let (dto, opened) = bench.open();
        assert_eq!((dto.own, dto.label.as_str()), (true, "mine"));
        let mut draft = EditTemplate::from(dto.template);
        button(&mut draft, "map").tap = key("h");

        let saved = bench.save(&opened, &draft).unwrap();

        assert_eq!(
            bench.file(),
            TEMPLATE.replace(r#"keys: "m""#, r#"keys: "h""#)
        );
        assert_eq!(saved.not_shown, None);
        let panel = bench.panel.lock().unwrap();
        let map = panel
            .loaded_template()
            .find_component(&ComponentId::new("map"));
        let wanted = plinth_infra::key_names::parse_chord("h").unwrap();
        let Some(Action::Keys(keys)) = &map.unwrap().action else {
            panic!("it sends keys")
        };
        assert_eq!(keys.steps(), [wanted]);
        assert_eq!(panel.template_name(), Some("mine.yaml"));
    }

    #[test]
    fn what_does_not_fit_is_not_written() {
        let bench = Bench::new("fit", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "attack").cell.col = 30;
        draft.pages[1].cols = 31;

        let error = bench.save(&opened, &draft).unwrap_err();

        assert!(matches!(error, EditError::DoesNotFit(_)), "{error:?}");
        assert_eq!(bench.file(), TEMPLATE);
        assert_eq!(bench.panel.lock().unwrap().render().generation, 1);

        // On another panel it only says so.
        let situation = Situation {
            on_panel: Some("other.yaml".into()),
            size: PANEL_SIZE,
            locked: false,
        };
        let checked = check(&opened, &draft, &situation).unwrap();
        assert_eq!(checked.not_shown, Some(error));
    }

    #[test]
    fn a_file_that_changed_is_not_written_over() {
        let bench = Bench::new("changed", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = key("h");
        let outside = format!("{TEMPLATE}# mine\n");
        std::fs::write(bench.root.join("user/mine.yaml"), &outside).unwrap();

        assert_eq!(bench.save(&opened, &draft).unwrap_err(), EditError::Changed);
        assert_eq!(bench.file(), outside);
    }

    #[test]
    fn a_file_that_cannot_be_written_says_so() {
        let bench = Bench::new("read-only", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = key("h");
        let file = bench.root.join("user/mine.yaml");
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();

        let error = bench.save(&opened, &draft).unwrap_err();

        assert!(matches!(error, EditError::System(_)), "{error:?}");
        let said = problem_of(&error, "mine", UiLanguage::English).message;
        assert!(said.starts_with("Nothing was saved: "), "{said}");
        assert_eq!(bench.file(), TEMPLATE);
        std::fs::set_permissions(&file, writable).unwrap();
    }

    #[test]
    fn a_template_with_shortcuts_is_seen_and_not_written() {
        let yaml = TEMPLATE
            .replace(r#"keys: "m""#, r#"keys: &map "m""#)
            .replace(r#"keys: "b""#, "keys: *map");
        let bench = Bench::new("shortcuts", &yaml);
        let (dto, opened) = bench.open();
        let why = dto.read_only.expect("it can only be read").message;
        assert!(why.contains('&') && why.contains('*'), "{why}");
        let mut draft = opened.template.clone();
        assert_eq!(button(&mut draft, "build").tap, key("m"));
        button(&mut draft, "map").tap = key("h");

        assert_eq!(
            bench.save(&opened, &draft).unwrap_err(),
            EditError::Shortcuts
        );
        assert_eq!(bench.file(), yaml);
    }

    #[test]
    fn a_problem_says_its_button_and_its_step() {
        let bench = Bench::new("problem", TEMPLATE);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let problem = |change: fn(&mut EditTemplate)| {
            let mut draft = opened.template.clone();
            change(&mut draft);
            let error = check(&opened, &draft, &situation).unwrap_err();
            let problem = problem_of(&error, "mine", UiLanguage::English);
            (problem.reason, problem.button, problem.step)
        };
        let of = |id: &str| Some(id.to_string());
        assert_eq!(
            problem(|draft| {
                button(draft, "map").tap = Some(EditAction::Steps(vec![
                    EditStep::Wait(10),
                    EditStep::Keys {
                        keys: vec!["nokey".into()],
                        hold_ms: None,
                    },
                ]));
            }),
            ("template", of("map"), Some(2))
        );
        assert_eq!(
            problem(|draft| button(draft, "wolf").label = " ".into()),
            ("no-name", of("wolf"), None)
        );
        assert_eq!(
            problem(|draft| button(draft, "wolf").tap = None),
            ("no-action", of("wolf"), None)
        );
    }

    /// The states of a button are in the draft from 0, and what is wrong counts them from 1.
    #[test]
    fn a_problem_in_a_state_says_which() {
        let bench = Bench::new("problem-state", STATES);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let problem = |change: &dyn Fn(&mut EditTemplate)| {
            let mut draft = opened.template.clone();
            change(&mut draft);
            let error = check(&opened, &draft, &situation).unwrap_err();
            let problem = problem_of(&error, "mine", UiLanguage::English);
            (problem.reason, problem.button, problem.face)
        };
        let of = |id: &str| Some(id.to_string());
        for (id, face) in [("light", 0), ("door", 0), ("door", 1), ("heat", 0)] {
            let too_slow = |draft: &mut EditTemplate| {
                button(draft, id).faces[face].tap = Some(too_slow());
            };
            assert_eq!(problem(&too_slow), ("template", of(id), Some(face)));
        }
        // A panel action, which the page does not offer but a paste could bring; and a
        // macro with one, which the button can have: changing it in a state that has it
        // from the button makes it of the state.
        let home = || EditAction::App("app.home".into());
        let goes_home = || {
            let step = |keys: &str| EditStep::Keys {
                keys: vec![keys.into()],
                hold_ms: None,
            };
            EditAction::Steps(vec![step("m"), EditStep::App("app.home".into())])
        };
        for (id, face) in [("light", 0), ("door", 0), ("door", 1), ("heat", 0)] {
            for tap in [home(), goes_home()] {
                let goes = |draft: &mut EditTemplate| {
                    button(draft, id).faces[face].tap = Some(tap.clone());
                };
                assert_eq!(problem(&goes), ("template", of(id), Some(face)), "{tap:?}");
            }
        }
        // What is wrong with the button itself is of none of them.
        let in_the_button = |draft: &mut EditTemplate| {
            button(draft, "door").tap = Some(too_slow());
        };
        assert_eq!(problem(&in_the_button), ("template", of("door"), None));
        let nameless = |draft: &mut EditTemplate| button(draft, "door").label = " ".into();
        assert_eq!(problem(&nameless), ("no-name", of("door"), None));

        // In another language too, whichever of the two says it first.
        let slow = || InvalidCode::SequenceTooSlow {
            ms: 3870,
            max: 3000,
        };
        let state = |code| InvalidCode::InState {
            state: 2,
            code: Box::new(code),
        };
        let language = |code| InvalidCode::InLanguage {
            language: "es".into(),
            code: Box::new(code),
        };
        for (code, face) in [
            (state(slow()), Some(1)),
            (language(state(slow())), Some(1)),
            (state(language(slow())), Some(1)),
            (language(slow()), None),
        ] {
            let invalid = plinth_domain::TemplateInvalid {
                at: Location::Component(ComponentId::new("door")),
                code,
            };
            let plain = TemplateError::from(invalid);
            for error in [plain.clone(), plain.in_language("es")] {
                let problem = problem_of(
                    &EditError::Template(error.clone()),
                    "mine",
                    UiLanguage::English,
                );
                assert_eq!(
                    (problem.button, problem.face),
                    (of("door"), face),
                    "{error:?}"
                );
            }
        }
    }

    /// The step alone does not say which macro of the button it is of.
    #[test]
    fn a_step_written_badly_in_a_state_says_which() {
        let bench = Bench::new("problem-state-step", STATES);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let steps = |keys: &str| {
            let step = |keys: &str| EditStep::Keys {
                keys: vec![keys.into()],
                hold_ms: None,
            };
            Some(EditAction::Steps(vec![step("m"), step(keys)]))
        };
        let problem = |change: &dyn Fn(&mut EditButton)| {
            let mut draft = opened.template.clone();
            change(button(&mut draft, "door"));
            let error = check(&opened, &draft, &situation).unwrap_err();
            let problem = problem_of(&error, "mine", UiLanguage::Spanish);
            assert_eq!(problem.button.as_deref(), Some("door"));
            assert_eq!(problem.step, Some(2));
            (problem.face, problem.message)
        };
        for face in [0, 1] {
            let (said, message) = problem(&|door| door.faces[face].tap = steps("nokey"));
            assert_eq!(said, Some(face));
            assert!(
                message.contains(&format!("(estado {})", face + 1)),
                "{message}"
            );
        }
        let (said, message) = problem(&|door| door.tap = steps("nokey"));
        assert_eq!(said, None);
        assert!(!message.contains("estado"), "{message}");
    }

    /// The page keeps in which language it was: it may be written again.
    #[test]
    fn a_name_of_a_state_taken_away_in_its_language_is_saved() {
        let yaml = STATES.replace(
            r#"label: "Closed""#,
            r#"label: { en: "Closed", es: "Cerrada" }"#,
        );
        assert_ne!(yaml, STATES);
        let bench = Bench::new("state-nameless", &yaml);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        let shut = &mut button(&mut draft, "door").faces[1];
        assert!(shut.label_language.is_some());
        shut.label = None;
        let checked = bench.save(&opened, &draft).unwrap();
        let written = said(&checked.package.yaml);
        let state = &written["pages"][0]["components"][1]["show"]["states"][1];
        assert_eq!(*state, serde_json::json!({ "value": "off", "keys": "c" }));
    }

    /// It has one only in Spanish: who reads in another language gives it the one of the rest.
    #[test]
    fn a_state_with_a_name_only_in_another_language_can_have_one() {
        let yaml = STATES.replace(
            r#"{ when: { below: 10 }, label: "Idle" }"#,
            r#"{ when: { below: 10 }, languages: { es: { label: "Libre" } } }"#,
        );
        assert_ne!(yaml, STATES);
        let bench = Bench::new("state-named-apart", &yaml);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        let idle = &mut button(&mut draft, "load").faces[1];
        assert_eq!(idle.label, None);
        idle.label = Some("Idle".into());
        let checked = bench.save(&opened, &draft).unwrap();
        let written = said(&checked.package.yaml);
        let state = &written["pages"][0]["components"][2]["show"]["states"][1];
        assert_eq!(state["label"], "Idle");
        assert_eq!(state["languages"]["es"]["label"], "Libre");
    }

    /// A macro that takes longer than a press may.
    fn too_slow() -> EditAction {
        EditAction::Steps(vec![
            EditStep::Keys {
                keys: vec!["m".into()],
                hold_ms: None,
            },
            EditStep::Wait(2000),
            EditStep::Wait(1100),
            EditStep::Keys {
                keys: vec!["n".into()],
                hold_ms: None,
            },
        ])
    }

    #[test]
    fn a_locked_panel_keeps_a_button_that_unlocks_it() {
        let bench = Bench::new("lock", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "lock").tap = key("l");
        let mut situation = Situation::of(&*bench.panel.lock().unwrap());
        assert!(check(&opened, &draft, &situation).is_ok());
        situation.locked = true;
        assert_eq!(
            check(&opened, &draft, &situation).unwrap_err(),
            EditError::NoUnlock
        );
    }

    #[test]
    fn a_draft_of_another_template_is_not_known() {
        let bench = Bench::new("number", TEMPLATE);
        let (dto, _) = bench.open();
        let get = |key: &str, revision| bench.all.get(Some(key), revision, revision).err();
        assert_eq!(get("mine.yaml", dto.revision), None);
        assert_eq!(get("other.yaml", dto.revision), Some(EditError::Changed));
        assert_eq!(get("mine.yaml", dto.revision + 1), Some(EditError::Changed));
    }

    #[test]
    fn a_button_the_panel_does_not_show_says_why() {
        let yaml = TEMPLATE.replace(r#"keys: "b""#, r#"action: "app.launch:discord""#);
        let bench = Bench::new("absent", &yaml);
        let (_, opened) = bench.open();
        let on_panel = |id: &str| {
            let mut buttons = opened.template.buttons.iter();
            buttons
                .find(|button| button.id == id)
                .unwrap()
                .on_panel
                .clone()
        };
        assert_eq!(on_panel("build"), OnPanel::NoLauncher("discord".into()));
        assert_eq!(on_panel("map"), OnPanel::Shown);
        // Nothing was changed, whatever the panel shows.
        assert_eq!(
            changes(&opened.template, &opened.template),
            Vec::<Change>::new()
        );
    }

    /// The template of Plinth of these tests, by its key.
    const PLINTHS: &str = "builtin:editor/";

    const SWORD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8"><rect width="8" height="8" fill="#ffffff"/></svg>"##;

    /// [`TEMPLATE`] with a picture of its own.
    fn pictured() -> String {
        let yaml = TEMPLATE.replace(r#"icon: "lucide:sword""#, r#"image: "img/sword.svg""#);
        assert_ne!(yaml, TEMPLATE);
        yaml
    }

    /// `yaml` with H on the button `map`, as [`with_h`] leaves it.
    fn h_on_map(yaml: &str) -> String {
        let changed = yaml.replace(r#"keys: "m""#, r#"keys: "h""#);
        assert_ne!(changed, yaml);
        changed
    }

    /// The draft of `opened` with H on the button `map`.
    fn with_h(opened: &Opened) -> EditTemplate {
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = key("h");
        draft
    }

    fn association(program: &str, label: &str, template: &str) -> Association {
        Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        }
    }

    /// Every file below `dir`, by its path.
    fn files_in(dir: &Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(files_in(&path));
            } else {
                let bytes = std::fs::read(&path).unwrap();
                files.insert(path, bytes);
            }
        }
        files
    }

    /// An `ApplicationsStore` with these that cannot be written.
    struct Unwritable(Vec<Association>);

    impl Unwritable {
        fn why() -> StoreError {
            StoreError {
                file: "applications.json",
                problem: StoreProblem::NotWritten("the disk is full".into()),
            }
        }
    }

    impl ApplicationsStore for Unwritable {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            Ok(self.0.clone())
        }

        fn save(&self, _all: &[Association]) -> Result<(), StoreError> {
            Err(Self::why())
        }
    }

    impl Bench {
        /// The template `shown` on the panel, or the compiled one, with `last` as
        /// what the user chose: `builtin:editor/`, which has a picture, and the
        /// user's `mine.yaml` are there. The applications have `associations`.
        fn showing(
            test: &str,
            shown: Option<&str>,
            last: Option<&str>,
            associations: &[Association],
        ) -> Self {
            let root =
                std::env::temp_dir().join(format!("plinth-copy-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("user")).unwrap();
            std::fs::create_dir_all(root.join("builtin/editor/img")).unwrap();
            std::fs::write(root.join("user/mine.yaml"), TEMPLATE).unwrap();
            std::fs::write(root.join("builtin/editor/template.yaml"), pictured()).unwrap();
            std::fs::write(root.join("builtin/editor/img/sword.svg"), SWORD).unwrap();
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            let mut prefs = InMemoryConfigStore::default().load().unwrap();
            prefs.last_template = last.map(str::to_string);
            let panel = Panel::new(
                &read(&folders, shown).unwrap(),
                StaticKeybindProvider::none(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::new(prefs),
                PANEL_SIZE,
            )
            .expect("the template loads")
            .named(shown.map(str::to_string));
            Self {
                root,
                folders,
                panel: Mutex::new(panel),
                all: OpenedTemplates::default(),
                store: Box::new(InMemoryApplications::new(associations.to_vec())),
                follow: Mutex::new(AppFollow::new(associations.to_vec())),
            }
        }

        /// The template on the panel, whichever it is, opened to edit it.
        fn open_shown(&self) -> (EditorDto, Arc<Opened>) {
            let dto = open_on(&self.folders, &self.panel, &self.all, UiLanguage::English).unwrap();
            let opened = self
                .all
                .get(dto.key.as_deref(), dto.revision, dto.revision)
                .unwrap();
            (dto, opened)
        }

        fn save_as(
            &self,
            opened: &Opened,
            draft: &EditTemplate,
            as_copy: bool,
        ) -> Result<SavedAs, EditError> {
            let places = Places {
                folders: &self.folders,
                store: self.store.as_ref(),
                follow: &self.follow,
                panel: &self.panel,
            };
            save_on(&places, opened, draft, as_copy)
        }

        /// The name of the template on the panel.
        fn shown(&self) -> Option<String> {
            self.panel
                .lock()
                .unwrap()
                .template_name()
                .map(str::to_string)
        }

        /// What the user chose, as it is saved.
        fn chosen(&self) -> Option<String> {
            let panel = self.panel.lock().unwrap();
            let saved = panel.config().load().unwrap().last_template;
            assert_eq!(panel.last_template(), saved.as_deref());
            saved
        }

        /// The program `name` rules, or the desktop: whether the panel changed.
        fn go_to(&self, name: Option<&str>) -> bool {
            let front = name.map_or(Front::Desktop, |name| {
                Front::App(FrontApp {
                    name: AppName::new(name).unwrap(),
                    run: Run {
                        // One of its own for each.
                        pid: name.bytes().map(u32::from).sum(),
                        started: 7,
                    },
                })
            });
            let mut follow = self.follow.lock().unwrap();
            let now = Instant::now();
            follow.see(front.clone(), true, now);
            assert!(follow.see(front, true, now + STEADY), "{name:?} rules");
            settle_panel(&self.folders, &mut follow, &mut *self.panel.lock().unwrap())
        }

        /// The keys the button `map` of the panel sends.
        fn keys_of_map(&self) -> Vec<plinth_domain::KeyChord> {
            let panel = self.panel.lock().unwrap();
            let map = ComponentId::new("map");
            let map = panel.loaded_template().find_component(&map).unwrap();
            match &map.action {
                Some(Action::Keys(keys)) => keys.steps().to_vec(),
                other => panic!("it sends keys, not {other:?}"),
            }
        }

        /// The user's templates, as they are listed.
        fn mine(&self) -> Vec<String> {
            self.folders.user.list().unwrap()
        }
    }

    #[test]
    fn a_builtin_is_never_written() {
        // Whatever is asked for, it goes to a copy.
        for as_copy in [false, true] {
            let bench = Bench::showing("builtin", Some(PLINTHS), Some(PLINTHS), &[]);
            let plinths = files_in(&bench.root.join("builtin"));
            let (dto, opened) = bench.open_shown();
            assert!(!dto.own, "{as_copy}");
            assert_eq!(dto.copy_name.as_deref(), Some("editor"), "{as_copy}");

            let saved = bench.save_as(&opened, &with_h(&opened), as_copy).unwrap();

            assert_eq!(files_in(&bench.root.join("builtin")), plinths, "{as_copy}");
            assert_eq!(saved.key, "editor/", "{as_copy}");
            assert_eq!(saved.still, None, "{as_copy}");
            assert_eq!(bench.mine(), ["editor/", "mine.yaml"], "{as_copy}");
            let copy = bench.folders.read("editor/").unwrap();
            assert_eq!(copy.yaml, h_on_map(&pictured()), "{as_copy}");
            let picture = bench.root.join("user/editor/img/sword.svg");
            assert_eq!(std::fs::read_to_string(picture).unwrap(), SWORD);

            // The panel has the copy, which is the user's choice now.
            assert_eq!(bench.shown().as_deref(), Some("editor/"), "{as_copy}");
            let wanted = plinth_infra::key_names::parse_chord("h").unwrap();
            assert_eq!(bench.keys_of_map(), [wanted], "{as_copy}");
            assert_eq!(bench.chosen().as_deref(), Some("editor/"), "{as_copy}");
        }
    }

    #[test]
    fn the_copy_says_its_name_before_it_is_made() {
        let bench = Bench::showing("name", Some(PLINTHS), None, &[]);
        std::fs::create_dir_all(bench.root.join("user/editor")).unwrap();
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.copy_name.as_deref(), Some("editor 2"));
        // To open it makes nothing.
        assert_eq!(bench.mine(), ["mine.yaml"]);
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(saved.key, "editor 2/");

        // From then on it is one of the user's, written where it is.
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.key.as_deref(), Some("editor 2/"));
        assert_eq!((dto.own, dto.copy_name), (true, None));
        let mut draft = opened.template.clone();
        button(&mut draft, "build").tap = key("n");
        let saved = bench.save_as(&opened, &draft, false).unwrap();
        assert_eq!(saved.key, "editor 2/");
        assert_eq!(bench.mine(), ["editor 2/", "mine.yaml"]);
        assert_eq!(
            bench.folders.read("editor 2/").unwrap().yaml,
            h_on_map(&pictured()).replace(r#"keys: "b""#, r#"keys: "n""#)
        );
    }

    #[test]
    fn every_application_of_the_original_moves_to_the_copy() {
        let bench = Bench::showing(
            "applications",
            Some(PLINTHS),
            Some(PLINTHS),
            &[
                association("game.exe", "The game", PLINTHS),
                association("chat.exe", "The chat", "mine.yaml"),
                association("notes.exe", "The notes", PLINTHS),
            ],
        );
        let (_, opened) = bench.open_shown();

        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();

        let moved = [
            association("game.exe", "The game", "editor/"),
            association("chat.exe", "The chat", "mine.yaml"),
            association("notes.exe", "The notes", "editor/"),
        ];
        assert_eq!(saved.still, None);
        assert_eq!(bench.store.load().unwrap(), moved);
        assert_eq!(bench.follow.lock().unwrap().associations(), moved);
    }

    #[test]
    fn an_application_brings_the_copy_and_not_the_original() {
        let game = [association("game.exe", "The game", PLINTHS)];
        let bench = Bench::showing("game", Some("mine.yaml"), Some("mine.yaml"), &game);
        assert!(bench.go_to(Some("game.exe")));
        assert_eq!(bench.shown().as_deref(), Some(PLINTHS));
        let (_, opened) = bench.open_shown();

        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        // It is on the panel for the game, and what the user chose is the same.
        assert_eq!(bench.shown().as_deref(), Some("editor/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine.yaml"));
        assert!(bench.go_to(None));
        assert_eq!(bench.shown().as_deref(), Some("mine.yaml"));
        assert!(bench.go_to(Some("game.exe")));
        assert_eq!(bench.shown().as_deref(), Some("editor/"));
        let wanted = plinth_infra::key_names::parse_chord("h").unwrap();
        assert_eq!(bench.keys_of_map(), [wanted]);
    }

    #[test]
    fn one_kept_by_hand_moves_too() {
        // The game has the user's, and the one of Plinth was kept in it by hand; in
        // the chat it is the other way round.
        let bench = Bench::showing(
            "kept",
            Some("mine.yaml"),
            Some("mine.yaml"),
            &[
                association("game.exe", "The game", "mine.yaml"),
                association("chat.exe", "The chat", PLINTHS),
            ],
        );
        let keep = |asked: &str| {
            let mut follow = bench.follow.lock().unwrap();
            let on_panel = follow.wanted().unwrap().to_string();
            let id = follow.ask(asked, &on_panel).unwrap().id;
            assert!(follow.answer(id, true));
        };
        bench.go_to(Some("chat.exe"));
        keep("mine.yaml");
        bench.go_to(Some("game.exe"));
        keep(PLINTHS);
        let settle = || {
            let mut follow = bench.follow.lock().unwrap();
            settle_panel(
                &bench.folders,
                &mut follow,
                &mut *bench.panel.lock().unwrap(),
            )
        };
        settle();
        assert_eq!(bench.shown().as_deref(), Some(PLINTHS));
        let (_, opened) = bench.open_shown();

        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        // The panel is up to date with it already.
        assert_eq!(bench.follow.lock().unwrap().wanted(), Some("editor/"));
        assert_eq!(bench.shown().as_deref(), Some("editor/"));
        assert!(!settle());
        // The chat has the copy for its own, and keeps what it kept.
        bench.go_to(Some("chat.exe"));
        let follow = bench.follow.lock().unwrap();
        assert_eq!(follow.owner().unwrap().template, "editor/");
        assert_eq!(follow.wanted(), Some("mine.yaml"));
    }

    #[test]
    fn when_the_applications_cannot_be_kept_the_copy_stays() {
        let all = [
            association("game.exe", "The game", PLINTHS),
            association("chat.exe", "The chat", "mine.yaml"),
            association("notes.exe", "The notes", PLINTHS),
        ];
        let mut bench = Bench::showing("unwritable", Some(PLINTHS), Some(PLINTHS), &all);
        bench.store = Box::new(Unwritable(all.to_vec()));
        let (_, opened) = bench.open_shown();

        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();

        assert_eq!(saved.key, "editor/");
        let still = vec!["The game".to_string(), "The notes".to_string()];
        assert_eq!(saved.still, Some((still, Unwritable::why())));
        let copy = bench.folders.read("editor/").unwrap();
        assert_eq!(copy.yaml, h_on_map(&pictured()));
        assert_eq!(bench.shown().as_deref(), Some("editor/"));
        assert_eq!(bench.chosen().as_deref(), Some("editor/"));
        // They have what the file says.
        assert_eq!(bench.follow.lock().unwrap().associations(), all);

        // With no application to move there is nothing to say.
        let all = [association("chat.exe", "The chat", "mine.yaml")];
        let mut bench = Bench::showing("unwritable", Some(PLINTHS), Some(PLINTHS), &all);
        bench.store = Box::new(Unwritable(all.to_vec()));
        let (_, opened) = bench.open_shown();
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(saved.still, None);
    }

    #[test]
    fn a_first_edit_survives_a_restart() {
        // A new installation: the user has never chosen a template.
        let bench = Bench::showing("restart", Some(PLINTHS), None, &[]);
        let (_, opened) = bench.open_shown();
        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        // What Plinth does with what is saved when it starts again.
        let last = bench.chosen();
        let startup = pick_startup_template(&bench.folders, last.as_deref(), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(startup.name.as_deref(), Some("editor/"));
        assert_eq!(startup.refused, None);
        assert_eq!(startup.package.yaml, h_on_map(&pictured()));
    }

    #[test]
    fn a_choice_that_no_longer_opens_gives_way_to_the_copy() {
        for (test, last) in [
            ("choice-gone", "gone.yaml"),
            ("choice-broken", "broken.yaml"),
        ] {
            let bench = Bench::showing(test, Some(PLINTHS), Some(last), &[]);
            std::fs::write(bench.root.join("user/broken.yaml"), "pages: nope").unwrap();
            let (_, opened) = bench.open_shown();

            bench.save_as(&opened, &with_h(&opened), false).unwrap();

            // It is what Plinth starts with again.
            assert_eq!(bench.chosen().as_deref(), Some("editor/"), "{last}");
        }

        // One that opens is only waiting, for its display or for room.
        let bench = Bench::showing("choice-waits", Some(PLINTHS), Some("mine.yaml"), &[]);
        let (_, opened) = bench.open_shown();
        bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(bench.chosen().as_deref(), Some("mine.yaml"));
    }

    #[test]
    fn mine_in_a_copy_is_the_choice_with_a_game_in_front() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let bench = Bench::showing("copy-game", Some(PLINTHS), Some(PLINTHS), &game);
        assert!(bench.go_to(Some("game.exe")));
        let (_, opened) = bench.open_shown();
        std::fs::write(
            bench.root.join("user/mine.yaml"),
            format!("{TEMPLATE}# mine\n"),
        )
        .unwrap();

        let saved = bench.save_as(&opened, &with_h(&opened), true).unwrap();

        assert_eq!(saved.key, "mine 2/");
        assert_eq!(bench.chosen().as_deref(), Some("mine 2/"));
        // The game has the one it had.
        assert_eq!(bench.store.load().unwrap(), game);
    }

    /// What makes the window offer to read the file again or to save in a copy.
    #[test]
    fn a_file_that_changed_is_told_apart_from_other_failures() {
        for (error, changed) in [
            (EditError::Changed, true),
            (EditError::NotWhatWasAsked, false),
            (EditError::System("the disk is full".into()), false),
            (EditError::NeedsFolder("mine".into()), false),
        ] {
            let reason = ReasonDto {
                message: "why".into(),
                original: None,
            };
            // It was only whether the file changed; now it says too the folder it
            // would be, for the window to ask about it.
            let folder = match &error {
                EditError::NeedsFolder(name) => Some(name.clone()),
                _ => None,
            };
            assert_eq!(
                serde_json::to_value(NotSavedDto::new(&error, reason)).unwrap(),
                serde_json::json!({
                    "message": "why",
                    "original": null,
                    "changed": changed,
                    "becomesFolder": folder,
                }),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_file_that_is_gone_changed_outside() {
        let bench = Bench::showing("gone-file", Some("mine.yaml"), Some("mine.yaml"), &[]);
        let (_, opened) = bench.open_shown();
        std::fs::remove_file(bench.root.join("user/mine.yaml")).unwrap();

        let refused = bench.save_as(&opened, &with_h(&opened), false).err();
        assert_eq!(refused, Some(EditError::Changed));

        // So it can go to a copy, which takes the name that is free now.
        let saved = bench.save_as(&opened, &with_h(&opened), true).unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(bench.chosen().as_deref(), Some("mine/"));
    }

    /// Applications whose list cannot be read.
    struct Unreadable;

    impl ApplicationsStore for Unreadable {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            Err(StoreError {
                file: "applications.json",
                problem: StoreProblem::Unreadable("no".into()),
            })
        }

        fn save(&self, _all: &[Association]) -> Result<(), StoreError> {
            panic!("a list that was not read is not written over")
        }
    }

    #[test]
    fn applications_that_cannot_be_read_are_told() {
        let mut bench = Bench::showing("unreadable-apps", Some(PLINTHS), Some(PLINTHS), &[]);
        bench.store = Box::new(Unreadable);
        let (_, opened) = bench.open_shown();

        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();

        assert_eq!(saved.key, "editor/");
        assert_eq!(
            saved.still,
            Some((Vec::new(), Unreadable.load().unwrap_err()))
        );
    }

    #[test]
    fn a_copy_made_while_a_game_comes_waits_for_its_turn() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let bench = Bench::showing("turn", Some(PLINTHS), Some(PLINTHS), &game);
        let (_, opened) = bench.open_shown();
        assert!(bench.go_to(Some("game.exe")));
        let generation = bench.panel.lock().unwrap().render().generation;

        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        assert_eq!(bench.shown().as_deref(), Some("mine.yaml"));
        let now = bench.panel.lock().unwrap().render().generation;
        assert_eq!(now, generation, "the panel was not touched");
        assert!(bench.go_to(None));
        assert_eq!(bench.shown().as_deref(), Some("editor/"));
    }

    #[test]
    fn the_tray_lists_the_copy() {
        let bench = Bench::showing("tray", Some(PLINTHS), None, &[]);
        let (_, opened) = bench.open_shown();
        let entries = || {
            let active = bench.shown();
            let language = UiLanguage::English;
            let lines = templates_menu_for(
                &bench.folders,
                active.as_deref(),
                PANEL_SIZE,
                false,
                language,
            );
            let templates = lines.into_iter().filter_map(|line| match line {
                MenuLine::Template(entry) => Some((entry.label, entry.checked)),
                _ => None,
            });
            templates.collect::<Vec<_>>()
        };
        let entry = |label: &str, checked| (label.to_string(), checked);
        assert_eq!(entries(), [entry("editor/", true), entry("mine", false)]);

        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        // The one of Plinth, and then the user's, none of them marked as invalid.
        assert_eq!(
            entries(),
            [
                entry("editor/", false),
                entry("editor/", true),
                entry("mine", false)
            ]
        );
    }

    #[test]
    fn the_embedded_template_is_copied() {
        let bench = Bench::showing("embedded", None, None, &[]);
        let (dto, opened) = bench.open_shown();
        assert_eq!((dto.key, dto.own), (None, false));
        assert_eq!(dto.copy_name.as_deref(), Some("desktop"));
        let mut draft = opened.template.clone();
        button(&mut draft, "volume_up").tap = key("h");

        let saved = bench.save_as(&opened, &draft, false).unwrap();

        assert_eq!(saved.key, "desktop/");
        let wanted = DESKTOP_FALLBACK_TEMPLATE.replace(r#"keys: "volumeup""#, r#"keys: "h""#);
        assert_ne!(wanted, DESKTOP_FALLBACK_TEMPLATE);
        assert_eq!(bench.folders.read("desktop/").unwrap().yaml, wanted);
        assert_eq!(bench.shown().as_deref(), Some("desktop/"));
        assert_eq!(bench.chosen().as_deref(), Some("desktop/"));
    }

    #[test]
    fn a_file_changed_outside_is_not_overwritten() {
        let all = [association("game.exe", "The game", "mine.yaml")];
        let bench = Bench::showing("outside", Some("mine.yaml"), Some("mine.yaml"), &all);
        let (dto, opened) = bench.open_shown();
        assert_eq!((dto.own, dto.copy_name), (true, None));
        let outside = format!("{TEMPLATE}# mine\n");
        std::fs::write(bench.root.join("user/mine.yaml"), &outside).unwrap();

        let refused = bench.save_as(&opened, &with_h(&opened), false).err();

        assert_eq!(refused, Some(EditError::Changed));
        assert_eq!(bench.file(), outside);
        // No copy is made without asking, and the panel is as it was.
        assert_eq!(bench.mine(), ["mine.yaml"]);
        assert_eq!(bench.panel.lock().unwrap().render().generation, 1);

        // Read again, it is what is in the file, and it can be saved.
        let (_, opened) = bench.open_shown();
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(saved.key, "mine.yaml");
        assert_eq!(bench.file(), h_on_map(&outside));
    }

    /// A picture may be deleted just after it is written.
    #[test]
    fn what_the_panel_says_after_saving_is_told_as_saved() {
        let bench = Bench::new("said-after", TEMPLATE);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let mut checked = check(&opened, &opened.template, &situation).unwrap();

        checked.put(Ok(()));
        assert_eq!(checked.not_shown, None);

        let gone = TemplateError::Missing {
            field: "pages".into(),
        };
        checked.put(Err(Refusal::DidNotLoad(gone.clone())));
        assert_eq!(checked.not_shown, Some(EditError::Template(gone)));
    }

    #[test]
    fn mine_go_to_a_copy_when_the_file_changed() {
        let all = [
            association("game.exe", "The game", "mine.yaml"),
            association("chat.exe", "The chat", PLINTHS),
        ];
        let bench = Bench::showing("mine-copy", Some("mine.yaml"), Some("mine.yaml"), &all);
        let (_, opened) = bench.open_shown();
        let outside = format!("{TEMPLATE}# mine\n");
        std::fs::write(bench.root.join("user/mine.yaml"), &outside).unwrap();

        let saved = bench.save_as(&opened, &with_h(&opened), true).unwrap();

        // `mine` is the name of the file.
        assert_eq!(saved.key, "mine 2/");
        assert_eq!(saved.still, None);
        assert_eq!(bench.file(), outside);
        assert_eq!(bench.mine(), ["mine 2/", "mine.yaml"]);
        let copy = bench.folders.read("mine 2/").unwrap();
        assert_eq!(copy.yaml, h_on_map(TEMPLATE));
        // It is the user's now, and the applications have the one they had.
        assert_eq!(bench.shown().as_deref(), Some("mine 2/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine 2/"));
        assert_eq!(bench.store.load().unwrap(), all);
        assert_eq!(bench.follow.lock().unwrap().associations(), all);
    }

    #[test]
    fn a_draft_with_a_problem_makes_no_copy() {
        let all = [association("game.exe", "The game", PLINTHS)];
        let bench = Bench::showing("problem-copy", Some(PLINTHS), Some(PLINTHS), &all);
        let (_, opened) = bench.open_shown();
        let mut draft = with_h(&opened);
        button(&mut draft, "build").label = " ".into();

        let refused = bench.save_as(&opened, &draft, false).err();

        assert_eq!(refused, Some(EditError::NoName("build".into())));
        let user = files_in(&bench.root.join("user"));
        assert_eq!(user.len(), 1, "{:?}", user.keys());
        assert_eq!(bench.shown().as_deref(), Some(PLINTHS));
        assert_eq!(bench.chosen().as_deref(), Some(PLINTHS));
        assert_eq!(bench.store.load().unwrap(), all);
    }

    #[test]
    fn the_editor_has_every_launcher_and_says_which_are_shown() {
        use plinth_infra::launchers::{LaunchTarget, LauncherEntry, TableLaunchers};

        let bench = Bench::new("launchers", TEMPLATE);
        assert_eq!(bench.open().0.launchers.len(), 0, "a panel with none");

        let entry = |name: &str, target: &str, show| LauncherEntry {
            name: plinth_domain::LauncherName::new(name).unwrap(),
            target: LaunchTarget::parse(target).unwrap(),
            args: Vec::new(),
            show,
        };
        let entries = vec![
            entry("notes", "there.exe", true),
            entry("steam", "missing.exe", true),
            entry("browser", "there.exe", false),
            entry("discord", "there.exe", true),
        ];
        let launchers = TableLaunchers::new(
            entries,
            Box::new(|_, _| Ok(())),
            Box::new(|target: &LaunchTarget| target.as_str() == "there.exe"),
        );
        bench
            .panel
            .lock()
            .unwrap()
            .set_launchers(Arc::new(launchers));

        let sent = serde_json::to_value(bench.open().0).unwrap();
        assert_eq!(
            sent["launchers"],
            serde_json::json!([
                { "name": "notes", "shown": true },
                { "name": "steam", "shown": false },
                { "name": "browser", "shown": false },
                { "name": "discord", "shown": true },
            ])
        );
    }

    /// What `yaml` says, however it is laid out.
    fn said(yaml: &str) -> serde_json::Value {
        plinth_infra::strict_yaml::from_str(yaml).unwrap_or_else(|error| panic!("{error}\n{yaml}"))
    }

    /// `yaml` with `to` in place of `from`, which is in it.
    fn with(yaml: &str, from: &str, to: &str) -> String {
        assert!(yaml.contains(from), "no `{from}`");
        yaml.replace(from, to)
    }

    #[test]
    fn a_hold_that_is_changed_is_saved_without_its_stop_on_key() {
        let yaml = with(TEMPLATE, r#"keys: "m""#, r#"hold: "m", stop_on_key: false"#);
        let bench = Bench::new("stop-on-key", &yaml);

        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = Some(EditAction::Hold("h".into()));
        bench.save(&opened, &draft).unwrap();
        let another_key = with(&yaml, r#"hold: "m""#, r#"hold: "h""#);
        assert_eq!(bench.file(), another_key);

        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = key("h");
        bench.save(&opened, &draft).unwrap();
        assert_eq!(said(&bench.file()), said(&h_on_map(TEMPLATE)));
    }

    #[test]
    fn the_states_are_kept() {
        let show = r#"show: { source: self.toggle, states: [{ value: on, label: "Stop", keys: "f13" }, { value: off, label: "Go" }] }"#;
        let yaml = with(TEMPLATE, r#"keys: "b""#, &format!(r#"keys: "b", {show}"#));
        let bench = Bench::new("states", &yaml);
        let (_, opened) = bench.open();
        let faces = vec![
            EditFace {
                value: "on".into(),
                label: Some("Stop".into()),
                label_language: None,
                tap: key("f13"),
                look: Look::default(),
            },
            EditFace {
                value: "off".into(),
                label: Some("Go".into()),
                label_language: None,
                tap: None,
                look: Look::default(),
            },
        ];
        let mut draft = opened.template.clone();
        let build = button(&mut draft, "build");
        assert!(build.shows);
        assert_eq!(build.faces, faces);
        build.label = "Works".into();
        build.cell.col = 2;
        build.long_press = key("n");
        build.double_tap = Some(EditAction::Hold("c".into()));
        let wanted = build.clone();

        bench.save(&opened, &draft).unwrap();

        assert!(bench.file().contains(show), "{}", bench.file());
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        let build = button(&mut draft, "build");
        assert_eq!(*build, wanted);
        assert_eq!((&build.tap, &build.faces), (&key("b"), &faces));

        // It can be taken away too, and the rest stays.
        draft.buttons.retain(|button| button.id != "build");
        bench.save(&opened, &draft).unwrap();
        let mut left = said(&yaml);
        let of_the_page = left["pages"][0]["components"].as_array_mut().unwrap();
        of_the_page.retain(|button| button["id"] != "build");
        assert_eq!(said(&bench.file()), left);
    }

    /// A button of a cell with a key, as the page makes a new one.
    fn new_button(id: &str, place: Place, row: u16, col: u16) -> EditButton {
        EditButton {
            id: id.into(),
            place,
            cell: Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
            },
            label: "Fishing".into(),
            label_language: None,
            tap: key("n"),
            long_press: None,
            double_tap: None,
            faces: Vec::new(),
            shows: false,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            on_panel: OnPanel::Shown,
        }
    }

    fn root_page(page: &str) -> Place {
        Place::Page {
            folder: None,
            page: page.into(),
        }
    }

    fn without(template: &EditTemplate, ids: &[&str]) -> EditTemplate {
        let mut draft = template.clone();
        draft
            .buttons
            .retain(|button| !ids.contains(&button.id.as_str()));
        assert_eq!(draft.buttons.len() + ids.len(), template.buttons.len());
        draft
    }

    /// Checks `draft` on the panel of `bench`, which is `locked` or not.
    fn judge(
        bench: &Bench,
        opened: &Opened,
        draft: &EditTemplate,
        locked: bool,
    ) -> Result<(), EditError> {
        let mut situation = Situation::of(&*bench.panel.lock().unwrap());
        situation.locked = locked;
        check(opened, draft, &situation).map(|_| ())
    }

    /// What the page gets of `error`: its reason, and what it says.
    fn told(error: &EditError) -> (&'static str, String) {
        let problem = problem_of(error, "mine", UiLanguage::English);
        assert_eq!(problem.original, None);
        (problem.reason, problem.message)
    }

    /// The rows and the columns of the page `n`.
    fn size_of(template: &EditTemplate, n: usize) -> (u16, u16) {
        (template.pages[n].rows, template.pages[n].cols)
    }

    #[test]
    fn a_new_button_is_written_and_goes_to_the_panel() {
        let bench = Bench::new("new-button", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        let new = [
            new_button("button_1", root_page("menus"), 1, 1),
            new_button("button_2", Place::Sidebar, 1, 0),
        ];
        draft.buttons.extend(new.clone());

        bench.save(&opened, &draft).unwrap();

        let mut expected = said(TEMPLATE);
        for (list, row, col, id) in [
            ("/pages/0/components", 1, 1, "button_1"),
            ("/sidebar/components", 1, 0, "button_2"),
        ] {
            let list = expected.pointer_mut(list).unwrap().as_array_mut().unwrap();
            list.push(serde_json::json!({
                "id": id,
                "position": { "row": row, "col": col },
                "label": "Fishing",
                "keys": "n",
            }));
        }
        assert_eq!(said(&bench.file()), expected);
        let (_, opened) = bench.open();
        for one in new {
            assert_eq!(*button(&mut opened.template.clone(), &one.id), one);
            let panel = bench.panel.lock().unwrap();
            let id = ComponentId::new(one.id.as_str());
            assert!(panel.loaded_template().find_component(&id).is_some());
        }
    }

    #[test]
    fn a_page_keeps_its_size_without_its_farthest_button() {
        let bench = Bench::new("farthest", TEMPLATE);
        let (_, opened) = bench.open();
        assert_eq!(size_of(&opened.template, 0), (2, 3));
        // Another one opens the folder, so that the farthest can go.
        let mut draft = without(&opened.template, &["open_raid"]);
        button(&mut draft, "build").tap = Some(EditAction::App("app.open_folder:raid".into()));

        bench.save(&opened, &draft).unwrap();

        let grid = serde_json::json!({ "rows": 2, "cols": 3 });
        assert_eq!(said(&bench.file())["pages"][0]["grid"], grid);
        assert_eq!(size_of(&bench.open().1.template, 0), (2, 3));
    }

    #[test]
    fn the_size_of_a_page_is_saved_larger_and_smaller() {
        let bench = Bench::new("size", TEMPLATE);
        let mut expected = said(TEMPLATE);
        // The last one is smaller than what the file says by then.
        for (rows, cols) in [(3, 5), (4, 5), (2, 4)] {
            let (_, opened) = bench.open();
            let mut draft = opened.template.clone();
            (draft.pages[0].rows, draft.pages[0].cols) = (rows, cols);

            let saved = bench.save(&opened, &draft);

            assert!(saved.is_ok(), "{rows} x {cols}: {saved:?}");
            expected["pages"][0]["grid"] = serde_json::json!({ "rows": rows, "cols": cols });
            assert_eq!(said(&bench.file()), expected, "only that page changes");
            assert_eq!(size_of(&bench.open().1.template, 0), (rows, cols));
        }
    }

    /// The page keeps what there was before each change, with the least size
    /// the file asked for then.
    #[test]
    fn a_size_that_was_saved_can_be_undone() {
        let bench = Bench::new("size-undone", TEMPLATE);
        let (_, first) = bench.open();
        let mut draft = first.template.clone();
        draft.pages[0].rows = 4;
        bench.save(&first, &draft).unwrap();
        let (_, second) = bench.open();
        assert_eq!(size_of(&second.template, 0), (4, 3));

        bench.save(&second, &first.template).unwrap();

        assert_eq!(size_of(&bench.open().1.template, 0), (2, 3));
    }

    #[test]
    fn the_last_button_of_a_page_stays() {
        let bench = Bench::new("last-button", TEMPLATE);
        let (_, opened) = bench.open();
        let empty = |page: &str| Err::<(), _>(EditError::EmptyPage(page.into()));

        let draft = without(&opened.template, &["attack"]);
        assert_eq!(judge(&bench, &opened, &draft, false), empty("Combat"));
        assert_eq!(
            bench.save(&opened, &draft).unwrap_err(),
            EditError::EmptyPage("Combat".into())
        );
        assert_eq!(bench.file(), TEMPLATE);

        // It is said before anything else that is wrong too.
        let mut unnamed = draft.clone();
        button(&mut unnamed, "map").label = String::new();
        assert_eq!(judge(&bench, &opened, &unnamed, false), empty("Combat"));
        // The folder has no way back either.
        let draft = without(&opened.template, &["wolf", "back"]);
        assert_eq!(judge(&bench, &opened, &draft, false), empty("Marks"));
        // Taken to another page, it leaves its own as empty.
        let mut moved = opened.template.clone();
        let attack = button(&mut moved, "attack");
        attack.place = root_page("menus");
        attack.cell.col = 2;
        assert_eq!(judge(&bench, &opened, &moved, false), empty("Combat"));

        assert_eq!(
            told(&EditError::EmptyPage("Combat".into())),
            (
                "empty-page",
                "The page `Combat` would have no buttons.".into()
            )
        );
    }

    #[test]
    fn a_page_without_a_name_is_called_by_its_id() {
        let bench = Bench::new(
            "last-unnamed",
            &with(TEMPLATE, "    name: \"Combat\"\n", ""),
        );
        let (_, opened) = bench.open();
        assert_eq!(
            judge(
                &bench,
                &opened,
                &without(&opened.template, &["attack"]),
                false
            ),
            Err(EditError::EmptyPage("combat".into()))
        );
    }

    #[test]
    fn the_only_way_in_stays() {
        let bench = Bench::new("way-in", TEMPLATE);
        let (_, opened) = bench.open();
        let no_way = EditError::NoWayIn("Raid".into());
        let mut draft = without(&opened.template, &["open_raid"]);
        assert_eq!(judge(&bench, &opened, &draft, false), Err(no_way.clone()));
        // With another one it can go.
        button(&mut draft, "build").long_press =
            Some(EditAction::App("app.open_folder:raid".into()));
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));
        // What it does counts as much as whether it is there.
        let mut draft = opened.template.clone();
        button(&mut draft, "open_raid").tap = key("r");
        assert_eq!(judge(&bench, &opened, &draft, false), Err(no_way.clone()));

        assert_eq!(
            told(&no_way),
            ("no-way-in", "Nothing would open the folder `Raid`.".into())
        );
    }

    #[test]
    fn the_only_way_out_stays() {
        let bench = Bench::new("way-out", TEMPLATE);
        let (_, opened) = bench.open();
        let no_way = EditError::NoWayOut("Raid".into());
        let mut draft = without(&opened.template, &["back"]);
        assert_eq!(judge(&bench, &opened, &draft, false), Err(no_way.clone()));
        // One in the sidebar is a way back from every page.
        let mut home = new_button("button_1", Place::Sidebar, 1, 0);
        home.tap = Some(EditAction::App("app.home".into()));
        draft.buttons.push(home);
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));

        assert_eq!(
            told(&no_way),
            (
                "no-way-out",
                "There would be no way back from the folder `Raid`.".into()
            )
        );
    }

    #[test]
    fn a_folder_without_a_name_is_called_by_its_id() {
        let bench = Bench::new(
            "folder-unnamed",
            &with(TEMPLATE, "    name: \"Raid\"\n", ""),
        );
        let (_, opened) = bench.open();
        for (gone, error) in [
            ("open_raid", EditError::NoWayIn("raid".into())),
            ("back", EditError::NoWayOut("raid".into())),
        ] {
            let draft = without(&opened.template, &[gone]);
            assert_eq!(judge(&bench, &opened, &draft, false), Err(error));
        }
    }

    #[test]
    fn a_locked_panel_keeps_a_way_to_unlock() {
        let bench = Bench::new("unlock", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = without(&opened.template, &["lock"]);
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));
        assert_eq!(
            judge(&bench, &opened, &draft, true),
            Err(EditError::NoUnlock)
        );
        assert_eq!(told(&EditError::NoUnlock).0, "no-unlock");
        // A new one that does it is enough, wherever it is.
        let mut lock = new_button("button_1", root_page("menus"), 1, 1);
        lock.tap = Some(EditAction::App("app.toggle_lock".into()));
        draft.buttons.push(lock);
        assert_eq!(judge(&bench, &opened, &draft, true), Ok(()));
    }

    // --- Undoing what was saved ---

    /// A template with all a button can have and the editor does not know,
    /// written as people write it: comments, blank lines and quotes of both
    /// kinds.
    const DRESSED: &str = r##"schema_version: "1"
metadata: { game: "Demo", version: "dressed", author: "thenullstackdeveloper" }
pages:
  - id: main
    components:
      # The first one.
      - id: map
        position: { row: 0, col: 0 }
        label: { en: "Map", es: "Mapa" }   # as in the game
        icon: "lucide:map"
        style: { color.button.background.rest: "#202020" }
        keys: { en: "m", es: "p" }

      - id: run
        position: { row: 0, col: 1 }
        label: 'Run'
        # It goes on until it is touched again.
        hold: "w"
        stop_on_key: false
        long_press: { keys: { en: "r", es: "t" } }
      - id: mute
        position: { row: 1, col: 3 }
        label: "Mute"
        keys: "f13"
        show:
          source: self.toggle
          states:
            - { value: on, icon: "lucide:mic-off", tone: danger, label: { en: "Muted", es: "Callado" } }
            - { value: off, icon: "lucide:mic" }   # talking
      - { id: raid, position: { row: 0, col: 2 }, label: "Raid", action: "app.open_folder:raid" }
folders:
  - id: raid
    pages:
      - id: marks
        components:
          - { id: back, position: { row: 0, col: 0 }, label: "Back", action: "app.back" }
          # Only in a raid.
          - id: skull
            position: { row: 0, col: 1 }
            image: "img/sword.svg"
            label: "Skull"
            keys: "f7"
sidebar:
  default_side: right
  components:
    - id: lock
      position: { row: 0, col: 0 }
      icon: "lucide:lock"
      label: { en: "Lock", es: "Bloquear" }
      action: "app.toggle_lock"
    - id: chat
      position: { row: 1, col: 0 }
      icon: "lucide:message-circle"   # the bubble
      label: "Chat"
      keys: "enter"
"##;

    /// The page as it edits a template: its draft, with the text it is made of,
    /// saved and opened again as it does.
    struct Desk<'a> {
        bench: &'a Bench,
        now: EditorDto,
    }

    impl<'a> Desk<'a> {
        fn new(bench: &'a Bench) -> Self {
            let (now, _) = bench.open_shown();
            Self { bench, now }
        }

        /// What was opened, to go back to it.
        fn moment(&self) -> (u64, EditTemplate) {
            (self.now.revision, self.now.template.clone().into())
        }

        fn save(&mut self, moment: &(u64, EditTemplate)) -> Result<(), EditError> {
            self.save_as(moment, false)
        }

        fn save_as(&mut self, moment: &(u64, EditTemplate), copy: bool) -> Result<(), EditError> {
            let (base, draft) = moment;
            let EditorDto { key, revision, .. } = &self.now;
            let all = &self.bench.all;
            let opened = all.get(key.as_deref(), *revision, *base)?;
            let saved = self.bench.save_as(&opened, draft, copy)?;
            let number = keep_saved(all, *revision, &opened, saved.checked, &saved.key);
            let (now, _) = self.bench.open_shown();
            assert!(
                now.bases.contains(&number),
                "it goes on from what was saved"
            );
            self.now = now;
            Ok(())
        }

        fn text(&self) -> String {
            let folders = &self.bench.folders;
            read(folders, self.now.key.as_deref()).unwrap().yaml
        }
    }

    /// [`DRESSED`] on the panel, as a template of the user in its folder or as
    /// one of Plinth.
    fn dressed(test: &str, source: &str) -> Bench {
        let key = match source {
            "user" => "dressed/",
            _ => "builtin:dressed/",
        };
        let mut bench = Bench::showing(test, None, None, &[]);
        let folder = bench.root.join(source).join("dressed");
        std::fs::create_dir_all(folder.join("img")).unwrap();
        std::fs::write(folder.join("template.yaml"), DRESSED).unwrap();
        std::fs::write(folder.join("img/sword.svg"), SWORD).unwrap();
        let panel = Panel::new(
            &read(&bench.folders, Some(key)).unwrap(),
            StaticKeybindProvider::none(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads")
        .named(Some(key.into()));
        bench.panel = Mutex::new(panel);
        bench
    }

    fn of(
        moment: &(u64, EditTemplate),
        change: impl FnOnce(&mut EditTemplate),
    ) -> (u64, EditTemplate) {
        let (base, mut draft) = moment.clone();
        change(&mut draft);
        (base, draft)
    }

    /// On a page, in a folder and in the sidebar, one by one and all at once,
    /// with what the page keeps larger once its farthest button goes.
    #[test]
    fn a_button_taken_away_and_saved_comes_back_as_it_was() {
        for ids in [
            &["map"][..],
            &["run"],
            &["mute"],
            &["skull"],
            &["chat"],
            &["map", "run", "mute", "skull", "chat"],
        ] {
            let bench = dressed("undo", "user");
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let gone = (first.0, without(&first.1, ids));
            desk.save(&gone).unwrap();
            let after = desk.text();
            for _ in 0..3 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), DRESSED, "{ids:?}");
                // And done again.
                desk.save(&gone).unwrap();
                assert_eq!(desk.text(), after, "{ids:?}");
            }
        }
    }

    #[test]
    fn it_comes_back_after_other_changes_were_saved() {
        let bench = dressed("undo-between", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&(first.0, without(&first.1, &["mute"]))).unwrap();
        let second = desk.moment();
        let without_mute = desk.text();
        desk.save(&of(&second, |draft| button(draft, "chat").tap = key("t")))
            .unwrap();
        let third = desk.moment();
        desk.save(&(third.0, without(&third.1, &["map"]))).unwrap();

        desk.save(&third).unwrap();
        assert_eq!(desk.text(), with(&without_mute, r#""enter""#, r#""t""#));
        desk.save(&second).unwrap();
        assert_eq!(desk.text(), without_mute);
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), DRESSED);
    }

    /// What is changed in one that is back wins, and the rest of it stays.
    #[test]
    fn what_is_changed_once_it_is_back_is_all_that_changes() {
        let bench = dressed("undo-changed", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let gone = (first.0, without(&first.1, &["map"]));
        let named = |draft: &mut EditTemplate| button(draft, "map").label = "Atlas".into();
        let keyed = |draft: &mut EditTemplate| button(draft, "map").tap = key("h");
        let moved = |draft: &mut EditTemplate| button(draft, "map").cell.row = 1;
        type Case<'a> = (&'a dyn Fn(&mut EditTemplate), &'a str, &'a str);
        let cases: [Case<'_>; 3] = [
            (&named, r#"en: "Map""#, r#"en: "Atlas""#),
            (&keyed, r#"en: "m""#, r#"en: "h""#),
            (
                &moved,
                "map\n        position: { row: 0",
                "map\n        position: { row: 1",
            ),
        ];
        for (change, from, to) in cases {
            desk.save(&gone).unwrap();
            desk.save(&of(&first, change)).unwrap();
            assert_eq!(desk.text(), with(DRESSED, from, to));
        }

        // To another page it goes with all it has.
        desk.save(&gone).unwrap();
        let away = of(&first, |draft| {
            let marks = button(draft, "skull").place.clone();
            let map = button(draft, "map");
            (map.place, map.cell.col) = (marks, 2);
            draft.pages[1].cols = 3;
        });
        desk.save(&away).unwrap();
        let mut left = said(DRESSED);
        let mut map = left["pages"][0]["components"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        map["position"]["col"] = 2.into();
        let marks = &mut left["folders"][0]["pages"][0]["components"];
        marks.as_array_mut().unwrap().push(map);
        assert_eq!(said(&desk.text()), left);
        assert!(desk.text().contains("# as in the game"), "{}", desk.text());
    }

    /// One of Plinth is changed in a copy, and one of the user's can be: what
    /// was taken away on the way comes back in the copy, its picture too.
    #[test]
    fn it_comes_back_in_a_copy() {
        for (source, copy) in [("builtin", false), ("user", true)] {
            let bench = dressed(&format!("undo-copy-{source}"), source);
            let mut desk = Desk::new(&bench);
            let from = desk.now.key.clone();
            let first = desk.moment();
            let gone = (first.0, without(&first.1, &["skull", "map"]));
            desk.save_as(&gone, copy).unwrap();
            assert_ne!(desk.now.key, from);
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), DRESSED);
            assert_eq!(read(&bench.folders, from.as_deref()).unwrap().yaml, DRESSED);
        }
    }

    /// The same loss, without any button going: what goes with a gesture, with
    /// its keys by language or with the size of a page.
    #[test]
    fn what_goes_with_a_change_comes_back_with_it() {
        type Case<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate));
        let changes: [Case<'_>; 6] = [
            ("stop_on_key", &|draft| button(draft, "run").tap = key("h")),
            ("a gesture", &|draft| button(draft, "run").long_press = None),
            ("the keys by language", &|draft| {
                button(draft, "map").tap = Some(EditAction::Hold("m".into()));
            }),
            ("a size", &|draft| draft.pages[0].rows = 4),
            ("a place", &|draft| {
                let to = button(draft, "skull").place.clone();
                let mute = button(draft, "mute");
                (mute.place, mute.cell.row) = (to, 0);
                draft.pages[1].cols = 4;
            }),
            ("a comment", &|draft| {
                button(draft, "run").tap = Some(EditAction::Steps(vec![
                    EditStep::Wait(10),
                    EditStep::App("app.home".into()),
                ]));
            }),
        ];
        let bench = dressed("undo-others", "user");
        let mut desk = Desk::new(&bench);
        for (what, change) in changes {
            let first = desk.moment();
            desk.save(&of(&first, change)).unwrap();
            assert_ne!(desk.text(), DRESSED, "{what}");
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), DRESSED, "{what}");
        }
    }

    /// Looking at another window and coming back reads the file again.
    #[test]
    fn it_comes_back_however_many_times_the_file_is_read() {
        let bench = dressed("undo-read", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&(first.0, without(&first.1, &["map"]))).unwrap();
        for _ in 0..3 * KEPT {
            let again = bench.open_shown().0;
            assert_eq!(
                (again.revision, &again.bases),
                (desk.now.revision, &desk.now.bases)
            );
        }
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), DRESSED);

        // In other languages it is another draft, of the same file.
        let spanish = LanguageTag::parse("es").unwrap();
        bench
            .panel
            .lock()
            .unwrap()
            .set_languages(vec![spanish.clone()], Some(spanish));
        let now = bench.open_shown().0;
        assert_ne!(now.revision, desk.now.revision);
        assert!(now.bases.starts_with(&desk.now.bases), "{:?}", now.bases);
        desk.now = now;
        desk.save(&of(&first, |draft| button(draft, "map").tap = key("h")))
            .unwrap();
        assert_eq!(desk.text(), with(DRESSED, r#"en: "m""#, r#"en: "h""#));
    }

    /// What somebody else wrote is never undone.
    #[test]
    fn a_file_changed_outside_leaves_nothing_to_go_back_to() {
        let bench = dressed("undo-outside", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&(first.0, without(&first.1, &["map"]))).unwrap();
        let outside = with(&desk.text(), "lucide:lock", "lucide:key");
        std::fs::write(bench.root.join("user/dressed/template.yaml"), &outside).unwrap();
        assert_eq!(desk.save(&first), Err(EditError::Changed));

        desk.now = bench.open_shown().0;
        assert_eq!(desk.now.bases, [desk.now.revision]);
        assert_eq!(desk.save(&first), Err(EditError::OriginalGone));
        assert_eq!(desk.text(), outside);
    }

    /// Nor is a button written with half of what it had.
    #[test]
    fn without_what_it_was_it_is_not_saved() {
        let bench = dressed("undo-gone", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&(first.0, without(&first.1, &["map"]))).unwrap();
        let left = desk.text();
        assert_eq!(
            desk.save(&(0, first.1.clone())),
            Err(EditError::OriginalGone)
        );
        // Said to be made of what there is now, which does not have it.
        let wrong = (desk.now.revision, first.1.clone());
        assert_eq!(desk.save(&wrong), Err(EditError::OriginalGone));
        assert_eq!(desk.text(), left);
        assert_eq!(told(&EditError::OriginalGone).0, "original-gone");
    }

    /// The page never does it, but if it gave a new button the id of one its
    /// text still has, it would be written over that one and take its look.
    #[test]
    fn a_new_button_is_not_written_over_another() {
        for id in ["map", "mute"] {
            let bench = dressed("undo-over", "user");
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let place = first.1.pages[0].place.clone();
            desk.save(&(first.0, without(&first.1, &[id]))).unwrap();
            let left = desk.text();
            let over = of(&first, |draft| {
                draft.buttons.retain(|button| button.id != id);
                draft.buttons.push(new_button(id, place, 1, 0));
            });
            assert!(desk.save(&over).is_err(), "{id}");
            assert_eq!(desk.text(), left, "{id}");
        }
    }

    // --- The look, and a button copied whole ---

    /// A copy of the button `id` of `draft` in another cell of its page.
    fn copied(draft: &EditTemplate, id: &str, new: &str, row: u16, col: u16) -> EditButton {
        let first = draft.buttons.iter().find(|button| button.id == id);
        let mut copy = first.expect("the button is there").clone();
        (copy.id, copy.copy_of) = (new.into(), Some(id.into()));
        (copy.cell.row, copy.cell.col) = (row, col);
        copy
    }

    /// It is judged by the one it is of, which can be without a name.
    #[test]
    fn a_copy_without_a_name_is_saved() {
        let yaml = with(TEMPLATE, r#"label: "Build""#, "label: ''");
        let bench = Bench::new("copy-nameless", &yaml);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        let build = copied(&draft, "build", "button_1", 1, 1);
        draft.buttons.push(build);
        // Nor does it matter that the first one is no longer there.
        draft.buttons.retain(|button| button.id != "build");
        bench.save(&opened, &draft).unwrap();

        let mut wanted = said(&yaml);
        let all = wanted["pages"][0]["components"].as_array_mut().unwrap();
        let mut copy = all.remove(1);
        copy["id"] = "button_1".into();
        copy["position"] = serde_json::json!({ "row": 1, "col": 1 });
        all.push(copy);
        assert_eq!(said(&bench.file()), wanted);

        // One whose name is taken away is another matter, and so is a new one.
        let (_, opened) = bench.open();
        let mut nameless = opened.template.clone();
        let mut map = copied(&nameless, "map", "button_3", 0, 1);
        map.label = " ".into();
        nameless.buttons.push(map);
        assert_eq!(
            judge(&bench, &opened, &nameless, false),
            Err(EditError::NoName("button_3".into()))
        );
        let mut alone = opened.template.clone();
        let mut new = new_button("button_3", root_page("menus"), 0, 1);
        new.label = String::new();
        alone.buttons.push(new);
        assert_eq!(
            judge(&bench, &opened, &alone, false),
            Err(EditError::NoName("button_3".into()))
        );
    }

    /// Saved, undone, saved, done again and saved, in its file: the copy has
    /// each time what the draft does not know of its original, and the original
    /// is as it was.
    #[test]
    fn a_copy_is_saved_undone_and_done_again_with_all_it_had() {
        let source = with(
            DRESSED,
            "        stop_on_key: false\n",
            "        stop_on_key: false\n        disabled_when_locked: true\n",
        );
        let bench = dressed("copy-undone", "user");
        let path = bench.root.join("user/dressed/template.yaml");
        std::fs::write(&path, &source).unwrap();
        let file = || std::fs::read_to_string(&path).unwrap();
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let copy = of(&first, |draft| {
            let mut run = copied(draft, "run", "button_1", 1, 0);
            run.label = "Walk".into();
            draft.buttons.push(run);
        });

        let mut wanted = said(&source);
        let all = wanted["pages"][0]["components"].as_array_mut().unwrap();
        let mut run = all[1].clone();
        assert_eq!(run["disabled_when_locked"], true);
        run["id"] = "button_1".into();
        run["label"] = "Walk".into();
        run["position"] = serde_json::json!({ "row": 1, "col": 0 });
        all.push(run);

        desk.save(&copy).unwrap();
        let after = file();
        assert_eq!(said(&after), wanted);
        for _ in 0..2 {
            desk.save(&first).unwrap();
            assert_eq!(file(), source, "undone");
            desk.save(&copy).unwrap();
            assert_eq!(file(), after, "done again");
        }
        // And the first one can go: the copy keeps it all.
        desk.save(&of(&copy, |draft| {
            draft.buttons.retain(|button| button.id != "run");
        }))
        .unwrap();
        let all = wanted["pages"][0]["components"].as_array_mut().unwrap();
        all.remove(1);
        assert_eq!(said(&file()), wanted);
    }

    /// What of a look has no change of its own to be written with is said, and not left out in silence.
    /// The tone, the colours and the name that is not seen were of these, and are written now: see
    /// `the_tone_the_colours_and_the_name_hidden_are_saved_and_undone`.
    #[test]
    fn a_look_that_would_be_lost_is_not_written() {
        type Case<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate));
        let yaml = with(
            DRESSED,
            r#"icon: "lucide:map""#,
            r#"sublabel: "Of the world""#,
        );
        let bench = dressed("look-lost", "user");
        std::fs::write(bench.root.join("user/dressed/template.yaml"), &yaml).unwrap();
        let (_, opened) = bench.open_shown();
        let cases: [Case<'_>; 4] = [
            ("another second text", &|draft| {
                button(draft, "map").look.sublabel = Some("Of the sea".into());
            }),
            ("no second text", &|draft| {
                button(draft, "map").look.sublabel = None;
            }),
            ("the second text of a state", &|draft| {
                button(draft, "mute").faces[0].look.sublabel = Some("Quiet".into());
            }),
            // It is of the whole button.
            ("the name hidden in a state", &|draft| {
                button(draft, "mute").faces[0].look.hide_label = true;
            }),
        ];
        for (what, change) in cases {
            let mut draft = opened.template.clone();
            change(&mut draft);
            // With another change that can be written, too.
            for other in [false, true] {
                if other {
                    button(&mut draft, "chat").tap = key("t");
                }
                assert_eq!(
                    judge(&bench, &opened, &draft, false),
                    Err(EditError::NotWhatWasAsked),
                    "{what}"
                );
            }
        }
        assert_eq!(judge(&bench, &opened, &opened.template, false), Ok(()));
    }

    /// Neither is anything of a state: which there are, when each one shows and in which language it
    /// is called are not changed here, and saying nothing would lose them.
    #[test]
    fn a_state_that_would_be_lost_is_not_written() {
        type Case<'a> = (&'a str, &'a dyn Fn(&mut Vec<EditFace>));
        let bench = Bench::new("state-lost", STATES);
        let (_, opened) = bench.open();
        let cases: [Case<'_>; 5] = [
            ("one less", &|faces| {
                faces.pop();
            }),
            ("one more", &|faces| faces.push(faces[0].clone())),
            ("another order", &|faces| faces.reverse()),
            ("another value", &|faces| faces[0].value = "above 80".into()),
            ("another language of its name", &|faces| {
                faces[0].label_language = LanguageTag::parse("es").ok();
            }),
        ];
        for (what, change) in cases {
            for other in [false, true] {
                let mut draft = opened.template.clone();
                // Alike but for what is looked at here: their names and their keys have a change of their own.
                let door = button(&mut draft, "door");
                change(&mut door.faces);
                if other {
                    button(&mut draft, "light").tap = key("t");
                }
                let why = judge(&bench, &opened, &draft, false);
                assert_eq!(why, Err(EditError::NotWhatWasAsked), "{what}");
            }
        }
        // And what can be written is not taken for lost.
        let mut draft = opened.template.clone();
        let open = &mut button(&mut draft, "door").faces[0];
        open.label = Some("Ajar".into());
        open.tap = key("a");
        open.look.tone = None;
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));
    }

    #[test]
    fn a_state_is_saved_undone_and_done_again() {
        let bench = Bench::showing("state-undo", Some("mine.yaml"), None, &[]);
        std::fs::write(bench.root.join("user/mine.yaml"), STATES).unwrap();
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let changed = of(&first, |draft| {
            let lit = &mut button(draft, "light").faces[0];
            lit.tap = Some(EditAction::Steps(vec![
                EditStep::Wait(20),
                EditStep::Keys {
                    keys: vec!["shift+m".into()],
                    hold_ms: Some(80),
                },
            ]));
            lit.label = None;
            let shut = &mut button(draft, "door").faces[1];
            shut.tap = None;
            shut.look.icon = Some(Picture::Named("lucide:lock".into()));
            // One that only shows has a name and a look in each, and no keys.
            button(draft, "load").faces[0].label = Some("Hot".into());
        });
        desk.save(&changed).unwrap();
        let after = desk.text();
        let now = said(&after);
        let states = |n: usize| now["pages"][0]["components"][n]["show"]["states"].clone();
        assert_eq!(
            states(0)[0],
            serde_json::json!({
                "value": "on", "icon": "lucide:lightbulb", "tone": "danger",
                "steps": [{ "wait_ms": 20 }, { "keys": "shift+m", "hold_ms": 80 }],
            })
        );
        assert_eq!(
            states(1)[1],
            serde_json::json!({ "value": "off", "label": "Closed", "icon": "lucide:lock" })
        );
        assert_eq!(states(2)[0]["label"], "Hot");
        assert!(after.contains("# The lamp of the hut."), "{after}");
        assert_eq!(desk.moment().1, changed.1, "it is opened as it was left");
        for _ in 0..2 {
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), STATES);
            desk.save(&changed).unwrap();
            assert_eq!(desk.text(), after);
        }
    }

    /// What the button does goes on to its states but for what they have.
    #[test]
    fn what_the_button_does_is_what_its_states_do_but_for_their_own() {
        let bench = Bench::new("state-follows", STATES);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        for id in ["door", "light"] {
            let one = button(&mut draft, id);
            one.tap = key("t");
            one.look.icon = Some(Picture::Named("lucide:lamp".into()));
        }
        let checked = bench.save(&opened, &draft).unwrap();
        let loaded = load(&checked.package).unwrap();
        let sends = |id: &str, face: usize| {
            let button = loaded.find_component(&ComponentId::new(id)).unwrap();
            let shown = button.with_face(face);
            let Some(Action::Keys(keys)) = shown.action.clone() else {
                panic!("`{id}` sends no keys")
            };
            (keys.steps().to_vec(), shown.visual.icon)
        };
        let chord = |key: &str| vec![plinth_infra::key_names::parse_chord(key).unwrap()];
        let own = |id: &str| {
            let button = loaded.find_component(&ComponentId::new(id)).unwrap();
            button.visual.icon
        };
        assert_eq!(sends("door", 0), (chord("t"), own("door")));
        assert_eq!(sends("door", 1), (chord("c"), own("door")));
        let (keys, icon) = sends("light", 0);
        assert_eq!(keys, chord("f14"));
        assert_ne!(icon, own("light"));
    }

    /// A button of a page keeps its second text when it is made to quit; one of the sidebar has none.
    #[test]
    fn a_button_with_a_second_text_can_quit() {
        let yaml = with(
            TEMPLATE,
            r#"label: "Wolf""#,
            r#"label: "Wolf", sublabel: "The first""#,
        );
        let bench = Bench::new("quit-second-text", &yaml);
        let (dto, opened) = bench.open();
        let wolf = dto.template.buttons.iter().find(|one| one.id == "wolf");
        let look = serde_json::to_value(&wolf.unwrap().look).unwrap();
        assert_eq!(look["sublabel"], "The first");
        let mut draft = opened.template.clone();
        button(&mut draft, "wolf").tap = Some(EditAction::App("app.quit".into()));
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));
    }

    /// The loader looks at the second text in every language, so one that is only in another than the
    /// page's own does not stop it either.
    #[test]
    fn a_second_text_only_in_another_language_lets_it_quit() {
        let yaml = with(
            TEMPLATE,
            r#"label: "Wolf""#,
            r#"label: "Wolf", languages: { es: { sublabel: "El primero" } }"#,
        );
        let bench = Bench::new("quit-second-language", &yaml);
        let (dto, opened) = bench.open();
        let mut draft = opened.template.clone();
        button(&mut draft, "wolf").tap = Some(EditAction::App("app.quit".into()));
        assert_eq!(judge(&bench, &opened, &draft, false), Ok(()));
        let wolf = dto.template.buttons.iter().find(|one| one.id == "wolf");
        assert_eq!(wolf.unwrap().look.sublabel.as_deref(), Some(""));
    }

    /// Where `A.svg` and `a.svg` are one file it is read once, and each button
    /// looks for it as it writes it.
    #[test]
    fn a_picture_goes_by_the_path_each_button_writes() {
        let yaml = with(DRESSED, r#"icon: "lucide:map""#, r#"icon: "img/Sword.svg""#);
        let yaml = with(&yaml, r#"icon: "lucide:mic""#, r#"icon: "img/SWORD.svg""#);
        let bench = dressed("look-paths", "user");
        let folder = bench.root.join("user/dressed");
        for path in ["img/Sword.svg", "img/SWORD.svg"] {
            std::fs::write(folder.join(path), SWORD).unwrap();
        }
        std::fs::write(folder.join("template.yaml"), yaml).unwrap();
        let images = bench.open_shown().0.images;
        for path in ["img/Sword.svg", "img/SWORD.svg", "img/sword.svg"] {
            assert!(images.contains_key(path), "no {path}: {:?}", images.keys());
        }
    }

    /// The small panel draws a button in any of its states, with its icon or over its image.
    #[test]
    fn the_page_has_the_pictures_of_every_button_and_of_every_state() {
        let yaml = with(
            DRESSED,
            r#"image: "img/sword.svg""#,
            "image: 'img/sword.svg'\n            icon: 'lucide:skull'",
        );
        let bench = dressed("look-pictures", "user");
        std::fs::write(bench.root.join("user/dressed/template.yaml"), yaml).unwrap();
        let images = bench.open_shown().0.images;
        let masks: Vec<(&str, bool)> = images
            .iter()
            .map(|(name, image)| (name.as_str(), image.mask))
            .collect();
        assert_eq!(
            masks,
            [
                ("img/sword.svg", false),
                ("lucide:lock", true),
                ("lucide:map", true),
                ("lucide:message-circle", true),
                ("lucide:mic", true),
                ("lucide:mic-off", true),
                ("lucide:skull", true),
            ]
        );
    }

    #[test]
    fn an_icon_is_saved_and_undone() {
        let bench = dressed("look-icon", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let picture = |name: &str| Some(Picture::Named(name.into()));
        desk.save(&of(&first, |draft| {
            button(draft, "chat").look.icon = picture("lucide:mail");
            button(draft, "mute").faces[1].look.icon = picture("lucide:volume");
        }))
        .unwrap();
        let wanted = with(DRESSED, "lucide:message-circle", "lucide:mail");
        let wanted = with(
            &wanted,
            r#"icon: "lucide:mic" }"#,
            r#"icon: "lucide:volume" }"#,
        );
        assert_eq!(desk.text(), wanted);
        assert!(desk.now.images.contains_key("lucide:mail"));
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), DRESSED);
    }

    #[test]
    fn the_icons_are_found_96_at_a_time() {
        let find = |query: &str, from| {
            let found = tauri::async_runtime::block_on(find_icons(query.into(), from));
            serde_json::to_value(found).unwrap()
        };
        let first = find("", 0);
        assert_eq!(first["total"], 6331);
        assert_eq!(first["icons"].as_array().unwrap().len(), 96);
        assert_eq!(find("", 6330)["icons"].as_array().unwrap().len(), 1);
        let sword = &find("sword", 0)["icons"][0];
        let svg = plinth_domain::NamedIcon::parse(sword["name"].as_str().unwrap());
        let svg = plinth_infra::icon_library::svg(&svg.unwrap().unwrap()).unwrap();
        let uri = format!("data:image/svg+xml;base64,{}", data_uri::base64(svg));
        assert_eq!(sword["uri"], uri);
        let nothing = serde_json::json!({ "total": 0, "icons": [] });
        assert_eq!(find("espada", 0), nothing);
    }

    #[test]
    fn what_there_was_before_does_not_grow_without_end() {
        let large = format!("{TEMPLATE}# {}\n", "x".repeat(KEPT_BEFORE / 4));
        let bench = Bench::new("undo-large", &large);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        for n in 0..5 {
            let now = desk.moment();
            let next = ["h", "j"][n % 2];
            desk.save(&of(&now, |draft| button(draft, "map").tap = key(next)))
                .unwrap();
        }
        // Three fit, and the one there is now.
        assert_eq!(desk.now.bases.len(), 4);
        assert_eq!(desk.save(&first), Err(EditError::OriginalGone));
    }

    /// Every template of the repository, as a file of the user.
    fn every_template() -> Vec<(std::path::PathBuf, TemplatePackage)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut folders = vec![root.join("crates"), root.join("ui/e2e")];
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("node_modules") && !path.ends_with("target") {
                        folders.push(path);
                    }
                    continue;
                }
                if path.extension().is_none_or(|kind| kind != "yaml") {
                    continue;
                }
                let folder = path.parent().unwrap().to_path_buf();
                let package = TemplatePackage {
                    yaml: std::fs::read_to_string(&path).unwrap(),
                    assets: match path.ends_with("template.yaml") {
                        true => TemplateAssets::Folder(folder),
                        false => TemplateAssets::None,
                    },
                };
                if load(&package).is_ok() {
                    found.push((path, package));
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// Whatever button of whatever template is taken away and saved, undoing it
    /// and saving again leaves the file as it was.
    #[test]
    fn every_button_of_every_template_comes_back() {
        let templates = every_template();
        assert!(templates.len() >= 20, "{}", templates.len());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let came_back = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            while let Some((path, package)) = templates.get(next.fetch_add(1, Ordering::SeqCst)) {
                let languages = EditLanguages {
                    texts: LanguageTag::parse("es").ok(),
                    keys: LanguageTag::parse("es").ok(),
                };
                let loaded = load(package).unwrap();
                let theme = loaded.theme().clone();
                let panel_image = loaded.panel_background().is_some();
                let on_disk = |yaml: String| {
                    let package = TemplatePackage {
                        yaml,
                        assets: package.assets.clone(),
                    };
                    let opened = open(&package, &languages).unwrap();
                    Opened {
                        key: Some("mine.yaml".into()),
                        base: opened.revision.clone(),
                        revision: opened.revision,
                        assets: package.assets,
                        languages: languages.clone(),
                        template: opened.template,
                        theme: theme.clone(),
                        panel_image,
                    }
                };
                // On another template, so that its size says nothing.
                let situation = Situation {
                    on_panel: None,
                    size: PANEL_SIZE,
                    locked: false,
                };
                if open(package, &languages).unwrap().read_only.is_some() {
                    continue;
                }
                let as_it_was = on_disk(package.yaml.clone());
                for gone in &as_it_was.template.buttons {
                    let all = OpenedTemplates::default();
                    let first = all.read(as_it_was.clone());
                    let opened = all.get(Some("mine.yaml"), first, first).unwrap();
                    let draft = without(&opened.template, &[&gone.id]);
                    // One nothing works without stays.
                    let Ok(checked) = check(&opened, &draft, &situation) else {
                        continue;
                    };
                    let saved = checked.package.yaml.clone();
                    let number = keep_saved(&all, first, &opened, checked, "mine.yaml");
                    assert_eq!(all.read(on_disk(saved)), number);
                    let undone = all.get(Some("mine.yaml"), number, first).unwrap();
                    let back = check(&undone, &opened.template, &situation).unwrap();
                    let name = path.display();
                    assert!(back.package.yaml == package.yaml, "{name}: {}", gone.id);
                    came_back.fetch_add(1, Ordering::SeqCst);
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
                scope.spawn(work);
            }
        });
        let came_back = came_back.into_inner();
        assert!(came_back > 200, "{came_back}");
    }

    // --- The colours, and what of them reads badly ---

    use plinth_application::editing::tells;
    use plinth_application::theme_css::{css_variable, override_vars, theme_vars};
    use plinth_domain::theme::Tone;
    use plinth_domain::{contrast_failures, ContrastFailure, TokenPath, STYLE_TOKENS};

    const REST: &str = "color.button.background.rest";
    const TEXT: &str = "color.button.text.rest";
    const BORDER: &str = "color.button.border";

    /// The custom property of `token`.
    fn var(token: &str) -> String {
        css_variable(&TokenPath::new(token).unwrap())
    }

    /// The eight colours a button may change, out of all of `vars`.
    fn eight(vars: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        STYLE_TOKENS
            .iter()
            .map(|token| (var(token), vars[&var(token)].clone()))
            .collect()
    }

    fn by_name(vars: Vec<plinth_application::ThemeVar>) -> BTreeMap<String, String> {
        vars.into_iter().map(|var| (var.name, var.value)).collect()
    }

    /// The look of the button `id`, or of its state `face`.
    fn look<'a>(looks: &'a LooksDto, id: &str, face: Option<usize>) -> &'a ButtonLookDto {
        let mut all = looks.buttons.iter();
        let found = all.find(|one| one.button == id && one.face == face);
        found.unwrap_or_else(|| panic!("no look of `{id}`, {face:?}"))
    }

    /// What is told of the button `id`: the two tokens of each pair.
    fn told_of(looks: &LooksDto, id: &str) -> Vec<(String, String)> {
        let failures = look(looks, id, None).failures.iter();
        failures
            .map(|one| (one.foreground.clone(), one.background.clone()))
            .collect()
    }

    fn set(draft: &mut EditTemplate, id: &str, token: &str, colour: &str) {
        let style = &mut button(draft, id).look.style;
        style.insert(token.into(), colour.into());
    }

    #[test]
    fn the_look_of_a_state_goes_over_the_one_of_the_button() {
        let bench = dressed("looks-state", "user");
        let (_, opened) = bench.open_shown();
        let mut draft = opened.template.clone();
        {
            let mute = button(&mut draft, "mute");
            mute.look.tone = Some("info".into());
            mute.look.style = BTreeMap::from([
                (TEXT.into(), "#112233".into()),
                (BORDER.into(), "#445566".into()),
            ]);
            // Its tone is `danger`, and the border one of its own.
            let on = &mut mute.faces[0].look;
            on.style = BTreeMap::from([(BORDER.into(), "#77889980".into())]);
        }
        let looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
        let tone = |name: &str| &looks.tones[name];
        let is = |face, token: &str| look(&looks, "mute", face).vars[&var(token)].clone();

        assert_eq!(is(None, REST), tone("info")[&var(REST)]);
        assert_eq!(is(None, TEXT), "#112233");
        assert_eq!(is(None, BORDER), "#445566");

        assert_eq!(is(Some(0), REST), tone("danger")[&var(REST)]);
        assert_ne!(is(Some(0), REST), is(None, REST));
        assert_eq!(is(Some(0), TEXT), "#112233", "the button's, over its tone");
        assert_eq!(is(Some(0), BORDER), "#77889980");

        // The other one has nothing of its own.
        assert_eq!(
            look(&looks, "mute", Some(1)).vars,
            look(&looks, "mute", None).vars
        );
        let of_mute = looks.buttons.iter().filter(|one| one.button == "mute");
        let faces: Vec<_> = of_mute.map(|one| one.face).collect();
        assert_eq!(faces, [None, Some(0), Some(1)]);
    }

    /// The seven colours that are seen on what is on, by the names they have at rest, which is how the page
    /// paints them. The one it has while it is touched is not one of them: it does not change.
    fn painted_on(vars: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut all = eight(vars);
        all.remove(&var("color.button.background.pressed"));
        all
    }

    /// The same as panel.css has it for a toggle that is on: `.toggled` of what the button is `sent` over the
    /// `theme`, and the border and the shadow, which have no other one.
    fn painted_as_toggled(
        theme: &serde_json::Value,
        sent: &serde_json::Value,
    ) -> BTreeMap<String, String> {
        STYLE_TOKENS
            .iter()
            .filter(|token| **token != "color.button.background.pressed")
            .map(|token| {
                let on = match token.strip_suffix(".rest") {
                    Some(part) => var(&format!("{part}.toggled")),
                    None => var(token),
                };
                let value = sent.get(&on).unwrap_or(&theme[&on]);
                (var(token), value.as_str().unwrap().to_string())
            })
            .collect()
    }

    #[test]
    fn the_looks_are_those_of_the_panel() {
        let mut seen = 0;
        let mut coloured = 0;
        let mut toggled = 0;
        for (path, package) in every_template() {
            let name = path.display();
            let loaded = load(&package).unwrap();
            let opened = open(&package, &EditLanguages::default()).unwrap();
            let is_pictured = loaded.panel_background().is_some();
            let looks = looks_of(loaded.theme(), is_pictured, &opened.template)
                .unwrap_or_else(|why| panic!("{name}: {why}"));
            let theme = by_name(theme_vars(loaded.theme()));

            // The colours behind them, and the ones of each tone.
            for token in ["color.panel.background", "color.sidebar.background"] {
                assert_eq!(looks.panel[&var(token)], theme[&var(token)], "{name}");
            }
            for (var, value) in &looks.panel {
                assert_eq!(theme.get(var), Some(value), "{name}: {var}");
            }
            assert_eq!(looks.tones.len(), Tone::ALL.len(), "{name}");
            for tone in Tone::ALL {
                let mut wanted = theme.clone();
                wanted.extend(by_name(override_vars(&loaded.theme().tone_style(tone))));
                assert_eq!(
                    looks.tones[tone.as_str()],
                    eight(&wanted),
                    "{name}: {tone:?}"
                );
            }

            // Each button and each of its states, as the domain puts them together.
            for one in &looks.buttons {
                let id = ComponentId::new(one.button.as_str());
                let written = loaded.find_component(&id).unwrap();
                // Those are looked at below, on a panel with them on.
                let is_bare = written.panel_toggle().is_some() && written.show.is_none();
                if written.is_on_with(one.face) || (is_bare && one.face.is_some()) {
                    continue;
                }
                let mut shown = written.clone();
                if let Some(face) = one.face {
                    shown = shown.with_face(face);
                }
                let own = loaded
                    .theme()
                    .button_style(shown.quits(), shown.tone, &shown.style);
                let mut wanted = theme.clone();
                wanted.extend(by_name(override_vars(&own)));
                assert_eq!(
                    one.vars,
                    eight(&wanted),
                    "{name}: {}, {:?}",
                    one.button,
                    one.face
                );
                coloured += usize::from(!own.is_empty());
            }

            // And as the panel is sent them, those in sight at first.
            let panel = Panel::new(
                &package,
                StaticKeybindProvider::none(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            );
            // Some are larger than this panel.
            let Ok(mut panel) = panel else { continue };
            let sent = serde_json::to_value(panel.render()).unwrap();
            let view = &sent["view"]["page"]["components"];
            let sidebar = &sent["sidebar"];
            let in_sight = [view, sidebar].map(|all| all.as_array().expect("a list"));
            // The mouse is kept off to begin with, and the lock is put on: each of their buttons, painted
            // with what a toggle that is on is painted with, is what the card has as on.
            let mut lock = in_sight.iter().copied().flatten();
            let lock = lock.find(|one| one["appAction"] == "toggle_lock");
            if let Some(lock) = lock {
                let key = sent["view"]["key"].as_str().unwrap();
                let id = lock["id"].as_str().unwrap();
                panel
                    .press(id, key, false, plinth_domain::Gesture::Tap)
                    .unwrap();
            }
            let on = serde_json::to_value(panel.render()).unwrap();
            let lists = [&on["view"]["page"]["components"], &on["sidebar"]];
            for one in lists.into_iter().flat_map(|all| all.as_array().unwrap()) {
                let is_on = match one["appAction"].as_str() {
                    Some("toggle_lock") => on["locked"] == true,
                    Some("toggle_mouse_guard") => on["mouseGuard"] == true,
                    _ => false,
                };
                if !is_on {
                    continue;
                }
                let id = one["id"].as_str().unwrap();
                let all = &opened.template.buttons;
                let written = all.iter().find(|button| button.id == id).unwrap();
                // Where it writes only how it is off, the button itself is how it is on.
                let face = match written.faces.iter().position(|face| face.value == "on") {
                    None if !written.faces.is_empty() => None,
                    at => Some(at.unwrap_or(0)),
                };
                assert_eq!(
                    painted_on(&look(&looks, id, face).vars),
                    painted_as_toggled(&on["theme"], &one["style"]),
                    "{name}: {id}, on"
                );
                toggled += 1;
            }
            for one in in_sight.into_iter().flatten() {
                let id = one["id"].as_str().unwrap();
                // What it reads now may be showing one of its states.
                let shows = opened
                    .template
                    .buttons
                    .iter()
                    .any(|b| b.id == id && b.shows);
                if shows {
                    continue;
                }
                let mut wanted: BTreeMap<String, String> =
                    serde_json::from_value(sent["theme"].clone()).unwrap();
                let own: BTreeMap<String, String> =
                    serde_json::from_value(one["style"].clone()).unwrap_or_default();
                wanted.extend(own);
                assert_eq!(look(&looks, id, None).vars, eight(&wanted), "{name}: {id}");
                seen += 1;
            }
        }
        assert!(seen > 100, "only {seen} were on a panel");
        assert!(coloured > 20, "only {coloured} have colours of their own");
        assert!(toggled > 30, "only {toggled} were seen on");
    }

    /// [`TEMPLATE`] with a button that quits in the sidebar and one in a page, and `more` after it.
    fn with_ways_out(more: &str) -> String {
        let yaml = with(
            TEMPLATE,
            r#"      - { id: attack,"#,
            "      - { id: bye, position: { row: 0, col: 1 }, action: \"app.quit\", label: \"Bye\" }\n      - { id: attack,",
        );
        format!(
            "{yaml}    - {{ id: quit, position: {{ row: 1, col: 0 }}, action: \"app.quit\", label: \"Quit\" }}\n{more}"
        )
    }

    #[test]
    fn a_button_of_the_sidebar_has_its_own_colours() {
        let bench = Bench::new("looks-sidebar", &with_ways_out(""));
        let (_, opened) = bench.open();
        let theme = eight(&by_name(theme_vars(&opened.theme)));
        let looks = looks_of(&opened.theme, false, &opened.template).unwrap();
        // With nothing of its own, the template's; and a button that quits, its red.
        assert_eq!(look(&looks, "lock", None).vars, theme);
        for id in ["quit", "bye"] {
            let quit = look(&looks, id, None);
            assert_eq!(quit.vars[&var(REST)], "#b23a48", "{id}");
            assert_eq!(
                quit.vars[&var("color.button.background.pressed")],
                "#c64a58",
                "{id}"
            );
            assert_eq!(quit.vars[&var("color.button.shadow")], "#00000000", "{id}");
            assert_eq!(quit.vars[&var(BORDER)], theme[&var(BORDER)], "{id}");
            assert_eq!(told_of(&looks, id), []);
        }

        let mut draft = opened.template.clone();
        for id in ["lock", "quit"] {
            button(&mut draft, id).look.tone = Some("danger".into());
            // It holds on the panel, and not on the sidebar.
            set(&mut draft, id, BORDER, "#636363");
        }
        set(&mut draft, "attack", BORDER, "#636363");
        let looks = looks_of(&opened.theme, false, &draft).unwrap();
        for id in ["lock", "quit"] {
            let vars = &look(&looks, id, None).vars;
            assert_eq!(vars[&var(REST)], looks.tones["danger"][&var(REST)], "{id}");
            assert_eq!(vars[&var(BORDER)], "#636363", "{id}");
            let on_the_sidebar = (BORDER.to_string(), "color.sidebar.background".to_string());
            assert_eq!(told_of(&looks, id), [on_the_sidebar], "{id}");
        }
        assert_eq!(told_of(&looks, "attack"), []);
        // A text of its own on the red.
        let mut draft = opened.template.clone();
        set(&mut draft, "bye", TEXT, "#e08080");
        let looks = looks_of(&opened.theme, false, &draft).unwrap();
        let on_the_red = &look(&looks, "bye", None).failures[0];
        assert_eq!(on_the_red.background, REST);
        assert!(on_the_red.ratio < 2.5, "{on_the_red:?}");
    }

    /// What is wrong with the template is not told of a button that has nothing of its own.
    #[test]
    fn a_button_of_the_sidebar_is_not_told_what_is_wrong_with_the_template() {
        let bench = Bench::new(
            "looks-sidebar-theme",
            &with_ways_out("theme: { color.button.border: \"#191b26\" }\n"),
        );
        let (_, opened) = bench.open();
        let looks = looks_of(&opened.theme, false, &opened.template).unwrap();
        for id in ["lock", "quit", "bye", "map"] {
            assert_eq!(told_of(&looks, id), [], "{id}");
        }
    }

    #[test]
    fn behind_the_sidebar_an_image_is_told() {
        let bench = Bench::new("looks-pictured", &with_ways_out(""));
        let (_, opened) = bench.open();
        assert!(!opened.panel_image);
        let mut draft = opened.template.clone();
        // A border that melts into any dark colour, and a key everything is seen through.
        set(&mut draft, "lock", BORDER, "#16171f");
        set(&mut draft, "quit", REST, "#b23a4833");
        for id in ["map", "bye"] {
            set(&mut draft, id, BORDER, "#16171f");
        }
        // Of the buttons themselves: the lock is told of twice, as it is while it is on too.
        let over = |looks: &LooksDto| -> Vec<String> {
            let all = looks.buttons.iter().filter(|one| one.face.is_none());
            let over = all.filter(|one| one.over_image);
            over.map(|one| one.button.clone()).collect()
        };
        let pictured = looks_of(&opened.theme, true, &draft).unwrap();
        assert_eq!(over(&pictured), ["lock", "quit"]);
        assert_eq!(told_of(&pictured, "lock"), []);
        assert_eq!(told_of(&pictured, "quit"), []);
        // Those of a page are measured on its colour, as ever.
        assert_eq!(told_of(&pictured, "map").len(), 1);
        // With nothing of its own there is nothing to say, nor with what does not depend on it.
        let bare = looks_of(&opened.theme, true, &opened.template).unwrap();
        assert_eq!(over(&bare), Vec::<String>::new());
        let mut opaque = opened.template.clone();
        set(&mut opaque, "lock", REST, "#303030");
        set(&mut opaque, "lock", TEXT, "#30323c");
        let opaque = looks_of(&opened.theme, true, &opaque).unwrap();
        assert_eq!(over(&opaque), Vec::<String>::new());
        assert!(!told_of(&opaque, "lock").is_empty());
        // Without the picture, it is measured.
        let plain = looks_of(&opened.theme, false, &draft).unwrap();
        assert_eq!(over(&plain), Vec::<String>::new());
        assert_eq!(told_of(&plain, "lock").len(), 1);
        let sent = serde_json::to_value(&pictured).unwrap();
        let of = |id: &str| {
            let all = sent["buttons"].as_array().unwrap().iter();
            all.clone().find(|one| one["button"] == id).unwrap()["overImage"].clone()
        };
        assert_eq!((of("lock"), of("map")), (true.into(), false.into()));

        // While it is on it is told by what it has then.
        let mut clear = opened.template.clone();
        let on = coloured(&[(REST, "#10203080")]);
        put_on(button(&mut clear, "lock"), Some(on_with(on)));
        let clear = looks_of(&opened.theme, true, &clear).unwrap();
        assert!(!look(&clear, "lock", None).over_image);
        assert!(look(&clear, "lock", Some(0)).over_image);
    }

    /// The template says whether there is one, as it is opened and once it is saved.
    #[test]
    fn a_template_opened_says_whether_its_panel_has_a_picture() {
        let bench = dressed("looks-behind", "user");
        let file = bench.root.join("user/dressed/template.yaml");
        std::fs::write(
            file,
            format!("{DRESSED}panel_background: {{ image: \"img/sword.svg\" }}\n"),
        )
        .unwrap();
        let mut desk = Desk::new(&bench);
        let is_told = |desk: &Desk| {
            let key = desk.now.key.as_deref();
            let opened = bench.all.get(key, desk.now.revision, desk.now.revision);
            opened.unwrap().panel_image
        };
        assert!(is_told(&desk));
        let first = desk.moment();
        desk.save(&of(&first, |draft| set(draft, "lock", BORDER, "#112233")))
            .unwrap();
        assert!(is_told(&desk));
    }

    #[test]
    fn a_sidebar_button_is_dressed_saved_and_undone() {
        let bench = dressed("look-sidebar", "user");
        let quit = "    - { id: quit, position: { row: 2, col: 0 }, action: \"app.quit\", label: \"Quit\" }  # the way out\n";
        let yaml = format!("{DRESSED}{quit}");
        std::fs::write(bench.root.join("user/dressed/template.yaml"), &yaml).unwrap();
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&of(&first, |draft| {
            for id in ["chat", "quit"] {
                set(draft, id, REST, "#304050");
                let look = &mut button(draft, id).look;
                look.tone = Some("warning".into());
                look.image = Some(Picture::File("img/sword.svg".into()));
                look.hide_label = true;
            }
        }))
        .unwrap();
        let (was, now) = (said(&yaml), said(&desk.text()));
        for at in [1, 2] {
            let mut wanted = was["sidebar"]["components"][at].clone();
            wanted["style"] = serde_json::json!({ REST: "#304050" });
            wanted["tone"] = "warning".into();
            wanted["image"] = "img/sword.svg".into();
            wanted["hide_label"] = true.into();
            assert_eq!(now["sidebar"]["components"][at], wanted);
        }
        // Nothing else of the file: up to them it is the same text, with its comments.
        let kept = yaml.split("    - id: chat").next().unwrap();
        assert!(desk.text().starts_with(kept));
        assert!(desk.text().contains("# the bubble") && desk.text().contains("# the way out"));

        // And the panel is sent them.
        let panel = bench.panel.lock().unwrap().render();
        let sent = panel.sidebar.iter().find(|one| one.id == "quit").unwrap();
        assert_eq!(sent.style[&var(REST)], "#304050");
        assert!(sent.image_id.is_some() && sent.hide_label);

        desk.save(&first).unwrap();
        assert_eq!(desk.text(), yaml);
    }

    #[test]
    fn a_colour_that_is_none_is_an_error() {
        let bench = Bench::new("looks-wrong", TEMPLATE);
        let (_, opened) = bench.open();
        for wrong in ["#12345", "red", "", "#11223380"] {
            let mut draft = opened.template.clone();
            set(&mut draft, "map", TEXT, wrong);
            assert!(
                looks_of(&opened.theme, opened.panel_image, &draft).is_err(),
                "{wrong}"
            );
        }
        let mut draft = opened.template.clone();
        button(&mut draft, "map").look.tone = Some("pink".into());
        assert!(looks_of(&opened.theme, opened.panel_image, &draft).is_err());
    }

    /// The loader looks at the second text in every language, and so does the
    /// card: one that is only in another than the window's comes empty.
    #[test]
    fn a_second_text_only_in_another_language_is_measured() {
        let second = "color.button.secondary.text.rest";
        for (what, second_text, is_told) in [
            ("none", "", false),
            ("its own", r#", sublabel: "The first""#, true),
            (
                "another",
                r#", languages: { es: { sublabel: "El primero" } }"#,
                true,
            ),
        ] {
            let to = format!(r#"label: "Wolf"{second_text}"#);
            let yaml = with(TEMPLATE, r#"label: "Wolf""#, &to);
            let bench = Bench::new("looks-second", &yaml);
            let (_, opened) = bench.open();
            let mut draft = opened.template.clone();
            // Dark on dark; the second text follows the name.
            set(&mut draft, "wolf", TEXT, "#30323c");
            let looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
            let told = told_of(&looks, "wolf");
            assert!(
                told.iter().any(|(text, _)| text == TEXT),
                "{what}: {told:?}"
            );
            let has = told.iter().any(|(text, _)| text == second);
            assert_eq!(has, is_told, "{what}: {told:?}");
        }
    }

    #[test]
    fn the_icon_that_follows_the_text_is_told_too() {
        let bench = Bench::new("looks-icon", TEMPLATE);
        let (_, opened) = bench.open();
        let icon = "color.button.icon.rest";
        let mut draft = opened.template.clone();
        set(&mut draft, "map", TEXT, "#30323c");
        set(&mut draft, "wolf", TEXT, "#30323c");
        let looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
        assert_eq!(look(&looks, "map", None).vars[&var(icon)], "#30323c");
        let icons = |id: &str| {
            let told = told_of(&looks, id);
            told.iter().filter(|(token, _)| token == icon).count()
        };
        assert_eq!(icons("map"), 2, "on the key, at rest and touched");
        assert_eq!(icons("wolf"), 0, "it has none");
    }

    /// Each template of the themes as it is, and with every button, those of the sidebar and the one
    /// that quits too, in colours that fall short. The domain cannot read them, so it is here.
    #[test]
    fn the_card_says_nothing_the_settings_do_not() {
        let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference");
        let reference = reference.canonicalize().unwrap();
        let languages = EditLanguages::default();
        let situation = Situation {
            on_panel: None,
            size: PANEL_SIZE,
            locked: false,
        };
        let (mut templates, mut told, mut kept_quiet) = (0, 0, 0);
        for (path, package) in every_template() {
            if !path.canonicalize().unwrap().starts_with(&reference) {
                continue;
            }
            let name = path.display();
            let read = open(&package, &languages).unwrap();
            if read.read_only.is_some() {
                continue;
            }
            templates += 1;
            let loaded = load(&package).unwrap();
            let opened = Opened {
                key: Some("mine.yaml".into()),
                base: read.revision.clone(),
                revision: read.revision,
                assets: package.assets.clone(),
                languages: languages.clone(),
                template: read.template,
                theme: loaded.theme().clone(),
                panel_image: loaded.panel_background().is_some(),
            };
            let mut dim = opened.template.clone();
            for one in &mut dim.buttons {
                // The icon and the second text go with the name.
                let grey = [(REST, "#808080"), (TEXT, "#8a8a8a"), (BORDER, "#80808020")];
                let grey = grey.map(|(token, hex)| (token.to_string(), hex.to_string()));
                one.look.style = BTreeMap::from(grey);
            }
            for draft in [&opened.template, &dim] {
                let checked =
                    check(&opened, draft, &situation).unwrap_or_else(|why| panic!("{name}: {why}"));
                let in_settings = contrast_failures(&load(&checked.package).unwrap());
                let looks = looks_of(&opened.theme, opened.panel_image, draft).unwrap();
                let same = |card: &ContrastFailureDto, other: &ContrastFailure| {
                    let other = ContrastFailureDto::from(other);
                    let component = card.component.clone();
                    *card == ContrastFailureDto { component, ..other }
                };
                for one in &looks.buttons {
                    let of_it = |failure: &&ContrastFailure| {
                        let id = failure.component.as_ref();
                        id.is_some_and(|id| id.as_str() == one.button)
                    };
                    for failure in &one.failures {
                        assert!(
                            in_settings.iter().filter(of_it).any(|f| same(failure, f)),
                            "{name}: only the card says {failure:?} of `{}`",
                            one.button
                        );
                        told += 1;
                    }
                    // And it leaves out only what the button does not show.
                    let written = draft.buttons.iter().find(|b| b.id == one.button).unwrap();
                    // Nor what a lock has while it is on, which is the theme's until it has a state for it.
                    if !written.faces.is_empty() || one.face.is_some() {
                        continue;
                    }
                    for failure in in_settings.iter().filter(of_it) {
                        let is_said = one.failures.iter().any(|card| same(card, failure));
                        assert_eq!(
                            is_said,
                            tells(&written.look, failure),
                            "{name}: `{}`, {failure:?}",
                            one.button
                        );
                        kept_quiet += usize::from(!is_said);
                    }
                }
            }
        }
        assert!(templates >= 8, "only {templates}");
        assert!(told > 100, "only {told} were told");
        assert!(kept_quiet > 0, "every button showed everything");
    }

    /// The card of a button tells what reads badly of the state that is chosen. All of it together is what
    /// the settings say of the button, but for what it does not show.
    #[test]
    fn the_card_says_of_each_state_what_the_settings_say_of_it() {
        let bench = Bench::new("looks-each-state", STATES);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        // Each one with something of its own that falls short, and `light` lit with nothing.
        let grey = |look: &mut Look, token: &str, hex: &str| {
            look.style.insert(token.into(), hex.into());
        };
        grey(&mut button(&mut draft, "light").look, BORDER, "#11121a");
        let lit = &mut button(&mut draft, "light").faces[0].look;
        grey(lit, BORDER, "#ffffff");
        let door = button(&mut draft, "door");
        grey(&mut door.faces[0].look, TEXT, "#30323c");
        grey(&mut door.faces[1].look, REST, "#e6e8f0");
        door.faces[1].look.image = Some(Picture::Named("lucide:door-open".into()));
        let load_ = button(&mut draft, "load");
        grey(&mut load_.faces[1].look, BORDER, "#11121a");
        // An image of Plinth is none a template can have: only the card is asked of it.
        let looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
        let over_an_image = &look(&looks, "door", Some(1)).failures;
        assert_eq!(over_an_image, &[], "nothing can be measured over it");
        button(&mut draft, "door").faces[1].look.image = None;

        let looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
        let pairs = |id: &str, face| -> Vec<String> {
            let failures = look(&looks, id, face).failures.iter();
            failures.map(|one| one.foreground.clone()).collect()
        };
        assert_eq!(pairs("light", None), [BORDER]);
        assert_eq!(pairs("light", Some(0)), Vec::<String>::new());
        assert_eq!(pairs("door", None), Vec::<String>::new());
        assert!(pairs("door", Some(0)).contains(&TEXT.to_string()));
        assert!(pairs("door", Some(1)).contains(&TEXT.to_string()));
        assert_eq!(pairs("load", Some(0)), Vec::<String>::new());
        assert_eq!(pairs("load", Some(1)), [BORDER]);

        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let checked = check(&opened, &draft, &situation).unwrap();
        let in_settings = contrast_failures(&load(&checked.package).unwrap());
        let mut told = 0;
        for one in &draft.buttons {
            let of_it: Vec<ContrastFailureDto> = in_settings
                .iter()
                .filter(|f| f.component.as_ref().is_some_and(|id| id.as_str() == one.id))
                .map(|f| ContrastFailureDto {
                    component: None,
                    ..f.into()
                })
                .collect();
            let faces = std::iter::once(None).chain((0..one.faces.len()).map(Some));
            let mut said = Vec::new();
            for face in faces {
                for failure in &look(&looks, &one.id, face).failures {
                    assert!(of_it.contains(failure), "{}, {face:?}: {failure:?}", one.id);
                    said.push(failure.clone());
                }
            }
            // None of these has a second text; and an icon, only `light`.
            let is_shown = |failure: &&ContrastFailureDto| {
                let token = &failure.foreground;
                !token.starts_with("color.button.secondary.")
                    && (one.id == "light" || !token.starts_with("color.button.icon."))
            };
            for failure in of_it.iter().filter(is_shown) {
                assert!(
                    said.contains(failure),
                    "{}: {failure:?} is not said",
                    one.id
                );
                told += 1;
            }
        }
        assert!(told >= 5, "only {told}");
    }

    #[test]
    fn the_tone_the_colours_and_the_name_hidden_are_saved_and_undone() {
        let bench = dressed("look-colours", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&of(&first, |draft| {
            set(draft, "map", REST, "#30405080");
            button(draft, "mute").faces[0].look.tone = Some("warning".into());
        }))
        .unwrap();
        let wanted = with(DRESSED, "#202020", "#30405080");
        let wanted = with(&wanted, "tone: danger", r#"tone: "warning""#);
        assert_eq!(desk.text(), wanted);

        // What was not there, and what is no longer: the last colour takes `style` away.
        let second = desk.moment();
        desk.save(&of(&second, |draft| {
            let map = &mut button(draft, "map").look;
            map.style.clear();
            map.tone = Some("group-1".into());
            map.hide_label = true;
            let skull = &mut button(draft, "skull").look;
            skull.style.insert(BORDER.into(), "#112233".into());
        }))
        .unwrap();
        let now = said(&desk.text());
        let map = &now["pages"][0]["components"][0];
        assert_eq!(map["tone"], "group-1");
        assert_eq!(map["hide_label"], true);
        assert_eq!(map.get("style"), None);
        let skull = &now["folders"][0]["pages"][0]["components"][1];
        assert_eq!(skull["style"], serde_json::json!({ BORDER: "#112233" }));

        desk.save(&second).unwrap();
        assert_eq!(desk.text(), wanted);
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), DRESSED);

        // The colours are still those of its theme once it is saved.
        let opened = bench
            .all
            .get(
                desk.now.key.as_deref(),
                desk.now.revision,
                desk.now.revision,
            )
            .unwrap();
        let loaded = load(&read(&bench.folders, desk.now.key.as_deref()).unwrap()).unwrap();
        assert_eq!(&opened.theme, loaded.theme());
    }

    #[test]
    fn the_looks_go_to_the_page_as_it_reads_them() {
        let bench = Bench::new("looks-page", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        set(&mut draft, "map", BORDER, "#11121a");
        let sent =
            serde_json::to_value(looks_of(&opened.theme, opened.panel_image, &draft).unwrap())
                .unwrap();
        assert_eq!(sent["panel"][var("color.panel.background")], "#11121a");
        assert!(sent["tones"]["group-6"][var(REST)].is_string());
        let map = &sent["buttons"][0];
        assert_eq!((&map["button"], &map["face"]), (&"map".into(), &().into()));
        assert_eq!(map["vars"][var(BORDER)], "#11121a");
        let failure = &map["failures"][0];
        assert_eq!(failure["foreground"], BORDER);
        assert_eq!(failure["background"], "color.panel.background");
        assert_eq!(failure["required"], 3.0);
        assert_eq!(failure["ratio"], 1.0);
        assert_eq!(map["failures"].as_array().unwrap().len(), 1);
    }

    // --- Pictures of the user ---

    /// The picture `name`, told apart from others by `what`.
    fn picture(name: &str, what: &str) -> NewPicture {
        NewPicture {
            name: name.into(),
            kind: ImageKind::Svg,
            width: 8,
            height: 8,
            animated: false,
            was: None,
            bytes: SWORD
                .replace("<rect", &format!("<!--{what}--><rect"))
                .into_bytes()
                .into(),
        }
    }

    /// `picture`, chosen and not saved yet, by its number.
    fn chosen(id: u64, picture: NewPicture) -> BTreeMap<u64, Arc<NewPicture>> {
        BTreeMap::from([(id, Arc::new(picture))])
    }

    /// The draft of `opened` with the new picture 7 as the image of the button `id`.
    fn with_image(opened: &Opened, id: &str) -> EditTemplate {
        let mut draft = opened.template.clone();
        button(&mut draft, id).look.image = Some(Picture::New(7));
        draft
    }

    const FIRE: &str = "images/fire.svg";

    fn fire() -> NewPicture {
        picture("fire.svg", "fire")
    }

    impl Bench {
        fn check_pictured(
            &self,
            opened: &Opened,
            draft: &EditTemplate,
            pictures: &BTreeMap<u64, Arc<NewPicture>>,
        ) -> Result<Checked, EditError> {
            let situation = Situation::of(&*self.panel.lock().unwrap());
            check_with(opened, draft, &situation, pictures)
        }

        fn save_pictured(
            &self,
            opened: &Opened,
            draft: &EditTemplate,
            pictures: &BTreeMap<u64, Arc<NewPicture>>,
            folder: Option<&str>,
        ) -> Result<SavedAs, EditError> {
            let places = Places {
                folders: &self.folders,
                store: self.store.as_ref(),
                follow: &self.follow,
                panel: &self.panel,
            };
            save_with(&places, opened, draft, false, folder, pictures)
        }

        /// What there is on the disk, on the panel and in the applications.
        fn everything(&self) -> impl PartialEq + std::fmt::Debug {
            let generation = self.panel.lock().unwrap().render().generation;
            let applications = self.store.load().ok();
            let files = files_in(&self.root);
            (files, applications, self.shown(), generation, self.chosen())
        }
    }

    /// The template folder `key` of the user, with `yaml` and `files`, on the panel.
    fn folder_on_panel(test: &str, yaml: &str, files: &[(String, Vec<u8>)]) -> Bench {
        let mut bench = Bench::showing(test, None, None, &[]);
        let folder = bench.root.join("user/full");
        std::fs::create_dir_all(folder.join("images")).unwrap();
        std::fs::write(folder.join("template.yaml"), yaml).unwrap();
        for (path, bytes) in files {
            std::fs::write(folder.join(path), bytes).unwrap();
        }
        let panel = Panel::new(
            &read(&bench.folders, Some("full/")).unwrap(),
            StaticKeybindProvider::none(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads")
        .named(Some("full/".into()));
        bench.panel = Mutex::new(panel);
        bench
    }

    #[test]
    fn nothing_is_written_before_saving() {
        let bench = dressed("picture-before", "user");
        let (_, opened) = bench.open_shown();
        let before = bench.everything();
        let pictures = NewPictures::default();
        let id = pictures.keep(fire());
        let mut draft = opened.template.clone();
        button(&mut draft, "map").look.image = Some(Picture::New(id));
        for _ in 0..2 {
            let checked = bench.check_pictured(&opened, &draft, &pictures.all());
            assert!(checked.is_ok(), "{checked:?}");
        }
        assert_eq!(bench.everything(), before);
        // Let go with the window, there is nothing of it either.
        pictures.forget();
        assert_eq!(pictures.all(), BTreeMap::new());
        let gone = bench.save_pictured(&opened, &draft, &pictures.all(), None);
        assert_eq!(gone.err(), Some(EditError::OriginalGone));
        assert_eq!(bench.everything(), before);
    }

    #[test]
    fn the_same_picture_chosen_twice_is_one() {
        let pictures = NewPictures::default();
        let first = pictures.keep(fire());
        assert_eq!(pictures.keep(fire()), first);
        let other = pictures.keep(picture("fire.svg", "other"));
        assert_ne!(other, first);
        assert_eq!(pictures.keep(fire()), first);
        let all = pictures.all();
        assert_eq!(all.len(), 2);
        assert_eq!(
            (&*all[&first], &*all[&other]),
            (&fire(), &picture("fire.svg", "other"))
        );
        // One of a window that closed is never another picture.
        pictures.forget();
        let next = pictures.keep(picture("water.svg", "water"));
        assert!(next != first && next != other, "{next}");
    }

    /// As the page asks for it: `{ use: "icon" }`.
    #[test]
    fn what_a_picture_is_for_is_said_by_the_page() {
        for (said, use_) in [("icon", ImageUse::Icon), ("image", ImageUse::ButtonImage)] {
            let dto: PictureUseDto = serde_json::from_value(said.into()).unwrap();
            assert_eq!(ImageUse::from(dto), use_);
        }
        assert!(serde_json::from_value::<PictureUseDto>("background".into()).is_err());
    }

    #[test]
    fn the_page_gets_the_picture_it_chose() {
        let mut small = fire();
        small.was = Some((3000, 2000));
        let uri = format!(
            "data:image/svg+xml;base64,{}",
            data_uri::base64(&small.bytes)
        );
        let sent = |picture: &NewPicture| {
            let (picture, copies) = with_copies(picture.clone());
            serde_json::to_value(PickedDto::of(7, &picture, copies)).unwrap()
        };
        let mut wanted = serde_json::json!({
            "id": 7, "name": "fire.svg", "uri": uri, "width": 8, "height": 8, "was": [3000, 2000],
        });
        assert_eq!(sent(&small), wanted);
        wanted["was"] = serde_json::Value::Null;
        assert_eq!(sent(&fire()), wanted);
    }

    /// The tape of Night Shift, of fifteen frames a second, as the user would choose it.
    fn tape() -> NewPicture {
        let bytes = include_bytes!("../bundled-templates/desktop/images/media.webp").to_vec();
        plinth_infra::image_import::fitted("tape.webp", bytes, ImageUse::ButtonImage).unwrap()
    }

    /// The template Plinth opens with, `desktop/`, on the panel, and the user's folder empty.
    fn desktop_on_panel(test: &str) -> Bench {
        const KEY: &str = "builtin:desktop/";
        let mut bench = Bench::showing(test, None, None, &[]);
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates");
        bench.folders.builtin = TemplateDir::new(bundled);
        let panel = Panel::new(
            &read(&bench.folders, Some(KEY)).unwrap(),
            StaticKeybindProvider::none(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads")
        .named(Some(KEY.into()));
        bench.panel = Mutex::new(panel);
        bench
    }

    /// Those of `images` with a copy of theirs under `suffix`, each by its own URI.
    fn copies_on_panel(
        images: &BTreeMap<String, String>,
        suffix: &str,
    ) -> BTreeMap<String, String> {
        let copy_of = |(id, uri): (&String, &String)| {
            let copy = images.get(&format!("{id}{suffix}"))?;
            Some((uri.clone(), copy.clone()))
        };
        images.iter().filter_map(copy_of).collect()
    }

    /// The images of the panel with Balanced chosen, and with those it slows.
    fn balanced_on_panel(bench: &Bench) -> BTreeMap<String, String> {
        let chosen = MovingPictures::Balanced;
        bench.panel.lock().unwrap().set_moving_pictures(chosen);
        slow_pictures(&bench.panel, PicturesToSlow::make);
        bench.panel.lock().unwrap().template_images()
    }

    /// The small panel of the settings can stand still and be slowed as the panel does.
    #[test]
    fn the_page_has_the_copies_of_each_picture_that_moves() {
        let bench = desktop_on_panel("moving-copies");
        let on_panel = balanced_on_panel(&bench);
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.read_only, None);
        let stills = copies_on_panel(&on_panel, "-still");
        let slowed = copies_on_panel(&on_panel, "-balanced");
        let all = dto.images.keys().cloned().collect();
        let asked = slowed_ones(&opened.assets, &BTreeMap::new(), all);

        let mut moving = Vec::new();
        for (path, image) in &dto.images {
            assert!(
                image.copies.still.as_ref() == stills.get(&image.uri),
                "{path}"
            );
            assert!(asked.get(path) == slowed.get(&image.uri), "{path}");
            if image.copies.still.is_some() {
                moving.push((path.as_str(), asked.contains_key(path)));
            }
        }
        // The background is of no button.
        assert_eq!(
            moving,
            [
                ("images/games.webp", false),
                ("images/media.webp", true),
                ("images/scope.webp", true),
                ("images/windows.webp", false),
            ]
        );
        // One that does not move says nothing more, and one that does only how it stands still: what
        // it is slowed is asked for apart, even with Balanced.
        let said = |path: &str| {
            let image = serde_json::to_value(&dto.images[path]).unwrap();
            let names: Vec<String> = image.as_object().unwrap().keys().cloned().collect();
            names
        };
        assert_eq!(said("images/bone.webp"), ["mask", "uri"]);
        assert_eq!(said("images/media.webp"), ["mask", "still", "uri"]);
    }

    #[test]
    fn only_the_pictures_asked_for_are_slowed() {
        let bench = desktop_on_panel("asked-slowed");
        let (_, opened) = bench.open_shown();
        let ask = |pictures: &[&str]| {
            let pictures = pictures.iter().map(|one| one.to_string()).collect();
            let slowed = slowed_ones(&opened.assets, &chosen(7, tape()), pictures);
            slowed.into_keys().collect::<Vec<_>>()
        };
        assert_eq!(ask(&[]), Vec::<String>::new());
        assert_eq!(ask(&["new:7"]), ["new:7"]);
        // One that is gone, an icon, one that is not there and one outside take nothing from the rest.
        let odd = ["new:8", "lucide:lock", "images/none.webp", "../media.webp"];
        assert_eq!(ask(&odd), Vec::<String>::new());
        let all = [&odd[..], &["images/media.webp", "new:7"]].concat();
        assert_eq!(ask(&all), ["images/media.webp", "new:7"]);
    }

    /// The interface asks for them by these names.
    #[test]
    fn the_window_can_ask_for_the_slowed_pictures() {
        assert!(include_str!("lib.rs").contains("editor::slowed_pictures,"));
        let call = r#"("slowed_pictures", { key, revision, pictures }"#;
        let api = include_str!("../../../ui/src/adapters/panelApi.ts");
        assert!(api.contains(call), "no `{call}` in panelApi.ts");
    }

    #[test]
    fn a_picture_of_the_user_that_moves_has_its_copies_before_it_is_saved_and_after() {
        let (picture, copies) = with_copies(tape());
        let sent = serde_json::to_value(PickedDto::of(7, &picture, copies.clone())).unwrap();
        assert!(copies.still.is_some());
        assert!(sent["still"] == serde_json::json!(copies.still));
        assert_eq!(sent.get("balanced"), None);

        let bench = dressed("picture-moves", "user");
        let (_, opened) = bench.open_shown();
        let slowed = |opened: &Opened, name: &str| {
            let asked = vec![name.to_string()];
            slowed_ones(&opened.assets, &chosen(7, tape()), asked).remove(name)
        };
        let before = slowed(&opened, "new:7").expect("the tape can be slowed");
        let draft = with_image(&opened, "skull");
        bench
            .save_pictured(&opened, &draft, &chosen(7, tape()), None)
            .unwrap();
        let (dto, opened) = bench.open_shown();
        let image = &dto.images["images/tape.webp"];
        assert!(image.copies == copies, "the small panel has others");
        let after = slowed(&opened, "images/tape.webp").expect("it is the same tape");
        assert!(after == before, "it is slowed as another");
        let on_panel = balanced_on_panel(&bench);
        for (suffix, copy) in [("-still", copies.still), ("-balanced", Some(after))] {
            let there = copies_on_panel(&on_panel, suffix);
            assert!(there.get(&image.uri) == copy.as_ref(), "no {suffix}");
        }
    }

    /// Night Shift is the template most will edit: a button, a state of another and a picture that
    /// moves, saved in a copy with all it had.
    #[test]
    fn the_template_plinth_opens_with_is_edited_in_a_copy() {
        let bench = desktop_on_panel("desktop-edited");
        let (_, opened) = bench.open_shown();
        let mut draft = with_image(&opened, "open_games");
        let hot = &mut button(&mut draft, "cpu").faces[0].look;
        assert_eq!(hot.image, Some(Picture::File("images/red.webp".into())));
        hot.image = Some(Picture::New(7));
        let checked = bench.check_pictured(&opened, &draft, &chosen(7, tape()));
        assert_eq!(checked.unwrap().not_shown, None);
        let saved = bench
            .save_pictured(&opened, &draft, &chosen(7, tape()), None)
            .unwrap();

        assert_eq!(saved.key, "desktop/");
        let pictures = |root: &Path| -> BTreeMap<String, Vec<u8>> {
            let of = |(path, bytes): (std::path::PathBuf, Vec<u8>)| {
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes,
                )
            };
            files_in(&root.join("images")).into_iter().map(of).collect()
        };
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop");
        let mut wanted = pictures(&bundled);
        wanted.insert("tape.webp".into(), tape().bytes.to_vec());
        assert!(pictures(&bench.root.join("user/desktop")) == wanted);
        let (now, _) = bench.open_shown();
        assert_eq!(now.key.as_deref(), Some("desktop/"));
        let mut template = EditTemplate::from(now.template);
        let image = Some(Picture::File("images/tape.webp".into()));
        assert_eq!(button(&mut template, "open_games").look.image, image);
        assert_eq!(button(&mut template, "cpu").faces[0].look.image, image);
    }

    #[test]
    fn a_new_picture_is_checked_and_saved() {
        let bench = dressed("picture-saved", "user");
        let (_, opened) = bench.open_shown();
        let mut draft = with_image(&opened, "skull");
        button(&mut draft, "mute").faces[0].look.icon = Some(Picture::New(7));
        let mut wanted = files_in(&bench.root);

        let checked = bench.check_pictured(&opened, &draft, &chosen(7, fire()));
        assert_eq!(checked.unwrap().not_shown, None);
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);

        let saved = saved.unwrap();
        assert_eq!(saved.key, "dressed/");
        assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
        assert_eq!((saved.left, saved.still), (None, None));
        // The template and its picture, once, and nothing else.
        let folder = bench.root.join("user/dressed");
        let yaml = with(DRESSED, "img/sword.svg", FIRE);
        let yaml = with(&yaml, "lucide:mic-off", FIRE);
        wanted.insert(folder.join("template.yaml"), yaml.into_bytes());
        wanted.insert(
            folder.join("images").join("fire.svg"),
            fire().bytes.to_vec(),
        );
        assert_eq!(files_in(&bench.root), wanted);
        // From now on it is one more file of the folder, for the panel too.
        assert_eq!(saved.checked.package.assets, TemplateAssets::Folder(folder));
        let file = Some(Picture::File(FIRE.into()));
        let mut template = saved.checked.template;
        assert_eq!(button(&mut template, "skull").look.image, file);
        assert!(bench.open_shown().0.images.contains_key(FIRE));
        let panel = bench.panel.lock().unwrap();
        let mut shown = panel.loaded_template().images().iter();
        assert!(shown.any(|asset| *asset.bytes == *fire().bytes));
    }

    #[test]
    fn a_picture_no_longer_used_stays() {
        let bench = dressed("picture-stays", "user");
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "skull");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);
        assert!(saved.is_ok(), "{saved:?}");
        let folder = bench.root.join("user/dressed");
        let sword = || std::fs::read_to_string(folder.join("img/sword.svg")).unwrap();
        assert_eq!(sword(), SWORD);

        let (_, opened) = bench.open_shown();
        let mut draft = opened.template.clone();
        button(&mut draft, "skull").look.image = None;
        let saved = bench.save_pictured(&opened, &draft, &BTreeMap::new(), None);
        assert_eq!(saved.unwrap().pictures, BTreeMap::new());
        assert_eq!(std::fs::read(folder.join(FIRE)).unwrap(), *fire().bytes);
        assert_eq!(sword(), SWORD);
        assert!(!bench.folders.read("dressed/").unwrap().yaml.contains("svg"));
    }

    #[test]
    fn another_file_with_its_name_is_not_written_over() {
        let bench = dressed("picture-name", "user");
        let folder = bench.root.join("user/dressed");
        std::fs::create_dir_all(folder.join("images")).unwrap();
        std::fs::write(folder.join(FIRE), "of the user").unwrap();
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "skull");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);
        assert_eq!(saved.unwrap().pictures[&7], "images/fire-2.svg");
        assert_eq!(std::fs::read(folder.join(FIRE)).unwrap(), b"of the user");
        let new = std::fs::read(folder.join("images/fire-2.svg")).unwrap();
        assert_eq!(new, *fire().bytes);
    }

    #[test]
    fn a_save_that_fails_leaves_no_picture() {
        let bench = dressed("picture-fails", "user");
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "skull");
        let file = bench.root.join("user/dressed/template.yaml");
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();
        let before = bench.everything();

        let why = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);

        assert!(matches!(why, Err(EditError::System(_))), "{why:?}");
        assert_eq!(bench.everything(), before);
        std::fs::set_permissions(&file, writable).unwrap();

        // Nor does one whose file is another one now.
        std::fs::write(&file, format!("{DRESSED}# mine\n")).unwrap();
        let before = bench.everything();
        let why = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);
        assert_eq!(why.err(), Some(EditError::Changed));
        assert_eq!(bench.everything(), before);
    }

    /// A template with `n` images of `bytes` each, and a button without any.
    fn full_of(test: &str, n: usize, bytes: usize) -> Bench {
        let mut yaml = String::from(
            "schema_version: \"1\"\nmetadata: { game: \"Demo\", version: \"full\", author: \"me\" }\npages:\n",
        );
        for at in 0..=n {
            if at % 24 == 0 {
                yaml += &format!("  - id: page_{}\n    components:\n", at / 24);
            }
            let (row, col) = (at % 24 / 8, at % 8);
            let image = match at {
                0 => String::new(),
                _ => format!(", image: \"images/p{at}.svg\""),
            };
            yaml += &format!(
                "      - {{ id: b{at}, position: {{ row: {row}, col: {col} }}, keys: \"a\", label: \"B{at}\"{image} }}\n"
            );
        }
        yaml += "sidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", label: \"Lock\" }\n";
        let files: Vec<_> = (1..=n)
            .map(|at| {
                (
                    format!("images/p{at}.svg"),
                    weighing(&at.to_string(), bytes),
                )
            })
            .collect();
        folder_on_panel(test, &yaml, &files)
    }

    /// An SVG of `bytes`, or of what it takes with 0, told apart by `what`.
    fn weighing(what: &str, bytes: usize) -> Vec<u8> {
        let bare = picture("a.svg", what).bytes.len();
        let filling = "a".repeat(bytes.saturating_sub(bare));
        picture("a.svg", &format!("{what}{filling}")).bytes.to_vec()
    }

    #[test]
    fn a_template_full_of_pictures_says_so() {
        const MIB: usize = 1024 * 1024;
        for (test, there, bytes, new, fits) in [
            ("full-63", 63, 0, 0, true),
            ("full-64", 64, 0, 0, false),
            ("full-15-mib", 15, MIB, MIB, true),
            ("full-16-mib", 16, MIB, 0, false),
        ] {
            let bench = full_of(test, there, bytes);
            let (_, opened) = bench.open_shown();
            let mut one = fire();
            one.bytes = weighing("new", new).into();
            let size = one.bytes.len();
            let pictures = chosen(7, one);
            let before = bench.everything();

            let draft = with_image(&opened, "b0");
            let checked = bench.check_pictured(&opened, &draft, &pictures);
            if fits {
                assert!(checked.is_ok(), "{test}: {checked:?}");
                let saved = bench.save_pictured(&opened, &draft, &pictures, None);
                assert!(saved.is_ok(), "{test}: {saved:?}");
                continue;
            }
            let why = checked.unwrap_err();
            let EditError::Template(TemplateError::Invalid(invalid)) = &why else {
                panic!("{test}: {why:?}");
            };
            let InvalidCode::TemplateAssetsTooLarge { files, bytes: all } = &invalid.code else {
                panic!("{test}: {why:?}");
            };
            assert_eq!(*files, there + 1, "{test}");
            if bytes > 0 {
                assert_eq!(*all, u64::try_from(there * bytes + size).unwrap(), "{test}");
            }
            let refused = bench.save_pictured(&opened, &draft, &pictures, None);
            assert_eq!(refused.err(), Some(why), "{test}");
            assert_eq!(bench.everything(), before, "{test}");
            // In the place of another one there is room.
            let draft = with_image(&opened, "b5");
            let saved = bench.save_pictured(&opened, &draft, &pictures, None);
            assert!(saved.is_ok(), "{test}: {saved:?}");
        }
    }

    /// The user's `mine.yaml` on the panel, which is what they chose.
    fn alone(test: &str, associations: &[Association]) -> Bench {
        Bench::showing(test, Some("mine.yaml"), Some("mine.yaml"), associations)
    }

    /// [`TEMPLATE`] with the picture on the button `attack`, whatever is between its fields.
    fn is_pictured(yaml: &str) {
        let line = |text: &str| {
            let mut lines = text.lines().filter(|line| line.contains("id: attack"));
            lines.next().unwrap().to_string()
        };
        let (was, is) = (line(TEMPLATE), line(yaml));
        assert!(is.contains(&format!("image: \"{FIRE}\"")), "{is}");
        assert_eq!(yaml.replace(&is, &was), TEMPLATE, "the rest is as it was");
    }

    #[test]
    fn a_single_file_asks_before_it_becomes_a_folder() {
        let bench = alone("asks", &[association("game.exe", "The game", "mine.yaml")]);
        let (_, opened) = bench.open_shown();
        let (draft, pictures) = (with_image(&opened, "attack"), chosen(7, fire()));
        let before = bench.everything();
        // While it is changed nothing is wrong with it: it can be saved.
        let checked = bench.check_pictured(&opened, &draft, &pictures);
        assert!(checked.is_ok(), "{checked:?}");

        let why = bench.save_pictured(&opened, &draft, &pictures, None);

        assert_eq!(why.err(), Some(EditError::NeedsFolder("mine".into())));
        assert_eq!(bench.everything(), before);
        // With something wrong that goes first: it could not be saved whatever they answered.
        let mut wrong = draft.clone();
        button(&mut wrong, "build").label = " ".into();
        for folder in [None, Some("mine")] {
            let why = bench.save_pictured(&opened, &wrong, &pictures, folder);
            assert_eq!(why.err(), Some(EditError::NoName("build".into())));
        }
        assert_eq!(bench.everything(), before);
        // Without a picture it is written where it is, and nothing is asked.
        let saved = bench.save_pictured(&opened, &with_h(&opened), &pictures, None);
        assert_eq!(saved.unwrap().key, "mine.yaml");
        assert_eq!(bench.file(), h_on_map(TEMPLATE));
        assert_eq!(bench.mine(), ["mine.yaml"]);
    }

    #[test]
    fn another_name_in_the_meantime_asks_again() {
        let bench = alone("asks-again", &[]);
        let (_, opened) = bench.open_shown();
        let (draft, pictures) = (with_image(&opened, "attack"), chosen(7, fire()));
        let save = |folder| bench.save_pictured(&opened, &draft, &pictures, folder);
        // Somebody made it while it was being asked.
        std::fs::create_dir_all(bench.root.join("user/mine")).unwrap();
        std::fs::write(bench.root.join("user/mine/notes.txt"), "of the user").unwrap();
        let before = bench.everything();

        let again = EditError::NeedsFolder("mine 2".into());
        assert_eq!(save(Some("mine")).err(), Some(again));
        assert_eq!(bench.everything(), before);

        assert_eq!(save(Some("mine 2")).unwrap().key, "mine 2/");
        assert_eq!(bench.mine(), ["mine 2/"]);
        let notes = bench.root.join("user/mine/notes.txt");
        assert_eq!(std::fs::read_to_string(notes).unwrap(), "of the user");
    }

    #[test]
    fn a_name_that_is_free_again_asks_again() {
        let bench = alone("asks-free", &[]);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let before = bench.everything();
        let why = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine 2"));
        assert_eq!(why.err(), Some(EditError::NeedsFolder("mine".into())));
        assert_eq!(bench.everything(), before);
    }

    #[test]
    fn a_single_file_becomes_a_folder() {
        let bench = alone("becomes", &[]);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
        assert_eq!((saved.left, saved.still), (None, None));
        assert_eq!(bench.mine(), ["mine/"], "the file is gone");
        let folder = bench.root.join("user/mine");
        let made = files_in(&folder);
        assert_eq!(made.len(), 2, "{:?}", made.keys());
        assert_eq!(made[&folder.join("images").join("fire.svg")], *fire().bytes);
        is_pictured(&bench.folders.read("mine/").unwrap().yaml);
        assert_eq!(saved.checked.package.assets, TemplateAssets::Folder(folder));
        // It is the same template: on the panel, and the one they chose.
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine/"));
        let last = bench.chosen();
        let startup = pick_startup_template(&bench.folders, last.as_deref(), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(
            (startup.name.as_deref(), startup.refused),
            (Some("mine/"), None)
        );
        // And one more save goes in it, without asking.
        let (dto, opened) = bench.open_shown();
        assert!(dto.own);
        let mut draft = opened.template.clone();
        button(&mut draft, "wolf").look.icon = Some(Picture::New(8));
        let water = chosen(8, picture("water.svg", "water"));
        let saved = bench.save_pictured(&opened, &draft, &water, None);
        assert_eq!(saved.unwrap().key, "mine/");
        assert_eq!(files_in(&bench.root.join("user/mine")).len(), 3);
    }

    /// The image of a state is like that of a button: the file becomes a folder with it, and it can be undone.
    #[test]
    fn a_picture_of_a_state_is_saved_and_undone() {
        let bench = alone("state-picture", &[]);
        std::fs::write(bench.root.join("user/mine.yaml"), STATES).unwrap();
        let (dto, opened) = bench.open_shown();
        let first = dto.revision;
        let mut draft = opened.template.clone();
        button(&mut draft, "door").faces[1].look.image = Some(Picture::New(7));
        button(&mut draft, "light").faces[0].look.icon = Some(Picture::New(7));
        let pictures = chosen(7, fire());
        let why = bench.save_pictured(&opened, &draft, &pictures, None);
        assert_eq!(why.err(), Some(EditError::NeedsFolder("mine".into())));
        assert_eq!(bench.file(), STATES);

        let saved = bench.save_pictured(&opened, &draft, &pictures, Some("mine"));
        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
        assert_eq!(bench.mine(), ["mine/"]);
        let yaml = bench.folders.read("mine/").unwrap().yaml;
        let states = |n: usize| said(&yaml)["pages"][0]["components"][n]["show"]["states"].clone();
        assert_eq!(states(1)[1]["image"], FIRE);
        assert_eq!(states(1)[0].get("image"), None);
        assert_eq!(states(0)[0]["icon"], FIRE);
        let number = keep_saved(&bench.all, first, &opened, saved.checked, &saved.key);
        assert!(bench.open_shown().0.images.contains_key(FIRE));

        // Undone it is as it was, in its folder; and done again it has the file.
        let undone = bench.all.get(Some("mine/"), number, first).unwrap();
        let saved = bench.save_pictured(&undone, &opened.template, &BTreeMap::new(), None);
        let saved = saved.unwrap();
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, STATES);
        let number = keep_saved(&bench.all, number, &undone, saved.checked, &saved.key);
        let again = bench.all.get(Some("mine/"), number, first).unwrap();
        let file = Some(Picture::File(FIRE.into()));
        button(&mut draft, "door").faces[1]
            .look
            .image
            .clone_from(&file);
        button(&mut draft, "light").faces[0].look.icon = file;
        let saved = bench.save_pictured(&again, &draft, &BTreeMap::new(), None);
        assert_eq!(saved.unwrap().key, "mine/");
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, yaml);
    }

    /// Being on the panel for a game does not make it what the user chose.
    #[test]
    fn a_folder_does_not_change_what_was_chosen() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let bench = Bench::showing("becomes-game", Some(PLINTHS), Some(PLINTHS), &game);
        assert!(bench.go_to(Some("game.exe")));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        assert!(saved.is_ok(), "{saved:?}");
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
        assert_eq!(bench.chosen().as_deref(), Some(PLINTHS));
    }

    #[test]
    fn its_applications_go_on_with_it() {
        let bench = alone(
            "becomes-apps",
            &[
                association("game.exe", "The game", "mine.yaml"),
                association("chat.exe", "The chat", PLINTHS),
                association("notes.exe", "The notes", "mine.yaml"),
            ],
        );
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        assert_eq!(saved.unwrap().still, None);
        let moved = [
            association("game.exe", "The game", "mine/"),
            association("chat.exe", "The chat", PLINTHS),
            association("notes.exe", "The notes", "mine/"),
        ];
        assert_eq!(bench.store.load().unwrap(), moved);
        assert_eq!(bench.follow.lock().unwrap().associations(), moved);
        assert!(bench.go_to(Some("chat.exe")));
        assert_eq!(bench.shown().as_deref(), Some(PLINTHS));
        assert!(bench.go_to(Some("game.exe")));
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
    }

    #[test]
    fn without_the_applications_the_file_stays() {
        let all = [
            association("game.exe", "The game", "mine.yaml"),
            association("chat.exe", "The chat", PLINTHS),
        ];
        let mut bench = alone("becomes-unwritable", &all);
        bench.store = Box::new(Unwritable(all.to_vec()));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        let still = vec!["The game".to_string()];
        assert_eq!(saved.still, Some((still, Unwritable::why())));
        assert_eq!(bench.mine(), ["mine.yaml", "mine/"]);
        assert_eq!(bench.file(), TEMPLATE, "they go on with what it was");
        is_pictured(&bench.folders.read("mine/").unwrap().yaml);
        assert_eq!(bench.shown().as_deref(), Some("mine/"));

        // Nor when nobody knows which ones they are.
        let mut bench = alone("becomes-unreadable", &[]);
        bench.store = Box::new(Unreadable);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        assert!(saved.unwrap().still.is_some());
        assert_eq!(bench.file(), TEMPLATE);

        // With none that has it there is nothing to keep the file for.
        let chat = [association("chat.exe", "The chat", PLINTHS)];
        let mut bench = alone("becomes-none", &chat);
        bench.store = Box::new(Unwritable(chat.to_vec()));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        assert_eq!(saved.unwrap().still, None);
        assert_eq!(bench.mine(), ["mine/"]);
    }

    /// The user's folder takes nothing new.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_made_loses_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let bench = alone(
            "becomes-fails",
            &[association("game.exe", "The game", "mine.yaml")],
        );
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let before = bench.everything();
        let user = bench.root.join("user");
        let allow = |mode| {
            std::fs::set_permissions(&user, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o555);
        let why = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        allow(0o755);
        assert!(matches!(why, Err(EditError::System(_))), "{why:?}");
        assert_eq!(bench.everything(), before);
    }

    #[test]
    fn a_file_that_changed_does_not_become_a_folder() {
        let bench = alone("becomes-changed", &[]);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        std::fs::write(
            bench.root.join("user/mine.yaml"),
            format!("{TEMPLATE}# mine\n"),
        )
        .unwrap();
        let before = bench.everything();
        for folder in [None, Some("mine")] {
            let why = bench.save_pictured(&opened, &draft, &chosen(7, fire()), folder);
            assert_eq!(why.err(), Some(EditError::Changed), "{folder:?}");
        }
        assert_eq!(bench.everything(), before);
    }

    /// Another program has the file open, and does not let it be deleted.
    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_taken_away_is_told() {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ: u32 = 1;
        let bench = alone("becomes-held", &[]);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .open(bench.root.join("user/mine.yaml"))
            .unwrap();
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        drop(held);
        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert!(
            matches!(saved.left, Some(EditError::System(_))),
            "{:?}",
            saved.left
        );
        assert_eq!(bench.file(), TEMPLATE);
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
    }

    #[test]
    fn undone_it_is_still_a_folder() {
        let bench = alone("becomes-undone", &[]);
        let (dto, opened) = bench.open_shown();
        let first = dto.revision;
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        let saved = saved.unwrap();
        let number = keep_saved(&bench.all, first, &opened, saved.checked, &saved.key);
        let (dto, _) = bench.open_shown();
        assert_eq!(dto.revision, number, "it goes on from what was saved");
        assert!(dto.bases.contains(&first));

        let undone = bench.all.get(Some("mine/"), number, first).unwrap();
        let saved = bench.save_pictured(&undone, &opened.template, &BTreeMap::new(), None);

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(bench.mine(), ["mine/"]);
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, TEMPLATE);
        let picture = bench.root.join("user/mine").join(FIRE);
        assert_eq!(std::fs::read(picture).unwrap(), *fire().bytes);
        // Done again, with the file it is by now.
        let number = keep_saved(&bench.all, number, &undone, saved.checked, &saved.key);
        let again = bench.all.get(Some("mine/"), number, first).unwrap();
        let mut draft = opened.template.clone();
        button(&mut draft, "attack").look.image = Some(Picture::File(FIRE.into()));
        let saved = bench.save_pictured(&again, &draft, &BTreeMap::new(), None);
        assert_eq!(saved.unwrap().key, "mine/");
        is_pictured(&bench.folders.read("mine/").unwrap().yaml);
    }

    #[test]
    fn a_copy_with_a_picture_asks_nothing() {
        // One of Plinth.
        let bench = Bench::showing("picture-copy", Some(PLINTHS), Some(PLINTHS), &[]);
        let plinths = files_in(&bench.root.join("builtin"));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "map");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);
        let saved = saved.unwrap();
        assert_eq!(saved.key, "editor/");
        assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
        assert_eq!(files_in(&bench.root.join("builtin")), plinths);
        let copy = bench.root.join("user/editor");
        assert_eq!(std::fs::read(copy.join(FIRE)).unwrap(), *fire().bytes);
        assert_eq!(
            std::fs::read_to_string(copy.join("img/sword.svg")).unwrap(),
            SWORD
        );
        assert_eq!(saved.checked.package.assets, TemplateAssets::Folder(copy));

        // One of the user's that is a file alone, saved apart.
        let bench = alone("picture-apart", &[]);
        let (_, opened) = bench.open_shown();
        let places = Places {
            folders: &bench.folders,
            store: bench.store.as_ref(),
            follow: &bench.follow,
            panel: &bench.panel,
        };
        let draft = with_image(&opened, "attack");
        let saved = save_with(&places, &opened, &draft, true, None, &chosen(7, fire()));
        assert_eq!(saved.unwrap().key, "mine 2/");
        assert_eq!(bench.mine(), ["mine 2/", "mine.yaml"]);
        assert_eq!(bench.file(), TEMPLATE);
        is_pictured(&bench.folders.read("mine 2/").unwrap().yaml);
    }

    // --- What the page asks of a state, and what it is answered ---

    /// A draft of [`STATES`] as the page makes it, with what the three commands it is sent to say of it.
    fn asked_of_states(opened: &Opened, bench: &Bench) -> serde_json::Value {
        let step = |keys: &str| EditStep::Keys {
            keys: vec![keys.into()],
            hold_ms: None,
        };
        let cases: [Case<'_>; 9] = [
            ("as it is", &|_| {}),
            ("another key when it is on", &|draft| {
                button(draft, "light").faces[0].tap = key("shift+l");
            }),
            ("the keys and the name of the button again", &|draft| {
                let lit = &mut button(draft, "light").faces[0];
                (lit.tap, lit.label) = (None, None);
            }),
            ("a macro and a name when it is off", &|draft| {
                let shut = &mut button(draft, "door").faces[1];
                shut.tap = Some(EditAction::Steps(vec![
                    step("c"),
                    EditStep::Wait(50),
                    step("k"),
                ]));
                shut.label = Some("Locked".into());
            }),
            ("another look over that of the button", &|draft| {
                let look = &mut button(draft, "light").faces[0].look;
                look.tone = Some("warning".into());
                look.icon = None;
                // The icon follows the text, over the one of the button.
                look.style = BTreeMap::from([(TEXT.into(), "#101010".into())]);
            }),
            ("a text that reads badly in a state", &|draft| {
                let look = &mut button(draft, "door").faces[0].look;
                look.style = BTreeMap::from([(TEXT.into(), "#30323c".into())]);
            }),
            ("a picture of its own", &|draft| {
                button(draft, "door").faces[0].look.image = Some(Picture::New(7));
            }),
            ("past a limit", &|draft| {
                let hot = &mut button(draft, "load").faces[0];
                hot.label = Some("Hot".into());
                hot.look.icon = Some(Picture::Named("lucide:flame".into()));
            }),
            ("a macro that takes too long", &|draft| {
                button(draft, "door").faces[1].tap = Some(too_slow());
            }),
        ];
        answered(opened, bench, &cases)
    }

    /// A draft by its name, and what the page changes for it of what was opened.
    type Case<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate));

    /// What the three commands say of each of `cases`.
    fn answered(opened: &Opened, bench: &Bench, cases: &[Case<'_>]) -> serde_json::Value {
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let all: Vec<serde_json::Value> = cases
            .iter()
            .map(|(name, change)| {
                let mut draft = opened.template.clone();
                change(&mut draft);
                let sent = serde_json::to_value(EditTemplateDto::from(draft)).unwrap();
                // What comes is read as the commands read it.
                let read: EditTemplateDto = serde_json::from_value(sent.clone()).unwrap();
                let draft = EditTemplate::from(read);
                let checked = check_with(opened, &draft, &situation, &chosen(7, fire()));
                let (written, pictures, problem) = match &checked {
                    Ok(checked) => (
                        Some(said(&checked.package.yaml)),
                        checked.pictures.clone(),
                        None,
                    ),
                    Err(why) => {
                        let problem = problem_of(why, "mine", UiLanguage::English);
                        (None, BTreeMap::new(), Some(problem))
                    }
                };
                let of_the_sidebar = written
                    .as_ref()
                    .map(|all: &serde_json::Value| all["sidebar"]["components"].clone());
                let mut looks = looks_of(&opened.theme, opened.panel_image, &draft).unwrap();
                // As much as any computer agrees on.
                for failure in looks.buttons.iter_mut().flat_map(|one| &mut one.failures) {
                    failure.ratio = (failure.ratio * 100.0).round() / 100.0;
                }
                serde_json::json!({
                    "name": name,
                    "draft": sent,
                    "looks": looks,
                    "problem": problem,
                    // Only the buttons: the rest is as in the file.
                    "written": written.map(|all| all["pages"][0]["components"].clone()),
                    "sidebar": of_the_sidebar,
                    "pictures": pictures,
                })
            })
            .collect();
        serde_json::json!({
            "opened": EditTemplateDto::from(opened.template.clone()),
            "asked": all,
        })
    }

    /// `ui/src/editorStates.test.ts` makes each draft as the window does, and the fake backend of the page
    /// answers the same to it.
    #[test]
    fn what_the_page_asks_of_a_state_is_answered_as_it_reads_it() {
        let bench = Bench::new("asked-of-states", STATES);
        let (_, opened) = bench.open();
        shared_with_the_page("editor-states.json", &asked_of_states(&opened, &bench));
    }

    /// Checks that `answered` is what the fixture `name` of the page says, or writes it there when asked to.
    fn shared_with_the_page(name: &str, answered: &serde_json::Value) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ui/src/testing/fixtures")
            .join(name);
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            // A line for each draft.
            let asked = answered["asked"].as_array().unwrap().iter();
            let asked: Vec<String> = asked.map(|one| format!("    {one}")).collect();
            let text = format!(
                "{{\n  \"opened\": {},\n  \"asked\": [\n{}\n  ]\n}}\n",
                answered["opened"],
                asked.join(",\n")
            );
            std::fs::write(&path, text).unwrap();
        }
        let shared: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let all = |of: &serde_json::Value| of["asked"].as_array().unwrap().clone();
        for (is, was) in all(answered).iter().zip(all(&shared)) {
            for (what, value) in was.as_object().unwrap() {
                assert_eq!(&is[what], value, "{}: {what}", was["name"]);
            }
        }
        assert_eq!(*answered, shared, "run it with PLINTH_UPDATE_FIXTURES=1");
    }

    // --- How the lock and the mouse button are while they are on ---

    /// A state of being on, with `look`, as the page makes it.
    fn on_with(look: Look) -> EditFace {
        EditFace {
            value: "on".into(),
            label: None,
            label_language: None,
            tap: None,
            look,
        }
    }

    /// `button` with only `on` as what it is while it is on, or with nothing for `None`.
    fn put_on(button: &mut EditButton, on: Option<EditFace>) {
        button.shows = on.is_some();
        button.faces = on.into_iter().collect();
    }

    fn toned(tone: &str) -> Look {
        Look {
            tone: Some(tone.into()),
            ..Look::default()
        }
    }

    /// A look with only these colours of its own.
    fn coloured(all: &[(&str, &str)]) -> Look {
        let all = all.iter();
        Look {
            style: all
                .map(|(token, hex)| (token.to_string(), hex.to_string()))
                .collect(),
            ..Look::default()
        }
    }

    fn app(action: &str) -> Option<EditAction> {
        Some(EditAction::App(action.into()))
    }

    /// Drafts of [`TOGGLES`] as the page makes them, with what is answered to each.
    fn asked_of_toggles(opened: &Opened, bench: &Bench) -> serde_json::Value {
        let cases: [Case<'_>; 16] = [
            ("as it is", &|_| {}),
            ("a picture when it is on", &|draft| {
                put_on(
                    button(draft, "lock"),
                    Some(on_with(Look {
                        image: Some(Picture::New(7)),
                        ..Look::default()
                    })),
                );
            }),
            ("a tone and a colour when it is on, on a page", &|draft| {
                let mut look = toned("info");
                look.style = BTreeMap::from([(TEXT.into(), "#101010".into())]);
                put_on(button(draft, "page_lock"), Some(on_with(look)));
            }),
            (
                "an icon when it is on, and the rest of the button",
                &|draft| {
                    let look = Look {
                        icon: Some(Picture::Named("lucide:lock".into())),
                        ..Look::default()
                    };
                    put_on(button(draft, "page_lock"), Some(on_with(look)));
                },
            ),
            ("no name when it is on", &|draft| {
                let mut on = on_with(Look::default());
                on.label = Some(String::new());
                put_on(button(draft, "lock"), Some(on));
            }),
            ("the last thing it had goes", &|draft| {
                put_on(button(draft, "mouse"), None);
            }),
            ("one of the two it writes has nothing left", &|draft| {
                button(draft, "both").faces[1].look.icon = None;
            }),
            ("only a picture, the same one when it is on", &|draft| {
                let lock = button(draft, "lock");
                lock.look.icon = None;
                lock.look.image = Some(Picture::New(7));
                lock.look.hide_label = true;
            }),
            ("only a picture, and a border when it is on", &|draft| {
                let look = coloured(&[(BORDER, "#ffffff")]);
                let lock = button(draft, "lock");
                lock.look.icon = None;
                lock.look.image = Some(Picture::New(7));
                lock.look.hide_label = true;
                put_on(lock, Some(on_with(look)));
            }),
            ("a text that reads badly when it is on", &|draft| {
                // On what is behind it while it is off, it reads well.
                let look = coloured(&[(REST, "#30323c"), (TEXT, "#3a3d4f")]);
                put_on(button(draft, "lock"), Some(on_with(look)));
            }),
            ("the mouse in place of the lock", &|draft| {
                let mouse = button(draft, "mouse");
                mouse.tap = app("app.toggle_lock");
            }),
            ("a key in place of the mouse", &|draft| {
                let mouse = button(draft, "mouse");
                mouse.tap = key("k");
                put_on(mouse, None);
            }),
            ("a button that quits in place of one with both", &|draft| {
                let both = button(draft, "both");
                both.tap = app("app.quit");
                put_on(both, None);
            }),
            ("a new one with how it is on", &|draft| {
                let mut new = new_button("button_1", root_page("main"), 1, 1);
                new.tap = app("app.toggle_lock");
                put_on(&mut new, Some(on_with(toned("success"))));
                draft.buttons.push(new);
            }),
            ("a copy with another one", &|draft| {
                let mut copy = button(draft, "mouse").clone();
                copy.id = "button_1".into();
                copy.copy_of = Some("mouse".into());
                copy.cell.row = 2;
                copy.faces[0].look = toned("group-2");
                draft.buttons.push(copy);
            }),
            // The page does not offer it: what is wrong says that it is of the state.
            ("keys when it is on", &|draft| {
                let mut on = on_with(Look::default());
                on.tap = key("k");
                put_on(button(draft, "lock"), Some(on));
            }),
        ];
        answered(opened, bench, &cases)
    }

    /// `ui/src/editorToggles.test.ts` makes each draft as the window does, and the fake backend of the page
    /// answers the same to it.
    #[test]
    fn what_the_page_asks_of_the_lock_is_answered_as_it_reads_it() {
        let bench = Bench::new("asked-of-toggles", TOGGLES);
        let (_, opened) = bench.open();
        let answered = asked_of_toggles(&opened, &bench);
        for one in answered["asked"].as_array().unwrap() {
            let is_wrong = one["name"] == "keys when it is on";
            assert_eq!(one["written"].is_null(), is_wrong, "{}", one["problem"]);
        }
        shared_with_the_page("editor-toggles.json", &answered);
    }

    #[test]
    fn the_on_state_is_saved_and_undone() {
        for yaml in [DRESSED.to_string(), DRESSED.replace('\n', "\r\n")] {
            let bench = dressed("on-undo", "user");
            std::fs::write(bench.root.join("user/dressed/template.yaml"), &yaml).unwrap();
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let changed = of(&first, |draft| {
                let mut on = on_with(Look {
                    image: Some(Picture::File("img/sword.svg".into())),
                    style: BTreeMap::from([(BORDER.into(), "#ffb040".into())]),
                    ..toned("warning")
                });
                on.label = Some("Locked".into());
                put_on(button(draft, "lock"), Some(on));
            });
            desk.save(&changed).unwrap();
            let after = desk.text();
            // Only its lines are others, and the panel has it.
            let kept = yaml
                .split("      action: \"app.toggle_lock\"")
                .next()
                .unwrap();
            assert!(after.starts_with(kept), "{after}");
            assert!(after.ends_with(yaml.split("    - id: chat").last().unwrap()));
            let lock = said(&after)["sidebar"]["components"][0].clone();
            assert_eq!(
                lock["show"],
                serde_json::json!({ "source": "self.toggle", "states": [{
                    "value": "on", "label": "Locked", "tone": "warning",
                    "style": { BORDER: "#ffb040" }, "image": "img/sword.svg",
                }] })
            );
            let on_panel = || {
                let mut panel = bench.panel.lock().unwrap();
                let key = panel.render().view.key;
                let mut turn = || {
                    let tap = plinth_domain::Gesture::Tap;
                    panel.press("lock", &key, false, tap).unwrap();
                    let view = panel.render();
                    let lock = view.sidebar.into_iter().find(|one| one.id == "lock");
                    lock.unwrap()
                };
                let on = turn();
                let off = turn();
                (on.label, on.image_id.is_some(), off.image_id.is_some())
            };
            assert_eq!(on_panel(), (Some("Locked".into()), true, false));
            assert_eq!(desk.moment().1, changed.1, "it is opened as it was left");
            for _ in 0..2 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), yaml);
                assert_eq!(on_panel(), (Some("Lock".into()), false, false));
                desk.save(&changed).unwrap();
                assert_eq!(desk.text(), after);
            }
            // Taken away by hand, and not undone, it is the same text too.
            let now = desk.moment();
            desk.save(&of(&now, |draft| put_on(button(draft, "lock"), None)))
                .unwrap();
            assert_eq!(desk.text(), yaml);
        }
    }

    /// Every lock and every mouse button of every template: with how it is on, without it, and made another
    /// button, which takes it away. Undone, each file is as it was.
    #[test]
    fn the_on_state_of_every_template_is_undone_to_the_same_text() {
        let languages = EditLanguages::default();
        let situation = Situation {
            on_panel: None,
            size: PANEL_SIZE,
            locked: false,
        };
        let mut done = 0;
        for (path, package) in every_template() {
            let name = path.display();
            let opened_as = |yaml: String| {
                let package = TemplatePackage {
                    yaml,
                    assets: package.assets.clone(),
                };
                let read = open(&package, &languages).unwrap();
                if read.read_only.is_some() {
                    return None;
                }
                let loaded = load(&package).unwrap();
                Some(Opened {
                    key: Some("mine.yaml".into()),
                    base: read.revision.clone(),
                    revision: read.revision,
                    assets: package.assets,
                    languages: languages.clone(),
                    template: read.template,
                    theme: loaded.theme().clone(),
                    panel_image: loaded.panel_background().is_some(),
                })
            };
            for yaml in [
                package.yaml.replace("\r\n", "\n"),
                package.yaml.replace("\r\n", "\n").replace('\n', "\r\n"),
            ] {
                let Some(opened) = opened_as(yaml.clone()) else {
                    continue;
                };
                let turns = |one: &&EditButton| {
                    let taps = ["app.toggle_lock", "app.toggle_mouse_guard"];
                    one.faces.is_empty()
                        && matches!(&one.tap, Some(EditAction::App(tap)) if taps.contains(&tap.as_str()))
                };
                let buttons = &opened.template.buttons;
                let ids: Vec<String> = buttons
                    .iter()
                    .filter(turns)
                    .map(|one| one.id.clone())
                    .collect();
                for id in &ids {
                    let mut draft = opened.template.clone();
                    let mut on = on_with(toned("warning"));
                    on.label = Some("On: #1".into());
                    on.look.icon = Some(Picture::Named("lucide:lock".into()));
                    put_on(button(&mut draft, id), Some(on));
                    let written = check(&opened, &draft, &situation)
                        .unwrap_or_else(|why| panic!("{name}: `{id}`: {why}"))
                        .package
                        .yaml;
                    let with_it = opened_as(written).unwrap();
                    // Without it, by hand.
                    let mut without = with_it.template.clone();
                    put_on(button(&mut without, id), None);
                    let back = check(&with_it, &without, &situation).unwrap();
                    assert!(back.package.yaml == yaml, "{name}: `{id}` is another text");
                    // Made another button at once, it goes with what it was.
                    let mut other = with_it.template.clone();
                    button(&mut other, id).tap = app("app.home");
                    put_on(button(&mut other, id), None);
                    let other = check(&with_it, &other, &situation).unwrap().package.yaml;
                    assert!(!other.contains("On: #1"), "{name}: `{id}`");
                    let mut plain = opened.template.clone();
                    button(&mut plain, id).tap = app("app.home");
                    let plain = check(&opened, &plain, &situation).unwrap().package.yaml;
                    assert!(other == plain, "{name}: `{id}` made another button");
                    done += 1;
                }
            }
        }
        assert!(done > 60, "only {done}");
    }

    #[test]
    fn a_new_lock_is_saved_with_its_on_state() {
        let bench = dressed("on-new", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let mut new = new_button("button_1", Place::Sidebar, 2, 0);
        new.tap = app("app.toggle_mouse_guard");
        let mut on = on_with(toned("warning"));
        on.look.image = Some(Picture::File("img/sword.svg".into()));
        put_on(&mut new, Some(on));
        let added = of(&first, |draft| draft.buttons.push(new.clone()));
        desk.save(&added).unwrap();
        let written = said(&desk.text())["sidebar"]["components"][2].clone();
        assert_eq!(
            written["show"],
            serde_json::json!({ "source": "self.toggle", "states": [
                { "value": "on", "tone": "warning", "image": "img/sword.svg" },
            ] })
        );
        assert_eq!(*button(&mut desk.moment().1, "button_1"), new);
        // The mouse is kept off, so it is seen on.
        let panel = bench.panel.lock().unwrap().render();
        let sent = panel.sidebar.iter().find(|one| one.id == "button_1");
        assert!(sent.unwrap().image_id.is_some());
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), DRESSED);
    }

    /// What the page never asks is told, and not written as something else.
    #[test]
    fn no_other_state_of_the_lock_is_written() {
        let bench = Bench::new("on-lost", TOGGLES);
        let (_, opened) = bench.open();
        let state = |value: &str| EditFace {
            value: value.into(),
            ..on_with(toned("info"))
        };
        let refused = |id: &str, faces: Vec<EditFace>| {
            let mut draft = opened.template.clone();
            let one = button(&mut draft, id);
            (one.shows, one.faces) = (!faces.is_empty(), faces);
            let why = judge(&bench, &opened, &draft, false);
            assert_eq!(why, Err(EditError::NotWhatWasAsked), "{id}");
        };
        refused("lock", vec![state("off")]);
        refused("lock", vec![state("on"), state("off")]);
        refused("lock", vec![state("above 80")]);
        refused("mouse", vec![state("on"), state("on")]);
        refused("both", vec![state("on")]);
        // One that sends a key has none either: it would begin to count its taps.
        refused("map", vec![state("on")]);

        // One with keys of its own is refused by the format, and it says that it is of that state.
        let mut draft = opened.template.clone();
        let mut on = on_with(Look::default());
        on.tap = key("k");
        put_on(button(&mut draft, "lock"), Some(on));
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let error = check(&opened, &draft, &situation).unwrap_err();
        let problem = problem_of(&error, "mine", UiLanguage::Spanish);
        assert_eq!(problem.button.as_deref(), Some("lock"));
        assert_eq!((problem.reason, problem.face), ("template", Some(0)));
        let its =
            "`lock` tiene un estado con su propio toque, y el suyo es siempre el mismo (estado 1)";
        assert!(problem.message.contains(its), "{}", problem.message);
    }

    /// Until something is put on it, on has the colours the theme gives to what is on, whatever those of the
    /// button; and once it is, the rest is as while it is off.
    #[test]
    fn on_without_anything_has_the_colours_of_the_theme() {
        let bench = Bench::new("looks-on", TOGGLES);
        let (_, opened) = bench.open();
        let theme = serde_json::to_value(by_name(theme_vars(&opened.theme))).unwrap();
        let looks = |draft: &EditTemplate| looks_of(&opened.theme, false, draft).unwrap();
        let of_the_theme = painted_as_toggled(&theme, &serde_json::json!({}));
        let now = looks(&opened.template);
        assert_eq!(painted_on(&look(&now, "lock", Some(0)).vars), of_the_theme);
        assert_eq!(look(&now, "lock", Some(0)).failures, []);
        // The border has no other one for what is on, and nor has the shadow: those of its own are painted
        // then too, as they always were.
        let mut bordered = of_the_theme.clone();
        bordered.insert(var(BORDER), "#8899aa".into());
        assert_eq!(painted_on(&look(&now, "page_lock", Some(0)).vars), bordered);
        // One more for each of the two, and none for the others.
        let faces = |id: &str| -> Vec<Option<usize>> {
            let of_it = now.buttons.iter().filter(|one| one.button == id);
            of_it.map(|one| one.face).collect()
        };
        assert_eq!(faces("lock"), [None, Some(0)]);
        assert_eq!(faces("page_lock"), [None, Some(0)]);
        assert_eq!(faces("mouse"), [None, Some(0)]);
        assert_eq!(faces("both"), [None, Some(0), Some(1)]);
        assert_eq!(faces("map"), [None]);

        // With an icon, its colours are those of the button.
        let mut draft = opened.template.clone();
        let icon = Look {
            icon: Some(Picture::Named("lucide:lock".into())),
            ..Look::default()
        };
        put_on(button(&mut draft, "page_lock"), Some(on_with(icon)));
        let now = looks(&draft);
        let (off, on) = (
            look(&now, "page_lock", None),
            look(&now, "page_lock", Some(0)),
        );
        assert_eq!(painted_on(&on.vars), painted_on(&off.vars));
        assert_eq!(on.vars[&var(BORDER)], "#8899aa");
        assert_eq!(on.vars[&var(REST)], now.tones["danger"][&var(REST)]);
        // What the button does not have is still the theme's for what is on.
        let mut draft = opened.template.clone();
        let border = coloured(&[(BORDER, "#ffffff")]);
        put_on(button(&mut draft, "lock"), Some(on_with(border)));
        let now = looks(&draft);
        let on = painted_on(&look(&now, "lock", Some(0)).vars);
        let mut wanted = of_the_theme.clone();
        wanted.insert(var(BORDER), "#ffffff".into());
        assert_eq!(on, wanted);

        // One written by hand that shows itself in no state is what the panel paints: its own colours.
        let mut draft = opened.template.clone();
        button(&mut draft, "page_lock").shows = true;
        let now = looks(&draft);
        assert_eq!(
            painted_on(&look(&now, "page_lock", Some(0)).vars),
            painted_on(&look(&now, "page_lock", None).vars)
        );
    }

    /// What of it reads badly is measured with the colours it has while it is on, as the settings measure it.
    #[test]
    fn what_reads_badly_while_it_is_on_is_told_of_that_state() {
        const TEXT_ON: &str = "color.button.text.toggled";
        const REST_ON: &str = "color.button.background.toggled";
        let bench = Bench::new("looks-on-badly", TOGGLES);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        // It reads well while it is off, and it is light over what is light while it is on.
        let light = coloured(&[(TEXT, "#e6e8f0")]);
        put_on(button(&mut draft, "lock"), Some(on_with(light)));
        let looks = looks_of(&opened.theme, false, &draft).unwrap();
        assert_eq!(told_of(&looks, "lock"), []);
        let on = &look(&looks, "lock", Some(0)).failures;
        let pairs: Vec<_> = on
            .iter()
            .map(|one| (one.foreground.as_str(), one.background.as_str()))
            .collect();
        assert_eq!(
            pairs,
            [(TEXT_ON, REST_ON), ("color.button.icon.toggled", REST_ON)]
        );
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let checked = check(&opened, &draft, &situation).unwrap();
        let in_settings = contrast_failures(&load(&checked.package).unwrap());
        for failure in on {
            let same = |one: &&ContrastFailure| {
                ContrastFailureDto {
                    component: None,
                    ..(*one).into()
                } == *failure
            };
            assert!(in_settings.iter().any(|one| same(&one)), "{failure:?}");
        }
    }

    #[test]
    fn it_is_told_when_on_will_not_be_noticed() {
        let bench = Bench::new("looks-same", TOGGLES);
        let (_, opened) = bench.open();
        let same = |change: &dyn Fn(&mut EditButton)| {
            let mut draft = opened.template.clone();
            let lock = button(&mut draft, "lock");
            lock.look = Look {
                image: Some(Picture::New(7)),
                hide_label: true,
                ..Look::default()
            };
            change(lock);
            let looks = looks_of(&opened.theme, false, &draft).unwrap();
            let on = look(&looks, "lock", Some(0)).same_when_on;
            // It is only said of on.
            let others = looks.buttons.iter();
            let mut others =
                others.filter(|one| (one.button.as_str(), one.face) != ("lock", Some(0)));
            assert!(others.all(|one| !one.same_when_on));
            on
        };
        let styled = |token: &str, hex: &str| {
            let look = coloured(&[(token, hex)]);
            Some(on_with(look))
        };
        assert!(same(&|_| {}));
        // What it has of its own is not seen on it either.
        assert!(same(&|lock| put_on(lock, styled(TEXT, "#ffffff"))));
        assert!(same(&|lock| put_on(lock, styled(REST, "#ffffff"))));
        assert!(!same(&|lock| put_on(lock, styled(BORDER, "#ffffff"))));
        assert!(!same(&|lock| {
            let other = Look {
                image: Some(Picture::New(8)),
                ..Look::default()
            };
            put_on(lock, Some(on_with(other)));
        }));
        // Its name is seen, in the colour of what is on; and so is an icon of Plinth.
        assert!(!same(&|lock| lock.look.hide_label = false));
        assert!(!same(&|lock| {
            lock.look.icon = Some(Picture::Named("lucide:lock".into()));
        }));
        // Without an image nothing is said: its background is another one.
        assert!(!same(&|lock| lock.look.image = None));
        // Written the other way round, it is said of the button itself.
        let mut draft = opened.template.clone();
        let both = button(&mut draft, "both");
        both.look = Look {
            image: Some(Picture::New(7)),
            hide_label: true,
            ..Look::default()
        };
        both.faces[0] = on_with(Look::default());
        both.faces[1].look = Look::default();
        let looks = looks_of(&opened.theme, false, &draft).unwrap();
        assert!(look(&looks, "both", Some(0)).same_when_on);
        assert!(!look(&looks, "both", Some(1)).same_when_on);
        both_only_off(&mut draft);
        let looks = looks_of(&opened.theme, false, &draft).unwrap();
        assert!(look(&looks, "both", None).same_when_on);
        assert!(!look(&looks, "both", Some(0)).same_when_on);
        // The page reads it by this name.
        let sent = serde_json::to_value(look(&looks, "both", None)).unwrap();
        assert_eq!(sent["sameWhenOn"], true);
    }

    /// `both` with only how it is off.
    fn both_only_off(draft: &mut EditTemplate) {
        button(draft, "both").faces.remove(0);
    }

    /// One that counts its taps can be the lock, keep its states there and count again: each step is one the
    /// file can have. What would leave it with states it cannot have is refused, and never written otherwise.
    #[test]
    fn one_that_counts_its_taps_is_the_lock_and_back() {
        let counts = TOGGLES.replace(
            "        keys: \"m\"\n",
            "        keys: \"m\"\n        show: { source: self.toggle, states: [{ value: on, label: \"Lit\" }] }\n",
        );
        assert_ne!(counts, TOGGLES);
        let bench = Bench::new("on-counts", &counts);
        let (_, opened) = bench.open();
        let of = |change: &dyn Fn(&mut EditButton)| {
            let mut draft = opened.template.clone();
            change(button(&mut draft, "map"));
            judge(&bench, &opened, &draft, false)
        };
        let lock = |map: &mut EditButton| map.tap = app("app.toggle_lock");
        assert_eq!(of(&lock), Ok(()));
        // With something else in it, or with nothing left.
        assert_eq!(
            of(&|map| {
                lock(map);
                map.faces[0].look = toned("warning");
            }),
            Ok(())
        );
        assert_eq!(
            of(&|map| {
                lock(map);
                map.faces[0].label = None;
            }),
            Ok(())
        );
        assert_eq!(of(&|map| map.tap = key("k")), Ok(()));
        // The page gives its states back: without them it would not be what is written.
        let gone = of(&|map| {
            map.tap = key("k");
            put_on(map, None);
        });
        assert_eq!(gone, Err(EditError::NotWhatWasAsked));
    }
}
