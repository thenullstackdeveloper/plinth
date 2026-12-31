//! The system tray icon. Its `Templates` submenu lists the built-in templates
//! and the user's own in two groups, picks the one the panel shows, imports a
//! Stream Deck profile (`Import Stream Deck profile…`), reads both folders
//! again (`Reload templates`) and opens the user's folder (`Open templates
//! folder`). `Settings…` opens the settings window. Its `Quit`
//! always closes the panel: it is the way out that never depends on the panel
//! window or on the lock.

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::{Clock, ConfigStore, GameKeybindProvider, InputSender};
use plinth_domain::PanelSize;
use plinth_infra::data_dir::DataDir;
use plinth_infra::launchers::{
    default_launchers, launchers_path, platform_launchers, read_launchers, LaunchersFileError,
    TableLaunchers,
};
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_head::head_of;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::applications::{pick_in_turn, pick_on, reload_apart};
use crate::commands::{AppPanel, Outputs, SETTINGS_CHANGED_EVENT, TEMPLATE_ERROR_EVENT};
use crate::editor::{asks_first, AfterClose};
use crate::import::start_import;
use crate::panel::{Panel, StartupError};
use crate::panels::{tell_screen, Changed, Panels};
use crate::say::{language_now, log_line, Label, UiLanguage};
use crate::templates::{
    check_template, template_loads, title_in, told_apart, unread, TemplateFolders, TemplateRefusal,
    BUILTIN_PREFIX,
};
use crate::window::build_settings_window;

/// Id of the tray icon, to find it again when the menu is rebuilt.
pub const TRAY_ID: &str = "plinth";

/// Id of the item that opens the settings window.
pub const TRAY_SETTINGS_ID: &str = "settings";

/// Id of the tray menu's quit item.
pub const TRAY_QUIT_ID: &str = "quit";

/// Id of the item that imports a Stream Deck profile.
pub const TRAY_IMPORT_ID: &str = "import-profile";

/// Id of the item that reads the templates folder again and rebuilds the menu.
pub const TRAY_RELOAD_ID: &str = "reload-templates";

/// Id of the item that opens the templates folder in the file manager.
pub const TRAY_OPEN_FOLDER_ID: &str = "open-templates-folder";

/// Prefix of a template item's id; the rest is the template's key
/// (`builtin:x.yaml` for a built-in one, `x.yaml` or `x/` for the user's).
pub const TEMPLATE_ID_PREFIX: &str = "template:";

/// One template in the `Templates` submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateMenuEntry {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
}

/// How a template is called when it does not say its title, and in the log: its
/// name in the folder, from its key, without `.yaml`. The group it is listed in says where it comes from.
pub(crate) fn template_label(key: &str) -> &str {
    let name = key.strip_prefix(BUILTIN_PREFIX).unwrap_or(key);
    name.strip_suffix(".yaml").unwrap_or(name)
}

/// The submenu entries for the templates `names` (their keys), none of them
/// with a title: what the tests of the menu need. `name_loads`
/// gets a key and says whether that template reads and loads; one that does
/// not is marked `(invalid)` but stays enabled, so picking it shows why on
/// the panel. The active one is checked.
#[cfg(test)]
fn template_menu_entries(
    names: &[String],
    name_loads: impl Fn(&str) -> bool,
    active: Option<&str>,
    language: UiLanguage,
) -> Vec<TemplateMenuEntry> {
    names
        .iter()
        .map(|name| {
            let loads = name_loads(name);
            menu_entry(name, template_label(name), loads, active, language)
        })
        .collect()
}

/// The entry of the template `key`, called `title`.
fn menu_entry(
    key: &str,
    title: &str,
    loads: bool,
    active: Option<&str>,
    language: UiLanguage,
) -> TemplateMenuEntry {
    TemplateMenuEntry {
        id: format!("{TEMPLATE_ID_PREFIX}{key}"),
        label: marked(title, loads, language),
        enabled: true,
        checked: active == Some(key),
    }
}

/// `title`, marked as not valid if its template does not load.
pub(crate) fn marked(title: &str, loads: bool, language: UiLanguage) -> String {
    match loads {
        true => title.to_string(),
        false => language.say(&Label::Invalid { name: title }),
    }
}

/// One line of the `Templates` submenu, in the order it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuLine {
    /// A disabled title over a group of templates.
    Header(String),
    Template(TemplateMenuEntry),
    Separator,
    /// A plain item that does something when clicked.
    Action {
        id: String,
        label: String,
    },
}

/// The `Templates` submenu: the `Built-in` group, a separator, the `My
/// templates` group (a disabled `(none)` when the user has none), a
/// separator, then `Import Stream Deck profile…`, `Reload templates` and
/// `Open templates folder`. With the panel `locked` its template does not
/// change: a first line says so, and the templates are greyed.
pub fn templates_menu_model(
    builtin: Vec<TemplateMenuEntry>,
    user: Vec<TemplateMenuEntry>,
    locked: bool,
    language: UiLanguage,
) -> Vec<MenuLine> {
    let mut lines = vec![MenuLine::Header(language.say(&Label::BuiltIn))];
    lines.extend(builtin.into_iter().map(MenuLine::Template));
    lines.push(MenuLine::Separator);
    lines.push(MenuLine::Header(language.say(&Label::MyTemplates)));
    if user.is_empty() {
        lines.push(MenuLine::Template(TemplateMenuEntry {
            id: "none".into(),
            label: language.say(&Label::NoTemplates),
            enabled: false,
            checked: false,
        }));
    }
    lines.extend(user.into_iter().map(MenuLine::Template));
    lines.push(MenuLine::Separator);
    lines.push(MenuLine::Action {
        id: TRAY_IMPORT_ID.into(),
        label: language.say(&Label::ImportItem),
    });
    lines.push(MenuLine::Action {
        id: TRAY_RELOAD_ID.into(),
        label: language.say(&Label::ReloadTemplates),
    });
    lines.push(MenuLine::Action {
        id: TRAY_OPEN_FOLDER_ID.into(),
        label: language.say(&Label::OpenTemplatesFolder),
    });
    if locked {
        lock_lines(&mut lines, language);
    }
    lines
}

/// Greys the templates of `lines`, which stay checked as they are, and says
/// why over them.
fn lock_lines(lines: &mut Vec<MenuLine>, language: UiLanguage) {
    for line in lines.iter_mut() {
        if let MenuLine::Template(entry) = line {
            entry.enabled = false;
        }
    }
    let why = [
        MenuLine::Header(language.say(&Label::LockedLine)),
        MenuLine::Separator,
    ];
    lines.splice(0..0, why);
}

/// The menu `lines` of a panel that was not locked, with the template whose
/// key is `active` checked, and `locked` or not.
pub fn menu_again(
    lines: &[MenuLine],
    active: Option<&str>,
    locked: bool,
    language: UiLanguage,
) -> Vec<MenuLine> {
    let mut lines = lines.to_vec();
    for line in &mut lines {
        if let MenuLine::Template(entry) = line {
            let key = template_name_from_menu_id(&entry.id);
            entry.checked = key.is_some() && key == active;
        }
    }
    if locked {
        lock_lines(&mut lines, language);
    }
    lines
}

/// The `Templates` submenu for what is in `folders` now, each template
/// checked against a panel of `size`, with the one whose key is `active`
/// checked.
pub fn templates_menu_for(
    folders: &TemplateFolders,
    active: Option<&str>,
    size: PanelSize,
    locked: bool,
    language: UiLanguage,
) -> Vec<MenuLine> {
    let loads = |package: &TemplatePackage| template_loads(package, size);
    templates_menu_model(
        template_entries(&folders.builtin, BUILTIN_PREFIX, loads, active, language),
        template_entries(&folders.user, "", loads, active, language),
        locked,
        language,
    )
}

