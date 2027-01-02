//! What Plinth settings does with whole templates: files, and at once. What
//! is inside one is changed in [`crate::editor`].

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::{
    AppFollow, ApplicationsStore, Bin, BinError, Binned, Change, Clock, ConfigStore, EditError,
    GameKeybindProvider, InputSender, ReadProblem, StoreError, TemplateError,
};
use plinth_domain::{TemplateTitle, TitleProblem};
use plinth_infra::blank_template::{blank_template, BlankWords};
use plinth_infra::data_dir::DataDir;
use plinth_infra::recycle_bin::has_gone;
use plinth_infra::template_dir::{TemplatePackage, Texts};
use plinth_infra::template_edit::{edited, retitled, Revision};
use plinth_infra::template_head::head_of;
use plinth_infra::template_text::EditLanguages;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use crate::applications::{
    change_associations, pick_in_turn, tell_question, ApplicationError, Picked,
};
use crate::commands::{is_listed, pick_template, AppPanel, SETTINGS_CHANGED_EVENT};
use crate::displays::{follow_now, in_turn};
use crate::editor::{not_copied, not_written, write_over, OpenedTemplates, Places, StillDto};
use crate::import::start_import_over_settings;
use crate::panel::{Panel, StartupError};
use crate::panels::{KeptDevices, Panels};
use crate::say::{language_now, Failure, Label, ReasonDto, UiLanguage};
use crate::templates::{
    parse_template_key, same_title, Refusal, TemplateFolders, TemplateRefusal, TemplateSource,
};
use crate::tray::{open_templates_folder, rebuild_templates_menu, reload_templates, tell_failure};
use crate::window::SETTINGS_WINDOW_LABEL;

/// Why something was not done to a whole template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryError {
    /// It is not one of those listed in their folders.
    NotListed,
    /// It is one of Plinth's, which are never written.
    Builtin,
    /// What was written in it could not be.
    Edit(EditError),
    /// It could not be read to copy it.
    Read(TemplateError),
    /// What was asked for cannot be a title.
    BadTitle(TitleProblem),
    /// Another one of the user's has that title.
    TitleTaken(String),
    /// It is on the panel, which is locked.
    Locked,
    /// It could not be deleted.
    Bin(BinError),
}

/// Copies the template `key` of `folders` to the user's, with its images and a
/// title of its own, and gives the key of the copy.
pub fn duplicate_on(
    folders: &TemplateFolders,
    key: &str,
    language: UiLanguage,
) -> Result<String, LibraryError> {
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let package = folders.read(key).map_err(LibraryError::Read)?;
    let free = folders.free_title_of_copy(Some(key), language);
    let yaml = retitled(&package.yaml, &free.title).map_err(LibraryError::Edit)?;
    let read = Revision::read(&package);
    let texts = Texts {
        template: yaml,
        ..read.texts().clone()
    };
    folders
        .user
        .copy_read(&package, &texts, read.unread(), &free.folder)
        .map_err(|error| LibraryError::Edit(not_copied(error)))
}

/// Copies the template `key`, as its file is now, and answers with the key of
/// the copy. The panel keeps the one it has, and the applications theirs.
#[tauri::command]
pub async fn duplicate_template(key: String, app: AppHandle) -> Result<String, ReasonDto> {
    in_turn(|| {
        let copy = duplicate_on(&app.state::<TemplateFolders>(), &key, language_now(&app))
            .map_err(|error| not_done(&app, &key, &error))?;
        tell_templates_changed(&app);
        Ok(copy)
    })
}

/// Why `error` left the template `key` as it was, for who asked.
fn not_done(app: &AppHandle, key: &str, error: &LibraryError) -> ReasonDto {
    let language = language_now(app);
    let folders = app.state::<TemplateFolders>();
    language.reason(&Failure::Library {
        name: &folders.title_of(Some(key), language),
        error,
    })
}

/// Tells the tray and Plinth settings that the templates are others, or are
/// called in another way.
fn tell_templates_changed(app: &AppHandle) {
    {
        let panel = app.state::<Mutex<AppPanel>>();
        let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        rebuild_templates_menu(app, &panel);
    }
    if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
        eprintln!("plinth: could not tell the settings the templates changed: {e}");
    }
}

/// Gives the user's template `key` the title `title`, in `language` if it has
/// it in several, and the game `game`: what is not given is not touched. Its
/// key stays, and with it all that has it; the drafts of `all` go on from what
/// the file says now.
pub fn rename_on(
    folders: &TemplateFolders,
    all: &OpenedTemplates,
    key: &str,
    title: Option<&str>,
    game: Option<&str>,
    language: UiLanguage,
) -> Result<(), LibraryError> {
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let Some((TemplateSource::User, name)) = parse_template_key(key) else {
        return Err(LibraryError::Builtin);
    };
    let package = folders.user.read(name);
    let package = package.map_err(|error| LibraryError::Edit(not_written(error)))?;
    let head = head_of(&package.yaml);
    let mut changes = Vec::new();
    if let Some(title) = title {
        let title = TemplateTitle::new(title.trim()).map_err(LibraryError::BadTitle)?;
        // Another one can have it already, written by hand: that is said too.
        let mine = folders.titles_of_user().into_iter();
        let others = mine.filter(|(other, _)| other != key);
        let mut others = others.flat_map(|(_, titles)| titles);
        if let Some(taken) = others.find(|one| same_title(one) == same_title(title.as_str())) {
            return Err(LibraryError::TitleTaken(taken));
        }
        let (titles, tag) = (head.title.as_ref(), language.language());
        if titles.map(|titles| titles.shown(&tag)) != Some(title.as_str()) {
            changes.push(Change::Title {
                text: title.as_str().to_string(),
                language: titles.and_then(|titles| titles.entry(&tag)),
            });
        }
    }
    if let Some(game) = game.filter(|game| *game != head.game) {
        changes.push(Change::Game(game.to_string()));
    }
    if changes.is_empty() {
        return Ok(());
    }
    let from = Revision::of(package.texts());
    let texts = Texts {
        template: edited(&from, &changes, &EditLanguages::default()).map_err(LibraryError::Edit)?,
        widgets: from.texts().widgets.clone(),
    };
    write_over(&folders.user, name, &from, &texts, &BTreeMap::new()).map_err(LibraryError::Edit)?;
    all.rewritten(key, &from, &Revision::of(texts), &changes);
    Ok(())
}

/// [`rename_on`], in its turn, told to the tray and to the settings.
#[tauri::command]
pub async fn rename_template(
    key: String,
    title: Option<String>,
    game: Option<String>,
    app: AppHandle,
) -> Result<(), ReasonDto> {
    in_turn(|| {
        let folders = app.state::<TemplateFolders>();
        let (title, game) = (title.as_deref(), game.as_deref());
        rename_on(
            &folders,
            &app.state(),
            &key,
            title,
            game,
            language_now(&app),
        )
        .map_err(|error| not_done(&app, &key, &error))?;
        tell_templates_changed(&app);
        // The panel may be asking about it.
        tell_question(&app);
        Ok(())
    })
}

/// Makes a template of the user's called `title`, or as near as is free, for
/// `game`: a copy of the template `from` or, without one, a blank one in
/// `language`. An empty `game` is one nobody wrote, so a copy keeps its own.
/// Gives its key and its title.
pub fn create_on(
    folders: &TemplateFolders,
    title: &str,
    game: &str,
    from: Option<&str>,
    language: UiLanguage,
) -> Result<(String, String), LibraryError> {
    let asked = TemplateTitle::new(title.trim()).map_err(LibraryError::BadTitle)?;
    let original = match from {
        Some(key) if !is_listed(folders, key) => return Err(LibraryError::NotListed),
        Some(key) => Some(folders.read(key).map_err(LibraryError::Read)?),
        None => None,
    };
    let free = folders.free_title(asked.as_str());
    let package = match original {
        Some(package) => {
            let mut changes = vec![Change::Title {
                text: free.title.clone(),
                language: None,
            }];
            if !game.is_empty() {
                changes.push(Change::Game(game.to_string()));
            }
            let from = Revision::new(&package.yaml);
            let yaml = edited(&from, &changes, &EditLanguages::default());
            TemplatePackage {
                yaml: yaml.map_err(LibraryError::Edit)?,
                ..package
            }
        }
        None => TemplatePackage::single_file(blank_in(&free.title, game, language)),
    };
    let read = Revision::read(&package);
    let key = folders
        .user
        .copy_read(&package, read.texts(), read.unread(), &free.folder)
        .map_err(|error| LibraryError::Edit(not_copied(error)))?;
    Ok((key, free.title))
}

/// The text of a blank template called `title`, for `game`, in `language`.
fn blank_in(title: &str, game: &str, language: UiLanguage) -> String {
    let [home, back, lock, mouse, quit] = [
        Label::BlankHome,
        Label::BlankBack,
        Label::BlankLock,
        Label::BlankMouse,
        Label::Quit,
    ]
    .map(|label| language.say(&label));
    let words = BlankWords {
        home: &home,
        back: &back,
        lock: &lock,
        mouse: &mouse,
        quit: &quit,
    };
    blank_template(title, game, &words)
}

/// Whether a template that has just been made is on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Put {
    Put,
    /// The panel asks first: the application in use has its own.
    Asked,
    Locked,
    /// It cannot be there.
    Refused,
}

/// A template that has just been made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreatedDto {
    pub key: String,
    /// The one it got, which has a number if the one asked for was taken.
    pub title: String,
    pub put: Put,
    /// Why it was refused, with [`Put::Refused`].
    pub why: Option<ReasonDto>,
}

impl CreatedDto {
    /// The template `key`, called `title`, once it was `picked` for the panel.
    pub fn of(
        key: String,
        title: String,
        picked: Result<Picked, TemplateRefusal>,
        language: UiLanguage,
    ) -> Self {
        let (put, why) = match picked {
            Ok(Picked::Put | Picked::Same) => (Put::Put, None),
            Ok(Picked::Asked) => (Put::Asked, None),
            Ok(Picked::Locked) => (Put::Locked, None),
            Err(refusal) if refusal.why == Refusal::Locked => (Put::Locked, None),
            Err(refusal) => {
                let why = language.reason(&Failure::Template(&refusal));
                (Put::Refused, Some(why))
            }
        };
        Self {
            key,
            title,
            put,
            why,
        }
    }
}

/// [`create_on`] and then, in a turn of its own, puts it on the panel as
/// `set_template` does. One that cannot be there stays made, and the answer
/// says why.
#[tauri::command]
pub async fn create_template(
    title: String,
    game: String,
    from: Option<String>,
    app: AppHandle,
) -> Result<CreatedDto, ReasonDto> {
    let made: Result<_, ReasonDto> = in_turn(|| {
        let (folders, language) = (app.state::<TemplateFolders>(), language_now(&app));
        let made = create_on(&folders, &title, &game, from.as_deref(), language);
        let made = made.map_err(|error| match from.as_deref() {
            Some(from) => not_done(&app, from, &error),
            None => language.reason(&Failure::Library {
                name: title.trim(),
                error: &error,
            }),
        })?;
        tell_templates_changed(&app);
        Ok(made)
    });
    let (key, title) = made?;
    let picked = pick_in_turn(&app, |folders, follow, panel| {
        pick_template(folders, follow, panel, &key)
    });
    Ok(CreatedDto::of(key, title, picked, language_now(&app)))
}

/// Where the user's template `key` is, if it can be deleted: not while it is on
/// a locked `panel`.
pub fn to_delete<I, P, C, S>(
    folders: &TemplateFolders,
    panel: &Panel<I, P, C, S>,
    key: &str,
) -> Result<PathBuf, LibraryError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if !is_listed(folders, key) {
        return Err(LibraryError::NotListed);
    }
    let Some((TemplateSource::User, name)) = parse_template_key(key) else {
        return Err(LibraryError::Builtin);
    };
    if panel.is_locked() && panel.template_name() == Some(key) {
        return Err(LibraryError::Locked);
    }
    folders.user.path_of(name).map_err(not_deleted)
}

/// Why a template was not deleted, for what its folder says.
fn not_deleted(error: TemplateError) -> LibraryError {
    match error {
        TemplateError::Read(ReadProblem::System { detail, .. }) => {
            LibraryError::Bin(BinError(detail))
        }
        // It was there a moment ago, and what is there now is no template.
        _ => LibraryError::NotListed,
    }
}

/// The applications that go on with a template that is not there, as people call
/// them, and why; none if there are none.
pub type Still = Option<(Vec<String>, StoreError)>;

/// Leaves nothing pointing to the template `key`, which has been deleted: the
/// applications that had it have none, and neither `follow` nor `panel` go back
/// to it. If the list of the applications cannot be kept, gives those that are
/// still in it, as people call them, and why.
pub fn forget_on<I, P, C, S>(
    store: &dyn ApplicationsStore,
    follow: &Mutex<AppFollow>,
    panel: &Mutex<Panel<I, P, C, S>>,
    key: &str,
) -> Still
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let kept = change_associations(store, follow, |all| {
        all.retain(|one| one.template != key);
        Ok(())
    });
    let still = match kept {
        Err(ApplicationError::Store(why)) => {
            // Those of the file or, if it cannot be read, those there were.
            let all = store.load().unwrap_or_else(|_| {
                let follow = follow.lock().unwrap_or_else(PoisonError::into_inner);
                follow.associations().to_vec()
            });
            let having = all.into_iter().filter(|one| one.template == key);
            let names: Vec<String> = having.map(|one| one.label).collect();
            // With nobody to name, nothing is left as it should not be.
            (!names.is_empty()).then_some((names, why))
        }
        _ => None,
    };
    follow
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget_template(key);
    panel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget_template(key);
    still
}

