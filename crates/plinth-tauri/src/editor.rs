//! The section of Plinth settings that changes what the buttons do. The page
//! keeps the draft; here the template is opened, the draft judged, by loading
//! what would be written, and written once it is saved.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::theme_css::{button_vars, css_value, css_variable, theme_vars};
use plinth_application::{
    changes, parts_of, seem_the_same, takes_part, tells, AppFollow, ApplicationsStore, Association,
    Cell, Change, Clock, ConfigStore, EditAction, EditApart, EditButton, EditError, EditFace,
    EditFolder, EditGesture, EditLooks, EditPage, EditPart, EditStep, EditTemplate, EditTheme,
    EditWidget, GameKeybindProvider, InputSender, KeyLabels, Launchers, Look, LookColours, OnPanel,
    PartCard, PartKind, Picture, PictureProblem, Place, ReadProblem, Said, Seen, Setting,
    SettingKind, Shape, StoreError, TemplateError, ThemeVar, WidgetRead, Widgets,
};
use plinth_domain::theme::{ThemeName, Tone};
use plinth_domain::{
    button_failures, key_capacity_with, needs_the_ground, sidebar_capacity_with, Action,
    AfterPress, AppAction, ComponentId, DeckId, Ground, ImageAsset, ImageKind, ImageOrigin,
    ImagePath, ImageRef, ImageUse, InvalidCode, LanguageTag, Location, MemoryUnit, NamedIcon,
    NamedPart, PanelSize, ParamValue, PartValue, Template, TemplateTitle, Theme, ThemeOverrides,
    TokenPath, TokenValue, Values, WidgetName, Word, STYLE_TOKENS,
};
use plinth_infra::icon_library;
use plinth_infra::image_import::{picked, resolve, NewPicture, Resolved};
use plinth_infra::key_labels::labels_of;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{
    widget_path, NotWritten, TemplateAssets, TemplateDir, TemplatePackage, Texts,
};
use plinth_infra::template_edit::{edited, edited_texts, open, retitled, Revision};
use plinth_infra::template_fs::{
    own_values, style_of, themes, widget_changes, FsTemplateSource, Loaded, WidgetChanges,
};
use plinth_infra::template_head::head_of;
use plinth_infra::template_text::EditLanguages;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// The widgets of the small panel.
mod small;

pub use small::WidgetKeyDto;
use small::{changes_in, in_small, InSmall};

use crate::applications::catch_up_apart;
use crate::commands::{AppPanel, ContrastFailureDto, PANEL_CHANGED_EVENT, SETTINGS_CHANGED_EVENT};
use crate::data_uri;
use crate::displays::in_turn;
use crate::import::pick_picture_file;
use crate::panel::{unlocking, Panel, WidgetDto, DESKTOP_FALLBACK_TEMPLATE, PANEL_SIZE};
use crate::panels::{is_same_choice, Changed, KeptDevices, Panels};
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{label_of, parse_template_key, Refusal, TemplateFolders, TemplateSource};
use crate::tray::{choose_template, open_settings_window, rebuild_templates_menu};
use crate::window::SETTINGS_WINDOW_LABEL;

/// Sent to the settings when something would lose what is not saved, with what
/// comes after ([`AfterClose`]): the page asks first.
pub const CLOSE_ASKED_EVENT: &str = "settings-close-asked";

/// The side of a key where the most of them fit.
const SMALLEST_KEY: u16 = 64;

/// How many templates stay open: the page asks for one at a time, and one it
/// has just left may still be saved.
const KEPT: usize = 4;

/// How many bytes of the texts a template had before are kept, with those of its widgets, to undo what was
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

/// A gesture of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EditGestureDto {
    Tap,
    LongPress,
    DoubleTap,
}

/// What a gesture does in another language than the one it was opened in; its
/// `language` is `None` for what the button does on its own, beside its others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditApartDto {
    pub gesture: EditGestureDto,
    pub language: Option<String>,
    /// Whether it is what is shown, being nothing in the language of the user.
    pub shown: bool,
    pub action: EditActionDto,
}

/// What a folder does once a button of its pages has sent its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AfterPressDto {
    Close,
    Home,
    Stay,
}

/// Whether the panel shows a button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OnPanelDto {
    Shown,
    NoLauncher { name: String },
    LeadsNowhere,
}

/// What of the computer a button shows as a text: `"cpu"` or `"memory"`, in `"percent"` or `"gb"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadsDto {
    pub measure: String,
    pub unit: String,
    /// Whether it is read at a pace of its own, which a widget has not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_pace: bool,
}

/// The widget of a button, as its template writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditWidgetDto {
    pub name: String,
    pub look: Option<String>,
    pub params: BTreeMap<String, EditParamDto>,
    pub hide_value: bool,
}

/// A value of a setting of a widget, by how it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EditParamDto {
    Flag(bool),
    Number(i32),
    Choice(String),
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
    /// What of the computer it shows as a text; nothing is sent without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads: Option<ReadsDto>,
    /// The widget it has; nothing is sent without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<EditWidgetDto>,
    pub look: LookDto,
    pub copy_of: Option<String>,
    pub keys_language: Option<String>,
    pub changes_every_language: bool,
    /// What its gestures do in the other languages; nothing is sent without them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<EditApartDto>,
    pub on_panel: OnPanelDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPageDto {
    pub place: PlaceDto,
    pub name: Option<String>,
    pub name_language: Option<String>,
    pub rows: u16,
    pub cols: u16,
    pub min_rows: u16,
    pub min_cols: u16,
    pub background: Option<PictureDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditFolderDto {
    pub id: String,
    pub name: Option<String>,
    pub name_language: Option<String>,
    pub after_press: AfterPressDto,
    pub parent: Option<String>,
}

/// The theme of a template, and how many values of its own it has over it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditThemeDto {
    pub base: Option<String>,
    pub own: usize,
}

/// A template as the page edits it, and as it gives it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditTemplateDto {
    pub pages: Vec<EditPageDto>,
    pub folders: Vec<EditFolderDto>,
    pub buttons: Vec<EditButtonDto>,
    pub theme: EditThemeDto,
    pub background: Option<PictureDto>,
    pub panel_background: Option<PictureDto>,
    pub long_press_ms: u32,
    pub double_tap_ms: u32,
    /// What it changes of the looks of each widget, by its name; nothing is sent without any.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "read_looks"
    )]
    pub widget_looks: BTreeMap<String, EditLooksDto>,
}

/// What the page sends of the looks of each widget. One called as none can be would be lost in silence: it
/// is refused.
fn read_looks<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<BTreeMap<String, EditLooksDto>, D::Error> {
    let all = BTreeMap::<String, EditLooksDto>::deserialize(from)?;
    let widgets = all.keys().filter(|name| WidgetName::new(name).is_none());
    let looks = all.values().flatten();
    let words = looks.flat_map(|(look, parts)| std::iter::once(look).chain(parts.keys()));
    let mut wrong = widgets.chain(words.filter(|name| Word::new(name).is_none()));
    match wrong.next().cloned() {
        Some(name) => Err(serde::de::Error::custom(name)),
        None => Ok(all),
    }
}

/// What a template writes for a part of a look of a widget: see [`EditPart`](plinth_application::EditPart).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditPartDto {
    Colour { colour: String },
    Image { image: PictureDto },
    Time { ms: u32 },
}

/// The parts of each look of a widget, by the name of the look.
pub type EditLooksDto = BTreeMap<String, BTreeMap<String, EditPartDto>>;

impl From<EditPart> for EditPartDto {
    fn from(part: EditPart) -> Self {
        match part {
            EditPart::Colour(colour) => Self::Colour { colour },
            EditPart::Image(image) => Self::Image {
                image: image.into(),
            },
            EditPart::Time(ms) => Self::Time { ms },
        }
    }
}

impl From<EditPartDto> for EditPart {
    fn from(part: EditPartDto) -> Self {
        match part {
            EditPartDto::Colour { colour } => Self::Colour(colour),
            EditPartDto::Image { image } => Self::Image(image.into()),
            EditPartDto::Time { ms } => Self::Time(ms),
        }
    }
}

fn looks_sent(looks: BTreeMap<WidgetName, EditLooks>) -> BTreeMap<String, EditLooksDto> {
    let parts = |parts: BTreeMap<Word, EditPart>| {
        let parts = parts.into_iter();
        parts.map(|(part, value)| (part.as_str().to_string(), value.into()))
    };
    let all = looks.into_iter().map(|(name, looks)| {
        let looks = looks.into_iter();
        let looks = looks.map(|(look, its)| (look.as_str().to_string(), parts(its).collect()));
        (name.as_str().to_string(), looks.collect())
    });
    all.collect()
}

/// `looks` as they came, whose names [`read_looks`] looked at.
fn looks_got(looks: BTreeMap<String, EditLooksDto>) -> BTreeMap<WidgetName, EditLooks> {
    let parts = |parts: BTreeMap<String, EditPartDto>| {
        let parts = parts.into_iter();
        parts.filter_map(|(part, value)| Some((Word::new(&part)?, value.into())))
    };
    let all = looks.into_iter().filter_map(|(name, looks)| {
        let looks = looks.into_iter();
        let looks = looks.filter_map(|(look, its)| Some((Word::new(&look)?, parts(its).collect())));
        Some((WidgetName::new(&name)?, looks.collect()))
    });
    all.collect()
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

impl From<AfterPress> for AfterPressDto {
    fn from(after: AfterPress) -> Self {
        match after {
            AfterPress::Close => Self::Close,
            AfterPress::Home => Self::Home,
            AfterPress::Stay => Self::Stay,
        }
    }
}

impl From<AfterPressDto> for AfterPress {
    fn from(after: AfterPressDto) -> Self {
        match after {
            AfterPressDto::Close => Self::Close,
            AfterPressDto::Home => Self::Home,
            AfterPressDto::Stay => Self::Stay,
        }
    }
}

impl From<EditApart> for EditApartDto {
    fn from(apart: EditApart) -> Self {
        Self {
            gesture: match apart.gesture {
                EditGesture::Tap => EditGestureDto::Tap,
                EditGesture::LongPress => EditGestureDto::LongPress,
                EditGesture::DoubleTap => EditGestureDto::DoubleTap,
            },
            language: apart.language.map(|tag| tag.as_str().to_string()),
            shown: apart.shown,
            action: apart.action.into(),
        }
    }
}

impl From<EditApartDto> for EditApart {
    fn from(apart: EditApartDto) -> Self {
        Self {
            gesture: match apart.gesture {
                EditGestureDto::Tap => EditGesture::Tap,
                EditGestureDto::LongPress => EditGesture::LongPress,
                EditGestureDto::DoubleTap => EditGesture::DoubleTap,
            },
            language: apart.language.and_then(|tag| LanguageTag::parse(&tag).ok()),
            shown: apart.shown,
            action: apart.action.into(),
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

impl ReadsDto {
    fn new((measure, unit): (WidgetRead, MemoryUnit), own_pace: bool) -> Self {
        let measure = match measure {
            WidgetRead::Cpu => "cpu",
            WidgetRead::Memory => "memory",
        };
        let unit = match unit {
            MemoryUnit::Percent => "percent",
            MemoryUnit::Gb => "gb",
        };
        Self {
            measure: measure.to_string(),
            unit: unit.to_string(),
            own_pace,
        }
    }

    /// What it says, if it is something there is.
    fn read(&self) -> Option<(WidgetRead, MemoryUnit)> {
        let measure = match self.measure.as_str() {
            "cpu" => WidgetRead::Cpu,
            "memory" => WidgetRead::Memory,
            _ => return None,
        };
        let unit = match self.unit.as_str() {
            "percent" => MemoryUnit::Percent,
            "gb" => MemoryUnit::Gb,
            _ => return None,
        };
        Some((measure, unit))
    }
}

impl From<EditWidget> for EditWidgetDto {
    fn from(widget: EditWidget) -> Self {
        let params = widget.params.into_iter().map(|(id, value)| {
            let value = match value {
                ParamValue::Number(number) => EditParamDto::Number(number),
                ParamValue::Flag(flag) => EditParamDto::Flag(flag),
                ParamValue::Choice(word) => EditParamDto::Choice(word.as_str().to_string()),
            };
            (id.as_str().to_string(), value)
        });
        Self {
            name: widget.name.as_str().to_string(),
            look: widget.look.map(|look| look.as_str().to_string()),
            params: params.collect(),
            hide_value: widget.hide_value,
        }
    }
}

impl EditWidgetDto {
    /// The widget it says, whole or not at all: none of it is lost in silence.
    fn read(self) -> Option<EditWidget> {
        let param = |value| {
            Some(match value {
                EditParamDto::Number(number) => ParamValue::Number(number),
                EditParamDto::Flag(flag) => ParamValue::Flag(flag),
                EditParamDto::Choice(word) => ParamValue::Choice(Word::new(&word)?),
            })
        };
        let look = match self.look {
            Some(look) => Some(Word::new(&look)?),
            None => None,
        };
        let params = self.params.into_iter();
        Some(EditWidget {
            name: WidgetName::new(&self.name)?,
            look,
            params: params
                .map(|(id, value)| Some((Word::new(&id)?, param(value)?)))
                .collect::<Option<_>>()?,
            hide_value: self.hide_value,
        })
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
            reads: button
                .reads
                .map(|reads| ReadsDto::new(reads, button.own_pace)),
            widget: button.widget.map(Into::into),
            look: button.look.into(),
            copy_of: button.copy_of,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            apart: each(button.apart),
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
            own_pace: button.reads.as_ref().is_some_and(|reads| reads.own_pace),
            reads: button.reads.as_ref().and_then(ReadsDto::read),
            widget: button.widget.and_then(EditWidgetDto::read),
            look: button.look.into(),
            copy_of: button.copy_of,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            apart: each(button.apart),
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
                    name_language: page.name_language.map(|tag| tag.as_str().to_string()),
                    rows: page.rows,
                    cols: page.cols,
                    min_rows: page.min_rows,
                    min_cols: page.min_cols,
                    background: page.background.map(Into::into),
                })
                .collect(),
            folders: template
                .folders
                .into_iter()
                .map(|folder| EditFolderDto {
                    id: folder.id,
                    name: folder.name,
                    name_language: folder.name_language.map(|tag| tag.as_str().to_string()),
                    after_press: folder.after_press.into(),
                    parent: folder.parent,
                })
                .collect(),
            buttons: each(template.buttons),
            theme: EditThemeDto {
                base: template.theme.base,
                own: template.theme.own,
            },
            background: template.background.map(Into::into),
            panel_background: template.panel_background.map(Into::into),
            long_press_ms: template.long_press_ms,
            double_tap_ms: template.double_tap_ms,
            widget_looks: looks_sent(template.widget_looks),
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
                    name_language: page
                        .name_language
                        .and_then(|tag| LanguageTag::parse(&tag).ok()),
                    rows: page.rows,
                    cols: page.cols,
                    min_rows: page.min_rows,
                    min_cols: page.min_cols,
                    background: page.background.map(Into::into),
                })
                .collect(),
            folders: template
                .folders
                .into_iter()
                .map(|folder| EditFolder {
                    id: folder.id,
                    name: folder.name,
                    name_language: folder
                        .name_language
                        .and_then(|tag| LanguageTag::parse(&tag).ok()),
                    after_press: folder.after_press.into(),
                    parent: folder.parent,
                })
                .collect(),
            buttons: each(template.buttons),
            theme: EditTheme {
                base: template.theme.base,
                own: template.theme.own,
            },
            background: template.background.map(Into::into),
            panel_background: template.panel_background.map(Into::into),
            long_press_ms: template.long_press_ms,
            double_tap_ms: template.double_tap_ms,
            widget_looks: looks_got(template.widget_looks),
        }
    }
}

/// An image of a button, small: `mask` says it is one Plinth brings, drawn in
/// the colour of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditorImageDto {
    pub uri: String,
    pub mask: bool,
    /// Whether it moves: then there may be a copy of it that stands still and a slowed
    /// one, which the page asks for only to draw them ([`still_pictures`],
    /// [`slowed_pictures`]). They take a while to make and are heavy.
    #[serde(skip_serializing_if = "is_false")]
    pub moves: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// A theme of Plinth, with some of its colours and sizes, by the custom properties of the
/// panel, to draw a sample of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeSampleDto {
    pub name: String,
    pub vars: BTreeMap<String, String>,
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
    /// The themes it can go on, in the order of the catalog.
    pub themes: Vec<ThemeSampleDto>,
    /// What a button can open, in the order of the list.
    pub launchers: Vec<LauncherDto>,
    /// The widgets there are, in the language of Plinth.
    pub widgets: Vec<WidgetCardDto>,
    /// Why it can only be looked at, if so.
    pub read_only: Option<ReasonDto>,
}

/// A widget, as the page offers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetCardDto {
    pub id: String,
    pub name: String,
    /// Whether the user has it on.
    pub on: bool,
    /// Why what the template changes of it can only be changed by hand, in its `widget.yaml`: it cannot
    /// be read, or not changed without losing something. Nothing is sent without one.
    #[serde(rename = "byHand", skip_serializing_if = "Option::is_none")]
    pub by_hand: Option<ReasonDto>,
    /// What is chosen of it among some options.
    pub params: Vec<WidgetParamDto>,
    pub looks: Vec<WidgetLookDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetParamDto {
    pub id: String,
    pub label: String,
    pub of: Vec<WidgetOptionDto>,
    pub default: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetOptionDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetLookDto {
    pub id: String,
    pub label: String,
    /// `"square"` or `"wide"`.
    pub shape: &'static str,
    /// Its drawing, as SVG.
    pub drawing: String,
    pub parts: Vec<WidgetPartDto>,
}

/// A part of a look a template can change; a time says from what to what, in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WidgetPartDto {
    pub id: String,
    pub label: String,
    /// `"colour"`, `"image"` or `"time"`.
    pub kind: &'static str,
    /// Whether it is of the key, and not of the drawing: it is only said of those.
    #[serde(rename = "onKey", skip_serializing_if = "is_false")]
    pub on_key: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<u32>,
}

/// The widgets there are, as the page offers them, in `language`. A setting that is not
/// chosen among some options has no place in its card. `by_hand` says why what the template
/// changes of one can only be changed in its file.
fn widget_cards(
    widgets: &dyn Widgets,
    off: &BTreeSet<WidgetName>,
    language: UiLanguage,
    by_hand: impl Fn(&WidgetName) -> Option<ReasonDto>,
) -> Vec<WidgetCardDto> {
    let language = language.language();
    let said = |of: &Said| -> String {
        let text = of
            .get(&language)
            .or_else(|| of.get(&LanguageTag::english()));
        text.cloned().unwrap_or_default()
    };
    let param = |setting: &Setting| {
        let SettingKind::Choice { of, default } = &setting.kind else {
            return None;
        };
        let option = |(id, label): &(Word, Said)| WidgetOptionDto {
            id: id.as_str().to_string(),
            label: said(label),
        };
        Some(WidgetParamDto {
            id: setting.id.as_str().to_string(),
            label: said(&setting.label),
            of: of.iter().map(option).collect(),
            default: default.as_str().to_string(),
        })
    };
    let part = |part: &PartCard| {
        let (kind, times) = match part.kind {
            PartKind::Colour { .. } => ("colour", None),
            PartKind::Image => ("image", None),
            PartKind::Time {
                min_ms,
                max_ms,
                default_ms,
            } => ("time", Some((min_ms, max_ms, default_ms))),
        };
        WidgetPartDto {
            id: part.id.as_str().to_string(),
            label: said(&part.label),
            kind,
            on_key: part.on_key,
            min: times.map(|(min, ..)| min),
            max: times.map(|(_, max, _)| max),
            default: times.map(|(.., default)| default),
        }
    };
    let cards = widgets.cards().into_iter();
    cards
        .map(|card| {
            let name = &card.name;
            let looks = card.looks.iter().filter_map(|look| {
                Some(WidgetLookDto {
                    id: look.id.as_str().to_string(),
                    label: said(&look.label),
                    shape: match look.shape {
                        Shape::Square => "square",
                        Shape::Wide => "wide",
                    },
                    drawing: widgets.look(name, &look.id)?.to_string(),
                    parts: look.parts.iter().map(part).collect(),
                })
            });
            WidgetCardDto {
                id: name.as_str().to_string(),
                name: said(&card.title),
                on: !off.contains(name),
                by_hand: by_hand(name),
                params: card.params.iter().filter_map(param).collect(),
                looks: looks.collect(),
            }
        })
        .collect()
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
    /// The page it is of.
    pub place: Option<PlaceDto>,
    /// The folder it is of, by its id.
    pub folder: Option<String>,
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
    /// The applications, or with none the devices, that go on with the one it is
    /// a copy of.
    pub still: Option<StillDto>,
    /// The file each new picture is now, by its number.
    pub pictures: BTreeMap<u64, String>,
    /// Why the file of a template that is a folder now is still there.
    pub left: Option<ReasonDto>,
    /// Why it could not be kept that a template that is a folder now is the one the
    /// user chose: its file is still there for it.
    pub unchosen: Option<ReasonDto>,
}

impl SavedDto {
    /// `saved`, told by the title it has now: the key it had may be of nothing.
    fn of(saved: NowOpen, folders: &TemplateFolders, language: UiLanguage) -> Self {
        let label = folders.title_of(Some(&saved.key), language);
        let say = |error: &EditError| {
            language.reason(&Failure::Edit {
                name: &label,
                error,
            })
        };
        Self {
            not_shown: saved.not_shown.as_ref().map(say),
            still: saved.still.map(|(applications, error)| StillDto {
                applications,
                reason: language.reason(&Failure::Store(&error)),
            }),
            revision: saved.number,
            key: saved.key,
            pictures: saved.pictures,
            // Everything else was saved: it is only told what the system says.
            left: saved.left.as_ref().map(|error| match error {
                EditError::System(why) => language.reason(&Failure::Technical(why)),
                error => say(error),
            }),
            unchosen: saved
                .unchosen
                .map(|error| language.reason(&Failure::Store(&error))),
            label,
        }
    }
}

/// Applications that go on with a template they should not have any more, one of
/// Plinth a copy was made of or one that was deleted, as people call them, and
/// why.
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
    /// Whether the file of a widget is the new one and the template is not: what there is saved is not what
    /// the draft was made of. It is only said then.
    #[serde(skip_serializing_if = "is_false")]
    pub half_saved: bool,
    /// The name of the folder the template would be, which the user has to accept.
    pub becomes_folder: Option<String>,
}

impl NotSavedDto {
    fn new(error: &EditError, reason: ReasonDto) -> Self {
        Self {
            reason,
            changed: matches!(error, EditError::Changed | EditError::WidgetChanged(_)),
            half_saved: matches!(error, EditError::HalfSaved { .. }),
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
    /// The values the text of `base` has over its theme.
    pub own: Vec<(String, TokenValue)>,
}

/// A text a template had, with the languages it was shown in and the values it has over its
/// theme, already read.
#[derive(Debug)]
struct Text {
    revision: Revision,
    languages: EditLanguages,
    own: Vec<(String, TokenValue)>,
}

type Before = Arc<Text>;

/// A template the page has open, by its number, and the texts it comes from,
/// the oldest first.
#[derive(Debug)]
struct Kept {
    number: u64,
    opened: Arc<Opened>,
    before: Vec<(u64, Before)>,
    /// What it changes of the widgets, once it has been asked for.
    changes: Option<Arc<WidgetChanges>>,
}

impl Kept {
    /// What comes before the one that follows it: its own text too, which is the one a draft of it is made
    /// of.
    fn and_itself(&self) -> Vec<(u64, Before)> {
        let Opened {
            base: revision,
            languages,
            own,
            ..
        } = &*self.opened;
        let mut before = self.before.clone();
        before.push((
            self.number,
            Arc::new(Text {
                revision: revision.clone(),
                languages: languages.clone(),
                own: own.clone(),
            }),
        ));
        let size = |all: &[(u64, Before)]| -> usize {
            all.iter()
                .map(|(_, text)| text.revision.texts().size())
                .sum()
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
        // What is beside its text may be another one now.
        kept.changes = None;
        all.push(kept);
        number
    }

    /// Keeps what was saved from the draft of the one of number `from`.
    /// With `title`, the one it was given as it was saved, what it was before has
    /// it too.
    fn saved(&self, from: u64, opened: Opened, title: Option<&str>) -> u64 {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        let from = all.iter().find(|kept| kept.number == from);
        let mut before = from.map(Kept::and_itself).unwrap_or_default();
        if let Some(title) = title {
            let title = Change::Title {
                text: title.to_string(),
                language: None,
            };
            change_each(&mut before, &[title]);
        }
        Self::push(last, all, opened, before)
    }

    /// The file of `key`, which had the text `from`, has `to` now, which is that
    /// with `changes`: a draft goes on from it, and what it was before has them too.
    /// One whose file is not `from` stays: what somebody else wrote has not been
    /// seen by the page, and still is not.
    pub fn rewritten(&self, key: &str, from: &Revision, to: &Revision, changes: &[Change]) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let of_it = |kept: &&mut Kept| {
            kept.opened.key.as_deref() == Some(key) && kept.opened.revision == *from
        };
        for kept in state.1.iter_mut().filter(of_it) {
            // After a save by half the draft is made of other widgets than those of the file, and still is.
            let base = Texts {
                template: to.text().to_string(),
                widgets: kept.opened.base.texts().widgets.clone(),
            };
            kept.opened = Arc::new(Opened {
                revision: to.clone().with_unread_of(&kept.opened.revision),
                base: Revision::of(base),
                ..(*kept.opened).clone()
            });
            change_each(&mut kept.before, changes);
        }
    }

    /// The one of number `from`, whose files had `was`, was saved by half: they have `now`. What its draft is
    /// made of and what comes before it stay, so the same draft can be saved again, and undone.
    fn half_saved(&self, from: u64, was: &Revision, now: Revision) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let is_it = |kept: &&mut Kept| kept.number == from && kept.opened.revision == *was;
        if let Some(kept) = state.1.iter_mut().find(is_it) {
            kept.opened = Arc::new(Opened {
                revision: now,
                ..(*kept.opened).clone()
            });
            kept.changes = None;
        }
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
            changes: None,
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
        let Text {
            revision: text,
            languages,
            own,
        } = &*before;
        let Texts { template, widgets } = text.texts().clone();
        let package = TemplatePackage {
            yaml: template,
            assets: opened.assets.clone().with_widgets(widgets),
        };
        Ok(Arc::new(Opened {
            template: open(&package, languages)?.template,
            base: text.clone(),
            languages: languages.clone(),
            own: own.clone(),
            ..(*opened).clone()
        }))
    }

    /// What the one of number `revision` changes of `widgets`, read once since it was opened,
    /// and the language its texts are in; nothing if it is not kept.
    fn changes_of(
        &self,
        revision: u64,
        widgets: &dyn Widgets,
    ) -> (Arc<WidgetChanges>, Option<LanguageTag>) {
        let lock = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let opened = {
            let state = lock();
            let Some(kept) = state.1.iter().find(|kept| kept.number == revision) else {
                return Default::default();
            };
            if let Some(changes) = &kept.changes {
                return (Arc::clone(changes), kept.opened.languages.texts.clone());
            }
            Arc::clone(&kept.opened)
        };
        // With the others let go: it reads files.
        let names: Vec<WidgetName> = widgets.cards().iter().map(|one| one.name.clone()).collect();
        let changes = Arc::new(widget_changes(&opened.assets, &names));
        let mut state = lock();
        let same = |kept: &&mut Kept| Arc::ptr_eq(&kept.opened, &opened);
        if let Some(kept) = state.1.iter_mut().find(same) {
            kept.changes = Some(Arc::clone(&changes));
        }
        (changes, opened.languages.texts.clone())
    }

    /// Where the images of the one of number `revision` are; nowhere if it is not kept.
    fn assets_of(&self, revision: u64) -> TemplateAssets {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = state.1.iter().find(|kept| kept.number == revision);
        kept.map_or(TemplateAssets::None, |kept| kept.opened.assets.clone())
    }

    /// The values the text of number `base` has over its theme, for a draft of the one of
    /// number `revision`; none if it is not kept.
    fn own_of(&self, revision: u64, base: u64) -> Option<Vec<(String, TokenValue)>> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = state.1.iter().find(|kept| kept.number == revision)?;
        if base == revision {
            return Some(kept.opened.own.clone());
        }
        let mut before = kept.before.iter();
        let (_, text) = before.find(|(number, _)| *number == base)?;
        Some(text.own.clone())
    }
}

/// Does `changes` to each text of `before`. One that cannot have them goes:
/// nobody can go back to it without losing them.
fn change_each(before: &mut Vec<(u64, Before)>, changes: &[Change]) {
    before.retain_mut(|(_, text)| {
        let Text {
            revision,
            languages,
            own,
        } = &**text;
        match edited(revision, changes, languages) {
            Ok(template) => {
                let widgets = revision.texts().widgets.clone();
                *text = Arc::new(Text {
                    revision: Revision::of(Texts { template, widgets }),
                    languages: languages.clone(),
                    own: own.clone(),
                });
                true
            }
            Err(_) => false,
        }
    });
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

fn load_noting(package: &TemplatePackage) -> Result<Loaded, TemplateError> {
    FsTemplateSource::new(StaticKeybindProvider::none().catalog())?.load_noting(package)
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
        }
    }
}

/// A draft that can be written.
#[derive(Debug)]
pub struct Checked {
    pub package: TemplatePackage,
    /// What it changes of its widgets, in the file of each.
    pub widgets: BTreeMap<WidgetName, String>,
    pub template: EditTemplate,
    /// The values it has over its theme.
    pub own: Vec<(String, TokenValue)>,
    /// Why the panel could not show it, which only counts if it is not on it.
    pub not_shown: Option<EditError>,
    /// The file each of its new pictures is, by its number.
    pub pictures: BTreeMap<u64, String>,
    /// Whether putting it on a panel, of this computer or of a device, left it
    /// unlocked: it has something to catch up with.
    pub unlocked: bool,
}

impl Checked {
    /// What its files have to say.
    fn texts(&self) -> Texts {
        Texts {
            template: self.package.yaml.clone(),
            widgets: self.widgets.clone(),
        }
    }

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
    if let Some((place, name)) = emptied_page(draft) {
        return Err(EditError::EmptyPage { place, name });
    }
    if let Some(id) = unnamed_folder(&opened.template, draft) {
        return Err(EditError::NoFolderName(id));
    }
    named_and_with_an_action(&opened.template, draft)?;
    let Resolved {
        template: draft,
        files,
        names,
    } = resolve(draft, &opened.assets, pictures)?;
    let draft = &draft;
    let asked = changes(&opened.template, draft);
    changed_by_hand(opened, &asked)?;
    // The draft may be of other texts than those of the file, and what cannot be read is there all the same.
    let base = opened.base.clone().with_unread_of(&opened.revision);
    let Texts {
        template: yaml,
        widgets,
    } = edited_texts(&base, &asked, &opened.languages)?;
    let assets = opened.assets.clone().with_new(files);
    let package = TemplatePackage {
        yaml,
        assets: assets.with_widgets(widgets.clone()),
    };
    let Loaded {
        template: loaded,
        unread_pictures,
        ..
    } = load_noting(&package).map_err(|error| cut_off(error, draft))?;
    // One that is left out does not stop a template, but it would be lost in silence.
    if let Some(why) = pictures_of(&asked).find_map(|path| unread_pictures.get(&path)) {
        return Err(EditError::Template(why.clone()));
    }
    let template = open(&package, &opened.languages)?.template;
    let is_it = changes(&template, draft).is_empty()
        && as_dressed_as(&template, draft, &opened.template)
        && parts_of(&template) == parts_of(draft);
    if !is_it {
        return Err(EditError::NotWhatWasAsked);
    }
    let is_on_panel = situation.on_panel == opened.key;
    let fits = loaded.check_fit_keys(situation.size, SMALLEST_KEY);
    let not_shown = fits.err().map(|why| EditError::DoesNotFit(Box::new(why)));
    match not_shown {
        Some(why) if is_on_panel => Err(why),
        not_shown => Ok(Checked {
            own: own_values(&package.yaml)?,
            package,
            widgets,
            template,
            not_shown,
            pictures: names
                .into_iter()
                .map(|(id, path)| (id, path.as_str().to_string()))
                .collect(),
            unlocked: false,
        }),
    }
}

/// Whether nothing of `asked` is of the file of a widget that nobody could read when `opened` was: to write
/// one would be to write over it. One that came after is a change of somebody else, which a save tells and a
/// copy has nothing to do with.
fn changed_by_hand(opened: &Opened, asked: &[Change]) -> Result<(), EditError> {
    let read = &opened.revision.texts().widgets;
    for change in asked {
        let Change::WidgetPart { widget, .. } = change else {
            continue;
        };
        if read.contains_key(widget) {
            continue;
        }
        let file = widget_path(widget);
        let was_unread = opened.revision.unread().contains(widget);
        match opened.assets.why_by_hand(widget) {
            Some(why) if was_unread => {
                return Err(EditError::WidgetByHand { file, why });
            }
            // It can be read now, and the draft was not made of it.
            None if was_unread => return Err(EditError::WidgetChanged(file)),
            _ => {}
        }
    }
    Ok(())
}

/// The picture of each part that `asked` changes, by its path from the folder of the template.
fn pictures_of(asked: &[Change]) -> impl Iterator<Item = ImagePath> + '_ {
    asked.iter().filter_map(|change| match change {
        Change::WidgetPart {
            widget,
            value: Some(PartValue::Image(path)),
            ..
        } => Some(path.in_widget(widget)),
        _ => None,
    })
}

/// Whether `widgets` take each part that is another one in `draft`: what the widget does not have, or out of
/// what it can be, would be written and seen by nobody.
fn takes_the_parts(
    widgets: &dyn Widgets,
    opened: &Opened,
    draft: &EditTemplate,
) -> Result<(), EditError> {
    let was = parts_of(&opened.template);
    let is_taken = |(at, value): (&(&WidgetName, &Word, &Word), &Option<PartValue>)| {
        let (name, look, part) = *at;
        was.get(at) == Some(value)
            || value
                .as_ref()
                .is_some_and(|value| takes_part(widgets, name, look, part, value))
    };
    // A picture that is new has no path yet.
    let is_new = |(name, look, part): &(&WidgetName, &Word, &Word)| {
        let parts = draft
            .widget_looks
            .get(*name)
            .and_then(|looks| looks.get(*look));
        let value = parts.and_then(|parts| parts.get(*part));
        matches!(value, Some(EditPart::Image(Picture::New(_))))
            && takes_a_picture(widgets, name, look, part)
    };
    let all = parts_of(draft);
    match all.iter().all(|one| is_new(one.0) || is_taken(one)) {
        true => Ok(()),
        false => Err(EditError::NotWhatWasAsked),
    }
}

/// Whether `part` of `look`, of the widget `name`, is a picture.
fn takes_a_picture(widgets: &dyn Widgets, name: &WidgetName, look: &Word, part: &Word) -> bool {
    let any = ImagePath::parse("any.png").map(PartValue::Image);
    any.is_ok_and(|any| takes_part(widgets, name, look, part, &any))
}

/// Whether each button of `template` looks as the one of `draft`, and each of its
/// states is as there. What has no change of its own to be written with, or was
/// written over another button, would be lost in silence. `from` is what the draft is made of.
fn as_dressed_as(template: &EditTemplate, draft: &EditTemplate, from: &EditTemplate) -> bool {
    // A name that was taken away is in no language.
    let faces = |button: &EditButton| -> Vec<EditFace> {
        let mut faces = button.faces.clone();
        for face in &mut faces {
            face.label_language = face.label.as_ref().and(face.label_language.take());
        }
        faces
    };
    // A text whose only names are those of languages that are not seen here has one of its own once it
    // is a widget: beside those it is the English one, and nobody knew it would be.
    let is_named_now = |one: &EditButton| {
        origin_of(from, one).is_some_and(|was| is_made_a_widget(was, one) && was.label.is_empty())
    };
    draft.buttons.iter().all(|one| {
        let there = template.buttons.iter().find(|button| button.id == one.id);
        there.is_some_and(|there| {
            there.look == one.look
                && there.shows == one.shows
                && there.widget == one.widget
                && (there.label_language == one.label_language || is_named_now(one))
                && faces(there) == faces(one)
        })
    })
}

/// The page of `draft` left without buttons, which no template can have, and its
/// name.
fn emptied_page(draft: &EditTemplate) -> Option<(Place, String)> {
    draft.pages.iter().find_map(|page| {
        let Place::Page { page: id, .. } = &page.place else {
            return None;
        };
        let has_some = draft.buttons.iter().any(|one| one.place == page.place);
        (!has_some).then(|| {
            let name = page.name.clone().unwrap_or_else(|| id.clone());
            (page.place.clone(), name)
        })
    })
}

/// The first folder of `draft` without a name that is new or had one in `from`, by
/// its id. The format lets one have none: one that already had none is as it was.
fn unnamed_folder(from: &EditTemplate, draft: &EditTemplate) -> Option<String> {
    let had_none = |id: &str| {
        let was = from.folders.iter().find(|folder| folder.id == id);
        was.is_some_and(|was| was.name.is_none())
    };
    let mut folders = draft.folders.iter();
    let unnamed = folders.find(|folder| folder.name.is_none() && !had_none(&folder.id));
    unnamed.map(|folder| folder.id.clone())
}