/// The keys of the templates in `dir`, read again on every call: `key_prefix`
/// plus the name of each. A folder that cannot be listed has none.
pub(crate) fn keys_in(dir: &TemplateDir, key_prefix: &str) -> Vec<String> {
    let names = dir.list().unwrap_or_else(|e| {
        eprintln!("plinth: could not list the templates folder: {e}");
        Vec::new()
    });
    names
        .iter()
        .map(|name| format!("{key_prefix}{name}"))
        .collect()
}

/// The entries for the templates in `dir`, read again on every call, each one
/// once and by its title. Each one's key is `key_prefix` plus its name in the folder; `check` says
/// whether a template that reads loads, and the entry whose key is `active`
/// is checked. A folder that cannot be listed has none.
pub fn template_entries(
    dir: &TemplateDir,
    key_prefix: &str,
    check: impl Fn(&TemplatePackage) -> bool,
    active: Option<&str>,
    language: UiLanguage,
) -> Vec<TemplateMenuEntry> {
    let mut titles = Vec::new();
    let mut load = Vec::new();
    for key in keys_in(dir, key_prefix) {
        let name = key.strip_prefix(key_prefix).unwrap_or(&key);
        let package = dir.read(name).ok();
        load.push(package.as_ref().is_some_and(&check));
        let head = package.map(|package| head_of(&package.yaml));
        let title = title_in(&head.unwrap_or_default(), Some(&key), language);
        titles.push((key, title));
    }
    titles
        .iter()
        .zip(told_apart(&titles))
        .zip(load)
        .map(|(((key, _), title), loads)| menu_entry(key, &title, loads, active, language))
        .collect()
}

/// The command that opens `path` in the system's file manager. It is only
/// built here; whoever runs it does not look at its exit code, because
/// `explorer` exits with 1 even when it opens the folder.
pub fn open_folder_command(path: &Path) -> Command {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    let mut command = Command::new(program);
    command.arg(path);
    command
}

/// The template key a menu id points to, if it is a template item.
pub fn template_name_from_menu_id(id: &str) -> Option<&str> {
    id.strip_prefix(TEMPLATE_ID_PREFIX)
}

/// The `Templates` items that can be checked in the menu shown now. The menu
/// is rebuilt on reload, so the click handler reads them from here, never
/// from the menu first built.
pub struct TrayTemplateItems<R: Runtime>(pub Mutex<Vec<CheckMenuItem<R>>>);

/// The menu shown now, for a test to read: the tray icon does not give it.
#[cfg(feature = "test-mode")]
pub struct TrayMenu<R: Runtime>(pub Mutex<Menu<R>>);

/// The items under the `Templates` submenu, by their ids.
fn menu_tail(language: UiLanguage) -> [(&'static str, String); 2] {
    [
        (TRAY_SETTINGS_ID, language.say(&Label::Settings)),
        (TRAY_QUIT_ID, language.say(&Label::Quit)),
    ]
}

/// The tray menu for `lines` (the `Templates` submenu, then
/// [`menu_tail`]), and the template items in it.
fn build_menu<R: Runtime, M: Manager<R>>(
    manager: &M,
    lines: &[MenuLine],
) -> tauri::Result<(Menu<R>, Vec<CheckMenuItem<R>>)> {
    let templates = Submenu::with_id(
        manager,
        "templates",
        language_now(manager).say(&Label::Templates),
        true,
    )?;
    let mut items = Vec::new();
    for line in lines {
        match line {
            MenuLine::Header(label) => templates.append(&MenuItem::new(
                manager,
                label.as_str(),
                false,
                None::<&str>,
            )?)?,
            MenuLine::Template(entry) => {
                let item = CheckMenuItem::with_id(
                    manager,
                    entry.id.as_str(),
                    entry.label.as_str(),
                    entry.enabled,
                    entry.checked,
                    None::<&str>,
                )?;
                templates.append(&item)?;
                items.push(item);
            }
            MenuLine::Separator => templates.append(&PredefinedMenuItem::separator(manager)?)?,
            MenuLine::Action { id, label } => templates.append(&MenuItem::with_id(
                manager,
                id.as_str(),
                label.as_str(),
                true,
                None::<&str>,
            )?)?,
        }
    }
    let menu = Menu::with_items(manager, &[&templates])?;
    for (id, label) in menu_tail(language_now(manager)) {
        menu.append(&MenuItem::with_id(manager, id, label, true, None::<&str>)?)?;
    }
    Ok((menu, items))
}

/// What the tray icon is called. A test build says so, next to the user's.
const TOOLTIP: &str = if cfg!(feature = "test-mode") {
    "Plinth (test)"
} else {
    "Plinth"
};

/// Builds the tray icon with its menu for `lines` (see
/// [`templates_menu_for`]), and manages the template items as
/// [`TrayTemplateItems`].
pub fn build_tray<R: Runtime, M: Manager<R>>(
    manager: &M,
    lines: Vec<MenuLine>,
) -> tauri::Result<TrayIcon<R>> {
    let (menu, items) = build_menu(manager, &lines)?;
    manager.manage(TrayTemplateItems(Mutex::new(items)));
    manager.manage(TrayLines(Mutex::new(lines.clone())));
    #[cfg(feature = "test-mode")]
    manager.manage(TrayMenu(Mutex::new(menu.clone())));

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(TOOLTIP)
        .menu(&menu);
    if let Some(icon) = manager.app_handle().default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder
        .on_menu_event(move |app, event| on_picked(app, event.id().as_ref()))
        .build(manager)
}

/// Does what the item `id` of the tray's menu says.
pub(crate) fn on_picked<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if id == TRAY_QUIT_ID {
        if !asks_first(app, AfterClose::Quit) {
            app.exit(0);
        }
    } else if id == TRAY_IMPORT_ID {
        start_import(app);
    } else if id == TRAY_RELOAD_ID {
        reload_templates(app);
    } else if id == TRAY_OPEN_FOLDER_ID {
        open_templates_folder(app);
    } else if id == TRAY_SETTINGS_ID {
        open_settings_window(app);
    } else if let Some(key) = template_name_from_menu_id(id) {
        let then = AfterClose::Template {
            key: key.to_string(),
        };
        if asks_first(app, then) {
            // The click moved the mark by itself, and nothing has changed yet.
            put_menu_again(app);
        } else {
            choose_template(app, key);
        }
    }
}

/// Opens the settings window, on a thread of its own: on Windows, building
/// a window inside an event handler of the main thread can deadlock (the
/// known issue of `WebviewWindowBuilder::new`), and the build waits for the
/// main thread, so the handler returns first.
pub(crate) fn open_settings_window<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = build_settings_window(&app) {
            eprintln!("plinth: could not open the settings window: {e}");
        }
    });
}

/// Reads both templates folders again and puts a new menu on the tray icon,
/// with the panel's template still checked, and reads `launchers.json` again.
/// Every panel keeps its template; if what one shows changed with the
/// launchers, it is told, and Plinth settings lists the templates again.
/// With devices it is done on a thread of its own: the main one, where the
/// click comes, must not wait for a press on one of them.
pub(crate) fn reload_templates<R: Runtime>(app: &AppHandle<R>) {
    if app.state::<Panels>().all().is_empty() {
        reload_templates_now(app);
    } else {
        let app = app.clone();
        std::thread::spawn(move || reload_templates_now(&app));
    }
}

fn reload_templates_now<R: Runtime>(app: &AppHandle<R>) {
    if let Some(error) = read_launchers_again(app) {
        tell_failure(app, StartupError::Launchers(error));
    }
}