/// Deletes the template `key`: [`to_delete`] in a turn; without it or any lock,
/// `bin` or, `for_good`, no bin at all; and once it is gone, in another turn,
/// [`forget_on`] and, if it is on the panel then or it was what the application in
/// use had, `follow_now`, which puts the one that goes there. What is not gone is
/// not forgotten, whatever the bin says.
pub(crate) fn delete_in_turns<I, P, C, S>(
    places: &Places<'_, I, P, C, S>,
    (bin, owner): (&dyn Bin, Option<isize>),
    key: &str,
    for_good: bool,
    follow_now: impl FnOnce(),
) -> Result<(Binned, Still), LibraryError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let panel = || places.panel.lock().unwrap_or_else(PoisonError::into_inner);
    let user = &places.folders.user;
    let path = in_turn(|| to_delete(places.folders, &panel(), key))?;
    // The bin may ask the user, who takes as long as they want: meanwhile the
    // panel answers and follows the displays and the applications.
    if for_good {
        user.remove(key).map_err(not_deleted)?;
    } else {
        match bin.put(&path, owner).map_err(LibraryError::Bin)? {
            Binned::Done => {
                has_gone(&path).map_err(LibraryError::Bin)?;
                user.clear_deleted();
            }
            left => return Ok((left, None)),
        }
    }
    let is_wanted = || {
        let follow = places.follow.lock().unwrap_or_else(PoisonError::into_inner);
        follow.wanted().is_some()
    };
    let still = in_turn(|| {
        let had_its_own = is_wanted();
        let still = forget_on(places.store, places.follow, places.panel, key);
        // Another one can be there for that application, put by hand.
        let lost_its_own = had_its_own && !is_wanted();
        let follows = {
            let panel = panel();
            panel.template_name() == Some(key) || (lost_its_own && panel.is_for_app())
        };
        if follows {
            follow_now();
        }
        still
    });
    Ok((Binned::Done, still))
}

/// Where what the user deletes goes on the running platform: the Recycle Bin
/// of Windows or, elsewhere, a folder of `data`.
#[cfg(target_os = "windows")]
pub fn platform_bin(_data: &DataDir) -> Arc<dyn Bin> {
    Arc::new(plinth_infra::recycle_bin::WindowsBin)
}

#[cfg(not(target_os = "windows"))]
pub fn platform_bin(data: &DataDir) -> Arc<dyn Bin> {
    Arc::new(plinth_infra::recycle_bin::FolderBin {
        folder: data.deleted_dir(),
    })
}

/// The window the system asks over: Plinth settings, where one is deleted.
#[cfg(target_os = "windows")]
fn asks_over(app: &AppHandle) -> Option<isize> {
    let settings = app.get_webview_window(SETTINGS_WINDOW_LABEL)?;
    // Without it, Windows asks over nothing.
    settings.hwnd().ok().map(|hwnd| hwnd.0 as isize)
}

#[cfg(not(target_os = "windows"))]
fn asks_over(_app: &AppHandle) -> Option<isize> {
    None
}

/// What came of deleting a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DeletedDto {
    /// It is gone; `still`, the applications that go on with it, and why.
    Done { still: Option<StillDto> },
    /// It cannot go to the bin, so it is where it was.
    NoBin,
    /// The system asked, and the answer was no.
    Kept,
}

/// [`delete_in_turns`], told to the tray, to the panel and to the settings.
/// `for_good` is the second yes of the user, once they have been told that it
/// cannot go to the bin ([`DeletedDto::NoBin`]).
#[tauri::command]
pub async fn delete_template(
    key: String,
    for_good: bool,
    app: AppHandle,
) -> Result<DeletedDto, ReasonDto> {
    let handle = app.clone();
    let name = app
        .state::<TemplateFolders>()
        .title_of(Some(&key), language_now(&app));
    let hears = asker_of(&app);
    // Windows may be asking for minutes, and what answers the panel does not
    // wait for it.
    let deleted = spawn_blocking(move || delete_now(&handle, &key, for_good));
    let deleted = deleted.await.unwrap_or_else(|error| {
        Err(language_now(&app).reason(&Failure::Technical(&error.to_string())))
    });
    if let Some(error) = untold_error(&name, &deleted, hears()) {
        tell_failure(&app, error);
    }
    deleted
}

/// Whether the settings that are open now still are, each time it is asked: closed
/// and opened again, they are others, and hear nothing of what these asked.
fn asker_of(app: &AppHandle) -> impl Fn() -> bool {
    let is_closed = Arc::new(AtomicBool::new(false));
    let settings = app.get_webview_window(SETTINGS_WINDOW_LABEL);
    match &settings {
        Some(window) => {
            let is_closed = Arc::clone(&is_closed);
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    is_closed.store(true, Ordering::Release);
                }
            });
        }
        None => is_closed.store(true, Ordering::Release),
    }
    let app = app.clone();
    // One that closed as this began may have said nothing of it.
    move || {
        !is_closed.load(Ordering::Acquire)
            && app.get_webview_window(SETTINGS_WINDOW_LABEL).is_some()
    }
}

/// What the event `template-error` carries of a template that was not all deleted.
/// Same shape as `TemplateError` in `ui/src/adapters/panelApi.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotDeletedPayload {
    pub name: String,
    #[serde(flatten)]
    pub reason: ReasonDto,
    /// The applications that still have it, if it is gone.
    pub deleting: Vec<String>,
}

impl NotDeletedPayload {
    /// Of the template called `name`, for what came of deleting it and why.
    fn of(name: String, deleted: &Result<DeletedDto, ReasonDto>, reason: ReasonDto) -> Self {
        let deleting = match deleted {
            Ok(DeletedDto::Done { still: Some(still) }) => still.applications.clone(),
            _ => Vec::new(),
        };
        Self {
            name,
            reason,
            deleting,
        }
    }
}

/// Why `deleted` was not all done, if nobody hears it: with the settings closed since
/// it was asked for, it is for [`untold_error`] to say.
pub fn untold(deleted: &Result<DeletedDto, ReasonDto>, has_settings: bool) -> Option<ReasonDto> {
    if has_settings {
        return None;
    }
    match deleted {
        Err(reason) => Some(reason.clone()),
        Ok(DeletedDto::Done { still: Some(still) }) => Some(still.reason.clone()),
        // Where it was, as the user wanted or as they will find it.
        Ok(DeletedDto::Done { still: None } | DeletedDto::NoBin | DeletedDto::Kept) => None,
    }
}

/// [`untold`], of the template called `name`, as `tell_failure` takes it: on the panel or,
/// with it off this computer, in the settings, which open for it.
pub fn untold_error(
    name: &str,
    deleted: &Result<DeletedDto, ReasonDto>,
    has_settings: bool,
) -> Option<StartupError> {
    let reason = untold(deleted, has_settings)?;
    let NotDeletedPayload {
        name,
        reason,
        deleting,
    } = NotDeletedPayload::of(name.to_string(), deleted, reason);
    Some(StartupError::NotDeleted {
        name,
        reason,
        deleting,
    })
}

fn delete_now(app: &AppHandle, key: &str, for_good: bool) -> Result<DeletedDto, ReasonDto> {
    let folders = app.state::<TemplateFolders>();
    let store = app.state::<Arc<dyn ApplicationsStore>>();
    let bin = app.state::<Arc<dyn Bin>>();
    let places = Places {
        folders: &folders,
        store: store.as_ref(),
        follow: &app.state::<Mutex<AppFollow>>(),
        panel: &app.state::<Mutex<AppPanel>>(),
        panels: &app.state::<Panels>(),
        kept: &app.state::<KeptDevices>(),
        language: language_now(app),
    };
    let bin = (bin.as_ref(), asks_over(app));
    let deleted = delete_in_turns(&places, bin, key, for_good, || follow_now(app));
    let still = match deleted.map_err(|error| not_done(app, key, &error))? {
        (Binned::Done, still) => still,
        (Binned::NoBin, _) => return Ok(DeletedDto::NoBin),
        (Binned::Kept, _) => return Ok(DeletedDto::Kept),
    };
    // What the panel was asking may have gone with it.
    tell_question(app);
    tell_templates_changed(app);
    Ok(DeletedDto::Done {
        still: still.map(|(applications, error)| StillDto {
            applications,
            reason: language_now(app).reason(&Failure::Store(&error)),
        }),
    })
}

/// What the tray's `Import Stream Deck profile…` does, asking over Plinth
/// settings.
#[tauri::command]
pub async fn import_profile(app: AppHandle) {
    start_import_over_settings(&app);
}

/// What the tray's `Reload templates` does.
#[tauri::command]
pub async fn reload_library(app: AppHandle) {
    reload_templates(&app);
}

