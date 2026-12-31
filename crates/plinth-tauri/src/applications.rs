//! The panel follows the application in front: its template comes up while
//! it is in use, and the one the user chose comes back when it is not. What
//! the user chose never changes for this. And the applications with a template
//! of their own, as Plinth settings lists and changes them.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::{
    AppFollow, AppName, ApplicationsStore, Association, Clock, ConfigStore, Front, FrontAppReader,
    GameKeybindProvider, InputSender, OpenApp, OpenApps, Question, StoreError,
};
use plinth_domain::PanelSize;
use plinth_infra::front_app::EXPLORER;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{
    is_listed, AppPanel, TemplateChoiceDto, PANEL_CHANGED_EVENT, SETTINGS_CHANGED_EVENT,
};
use crate::displays::{follow_now, in_turn};
use crate::import::pick_program;
use crate::panel::Panel;
use crate::panels::{settle_device, tell_screen, Changed, KeptDevices, Panels};
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{
    app_template, check_template, pick_startup_template, unread, Refusal, TemplateFolders,
    TemplateRefusal,
};
use crate::tray::{check_active_template, put_menu_again, switch_or_explain};

/// How often what is in front is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What reads the application in front on the running platform. Only Windows
/// is read; elsewhere the panel follows none.
#[cfg(target_os = "windows")]
fn platform_front_app() -> impl FrontAppReader {
    plinth_infra::front_app::WindowsFrontApp::new()
}

#[cfg(not(target_os = "windows"))]
fn platform_front_app() -> impl FrontAppReader {
    plinth_infra::front_app::NoFrontApp
}

/// The associations `store` has. A file that is not valid counts as none,
/// and the log says why.
pub fn associations_of(store: &dyn ApplicationsStore) -> Vec<Association> {
    store.load().unwrap_or_else(|e| {
        eprintln!("plinth: {e}; no application has a template");
        Vec::new()
    })
}

/// What lists the applications that are open on the running platform.
#[cfg(target_os = "windows")]
fn platform_open_apps() -> impl OpenApps {
    plinth_infra::open_apps::WindowsOpenApps
}

#[cfg(not(target_os = "windows"))]
fn platform_open_apps() -> impl OpenApps {
    plinth_infra::open_apps::NoOpenApps
}

/// An application with a template of its own, as Plinth settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApplicationDto {
    pub program: String,
    pub name: String,
    pub template: TemplateChoiceDto,
    /// Why the panel does not show its template, if it cannot.
    pub problem: Option<ReasonDto>,
}

/// What Plinth settings shows of the applications: whether this system has
/// one in front to follow, those with a template and, if their file could
/// not be read, why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApplicationsDto {
    pub supported: bool,
    pub applications: Vec<ApplicationDto>,
    pub error: Option<String>,
}

/// An application the user can give a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenApplicationDto {
    pub program: String,
    pub name: String,
    /// What is written on its window; nothing for one chosen by its file.
    pub title: String,
}

/// The associations `all` as Plinth settings lists them, in their order,
/// each template checked against a panel of `size`.
pub fn applications_of(
    folders: &TemplateFolders,
    all: Result<Vec<Association>, StoreError>,
    size: PanelSize,
    supported: bool,
    language: UiLanguage,
) -> ApplicationsDto {
    let (all, error) = match all {
        Ok(all) => (all, None),
        Err(error) => (Vec::new(), Some(language.explain(&Failure::Store(&error)))),
    };
    let applications = all
        .into_iter()
        .map(|a| ApplicationDto {
            program: a.app.as_str().to_string(),
            name: a.label,
            problem: problem_of(folders, &a.template, size).map(|why| why.reason(language)),
            template: TemplateChoiceDto::named(
                &a.template,
                folders.title_of(Some(&a.template), language),
            ),
        })
        .collect();
    ApplicationsDto {
        supported,
        applications,
        error,
    }
}

/// Why the panel, of `size`, cannot show the template `key`, if it cannot.
fn problem_of(folders: &TemplateFolders, key: &str, size: PanelSize) -> Option<TemplateRefusal> {
    let why = match folders.read(key) {
        // One that is read out of the folders is not one of theirs.
        _ if !is_listed(folders, key) => Refusal::Gone,
        Ok(package) => check_template(&package, size).err()?,
        Err(e) => Refusal::DidNotLoad(e),
    };
    Some(TemplateRefusal::of(folders, Some(key), why))
}

/// Why an application cannot have the template asked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplicationError {
    /// The file is not one of a program.
    NotAProgram(String),
    /// The Explorer is also the desktop and the taskbar.
    Explorer,
    /// It is in the list already, by this name.
    AlreadyThere(String),
    /// The template cannot be given.
    Template(TemplateRefusal),
    /// The list could not be read or kept.
    Store(StoreError),
}

impl From<StoreError> for ApplicationError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl ApplicationError {
    /// It, for the user, in `language`.
    pub fn say(&self, language: UiLanguage) -> ReasonDto {
        let failure = match self {
            Self::NotAProgram(file) => Failure::NotAProgram { file },
            Self::Explorer => Failure::ExplorerRefused,
            Self::AlreadyThere(name) => Failure::AlreadyThere { name },
            Self::Template(why) => Failure::Template(why),
            Self::Store(error) => Failure::Store(error),
        };
        language.reason(&failure)
    }
}

/// Reads the associations of `store` again, does `change` to them, keeps
/// them and only then gives them to `follow`. If any of it cannot be, it says
/// why, and everything stays as it was.
pub fn change_associations(
    store: &dyn ApplicationsStore,
    follow: &Mutex<AppFollow>,
    change: impl FnOnce(&mut Vec<Association>) -> Result<(), ApplicationError>,
) -> Result<(), ApplicationError> {
    let mut all = store.load()?;
    change(&mut all)?;
    store.save(&all)?;
    follow
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set_associations(all);
    Ok(())
}

/// The program `file`, if it can have a template.
fn program_of(file: &str) -> Result<AppName, ApplicationError> {
    let app = AppName::new(file).ok_or_else(|| ApplicationError::NotAProgram(file.to_string()))?;
    if app.as_str() == EXPLORER {
        return Err(ApplicationError::Explorer);
    }
    Ok(app)
}

/// Gives `program`, called `name`, the template `template` in `all`: in its
/// place and with its name if it is there, or after the others.
pub fn set_association(
    folders: &TemplateFolders,
    all: &mut Vec<Association>,
    program: &str,
    name: &str,
    template: &str,
) -> Result<(), ApplicationError> {
    let app = program_of(program)?;
    if !is_listed(folders, template) {
        return Err(ApplicationError::Template(TemplateRefusal::of(
            folders,
            Some(template),
            Refusal::Gone,
        )));
    }
    match all.iter_mut().find(|a| a.app == app) {
        Some(there) => there.template = template.to_string(),
        None => all.push(Association {
            app,
            label: name.to_string(),
            template: template.to_string(),
        }),
    }
    Ok(())
}

/// Gives `program`, called `name`, the template `template`, and keeps it: it
/// starts on its first page, as one picked by hand. If it cannot be kept,
/// nothing changes. What is on the panel is not touched.
pub fn give_template<I, P, C, S>(
    folders: &TemplateFolders,
    store: &dyn ApplicationsStore,
    follow: &Mutex<AppFollow>,
    panel: &Mutex<Panel<I, P, C, S>>,
    program: &str,
    name: &str,
    template: &str,
) -> Result<(), ApplicationError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    change_associations(store, follow, |all| {
        set_association(folders, all, program, name, template)
    })?;
    panel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget_left(template);
    Ok(())
}

/// Takes `program` out of `all`, if it is there.
pub fn remove_association(
    all: &mut Vec<Association>,
    program: &str,
) -> Result<(), ApplicationError> {
    let app = AppName::new(program);
    all.retain(|a| Some(&a.app) != app.as_ref());
    Ok(())
}

/// Those `open` that have no template yet in `all`.
pub fn open_ones(open: Vec<OpenApp>, all: &[Association]) -> Vec<OpenApplicationDto> {
    open.into_iter()
        .filter(|o| o.app.as_str() != EXPLORER && all.iter().all(|a| a.app != o.app))
        .map(|o| OpenApplicationDto {
            program: o.app.as_str().to_string(),
            name: o.label,
            title: o.title,
        })
        .collect()
}

/// The program the user chose by its file, `path`, called `label`, if it can
/// go in `all`.
pub fn chosen_file(
    path: &Path,
    label: String,
    all: &[Association],
) -> Result<OpenApplicationDto, ApplicationError> {
    let app = program_of(&path.to_string_lossy())?;
    if let Some(there) = all.iter().find(|a| a.app == app) {
        return Err(ApplicationError::AlreadyThere(there.label.clone()));
    }
    Ok(OpenApplicationDto {
        program: app.as_str().to_string(),
        name: label,
        title: String::new(),
    })
}

/// The applications as they are kept now. The panel is only asked its size.
fn applications_now<R: Runtime>(app: &AppHandle<R>) -> ApplicationsDto {
    let size = app
        .state::<Mutex<AppPanel>>()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .size();
    applications_of(
        &app.state::<TemplateFolders>(),
        app.state::<Arc<dyn ApplicationsStore>>().load(),
        size,
        cfg!(target_os = "windows"),
        language_now(app),
    )
}

/// The applications with a template of their own.
#[tauri::command]
pub async fn list_applications(app: AppHandle) -> Result<ApplicationsDto, String> {
    Ok(applications_now(&app))
}

/// The applications that are open and have none.
#[tauri::command]
pub async fn open_applications(app: AppHandle) -> Result<Vec<OpenApplicationDto>, String> {
    let all = associations_of(app.state::<Arc<dyn ApplicationsStore>>().as_ref());
    Ok(open_ones(platform_open_apps().open(), &all))
}

/// Asks for the file of a program. `None` if the user picks none.
#[tauri::command]
pub async fn choose_application_file(
    app: AppHandle,
) -> Result<Option<OpenApplicationDto>, ReasonDto> {
    let Some(path) = pick_program(&app).await? else {
        return Ok(None);
    };
    let all = associations_of(app.state::<Arc<dyn ApplicationsStore>>().as_ref());
    let label = platform_open_apps().label_of(&path);
    chosen_file(&path, label, &all)
        .map(Some)
        .map_err(|error| error.say(language_now(&app)))
}

/// Does `change` to the associations, and the panel up to date with them, in
/// one turn; it answers with those there are then.
fn change_and_settle<R: Runtime>(
    app: &AppHandle<R>,
    change: impl FnOnce(&dyn ApplicationsStore, &Mutex<AppFollow>) -> Result<(), ApplicationError>,
) -> Result<ApplicationsDto, ReasonDto> {
    in_turn(|| {
        change(
            app.state::<Arc<dyn ApplicationsStore>>().as_ref(),
            &app.state::<Mutex<AppFollow>>(),
        )
        .map_err(|error| error.say(language_now(app)))?;
        settle_now(app);
        Ok(applications_now(app))
    })
}

/// Gives an application its template, in place of the one it had, and
/// answers with all of them. If it is the one in use, the panel follows.
#[tauri::command]
pub async fn set_application(
    program: String,
    name: String,
    template: String,
    app: AppHandle,
) -> Result<ApplicationsDto, ReasonDto> {
    change_and_settle(&app, |store, follow| {
        let (folders, panel) = (app.state(), app.state::<Mutex<AppPanel>>());
        give_template(&folders, store, follow, &panel, &program, &name, &template)
    })
}

/// Takes the template of an application away, and answers with those left.
#[tauri::command]
pub async fn remove_application(
    program: String,
    app: AppHandle,
) -> Result<ApplicationsDto, ReasonDto> {
    change_and_settle(&app, |store, follow| {
        change_associations(store, follow, |all| remove_association(all, &program))
    })
}

/// One look at what is in front: whether the application in use changed.
/// Whether the last one is still open is only asked when something passes in
/// front of it, which is when it counts.
pub fn look_once(reader: &mut dyn FrontAppReader, follow: &Mutex<AppFollow>, now: Instant) -> bool {
    let front = reader.front();
    let mut follow = follow.lock().unwrap_or_else(PoisonError::into_inner);
    let running =
        front == Front::Passing && follow.last_run().is_some_and(|run| reader.is_running(run));
    follow.see(front, running, now)
}

/// Puts `panel` up to date with `follow`, as [`put_wanted`] says, and takes
/// back a question about a template that is no longer there. Returns whether
/// the template on screen changed. A panel off this computer follows nothing
/// and asks nothing: it is put up to date when it is back.
pub fn settle_panel<I, P, C, S>(
    folders: &TemplateFolders,
    follow: &mut AppFollow,
    panel: &mut Panel<I, P, C, S>,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if !panel.is_on_screen() {
        follow.drop_question();
        return false;
    }
    let own = panel.last_template().map(str::to_string);
    let changed = put_wanted(folders, follow.wanted(), own.as_deref(), panel);
    // Even if it did not change now: a display may have changed it before.
    follow.drop_question_without(panel.template_name());
    changed
}