/// Reads `launchers.json` again for every panel of `app`, and puts up to date all
/// that depends on it ([`reload_launchers_in_all`]), with the templates read again
/// too: for `Reload templates` and for an import that wrote launchers. Returns why
/// the file was not read.
pub(crate) fn read_launchers_again<R: Runtime>(app: &AppHandle<R>) -> Option<LaunchersFileError> {
    let screen = app.state::<Mutex<AppPanel>>();
    reload_launchers_in_all(
        (&screen, &|what| tell_screen(app, what)),
        &app.state::<Panels>(),
        Some(&launchers_path(app.state::<DataDir>().inner())),
        &app.state::<Outputs>(),
        UpToDate {
            tray: &|| {
                rebuild_templates_menu(app, &screen.lock().unwrap_or_else(PoisonError::into_inner));
            },
            // Plinth settings lists the templates too.
            settings: &|| {
                if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
                    eprintln!(
                        "plinth: could not tell the settings the templates were read again: {e}"
                    );
                }
            },
            // The template of the application in use may have been mended.
            waiting: &|| reload_apart(app),
        },
    )
}

/// The launchers of the `launchers.json` at `path`, and why it was not read
/// if it is not valid.
pub struct LoadedLaunchers {
    pub launchers: TableLaunchers,
    pub error: Option<LaunchersFileError>,
}

/// The launchers of the `launchers.json` at `path`, opened as the running
/// platform does. Plinth's defaults without a path or a file; none for a
/// file that is not valid, with the reason in `error` and in the log: the
/// panel does not guess what the user meant.
pub fn user_launchers(path: Option<&Path>) -> LoadedLaunchers {
    let (entries, error) = match path.map(read_launchers) {
        Some(Ok(Some(entries))) => (entries, None),
        Some(Ok(None)) | None => (default_launchers(), None),
        Some(Err(e)) => {
            eprintln!("plinth: {e}; no launcher is shown");
            (Vec::new(), Some(e))
        }
    };
    LoadedLaunchers {
        launchers: platform_launchers(entries),
        error,
    }
}

/// Reads the `launchers.json` at `path` again and gives its launchers to
/// `panel` ([`Panel::set_launchers`]), to open as `outputs` says. Returns whether what the panel shows
/// changed, and why the file was not read, if so, to tell the UI now; the
/// panel keeps no reason of an earlier read.
fn reload_launchers<I, P, C, S>(
    panel: &mut Panel<I, P, C, S>,
    path: Option<&Path>,
    outputs: &Outputs,
) -> (bool, Option<LaunchersFileError>)
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let loaded = user_launchers(path);
    (
        panel.set_launchers(outputs.launchers(loaded.launchers)),
        loaded.error,
    )
}

/// What has to be put up to date once the launchers are others, since they can
/// unlock a panel (`Panel::set_launchers`): the menu of the tray, Plinth settings
/// and, on every panel, what the lock kept waiting.
#[derive(Clone, Copy)]
pub(crate) struct UpToDate<'a> {
    pub tray: &'a dyn Fn(),
    pub settings: &'a dyn Fn(),
    pub waiting: &'a dyn Fn(),
}

/// Reads the `launchers.json` at `path` again and gives its launchers to every
/// panel, that of this computer, `screen`, and then those of the devices: one
/// after the other, each let go before it is told, if what it shows changed.
/// Then, with none of them held, puts the rest `up_to_date`. Returns why the file
/// was not read, as [`reload_launchers`].
pub(crate) fn reload_launchers_in_all(
    (screen, tell_screen): (&Mutex<AppPanel>, &dyn Fn(Changed)),
    panels: &Panels,
    path: Option<&Path>,
    outputs: &Outputs,
    up_to_date: UpToDate<'_>,
) -> Option<LaunchersFileError> {
    // Read once: every panel has the same ones.
    let (changed, error, launchers) = {
        let mut screen = screen.lock().unwrap_or_else(PoisonError::into_inner);
        let (changed, error) = reload_launchers(&mut screen, path, outputs);
        (changed, error, screen.launchers())
    };
    if changed {
        tell_screen(Changed::View);
    }
    for device in panels.all() {
        let launchers = Arc::clone(&launchers);
        device.change(Changed::View, |panel| panel.set_launchers(launchers));
    }
    (up_to_date.tray)();
    (up_to_date.settings)();
    (up_to_date.waiting)();
    error
}

/// Checks, in the menu there is, the template on the panel, `active`. It is
/// done on the main thread without waiting for it, so the caller may hold the
/// panel's lock.
pub(crate) fn check_active_template<R: Runtime>(app: &AppHandle<R>, active: Option<&str>) {
    let active = active.map(|key| format!("{TEMPLATE_ID_PREFIX}{key}"));
    let handle = app.clone();
    let done = app.run_on_main_thread(move || {
        let state = handle.state::<TrayTemplateItems<R>>();
        let Ok(items) = state.0.lock() else {
            eprintln!("plinth: the templates menu state is poisoned");
            return;
        };
        for item in items.iter() {
            if let Err(e) = item.set_checked(active.as_deref() == Some(item.id().as_ref())) {
                eprintln!("plinth: could not update the templates menu: {e}");
            }
        }
    });
    if let Err(e) = done {
        eprintln!("plinth: could not update the templates menu: {e}");
    }
}

/// Reads both templates folders again and puts a new `Templates` menu on
/// the tray icon, each template checked against `panel`'s size, and its
/// template checked. The caller holds the panel's lock, so the menu is put on
/// the main thread without waiting for it: the main thread may itself be
/// waiting for that lock (a pick in the tray).
pub(crate) fn rebuild_templates_menu<R: Runtime>(app: &AppHandle<R>, panel: &AppPanel) {
    let folders = app.state::<TemplateFolders>();
    let (active, size) = (panel.template_name(), panel.size());
    let language = language_now(app);
    let lines = templates_menu_for(&folders, active, size, false, language);
    let shown = menu_again(&lines, active, panel.is_locked(), language);
    keep_lines(app, lines);
    put_menu_apart(app, shown);
}

/// The lines of the menu as they were last read, for a panel that is not
/// locked.
pub struct TrayLines(pub Mutex<Vec<MenuLine>>);

fn keep_lines<R: Runtime>(app: &AppHandle<R>, lines: Vec<MenuLine>) {
    let state = app.state::<TrayLines>();
    *state.0.lock().unwrap_or_else(PoisonError::into_inner) = lines;
}

/// Puts the menu there is again, for a panel that has been locked or
/// unlocked. No template has changed, so none is read.
pub(crate) fn put_menu_again<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<Mutex<AppPanel>>();
    let panel = state.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = {
        let lines = app.state::<TrayLines>();
        let lines = lines.0.lock().unwrap_or_else(PoisonError::into_inner);
        menu_again(
            &lines,
            panel.template_name(),
            panel.is_locked(),
            language_now(app),
        )
    };
    // With the panel's lock, so two of these are put in their order.
    put_menu_apart(app, shown);
}

/// Puts a menu with `lines` on the tray icon, on the main thread, without
/// waiting for it.
fn put_menu_apart<R: Runtime>(app: &AppHandle<R>, lines: Vec<MenuLine>) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || put_templates_menu(&handle, &lines)) {
        eprintln!("plinth: could not rebuild the templates menu: {e}");
    }
}

/// Puts the tray menu for `lines` on the tray icon, and its template items
/// in [`TrayTemplateItems`].
fn put_templates_menu<R: Runtime>(app: &AppHandle<R>, lines: &[MenuLine]) {
    let (menu, items) = match build_menu(app, lines) {
        Ok(built) => built,
        Err(e) => {
            eprintln!("plinth: could not rebuild the templates menu: {e}");
            return;
        }
    };
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        eprintln!("plinth: the tray icon is gone");
        return;
    };
    #[cfg(feature = "test-mode")]
    if let Ok(mut shown) = app.state::<TrayMenu<R>>().0.lock() {
        *shown = menu.clone();
    }
    if let Err(e) = tray.set_menu(Some(menu)) {
        eprintln!("plinth: could not put the new templates menu on the tray: {e}");
        return;
    }
    match app.state::<TrayTemplateItems<R>>().0.lock() {
        Ok(mut current) => *current = items,
        Err(_) => eprintln!("plinth: the templates menu state is poisoned"),
    }
}

