//! The section of Plinth settings that changes what the buttons do. The page
//! keeps the draft; here the template is opened, the draft judged, by loading
//! what would be written, and written once it is saved.

use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::{
    changes, Cell, Clock, ConfigStore, EditAction, EditButton, EditError, EditFace, EditFolder,
    EditPage, EditStep, EditTemplate, GameKeybindProvider, InputSender, Launchers, OnPanel, Place,
    ReadProblem, TemplateError,
};
use plinth_domain::{
    Action, AppAction, ComponentId, ImageOrigin, LanguageTag, Location, PanelSize, Template,
};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateAssets, TemplateDir, TemplatePackage};
use plinth_infra::template_edit::{edited, open, Revision};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_infra::template_text::EditLanguages;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{AppPanel, PANEL_CHANGED_EVENT};
use crate::data_uri;
use crate::displays::in_turn;
use crate::panel::{Panel, DESKTOP_FALLBACK_TEMPLATE, PANEL_SIZE};
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{parse_template_key, Refusal, TemplateFolders, TemplateSource};
use crate::tray::template_label;

/// The side of a key where the most of them fit.
const SMALLEST_KEY: u16 = 64;

/// How many templates stay open: the page asks for one at a time, and one it
/// has just left may still be saved.
const KEPT: usize = 4;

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

/// What a button shows and sends in one of its states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditFaceDto {
    pub value: String,
    pub label: Option<String>,
    pub tap: Option<EditActionDto>,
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
    pub has_look: bool,
    pub keys_language: Option<String>,
    pub changes_every_language: bool,
    pub on_panel: OnPanelDto,
    pub icon: Option<usize>,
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
                    tap: face.tap.map(Into::into),
                })
                .collect(),
            shows: button.shows,
            has_look: button.has_look,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            on_panel: match button.on_panel {
                OnPanel::Shown => OnPanelDto::Shown,
                OnPanel::NoLauncher(name) => OnPanelDto::NoLauncher { name },
                OnPanel::LeadsNowhere => OnPanelDto::LeadsNowhere,
            },
            icon: button.icon,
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
                    tap: face.tap.map(Into::into),
                })
                .collect(),
            shows: button.shows,
            has_look: button.has_look,
            keys_language: tag(button.keys_language),
            changes_every_language: button.changes_every_language,
            on_panel: match button.on_panel {
                OnPanelDto::Shown => OnPanel::Shown,
                OnPanelDto::NoLauncher { name } => OnPanel::NoLauncher(name),
                OnPanelDto::LeadsNowhere => OnPanel::LeadsNowhere,
            },
            icon: button.icon,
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
    pub images: Vec<EditorImageDto>,
    /// Why it can only be looked at, if so.
    pub read_only: Option<ReasonDto>,
}

/// What is wrong with a draft, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProblemDto {
    pub reason: &'static str,
    pub message: String,
    pub original: Option<String>,
    pub button: Option<String>,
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
}

/// A template as it was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub key: Option<String>,
    pub revision: Revision,
    pub assets: TemplateAssets,
    pub languages: EditLanguages,
    /// What the changes of a draft are counted from.
    pub template: EditTemplate,
}

/// The templates the page has open, by the number it has of each: the last
/// number given, and those it still has.
#[derive(Debug, Default)]
pub struct OpenedTemplates(Mutex<Numbered>);

type Numbered = (u64, Vec<(u64, Arc<Opened>)>);

impl OpenedTemplates {
    fn keep(&self, opened: Opened) -> u64 {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, all) = &mut *state;
        *last += 1;
        all.push((*last, Arc::new(opened)));
        if all.len() > KEPT {
            all.remove(0);
        }
        *last
    }

    /// The one of number `revision`, of the template `key`.
    fn get(&self, key: Option<&str>, revision: u64) -> Result<Arc<Opened>, EditError> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .1
            .iter()
            .find(|(number, opened)| *number == revision && opened.key.as_deref() == key)
            .map(|(_, opened)| Arc::clone(opened))
            .ok_or(EditError::Changed)
    }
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
}

/// What `opened` would be with `draft`, once it says what the draft does,
/// loads and fits the panel.
pub fn check(
    opened: &Opened,
    draft: &EditTemplate,
    situation: &Situation,
) -> Result<Checked, EditError> {
    named_and_with_an_action(&opened.template, draft)?;
    let asked = changes(&opened.template, draft);
    let yaml = edited(&opened.revision, &asked, &opened.languages)?;
    let package = TemplatePackage {
        yaml,
        assets: opened.assets.clone(),
    };
    let loaded = load(&package)?;
    let template = open(&package, &opened.languages)?.template;
    if !changes(&template, draft).is_empty() {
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
        }),
    }
}