/// `error` as people understand it when it is that a folder of `draft` cannot
/// be opened or left, in every language or in one: by its name, and not by the
/// actions that would do it.
fn cut_off(error: TemplateError, draft: &EditTemplate) -> EditError {
    let named = |id: &str| {
        let folder = draft.folders.iter().find(|folder| folder.id == id);
        let name = folder.and_then(|folder| folder.name.clone());
        name.unwrap_or_else(|| id.to_string())
    };
    if let TemplateError::Invalid(invalid) = &error {
        let code = match &invalid.code {
            InvalidCode::InLanguage { code, .. } => code,
            code => code,
        };
        match code {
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

/// The button of `from` that `button` is, or the one it is a copy of.
fn origin_of<'a>(from: &'a EditTemplate, button: &EditButton) -> Option<&'a EditButton> {
    let old = |id: &str| from.buttons.iter().find(|old| old.id == id);
    old(&button.id).or_else(|| old(button.copy_of.as_deref()?))
}

/// Whether `button` has a widget, and `was`, which it is made of, did not.
fn is_made_a_widget(was: &EditButton, button: &EditButton) -> bool {
    was.widget.is_none() && button.widget.is_some()
}

/// What the format lets through and a button of the editor does not: a new one
/// without a name or an action, and a name left empty. A copy is judged by what
/// it is a copy of.
fn named_and_with_an_action(from: &EditTemplate, draft: &EditTemplate) -> Result<(), EditError> {
    for button in &draft.buttons {
        let was = origin_of(from, button);
        let is_empty = button.label.trim().is_empty();
        // A text that is made a widget is called somehow from then on.
        let is_converted = was.is_some_and(|was| is_made_a_widget(was, button));
        if is_empty && (is_converted || was.is_none_or(|was| was.label != button.label)) {
            return Err(EditError::NoName(button.id.clone()));
        }
        let had_none = was.is_some_and(|was| was.tap.is_none());
        if button.tap.is_none() && !button.shows && !had_none {
            return Err(EditError::NoAction(button.id.clone()));
        }
    }
    Ok(())
}

/// `asset` as the page draws it.
fn image_of(asset: &ImageAsset) -> EditorImageDto {
    EditorImageDto {
        uri: data_uri::of(asset),
        mask: !matches!(asset.origin, ImageOrigin::File(_)),
        moves: asset.animated,
    }
}

/// Marks each button of `template` the panel does not show, and gives the icon
/// and the image of each one and of each of its states, and every background, by
/// what the template writes.
fn dress(
    template: &mut EditTemplate,
    loaded: &Template,
    launchers: &dyn Launchers,
) -> BTreeMap<String, EditorImageDto> {
    let shown = loaded.shown(|name| launchers.shows(name));
    let mut images = BTreeMap::new();
    // By the path it writes: one file can be read under another, where
    // `a.png` and `A.png` are the same.
    let mut give = |picture: &Option<Picture>, image: Option<ImageRef>| {
        let (Some(Picture::Named(name) | Picture::File(name)), Some(image)) = (picture, image)
        else {
            return;
        };
        let Some(asset) = loaded.images().get(image.0) else {
            return;
        };
        images
            .entry(name.clone())
            .or_insert_with(|| image_of(asset));
    };
    give(&template.panel_background, loaded.panel_background());
    give(&template.background, loaded.every_page_background());
    // One without its own shows that of the template, which is not said of it.
    for page in &template.pages {
        let Place::Page { folder, page: id } = &page.place else {
            continue;
        };
        let deck = folder.as_deref().unwrap_or("root");
        if let Ok(view) = format!("{deck}/{id}").parse() {
            give(&page.background, loaded.page_background(&view));
        }
    }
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
            give(picture, image);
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
    /// What the widget of each button shows in small, by its id, always with the same readings:
    /// [`SAMPLE`]. Nothing is sent without any.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub widgets: BTreeMap<String, WidgetDto>,
    /// The key of those whose widget changes it; nothing is sent without any.
    #[serde(rename = "widgetKeys", skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_keys: BTreeMap<String, WidgetKeyDto>,
    /// The widgets that are off now, as [`WidgetCardDto::on`] said when it was opened: they may be
    /// turned off, or stop, with a draft that is not opened again. Nothing is sent without any.
    #[serde(rename = "widgetsOff", skip_serializing_if = "Vec::is_empty")]
    pub widgets_off: Vec<String>,
    /// How the colours of the look of each button with a widget are, by its id. Nothing is sent without any.
    #[serde(rename = "widgetColours", skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_colours: BTreeMap<String, WidgetColoursDto>,
}

/// What the widgets of the small panel show, in percent: the CPU and the memory.
pub const SAMPLE: (u8, u8) = (46, 61);

/// The colours of the look of a button, those of its drawing and those of its key.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WidgetColoursDto {
    /// Each one as it is painted, by its part: the one the template writes, as it is, or the one the widget
    /// comes with, changed if it had to be to be seen. As the format writes them.
    pub colours: BTreeMap<String, String>,
    /// Those that are not told from the key they are on, each once and by its worst. Over a picture none is
    /// measured.
    pub failures: Vec<PartFailureDto>,
    /// Whether some of those the template writes are over a picture, be it of the look, of the button or of
    /// its page: it is only said then.
    #[serde(rename = "overImage", skip_serializing_if = "is_false")]
    pub over_image: bool,
}

impl WidgetColoursDto {
    fn of(colours: LookColours) -> Self {
        let each = colours.colours.into_iter();
        let failures = colours.failures.into_iter();
        Self {
            over_image: colours.is_over_image,
            colours: each
                .map(|(part, colour)| {
                    let colour = css_value(&TokenValue::Color(colour));
                    (part.as_str().to_string(), colour)
                })
                .collect(),
            failures: failures
                .map(|(part, ratio, required)| PartFailureDto {
                    part: part.as_str().to_string(),
                    ratio,
                    required,
                })
                .collect(),
        }
    }
}

/// A part that is not told from its key, with the contrast there is and the one it takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartFailureDto {
    pub part: String,
    pub ratio: f64,
    pub required: f64,
}

/// How a draft looks, and what fits the panel with its theme.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(into = "SentLooks")]
pub struct DraftLooksDto {
    pub looks: LooksDto,
    pub room: RoomDto,
    /// The most buttons the sidebar can have.
    pub max_sidebar: u32,
}

/// [`DraftLooksDto`] as the page gets it: all that fits, together.
#[derive(Serialize)]
struct SentLooks {
    #[serde(flatten)]
    looks: LooksDto,
    room: SentRoom,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SentRoom {
    #[serde(flatten)]
    of_pages: RoomDto,
    max_sidebar: u32,
}

impl From<DraftLooksDto> for SentLooks {
    fn from(draft: DraftLooksDto) -> Self {
        Self {
            looks: draft.looks,
            room: SentRoom {
                of_pages: draft.room,
                max_sidebar: draft.max_sidebar,
            },
        }
    }
}

/// The most rows and columns a page can have on the panel, and in the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomDto {
    pub max_rows: u32,
    pub max_cols: u32,
    pub window_rows: u32,
    pub window_cols: u32,
}