/// Creates the user's templates folder if it is missing and opens it in the
/// file manager. A failure only goes to the log.
pub(crate) fn open_templates_folder<R: Runtime>(app: &AppHandle<R>) {
    let dir = &app.state::<TemplateFolders>().user;
    if let Err(e) = dir.ensure_exists() {
        eprintln!("plinth: could not create the templates folder: {e}");
        return;
    }
    match open_folder_command(dir.root()).spawn() {
        // Reap it when it ends, without looking at how.
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => eprintln!("plinth: could not open the templates folder: {e}"),
    }
}

/// Switches `panel` to the template `key` from `folders` if it reads, loads
/// and fits the panel's room. Otherwise it gives the
/// reason for the error card, named by the template's menu label, and the
/// panel keeps its template.
pub(crate) fn switch_or_explain<I, P, C, S>(
    folders: &TemplateFolders,
    panel: &mut Panel<I, P, C, S>,
    key: &str,
) -> Result<(), TemplateRefusal>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let refuse = |why| TemplateRefusal::of(folders, Some(key), why);
    let package = folders
        .read(key)
        .map_err(|e| refuse(unread(folders, key, e)))?;
    check_template(&package, panel.room()).map_err(refuse)?;
    panel.switch_template(key, &package).map_err(refuse)
}

/// Picks the template `key` for the panel, as [`pick_on`] does, and tells the
/// panel why if it does not load. On a thread of its own: the main one, where
/// the click comes, must not wait for its turn.
pub(crate) fn choose_template<R: Runtime>(app: &AppHandle<R>, key: &str) {
    let (app, key) = (app.clone(), key.to_string());
    std::thread::spawn(move || {
        let picked = pick_in_turn(&app, |folders, follow, panel| {
            pick_on(folders, follow, panel, &key)
        });
        if let Err(refusal) = picked {
            tell_failure(&app, StartupError::Template(refusal));
        }
    });
}

/// Tells why something asked for in the tray did not load, or was not all deleted once
/// the settings were closed: on the panel, or, with it off this computer, in Plinth
/// settings, which opens for it.
pub(crate) fn tell_failure<R: Runtime>(app: &AppHandle<R>, error: StartupError) {
    let card = error.card(language_now(app));
    let log = match &error {
        StartupError::Template(refusal) => log_line(refusal),
        StartupError::Launchers(error) => format!("plinth: {error}"),
        StartupError::NotDeleted { name, reason, .. } => {
            let why = reason.original.as_ref().unwrap_or(&reason.message);
            format!("plinth: {name}: {why}")
        }
    };
    let is_kept = {
        let screen = app.state::<Mutex<AppPanel>>();
        let mut panel = screen.lock().unwrap_or_else(PoisonError::into_inner);
        keep_if_off(&mut panel, error)
    };
    if let Err(e) = app.emit_to(window_told(!is_kept), TEMPLATE_ERROR_EVENT, &card) {
        eprintln!("{log}; and the UI could not be told: {e}");
    }
    if is_kept {
        open_settings_window(app);
    }
}

/// The window that shows what failed: the panel's, or that of Plinth settings
/// with the panel off this computer. The other one is not told, or it would show
/// it later. Both listen for their own label: who listens for any hears it all.
fn window_told(is_on_screen: bool) -> &'static str {
    if is_on_screen {
        "main"
    } else {
        "settings"
    }
}