/// What the format lets through and a button of the editor does not: a new one
/// without a name or an action, and a name left empty.
fn named_and_with_an_action(from: &EditTemplate, draft: &EditTemplate) -> Result<(), EditError> {
    for button in &draft.buttons {
        let was = from.buttons.iter().find(|old| old.id == button.id);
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

/// Marks each button of `template` the panel does not show, and gives each
/// its icon: the images of all of them.
fn dress(
    template: &mut EditTemplate,
    loaded: &Template,
    launchers: &dyn Launchers,
) -> Vec<EditorImageDto> {
    let shown = loaded.shown(|name| launchers.shows(name));
    let mut used = Vec::new();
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
        let image = component.visual.icon.or(component.visual.image);
        button.icon = image.map(|image| {
            let known = used.iter().position(|other| *other == image);
            known.unwrap_or_else(|| {
                used.push(image);
                used.len() - 1
            })
        });
    }
    used.into_iter()
        .filter_map(|image| loaded.images().get(image.0))
        .map(|asset| EditorImageDto {
            uri: data_uri::of(asset),
            mask: !matches!(asset.origin, ImageOrigin::File(_)),
        })
        .collect()
}

/// `error` as the page gets it, with the button it is of.
fn problem_of(error: &EditError, name: &str, language: UiLanguage) -> ProblemDto {
    let (button, step) = match error {
        EditError::NoName(id) | EditError::NoAction(id) => (Some(id.clone()), None),
        EditError::Template(error) => place_of(error),
        EditError::DoesNotFit(_)
        | EditError::Shortcuts
        | EditError::Unreadable
        | EditError::Changed
        | EditError::NotWhatWasAsked
        | EditError::NoUnlock
        | EditError::System(_) => (None, None),
    };
    let ReasonDto { message, original } = language.reason(&Failure::Edit { name, error });
    ProblemDto {
        reason: match error {
            EditError::Shortcuts => "shortcuts",
            EditError::Unreadable => "unreadable",
            EditError::Changed => "changed",
            EditError::NotWhatWasAsked => "not-what-was-asked",
            EditError::NoName(_) => "no-name",
            EditError::NoAction(_) => "no-action",
            EditError::NoUnlock => "no-unlock",
            EditError::Template(_) => "template",
            EditError::DoesNotFit(_) => "does-not-fit",
            EditError::System(_) => "system",
        },
        message,
        original,
        button,
        gesture: None,
        step,
    }
}

/// The button, and its step, `error` is of.
fn place_of(error: &TemplateError) -> (Option<String>, Option<usize>) {
    match error {
        TemplateError::InStep { id, step, .. } => (Some(id.clone()), Some(*step)),
        TemplateError::InStyle { id, .. } => (Some(id.clone()), None),
        TemplateError::InLanguage { error, .. } => place_of(error),
        TemplateError::Invalid(invalid) => match &invalid.at {
            Location::Component(id) => (Some(id.as_str().to_string()), None),
            _ => (None, None),
        },
        _ => (None, None),
    }
}

/// Which of the user's templates `key` is, by its name in their folder.
fn own_name(key: Option<&str>) -> Option<&str> {
    match parse_template_key(key?)? {
        (TemplateSource::User, name) => Some(name),
        (TemplateSource::Builtin, _) => None,
    }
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
    Ok(EditorDto {
        label,
        own: own_name(key).is_some(),
        template: dto,
        max_rows: most.rows,
        max_cols: most.cols,
        window_rows: window.rows,
        window_cols: window.cols,
        max_sidebar: loaded.sidebar_capacity(size),
        images,
        read_only,
        revision: all.keep(Opened {
            key: on_panel.clone(),
            revision: opened.revision,
            assets: package.assets,
            languages,
            template,
        }),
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

/// What is wrong with `draft`, if anything is: nothing is written.
#[tauri::command]
pub async fn check_edit(
    key: Option<String>,
    revision: u64,
    draft: EditTemplateDto,
    app: AppHandle,
) -> Result<Option<ProblemDto>, String> {
    let checked = app
        .state::<OpenedTemplates>()
        .get(key.as_deref(), revision)
        .and_then(|opened| check(&opened, &draft.into(), &situation_now(&app)));
    Ok(checked
        .err()
        .map(|error| problem_of(&error, &label_of(key.as_deref()), language_now(&app))))
}

fn situation_now(app: &AppHandle) -> Situation {
    let panel = app.state::<Mutex<AppPanel>>();
    let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
    Situation::of(&*panel)
}

/// Writes `yaml` as the template `name`; what the system says of it, if it
/// cannot be, is of writing and not of reading.
fn write(folder: &TemplateDir, name: &str, yaml: &str) -> Result<(), EditError> {
    folder.write(name, yaml).map_err(|error| match error {
        TemplateError::Read(ReadProblem::System { path, detail }) => {
            EditError::System(format!("`{path}`: {detail}"))
        }
        other => EditError::Template(other),
    })
}

/// Writes `draft` over the template `opened`, one of the user's, if its file is
/// as it was, and puts it on `panel` if it is the one there.
pub fn save_on<I, P, C, S>(
    folders: &TemplateFolders,
    panel: &Mutex<Panel<I, P, C, S>>,
    opened: &Opened,
    draft: &EditTemplate,
) -> Result<Checked, EditError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let lock = || panel.lock().unwrap_or_else(PoisonError::into_inner);
    let key = opened.key.as_deref();
    let name = own_name(key).ok_or(EditError::NotWhatWasAsked)?;
    let as_it_was = || match folders.user.read(name)?.yaml == opened.revision.text() {
        true => Ok(()),
        false => Err(EditError::Changed),
    };
    as_it_was()?;
    // Apart: the panel is let go before the template is loaded.
    let situation = Situation::of(&*lock());
    let checked = check(opened, draft, &situation)?;
    // Loading it takes a while, if it has large pictures.
    as_it_was()?;
    write(&folders.user, name, &checked.package.yaml)?;
    let mut panel = lock();
    if panel.template_name() == key {
        // It loads and fits: it has just been checked.
        panel
            .put_edited(&checked.package)
            .map_err(|why| match why {
                Refusal::DidNotLoad(error) => EditError::Template(error),
                Refusal::DoesNotFit(error) => EditError::DoesNotFit(error),
                Refusal::Gone | Refusal::Locked => EditError::System(why.to_string()),
            })?;
    }
    Ok(checked)
}

/// Saves `draft`, and answers with what the template is now.
#[tauri::command]
pub async fn save_edit(
    key: Option<String>,
    revision: u64,
    draft: EditTemplateDto,
    app: AppHandle,
) -> Result<SavedDto, ReasonDto> {
    let all = app.state::<OpenedTemplates>();
    let saved = all.get(key.as_deref(), revision).and_then(|opened| {
        let folders = app.state::<TemplateFolders>();
        let panel = app.state::<Mutex<AppPanel>>();
        let saved = in_turn(|| save_on(&folders, &panel, &opened, &draft.into()))?;
        Ok((opened, saved))
    });
    let (language, label) = (language_now(&app), label_of(key.as_deref()));
    let say = |error: &EditError| {
        language.reason(&Failure::Edit {
            name: &label,
            error,
        })
    };
    let (opened, saved) = saved.map_err(|error| say(&error))?;
    if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the panel its template changed: {e}");
    }
    let key = key.unwrap_or_default();
    Ok(SavedDto {
        not_shown: saved.not_shown.as_ref().map(say),
        label: label.clone(),
        key,
        revision: all.keep(Opened {
            revision: Revision::new(&saved.package.yaml),
            template: saved.template,
            ..(*opened).clone()
        }),
    })
}

#[cfg(test)]
mod tests {
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_application::Change;

    use super::*;

    const TEMPLATE: &str = include_str!("../tests/fixtures/templates/editor.yaml");

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// The template of the tests in the user's folder, as `mine.yaml`, and on a
    /// panel.
    struct Bench {
        root: std::path::PathBuf,
        folders: TemplateFolders,
        panel: Mutex<TestPanel>,
        all: OpenedTemplates,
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
            }
        }

        fn open(&self) -> (EditorDto, Arc<Opened>) {
            let dto = open_on(&self.folders, &self.panel, &self.all, UiLanguage::English).unwrap();
            let opened = self.all.get(Some("mine.yaml"), dto.revision).unwrap();
            (dto, opened)
        }

        fn file(&self) -> String {
            std::fs::read_to_string(self.root.join("user/mine.yaml")).unwrap()
        }

        fn save(&self, opened: &Opened, draft: &EditTemplate) -> Result<Checked, EditError> {
            save_on(&self.folders, &self.panel, opened, draft)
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
            has_look: false,
            keys_language: None,
            changes_every_language: false,
            on_panel: OnPanel::Shown,
            icon: None,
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
        all.has_look = true;
        all.icon = Some(3);
        let mut light = plain("light", 1, Some(EditAction::Other("demo.open_bags".into())));
        light.shows = true;
        light.on_panel = OnPanel::NoLauncher("discord".into());
        light.faces = vec![
            EditFace {
                value: "on".into(),
                label: Some("On".into()),
                tap: key("l"),
            },
            EditFace {
                value: "above 80".into(),
                label: None,
                tap: None,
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
        let get = |key: &str, revision| bench.all.get(Some(key), revision).err();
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
}