impl RoomDto {
    /// With the sizes of `theme`, on a panel of `size`.
    fn of(theme: &Theme, size: PanelSize) -> Self {
        let most = key_capacity_with(theme, size, SMALLEST_KEY);
        let window = key_capacity_with(theme, PANEL_SIZE, SMALLEST_KEY);
        Self {
            max_rows: most.rows,
            max_cols: most.cols,
            window_rows: window.rows,
            window_cols: window.cols,
        }
    }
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

/// How the buttons of `draft` look with the colours of `theme`; an error if one of them
/// is written as no template can.
pub fn looks_of(theme: &Theme, draft: &EditTemplate) -> Result<LooksDto, String> {
    let mut buttons = Vec::new();
    // The draft may have put another one there, or taken it away.
    let panel_image = draft.panel_background.is_some();
    for button in &draft.buttons {
        // As `contrast_failures` has it: only the sidebar shows the picture of the whole panel.
        let ground = match button.place {
            Place::Sidebar if panel_image => Ground::Image,
            Place::Sidebar => Ground::Sidebar,
            _ => Ground::Page,
        };
        // The lock and the mouse guard have how they are while they are on, though they write none.
        // One with a widget has no states: what it shows is the widget.
        let states = match button.faces.len() {
            0 if button.is_panel_toggle() && button.widget.is_none() => 1,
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
    // Those of the tones go apart, by the names a button has them with. Of the rest, only how
    // large the names are at least: they are drawn in small too.
    panel.retain(|var| {
        var.name == "--plinth-font-label-size"
            || var.name.starts_with("--plinth-color-")
                && !var.name.starts_with("--plinth-color-tone-")
    });
    let tones = Tone::ALL.map(|tone| {
        let vars = by_name(button_vars(theme, &theme.tone_style(tone)));
        (tone.as_str().to_string(), vars)
    });
    Ok(LooksDto {
        panel: by_name(panel),
        tones: tones.into(),
        buttons,
        widgets: BTreeMap::new(),
        widget_keys: BTreeMap::new(),
        widgets_off: Vec::new(),
        widget_colours: BTreeMap::new(),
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

/// How the buttons of `draft` look, made of the text `base` of the template of number `revision`.
#[tauri::command]
pub async fn look_edit(
    key: Option<String>,
    revision: u64,
    base: u64,
    draft: EditTemplateDto,
    app: AppHandle,
) -> Result<DraftLooksDto, String> {
    // The number says which template it is.
    let _ = key;
    let panel = app.state::<Mutex<AppPanel>>();
    look_for(&panel, &app.state(), (revision, base), &draft.into())
}

/// [`look_and_room`] on `panel`, with its widgets as the user has them: what they show in small
/// with the limits of the user, and which are off. The panel is let go before anything is read.
fn look_for<I, P, C, S>(
    panel: &Mutex<Panel<I, P, C, S>>,
    all: &OpenedTemplates,
    (revision, base): (u64, u64),
    draft: &EditTemplate,
) -> Result<DraftLooksDto, String>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let (size, chosen) = {
        let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        (panel.size(), panel.chosen_widgets())
    };
    let mut looks = look_and_room(all, revision, base, draft, size)?;
    let small = small_widgets_with(
        all,
        revision,
        base,
        draft,
        (chosen.all.as_ref(), &chosen.mine),
    )?;
    looks.looks.take_widgets(small);
    let off = chosen.off.iter();
    looks.looks.widgets_off = off.map(|name| name.as_str().to_string()).collect();
    Ok(looks)
}

impl LooksDto {
    /// Puts in it what the widgets show in `small`.
    fn take_widgets(&mut self, small: Vec<InSmall>) {
        for InSmall {
            button,
            widget,
            key,
            colours,
        } in small
        {
            if let Some(colours) = colours {
                self.widget_colours
                    .insert(button.clone(), WidgetColoursDto::of(colours));
            }
            if let Some(key) = key {
                if key.image.is_some() {
                    let its = self.buttons.iter_mut().filter(|one| one.button == button);
                    // Over a picture nothing is measured but the border, as in `tells`.
                    its.for_each(|one| {
                        one.failures
                            .retain(|failure| failure.foreground == "color.button.border");
                    });
                }
                self.widget_keys.insert(button.clone(), key);
            }
            self.widgets.insert(button, widget);
        }
    }
}

/// [`look_on`], with what fits a panel of `size`: the sizes of a theme change it, and so
/// do those the template has over it.
fn look_and_room(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
    size: PanelSize,
) -> Result<DraftLooksDto, String> {
    let theme = theme_of_draft(all, revision, base, draft)?;
    // As `Template::has_indicator` says of one that is loaded.
    let at_root = |page: &&EditPage| matches!(&page.place, Place::Page { folder: None, .. });
    let has_indicator = draft.pages.iter().filter(at_root).count() > 1 || !draft.folders.is_empty();
    Ok(DraftLooksDto {
        looks: look_on(all, revision, base, draft)?,
        room: RoomDto::of(&theme, size),
        max_sidebar: sidebar_capacity_with(&theme, size, has_indicator),
    })
}

/// How the buttons of `draft` look with its theme: the values over it are those of the text `base`.
fn look_on(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
) -> Result<LooksDto, String> {
    looks_of(&theme_of_draft(all, revision, base, draft)?, draft)
}

/// What the widget of each button of `draft` shows in small, as the panel would paint it with the
/// readings of [`SAMPLE`]: with the theme of the draft, with what the template changes of it and
/// with the limits of the user. One of a widget that is off is seen all the same, and no reading is asked of the system.
fn small_widgets_with(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
    (widgets, mine): (&dyn Widgets, &BTreeMap<WidgetName, Values>),
) -> Result<Vec<InSmall>, String> {
    if draft.buttons.iter().all(|button| button.widget.is_none()) {
        return Ok(Vec::new());
    }
    let theme = theme_of_draft(all, revision, base, draft)?;
    let (changes, language) = all.changes_of(revision, widgets);
    let assets = all.assets_of(revision);
    in_small(
        draft,
        theme,
        changes_in(draft, &changes, &assets),
        language.as_ref(),
        (widgets, mine),
    )
}

/// [`small_widgets_with`] nothing of the user.
#[cfg(test)]
fn small_widgets(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
    widgets: &dyn Widgets,
) -> Result<Vec<InSmall>, String> {
    small_widgets_with(all, revision, base, draft, (widgets, &BTreeMap::new()))
}

/// [`small_widgets`], without their keys.
#[cfg(test)]
fn widgets_in_small(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
    widgets: &dyn Widgets,
) -> Result<BTreeMap<String, WidgetDto>, String> {
    let small = small_widgets(all, revision, base, draft, widgets)?;
    let each = small.into_iter().map(|one| (one.button, one.widget));
    Ok(each.collect())
}

/// The theme `draft` is on, with the values over it that it keeps of the text `base`.
fn theme_of_draft(
    all: &OpenedTemplates,
    revision: u64,
    base: u64,
    draft: &EditTemplate,
) -> Result<Theme, String> {
    let own = all.own_of(revision, base);
    let own = own.ok_or_else(|| EditError::OriginalGone.to_string())?;
    let own = if draft.theme.own > 0 { own } else { Vec::new() };
    let name = ThemeName::new(draft.theme.name()).map_err(|error| error.to_string())?;
    let theme = themes().resolve_with(&name, own);
    theme.map_err(|error| error.to_string())
}

/// What the sample of a theme is drawn with: the panel, and a button on it.
const SAMPLE_TOKENS: [&str; 6] = [
    "color.panel.background",
    "color.button.background.rest",
    "color.button.text.rest",
    "color.button.border",
    "size.button.border-width",
    "size.button.radius",
];

/// Every theme of Plinth with what its sample is drawn with, in the order of the catalog.
fn theme_samples() -> Vec<ThemeSampleDto> {
    let path = |token| TokenPath::new(token).expect("the name of a token");
    let wanted = SAMPLE_TOKENS.map(|token| css_variable(&path(token)));
    let names = themes().theme_names().into_iter();
    names
        .filter_map(|name| {
            let mut vars = by_name(theme_vars(&themes().resolve_with(name, Vec::new()).ok()?));
            vars.retain(|var, _| wanted.contains(var));
            Some(ThemeSampleDto {
                name: name.to_string(),
                vars,
            })
        })
        .collect()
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

/// `error` as the page gets it, with the button, the page or the folder it is of.
fn problem_of(error: &EditError, name: &str, language: UiLanguage) -> ProblemDto {
    let At { button, face, step } = match error {
        EditError::NoName(id) | EditError::NoAction(id) => At::button(id),
        EditError::Template(error) => place_of(error),
        EditError::DoesNotFit(_)
        | EditError::OriginalGone
        | EditError::Shortcuts
        | EditError::Unreadable
        | EditError::Changed
        | EditError::WidgetChanged(_)
        | EditError::HalfSaved { .. }
        | EditError::WidgetByHand { .. }
        | EditError::NotWhatWasAsked
        | EditError::NoWayIn(_)
        | EditError::NoWayOut(_)
        | EditError::EmptyPage { .. }
        | EditError::NoFolderName(_)
        | EditError::NeedsFolder(_)
        | EditError::System(_) => At::default(),
    };
    let (place, folder) = match error {
        EditError::EmptyPage { place, .. } => (Some(place.clone().into()), None),
        EditError::NoFolderName(id) => (None, Some(id.clone())),
        EditError::Template(error) => part_of(error),
        _ => (None, None),
    };
    let ReasonDto { message, original } = language.reason(&Failure::Edit { name, error });
    ProblemDto {
        reason: match error {
            EditError::Shortcuts => "shortcuts",
            EditError::Unreadable => "unreadable",
            EditError::Changed => "changed",
            EditError::WidgetChanged(_) => "widget-changed",
            EditError::HalfSaved { .. } => "half-saved",
            EditError::WidgetByHand { .. } => "widget-by-hand",
            EditError::NotWhatWasAsked => "not-what-was-asked",
            EditError::OriginalGone => "original-gone",
            EditError::NoName(_) => "no-name",
            EditError::NoAction(_) => "no-action",
            EditError::NoWayIn(_) => "no-way-in",
            EditError::NoWayOut(_) => "no-way-out",
            EditError::EmptyPage { .. } => "empty-page",
            EditError::NoFolderName(_) => "no-folder-name",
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
        place,
        folder,
    }
}

/// The page or the folder `error` is of.
fn part_of(error: &TemplateError) -> (Option<PlaceDto>, Option<String>) {
    match error {
        TemplateError::InLanguage { error, .. } => part_of(error),
        TemplateError::Invalid(invalid) => match &invalid.at {
            Location::Named(part) => match &**part {
                NamedPart::Page { id, folder } => {
                    let place = PlaceDto::Page {
                        folder: folder.as_ref().map(|folder| folder.as_str().to_string()),
                        page: id.as_str().to_string(),
                    };
                    (Some(place), None)
                }
                NamedPart::Folder(id) => (None, Some(id.as_str().to_string())),
            },
            _ => (None, None),
        },
        _ => (None, None),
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
    let Situation { on_panel, size } = Situation::of(&*lock());
    let key = on_panel.as_deref();
    let package = read(folders, key)?;
    let loaded = load(&package)?;
    let (languages, launchers, widgets) = {
        let panel = lock();
        (
            panel.languages_of(&loaded),
            panel.launchers(),
            panel.chosen_widgets(),
        )
    };
    let opened = open(&package, &languages)?;
    let mut template = opened.template;
    let mut images = dress(&mut template, &loaded, launchers.as_ref());
    let room = RoomDto::of(loaded.theme(), size);
    let label = folders.title_of(key, language);
    let read_only = opened.read_only.as_ref().map(|error| {
        let name = &label;
        language.reason(&Failure::Edit { name, error })
    });
    let dto = EditTemplateDto::from(template.clone());
    let assets = package.assets.clone();
    let by_hand = |widget: &WidgetName| {
        let why = assets.why_by_hand(widget)?;
        let error = EditError::WidgetByHand {
            file: widget_path(widget),
            why,
        };
        let name = &label;
        Some(language.reason(&Failure::Edit {
            name,
            error: &error,
        }))
    };
    let widgets_sent = widget_cards(widgets.all.as_ref(), &widgets.off, language, by_hand);
    let revision = all.read(Opened {
        key: on_panel.clone(),
        base: opened.revision.clone(),
        revision: opened.revision,
        assets: package.assets,
        languages,
        template,
        own: own_values(&package.yaml)?,
    });
    // The pictures of the keys of its widgets, also of one no button has yet.
    let (changes, _) = all.changes_of(revision, widgets.all.as_ref());
    for asset in &changes.images {
        if let ImageOrigin::File(path) = &asset.origin {
            images
                .entry(path.as_str().to_string())
                .or_insert_with(|| image_of(asset));
        }
    }
    Ok(EditorDto {
        label,
        own: own_name(key).is_some(),
        copy_name: copy_name_on(folders, key, language),
        template: dto,
        max_rows: room.max_rows,
        max_cols: room.max_cols,
        window_rows: room.window_rows,
        window_cols: room.window_cols,
        max_sidebar: loaded.sidebar_capacity(size),
        images,
        themes: theme_samples(),
        launchers: launchers
            .names()
            .into_iter()
            .map(|name| LauncherDto {
                shown: launchers.shows(&name),
                name: name.to_string(),
            })
            .collect(),
        widgets: widgets_sent,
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
        let on_panel = situation_now(&app).on_panel;
        let folders = app.state::<TemplateFolders>();
        let name = folders.title_of(on_panel.as_deref(), language);
        language.reason(&Failure::Edit {
            name: &name,
            error: &error,
        })
    })
}

/// How the copy one of Plinth, `key`, is saved in would be called now; nothing for
/// one of the user's. No template is opened to say it: a draft goes on from the
/// one the page has.
pub fn copy_name_on(
    folders: &TemplateFolders,
    key: Option<&str>,
    language: UiLanguage,
) -> Option<String> {
    let of_plinth = own_name(key).is_none();
    of_plinth.then(|| folders.free_title_of_copy(key, language).title)
}

/// [`copy_name_on`], for the page.
#[tauri::command]
pub async fn copy_name(key: Option<String>, app: AppHandle) -> Option<String> {
    copy_name_on(
        &app.state::<TemplateFolders>(),
        key.as_deref(),
        language_now(&app),
    )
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
            let draft = draft.into();
            let widgets = {
                let panel = app.state::<Mutex<AppPanel>>();
                let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
                panel.chosen_widgets().all
            };
            takes_the_parts(widgets.as_ref(), &opened, &draft)?;
            check(&opened, &draft, &situation_now(&app), &pictures)
        });
    Ok(checked.err().map(|error| {
        let language = language_now(&app);
        let folders = app.state::<TemplateFolders>();
        problem_of(
            &error,
            &folders.title_of(key.as_deref(), language),
            language,
        )
    }))
}

fn situation_now(app: &AppHandle) -> Situation {
    let panel = app.state::<Mutex<AppPanel>>();
    let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
    Situation::of(&*panel)
}

/// Whether the files of the template `name` still are `revision`: its own and those of its widgets.
fn as_it_was(folder: &TemplateDir, name: &str, revision: &Revision) -> Result<(), EditError> {
    let read = match folder.read(name) {
        Ok(package) => Revision::read(&package),
        // Gone, or renamed, is another way to change.
        Err(TemplateError::Read(_)) => return Err(EditError::Changed),
        Err(error) => return Err(EditError::Template(error)),
    };
    let (was, now) = (revision.texts(), read.texts());
    if was.template != now.template {
        return Err(EditError::Changed);
    }
    let mut names = was.widgets.keys().chain(now.widgets.keys());
    match names.find(|name| was.widgets.get(*name) != now.widgets.get(*name)) {
        Some(name) => Err(EditError::WidgetChanged(widget_path(name))),
        // None of them is read any more: what was written now could not be undone.
        None if read.has_too_much() && !revision.has_too_much() => {
            let mut new = read.unread().difference(revision.unread());
            Err(new.next().map_or(EditError::Changed, |name| {
                EditError::WidgetChanged(widget_path(name))
            }))
        }
        None => Ok(()),
    }
}

/// Writes `texts`, made of `revision`, as the template `name`, with the images
/// `new`, if its files still are those: what somebody else wrote meanwhile
/// stays.
pub(crate) fn write_over(
    folder: &TemplateDir,
    name: &str,
    revision: &Revision,
    texts: &Texts,
    new: &BTreeMap<ImagePath, Arc<[u8]>>,
) -> Result<(), EditError> {
    let written = folder.write_over(name, revision.texts(), texts, new);
    written.map_err(not_copied)
}

/// Why nothing was saved, or what was, for what a folder says of texts that are of a draft.
pub(crate) fn not_copied(error: NotWritten) -> EditError {
    match error {
        NotWritten::Changed => EditError::Changed,
        NotWritten::WidgetChanged(widget) => EditError::WidgetChanged(widget_path(&widget)),
        NotWritten::Half(widget, error) => EditError::HalfSaved {
            file: widget_path(&widget),
            why: match not_written(error) {
                EditError::System(why) => why,
                error => error.to_string(),
            },
        },
        NotWritten::Template(error) => not_written(error),
    }
}

/// Why nothing was saved, for what a folder says of a template it did not
/// write: what the system says is of writing, and not of reading.
pub(crate) fn not_written(error: TemplateError) -> EditError {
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
    /// The panels of the devices, which have what is saved too, and what is
    /// chosen for those that are not connected.
    pub panels: &'a Panels,
    pub kept: &'a KeptDevices,
    pub language: UiLanguage,
}

/// A draft that was saved, as the template `key`.
#[derive(Debug)]
pub struct SavedAs {
    pub key: String,
    /// The title it was given, that of the copy it went to or the one it was seen
    /// with, if it had none and is a folder now.
    pub title: Option<String>,
    pub checked: Checked,
    /// The applications that go on with the one it is a copy of, as people
    /// call them, and why: none, if it is the devices that do.
    pub still: Option<(Vec<String>, StoreError)>,
    /// The file each new picture is now, by its number.
    pub pictures: BTreeMap<u64, String>,
    /// Why the file of a template that is a folder now is still there.
    pub left: Option<EditError>,
    /// Why the preferences do not say that the folder is the one the user chose, if
    /// they had to: its file stays, for the next time Plinth opens.
    pub unchosen: Option<StoreError>,
}

/// The pictures that were chosen and are not saved yet, by their number, and the
/// last one given.
#[derive(Debug, Default)]
pub struct NewPictures(Mutex<(u64, BTreeMap<u64, Arc<NewPicture>>)>);

impl NewPictures {
    /// Keeps `picture` and gives its number: the same bytes have the same one.
    pub fn keep(&self, picture: NewPicture) -> u64 {
        self.keep_named(picture).0
    }

    /// [`NewPictures::keep`], with the name its file is made of: that of the first
    /// one with those bytes.
    fn keep_named(&self, picture: NewPicture) -> (u64, String) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        let same = all.iter().find(|(_, one)| one.bytes == picture.bytes);
        if let Some((id, one)) = same {
            return (*id, one.name.clone());
        }
        *last += 1;
        let name = picture.name.clone();
        all.insert(*last, Arc::new(picture));
        (*last, name)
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

/// `picture`, kept among `pictures` until it is saved, as the page gets it. With the
/// bytes of one that is kept already it is that one, called as the file they go in.
pub fn kept(pictures: &NewPictures, picture: NewPicture) -> PickedDto {
    let (id, name) = pictures.keep_named(picture.clone());
    PickedDto::of(id, &NewPicture { name, ..picture })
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
    /// How many bytes it had and has, if that is all that changed of it.
    pub weighed: Option<(u64, u64)>,
    /// Whether it moves, as in [`EditorImageDto`].
    #[serde(skip_serializing_if = "is_false")]
    pub moves: bool,
}

impl PickedDto {
    /// `picture`, kept with the number `id`.
    pub fn of(id: u64, picture: &NewPicture) -> Self {
        Self {
            id,
            name: picture.name.clone(),
            uri: data_uri::of_bytes(picture.kind, &picture.bytes),
            width: picture.width,
            height: picture.height,
            was: picture.was,
            weighed: picture.weighed.map(|had| {
                let has = u64::try_from(picture.bytes.len()).unwrap_or(u64::MAX);
                (had, has)
            }),
            moves: picture.animated,
        }
    }
}

/// What a picture is chosen for: a background is of the panel, of every page or of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureUseDto {
    Icon,
    Image,
    Background,
}

impl From<PictureUseDto> for ImageUse {
    fn from(use_: PictureUseDto) -> Self {
        match use_ {
            PictureUseDto::Icon => Self::Icon,
            PictureUseDto::Image => Self::ButtonImage,
            PictureUseDto::Background => Self::Background,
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
    let read = move || picked(&path, use_.into());
    let picture = tauri::async_runtime::spawn_blocking(read)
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
    Ok(Some(kept(&app.state::<NewPictures>(), picture)))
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
    copies_now(&app, key, revision, pictures, data_uri::slowed_of).await
}

/// [`slowed_pictures`], standing still: as Performance and Reduce motion draw them.
#[tauri::command]
pub async fn still_pictures(
    key: Option<String>,
    revision: u64,
    pictures: Vec<String>,
    app: AppHandle,
) -> Result<BTreeMap<String, String>, String> {
    copies_now(&app, key, revision, pictures, data_uri::still_of).await
}

/// How a copy of a picture that moves is made, as a `data:` URI; `None` if it cannot be.
type Copies = fn(ImageKind, &[u8]) -> Option<String>;

/// [`copies_of`], in a thread of its own: it takes a while, and a file that breaks its
/// reader breaks only this.
async fn copies_now(
    app: &AppHandle,
    key: Option<String>,
    revision: u64,
    pictures: Vec<String>,
    make: Copies,
) -> Result<BTreeMap<String, String>, String> {
    let opened = app
        .state::<OpenedTemplates>()
        .get(key.as_deref(), revision, revision)
        .map_err(|error| error.to_string())?;
    let chosen = app.state::<NewPictures>().all();
    let made = move || copies_of(&opened.assets, &chosen, pictures, make);
    tauri::async_runtime::spawn_blocking(made)
        .await
        .map_err(|error| error.to_string())
}

/// What `make` gives of those of `pictures` it can, by their names: `new:` and its
/// number for one of `chosen`, and its path for one of `assets`.
fn copies_of(
    assets: &TemplateAssets,
    chosen: &BTreeMap<u64, Arc<NewPicture>>,
    pictures: Vec<String>,
    make: Copies,
) -> BTreeMap<String, String> {
    // The most that an image of a template can have.
    let most = ImageUse::Background.limits().max_bytes;
    let copy = |name: &str| {
        if let Some(id) = name.strip_prefix("new:") {
            let picture = chosen.get(&id.parse().ok()?)?;
            return make(picture.kind, &picture.bytes);
        }
        let path = ImagePath::parse(name).ok()?;
        make(path.kind(), &assets.read(&path, most).ok()?)
    };
    let copy = |name: String| copy(&name).map(|uri| (name, uri));
    pictures.into_iter().filter_map(copy).collect()
}

/// Saves `draft`, made of the template `opened`. One of the user's is written
/// where it is, if its file is as it was. One of Plinth is never written: it
/// goes to a copy, which takes its place on the panel, as the user's choice and
/// in the applications and the devices that had it. With `as_copy` one of the
/// user's goes to a copy too, and all of them stay with theirs.
///
/// The devices with it on their panel have what is saved, after the panel of this
/// computer and one after the other. One where it does not fit keeps what it had.
///
/// The copy is made first: if the applications or the devices cannot be kept it
/// stays, the panel has it, and it says which ones go on with the other.
///
/// The new ones among `pictures` are written with it, and what it changes of its
/// widgets. One of the user's that is a file alone has no place for them: it
/// becomes a folder ([`become_folder`]), only if `folder` is the name that one
/// would have, which the user accepted.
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
    let (situation, widgets) = {
        let panel = lock();
        (Situation::of(&*panel), panel.chosen_widgets().all)
    };
    takes_the_parts(widgets.as_ref(), opened, draft)?;
    if let Some(name) = own.filter(|_| !as_copy) {
        as_it_was(user, name, &opened.revision)?;
        let mut checked = check(opened, draft, &situation, pictures)?;
        let new = checked.package.assets.new_ones();
        let is_alone = opened.assets == TemplateAssets::None;
        // What it changes of a widget is in a file of its own, as a picture.
        let needs_folder = !new.is_empty() || !checked.widgets.is_empty();
        let becomes = (is_alone && needs_folder).then(|| user.folder_for(name));
        if becomes.as_deref().is_some_and(|name| folder != Some(name)) {
            return Err(EditError::NeedsFolder(becomes.unwrap_or_default()));
        }
        // Loading it takes a while, if it has large pictures.
        if becomes.is_some() {
            as_it_was(user, name, &opened.revision)?;
            return become_folder(places, opened, name, checked);
        }
        write_over(user, name, &opened.revision, &checked.texts(), &new)?;
        checked.is_in(user, name);
        {
            let mut panel = lock();
            if panel.template_name() == key {
                let (put, unlocked) =
                    unlocking(&mut panel, |panel| panel.put_edited(&checked.package));
                checked.unlocked |= unlocked;
                checked.put(put);
            }
        }
        checked.unlocked |= put_in_devices(places.panels, key, &checked.package);
        return Ok(SavedAs {
            key: name.to_string(),
            title: None,
            pictures: std::mem::take(&mut checked.pictures),
            checked,
            still: None,
            left: None,
            unchosen: None,
        });
    }
    let mut checked = check(opened, draft, &situation, pictures)?;
    let free = places.folders.free_title_of_copy(key, places.language);
    checked.package.yaml = retitled(&checked.package.yaml, &free.title)?;
    // As it was when it was opened, and not as somebody has left it since.
    let unread = opened.revision.unread();
    let copy = user
        .copy_read(&checked.package, &checked.texts(), unread, &free.folder)
        .map_err(not_copied)?;
    // From now on its pictures are its own.
    checked.is_in(user, &copy);
    let still = match own {
        None => move_everywhere(places, key, &copy).err(),
        Some(_) => None,
    };
    // One the user chose that no longer opens gives way to it, too; one that
    // only waits for its display does not.
    let chosen = lock().last_template().map(str::to_string);
    let is_lost = chosen.is_some_and(|chosen| {
        let package = read(places.folders, Some(&chosen));
        package.and_then(|package| load(&package)).is_err()
    });
    let is_choice = as_copy || is_lost;
    let (put, unlocked) = unlocking(&mut lock(), |panel| {
        panel.take_copy(key, &copy, &checked.package, is_choice)
    });
    checked.unlocked |= unlocked;
    checked.put(put);
    if own.is_none() {
        checked.unlocked |= take_in_devices(places.panels, key, &copy, &checked.package);
    }
    Ok(SavedAs {
        key: copy,
        title: Some(free.title),
        pictures: std::mem::take(&mut checked.pictures),
        checked,
        still,
        left: None,
        unchosen: None,
    })
}

/// Makes the user's template `name`, a file alone, a folder with `checked` in
/// it, which is the same template from then on: on the panel, as the user's
/// choice, in its applications and on the devices. One without a title is given
/// the one it was seen with, that of its file, which its folder may not have. The
/// file goes last, and only if it is still as `opened` has it, so whatever fails
/// before there is a whole template under the name everything has. If its
/// applications or the devices cannot be kept they go on with the file, or Plinth
/// opens it the next time if the user's choice cannot be: then it stays.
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
    let new = checked.package.assets.new_ones();
    let title = match head_of(&checked.package.yaml).title {
        Some(_) => None,
        // As much of it as a title can have.
        None => TemplateTitle::numbered(label_of(opened.key.as_deref()), None),
    };
    if let Some(title) = &title {
        checked.package.yaml = retitled(&checked.package.yaml, title.as_str())?;
    }
    let key = user
        .into_folder(name, &checked.texts(), &new)
        .map_err(not_written)?;
    checked.is_in(user, &key);
    let still = move_everywhere(places, Some(name), &key).err();
    let ((unchosen, put), unlocked) = {
        let mut panel = places.panel.lock().unwrap_or_else(PoisonError::into_inner);
        unlocking(&mut panel, |panel| {
            panel.become_copy(Some(name), &key, &checked.package, false)
        })
    };
    checked.unlocked |= unlocked;
    checked.put(put);
    checked.unlocked |= take_in_devices(places.panels, Some(name), &key, &checked.package);
    let left = match still.is_some() || unchosen.is_some() {
        true => None,
        // Somebody else may have taken it away already, and then it is not there.
        false => user
            .remove_file(name, opened.revision.text())
            .err()
            .filter(|_| !user.is_gone(name)),
    };
    Ok(SavedAs {
        key,
        title: title.map(|title| title.as_str().to_string()),
        pictures: std::mem::take(&mut checked.pictures),
        checked,
        still,
        left: left.map(not_written),
        unchosen,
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

/// Gives the template `to` to every application and every device that has `from`,
/// and keeps it: what cannot be kept of the ones does not stop the others. If
/// neither can, it tells of the applications.
fn move_everywhere<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    from: Option<&str>,
    to: &str,
) -> Result<(), (Vec<String>, StoreError)>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let applications = from.map_or(Ok(()), |from| move_applications(places, from, to));
    let devices = places.kept.rename_template(from, to).map_err(|error| {
        eprintln!("plinth: the devices go on with the template of before: {error}");
        (Vec::new(), error)
    });
    applications.and(devices)
}

/// Whether what was done to the panel of a device went well; if not, it keeps what
/// it had, and it is only said in the log.
fn is_on_device(put: Result<(), Refusal>) -> bool {
    if let Err(why) = &put {
        eprintln!("plinth: a device keeps the template it had: {why}");
    }
    put.is_ok()
}

/// Puts `package`, what the template `key` is now, on the devices that have it on
/// their panel. Returns whether that unlocked any.
fn put_in_devices(panels: &Panels, key: Option<&str>, package: &TemplatePackage) -> bool {
    let mut any_unlocked = false;
    for device in panels.showing(key) {
        device.change(Changed::Template, |panel| {
            if panel.template_name() != key {
                return false;
            }
            let (put, unlocked) = unlocking(panel, |panel| panel.put_edited(package));
            any_unlocked |= unlocked;
            is_on_device(put)
        });
    }
    any_unlocked
}

/// `package`, the template `to`, takes the place of `from` on every device that is
/// connected, also on one that has that of an application on its panel now.
/// Returns whether that unlocked any.
fn take_in_devices(
    panels: &Panels,
    from: Option<&str>,
    to: &str,
    package: &TemplatePackage,
) -> bool {
    let mut any_unlocked = false;
    for device in panels.all() {
        device.change(Changed::Template, |panel| {
            let is_shown = panel.template_name() == from;
            let is_choice = is_same_choice(panel.last_template(), from);
            let (put, unlocked) =
                unlocking(panel, |panel| panel.take_copy(from, to, package, is_choice));
            any_unlocked |= unlocked;
            is_on_device(put) && is_shown
        });
    }
    any_unlocked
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
    let folders = app.state::<TemplateFolders>();
    let store = app.state::<Arc<dyn ApplicationsStore>>();
    let places = Places {
        folders: &folders,
        store: store.as_ref(),
        follow: &app.state::<Mutex<AppFollow>>(),
        panel: &app.state::<Mutex<AppPanel>>(),
        panels: &app.state::<Panels>(),
        kept: &app.state::<KeptDevices>(),
        language: language_now(&app),
    };
    let asked = Asked {
        draft: &draft.into(),
        as_copy,
        folder: folder.as_deref(),
        pictures: &app.state::<NewPictures>().all(),
    };
    let saved = save_and_catch_up(
        &places,
        &all,
        key.as_deref(),
        (revision, base),
        asked,
        || catch_up_apart(&app),
    );
    let language = places.language;
    let saved = saved.map_err(|error| {
        let name = &folders.title_of(key.as_deref(), language);
        let error = &error;
        NotSavedDto::new(error, language.reason(&Failure::Edit { name, error }))
    })?;
    if key.as_deref() != Some(&saved.key) {
        // A template more, on the panel and maybe in some applications.
        let panel = app.state::<Mutex<AppPanel>>();
        rebuild_templates_menu(&app, &panel.lock().unwrap_or_else(PoisonError::into_inner));
        tell(&app, SETTINGS_CHANGED_EVENT);
    }
    tell(&app, PANEL_CHANGED_EVENT);
    Ok(SavedDto::of(saved, &folders, language))
}

/// What was saved, as the page has it open from then on.
struct NowOpen {
    key: String,
    number: u64,
    not_shown: Option<EditError>,
    still: Option<(Vec<String>, StoreError)>,
    pictures: BTreeMap<u64, String>,
    left: Option<EditError>,
    unchosen: Option<StoreError>,
    unlocked: bool,
}

/// What the page asks to save: what [`save_on`] takes besides the places.
#[derive(Clone, Copy)]
struct Asked<'a> {
    draft: &'a EditTemplate,
    as_copy: bool,
    folder: Option<&'a str>,
    pictures: &'a BTreeMap<u64, Arc<NewPicture>>,
}

/// [`save_in_turn`], and then `catch_up`, with the turn let go, if that unlocked a
/// panel: what the lock kept waiting comes, as when a press unlocks it.
fn save_and_catch_up<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    all: &OpenedTemplates,
    key: Option<&str>,
    numbers: (u64, u64),
    asked: Asked<'_>,
    catch_up: impl FnOnce(),
) -> Result<NowOpen, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let saved = save_in_turn(places, all, key, numbers, asked)?;
    if saved.unlocked {
        catch_up();
    }
    Ok(saved)
}

/// [`save_on`], for the draft of the template `key` the page has open in `all`
/// by the numbers of its text and of the one the draft is made of, and keeps
/// what was saved. All of it is in one turn, so one that waited for a new title
/// sees the text with it, and one that comes after has this one.
fn save_in_turn<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    all: &OpenedTemplates,
    key: Option<&str>,
    (revision, base): (u64, u64),
    asked: Asked<'_>,
) -> Result<NowOpen, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    in_turn(|| {
        let opened = all.get(key, revision, base)?;
        let SavedAs {
            key,
            title,
            mut checked,
            still,
            pictures,
            left,
            unchosen,
        } = save_on(
            places,
            &opened,
            asked.draft,
            asked.as_copy,
            asked.folder,
            asked.pictures,
        )
        .inspect_err(|error| {
            if matches!(error, EditError::HalfSaved { .. }) {
                left_by_half(places.folders, all, revision, &opened);
            }
        })?;
        let not_shown = checked.not_shown.take();
        let title = title.as_deref();
        Ok(NowOpen {
            unlocked: checked.unlocked,
            number: keep_saved(all, revision, &opened, checked, &key, title),
            key,
            not_shown,
            still,
            pictures,
            left,
            unchosen,
        })
    })
}

/// The one of number `from` is, from now on, what there is of it in its files, where only the template is as
/// `opened` has it.
fn left_by_half(folders: &TemplateFolders, all: &OpenedTemplates, from: u64, opened: &Opened) {
    let name = own_name(opened.key.as_deref());
    let now = name.and_then(|name| folders.user.read(name).ok());
    let now = now.filter(|now| now.yaml == opened.revision.text());
    if let Some(now) = now {
        all.half_saved(from, &opened.revision, Revision::read(&now));
    }
}

/// Keeps `checked`, saved as the template `key` from the draft of `opened`, the
/// one of number `from`.
fn keep_saved(
    all: &OpenedTemplates,
    from: u64,
    opened: &Opened,
    checked: Checked,
    key: &str,
    title: Option<&str>,
) -> u64 {
    let unread = Revision::read(&checked.package);
    let revision = Revision::of(checked.texts()).with_unread_of(&unread);
    let saved = Opened {
        key: Some(key.to_string()),
        base: revision.clone(),
        revision,
        assets: checked.package.assets,
        languages: opened.languages.clone(),
        template: checked.template,
        own: checked.own,
    };
    all.saved(from, saved, title)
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
    use plinth_application::{
        AppName, BackgroundOf, EditPart, EditWidget, Front, FrontApp, Run, StoreProblem,
        WidgetRead, STEADY,
    };
    use plinth_domain::testing::{choice, word};
    use plinth_domain::{MemoryUnit, ParamValue, WidgetName};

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
    use crate::device_desk::{self, follows, has, is_running, next_page, page_of, Has, Paired};
    use crate::library::{create_on, duplicate_on, forget_on, rename_on, to_delete, LibraryError};
    use crate::panel::NavIntentDto;
    use crate::panels::{settle_device, Changed};
    use crate::templates::{check_template, pick_startup_template, titled};
    use crate::tray::{templates_menu_for, MenuLine};

    /// The buttons with a widget.
    mod widgets;

    const TEMPLATE: &str = include_str!("../tests/fixtures/templates/editor.yaml");
    const STATES: &str = include_str!("../tests/fixtures/templates/editor-states.yaml");
    const TOGGLES: &str = include_str!("../tests/fixtures/templates/editor-toggles.yaml");

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// The template of the tests in the user's folder, as `mine.yaml`, and on a
    /// panel.
    struct Bench {
        root: std::path::PathBuf,
        folders: TemplateFolders,
        panel: Arc<Mutex<TestPanel>>,
        all: OpenedTemplates,
        store: Box<dyn ApplicationsStore>,
        follow: Mutex<AppFollow>,
        /// None, until the test says which ones.
        devices: Paired,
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
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            Self {
                devices: Paired::new(&folders, &[]),
                folders,
                root,
                panel: Arc::new(Mutex::new(panel)),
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
            reads: None,
            own_pace: false,
            widget: None,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            apart: Vec::new(),
            on_panel: OnPanel::Shown,
        };
        let mut all = plain("all", 0, key("m"));
        all.cell.row_span = 2;
        all.label_language = LanguageTag::parse("es").ok();
        all.keys_language = LanguageTag::parse("es").ok();
        all.changes_every_language = true;
        // Of each gesture, in another language, on its own and as what is shown.
        let apart = |gesture, language: Option<&str>, shown, does: &str| EditApart {
            gesture,
            language: language.and_then(|tag| LanguageTag::parse(tag).ok()),
            shown,
            action: EditAction::App(does.into()),
        };
        all.apart = vec![
            apart(EditGesture::Tap, Some("en"), true, "app.home"),
            apart(EditGesture::LongPress, None, false, "app.back"),
            apart(EditGesture::DoubleTap, Some("pt-BR"), false, "app.home"),
        ];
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
        light.reads = Some((WidgetRead::Memory, MemoryUnit::Gb));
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
        let mut meter = plain("meter", 5, None);
        meter.shows = true;
        meter.widget = Some(EditWidget {
            name: WidgetName::new("performance-meter").unwrap(),
            look: Some(word("gauge")),
            params: BTreeMap::from([
                (word("measure"), choice("memory")),
                (word("round"), ParamValue::Flag(true)),
                (word("steps"), ParamValue::Number(-3)),
            ]),
            hide_value: true,
        });
        let mut lock = plain("lock", 0, None);
        lock.place = Place::Sidebar;
        EditTemplate {
            pages: vec![
                EditPage {
                    place: page(None, "main"),
                    name: Some("Main".into()),
                    name_language: LanguageTag::parse("en").ok(),
                    rows: 2,
                    cols: 6,
                    min_rows: 1,
                    min_cols: 6,
                    background: None,
                },
                EditPage {
                    place: page(Some("raid"), "marks"),
                    name: None,
                    name_language: None,
                    rows: 1,
                    cols: 1,
                    min_rows: 0,
                    min_cols: 0,
                    background: Some(Picture::File("img/marks.png".into())),
                },
            ],
            folders: vec![EditFolder {
                id: "raid".into(),
                name: Some("Raid".into()),
                name_language: LanguageTag::parse("es").ok(),
                after_press: AfterPress::Stay,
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
                meter,
                lock,
            ],
            theme: EditTheme {
                base: Some("neon".into()),
                own: 3,
            },
            background: Some(Picture::File("img/stone.png".into())),
            panel_background: Some(Picture::New(8)),
            long_press_ms: 400,
            double_tap_ms: 300,
            widget_looks: {
                let parts = [
                    (word("signal"), EditPart::Colour("#7dffa080".into())),
                    (word("glass"), EditPart::Image(Picture::New(9))),
                    (word("turn"), EditPart::Time(2500)),
                ];
                let looks = [(word("radar"), parts.into())];
                let name = WidgetName::new("performance-meter").unwrap();
                [(name, looks.into())].into()
            },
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

    /// [`TEMPLATE`] with a picture of its own, and a title.
    fn pictured() -> String {
        let yaml = TEMPLATE.replace(r#"icon: "lucide:sword""#, r#"image: "img/sword.svg""#);
        assert_ne!(yaml, TEMPLATE);
        titled(&yaml, r#""Editor""#)
    }

    /// `yaml`, that of [`pictured`], in the copy called `Editor n`.
    fn copied(yaml: &str, n: u32) -> String {
        with(yaml, r#""Editor""#, &format!(r#""Editor {n}""#))
    }

    /// What `yaml` says, called `title`.
    fn called(yaml: &str, title: &str) -> serde_json::Value {
        let mut said = said(yaml);
        said["metadata"]["name"] = title.into();
        said
    }

    // The template of Plinth of these tests has a title, as all of them have now:
    // a copy is called after it, with the first number that is free, and so is
    // its folder. Before, both had the name of the folder of Plinth's.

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
                devices: Paired::new(&folders, &[]),
                folders,
                panel: Arc::new(Mutex::new(panel)),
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
                panels: &self.devices.panels,
                kept: &self.devices.kept,
                language: UiLanguage::English,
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
            assert_eq!(dto.copy_name.as_deref(), Some("Editor 2"), "{as_copy}");

            let saved = bench.save_as(&opened, &with_h(&opened), as_copy).unwrap();

            assert_eq!(files_in(&bench.root.join("builtin")), plinths, "{as_copy}");
            assert_eq!(saved.key, "Editor 2/", "{as_copy}");
            assert_eq!(saved.still, None, "{as_copy}");
            assert_eq!(bench.mine(), ["Editor 2/", "mine.yaml"], "{as_copy}");
            let copy = bench.folders.read("Editor 2/").unwrap();
            assert_eq!(copy.yaml, copied(&h_on_map(&pictured()), 2), "{as_copy}");
            let picture = bench.root.join("user/Editor 2/img/sword.svg");
            assert_eq!(std::fs::read_to_string(picture).unwrap(), SWORD);

            // The panel has the copy, which is the user's choice now.
            assert_eq!(bench.shown().as_deref(), Some("Editor 2/"), "{as_copy}");
            let wanted = plinth_infra::key_names::parse_chord("h").unwrap();
            assert_eq!(bench.keys_of_map(), [wanted], "{as_copy}");
            assert_eq!(bench.chosen().as_deref(), Some("Editor 2/"), "{as_copy}");
        }
    }

    #[test]
    fn the_copy_says_its_name_before_it_is_made() {
        let bench = Bench::showing("name", Some(PLINTHS), None, &[]);
        std::fs::create_dir_all(bench.root.join("user/Editor 2")).unwrap();
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.copy_name.as_deref(), Some("Editor 3"));
        // To open it makes nothing.
        assert_eq!(bench.mine(), ["mine.yaml"]);
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(saved.key, "Editor 3/");

        // From then on it is one of the user's, written where it is.
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.key.as_deref(), Some("Editor 3/"));
        assert_eq!((dto.own, dto.copy_name), (true, None));
        let mut draft = opened.template.clone();
        button(&mut draft, "build").tap = key("n");
        let saved = bench.save_as(&opened, &draft, false).unwrap();
        assert_eq!(saved.key, "Editor 3/");
        assert_eq!(bench.mine(), ["Editor 3/", "mine.yaml"]);
        assert_eq!(
            bench.folders.read("Editor 3/").unwrap().yaml,
            copied(&h_on_map(&pictured()), 3).replace(r#"keys: "b""#, r#"keys: "n""#)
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
            association("game.exe", "The game", "Editor 2/"),
            association("chat.exe", "The chat", "mine.yaml"),
            association("notes.exe", "The notes", "Editor 2/"),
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
        assert_eq!(bench.shown().as_deref(), Some("Editor 2/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine.yaml"));
        assert!(bench.go_to(None));
        assert_eq!(bench.shown().as_deref(), Some("mine.yaml"));
        assert!(bench.go_to(Some("game.exe")));
        assert_eq!(bench.shown().as_deref(), Some("Editor 2/"));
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
        assert_eq!(bench.follow.lock().unwrap().wanted(), Some("Editor 2/"));
        assert_eq!(bench.shown().as_deref(), Some("Editor 2/"));
        assert!(!settle());
        // The chat has the copy for its own, and keeps what it kept.
        bench.go_to(Some("chat.exe"));
        let follow = bench.follow.lock().unwrap();
        assert_eq!(follow.owner().unwrap().template, "Editor 2/");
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

        assert_eq!(saved.key, "Editor 2/");
        let still = vec!["The game".to_string(), "The notes".to_string()];
        assert_eq!(saved.still, Some((still, Unwritable::why())));
        let copy = bench.folders.read("Editor 2/").unwrap();
        assert_eq!(copy.yaml, copied(&h_on_map(&pictured()), 2));
        assert_eq!(bench.shown().as_deref(), Some("Editor 2/"));
        assert_eq!(bench.chosen().as_deref(), Some("Editor 2/"));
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
        assert_eq!(startup.name.as_deref(), Some("Editor 2/"));
        assert_eq!(startup.refused, None);
        assert_eq!(startup.package.yaml, copied(&h_on_map(&pictured()), 2));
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
            assert_eq!(bench.chosen().as_deref(), Some("Editor 2/"), "{last}");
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

        assert_eq!(saved.key, "Editor 2/");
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
        assert_eq!(bench.shown().as_deref(), Some("Editor 2/"));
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
        assert_eq!(entries(), [entry("Editor", true), entry("mine", false)]);

        bench.save_as(&opened, &with_h(&opened), false).unwrap();

        // The one of Plinth, and then the user's, none of them marked as invalid.
        assert_eq!(
            entries(),
            [
                entry("Editor", false),
                entry("Editor 2", true),
                entry("mine", false)
            ]
        );
    }

    #[test]
    fn the_embedded_template_is_copied() {
        let bench = Bench::showing("embedded", None, None, &[]);
        let (dto, opened) = bench.open_shown();
        assert_eq!((dto.key, dto.own), (None, false));
        // As it is called itself, which is not as the `desktop/` it stands for: that
        // title is one of Plinth's, so the copy has the next one.
        let title = dto.copy_name.expect("it goes to a copy");
        assert_eq!(title, "Desktop 2");
        let spanish = UiLanguage::Spanish;
        let in_spanish = open_on(&bench.folders, &bench.panel, &bench.all, spanish).unwrap();
        assert_eq!(in_spanish.copy_name.as_deref(), Some("Escritorio 2"));
        let mut draft = opened.template.clone();
        button(&mut draft, "volume_up").tap = key("h");

        let saved = bench.save_as(&opened, &draft, false).unwrap();

        assert_eq!(saved.key, format!("{title}/"));
        let wanted = with(
            DESKTOP_FALLBACK_TEMPLATE,
            r#"keys: "volumeup""#,
            r#"keys: "h""#,
        );
        let copy = bench.folders.read(&saved.key).unwrap().yaml;
        assert_eq!(said(&copy), called(&wanted, &title));
        assert_eq!(bench.shown(), Some(saved.key.clone()));
        assert_eq!(bench.chosen(), Some(saved.key));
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
        // The one it is a copy of has no title, and goes by its file.
        assert_eq!(said(&copy.yaml), called(&h_on_map(TEMPLATE), "mine 2"));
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
            reads: None,
            own_pace: false,
            widget: None,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            apart: Vec::new(),
            on_panel: OnPanel::Shown,
        }
    }

    fn root_page(page: &str) -> Place {
        Place::Page {
            folder: None,
            page: page.into(),
        }
    }

    fn page_in(folder: &str, page: &str) -> Place {
        Place::Page {
            folder: Some(folder.into()),
            page: page.into(),
        }
    }

    fn emptied(place: Place, name: &str) -> EditError {
        EditError::EmptyPage {
            place,
            name: name.into(),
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

    /// Checks `draft` on the panel of `bench`.
    fn judge(bench: &Bench, opened: &Opened, draft: &EditTemplate) -> Result<(), EditError> {
        let situation = Situation::of(&*bench.panel.lock().unwrap());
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
        // It says where the page is too, which is how the window finds it: its name can be that of another.
        let combat = || emptied(root_page("combat"), "Combat");

        let draft = without(&opened.template, &["attack"]);
        assert_eq!(judge(&bench, &opened, &draft), Err(combat()));
        assert_eq!(bench.save(&opened, &draft).unwrap_err(), combat());
        assert_eq!(bench.file(), TEMPLATE);

        // It is said before anything else that is wrong too.
        let mut unnamed = draft.clone();
        button(&mut unnamed, "map").label = String::new();
        assert_eq!(judge(&bench, &opened, &unnamed), Err(combat()));
        // The folder has no way back either.
        let draft = without(&opened.template, &["wolf", "back"]);
        let marks = emptied(page_in("raid", "marks"), "Marks");
        assert_eq!(judge(&bench, &opened, &draft), Err(marks));
        // Taken to another page, it leaves its own as empty.
        let mut moved = opened.template.clone();
        let attack = button(&mut moved, "attack");
        attack.place = root_page("menus");
        attack.cell.col = 2;
        assert_eq!(judge(&bench, &opened, &moved), Err(combat()));

        assert_eq!(
            told(&combat()),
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
            judge(&bench, &opened, &without(&opened.template, &["attack"])),
            Err(emptied(root_page("combat"), "combat"))
        );
    }

    #[test]
    fn the_only_way_in_stays() {
        let bench = Bench::new("way-in", TEMPLATE);
        let (_, opened) = bench.open();
        let no_way = EditError::NoWayIn("Raid".into());
        let mut draft = without(&opened.template, &["open_raid"]);
        assert_eq!(judge(&bench, &opened, &draft), Err(no_way.clone()));
        // With another one it can go.
        button(&mut draft, "build").long_press =
            Some(EditAction::App("app.open_folder:raid".into()));
        assert_eq!(judge(&bench, &opened, &draft), Ok(()));
        // What it does counts as much as whether it is there.
        let mut draft = opened.template.clone();
        button(&mut draft, "open_raid").tap = key("r");
        assert_eq!(judge(&bench, &opened, &draft), Err(no_way.clone()));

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
        assert_eq!(judge(&bench, &opened, &draft), Err(no_way.clone()));
        // One in the sidebar is a way back from every page.
        let mut home = new_button("button_1", Place::Sidebar, 1, 0);
        home.tap = Some(EditAction::App("app.home".into()));
        draft.buttons.push(home);
        assert_eq!(judge(&bench, &opened, &draft), Ok(()));

        assert_eq!(
            told(&no_way),
            (
                "no-way-out",
                "There would be no way back from the folder `Raid`.".into()
            )
        );
    }

    /// Only the first one is told, so the page puts a way in or out where the draft had none already, to ask about what a
    /// change cuts off: in a row more if there is no gap, since that it does not fit is said after.
    #[test]
    fn a_second_folder_cut_off_is_told_once_the_first_has_a_way() {
        let bench = Bench::new("second-cut", TEMPLATE);
        let (_, opened) = bench.open();
        let mut both = opened.template.clone();
        let (deck, inside) = (both.pages[0].place.clone(), page_in("vault", "chest"));
        both.folders.push(EditFolder {
            id: "vault".into(),
            name: Some("Vault".into()),
            name_language: None,
            after_press: AfterPress::Close,
            parent: None,
        });
        both.pages.push(new_page(inside.clone(), 1, 1));
        let mut leave = new_button("leave", inside, 0, 0);
        leave.tap = Some(EditAction::App("app.back".into()));
        both.buttons.push(leave);
        let in_raid = |place: &&Place| matches!(place, Place::Page { folder: Some(folder), .. } if folder == "raid");
        let mut places = both.pages.iter().map(|page| &page.place);
        let raid = places.find(in_raid).unwrap().clone();
        // Nothing opens `Vault`, and that of `Raid` sends a key.
        button(&mut both, "open_raid").tap = key("r");
        let first = judge(&bench, &opened, &both);
        assert_eq!(first, Err(EditError::NoWayIn("Raid".into())));

        let mut way = new_button("button_1", deck, 40, 0);
        way.tap = Some(EditAction::App("app.open_folder:raid".into()));
        both.pages[0].rows = 41;
        both.buttons.push(way.clone());
        let second = judge(&bench, &opened, &as_sent(&both));
        assert_eq!(second, Err(EditError::NoWayIn("Vault".into())));

        // The same of a way out, behind one that is there no more.
        way.id = "button_2".into();
        way.cell.col = 1;
        way.tap = Some(EditAction::App("app.open_folder:vault".into()));
        both.pages[0].cols = both.pages[0].cols.max(2);
        both.buttons.push(way);
        let mut out = without(&both, &["back", "leave"]);
        let mut some = new_button("coin", page_in("vault", "chest"), 0, 0);
        some.tap = key("c");
        out.buttons.push(some);
        let first = judge(&bench, &opened, &as_sent(&out));
        assert_eq!(first, Err(EditError::NoWayOut("Raid".into())));
        let mut back = new_button("button_3", raid, 40, 0);
        back.tap = Some(EditAction::App("app.back".into()));
        let place = back.place.clone();
        let its = out.pages.iter_mut().find(|page| page.place == place);
        its.unwrap().rows = 41;
        out.buttons.push(back);
        let second = judge(&bench, &opened, &as_sent(&out));
        assert_eq!(second, Err(EditError::NoWayOut("Vault".into())));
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
            assert_eq!(judge(&bench, &opened, &draft), Err(error));
        }
    }

    // --- Saved without the button that unlocks the panel ---

    /// Presses the lock of `panel`.
    fn turn_the_lock(panel: &Mutex<TestPanel>) {
        let mut panel = panel.lock().unwrap();
        let seen = panel.render().view.key;
        let tap = plinth_domain::Gesture::Tap;
        panel.press("lock", &seen, false, tap).unwrap();
    }

    /// The three ways of saving the template on the panel: over it, in a copy and
    /// as a folder. The template there is, whether it goes to a picture, and the
    /// key it has then.
    const WAYS: [(&str, bool, &str); 3] = [
        ("mine.yaml", false, "mine.yaml"),
        (PLINTHS, false, "Editor 2/"),
        ("mine.yaml", true, "mine/"),
    ];

    /// The template `shown`, opened, without the buttons `gone`, saved in one of
    /// [`WAYS`], and how many times that asked to catch up.
    fn save_without(
        bench: &Bench,
        gone: &[&str],
        pictured: bool,
        catch_up: impl FnOnce(),
    ) -> NowOpen {
        let (dto, opened) = bench.open_shown();
        let (mut draft, mut pictures) = (opened.template.clone(), BTreeMap::new());
        if pictured {
            draft = with_image(&opened, "map");
            pictures = chosen(7, fire());
        }
        let asked = Asked {
            draft: &without(&draft, gone),
            as_copy: false,
            folder: Some("mine"),
            pictures: &pictures,
        };
        let numbers = (dto.revision, dto.revision);
        let key = dto.key.as_deref();
        save_and_catch_up(&places_of(bench), &bench.all, key, numbers, asked, catch_up).unwrap()
    }

    #[test]
    fn a_locked_panel_is_unlocked_by_what_is_saved_without_its_button() {
        for (shown, pictured, key) in WAYS {
            for (gone, stays) in [("lock", false), ("build", true)] {
                let bench = Bench::showing("saved-lock", Some(shown), Some(shown), &[]);
                turn_the_lock(&bench.panel);
                let asked = std::cell::Cell::new(false);

                let saved = save_without(&bench, &[gone], pictured, || asked.set(true));

                assert_eq!((saved.key.as_str(), saved.not_shown), (key, None), "{gone}");
                assert_eq!(bench.shown().as_deref(), Some(key));
                assert_eq!(
                    bench.panel.lock().unwrap().is_locked(),
                    stays,
                    "{key}, {gone}"
                );
                assert_eq!(asked.get(), !stays, "{key}, {gone}");
                // It can go from the panel again, if it is unlocked.
                let panel = bench.panel.lock().unwrap();
                let goes = to_delete(&bench.folders, &panel, key);
                assert_eq!(goes == Err(LibraryError::Locked), stays, "{key}, {gone}");
            }
        }
    }

    /// The application in use changed while the panel was locked: its template
    /// comes once the save has unlocked it, and not before.
    #[test]
    fn what_unlocks_the_panel_as_it_is_saved_brings_what_waited() {
        for (shown, pictured, key) in WAYS {
            for (gone, stays) in [("lock", false), ("build", true)] {
                let game = [association("game.exe", "The game", "game.yaml")];
                let bench = Bench::showing("saved-waits", Some(shown), Some(shown), &game);
                std::fs::write(bench.root.join("user/game.yaml"), TEMPLATE).unwrap();
                turn_the_lock(&bench.panel);
                assert!(!bench.go_to(Some("game.exe")), "locked, it waits");

                save_without(&bench, &[gone], pictured, || {
                    // With the turn and every lock let go, as another thread needs them.
                    in_turn(|| {
                        let mut follow = bench.follow.try_lock().unwrap();
                        let mut panel = bench.panel.try_lock().unwrap();
                        assert_eq!(panel.template_name(), Some(key));
                        assert!(settle_panel(&bench.folders, &mut follow, &mut *panel));
                    });
                });

                let on_panel = if stays { key } else { "game.yaml" };
                assert_eq!(bench.shown().as_deref(), Some(on_panel), "{key}, {gone}");
            }
        }
    }

    /// Its display came back while the panel was locked, with the template the user
    /// chose: the save that unlocks it leaves it waiting, for the displays to be
    /// followed then.
    #[test]
    fn what_unlocks_the_panel_as_it_is_saved_leaves_the_display_waiting() {
        let large = crate::window::MonitorInfo {
            id: Some("large".into()),
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
            scale: 1.0,
            primary: true,
        };
        for (shown, pictured, key) in WAYS {
            for (gone, stays) in [("lock", false), ("build", true)] {
                let chosen = Some("big.yaml");
                let bench = Bench::showing("saved-display", Some(shown), chosen, &[]);
                let big = crate::templates::columns_template(20);
                std::fs::write(bench.root.join("user/big.yaml"), big).unwrap();
                let follow = || {
                    let mut apps = bench.follow.lock().unwrap();
                    let mut panel = bench.panel.lock().unwrap();
                    let displays = std::slice::from_ref(&large);
                    crate::displays::follow_panel(&bench.folders, &mut apps, &mut *panel, displays)
                        .unwrap();
                };
                let waits = || bench.panel.lock().unwrap().is_held_back();
                bench
                    .panel
                    .lock()
                    .unwrap()
                    .set_display(plinth_application::ports::DisplayPrefs {
                        monitor: large.id.clone(),
                        full_screen: true,
                    });
                turn_the_lock(&bench.panel);
                follow();
                assert!(waits(), "locked, it waits");

                let saved = save_without(&bench, &[gone], pictured, || {});

                assert_eq!(saved.unlocked, !stays, "{key}, {gone}");
                assert_eq!(bench.shown().as_deref(), Some(key));
                assert!(waits(), "{key}, {gone}: it still waits");
                follow();
                let on_panel = if stays { key } else { "big.yaml" };
                assert_eq!(bench.shown().as_deref(), Some(on_panel), "{key}, {gone}");
                assert_eq!(waits(), stays);
            }
        }
    }

    /// The lock goes to a page: on the one on screen it can still be taken off, and
    /// on another one it cannot, here and on a device.
    #[test]
    fn a_lock_moved_where_nobody_gets_to_it_goes_off() {
        for (page, stays) in [("main", true), ("more", false)] {
            let bench = with_devices("devices-lock-moved", "mine.yaml", &[has("mine.yaml")]);
            // What it is read from: the compiled one of the bench is another.
            let package = bench.folders.read("mine.yaml").unwrap();
            bench.panel.lock().unwrap().put_edited(&package).unwrap();
            let device = bench.devices.device(1);
            turn_the_lock(&bench.panel);
            {
                let mut panel = device.lock();
                let seen = panel.render().view.key;
                let tap = plinth_domain::Gesture::Tap;
                panel.press("lock", &seen, false, tap).unwrap();
            }
            let (_, opened) = bench.open_shown();
            let mut draft = without(&opened.template, &["lock"]);
            let mut lock = new_button("button_1", root_page(page), 1, 1);
            lock.tap = Some(EditAction::App("app.toggle_lock".into()));
            draft.buttons.push(lock);
            for page in &mut draft.pages {
                (page.rows, page.cols) = (2, 2);
            }

            let saved = bench.save_as(&opened, &draft, false).unwrap();

            assert_eq!(bench.panel.lock().unwrap().is_locked(), stays, "{page}");
            assert_eq!(device.lock().is_locked(), stays, "{page}, on a device");
            assert_eq!(saved.checked.unlocked, !stays, "{page}");
        }
    }

    /// Keeps the applications, and the panel is locked by a press as it does.
    struct LockedMeanwhile {
        inside: InMemoryApplications,
        panel: Arc<Mutex<TestPanel>>,
    }

    impl ApplicationsStore for LockedMeanwhile {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            self.inside.load()
        }

        fn save(&self, all: &[Association]) -> Result<(), StoreError> {
            turn_the_lock(&self.panel);
            self.inside.save(all)
        }
    }

    /// Between the draft being checked and the panel having it, somebody locks it:
    /// written over there is nothing to wait for in between.
    #[test]
    fn a_lock_put_on_as_it_is_saved_goes_too() {
        for (shown, pictured, key) in &WAYS[1..] {
            for (gone, stays) in [("lock", false), ("build", true)] {
                let game = [association("game.exe", "The game", shown)];
                let mut bench = Bench::showing("saved-race", Some(shown), Some(shown), &game);
                bench.store = Box::new(LockedMeanwhile {
                    inside: InMemoryApplications::new(game.to_vec()),
                    panel: Arc::clone(&bench.panel),
                });
                let asked = std::cell::Cell::new(false);

                save_without(&bench, &[gone], *pictured, || asked.set(true));

                assert_eq!(bench.shown().as_deref(), Some(*key));
                assert_eq!(
                    bench.panel.lock().unwrap().is_locked(),
                    stays,
                    "{key}, {gone}"
                );
                assert_eq!(asked.get(), !stays, "{key}, {gone}");
            }
        }
    }

    /// Undone to when it had no lock, it is as any other save without one; and
    /// the button that comes back does not lock it.
    #[test]
    fn undoing_what_was_saved_unlocks_the_panel_too() {
        let bench = Bench::new("undo-lock", TEMPLATE);
        let (dto, opened) = bench.open();
        let save = |revision, base, draft: &EditTemplate| {
            let asked = Asked {
                draft,
                as_copy: false,
                folder: None,
                pictures: &BTreeMap::new(),
            };
            let key = Some("mine.yaml");
            save_in_turn(&places_of(&bench), &bench.all, key, (revision, base), asked).unwrap()
        };
        let is_locked = || bench.panel.lock().unwrap().is_locked();
        let first = dto.revision;
        let without_it = without(&opened.template, &["lock"]);
        let second = save(first, first, &without_it).number;
        // Undone: the button is back.
        let third = save(second, first, &opened.template);
        assert!(!is_locked() && !third.unlocked);
        turn_the_lock(&bench.panel);

        // Done again: it goes, and the lock with it.
        let fourth = save(third.number, second, &without_it);
        assert!(!is_locked() && fourth.unlocked);

        let fifth = save(fourth.number, first, &opened.template);
        assert!(
            !is_locked() && !fifth.unlocked,
            "it is back, and locks nothing"
        );
    }

    /// The fake backend of the UI decides as the panel does when a save leaves the
    /// lock out of reach: `ui/src/testing/fakeConformance.test.ts` saves each of
    /// these drafts, from the place the moves lead to.
    #[test]
    fn the_fake_backend_unlocks_as_the_panel_does() {
        const LOCK: &str = r#"action: "app.toggle_lock""#;
        const FREE: &str = "disabled_when_locked: false";
        let page = |id: &str, buttons: &[(&str, &str)]| {
            let mut yaml = format!("  - id: {id}\n    components:\n");
            for (col, (id, does)) in buttons.iter().enumerate() {
                yaml += &format!(
                    "      - {{ id: {id}, position: {{ row: 0, col: {col} }}, label: \"{id}\", {does} }}\n"
                );
            }
            yaml
        };
        let goes = |to: &str| format!(r#"action: "app.{to}""#);
        let free = |to: &str| format!("{}, {FREE}", goes(to));
        // `one` with `one_does`; `two` with the lock; and the folder `in`, whose
        // second page has `last_does` beside the way back.
        let template = |one: &[(&str, &str)], two: &[(&str, &str)], last: &[(&str, &str)]| {
            let opens = goes("open_folder:in");
            let back = free("back");
            let one = [&[("opens", opens.as_str())], one].concat();
            let two = [&[("key", r#"keys: "k""#)], two].concat();
            let last = [&[("back", back.as_str())], last].concat();
            let first = page("first", &[("first_back", &goes("back"))]);
            let inside = (first + &page("last", &last)).replace("\n", "\n    ");
            format!(
                "schema_version: \"1.0\"\nmetadata: {{ game: \"Demo\", version: \"1\", author: \"plinth\" }}\npages:\n{}{}folders:\n  - id: in\n    after_press: stay\n    pages:\n    {}\nsidebar: {{ default_side: right, components: [] }}\n",
                page("one", &one),
                page("two", &two),
                inside.trim_end(),
            )
        };
        let swipes = |yaml: String| format!("swipe_disabled_when_locked: false\n{yaml}");
        let (next, blocked) = (free("next_page"), goes("next_page"));
        let steps = |rule: &str| format!(r#"steps: [{{ keys: "m" }}, {{ {} }}]{rule}"#, blocked);
        let (steps_free, steps_blocked) = (steps(&format!(", {FREE}")), steps(""));
        let held = format!(r#"keys: "m", long_press: {{ {blocked} }}, {FREE}"#);
        let shows = format!(
            r#"{steps_free}, show: {{ source: system.cpu, states: [{{ when: {{ above: 80 }}, keys: "x" }}] }}"#
        );
        let lock = [("lock", LOCK)];
        let look = "show: { source: self.toggle, states: [{ value: on, tone: warning }] }";
        let (its, kept_off) = (
            format!("{LOCK}, {look}"),
            format!("{}, {look}", goes("toggle_mouse_guard")),
        );
        let (dressed, mouse) = ([("lock", its.as_str())], [("mouse", kept_off.as_str())]);
        let to_two = free("go_to_page:two");
        let in_the_bar = |yaml: String, button: &str| {
            let bar = format!("components: [{{ id: bar, position: {{ row: 0, col: 0 }}, label: \"bar\", {button} }}] }}");
            yaml.replace("components: [] }", &bar)
        };
        let root: &[&str] = &[];
        let last: &[&str] = &["open", "next"];
        let all = [
            ("no lock at all", template(&[], &[], &[]), root),
            ("on the page on screen", template(&lock, &[], &[]), root),
            (
                "in the sidebar",
                in_the_bar(template(&[], &[], &[]), LOCK),
                last,
            ),
            (
                "on the page on screen, with another look while it is on",
                template(&dressed, &[], &[]),
                root,
            ),
            (
                "on another page, with another look while it is on",
                swipes(template(&[], &dressed, &[])),
                root,
            ),
            (
                "only the mouse, with another look while it is on",
                template(&mouse, &[], &[]),
                root,
            ),
            ("on another page", template(&[], &lock, &[]), root),
            (
                "on another page, with swipes",
                swipes(template(&[], &lock, &[])),
                root,
            ),
            (
                "on another page, by a button",
                template(&[("go", &next)], &lock, &[]),
                root,
            ),
            (
                "by a button the lock blocks",
                template(&[("go", &blocked)], &lock, &[]),
                root,
            ),
            (
                "by steps",
                template(&[("go", &steps_free)], &lock, &[]),
                root,
            ),
            (
                "by steps the lock blocks",
                template(&[("go", &steps_blocked)], &lock, &[]),
                root,
            ),
            (
                "by a long press",
                template(&[("go", &held)], &lock, &[]),
                root,
            ),
            (
                "by a tap that changes",
                template(&[("go", &shows)], &lock, &[]),
                root,
            ),
            (
                "by the sidebar",
                in_the_bar(template(&[], &lock, &[]), &to_two),
                last,
            ),
            ("in the folder, seen", template(&[], &[], &lock), last),
            (
                "in the folder, not open",
                swipes(template(&[], &[], &lock)),
                root,
            ),
            ("under the folder", template(&lock, &[], &[]), last),
            (
                "under it and further",
                template(&[("go", &next)], &lock, &[]),
                last,
            ),
            (
                "out of the folder",
                template(&[], &lock, &[("out", &to_two)]),
                last,
            ),
        ];
        let cases: Vec<serde_json::Value> = all
            .iter()
            .map(|(name, yaml, moves)| {
                let package = TemplatePackage::single_file(yaml);
                // As it was before: the same, with a lock always in sight.
                let before = match yaml.contains("components: [] }") {
                    true => in_the_bar(yaml.clone(), LOCK),
                    false => yaml.replace(&to_two, LOCK),
                };
                let bench = Bench::new("fake-unlocks", &before);
                let mut panel = bench.panel.lock().unwrap();
                for step in *moves {
                    let intent = match *step {
                        "open" => NavIntentDto::OpenFolder {
                            folder: "in".into(),
                        },
                        _ => NavIntentDto::NextPage,
                    };
                    panel.navigate(&intent).expect(name);
                }
                let seen = panel.render().view.key;
                let tap = plinth_domain::Gesture::Tap;
                panel.press("bar", &seen, false, tap).expect(name);
                assert!(panel.is_locked(), "{name}");
                panel.put_edited(&package).expect(name);
                let template = open(&package, &EditLanguages::default()).unwrap().template;
                let loaded = panel.loaded_template();
                let rules: BTreeMap<&str, bool> = loaded
                    .views()
                    .flat_map(|view| view.page().components())
                    .chain(&loaded.sidebar().components)
                    .filter_map(|one| Some((one.id.as_str(), one.disabled_when_locked?)))
                    .collect();
                serde_json::json!({
                    "name": name,
                    "moves": moves,
                    "swipes": yaml.starts_with("swipe"),
                    "lockRules": rules,
                    "draft": EditTemplateDto::from(template),
                    "stays": panel.is_locked(),
                })
            })
            .collect();
        let stay = cases.iter().filter(|case| case["stays"] == true).count();
        assert_eq!((stay, cases.len()), (13, 20));
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/testing/fixtures/unlocking.json"
        );
        let sent = serde_json::Value::from(cases);
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&sent).unwrap();
            std::fs::write(path, format!("{text}\n")).unwrap();
        }
        let shared: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(sent, shared, "run it with PLINTH_UPDATE_FIXTURES=1");
    }

    // --- Undoing what was saved ---

    /// A template with all a button can have and the editor does not know,
    /// written as people write it: comments, blank lines and quotes of both
    /// kinds.
    const DRESSED: &str = r##"schema_version: "1"
metadata: { name: "Dressed", game: "Demo", version: "dressed", author: "thenullstackdeveloper" }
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

    /// [`DRESSED`], called `title`.
    fn dressed_as(title: &str) -> String {
        with(DRESSED, r#""Dressed""#, &format!("\"{title}\""))
    }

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
            let title = saved.title.as_deref();
            let number = keep_saved(all, *revision, &opened, saved.checked, &saved.key, title);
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
        bench.panel = Arc::new(Mutex::new(panel));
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
    /// was taken away on the way comes back in the copy, its picture too. The
    /// copy has a title of its own, which what it was before gets as well.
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
            assert_eq!(desk.text(), dressed_as("Dressed 2"));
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

    // --- The title, with a draft ---

    /// Gives the template `key` of `bench` the title `title`, as its row does
    /// with the page open.
    fn rename(bench: &Bench, key: &str, title: &str, game: &str) {
        rename_on(
            &bench.folders,
            &bench.all,
            key,
            Some(title),
            Some(game),
            UiLanguage::English,
        )
        .expect("it is renamed");
    }

    /// The page asks for what it opened by the number it has: that one goes on
    /// from the file as it is now.
    #[test]
    fn a_draft_saved_after_a_rename_keeps_the_new_title() {
        for (n, yaml) in [TEMPLATE.to_string(), titled(TEMPLATE, r#""Mist""#)]
            .into_iter()
            .enumerate()
        {
            let bench = Bench::new(&format!("rename-draft-{n}"), &yaml);
            let (dto, opened) = bench.open();
            let draft = with_h(&opened);

            rename(&bench, "mine.yaml", "霧の谷", "Palworld");
            let titled = bench.file();
            assert_eq!(said(&titled)["metadata"]["name"], "霧の谷");

            // Another one is renamed too, which is nothing to this one.
            std::fs::write(bench.root.join("user/other.yaml"), TEMPLATE).unwrap();
            rename(&bench, "other.yaml", "Other", "Demo");

            let key = Some("mine.yaml");
            let now = bench.all.get(key, dto.revision, dto.revision).unwrap();
            assert_eq!(now.template, opened.template, "the draft is of the same");
            bench.save(&now, &draft).expect("nobody else wrote it");
            assert_eq!(bench.file(), h_on_map(&titled));
            assert_eq!(said(&bench.file())["metadata"]["game"], "Palworld");
        }
    }

    /// One that is saved while the template is being renamed waits for its turn,
    /// and is written over the text with the new title.
    #[test]
    fn a_save_that_waits_for_a_rename_sees_its_text() {
        let bench = Bench::new("rename-waiting", &titled(TEMPLATE, r#""Mist""#));
        let (dto, opened) = bench.open();
        let draft = with_h(&opened);
        let (waits, waiting) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let save = in_turn(|| {
                let save = scope.spawn(|| {
                    let places = Places {
                        folders: &bench.folders,
                        store: bench.store.as_ref(),
                        follow: &bench.follow,
                        panel: &bench.panel,
                        panels: &bench.devices.panels,
                        kept: &bench.devices.kept,
                        language: UiLanguage::English,
                    };
                    waits.send(()).unwrap();
                    let numbers = (dto.revision, dto.revision);
                    save_in_turn(
                        &places,
                        &bench.all,
                        Some("mine.yaml"),
                        numbers,
                        Asked {
                            draft: &draft,
                            as_copy: false,
                            folder: None,
                            pictures: &BTreeMap::new(),
                        },
                    )
                    .map(|saved| saved.number)
                });
                waiting.recv().unwrap();
                // Time for it to get as far as it can without its turn.
                std::thread::sleep(std::time::Duration::from_millis(100));
                rename(&bench, "mine.yaml", "Fog", "Demo");
                save
            });
            let number = save.join().unwrap().expect("nobody else wrote it");
            // What was saved is what the page has open when the turn is over.
            let now = bench.all.get(Some("mine.yaml"), number, number).unwrap();
            assert_eq!(now.revision.text(), bench.file());
        });
        let wanted = h_on_map(&titled(TEMPLATE, r#""Fog""#));
        assert_eq!(bench.file(), wanted);
    }

    #[test]
    fn undoing_after_a_rename_keeps_the_new_title() {
        let bench = dressed("rename-undo", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&(first.0, without(&first.1, &["map"]))).unwrap();
        let second = desk.moment();
        desk.save(&(second.0, without(&second.1, &["mute"])))
            .unwrap();
        let without_both = desk.text();

        rename(&bench, "dressed/", "Mist", "Demo");
        let title = |yaml: &str| with(yaml, r#""Dressed""#, r#""Mist""#);
        assert_eq!(desk.text(), title(&without_both));
        // Read again, it is the same one, and all it was is still there.
        let again = bench.open_shown().0;
        assert_eq!(
            (again.revision, &again.bases),
            (desk.now.revision, &desk.now.bases)
        );
        assert_eq!(again.label, "Mist");

        desk.save(&first).unwrap();
        assert_eq!(desk.text(), dressed_as("Mist"));
        // Done again, undone by halves, and with another title in between.
        desk.save(&second).unwrap();
        rename(&bench, "dressed/", "Fog", "Demo");
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), dressed_as("Fog"));
    }

    #[test]
    fn undoing_after_saving_in_a_copy_keeps_its_title() {
        for (source, as_copy) in [("builtin", false), ("user", true)] {
            let bench = dressed(&format!("copy-title-{source}"), source);
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let mut from = first.clone();
            if source == "user" {
                // What was saved before the copy is of the original.
                desk.save(&(first.0, without(&first.1, &["mute"]))).unwrap();
                from = desk.moment();
            }
            desk.save_as(&(from.0, without(&from.1, &["map"])), as_copy)
                .unwrap();
            assert_eq!(desk.now.label, "Dressed 2", "{source}");
            let title = |desk: &Desk<'_>| said(&desk.text())["metadata"]["name"].clone();
            assert_eq!(title(&desk), "Dressed 2", "{source}");

            desk.save(&from).unwrap();
            assert_eq!(title(&desk), "Dressed 2", "{source}");
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), dressed_as("Dressed 2"), "{source}");
        }
    }

    /// What a title or a draft is written over is what was read, or nothing is.
    #[test]
    fn what_changes_before_it_is_written_stays() {
        let bench = Bench::new("write-over", TEMPLATE);
        let user = &bench.folders.user;
        let (read, yaml) = (Revision::new(TEMPLATE), titled(TEMPLATE, "Mist"));
        let outside = with(TEMPLATE, r#"keys: "b""#, r#"keys: "n""#);
        std::fs::write(bench.root.join("user/mine.yaml"), &outside).unwrap();
        let texts = Texts::alone(&yaml);
        let over = |name| write_over(user, name, &read, &texts, &BTreeMap::new());
        assert_eq!(over("mine.yaml"), Err(EditError::Changed));
        assert_eq!(over("gone.yaml"), Err(EditError::Changed));
        assert_eq!(bench.file(), outside);
        assert_eq!(bench.mine(), ["mine.yaml"]);

        std::fs::write(bench.root.join("user/mine.yaml"), TEMPLATE).unwrap();
        assert_eq!(over("mine.yaml"), Ok(()));
        assert_eq!(bench.file(), yaml);
    }

    /// What somebody else does with the file at `path`, once: it is written, or it goes.
    fn done_once(path: std::path::PathBuf, theirs: Option<String>) -> impl Fn() + Send + Sync {
        let done = std::sync::atomic::AtomicBool::new(false);
        move || {
            if done.swap(true, Ordering::AcqRel) {
                return;
            }
            // What is new is on the disk by now, whole, and apart from it.
            let folder = path.parent().unwrap();
            let apart = std::fs::read_dir(folder).unwrap().map(|one| one.unwrap());
            let mut apart = apart.filter(|one| one.path() != path && one.path().is_file());
            let is_there = |text: &str| text.contains("schema_version");
            assert!(
                apart.any(
                    |one| std::fs::read_to_string(one.path()).is_ok_and(|text| is_there(&text))
                ),
                "it is looked at before what is new is written"
            );
            match &theirs {
                Some(theirs) => std::fs::write(&path, theirs).unwrap(),
                None => std::fs::remove_file(&path).unwrap(),
            }
        }
    }

    /// Somebody else writes the file, or takes it away, with the new text ready to take its place: nothing goes over
    /// what they did, neither saving nor undoing, and nothing of what was going to be written is left.
    #[test]
    fn what_is_written_right_before_the_last_look_stays() {
        for (n, theirs) in [Some(format!("{DRESSED}# theirs\n")), None]
            .into_iter()
            .enumerate()
        {
            for (what, is_undone, pictures) in [
                ("saving", false, BTreeMap::new()),
                ("saving a picture", false, chosen(7, fire())),
                ("undoing", true, BTreeMap::new()),
            ] {
                let mut bench = dressed(&format!("last-look-{n}"), "user");
                let (dto, mut opened) = bench.open_shown();
                let mut draft = opened.template.clone();
                button(&mut draft, "map").tap = key("n");
                if is_undone {
                    let saved = bench
                        .save_pictured(&opened, &draft, &pictures, None)
                        .unwrap();
                    let (first, all) = (dto.revision, &bench.all);
                    let number = keep_saved(all, first, &opened, saved.checked, "dressed/", None);
                    draft = opened.template.clone();
                    opened = bench.all.get(Some("dressed/"), number, first).unwrap();
                } else if !pictures.is_empty() {
                    draft = with_image(&opened, "map");
                }
                let file = bench.root.join("user/dressed/template.yaml");
                let mut wanted = files_in(&bench.root);
                match &theirs {
                    Some(theirs) => wanted.insert(file.clone(), theirs.clone().into_bytes()),
                    None => wanted.remove(&file),
                };
                let generation = bench.panel.lock().unwrap().render().generation;
                let act = done_once(file, theirs.clone());
                bench.folders.user.before_last_look(act);

                let saved = bench.save_pictured(&opened, &draft, &pictures, None);

                assert_eq!(saved.err(), Some(EditError::Changed), "{what}: {theirs:?}");
                assert_eq!(files_in(&bench.root), wanted, "{what}");
                assert!(!bench.root.join("user/dressed/images").exists(), "{what}");
                let now = bench.panel.lock().unwrap().render().generation;
                assert_eq!(now, generation, "{what}: the panel has what it had");
            }
        }
    }

    /// What somebody else wrote and the page has not seen: to rename it is not to
    /// have seen it.
    #[test]
    fn a_file_changed_outside_is_still_changed_after_a_rename() {
        let yaml = titled(TEMPLATE, r#""Mist""#);
        let bench = Bench::new("rename-outside", &yaml);
        let (dto, opened) = bench.open();
        let draft = with_h(&opened);
        let outside = with(&yaml, r#"keys: "b""#, r#"keys: "n""#);
        std::fs::write(bench.root.join("user/mine.yaml"), &outside).unwrap();

        rename(&bench, "mine.yaml", "Fog", "Demo");

        let now = bench.all.get(Some("mine.yaml"), dto.revision, dto.revision);
        let refused = now.and_then(|now| bench.save(&now, &draft)).err();
        assert_eq!(refused, Some(EditError::Changed));
        let titled = with(&outside, r#""Mist""#, r#""Fog""#);
        assert_eq!(bench.file(), titled, "what they wrote, with its title");
    }

    /// What `bench` saves `opened` as, in a copy, with Plinth in `language`.
    fn copy_in(bench: &Bench, opened: &Opened, language: UiLanguage) -> SavedAs {
        let places = Places {
            folders: &bench.folders,
            store: bench.store.as_ref(),
            follow: &bench.follow,
            panel: &bench.panel,
            panels: &bench.devices.panels,
            kept: &bench.devices.kept,
            language,
        };
        save_on(&places, opened, &with_h(opened), true).expect("it is saved in a copy")
    }

    #[test]
    fn two_copies_of_a_builtin_have_two_titles() {
        let bench = Bench::showing("two-copies", Some(PLINTHS), None, &[]);
        let (_, opened) = bench.open_shown();
        for n in [2, 3] {
            let title = format!("Editor {n}");
            let saved = copy_in(&bench, &opened, UiLanguage::English);
            assert_eq!(saved.title.as_deref(), Some(title.as_str()));
            assert_eq!(saved.key, format!("{title}/"));
            let yaml = bench.folders.read(&saved.key).unwrap().yaml;
            assert_eq!(yaml, copied(&h_on_map(&pictured()), n));
        }
        assert_eq!(bench.mine(), ["Editor 2/", "Editor 3/", "mine.yaml"]);
    }

    #[test]
    fn the_foot_tells_the_title_the_copy_gets() {
        for (language, title, copy) in [
            (UiLanguage::English, "Swords", "Swords 2"),
            (UiLanguage::Spanish, "Espadas", "Espadas 2"),
        ] {
            let bench = Bench::showing("foot", Some(PLINTHS), None, &[]);
            let both = r#"{ en: "Swords", es: "Espadas" }"#;
            let yaml = with(&pictured(), r#""Editor""#, both);
            std::fs::write(bench.root.join("builtin/editor/template.yaml"), yaml).unwrap();
            let open = || open_on(&bench.folders, &bench.panel, &bench.all, language).unwrap();
            let dto = open();
            assert_eq!(dto.label, title);
            assert_eq!(dto.copy_name.as_deref(), Some(copy));
            assert_eq!(bench.mine(), ["mine.yaml"], "nothing is made yet");

            let key = dto.key.as_deref();
            let opened = bench.all.get(key, dto.revision, dto.revision).unwrap();
            let saved = copy_in(&bench, &opened, language);

            assert_eq!(saved.title.as_deref(), Some(copy));
            let yaml = bench.folders.read(&saved.key).unwrap().yaml;
            assert_eq!(said(&yaml)["metadata"]["name"], copy, "in every language");
            // And the page has it by that name from now on.
            let dto = open();
            assert_eq!((dto.label.as_str(), dto.copy_name), (copy, None));
        }
        // One of mine, written where it is, has no other title.
        let bench = Bench::new("foot-mine", &titled(TEMPLATE, r#""Mist""#));
        let (dto, opened) = bench.open();
        assert_eq!((dto.label.as_str(), dto.copy_name), ("Mist", None));
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(saved.title, None);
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
    fn copy_of(draft: &EditTemplate, id: &str, new: &str, row: u16, col: u16) -> EditButton {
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
        let build = copy_of(&draft, "build", "button_1", 1, 1);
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
        let mut map = copy_of(&nameless, "map", "button_3", 0, 1);
        map.label = " ".into();
        nameless.buttons.push(map);
        assert_eq!(
            judge(&bench, &opened, &nameless),
            Err(EditError::NoName("button_3".into()))
        );
        let mut alone = opened.template.clone();
        let mut new = new_button("button_3", root_page("menus"), 0, 1);
        new.label = String::new();
        alone.buttons.push(new);
        assert_eq!(
            judge(&bench, &opened, &alone),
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
            let mut run = copy_of(draft, "run", "button_1", 1, 0);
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
                    judge(&bench, &opened, &draft),
                    Err(EditError::NotWhatWasAsked),
                    "{what}"
                );
            }
        }
        assert_eq!(judge(&bench, &opened, &opened.template), Ok(()));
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
                let why = judge(&bench, &opened, &draft);
                assert_eq!(why, Err(EditError::NotWhatWasAsked), "{what}");
            }
        }
        // And what can be written is not taken for lost.
        let mut draft = opened.template.clone();
        let open = &mut button(&mut draft, "door").faces[0];
        open.label = Some("Ajar".into());
        open.tap = key("a");
        open.look.tone = None;
        assert_eq!(judge(&bench, &opened, &draft), Ok(()));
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
        assert_eq!(judge(&bench, &opened, &draft), Ok(()));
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
        assert_eq!(judge(&bench, &opened, &draft), Ok(()));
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

    /// `package` as a template of the user that has just been opened.
    fn as_opened(package: &TemplatePackage) -> Opened {
        let languages = EditLanguages::default();
        let read = open(package, &languages).unwrap();
        Opened {
            key: Some("mine.yaml".into()),
            base: read.revision.clone(),
            revision: read.revision,
            assets: package.assets.clone(),
            languages,
            template: read.template,
            own: own_values(&package.yaml).unwrap(),
        }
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
                        own: Vec::new(),
                    }
                };
                // On another template, so that its size says nothing.
                let situation = Situation {
                    on_panel: None,
                    size: PANEL_SIZE,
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
                    let number = keep_saved(&all, first, &opened, checked, "mine.yaml", None);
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
    use plinth_domain::theme::{ThemeName, Tone};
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

    /// The colours the text `opened` is based on has on the panel, as the loader reads them.
    fn theme_of(opened: &Opened) -> Theme {
        let package = TemplatePackage {
            yaml: opened.base.text().to_string(),
            assets: opened.assets.clone(),
        };
        load(&package).unwrap().theme().clone()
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
            let opened = as_opened(&package);
            let all = OpenedTemplates::default();
            let number = all.read(opened.clone());
            let looks = look_on(&all, number, number, &opened.template)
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
        let theme = eight(&by_name(theme_vars(&theme_of(&opened))));
        let looks = looks_of(&theme_of(&opened), &opened.template).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &opened.template).unwrap();
        for id in ["lock", "quit", "bye", "map"] {
            assert_eq!(told_of(&looks, id), [], "{id}");
        }
    }

    #[test]
    fn behind_the_sidebar_an_image_is_told() {
        let bench = Bench::new("looks-pictured", &with_ways_out(""));
        let (_, opened) = bench.open();
        assert_eq!(opened.template.panel_background, None);
        // What is behind is that of the draft: put there, or taken away, without saving.
        let looks_over = |draft: &EditTemplate, behind: Option<Picture>| {
            let draft = EditTemplate {
                panel_background: behind,
                ..draft.clone()
            };
            looks_of(&theme_of(&opened), &draft).unwrap()
        };
        let picture = || Some(Picture::New(7));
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
        let pictured = looks_over(&draft, picture());
        assert_eq!(over(&pictured), ["lock", "quit"]);
        assert_eq!(told_of(&pictured, "lock"), []);
        assert_eq!(told_of(&pictured, "quit"), []);
        // Those of a page are measured on its colour, as ever.
        assert_eq!(told_of(&pictured, "map").len(), 1);
        // With nothing of its own there is nothing to say, nor with what does not depend on it.
        let bare = looks_over(&opened.template, picture());
        assert_eq!(over(&bare), Vec::<String>::new());
        let mut opaque = opened.template.clone();
        set(&mut opaque, "lock", REST, "#303030");
        set(&mut opaque, "lock", TEXT, "#30323c");
        let opaque = looks_over(&opaque, picture());
        assert_eq!(over(&opaque), Vec::<String>::new());
        assert!(!told_of(&opaque, "lock").is_empty());
        // Without the picture, it is measured.
        let plain = looks_over(&draft, None);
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
        let clear = looks_over(&clear, picture());
        assert!(!look(&clear, "lock", None).over_image);
        assert!(look(&clear, "lock", Some(0)).over_image);
    }

    /// The template says whether there is one, as it is opened and once it is saved; and so does a draft
    /// that puts another one, or takes it away.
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
        let is_told = |desk: &Desk, draft: &EditTemplate| {
            let number = desk.now.revision;
            let looks = look_on(&bench.all, number, number, draft).unwrap();
            look(&looks, "lock", None).over_image
        };
        let first = desk.moment();
        let bordered = of(&first, |draft| set(draft, "lock", BORDER, "#112233"));
        assert!(is_told(&desk, &bordered.1));
        let bare = of(&bordered, |draft| draft.panel_background = None);
        assert!(!is_told(&desk, &bare.1));
        desk.save(&bordered).unwrap();
        assert!(is_told(&desk, &desk.moment().1));
        desk.save(&bare).unwrap();
        assert!(!is_told(&desk, &desk.moment().1));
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
            assert!(looks_of(&theme_of(&opened), &draft).is_err(), "{wrong}");
        }
        let mut draft = opened.template.clone();
        button(&mut draft, "map").look.tone = Some("pink".into());
        assert!(looks_of(&theme_of(&opened), &draft).is_err());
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
            let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
            let opened = Opened {
                key: Some("mine.yaml".into()),
                base: read.revision.clone(),
                revision: read.revision,
                assets: package.assets.clone(),
                languages: languages.clone(),
                template: read.template,
                own: Vec::new(),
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
                let looks = looks_of(&theme_of(&opened), draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
        let over_an_image = &look(&looks, "door", Some(1)).failures;
        assert_eq!(over_an_image, &[], "nothing can be measured over it");
        button(&mut draft, "door").faces[1].look.image = None;

        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
        let own = own_values(&desk.text()).unwrap();
        assert_eq!(&opened.own, &own);
        assert_eq!(&theme_of(&opened), loaded.theme());
    }

    #[test]
    fn the_looks_go_to_the_page_as_it_reads_them() {
        let bench = Bench::new("looks-page", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        set(&mut draft, "map", BORDER, "#11121a");
        let sent = serde_json::to_value(looks_of(&theme_of(&opened), &draft).unwrap()).unwrap();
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
            weighed: None,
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
            save_with(&places_of(self), opened, draft, false, folder, pictures)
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
        bench.panel = Arc::new(Mutex::new(panel));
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
        for (said, use_) in [
            ("icon", ImageUse::Icon),
            ("image", ImageUse::ButtonImage),
            // It was none while only buttons had pictures: now the panel and its pages have them.
            ("background", ImageUse::Background),
        ] {
            let dto: PictureUseDto = serde_json::from_value(said.into()).unwrap();
            assert_eq!(ImageUse::from(dto), use_);
        }
        assert!(serde_json::from_value::<PictureUseDto>("panel".into()).is_err());
    }

    #[test]
    fn the_page_gets_the_picture_it_chose() {
        let mut small = fire();
        small.was = Some((3000, 2000));
        let uri = format!(
            "data:image/svg+xml;base64,{}",
            data_uri::base64(&small.bytes)
        );
        let sent = |picture: &NewPicture| serde_json::to_value(PickedDto::of(7, picture)).unwrap();
        let mut wanted = serde_json::json!({
            "id": 7, "name": "fire.svg", "uri": uri, "width": 8, "height": 8, "was": [3000, 2000],
            "weighed": null,
        });
        assert_eq!(sent(&small), wanted);
        wanted["was"] = serde_json::Value::Null;
        assert_eq!(sent(&fire()), wanted);
        // One that only weighed too much: what it had, and what it has.
        let mut light = fire();
        light.weighed = Some(6_291_456);
        wanted["weighed"] = serde_json::json!([6_291_456, light.bytes.len()]);
        assert_eq!(sent(&light), wanted);
    }

    /// The same picture with two names is one file, which has the first of them: the page says that one.
    #[test]
    fn a_picture_is_called_as_the_file_it_goes_in() {
        let bench = dressed("picture-two-names", "user");
        let pictures = NewPictures::default();
        let first = kept(&pictures, picture("a.svg", "fire"));
        let second = kept(&pictures, picture("b.svg", "fire"));
        assert_eq!((first.name.as_str(), &second), ("a.svg", &first));
        let other = kept(&pictures, picture("b.svg", "water"));
        assert_eq!(other.name, "b.svg");
        assert_ne!(other.id, first.id);

        let (_, opened) = bench.open_shown();
        let mut draft = opened.template.clone();
        button(&mut draft, "map").look.image = Some(Picture::New(second.id));
        button(&mut draft, "skull").look.image = Some(Picture::New(other.id));
        let saved = bench.save_pictured(&opened, &draft, &pictures.all(), None);
        let files = [&second, &other].map(|one| (one.id, format!("images/{}", one.name)));
        assert_eq!(saved.unwrap().pictures, BTreeMap::from(files));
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
        bench.panel = Arc::new(Mutex::new(panel));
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

    /// `pictures` of `opened`, or [`tape`] as `new:7`, with `make`.
    fn copies_asked(opened: &Opened, pictures: &[&str], make: Copies) -> BTreeMap<String, String> {
        let pictures = pictures.iter().map(|one| one.to_string()).collect();
        copies_of(&opened.assets, &chosen(7, tape()), pictures, make)
    }

    /// The small panel of the settings can stand still and be slowed as the panel does.
    #[test]
    fn the_page_has_the_copies_of_each_picture_that_moves() {
        let bench = desktop_on_panel("moving-copies");
        let on_panel = balanced_on_panel(&bench);
        let (dto, opened) = bench.open_shown();
        assert_eq!(dto.read_only, None);
        let all: Vec<_> = dto.images.keys().map(String::as_str).collect();
        let mut moving = Vec::new();
        let slowed = copies_asked(&opened, &all, data_uri::slowed_of);
        for (suffix, asked) in [
            ("-still", copies_asked(&opened, &all, data_uri::still_of)),
            ("-balanced", slowed.clone()),
        ] {
            let there = copies_on_panel(&on_panel, suffix);
            for (path, image) in dto.images.iter().filter(|(_, image)| image.moves) {
                assert!(asked.get(path) == there.get(&image.uri), "{path}{suffix}");
            }
        }
        for (path, image) in &dto.images {
            if image.moves {
                moving.push((path.as_str(), slowed.contains_key(path)));
            }
        }
        // The one behind the panel too, which the small panel draws.
        assert_eq!(
            moving,
            [
                ("images/cabin.webp", true),
                ("images/games.webp", false),
                ("images/media.webp", true),
                ("images/scope.webp", true),
                ("images/windows.webp", false),
            ]
        );
    }

    /// Its copies take longer to make than all the rest of opening it, and most never draw them: the page
    /// is only told that there are some, whether it was chosen just now or is of the template.
    #[test]
    fn no_copy_is_sent_with_a_picture_that_moves() {
        let bench = desktop_on_panel("moving-told");
        let (dto, _) = bench.open_shown();
        let names = |sent: serde_json::Value| -> Vec<String> {
            sent.as_object().unwrap().keys().cloned().collect()
        };
        let said = |path: &str| names(serde_json::to_value(&dto.images[path]).unwrap());
        assert_eq!(said("images/bone.webp"), ["mask", "uri"]);
        for path in ["images/cabin.webp", "images/media.webp"] {
            assert_eq!(said(path), ["mask", "moves", "uri"]);
        }
        let sent = |picture: &NewPicture| serde_json::to_value(PickedDto::of(7, picture)).unwrap();
        assert_eq!(sent(&tape())["moves"], true);
        assert_eq!(names(sent(&tape())).len(), names(sent(&fire())).len() + 1);
    }

    #[test]
    fn only_the_pictures_asked_for_are_copied() {
        let bench = desktop_on_panel("asked-copies");
        let (_, opened) = bench.open_shown();
        for make in [data_uri::slowed_of as Copies, data_uri::still_of] {
            let ask = |pictures: &[&str]| copies_asked(&opened, pictures, make).into_keys();
            let ask = |pictures: &[&str]| ask(pictures).collect::<Vec<_>>();
            assert_eq!(ask(&[]), Vec::<String>::new());
            assert_eq!(ask(&["new:7"]), ["new:7"]);
            // One that is gone, an icon, one that is not there and one outside take nothing from the rest.
            let odd = ["new:8", "lucide:lock", "images/none.webp", "../media.webp"];
            assert_eq!(ask(&odd), Vec::<String>::new());
            let all = [&odd[..], &["images/media.webp", "new:7"]].concat();
            assert_eq!(ask(&all), ["images/media.webp", "new:7"]);
        }
    }

    /// The interface asks for them by these names.
    #[test]
    fn the_window_can_ask_for_the_copies() {
        let api = include_str!("../../../ui/src/adapters/panelApi.ts");
        for (command, make) in [
            ("slowed_pictures", "data_uri::slowed_of"),
            ("still_pictures", "data_uri::still_of"),
        ] {
            let its = include_str!("editor.rs");
            let (_, its) = its.split_once(&format!("pub async fn {command}(")).unwrap();
            let (its, _) = its.split_once("\n}").unwrap();
            assert!(its.contains(make), "{command} gives others");
            assert!(include_str!("lib.rs").contains(&format!("editor::{command},")));
            assert!(api.contains(&format!("\"{command}\"")), "{command}");
        }
        let call = "(COPIES[copy], { key, revision, pictures }";
        assert!(api.contains(call), "no `{call}` in panelApi.ts");
    }

    #[test]
    fn a_picture_of_the_user_that_moves_has_its_copies_before_it_is_saved_and_after() {
        let bench = dressed("picture-moves", "user");
        let (_, opened) = bench.open_shown();
        let copy =
            |opened: &Opened, name: &str, make| copies_asked(opened, &[name], make).remove(name);
        let of_both = |opened: &Opened, name: &str| {
            [data_uri::still_of as Copies, data_uri::slowed_of]
                .map(|make| copy(opened, name, make).expect("the tape has both"))
        };
        let before = of_both(&opened, "new:7");
        let draft = with_image(&opened, "skull");
        bench
            .save_pictured(&opened, &draft, &chosen(7, tape()), None)
            .unwrap();
        let (dto, opened) = bench.open_shown();
        let image = &dto.images["images/tape.webp"];
        assert!(image.moves);
        let after = of_both(&opened, "images/tape.webp");
        assert!(after == before, "they are those of another");
        let on_panel = balanced_on_panel(&bench);
        for (suffix, copy) in ["-still", "-balanced"].iter().zip(&after) {
            let there = copies_on_panel(&on_panel, suffix);
            assert!(there.get(&image.uri) == Some(copy), "no {suffix}");
        }
    }

    /// Night Shift is the template most will edit: a button, a state of another and a picture that
    /// moves, saved in a copy with all it had.
    #[test]
    fn the_template_plinth_opens_with_is_edited_in_a_copy() {
        let bench = desktop_on_panel("desktop-edited");
        let (_, opened) = bench.open_shown();
        let mut draft = with_image(&opened, "open_games");
        let on = &mut button(&mut draft, "lock").faces[0].look;
        let was = Picture::File("images/bar-lock-on.webp".into());
        assert_eq!(on.image, Some(was));
        on.image = Some(Picture::New(7));
        let checked = bench.check_pictured(&opened, &draft, &chosen(7, tape()));
        assert_eq!(checked.unwrap().not_shown, None);
        let saved = bench
            .save_pictured(&opened, &draft, &chosen(7, tape()), None)
            .unwrap();

        // It has the title of the original, with its number.
        assert_eq!(saved.key, "Night Shift 2/");
        let in_folder = |root: &Path| -> BTreeMap<String, Vec<u8>> {
            let of = |(path, bytes): (std::path::PathBuf, Vec<u8>)| {
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes,
                )
            };
            files_in(root).into_iter().map(of).collect()
        };
        let pictures = |root: &Path| in_folder(&root.join("images"));
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop");
        let mut wanted = pictures(&bundled);
        wanted.insert("tape.webp".into(), tape().bytes.to_vec());
        assert!(pictures(&bench.root.join("user/Night Shift 2")) == wanted);
        // And what it changes of its meters, as it is.
        let meters = |root: &Path| in_folder(&root.join("widgets/performance-meter"));
        let its = meters(&bundled);
        assert_eq!(its.len(), 3, "{:?}", its.keys());
        assert!(meters(&bench.root.join("user/Night Shift 2")) == its);
        let (now, _) = bench.open_shown();
        assert_eq!(now.key.as_deref(), Some("Night Shift 2/"));
        let mut template = EditTemplate::from(now.template);
        let image = Some(Picture::File("images/tape.webp".into()));
        assert_eq!(button(&mut template, "open_games").look.image, image);
        assert_eq!(button(&mut template, "lock").faces[0].look.image, image);
        // The meters are two, and nobody touched them.
        for id in ["cpu", "memory"] {
            let meter = button(&mut template, id).clone();
            assert!(meter.widget.is_some(), "{id} is no widget");
            assert_eq!(meter.look.image, None, "{id}");
        }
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

    /// What a template changes of its widgets is in its folder, and so it is in the copy of one
    /// of Plinth; the panel has it after saving, there and in one of the user's.
    #[test]
    fn saving_keeps_what_a_template_changes_of_its_widgets() {
        const SAYS: &str = "version: 1\nlooks: { radar: { turn: 2s, glass: glass.svg } }\n";
        for (folder, key) in [("builtin", "builtin:metered/"), ("user", "metered/")] {
            let mut bench = Bench::showing("metered", None, None, &[]);
            let root = bench.root.join(folder).join("metered");
            let widgets = root.join("widgets/performance-meter");
            std::fs::create_dir_all(&widgets).unwrap();
            let meter =
                "{ id: meter, position: { row: 0, col: 2 }, widget: { name: performance-meter } }";
            let yaml = with(
                &titled(TEMPLATE, "Metered"),
                "      - { id: map,",
                &format!("      - {meter}\n      - {{ id: map,"),
            );
            std::fs::write(root.join("template.yaml"), yaml).unwrap();
            std::fs::write(widgets.join("widget.yaml"), SAYS).unwrap();
            std::fs::write(widgets.join("glass.svg"), SWORD).unwrap();
            let shown = Panel::new(
                &read(&bench.folders, Some(key)).unwrap(),
                StaticKeybindProvider::none(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .expect("the template loads")
            .named(Some(key.to_string()));
            bench.panel = Arc::new(Mutex::new(shown));
            let changed = |bench: &Bench| {
                let panel = bench.panel.lock().unwrap();
                let template = panel.loaded_template();
                let has_glass =
                    |image: &plinth_domain::ImageAsset| *image.bytes == *SWORD.as_bytes();
                (
                    template.widgets().clone(),
                    template.images().iter().any(has_glass),
                )
            };
            let original = files_in(&root);

            let (_, opened) = bench.open_shown();
            let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();

            let copy = bench
                .root
                .join("user")
                .join(saved.key.trim_end_matches('/'));
            assert_eq!(copy == root, folder == "user", "{folder}");
            let copied = copy.join("widgets/performance-meter");
            let there = |path: &str| std::fs::read_to_string(copied.join(path)).unwrap();
            assert_eq!(there("widget.yaml"), SAYS, "{folder}");
            assert_eq!(there("glass.svg"), SWORD, "{folder}");
            if folder == "builtin" {
                assert_eq!(files_in(&root), original);
            }
            assert_eq!(bench.shown(), Some(saved.key), "{folder}");
            let (widgets, has_glass) = changed(&bench);
            assert!(has_glass, "{folder}: the panel has the glass");
            assert_eq!(widgets.len(), 1, "{folder}");
        }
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
        full_as(test, n, bytes, |yaml| yaml)
    }

    /// The same, with what `change` makes of the template.
    fn full_as(test: &str, n: usize, bytes: usize, change: impl FnOnce(String) -> String) -> Bench {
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
        folder_on_panel(test, &change(yaml), &files)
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

    /// [`TEMPLATE`] once `mine.yaml` is a folder: it says the title it was seen with.
    fn called_mine() -> String {
        retitled(TEMPLATE, "mine").unwrap()
    }

    /// [`called_mine`] with the picture on the button `attack`, whatever is between its fields.
    fn is_pictured(yaml: &str) {
        is_pictured_over(yaml, &called_mine());
    }

    /// The same, of one that was `before`.
    fn is_pictured_over(yaml: &str, before: &str) {
        let line = |text: &str| {
            let mut lines = text.lines().filter(|line| line.contains("id: attack"));
            lines.next().unwrap().to_string()
        };
        let (was, is) = (line(before), line(yaml));
        assert!(is.contains(&format!("image: \"{FIRE}\"")), "{is}");
        assert_eq!(yaml.replace(&is, &was), before, "the rest is as it was");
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

    /// One without a title is seen by the name of its file, which its folder may not have: it goes on
    /// being called so, and that is all that is written besides the picture. Undone, too.
    #[test]
    fn a_template_without_a_title_keeps_the_one_it_was_seen_with() {
        let long = "The long night of the hunters in the mist of the valley";
        let cut = "The long night of the hunters in the mis";
        for (n, (file, folder, title)) in [
            ("mine", "mine", "mine"),
            ("Níebla ñ", "Nebla", "Níebla ñ"),
            ("霧の谷", "template", "霧の谷"),
            ("it's #1", "its 1", "it's #1"),
            // As much of it as a title can have.
            (long, long, cut),
        ]
        .into_iter()
        .enumerate()
        {
            for (end, before) in [
                ("LF", TEMPLATE.replace("\r\n", "\n")),
                ("CRLF", crlf(TEMPLATE)),
            ] {
                let what = format!("{file} ({end})");
                let key = format!("{file}.yaml");
                let bench = alone(&format!("seen-as-{n}"), &[]);
                let user = bench.root.join("user");
                std::fs::remove_file(user.join("mine.yaml")).unwrap();
                std::fs::write(user.join(&key), &before).unwrap();
                let package = bench.folders.read(&key).unwrap();
                let put = bench.panel.lock().unwrap().switch_template(&key, &package);
                put.unwrap();
                let (dto, opened) = bench.open_shown();
                assert_eq!(dto.label, file, "what is seen before");

                let draft = with_image(&opened, "attack");
                let pictures = chosen(7, fire());
                let saved = save_as_the_page(&bench, &dto, &draft, &pictures, Some(folder));

                let saved = saved.unwrap_or_else(|why| panic!("{what}: {why:?}"));
                let now = format!("{folder}/");
                assert_eq!((&saved.key, saved.label.as_str()), (&now, title), "{what}");
                assert_eq!(bench.mine(), [now.as_str()], "{what}");
                let titled = retitled(&before, title).unwrap();
                let yaml = || bench.folders.read(&now).unwrap().yaml;
                is_pictured_over(&yaml(), &titled);
                assert_eq!(said(&yaml())["metadata"]["name"], title, "{what}");
                assert_eq!(bench.open_shown().0.label, title, "{what}");

                // What it was is of the folder by now, and is called as it.
                let first = bench.all.get(Some(&now), saved.revision, dto.revision);
                bench.save(&first.unwrap(), &opened.template).unwrap();
                assert_eq!(yaml(), titled, "{what}");
            }
        }
    }

    /// The name of the folder can have a number, and it is not of the title.
    #[test]
    fn a_folder_with_a_number_does_not_change_the_title() {
        let bench = alone("seen-as-number", &[]);
        std::fs::create_dir(bench.root.join("user/mine")).unwrap();
        let (dto, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), Some("mine 2"));
        let saved = saved.unwrap();
        assert_eq!(
            (saved.key.as_str(), saved.label.as_str()),
            ("mine 2/", "mine")
        );
        is_pictured(&bench.folders.read("mine 2/").unwrap().yaml);
    }

    /// One that says its title has nothing else written, whatever way it says it.
    #[test]
    fn a_title_that_is_written_is_not_written_again() {
        for (n, name) in ["\"Mist\"", "{ en: Mist, es: 'Niebla' }"]
            .into_iter()
            .enumerate()
        {
            let bench = alone(&format!("titled-already-{n}"), &[]);
            let yaml = titled(TEMPLATE, name);
            std::fs::write(bench.root.join("user/mine.yaml"), &yaml).unwrap();
            let (dto, opened) = bench.open_shown();
            let draft = with_image(&opened, "attack");
            let saved = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), Some("mine"));
            assert_eq!(saved.unwrap().label, dto.label, "{name}");
            is_pictured_over(&bench.folders.read("mine/").unwrap().yaml, &yaml);
        }
    }

    /// The applications of the user, and what somebody else does each time they are read.
    struct Meanwhile<F>(InMemoryApplications, F);

    impl<F: Fn() + Send + Sync> ApplicationsStore for Meanwhile<F> {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            (self.1)();
            self.0.load()
        }

        fn save(&self, all: &[Association]) -> Result<(), StoreError> {
            self.0.save(all)
        }
    }

    /// The folder is made, and the file goes to the bin before Plinth takes it away: it is not there, so it is not said
    /// to be. What is left of having deleted it takes nothing from the folder.
    #[test]
    fn a_file_the_bin_takes_meanwhile_is_not_said_to_be_there() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let mut bench = alone("becomes-binned", &game);
        let file = bench.root.join("user/mine.yaml");
        bench.store = Box::new(Meanwhile(
            InMemoryApplications::new(game.to_vec()),
            move || {
                let _ = std::fs::remove_file(&file);
            },
        ));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        let saved = saved.unwrap();
        assert_eq!((saved.left, saved.still), (None, None));
        assert_eq!(bench.mine(), ["mine/"]);
        is_pictured(&bench.folders.read("mine/").unwrap().yaml);
        let store = bench.store.as_ref();
        let still = forget_on(store, &bench.follow, &bench.panel, "mine.yaml");
        assert_eq!(still, None);
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine/"));
        assert_eq!(store.load().unwrap()[0].template, "mine/");
    }

    /// Another one in its place is theirs: it stays, and it is told.
    #[test]
    fn a_file_somebody_writes_meanwhile_is_said_to_be_there() {
        let mut bench = alone("becomes-rewritten", &[]);
        let file = bench.root.join("user/mine.yaml");
        let theirs = format!("{TEMPLATE}# theirs\n");
        let written = theirs.clone();
        bench.store = Box::new(Meanwhile(InMemoryApplications::default(), move || {
            std::fs::write(&file, &written).unwrap();
        }));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        assert!(saved.unwrap().left.is_some());
        assert_eq!(bench.file(), theirs);
        assert_eq!(bench.mine(), ["mine.yaml", "mine/"]);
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
        let title = saved.title.as_deref();
        let number = keep_saved(&bench.all, first, &opened, saved.checked, &saved.key, title);
        assert!(bench.open_shown().0.images.contains_key(FIRE));

        // Undone it is as it was, in its folder; and done again it has the file.
        let undone = bench.all.get(Some("mine/"), number, first).unwrap();
        let saved = bench.save_pictured(&undone, &opened.template, &BTreeMap::new(), None);
        let saved = saved.unwrap();
        let titled = retitled(STATES, "mine").unwrap();
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, titled);
        let number = keep_saved(&bench.all, number, &undone, saved.checked, &saved.key, None);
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

    /// Off this computer the panel takes what is saved all the same, and has it
    /// when it is back: nothing brings it back, nor asks.
    #[test]
    fn with_the_panel_off_what_is_saved_waits_there() {
        let game = [association("game.exe", "The game", PLINTHS)];
        let bench = alone("off", &game);
        assert!(bench.go_to(Some("game.exe")));
        assert!(bench.go_to(None));
        bench.panel.lock().unwrap().set_on_screen(false);
        assert!(!bench.go_to(Some("game.exe")), "it follows nothing");
        let is_off = |bench: &Bench| {
            let panel = bench.panel.lock().unwrap();
            assert_eq!(bench.follow.lock().unwrap().question(), None);
            !panel.is_on_screen() && !panel.config().load().unwrap().panel_on_screen
        };

        // Where it is.
        let (_, opened) = bench.open_shown();
        let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();
        assert_eq!(
            (saved.key.as_str(), saved.checked.not_shown),
            ("mine.yaml", None)
        );
        let wanted = plinth_infra::key_names::parse_chord("h").unwrap();
        assert_eq!(bench.keys_of_map(), [wanted]);
        assert!(is_off(&bench));

        // As a folder.
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        assert_eq!(saved.unwrap().key, "mine/");
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
        assert_eq!(bench.chosen().as_deref(), Some("mine/"));
        assert!(is_off(&bench));

        // Back, it is that of the game, and then the folder.
        bench.panel.lock().unwrap().set_on_screen(true);
        {
            let mut follow = bench.follow.lock().unwrap();
            let mut panel = bench.panel.lock().unwrap();
            assert!(settle_panel(&bench.folders, &mut follow, &mut panel));
        }
        assert_eq!(bench.shown().as_deref(), Some(PLINTHS));
        assert!(bench.go_to(None));
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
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

    fn full_prefs() -> StoreError {
        StoreError {
            file: "prefs.json",
            problem: StoreProblem::NotWritten("no space left".into()),
        }
    }

    /// The next time, Plinth opens what the preferences say: if they cannot say that it is the folder, its file has to be
    /// there, and it is told. All the rest is done.
    #[test]
    fn without_the_preferences_the_file_of_the_choice_stays() {
        let bench = alone("becomes-unchosen", &[]);
        let refuse = |why| bench.panel.lock().unwrap().config().refuse(why);
        refuse(Some(full_prefs()));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(saved.unchosen, Some(full_prefs()));
        assert_eq!((saved.still, saved.left), (None, None));
        assert_eq!(bench.mine(), ["mine.yaml", "mine/"]);
        assert_eq!(bench.file(), TEMPLATE);
        is_pictured(&bench.folders.read("mine/").unwrap().yaml);
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
        // What opens the next time is there, and not the one of the desktop.
        let panel = bench.panel.lock().unwrap();
        let last = panel.config().load().unwrap().last_template;
        let startup = pick_startup_template(&bench.folders, last.as_deref(), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(
            (startup.name.as_deref(), startup.refused),
            (Some("mine.yaml"), None)
        );
        // Once they can be written they say the folder.
        panel.config().refuse(None);
        assert_eq!(panel.last_template(), Some("mine/"));
    }

    /// Neither the applications nor the preferences: each is told, and the file stays for both.
    #[test]
    fn without_the_applications_nor_the_preferences_the_two_are_told() {
        let all = [association("game.exe", "The game", "mine.yaml")];
        let mut bench = alone("becomes-neither", &all);
        bench.store = Box::new(Unwritable(all.to_vec()));
        let panel = bench.panel.lock().unwrap();
        panel.config().refuse(Some(full_prefs()));
        drop(panel);
        let (dto, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");

        let told = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), Some("mine"));

        let told = told.unwrap();
        let still = told.still.expect("the applications are told");
        assert_eq!(still.applications, ["The game"]);
        assert!(still.reason.message.contains("the disk is full"));
        let unchosen = told.unchosen.expect("the preferences are told");
        assert!(
            unchosen.message.contains("no space left"),
            "{}",
            unchosen.message
        );
        assert_eq!(told.left, None);
        assert_eq!(bench.mine(), ["mine.yaml", "mine/"]);
        assert_eq!(bench.file(), TEMPLATE);
        assert_eq!(bench.shown().as_deref(), Some("mine/"));
    }

    /// One that is on the panel for a game was not chosen: there is nothing to keep, so the file goes.
    #[test]
    fn the_preferences_do_not_matter_for_one_that_was_not_chosen() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let bench = Bench::showing("becomes-other", Some(PLINTHS), Some(PLINTHS), &game);
        assert!(bench.go_to(Some("game.exe")));
        let panel = bench.panel.lock().unwrap();
        panel.config().refuse(Some(full_prefs()));
        drop(panel);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        let saved = saved.unwrap();
        assert_eq!(
            (saved.unchosen, saved.left, saved.still),
            (None, None, None)
        );
        assert_eq!(bench.mine(), ["mine/"]);
        assert_eq!(bench.chosen().as_deref(), Some(PLINTHS));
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

    /// The places of `bench`, with Plinth in English.
    fn places_of(
        bench: &Bench,
    ) -> Places<'_, FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore> {
        Places {
            folders: &bench.folders,
            store: bench.store.as_ref(),
            follow: &bench.follow,
            panel: &bench.panel,
            panels: &bench.devices.panels,
            kept: &bench.devices.kept,
            language: UiLanguage::English,
        }
    }

    /// Saves `draft` as the page does, by the numbers of `dto`, and tells it so.
    fn save_as_the_page(
        bench: &Bench,
        dto: &EditorDto,
        draft: &EditTemplate,
        pictures: &BTreeMap<u64, Arc<NewPicture>>,
        folder: Option<&str>,
    ) -> Result<SavedDto, EditError> {
        let numbers = (dto.revision, dto.revision);
        let asked = Asked {
            draft,
            as_copy: false,
            folder,
            pictures,
        };
        let places = places_of(bench);
        let saved = save_in_turn(&places, &bench.all, dto.key.as_deref(), numbers, asked)?;
        Ok(SavedDto::of(saved, &bench.folders, places.language))
    }

    /// `mine.yaml`, called `Mist`, with the picture on the button `attack`, as
    /// the folder it is then.
    fn mist_in_a_folder(test: &str, associations: &[Association]) -> (Bench, SavedDto) {
        let bench = alone(test, associations);
        let yaml = titled(TEMPLATE, r#""Mist""#);
        std::fs::write(bench.root.join("user/mine.yaml"), yaml).unwrap();
        let (dto, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), Some("mine"));
        (bench, saved.expect("it is a folder now"))
    }

    /// What is done to whole templates finds it by its new key, and its title is
    /// the one it had, which is not that of its folder.
    #[test]
    fn a_folder_keeps_its_title_and_is_renamed_and_deleted_by_its_new_key() {
        let game = [association("game.exe", "The game", "mine.yaml")];
        let (bench, saved) = mist_in_a_folder("folder-title", &game);
        assert_eq!(
            (saved.key.as_str(), saved.label.as_str()),
            ("mine/", "Mist")
        );
        assert_eq!(bench.open_shown().0.label, "Mist");
        // The number of before is still what the page saves with.
        let dto = bench.open_shown().0;
        assert_eq!(dto.revision, saved.revision);
        assert_eq!(dto.bases.len(), 2, "what it was can be gone back to");

        rename(&bench, "mine/", "Fog", "Palworld");
        assert_eq!(bench.mine(), ["mine/"], "its folder is called the same");
        let package = bench.folders.read("mine/").unwrap();
        assert_eq!(said(&package.yaml)["metadata"]["name"], "Fog");
        assert!(package.yaml.contains(FIRE), "{}", package.yaml);
        // Undone to when it was a file, it has the new title and no picture.
        let key = Some("mine/");
        let first = bench.all.get(key, dto.revision, dto.bases[0]).unwrap();
        let undone = bench.save(&first, &first.template.clone()).unwrap();
        assert_eq!(said(&undone.package.yaml)["metadata"]["name"], "Fog");
        assert!(!undone.package.yaml.contains(FIRE));

        let panel = bench.panel.lock().unwrap();
        let old = to_delete(&bench.folders, &panel, "mine.yaml");
        assert_eq!(old, Err(LibraryError::NotListed));
        let there = to_delete(&bench.folders, &panel, "mine/");
        assert_eq!(there, Ok(bench.root.join("user/mine")));
        drop(panel);
        bench.folders.user.remove("mine/").unwrap();
        let still = forget_on(bench.store.as_ref(), &bench.follow, &bench.panel, "mine/");
        assert_eq!(still, None);
        assert_eq!(bench.store.load().unwrap(), []);
        assert_eq!(bench.chosen(), None);
        assert_eq!(bench.mine(), Vec::<String>::new());
        assert_eq!(names_in_user(&bench), Vec::<String>::new());
    }

    /// What is in the folder of the user's templates, hidden or not.
    fn names_in_user(bench: &Bench) -> Vec<String> {
        let all = std::fs::read_dir(bench.root.join("user")).unwrap();
        let mut names: Vec<String> = all
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// What stops it once it is a folder is told by the title it has: the key it
    /// had is of nothing by then.
    #[test]
    fn what_is_told_of_a_new_folder_has_its_title() {
        let (bench, _) = mist_in_a_folder("folder-told", &[]);
        let now = |not_shown| NowOpen {
            key: "mine/".into(),
            number: 1,
            not_shown,
            still: None,
            pictures: BTreeMap::new(),
            left: Some(EditError::Shortcuts),
            unchosen: None,
            unlocked: false,
        };
        let told = SavedDto::of(
            now(Some(EditError::Changed)),
            &bench.folders,
            UiLanguage::English,
        );
        for reason in [told.not_shown, told.left] {
            let message = reason.unwrap().message;
            assert!(message.contains("`Mist`"), "{message}");
        }
    }

    /// The title and a picture, with the question of the folder in between: each
    /// is written over the other, once, and none is lost.
    #[test]
    fn a_title_given_while_the_folder_is_asked_is_kept() {
        let bench = alone("title-asked", &[]);
        let (dto, opened) = bench.open_shown();
        let mut draft = with_image(&opened, "attack");
        button(&mut draft, "attack").look.tone = Some("danger".into());
        let pictures = chosen(7, fire());
        let save = |folder| save_as_the_page(&bench, &dto, &draft, &pictures, folder);
        assert_eq!(
            save(None).err(),
            Some(EditError::NeedsFolder("mine".into()))
        );
        rename(&bench, "mine.yaml", "Mist", "Palworld");

        let saved = save(Some("mine")).unwrap();

        assert_eq!(
            (saved.key.as_str(), saved.label.as_str()),
            ("mine/", "Mist")
        );
        assert_eq!(saved.left, None, "the file says what was read");
        assert_eq!(bench.mine(), ["mine/"]);
        let made = said(&bench.folders.read("mine/").unwrap().yaml);
        assert_eq!(made["metadata"]["name"], "Mist");
        assert_eq!(made["metadata"]["game"], "Palworld");
        let attack = made["pages"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|page| page["components"].as_array().unwrap())
            .find(|one| one["id"] == "attack")
            .unwrap();
        assert_eq!(
            (&attack["image"], &attack["tone"]),
            (&FIRE.into(), &"danger".into())
        );
    }

    /// A draft with a picture whose template is deleted has nowhere to go: it
    /// makes neither the file nor its folder again.
    #[test]
    fn a_picture_for_a_template_that_was_deleted_writes_nothing() {
        let bench = alone("deleted-draft", &[]);
        let (dto, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let pictures = chosen(7, fire());
        bench.folders.user.remove("mine.yaml").unwrap();
        for folder in [None, Some("mine")] {
            let why = save_as_the_page(&bench, &dto, &draft, &pictures, folder);
            assert_eq!(why.err(), Some(EditError::Changed), "{folder:?}");
        }
        assert_eq!(names_in_user(&bench), Vec::<String>::new());

        // The same for one that was a folder.
        let (bench, _) = mist_in_a_folder("deleted-folder", &[]);
        let (dto, opened) = bench.open_shown();
        let mut draft = opened.template.clone();
        button(&mut draft, "wolf").look.icon = Some(Picture::New(8));
        let water = chosen(8, picture("water.svg", "water"));
        bench.folders.user.remove("mine/").unwrap();
        let why = save_as_the_page(&bench, &dto, &draft, &water, None);
        assert_eq!(why.err(), Some(EditError::Changed));
        assert_eq!(names_in_user(&bench), Vec::<String>::new());
    }

    /// The pictures put here go with the template to a new one and to a copy,
    /// and each has its own from then on.
    #[test]
    fn a_new_one_and_a_copy_have_the_pictures_that_were_put() {
        let (bench, _) = mist_in_a_folder("copied-pictures", &[]);
        let language = UiLanguage::English;
        let copy = duplicate_on(&bench.folders, "mine/", language).unwrap();
        let (new, _) = create_on(&bench.folders, "Fog", "", Some("mine/"), language).unwrap();
        assert_eq!((copy.as_str(), new.as_str()), ("Mist 2/", "Fog/"));
        bench.folders.user.remove("mine/").unwrap();
        for key in [copy, new] {
            let package = bench.folders.read(&key).unwrap();
            assert!(package.yaml.contains(FIRE), "{key}");
            assert_eq!(check_template(&package, PANEL_SIZE), Ok(()), "{key}");
            let image = bench.root.join("user").join(&key).join(FIRE);
            assert_eq!(std::fs::read(image).unwrap(), *fire().bytes, "{key}");
        }
    }

    #[test]
    fn undone_it_is_still_a_folder() {
        let bench = alone("becomes-undone", &[]);
        let (dto, opened) = bench.open_shown();
        let first = dto.revision;
        let draft = with_image(&opened, "attack");
        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));
        let saved = saved.unwrap();
        let title = saved.title.as_deref();
        let number = keep_saved(&bench.all, first, &opened, saved.checked, &saved.key, title);
        let (dto, _) = bench.open_shown();
        assert_eq!(dto.revision, number, "it goes on from what was saved");
        assert!(dto.bases.contains(&first));

        let undone = bench.all.get(Some("mine/"), number, first).unwrap();
        let saved = bench.save_pictured(&undone, &opened.template, &BTreeMap::new(), None);

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        assert_eq!(bench.mine(), ["mine/"]);
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, called_mine());
        let picture = bench.root.join("user/mine").join(FIRE);
        assert_eq!(std::fs::read(picture).unwrap(), *fire().bytes);
        // Done again, with the file it is by now.
        let number = keep_saved(&bench.all, number, &undone, saved.checked, &saved.key, None);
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
        assert_eq!(saved.key, "Editor 2/");
        assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
        assert_eq!(files_in(&bench.root.join("builtin")), plinths);
        let copy = bench.root.join("user/Editor 2");
        assert_eq!(std::fs::read(copy.join(FIRE)).unwrap(), *fire().bytes);
        assert_eq!(
            std::fs::read_to_string(copy.join("img/sword.svg")).unwrap(),
            SWORD
        );
        assert_eq!(saved.checked.package.assets, TemplateAssets::Folder(copy));

        // One of the user's that is a file alone, saved apart.
        let bench = alone("picture-apart", &[]);
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "attack");
        let saved = save_with(
            &places_of(&bench),
            &opened,
            &draft,
            true,
            None,
            &chosen(7, fire()),
        );
        assert_eq!(saved.unwrap().key, "mine 2/");
        assert_eq!(bench.mine(), ["mine 2/", "mine.yaml"]);
        assert_eq!(bench.file(), TEMPLATE);
        let copy = bench.folders.read("mine 2/").unwrap().yaml;
        is_pictured_over(&copy, &retitled(TEMPLATE, "mine 2").unwrap());
    }

    // --- Pages ---

    /// A draft as the page sends it: what comes of `draft` after going there and back.
    fn as_sent(draft: &EditTemplate) -> EditTemplate {
        let sent = serde_json::to_string(&EditTemplateDto::from(draft.clone())).unwrap();
        let sent: EditTemplateDto = serde_json::from_str(&sent).unwrap();
        sent.into()
    }

    /// `template` without the page `place` and what is on it. What leads there stays.
    fn without_page(template: &EditTemplate, place: &Place) -> EditTemplate {
        let mut draft = template.clone();
        draft.pages.retain(|page| page.place != *place);
        draft.buttons.retain(|button| button.place != *place);
        assert_eq!(draft.pages.len() + 1, template.pages.len());
        draft
    }

    /// A page without buttons, as the page makes a new one.
    fn new_page(place: Place, rows: u16, cols: u16) -> EditPage {
        EditPage {
            place,
            name: None,
            name_language: None,
            rows,
            cols,
            min_rows: 0,
            min_cols: 0,
            background: None,
        }
    }

    #[test]
    fn an_empty_page_says_which() {
        let bench = Bench::new("page-empty", TEMPLATE);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let problem = |draft: &EditTemplate| {
            let error = check(&opened, &as_sent(draft), &situation).unwrap_err();
            let problem = problem_of(&error, "mine", UiLanguage::English);
            assert_eq!((problem.button.as_ref(), problem.step), (None, None));
            (problem.reason, problem.place, problem.folder)
        };
        // Two pages can be called the same, and one in a folder as one of the root: the name does not tell it.
        for place in [
            root_page("page_1"),
            page_in("raid", "page_1"),
            page_in("raid", "menus"),
        ] {
            let mut draft = opened.template.clone();
            let new = new_page(place.clone(), 2, 3);
            draft.pages.push(EditPage {
                name: Some("Menus".into()),
                ..new
            });
            assert_eq!(
                problem(&draft),
                ("empty-page", Some(place.into()), None),
                "{:?}",
                draft.pages.last()
            );
            assert_eq!(bench.save(&opened, &draft).err().map(|_| ()), Some(()));
            assert_eq!(bench.file(), TEMPLATE);
        }
        // One that is left empty too.
        let draft = without(&opened.template, &["attack"]);
        let combat = PlaceDto::from(root_page("combat"));
        assert_eq!(problem(&draft), ("empty-page", Some(combat), None));
        // What is wrong with a button is of no page.
        let mut draft = opened.template.clone();
        button(&mut draft, "map").label = String::new();
        let error = check(&opened, &draft, &situation).unwrap_err();
        let of_button = problem_of(&error, "mine", UiLanguage::English);
        assert_eq!((of_button.place, of_button.folder), (None, None));
    }

    /// A name holds 24 characters, which are not bytes, and is not blank.
    #[test]
    fn a_name_that_cannot_be_says_of_which_page() {
        let bench = Bench::new("page-name", TEMPLATE);
        let (_, opened) = bench.open();
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let named = |place: &Place, name: &str| {
            let mut draft = opened.template.clone();
            let mut pages = draft.pages.iter_mut();
            let page = pages.find(|page| page.place == *place).unwrap();
            page.name = Some(name.into());
            check(&opened, &as_sent(&draft), &situation)
        };
        for place in [root_page("combat"), page_in("raid", "marks")] {
            let longest = "ñ".repeat(24);
            let checked = named(&place, &longest).unwrap();
            assert!(checked.package.yaml.contains(&longest));
            for name in ["ñ".repeat(25), "  ".into()] {
                let error = named(&place, &name).unwrap_err();
                let problem = problem_of(&error, "mine", UiLanguage::English);
                assert_eq!(problem.reason, "template", "{name:?}");
                assert_eq!(problem.place, Some(place.clone().into()), "{name:?}");
                assert_eq!((problem.folder, problem.button), (None, None));
            }
        }
        // That of a folder says it is of the folder.
        let of_raid = TemplateError::from(plinth_domain::TemplateInvalid {
            at: Location::Named(Box::new(plinth_domain::NamedPart::Folder(
                plinth_domain::FolderId::new("raid").unwrap(),
            ))),
            code: InvalidCode::InvalidName {
                reason: plinth_domain::NameProblem::Empty,
            },
        });
        // Also in one of its languages.
        let in_spanish = TemplateError::InLanguage {
            language: "es".into(),
            error: Box::new(of_raid.clone()),
        };
        for error in [of_raid, in_spanish] {
            let problem = problem_of(&EditError::Template(error), "mine", UiLanguage::English);
            assert_eq!(problem.folder.as_deref(), Some("raid"));
            assert_eq!(problem.place, None);
        }
    }

    /// [`DRESSED`] with two pages more, nothing leading to them: all that a button of theirs has is only in
    /// the file. The picture is of its folder.
    fn with_art() -> String {
        with(
            DRESSED,
            "folders:\n",
            r##"  # Of the trip.
  - id: art   # drawn by hand
    name: { en: 'Art', es: "Arte" }
    # As wide as the others.
    grid: { rows: 2, cols: 4 }
    components:
      # The first one of here.
      - id: sword
        position: { row: 0, col: 0 }
        image: 'img/sword.svg'   # not an icon
        label: { en: "Sword", es: "Espada" }
        keys:   { en: "s", es: "e" }
        style: { color.button.border: "#80808080" }
      - id: light
        position: { row: 1, col: 2, col_span: 2 }
        label: "Light"
        keys: "f14"
        show:
          source: self.toggle
          states:
            # Lit.
            - { value: on, icon: "img/sword.svg", tone: danger, label: { en: "Lit", es: "Encendida" } }
            - { value: off, icon: "lucide:mic" }   # out

  - { id: plain, components: [{ id: one, position: { row: 0, col: 0 }, keys: 'o', label: "One" }] }   # in a line
folders:
"##,
        )
    }

    /// [`dressed`], with those pages.
    fn with_art_on_panel(test: &str, source: &str) -> Bench {
        let mut bench = dressed(test, source);
        let folder = bench.root.join(source).join("dressed");
        std::fs::write(folder.join("template.yaml"), with_art()).unwrap();
        let key = bench.shown().unwrap();
        let panel = Panel::new(
            &read(&bench.folders, Some(&key)).unwrap(),
            StaticKeybindProvider::none(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        );
        bench.panel = Arc::new(Mutex::new(panel.expect("it loads").named(Some(key))));
        bench
    }

    #[test]
    fn a_page_that_goes_and_comes_back_is_whole() {
        let bench = with_art_on_panel("page-undo", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let (art, plain) = (root_page("art"), root_page("plain"));
        let gone = |places: &[&Place]| {
            let mut draft = first.1.clone();
            for place in places {
                draft = without_page(&draft, place);
            }
            (first.0, as_sent(&draft))
        };
        for places in [&[&art][..], &[&plain], &[&art, &plain]] {
            let gone = gone(places);
            desk.save(&gone).unwrap();
            let after = desk.text();
            for comment in ["# Of the trip.", "# As wide as the others.", "# Lit."] {
                assert!(after.contains(comment), "{places:?}: {comment}\n{after}");
            }
            for _ in 0..3 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), with_art(), "{places:?}");
                desk.save(&gone).unwrap();
                assert_eq!(desk.text(), after, "{places:?}");
            }
            desk.save(&first).unwrap();
        }

        // With other changes saved in between, and one more once it is back.
        desk.save(&gone(&[&art])).unwrap();
        let second = desk.moment();
        desk.save(&of(&second, |draft| button(draft, "chat").tap = key("t")))
            .unwrap();
        desk.save(&of(&first, |draft| button(draft, "light").tap = key("f15")))
            .unwrap();
        assert_eq!(desk.text(), with(&with_art(), "\"f14\"", "\"f15\""));
    }

    /// The first page goes with the folder that is only opened from it.
    #[test]
    fn a_folder_that_goes_with_a_page_comes_back_with_it() {
        let bench = with_art_on_panel("page-folder", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let mut draft = without_page(&first.1, &root_page("main"));
        draft = without_page(&draft, &page_in("raid", "marks"));
        draft.folders.clear();
        let gone = (first.0, as_sent(&draft));
        desk.save(&gone).unwrap();
        let text = desk.text();
        assert_eq!(said(&text).get("folders"), None);
        assert_eq!(said(&text)["pages"][0]["id"], "art");
        assert!(text.contains("# Only in a raid."), "{text}");
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), with_art());
    }

    #[test]
    fn a_page_that_goes_comes_back_in_a_copy() {
        for (source, copy) in [("builtin", false), ("user", true)] {
            let bench = with_art_on_panel(&format!("page-copy-{source}"), source);
            let mut desk = Desk::new(&bench);
            let from = desk.now.key.clone();
            let first = desk.moment();
            let gone = (first.0, without_page(&first.1, &root_page("art")));
            desk.save_as(&gone, copy).unwrap();
            assert_ne!(desk.now.key, from);
            desk.save(&first).unwrap();
            let titled = with(&with_art(), r#""Dressed""#, r#""Dressed 2""#);
            assert_eq!(desk.text(), titled);
            // It draws its pictures from its own folder.
            let images = desk.now.images.keys().filter(|key| *key == "img/sword.svg");
            assert_eq!(images.count(), 1, "{source}");
            let from = read(&bench.folders, from.as_deref()).unwrap();
            assert_eq!(from.yaml, with_art());
        }
    }

    /// A file alone that is a folder from that save on, for the picture that is put in it: the page that went in
    /// the same save comes back, and so does one with that picture.
    #[test]
    fn a_page_comes_back_in_what_is_a_folder_since() {
        let states = r##"  - id: art
    # With its states.
    components:
      - id: light
        position: { row: 0, col: 0 }
        label: 'Light'
        icon: "lucide:mic"
        keys: "f14"
        show: { source: self.toggle, states: [{ value: on, tone: danger, label: { en: "Lit", es: "Encendida" } }] }
folders:
"##;
        let yaml = with(TEMPLATE, "folders:\n", states);
        let bench = Bench::new("page-becomes", &yaml);
        let (dto, opened) = bench.open_shown();
        let first = dto.revision;
        let draft = without_page(&with_image(&opened, "attack"), &root_page("art"));
        let pictures = chosen(7, fire());
        let asked = bench.save_pictured(&opened, &draft, &pictures, None);
        assert_eq!(asked.err(), Some(EditError::NeedsFolder("mine".into())));
        assert_eq!(bench.file(), yaml);

        let saved = bench.save_pictured(&opened, &draft, &pictures, Some("mine"));
        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        let text = bench.folders.read("mine/").unwrap().yaml;
        assert_eq!(said(&text)["pages"].as_array().unwrap().len(), 2);
        assert!(text.contains("# With its states."), "{text}");
        let title = saved.title.as_deref();
        let number = keep_saved(&bench.all, first, &opened, saved.checked, "mine/", title);

        // Undone: all of it, without the picture.
        let undone = bench.all.get(Some("mine/"), number, first).unwrap();
        let back = as_sent(&opened.template);
        let saved = bench.save_pictured(&undone, &back, &BTreeMap::new(), None);
        let saved = saved.unwrap();
        let titled = retitled(&yaml, "mine").unwrap();
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, titled);
        assert_eq!(bench.mine(), ["mine/"]);
        let number = keep_saved(&bench.all, number, &undone, saved.checked, "mine/", None);

        // The page of the picture goes, and comes back with the file it is by now.
        let opened = bench.all.get(Some("mine/"), number, number).unwrap();
        let mut pictured = opened.template.clone();
        button(&mut pictured, "attack").look.image = Some(Picture::File(FIRE.into()));
        let saved = bench.save_pictured(&opened, &pictured, &BTreeMap::new(), None);
        let with_it = bench.folders.read("mine/").unwrap().yaml;
        let number = keep_saved(
            &bench.all,
            number,
            &opened,
            saved.unwrap().checked,
            "mine/",
            None,
        );
        let opened = bench.all.get(Some("mine/"), number, number).unwrap();
        let gone = without_page(&opened.template, &root_page("combat"));
        let saved = bench.save_pictured(&opened, &gone, &BTreeMap::new(), None);
        let after = keep_saved(
            &bench.all,
            number,
            &opened,
            saved.unwrap().checked,
            "mine/",
            None,
        );
        let undone = bench.all.get(Some("mine/"), after, number).unwrap();
        bench
            .save_pictured(&undone, &opened.template, &BTreeMap::new(), None)
            .unwrap();
        assert_eq!(bench.folders.read("mine/").unwrap().yaml, with_it);
        let picture = bench.root.join("user/mine").join(FIRE);
        assert_eq!(std::fs::read(picture).unwrap(), *fire().bytes);
    }

    /// Two pages, whose buttons have states with keys and a macro of their own, and what they do by language in the
    /// two ways there are; in Spanish, `to_more` leads to the second page.
    const STATES_IN_TWO: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - id: to_more
        position: { row: 0, col: 0 }
        label: "Lamp"
        steps: { en: [{ keys: "a" }], es: [{ keys: "b" }, { action: "app.go_to_page:more" }] }
        show:
          source: self.toggle
          states:
            # It burns.
            - { value: on, label: { en: "Lit", es: "Encendida" }, keys: "i" }
            - { value: off, steps: [{ keys: "k" }] }
  - id: more
    components:
      - id: door
        position: { row: 0, col: 0 }
        label: "Door"
        keys: "o"
        languages: { es: { keys: "p" } }
        show:
          source: self.toggle
          states:
            # Shut, in each language.
            - { value: on, label: "Shut", languages: { es: { label: "Cerrada" } }, keys: "s" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

    /// [`STATES_IN_TWO`] on the panel of who has `language`.
    fn states_in_two(test: &str, language: &str) -> Bench {
        let bench = Bench::new(test, STATES_IN_TWO);
        let tag = LanguageTag::parse(language).unwrap();
        let mut panel = bench.panel.lock().unwrap();
        panel.set_languages(vec![tag.clone()], Some(tag));
        drop(panel);
        bench
    }

    /// What goes with a page of a button that does something else in another language leaves its states as they
    /// were, in all of them; and all of it comes back as it was written.
    #[test]
    fn a_page_goes_and_comes_back_with_its_states_in_every_language() {
        for language in ["en", "es"] {
            let bench = states_in_two("page-states", language);
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let mut draft = without_page(&first.1, &root_page("more"));
            let without_it = |action: &mut EditAction| {
                let EditAction::Steps(steps) = action else {
                    panic!("it is a macro");
                };
                steps.retain(|step| !matches!(step, EditStep::App(_)));
            };
            let lamp = button(&mut draft, "to_more");
            lamp.tap.as_mut().map(without_it).unwrap();
            assert_eq!(lamp.apart.len(), 1);
            without_it(&mut lamp.apart[0].action);
            let gone = (first.0, draft);
            desk.save(&gone).unwrap();

            let start = STATES_IN_TWO.find("  - id: more\n").unwrap();
            let end = STATES_IN_TWO.find("sidebar:").unwrap();
            // No comment goes with it.
            let said = "            # Shut, in each language.\n";
            let left = [&STATES_IN_TWO[..start], said, &STATES_IN_TWO[end..]].concat();
            let left = with(&left, r#", { action: "app.go_to_page:more" }"#, "");
            assert_eq!(desk.text(), left, "{language}");
            for _ in 0..2 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), STATES_IN_TWO, "{language}");
                desk.save(&gone).unwrap();
                assert_eq!(desk.text(), left, "{language}");
            }
        }
    }

    /// A button that in Spanish only led to the page that goes loses what it does with it, and is given the same it
    /// did, before any of that is saved: it is written, for everybody, and what it was comes back whole.
    #[test]
    fn what_is_given_again_once_a_page_is_gone_is_saved() {
        for (own, does) in [
            (r#"keys: "a""#, key("a")),
            (
                r#"action: "app.home""#,
                Some(EditAction::App("app.home".into())),
            ),
        ] {
            let yaml = format!(
                r##"schema_version: "1"
metadata: {{ game: "Game", version: "1", author: "me" }}
pages:
  - id: main
    components:
      # The first one.
      - id: lamp
        position: {{ row: 0, col: 0 }}
        label: "Lamp"
        {own}  # by hand
        languages: {{ es: {{ action: "app.go_to_page:more" }} }}
        tone: danger
  - id: more
    components:
      - {{ id: chat, position: {{ row: 0, col: 0 }}, keys: "enter", label: "Chat" }}
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"##
            );
            for yaml in [crlf(&yaml), yaml] {
                let bench = Bench::new("given-again", &yaml);
                let mut desk = Desk::new(&bench);
                let first = desk.moment();
                let mut draft = without_page(&first.1, &root_page("more"));
                let lamp = button(&mut draft, "lamp");
                assert_eq!((&lamp.tap, lamp.apart.len()), (&does, 1), "{own}");
                lamp.apart.clear();
                let gone = (first.0, draft);

                let saved = desk.save(&gone);

                assert_eq!(saved, Ok(()), "{own}");
                let text = desk.text();
                let mut wanted = said(&yaml);
                wanted["pages"].as_array_mut().unwrap().pop();
                let lamp = wanted["pages"][0]["components"][0].as_object_mut();
                assert!(lamp.unwrap().remove("languages").is_some());
                assert_eq!(said(&text), wanted, "{own}");
                assert!(text.contains("# The first one."), "{text}");
                for _ in 0..2 {
                    desk.save(&first).unwrap();
                    assert_eq!(desk.text(), yaml);
                    desk.save(&gone).unwrap();
                    assert_eq!(desk.text(), text);
                }
            }
        }
    }

    /// A folder with a button of states and other languages in it, and one that opens it that has them too.
    const FOLDER_OF_STATES: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
      # The way in.
      - id: to_deep
        position: { row: 0, col: 1 }
        label: { en: "Deep", es: "Hondo" }   # both
        steps: { en: [{ keys: "a" }, { action: "app.open_folder:deep" }], es: [{ keys: "b" }, { action: "app.open_folder:deep" }] }
        show:
          source: self.toggle
          states:
            # It burns.
            - { value: on, label: { en: "Lit", es: "Encendida" }, tone: danger }
folders:
  - id: deep
    name: 'Deep'   # by hand
    pages:
      - id: main
        # Of the door.
        components:
          - { id: out, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
          - id: door
            position: { row: 0, col: 1 }
            label: "Door"
            keys: 'o'
            languages: { es: { keys: "p" } }
            show:
              source: self.toggle
              states:
                - { value: on, label: "Shut", languages: { es: { label: "Cerrada" } }, keys: "s" }
                - { value: off, steps: [{ keys: "k" }], style: { color.button.border: "#ff0000" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

    /// The folder goes with what opens it, and all of it comes back as it was written: undone at once, once it is
    /// saved, and once something else is saved after that; with each language in front and each end of line.
    #[test]
    fn a_folder_of_states_in_other_languages_comes_back_whole() {
        for (language, yaml) in ["en", "es"].into_iter().flat_map(|tag| {
            [
                (tag, FOLDER_OF_STATES.to_string()),
                (tag, crlf(FOLDER_OF_STATES)),
            ]
        }) {
            let bench = Bench::new("folder-states", &yaml);
            let tag = LanguageTag::parse(language).unwrap();
            let mut panel = bench.panel.lock().unwrap();
            panel.set_languages(vec![tag.clone()], Some(tag));
            drop(panel);
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            // With the folder there, nothing is a change.
            desk.save(&(first.0, as_sent(&first.1))).unwrap();
            assert_eq!(desk.text(), yaml, "{language}");

            let mut draft = without_folder(&first.1, "deep");
            draft.buttons.retain(|button| button.id != "to_deep");
            let gone = (first.0, as_sent(&draft));
            desk.save(&gone).unwrap();
            let text = desk.text();
            let mut wanted = said(&yaml);
            wanted.as_object_mut().unwrap().remove("folders");
            wanted["pages"][0]["components"]
                .as_array_mut()
                .unwrap()
                .pop();
            let mut is = said(&text);
            let folders = is.as_object_mut().unwrap().remove("folders");
            assert!(folders.is_none_or(|left| left == serde_json::json!([])));
            // The page is as large as it was.
            let size = serde_json::json!({ "rows": 1, "cols": 2 });
            wanted["pages"][0]["grid"] = size;
            assert_eq!(is, wanted, "{language}");

            for _ in 0..2 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), yaml, "{language}");
                desk.save(&gone).unwrap();
                assert_eq!(desk.text(), text, "{language}");
            }
            // With another change saved in between, on what is left.
            let later = desk.moment();
            desk.save(&of(&later, |draft| button(draft, "map").tap = key("n")))
                .unwrap();
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), yaml, "{language}");
        }
    }

    /// What a button does in another language and what it does in a state are each written in their place.
    #[test]
    fn a_state_and_another_language_are_not_taken_for_each_other() {
        let bench = states_in_two("states-apart", "en");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let sends = |key: &str| {
            EditAction::Steps(vec![EditStep::Keys {
                keys: vec![key.into()],
                hold_ms: None,
            }])
        };
        type Put<'a> = &'a dyn Fn(&mut EditTemplate);
        let all: [(Put, &str, &str); 6] = [
            (
                &|draft| button(draft, "to_more").tap = Some(sends("f1")),
                r#"[{ keys: "a" }]"#,
                r#"[{ keys: "f1" }]"#,
            ),
            (
                &|draft| button(draft, "to_more").apart[0].action = sends("f2"),
                r#"[{ keys: "b" }, { action: "app.go_to_page:more" }]"#,
                r#"[{ keys: "f2" }]"#,
            ),
            (
                &|draft| button(draft, "to_more").faces[0].tap = key("f3"),
                r#"keys: "i""#,
                r#"keys: "f3""#,
            ),
            (
                &|draft| button(draft, "to_more").faces[1].tap = Some(sends("f4")),
                r#"[{ keys: "k" }]"#,
                r#"[{ keys: "f4" }]"#,
            ),
            (
                &|draft| button(draft, "door").apart[0].action = key("f5").unwrap(),
                r#"es: { keys: "p" }"#,
                r#"es: { keys: "f5" }"#,
            ),
            (
                &|draft| button(draft, "door").faces[0].tap = key("f6"),
                r#"keys: "s""#,
                r#"keys: "f6""#,
            ),
        ];
        let mut whole = first.1.clone();
        let mut text = STATES_IN_TWO.to_string();
        for (put, was, is) in all {
            desk.save(&of(&first, put)).unwrap();
            assert_eq!(desk.text(), with(STATES_IN_TWO, was, is));
            put(&mut whole);
            text = with(&text, was, is);
        }
        desk.save(&(first.0, whole)).unwrap();
        assert_eq!(desk.text(), text);
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), STATES_IN_TWO);
    }

    /// Whatever page of whatever template is taken away and saved, undoing it and saving again leaves the file
    /// as it was. One that something leads to stays: what goes with it is of the page.
    #[test]
    fn every_page_of_every_template_comes_back() {
        let templates = every_template();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let came_back = std::sync::atomic::AtomicUsize::new(0);
        let situation = Situation {
            on_panel: None,
            size: PANEL_SIZE,
        };
        let work = || {
            while let Some((path, package)) = templates.get(next.fetch_add(1, Ordering::SeqCst)) {
                let languages = EditLanguages {
                    texts: LanguageTag::parse("es").ok(),
                    keys: LanguageTag::parse("es").ok(),
                };
                let on_disk = |yaml: &str| {
                    let package = TemplatePackage {
                        yaml: yaml.to_string(),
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
                        own: Vec::new(),
                    }
                };
                if open(package, &languages).unwrap().read_only.is_some() {
                    continue;
                }
                let as_it_was = on_disk(&package.yaml);
                for page in &as_it_was.template.pages {
                    let all = OpenedTemplates::default();
                    let first = all.read(as_it_was.clone());
                    let opened = all.get(Some("mine.yaml"), first, first).unwrap();
                    let draft = without_page(&opened.template, &page.place);
                    let Ok(checked) = check(&opened, &draft, &situation) else {
                        continue;
                    };
                    let saved = checked.package.yaml.clone();
                    let number = keep_saved(&all, first, &opened, checked, "mine.yaml", None);
                    assert_eq!(all.read(on_disk(&saved)), number);
                    let undone = all.get(Some("mine.yaml"), number, first).unwrap();
                    let back = check(&undone, &opened.template, &situation).unwrap();
                    let name = path.display();
                    assert!(
                        back.package.yaml == package.yaml,
                        "{name}: {:?}",
                        page.place
                    );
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
        assert!(came_back > 20, "{came_back}");
    }

    #[test]
    fn the_panel_goes_to_the_first_page_when_its_own_is_gone() {
        use crate::panel::NavIntentDto;
        let to = |page: &str| NavIntentDto::GoToPage { page: page.into() };
        let into = |folder: &str| NavIntentDto::OpenFolder {
            folder: folder.into(),
        };
        let pages = include_str!("../tests/fixtures/templates/pages.yaml");
        let gate = root_page("gate");
        for (moves, place, view) in [
            // The one it shows; another one; and one of the folder that is open.
            (vec![to("gate")], &gate, "root/main"),
            (vec![to("camp")], &gate, "root/camp"),
            (
                vec![into("bag"), NavIntentDto::NextPage],
                &page_in("bag", "second"),
                "root/main",
            ),
            (vec![into("bag")], &gate, "bag/maps"),
        ] {
            let bench = Bench::new("page-shown", pages);
            for one in &moves {
                bench.panel.lock().unwrap().navigate(one).unwrap();
            }
            let was = bench.panel.lock().unwrap().render().view.key;
            assert_ne!(was, "root/main", "{moves:?}");
            let (_, opened) = bench.open();
            let draft = without_page(&opened.template, place);
            let saved = bench.save(&opened, &as_sent(&draft)).unwrap();
            assert_eq!(saved.not_shown, None);
            let now = bench.panel.lock().unwrap().render().view.key;
            assert_eq!(now, view, "{moves:?} without {place:?}");
        }
        // Put first, a page is the one that opens, and the panel stays where it is.
        let bench = Bench::new("page-first", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        draft.pages.swap(0, 1);
        bench.save(&opened, &as_sent(&draft)).unwrap();
        let view = bench.panel.lock().unwrap().render().view.key;
        assert_eq!(view, "root/menus");
        let started = Bench::new("page-started", &bench.file());
        let view = started.panel.lock().unwrap().render().view.key;
        assert_eq!(view, "root/combat");
    }

    /// The drafts the page sends for each thing that is done to a page of the template of the tests, what is
    /// wrong with each, and how the template is once it is saved. `ui/src/store/editorStorePages.test.ts` does
    /// the same in the page, and checks that it sends that; its backend answers what is there.
    #[test]
    fn what_the_page_sends_of_its_pages_is_answered() {
        // Not a `Value`: the page compares templates with their fields in the order they come in.
        #[derive(Serialize)]
        struct Answer {
            name: &'static str,
            draft: EditTemplateDto,
            problem: Option<ProblemDto>,
            after: Option<EditTemplateDto>,
        }
        let page = |draft: &mut EditTemplate, id: &str| {
            let at = draft.pages.iter().position(|p| p.place == root_page(id));
            at.unwrap()
        };
        let in_root = |draft: &mut EditTemplate| {
            draft.pages.insert(2, new_page(root_page("page_1"), 2, 3));
        };
        type Edit<'a> = &'a dyn Fn(&mut EditTemplate);
        let edits: [(&'static str, Edit<'_>); 18] = [
            ("a page more", &in_root),
            ("a page more with a button", &|draft| {
                in_root(draft);
                let new = new_button("button_1", root_page("page_1"), 0, 0);
                draft.buttons.push(new);
            }),
            ("a page more in a folder", &|draft| {
                let place = page_in("raid", "page_1");
                draft.pages.push(new_page(place.clone(), 1, 2));
                let mut back = new_button("button_1", place, 0, 0);
                back.label = "Back".into();
                back.tap = Some(EditAction::App("app.back".into()));
                draft.buttons.push(back);
            }),
            ("a page less", &|draft| {
                *draft = without_page(draft, &root_page("combat"));
            }),
            ("a page and its folder less", &|draft| {
                *draft = without_page(draft, &root_page("menus"));
                *draft = without_page(draft, &page_in("raid", "marks"));
                draft.folders.clear();
            }),
            ("a page put first", &|draft| draft.pages.swap(0, 1)),
            ("a page with another name", &|draft| {
                let at = page(draft, "combat");
                draft.pages[at].name = Some("Fights".into());
            }),
            ("a page without a name", &|draft| {
                let at = page(draft, "combat");
                draft.pages[at].name = None;
            }),
            ("the only button of a page less", &|draft| {
                draft.buttons.retain(|button| button.id != "attack");
            }),
            ("a folder more", &|draft| {
                folder_in(draft, root_page("menus"), (0, 2), "")
            }),
            ("a folder more with a name", &|draft| {
                folder_in(draft, root_page("menus"), (0, 2), "Spells");
            }),
            ("a folder more that stays open", &|draft| {
                folder_in(draft, root_page("menus"), (0, 2), "Spells");
                draft.folders[1].after_press = AfterPress::Stay;
            }),
            ("a folder more inside another", &|draft| {
                // Its only page is full: it has a row more.
                draft.pages[2].rows = 2;
                folder_in(draft, page_in("raid", "marks"), (1, 0), "Spells");
            }),
            ("a folder with another name", &|draft| {
                draft.folders[0].name = Some("Bosses".into());
                button(draft, "open_raid").label = "Bosses".into();
            }),
            ("a folder without the name it had", &|draft| {
                draft.folders[0].name = None;
                button(draft, "open_raid").label = String::new();
            }),
            ("a folder that goes back to the start", &|draft| {
                draft.folders[0].after_press = AfterPress::Home;
            }),
            ("a folder less", &|draft| {
                *draft = without_folder(draft, "raid");
            }),
            ("the only button that opens a folder less", &|draft| {
                draft.buttons.retain(|button| button.id != "open_raid");
            }),
        ];
        let mut answers = Vec::new();
        for (name, edit) in edits {
            let bench = Bench::new("page-sent", TEMPLATE);
            let (_, opened) = bench.open();
            let mut draft = opened.template.clone();
            edit(&mut draft);
            let sent = EditTemplateDto::from(draft);
            let situation = Situation::of(&*bench.panel.lock().unwrap());
            let checked = check(&opened, &sent.clone().into(), &situation);
            let problem = checked
                .err()
                .map(|error| problem_of(&error, "editor", UiLanguage::English));
            let saved = bench.save(&opened, &sent.clone().into());
            assert_eq!(saved.is_ok(), problem.is_none(), "{name}");
            let after = saved.ok().map(|_| bench.open().0.template);
            answers.push(Answer {
                name,
                draft: sent,
                problem,
                after,
            });
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/testing/fixtures/page-edits.json"
        );
        let answers = serde_json::to_string_pretty(&answers).unwrap() + "\n";
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            std::fs::write(path, &answers).unwrap();
        }
        // Git may have given it the ends of line of Windows.
        let shared = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert!(answers == shared, "run it with PLINTH_UPDATE_FIXTURES=1");
    }

    /// What the page takes away with each page and folder of some templates, as Rust says it has to be, can be
    /// saved, and it is all there is to it. `leaving.json` has it, and the page reads the same.
    #[test]
    fn what_is_left_without_a_page_is_saved() {
        #[derive(Deserialize)]
        struct Left {
            name: String,
            /// Of who has it opened: what a button does in the others is not what it shows.
            language: Option<String>,
            template: EditTemplateDto,
            cases: Vec<Case>,
        }
        #[derive(Deserialize)]
        struct Case {
            target: serde_json::Value,
            refused: Option<String>,
            after: Option<EditTemplateDto>,
        }
        let all = include_str!("../../../ui/src/testing/fixtures/leaving.json");
        let all: Vec<Left> = serde_json::from_str(all).unwrap();
        let mut reasons = BTreeMap::<Option<&str>, usize>::new();
        for Left {
            name,
            language,
            template,
            cases,
        } in &all
        {
            let yaml = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("tests/fixtures/templates/{name}.yaml"));
            let yaml = std::fs::read_to_string(yaml).unwrap();
            for Case {
                target,
                refused,
                after,
            } in cases
            {
                *reasons.entry(refused.as_deref()).or_default() += 1;
                let Some(after) = after else { continue };
                let bench = Bench::new("page-left", &yaml);
                let tag = language
                    .as_ref()
                    .map(|tag| LanguageTag::parse(tag).unwrap());
                let texts = tag.clone().into_iter().collect();
                bench.panel.lock().unwrap().set_languages(texts, tag);
                let (_, opened) = bench.open();
                let what = format!("{name} in {language:?} without {target}");
                let read = EditTemplateDto::from(opened.template.clone());
                assert_eq!(read, *template, "{what}: it is what the page has");
                let draft = EditTemplate::from(after.clone());
                let saved = match (bench.save(&opened, &draft), refused) {
                    (Err(error), Some(refused)) => {
                        let problem = problem_of(&error, "mine", UiLanguage::English);
                        assert_eq!(problem.reason, refused, "{what}");
                        assert_eq!(bench.file(), yaml, "{what}");
                        continue;
                    }
                    (saved, None) => saved.unwrap_or_else(|error| panic!("{what}: {error:?}")),
                    (Ok(_), Some(_)) => panic!("{what} is saved"),
                };
                // Read again it is the draft: the page has nothing to save, also after it is undone and redone.
                let read = &saved.template;
                assert_eq!(read.folders, draft.folders, "{what}");
                assert_eq!(read.buttons.len(), draft.buttons.len(), "{what}");
                for button in &read.buttons {
                    let sent = draft.buttons.iter().find(|one| one.id == button.id);
                    assert_eq!(button.apart, sent.unwrap().apart, "{what}: {}", button.id);
                }
                let comments = |text: &str| -> Vec<String> {
                    let lines = text.lines().map(str::trim);
                    let lines = lines.filter(|line| line.starts_with('#'));
                    let mut all: Vec<String> = lines.map(str::to_string).collect();
                    all.sort();
                    all
                };
                assert_eq!(comments(&bench.file()), comments(&yaml), "{what}");
                bench.save(&bench.open().1, &draft).unwrap();
            }
        }
        for why in [
            None,
            Some("only-page"),
            Some("empty-page"),
            Some("no-way-out"),
        ] {
            assert!(reasons.contains_key(&why), "{why:?} of {reasons:?}");
        }
    }

    // --- Folders ---

    use plinth_domain::Gesture;

    /// Puts in `draft` what the page sends for a new folder called `name`, or none: it, its page as large as
    /// the one it is opened from, its way out, and what opens it, at `at` of `from`.
    fn folder_in(draft: &mut EditTemplate, from: Place, at: (u16, u16), name: &str) {
        let page = draft.pages.iter().find(|page| page.place == from);
        let (rows, cols) = page.map_or((1, 1), |page| (page.rows, page.cols));
        let parent = match &from {
            Place::Page { folder, .. } => folder.clone(),
            Place::Sidebar => None,
        };
        draft.folders.push(EditFolder {
            id: "folder_1".into(),
            name: (!name.is_empty()).then(|| name.to_string()),
            name_language: None,
            after_press: AfterPress::Close,
            parent,
        });
        let inside = page_in("folder_1", "page_1");
        draft.pages.push(new_page(inside.clone(), rows, cols));
        let app = |action: &str| Some(EditAction::App(action.into()));
        draft.buttons.push(EditButton {
            label: "Back".into(),
            tap: app("app.back"),
            ..new_button("button_1", inside, 0, 0)
        });
        draft.buttons.push(EditButton {
            label: name.into(),
            tap: app("app.open_folder:folder_1"),
            ..new_button("button_2", from, at.0, at.1)
        });
    }

    /// `template` without the folder `id`, what is in it and each button whose tap opens it.
    fn without_folder(template: &EditTemplate, id: &str) -> EditTemplate {
        let mut draft = template.clone();
        let is_in =
            |place: &Place| matches!(place, Place::Page { folder: Some(one), .. } if one == id);
        let opens = EditAction::App(format!("app.open_folder:{id}"));
        draft.folders.retain(|folder| folder.id != id);
        draft.pages.retain(|page| !is_in(&page.place));
        draft
            .buttons
            .retain(|button| !is_in(&button.place) && button.tap.as_ref() != Some(&opens));
        assert_eq!(draft.folders.len() + 1, template.folders.len());
        draft
    }

    /// What is wrong with `draft` as the page gets it, once it has gone there and back.
    fn problem_with(bench: &Bench, opened: &Opened, draft: &EditTemplate) -> Option<ProblemDto> {
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let error = check(opened, &as_sent(draft), &situation).err()?;
        Some(problem_of(&error, "mine", UiLanguage::English))
    }

    #[test]
    fn a_new_folder_without_a_name_is_not_saved() {
        let bench = Bench::new("folder-unnamed", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        folder_in(&mut draft, root_page("menus"), (0, 2), "");
        let told = |draft: &EditTemplate| {
            let problem = problem_with(&bench, &opened, draft).expect("it is wrong");
            assert_eq!((&problem.button, &problem.place), (&None, &None));
            (problem.reason, problem.folder)
        };
        let unnamed = |id: &str| ("no-folder-name", Some(id.to_string()));
        // Before the name of the button that opens it, which is given with it.
        assert_eq!(told(&draft), unnamed("folder_1"));
        let error = bench.save(&opened, &as_sent(&draft)).unwrap_err();
        assert_eq!(error, EditError::NoFolderName("folder_1".into()));
        assert_eq!(bench.file(), TEMPLATE);

        // A page without buttons is told before, and with something in it, the folder.
        let mut empty = draft.clone();
        empty.pages.push(new_page(root_page("page_2"), 1, 1));
        let problem = problem_with(&bench, &opened, &empty).unwrap();
        assert_eq!(problem.reason, "empty-page");
        assert_eq!(problem.folder, None);

        // With one it can be saved, and only then is what the button lacks told.
        draft.folders[1].name = Some("Spells".into());
        let problem = problem_with(&bench, &opened, &draft).unwrap();
        assert_eq!(problem.reason, "no-name");
        assert_eq!(problem.button.as_deref(), Some("button_2"));
        button(&mut draft, "button_2").label = "Spells".into();
        assert_eq!(problem_with(&bench, &opened, &draft), None);

        // One that had it cannot lose it, whatever it does.
        let mut lost = opened.template.clone();
        lost.folders[0].name = None;
        assert_eq!(told(&lost), unnamed("raid"));
        lost.folders[0].after_press = AfterPress::Stay;
        assert_eq!(told(&lost), unnamed("raid"));
        assert_eq!(bench.file(), TEMPLATE);
    }

    /// A template can have a folder without a name: it is not asked for because something else changes.
    #[test]
    fn one_that_had_none_is_saved() {
        let name = "  - id: raid\n    name: \"Raid\"\n";
        let yaml = with(TEMPLATE, name, "  - id: raid\n");
        let bench = Bench::new("folder-had-none", &yaml);
        let (_, opened) = bench.open();
        assert_eq!(opened.template.folders[0].name, None);
        let mut draft = opened.template.clone();
        button(&mut draft, "map").tap = key("h");
        draft.folders[0].after_press = AfterPress::Stay;
        bench.save(&opened, &as_sent(&draft)).unwrap();
        let mut expected = said(&yaml);
        expected["pages"][0]["components"][0]["keys"] = "h".into();
        expected["folders"][0]["after_press"] = "stay".into();
        assert_eq!(said(&bench.file()), expected);

        // Another one, new, has to have it all the same; and given one, it is written.
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        folder_in(&mut draft, root_page("menus"), (0, 2), "");
        let problem = problem_with(&bench, &opened, &draft).unwrap();
        assert_eq!(problem.folder.as_deref(), Some("folder_1"));
        let mut draft = opened.template.clone();
        draft.folders[0].name = Some("Bosses".into());
        bench.save(&opened, &as_sent(&draft)).unwrap();
        assert_eq!(said(&bench.file())["folders"][0]["name"], "Bosses");
        // And then it has one to lose.
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        draft.folders[0].name = None;
        let problem = problem_with(&bench, &opened, &draft).unwrap();
        assert_eq!(problem.reason, "no-folder-name");
    }

    /// 24 characters, which are not bytes, for one that is there and for a new one.
    #[test]
    fn the_name_of_a_folder_has_up_to_24_characters() {
        let bench = Bench::new("folder-name", TEMPLATE);
        let (_, opened) = bench.open();
        let mut draft = opened.template.clone();
        folder_in(&mut draft, root_page("menus"), (0, 2), "Spells");
        for (at, id) in ["raid", "folder_1"].into_iter().enumerate() {
            for (name, fits) in [
                ("ñ".repeat(24), true),
                ("ñ".repeat(25), false),
                (" ".into(), false),
            ] {
                let mut draft = draft.clone();
                draft.folders[at].name = Some(name.clone());
                let problem = problem_with(&bench, &opened, &draft);
                match problem {
                    None => assert!(fits, "{id} is {name:?}"),
                    Some(problem) => {
                        assert!(!fits, "{id} is {name:?}: {}", problem.message);
                        assert_eq!(problem.reason, "template");
                        assert_eq!(problem.folder.as_deref(), Some(id));
                    }
                }
            }
        }
    }

    /// Whatever it does after a key, it opens, its page has its way out, and it does it.
    #[test]
    fn a_new_folder_works_on_the_panel() {
        for (after, then) in [
            (AfterPress::Close, "raid/marks"),
            (AfterPress::Home, "root/menus"),
            (AfterPress::Stay, "folder_1/page_1"),
        ] {
            let bench = Bench::new("folder-works", TEMPLATE);
            let (_, opened) = bench.open();
            let mut draft = opened.template.clone();
            draft.pages[2].rows = 2;
            // Inside another one, to tell closing from going back to the start.
            folder_in(&mut draft, page_in("raid", "marks"), (1, 0), "Spells");
            draft.folders[1].after_press = after;
            let inside = page_in("folder_1", "page_1");
            let mut cast = new_button("button_3", inside, 0, 1);
            (cast.label, cast.tap) = ("Cast".into(), key("x"));
            draft.buttons.push(cast);
            let saved = bench.save(&opened, &as_sent(&draft)).unwrap();
            assert_eq!(saved.not_shown, None);

            let mut panel = bench.panel.lock().unwrap();
            let mut tap = |id: &str| {
                let seen = panel.render().view.key;
                let answer = panel.answer_press(id, &seen, false, Gesture::Tap);
                answer.unwrap().view.view.key
            };
            assert_eq!(tap("open_raid"), "raid/marks");
            assert_eq!(tap("button_2"), "folder_1/page_1");
            assert_eq!(tap("button_1"), "raid/marks", "its way out");
            tap("button_2");
            assert_eq!(tap("button_3"), then, "{after:?}");
        }
    }

    /// A folder made, named and changed, one inside it, and each of them taken away: saved, undone and done
    /// again as many times as wanted, the file is each time as it was, whole.
    #[test]
    fn a_folder_comes_back_as_it_was() {
        let bench = with_art_on_panel("folder-undo", "user");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        type Edit<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate));
        let edits: [Edit<'_>; 5] = [
            ("made", &|draft| {
                folder_in(draft, root_page("art"), (0, 1), "Spells");
            }),
            ("named", &|draft| {
                draft.folders[0].name = Some("Bosses".into());
            }),
            ("changed", &|draft| {
                draft.folders[0].after_press = AfterPress::Stay;
            }),
            ("taken away", &|draft| {
                *draft = without_folder(draft, "raid")
            }),
            ("another in its place", &|draft| {
                *draft = without_folder(draft, "raid");
                folder_in(draft, root_page("art"), (0, 1), "Spells");
            }),
        ];
        for (what, edit) in edits {
            let done = of(&first, |draft| edit(draft));
            let done = (done.0, as_sent(&done.1));
            desk.save(&done)
                .unwrap_or_else(|error| panic!("{what}: {error:?}"));
            let after = desk.text();
            assert_ne!(after, with_art(), "{what}");
            for _ in 0..2 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), with_art(), "{what}");
                desk.save(&done).unwrap();
                assert_eq!(desk.text(), after, "{what}");
            }
            desk.save(&first).unwrap();
        }

        // Made in one save, another inside it in the next, and both taken away in the third.
        desk.save(&of(&first, |draft| {
            folder_in(draft, root_page("art"), (0, 1), "Spells");
        }))
        .unwrap();
        let second = desk.moment();
        let one = desk.text();
        let nested = of(&second, |draft| {
            let inside = page_in("folder_2", "page_2");
            draft.folders.push(EditFolder {
                id: "folder_2".into(),
                name: Some("Fire".into()),
                name_language: None,
                after_press: AfterPress::Home,
                parent: Some("folder_1".into()),
            });
            draft.pages.push(new_page(inside.clone(), 1, 1));
            let mut home = new_button("button_3", inside, 0, 0);
            home.tap = Some(EditAction::App("app.home".into()));
            let mut open = new_button("button_4", page_in("folder_1", "page_1"), 0, 1);
            open.tap = Some(EditAction::App("app.open_folder:folder_2".into()));
            draft.buttons.extend([home, open]);
        });
        desk.save(&nested).unwrap();
        let third = desk.moment();
        let two = desk.text();
        assert_eq!(
            third.1.folders.last().unwrap().parent.as_deref(),
            Some("folder_1")
        );
        let gone = (
            third.0,
            without_folder(&without_folder(&third.1, "folder_2"), "folder_1"),
        );
        desk.save(&gone).unwrap();
        assert_eq!(said(&desk.text())["folders"], said(&with_art())["folders"]);
        for (moment, text) in [(&third, &two), (&second, &one), (&first, &with_art())] {
            desk.save(moment).unwrap();
            assert_eq!(desk.text(), *text);
        }
    }

    /// Whatever folder of whatever template is taken away and saved, undoing it leaves the file as it was. One
    /// that something else leads to stays: what goes with it is of the page.
    #[test]
    fn every_folder_of_every_template_comes_back() {
        let situation = Situation {
            on_panel: None,
            size: PANEL_SIZE,
        };
        let languages = EditLanguages::default();
        let mut came_back = 0;
        for (path, package) in &every_template() {
            let first = open(package, &languages).unwrap();
            if first.read_only.is_some() {
                continue;
            }
            let on_disk = |yaml: &str| {
                let package = TemplatePackage {
                    yaml: yaml.to_string(),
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
                    own: Vec::new(),
                }
            };
            for folder in &first.template.folders {
                let all = OpenedTemplates::default();
                let number = all.read(on_disk(&package.yaml));
                let opened = all.get(Some("mine.yaml"), number, number).unwrap();
                let draft = without_folder(&opened.template, &folder.id);
                let Ok(checked) = check(&opened, &draft, &situation) else {
                    continue;
                };
                let after = keep_saved(&all, number, &opened, checked, "mine.yaml", None);
                let undone = all.get(Some("mine.yaml"), after, number).unwrap();
                let back = check(&undone, &opened.template, &situation).unwrap();
                let name = path.display();
                assert!(back.package.yaml == package.yaml, "{name}: {}", folder.id);
                came_back += 1;
            }
        }
        assert!(came_back >= 15, "{came_back}");
    }

    /// What is only opened, or left, in some of the languages is cut off for who has the others, and it is
    /// said as when it is in all.
    #[test]
    fn a_folder_cut_off_in_one_language_is_said_by_its_name() {
        let yaml = with(
            TEMPLATE,
            "action: \"app.open_folder:raid\"",
            "action: { en: \"app.open_folder:raid\", es: \"app.open_folder:raid\" }",
        );
        let bench = Bench::new("folder-in-one", &yaml);
        for (tag, other) in [("en", "es"), ("es", "en")] {
            let tag = LanguageTag::parse(tag).unwrap();
            let mut panel = bench.panel.lock().unwrap();
            panel.set_languages(vec![tag.clone()], Some(tag.clone()));
            drop(panel);
            let (_, opened) = bench.open();
            assert_eq!(
                opened
                    .template
                    .buttons
                    .iter()
                    .filter(|one| !one.apart.is_empty())
                    .count(),
                1
            );
            let mut draft = opened.template.clone();
            let open = button(&mut draft, "open_raid");
            // Only for who has it as it is shown: the other one still opens it.
            open.tap = Some(EditAction::App("app.next_page".into()));
            assert_eq!(open.apart[0].language, LanguageTag::parse(other).ok());
            let problem = problem_with(&bench, &opened, &draft).unwrap();
            assert_eq!(problem.reason, "no-way-in", "{}", problem.message);
            assert_eq!(problem.message, "Nothing would open the folder `Raid`.");
        }
    }

    /// The page the panel shows goes on saving, with a key of it held down: the key is let go, and the panel
    /// is on the first page, where it can be pressed.
    #[test]
    fn a_key_held_on_a_page_that_goes_is_let_go() {
        use crate::panel::NavIntentDto;
        let yaml = with(TEMPLATE, "keys: \"q\"", "hold: \"q\"");
        let bench = Bench::new("page-held", &yaml);
        let combat = NavIntentDto::GoToPage {
            page: "combat".into(),
        };
        {
            let mut panel = bench.panel.lock().unwrap();
            panel.navigate(&combat).unwrap();
            panel
                .press("attack", "root/combat", false, Gesture::Tap)
                .unwrap();
            assert!(panel.watches_held_keys());
            assert_eq!(panel.input().recorded().len(), 1);
        }
        let (_, opened) = bench.open();
        let first = opened.template.clone();
        let draft = without_page(&first, &root_page("combat"));
        bench.save(&opened, &as_sent(&draft)).unwrap();
        let mut panel = bench.panel.lock().unwrap();
        let sent = panel.input().recorded();
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert_eq!(sent[1], plinth_application::KeyEvent::up(sent[0].code));
        assert!(!panel.watches_held_keys());
        assert_eq!(panel.render().view.key, "root/menus");
        panel
            .press("map", "root/menus", false, Gesture::Tap)
            .unwrap();
        assert_eq!(panel.input().recorded().len(), 4, "it is pressed as always");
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
                let mut looks = looks_of(&theme_of(opened), &draft).unwrap();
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
                Some(Opened {
                    key: Some("mine.yaml".into()),
                    base: read.revision.clone(),
                    revision: read.revision,
                    assets: package.assets,
                    languages: languages.clone(),
                    template: read.template,
                    own: own_values(&package.yaml).unwrap(),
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
            let why = judge(&bench, &opened, &draft);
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
        let theme = serde_json::to_value(by_name(theme_vars(&theme_of(&opened)))).unwrap();
        let looks = |draft: &EditTemplate| looks_of(&theme_of(&opened), draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
            let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
        assert!(look(&looks, "both", Some(0)).same_when_on);
        assert!(!look(&looks, "both", Some(1)).same_when_on);
        both_only_off(&mut draft);
        let looks = looks_of(&theme_of(&opened), &draft).unwrap();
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
            judge(&bench, &opened, &draft)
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

    // --- The theme ---

    use plinth_infra::template_fs::own_values;

    const THEMED: &str = include_str!("../tests/fixtures/templates/editor-theme.yaml");
    /// The colour the panel has in [`THEMED`], and the ones of its values that are not colours.
    const NIGHT: &str = "#14141c";

    /// The themes of Plinth, and the values of each.
    fn themes_there_are() -> plinth_domain::ThemeCatalog {
        plinth_infra::design_tokens::embedded_catalog().unwrap()
    }

    fn themes() -> Vec<String> {
        let all = themes_there_are();
        let names = all.theme_names().into_iter();
        names.map(|name| name.to_string()).collect()
    }

    fn themed(base: Option<&str>, own: usize) -> EditTheme {
        EditTheme {
            base: base.map(str::to_string),
            own,
        }
    }

    /// [`THEMED`] with `lines` as its theme.
    fn themed_as(lines: &str) -> String {
        let from = THEMED.find("theme:\n").unwrap();
        let to = THEMED.find("pages:\n").unwrap();
        format!("{}{lines}{}", &THEMED[..from], &THEMED[to..])
    }

    /// How `draft` looks, made of the text `base`, as the page asks it of what it has open.
    fn asked_of(desk: &Desk<'_>, base: u64, draft: &EditTemplate) -> Result<LooksDto, String> {
        look_on(&desk.bench.all, desk.now.revision, base, &as_sent(draft))
    }

    #[test]
    fn every_theme_of_the_catalog_has_a_sample() {
        // Whatever the theme of the template and the values it has: a sample is of the theme alone.
        for (n, yaml) in [TEMPLATE, THEMED].into_iter().enumerate() {
            let bench = Bench::new(&format!("theme-samples-{n}"), yaml);
            let samples = bench.open().0.themes;
            let names: Vec<_> = samples.iter().map(|sample| sample.name.clone()).collect();
            assert_eq!(names, themes(), "all of them, in their order");
            let mut different = std::collections::BTreeSet::new();
            for ThemeSampleDto { name, vars } in &samples {
                let of = ThemeName::new(name).unwrap();
                let theme = themes_there_are().resolve_with(&of, vec![]).unwrap();
                let theme = by_name(theme_vars(&theme));
                for (var, value) in vars {
                    assert_eq!(theme.get(var), Some(value), "{name}: {var}");
                }
                // What is under a button, and the button.
                for token in ["color.panel.background", REST, TEXT, BORDER] {
                    assert!(vars.contains_key(&var(token)), "{name} without {token}");
                }
                different.insert(format!("{vars:?}"));
            }
            assert_eq!(different.len(), names.len(), "each has its own");
        }
    }

    /// What the settings say of a draft before it is saved is what the panel would have, on every theme, with the
    /// values the template has over it and without them.
    #[test]
    fn the_looks_are_those_of_the_theme_of_the_draft() {
        let situation = Situation {
            on_panel: None,
            size: PANEL_SIZE,
        };
        let mut with_own = 0;
        let mut told = std::collections::BTreeSet::new();
        for (path, package) in every_template() {
            let name = path.display();
            let opened = as_opened(&package);
            if open(&package, &EditLanguages::default())
                .unwrap()
                .read_only
                .is_some()
            {
                continue;
            }
            let has = opened.template.theme.own;
            with_own += usize::from(has > 0);
            let all = OpenedTemplates::default();
            let number = all.read(opened.clone());
            for theme in themes() {
                for own in std::collections::BTreeSet::from([0, has]) {
                    let mut draft = opened.template.clone();
                    draft.theme = themed(Some(&theme), own);
                    let draft = as_sent(&draft);
                    let looks = look_on(&all, number, number, &draft)
                        .unwrap_or_else(|why| panic!("{name} on {theme}: {why}"));
                    let checked = check(&opened, &draft, &situation)
                        .unwrap_or_else(|why| panic!("{name} on {theme}: {why}"));
                    let written = load(&checked.package).unwrap();
                    assert_eq!(
                        looks,
                        looks_of(written.theme(), &draft).unwrap(),
                        "{name} on {theme}, {own} of its own"
                    );
                    for one in &looks.buttons {
                        if !one.failures.is_empty() {
                            told.insert((path.clone(), one.button.clone(), theme.clone()));
                        }
                    }
                }
            }
        }
        assert!(with_own >= 2, "only {with_own} have values of their own");
        assert!(!told.is_empty(), "nothing reads badly on any theme");
    }

    /// A grey text reads on the nearly black keys of its theme and not on those of another one: it is said of that
    /// button with the draft on the other, and of nobody else.
    #[test]
    fn what_reads_badly_with_the_theme_of_the_draft_is_told_at_once() {
        let bench = Bench::new("theme-badly", THEMED);
        let desk = Desk::new(&bench);
        let (number, opened) = desk.moment();
        let badly = |base: &str, own: usize| {
            let mut draft = opened.clone();
            draft.theme = themed(Some(base), own);
            let looks = asked_of(&desk, number, &draft).unwrap();
            let told = looks.buttons.into_iter();
            let told = told.filter(|one| one.failures.iter().any(|f| f.foreground == TEXT));
            told.map(|one| (one.button, one.face)).collect::<Vec<_>>()
        };
        // A state is pale, and has the light text of any theme over it.
        let pale = ("door".to_string(), Some(1));
        let grey = ("chat".to_string(), None);
        for own in [3, 0] {
            assert_eq!(badly("arte", own), std::slice::from_ref(&pale), "{own}");
            assert_eq!(badly("default", own), [grey.clone(), pale.clone()], "{own}");
        }
        assert_eq!(bench.file(), THEMED, "nothing is written to know it");
    }

    /// Undone once it is saved, the draft is of the text there was, with the values that one had: those of the file
    /// now, which has none, say nothing of it.
    #[test]
    fn a_draft_of_an_older_text_has_its_own_values() {
        let bench = Bench::new("theme-older", THEMED);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        assert_eq!(first.1.theme, themed(Some("arte"), 3));
        let was = asked_of(&desk, first.0, &first.1).unwrap();
        assert_eq!(was.panel[&var("color.panel.background")], NIGHT);

        desk.save(&of(&first, |draft| draft.theme.own = 0)).unwrap();
        let second = desk.moment();
        assert_eq!(second.1.theme, themed(Some("arte"), 0));
        let bare = asked_of(&desk, second.0, &second.1).unwrap();
        assert_ne!(bare.panel[&var("color.panel.background")], NIGHT);
        assert_eq!(asked_of(&desk, first.0, &first.1).unwrap(), was);
        // On another theme too, and with none of them.
        let on_neon = of(&first, |draft| draft.theme.base = Some("neon".into()));
        let looks = asked_of(&desk, first.0, &on_neon.1).unwrap();
        assert_eq!(looks.panel[&var("color.panel.background")], NIGHT);
        let bare_again = of(&first, |draft| draft.theme.own = 0);
        assert_eq!(asked_of(&desk, first.0, &bare_again.1).unwrap(), bare);

        // The same after its title is changed, which writes each of its texts again.
        rename(&bench, "mine.yaml", "Mist", "Demo");
        assert_eq!(asked_of(&desk, first.0, &first.1).unwrap(), was);
        let opened = bench
            .all
            .get(Some("mine.yaml"), desk.now.revision, first.0)
            .unwrap();
        assert_eq!(opened.own, own_values(THEMED).unwrap());
        assert_eq!(
            bench.all.own_of(desk.now.revision, first.0),
            Some(own_values(THEMED).unwrap())
        );
        assert_eq!(
            bench.all.own_of(desk.now.revision, second.0),
            Some(Vec::new())
        );

        // And in a copy, whose older texts are those of the original.
        desk.save_as(&(second.0, second.1.clone()), true).unwrap();
        assert_eq!(asked_of(&desk, first.0, &first.1).unwrap(), was);
    }

    /// The page can ask before it opens again what it has just saved: its values are those of what was written, and
    /// not of what it was made of.
    #[test]
    fn what_was_just_saved_has_its_own_values() {
        let bench = Bench::new("theme-just-saved", THEMED);
        let (dto, opened) = bench.open();
        let first = dto.revision;
        let mut bare = opened.template.clone();
        bare.theme.own = 0;
        let checked = bench.save(&opened, &bare).unwrap();
        let second = keep_saved(&bench.all, first, &opened, checked, "mine.yaml", None);
        assert_eq!(bench.all.own_of(second, second), Some(Vec::new()));
        let its = own_values(THEMED).unwrap();
        assert_eq!(bench.all.own_of(second, first), Some(its.clone()));

        let undone = bench.all.get(Some("mine.yaml"), second, first).unwrap();
        let checked = bench.save(&undone, &opened.template).unwrap();
        let third = keep_saved(&bench.all, second, &undone, checked, "mine.yaml", None);
        assert_eq!(bench.all.own_of(third, third), Some(its));
        assert_eq!(bench.all.own_of(third, second), Some(Vec::new()));
    }

    #[test]
    fn of_a_text_that_is_not_kept_nothing_is_said() {
        let bench = Bench::new("theme-gone", THEMED);
        let desk = Desk::new(&bench);
        let (number, draft) = desk.moment();
        for (revision, base) in [(number, 77), (77, number), (77, 77)] {
            assert_eq!(bench.all.own_of(revision, base), None, "{revision}, {base}");
            let said = look_on(&bench.all, revision, base, &draft);
            assert!(said.is_err(), "{revision}, {base}");
        }
    }

    /// Every way it is changed is saved, and undone and done again, with the file as it was each time, whatever its
    /// ends of line; and the panel has it.
    #[test]
    fn a_theme_is_saved_undone_and_done_again() {
        let ends = [("lf", THEMED.to_string()), ("crlf", crlf(THEMED))];
        for (end, yaml) in ends {
            let on_panel = |bench: &Bench| {
                let sent = serde_json::to_value(bench.panel.lock().unwrap().render()).unwrap();
                sent["theme"].clone()
            };
            for (n, (theme, wanted)) in [
                (
                    themed(Some("neon"), 3),
                    with(&yaml, "base: 'arte'", r#"base: "neon""#),
                ),
                (themed(Some("arte"), 0), String::new()),
                (themed(Some("mosaico"), 0), String::new()),
                (themed(Some("default"), 0), String::new()),
            ]
            .into_iter()
            .enumerate()
            {
                let bench = Bench::new(&format!("theme-undo-{end}-{n}"), &yaml);
                let mut desk = Desk::new(&bench);
                let first = desk.moment();
                let was_on_panel = on_panel(&bench);
                let changed = of(&first, |draft| draft.theme = theme.clone());
                desk.save(&changed).unwrap();
                let after = desk.text();
                if !wanted.is_empty() {
                    assert_eq!(after, wanted, "{end}: {theme:?}");
                }
                assert_ne!(after, yaml);
                let loaded = load(&TemplatePackage::single_file(&after)).unwrap();
                assert_eq!(loaded.theme_name().as_str(), theme.base.as_deref().unwrap());
                let vars = serde_json::to_value(by_name(theme_vars(loaded.theme()))).unwrap();
                assert_eq!(on_panel(&bench), vars, "{end}: {theme:?}");
                assert_ne!(on_panel(&bench), was_on_panel);
                for _ in 0..2 {
                    desk.save(&first).unwrap();
                    assert_eq!(desk.text(), yaml, "{end}: {theme:?} undone");
                    assert_eq!(on_panel(&bench), was_on_panel);
                    desk.save(&changed).unwrap();
                    assert_eq!(desk.text(), after, "{end}: {theme:?} done again");
                }
            }
        }
    }

    fn crlf(yaml: &str) -> String {
        yaml.replace("\r\n", "\n").replace('\n', "\r\n")
    }

    /// The one of Plinth is not written: the file says nothing of a theme, which is what the page is told.
    #[test]
    fn the_default_is_saved_as_no_theme_and_is_no_change_after() {
        let bench = Bench::new("theme-default", &themed_as("theme: arte\n"));
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let default = of(&first, |draft| {
            draft.theme = themed(Some("default"), 0);
        });
        desk.save(&default).unwrap();
        assert_eq!(desk.text(), themed_as(""));
        let now = desk.moment();
        assert_eq!(now.1.theme, themed(None, 0));
        assert_eq!(changes(&now.1, &default.1), []);
        // One that writes it goes on writing it while nobody chooses another.
        for lines in ["theme: default\n", ""] {
            let bench = Bench::new("theme-same", &themed_as(lines));
            let (_, opened) = bench.open();
            for base in [None, Some("default")] {
                let mut draft = opened.template.clone();
                draft.theme.base = base.map(str::to_string);
                let checked = bench.save(&opened, &as_sent(&draft)).unwrap();
                assert_eq!(checked.package.yaml, themed_as(lines), "{base:?}");
            }
        }
    }

    /// One Plinth does not have is only in a file somebody wrote by hand, and in no draft of the window: it is told,
    /// and nothing is written.
    #[test]
    fn a_theme_that_is_none_of_plinth_is_told() {
        let by_hand = themed_as("theme: paper\n");
        assert!(load(&TemplatePackage::single_file(&by_hand)).is_err());
        let over_it = themed_as("theme: { base: paper, size.button.radius: \"12px\" }\n");
        assert!(load(&TemplatePackage::single_file(&over_it)).is_err());

        let bench = Bench::new("theme-paper", THEMED);
        let desk = Desk::new(&bench);
        let (number, opened) = desk.moment();
        for name in ["paper", "", "Neon", "neon "] {
            for own in [0, 3] {
                let mut draft = opened.clone();
                draft.theme = themed(Some(name), own);
                assert!(asked_of(&desk, number, &draft).is_err(), "`{name}`");
                let opened = bench.all.get(Some("mine.yaml"), number, number).unwrap();
                let refused = bench.save(&opened, &draft).unwrap_err();
                assert!(matches!(refused, EditError::Template(_)), "{refused:?}");
                let problem = problem_of(&refused, "mine", UiLanguage::English);
                assert_eq!((problem.reason, problem.button), ("template", None));
            }
        }
        assert_eq!(bench.file(), THEMED);
    }

    /// All of its own values stay or none does. A draft that counts others is not of this text, and what it says
    /// would be lost.
    #[test]
    fn a_draft_that_counts_other_values_is_not_written() {
        for (n, (yaml, has)) in [(THEMED.to_string(), 3), (themed_as("theme: arte\n"), 0)]
            .into_iter()
            .enumerate()
        {
            let bench = Bench::new(&format!("theme-count-{n}"), &yaml);
            let (_, opened) = bench.open();
            assert_eq!(opened.template.theme.own, has);
            for own in [1, 2, 4].into_iter().filter(|own| *own != has) {
                let mut draft = opened.template.clone();
                draft.theme.own = own;
                let refused = bench.save(&opened, &draft).unwrap_err();
                assert_eq!(refused, EditError::NotWhatWasAsked, "{own} and not {has}");
            }
            assert_eq!(bench.file(), yaml);
        }
    }

    /// The one of Plinth stays as it is.
    #[test]
    fn a_theme_chosen_in_one_of_plinth_goes_to_the_copy() {
        let bench = dressed("theme-copy", "builtin");
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&of(&first, |draft| draft.theme.base = Some("neon".into())))
            .unwrap();
        assert!(desk.now.own);
        assert_eq!(said(&desk.text())["theme"], "neon");
        let original = read(&bench.folders, Some("builtin:dressed/")).unwrap();
        assert_eq!(original.yaml, DRESSED);
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), dressed_as("Dressed 2"));
    }

    /// How much fits is of the draft too: with its own sizes gone, or back, or on another theme, it is what the page
    /// is told once that is saved.
    #[test]
    fn what_fits_the_panel_is_that_of_the_draft() {
        let large = "theme:\n  base: arte\n  size.button.min: \"96px\"\n";
        let bench = Bench::new("theme-room", &themed_as(large));
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let size = bench.panel.lock().unwrap().size();
        let told = |now: &EditorDto| RoomDto {
            max_rows: now.max_rows,
            max_cols: now.max_cols,
            window_rows: now.window_rows,
            window_cols: now.window_cols,
        };
        let asked = |desk: &Desk<'_>, (base, draft): &(u64, EditTemplate)| {
            let draft = as_sent(draft);
            let all = &desk.bench.all;
            let answer = look_and_room(all, desk.now.revision, *base, &draft, size).unwrap();
            let sent = serde_json::to_value(&answer).unwrap();
            assert!(sent["buttons"].is_array() && sent["room"]["maxCols"].is_u64());
            answer.room
        };
        let with_its_own = told(&desk.now);
        assert_eq!(asked(&desk, &first), with_its_own);
        let on_neon = of(&first, |draft| draft.theme.base = Some("neon".into()));
        let bare = of(&first, |draft| draft.theme.own = 0);
        for changed in [on_neon, bare] {
            let before = asked(&desk, &changed);
            desk.save(&changed).unwrap();
            assert_eq!(before, told(&desk.now), "{:?}", changed.1.theme);
        }
        let without = told(&desk.now);
        assert!(
            without.max_rows > with_its_own.max_rows && without.max_cols > with_its_own.max_cols
        );
        // Undone after it is saved, it is that of the text it had.
        assert_eq!(asked(&desk, &first), with_its_own);

        // It is what the template takes, on a panel of another size too, where the window is as it was.
        for (yaml, (base, draft)) in [(themed_as(large), &first), (desk.text(), &desk.moment())] {
            let loaded = load(&TemplatePackage::single_file(&yaml)).unwrap();
            for size in [
                PANEL_SIZE,
                PanelSize {
                    width: 1920,
                    height: 720,
                },
            ] {
                let revision = desk.now.revision;
                let room = look_and_room(&bench.all, revision, *base, draft, size).unwrap();
                let most = loaded.key_capacity(size, SMALLEST_KEY);
                let window = loaded.key_capacity(PANEL_SIZE, SMALLEST_KEY);
                let room = room.room;
                assert_eq!((room.max_rows, room.max_cols), (most.rows, most.cols));
                assert_eq!(
                    (room.window_rows, room.window_cols),
                    (window.rows, window.cols)
                );
            }
        }
    }

    /// How many buttons the sidebar can have follows the draft as the pages do: its sizes are of the theme too.
    #[test]
    fn what_fits_the_sidebar_is_that_of_the_draft() {
        let tall = "theme:\n  base: arte\n  size.sidebar.gap: \"16px\"\n  size.sidebar.padding: \"24px\"\n";
        let bench = Bench::new("theme-sidebar", &themed_as(tall));
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let size = bench.panel.lock().unwrap().size();
        let asked = |desk: &Desk<'_>, (base, draft): &(u64, EditTemplate)| {
            let (all, revision) = (&desk.bench.all, desk.now.revision);
            let answer = look_and_room(all, revision, *base, &as_sent(draft), size).unwrap();
            serde_json::to_value(&answer).unwrap()["room"]["maxSidebar"].clone()
        };
        let with_its_own = desk.now.max_sidebar;
        assert_eq!(asked(&desk, &first), with_its_own);
        let bare = of(&first, |draft| draft.theme.own = 0);
        let before = asked(&desk, &bare);
        desk.save(&bare).unwrap();
        assert_eq!(before, desk.now.max_sidebar);
        assert!(desk.now.max_sidebar > with_its_own);
        assert_eq!(
            asked(&desk, &first),
            with_its_own,
            "undone, it is what it was"
        );
        for name in themes() {
            let on = of(&desk.moment(), |draft| {
                draft.theme.base = Some(name.clone())
            });
            let before = asked(&desk, &on);
            desk.save(&on).unwrap();
            assert_eq!(before, desk.now.max_sidebar, "{name}");
        }
        // The strip of the pages takes room there, and it is there with a second one.
        let one = "schema_version: \"1\"\nmetadata: { game: Demo, version: \"1\", author: me }\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: m, label: Map }\nsidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: app.toggle_lock, label: Lock }\n";
        let bench = Bench::new("theme-sidebar-pages", one);
        let mut desk = Desk::new(&bench);
        let two = of(&desk.moment(), |draft| {
            let place = root_page("page_1");
            draft.pages.push(new_page(place.clone(), 1, 1));
            let mut other = new_button("button_1", place, 0, 0);
            other.tap = key("n");
            draft.buttons.push(other);
        });
        let before = asked(&desk, &two);
        desk.save(&two).unwrap();
        assert_eq!(before, desk.now.max_sidebar);
    }

    /// On a panel of each height it is what the template takes once it is loaded: with one page, with another one and
    /// with a folder, whose strip takes room of the sidebar.
    #[test]
    fn what_fits_the_sidebar_is_what_the_loaded_template_takes() {
        let one = "schema_version: \"1\"\nmetadata: { game: Demo, version: \"1\", author: me }\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: m, label: Map }\nsidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: app.toggle_lock, label: Lock }\n";
        let two = one.replace("sidebar:\n", "  - id: more\n    components:\n      - { id: chat, position: { row: 0, col: 0 }, keys: n, label: Chat }\nsidebar:\n");
        let mut counts = Vec::new();
        for (n, yaml) in [one, two.as_str(), TEMPLATE].into_iter().enumerate() {
            let bench = Bench::new(&format!("sidebar-heights-{n}"), yaml);
            let (dto, opened) = bench.open();
            let loaded = load(&TemplatePackage::single_file(yaml)).unwrap();
            let heights = (300..700).step_by(20);
            let all = heights.map(|height| {
                let size = PanelSize { width: 900, height };
                let draft = as_sent(&opened.template);
                let answer = look_and_room(&bench.all, dto.revision, dto.revision, &draft, size);
                let most = answer.unwrap().max_sidebar;
                assert_eq!(most, loaded.sidebar_capacity(size), "{n} at {height}");
                most
            });
            counts.push(all.collect::<Vec<_>>());
        }
        assert_ne!(counts[0], counts[1], "the strip takes room somewhere");
    }

    /// A page that only fits with the sizes of the template says so when they go, and nothing is written.
    #[test]
    fn a_page_that_does_not_fit_without_its_own_sizes_is_told() {
        let tight =
            "theme:\n  base: arte\n  size.page.gap: \"4px\"\n  size.page.padding: \"0px\"\n";
        let yaml = themed_as(tight);
        let bench = Bench::new("theme-tight", &yaml);
        let (dto, opened) = bench.open();
        let mut draft = opened.template.clone();
        draft.pages[0].cols = u16::try_from(dto.max_cols).unwrap();
        draft.theme.base = Some("neon".into());
        bench.save(&opened, &draft).expect("it fits with them");
        let (_, opened) = bench.open();
        let was = bench.file();
        draft.theme.own = 0;
        let refused = bench.save(&opened, &draft).unwrap_err();
        assert!(matches!(refused, EditError::DoesNotFit(_)), "{refused:?}");
        let problem = problem_of(&refused, "mine", UiLanguage::English);
        assert_eq!(problem.reason, "does-not-fit");
        assert_eq!(bench.file(), was);
    }

    /// Each theme the page can ask for of [`THEMED`], what it is answered of its looks and how the template is once
    /// it is saved. `ui/src/store/editorStoreTheme.test.ts` makes each draft as the window does, and the fake
    /// backend of the page answers the same to it.
    #[test]
    fn what_the_page_asks_of_the_theme_is_answered() {
        let bench = Bench::new("theme-asked", THEMED);
        let (dto, opened) = bench.open();
        let has = opened.template.theme.own;
        let mut asked = Vec::new();
        for base in themes() {
            for own in [has, 0] {
                let mut draft = opened.template.clone();
                // The one it is on is left as it is.
                draft.theme = themed(Some(&base), own);
                let sent = serde_json::to_value(EditTemplateDto::from(draft)).unwrap();
                let read: EditTemplateDto = serde_json::from_value(sent.clone()).unwrap();
                let draft = EditTemplate::from(read);
                let mut looks = look_on(&bench.all, dto.revision, dto.revision, &draft).unwrap();
                for failure in looks.buttons.iter_mut().flat_map(|one| &mut one.failures) {
                    failure.ratio = (failure.ratio * 100.0).round() / 100.0;
                }
                let situation = Situation::of(&*bench.panel.lock().unwrap());
                let checked = check(&opened, &draft, &situation).unwrap();
                asked.push(serde_json::json!({
                    "name": format!("{base}, {own} of its own"),
                    "theme": sent["theme"],
                    "looks": looks,
                    // As it is read again.
                    "after": EditTemplateDto::from(checked.template).theme,
                }));
            }
        }
        // What the values of the template are over any theme.
        let own = opened.own.iter().map(|(token, _)| {
            let theme = by_name(theme_vars(&theme_of(&opened)));
            (var(token), theme[&var(token)].clone())
        });
        let own: BTreeMap<String, String> = own.collect();
        let answered = serde_json::json!({
            "opened": EditTemplateDto::from(opened.template.clone()),
            "own": own,
            "asked": asked,
        });
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/testing/fixtures/editor-theme.json"
        );
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            let asked: Vec<String> = asked.iter().map(|one| format!("    {one}")).collect();
            let text = format!(
                "{{\n  \"opened\": {},\n  \"own\": {},\n  \"asked\": [\n{}\n  ]\n}}\n",
                answered["opened"],
                answered["own"],
                asked.join(",\n")
            );
            std::fs::write(path, text).unwrap();
        }
        let shared: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(answered, shared, "run it with PLINTH_UPDATE_FIXTURES=1");
    }

    // --- The backgrounds ---

    const BEHIND_ALL: BackgroundOf = BackgroundOf::Panel;
    const BEHIND_PAGES: BackgroundOf = BackgroundOf::EveryPage;

    /// Every place a background has in [`TEMPLATE`]: a page of the root and one of a folder have their own.
    fn every_place() -> [BackgroundOf; 4] {
        [
            BEHIND_ALL,
            BEHIND_PAGES,
            BackgroundOf::Page(root_page("combat")),
            BackgroundOf::Page(page_in("raid", "marks")),
        ]
    }

    /// The picture `template` has at `of`.
    fn behind<'a>(template: &'a mut EditTemplate, of: &BackgroundOf) -> &'a mut Option<Picture> {
        match of {
            BackgroundOf::Panel => &mut template.panel_background,
            BackgroundOf::EveryPage => &mut template.background,
            BackgroundOf::Page(place) => {
                let mut pages = template.pages.iter_mut();
                let page = pages.find(|page| page.place == *place);
                &mut page.expect("the page is there").background
            }
        }
    }

    /// The draft of `opened` with the new picture 7 at `of`, as the page sends it.
    fn backed(opened: &Opened, of: &BackgroundOf) -> EditTemplate {
        let mut draft = opened.template.clone();
        *behind(&mut draft, of) = Some(Picture::New(7));
        as_sent(&draft)
    }

    /// Where the background of `of` is in what a file says.
    fn written_at<'a>(said: &'a serde_json::Value, of: &BackgroundOf) -> &'a serde_json::Value {
        let named = |all: &'a serde_json::Value, id: &str| {
            let mut all = all.as_array().unwrap().iter();
            all.find(|one| one["id"] == id).unwrap()
        };
        match of {
            BackgroundOf::Panel => &said["panel_background"],
            BackgroundOf::EveryPage => &said["background"],
            BackgroundOf::Page(Place::Page { folder, page }) => {
                let holder = match folder {
                    Some(folder) => named(&said["folders"], folder),
                    None => said,
                };
                &named(&holder["pages"], page)["background"]
            }
            BackgroundOf::Page(Place::Sidebar) => panic!("the sidebar has none"),
        }
    }

    /// The template of these tests in a folder of the user, with `yaml` and these pictures in its `images`.
    fn in_folder(test: &str, yaml: &str, names: &[&str]) -> Bench {
        let files: Vec<_> = names
            .iter()
            .map(|name| (format!("images/{name}"), picture(name, name).bytes.to_vec()))
            .collect();
        folder_on_panel(test, yaml, &files)
    }

    /// [`TEMPLATE`] with a background at each place, all of them written by hand.
    fn all_backed() -> String {
        let yaml = with(
            TEMPLATE,
            "\npages:\n",
            "\n# The mist.\npanel_background: { image: 'images/mist.svg' }   # it is slow\nbackground:\n  # Of the old one.\n  image: images/stone.svg\npages:\n",
        );
        // The first list of pages is that of the root.
        let combat = yaml.find("  - id: combat\n").unwrap() + "  - id: combat\n".len();
        let yaml = format!(
            "{}    background: {{ image: \"images/glow.svg\" }}  # of the fights\n{}",
            &yaml[..combat],
            &yaml[combat..]
        );
        let marks = yaml.find("      - id: marks\n").unwrap() + "      - id: marks\n".len();
        format!(
            "{}        background:\n          image:   'images/cave.svg'\n{}",
            &yaml[..marks],
            &yaml[marks..]
        )
    }

    const ITS_PICTURES: [&str; 4] = ["mist.svg", "stone.svg", "glow.svg", "cave.svg"];

    #[test]
    fn the_page_has_the_picture_of_every_background() {
        let bench = in_folder("behind-images", &all_backed(), &ITS_PICTURES);
        let (dto, opened) = bench.open_shown();
        let mut template = opened.template.clone();
        for (of, name) in every_place().iter().zip(ITS_PICTURES) {
            let path = format!("images/{name}");
            let its = behind(&mut template, of).clone();
            assert_eq!(its, Some(Picture::File(path.clone())), "{of:?}");
            let image = dto.images.get(&path).unwrap_or_else(|| panic!("no {path}"));
            assert!(!image.mask, "{path} has its own colours");
            let wanted = data_uri::base64(&picture(name, name).bytes);
            assert!(image.uri.ends_with(&wanted), "{path} is another one");
        }
        // As the page reads them.
        let sent = serde_json::to_value(&dto.template).unwrap();
        let file =
            |name: &str| serde_json::json!({ "kind": "file", "path": format!("images/{name}") });
        assert_eq!(sent["panelBackground"], file("mist.svg"));
        assert_eq!(sent["background"], file("stone.svg"));
        let own: Vec<_> = dto
            .template
            .pages
            .iter()
            .map(|page| serde_json::to_value(page).unwrap()["background"].clone())
            .collect();
        assert_eq!(
            own,
            [serde_json::Value::Null, file("glow.svg"), file("cave.svg")]
        );
        // Without any, there is none to give.
        let bare = Bench::new("behind-none", TEMPLATE);
        let sent = serde_json::to_value(bare.open().0.template).unwrap();
        assert_eq!(
            (&sent["background"], &sent["panelBackground"]),
            (&serde_json::Value::Null, &serde_json::Value::Null)
        );
    }

    /// That of every page is seen in the card of the template, though each page has another one over it.
    #[test]
    fn the_background_of_every_page_is_given_when_all_have_their_own() {
        let yaml = "schema_version: \"1\"\nmetadata: { game: Demo, version: \"1\", author: me }\nbackground: { image: images/stone.svg }\npages:\n  - id: main\n    background: { image: images/glow.svg }\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: m, label: Map }\nsidebar:\n  default_side: right\n  components:\n    - { id: lock, position: { row: 0, col: 0 }, action: app.toggle_lock, label: Lock }\n";
        let bench = in_folder("behind-all-own", yaml, &["stone.svg", "glow.svg"]);
        let images = bench.open_shown().0.images;
        for name in ["stone.svg", "glow.svg"] {
            let wanted = data_uri::base64(&picture(name, name).bytes);
            let image = images.get(&format!("images/{name}"));
            assert!(
                image.is_some_and(|image| image.uri.ends_with(&wanted)),
                "{name}"
            );
        }
    }

    /// At each place, in a template that is a folder: only that is written, with its picture; undone it is the file it
    /// was, byte by byte, and done again it asks for no picture.
    #[test]
    fn a_background_is_saved_undone_and_done_again() {
        for (n, of) in every_place().iter().enumerate() {
            for (end, bare) in [
                ("LF", TEMPLATE.replace("\r\n", "\n")),
                ("CRLF", crlf(TEMPLATE)),
            ] {
                let bench = in_folder(&format!("behind-{n}"), &bare, &[]);
                let (dto, opened) = bench.open_shown();
                let draft = backed(&opened, of);
                let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), None);
                let saved = saved.unwrap();
                assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
                let yaml = || bench.folders.read("full/").unwrap().yaml;
                let done = yaml();
                let mut wanted = said(&bare);
                match of {
                    BackgroundOf::Panel => {
                        wanted["panel_background"] = serde_json::json!({ "image": FIRE })
                    }
                    BackgroundOf::EveryPage => {
                        wanted["background"] = serde_json::json!({ "image": FIRE })
                    }
                    BackgroundOf::Page(_) => {
                        assert_eq!(written_at(&said(&done), of)["image"], FIRE, "{of:?}");
                        assert_eq!(done.matches("background:").count(), 1, "{of:?}");
                        wanted = said(&done);
                    }
                }
                assert_eq!(said(&done), wanted, "{of:?}");
                let left: Vec<&str> = done
                    .lines()
                    .filter(|line| !line.contains("background") && !line.contains(FIRE))
                    .collect();
                assert_eq!(left, bare.lines().collect::<Vec<_>>(), "{of:?} ({end})");
                assert_eq!(done.contains("\r\n"), end == "CRLF");
                assert!(bench.open_shown().0.images.contains_key(FIRE), "{of:?}");
                let shown = bench.panel.lock().unwrap().loaded_template().images().len();
                assert_eq!(
                    shown,
                    load(&TemplatePackage {
                        yaml: bare.clone(),
                        assets: TemplateAssets::None
                    })
                    .unwrap()
                    .images()
                    .len()
                        + 1
                );

                let first = dto.revision;
                let number = keep_saved(&bench.all, first, &opened, saved.checked, "full/", None);
                let undone = bench.all.get(Some("full/"), number, first).unwrap();
                let saved = bench.save_pictured(
                    &undone,
                    &as_sent(&opened.template),
                    &BTreeMap::new(),
                    None,
                );
                assert_eq!(yaml(), bare, "{of:?} ({end})");
                let number = keep_saved(
                    &bench.all,
                    number,
                    &undone,
                    saved.unwrap().checked,
                    "full/",
                    None,
                );
                let again = bench.all.get(Some("full/"), number, first).unwrap();
                let mut draft = opened.template.clone();
                *behind(&mut draft, of) = Some(Picture::File(FIRE.into()));
                let saved = bench.save_pictured(&again, &as_sent(&draft), &BTreeMap::new(), None);
                assert!(saved.is_ok(), "{of:?}: {saved:?}");
                assert_eq!(yaml(), done, "{of:?} ({end})");
            }
        }
    }

    /// Moved from one place to the other, one of several taken away, and all of them: each can be undone after it is saved.
    #[test]
    fn what_is_done_to_one_of_several_backgrounds_can_be_undone() {
        type Case<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate), [Option<&'a str>; 4]);
        let [mist, stone, glow, cave] = [
            "images/mist.svg",
            "images/stone.svg",
            "images/glow.svg",
            "images/cave.svg",
        ]
        .map(Some);
        let cases: [Case<'_>; 5] = [
            (
                "another one behind all",
                &|draft| draft.panel_background = Some(Picture::File("images/cave.svg".into())),
                [cave, stone, glow, cave],
            ),
            (
                "none behind the pages",
                &|draft| draft.background = None,
                [mist, None, glow, cave],
            ),
            (
                "each in the place of the other",
                &|draft| std::mem::swap(&mut draft.background, &mut draft.panel_background),
                [stone, mist, glow, cave],
            ),
            (
                "a page goes back to that of the template",
                &|draft| *behind(draft, &every_place()[2]) = None,
                [mist, stone, None, cave],
            ),
            (
                "none at all",
                &|draft| {
                    for of in every_place() {
                        *behind(draft, &of) = None;
                    }
                },
                [None; 4],
            ),
        ];
        for (n, (name, change, wanted)) in cases.into_iter().enumerate() {
            let yaml = all_backed();
            let bench = in_folder(&format!("behind-several-{n}"), &yaml, &ITS_PICTURES);
            let before = files_in(&bench.root.join("user/full/images"));
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let changed = of(&first, change);
            desk.save(&changed).unwrap();
            let doc = said(&desk.text());
            for (of, path) in every_place().iter().zip(wanted) {
                assert_eq!(
                    written_at(&doc, of)
                        .get("image")
                        .and_then(|path| path.as_str()),
                    path,
                    "{name}: {of:?}"
                );
            }
            for comment in ["# The mist.", "# Of the old one."] {
                assert!(desk.text().contains(comment), "{name}: {comment}");
            }
            let after = desk.text();
            for _ in 0..2 {
                desk.save(&first).unwrap();
                assert_eq!(desk.text(), yaml, "{name}");
                desk.save(&changed).unwrap();
                assert_eq!(desk.text(), after, "{name}");
            }
            assert_eq!(
                files_in(&bench.root.join("user/full/images")),
                before,
                "{name}: no picture goes"
            );
        }
    }

    /// A page with one of its own, and a folder whose page has it, come back with it: once saved, in a template that was a
    /// folder and in one that is so since then.
    #[test]
    fn a_page_or_a_folder_that_goes_comes_back_with_its_background() {
        let without_combat: &dyn Fn(&EditTemplate) -> EditTemplate =
            &|template| without_page(template, &root_page("combat"));
        let without_raid: &dyn Fn(&EditTemplate) -> EditTemplate =
            &|template| without_folder(template, "raid");
        for (n, (go, gone, stays)) in [
            (without_combat, "glow.svg", "cave.svg"),
            (without_raid, "cave.svg", "glow.svg"),
        ]
        .into_iter()
        .enumerate()
        {
            let yaml = all_backed();
            let bench = in_folder(&format!("behind-goes-{n}"), &yaml, &ITS_PICTURES);
            let mut desk = Desk::new(&bench);
            let first = desk.moment();
            let without = (first.0, as_sent(&go(&first.1)));
            desk.save(&without).unwrap();
            assert!(!desk.text().contains(gone) && desk.text().contains(stays));
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), yaml);
            assert!(desk.now.images.contains_key(&format!("images/{gone}")));

            // From a file alone: the background makes it a folder, and in another save the page goes.
            let bench = alone(&format!("behind-goes-alone-{n}"), &[]);
            let (dto, opened) = bench.open_shown();
            let draft = backed(&opened, &every_place()[2 + n]);
            let saved = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), Some("mine"));
            assert_eq!(saved.unwrap().key, "mine/");
            let mut desk = Desk::new(&bench);
            let with_it = desk.text();
            let second = desk.moment();
            desk.save(&(second.0, as_sent(&go(&second.1)))).unwrap();
            assert!(!desk.text().contains(FIRE));
            desk.save(&second).unwrap();
            assert_eq!(desk.text(), with_it);
            assert!(desk.now.images.contains_key(FIRE), "and it is drawn");
            // And back to when it was a file: it has none, and goes on being a folder.
            let first = (dto.revision, opened.template.clone());
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), called_mine());
            assert_eq!(bench.mine(), ["mine/"]);
        }
    }

    #[test]
    fn a_moving_background_too_large_says_so() {
        let bench = in_folder("behind-moving", TEMPLATE, &[]);
        let use_ = || {
            ImageUse::from(serde_json::from_value::<PictureUseDto>("background".into()).unwrap())
        };
        // A GIF of two frames, by its header: nothing of it is drawn to know that it moves.
        let moving = |side: u16| {
            let mut bytes = b"GIF89a".to_vec();
            bytes.extend(side.to_le_bytes());
            bytes.extend(10u16.to_le_bytes());
            bytes.extend([0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
            for _ in 0..2 {
                bytes.extend([0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0]);
            }
            bytes.push(0x3B);
            bytes
        };
        let path = bench.root.join("mist.gif");
        std::fs::write(&path, moving(2048)).unwrap();
        let fits = picked(&path, use_()).unwrap();
        assert_eq!(
            (fits.width, fits.was, &*fits.bytes),
            (2048, None, &moving(2048)[..])
        );
        std::fs::write(&path, moving(2049)).unwrap();
        let before = files_in(&bench.root);
        let why = picked(&path, use_()).unwrap_err();
        for language in UiLanguage::ALL {
            let said = language.reason(&Failure::Picture(&why)).message;
            for part in ["`mist.gif`", "2049", "2048"] {
                assert!(said.contains(part), "{language:?}, {part}: {said}");
            }
        }
        let said = UiLanguage::English.reason(&Failure::Picture(&why)).message;
        assert!(
            said.contains("background") && !said.contains("button"),
            "{said}"
        );
        assert_eq!(files_in(&bench.root), before, "the file is only read");
    }

    /// Those of the buttons, those of their states and every background count together, each file once: 64 and 16 MiB, and
    /// not one more.
    #[test]
    fn backgrounds_count_in_the_limits_of_the_template() {
        const MIB: usize = 1024 * 1024;
        // Two of them are of states, and one of those is of a button that has none.
        let in_states = |yaml: String| {
            ["p1", "p2"].iter().fold(yaml, |yaml, name| {
                let state = format!("show: {{ source: self.toggle, states: [{{ value: on, image: \"images/{name}.svg\" }}] }}");
                with(&yaml, &format!("image: \"images/{name}.svg\""), &state)
            })
        };
        let page = |id: &str| BackgroundOf::Page(root_page(id));
        for (n, (there, bytes, new, places, fits)) in [
            (63, 0, 0, vec![BEHIND_ALL], true),
            (64, 0, 0, vec![BEHIND_ALL], false),
            (63, 0, 0, vec![BEHIND_PAGES], true),
            (64, 0, 0, vec![BEHIND_PAGES], false),
            (63, 0, 0, vec![page("page_1")], true),
            (64, 0, 0, vec![page("page_1")], false),
            // A picture for each place.
            (
                61,
                0,
                0,
                vec![BEHIND_ALL, BEHIND_PAGES, page("page_0")],
                true,
            ),
            (
                62,
                0,
                0,
                vec![BEHIND_ALL, BEHIND_PAGES, page("page_0")],
                false,
            ),
            (15, MIB, MIB, vec![BEHIND_ALL], true),
            (15, MIB, MIB + 1, vec![BEHIND_ALL], false),
            (12, MIB, 4 * MIB, vec![page("page_0")], true),
            (13, MIB, 4 * MIB, vec![page("page_0")], false),
        ]
        .into_iter()
        .enumerate()
        {
            let what = format!("{there} of {bytes}, and {} of {new}", places.len());
            let bench = full_as(&format!("behind-full-{n}"), there, bytes, in_states);
            let (_, opened) = bench.open_shown();
            let mut draft = opened.template.clone();
            let mut pictures = BTreeMap::new();
            for (id, of) in (1..).zip(&places) {
                let mut one = picture(&format!("new-{id}.svg"), "");
                one.bytes = weighing(&format!("new-{id}"), new).into();
                pictures.insert(id, Arc::new(one));
                *behind(&mut draft, of) = Some(Picture::New(id));
            }
            let draft = as_sent(&draft);
            let before = bench.everything();
            let checked = bench.check_pictured(&opened, &draft, &pictures);
            let saved = bench.save_pictured(&opened, &draft, &pictures, None);
            if fits {
                assert!(checked.is_ok(), "{what}: {checked:?}");
                assert!(saved.is_ok(), "{what}: {saved:?}");
                continue;
            }
            let why = checked.map(|_| "it fits").unwrap_err();
            let EditError::Template(TemplateError::Invalid(invalid)) = &why else {
                panic!("{what}: {why:?}");
            };
            let InvalidCode::TemplateAssetsTooLarge { files, bytes: all } = &invalid.code else {
                panic!("{what}: {why:?}");
            };
            assert_eq!(*files, there + places.len(), "{what}");
            if bytes > 0 {
                assert_eq!(*all, u64::try_from(there * bytes + new).unwrap(), "{what}");
            }
            let problem = problem_of(&why, "full", UiLanguage::English);
            assert_eq!(problem.reason, "template");
            assert!(
                problem.message.contains("64") && problem.message.contains("16"),
                "{}",
                problem.message
            );
            assert_eq!(saved.err(), Some(why), "{what}");
            assert_eq!(bench.everything(), before, "{what}: nothing is written");
        }

        // One that a button has already is the same file, at every place at once.
        let bench = full_as("behind-full-same", 64, 0, in_states);
        let (_, opened) = bench.open_shown();
        let mut draft = opened.template.clone();
        for (of, name) in [
            (BEHIND_ALL, "p1"),
            (BEHIND_PAGES, "p5"),
            (page("page_1"), "p1"),
        ] {
            *behind(&mut draft, &of) = Some(Picture::File(format!("images/{name}.svg")));
        }
        let saved = bench.save_pictured(&opened, &as_sent(&draft), &BTreeMap::new(), None);
        assert!(saved.is_ok(), "{saved:?}");
    }

    #[test]
    fn a_draft_dropped_leaves_no_file() {
        for of in every_place() {
            let bench = in_folder("behind-dropped", TEMPLATE, &[]);
            let (_, opened) = bench.open_shown();
            let before = bench.everything();
            let pictures = NewPictures::default();
            let mut draft = opened.template.clone();
            *behind(&mut draft, &of) = Some(Picture::New(pictures.keep(fire())));
            let draft = as_sent(&draft);
            for _ in 0..2 {
                let checked = bench.check_pictured(&opened, &draft, &pictures.all());
                let checked = checked.unwrap();
                assert_eq!(checked.pictures.len(), 1, "{of:?}");
                assert!(checked.package.yaml.contains(FIRE), "{of:?}");
            }
            assert_eq!(bench.everything(), before, "{of:?}");
            // The window closed: whoever still had it would save one without a picture.
            pictures.forget();
            let gone = bench.save_pictured(&opened, &draft, &pictures.all(), None);
            assert_eq!(gone.err(), Some(EditError::OriginalGone), "{of:?}");
            assert_eq!(bench.everything(), before, "{of:?}");
        }
    }

    #[test]
    fn a_single_file_with_a_background_asks_for_its_folder() {
        for (n, of) in every_place().iter().enumerate() {
            let game = [association("game.exe", "The game", "mine.yaml")];
            let bench = alone(&format!("behind-alone-{n}"), &game);
            let (dto, opened) = bench.open_shown();
            let draft = backed(&opened, of);
            let pictures = chosen(7, fire());
            let before = bench.everything();
            let checked = bench.check_pictured(&opened, &draft, &pictures);
            assert!(checked.is_ok(), "{of:?}: nothing is wrong with it");
            let why = save_as_the_page(&bench, &dto, &draft, &pictures, None);
            assert_eq!(
                why.err(),
                Some(EditError::NeedsFolder("mine".into())),
                "{of:?}"
            );
            assert_eq!(bench.everything(), before, "{of:?}: they can say no");

            let saved = save_as_the_page(&bench, &dto, &draft, &pictures, Some("mine")).unwrap();
            assert_eq!((saved.key.as_str(), saved.left), ("mine/", None));
            assert_eq!(saved.pictures, BTreeMap::from([(7, FIRE.to_string())]));
            assert_eq!(bench.mine(), ["mine/"]);
            let made = files_in(&bench.root.join("user/mine"));
            assert_eq!(made.len(), 2, "{:?}", made.keys());
            assert_eq!(
                made[&bench.root.join("user/mine").join(FIRE)],
                *fire().bytes
            );
            let doc = said(&bench.folders.read("mine/").unwrap().yaml);
            assert_eq!(written_at(&doc, of)["image"], FIRE, "{of:?}");
            assert_eq!(bench.store.load().unwrap()[0].template, "mine/");
            assert_eq!(bench.shown().as_deref(), Some("mine/"));
            // One less asks nothing.
            let (dto, opened) = bench.open_shown();
            let mut draft = opened.template.clone();
            *behind(&mut draft, of) = None;
            let saved = save_as_the_page(&bench, &dto, &as_sent(&draft), &BTreeMap::new(), None);
            assert_eq!(saved.unwrap().key, "mine/");
            assert_eq!(bench.folders.read("mine/").unwrap().yaml, called_mine());
        }
    }

    /// The same photo for the two is the size each of them takes, and only one file if it fits both. That of the user is
    /// only read.
    #[test]
    fn a_picture_behind_the_panel_and_on_a_button_has_the_limit_of_each() {
        for (side, sizes) in [(2100, vec![1024, 2048]), (600, vec![600])] {
            let bench = in_folder("behind-and-on", TEMPLATE, &[]);
            let path = bench.root.join("photo.png");
            let photo = photo_of(side);
            std::fs::write(&path, &photo).unwrap();
            let pictures = NewPictures::default();
            let pick = |said: &str| {
                let use_: PictureUseDto = serde_json::from_value(said.into()).unwrap();
                pictures.keep(picked(&path, use_.into()).unwrap())
            };
            let (_, opened) = bench.open_shown();
            let mut draft = opened.template.clone();
            draft.panel_background = Some(Picture::New(pick("background")));
            button(&mut draft, "map").look.image = Some(Picture::New(pick("image")));
            assert_eq!(pictures.all().len(), sizes.len());
            let saved = bench.save_pictured(&opened, &as_sent(&draft), &pictures.all(), None);
            let saved = saved.unwrap();
            let folder = bench.root.join("user/full/images");
            let files = files_in(&folder);
            let mut there: Vec<u32> = files
                .keys()
                .map(|path| picked(path, ImageUse::Background).unwrap().width)
                .collect();
            there.sort_unstable();
            assert_eq!(there, sizes, "{:?}", files.keys());
            let mut template = saved.checked.template;
            let Some(Picture::File(behind)) = template.panel_background.clone() else {
                panic!("{:?}", template.panel_background);
            };
            let Some(Picture::File(on_it)) = button(&mut template, "map").look.image.clone() else {
                panic!("the button has none");
            };
            let width = |name: &str| {
                picked(
                    &bench.root.join("user/full").join(name),
                    ImageUse::Background,
                )
                .unwrap()
                .width
            };
            assert_eq!(
                (width(&behind), width(&on_it)),
                (*sizes.last().unwrap(), sizes[0])
            );
            assert!(std::fs::read(&path).unwrap() == photo, "it was changed");
        }
    }

    /// A whole PNG of `side` by `side`, of one colour.
    fn photo_of(side: u32) -> Vec<u8> {
        let chunk = |kind: &[u8; 4], data: &[u8]| {
            let mut crc = u32::MAX;
            for byte in kind.iter().chain(data) {
                crc ^= u32::from(*byte);
                for _ in 0..8 {
                    crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
                }
            }
            let mut all = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
            all.extend(kind);
            all.extend(data);
            all.extend((!crc).to_be_bytes());
            all
        };
        // Greys of a bit each, all of them black, in blocks that are not compressed.
        let row = 1 + usize::try_from(side.div_ceil(8)).unwrap();
        let raw = vec![0u8; row * usize::try_from(side).unwrap()];
        let mut data = vec![0x78, 0x01];
        let blocks = raw.chunks(65_535).count();
        for (n, block) in raw.chunks(65_535).enumerate() {
            let len = u16::try_from(block.len()).unwrap();
            data.push(u8::from(n + 1 == blocks));
            data.extend(len.to_le_bytes());
            data.extend((!len).to_le_bytes());
            data.extend(block);
        }
        // The sum of nothing but zeros.
        let many = u32::try_from(raw.len() % 65_521).unwrap();
        data.extend(((many << 16) | 1).to_be_bytes());
        let mut header = [side.to_be_bytes(), side.to_be_bytes()].concat();
        header.extend([1, 0, 0, 0, 0]);
        let mut all = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [(b"IHDR", &header), (b"IDAT", &data), (b"IEND", &Vec::new())] {
            all.extend(chunk(kind, data));
        }
        all
    }

    #[test]
    fn a_background_that_cannot_be_is_told_and_nothing_is_written() {
        let bench = in_folder("behind-wrong", TEMPLATE, &[]);
        let (_, opened) = bench.open_shown();
        let before = bench.everything();
        for of in every_place() {
            let save = |picture: Picture| {
                let mut draft = opened.template.clone();
                *behind(&mut draft, &of) = Some(picture);
                let refused =
                    bench.save_pictured(&opened, &as_sent(&draft), &BTreeMap::new(), None);
                refused.map(|_| "it is saved").unwrap_err()
            };
            // An icon of Plinth is none, and one that is in no folder cannot be drawn.
            assert_eq!(
                save(Picture::Named("lucide:map".into())),
                EditError::NotWhatWasAsked,
                "{of:?}"
            );
            assert_eq!(save(Picture::New(9)), EditError::OriginalGone, "{of:?}");
            let why = save(Picture::File("images/gone.png".into()));
            assert!(matches!(why, EditError::Template(_)), "{of:?}: {why:?}");
            assert_eq!(bench.everything(), before, "{of:?}");
        }
    }

    /// Somebody else writes the template while its draft has a background: nothing of it is written, neither the text
    /// nor the picture, and the one they put is what is opened next.
    #[test]
    fn a_background_does_not_go_over_what_was_written_outside() {
        for of in every_place() {
            let bench = in_folder("behind-outside", TEMPLATE, &["stone.svg"]);
            let (dto, opened) = bench.open_shown();
            let draft = backed(&opened, &of);
            let theirs = with(
                TEMPLATE,
                "\npages:\n",
                "\nbackground: { image: images/stone.svg }  # theirs\npages:\n",
            );
            std::fs::write(bench.root.join("user/full/template.yaml"), &theirs).unwrap();
            let before = bench.everything();

            let why = save_as_the_page(&bench, &dto, &draft, &chosen(7, fire()), None);

            assert_eq!(why.err(), Some(EditError::Changed), "{of:?}");
            assert_eq!(bench.everything(), before, "{of:?}");
            let now = bench.open_shown().0;
            assert!(now.images.contains_key("images/stone.svg"));
            let mut template = EditTemplate::from(now.template);
            let stone = Some(Picture::File("images/stone.svg".into()));
            assert_eq!(*behind(&mut template, &BEHIND_PAGES), stone);
        }
    }

    /// The file that was chosen is read once, when it is: taken away before saving, or another by then, the picture is
    /// the one that was seen.
    #[test]
    fn a_background_whose_file_is_gone_is_saved_as_it_was_seen() {
        for later in [None, Some("another")] {
            let bench = in_folder("behind-original", TEMPLATE, &[]);
            let original = bench.root.join("fire.svg");
            std::fs::write(&original, &fire().bytes).unwrap();
            let picked = plinth_infra::image_import::picked(&original, ImageUse::Background);
            let pictures = chosen(7, picked.unwrap());
            match later {
                None => std::fs::remove_file(&original).unwrap(),
                Some(what) => std::fs::write(&original, &picture("", what).bytes).unwrap(),
            }
            let left = std::fs::read(&original).ok();
            let (_, opened) = bench.open_shown();

            let saved =
                bench.save_pictured(&opened, &backed(&opened, &BEHIND_ALL), &pictures, None);

            assert_eq!(saved.unwrap().pictures, BTreeMap::from([(7, FIRE.into())]));
            let made = std::fs::read(bench.root.join("user/full").join(FIRE)).unwrap();
            assert_eq!(made, *fire().bytes, "{later:?}");
            assert_eq!(std::fs::read(&original).ok(), left, "{later:?}");
        }
    }

    #[test]
    fn a_background_in_one_of_plinth_goes_to_the_copy() {
        let bench = Bench::showing("behind-copy", Some(PLINTHS), Some(PLINTHS), &[]);
        let plinths = files_in(&bench.root.join("builtin"));
        let (_, opened) = bench.open_shown();
        let draft = backed(&opened, &BEHIND_ALL);
        let saved = bench
            .save_pictured(&opened, &draft, &chosen(7, fire()), None)
            .unwrap();
        assert_eq!(saved.key, "Editor 2/");
        assert_eq!(files_in(&bench.root.join("builtin")), plinths);
        let copy = bench.root.join("user/Editor 2");
        assert_eq!(std::fs::read(copy.join(FIRE)).unwrap(), *fire().bytes);
        let doc = said(&bench.folders.read("Editor 2/").unwrap().yaml);
        assert_eq!(doc["panel_background"]["image"], FIRE);
    }

    /// Each thing the page does to the backgrounds of [`TEMPLATE`], alone or with one at every place: what is wrong with the
    /// draft it sends, the folder it asks for, the files its new pictures are and how it is read once it is saved.
    /// `ui/src/store/editorStoreBackground.test.ts` makes each draft as the window does, and the fake backend of the page
    /// answers the same to it.
    #[test]
    fn what_the_page_sends_of_its_backgrounds_is_answered() {
        // Not a `Value`: the page compares templates with their fields in the order they come in.
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Answer {
            name: &'static str,
            /// Whether there was one at every place before.
            backed: bool,
            draft: EditTemplateDto,
            problem: Option<ProblemDto>,
            becomes_folder: Option<String>,
            pictures: BTreeMap<u64, String>,
            after: EditTemplateDto,
        }
        let new = |id| Some(Picture::New(id));
        type Edit<'a> = &'a dyn Fn(&mut EditTemplate);
        let combat = || BackgroundOf::Page(root_page("combat"));
        let marks = || BackgroundOf::Page(page_in("raid", "marks"));
        let cases: [(&'static str, bool, Edit<'_>); 12] = [
            ("one behind the whole panel", false, &|draft| {
                draft.panel_background = new(1)
            }),
            ("one behind the pages", false, &|draft| {
                draft.background = new(1)
            }),
            ("one behind a page", false, &|draft| {
                *behind(draft, &combat()) = new(1)
            }),
            ("one behind a page of a folder", false, &|draft| {
                *behind(draft, &marks()) = new(1)
            }),
            ("two, and one of them on a button too", false, &|draft| {
                draft.panel_background = new(1);
                *behind(draft, &combat()) = new(2);
                button(draft, "build").look.image = new(1);
            }),
            ("another one behind the whole panel", true, &|draft| {
                draft.panel_background = new(1)
            }),
            ("none behind the whole panel", true, &|draft| {
                draft.panel_background = None
            }),
            ("none behind the pages", true, &|draft| {
                draft.background = None
            }),
            ("a page as the template", true, &|draft| {
                *behind(draft, &combat()) = None
            }),
            ("only one, that goes behind the pages", true, &|draft| {
                draft.background = draft.panel_background.take();
            }),
            ("a page less", true, &|draft| {
                *draft = without_page(draft, &root_page("combat"))
            }),
            ("a folder less", true, &|draft| {
                *draft = without_folder(draft, "raid")
            }),
        ];
        let pictures = BTreeMap::from([
            (1, Arc::new(fire())),
            (2, Arc::new(picture("water.svg", "water"))),
        ]);
        let bench_of = |is_backed: bool| match is_backed {
            true => in_folder("behind-sent", &all_backed(), &ITS_PICTURES),
            false => alone("behind-sent-alone", &[]),
        };
        let opened_as = |is_backed| bench_of(is_backed).open_shown().0.template;
        let mut asked = Vec::new();
        for (name, is_backed, edit) in cases {
            let bench = bench_of(is_backed);
            let (dto, opened) = bench.open_shown();
            let mut draft = opened.template.clone();
            edit(&mut draft);
            let sent = EditTemplateDto::from(draft);
            let draft = as_sent(&sent.clone().into());
            let looks = |draft: &EditTemplate| {
                look_on(&bench.all, dto.revision, dto.revision, draft).unwrap()
            };
            if draft.buttons.len() == opened.template.buttons.len() && !name.contains("button") {
                assert_eq!(
                    looks(&draft),
                    looks(&opened.template),
                    "{name}: the colours are the same"
                );
            }
            let problem = bench.check_pictured(&opened, &draft, &pictures).err();
            let save = |folder| save_as_the_page(&bench, &dto, &draft, &pictures, folder);
            let (becomes_folder, saved) = match save(None) {
                Err(EditError::NeedsFolder(folder)) => {
                    let saved = save(Some(&folder));
                    (Some(folder), saved)
                }
                saved => (None, saved),
            };
            let saved = saved.unwrap_or_else(|why| panic!("{name}: {why:?}"));
            asked.push(Answer {
                name,
                backed: is_backed,
                draft: sent,
                problem: problem.map(|error| problem_of(&error, "editor", UiLanguage::English)),
                becomes_folder,
                pictures: saved.pictures,
                after: bench.open_shown().0.template,
            });
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui/src/testing/fixtures/backgrounds.json"
        );
        // A line for each.
        let asked: Vec<String> = asked
            .iter()
            .map(|one| format!("    {}", serde_json::to_string(one).unwrap()))
            .collect();
        let line = |is_backed| serde_json::to_string(&opened_as(is_backed)).unwrap();
        let answers = format!(
            "{{\n  \"bare\": {},\n  \"backed\": {},\n  \"asked\": [\n{}\n  ]\n}}\n",
            line(false),
            line(true),
            asked.join(",\n")
        );
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            std::fs::write(path, &answers).unwrap();
        }
        // Git may have given it the ends of line of Windows.
        let shared = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert!(answers == shared, "run it with PLINTH_UPDATE_FIXTURES=1");
    }

    // --- The sidebar, the lock and Night Shift with the rest of what is changed of a template ---

    /// With another theme in the draft, what is said of the sidebar is what the settings would say of it once
    /// it is saved: its colours, those of what is on and the red, over the colour the sidebar has then.
    #[test]
    fn the_sidebar_is_measured_on_the_theme_of_the_draft() {
        let bench = Bench::new("theme-sidebar", &with_ways_out(""));
        let desk = Desk::new(&bench);
        let (number, opened) = desk.moment();
        let all = bench.open().1;
        let situation = Situation::of(&*bench.panel.lock().unwrap());
        let mut told = std::collections::BTreeSet::new();
        for theme in themes() {
            let mut draft = opened.clone();
            draft.theme = themed(Some(&theme), 0);
            set(&mut draft, "lock", BORDER, "#636363");
            set(&mut draft, "quit", BORDER, "#636363");
            let looks = asked_of(&desk, number, &draft).unwrap();
            let checked = check(&all, &draft, &situation).unwrap();
            let written = load(&checked.package).unwrap();
            let in_settings = contrast_failures(&written);
            for id in ["lock", "quit"] {
                let of_it = in_settings.iter().filter(|one| {
                    one.component.as_ref().map(ComponentId::as_str) == Some(id)
                        && one.foreground.as_str() == BORDER
                });
                let mut wanted: Vec<_> = of_it
                    .map(|one| (one.foreground.to_string(), one.background.to_string()))
                    .collect();
                wanted.dedup();
                assert_eq!(told_of(&looks, id), wanted, "{id} on {theme}");
                if !wanted.is_empty() {
                    told.insert(theme.clone());
                }
            }
            let vars = by_name(theme_vars(written.theme()));
            let sidebar = var("color.sidebar.background");
            assert_eq!(looks.panel[&sidebar], vars[&sidebar], "{theme}");
            let names = var("font.label.size");
            assert_eq!(looks.panel[&names], vars[&names], "{theme}");
            let red = &look(&looks, "quit", None).vars[&var(REST)];
            assert_eq!(red, &vars[&var("color.quit.background")], "{theme}");
            let on = &look(&looks, "lock", Some(0)).vars[&var(REST)];
            let toggled = var("color.button.background.toggled");
            assert_eq!(on, &vars[&toggled], "{theme}");
        }
        // A grey border is seen over some of them, and not over all.
        assert!(!told.is_empty() && told.len() < themes().len(), "{told:?}");
    }

    /// A lock on a page, and one in a folder, that have how they are while they are on: what goes with their
    /// page or their folder comes back with it, byte by byte, and a copy of one has it too.
    #[test]
    fn a_lock_that_goes_with_its_page_or_its_folder_comes_back_with_its_on() {
        let on = |tone: &str| {
            format!("show: {{ source: self.toggle, states: [{{ value: on, tone: {tone}, label: \"Held\" }}] }}")
        };
        let yaml = TOGGLES.replace("sidebar:\n", &format!(
            r#"  - id: second
    components:
      - {{ id: second_lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock", {} }}  # of the second
      - {{ id: open_bag, position: {{ row: 0, col: 1 }}, action: "app.open_folder:bag", label: "Bag" }}
      - {{ id: turn, position: {{ row: 0, col: 2 }}, action: "app.go_to_page:main", label: "Turn" }}
folders:
  - id: bag
    pages:
      - id: inside
        components:
          - {{ id: back, position: {{ row: 0, col: 0 }}, action: "app.back", label: "Back" }}
          - {{ id: bag_mouse, position: {{ row: 0, col: 1 }}, action: "app.toggle_mouse_guard", label: "Mouse", {} }}
sidebar:
"#,
            on("warning"),
            on("info")
        ));
        let bench = Bench::new("on-goes", &yaml);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let held = |tone: &str| EditFace {
            label: Some("Held".into()),
            ..on_with(toned(tone))
        };
        for (what, gone, lost) in [
            (
                "the folder",
                without_folder(&first.1, "bag"),
                &["bag_mouse"][..],
            ),
            (
                "the page",
                without_page(&without_folder(&first.1, "bag"), &root_page("second")),
                &["second_lock", "bag_mouse"],
            ),
        ] {
            desk.save(&(first.0, as_sent(&gone))).unwrap();
            for id in lost {
                assert!(!desk.text().contains(id), "{what}: {id}");
            }
            assert!(desk.text().contains("id: both"), "{what}");
            desk.save(&first).unwrap();
            assert_eq!(desk.text(), yaml, "{what}");
        }

        // Each in another page, as a copy and moved there, with something else put on it meanwhile.
        let moved = of(&first, |draft| {
            let copy = EditButton {
                id: "button_1".into(),
                copy_of: Some("second_lock".into()),
                place: root_page("main"),
                cell: Cell {
                    row: 1,
                    col: 1,
                    ..button(draft, "second_lock").cell
                },
                ..button(draft, "second_lock").clone()
            };
            draft.buttons.push(copy);
            draft.pages[0].cols = 3;
            let mouse = button(draft, "bag_mouse");
            mouse.place = root_page("main");
            (mouse.cell.row, mouse.cell.col) = (1, 2);
            mouse.faces[0].look.style = coloured(&[(BORDER, "#112233")]).style;
        });
        desk.save(&(moved.0, as_sent(&moved.1))).unwrap();
        let mut now = desk.moment().1;
        assert_eq!(button(&mut now, "button_1").faces, [held("warning")]);
        let mut mouse = held("info");
        mouse.look.style = coloured(&[(BORDER, "#112233")]).style;
        assert_eq!(button(&mut now, "bag_mouse").faces, [mouse]);
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), yaml);
    }

    /// Night Shift, which has a picture behind it all, one on each button and values over its theme, takes
    /// everything that is changed of a template, in a copy that has all its pictures but those that go.
    #[test]
    fn night_shift_takes_all_that_is_changed_of_a_template() {
        let bench = desktop_on_panel("desktop-all");
        let mut desk = Desk::new(&bench);
        assert_eq!(desk.now.read_only, None);
        let first = desk.moment();
        let has = first.1.theme.own;
        assert!(has > 20 && first.1.panel_background.is_some());
        let over_image = |desk: &Desk<'_>, draft: &EditTemplate| {
            let number = desk.now.revision;
            let looks = look_on(&bench.all, number, number, draft).unwrap();
            ["back", "lock", "mouse", "quit"].map(|id| look(&looks, id, None).over_image)
        };
        assert_eq!(over_image(&desk, &first.1), [true; 4]);

        let home = first.1.pages[0].place.clone();
        let changed = of(&first, |draft| {
            *draft = without_folder(draft, "media");
            draft.theme.base = Some("neon".into());
            draft.pages[0].background = draft.panel_background.take();
            draft.pages[0].name = Some("Bridge".into());
            let folder = draft.folders.iter_mut().find(|one| one.id == "apps");
            folder.unwrap().after_press = AfterPress::Close;
            button(draft, "quit").look.tone = Some("warning".into());
            button(draft, "lock").faces[0].look.tone = Some("success".into());
        });
        assert_eq!(
            over_image(&desk, &changed.1),
            [false; 4],
            "it is behind a page"
        );
        desk.save(&(changed.0, as_sent(&changed.1))).unwrap();
        assert_eq!(desk.now.key.as_deref(), Some("Night Shift 2/"));
        let mut now = desk.moment().1;
        assert_eq!(now.theme, themed(Some("neon"), has));
        assert_eq!(now.panel_background, None);
        let page = now.pages.iter().find(|page| page.place == home).unwrap();
        assert_eq!(page.background, first.1.panel_background);
        assert_eq!(page.name.as_deref(), Some("Bridge"));
        assert!(now.folders.iter().all(|folder| folder.id != "media"));
        assert_eq!(
            button(&mut now, "quit").look.tone.as_deref(),
            Some("warning")
        );
        assert_eq!(
            button(&mut now, "lock").faces[0].look.tone.as_deref(),
            Some("success")
        );
        assert!(desk.now.images.contains_key("images/cabin.webp"));

        // Without its own values too; and all of it goes back to what it was, which is not written over.
        let bare = of(&changed, |draft| draft.theme.own = 0);
        desk.save(&(bare.0, as_sent(&bare.1))).unwrap();
        assert_eq!(desk.moment().1.theme, themed(Some("neon"), 0));
        desk.save(&first).unwrap();
        let bundled =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop/template.yaml");
        let titled = retitled(&std::fs::read_to_string(bundled).unwrap(), "Night Shift 2").unwrap();
        assert_eq!(desk.text(), titled);
    }

    // --- What the panels of the devices have ---

    /// The user's `mine.yaml` and the one of Plinth, called `Editor`, keep a loop
    /// running; `shown` is on the panel of this computer, chosen; and there are
    /// `devices`, of which those that follow the applications run nothing.
    fn with_devices(test: &str, shown: &str, devices: &[Has<'_>]) -> Bench {
        let mut bench = Bench::showing(test, Some(shown), Some(shown), &[]);
        let yaml = device_desk::KEEPS_RUNNING;
        std::fs::write(bench.root.join("user/mine.yaml"), yaml).unwrap();
        let plinths = titled(yaml, r#""Editor""#);
        std::fs::write(bench.root.join("builtin/editor/template.yaml"), plinths).unwrap();
        bench.devices = Paired::new(&bench.folders, devices);
        bench.devices.eyes.watch(&bench.panel);
        for n in 1..=devices.len() as u8 {
            bench.devices.farm(n);
        }
        bench.devices.eyes.close();
        bench
    }

    impl Bench {
        /// What the button `map` sends on the device `n`: `h` or `m`.
        fn map_of(&self, n: u8) -> &'static str {
            let device = self.devices.device(n);
            let panel = device.panel.lock().unwrap();
            let map = panel.loaded_template();
            let map = map.find_component(&ComponentId::new("map")).unwrap();
            let chord = |key| plinth_infra::key_names::parse_chord(key).unwrap();
            match &map.action {
                Some(Action::Keys(keys)) if keys.steps() == [chord("h")] => "h",
                Some(Action::Keys(keys)) if keys.steps() == [chord("m")] => "m",
                other => panic!("it sends H or M, not {other:?}"),
            }
        }

        fn runs(&self, n: u8) -> bool {
            is_running(&self.devices.device(n).panel)
        }
    }

    /// Those with it have it as it is saved, on their page and with nothing left
    /// running; the others are not touched.
    #[test]
    fn saving_in_the_editor_reaches_every_panel_with_it() {
        for off in [false, true] {
            let devices = [has("mine.yaml"), has(PLINTHS), has("mine.yaml")];
            let bench = with_devices("devices-saved", "mine.yaml", &devices);
            bench.panel.lock().unwrap().set_on_screen(!off);
            next_page(&bench.devices.device(1).panel);
            let (_, opened) = bench.open_shown();

            let saved = bench.save_as(&opened, &with_h(&opened), false).unwrap();

            assert_eq!(saved.checked.not_shown, None, "{off}");
            assert_eq!([1, 2, 3].map(|n| bench.map_of(n)), ["h", "m", "h"], "{off}");
            assert_eq!([1, 2, 3].map(|n| bench.runs(n)), [false, true, false]);
            assert_eq!([1, 2, 3].map(|n| bench.devices.stopped(n)), [1, 0, 1]);
            assert_eq!(page_of(&bench.devices.device(1).panel).0, 1, "{off}");
            let told = [(1, Changed::Template), (3, Changed::Template)];
            assert_eq!(bench.devices.told(), told, "{off}");
            bench.devices.eyes.assert_one_at_a_time("a save");
            assert_eq!(bench.devices.store.saves(), 0, "it is still that one");
        }
    }

    /// Each has its own lock: those with the template lose theirs with the button
    /// that takes it off, and the others keep it.
    #[test]
    fn a_device_without_a_button_to_unlock_is_unlocked() {
        for loses_it in [false, true] {
            let devices = [has("mine.yaml"), has(PLINTHS), has("mine.yaml")];
            let bench = with_devices("devices-lock", "mine.yaml", &devices);
            let is_locked = |n| bench.devices.device(n).lock().is_locked();
            for n in [1, 2] {
                let device = bench.devices.device(n);
                let mut panel = device.lock();
                let seen = panel.render().view.key;
                panel
                    .press("lock", &seen, false, plinth_domain::Gesture::Tap)
                    .unwrap();
            }
            let (_, opened) = bench.open_shown();
            let draft = match loses_it {
                true => without(&opened.template, &["lock"]),
                false => with_h(&opened),
            };

            let saved = bench.save_as(&opened, &draft, false).unwrap();

            assert_eq!([1, 2, 3].map(is_locked), [!loses_it, true, false]);
            let told = [(1, Changed::Template), (3, Changed::Template)];
            assert_eq!(bench.devices.told(), told, "{loses_it}");
            assert_eq!(
                saved.checked.unlocked, loses_it,
                "the first has to catch up"
            );
        }
    }

    /// So it is where what is saved is a copy, or a file that becomes a folder.
    #[test]
    fn a_device_is_unlocked_too_by_what_takes_the_place_of_its_template() {
        for (shown, goes_to) in [(PLINTHS, "Editor 2/"), ("mine.yaml", "mine/")] {
            let bench = with_devices("devices-lock-copy", shown, &[has(shown)]);
            let device = bench.devices.device(1);
            {
                let mut panel = device.lock();
                let seen = panel.render().view.key;
                let tap = plinth_domain::Gesture::Tap;
                panel.press("lock", &seen, false, tap).unwrap();
            }
            let (_, opened) = bench.open_shown();
            let mut draft = without(&opened.template, &["lock"]);
            let mut pictures = BTreeMap::new();
            if shown == "mine.yaml" {
                draft = without(&with_image(&opened, "map"), &["lock"]);
                pictures = chosen(7, fire());
            }
            let places = Places {
                folders: &bench.folders,
                store: bench.store.as_ref(),
                follow: &bench.follow,
                panel: &bench.panel,
                panels: &bench.devices.panels,
                kept: &bench.devices.kept,
                language: UiLanguage::English,
            };

            let saved =
                super::save_on(&places, &opened, &draft, false, Some("mine"), &pictures).unwrap();

            assert_eq!(bench.devices.shown(1).as_deref(), Some(goes_to));
            assert!(!device.lock().is_locked(), "{goes_to}");
            assert!(saved.checked.unlocked, "{goes_to}");
        }
    }

    /// A file that becomes a folder is another key: who had it has it, connected or
    /// not, and the page, still open, goes on saving for all of them.
    #[test]
    fn the_devices_go_on_with_one_that_becomes_a_folder() {
        for off in [false, true] {
            let devices = [has("mine.yaml"), has(PLINTHS), has("mine.yaml")];
            let bench = with_devices("devices-folder", "mine.yaml", &devices);
            bench.panel.lock().unwrap().set_on_screen(!off);
            bench.devices.panels.remove(&device_desk::id(3)).unwrap();
            let before = bench.devices.store.kept();
            let (dto, opened) = bench.open_shown();
            let draft = with_image(&opened, "map");

            let pictures = chosen(7, fire());
            let saved = save_as_the_page(&bench, &dto, &draft, &pictures, Some("mine")).unwrap();

            assert_eq!((saved.key.as_str(), &saved.still), ("mine/", &None));
            assert_eq!(bench.mine(), ["mine/"], "{off}");
            assert_eq!(bench.devices.shown(1).as_deref(), Some("mine/"), "{off}");
            assert_eq!(bench.devices.shown(2).as_deref(), Some(PLINTHS), "{off}");
            let mut expected = before;
            for n in [0, 2] {
                expected.paired[n].prefs.template = Some("mine/".into());
            }
            assert_eq!(bench.devices.store.kept(), expected, "{off}");
            assert_eq!(bench.devices.told(), [(1, Changed::Template)], "{off}");
            bench.devices.eyes.assert_one_at_a_time("a folder");

            // What the panel keeps of its own later does not bring the file back.
            let device = bench.devices.device(1);
            device
                .panel
                .lock()
                .unwrap()
                .set_layout(plinth_application::ports::Layout::FixedKeys);
            assert_eq!(bench.devices.chosen(1).as_deref(), Some("mine/"), "{off}");

            let (dto, opened) = bench.open_shown();
            assert_eq!(dto.revision, saved.revision, "the page has it open");
            save_as_the_page(&bench, &dto, &with_h(&opened), &BTreeMap::new(), None).unwrap();
            assert_eq!((bench.map_of(1), bench.map_of(2)), ("h", "m"), "{off}");
            assert_eq!(bench.devices.told(), [(1, Changed::Template)], "{off}");
        }
    }

    /// One of Plinth is never written: its copy takes its place where it was, also
    /// on a device with the one of a game on its panel, or with none at all.
    #[test]
    fn the_copy_takes_the_place_in_every_device() {
        for as_copy in [false, true] {
            let devices = [
                has(PLINTHS),
                has("mine.yaml"),
                follows(PLINTHS),
                has(PLINTHS),
            ];
            let bench = with_devices("devices-copy", PLINTHS, &devices);
            bench.devices.panels.remove(&device_desk::id(4)).unwrap();
            // The third one is in a game.
            let third = bench.devices.device(3);
            {
                let mut panel = third.panel.lock().unwrap();
                let mine = bench.folders.read("mine.yaml").unwrap();
                panel.show_for_app(Some("mine.yaml"), &mine).unwrap();
                panel.set_for_app(true);
            }
            bench.devices.farm(3);
            bench.devices.eyes.close();
            let (_, opened) = bench.open_shown();

            let saved = bench.save_as(&opened, &with_h(&opened), as_copy).unwrap();

            let copy = "Editor 2/";
            assert_eq!(saved.key, copy, "{as_copy}");
            let shown = [1, 2, 3].map(|n| bench.devices.shown(n).unwrap());
            assert_eq!(shown, [copy, "mine.yaml", "mine.yaml"], "{as_copy}");
            assert_eq!((bench.map_of(1), bench.runs(1)), ("h", false));
            assert!(bench.runs(2) && bench.runs(3), "{as_copy}");
            let chosen = [1, 2, 3, 4].map(|n| bench.devices.chosen(n).unwrap());
            assert_eq!(chosen, [copy, "mine.yaml", copy, copy], "{as_copy}");
            assert_eq!(bench.devices.told(), [(1, Changed::Template)], "{as_copy}");
            bench.devices.eyes.assert_one_at_a_time("a copy");

            // Out of the game it has the copy, whatever it kept meanwhile.
            let mut panel = third.panel.lock().unwrap();
            panel.set_layout(plinth_application::ports::Layout::FixedKeys);
            let prefs = bench.devices.store.kept().paired[2].prefs.clone();
            assert_eq!(prefs.template.as_deref(), Some(copy), "{as_copy}");
            assert!(settle_device(&bench.folders, None, &prefs, &mut panel));
            assert_eq!(panel.template_name(), Some(copy), "{as_copy}");
        }
    }

    /// One with none chosen has the one Plinth starts with, also while it is in a
    /// game or not connected: a copy of that one is its own from then on.
    #[test]
    fn a_device_with_none_chosen_has_the_copy_of_the_default_one() {
        let devices = [has("mine.yaml"), has("mine.yaml"), has("mine.yaml")];
        let bench = with_devices("devices-default", "mine.yaml", &devices);
        for n in [1, 2] {
            let device = bench.devices.device(n);
            device.panel.lock().unwrap().forget_template("mine.yaml");
            assert_eq!(bench.devices.chosen(n), None);
        }
        bench.devices.panels.remove(&device_desk::id(2)).unwrap();
        let (copy, from) = (
            "Night Shift 2/",
            Some(crate::templates::DEFAULT_TEMPLATE_KEY),
        );
        let package = TemplatePackage::single_file(device_desk::KEEPS_RUNNING);

        bench.devices.kept.rename_template(from, copy).unwrap();
        take_in_devices(&bench.devices.panels, from, copy, &package);

        let chosen = [1, 2, 3].map(|n| bench.devices.chosen(n).unwrap());
        assert_eq!(chosen, [copy, copy, "mine.yaml"]);
        let first = bench.devices.device(1);
        assert_eq!(first.lock().last_template(), Some(copy));
        assert_eq!(bench.devices.shown(1).as_deref(), Some("mine.yaml"));
        assert_eq!(bench.devices.told(), []);
    }

    /// One the user asks for of a template of their own is another one: it goes to
    /// the panel where they are, and nobody else loses the first.
    #[test]
    fn a_copy_asked_for_by_hand_is_of_this_computer_alone() {
        let bench = with_devices("devices-by-hand", "mine.yaml", &[has("mine.yaml")]);
        let (_, opened) = bench.open_shown();
        let saved = bench.save_as(&opened, &with_h(&opened), true).unwrap();
        assert_eq!(bench.shown(), Some(saved.key));
        assert_eq!(bench.devices.shown(1).as_deref(), Some("mine.yaml"));
        assert_eq!(bench.devices.chosen(1).as_deref(), Some("mine.yaml"));
        assert_eq!((bench.map_of(1), bench.runs(1)), ("m", true));
        assert_eq!(bench.devices.told(), []);
    }

    /// It is saved all the same, and the others have it: there is nothing to say of
    /// the panel of this computer.
    #[test]
    fn a_device_where_it_does_not_fit_any_more_keeps_what_it_had() {
        let mine = TemplatePackage::single_file(device_desk::KEEPS_RUNNING);
        let sizes = (100..PANEL_SIZE.width).map(|width| PanelSize {
            width,
            ..PANEL_SIZE
        });
        let tight = sizes
            .into_iter()
            .find(|size| check_template(&mine, *size).is_ok());
        let small = Has {
            size: tight.expect("it fits this computer"),
            ..has("mine.yaml")
        };
        let bench = with_devices("devices-tight", "mine.yaml", &[small, has("mine.yaml")]);
        let (_, opened) = bench.open_shown();
        let mut draft = with_h(&opened);
        button(&mut draft, "map").cell.col = 6;
        draft.pages[1].cols = 7;

        let saved = bench.save_as(&opened, &draft, false).unwrap();

        assert_eq!(saved.checked.not_shown, None);
        assert_eq!((bench.map_of(1), bench.map_of(2)), ("m", "h"));
        assert_eq!((bench.runs(1), bench.runs(2)), (true, false));
        assert_eq!(bench.devices.told(), [(2, Changed::Template)]);
    }

    /// Nobody knows which devices have the file, so it stays for them, as it does
    /// for the applications; and it is said.
    #[test]
    fn devices_that_cannot_be_read_do_not_lose_the_file() {
        let bench = with_devices("devices-broken", "mine.yaml", &[has("mine.yaml")]);
        let before = bench.devices.store.kept();
        let problem = StoreProblem::NotValid("expected value".into());
        bench.devices.store.set_broken(Some(problem.clone()));
        let (_, opened) = bench.open_shown();
        let draft = with_image(&opened, "map");

        let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

        let saved = saved.unwrap();
        assert_eq!(saved.key, "mine/");
        let why = saved.still.map(|(_, why)| (why.file, why.problem));
        assert_eq!(why, Some(("devices.json", problem)));
        assert_eq!(bench.mine(), ["mine.yaml", "mine/"]);
        assert_eq!(bench.devices.store.kept(), before);
        // The one that is connected has it all the same.
        assert_eq!(bench.devices.shown(1).as_deref(), Some("mine/"));
    }

    /// A theme, a background, the order of the pages and a page less are of the template as its
    /// buttons are: every panel with it has them, and the others go on as they were.
    #[test]
    fn a_theme_a_background_and_the_pages_reach_every_panel_with_it() {
        type Edit<'a> = (&'a str, &'a dyn Fn(&mut EditTemplate), &'a str);
        let all: [Edit<'_>; 4] = [
            (
                "a theme",
                &|draft| draft.theme.base = Some("neon".into()),
                "mine.yaml",
            ),
            (
                "a background",
                &|draft| draft.panel_background = Some(Picture::New(7)),
                "mine/",
            ),
            ("the order", &|draft| draft.pages.reverse(), "mine.yaml"),
            (
                "a page less",
                &|draft| *draft = without_page(draft, &root_page("more")),
                "mine.yaml",
            ),
        ];
        for (what, edit, key) in all {
            let devices = [has("mine.yaml"), has(PLINTHS), has("mine.yaml")];
            let bench = with_devices("devices-whole", "mine.yaml", &devices);
            let (dto, opened) = bench.open_shown();
            let mut draft = opened.template.clone();
            edit(&mut draft);

            let pictures = chosen(7, fire());
            let draft = as_sent(&draft);
            save_as_the_page(&bench, &dto, &draft, &pictures, Some("mine")).unwrap();

            let has_it = |template: &Template, images: usize| {
                let background = template.panel_background().is_some();
                assert_eq!(background, what == "a background", "{what}");
                assert_eq!(background, images > 0, "{what}: its picture is sent");
                let pages = template.pages().iter();
                let pages: Vec<_> = pages.map(|page| page.id().as_str().to_string()).collect();
                (theme_vars(template.theme()), pages)
            };
            let screen = {
                let panel = bench.panel.lock().unwrap();
                assert_eq!(panel.template_name(), Some(key), "{what}");
                has_it(panel.loaded_template(), panel.template_images().len())
            };
            for n in [1, 3] {
                let device = bench.devices.device(n);
                let panel = device.lock();
                assert_eq!(panel.template_name(), Some(key), "{what}, {n}");
                let there = has_it(panel.loaded_template(), panel.template_images().len());
                assert_eq!(there, screen, "{what}, {n}");
            }
            assert_eq!([1, 2, 3].map(|n| bench.runs(n)), [false, true, false]);
            assert_eq!(bench.devices.shown(2).as_deref(), Some(PLINTHS));
            let told = [(1, Changed::Template), (3, Changed::Template)];
            assert_eq!(bench.devices.told(), told, "{what}");
            bench.devices.eyes.assert_one_at_a_time(what);
        }
    }

    /// The lock and the mouse button, dressed for while they are on, on a page and in a folder of
    /// their own; with the lock on, a button leads from each to the first page, and none back.
    const LOCKED_AWAY: &str = r#"schema_version: "1.0"