/// [`settle_panel`] on the panel of this computer, `screen`, and then
/// [`settle_device`](crate::panels::settle_device) on each of `panels` that
/// follows the applications, as `kept` says now, with the template of the one in
/// use, whatever was picked by hand on the screen. One after the other, each let
/// go before it is told, and with `follow` let go before the first device.
pub fn settle_all(
    folders: &TemplateFolders,
    follow: &Mutex<AppFollow>,
    (screen, tell_screen): (&Mutex<AppPanel>, &dyn Fn(Changed)),
    panels: &Panels,
    kept: &KeptDevices,
) {
    let (changed, owner) = {
        let mut follow = follow.lock().unwrap_or_else(PoisonError::into_inner);
        let mut screen = screen.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = settle_panel(folders, &mut follow, &mut screen);
        (changed, follow.owner().map(|owner| owner.template.clone()))
    };
    if changed {
        tell_screen(Changed::Template);
    }
    let devices = panels.all();
    if devices.is_empty() {
        return;
    }
    let paired = match kept.store.load() {
        Ok(all) => all.paired,
        Err(e) => {
            eprintln!("plinth: the devices do not follow the application in front: {e}");
            return;
        }
    };
    for device in devices {
        let prefs = paired.iter().find(|one| one.id == device.id);
        // One that does not follow them is not even waited for.
        let Some(prefs) = prefs.map(|one| &one.prefs).filter(|one| one.follows_apps) else {
            continue;
        };
        device.change(Changed::Template, |panel| {
            settle_device(folders, owner.as_deref(), prefs, panel)
        });
    }
}

/// Puts on `panel` the template the application in use wants, or, once none
/// is wanted, the one the user chose, `own`. One that does not load or fit leaves
/// the user's. A locked panel keeps what it has. Returns whether the template
/// on screen changed; nothing is saved, and nothing is read from the disk
/// while no application has to do with the panel.
pub(crate) fn put_wanted<I, P, C, S>(
    folders: &TemplateFolders,
    wanted: Option<&str>,
    own: Option<&str>,
    panel: &mut Panel<I, P, C, S>,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if panel.is_locked() || (wanted.is_some() && wanted == panel.template_name()) {
        return false;
    }
    let room = panel.room();
    let of_app = app_template(folders, wanted, room);
    let for_app = of_app.is_some();
    let template = match of_app {
        Some(template) => template,
        None if !panel.is_for_app() => return false,
        None => pick_startup_template(folders, own, |package| check_template(package, room)),
    };
    let changes = template.name.as_deref() != panel.template_name();
    if let Err(e) = panel.show_for_app(template.name.as_deref(), &template.package) {
        eprintln!("plinth: could not follow the application in front: {e}");
        return false;
    }
    // The user's could not come back now: it is still waited for.
    let waits = own.is_some() && own != panel.template_name();
    panel.set_for_app(for_app || waits);
    changes
}

/// The key of the template the application in use wants.
pub(crate) fn wanted_now<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    follow_of(app).wanted().map(str::to_string)
}

/// The name of the application whose template is the one on the panel,
/// `on_panel`, because that application is in use.
pub(crate) fn app_on_panel(follow: &AppFollow, on_panel: Option<&str>) -> Option<String> {
    follow
        .owner()
        .filter(|_| on_panel == follow.wanted())
        .map(|owner| owner.label.clone())
}

/// What became of a template the user picked by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    /// It is on the panel, and it is the one the user chose.
    Put,
    /// The panel asks first: the application in use has its own.
    Asked,
    /// It was on the panel already.
    Same,
    /// The panel is locked, and nothing changes its template.
    Locked,
}

/// Puts the template `key` on `panel`, picked by the user, unless the
/// application in use has its own there: then it is asked before anything
/// changes, so what is held or looping goes on. One that does not load or
/// fit is refused without asking. On a panel off this computer it is never
/// asked, since nobody would see it: it is put there, and the one of the
/// application comes when the panel is back.
pub fn pick_on<I, P, C, S>(
    folders: &TemplateFolders,
    follow: &mut AppFollow,
    panel: &mut Panel<I, P, C, S>,
    key: &str,
) -> Result<Picked, TemplateRefusal>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if panel.is_locked() {
        return Ok(Picked::Locked);
    }
    let on_panel = panel.template_name().map(str::to_string);
    let asks = |name: &String| panel.is_on_screen() && follow.wanted() == Some(name);
    let Some(on_panel) = on_panel.filter(asks) else {
        switch_or_explain(folders, panel, key)?;
        // Whatever was asked was about another one.
        follow.drop_question();
        return Ok(Picked::Put);
    };
    if key == on_panel {
        follow.drop_question();
        return Ok(Picked::Same);
    }
    let refuse = |why| TemplateRefusal::of(folders, Some(key), why);
    let package = folders
        .read(key)
        .map_err(|e| refuse(unread(folders, key, e)))?;
    check_template(&package, panel.room()).map_err(refuse)?;
    follow.ask(key, &on_panel);
    Ok(Picked::Asked)
}

/// Answers the question `id`. With `change`, the template it asked for starts
/// over, as any picked by hand, once it is put on the panel. Whether it was
/// the one being asked.
pub fn answer_on<I, P, C, S>(
    follow: &mut AppFollow,
    panel: &mut Panel<I, P, C, S>,
    id: u64,
    change: bool,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let asked = follow.question().map(|question| question.asked.clone());
    let answered = follow.answer(id, change);
    if let Some(asked) = asked.filter(|_| answered && change) {
        panel.forget_left(&asked);
    }
    answered
}

/// What the panel asks, with its templates as people call them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionDto {
    pub id: u64,
    pub app: String,
    pub uses: String,
    pub on_panel: String,
    pub asked: String,
}

impl QuestionDto {
    /// `question` in `language`. It reads the templates it names, so whoever has
    /// the lock of the question copies it first.
    pub fn of(question: &Question, folders: &TemplateFolders, language: UiLanguage) -> Self {
        let label = |key: &str| folders.title_of(Some(key), language);
        Self {
            id: question.id,
            app: question.app.clone(),
            uses: label(&question.uses),
            on_panel: label(&question.on_panel),
            asked: label(&question.asked),
        }
    }
}

/// Event telling the panel what to ask, or, with nothing, that there is
/// nothing to ask any more. Same name in `ui/src/adapters/panelApi.ts`.
pub const TEMPLATE_QUESTION_EVENT: &str = "template-question";

/// The associations of `app` and the application in use.
pub(crate) fn follow_of<R: Runtime>(app: &AppHandle<R>) -> MutexGuard<'_, AppFollow> {
    app.state::<Mutex<AppFollow>>()
        .inner()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// What is being asked now, if anything, with its templates as people call them.
fn question_now<R: Runtime>(app: &AppHandle<R>) -> Option<QuestionDto> {
    let question = follow_of(app).question().cloned();
    let folders = app.state::<TemplateFolders>();
    question.map(|question| QuestionDto::of(&question, &folders, language_now(app)))
}

/// Tells the panel what is being asked now, if anything.
pub(crate) fn tell_question<R: Runtime>(app: &AppHandle<R>) {
    let question = question_now(app);
    if let Err(e) = app.emit(TEMPLATE_QUESTION_EVENT, question) {
        eprintln!("plinth: could not tell the panel what to ask: {e}");
    }
}

/// Does `pick` with the associations and the panel, in turn with whatever
/// else changes its template, and tells the panel, the tray and Plinth
/// settings what came of it. Never on the main thread.
pub(crate) fn pick_in_turn<R: Runtime, E>(
    app: &AppHandle<R>,
    pick: impl FnOnce(&TemplateFolders, &mut AppFollow, &mut AppPanel) -> Result<Picked, E>,
) -> Result<Picked, E> {
    in_turn(|| {
        let picked = {
            let mut follow = follow_of(app);
            let state = app.state::<Mutex<AppPanel>>();
            let mut panel = state.lock().unwrap_or_else(PoisonError::into_inner);
            let picked = pick(&app.state::<TemplateFolders>(), &mut follow, &mut panel);
            // The click on the menu moved the mark by itself.
            check_active_template(app, panel.template_name());
            picked
        };
        if matches!(picked, Ok(Picked::Put)) {
            emit(app, PANEL_CHANGED_EVENT);
        }
        tell_question(app);
        emit(app, SETTINGS_CHANGED_EVENT);
        picked
    })
}

fn emit<R: Runtime>(app: &AppHandle<R>, event: &str) {
    if let Err(e) = app.emit(event, ()) {
        eprintln!("plinth: could not tell `{event}`: {e}");
    }
}

/// What the panel asks now, for one that has just been loaded.
#[tauri::command]
pub async fn template_question(app: AppHandle) -> Result<Option<QuestionDto>, String> {
    Ok(question_now(&app))
}

/// The user's answer to the question `id`: with `change`, the template it
/// asked for is put on the panel, for as long as the application is open.
#[tauri::command]
pub async fn answer_template_question(id: u64, change: bool, app: AppHandle) -> Result<(), String> {
    in_turn(|| {
        let answered = {
            let mut follow = follow_of(&app);
            let state = app.state::<Mutex<AppPanel>>();
            let mut panel = state.lock().unwrap_or_else(PoisonError::into_inner);
            answer_on(&mut follow, &mut panel, id, change)
        };
        if answered {
            settle_now(&app);
        }
    });
    Ok(())
}

/// [`settle_all`] on the panels of `app`, in turn with the changes of the
/// displays, and tells the tray, the panel and Plinth settings. Never on the
/// main thread, which must not wait for its turn.
pub(crate) fn settle<R: Runtime>(app: &AppHandle<R>) {
    in_turn(|| settle_now(app));
}

/// [`settle`]'s work, with its turn already taken.
pub(crate) fn settle_now<R: Runtime>(app: &AppHandle<R>) {
    let screen = app.state::<Mutex<AppPanel>>();
    let tell = |what| {
        let panel = screen.lock().unwrap_or_else(PoisonError::into_inner);
        check_active_template(app, panel.template_name());
        drop(panel);
        tell_screen(app, what);
    };
    settle_all(
        &app.state::<TemplateFolders>(),
        &app.state::<Mutex<AppFollow>>(),
        (&screen, &tell),
        &app.state::<Panels>(),
        &app.state::<KeptDevices>(),
    );
    tell_question(app);
    emit(app, SETTINGS_CHANGED_EVENT);
}

/// [`settle`] on a thread of its own, for who cannot wait.
pub(crate) fn settle_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || settle(&app));
}

/// The lock of a panel changed, by a press or because what was saved leaves
/// no way to take it off: unlocked, it takes what it kept waiting,
/// the template for the displays connected now or the one of the application
/// in use. On a thread of its own, once whoever changed it has the answer.
pub(crate) fn catch_up_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        // Its templates are greyed while it is locked.
        put_menu_again(&app);
        in_turn(|| {
            catch_up(
                &app.state::<Mutex<AppPanel>>(),
                || follow_now(&app),
                || settle_now(&app),
            );
        });
    });
}

/// What the lock kept waiting: on the panel of this computer, `screen`, the
/// displays, which `follow` follows; and then on every panel, with `settle`, the
/// application in use. What unlocked that of a device may have unlocked this too.
pub(crate) fn catch_up(screen: &Mutex<AppPanel>, follow: impl FnOnce(), settle: impl FnOnce()) {
    let held_back = {
        let panel = screen.lock().unwrap_or_else(PoisonError::into_inner);
        !panel.is_locked() && panel.is_held_back()
    };
    if held_back {
        follow();
    }
    settle();
}

/// Reads the associations again, then [`catch_up`], on a thread of its own: a
/// template that has been mended comes up without leaving its application, and
/// new launchers may have unlocked a panel.
pub(crate) fn reload_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        // All of it in one turn, so the last read is the one that stays.
        in_turn(|| {
            let associations = associations_of(app.state::<Arc<dyn ApplicationsStore>>().as_ref());
            app.state::<Mutex<AppFollow>>()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .set_associations(associations);
            catch_up(
                &app.state::<Mutex<AppPanel>>(),
                || follow_now(&app),
                || settle_now(&app),
            );
        });
    });
}