/// What the tray's `Open templates folder` does.
#[tauri::command]
pub async fn open_library_folder(app: AppHandle) {
    open_templates_folder(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applications::{answer_on, settle_panel};
    use crate::commands::{
        pick_template, template_list_of, OnPanel, TemplateChoiceDto, TemplateListDto,
    };
    use crate::displays::follow_panel;
    use crate::panel::{NavIntentDto, FOLDERS_TEMPLATE, KEYS_TEMPLATE, PANEL_SIZE};
    use crate::templates::{check_template, pick_startup_template, ten_columns_template, titled};
    use crate::window::MonitorInfo;
    use plinth_application::testing::{
        FakeClock, FakeInputSender, InMemoryApplications, InMemoryConfigStore, InMemoryDevices,
    };
    use plinth_application::Devices;
    use plinth_application::StoreProblem;
    use plinth_application::{AppName, Association, Front, FrontApp, Question, Run, STEADY};
    use plinth_domain::{Gesture, PanelSize};
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::strict_yaml;
    use plinth_infra::template_dir::TemplateDir;
    use plinth_infra::template_head::Titles;
    use serde_json::Value;
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// Nobody paired: to delete a template only looks at this computer.
    fn no_devices() -> KeptDevices {
        KeptDevices::new(Arc::new(InMemoryDevices::new(Devices {
            on: false,
            port: 47821,
            pc_id: String::new(),
            public_networks: false,
            paired: Vec::new(),
        })))
    }

    /// The bytes of a picture: not text, so one that is copied as text is not the same.
    const MIST: &[u8] = b"RIFF\x00\xff\xfe\x0d\x0a\x1aWEBP";
    const WOLF: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x80";

    /// The two folders, of the test alone, which go away with it.
    struct Desk {
        root: PathBuf,
        folders: TemplateFolders,
    }

    impl Desk {
        /// With the files `files`, each by its path from the root: `builtin/…` or `user/…`.
        fn new(test: &str, files: &[(&str, &[u8])]) -> Self {
            let root =
                std::env::temp_dir().join(format!("plinth-library-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for folder in ["builtin", "user"] {
                std::fs::create_dir_all(root.join(folder)).unwrap();
            }
            for (path, bytes) in files {
                let file = root.join(path);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, bytes).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            Self { root, folders }
        }

        /// Every file under the folder `folder`, by its path from there, with its bytes.
        fn files(&self, folder: &str) -> BTreeMap<String, Vec<u8>> {
            fn walk(root: &Path, dir: &Path, all: &mut BTreeMap<String, Vec<u8>>) {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        walk(root, &path, all);
                    } else {
                        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                        all.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
                    }
                }
            }
            let root = self.root.join(folder);
            let mut all = BTreeMap::new();
            walk(&root, &root, &mut all);
            all
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn duplicate(desk: &Desk, key: &str) -> Result<String, LibraryError> {
        duplicate_on(&desk.folders, key, UiLanguage::English)
    }

    /// What `yaml` says.
    fn said(yaml: &str) -> Value {
        strict_yaml::from_str(yaml).unwrap()
    }

    /// What `yaml` says, once it is called `title` in every language.
    fn called(yaml: &str, title: &str) -> Value {
        let mut said = said(yaml);
        said["metadata"]["name"] = title.into();
        said
    }

    /// A copy says its title since they have one, so its text is no longer the
    /// one of the original: the rest of it is.
    #[test]
    fn a_copy_brings_its_images() {
        let desk = Desk::new(
            "images",
            &[
                ("user/raid/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid/mist.webp", MIST),
                ("user/raid/images/wolf.png", WOLF),
                ("user/alone.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        let original = desk.files("user/raid");
        /// Whether the folder of the copy has all of the original, with its title.
        fn is_copy(copy: &Desk, folder: &str, original: &BTreeMap<String, Vec<u8>>) {
            let mut files = copy.files(&format!("user/{folder}"));
            let yaml = files.insert("template.yaml".into(), KEYS_TEMPLATE.into());
            let yaml = String::from_utf8(yaml.expect("it has its template")).unwrap();
            assert_eq!(said(&yaml), called(KEYS_TEMPLATE, folder));
            assert_eq!(files, *original);
        }

        assert_eq!(duplicate(&desk, "raid/"), Ok("raid 2/".to_string()));
        is_copy(&desk, "raid 2", &original);
        assert_eq!(desk.files("user/raid"), original, "the original");
        // Another copy goes over none.
        assert_eq!(duplicate(&desk, "raid/"), Ok("raid 3/".to_string()));
        is_copy(&desk, "raid 2", &original);
        is_copy(&desk, "raid 3", &original);

        // A file alone has no images, and its copy is a folder that can have them.
        assert_eq!(duplicate(&desk, "alone.yaml"), Ok("alone 2/".to_string()));
        assert_eq!(
            desk.files("user/alone 2").into_keys().collect::<Vec<_>>(),
            ["template.yaml"]
        );
        assert_eq!(
            desk.folders.user.list().unwrap(),
            ["alone 2/", "alone.yaml", "raid 2/", "raid 3/", "raid/"]
        );
    }

    /// What a template changes of its widgets goes with it, whole, and from then on each has
    /// its own.
    #[test]
    fn a_copy_has_the_widget_folder() {
        const SAYS: &[u8] = b"version: 1\nlooks: { radar: { glass: in/glass.png } }\n";
        for folder in ["builtin", "user"] {
            let yaml = titled(KEYS_TEMPLATE, "Raid");
            let file = |path: &str| format!("{folder}/raid/{path}");
            let desk = Desk::new(
                "widgets",
                &[
                    (&file("template.yaml"), yaml.as_bytes()),
                    (&file("widgets/performance-meter/widget.yaml"), SAYS),
                    (&file("widgets/performance-meter/in/glass.png"), WOLF),
                    // Of a widget none of its buttons has, and a file of its author.
                    (&file("widgets/my-clock/widget.yaml"), MIST),
                    (&file("widgets/notes.txt"), b"by hand"),
                ],
            );
            let widgets = |of: &str| {
                let mut files = desk.files(of);
                files.remove("template.yaml");
                files
            };
            let original = widgets(&format!("{folder}/raid"));
            assert_eq!(original.len(), 4);
            let key = if folder == "builtin" {
                "builtin:raid/"
            } else {
                "raid/"
            };
            assert_eq!(duplicate(&desk, key), Ok("Raid 2/".to_string()), "{folder}");
            assert_eq!(widgets("user/Raid 2"), original, "{folder}");

            let of_the_copy = "user/Raid 2/widgets/performance-meter/";
            for (path, bytes) in [("widget.yaml", MIST), ("in/glass.png", MIST)] {
                std::fs::write(desk.root.join(of_the_copy).join(path), bytes).unwrap();
            }
            assert_ne!(widgets("user/Raid 2"), original, "{folder}");
            assert_eq!(widgets(&format!("{folder}/raid")), original, "{folder}");
        }
    }

    /// Those of Plinth have a title now, and the copy is called after it and not
    /// after their folder.
    #[test]
    fn a_copy_of_a_builtin_is_mine() {
        let (desktop, features) = (
            titled(KEYS_TEMPLATE, "Desktop"),
            titled(FOLDERS_TEMPLATE, "{ en: Features, es: Funciones }"),
        );
        let desk = Desk::new(
            "builtin",
            &[
                ("builtin/desktop/template.yaml", desktop.as_bytes()),
                ("builtin/desktop/mist.webp", MIST),
                ("builtin/features.yaml", features.as_bytes()),
            ],
        );
        let builtin = desk.files("builtin");

        for (key, title, yaml, image) in [
            ("builtin:desktop/", "Desktop 2", KEYS_TEMPLATE, Some(MIST)),
            (
                "builtin:features.yaml",
                "Features 2",
                FOLDERS_TEMPLATE,
                None,
            ),
        ] {
            let copy = duplicate(&desk, key).expect("it is copied");
            assert_eq!(copy, format!("{title}/"));
            assert!(desk.folders.user.list().unwrap().contains(&copy), "{copy}");
            let text = desk.folders.read(&copy).unwrap().yaml;
            assert_eq!(said(&text), called(yaml, title), "{copy}");
            let files = desk.files(&format!("user/{copy}"));
            assert_eq!(files.get("mist.webp").map(Vec::as_slice), image, "{copy}");
        }
        assert_eq!(desk.folders.user.list().unwrap().len(), 2);
        assert_eq!(desk.files("builtin"), builtin, "those of Plinth");
    }

    #[test]
    fn a_copy_changes_neither_the_panel_nor_the_applications() {
        let desk = Desk::new(
            "apart",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid.yaml", FOLDERS_TEMPLATE.as_bytes()),
            ],
        );
        let associations = [Association {
            app: AppName::new("enshrouded.exe").unwrap(),
            label: "Enshrouded".into(),
            template: "raid.yaml".into(),
        }];
        let list = || {
            template_list_of(
                &desk.folders,
                &associations,
                OnPanel {
                    active: Some("raid.yaml"),
                    last: Some("builtin:desktop/"),
                    app: Some("Enshrouded"),
                    ..OnPanel::default()
                },
                PANEL_SIZE,
                UiLanguage::English,
            )
        };
        let before = list();
        let copy = duplicate(&desk, "raid.yaml").expect("it is copied");
        let after = list();

        let of = |list: &TemplateListDto, key: &str| -> Option<TemplateChoiceDto> {
            list.user.iter().find(|one| one.key == key).cloned()
        };
        let original = of(&after, "raid.yaml").expect("the original");
        assert_eq!(original.applications, ["Enshrouded"]);
        let applications = of(&after, &copy).expect("the copy").applications;
        assert_eq!(applications, Vec::<String>::new());
        // But for the copy, nothing is other than it was.
        let without = TemplateListDto {
            user: after
                .user
                .iter()
                .filter(|one| one.key != copy)
                .cloned()
                .collect(),
            ..after.clone()
        };
        assert_eq!(without, before);
    }

    #[test]
    fn one_that_is_not_listed_is_refused() {
        let desk = Desk::new(
            "not-listed",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/raid.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/empty/notes.txt", b"no template"),
                ("outside.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        let before = desk.files("");
        for key in [
            "gone.yaml",
            "gone/",
            "empty/",
            "raid/",
            "desktop/",
            "builtin:raid.yaml",
            "../outside.yaml",
            "",
        ] {
            assert_eq!(
                duplicate(&desk, key),
                Err(LibraryError::NotListed),
                "{key:?}"
            );
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }

    // --- The title and the game ---

    /// `mist/`, with its title in two languages and a picture; `raid.yaml`, that
    /// has it in one text; `plain.yaml`, without one; and one of Plinth.
    const MINE: &str = "# Mine.\nschema_version: \"1\"\nmetadata: { name: { en: \"Mist\", es: \"Niebla\" }, game: \"V Rising\", version: \"1\", author: dev }  # me\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: \"m\", label: \"Map\" }  # the map\nsidebar: { default_side: right, components: [] }\n";

    fn titles(test: &str) -> Desk {
        let raid = titled(KEYS_TEMPLATE, "\"Raid\"");
        let desktop = titled(KEYS_TEMPLATE, "{ en: Desktop, es: Escritorio }");
        Desk::new(
            test,
            &[
                ("builtin/desktop/template.yaml", desktop.as_bytes()),
                ("user/mist/template.yaml", MINE.as_bytes()),
                ("user/mist/mist.webp", MIST),
                ("user/raid.yaml", raid.as_bytes()),
                ("user/plain.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        )
    }

    fn rename(desk: &Desk, key: &str, title: &str, game: &str) -> Result<(), LibraryError> {
        rename_in(desk, key, title, game, UiLanguage::English)
    }

    fn rename_in(
        desk: &Desk,
        key: &str,
        title: &str,
        game: &str,
        language: UiLanguage,
    ) -> Result<(), LibraryError> {
        let all = OpenedTemplates::default();
        rename_on(&desk.folders, &all, key, Some(title), Some(game), language)
    }

    #[test]
    fn renaming_keeps_the_key_the_choice_and_the_applications() {
        let desk = titles("rename");
        let associations = [
            ("vrising.exe", "V Rising", "mist/"),
            ("a.exe", "A", "raid.yaml"),
        ]
        .map(|(program, label, template)| Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        });
        let list = |language| {
            let on_panel = OnPanel {
                active: Some("mist/"),
                last: Some("mist/"),
                app: Some("V Rising"),
                ..OnPanel::default()
            };
            template_list_of(&desk.folders, &associations, on_panel, PANEL_SIZE, language)
        };
        let before = list(UiLanguage::English);
        let files = desk.files("");

        rename(&desk, "mist/", "霧の谷 🐺", "V Rising").expect("it is renamed");

        // The same folder and the same files, but for the title in one of them.
        let mut after = desk.files("");
        let text = after.insert("user/mist/template.yaml".into(), MINE.into());
        assert_eq!(after, files);
        assert_eq!(
            String::from_utf8(text.unwrap()).unwrap(),
            MINE.replace("\"Mist\"", "\"霧の谷 🐺\"")
        );
        // And the same list, with its new label wherever it is named.
        let mut expected = before.clone();
        let named = expected.user.iter_mut().find(|one| one.key == "mist/");
        named.expect("it is listed").label = "霧の谷 🐺".into();
        expected.active.as_mut().unwrap().label = "霧の谷 🐺".into();
        assert_eq!(list(UiLanguage::English), expected);
        assert_eq!(expected.user[0].applications, ["V Rising"]);
        // Plinth starts with it, as it did.
        let startup = pick_startup_template(&desk.folders, Some("mist/"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(
            (startup.name.as_deref(), startup.refused),
            (Some("mist/"), None)
        );

        // It is what is seen in this language that changes, and nothing else.
        let title = |language| list(language).active.unwrap().label;
        assert_eq!(title(UiLanguage::Spanish), "Niebla");
        rename_in(&desk, "mist/", "Bruma", "V Rising", UiLanguage::Spanish).unwrap();
        assert_eq!(title(UiLanguage::Spanish), "Bruma");
        assert_eq!(title(UiLanguage::English), "霧の谷 🐺");
        // In one it does not have, what is seen is the English one.
        rename_in(&desk, "mist/", "Fog", "V Rising", UiLanguage::Japanese).unwrap();
        for (language, seen) in [
            (UiLanguage::Japanese, "Fog"),
            (UiLanguage::English, "Fog"),
            (UiLanguage::Spanish, "Bruma"),
        ] {
            assert_eq!(title(language), seen, "{language:?}");
        }

        // One text goes on being one, and one without a title gets it.
        for (key, name) in [("raid.yaml", "Raid 40"), ("plain.yaml", "Plain")] {
            let game = desk.folders.head(key).game;
            rename_in(&desk, key, name, &game, UiLanguage::Spanish).unwrap();
            assert_eq!(desk.folders.head(key).title, Some(Titles::One(name.into())));
            let text = desk.folders.read(key).unwrap().yaml;
            assert_eq!(said(&text), called(KEYS_TEMPLATE, name));
        }
    }

    #[test]
    fn the_game_is_changed() {
        let desk = titles("game");
        rename(&desk, "mist/", "Mist", "Enshrouded: \"co-op\"").unwrap();
        assert_eq!(
            desk.folders.read("mist/").unwrap().yaml,
            MINE.replace("\"V Rising\"", r#""Enshrouded: \"co-op\"""#)
        );
        assert_eq!(desk.folders.head("mist/").game, "Enshrouded: \"co-op\"");

        // The two at once.
        rename(&desk, "mist/", "Fog", "Palworld").unwrap();
        assert_eq!(
            desk.folders.read("mist/").unwrap().yaml,
            MINE.replace("\"V Rising\"", "\"Palworld\"")
                .replace("\"Mist\"", "\"Fog\"")
        );

        // Nothing asked for, nothing written.
        let before = desk.files("");
        rename(&desk, "mist/", "Fog", "Palworld").unwrap();
        assert_eq!(desk.files(""), before);
    }

    /// Only what was touched is given, so the rest of the file is as it was: one
    /// without a title goes on so, beside another of the same name too, and the
    /// spaces and the line breaks somebody wrote stay.
    #[test]
    fn what_is_not_given_is_not_touched() {
        let long = format!("user/{}/template.yaml", "a".repeat(60));
        let spaced =
            titled(KEYS_TEMPLATE, "\" Mist \"").replace("game: \"Desktop\"", "game: \" A \"");
        assert!(spaced.contains("\" A \""));
        let desk = Desk::new(
            "one-alone",
            &[
                ("user/plain/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/plain.yaml", KEYS_TEMPLATE.as_bytes()),
                (long.as_str(), KEYS_TEMPLATE.as_bytes()),
                ("user/spaced.yaml", spaced.as_bytes()),
                ("user/other.yaml", spaced.as_bytes()),
            ],
        );
        let all = OpenedTemplates::default();
        let give = |key: &str, title, game| {
            rename_on(&desk.folders, &all, key, title, game, UiLanguage::English)
        };
        let long = format!("{}/", "a".repeat(60));
        for key in ["plain/", "plain.yaml", long.as_str()] {
            assert_eq!(give(key, None, Some("Palworld")), Ok(()), "{key}");
            let head = desk.folders.head(key);
            assert_eq!((head.title, head.game.as_str()), (None, "Palworld"));
        }
        give("spaced.yaml", None, Some("Palworld")).unwrap();
        let head = desk.folders.head("spaced.yaml");
        assert_eq!(head.title, Some(Titles::One(" Mist ".into())));
        give("other.yaml", Some("Fog"), None).unwrap();
        assert_eq!(desk.folders.head("other.yaml").game, " A ");
    }

    /// One of Plinth that says no title is copied as its folder or its file.
    #[test]
    fn a_copy_of_a_builtin_without_a_title_goes_by_its_folder() {
        let desk = Desk::new(
            "builtin-untitled",
            &[
                ("builtin/raid/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("builtin/mist.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        for (key, title) in [
            ("builtin:raid/", "raid 2"),
            ("builtin:raid/", "raid 3"),
            ("builtin:mist.yaml", "mist 2"),
        ] {
            assert_eq!(duplicate(&desk, key), Ok(format!("{title}/")));
            let head = desk.folders.head(&format!("{title}/"));
            assert_eq!(head.title, Some(Titles::One(title.into())));
        }
    }

    #[test]
    fn a_builtin_is_not_renamed() {
        let desk = titles("rename-builtin");
        let before = desk.files("");
        for (title, game) in [("Mine", "Desktop"), ("Desktop", "Mine")] {
            assert_eq!(
                rename(&desk, "builtin:desktop/", title, game),
                Err(LibraryError::Builtin)
            );
        }
        for key in ["gone.yaml", "gone/", "mist", "../outside.yaml", ""] {
            assert_eq!(
                rename(&desk, key, "Mine", "Desktop"),
                Err(LibraryError::NotListed),
                "{key:?}"
            );
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }

    #[test]
    fn two_of_mine_cannot_share_a_title() {
        let desk = titles("rename-taken");
        let before = desk.files("");
        for title in ["Raid", "rAID"] {
            match rename(&desk, "mist/", title, "Palworld") {
                Err(LibraryError::TitleTaken(taken)) => {
                    assert!(taken.eq_ignore_ascii_case("raid"), "{taken}");
                }
                other => panic!("{title}: {other:?}"),
            }
        }
        // What cannot be a title is none's.
        for (title, problem) in [
            (String::new(), TitleProblem::Empty),
            ("  ".into(), TitleProblem::Empty),
            ("霧".repeat(41), TitleProblem::TooLong),
            ("Mist\nRaid".into(), TitleProblem::LineBreak),
        ] {
            assert_eq!(
                rename(&desk, "mist/", &title, "Palworld"),
                Err(LibraryError::BadTitle(problem)),
                "{title:?}"
            );
        }
        assert_eq!(
            desk.files(""),
            before,
            "nothing is written, the game either"
        );

        // Its own, with other capitals; one of Plinth's; and one that others had.
        let longest = "霧".repeat(40);
        for title in ["MIST", "Desktop", longest.as_str(), "Mist"] {
            assert_eq!(rename(&desk, "mist/", title, "V Rising"), Ok(()), "{title}");
        }
        rename(&desk, "raid.yaml", "Fog", "Desktop").unwrap();
        assert_eq!(rename(&desk, "mist/", "Raid", "V Rising"), Ok(()));
    }

    /// Written by hand, two of them share it: whoever writes it again is told.
    #[test]
    fn a_title_two_of_mine_have_is_taken() {
        let mist = titled(KEYS_TEMPLATE, "\"Mist\"");
        let desk = Desk::new(
            "rename-shared",
            &[
                ("user/one.yaml", mist.as_bytes()),
                ("user/two.yaml", mist.as_bytes()),
            ],
        );
        let game = desk.folders.head("two.yaml").game;
        assert_eq!(
            rename(&desk, "two.yaml", "Mist", &game),
            Err(LibraryError::TitleTaken("Mist".into()))
        );
        // The title another has in a language that is not the one of now, too.
        let desk = titles("rename-other-language");
        assert_eq!(
            rename(&desk, "raid.yaml", "niebla", "Desktop"),
            Err(LibraryError::TitleTaken("Niebla".into()))
        );
    }

    /// It would be another in more than one place of its file.
    const ALIASED: &str = "schema_version: \"1\"\nmetadata: { name: Mist, game: &game \"V Rising\", version: \"1\", author: *game }\npages: [{ id: main, components: [{ id: map, position: { row: 0, col: 0 }, keys: \"m\", label: \"Map\" }] }]\nsidebar: { default_side: right, components: [] }\n";

    #[test]
    fn one_with_aliases_says_why() {
        let desk = Desk::new("rename-aliases", &[("user/mist.yaml", ALIASED.as_bytes())]);
        let loads = check_template(&desk.folders.read("mist.yaml").unwrap(), PANEL_SIZE);
        assert_eq!(loads, Ok(()), "it can be on the panel");
        for (title, game) in [("Fog", "V Rising"), ("Mist", "Palworld")] {
            let refused = rename(&desk, "mist.yaml", title, game);
            assert_eq!(refused, Err(LibraryError::Edit(EditError::Shortcuts)));
        }
        assert_eq!(desk.folders.read("mist.yaml").unwrap().yaml, ALIASED);
    }

    #[test]
    fn one_with_aliases_is_not_duplicated() {
        let desk = Desk::new(
            "duplicate-aliases",
            &[
                ("user/mist.yaml", ALIASED.as_bytes()),
                ("user/words.yaml", b"pages: ["),
            ],
        );
        let before = desk.files("");
        assert_eq!(
            duplicate(&desk, "mist.yaml"),
            Err(LibraryError::Edit(EditError::Shortcuts))
        );
        assert!(duplicate(&desk, "words.yaml").is_err());
        assert_eq!(desk.files(""), before, "no copy without its title");
    }

    #[test]
    fn a_copy_has_its_title_in_every_language() {
        let desk = titles("copy-languages");
        let spanish = UiLanguage::Spanish;
        for (key, copy) in [
            ("builtin:desktop/", "Escritorio 2"),
            ("builtin:desktop/", "Escritorio 3"),
            ("mist/", "Niebla 2"),
            // Of a copy, another number.
            ("raid.yaml", "Raid 2"),
        ] {
            let made = duplicate_on(&desk.folders, key, spanish).expect("it is copied");
            assert_eq!(made, format!("{copy}/"));
            assert_eq!(
                desk.folders.head(&made).title,
                Some(Titles::One(copy.into()))
            );
            for language in UiLanguage::ALL {
                assert_eq!(desk.folders.title_of(Some(&made), language), copy);
            }
        }
        // Those they were made of go on as they were.
        assert_eq!(desk.folders.read("mist/").unwrap().yaml, MINE);
        let title = desk
            .folders
            .title_of(Some("builtin:desktop/"), UiLanguage::English);
        assert_eq!(title, "Desktop");
    }

    /// The one Plinth opens with is called the same in every language, and so is its copy.
    #[test]
    fn the_copy_of_night_shift_is_night_shift_2_in_every_language() {
        let bundled =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop/template.yaml");
        let yaml = std::fs::read(bundled).unwrap();
        for language in UiLanguage::ALL {
            let desk = Desk::new(
                &format!("night-shift-{}", language.tag()),
                &[("builtin/desktop/template.yaml", yaml.as_slice())],
            );
            let made = duplicate_on(&desk.folders, "builtin:desktop/", language);
            assert_eq!(made.as_deref(), Ok("Night Shift 2/"), "{language:?}");
        }
    }

    // --- A new one ---

    /// `create_on`, in English. What it is given is what the window sends: the
    /// title and the game without spaces at their ends, and a game nobody wrote
    /// as an empty one. `ui/e2e/library.e2e.ts` and the stories of
    /// `NewTemplateDialog` check that these same are what it sends.
    fn create(
        desk: &Desk,
        title: &str,
        game: &str,
        from: Option<&str>,
    ) -> Result<(String, String), LibraryError> {
        create_on(&desk.folders, title, game, from, UiLanguage::English)
    }

    /// The key and the title of one whose folder is called as it is.
    fn made(title: &str) -> Result<(String, String), LibraryError> {
        Ok((format!("{title}/"), title.to_string()))
    }

    #[test]
    fn from_another_brings_everything_but_the_title() {
        let desk = titles("create-from");
        let before = desk.files("");

        // One of Plinth, with the game as the window opens: empty, so it is its own.
        let from = Some("builtin:desktop/");
        assert_eq!(create(&desk, "Night Shift", "", from), made("Night Shift"));
        let yaml = desk.folders.read("Night Shift/").unwrap().yaml;
        assert_eq!(said(&yaml), called(KEYS_TEMPLATE, "Night Shift"));
        assert_eq!(desk.folders.head("Night Shift/").game, "Desktop");

        // One of mine, with its pictures, its comments and another game.
        let from = Some("mist/");
        assert_eq!(
            create(&desk, "霧の谷", "Palworld", from).unwrap().1,
            "霧の谷"
        );
        let keys = desk.folders.user.list().unwrap();
        let key = keys
            .iter()
            .find(|key| desk.folders.head(key).game == "Palworld");
        let key = key.expect("it is listed").clone();
        let title = desk.folders.head(&key).title;
        assert_eq!(
            title,
            Some(Titles::One("霧の谷".into())),
            "in every language"
        );
        let mut files = desk.files(&format!("user/{key}"));
        assert_eq!(files.remove("mist.webp").as_deref(), Some(MIST));
        let yaml = String::from_utf8(files.remove("template.yaml").unwrap()).unwrap();
        assert_eq!(files, BTreeMap::new());
        let mut expected = called(MINE, "霧の谷");
        expected["metadata"]["game"] = "Palworld".into();
        assert_eq!(said(&yaml), expected);
        for comment in ["# Mine.", "# me", "# the map"] {
            assert!(yaml.contains(comment), "{comment}\n{yaml}");
        }

        // The same game written again, and one from a file alone.
        let (key, _) = create(&desk, "Fog", "V Rising", from).unwrap();
        assert_eq!(desk.folders.head(&key).game, "V Rising");
        let from = Some("plain.yaml");
        assert_eq!(create(&desk, "Plain Two", "", from), made("Plain Two"));

        // Those they were made of go on as they were.
        let mut after = desk.files("");
        after.retain(|path, _| before.contains_key(path));
        assert_eq!(after, before);
    }

    #[test]
    fn one_that_cannot_be_made_from_another_leaves_nothing() {
        let desk = Desk::new(
            "create-refused",
            &[
                ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                ("user/aliased.yaml", ALIASED.as_bytes()),
                ("outside.yaml", KEYS_TEMPLATE.as_bytes()),
            ],
        );
        let before = desk.files("");
        for (from, error) in [
            ("aliased.yaml", LibraryError::Edit(EditError::Shortcuts)),
            ("gone.yaml", LibraryError::NotListed),
            ("desktop/", LibraryError::NotListed),
            ("../outside.yaml", LibraryError::NotListed),
            ("", LibraryError::NotListed),
        ] {
            for game in ["", "Palworld"] {
                assert_eq!(
                    create(&desk, "Fog", game, Some(from)),
                    Err(error.clone()),
                    "{from:?}"
                );
            }
        }
        assert_eq!(desk.files(""), before, "nothing is written");
    }

    #[test]
    fn a_title_that_is_there_gets_a_number() {
        for from in [None, Some("raid.yaml"), Some("builtin:desktop/")] {
            let desk = titles("create-number");
            let create = |title: &str| create(&desk, title, "", from);
            // One that is free has none.
            assert_eq!(create("Night Shift"), made("Night Shift"), "{from:?}");
            assert_eq!(create("Night Shift"), made("Night Shift 2"), "{from:?}");
            assert_eq!(create("Night Shift"), made("Night Shift 3"), "{from:?}");
            // Whatever its capitals and, if they came, the spaces around it.
            assert_eq!(create("rAID"), made("rAID 2"), "{from:?}");
            assert_eq!(create("  Raid  "), made("Raid 3"), "{from:?}");
            // Those of Plinth count, and each one in every language.
            assert_eq!(create("Escritorio"), made("Escritorio 2"), "{from:?}");
            assert_eq!(create("Niebla"), made("Niebla 2"), "{from:?}");
            for key in ["Night Shift 2/", "rAID 2/", "Escritorio 2/"] {
                let title = key.trim_end_matches('/').to_string();
                assert_eq!(desk.folders.head(key).title, Some(Titles::One(title)));
            }
        }
    }

    /// The window stops at the same length: `TitleTooLong` of `NewTemplateDialog`.
    #[test]
    fn a_new_one_has_from_one_to_forty_letters() {
        for from in [None, Some("mist/")] {
            let desk = titles("create-long");
            let before = desk.files("");
            for (title, problem) in [
                (String::new(), TitleProblem::Empty),
                ("  ".into(), TitleProblem::Empty),
                ("🐺".repeat(41), TitleProblem::TooLong),
                ("Mist\nRaid".into(), TitleProblem::LineBreak),
            ] {
                assert_eq!(
                    create(&desk, &title, "", from),
                    Err(LibraryError::BadTitle(problem)),
                    "{title:?}"
                );
            }
            assert_eq!(desk.files(""), before, "nothing is written");

            let longest = "🐺".repeat(40);
            for title in ["a", longest.as_str()] {
                let (key, called) = create(&desk, title, "", from).unwrap();
                assert_eq!(called, title);
                assert_eq!(
                    desk.folders.title_of(Some(&key), UiLanguage::English),
                    title
                );
            }
            // With its number it is no longer than any other.
            let (_, second) = create(&desk, &longest, "", from).unwrap();
            assert_eq!(second, format!("{} 2", "🐺".repeat(38)));
        }
    }

    #[test]
    fn the_spaces_around_a_new_title_do_not_count() {
        let desk = titles("create-spaces");
        let longest = "a".repeat(40);
        let made = create(&desk, &format!("  {longest} "), "", None);
        assert_eq!(made.unwrap().1, longest);
    }

    /// The buttons at the side of `desktop` are the ones of a blank one, which has none of its pictures:
    /// they are files of its folder.
    #[test]
    fn a_blank_one_is_in_the_language_of_plinth() {
        let bundled =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop/template.yaml");
        let desktop = said(&std::fs::read_to_string(bundled).unwrap());
        let desk = Desk::new("create-blank", &[]);
        for language in UiLanguage::ALL {
            let tag = language.language().to_string();
            let mut sidebar = desktop["sidebar"].clone();
            for button in sidebar["components"].as_array_mut().unwrap() {
                button["label"] = button["label"][&tag].take();
                assert!(button["label"].is_string(), "{tag}: {button}");
                for look in ["image", "style", "show", "hide_label"] {
                    button.as_object_mut().unwrap().remove(look);
                }
            }
            let created = create_on(&desk.folders, &format!("Mist {tag}"), "", None, language);
            let (key, title) = created.unwrap();
            assert_eq!(title, format!("Mist {tag}"));
            let package = desk.folders.read(&key).unwrap();
            assert_eq!(check_template(&package, PANEL_SIZE), Ok(()), "{tag}");
            let mut blank = said(&package.yaml);
            for button in blank["sidebar"]["components"].as_array_mut().unwrap() {
                for look in ["icon", "hide_label"] {
                    button.as_object_mut().unwrap().remove(look);
                }
            }
            assert_eq!(blank["sidebar"], sidebar, "{tag}");
            let shown = &blank["pages"][0]["components"][0]["show"]["source"];
            assert_eq!(shown, "clock", "{tag}");
            assert_eq!(blank["metadata"]["game"], "", "{tag}");
            assert_eq!(blank["metadata"]["name"], title, "{tag}");
            // Its page is called as the start of a site, and never left without a name.
            let home = [
                "Home",
                "Inicio",
                "Início",
                "Accueil",
                "Startseite",
                "Start",
                "Главная",
                "主页",
                "ホーム",
                "홈",
            ];
            let at = UiLanguage::ALL.iter().position(|one| *one == language);
            assert_eq!(blank["pages"][0]["name"], home[at.unwrap()], "{tag}");
        }
        // And for the game that was written.
        let (key, _) = create(&desk, "Fog", "Palworld", None).unwrap();
        assert_eq!(desk.folders.head(&key).game, "Palworld");
    }

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// The template of the user that is on the panel of these tests.
    const SHOWN: &str = "shown.yaml";

    /// One that is on a panel of `size`, chosen by the user, and `ten.yaml`,
    /// which only fits one as wide as the window.
    fn with_panel(test: &str, size: PanelSize) -> (Desk, TestPanel) {
        let desk = Desk::new(
            test,
            &[
                ("user/shown.yaml", FOLDERS_TEMPLATE.as_bytes()),
                ("user/ten.yaml", ten_columns_template().as_bytes()),
            ],
        );
        let package = desk.folders.read(SHOWN).unwrap();
        let mut panel = Panel::new(
            &package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            size,
        )
        .expect("it loads");
        panel.switch_template(SHOWN, &package).expect("it loads");
        (desk, panel)
    }

    /// Makes one from `from` and picks it, in two turns as the command does,
    /// and gives what the window gets.
    fn create_and_pick(
        desk: &Desk,
        follow: &mut AppFollow,
        panel: &mut TestPanel,
        from: Option<&str>,
    ) -> CreatedDto {
        let (key, title) = create(desk, "Night Shift", "", from).expect("it is made");
        let picked = pick_template(&desk.folders, follow, panel, &key);
        CreatedDto::of(key, title, picked, UiLanguage::English)
    }

    /// What the window gets for one that is there: `ui/e2e/fakeBackend.ts` answers with the same.
    fn answer(title: &str, put: &str) -> Value {
        serde_json::json!({ "key": format!("{title}/"), "title": title, "put": put, "why": null })
    }

    /// The panel still has the one it had, which is the one the user chose.
    fn assert_same(panel: &TestPanel, generation: u64) {
        assert_eq!(panel.template_name(), Some(SHOWN));
        assert_eq!(panel.render().generation, generation);
        let saved = panel.config().load().unwrap().last_template;
        assert_eq!(saved.as_deref(), Some(SHOWN));
    }

    #[test]
    fn with_the_panel_locked_it_is_made_and_not_put() {
        let (desk, mut panel) = with_panel("create-locked", PANEL_SIZE);
        let mut follow = AppFollow::new(Vec::new());
        let lock = |panel: &mut TestPanel| {
            let seen = panel.render().view.key;
            panel.press("lock", &seen, false, Gesture::Tap).unwrap();
        };
        lock(&mut panel);
        assert!(panel.is_locked());
        let generation = panel.render().generation;

        let created = create_and_pick(&desk, &mut follow, &mut panel, None);
        let sent = serde_json::to_value(&created).unwrap();
        assert_eq!(sent, answer("Night Shift", "locked"));
        assert!(is_listed(&desk.folders, "Night Shift/"));
        assert_same(&panel, generation);
        assert!(panel.is_locked());
        assert_eq!(follow.question(), None);

        // Unlocked, the next one is put.
        lock(&mut panel);
        let created = create_and_pick(&desk, &mut follow, &mut panel, None);
        let sent = serde_json::to_value(&created).unwrap();
        assert_eq!(sent, answer("Night Shift 2", "put"));
        assert_eq!(panel.template_name(), Some("Night Shift 2/"));
        let saved = panel.config().load().unwrap().last_template;
        assert_eq!(saved.as_deref(), Some("Night Shift 2/"));
    }

    #[test]
    fn with_an_application_it_is_made_and_asked() {
        let (desk, mut panel) = with_panel("create-asked", PANEL_SIZE);
        let name = AppName::new("game.exe").unwrap();
        let mut follow = AppFollow::new(vec![Association {
            app: name.clone(),
            label: "The game".into(),
            template: SHOWN.into(),
        }]);
        let run = Run { pid: 7, started: 1 };
        let (front, start) = (Front::App(FrontApp { name, run }), Instant::now());
        assert!(!follow.see(front.clone(), true, start));
        assert!(follow.see(front, true, start + STEADY));
        let generation = panel.render().generation;

        for title in ["Night Shift", "Night Shift 2"] {
            let created = create_and_pick(&desk, &mut follow, &mut panel, None);
            let sent = serde_json::to_value(&created).unwrap();
            assert_eq!(sent, answer(title, "asked"));
            let key = format!("{title}/");
            assert!(is_listed(&desk.folders, &key));
            // It asks about the last one, and changes nothing meanwhile.
            assert_eq!(follow.question().map(|q| &q.asked), Some(&key));
            assert_same(&panel, generation);
        }
    }

    /// With the panel off this computer nobody would see the question, so the new
    /// one is put at once; the application gets its own when the panel is back.
    #[test]
    fn with_the_panel_off_it_is_made_and_put_without_asking() {
        let (desk, mut panel) = with_panel("create-off", PANEL_SIZE);
        let name = AppName::new("game.exe").unwrap();
        let mut follow = AppFollow::new(vec![Association {
            app: name.clone(),
            label: "The game".into(),
            template: SHOWN.into(),
        }]);
        let run = Run { pid: 7, started: 1 };
        let (front, start) = (Front::App(FrontApp { name, run }), Instant::now());
        follow.see(front.clone(), true, start);
        assert!(follow.see(front, true, start + STEADY));
        panel.set_on_screen(false);

        let created = create_and_pick(&desk, &mut follow, &mut panel, None);

        let sent = serde_json::to_value(&created).unwrap();
        assert_eq!(sent, answer("Night Shift", "put"));
        assert_eq!(follow.question(), None);
        assert_eq!(panel.template_name(), Some("Night Shift/"));
        let saved = panel.config().load().unwrap();
        assert_eq!(saved.last_template.as_deref(), Some("Night Shift/"));
        assert!(!saved.panel_on_screen, "it is still off");
        assert!(!settle_panel(&desk.folders, &mut follow, &mut panel));

        panel.set_on_screen(true);
        assert!(settle_panel(&desk.folders, &mut follow, &mut panel));
        assert_eq!(panel.template_name(), Some(SHOWN));
        assert_eq!(panel.last_template(), Some("Night Shift/"));
        assert_eq!(follow.question(), None);
    }

    #[test]
    fn one_that_does_not_fit_is_made_and_says_why() {
        for (width, fits) in [(PANEL_SIZE.width, true), (853, false)] {
            let size = PanelSize {
                width,
                ..PANEL_SIZE
            };
            let (desk, mut panel) = with_panel("create-wide", size);
            let mut follow = AppFollow::new(Vec::new());
            let generation = panel.render().generation;
            let created = create_and_pick(&desk, &mut follow, &mut panel, Some("ten.yaml"));
            assert!(is_listed(&desk.folders, "Night Shift/"), "{width}");
            if fits {
                assert_eq!((created.put, created.why), (Put::Put, None));
                continue;
            }
            assert_eq!(created.put, Put::Refused);
            let why = created.why.expect("it says why").message;
            let expected = "`Night Shift` does not fit this display: ";
            assert!(why.starts_with(expected), "{why}");
            assert_same(&panel, generation);
        }
    }

    /// Whoever writes the file while it is being renamed keeps what they wrote: it is
    /// looked at again with the new text ready to take its place, which is when it is
    /// written here.
    #[test]
    fn renaming_does_not_go_over_what_was_written_meanwhile() {
        let theirs = format!("{MINE}# theirs\n");
        for (test, key, file) in [
            ("rename-race", "mist.yaml", "user/mist.yaml"),
            ("rename-race-folder", "mist/", "user/mist/template.yaml"),
        ] {
            let mut desk = Desk::new(test, &[(file, MINE.as_bytes())]);
            let (path, written) = (desk.root.join(file), theirs.clone());
            let looks = Arc::new(Mutex::new(0));
            let looked = Arc::clone(&looks);
            desk.folders.user.before_last_look(move || {
                *looked.lock().unwrap() += 1;
                std::fs::write(&path, &written).unwrap();
            });

            let renamed = rename(&desk, key, "Fog", "V Rising");

            let changed = Err(LibraryError::Edit(EditError::Changed));
            assert_eq!(renamed, changed, "{key}");
            // And nothing else is written, nor left beside it.
            let left = BTreeMap::from([(file.to_string(), theirs.clone().into_bytes())]);
            assert_eq!(desk.files(""), left, "{key}");
            assert_eq!(*looks.lock().unwrap(), 1, "{key}");
        }
    }

    // --- One that is deleted ---

    /// What came of deleting one: where it went and, if their list could not be
    /// kept, the applications that go on with it.
    type Deleted = Result<(Binned, Option<(Vec<String>, StoreError)>), LibraryError>;

    /// The window the bin asks over.
    const OWNER: Option<isize> = Some(1234);

    /// A bin that answers `answer` once `during` has been done.
    struct FakeBin<'a> {
        to: PathBuf,
        answer: Result<Binned, BinError>,
        during: Box<dyn Fn() + Send + Sync + 'a>,
        asked: Mutex<Vec<(PathBuf, Option<isize>)>>,
    }

    impl Bin for FakeBin<'_> {
        fn put(&self, path: &Path, owner: Option<isize>) -> Result<Binned, BinError> {
            self.asked.lock().unwrap().push((path.into(), owner));
            (self.during)();
            if self.answer == Ok(Binned::Done) {
                std::fs::create_dir_all(&self.to).unwrap();
                let name = path.file_name().expect("it has a name");
                std::fs::rename(path, self.to.join(name)).unwrap();
            }
            self.answer.clone()
        }
    }

    /// An `ApplicationsStore` with these, that cannot be read or cannot be written.
    struct Stuck {
        all: Vec<Association>,
        reads: bool,
    }

    impl Stuck {
        fn why(&self) -> StoreError {
            let detail = "the disk is full".to_string();
            StoreError {
                file: "applications.json",
                problem: match self.reads {
                    true => StoreProblem::NotWritten(detail),
                    false => StoreProblem::Unreadable(detail),
                },
            }
        }
    }

    impl ApplicationsStore for Stuck {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            match self.reads {
                true => Ok(self.all.clone()),
                false => Err(self.why()),
            }
        }

        fn save(&self, _all: &[Association]) -> Result<(), StoreError> {
            Err(self.why())
        }
    }

    fn association(program: &str, label: &str, template: &str) -> Association {
        Association {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            template: template.into(),
        }
    }

    /// Whether the turn is free, or is in less than `wait`.
    fn is_turn_free(wait: Duration) -> bool {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || in_turn(|| tell.send(())));
        told.recv_timeout(wait).is_ok()
    }

    /// Plinth with nothing but its panel, its applications and these templates:
    /// `raid/`, with pictures; `mist/` and `fog.yaml`, all of three pages and with
    /// a lock; `builtin:raid/`, called as mine; and `builtin:desktop/`.
    struct Yard {
        desk: Desk,
        panel: Mutex<TestPanel>,
        follow: Mutex<AppFollow>,
        store: Box<dyn ApplicationsStore>,
        now: Mutex<Instant>,
    }

    /// All that a template that is not deleted leaves as it was.
    #[derive(Debug, PartialEq)]
    struct Snapshot {
        files: BTreeMap<String, Vec<u8>>,
        on_panel: (Option<String>, u64, String, bool),
        chosen: (Option<String>, Option<String>, usize),
        associations: (Vec<Association>, Option<Vec<Association>>),
        follow: (Option<String>, Option<Question>),
    }

    impl Yard {
        /// With `chosen` picked by the user, and on the panel.
        fn new(test: &str, chosen: &str, associations: &[Association]) -> Self {
            let store = InMemoryApplications::new(associations.to_vec());
            Self::with_store(test, chosen, associations, Box::new(store))
        }

        fn with_store(
            test: &str,
            chosen: &str,
            associations: &[Association],
            store: Box<dyn ApplicationsStore>,
        ) -> Self {
            let desk = Desk::new(
                &format!("delete-{test}"),
                &[
                    ("builtin/desktop/template.yaml", KEYS_TEMPLATE.as_bytes()),
                    ("builtin/raid/template.yaml", KEYS_TEMPLATE.as_bytes()),
                    ("user/raid/template.yaml", FOLDERS_TEMPLATE.as_bytes()),
                    ("user/raid/mist.webp", MIST),
                    ("user/raid/images/wolf.png", WOLF),
                    ("user/mist/template.yaml", FOLDERS_TEMPLATE.as_bytes()),
                    ("user/fog.yaml", FOLDERS_TEMPLATE.as_bytes()),
                ],
            );
            let package = desk.folders.read(chosen).unwrap();
            let mut panel = Panel::new(
                &package,
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::default(),
                PANEL_SIZE,
            )
            .expect("it loads");
            panel.switch_template(chosen, &package).expect("it loads");
            Self {
                desk,
                panel: Mutex::new(panel),
                follow: Mutex::new(AppFollow::new(associations.to_vec())),
                store,
                now: Mutex::new(Instant::now()),
            }
        }

        /// `program` rules, or the desktop: whether the panel changed.
        fn go_to(&self, program: Option<&str>) -> bool {
            let front = program.map_or(Front::Desktop, |program| {
                Front::App(FrontApp {
                    name: AppName::new(program).unwrap(),
                    // One of its own for each.
                    run: Run {
                        pid: program.bytes().map(u32::from).sum(),
                        started: 7,
                    },
                })
            });
            let mut now = self.now.lock().unwrap();
            let mut follow = self.follow.lock().unwrap();
            follow.see(front.clone(), true, *now + STEADY);
            *now += STEADY * 2;
            assert!(follow.see(front, true, *now), "{program:?} rules");
            let mut panel = self.panel.lock().unwrap();
            settle_panel(&self.desk.folders, &mut follow, &mut panel)
        }

        /// The user picks `key` in the application in use, and says yes.
        fn put_by_hand(&self, key: &str) {
            let mut follow = self.follow.lock().unwrap();
            let mut panel = self.panel.lock().unwrap();
            let picked = pick_template(&self.desk.folders, &mut follow, &mut panel, key);
            assert_eq!(picked, Ok(Picked::Asked), "{key}");
            let id = follow.question().expect("it asks").id;
            assert!(answer_on(&mut follow, &mut panel, id, true));
            assert!(settle_panel(&self.desk.folders, &mut follow, &mut panel));
        }

        fn tap(&self, id: &str) {
            let mut panel = self.panel.lock().unwrap();
            let seen = panel.render().view.key;
            panel.press(id, &seen, false, Gesture::Tap).unwrap();
        }

        /// A bin that answers `answer`.
        fn bin(&self, answer: Result<Binned, BinError>) -> FakeBin<'static> {
            self.bin_and(answer, || {})
        }

        /// The same, once `during` is done.
        fn bin_and<'a>(
            &self,
            answer: Result<Binned, BinError>,
            during: impl Fn() + Send + Sync + 'a,
        ) -> FakeBin<'a> {
            FakeBin {
                to: self.desk.root.join("bin"),
                answer,
                during: Box::new(during),
                asked: Mutex::default(),
            }
        }

        /// Deletes `key` as the window asks for it: what comes of it, and whether
        /// the panel was put up to date, as the program does.
        fn delete_with(&self, bin: &dyn Bin, key: &str, for_good: bool) -> (Deleted, bool) {
            let places = Places {
                folders: &self.desk.folders,
                store: self.store.as_ref(),
                follow: &self.follow,
                panel: &self.panel,
                panels: &Panels::default(),
                kept: &no_devices(),
                language: UiLanguage::English,
            };
            let followed = Cell::new(false);
            let follow_now = || {
                followed.set(true);
                assert!(!is_turn_free(Duration::from_millis(100)), "it is in turn");
                // It takes them itself: held, it would wait for ever.
                let mut follow = self.follow.try_lock().expect("nobody has it");
                let mut panel = self.panel.try_lock().expect("nobody has it");
                let display = MonitorInfo {
                    id: Some(r"\\.\DISPLAY1".into()),
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    scale: 1.0,
                    primary: true,
                };
                follow_panel(&self.desk.folders, &mut follow, &mut panel, &[display]).unwrap();
            };
            let deleted = delete_in_turns(&places, (bin, OWNER), key, for_good, follow_now);
            (deleted, followed.get())
        }

        /// Deletes `key`, which goes to the bin and leaves nothing to tell: whether
        /// the panel was put up to date.
        fn delete(&self, key: &str) -> bool {
            let bin = self.bin(Ok(Binned::Done));
            let (deleted, followed) = self.delete_with(&bin, key, false);
            assert_eq!(deleted, Ok((Binned::Done, None)), "{key}");
            assert!(!is_listed(&self.desk.folders, key), "{key}");
            let path = self.desk.root.join("user").join(key.trim_end_matches('/'));
            assert_eq!(*bin.asked.lock().unwrap(), [(path, OWNER)]);
            followed
        }

        fn shown(&self) -> Option<String> {
            let panel = self.panel.lock().unwrap();
            panel.template_name().map(str::to_string)
        }

        /// What the user chose, as it is saved.
        fn chosen(&self) -> Option<String> {
            let panel = self.panel.lock().unwrap();
            let saved = panel.config().load().unwrap().last_template;
            assert_eq!(panel.last_template(), saved.as_deref());
            saved
        }

        /// What the panel would open with the next time, and what it would say.
        fn at_startup(&self) -> (Option<String>, Option<TemplateRefusal>) {
            let last = self.chosen();
            let startup = pick_startup_template(&self.desk.folders, last.as_deref(), |package| {
                check_template(package, PANEL_SIZE)
            });
            (startup.name, startup.refused)
        }

        fn snapshot(&self) -> Snapshot {
            let (panel, follow) = (self.panel.lock().unwrap(), self.follow.lock().unwrap());
            let view = panel.render();
            Snapshot {
                files: self.desk.files(""),
                on_panel: (
                    panel.template_name().map(str::to_string),
                    view.generation,
                    view.view.key,
                    panel.is_locked(),
                ),
                chosen: (
                    panel.last_template().map(str::to_string),
                    panel.config().load().unwrap().last_template,
                    panel.config().saves(),
                ),
                associations: (follow.associations().to_vec(), self.store.load().ok()),
                follow: (
                    follow.wanted().map(str::to_string),
                    follow.question().cloned(),
                ),
            }
        }
    }

    const GAME: &str = "game.exe";
    const DESKTOP: &str = "builtin:desktop/";

    /// The game has `mist/`, and the chat `raid/`.
    fn game_and_chat() -> [Association; 2] {
        [
            association(GAME, "The game", "mist/"),
            association("chat.exe", "The chat", "raid/"),
        ]
    }

    /// Those of the user in each place one can be: the choice, which is on the
    /// panel; the one of the application in use, there too; the choice behind it;
    /// one put there by hand; one the panel asks about; and one that is nowhere.
    fn each_place(test: &str, check: impl Fn(&Yard, &str)) {
        let at = |name: &str| Yard::new(&format!("{test}-{name}"), "raid/", &game_and_chat());
        check(&at("choice"), "raid/");
        check(&at("nowhere"), "fog.yaml");
        for (name, key) in [("in-use", "mist/"), ("behind", "raid/")] {
            let yard = at(name);
            assert!(yard.go_to(Some(GAME)));
            check(&yard, key);
        }
        let yard = at("by-hand");
        yard.go_to(Some(GAME));
        yard.put_by_hand("fog.yaml");
        check(&yard, "fog.yaml");
        let yard = at("asked");
        yard.go_to(Some(GAME));
        {
            let (mut follow, mut panel) = (yard.follow.lock().unwrap(), yard.panel.lock().unwrap());
            pick_template(&yard.desk.folders, &mut follow, &mut panel, "fog.yaml").unwrap();
            assert!(follow.question().is_some());
        }
        check(&yard, "fog.yaml");
    }

    /// The bin answers `answer`: it is said as `expected`, and nothing changes.
    fn assert_nothing_changes(test: &str, answer: &Result<Binned, BinError>, expected: &Deleted) {
        each_place(test, |yard, key| {
            let before = yard.snapshot();
            let bin = yard.bin(answer.clone());
            let (deleted, followed) = yard.delete_with(&bin, key, false);
            assert_eq!(deleted, *expected, "{key}");
            assert_eq!(bin.asked.lock().unwrap().len(), 1, "it is asked once");
            assert!(!followed, "{key}");
            assert_eq!(yard.snapshot(), before, "{key}");
        });
    }

    #[test]
    fn a_failed_bin_changes_nothing() {
        let why = BinError("The process cannot access the file. (0x80070020)".into());
        let expected = Err(LibraryError::Bin(why.clone()));
        assert_nothing_changes("failed", &Err(why), &expected);
    }

    /// A bin that says that it took it, and did not.
    struct SaysSo;

    impl Bin for SaysSo {
        fn put(&self, _: &Path, _: Option<isize>) -> Result<Binned, BinError> {
            Ok(Binned::Done)
        }
    }

    /// What is still there is not deleted, whatever the bin says: nothing of it is
    /// forgotten, and it is told as what could not be.
    #[test]
    fn one_that_is_still_there_is_not_forgotten() {
        each_place("says-so", |yard, key| {
            let before = yard.snapshot();
            let (deleted, followed) = yard.delete_with(&SaysSo, key, false);
            assert!(
                matches!(deleted, Err(LibraryError::Bin(_))),
                "{key}: {deleted:?}"
            );
            assert!(!followed, "{key}");
            assert_eq!(yard.snapshot(), before, "{key}");
        });
    }

    /// The template of the game goes while the panel has another one the user put
    /// there by hand: with nothing of its own the game has that of the user, as when
    /// it is taken from the applications, and at once.
    #[test]
    fn deleting_the_one_of_the_game_takes_the_one_put_by_hand_too() {
        for for_good in [false, true] {
            let yard = Yard::new("by-hand-alone", "raid/", &game_and_chat());
            yard.go_to(Some(GAME));
            yard.put_by_hand("fog.yaml");
            assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));

            let bin = yard.bin(Ok(Binned::Done));
            let (deleted, _) = yard.delete_with(&bin, "mist/", for_good);

            assert_eq!(deleted, Ok((Binned::Done, None)));
            assert_eq!(yard.shown().as_deref(), Some("raid/"), "{for_good}");
            assert_eq!(yard.chosen().as_deref(), Some("raid/"));
            assert!(!yard.panel.lock().unwrap().is_for_app());
            // There is nothing left to put when it is looked at again.
            assert!(!yard.go_to(None) && !yard.go_to(Some(GAME)));
            assert_eq!(yard.shown().as_deref(), Some("raid/"));
        }
        // One that is locked keeps what it has until it is not.
        let yard = Yard::new("by-hand-locked", "raid/", &game_and_chat());
        yard.go_to(Some(GAME));
        yard.put_by_hand("fog.yaml");
        yard.tap("lock");
        let bin = yard.bin(Ok(Binned::Done));
        let (deleted, _) = yard.delete_with(&bin, "mist/", false);
        assert_eq!(deleted, Ok((Binned::Done, None)));
        assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));
        assert!(yard.panel.lock().unwrap().is_locked());
    }

    /// The settings can be closed while Windows asks: what went wrong is told on the
    /// panel then, and what went well needs no telling.
    #[test]
    fn what_fails_once_the_settings_are_closed_is_told_on_the_panel() {
        let reason = || UiLanguage::English.reason(&Failure::Technical("The disk is full."));
        let still = || StillDto {
            applications: vec!["The game".into()],
            reason: reason(),
        };
        let done = |still| Ok(DeletedDto::Done { still });
        for (what, deleted, told) in [
            ("it failed", Err(reason()), true),
            ("some go on with it", done(Some(still())), true),
            ("it is gone", done(None), false),
            ("the user said no", Ok(DeletedDto::Kept), false),
        ] {
            assert_eq!(untold(&deleted, true), None, "{what}: the settings say it");
            let said = untold(&deleted, false).map(|reason| reason.message);
            assert_eq!(said.is_some(), told, "{what}: {said:?}");
            assert!(said.is_none_or(|said| said.contains("The disk is full.")));
        }
    }

    /// It is told as what fails in the tray is, so with the panel off this computer it waits
    /// for the settings and opens them, instead of going to a panel nobody sees.
    #[test]
    fn what_was_not_all_deleted_is_told_as_what_fails_in_the_tray() {
        let reason = || UiLanguage::Spanish.reason(&Failure::Technical("full"));
        let still = StillDto {
            applications: vec!["The game".into()],
            reason: reason(),
        };
        let error = |deleting: &[&str]| StartupError::NotDeleted {
            name: "Mist".into(),
            reason: reason(),
            deleting: deleting.iter().map(|one| one.to_string()).collect(),
        };
        let done = |still| Ok(DeletedDto::Done { still });
        for (what, deleted, told) in [
            ("it failed", Err(reason()), Some(error(&[]))),
            (
                "some go on with it",
                done(Some(still)),
                Some(error(&["The game"])),
            ),
            ("it is gone", done(None), None),
            ("no bin", Ok(DeletedDto::NoBin), None),
            ("the user said no", Ok(DeletedDto::Kept), None),
        ] {
            assert_eq!(untold_error("Mist", &deleted, false), told, "{what}");
            assert_eq!(untold_error("Mist", &deleted, true), None, "{what}");
        }
    }

    /// As `TemplateError` in `ui/src/adapters/panelApi.ts`: with `deleting`, the card
    /// does not say that it did not load.
    #[test]
    fn the_panel_is_told_who_still_has_what_is_gone() {
        let reason = UiLanguage::Spanish.reason(&Failure::Technical("full"));
        let still = StillDto {
            applications: vec!["The game".into()],
            reason: reason.clone(),
        };
        let gone = Ok(DeletedDto::Done { still: Some(still) });
        for (deleted, deleting) in [
            (gone, serde_json::json!(["The game"])),
            (Err(reason.clone()), serde_json::json!([])),
        ] {
            let card = NotDeletedPayload::of("raid".into(), &deleted, reason.clone());
            let wanted = serde_json::json!({
                "name": "raid", "message": reason.message, "original": reason.original,
                "deleting": deleting,
            });
            assert_eq!(serde_json::to_value(card).unwrap(), wanted);
        }
    }

    #[test]
    fn without_a_bin_nothing_changes_and_it_is_told() {
        let expected = Ok((Binned::NoBin, None));
        assert_nothing_changes("no-bin", &Ok(Binned::NoBin), &expected);
    }

    #[test]
    fn a_no_in_the_warning_changes_nothing() {
        let expected = Ok((Binned::Kept, None));
        assert_nothing_changes("kept", &Ok(Binned::Kept), &expected);
    }

    #[test]
    fn it_goes_to_the_bin_with_its_images() {
        let yard = Yard::new("whole", "fog.yaml", &[]);
        let (raid, mut others) = (yard.desk.files("user/raid"), yard.desk.files(""));
        assert_eq!(raid.len(), 3);
        others.retain(|path, _| !path.starts_with("user/raid/"));

        yard.delete("raid/");

        assert_eq!(yard.desk.files("bin/raid"), raid);
        let mut left = yard.desk.files("");
        left.retain(|path, _| !path.starts_with("bin/"));
        assert_eq!(
            left, others,
            "the others, and the one of Plinth called as it"
        );
        assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));

        // Taken back from there, it is one more.
        let user = yard.desk.root.join("user/raid");
        std::fs::rename(yard.desk.root.join("bin/raid"), user).unwrap();
        assert!(is_listed(&yard.desk.folders, "raid/"));
        assert_eq!(yard.desk.files("user/raid"), raid);
    }

    #[test]
    fn for_good_does_not_use_the_bin() {
        each_place("for-good", |yard, key| {
            let mut others = yard.desk.files("");
            let own = format!("user/{key}");
            others.retain(|path, _| !path.starts_with(&own));
            let bin = yard.bin_and(Ok(Binned::Done), || panic!("the bin is not asked"));
            let was_on_panel = yard.shown().as_deref() == Some(key);

            let (deleted, followed) = yard.delete_with(&bin, key, true);

            assert_eq!(deleted, Ok((Binned::Done, None)), "{key}");
            assert!(bin.asked.lock().unwrap().is_empty());
            assert_eq!(yard.desk.files(""), others, "{key}");
            let left = std::fs::read_dir(yard.desk.root.join("user")).unwrap();
            assert_eq!(left.count(), 2, "nor is an empty folder left");
            // What had it is left as when it goes to the bin.
            assert_eq!(followed, was_on_panel, "{key}");
            assert_ne!(yard.shown().as_deref(), Some(key));
            assert_ne!(yard.chosen().as_deref(), Some(key));
            let follow = yard.follow.lock().unwrap();
            assert!(follow.associations().iter().all(|a| a.template != key));
            assert_ne!(follow.wanted(), Some(key));
            assert_eq!(follow.question(), None);
        });
    }

    #[test]
    fn for_good_too_one_that_fails_is_left_whole() {
        for key in ["raid/", "fog.yaml"] {
            let yard = Yard::new("for-good-held", key, &game_and_chat());
            let bin = yard.bin(Ok(Binned::Done));
            let before = yard.snapshot();
            #[cfg(unix)]
            let deleted = {
                use std::os::unix::fs::PermissionsExt;
                let allow = |mode| {
                    let mode = std::fs::Permissions::from_mode(mode);
                    std::fs::set_permissions(yard.desk.root.join("user"), mode).unwrap();
                };
                allow(0o555);
                let deleted = yard.delete_with(&bin, key, true);
                allow(0o755);
                deleted
            };
            #[cfg(windows)]
            let deleted = {
                use std::os::windows::fs::OpenOptionsExt;
                let file = match key.strip_suffix('/') {
                    Some(folder) => format!("user/{folder}/mist.webp"),
                    None => format!("user/{key}"),
                };
                let mut open = std::fs::OpenOptions::new();
                let open = open.read(true).share_mode(0);
                let _held = open.open(yard.desk.root.join(file)).unwrap();
                yard.delete_with(&bin, key, true)
            };

            let (deleted, followed) = deleted;
            let error = deleted.expect_err("it could not be");
            assert!(!followed);
            assert_eq!(yard.snapshot(), before, "{key}");
            assert!(bin.asked.lock().unwrap().is_empty());
            // It is said of deleting it: it was neither copied nor saved.
            let failure = Failure::Library {
                name: "raid",
                error: &error,
            };
            let why = UiLanguage::English.reason(&failure).message;
            assert!(!why.contains("copied") && !why.contains("saved"), "{why}");
        }
    }

    #[test]
    fn the_panel_goes_to_the_choice_of_the_user() {
        // The game has its own on the panel, and it is that one that goes.
        let yard = Yard::new("to-choice", "raid/", &game_and_chat());
        assert!(yard.go_to(Some(GAME)));
        assert_eq!(yard.shown().as_deref(), Some("mist/"));

        assert!(yard.delete("mist/"));

        assert_eq!(yard.shown().as_deref(), Some("raid/"));
        assert!(!yard.panel.lock().unwrap().is_for_app());
        assert_eq!(yard.chosen().as_deref(), Some("raid/"));
        assert_eq!(yard.at_startup(), (Some("raid/".into()), None));
        // It is the same one in and out of the game.
        assert!(!yard.go_to(None));
        assert!(!yard.go_to(Some(GAME)));
        assert_eq!(yard.shown().as_deref(), Some("raid/"));
    }

    #[test]
    fn deleting_the_choice_goes_to_the_desktop() {
        let yard = Yard::new("to-desktop", "fog.yaml", &game_and_chat());

        assert!(yard.delete("fog.yaml"));

        assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
        // It is not the choice any more, so nobody is told that it is gone.
        assert_ne!(yard.chosen().as_deref(), Some("fog.yaml"));
        assert_eq!(yard.at_startup(), (Some(DESKTOP.into()), None));
        // The applications go on with theirs, and leaving them gives it back.
        assert!(yard.go_to(Some(GAME)));
        assert_eq!(yard.shown().as_deref(), Some("mist/"));
        assert!(yard.go_to(None));
        assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
    }

    #[test]
    fn one_put_by_hand_gives_way_to_that_of_the_application() {
        let yard = Yard::new("by-hand", "raid/", &game_and_chat());
        yard.go_to(Some(GAME));
        yard.put_by_hand("fog.yaml");
        assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));

        assert!(yard.delete("fog.yaml"));

        assert_eq!(yard.shown().as_deref(), Some("mist/"));
        assert!(yard.panel.lock().unwrap().is_for_app());
        assert_eq!(yard.chosen().as_deref(), Some("raid/"));
        assert_eq!(
            yard.follow.lock().unwrap().associations(),
            game_and_chat(),
            "the game never had it"
        );
        assert!(yard.go_to(None));
        assert_eq!(yard.shown().as_deref(), Some("raid/"));
    }

    /// Off this computer the panel follows no application, so what takes the
    /// place of the one deleted is the choice; and that of the application, once
    /// it is back.
    #[test]
    fn with_the_panel_off_the_one_deleted_gives_way_to_the_choice() {
        for (test, chosen, own) in [
            ("off-choice", "raid/", "raid/"),
            ("off-desktop", "fog.yaml", DESKTOP),
        ] {
            let yard = Yard::new(test, chosen, &game_and_chat());
            yard.go_to(Some(GAME));
            if chosen != "fog.yaml" {
                yard.put_by_hand("fog.yaml");
            }
            yard.panel.lock().unwrap().set_on_screen(false);
            if chosen == "fog.yaml" {
                // Picked while it is off, it is there without asking.
                let (mut follow, mut panel) =
                    (yard.follow.lock().unwrap(), yard.panel.lock().unwrap());
                let picked = pick_template(&yard.desk.folders, &mut follow, &mut panel, chosen);
                assert_eq!(picked, Ok(Picked::Put));
            }
            assert_eq!(yard.shown().as_deref(), Some("fog.yaml"), "{test}");

            assert!(yard.delete("fog.yaml"), "{test}");

            assert_eq!(yard.shown().as_deref(), Some(own), "{test}");
            assert_ne!(yard.chosen().as_deref(), Some("fog.yaml"), "{test}");
            assert_eq!(yard.follow.lock().unwrap().question(), None, "{test}");
            let is_on = |yard: &Yard| {
                let panel = yard.panel.lock().unwrap();
                let saved = panel.config().load().unwrap().panel_on_screen;
                assert_eq!(panel.is_on_screen(), saved);
                saved
            };
            assert!(!is_on(&yard), "{test}: it does not come back with it");

            yard.panel.lock().unwrap().set_on_screen(true);
            {
                let mut follow = yard.follow.lock().unwrap();
                let mut panel = yard.panel.lock().unwrap();
                assert!(settle_panel(&yard.desk.folders, &mut follow, &mut panel));
            }
            assert_eq!(yard.shown().as_deref(), Some("mist/"), "{test}");
            assert!(yard.go_to(None));
            assert_eq!(yard.shown().as_deref(), Some(own), "{test}");
        }
    }

    #[test]
    fn deleting_the_choice_behind_an_application_leaves_the_panel() {
        let yard = Yard::new("behind", "fog.yaml", &game_and_chat());
        yard.go_to(Some(GAME));
        {
            let mut panel = yard.panel.lock().unwrap();
            panel.navigate(&NavIntentDto::NextPage).unwrap();
        }
        let before = yard.snapshot();
        assert_eq!(before.on_panel.0.as_deref(), Some("mist/"));

        assert!(!yard.delete("fog.yaml"), "the panel is not touched");

        let after = yard.snapshot();
        assert_eq!(after.on_panel, before.on_panel, "nor its page");
        assert_eq!(after.follow, before.follow);
        assert_ne!(yard.chosen().as_deref(), Some("fog.yaml"));
        assert!(yard.go_to(None));
        assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
        assert_eq!(yard.at_startup(), (Some(DESKTOP.into()), None));
    }

    #[test]
    fn one_that_is_nowhere_changes_neither_the_panel_nor_the_choice() {
        let yard = Yard::new("nowhere", "raid/", &game_and_chat());
        let mut before = yard.snapshot();
        assert!(!yard.delete("fog.yaml"));
        let mut after = yard.snapshot();
        before.files = BTreeMap::new();
        after.files = BTreeMap::new();
        // Nothing of it is saved, or it is saved as it was.
        after.chosen.2 = before.chosen.2;
        assert_eq!(after, before);
    }

    #[test]
    fn its_applications_are_left_without_one() {
        let all = [
            association("one.exe", "One", "raid/"),
            association(GAME, "The game", "mist/"),
            association("two.exe", "Two", "raid/"),
            // One of Plinth called as it is.
            association("three.exe", "Three", "builtin:raid/"),
        ];
        let yard = Yard::new("applications", "fog.yaml", &all);
        yard.go_to(Some("two.exe"));
        assert_eq!(yard.shown().as_deref(), Some("raid/"));

        assert!(yard.delete("raid/"));

        let left = [all[1].clone(), all[3].clone()];
        assert_eq!(yard.store.load().unwrap(), left, "in their order");
        assert_eq!(yard.follow.lock().unwrap().associations(), left);
        assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));
        // Taken back from the bin, nobody has it again.
        let user = yard.desk.root.join("user/raid");
        std::fs::rename(yard.desk.root.join("bin/raid"), user).unwrap();
        assert!(!yard.go_to(Some("one.exe")));
        assert_eq!(yard.shown().as_deref(), Some("fog.yaml"));
        assert!(yard.go_to(Some(GAME)));
        assert_eq!(yard.shown().as_deref(), Some("mist/"));
    }

    #[test]
    fn a_list_that_cannot_be_kept_says_which_ones() {
        let all = [
            association("one.exe", "One", "raid/"),
            association(GAME, "The game", "mist/"),
            association("two.exe", "Two", "raid/"),
        ];
        for reads in [true, false] {
            let stuck = Stuck {
                all: all.to_vec(),
                reads,
            };
            let why = stuck.why();
            let test = format!("stuck-{reads}");
            let yard = Yard::with_store(&test, "raid/", &all, Box::new(stuck));
            let bin = yard.bin(Ok(Binned::Done));
            let (deleted, followed) = yard.delete_with(&bin, "raid/", false);

            // It is deleted all the same, and only they go on with it.
            let still = (vec!["One".to_string(), "Two".to_string()], why);
            assert_eq!(deleted, Ok((Binned::Done, Some(still))), "{reads}");
            assert!(!is_listed(&yard.desk.folders, "raid/"));
            assert!(followed);
            assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
            assert_eq!(yard.at_startup(), (Some(DESKTOP.into()), None));
            assert_eq!(yard.follow.lock().unwrap().associations(), all);
            // One without its template follows the choice of the user.
            assert!(!yard.go_to(Some("one.exe")));
            assert!(yard.go_to(Some(GAME)));
            assert_eq!(yard.shown().as_deref(), Some("mist/"));
        }
    }

    /// With the list as it was, the one kept by hand is forgotten too.
    #[test]
    fn a_list_that_cannot_be_kept_does_not_keep_the_rest() {
        let all = game_and_chat();
        let stuck = Stuck {
            all: all.to_vec(),
            reads: true,
        };
        let yard = Yard::with_store("stuck-rest", "fog.yaml", &all, Box::new(stuck));
        yard.go_to(Some(GAME));
        yard.put_by_hand("raid/");
        let bin = yard.bin(Ok(Binned::Done));
        let (deleted, _) = yard.delete_with(&bin, "raid/", false);
        let (_, still) = deleted.expect("it is deleted");
        assert_eq!(still.expect("it is told").0, ["The chat"]);
        assert_eq!(yard.follow.lock().unwrap().wanted(), Some("mist/"));
        assert_eq!(yard.shown().as_deref(), Some("mist/"));
    }

    /// There is nobody to name, so there is nothing to say.
    #[test]
    fn a_list_nobody_of_it_is_in_is_not_told() {
        let all = game_and_chat();
        let stuck = Stuck {
            all: all.to_vec(),
            reads: true,
        };
        let yard = Yard::with_store("stuck-nobody", "fog.yaml", &all, Box::new(stuck));
        assert!(yard.delete("fog.yaml"));
        assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
        assert_eq!(yard.follow.lock().unwrap().associations(), all);
    }

    #[test]
    fn a_panel_locked_meanwhile_does_not_keep_it() {
        for key in ["raid/", "mist/"] {
            let yard = Yard::new("locked-meanwhile", "raid/", &game_and_chat());
            if key == "mist/" {
                yard.go_to(Some(GAME));
            }
            assert_eq!(yard.shown().as_deref(), Some(key));
            let bin = yard.bin_and(Ok(Binned::Done), || {
                // Taken by somebody it would wait for ever.
                let mut panel = yard.panel.try_lock().expect("nobody has it");
                let seen = panel.render().view.key;
                panel.press("lock", &seen, false, Gesture::Tap).unwrap();
            });

            let (deleted, followed) = yard.delete_with(&bin, key, false);

            assert_eq!(deleted, Ok((Binned::Done, None)));
            assert!(followed);
            let next = if key == "raid/" { DESKTOP } else { "raid/" };
            assert_eq!(yard.shown().as_deref(), Some(next));
            assert!(!yard.panel.lock().unwrap().is_locked());
        }
    }

    /// While Windows asks, the user can still pick it for the panel or give it to
    /// an application: what counts is what there is once it is gone.
    #[test]
    fn one_that_is_taken_meanwhile_is_not_pointed_to() {
        let yard = Yard::new("taken-meanwhile", "raid/", &game_and_chat());
        let bin = yard.bin_and(Ok(Binned::Done), || {
            let mut panel = yard.panel.try_lock().expect("nobody has it");
            let package = yard.desk.folders.read("fog.yaml").unwrap();
            panel.switch_template("fog.yaml", &package).unwrap();
            change_associations(yard.store.as_ref(), &yard.follow, |all| {
                all.push(association("notes.exe", "Notes", "fog.yaml"));
                Ok(())
            })
            .unwrap();
        });
        let (deleted, followed) = yard.delete_with(&bin, "fog.yaml", false);
        assert_eq!(deleted, Ok((Binned::Done, None)));
        assert!(followed);
        assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
        assert_eq!(yard.chosen(), None);
        assert_eq!(yard.store.load().unwrap(), game_and_chat());
        assert_eq!(yard.follow.lock().unwrap().associations(), game_and_chat());
    }

    /// The user says yes to deleting it for good some time after they were told
    /// that there is no bin, and all is looked at again then.
    #[test]
    fn the_second_yes_looks_at_it_again() {
        let yard = Yard::new("second-yes", "raid/", &game_and_chat());
        let no_bin = yard.bin(Ok(Binned::NoBin));
        let (told, _) = yard.delete_with(&no_bin, "raid/", false);
        assert_eq!(told, Ok((Binned::NoBin, None)));

        yard.tap("lock");
        let before = yard.snapshot();
        let (deleted, _) = yard.delete_with(&no_bin, "raid/", true);
        assert_eq!(deleted, Err(LibraryError::Locked));
        assert_eq!(yard.snapshot(), before);
        yard.tap("lock");

        // It is a link now, to a template of somewhere else.
        #[cfg(unix)]
        {
            let (user, away) = (
                yard.desk.root.join("user/raid"),
                yard.desk.root.join("away"),
            );
            std::fs::rename(&user, &away).unwrap();
            std::os::unix::fs::symlink(&away, &user).unwrap();
            let (deleted, _) = yard.delete_with(&no_bin, "raid/", true);
            assert_eq!(deleted, Err(LibraryError::NotListed));
            assert_eq!(yard.desk.files("away").len(), 3);
            assert_eq!(yard.chosen().as_deref(), Some("raid/"));
        }
    }

    /// Windows may ask there, for as long as the user takes: meanwhile the panel
    /// answers, and it follows the displays and the applications.
    #[test]
    fn the_bin_is_asked_without_a_turn_or_a_lock() {
        each_place("free", |yard, key| {
            let free = Mutex::new(None);
            let bin = yard.bin_and(Ok(Binned::Done), || {
                *free.lock().unwrap() = Some((
                    yard.follow.try_lock().is_ok(),
                    yard.panel.try_lock().is_ok(),
                    // Another test may have it for a moment.
                    is_turn_free(Duration::from_secs(20)),
                ));
            });
            let (deleted, _) = yard.delete_with(&bin, key, false);
            assert_eq!(deleted, Ok((Binned::Done, None)));
            assert_eq!(*free.lock().unwrap(), Some((true, true, true)), "{key}");
        });
    }

    #[test]
    fn a_builtin_is_not_deleted() {
        let yard = Yard::new("builtin", "raid/", &game_and_chat());
        std::fs::create_dir(yard.desk.root.join("user/empty")).unwrap();
        std::fs::write(yard.desk.root.join("outside.yaml"), KEYS_TEMPLATE).unwrap();
        let before = yard.snapshot();
        let bin = yard.bin(Ok(Binned::Done));
        for for_good in [false, true] {
            for key in [DESKTOP, "builtin:raid/"] {
                let (deleted, followed) = yard.delete_with(&bin, key, for_good);
                assert_eq!(deleted, Err(LibraryError::Builtin), "{key}");
                assert!(!followed);
            }
            // Nor what is none of the user's.
            for key in [
                "gone/",
                "gone.yaml",
                "desktop/",
                "raid",
                "empty/",
                "../outside.yaml",
                "../user/",
                "./",
                "/",
                "",
            ] {
                let (deleted, _) = yard.delete_with(&bin, key, for_good);
                assert_eq!(deleted, Err(LibraryError::NotListed), "{key:?}");
            }
        }
        assert!(bin.asked.lock().unwrap().is_empty());
        assert_eq!(yard.snapshot(), before);
        assert!(yard.desk.root.join("user/empty").is_dir());
    }

    #[test]
    fn one_on_a_locked_panel_is_not_deleted() {
        for for_good in [false, true] {
            let yard = Yard::new("locked", "raid/", &game_and_chat());
            yard.go_to(Some(GAME));
            yard.tap("lock");
            let before = yard.snapshot();
            assert!(before.on_panel.3, "it is locked");
            let bin = yard.bin(Ok(Binned::Done));
            let (deleted, followed) = yard.delete_with(&bin, "mist/", for_good);
            assert_eq!(deleted, Err(LibraryError::Locked));
            assert!(!followed && bin.asked.lock().unwrap().is_empty());
            assert_eq!(yard.snapshot(), before);

            // The others can go, the choice behind it too, and it stays locked.
            for key in ["raid/", "fog.yaml"] {
                assert!(!yard.delete(key), "{key}");
            }
            assert_eq!(yard.snapshot().on_panel, before.on_panel);
            // Unlocked, it can.
            yard.tap("lock");
            assert!(yard.delete("mist/"));
            assert_eq!(yard.shown().as_deref(), Some(DESKTOP));
        }
    }

    /// Nothing of what it says is looked at to delete it.
    #[test]
    fn any_of_mine_can_be_deleted() {
        for for_good in [false, true] {
            let yard = Yard::new("any", "raid/", &[association(GAME, "The game", "words/")]);
            let user = yard.desk.root.join("user");
            for folder in ["titled", "words"] {
                std::fs::create_dir(user.join(folder)).unwrap();
                std::fs::write(user.join(folder).join("mist.webp"), MIST).unwrap();
            }
            std::fs::write(user.join("titled/template.yaml"), MINE).unwrap();
            // One that is not YAML, one that is not even text, and an empty one.
            std::fs::write(user.join("words/template.yaml"), "pages: [").unwrap();
            std::fs::write(user.join("bytes.yaml"), WOLF).unwrap();
            std::fs::write(user.join("empty.yaml"), "").unwrap();
            for key in ["titled/", "words/", "bytes.yaml", "empty.yaml"] {
                assert!(is_listed(&yard.desk.folders, key), "{key}");
                let bin = yard.bin(Ok(Binned::Done));
                let (deleted, followed) = yard.delete_with(&bin, key, for_good);
                assert_eq!(deleted, Ok((Binned::Done, None)), "{key}");
                assert!(!followed && !is_listed(&yard.desk.folders, key), "{key}");
            }
            assert_eq!(yard.store.load().unwrap(), []);
            assert_eq!(yard.shown().as_deref(), Some("raid/"));
        }
    }

    /// `delete_template` of `ui/e2e/fakeBackend.ts` answers with the same.
    #[test]
    fn what_the_window_is_told_of_one_deleted() {
        let reason = UiLanguage::English.reason(&Failure::Technical("The disk is full."));
        let still = StillDto {
            applications: vec!["The game".into()],
            reason,
        };
        let told = |deleted: DeletedDto| serde_json::to_value(deleted).unwrap();
        assert_eq!(
            told(DeletedDto::Done { still: Some(still) }),
            serde_json::json!({
                "kind": "done",
                "still": {
                    "applications": ["The game"],
                    "reason": { "message": "The disk is full.", "original": null },
                },
            })
        );
        let done = serde_json::json!({ "kind": "done", "still": null });
        assert_eq!(told(DeletedDto::Done { still: None }), done);
        assert_eq!(
            told(DeletedDto::NoBin),
            serde_json::json!({ "kind": "noBin" })
        );
        assert_eq!(
            told(DeletedDto::Kept),
            serde_json::json!({ "kind": "kept" })
        );
    }
}