metadata: { game: "Demo", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
      - { id: to_more, position: { row: 0, col: 1 }, action: "app.go_to_page:more", label: "More" }
      - { id: to_bag, position: { row: 0, col: 2 }, action: "app.open_folder:bag", label: "Bag", disabled_when_locked: false }
  - id: more
    components:
      - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", show: { source: self.toggle, states: [{ value: on, tone: warning }] } }
      - { id: out, position: { row: 0, col: 1 }, action: "app.go_to_page:main", label: "Out", disabled_when_locked: false }
folders:
  - id: bag
    after_press: stay
    pages:
      - id: inside
        components:
          - { id: bag_lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", show: { source: self.toggle, states: [{ value: on, tone: info }] } }
          - { id: back, position: { row: 0, col: 1 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: mouse, position: { row: 0, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse", show: { source: self.toggle, states: [{ value: on, tone: success }] } }
"#;

    /// Whatever goes, the lock stays only while somebody can get to one of its buttons, and on the
    /// page it was on if that is there: on this computer and on a device. A button that is another
    /// one while it is on is as good as any.
    #[test]
    fn the_lock_stays_while_a_page_or_a_folder_left_leads_to_it() {
        type Edit<'a> = &'a dyn Fn(&EditTemplate) -> EditTemplate;
        let no_page: Edit<'_> = &|all| {
            let mut left = without_page(all, &root_page("more"));
            left.buttons.retain(|button| button.id != "to_more");
            left
        };
        let no_folder: Edit<'_> = &|all| without_folder(all, "bag");
        let neither: Edit<'_> = &|all| no_page(&no_folder(all));
        let reversed: Edit<'_> = &|all| {
            let mut left = all.clone();
            left.pages.reverse();
            left
        };
        let themed: Edit<'_> = &|all| {
            let mut left = all.clone();
            left.theme.base = Some("neon".into());
            left
        };
        let bare: Edit<'_> = &|all| {
            let mut left = all.clone();
            for id in ["lock", "bag_lock", "mouse"] {
                put_on(button(&mut left, id), None);
            }
            left
        };
        // Whether it goes out of the page of the lock, once it is on.
        for (what, edit, goes_out, page, stays) in [
            ("nothing", &with_h_of, true, "main", true),
            (
                "the page with the folder left",
                no_page,
                false,
                "main",
                true,
            ),
            ("the page, from the other", no_page, true, "main", true),
            (
                "the folder, on the page of the lock",
                no_folder,
                false,
                "more",
                true,
            ),
            ("the folder, from the other", no_folder, true, "main", false),
            ("both", neither, false, "main", false),
            ("the order", reversed, false, "more", true),
            ("the order, from the other", reversed, true, "main", true),
            ("a theme", themed, false, "more", true),
            ("how they are on", bare, false, "more", true),
        ]
            as [(&str, Edit<'_>, bool, &str, bool); 10]
        {
            let mut bench = Bench::new("lock-away", LOCKED_AWAY);
            bench.devices = Paired::new(&bench.folders, &[has("mine.yaml")]);
            let device = bench.devices.device(1);
            fn lock_it<I, P, C, S>(panel: &mut Panel<I, P, C, S>, goes_out: bool)
            where
                I: InputSender,
                P: GameKeybindProvider,
                C: Clock,
                S: ConfigStore,
            {
                let taps = ["to_more", "lock", "out"];
                for id in &taps[..if goes_out { 3 } else { 2 }] {
                    let seen = panel.render().view.key;
                    let tap = plinth_domain::Gesture::Tap;
                    panel.press(id, &seen, false, tap).unwrap();
                }
                assert!(panel.is_locked());
            }
            lock_it(&mut bench.panel.lock().unwrap(), goes_out);
            lock_it(&mut device.lock(), goes_out);
            let (_, opened) = bench.open_shown();

            let saved = bench.save_as(&opened, &as_sent(&edit(&opened.template)), false);

            assert_eq!(saved.unwrap().checked.unlocked, !stays, "{what}");
            let on = |locked: bool, view: crate::panel::ViewDto| {
                assert_eq!(locked, stays, "{what}");
                assert_eq!(view.key, format!("root/{page}"), "{what}");
            };
            {
                let panel = bench.panel.lock().unwrap();
                on(panel.is_locked(), panel.render().view);
            }
            let panel = device.lock();
            on(panel.is_locked(), panel.render().view);
        }
    }

    fn with_h_of(template: &EditTemplate) -> EditTemplate {
        let mut draft = template.clone();
        button(&mut draft, "map").tap = key("h");
        draft
    }

    /// With the preferences of this computer refused, its file stays and it is told; the devices, which
    /// keep theirs apart, have the folder all the same. With the panel here or off this computer.
    #[test]
    fn without_the_preferences_the_devices_have_the_folder_too() {
        for off in [false, true] {
            let devices = [has("mine.yaml"), has(PLINTHS)];
            let bench = with_devices("devices-unchosen", "mine.yaml", &devices);
            {
                let mut panel = bench.panel.lock().unwrap();
                panel.set_on_screen(!off);
                panel.config().refuse(Some(full_prefs()));
            }
            let (_, opened) = bench.open_shown();
            let draft = with_image(&opened, "map");

            let saved = bench.save_pictured(&opened, &draft, &chosen(7, fire()), Some("mine"));

            let saved = saved.unwrap();
            assert_eq!(saved.unchosen, Some(full_prefs()), "{off}");
            assert_eq!((saved.still, saved.left), (None, None), "{off}");
            assert_eq!(bench.mine(), ["mine.yaml", "mine/"], "{off}");
            assert_eq!(bench.shown().as_deref(), Some("mine/"), "{off}");
            let chosen = [1, 2].map(|n| bench.devices.chosen(n).unwrap());
            assert_eq!(chosen, ["mine/", PLINTHS], "{off}");
            assert_eq!(bench.devices.shown(1).as_deref(), Some("mine/"), "{off}");
            let panel = bench.panel.lock().unwrap();
            assert_eq!(panel.is_on_screen(), !off);
        }
    }
}