/// Starts the thread that looks at what is in front for as long as Plinth
/// runs.
pub(crate) fn start_following<R: Runtime>(app: &AppHandle<R>) -> std::io::Result<()> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("plinth-front-app".into())
        .spawn(move || {
            let mut reader = platform_front_app();
            loop {
                if look_once(
                    &mut reader,
                    &app.state::<Mutex<AppFollow>>(),
                    Instant::now(),
                ) {
                    settle(&app);
                }
                std::thread::sleep(LOOK_EVERY);
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::TemplateErrorPayload;
    use crate::panel::StartupError;
    use crate::panel::{NavIntentDto, PANEL_SIZE};
    use crate::templates::{columns_template, follow_with_app, no_folders, titled};
    use crate::window::MonitorInfo;
    use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
    use plinth_application::testing::{
        FakeClock, FakeFrontApp, FakeInputSender, InMemoryApplications, InMemoryConfigStore,
        RecordingBackground,
    };
    use plinth_application::StoreProblem;
    use plinth_application::{AppName, Background, FrontApp, KeyEvent, Prefs, Run};
    use plinth_domain::{ComponentId, Gesture, ScanCode, SidebarSide};
    use plinth_infra::applications_fs::{FsApplicationsStore, APPLICATIONS_FILE};
    use plinth_infra::data_dir::DataDir;
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::TemplateDir;
    use std::path::PathBuf;

    /// `run` holds shift+W and `farm` loops F every second; the lock is in
    /// the sidebar. A second page tells whether the panel started over.
    const KEEPS_RUNNING: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "shift+w", label: "Run" }
      - { id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
  - id: more
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    const SHIFT: ScanCode = ScanCode(42);
    const W: ScanCode = ScanCode(17);

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// A program in front: the run is the same for one name.
    fn app(program: &str) -> Front {
        Front::App(FrontApp {
            name: AppName::new(program).unwrap(),
            run: Run {
                pid: program.len() as u32,
                started: 7,
            },
        })
    }

    fn association(program: &str, template: &str) -> Association {
        Association {
            app: AppName::new(program).unwrap(),
            label: program.into(),
            template: template.into(),
        }
    }

    /// Plinth with nothing but its panel: the user chose `mine.yaml`, which
    /// is on it, and what is in front is what the test says.
    struct Desk {
        root: PathBuf,
        folders: TemplateFolders,
        panel: TestPanel,
        background: Arc<RecordingBackground>,
        follow: Mutex<AppFollow>,
        reader: FakeFrontApp,
        now: Instant,
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Desk {
        /// In the user's folder, `mine.yaml`, `mist.yaml` and `chat.yaml`,
        /// which all keep things running; in the built-in one, `desktop/`.
        fn new(test: &str, associations: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir().join(format!(
                "plinth-applications-panel-{}-{test}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("builtin/desktop")).unwrap();
            std::fs::create_dir_all(root.join("user")).unwrap();
            std::fs::write(
                root.join("builtin/desktop/template.yaml"),
                columns_template(3),
            )
            .unwrap();
            for name in ["mine.yaml", "mist.yaml", "chat.yaml"] {
                std::fs::write(root.join("user").join(name), KEEPS_RUNNING).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            let (panel, background) = Self::panel(&folders, "mine.yaml", "mine.yaml", PANEL_SIZE);
            Self {
                root,
                folders,
                panel,
                background,
                follow: Mutex::new(AppFollow::new(
                    associations
                        .iter()
                        .map(|(program, template)| association(program, template))
                        .collect(),
                )),
                reader: FakeFrontApp {
                    front: Front::Desktop,
                    running: true,
                },
                now: Instant::now(),
            }
        }

        /// A panel of `size` that shows `shown`, with `last` the one the user
        /// chose, and the background its loops go to.
        fn panel(
            folders: &TemplateFolders,
            shown: &str,
            last: &str,
            size: PanelSize,
        ) -> (TestPanel, Arc<RecordingBackground>) {
            let mut panel = Panel::new(
                &folders.read(shown).unwrap(),
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::new(Prefs {
                    sidebar_side: SidebarSide::Right,
                    last_template: Some(last.into()),
                    display: DisplayPrefs::default(),
                    key_size: KeySize::Small,
                    layout: Layout::default(),
                    motion: Motion::default(),
                    moving_pictures: MovingPictures::default(),
                    keep_mouse_off: true,
                    keep_windows_off: true,
                    panel_on_screen: true,
                    upright_bar: plinth_application::UprightBar::default(),
                    language: None,
                }),
                size,
            )
            .expect("the template loads")
            .named(Some(shown.into()));
            let background = Arc::new(RecordingBackground::new());
            panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
            (panel, background)
        }

        /// Writes the user's template `name`.
        fn write(&self, name: &str, yaml: &str) {
            std::fs::write(self.root.join("user").join(name), yaml).unwrap();
        }

        /// `front` stays in front for half a second, looked at when it comes
        /// and when that is over: whether what rules changed.
        fn see(&mut self, front: Front) -> bool {
            self.reader.front = front;
            self.now += Duration::from_secs(1);
            let first = look_once(&mut self.reader, &self.follow, self.now);
            assert!(!first, "nothing rules at first sight");
            self.now += Duration::from_millis(500);
            look_once(&mut self.reader, &self.follow, self.now)
        }

        /// Puts the panel up to date, as after a change of what rules.
        fn settle(&mut self) -> bool {
            let mut follow = self.follow.lock().unwrap();
            settle_panel(&self.folders, &mut follow, &mut self.panel)
        }

        /// `front` comes to the front and rules: whether the panel changed.
        fn go_to(&mut self, front: Front) -> bool {
            assert!(self.see(front.clone()), "{front:?} rules");
            self.settle()
        }

        fn tap(&mut self, id: &str) {
            let seen = self.panel.render().view.key;
            self.panel.press(id, &seen, false, Gesture::Tap).unwrap();
        }

        /// Holds the keys of `run` and starts the loop of `farm`.
        fn keep_running(&mut self) {
            self.tap("run");
            self.tap("farm");
        }

        /// Picks the template `key`, as in the tray.
        fn pick(&mut self, key: &str) -> Result<Picked, TemplateRefusal> {
            let mut follow = self.follow.lock().unwrap();
            pick_on(&self.folders, &mut follow, &mut self.panel, key)
        }

        /// The question that waits on the panel.
        fn question(&self) -> Option<Question> {
            self.follow.lock().unwrap().question().cloned()
        }

        /// Answers the question that waits, and puts the panel up to date:
        /// whether it changed.
        fn answer(&mut self, change: bool) -> bool {
            let id = self.question().expect("a question waits").id;
            assert!(self.follow.lock().unwrap().answer(id, change));
            self.settle()
        }

        fn shown(&self) -> Option<&str> {
            self.panel.template_name()
        }

        fn sent(&self) -> Vec<KeyEvent> {
            self.panel.input().recorded()
        }

        /// What the user chose is still what it was, and nothing was saved.
        fn assert_chosen_kept(&self) {
            assert_eq!(self.panel.last_template(), Some("mine.yaml"));
            assert_eq!(self.panel.config().saves(), 0);
            let saved = self.panel.config().load().unwrap();
            assert_eq!(saved.last_template.as_deref(), Some("mine.yaml"));
        }
    }

    /// What `run` sends when it is pressed, and nothing more.
    fn held() -> Vec<KeyEvent> {
        vec![KeyEvent::down(SHIFT), KeyEvent::down(W)]
    }

    fn farm() -> Vec<ComponentId> {
        vec![ComponentId::new("farm")]
    }

    #[test]
    fn the_app_puts_its_template_and_leaving_brings_back_the_chosen_one() {
        let mut desk = Desk::new(
            "puts",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        // The game is the first application seen: it was there before Plinth.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        desk.assert_chosen_kept();
        // Once it is there, there is nothing left to put.
        assert!(!desk.settle());

        // To an application without one, to the desktop, and to another with
        // its own.
        assert!(desk.go_to(app("browser.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.go_to(app("game.exe")));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!(desk.shown(), Some("chat.yaml"));
        desk.assert_chosen_kept();
        assert_eq!(desk.panel.size(), PANEL_SIZE);
    }

    #[test]
    fn a_closed_game_behind_the_taskbar_brings_back_the_chosen_one() {
        let mut desk = Desk::new("closed", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        // The taskbar, with the game still open.
        assert!(!desk.see(Front::Passing));
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));

        desk.reader.running = false;
        assert!(desk.go_to(Front::Passing));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_look_asks_about_the_last_app_that_ruled() {
        /// What is in front, and the runs it was asked about.
        struct Asked(Front, Mutex<Vec<Run>>);

        impl FrontAppReader for Asked {
            fn front(&mut self) -> Front {
                self.0.clone()
            }

            fn is_running(&self, run: &Run) -> bool {
                self.1.lock().unwrap().push(*run);
                true
            }
        }

        let follow = Mutex::new(AppFollow::new(Vec::new()));
        let mut reader = Asked(app("browser.exe"), Mutex::new(Vec::new()));
        let start = Instant::now();
        assert!(!look_once(&mut reader, &follow, start));
        assert!(look_once(
            &mut reader,
            &follow,
            start + Duration::from_millis(500)
        ));
        // No other run was there to ask about.
        let run = Run {
            pid: "browser.exe".len() as u32,
            started: 7,
        };
        reader.0 = Front::Passing;
        assert!(!look_once(
            &mut reader,
            &follow,
            start + Duration::from_secs(1)
        ));
        let asked = reader.1.into_inner().unwrap();
        assert!(!asked.is_empty());
        assert!(asked.iter().all(|asked| *asked == run), "{asked:?}");
    }

    #[test]
    fn a_change_lets_go_of_the_keys_and_stops_the_loops() {
        let mut desk = Desk::new("lets-go", &[("game.exe", "mist.yaml")]);
        desk.keep_running();
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.started().len(), 1);
        assert_eq!(desk.background.stopped(), vec![]);

        // Into the game: only releases, the key before its modifier.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.sent()[2..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), farm());

        // Out of it, the same with what the game kept running.
        desk.keep_running();
        assert_eq!(desk.sent()[4..], held());
        assert_eq!(desk.background.started().len(), 2);
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.sent()[6..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), [farm(), farm()].concat());

        // Back in the game nothing goes on by itself.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.sent().len(), 8);
        assert_eq!(desk.background.started().len(), 2);
        assert!(!desk.panel.watches_held_keys());
    }

    #[test]
    fn a_template_that_does_not_fit_leaves_the_chosen_one() {
        let mut desk = Desk::new(
            "does-not-fit",
            &[
                ("game.exe", "mist.yaml"),
                ("wide.exe", "eleven.yaml"),
                ("broken.exe", "broken.yaml"),
                ("gone.exe", "gone.yaml"),
            ],
        );
        // Eleven columns need 800px, and the page has 772px.
        desk.write("eleven.yaml", &columns_template(11));
        desk.write("broken.yaml", "pages: nope\n");
        desk.keep_running();
        let generation = desk.panel.render().generation;
        for program in ["wide.exe", "broken.exe", "gone.exe"] {
            assert!(!desk.go_to(app(program)), "{program}");
            assert_eq!(desk.shown(), Some("mine.yaml"), "{program}");
        }
        // The panel did not even start over.
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);

        // Coming from the game, it is the chosen one that comes back.
        for program in ["wide.exe", "broken.exe", "gone.exe"] {
            assert!(desk.go_to(app("game.exe")), "{program}");
            assert!(desk.go_to(app(program)), "{program}");
            assert_eq!(desk.shown(), Some("mine.yaml"), "{program}");
        }
        desk.assert_chosen_kept();
        assert!(desk.panel.take_startup_errors().is_empty());
    }

    #[test]
    fn without_associations_nothing_changes() {
        let mut desk = Desk::new("without", &[]);
        desk.keep_running();
        let generation = desk.panel.render().generation;
        for front in [app("game.exe"), app("browser.exe"), Front::Desktop] {
            assert!(!desk.go_to(front.clone()), "{front:?}");
        }
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);
        desk.assert_chosen_kept();

        // Nor with the chosen one waiting for a larger display, and the
        // default one on the panel meanwhile.
        desk.write("mine.yaml", &columns_template(11));
        let (panel, _) = Desk::panel(&desk.folders, "builtin:desktop/", "mine.yaml", PANEL_SIZE);
        desk.panel = panel;
        let generation = desk.panel.render().generation;
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("builtin:desktop/"));
        assert_eq!(desk.panel.render().generation, generation);
        desk.assert_chosen_kept();
    }

    #[test]
    fn the_same_template_stops_nothing() {
        let mut desk = Desk::new(
            "same",
            &[
                ("game.exe", "mist.yaml"),
                ("launcher.exe", "mist.yaml"),
                ("editor.exe", "mine.yaml"),
            ],
        );
        // An application with the template the user chose.
        desk.keep_running();
        assert!(!desk.go_to(app("editor.exe")));
        assert!(!desk.go_to(Front::Desktop));
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);

        // Two applications with the same one.
        assert!(desk.go_to(app("launcher.exe")));
        desk.keep_running();
        let (sent, stopped) = (desk.sent(), desk.background.stopped());
        let generation = desk.panel.render().generation;
        assert!(!desk.go_to(app("game.exe")));
        assert!(!desk.go_to(app("launcher.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), sent);
        assert_eq!(desk.background.stopped(), stopped);
        assert!(desk.panel.watches_held_keys());
    }

    #[test]
    fn a_locked_panel_keeps_its_template() {
        let mut desk = Desk::new(
            "locked",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        assert!(desk.go_to(app("game.exe")));
        desk.tap("lock");
        assert!(desk.panel.is_locked());
        // The lock stops what was running, not what is started after it.
        desk.keep_running();
        let (sent, stopped) = (desk.sent(), desk.background.stopped());
        let generation = desk.panel.render().generation;

        for front in [
            app("browser.exe"),
            app("chat.exe"),
            Front::Desktop,
            app("game.exe"),
        ] {
            assert!(!desk.go_to(front.clone()), "{front:?}");
            assert_eq!(desk.shown(), Some("mist.yaml"), "{front:?}");
        }
        assert!(desk.panel.is_locked());
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), sent);
        assert_eq!(desk.background.stopped(), stopped);
        assert!(desk.panel.watches_held_keys());

        // The user's own stays too when the game comes.
        let mut desk = Desk::new("locked-mine", &[("game.exe", "mist.yaml")]);
        desk.tap("lock");
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.panel.is_locked());
    }

    #[test]
    fn unlocking_catches_up() {
        for (test, front, expected) in [
            ("unlock-chat", app("chat.exe"), "chat.yaml"),
            ("unlock-browser", app("browser.exe"), "mine.yaml"),
            ("unlock-desktop", Front::Desktop, "mine.yaml"),
        ] {
            let mut desk = Desk::new(
                test,
                &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
            );
            assert!(desk.go_to(app("game.exe")), "{test}");
            desk.tap("lock");
            assert!(!desk.go_to(front), "{test}");
            desk.keep_running();
            assert_eq!(desk.background.stopped(), vec![], "{test}");

            desk.tap("lock");
            assert!(!desk.panel.is_locked(), "{test}");
            assert_eq!(desk.shown(), Some("mist.yaml"), "{test}");
            assert!(desk.settle(), "{test}");
            assert_eq!(desk.shown(), Some(expected), "{test}");
            assert!(!desk.panel.is_locked(), "{test}");
            // What was running goes with the template it was on.
            assert_eq!(
                desk.sent(),
                [held(), vec![KeyEvent::up(W), KeyEvent::up(SHIFT)]].concat(),
                "{test}"
            );
            assert_eq!(desk.background.stopped(), farm(), "{test}");
            desk.assert_chosen_kept();
        }

        // Unlocked where it was locked, there is nothing to catch up with.
        let mut desk = Desk::new("unlock-same", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.tap("lock");
        desk.tap("lock");
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));
    }

    fn monitor(id: &str, x: i32, width: u32, height: u32, primary: bool) -> MonitorInfo {
        MonitorInfo {
            id: Some(id.to_string()),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
            primary,
        }
    }

    #[test]
    fn a_locked_panel_without_its_display_shows_one_that_fits() {
        const DISPLAY2: &str = r"\\.\DISPLAY2";
        let saved = DisplayPrefs {
            monitor: Some(DISPLAY2.into()),
            full_screen: true,
        };
        let primary = monitor(r"\\.\DISPLAY1", 0, 1920, 1080, true);
        let large = PanelSize {
            width: 2560,
            height: 1440,
        };
        // On its display and locked, with `shown` on it, and then without
        // the display: what is on screen is what is tried first.
        let without_display = |desk: &mut Desk, shown: &str| {
            let (panel, background) = Desk::panel(&desk.folders, shown, "mine.yaml", large);
            desk.panel = panel;
            desk.background = background;
            desk.tap("lock");
            let on_screen = desk.shown().map(str::to_string);
            let follow = follow_with_app(
                &saved,
                std::slice::from_ref(&primary),
                &desk.folders,
                desk.panel.last_template(),
                on_screen.as_deref(),
            );
            assert_eq!(follow.size, PANEL_SIZE);
            desk.panel
                .show_for_display(
                    follow.size,
                    follow.template.name.as_deref(),
                    &follow.template.package,
                )
                .expect("what it gives fits");
            assert_eq!(desk.panel.size(), PANEL_SIZE);
        };
        let mut desk = Desk::new("locked-display", &[]);
        // Twenty columns need 1456px: they fit the display, not the window.
        std::fs::create_dir(desk.root.join("user/big")).unwrap();
        desk.write("big/template.yaml", &columns_template(20).replace(
            "components: [] }",
            "components: [ { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", label: \"Lock\" } ] }",
        ));

        // One that fits the window stays, locked.
        without_display(&mut desk, "mist.yaml");
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.panel.is_locked());
        desk.assert_chosen_kept();

        // One that does not gives way to the user's, which is not locked.
        without_display(&mut desk, "big/");
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.panel.is_locked());
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_mended_template_comes_with_a_reload() {
        let mut desk = Desk::new("mended", &[("game.exe", "fog.yaml")]);
        desk.write("fog.yaml", "pages: nope\n");
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));

        // Mended with the game still in front: the folder is read again.
        desk.write("fog.yaml", KEEPS_RUNNING);
        assert!(!desk.see(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("fog.yaml"));
        desk.assert_chosen_kept();
    }

    // --- The displays, and what waits for the lock ---

    /// The primary display, of 1920×1080, and with `large` another of 2560×1440.
    fn displays(large: bool) -> Vec<MonitorInfo> {
        let display = |id: &str, x, width, height, primary| MonitorInfo {
            id: Some(id.into()),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
            primary,
        };
        let mut all = vec![display(r"\\.\DISPLAY1", 0, 1920, 1080, true)];
        if large {
            all.push(display(LARGE, 1920, 2560, 1440, false));
        }
        all
    }

    const LARGE: &str = r"\\.\DISPLAY2";

    const LARGE_SIZE: PanelSize = PanelSize {
        width: 2560,
        height: 1440,
    };

    fn follow_panel(desk: &mut Desk, large: bool) {
        crate::displays::follow_panel(
            &desk.folders,
            &mut desk.follow.lock().unwrap(),
            &mut desk.panel,
            &displays(large),
        )
        .unwrap();
    }

    #[test]
    fn a_display_that_comes_back_to_a_locked_panel_waits_for_the_lock() {
        let mut desk = Desk::new("held-back", &[]);
        desk.write("big.yaml", &columns_template(20));
        (desk.panel, desk.background) =
            Desk::panel(&desk.folders, "mist.yaml", "big.yaml", PANEL_SIZE);
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        desk.tap("lock");

        // Its display is back, with room for the user's template: locked, the
        // panel only takes the size.
        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(desk.panel.size(), LARGE_SIZE);
        assert!(desk.panel.is_locked() && desk.panel.is_held_back());

        desk.tap("lock");
        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert!(!desk.panel.is_held_back() && !desk.panel.is_for_app());
    }

    #[test]
    fn a_locked_panel_that_changes_nothing_has_nothing_to_catch_up_with() {
        let mut desk = Desk::new("not-held-back", &[]);
        desk.tap("lock");
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.panel.is_locked() && !desk.panel.is_held_back());
    }

    #[test]
    fn the_displays_bring_the_template_of_the_application_and_leaving_takes_it() {
        let mut desk = Desk::new("display-app", &[("game.exe", "big.yaml")]);
        desk.write("big.yaml", &columns_template(20));
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        // Too wide for the window, it waits for its display.
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));

        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert!(desk.panel.is_for_app());
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.panel.is_for_app());

        follow_panel(&mut desk, true);
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.last_template(), Some("mine.yaml"));
    }

    #[test]
    fn a_question_goes_when_its_template_leaves_with_a_picked_display() {
        let resize = |desk: &mut Desk, size| {
            let wanted = desk.follow.lock().unwrap().wanted().map(str::to_string);
            crate::commands::resize_panel(&desk.folders, wanted.as_deref(), &mut desk.panel, size)
                .unwrap();
            desk.settle();
        };
        let mut desk = Desk::new("asked-picked", &[("game.exe", "ten.yaml")]);
        desk.write("ten.yaml", &crate::templates::ten_columns_template());
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        let asked = desk.question();
        assert!(asked.is_some());

        // There is room for the same one: it is still asked.
        resize(&mut desk, LARGE_SIZE);
        assert_eq!(desk.shown(), Some("ten.yaml"));
        assert_eq!(desk.question(), asked);

        let small = PanelSize {
            width: 600,
            height: 400,
        };
        resize(&mut desk, small);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.question(), None);

        // Nothing was answered: the application's is still the one it had.
        resize(&mut desk, PANEL_SIZE);
        assert_eq!(desk.shown(), Some("ten.yaml"));
        assert_eq!(desk.question(), None);
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_question_goes_when_its_template_leaves_with_its_display() {
        let mut desk = Desk::new("asked-display", &[("game.exe", "big.yaml")]);
        desk.write("big.yaml", &columns_template(20));
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        follow_panel(&mut desk, true);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));

        // Another change of the displays, with the same template.
        follow_panel(&mut desk, true);
        assert!(desk.question().is_some());

        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.question(), None);
    }

    #[test]
    fn a_picked_display_is_judged_by_the_chosen_template() {
        let resize = |desk: &mut Desk, size| {
            let wanted = desk.follow.lock().unwrap().wanted().map(str::to_string);
            crate::commands::resize_panel(&desk.folders, wanted.as_deref(), &mut desk.panel, size)
                .map_err(|why| why.told(&desk.folders))
        };
        let small = PanelSize {
            width: 600,
            height: 400,
        };
        let mut desk = Desk::new("picked", &[("game.exe", "ten.yaml")]);
        desk.write("ten.yaml", &crate::templates::ten_columns_template());
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("ten.yaml"));

        // The application's does not fit there, and the user's does.
        assert_eq!(resize(&mut desk, small), Ok(()));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.size(), small);
        assert!(!desk.panel.is_for_app());
        assert_eq!(resize(&mut desk, PANEL_SIZE), Ok(()));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("ten.yaml"));

        // Locked, what is on screen decides.
        desk.write("mine.yaml", &columns_template(3));
        desk.follow.lock().unwrap().set_associations(Vec::new());
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("mine.yaml"));
        let (panel, _) = Desk::panel(&desk.folders, "mist.yaml", "ten.yaml", PANEL_SIZE);
        desk.panel = panel;
        desk.panel.set_for_app(true);
        let refused = resize(&mut desk, small).unwrap_err();
        let said = UiLanguage::English.explain(&Failure::Template(&refused));
        assert!(
            said.starts_with("`ten` does not fit this display: "),
            "{said}"
        );
        desk.tap("lock");
        assert_eq!(resize(&mut desk, small), Err(refused));
        assert_eq!(desk.panel.size(), PANEL_SIZE);

        // Locked, what is on screen has to fit too, and it stays.
        desk.write(
            "wide.yaml",
            &KEEPS_RUNNING.replace("row: 0, col: 1", "row: 0, col: 9"),
        );
        let (panel, _) = Desk::panel(&desk.folders, "wide.yaml", "mine.yaml", PANEL_SIZE);
        desk.panel = panel;
        desk.panel.set_for_app(true);
        desk.tap("lock");
        assert!(resize(&mut desk, small).is_err());
        assert_eq!(desk.shown(), Some("wide.yaml"));
        let (panel, _) = Desk::panel(&desk.folders, "mist.yaml", "mine.yaml", PANEL_SIZE);
        desk.panel = panel;
        desk.panel.set_for_app(true);
        desk.tap("lock");
        assert_eq!(resize(&mut desk, small), Ok(()));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.panel.is_locked());
    }

    #[test]
    fn a_template_that_was_edited_stays_while_no_application_has_one() {
        // The one on screen no longer loads: going from one window to another
        // is no reason to find out.
        let mut desk = Desk::new("edited", &[]);
        desk.write("mine.yaml", "pages: nope");
        let shown = desk.panel.render().generation;
        for front in [app("browser.exe"), app("chat.exe"), Front::Desktop] {
            assert!(!desk.go_to(front));
        }
        assert_eq!(desk.panel.render().generation, shown);

        // Nor with one whose template is not there.
        desk.follow
            .lock()
            .unwrap()
            .set_associations(vec![association("game.exe", "gone.yaml")]);
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.panel.render().generation, shown);
    }

    #[test]
    fn the_application_is_named_only_with_its_template_on_the_panel() {
        let mut follow = AppFollow::new(vec![association("game.exe", "mist.yaml")]);
        let start = Instant::now();
        assert_eq!(app_on_panel(&follow, Some("mist.yaml")), None);
        follow.see(app("game.exe"), true, start);
        follow.see(app("game.exe"), true, start + Duration::from_secs(1));
        assert_eq!(
            app_on_panel(&follow, Some("mist.yaml")).as_deref(),
            Some("game.exe")
        );
        assert_eq!(app_on_panel(&follow, Some("mine.yaml")), None);
        assert_eq!(app_on_panel(&follow, None), None);

        // With another one kept for this run, that is the one it has there.
        let question = follow.ask("chat.yaml", "mist.yaml").unwrap();
        assert!(follow.answer(question.id, true));
        assert_eq!(
            app_on_panel(&follow, Some("chat.yaml")).as_deref(),
            Some("game.exe")
        );
        assert_eq!(app_on_panel(&follow, Some("mist.yaml")), None);
    }

    #[test]
    fn a_template_picked_by_hand_is_not_the_application_s() {
        let mut desk = Desk::new("by-hand", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        assert!(desk.panel.is_for_app());
        let package = desk.folders.read("chat.yaml").unwrap();
        desk.panel.switch_template("chat.yaml", &package).unwrap();
        assert!(!desk.panel.is_for_app());
    }

    // --- The list of Plinth settings ---

    /// The association of `program`, called `label`.
    fn labelled(program: &str, label: &str, template: &str) -> Association {
        Association {
            label: label.into(),
            ..association(program, template)
        }
    }

    /// The row of an application whose template comes up.
    fn row(program: &str, name: &str, key: &str, label: &str) -> ApplicationDto {
        ApplicationDto {
            program: program.into(),
            name: name.into(),
            template: TemplateChoiceDto::named(key, label.into()),
            problem: None,
        }
    }

    /// `answer`, with why it was refused as the error card tells it, in English.
    fn told<T>(answer: Result<T, TemplateRefusal>) -> Result<T, TemplateErrorPayload> {
        answer.map_err(|refusal| StartupError::Template(refusal).card(UiLanguage::English))
    }

    /// `answer`, with what it refuses said in English.
    fn said<T>(answer: Result<T, ApplicationError>) -> Result<T, String> {
        answer.map_err(|error| error.say(UiLanguage::English).message)
    }

    #[test]
    fn why_an_application_has_no_template_is_told_in_the_language_of_plinth() {
        let not_written = StoreError {
            file: APPLICATIONS_FILE,
            problem: StoreProblem::NotWritten("the disk is full".into()),
        };
        for (error, expected) in [
            (
                ApplicationError::NotAProgram("notes.txt".into()),
                "`notes.txt` no es un programa",
            ),
            (
                ApplicationError::Explorer,
                "El Explorador de Windows no puede tener una plantilla",
            ),
            (
                ApplicationError::AlreadyThere("The game".into()),
                "`The game` ya está en la lista",
            ),
            (
                ApplicationError::Store(not_written),
                "No se pudo escribir applications.json: the disk is full",
            ),
        ] {
            assert_eq!(error.say(UiLanguage::Spanish).message, expected);
        }
    }

    #[test]
    fn a_list_of_applications_that_is_not_read_is_told_in_the_language_of_plinth() {
        let desk = Desk::new("not-read-in-spanish", &[]);
        let not_read = StoreError {
            file: APPLICATIONS_FILE,
            problem: StoreProblem::Unreadable("access denied".into()),
        };
        let told = applications_of(
            &desk.folders,
            Err(not_read),
            PANEL_SIZE,
            true,
            UiLanguage::Spanish,
        );
        assert_eq!(
            told.error.as_deref(),
            Some("No se pudo leer applications.json: access denied")
        );
    }

    #[test]
    fn why_a_template_is_not_on_the_panel_is_told_in_the_language_of_plinth() {
        let desk = Desk::new("gone-in-spanish", &[]);
        let told = applications_of(
            &desk.folders,
            Ok(vec![labelled("game.exe", "The game", "gone.yaml")]),
            PANEL_SIZE,
            true,
            UiLanguage::Spanish,
        );
        let gone = "`gone` ya no está en su carpeta";
        let problem = told.applications[0].problem.clone().map(|why| why.message);
        assert_eq!(problem.as_deref(), Some(gone));

        let refused = TemplateRefusal::of(&desk.folders, Some("gone.yaml"), Refusal::Gone);
        let said = ApplicationError::Template(refused)
            .say(UiLanguage::Spanish)
            .message;
        assert_eq!(said, gone);
    }

    /// An `ApplicationsStore` with `all` that cannot be written.
    struct ReadOnly(Vec<Association>);

    impl ApplicationsStore for ReadOnly {
        fn load(&self) -> Result<Vec<Association>, StoreError> {
            Ok(self.0.clone())
        }

        fn save(&self, _all: &[Association]) -> Result<(), StoreError> {
            Err(StoreError {
                file: APPLICATIONS_FILE,
                problem: StoreProblem::NotWritten("the disk is full".into()),
            })
        }
    }

    #[test]
    fn an_application_has_one_template() {
        let desk = Desk::new("one-template", &[]);
        let mut all = vec![
            labelled("game.exe", "The game", "mist.yaml"),
            labelled("chat.exe", "The chat", "chat.yaml"),
        ];

        // One that is there changes its template, and keeps its name and place.
        for (program, template) in [
            ("game.exe", "chat.yaml"),
            ("Game.EXE", "mine.yaml"),
            (r"C:\Games\New folder\Game.exe", "builtin:desktop/"),
        ] {
            assert_eq!(
                set_association(&desk.folders, &mut all, program, "Another name", template),
                Ok(()),
                "{program}"
            );
            assert_eq!(
                all,
                [
                    labelled("game.exe", "The game", template),
                    labelled("chat.exe", "The chat", "chat.yaml"),
                ],
                "{program}"
            );
        }

        // A new one goes last.
        assert_eq!(
            set_association(&desk.folders, &mut all, "App.exe", "An app", "mist.yaml"),
            Ok(())
        );
        assert_eq!(
            all,
            [
                labelled("game.exe", "The game", "builtin:desktop/"),
                labelled("chat.exe", "The chat", "chat.yaml"),
                labelled("app.exe", "An app", "mist.yaml"),
            ]
        );

        // A file that is there already is told, by the name it has there.
        for path in [
            r"C:\Games\Game.exe",
            r"D:\Somewhere else\GAME.EXE",
            "game.exe",
        ] {
            assert_eq!(
                said(chosen_file(
                    Path::new(path),
                    "As its file says".into(),
                    &all
                )),
                Err("`The game` is already in the list".to_string()),
                "{path}"
            );
        }
        assert_eq!(
            chosen_file(
                Path::new(r"C:\Games\Enshrouded\Enshrouded.exe"),
                "Enshrouded".into(),
                &all
            ),
            Ok(OpenApplicationDto {
                program: "enshrouded.exe".into(),
                name: "Enshrouded".into(),
                title: String::new(),
            })
        );
    }

    #[test]
    fn a_template_serves_several() {
        let desk = Desk::new("several", &[]);
        let mut all = Vec::new();
        for (program, name) in [("game.exe", "The game"), ("chat.exe", "The chat")] {
            assert_eq!(
                set_association(&desk.folders, &mut all, program, name, "mist.yaml"),
                Ok(())
            );
        }
        assert_eq!(
            applications_of(
                &desk.folders,
                Ok(all),
                PANEL_SIZE,
                true,
                UiLanguage::English
            )
            .applications,
            [
                row("game.exe", "The game", "mist.yaml", "mist"),
                row("chat.exe", "The chat", "mist.yaml", "mist"),
            ]
        );
    }

    #[test]
    fn what_cannot_have_a_template_is_refused() {
        let desk = Desk::new("refused", &[]);
        desk.write("broken.yaml", "pages: nope\n");
        let before = vec![labelled("game.exe", "The game", "mist.yaml")];
        let mut all = before.clone();
        let mut set = |program: &str, template: &str| {
            let answer = set_association(&desk.folders, &mut all, program, "A name", template);
            (said(answer), all.clone())
        };

        for program in ["explorer.exe", r"C:\Windows\Explorer.EXE"] {
            assert_eq!(
                set(program, "mist.yaml"),
                (
                    Err("Windows Explorer cannot have a template".to_string()),
                    before.clone()
                ),
                "{program}"
            );
            assert_eq!(
                said(chosen_file(
                    Path::new(program),
                    "Windows Explorer".into(),
                    &before
                )),
                Err("Windows Explorer cannot have a template".to_string()),
                "{program}"
            );
        }
        for program in ["", r"C:\Games\"] {
            assert_eq!(
                set(program, "mist.yaml"),
                (Err(format!("`{program}` is not a program")), before.clone())
            );
        }
        // Neither a new one nor one that is there takes a template that is not.
        for (key, label) in [
            ("gone.yaml", "gone"),
            ("builtin:gone/", "gone/"),
            ("builtin:mist.yaml", "mist"),
            ("../builtin/desktop/", "../builtin/desktop/"),
        ] {
            for program in ["game.exe", "chat.exe"] {
                assert_eq!(
                    set(program, key),
                    (
                        Err(format!("`{label}` is no longer in its folder")),
                        before.clone()
                    ),
                    "{program}, {key}"
                );
            }
        }

        // One that does not load is there: its problem is told in the list.
        assert_eq!(
            set("game.exe", "broken.yaml"),
            (
                Ok(()),
                vec![labelled("game.exe", "The game", "broken.yaml")]
            )
        );
    }

    #[test]
    fn removing_takes_only_that_one() {
        let mut all = vec![
            labelled("game.exe", "The game", "mist.yaml"),
            labelled("chat.exe", "The chat", "mist.yaml"),
        ];
        assert_eq!(remove_association(&mut all, "other.exe"), Ok(()));
        assert_eq!(all.len(), 2);
        assert_eq!(remove_association(&mut all, "Game.exe"), Ok(()));
        assert_eq!(all, [labelled("chat.exe", "The chat", "mist.yaml")]);
        assert_eq!(remove_association(&mut all, "game.exe"), Ok(()));
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn a_refused_save_changes_nothing() {
        let desk = Desk::new("refused-save", &[("game.exe", "mist.yaml")]);
        let before = vec![association("game.exe", "mist.yaml")];
        let followed = || desk.follow.lock().unwrap().associations().to_vec();

        let refused = change_associations(&ReadOnly(before.clone()), &desk.follow, |all| {
            set_association(&desk.folders, all, "game.exe", "The game", "chat.yaml")
        })
        .unwrap_err()
        .say(UiLanguage::English)
        .message;
        assert!(refused.ends_with("the disk is full"), "{refused}");
        assert_eq!(followed(), before);

        // Nor does a change that is refused, whatever it did first.
        let store = InMemoryApplications::new(before.clone());
        assert_eq!(
            change_associations(&store, &desk.follow, |all| {
                all.clear();
                Err(ApplicationError::Explorer)
            }),
            Err(ApplicationError::Explorer)
        );
        assert_eq!(store.saves(), 0);
        assert_eq!(store.load().unwrap(), before);
        assert_eq!(followed(), before);
    }

    #[test]
    fn a_change_is_made_on_what_is_kept_now() {
        // The file was mended by hand with Plinth open: it has another game.
        let desk = Desk::new("kept-now", &[("game.exe", "mist.yaml")]);
        let store = InMemoryApplications::new(vec![
            labelled("other.exe", "The other", "mine.yaml"),
            labelled("game.exe", "The game", "mist.yaml"),
        ]);

        assert_eq!(
            change_associations(&store, &desk.follow, |all| {
                set_association(&desk.folders, all, "chat.exe", "The chat", "chat.yaml")
            }),
            Ok(())
        );
        let expected = [
            labelled("other.exe", "The other", "mine.yaml"),
            labelled("game.exe", "The game", "mist.yaml"),
            labelled("chat.exe", "The chat", "chat.yaml"),
        ];
        assert_eq!(store.saves(), 1);
        assert_eq!(store.load().unwrap(), expected);
        assert_eq!(desk.follow.lock().unwrap().associations(), expected);
    }

    #[test]
    fn the_reason_of_each_problem_is_told() {
        let desk = Desk::new("problems", &[]);
        let shared_cell = KEEPS_RUNNING.replace(
            "position: { row: 0, col: 1 }",
            "position: { row: 0, col: 0 }",
        );
        desk.write("broken.yaml", &shared_cell);
        desk.write("eleven.yaml", &columns_template(11));
        std::fs::create_dir(desk.root.join("user/empty")).unwrap();
        std::fs::write(desk.root.join("user/binary.yaml"), [0xff, 0xfe, 0x00]).unwrap();
        let all = vec![
            labelled("z.exe", "Fits", "mist.yaml"),
            labelled("broken.exe", "Broken", "broken.yaml"),
            labelled("wide.exe", "Wide", "eleven.yaml"),
            labelled("gone.exe", "Gone", "gone.yaml"),
            labelled("empty.exe", "Empty", "empty/"),
            labelled("old.exe", "Old", "builtin:old/"),
            labelled("a.exe", "Built in", "builtin:desktop/"),
            labelled("binary.exe", "Binary", "binary.yaml"),
        ];

        let told = applications_of(
            &desk.folders,
            Ok(all.clone()),
            PANEL_SIZE,
            true,
            UiLanguage::English,
        );
        assert!(told.supported);
        assert_eq!(told.error, None);
        let problem_of = |told: &ApplicationsDto, program: &str| {
            let row = told.applications.iter().find(|a| a.program == program);
            let problem = row.expect("it is in the list").problem.clone();
            problem.map(|why| {
                assert_eq!(why.original, None, "{program}: it is in English already");
                why.message
            })
        };

        // In the order they are kept, as the tray calls each template.
        let listed: Vec<_> = told
            .applications
            .iter()
            .map(|a| ApplicationDto {
                problem: None,
                ..a.clone()
            })
            .collect();
        assert_eq!(
            listed,
            [
                row("z.exe", "Fits", "mist.yaml", "mist"),
                row("broken.exe", "Broken", "broken.yaml", "broken"),
                row("wide.exe", "Wide", "eleven.yaml", "eleven"),
                row("gone.exe", "Gone", "gone.yaml", "gone"),
                row("empty.exe", "Empty", "empty/", "empty/"),
                row("old.exe", "Old", "builtin:old/", "old/"),
                row("a.exe", "Built in", "builtin:desktop/", "desktop/"),
                row("binary.exe", "Binary", "binary.yaml", "binary"),
            ]
        );

        for (program, problem) in [
            ("z.exe", None),
            ("a.exe", None),
            (
                "broken.exe",
                Some("components `run` and `farm` share a cell on page main"),
            ),
            ("gone.exe", Some("`gone` is no longer in its folder")),
            ("empty.exe", Some("`empty/` is no longer in its folder")),
            ("old.exe", Some("`old/` is no longer in its folder")),
        ] {
            assert_eq!(problem_of(&told, program).as_deref(), problem, "{program}");
        }
        // The words of the error card, as they are.
        let does_not_fit = problem_of(&told, "wide.exe").expect("eleven columns do not fit");
        assert!(
            does_not_fit.starts_with("`eleven` does not fit this display: "),
            "{does_not_fit}"
        );
        // One that is there and cannot be read is not gone.
        let unread = problem_of(&told, "binary.exe").expect("it cannot be read");
        assert!(!unread.contains("no longer in its folder"), "{unread}");

        // On a larger panel the wide one fits.
        let told = applications_of(
            &desk.folders,
            Ok(all),
            LARGE_SIZE,
            true,
            UiLanguage::English,
        );
        assert_eq!(problem_of(&told, "wide.exe"), None);
    }

    /// The template of an application that does not load, and one given to it
    /// that does not, with Plinth in Spanish.
    #[test]
    fn a_template_that_does_not_load_is_told_with_its_original() {
        let desk = Desk::new("told-in-spanish", &[]);
        desk.write("broken.yaml", "pages: [\n");
        let told = applications_of(
            &desk.folders,
            Ok(vec![labelled("game.exe", "The game", "broken.yaml")]),
            PANEL_SIZE,
            true,
            UiLanguage::Spanish,
        );
        let problem = told.applications[0].problem.clone().expect("it is broken");
        assert_eq!(
            problem.message,
            "el archivo no es YAML válido: hay un error en la línea 2, columna 1"
        );
        let original = problem.original.expect("it is said in Spanish");
        assert!(original.starts_with("invalid YAML: "), "{original}");

        let refused = ApplicationError::Template(TemplateRefusal::of(
            &desk.folders,
            Some("broken.yaml"),
            Refusal::DidNotLoad(plinth_application::TemplateError::Missing { field: "id".into() }),
        ));
        assert_eq!(
            refused.say(UiLanguage::Spanish),
            ReasonDto {
                message: "`broken` no se cargó: falta `id`".into(),
                original: Some("missing `id`".into()),
            }
        );
    }

    #[test]
    fn a_system_that_is_not_followed_is_told() {
        let desk = Desk::new("not-followed", &[]);
        assert_eq!(
            applications_of(
                &desk.folders,
                Ok(Vec::new()),
                PANEL_SIZE,
                false,
                UiLanguage::English
            ),
            ApplicationsDto {
                supported: false,
                applications: Vec::new(),
                error: None,
            }
        );
    }

    #[test]
    fn the_open_ones_leave_out_those_in_the_list() {
        let open = |program: &str, label: &str, title: &str| OpenApp {
            app: AppName::new(program).unwrap(),
            label: label.into(),
            title: title.into(),
        };
        let all = [
            labelled("game.exe", "Browser", "mist.yaml"),
            labelled("closed.exe", "Closed", "mist.yaml"),
        ];
        let running = vec![
            open("browser.exe", "Browser", "A page"),
            open("Game.exe", "The game", "Level 3"),
            open("notes.exe", "Notes", "Untitled"),
        ];
        let dto = |program: &str, name: &str, title: &str| OpenApplicationDto {
            program: program.into(),
            name: name.into(),
            title: title.into(),
        };

        // The program tells them apart, not what they are called.
        assert_eq!(
            open_ones(running.clone(), &all),
            [
                dto("browser.exe", "Browser", "A page"),
                dto("notes.exe", "Notes", "Untitled"),
            ]
        );
        assert_eq!(open_ones(running, &[]).len(), 3);
        assert_eq!(open_ones(Vec::new(), &all), []);
    }

    #[test]
    fn a_change_for_the_app_in_use_shows_at_once() {
        let mut desk = Desk::new("at-once", &[]);
        let store = InMemoryApplications::new(Vec::new());
        assert!(!desk.go_to(app("game.exe")));
        desk.keep_running();
        let give = |desk: &Desk, program: &str, template: &str| {
            change_associations(&store, &desk.follow, |all| {
                set_association(&desk.folders, all, program, "A name", template)
            })
        };

        // One for another application changes nothing here.
        assert_eq!(give(&desk, "chat.exe", "chat.yaml"), Ok(()));
        assert!(!desk.settle());
        assert_eq!(desk.sent(), held());

        // Added, with the game in front all along: what was running stops.
        assert_eq!(give(&desk, "game.exe", "mist.yaml"), Ok(()));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(desk.sent()[2..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), farm());

        // Changed.
        assert_eq!(give(&desk, "game.exe", "chat.yaml"), Ok(()));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("chat.yaml"));

        // Removed, the user's comes back.
        assert_eq!(
            change_associations(&store, &desk.follow, |all| remove_association(
                all, "game.exe"
            )),
            Ok(())
        );
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("mine.yaml"));
        desk.assert_chosen_kept();
    }

    #[test]
    fn an_invalid_file_is_told_and_not_written() {
        let desk = Desk::new("invalid-file", &[("game.exe", "mist.yaml")]);
        let data = desk.root.join("data");
        std::fs::create_dir(&data).unwrap();
        let store = FsApplicationsStore::in_dir(&DataDir::test(&data).unwrap());
        let file = data.join(APPLICATIONS_FILE);
        const INVALID: &str = "{ \"applications\": [ ";
        std::fs::write(&file, INVALID).unwrap();
        let why = store.load().unwrap_err().to_string();
        assert!(why.starts_with("applications.json is not valid: "), "{why}");

        let told = applications_of(
            &desk.folders,
            store.load(),
            PANEL_SIZE,
            true,
            UiLanguage::English,
        );
        assert!(told.supported);
        assert_eq!(told.applications, []);
        let error = told.error.expect("the file is not valid");
        assert!(error.ends_with(&why), "{error}");

        let mut changed = false;
        let refused = change_associations(&store, &desk.follow, |_| {
            changed = true;
            Ok(())
        })
        .unwrap_err()
        .say(UiLanguage::English)
        .message;
        assert!(refused.ends_with(&why), "{refused}");
        assert!(!changed, "there was nothing to change");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), INVALID);
        assert_eq!(
            desk.follow.lock().unwrap().associations(),
            [association("game.exe", "mist.yaml")]
        );

        // Mended by hand with Plinth open, it is taken.
        std::fs::write(&file, "{ \"applications\": [] }").unwrap();
        assert_eq!(
            change_associations(&store, &desk.follow, |all| {
                set_association(&desk.folders, all, "chat.exe", "The chat", "chat.yaml")
            }),
            Ok(())
        );
        assert_eq!(
            store.load().unwrap(),
            [labelled("chat.exe", "The chat", "chat.yaml")]
        );
    }

    #[test]
    fn the_window_gets_the_fields_it_reads() {
        let told = ApplicationsDto {
            supported: true,
            applications: vec![row("game.exe", "The game", "mist/", "mist/")],
            error: None,
        };
        assert_eq!(
            serde_json::to_value(told).unwrap(),
            serde_json::json!({
                "supported": true,
                "applications": [{
                    "program": "game.exe",
                    "name": "The game",
                    // A template says more of itself now, but not here.
                    "template": {
                        "key": "mist/", "label": "mist/",
                        "game": "", "applications": [], "problem": null,
                    },
                    "problem": null,
                }],
                "error": null,
            })
        );
        let open = OpenApplicationDto {
            program: "game.exe".into(),
            name: "The game".into(),
            title: "Level 3".into(),
        };
        assert_eq!(
            serde_json::to_value(open).unwrap(),
            serde_json::json!({ "program": "game.exe", "name": "The game", "title": "Level 3" })
        );
    }

    #[test]
    fn a_locked_panel_without_room_takes_the_template_of_the_application() {
        let mut desk = Desk::new("locked-no-room", &[("chat.exe", "chat.yaml")]);
        desk.write(
            "big.yaml",
            &KEEPS_RUNNING.replace("row: 0, col: 1", "row: 0, col: 19"),
        );
        (desk.panel, desk.background) =
            Desk::panel(&desk.folders, "big.yaml", "mine.yaml", LARGE_SIZE);
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        desk.panel.set_for_app(true);
        desk.tap("lock");
        assert!(desk.see(app("chat.exe")));
        assert!(!desk.settle());

        // Its display is gone, and with it the lock: the panel shows what is
        // in front now, with nothing left to catch up with.
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(!desk.panel.is_locked() && !desk.panel.is_held_back());
        assert!(desk.panel.is_for_app());
    }

    #[test]
    fn a_chosen_template_that_could_not_come_back_is_waited_for() {
        let mut desk = Desk::new("waited", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.write("mine.yaml", "pages: nope");
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("builtin:desktop/"));

        // Mended, a reload brings it.
        assert!(!desk.settle());
        desk.write("mine.yaml", KEEPS_RUNNING);
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.panel.is_for_app());
        desk.assert_chosen_kept();
    }

    // --- A template picked by hand ---

    /// The question of `game.exe`, which uses `mist.yaml` and has it on the
    /// panel, about `asked`.
    fn about(question: &Question, asked: &str) -> Question {
        Question {
            id: question.id,
            app: "game.exe".into(),
            uses: "mist.yaml".into(),
            on_panel: "mist.yaml".into(),
            asked: asked.into(),
        }
    }

    /// In the game, with its template on its second page, keys held and a
    /// loop going.
    fn playing(test: &str) -> Desk {
        let mut desk = Desk::new(test, &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.keep_running();
        desk.panel.navigate(&NavIntentDto::NextPage).unwrap();
        desk.assert_playing();
        desk
    }

    impl Desk {
        /// Everything is still as [`playing`] left it.
        fn assert_playing(&self) {
            assert_eq!(self.shown(), Some("mist.yaml"));
            assert_eq!(self.panel.render().view.location.page_index, 1);
            assert_eq!(self.sent(), held());
            assert!(self.panel.watches_held_keys());
            assert_eq!(self.background.started().len(), 1);
            assert_eq!(self.background.stopped(), vec![]);
            assert!(self.panel.is_for_app());
            self.assert_chosen_kept();
        }
    }

    #[test]
    fn a_pick_in_an_app_asks_and_changes_nothing() {
        let mut desk = playing("asks");
        let generation = desk.panel.render().generation;
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        let first = desk.question().expect("it asks");
        assert_eq!(first, about(&first, "chat.yaml"));
        desk.assert_playing();
        assert_eq!(desk.panel.render().generation, generation);

        // Another one, the user's own: the last is the one asked.
        assert_eq!(desk.pick("mine.yaml"), Ok(Picked::Asked));
        let last = desk.question().expect("it asks");
        assert_eq!(last, about(&last, "mine.yaml"));
        assert_ne!(last.id, first.id);

        // Nor does the panel change while it waits, whatever settles it.
        assert!(!desk.settle());
        desk.assert_playing();
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.question(), Some(last));
    }

    #[test]
    fn a_pick_asks_too_with_the_chosen_one_as_the_app_s() {
        let mut desk = Desk::new("asks-same", &[("game.exe", "mine.yaml")]);
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        let question = desk.question().expect("it asks");
        assert_eq!(question.uses, "mine.yaml");
        assert_eq!(question.on_panel, "mine.yaml");
        assert_eq!(desk.shown(), Some("mine.yaml"));

        // Changed and left, the one the user chose is the same as ever.
        assert!(desk.answer(true));
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        desk.assert_chosen_kept();
    }

    #[test]
    fn keeping_leaves_all_as_it_was() {
        let mut desk = playing("keeping");
        let generation = desk.panel.render().generation;
        // With no question, the one the application has there is no news.
        assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Same));
        assert_eq!(desk.question(), None);

        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        assert!(!desk.answer(false));
        assert_eq!(desk.question(), None);
        desk.assert_playing();

        // Picking the one that is there is another way to keep it.
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Same));
        assert_eq!(desk.question(), None);
        assert!(!desk.settle());
        desk.assert_playing();
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.follow.lock().unwrap().wanted(), Some("mist.yaml"));
    }

    #[test]
    fn changing_does_not_save_the_choice() {
        let mut desk = playing("changing");
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        assert!(desk.answer(true));
        assert_eq!(desk.question(), None);
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(desk.panel.is_for_app());
        // What was running goes with the template it was on: only releases.
        assert_eq!(desk.sent()[2..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), farm());
        desk.assert_chosen_kept();

        // It is the one the application has there now.
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Same));
        assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Asked));
        let question = desk.question().expect("it asks");
        assert_eq!(question.uses, "mist.yaml");
        assert_eq!(question.on_panel, "chat.yaml");
        assert_eq!(question.asked, "mist.yaml");
        assert!(!desk.answer(false));

        // Out, the user's; back in the same run, the one kept.
        assert!(desk.go_to(app("browser.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("chat.yaml"));

        // Opened again, its own.
        let again = Front::App(FrontApp {
            name: AppName::new("game.exe").unwrap(),
            run: Run {
                pid: 99,
                started: 8,
            },
        });
        assert!(desk.go_to(again));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(
            desk.follow.lock().unwrap().associations(),
            [association("game.exe", "mist.yaml")]
        );
        desk.assert_chosen_kept();
    }

    // --- The panel taken off this computer ---

    #[test]
    fn off_a_pick_does_not_ask() {
        let mut desk = playing("off-pick");
        desk.write("broken.yaml", "pages: nope\n");
        // On, it asks; and off, what it asked no longer waits for anybody.
        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Asked));
        assert!(desk.question().is_some());
        desk.panel.set_on_screen(false);

        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Put));

        assert_eq!(desk.question(), None);
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert_eq!(desk.panel.last_template(), Some("chat.yaml"));
        let saved = desk.panel.config().load().unwrap();
        assert_eq!(saved.last_template.as_deref(), Some("chat.yaml"));

        // One that does not load is still refused, and changes nothing.
        assert!(desk.pick("broken.yaml").is_err());
        assert_eq!(desk.question(), None);
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert_eq!(desk.panel.last_template(), Some("chat.yaml"));

        // The application in use is not followed: what was picked stays.
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("chat.yaml"));
    }

    /// Nobody could unlock it, so it takes a pick; and back it follows what is in
    /// use, as one that was never locked.
    #[test]
    fn off_a_panel_that_was_locked_takes_a_pick() {
        let mut desk = playing("off-locked");
        desk.tap("lock");
        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Locked));

        desk.panel.set_on_screen(false);
        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Put));
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(!desk.settle(), "it follows nothing meanwhile");

        assert!(!desk.go_to(Front::Desktop));
        desk.panel.set_on_screen(true);
        follow_panel(&mut desk, false);
        desk.settle();
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(!desk.panel.is_locked());
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
    }

    /// What the lock kept waiting comes when the panel is back, not before.
    #[test]
    fn off_what_the_lock_kept_waiting_comes_with_the_panel() {
        let mut desk = Desk::new("off-held-back", &[]);
        desk.write("big.yaml", &columns_template(20));
        (desk.panel, desk.background) =
            Desk::panel(&desk.folders, "mist.yaml", "big.yaml", PANEL_SIZE);
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        desk.tap("lock");
        follow_panel(&mut desk, true);
        assert!(desk.panel.is_held_back());

        desk.panel.set_on_screen(false);
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));

        desk.panel.set_on_screen(true);
        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert!(!desk.panel.is_locked() && !desk.panel.is_held_back());
    }

    #[test]
    fn off_the_displays_do_not_bring_the_one_of_the_application() {
        let mut desk = playing("off-displays");
        desk.panel.set_on_screen(false);
        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Put));

        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("chat.yaml"));
        assert!(!desk.panel.is_for_app());

        desk.panel.set_on_screen(true);
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mist.yaml"));
    }

    #[test]
    fn turned_off_it_takes_back_what_it_asked() {
        let mut desk = playing("off-asked");
        assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Asked));
        desk.panel.set_on_screen(false);

        assert!(!desk.settle());

        assert_eq!(desk.question(), None);
        assert_eq!(desk.shown(), Some("mist.yaml"));
        // Nor is it asked again as it comes back.
        desk.panel.set_on_screen(true);
        desk.settle();
        assert_eq!(desk.question(), None);
        assert_eq!(desk.shown(), Some("mist.yaml"));
    }

    #[test]
    fn on_again_it_has_the_one_of_the_application() {
        // The displays are followed first, as when it is turned on, or not.
        for follows_displays in [true, false] {
            let turn_on = |desk: &mut Desk| {
                desk.panel.set_on_screen(true);
                if follows_displays {
                    follow_panel(desk, false);
                }
                desk.settle();
            };
            let mut desk = playing(&format!("on-again-{follows_displays}"));
            desk.panel.set_on_screen(false);
            assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Put));

            turn_on(&mut desk);
            assert_eq!(desk.shown(), Some("mist.yaml"));
            assert_eq!(desk.question(), None);
            // The one picked is the user's own, and comes back after the game.
            assert_eq!(desk.panel.last_template(), Some("chat.yaml"));
            assert!(desk.go_to(Front::Desktop));
            assert_eq!(desk.shown(), Some("chat.yaml"));

            // An application that comes while it is off waits for it too.
            desk.panel.set_on_screen(false);
            assert!(!desk.go_to(app("game.exe")));
            assert_eq!(desk.shown(), Some("chat.yaml"));
            turn_on(&mut desk);
            assert_eq!(desk.shown(), Some("mist.yaml"));
            // On, a pick asks again.
            assert_eq!(told(desk.pick("chat.yaml")), Ok(Picked::Asked));

            // Without an application in use, the one picked is the one there is.
            desk.panel.set_on_screen(false);
            assert!(!desk.go_to(Front::Desktop));
            assert_eq!(told(desk.pick("mine.yaml")), Ok(Picked::Put));
            turn_on(&mut desk);
            assert_eq!(desk.shown(), Some("mine.yaml"));
        }
    }

    #[test]
    fn a_pick_that_does_not_load_is_refused_without_asking() {
        let mut desk = playing("pick-refused");
        let eleven = columns_template(11);
        desk.write("eleven.yaml", &eleven);
        desk.write(
            "broken.yaml",
            &KEEPS_RUNNING.replace("row: 0, col: 1", "row: 0, col: 0"),
        );
        let does_not_fit = "`eleven` does not fit this display: its buttons need 800 pixels \
                            of width, and there are 772 next to the sidebar";
        let refusals = [
            (
                "broken",
                "components `run` and `farm` share a cell on page main".to_string(),
            ),
            ("eleven", does_not_fit.to_string()),
            ("gone", "`gone` is no longer in its folder".to_string()),
        ];
        for (name, message) in &refusals {
            assert_eq!(
                told(desk.pick(&format!("{name}.yaml"))),
                Err(TemplateErrorPayload {
                    name: name.to_string(),
                    message: message.clone(),
                    original: None,
                    deleting: None,
                })
            );
            assert_eq!(desk.question(), None, "{name}");
            desk.assert_playing();
        }

        // One that waits for its answer is still the one asked.
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        let waiting = desk.question();
        assert!(desk.pick("broken.yaml").is_err());
        assert_eq!(desk.question(), waiting);

        // Without an application, the same words.
        assert!(desk.go_to(Front::Desktop));
        for (name, message) in &refusals {
            let refused = told(desk.pick(&format!("{name}.yaml"))).unwrap_err();
            assert_eq!((&refused.name[..], &refused.message), (*name, message));
            assert_eq!(desk.shown(), Some("mine.yaml"), "{name}");
        }
        desk.assert_chosen_kept();
    }

    #[test]
    fn without_an_app_a_pick_is_as_before() {
        // Nothing in use, an application without a template, and one whose
        // template could not be put.
        for (test, front) in [
            ("pick-desktop", None),
            ("pick-browser", Some(app("browser.exe"))),
            ("pick-wide", Some(app("wide.exe"))),
        ] {
            let mut desk = Desk::new(
                test,
                &[("game.exe", "mist.yaml"), ("wide.exe", "eleven.yaml")],
            );
            desk.write("eleven.yaml", &columns_template(11));
            if let Some(front) = front {
                assert!(!desk.go_to(front), "{test}");
            }
            desk.keep_running();
            for (saves, key) in [(1, "chat.yaml"), (2, "mist.yaml")] {
                assert_eq!(desk.pick(key), Ok(Picked::Put), "{test}");
                assert_eq!(desk.question(), None, "{test}");
                assert_eq!(desk.shown(), Some(key), "{test}");
                assert_eq!(desk.panel.last_template(), Some(key), "{test}");
                assert_eq!(desk.panel.config().saves(), saves, "{test}");
                let saved = desk.panel.config().load().unwrap();
                assert_eq!(saved.last_template.as_deref(), Some(key), "{test}");
                assert!(!desk.panel.is_for_app(), "{test}");
                assert_eq!(desk.background.stopped(), farm(), "{test}");
            }
            // The user's from now on: nothing takes it back.
            assert!(!desk.settle(), "{test}");
            assert_eq!(desk.shown(), Some("mist.yaml"), "{test}");

            // The one that is there starts over, as it always did.
            let generation = desk.panel.render().generation;
            assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Put), "{test}");
            assert_ne!(desk.panel.render().generation, generation, "{test}");
        }
    }

    #[test]
    fn a_locked_panel_refuses_every_pick() {
        for (test, front, shown, unlocked) in [
            (
                "pick-locked-app",
                app("game.exe"),
                "mist.yaml",
                Picked::Asked,
            ),
            (
                "pick-locked-none",
                app("browser.exe"),
                "mine.yaml",
                Picked::Put,
            ),
        ] {
            let mut desk = Desk::new(test, &[("game.exe", "mist.yaml")]);
            desk.write("broken.yaml", "pages: nope\n");
            desk.go_to(front);
            desk.tap("lock");
            desk.keep_running();
            let generation = desk.panel.render().generation;

            // One that loads, those that do not, and the one that is there:
            // none is even read.
            for key in ["chat.yaml", "broken.yaml", "gone.yaml", shown] {
                assert_eq!(desk.pick(key), Ok(Picked::Locked), "{test}, {key}");
                assert_eq!(desk.question(), None, "{test}, {key}");
                assert_eq!(desk.shown(), Some(shown), "{test}, {key}");
                assert!(desk.panel.is_locked(), "{test}, {key}");
            }
            assert_eq!(desk.panel.render().generation, generation, "{test}");
            assert_eq!(desk.sent(), held(), "{test}");
            assert_eq!(desk.background.stopped(), vec![], "{test}");
            desk.assert_chosen_kept();

            desk.tap("lock");
            assert_eq!(desk.pick("chat.yaml"), Ok(unlocked), "{test}");
            assert_eq!(desk.question().is_some(), unlocked == Picked::Asked);
        }
    }

    #[test]
    fn a_question_answered_on_a_locked_panel_waits_for_the_lock() {
        let mut desk = Desk::new("answer-locked", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        let asked = desk.question();
        desk.tap("lock");
        // Locked, another pick does not take the place of the one asked.
        assert_eq!(desk.pick("mine.yaml"), Ok(Picked::Locked));
        assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Locked));
        assert_eq!(desk.question(), asked);

        assert!(!desk.answer(true));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.panel.is_locked());
        desk.tap("lock");
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("chat.yaml"));
        desk.assert_chosen_kept();
    }

    #[test]
    fn the_panel_gets_the_question_with_labels() {
        let question = Question {
            id: 3,
            app: "The game".into(),
            uses: "mist/".into(),
            on_panel: "builtin:desktop/".into(),
            asked: "raid.yaml".into(),
        };
        // None of the three says its title, so they go by their names, as before.
        let dto = QuestionDto::of(&question, &no_folders(), UiLanguage::English);
        assert_eq!(
            dto,
            QuestionDto {
                id: 3,
                app: "The game".into(),
                uses: "mist/".into(),
                on_panel: "desktop/".into(),
                asked: "raid".into(),
            }
        );
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            serde_json::json!({
                "id": 3,
                "app": "The game",
                "uses": "mist/",
                "onPanel": "desktop/",
                "asked": "raid",
            })
        );
    }

    #[test]
    fn the_question_says_the_titles() {
        let desk = Desk::new("question-titles", &[]);
        let with = |name: &str| titled(&columns_template(3), name);
        std::fs::write(
            desk.root.join("builtin/desktop/template.yaml"),
            with("{ en: Desktop, es: Escritorio }"),
        )
        .unwrap();
        desk.write("mist.yaml", &with("Niebla"));
        let question = Question {
            id: 3,
            app: "The game".into(),
            uses: "mist.yaml".into(),
            on_panel: "builtin:desktop/".into(),
            asked: "chat.yaml".into(),
        };
        for (language, desktop) in [
            (UiLanguage::English, "Desktop"),
            (UiLanguage::Spanish, "Escritorio"),
        ] {
            assert_eq!(
                QuestionDto::of(&question, &desk.folders, language),
                QuestionDto {
                    id: 3,
                    app: "The game".into(),
                    uses: "Niebla".into(),
                    on_panel: desktop.into(),
                    // It does not say it.
                    asked: "chat".into(),
                }
            );
        }
    }

    #[test]
    fn an_application_says_the_title_of_its_template() {
        let desk = Desk::new("application-titles", &[]);
        let broken = "metadata: { name: { en: Raid, es: Banda } }\npages: 3\n";
        desk.write("mist.yaml", &titled(&columns_template(3), "Niebla"));
        desk.write("broken.yaml", broken);
        let list = applications_of(
            &desk.folders,
            Ok(vec![
                labelled("game.exe", "The game", "mist.yaml"),
                labelled("chat.exe", "The chat", "chat.yaml"),
                labelled("raid.exe", "The raid", "broken.yaml"),
            ]),
            PANEL_SIZE,
            true,
            UiLanguage::Spanish,
        );
        let named = list.applications.iter().map(|one| &one.template);
        let labels: Vec<_> = named
            .map(|one| (one.key.as_str(), one.label.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                ("mist.yaml", "Niebla"),
                ("chat.yaml", "chat"),
                ("broken.yaml", "Banda")
            ]
        );
    }

    // --- A template that comes back as it was left ---

    impl Desk {
        /// Goes to the second page of the template on the panel.
        fn next_page(&mut self) {
            self.panel.navigate(&NavIntentDto::NextPage).unwrap();
            assert_eq!(self.page(), 1);
        }

        fn page(&self) -> usize {
            self.panel.render().view.location.page_index
        }

        /// Answers the question that waits with [`answer_on`], and puts the
        /// panel up to date: whether it changed.
        fn answer_and_forget(&mut self, change: bool) -> bool {
            let id = self.question().expect("a question waits").id;
            assert!(self.answer_question(id, change));
            self.settle()
        }

        fn answer_question(&mut self, id: u64, change: bool) -> bool {
            let mut follow = self.follow.lock().unwrap();
            answer_on(&mut follow, &mut self.panel, id, change)
        }
    }

    #[test]
    fn each_template_comes_back_on_the_page_it_was_left_on() {
        let mut desk = Desk::new("comes-back", &[("game.exe", "mist.yaml")]);
        desk.next_page();
        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));
        desk.next_page();

        // The one the user chose too, which comes back by itself.
        assert!(desk.go_to(Front::Desktop));
        assert_eq!((desk.shown(), desk.page()), (Some("mine.yaml"), 1));
        desk.panel.navigate(&NavIntentDto::PrevPage).unwrap();
        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 1));
        assert!(desk.go_to(app("browser.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mine.yaml"), 0));
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_template_picked_by_hand_starts_on_its_first_page() {
        let mut desk = Desk::new("picked-first", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.next_page();
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.pick("mist.yaml"), Ok(Picked::Put));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));
    }

    #[test]
    fn a_change_starts_the_confirmed_one_over() {
        let desk = |test: &str| {
            let mut desk = Desk::new(
                test,
                &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
            );
            assert!(desk.go_to(app("chat.exe")));
            desk.next_page();
            assert!(desk.go_to(app("game.exe")));
            desk.next_page();
            assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
            desk
        };

        let mut changed = desk("change-over");
        assert!(changed.answer_and_forget(true));
        assert_eq!(changed.question(), None);
        assert_eq!((changed.shown(), changed.page()), (Some("chat.yaml"), 0));
        // Only that one: the other is where it was, once it is back.
        changed.next_page();
        changed.follow = Mutex::new(AppFollow::new(vec![association("game.exe", "mist.yaml")]));
        assert!(changed.go_to(app("game.exe")));
        assert_eq!((changed.shown(), changed.page()), (Some("mist.yaml"), 1));

        // Kept, or an answer to another question, it forgets nothing.
        let mut kept = desk("change-kept");
        let id = kept.question().unwrap().id;
        assert!(!kept.answer_question(id + 1, true));
        assert_eq!(kept.question().map(|question| question.id), Some(id));
        assert!(!kept.answer_and_forget(false));
        assert_eq!(kept.question(), None);
        assert!(!kept.answer_question(id, true));
        assert_eq!((kept.shown(), kept.page()), (Some("mist.yaml"), 1));
        assert!(kept.go_to(app("chat.exe")));
        assert_eq!((kept.shown(), kept.page()), (Some("chat.yaml"), 1));
        kept.assert_chosen_kept();
    }

    #[test]
    fn a_display_that_goes_takes_the_place_with_it() {
        let mut desk = Desk::new("display-place", &[("game.exe", "big.yaml")]);
        desk.write(
            "big.yaml",
            &KEEPS_RUNNING.replace("row: 0, col: 1", "row: 0, col: 19"),
        );
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        follow_panel(&mut desk, true);
        assert!(desk.go_to(app("game.exe")));
        desk.next_page();
        // Left and back, so it was kept once.
        assert!(desk.go_to(Front::Desktop));
        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("big.yaml"), 1));

        // Without its display it does not fit, and the user's comes.
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.go_to(Front::Desktop));
        follow_panel(&mut desk, true);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("big.yaml"), 0));
    }

    #[test]
    fn a_window_whose_display_goes_forgets_how_every_template_was_left() {
        // The panel is a window: as large on any display.
        let left_on = |test: &str, monitor: &str| {
            let mut desk = Desk::new(test, &[("game.exe", "mist.yaml")]);
            desk.panel.set_display(DisplayPrefs {
                monitor: Some(monitor.into()),
                full_screen: false,
            });
            follow_panel(&mut desk, true);
            assert!(desk.go_to(app("game.exe")));
            desk.next_page();
            assert!(desk.go_to(Front::Desktop));
            // The displays changed, and its own is still there.
            follow_panel(&mut desk, true);
            assert!(desk.go_to(app("game.exe")));
            assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 1));
            assert!(desk.go_to(Front::Desktop));
            desk
        };

        let mut desk = left_on("window-gone", LARGE);
        follow_panel(&mut desk, false);
        assert_eq!(desk.panel.size(), PANEL_SIZE);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));
        // Nor does its place come back with the display.
        assert!(desk.go_to(Front::Desktop));
        follow_panel(&mut desk, true);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.page(), 0);

        // Another one that goes is not the panel's.
        let mut desk = left_on("window-stays", r"\\.\DISPLAY1");
        follow_panel(&mut desk, false);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.page(), 1);

        // Nor is the one it was on before the user picked another.
        let mut desk = left_on("window-moved", LARGE);
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY1".into()),
            full_screen: false,
        });
        desk.panel.follow_monitor(&displays(true));
        follow_panel(&mut desk, false);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.page(), 1);
    }

    #[test]
    fn a_pick_that_is_put_takes_an_older_question_away() {
        let mut desk = Desk::new("older-question", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        // Its display is gone meanwhile, and the user's is there.
        let package = desk.folders.read("mine.yaml").unwrap();
        desk.panel
            .show_for_display(PANEL_SIZE, Some("mine.yaml"), &package)
            .unwrap();

        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Put));
        assert_eq!(desk.follow.lock().unwrap().question(), None);
    }

    #[test]
    fn another_template_given_in_the_settings_takes_the_place_of_the_kept_one() {
        let mut desk = Desk::new("settings-win", &[("game.exe", "mist.yaml")]);
        let store = InMemoryApplications::new(vec![association("game.exe", "mist.yaml")]);
        desk.write("work.yaml", KEEPS_RUNNING);
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.pick("chat.yaml"), Ok(Picked::Asked));
        assert!(desk.answer(true));
        assert_eq!(desk.shown(), Some("chat.yaml"));

        // Without asking: it was asked for in the settings.
        change_associations(&store, &desk.follow, |all| {
            set_association(&desk.folders, all, "game.exe", "The game", "work.yaml")
        })
        .unwrap();
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("work.yaml"));
        assert_eq!(desk.question(), None);

        // The kept one does not come back either.
        assert!(desk.go_to(Front::Desktop));
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("work.yaml"));
    }

    #[test]
    fn another_display_forgets_how_every_template_was_left() {
        // The game's waits, on its second page, while the user's is on
        // screen and stays there: the display takes that place with it too.
        let mut desk = Desk::new("forgets", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.panel.navigate(&NavIntentDto::NextPage).unwrap();
        let page = |desk: &Desk| desk.panel.render().view.location.page_index;
        assert_eq!(page(&desk), 1);
        assert!(desk.go_to(Front::Desktop));

        // One of the same size is the same place.
        desk.panel.set_size(PANEL_SIZE).unwrap();
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(page(&desk), 1);
        assert!(desk.go_to(Front::Desktop));

        desk.panel.set_size(LARGE_SIZE).unwrap();
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(page(&desk), 0);
    }

    // --- A template given in the settings ---

    impl Desk {
        /// Gives `program` the template `template` with [`give_template`],
        /// and nothing else: the panel is not put up to date.
        fn give(
            &mut self,
            store: &dyn ApplicationsStore,
            program: &str,
            template: &str,
        ) -> Result<(), String> {
            // It takes the panel behind its lock: another one is here meanwhile.
            let (spare, _) = Self::panel(&self.folders, "mine.yaml", "mine.yaml", PANEL_SIZE);
            let panel = Mutex::new(std::mem::replace(&mut self.panel, spare));
            let given = give_template(
                &self.folders,
                store,
                &self.follow,
                &panel,
                program,
                "A name",
                template,
            );
            self.panel = panel.into_inner().unwrap();
            said(given)
        }
    }

    #[test]
    fn a_template_just_given_starts_on_its_first_page() {
        let mut desk = Desk::new("given-first", &[("game.exe", "mist.yaml")]);
        let store = InMemoryApplications::new(vec![association("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.next_page();
        assert!(desk.go_to(Front::Desktop));

        // To another application.
        assert_eq!(desk.give(&store, "chat.exe", "mist.yaml"), Ok(()));
        let expected = [
            association("game.exe", "mist.yaml"),
            labelled("chat.exe", "A name", "mist.yaml"),
        ];
        assert_eq!(store.load().unwrap(), expected);
        assert_eq!(desk.follow.lock().unwrap().associations(), expected);
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));

        // And to the one that has it already.
        desk.next_page();
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.give(&store, "chat.exe", "mist.yaml"), Ok(()));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_template_given_while_it_is_on_the_panel_starts_over_once_it_is_back() {
        let mut desk = Desk::new("given-on-panel", &[("game.exe", "mist.yaml")]);
        let store = InMemoryApplications::new(vec![association("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.next_page();
        assert_eq!(desk.give(&store, "chat.exe", "mist.yaml"), Ok(()));
        // It stays as it is while it is there.
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 1));
        assert!(desk.go_to(Front::Desktop));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));

        // Only that once: then it comes back as it is left.
        desk.next_page();
        assert!(desk.go_to(Front::Desktop));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!(desk.page(), 1);
    }

    #[test]
    fn a_template_given_to_the_app_in_use_waits_to_be_put() {
        let mut desk = Desk::new(
            "given-in-use",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        let store = InMemoryApplications::new(vec![
            association("game.exe", "mist.yaml"),
            association("chat.exe", "chat.yaml"),
        ]);
        assert!(desk.go_to(app("chat.exe")));
        desk.next_page();
        assert!(desk.go_to(app("game.exe")));
        desk.keep_running();
        desk.next_page();
        let sent = desk.sent();

        // Given, the panel is as it was, with what it holds.
        assert_eq!(desk.give(&store, "game.exe", "chat.yaml"), Ok(()));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 1));
        assert_eq!(desk.sent(), sent);

        // Put up to date, it comes on its first page.
        assert!(desk.settle());
        assert_eq!((desk.shown(), desk.page()), (Some("chat.yaml"), 0));
        desk.assert_chosen_kept();
    }

    #[test]
    fn another_template_given_forgets_nothing_else() {
        let mut desk = Desk::new(
            "given-others",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        let store = InMemoryApplications::new(vec![
            association("game.exe", "mist.yaml"),
            association("chat.exe", "chat.yaml"),
        ]);
        desk.next_page();
        for program in ["game.exe", "chat.exe"] {
            assert!(desk.go_to(app(program)));
            desk.next_page();
        }

        assert_eq!(desk.give(&store, "app.exe", "mist.yaml"), Ok(()));
        // The one on the panel, the one the user chose, and one that waits.
        assert_eq!((desk.shown(), desk.page()), (Some("chat.yaml"), 1));
        assert!(desk.go_to(Front::Desktop));
        assert_eq!((desk.shown(), desk.page()), (Some("mine.yaml"), 1));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("chat.yaml"), 1));
        assert!(desk.go_to(app("app.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 0));
    }

    #[test]
    fn a_template_that_is_not_saved_forgets_nothing() {
        let before = vec![association("game.exe", "mist.yaml")];
        let mut desk = Desk::new("given-refused", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.next_page();
        assert!(desk.go_to(Front::Desktop));

        // The file cannot be written.
        let refused = desk
            .give(&ReadOnly(before.clone()), "chat.exe", "mist.yaml")
            .unwrap_err();
        assert!(refused.ends_with("the disk is full"), "{refused}");
        // The program cannot have one.
        let store = InMemoryApplications::new(before.clone());
        assert_eq!(
            desk.give(&store, "explorer.exe", "mist.yaml"),
            Err("Windows Explorer cannot have a template".to_string())
        );
        assert_eq!(store.saves(), 0);
        assert_eq!(desk.follow.lock().unwrap().associations(), before);

        assert!(desk.go_to(app("game.exe")));
        assert_eq!((desk.shown(), desk.page()), (Some("mist.yaml"), 1));
    }
}