/// With `panel` off this computer nobody would see `error` on it: it is kept,
/// after what is kept already, until Plinth settings asks for it as it opens
/// (`startup_errors`). Returns whether it was, so they are to be opened.
fn keep_if_off<I, P, C, S>(panel: &mut Panel<I, P, C, S>, error: StartupError) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let is_off = !panel.is_on_screen();
    if is_off {
        panel.add_startup_error(error);
    }
    is_off
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::TemplateErrorPayload;
    use crate::panel::{FOLDERS_TEMPLATE, KEYS_TEMPLATE, PANEL_SIZE};
    use crate::templates::{columns_template, ten_columns_template, titled};
    use plinth_application::ports::{KeySize, Layout};
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_application::Prefs;
    use plinth_domain::SidebarSide;
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use std::path::PathBuf;

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// A panel showing `folders.yaml`.
    fn demo_panel() -> TestPanel {
        Panel::new(
            &TemplatePackage::single_file(FOLDERS_TEMPLATE),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            // `Small` keys, 64px: the size `size.button.min` gives by default.
            InMemoryConfigStore::new(Prefs {
                sidebar_side: SidebarSide::Right,
                last_template: None,
                display: Default::default(),
                key_size: KeySize::Small,
                layout: Default::default(),
                motion: Default::default(),
                moving_pictures: Default::default(),
                keep_mouse_off: true,
                keep_windows_off: true,
                panel_on_screen: true,
                upright_bar: plinth_application::UprightBar::default(),
                language: None,
            }),
            PANEL_SIZE,
        )
        .expect("the demo loads")
        .named(Some("folders.yaml".into()))
    }

    /// A panel whose page has a button of the launcher `notes`.
    fn notes_panel() -> TestPanel {
        const NOTES: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
      - { id: map, position: { row: 0, col: 1 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;
        Panel::new(
            &TemplatePackage::single_file(NOTES),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .expect("the template loads")
    }

    /// The ids of the buttons of the page on screen.
    fn page_ids(panel: &TestPanel) -> Vec<String> {
        panel
            .render()
            .view
            .page
            .components
            .iter()
            .map(|c| c.id.clone())
            .collect()
    }

    /// Nobody would see it on the panel: it is kept for Plinth settings, which open.
    /// On this computer the panel is told, and nothing opens nor is left to tell.
    #[test]
    fn a_failure_with_the_panel_off_waits_for_the_settings() {
        for on in [true, false] {
            let mut panel = demo_panel();
            panel.set_on_screen(on);
            let error = StartupError::Launchers(LaunchersFileError::NotValid("{".into()));
            assert_eq!(keep_if_off(&mut panel, error.clone()), !on);
            let kept = if on { vec![] } else { vec![error] };
            assert_eq!(panel.take_startup_errors(), kept, "{on}");
        }
    }

    /// What failed at the start is still there for the settings the tray opens.
    #[test]
    fn a_failure_with_the_panel_off_does_not_take_the_place_of_another() {
        let mut panel = demo_panel();
        panel.set_on_screen(false);
        let error = |text: &str| StartupError::Launchers(LaunchersFileError::NotValid(text.into()));
        panel.set_startup_errors(vec![error("start")]);
        assert!(keep_if_off(&mut panel, error("tray")));
        assert_eq!(panel.take_startup_errors(), [error("start"), error("tray")]);
    }

    /// So is what was not all deleted, which is of the settings that were closed.
    #[test]
    fn what_was_not_deleted_waits_for_the_settings_with_the_panel_off() {
        for on in [true, false] {
            let mut panel = demo_panel();
            panel.set_on_screen(on);
            let error = StartupError::NotDeleted {
                name: "Mist".into(),
                reason: "The disk is full".to_string().into(),
                deleting: vec!["Enshrouded".into()],
            };
            assert_eq!(keep_if_off(&mut panel, error.clone()), !on);
            let kept = if on { vec![] } else { vec![error] };
            assert_eq!(panel.take_startup_errors(), kept, "{on}");
        }
    }

    /// The panel hears nothing while it is off: it would have the card waiting for
    /// when it is back.
    #[test]
    fn a_failure_is_only_told_to_the_window_that_shows_it() {
        assert_eq!(window_told(true), "main");
        assert_eq!(window_told(false), "settings");
    }

    #[test]
    fn reload_reads_the_launchers_again() {
        let (root, _) = folder("launchers", &[]);
        let path = root.join("launchers.json");
        let write = |text: &str| std::fs::write(&path, text).unwrap();
        let mut panel = notes_panel();
        assert_eq!(page_ids(&panel), vec!["map"]);

        // No file: the defaults, which have no `notes`, and nothing changes.
        assert!(!reload_launchers(&mut panel, Some(&path), &Outputs::default()).0);
        assert!(!reload_launchers(&mut panel, None, &Outputs::default()).0);

        write(r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#);
        assert!(reload_launchers(&mut panel, Some(&path), &Outputs::default()).0);
        assert_eq!(page_ids(&panel), vec!["notes", "map"]);
        // Read again unchanged, it changes nothing.
        assert!(!reload_launchers(&mut panel, Some(&path), &Outputs::default()).0);

        write(
            r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe", "show": false } ] }"#,
        );
        assert!(reload_launchers(&mut panel, Some(&path), &Outputs::default()).0);
        assert_eq!(page_ids(&panel), vec!["map"]);

        // A file that is not valid shows none.
        write(r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#);
        assert!(reload_launchers(&mut panel, Some(&path), &Outputs::default()).0);
        write(r#"{ "launchers": [ { "name": "notes", "target": "" } ] }"#);
        let (changed, error) = reload_launchers(&mut panel, Some(&path), &Outputs::default());
        assert!(changed);
        assert_eq!(page_ids(&panel), vec!["map"]);
        // And the reload says why, for the error card.
        let error = error.expect("a file that is not valid says why");
        assert!(
            error.to_string().contains("empty target"),
            "{}",
            error.to_string()
        );
        // Mended, it says nothing.
        write(r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#);
        assert_eq!(
            reload_launchers(&mut panel, Some(&path), &Outputs::default()).1,
            None
        );

        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The names of the launchers of `launchers`, in their order.
    fn launcher_names(launchers: &TableLaunchers) -> Vec<String> {
        launchers
            .entries()
            .iter()
            .map(|entry| entry.name.to_string())
            .collect()
    }

    #[test]
    fn no_file_means_the_defaults() {
        let (root, _) = folder("defaults", &[]);
        let path = root.join("launchers.json");
        let defaults = default_launchers();
        assert_eq!(defaults.len(), 13);

        // No file, or no folder for it: the defaults, every one shown.
        assert_eq!(
            user_launchers(Some(&path)).launchers.entries(),
            defaults.as_slice()
        );
        assert_eq!(
            user_launchers(None).launchers.entries(),
            defaults.as_slice()
        );

        // A file replaces the whole list.
        std::fs::write(
            &path,
            r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#,
        )
        .unwrap();
        assert_eq!(
            launcher_names(&user_launchers(Some(&path)).launchers),
            vec!["notes"]
        );
        // A file that reads, or none, has nothing to say.
        assert!(user_launchers(Some(&path)).error.is_none());
        assert!(user_launchers(None).error.is_none());

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_bad_file_means_none() {
        let (root, _) = folder("bad-launchers", &[]);
        let path = root.join("launchers.json");
        for bad in [
            "{ not json",
            r#"{ "launchers": [ { "name": "discord", "target": "discord://", "colour": 1 } ] }"#,
            r#"{ "launchers": [ { "name": "Discord", "target": "discord://" } ] }"#,
            r#"{ "launchers": [ { "name": "steam", "target": "" } ] }"#,
        ] {
            std::fs::write(&path, bad).unwrap();
            let loaded = user_launchers(Some(&path));
            assert_eq!(
                launcher_names(&loaded.launchers),
                Vec::<String>::new(),
                "{bad}"
            );
            // The card says which file and that none is shown.
            let error = StartupError::Launchers(loaded.error.expect(bad));
            let card = error.card(UiLanguage::English);
            assert_eq!(card.name, "launchers.json");
            assert!(card.message.starts_with("launchers.json"), "{card:?}");
            assert!(card.message.contains("No launcher is shown"), "{card:?}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A templates folder of its own, with `files` (`(name, yaml)`) in it.
    fn folder(test: &str, files: &[(&str, &str)]) -> (PathBuf, TemplateDir) {
        let root = std::env::temp_dir().join(format!("plinth-tray-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, yaml) in files {
            std::fs::write(root.join(name), yaml).unwrap();
        }
        (root.clone(), TemplateDir::new(root))
    }

    /// Both templates folders of their own: `builtin/` with `builtin_files`
    /// and `user/` with `user_files` (`(name, yaml)`).
    fn folders(
        test: &str,
        builtin_files: &[(&str, &str)],
        user_files: &[(&str, &str)],
    ) -> (PathBuf, TemplateFolders) {
        let (root, _) = folder(test, &[]);
        let (builtin, user) = (root.join("builtin"), root.join("user"));
        for (dir, files) in [(&builtin, builtin_files), (&user, user_files)] {
            std::fs::create_dir_all(dir).unwrap();
            for (name, yaml) in files {
                let path = dir.join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, yaml).unwrap();
            }
        }
        let folders = TemplateFolders {
            builtin: TemplateDir::new(builtin),
            user: TemplateDir::new(user),
        };
        (root, folders)
    }

    /// `answer`, with why it was refused as the error card tells it, in English.
    fn told<T>(answer: Result<T, TemplateRefusal>) -> Result<T, TemplateErrorPayload> {
        answer.map_err(|refusal| StartupError::Template(refusal).card(UiLanguage::English))
    }

    /// Two buttons `a` and `b` in the same cell of the only page.
    const SHARED_CELL: &str = "schema_version: \"1\"\nmetadata: { game: WoW, version: \"1\", author: dev }\npages:\n  - id: main\n    components:\n      - { id: a, position: { row: 0, col: 0 }, keys: \"m\", label: \"A\" }\n      - { id: b, position: { row: 0, col: 0 }, keys: \"m\", label: \"B\" }\nsidebar: { default_side: right, components: [] }\n";

    #[test]
    fn choosing_a_template_that_does_not_load_explains_why_and_keeps_the_active_one() {
        let (root, folders) = folders("does-not-load", &[], &[("broken.yaml", SHARED_CELL)]);
        let mut panel = demo_panel();
        assert_eq!(
            told(switch_or_explain(&folders, &mut panel, "broken.yaml")),
            Err(TemplateErrorPayload {
                name: "broken".into(),
                message: "components `a` and `b` share a cell on page main".into(),
                original: None,
                deleting: None,
            })
        );
        assert_eq!(panel.template_name(), Some("folders.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn choosing_a_template_that_is_gone_says_so() {
        let (root, folders) = folders("cannot-be-read", &[], &[]);
        let mut panel = demo_panel();
        assert_eq!(
            told(switch_or_explain(&folders, &mut panel, "gone.yaml")),
            Err(TemplateErrorPayload {
                name: "gone".into(),
                message: "`gone` is no longer in its folder".into(),
                original: None,
                deleting: None,
            })
        );
        assert_eq!(panel.template_name(), Some("folders.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn choosing_a_template_that_loads_switches_to_it() {
        let (root, folders) = folders("loads", &[], &[("keys.yaml", KEYS_TEMPLATE)]);
        let mut panel = demo_panel();
        assert_eq!(
            told(switch_or_explain(&folders, &mut panel, "keys.yaml")),
            Ok(())
        );
        assert_eq!(panel.template_name(), Some("keys.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    /// A display of 1280×720 at 150 %, in logical pixels.
    const SMALL_DISPLAY: PanelSize = PanelSize {
        width: 853,
        height: 480,
    };

    #[test]
    fn choosing_a_template_too_wide_for_the_panel_explains_why() {
        let ten = ten_columns_template();
        let (root, folders) = folders("too-wide", &[], &[("ten.yaml", &ten)]);
        let mut panel = demo_panel();
        panel.set_size(SMALL_DISPLAY).unwrap();
        let why = check_template(&TemplatePackage::single_file(ten), SMALL_DISPLAY).unwrap_err();
        let reason = TemplateRefusal::of(&folders, Some("ten.yaml"), why)
            .reason(UiLanguage::English)
            .message;
        assert_eq!(
            told(switch_or_explain(&folders, &mut panel, "ten.yaml")),
            Err(TemplateErrorPayload {
                name: "ten".into(),
                message: reason,
                original: None,
                deleting: None,
            })
        );
        assert_eq!(panel.template_name(), Some("folders.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_menu_checks_each_template_against_the_panel_size() {
        let ten = ten_columns_template();
        let (root, folders) = folders("menu-size", &[], &[("ten.yaml", &ten)]);
        let label = |size| {
            templates_menu_for(&folders, None, size, false, UiLanguage::English)
                .into_iter()
                .find_map(|line| match line {
                    MenuLine::Template(entry) if entry.id == "template:ten.yaml" => {
                        Some(entry.label)
                    }
                    _ => None,
                })
        };
        assert_eq!(label(PANEL_SIZE).as_deref(), Some("ten"));
        assert_eq!(label(SMALL_DISPLAY).as_deref(), Some("ten (invalid)"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_menu_and_a_pick_check_each_template_against_the_smallest_key_size() {
        // In the window, nine columns fit `Small` keys and not `Large` ones;
        // eleven fit none.
        let nine = columns_template(9);
        let eleven = columns_template(11);
        let (root, folders) = folders(
            "menu-key-size",
            &[],
            &[("eleven.yaml", &eleven), ("nine.yaml", &nine)],
        );
        let labels: Vec<String> =
            templates_menu_for(&folders, None, PANEL_SIZE, false, UiLanguage::English)
                .into_iter()
                .filter_map(|line| match line {
                    MenuLine::Template(entry) => Some(entry.label),
                    _ => None,
                })
                .collect();
        assert!(labels.contains(&"nine".to_string()), "{labels:?}");
        assert!(
            labels.contains(&"eleven (invalid)".to_string()),
            "{labels:?}"
        );

        // A panel with `Large` keys saved takes the first, and explains the
        // second with the catalog check's reason, as the error card shows it.
        let why =
            check_template(&TemplatePackage::single_file(eleven.as_str()), PANEL_SIZE).unwrap_err();
        let reason = TemplateRefusal::of(&folders, Some("eleven.yaml"), why)
            .reason(UiLanguage::English)
            .message;
        assert!(reason.contains("does not fit this display"), "{reason}");
        for layout in [Layout::Fill, Layout::FixedKeys] {
            let mut panel = Panel::new(
                &TemplatePackage::single_file(FOLDERS_TEMPLATE),
                StaticKeybindProvider::demo(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::new(Prefs {
                    sidebar_side: SidebarSide::Right,
                    last_template: None,
                    display: Default::default(),
                    key_size: KeySize::Large,
                    layout,
                    motion: Default::default(),
                    moving_pictures: Default::default(),
                    keep_mouse_off: true,
                    keep_windows_off: true,
                    panel_on_screen: true,
                    upright_bar: plinth_application::UprightBar::default(),
                    language: None,
                }),
                PANEL_SIZE,
            )
            .expect("the demo loads")
            .named(Some("folders.yaml".into()));
            assert_eq!(
                told(switch_or_explain(&folders, &mut panel, "nine.yaml")),
                Ok(())
            );
            assert_eq!(panel.template_name(), Some("nine.yaml"), "{layout:?}");
            assert_eq!(
                told(switch_or_explain(&folders, &mut panel, "eleven.yaml")),
                Err(TemplateErrorPayload {
                    name: "eleven".into(),
                    message: reason.clone(),
                    original: None,
                    deleting: None,
                })
            );
            assert_eq!(panel.template_name(), Some("nine.yaml"), "{layout:?}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn entries_mark_the_active_template() {
        let entries = template_menu_entries(
            &names(&["first-keys.yaml", "folders.yaml"]),
            |_| true,
            Some("folders.yaml"),
            UiLanguage::English,
        );
        let checked: Vec<bool> = entries.iter().map(|e| e.checked).collect();
        assert_eq!(checked, vec![false, true]);
        assert_eq!(entries[1].id, "template:folders.yaml");
        assert!(entries.iter().all(|e| e.enabled));
    }

    #[test]
    fn invalid_entries_are_enabled_and_marked() {
        let entries = template_menu_entries(
            &names(&["broken.yaml", "folders.yaml"]),
            |name| name != "broken.yaml",
            None,
            UiLanguage::English,
        );
        assert_eq!(
            entries[0],
            TemplateMenuEntry {
                id: "template:broken.yaml".into(),
                label: "broken (invalid)".into(),
                enabled: true,
                checked: false,
            }
        );
        assert_eq!(entries[1].label, "folders");
        assert!(entries[1].enabled);
    }

    #[test]
    fn entries_label_drops_the_extension() {
        let entries = template_menu_entries(
            &names(&["first-keys.yaml"]),
            |_| true,
            None,
            UiLanguage::English,
        );
        assert_eq!(entries[0].label, "first-keys");
    }

    fn entry(name: &str) -> TemplateMenuEntry {
        TemplateMenuEntry {
            id: format!("{TEMPLATE_ID_PREFIX}{name}"),
            label: template_label(name).to_string(),
            enabled: true,
            checked: false,
        }
    }

    #[test]
    fn the_menu_ends_with_import_reload_and_open_folder() {
        let model = templates_menu_model(
            vec![entry("a.yaml")],
            vec![entry("b.yaml")],
            false,
            UiLanguage::English,
        );
        assert_eq!(
            model[model.len() - 4..],
            [
                MenuLine::Separator,
                MenuLine::Action {
                    id: "import-profile".into(),
                    label: "Import Stream Deck profile…".into(),
                },
                MenuLine::Action {
                    id: "reload-templates".into(),
                    label: "Reload templates".into(),
                },
                MenuLine::Action {
                    id: "open-templates-folder".into(),
                    label: "Open templates folder".into(),
                },
            ]
        );
    }

    fn template_line(id: &str, label: &str, enabled: bool, checked: bool) -> MenuLine {
        MenuLine::Template(TemplateMenuEntry {
            id: id.into(),
            label: label.into(),
            enabled,
            checked,
        })
    }

    #[test]
    fn the_menu_groups_builtin_then_mine() {
        let (root, folders) = folders(
            "groups",
            &[
                ("first-keys.yaml", KEYS_TEMPLATE),
                ("folders.yaml", FOLDERS_TEMPLATE),
            ],
            &[
                ("broken.yaml", SHARED_CELL),
                ("folders.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let tail = [
            MenuLine::Separator,
            MenuLine::Action {
                id: TRAY_IMPORT_ID.into(),
                label: "Import Stream Deck profile…".into(),
            },
            MenuLine::Action {
                id: TRAY_RELOAD_ID.into(),
                label: "Reload templates".into(),
            },
            MenuLine::Action {
                id: TRAY_OPEN_FOLDER_ID.into(),
                label: "Open templates folder".into(),
            },
        ];
        let mut expected = vec![
            MenuLine::Header("Built-in".into()),
            template_line(
                "template:builtin:first-keys.yaml",
                "first-keys",
                true,
                false,
            ),
            template_line("template:builtin:folders.yaml", "folders", true, true),
            MenuLine::Separator,
            MenuLine::Header("My templates".into()),
            template_line("template:broken.yaml", "broken (invalid)", true, false),
            template_line("template:folders.yaml", "folders", true, false),
        ];
        expected.extend(tail.clone());
        assert_eq!(
            templates_menu_for(
                &folders,
                Some("builtin:folders.yaml"),
                PANEL_SIZE,
                false,
                UiLanguage::English
            ),
            expected
        );

        let mut without_mine = vec![
            MenuLine::Header("Built-in".into()),
            MenuLine::Template(entry("builtin:folders.yaml")),
            MenuLine::Separator,
            MenuLine::Header("My templates".into()),
            template_line("none", "(none)", false, false),
        ];
        without_mine.extend(tail);
        assert_eq!(
            templates_menu_model(
                vec![entry("builtin:folders.yaml")],
                Vec::new(),
                false,
                UiLanguage::English
            ),
            without_mine
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// Every text of the menu, from the first of `Templates` to the last item,
    /// with the id of those that do something.
    fn whole_menu(lines: &[MenuLine], language: UiLanguage) -> Vec<(String, String)> {
        lines
            .iter()
            .map(|line| match line {
                MenuLine::Header(label) => (String::new(), label.clone()),
                MenuLine::Template(entry) => (entry.id.clone(), entry.label.clone()),
                MenuLine::Separator => (String::new(), "-".into()),
                MenuLine::Action { id, label } => (id.clone(), label.clone()),
            })
            .chain(menu_tail(language).map(|(id, label)| (id.to_string(), label)))
            .collect()
    }

    #[test]
    fn the_whole_menu_is_in_english_as_it_was() {
        let lines = templates_menu_model(
            vec![entry("builtin:desktop/")],
            Vec::new(),
            true,
            UiLanguage::English,
        );
        let expected = [
            ("", "Panel locked: unlock it to change template"),
            ("", "-"),
            ("", "Built-in"),
            ("template:builtin:desktop/", "desktop/"),
            ("", "-"),
            ("", "My templates"),
            ("none", "(none)"),
            ("", "-"),
            ("import-profile", "Import Stream Deck profile…"),
            ("reload-templates", "Reload templates"),
            ("open-templates-folder", "Open templates folder"),
            ("settings", "Settings…"),
            ("quit", "Quit"),
        ]
        .map(|(id, label)| (id.to_string(), label.to_string()));
        assert_eq!(whole_menu(&lines, UiLanguage::English), expected);
    }

    /// The menu `whole_menu` gives of a panel in Spanish, without the line of a
    /// locked one.
    const IN_SPANISH: [(&str, &str); 12] = [
        ("", "Incluidas"),
        ("template:builtin:desktop/", "desktop/"),
        ("", "-"),
        ("", "Mis plantillas"),
        ("template:broken.yaml", "broken (no válida)"),
        ("template:folders.yaml", "folders"),
        ("", "-"),
        ("import-profile", "Importar perfil de Stream Deck…"),
        ("reload-templates", "Recargar plantillas"),
        ("open-templates-folder", "Abrir la carpeta de plantillas"),
        ("settings", "Ajustes…"),
        ("quit", "Salir"),
    ];

    #[test]
    fn the_whole_menu_is_in_spanish_locked_or_not() {
        // The ids, which a click is known by, are those of English.
        let unlocked = &IN_SPANISH[..];
        let locked = [
            &[
                (
                    "",
                    "Panel bloqueado: desbloquéalo para cambiar de plantilla",
                ),
                ("", "-"),
            ],
            unlocked,
        ]
        .concat();
        let (root, folders) = folders(
            "spanish",
            &[("desktop/template.yaml", KEYS_TEMPLATE)],
            &[
                ("broken.yaml", SHARED_CELL),
                ("folders.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let spanish = UiLanguage::Spanish;
        let active = Some("folders.yaml");
        let menu = |is_locked| templates_menu_for(&folders, active, PANEL_SIZE, is_locked, spanish);
        let said = |lines: &[MenuLine]| whole_menu(lines, spanish);
        let texts = |expected: &[(&str, &str)]| -> Vec<(String, String)> {
            expected
                .iter()
                .map(|(id, label)| (id.to_string(), label.to_string()))
                .collect()
        };
        assert_eq!(said(&menu(false)), texts(unlocked));
        assert_eq!(said(&menu(true)), texts(&locked));
        // And one that is locked afterwards, without reading the folders.
        let again = menu_again(&menu(false), active, true, spanish);
        assert_eq!(again, menu(true));
        assert_eq!(said(&again), texts(&locked));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_user_without_templates_is_told_in_spanish() {
        let lines = templates_menu_model(
            vec![entry("builtin:desktop/")],
            Vec::new(),
            false,
            UiLanguage::Spanish,
        );
        let none = lines.iter().find_map(|line| match line {
            MenuLine::Template(entry) if entry.id == "none" => Some(entry),
            _ => None,
        });
        let none = none.expect("a line stands for them");
        assert_eq!((none.label.as_str(), none.enabled), ("(ninguna)", false));
    }

    #[test]
    fn quit_is_said_in_spanish() {
        let [(settings, _), quit] = menu_tail(UiLanguage::Spanish);
        // The ids are what a click is known by: they are the same in any language.
        assert_eq!(settings, TRAY_SETTINGS_ID);
        assert_eq!(quit, (TRAY_QUIT_ID, "Salir".to_string()));
    }

    #[test]
    fn reloading_sees_a_template_added_to_the_folder() {
        let (root, dir) = folder("reload", &[("a.yaml", KEYS_TEMPLATE)]);
        let loads = |package: &TemplatePackage| check_template(package, PANEL_SIZE).is_ok();
        let summary = |entries: Vec<TemplateMenuEntry>| -> Vec<(String, String, bool)> {
            entries
                .into_iter()
                .map(|e| (e.id, e.label, e.checked))
                .collect()
        };
        assert_eq!(
            summary(template_entries(
                &dir,
                "",
                loads,
                Some("a.yaml"),
                UiLanguage::English
            )),
            vec![("template:a.yaml".into(), "a".into(), true)]
        );
        std::fs::write(root.join("b.yaml"), FOLDERS_TEMPLATE).unwrap();
        assert_eq!(
            summary(template_entries(
                &dir,
                "",
                loads,
                Some("a.yaml"),
                UiLanguage::English
            )),
            vec![
                ("template:a.yaml".into(), "a".into(), true),
                ("template:b.yaml".into(), "b".into(), false),
            ]
        );
        std::fs::write(root.join("c.yaml"), SHARED_CELL).unwrap();
        assert_eq!(
            summary(template_entries(
                &dir,
                "",
                loads,
                Some("a.yaml"),
                UiLanguage::English
            ))[2],
            ("template:c.yaml".into(), "c (invalid)".into(), false)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// The program and the arguments of `command`, without running it.
    fn program_and_args(command: &Command) -> (String, Vec<String>) {
        (
            command.get_program().to_string_lossy().into_owned(),
            command
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
        )
    }

    #[cfg(windows)]
    #[test]
    fn open_folder_command_uses_explorer_on_windows() {
        let path = Path::new(r"C:\plinth\templates");
        assert_eq!(
            program_and_args(&open_folder_command(path)),
            ("explorer".into(), vec![r"C:\plinth\templates".into()])
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn open_folder_command_uses_open_on_macos() {
        let path = Path::new("/tmp/plinth/templates");
        assert_eq!(
            program_and_args(&open_folder_command(path)),
            ("open".into(), vec!["/tmp/plinth/templates".into()])
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn open_folder_command_uses_xdg_open_on_linux() {
        let path = Path::new("/tmp/plinth/templates");
        assert_eq!(
            program_and_args(&open_folder_command(path)),
            ("xdg-open".into(), vec!["/tmp/plinth/templates".into()])
        );
    }

    #[test]
    fn menu_id_roundtrips_to_the_template_name() {
        assert_eq!(
            template_name_from_menu_id("template:folders.yaml"),
            Some("folders.yaml")
        );
        assert_eq!(template_name_from_menu_id(TRAY_QUIT_ID), None);
        assert_eq!(template_name_from_menu_id("templates"), None);
    }

    #[test]
    fn reloading_reads_the_launchers_of_the_test_folder() {
        use plinth_infra::data_dir::DataDir;

        let (root, _) = folder("test-folder", &[]);
        let (own, other) = (root.join("own"), root.join("other"));
        for dir in [&own, &other] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let users = DataDir::user().map(|data| launchers_path(&data));
        let read_users = || users.as_ref().and_then(|path| std::fs::read(path).ok());
        let before = read_users();
        let (own_data, other_data) = (DataDir::test(&own).unwrap(), DataDir::test(&other).unwrap());
        let text = r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#;
        std::fs::write(own.join("launchers.json"), text).unwrap();
        let mut panel = notes_panel();

        // The folder with the file shows its launcher.
        let (changed, error) = reload_launchers(
            &mut panel,
            Some(&launchers_path(&own_data)),
            &Outputs::default(),
        );
        assert!(changed);
        assert_eq!(error, None);
        assert_eq!(page_ids(&panel), vec!["notes", "map"]);

        // The one without it has Plinth's own list, which has no `notes`.
        assert!(
            reload_launchers(
                &mut panel,
                Some(&launchers_path(&other_data)),
                &Outputs::default()
            )
            .0
        );
        assert_eq!(page_ids(&panel), vec!["map"]);

        // Reading writes nothing, in either or in the user's.
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(&own).unwrap().count(), 1);
        assert_eq!(
            std::fs::read_to_string(own.join("launchers.json")).unwrap(),
            text
        );
        assert_eq!(read_users(), before);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_locked_panel_greys_its_templates_and_says_why() {
        let (root, folders) = folders(
            "locked",
            &[
                ("first-keys.yaml", KEYS_TEMPLATE),
                ("folders.yaml", FOLDERS_TEMPLATE),
            ],
            &[
                ("broken.yaml", SHARED_CELL),
                ("folders.yaml", FOLDERS_TEMPLATE),
            ],
        );
        let why = [
            MenuLine::Header("Panel locked: unlock it to change template".into()),
            MenuLine::Separator,
        ];
        // The rest can still be used.
        let tail = [
            MenuLine::Separator,
            MenuLine::Action {
                id: "import-profile".into(),
                label: "Import Stream Deck profile…".into(),
            },
            MenuLine::Action {
                id: "reload-templates".into(),
                label: "Reload templates".into(),
            },
            MenuLine::Action {
                id: "open-templates-folder".into(),
                label: "Open templates folder".into(),
            },
        ];
        // The menu with its templates enabled or not.
        let menu = |enabled| {
            [
                MenuLine::Header("Built-in".into()),
                template_line(
                    "template:builtin:first-keys.yaml",
                    "first-keys",
                    enabled,
                    false,
                ),
                template_line("template:builtin:folders.yaml", "folders", enabled, true),
                MenuLine::Separator,
                MenuLine::Header("My templates".into()),
                template_line("template:broken.yaml", "broken (invalid)", enabled, false),
                template_line("template:folders.yaml", "folders", enabled, false),
            ]
        };
        let active = Some("builtin:folders.yaml");
        assert_eq!(
            templates_menu_for(&folders, active, PANEL_SIZE, true, UiLanguage::English),
            [&why[..], &menu(false), &tail].concat()
        );
        assert_eq!(
            templates_menu_for(&folders, active, PANEL_SIZE, false, UiLanguage::English),
            [&menu(true)[..], &tail].concat()
        );

        // Without any of the user's, the same line says so.
        let without_mine = [
            MenuLine::Header("Built-in".into()),
            template_line("template:builtin:a.yaml", "a", false, false),
            MenuLine::Separator,
            MenuLine::Header("My templates".into()),
            template_line("none", "(none)", false, false),
        ];
        assert_eq!(
            templates_menu_model(
                vec![entry("builtin:a.yaml")],
                Vec::new(),
                true,
                UiLanguage::English
            ),
            [&why[..], &without_mine, &tail].concat()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_menu_there_is_locks_and_unlocks_without_reading_anything() {
        let (root, folders) = folders(
            "again",
            &[("folders.yaml", FOLDERS_TEMPLATE)],
            &[("keys.yaml", KEYS_TEMPLATE)],
        );
        let menu = |active, locked| {
            templates_menu_for(
                &folders,
                Some(active),
                PANEL_SIZE,
                locked,
                UiLanguage::English,
            )
        };
        let lines = menu("keys.yaml", false);
        let expected = [
            menu("keys.yaml", true),
            menu("keys.yaml", false),
            menu("builtin:folders.yaml", true),
        ];
        // The folders may be gone: what was read is enough.
        std::fs::remove_dir_all(root).unwrap();

        assert_eq!(
            [
                menu_again(&lines, Some("keys.yaml"), true, UiLanguage::English),
                menu_again(&lines, Some("keys.yaml"), false, UiLanguage::English),
                menu_again(
                    &lines,
                    Some("builtin:folders.yaml"),
                    true,
                    UiLanguage::English
                ),
            ],
            expected
        );
    }

    /// The one Plinth opens with has a name of its own, which is not translated.
    #[test]
    fn the_menu_says_night_shift_in_every_language() {
        let (root, mut folders) = folders("night-shift", &[], &[]);
        folders.builtin =
            TemplateDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates"));
        for language in UiLanguage::ALL {
            let label = templates_menu_for(&folders, None, PANEL_SIZE, false, language)
                .into_iter()
                .find_map(|line| match line {
                    MenuLine::Template(entry) if entry.id == "template:builtin:desktop/" => {
                        Some(entry.label)
                    }
                    _ => None,
                });
            assert_eq!(label.as_deref(), Some("Night Shift"), "{language:?}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_menu_says_the_titles() {
        let keys = |name: &str| titled(KEYS_TEMPLATE, name);
        let (root, folders) = folders(
            "titles",
            &[
                (
                    "desktop/template.yaml",
                    &keys("{ en: Desktop, es: Escritorio }"),
                ),
                ("v-rising/template.yaml", &keys("V Rising")),
            ],
            &[
                ("a.yaml", &titled(SHARED_CELL, "Broken")),
                ("b.yaml", &keys("Mist")),
                ("c/template.yaml", KEYS_TEMPLATE),
                ("d.yaml", &keys("{ en: Fog, es: Bruma }")),
                // As one of Plinth's: the group it is in says which is which.
                ("e.yaml", &keys("V Rising")),
            ],
        );
        let menu = |language| -> Vec<(String, String, bool)> {
            templates_menu_for(&folders, Some("b.yaml"), PANEL_SIZE, false, language)
                .into_iter()
                .filter_map(|line| match line {
                    MenuLine::Template(entry) => Some((entry.id, entry.label, entry.checked)),
                    _ => None,
                })
                .collect()
        };
        // What a click is known by is the key, as ever.
        let expected = |[desktop, broken, fog]: [&str; 3]| {
            [
                ("template:builtin:desktop/", desktop, false),
                ("template:builtin:v-rising/", "V Rising", false),
                ("template:a.yaml", broken, false),
                ("template:b.yaml", "Mist", true),
                ("template:c/", "c/", false),
                ("template:d.yaml", fog, false),
                ("template:e.yaml", "V Rising", false),
            ]
            .map(|(id, label, checked)| (id.to_string(), label.to_string(), checked))
        };
        assert_eq!(
            menu(UiLanguage::English),
            expected(["Desktop", "Broken (invalid)", "Fog"])
        );
        assert_eq!(
            menu(UiLanguage::Spanish),
            expected(["Escritorio", "Broken (no válida)", "Bruma"])
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
