//! Importing a Stream Deck profile from the tray. The user picks a
//! `.streamDeckProfile`; Plinth reads it, translates it and writes the
//! template to a work folder of its own, where the loader checks
//! it as it checks any template ([`prepare_import`]). The `import` window
//! shows what was left out or changed. Only on `Import`, and in the folder
//! the user picks then, is the template written: to a hidden folder first,
//! renamed once complete, and never over a folder that exists
//! ([`finish_import`]). The launchers its keys need go to `launchers.json`
//! then, shown only if the user ticked them, and only then is that file
//! written. Cancelling, closing the window or importing deletes the work
//! folder ([`cancel_import`]). A profile with nothing Plinth can import
//! makes no template and no work folder ([`prepare`]): the window lists what
//! was left out, and `Save report…` writes its report only to the file the
//! user picks then ([`save_report_with`]).
//!
//! The native dialogs are [`RfdPicker`]'s: each is made on the main thread
//! and waited for on a blocking task, never in an event handler.

use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use plinth_application::ports::{Clock, ConfigStore, InputSender, KeySize, Layout};
use plinth_application::{GameKeybindProvider, TemplateError};
use plinth_domain::{contrast_failures, ContrastFailure, PanelSize, Template};
use plinth_infra::data_dir::DataDir;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::launchers::{
    default_launchers, launchers_json, launchers_path, merge_launchers, read_launchers,
    LauncherEntry, LaunchersFileError, LAUNCHERS_FILE,
};
use plinth_infra::streamdeck::{
    read_profile, translate, ImportOptions, LaunchKind, Note, NoteKind, ProfileError,
    ProposedLauncher, ReportOnly, Translation, MAX_PROFILE_BYTES,
};
use plinth_infra::template_dir::{free_name, TemplateDir, TemplatePackage, FOLDER_TEMPLATE_FILE};
use plinth_infra::template_edit::retitled;
use plinth_infra::template_fs::FsTemplateSource;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{AppPanel, ContrastFailureDto, Outputs, PANEL_CHANGED_EVENT};
use crate::displays::in_turn;
use crate::panel::Panel;
use crate::say::{language_now, Failure, Label, UiLanguage};
use crate::templates::{FreeTitle, TemplateFolders};
use crate::tray::{rebuild_templates_menu, reload_launchers};
use crate::window::{build_import_window, IMPORT_WINDOW_LABEL, SETTINGS_WINDOW_LABEL};

/// The report written next to an imported template.
pub const REPORT_FILE: &str = "import-report.json";

/// Where the dialogs of the import come from: the system's, or a test's.
pub trait ProfilePicker: Send + Sync {
    /// The profile the user picked, or `None` if they cancelled.
    fn pick_profile(&self) -> Option<PathBuf>;
    /// The folder the user picked to import into, starting at `start` when
    /// given, or `None` if they cancelled.
    fn pick_folder(&self, start: Option<&Path>) -> Option<PathBuf>;
    /// The file the user picked to save a report as, starting at `start`
    /// when given and named `name`, or `None` if they cancelled.
    fn pick_report_file(&self, start: Option<&Path>, name: &str) -> Option<PathBuf>;
}

/// The system's file dialogs. Each one is made on the main thread and
/// waited for on the calling thread, which must not be the main one.
pub struct RfdPicker<R: Runtime> {
    app: AppHandle<R>,
    /// Whether the profile is asked for over Plinth settings, and not apart.
    over_settings: bool,
}

impl<R: Runtime> RfdPicker<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self {
            app,
            over_settings: false,
        }
    }

    /// The one whose profile is asked for from Plinth settings, which are
    /// always on top: apart, its dialog would open under them.
    fn over_settings(app: AppHandle<R>) -> Self {
        Self {
            app,
            over_settings: true,
        }
    }

    /// The words of a dialog, in the language Plinth speaks now.
    fn say(&self, label: Label<'_>) -> String {
        language_now(&self.app).say(&label)
    }

    /// Makes the dialog `open` gives on the main thread and waits here for
    /// what the user picks.
    fn wait_for(&self, open: impl FnOnce() -> Dialog + Send + 'static) -> Option<PathBuf> {
        let (sender, receiver) = std::sync::mpsc::channel();
        if let Err(e) = self.app.run_on_main_thread(move || {
            let _ = sender.send(open());
        }) {
            eprintln!("plinth: could not open the dialog: {e}");
            return None;
        }
        let dialog = receiver.recv().ok()?;
        tauri::async_runtime::block_on(dialog).map(|file| file.path().to_path_buf())
    }
}

/// Asks for the file of a program, over Plinth settings, which is always on
/// top: `None` if the user picks none.
pub(crate) async fn pick_program<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Option<PathBuf>, String> {
    pick_over_settings(app, Label::ChooseProgram, Label::ProgramFiles, &["exe"])
        .await
        .map_err(|why| language_now(app).explain(&Failure::DialogBroke(&why)))
}

/// Asks for the file of a picture, the same way. What breaks is said as the
/// system says it.
pub(crate) async fn pick_picture_file<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Option<PathBuf>, String> {
    let files = &["png", "jpg", "jpeg", "webp", "gif", "svg"];
    pick_over_settings(app, Label::ChoosePicture, Label::PictureFiles, files).await
}

/// Asks for a file that ends in one of `extensions`, over Plinth settings.
async fn pick_over_settings<R: Runtime>(
    app: &AppHandle<R>,
    title: Label<'_>,
    kind: Label<'_>,
    extensions: &'static [&'static str],
) -> Result<Option<PathBuf>, String> {
    let settings = app.get_webview_window(SETTINGS_WINDOW_LABEL);
    let picker = RfdPicker::new(app.clone());
    let (title, kind) = (picker.say(title), picker.say(kind));
    picked_apart(move || {
        picker.wait_for(move || {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title(title)
                .add_filter(kind, extensions);
            if let Some(settings) = &settings {
                dialog = dialog.set_parent(settings);
            }
            Box::pin(dialog.pick_file())
        })
    })
    .await
}

/// Does `pick`, which waits for the user, where waiting is allowed: a command
/// that waited by itself would break before its dialog opens. A `pick` that
/// breaks is told, as the system says it.
pub(crate) async fn picked_apart(
    pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
) -> Result<Option<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(pick)
        .await
        .map_err(|e| e.to_string())
}

/// A dialog as `rfd` gives it: a future of the file or folder picked.
type Dialog = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>;

/// The dialog that asks for the profile to import, in `language`.
fn profile_dialog(language: UiLanguage) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new()
        .set_title(language.say(&Label::ImportProfile))
        .add_filter(language.say(&Label::ProfileFiles), &["streamDeckProfile"])
}

/// The dialog that asks for the folder of a template, in `language`, starting
/// at `start` when given.
fn folder_dialog(language: UiLanguage, start: Option<&Path>) -> rfd::AsyncFileDialog {
    let dialog = rfd::AsyncFileDialog::new().set_title(language.say(&Label::ChooseTemplateFolder));
    match start {
        Some(start) => dialog.set_directory(start),
        None => dialog,
    }
}

/// The dialog that asks where to save a report, in `language`, starting at
/// `start` when given and named `name`.
fn report_dialog(language: UiLanguage, start: Option<&Path>, name: &str) -> rfd::AsyncFileDialog {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(language.say(&Label::SaveReport))
        .add_filter("JSON", &["json"])
        .set_file_name(name);
    match start {
        Some(start) => dialog.set_directory(start),
        None => dialog,
    }
}

impl<R: Runtime> ProfilePicker for RfdPicker<R> {
    fn pick_profile(&self) -> Option<PathBuf> {
        let mut dialog = profile_dialog(language_now(&self.app));
        let settings = self
            .over_settings
            .then(|| self.app.get_webview_window(SETTINGS_WINDOW_LABEL))
            .flatten();
        self.wait_for(move || {
            if let Some(settings) = &settings {
                dialog = dialog.set_parent(settings);
            }
            Box::pin(dialog.pick_file())
        })
    }

    fn pick_folder(&self, start: Option<&Path>) -> Option<PathBuf> {
        let dialog = folder_dialog(language_now(&self.app), start);
        self.wait_for(move || Box::pin(dialog.pick_folder()))
    }

    fn pick_report_file(&self, start: Option<&Path>, name: &str) -> Option<PathBuf> {
        let dialog = report_dialog(language_now(&self.app), start, name);
        self.wait_for(move || Box::pin(dialog.save_file()))
    }
}

/// The largest grid, up to 4×10, a template of one button that covers it
/// all and the sidebar of an imported one loads with on a panel of `size`
/// with keys of `key`: rows, then columns.
///
/// One template source loads every grid it tries.
pub fn max_grid(size: PanelSize, key: KeySize) -> (u8, u8) {
    let Ok(source) = FsTemplateSource::new(StaticKeybindProvider::none().catalog()) else {
        return (1, 1);
    };
    let fits = |rows: u8, cols: u8| {
        source
            .load_package(&TemplatePackage::single_file(grid_template(rows, cols)))
            .is_ok_and(|template| template.check_fit_keys(size, key.px()).is_ok())
    };
    let rows = (1..=4).rev().find(|&rows| fits(rows, 1)).unwrap_or(1);
    let cols = (1..=10).rev().find(|&cols| fits(rows, cols)).unwrap_or(1);
    (rows, cols)
}

/// The key size a profile's pages are split for: the one the user chose with
/// `Fixed keys`; with `Fill screen`, which sizes the keys itself, the
/// smallest.
pub fn import_key(layout: Layout, key: KeySize) -> KeySize {
    match layout {
        Layout::Fill => KeySize::Small,
        Layout::FixedKeys => key,
    }
}

/// A template of `rows` by `cols` keys, all covered by one button, with
/// the sidebar of an imported template.
fn grid_template(rows: u8, cols: u8) -> String {
    format!(
        r#"schema_version: "1"
metadata: {{ game: "Stream Deck", version: "1", author: "Stream Deck" }}
grid: {{ rows: {rows}, cols: {cols} }}
pages:
  - id: page_1
    components:
      - {{ id: all, position: {{ row: 0, col: 0, row_span: {rows}, col_span: {cols} }}, keys: "a", label: "All" }}
sidebar:
  default_side: right
  components:
    - {{ id: side_back, position: {{ row: 0, col: 0 }}, action: "app.back", label: "Back" }}
    - {{ id: side_home, position: {{ row: 1, col: 0 }}, action: "app.home", label: "Home" }}
    - {{ id: side_lock, position: {{ row: 2, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
    - {{ id: side_mouse, position: {{ row: 3, col: 0 }}, action: "app.toggle_mouse_guard", label: "Mouse" }}
    - {{ id: side_quit, position: {{ row: 4, col: 0 }}, action: "app.quit", label: "Quit" }}
"#
    )
}

/// A profile translated and checked, waiting for the user's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingImport {
    /// The profile's file name, as messages name it.
    pub file_name: String,
    pub translation: Translation,
    /// The work folder the template was written to and checked in.
    pub staging: PathBuf,
    /// The pairs of the template's colours that fall short of their
    /// contrast: a warning, never a reason to refuse it.
    pub contrast: Vec<ContrastFailure>,
}

/// A profile picked, as the window shows it: a template to import, or,
/// when it has nothing Plinth can import, only its report, to save.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportReady {
    Template(PendingImport),
    ReportOnly {
        /// The profile's file name, as messages name it.
        file_name: String,
        report: ReportOnly,
    },
}

/// Why the profile of a file cannot be imported. It is kept, and said in the
/// language Plinth speaks then ([`import_summary_of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportError {
    /// The profile's file name.
    pub file: String,
    pub why: ImportProblem,
}

/// What is wrong with it.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportProblem {
    /// The file was not read: what the system says.
    Unreadable(String),
    /// It is not a profile Plinth imports.
    Profile(Box<ProfileError>),
    /// Its template was not written to the work folder: what the system says.
    NotPrepared(String),
    /// Its template does not load.
    DoesNotLoad(TemplateError),
}

/// Why something of an import was not written. What the system says goes as it
/// says it.
#[derive(Debug, Clone, PartialEq)]
pub enum NotWritten {
    Template(String),
    Report(String),
    /// The report asked for is of a profile that makes a template, and goes
    /// next to it.
    ReportOfATemplate,
    /// There is no folder for the launchers.
    NoLaunchersFolder,
    /// The launchers of the user cannot be read, so they are left as they are.
    LaunchersKept(LaunchersFileError),
    Launchers(String),
}

/// The import the window shows, as Tauri state: none, one ready, or why
/// the profile picked cannot be imported.
pub type ImportState = Mutex<Option<Result<ImportReady, ImportError>>>;

/// Reads the profile at `profile`, translates it for a panel of `size` with
/// keys of `key` and the user's `launchers`, writes the template to
/// `staging_root/<folder name>/` and checks it there as the panel would.
/// Every error names the file; a profile that is refused, or a template
/// that does not load, leaves no work folder behind. A profile with nothing
/// Plinth can import is refused: [`prepare`] keeps its report.
pub fn prepare_import(
    profile: &Path,
    size: PanelSize,
    key: KeySize,
    launchers: Vec<LauncherEntry>,
    staging_root: &Path,
) -> Result<PendingImport, ImportError> {
    match prepare(profile, size, key, launchers, staging_root)? {
        ImportReady::Template(pending) => Ok(pending),
        ImportReady::ReportOnly { file_name, report } => Err(ImportError {
            file: file_name,
            why: ImportProblem::Profile(Box::new(ProfileError::NothingToImport { report })),
        }),
    }
}

/// [`prepare_import`], but a profile with nothing Plinth can import is
/// ready as its report, written nowhere, and leaves no work folder.
pub fn prepare(
    profile: &Path,
    size: PanelSize,
    key: KeySize,
    launchers: Vec<LauncherEntry>,
    staging_root: &Path,
) -> Result<ImportReady, ImportError> {
    let file_name = profile.file_name().map_or_else(
        || profile.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let refused = |why: ImportProblem| ImportError {
        file: file_name.clone(),
        why,
    };
    let bytes = read_capped(profile).map_err(refused)?;
    let sd = read_profile(&bytes).map_err(|e| refused(ImportProblem::Profile(Box::new(e))))?;
    let (max_rows, max_cols) = max_grid(size, key);
    let options = ImportOptions {
        max_rows,
        max_cols,
        launchers,
    };
    let translation = match translate(&sd, &options) {
        Ok(translation) => translation,
        Err(ProfileError::NothingToImport { report }) => {
            return Ok(ImportReady::ReportOnly { file_name, report })
        }
        Err(e) => return Err(refused(ImportProblem::Profile(Box::new(e)))),
    };
    let mut translation = translation;
    let staging = staging_root.join(&translation.folder_name);
    write_template(&staging, &translation, &translation.yaml, false).map_err(|e| {
        remove_folder(&staging);
        refused(ImportProblem::NotPrepared(e.to_string()))
    })?;
    let checked = TemplateDir::new(staging_root.to_path_buf())
        .read(&format!("{}/", translation.folder_name))
        .and_then(|package| load_template(&package, size));
    let template = match checked {
        Ok(template) => template,
        Err(why) => {
            remove_folder(&staging);
            return Err(refused(ImportProblem::DoesNotLoad(why)));
        }
    };
    let contrast = contrast_failures(&template);
    translation.report_json = with_contrast_notes(&translation.report_json, &template, &contrast);
    Ok(ImportReady::Template(PendingImport {
        file_name,
        translation,
        staging,
        contrast,
    }))
}

/// The template of `package`, loaded as a panel of `size` loads it.
fn load_template(package: &TemplatePackage, size: PanelSize) -> Result<Template, TemplateError> {
    let template =
        FsTemplateSource::new(StaticKeybindProvider::none().catalog())?.load_package(package)?;
    template.check_fit_keys(size, KeySize::Small.px())?;
    Ok(template)
}

/// `report`, `import-report.json`, with a note of kind `changed` after its
/// own for each of `failures` of `template`: the page and cell of its
/// button, and its label (its id without one), or `profile` and `Theme` for
/// the theme's. A report that is not JSON is left as it is.
fn with_contrast_notes(report: &str, template: &Template, failures: &[ContrastFailure]) -> String {
    if failures.is_empty() {
        return report.to_string();
    }
    let Ok(mut written) = serde_json::from_str::<serde_json::Value>(report) else {
        return report.to_string();
    };
    let Some(notes) = written["notes"].as_array_mut() else {
        return report.to_string();
    };
    for failure in failures {
        let button = failure.component.as_ref().and_then(|id| {
            template
                .pages()
                .iter()
                .chain(template.folders().iter().flat_map(|folder| folder.pages()))
                .find_map(|page| Some((page, page.components().iter().find(|c| &c.id == id)?)))
        });
        // The theme's own pairs are the profile's: no button has them.
        let (page, position, title) = match button {
            Some((page, button)) => (
                page.id().as_str().to_string(),
                Some(format!("{},{}", button.position.row, button.position.col)),
                button
                    .visual
                    .label
                    .clone()
                    .unwrap_or_else(|| button.id.as_str().to_string()),
            ),
            None => ("profile".to_string(), None, "Theme".to_string()),
        };
        notes.push(serde_json::json!({
            "kind": NoteKind::Changed.as_str(),
            "page": page,
            "position": position,
            "title": title,
            "reason": format!(
                "Low contrast: `{}` on `{}` is {:.1}:1, and it needs {}:1.",
                failure.foreground,
                failure.background,
                contrast_said(failure.ratio),
                failure.required
            ),
            "action": serde_json::Value::Null,
        }));
    }
    let mut text = serde_json::to_string_pretty(&written).expect("a report is JSON");
    text.push('\n');
    text
}

/// `ratio` with one decimal, never rounded up, as the window says it (`contrastSaid`): one that is just
/// short would be said as enough. The small part keeps one that is exact and is held just under.
fn contrast_said(ratio: f64) -> f64 {
    (ratio * 10.0 + 1e-9).floor() / 10.0
}

/// Asks with `picker` for the file to save the report of `ready` as,
/// starting at `start` and named `<folder name>.import-report.json`, and
/// writes the report there as it is. Says where, or `None` if the dialog
/// was cancelled. Only a profile with nothing to import is saved this way. What
/// fails is said in `language`.
pub fn save_report_with(
    picker: &dyn ProfilePicker,
    ready: &ImportReady,
    start: Option<&Path>,
    language: UiLanguage,
) -> Result<Option<PathBuf>, String> {
    let failed = |why: NotWritten| language.explain(&Failure::NotWritten(&why));
    let ImportReady::ReportOnly { report, .. } = ready else {
        return Err(failed(NotWritten::ReportOfATemplate));
    };
    let name = format!("{}.{REPORT_FILE}", report.folder_name);
    let Some(file) = picker.pick_report_file(start, &name) else {
        return Ok(None);
    };
    std::fs::write(&file, &report.report_json)
        .map_err(|e| failed(NotWritten::Report(e.to_string())))?;
    Ok(Some(file))
}

/// The bytes of the file at `path`, at most [`MAX_PROFILE_BYTES`].
fn read_capped(path: &Path) -> Result<Vec<u8>, ImportProblem> {
    let unreadable = |e: std::io::Error| ImportProblem::Unreadable(e.to_string());
    let file = std::fs::File::open(path).map_err(unreadable)?;
    let mut bytes = Vec::new();
    file.take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PROFILE_BYTES {
        return Err(ImportProblem::Profile(Box::new(ProfileError::TooLarge)));
    }
    Ok(bytes)
}

/// Writes `yaml`, `translation`'s template, to the folder `dir`, made anew,
/// with its images and, when `report`, `import-report.json`.
fn write_template(
    dir: &Path,
    translation: &Translation,
    yaml: &str,
    report: bool,
) -> std::io::Result<()> {
    if std::fs::symlink_metadata(dir).is_ok() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FOLDER_TEMPLATE_FILE), yaml)?;
    for (path, bytes) in &translation.images {
        // `images/<button id>.<ext>`, as the translation names them: only
        // plain names, so nothing is written out of `dir`.
        let relative = Path::new(path);
        if !relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("`{path}` is not a path inside the template"),
            ));
        }
        let file = dir.join(relative);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(file, bytes)?;
    }
    if report {
        std::fs::write(dir.join(REPORT_FILE), &translation.report_json)?;
    }
    Ok(())
}

/// Deletes the folder `dir`, if it is there. A failure goes to the log.
fn remove_folder(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("plinth: could not delete `{}`: {e}", dir.display()),
    }
}

/// Writes the template of `pending` to a new folder of `dest`, named as
/// the profile, or `<name> 2`, `<name> 3`… when that one exists: first to
/// `.<name>.importing`, then renamed. In the user's folder its title has the
/// same number ([`TemplateFolders::free_title`]); elsewhere it is the one of
/// the profile. Says where it went, and whether that
/// is the user's folder of `folders`, where the tray lists it. Then every launcher the
/// template proposes goes to `launchers_file` ([`add_launchers`]), shown if
/// its name is in `accepted`; with none proposed, the file is not touched.
/// The template is written even when the launchers cannot be, and
/// `launchers_error` says why, in `language`, as any other error.
pub fn finish_import(
    pending: &PendingImport,
    dest: &Path,
    folders: &TemplateFolders,
    accepted: &[String],
    launchers_file: Option<&Path>,
    language: UiLanguage,
) -> Result<ImportDoneDto, String> {
    let base = &pending.translation.folder_name;
    let say = |why: NotWritten| language.explain(&Failure::NotWritten(&why));
    let failed = |e: std::io::Error| say(NotWritten::Template(e.to_string()));
    let in_my_templates = same_folder(dest, folders.user.root());
    let free = if in_my_templates {
        free_among(folders, &pending.translation)
    } else {
        FreeTitle {
            title: pending.translation.title.clone(),
            folder: free_name(dest, base),
        }
    };
    let yaml = retitled(&pending.translation.yaml, &free.title)
        .map_err(|error| say(NotWritten::Template(error.to_string())))?;
    let target = dest.join(free.folder);
    let temporary = dest.join(format!(".{base}.importing"));
    if let Err(e) = write_template(&temporary, &pending.translation, &yaml, true) {
        remove_folder(&temporary);
        return Err(failed(e));
    }
    if let Err(e) = std::fs::rename(&temporary, &target) {
        remove_folder(&temporary);
        return Err(failed(e));
    }
    let proposed = &pending.translation.launchers;
    let launchers_error = if proposed.is_empty() {
        None
    } else {
        launchers_file
            .ok_or(NotWritten::NoLaunchersFolder)
            .and_then(|file| add_launchers(file, proposed, accepted))
            .err()
            .map(say)
    };
    Ok(ImportDoneDto {
        path: Some(target.display().to_string()),
        in_my_templates,
        launchers_error,
    })
}

/// The title and the folder of the template of `translation` among those of the
/// user, in `folders`: both of the profile, with the same number.
fn free_among(folders: &TemplateFolders, translation: &Translation) -> FreeTitle {
    folders.free_title_in(&translation.title, &translation.folder_name)
}

/// Adds `proposed` to the `launchers.json` at `file`, after what it has, or
/// after Plinth's own list when there is no file ([`merge_launchers`]):
/// written to a file next to it first, then renamed over it. A file that
/// is not valid is left as it is, and so is a file that cannot be read:
/// the error says why.
fn add_launchers(
    file: &Path,
    proposed: &[ProposedLauncher],
    accepted: &[String],
) -> Result<(), NotWritten> {
    let current = read_launchers(file).map_err(NotWritten::LaunchersKept)?;
    let text = launchers_json(&merge_launchers(current, proposed, accepted));
    let failed = |e: std::io::Error| NotWritten::Launchers(e.to_string());
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let temporary = file.with_file_name(format!(".{LAUNCHERS_FILE}.importing"));
    let written = std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, file));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(failed(e));
    }
    Ok(())
}

/// Whether `a` and `b` are the same folder.
fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Lets `pending` go: its work folder is deleted.
pub fn cancel_import(pending: PendingImport) {
    remove_folder(&pending.staging);
}

/// What the `import` window shows: the profile, the template it makes and
/// every note; with `report_only`, the notes of a profile with nothing to
/// import, and no template; or only why it cannot be imported, in `error`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummaryDto {
    pub profile: String,
    pub folder_name: String,
    /// The title the template will have.
    pub title: String,
    pub pages: u32,
    pub buttons: u32,
    pub notes: Vec<NoteDto>,
    pub launchers: Vec<LauncherDto>,
    /// The pairs of the template's colours that fall short of their
    /// contrast, which `import-report.json` lists too as changed.
    pub contrast: Vec<ContrastFailureDto>,
    /// The profile has nothing to import: only its report can be saved.
    pub report_only: bool,
    pub error: Option<String>,
}

/// A note as the window shows it: `kind` is `"lost"` or `"changed"`, and
/// `position` is `"row,col"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDto {
    pub kind: String,
    pub page: String,
    pub position: Option<String>,
    pub title: String,
    pub reason: String,
}

/// A launcher the template proposes: `kind` is `"link"` or `"program"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherDto {
    pub name: String,
    pub target: String,
    pub kind: String,
}

/// What `Import` did: where the template went, or `None` if the folder
/// dialog was cancelled; whether that is the user's templates folder; and
/// why `launchers.json` was not written, if so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDoneDto {
    pub path: Option<String>,
    pub in_my_templates: bool,
    pub launchers_error: Option<String>,
}

/// The window's summary of `import`, in `language`, with the title it gets among
/// the templates of `folders`.
pub fn import_summary_of(
    import: &Result<ImportReady, ImportError>,
    folders: &TemplateFolders,
    language: UiLanguage,
) -> ImportSummaryDto {
    let pending = match import {
        Ok(ImportReady::Template(pending)) => pending,
        Ok(ImportReady::ReportOnly { report, .. }) => {
            return ImportSummaryDto {
                profile: report.profile.clone(),
                folder_name: report.folder_name.clone(),
                title: String::new(),
                pages: 0,
                buttons: 0,
                notes: note_dtos(&report.notes, language),
                launchers: Vec::new(),
                contrast: Vec::new(),
                report_only: true,
                error: None,
            }
        }
        Err(error) => {
            return ImportSummaryDto {
                profile: String::new(),
                folder_name: String::new(),
                title: String::new(),
                pages: 0,
                buttons: 0,
                notes: Vec::new(),
                launchers: Vec::new(),
                contrast: Vec::new(),
                report_only: false,
                error: Some(language.explain(&Failure::Import(error))),
            }
        }
    };
    let translation = &pending.translation;
    let profile = serde_json::from_str::<serde_json::Value>(&translation.report_json)
        .ok()
        .and_then(|report| report["profile"].as_str().map(str::to_string))
        .unwrap_or_default();
    ImportSummaryDto {
        profile,
        folder_name: translation.folder_name.clone(),
        title: free_among(folders, translation).title,
        pages: translation.pages,
        buttons: translation.buttons,
        notes: note_dtos(&translation.notes, language),
        launchers: translation
            .launchers
            .iter()
            .map(|launcher| LauncherDto {
                name: launcher.name.clone(),
                target: launcher.target.clone(),
                kind: match launcher.kind {
                    LaunchKind::Link => "link",
                    LaunchKind::Program => "program",
                }
                .into(),
            })
            .collect(),
        contrast: pending
            .contrast
            .iter()
            .map(ContrastFailureDto::from)
            .collect(),
        report_only: false,
        error: None,
    }
}

/// `notes` as the window shows them, in `language`.
fn note_dtos(notes: &[Note], language: UiLanguage) -> Vec<NoteDto> {
    notes
        .iter()
        .map(|note| NoteDto {
            kind: note.kind.as_str().into(),
            page: note.page.clone(),
            position: note.position.map(|(row, col)| format!("{row},{col}")),
            title: note.title.clone(),
            reason: language.note(&note.reason),
        })
        .collect()
}

/// The launchers the user has now: those of the `launchers.json` of `data`, Plinth's
/// own without the file, and none when it is not valid.
fn current_launchers(data: &DataDir) -> Vec<LauncherEntry> {
    match read_launchers(&launchers_path(data)) {
        Ok(Some(entries)) => entries,
        Ok(None) => default_launchers(),
        Err(_) => Vec::new(),
    }
}

/// Set while a profile is being picked and prepared, so a second click on
/// the tray does not open a second dialog.
static PICKING: AtomicBool = AtomicBool::new(false);

/// The tray's `Import Stream Deck profile…`: brings the `import` window to
/// the front if it is open. Otherwise, on a blocking task, asks for a
/// profile, prepares it and opens the window on it. A dialog cancelled does
/// nothing.
pub fn start_import<R: Runtime>(app: &AppHandle<R>) {
    import_with(app, RfdPicker::new(app.clone()));
}

/// [`start_import`], for who asks from Plinth settings.
pub(crate) fn start_import_over_settings<R: Runtime>(app: &AppHandle<R>) {
    import_with(app, RfdPicker::over_settings(app.clone()));
}

fn import_with<R: Runtime>(app: &AppHandle<R>, picker: RfdPicker<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(window) = app.get_webview_window(IMPORT_WINDOW_LABEL) {
            if let Err(e) = window.show().and_then(|()| window.set_focus()) {
                eprintln!("plinth: could not bring the import window to the front: {e}");
            }
            return;
        }
        if PICKING.swap(true, Ordering::SeqCst) {
            return;
        }
        let picked = picker.pick_profile();
        if let Some(profile) = picked {
            let prepared = prepare_for(&app, &profile);
            replace_pending(&app, Some(prepared));
            if let Err(e) = build_import_window(&app) {
                eprintln!("plinth: could not open the import window: {e}");
                replace_pending(&app, None);
            }
        }
        PICKING.store(false, Ordering::SeqCst);
    });
}

/// What `panel` says a profile is imported for: its size, and the key size its layout asks for
/// ([`import_key`]) from the one the user chose, even where the template on screen does not fit it.
fn import_target<I, P, C, S>(panel: &Panel<I, P, C, S>) -> (PanelSize, KeySize)
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    (panel.size(), import_key(panel.layout(), panel.key_size()))
}

/// [`prepare`] for what the panel says ([`import_target`]), in the work folder of Plinth's
/// [`DataDir`].
fn prepare_for<R: Runtime>(app: &AppHandle<R>, profile: &Path) -> Result<ImportReady, ImportError> {
    let (size, key) = {
        let panel = app.state::<Mutex<AppPanel>>();
        let panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
        import_target(&panel)
    };
    let data = app.state::<DataDir>();
    prepare(
        profile,
        size,
        key,
        current_launchers(&data),
        data.import_dir(),
    )
}

/// Puts `next` as the import the window shows; the one before, if ready,
/// is cancelled.
fn replace_pending<R: Runtime>(app: &AppHandle<R>, next: Option<Result<ImportReady, ImportError>>) {
    let state = app.state::<ImportState>();
    let previous = match state.lock() {
        Ok(mut current) => std::mem::replace(&mut *current, next),
        Err(_) => {
            eprintln!("plinth: the import state is poisoned");
            return;
        }
    };
    if let Some(Ok(ImportReady::Template(pending))) = previous {
        cancel_import(pending);
    }
}

/// Lets go of the import the window shows, deleting its work folder: when
/// the window is cancelled or closed.
pub fn discard_pending<R: Runtime>(app: &AppHandle<R>) {
    replace_pending(app, None);
}

/// The profile picked, `import`, or why there is none to go on with, in
/// `language`.
fn ready_of(
    import: Option<&Result<ImportReady, ImportError>>,
    language: UiLanguage,
) -> Result<&ImportReady, String> {
    match import {
        Some(Ok(ready)) => Ok(ready),
        Some(Err(error)) => Err(language.explain(&Failure::Import(error))),
        None => Err(language.explain(&Failure::NoImport)),
    }
}

/// The template `import` makes, or why it makes none, in `language`.
fn template_of(
    import: Option<&Result<ImportReady, ImportError>>,
    language: UiLanguage,
) -> Result<&PendingImport, String> {
    match ready_of(import, language)? {
        ImportReady::Template(pending) => Ok(pending),
        ImportReady::ReportOnly { file_name, .. } => {
            Err(language.explain(&Failure::NothingToImport { file: file_name }))
        }
    }
}

/// What the window shows of `import`, or that there is none, in `language`.
pub(crate) fn summary_of(
    import: Option<&Result<ImportReady, ImportError>>,
    folders: &TemplateFolders,
    language: UiLanguage,
) -> Result<ImportSummaryDto, String> {
    import
        .map(|import| import_summary_of(import, folders, language))
        .ok_or_else(|| language.explain(&Failure::NoImport))
}

/// `Import`: asks for the folder, starting at the user's templates folder
/// if it exists, and writes the template there, and its launchers to
/// `launchers.json`. Then the work folder goes, the panel reads the
/// launchers again when they were written, and the tray lists the
/// templates again. A folder dialog cancelled changes nothing: the window
/// still offers `Import`.
pub async fn accept_import<R: Runtime>(
    app: &AppHandle<R>,
    accepted: Vec<String>,
) -> Result<ImportDoneDto, String> {
    let pending = {
        let state = app.state::<ImportState>();
        let current = state.lock().map_err(|e| e.to_string())?;
        template_of(current.as_ref(), language_now(app))?.clone()
    };
    let proposes_launchers = !pending.translation.launchers.is_empty();
    let my_templates = app.state::<TemplateFolders>().user.root().to_path_buf();
    let launchers = launchers_path(app.state::<DataDir>().inner());
    let written = launchers.clone();
    let handle = app.clone();
    let done = tauri::async_runtime::spawn_blocking(move || {
        let start = my_templates.is_dir().then(|| my_templates.clone());
        match RfdPicker::new(handle.clone()).pick_folder(start.as_deref()) {
            // In turn with whatever else gives a title.
            Some(dest) => in_turn(|| {
                finish_import(
                    &pending,
                    &dest,
                    &handle.state::<TemplateFolders>(),
                    &accepted,
                    Some(&written),
                    language_now(&handle),
                )
            }),
            None => Ok(ImportDoneDto {
                path: None,
                in_my_templates: false,
                launchers_error: None,
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())??;
    if done.path.is_some() {
        discard_pending(app);
        let launchers_changed = match app.state::<Mutex<AppPanel>>().lock() {
            Ok(mut panel) => {
                let changed = proposes_launchers
                    && done.launchers_error.is_none()
                    && reload_launchers(&mut panel, Some(&launchers), &app.state::<Outputs>()).0;
                rebuild_templates_menu(app, &panel);
                changed
            }
            Err(_) => {
                eprintln!("plinth: the panel state is poisoned");
                false
            }
        };
        if launchers_changed {
            if let Err(e) = app.emit(PANEL_CHANGED_EVENT, ()) {
                eprintln!("plinth: could not tell the UI the panel changed: {e}");
            }
        }
    }
    Ok(done)
}

/// `Save report…`: asks where to save the report of a profile with nothing
/// to import, starting at the user's documents folder, and writes it
/// there. Then the import goes, as after `Import`. A file dialog cancelled
/// changes nothing: the window still offers `Save report…`.
pub async fn save_import_report<R: Runtime>(app: &AppHandle<R>) -> Result<ImportDoneDto, String> {
    let ready = {
        let state = app.state::<ImportState>();
        let current = state.lock().map_err(|e| e.to_string())?;
        ready_of(current.as_ref(), language_now(app))?.clone()
    };
    let documents = app.path().document_dir().ok().filter(|dir| dir.is_dir());
    let handle = app.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        save_report_with(
            &RfdPicker::new(handle.clone()),
            &ready,
            documents.as_deref(),
            language_now(&handle),
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    if saved.is_some() {
        discard_pending(app);
    }
    Ok(ImportDoneDto {
        path: saved.map(|file| file.display().to_string()),
        in_my_templates: false,
        launchers_error: None,
    })
}

/// `Cancel`, or `Close` once imported: lets the import go and closes the
/// window.
pub fn cancel_and_close<R: Runtime>(app: &AppHandle<R>) {
    discard_pending(app);
    if let Some(window) = app.get_webview_window(IMPORT_WINDOW_LABEL) {
        if let Err(e) = window.close() {
            eprintln!("plinth: could not close the import window: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::PANEL_SIZE;
    use crate::templates::columns_template;
    use crate::templates::no_folders;
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_infra::streamdeck::{Note, NoteKind, NoteReason, ProposedLauncher};

    /// What [`picked_apart`] answers inside a command: a task of the runtime,
    /// as Tauri runs the `async` ones.
    fn picked_in_a_command(
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) -> Result<Option<PathBuf>, String> {
        let command = tauri::async_runtime::spawn(picked_apart(pick));
        tauri::async_runtime::block_on(command).expect("the command answers")
    }

    #[test]
    fn a_dialog_is_waited_for_inside_a_command() {
        // As `RfdPicker::wait_for` waits for its dialog.
        let file = PathBuf::from("game.exe");
        for picked in [Some(file), None] {
            let answer = picked.clone();
            assert_eq!(
                picked_in_a_command(|| tauri::async_runtime::block_on(async { answer })),
                Ok(picked)
            );
        }
    }

    #[test]
    fn a_dialog_that_breaks_is_told() {
        let why = picked_in_a_command(|| panic!("the dialog broke")).unwrap_err();
        assert!(!why.is_empty());
    }

    #[test]
    fn a_profile_is_split_for_the_smallest_keys_with_fill_screen() {
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            assert_eq!(import_key(Layout::Fill, key), KeySize::Small, "{key:?}");
            assert_eq!(import_key(Layout::FixedKeys, key), key);
        }
    }

    #[test]
    fn a_profile_is_imported_for_the_size_chosen_even_where_the_template_uses_a_smaller_one() {
        // Nine columns: in the window, `Fixed keys` can only use `Small` ones.
        let mut panel = Panel::new(
            &TemplatePackage::single_file(columns_template(9)),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap();
        panel.set_key_size(KeySize::Large);
        assert_eq!(import_target(&panel), (PANEL_SIZE, KeySize::Small));
        panel.set_layout(Layout::FixedKeys);
        assert_eq!(panel.key_in_use(), KeySize::Small);
        assert_eq!(import_target(&panel), (PANEL_SIZE, KeySize::Large));
    }

    fn pending() -> PendingImport {
        PendingImport {
            file_name: "MESH.streamDeckProfile".into(),
            translation: Translation {
                folder_name: "MESH".into(),
                title: "MESH LIVE".into(),
                yaml: String::new(),
                images: Vec::new(),
                notes: vec![
                    Note {
                        kind: NoteKind::Lost,
                        page: "page_1".into(),
                        position: Some((0, 2)),
                        title: "Sky".into(),
                        reason: NoteReason::Unsupported {
                            action: "com.elgato.streamdeck.system.text".into(),
                        },
                        action: None,
                    },
                    Note {
                        kind: NoteKind::Changed,
                        page: "profile".into(),
                        position: None,
                        title: "Start".into(),
                        reason: NoteReason::ExtraHotkeys,
                        action: None,
                    },
                ],
                launchers: vec![ProposedLauncher {
                    name: "elgato-com".into(),
                    target: "https://elgato.com".into(),
                    kind: LaunchKind::Link,
                }],
                report_json: r#"{"profile": "MESH LIVE", "version": "3.0", "notes": []}"#.into(),
                pages: 2,
                buttons: 7,
            },
            staging: PathBuf::from("staging"),
            contrast: Vec::new(),
        }
    }

    #[test]
    fn the_summary_shows_the_profile_and_every_note() {
        let summary = import_summary_of(
            &Ok(ImportReady::Template(pending())),
            &no_folders(),
            UiLanguage::English,
        );
        assert_eq!(
            summary,
            ImportSummaryDto {
                profile: "MESH LIVE".into(),
                folder_name: "MESH".into(),
                // What people will know it by, and not its folder.
                title: "MESH LIVE".into(),
                pages: 2,
                buttons: 7,
                notes: vec![
                    NoteDto {
                        kind: "lost".into(),
                        page: "page_1".into(),
                        position: Some("0,2".into()),
                        title: "Sky".into(),
                        reason: "A Stream Deck action Plinth cannot translate yet \
                                 (com.elgato.streamdeck.system.text)."
                            .into(),
                    },
                    NoteDto {
                        kind: "changed".into(),
                        page: "profile".into(),
                        position: None,
                        title: "Start".into(),
                        reason: "It had more than one key combination: only the first is kept."
                            .into(),
                    },
                ],
                launchers: vec![LauncherDto {
                    name: "elgato-com".into(),
                    target: "https://elgato.com".into(),
                    kind: "link".into(),
                }],
                contrast: Vec::new(),
                report_only: false,
                error: None,
            }
        );
        let json = serde_json::to_value(&summary).unwrap();
        assert_eq!(json["folderName"], "MESH");
        assert_eq!(json["title"], "MESH LIVE");
        assert_eq!(json["error"], serde_json::Value::Null);
        assert_eq!(json["reportOnly"], false);
    }

    /// What Rust writes of `dialog`: `rfd` has no other way to look into it.
    fn drawn(dialog: &rfd::AsyncFileDialog) -> String {
        format!("{dialog:?}")
    }

    #[test]
    fn each_dialog_of_the_import_has_its_own_words_in_each_language() {
        let start = Path::new("Decks");
        let report = "MESH.import-report.json";
        for (language, profile, kind, folder, save) in [
            (
                UiLanguage::English,
                "Import Stream Deck profile",
                "Stream Deck profile",
                "Choose where to put the template",
                "Save the import report",
            ),
            (
                UiLanguage::Spanish,
                "Importar perfil de Stream Deck",
                "Perfil de Stream Deck",
                "Elige dónde poner la plantilla",
                "Guardar el informe de la importación",
            ),
        ] {
            let titled = |title: &str| rfd::AsyncFileDialog::new().set_title(title);
            assert_eq!(
                drawn(&profile_dialog(language)),
                drawn(&titled(profile).add_filter(kind, &["streamDeckProfile"])),
                "{language:?}"
            );
            assert_eq!(
                drawn(&folder_dialog(language, Some(start))),
                drawn(&titled(folder).set_directory(start)),
                "{language:?}"
            );
            assert_eq!(
                drawn(&folder_dialog(language, None)),
                drawn(&titled(folder)),
                "{language:?}"
            );
            assert_eq!(
                drawn(&report_dialog(language, Some(start), report)),
                drawn(
                    &titled(save)
                        .add_filter("JSON", &["json"])
                        .set_file_name(report)
                        .set_directory(start)
                ),
                "{language:?}"
            );
        }
    }

    #[test]
    fn the_notes_of_the_summary_are_in_the_language_of_the_window() {
        let summary = import_summary_of(
            &Ok(ImportReady::Template(pending())),
            &no_folders(),
            UiLanguage::Spanish,
        );
        let notes: Vec<(&str, &str)> = summary
            .notes
            .iter()
            .map(|note| (note.title.as_str(), note.reason.as_str()))
            .collect();
        // What the author of the profile wrote is as it was.
        assert_eq!(
            notes,
            [
                (
                    "Sky",
                    "Es una acción de Stream Deck que Plinth todavía no sabe traducir \
                     (com.elgato.streamdeck.system.text)."
                ),
                (
                    "Start",
                    "Tenía más de una combinación de teclas: solo se conserva la primera."
                ),
            ]
        );
        assert_eq!(
            (summary.profile.as_str(), summary.folder_name.as_str()),
            ("MESH LIVE", "MESH")
        );
    }

    #[test]
    fn why_an_import_cannot_go_on_is_told_in_the_language_of_plinth() {
        let refused = Err(ImportError {
            file: "notes.streamDeckProfile".into(),
            why: ImportProblem::Profile(Box::new(ProfileError::NotAProfile)),
        });
        let only_report = Ok(ImportReady::ReportOnly {
            file_name: "MESH.streamDeckProfile".into(),
            report: ReportOnly {
                profile: "MESH".into(),
                folder_name: "MESH".into(),
                notes: Vec::new(),
                report_json: String::new(),
            },
        });
        let none = "No se está importando ningún perfil.";
        let not_one = "`notes.streamDeckProfile` no es un perfil de Stream Deck";
        let spanish = UiLanguage::Spanish;
        assert_eq!(template_of(None, spanish).unwrap_err(), none);
        assert_eq!(template_of(Some(&refused), spanish).unwrap_err(), not_one);
        assert_eq!(
            template_of(Some(&only_report), spanish).unwrap_err(),
            "No hay nada que importar de `MESH.streamDeckProfile`."
        );
        assert_eq!(ready_of(None, spanish).unwrap_err(), none);
        assert_eq!(ready_of(Some(&refused), spanish).unwrap_err(), not_one);
        assert_eq!(
            ready_of(Some(&only_report), spanish),
            only_report.as_ref().map_err(|_| String::new())
        );
        assert_eq!(summary_of(None, &no_folders(), spanish).unwrap_err(), none);
        let summary = summary_of(Some(&refused), &no_folders(), spanish).unwrap();
        assert_eq!(summary.error.as_deref(), Some(not_one));
    }

    #[test]
    fn the_summary_of_a_refused_profile_is_only_why() {
        let missing = Path::new("no such folder").join("gone.streamDeckProfile");
        let refused = prepare(
            &missing,
            PANEL_SIZE,
            KeySize::Small,
            Vec::new(),
            Path::new("staging"),
        );
        let summary = import_summary_of(&refused, &no_folders(), UiLanguage::English);
        let why = summary.error.unwrap_or_default();
        assert!(
            why.starts_with("`gone.streamDeckProfile` could not be read: "),
            "{why}"
        );
        assert!(summary.notes.is_empty());
        assert_eq!((summary.pages, summary.buttons), (0, 0));
    }

    #[test]
    fn an_import_with_low_contrast_reports_it() {
        use crate::panel::PANEL_SIZE;
        use plinth_infra::streamdeck::testing::{
            back_to_parent, folder_uuid, hotkey, open_folder, titled, with_state, PageBuilder,
            ProfileBuilder, Slot,
        };
        use serde_json::{json, Value};

        /// Deletes its folder when the test ends, passed or not.
        struct Gone(PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let root =
            std::env::temp_dir().join(format!("plinth-import-contrast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _gone = Gone(root.clone());
        let (staging, dest) = (root.join("staging"), root.join("dest"));
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        // The titles of `Dim` and `Deep` are dark grey, over the default
        // theme's dark button: one on a page, one in a folder.
        let dark = |title: &str| {
            with_state(
                titled(hotkey(Slot::qt(65)), title),
                0,
                "TitleColor",
                json!("#333333"),
            )
        };
        let profile = ProfileBuilder::v3()
            .name("Dim")
            .model("20GBA9901")
            .page(
                PageBuilder::new()
                    .key(0, 0, titled(hotkey(Slot::qt(66)), "Bright"))
                    .key(1, 0, dark("Dim"))
                    .key(2, 0, titled(open_folder(&folder_uuid(1)), "Tools")),
            )
            .folder(
                PageBuilder::new()
                    .key(0, 0, back_to_parent())
                    .key(2, 1, dark("Deep")),
            );
        let file = root.join("Dim.streamDeckProfile");
        std::fs::write(&file, profile.build()).unwrap();

        let ready = prepare(&file, PANEL_SIZE, KeySize::Small, Vec::new(), &staging)
            .expect("a template with low contrast is still imported");
        let summary = import_summary_of(&Ok(ready.clone()), &no_folders(), UiLanguage::English);
        let hex = |r, g, b| plinth_domain::Srgb8 { r, g, b };
        let ratio = |background| plinth_domain::contrast(hex(0x33, 0x33, 0x33), background);
        let (rest, pressed) = (ratio(hex(0x26, 0x2a, 0x3b)), ratio(hex(0x34, 0x3a, 0x55)));
        // The text needs 4.5:1, the icon, which follows the text, 3:1, and
        // the sublabel, which follows it too, 4.5:1.
        let on = |id: &str, (foreground, required): (&str, f64), background: &str, ratio| {
            ContrastFailureDto {
                component: Some(id.into()),
                tone: None,
                foreground: foreground.into(),
                background: background.into(),
                ratio,
                required,
            }
        };
        let (label, icon, sublabel) = (
            ("color.button.text.rest", 4.5),
            ("color.button.icon.rest", 3.0),
            ("color.button.secondary.text.rest", 4.5),
        );
        let (at_rest, when_pressed) = (
            "color.button.background.rest",
            "color.button.background.pressed",
        );
        let mut expected = Vec::new();
        for id in ["page_1_r0_c1", "folder_1_p1_r1_c2"] {
            for part in [label, icon, sublabel] {
                expected.push(on(id, part, at_rest, rest));
                expected.push(on(id, part, when_pressed, pressed));
            }
        }
        assert_eq!(summary.contrast, expected);
        assert_eq!(summary.notes, Vec::new(), "the window lists them apart");

        let ImportReady::Template(pending) = ready else {
            panic!("the profile makes a template");
        };
        let folders = TemplateFolders {
            builtin: TemplateDir::new(dest.join("no-such-folder")),
            user: TemplateDir::new(dest.clone()),
        };
        let done =
            finish_import(&pending, &dest, &folders, &[], None, UiLanguage::English).unwrap();
        let written = PathBuf::from(done.path.unwrap()).join(REPORT_FILE);
        let report: Value =
            serde_json::from_str(&std::fs::read_to_string(written).unwrap()).unwrap();
        let (dim, deep) = (("page_1", "0,1", "Dim"), ("folder_1_p1", "1,2", "Deep"));
        let note = |(page, position, title): (&str, &str, &str),
                    (foreground, needs): (&str, &str),
                    background: &str,
                    ratio: f64| {
            json!({
                "kind": "changed",
                "page": page,
                "position": position,
                "title": title,
                // Cut and not rounded, as the window says it: 2.05 is 2.0, not 2.1.
                "reason": format!(
                    "Low contrast: `{foreground}` on `{background}` is {:.1}:1, \
                     and it needs {needs}:1.",
                    (ratio * 10.0).floor() / 10.0
                ),
                "action": null,
            })
        };
        let (label, icon, sublabel) = (
            ("color.button.text.rest", "4.5"),
            ("color.button.icon.rest", "3"),
            ("color.button.secondary.text.rest", "4.5"),
        );
        let mut notes = Vec::new();
        for button in [dim, deep] {
            for part in [label, icon, sublabel] {
                notes.push(note(button, part, at_rest, rest));
                notes.push(note(button, part, when_pressed, pressed));
            }
        }
        assert_eq!(report["notes"], Value::Array(notes));
        assert_eq!(report["profile"], "Dim");
    }

    /// As the window: 4.49 is not the 4.5 that is needed.
    #[test]
    fn a_contrast_is_never_said_as_more_than_it_is() {
        for (ratio, said) in [
            (4.49, "4.4"),
            (2.06, "2.0"),
            (4.5, "4.5"),
            (2.1, "2.1"),
            (2.3, "2.3"),
            (1.0, "1.0"),
            (1.999, "1.9"),
            (12.04, "12.0"),
        ] {
            assert_eq!(format!("{:.1}", contrast_said(ratio)), said, "{ratio}");
        }
    }

    /// What falls just short is never said to be enough, and the report and the window say the same of
    /// one import.
    #[test]
    fn the_report_cuts_a_contrast_and_does_not_round_it() {
        let template = FsTemplateSource::new(StaticKeybindProvider::none().catalog())
            .unwrap()
            .load_package(&TemplatePackage::single_file(
                crate::panel::DESKTOP_FALLBACK_TEMPLATE,
            ))
            .unwrap();
        let said = |ratio: f64| {
            let token = |path: &str| plinth_domain::TokenPath::new(path).unwrap();
            let failure = ContrastFailure {
                component: None,
                tone: None,
                foreground: token("color.button.text.rest"),
                background: token("color.button.background.rest"),
                ratio,
                required: 4.5,
            };
            let report = with_contrast_notes(r#"{ "notes": [] }"#, &template, &[failure]);
            let report: serde_json::Value = serde_json::from_str(&report).unwrap();
            let reason = report["notes"][0]["reason"].as_str().unwrap().to_string();
            let (_, after) = reason.split_once(" is ").unwrap();
            after.split_once(':').unwrap().0.to_string()
        };
        for (ratio, wanted) in [
            (2.05, "2.0"),
            (2.0999, "2.0"),
            (4.4999, "4.4"),
            (2.95, "2.9"),
            // One that is exact stays, however it is kept.
            (2.3, "2.3"),
            (4.1, "4.1"),
            (1.0, "1.0"),
        ] {
            assert_eq!(said(ratio), wanted, "{ratio}");
        }
    }

    #[test]
    fn the_answer_of_import_is_camel_case() {
        let done = ImportDoneDto {
            path: Some("x".into()),
            in_my_templates: true,
            launchers_error: None,
        };
        assert_eq!(
            serde_json::to_value(done).unwrap(),
            serde_json::json!({ "path": "x", "inMyTemplates": true, "launchersError": null })
        );
    }

    /// The user's own `launchers.json`, as it is on this machine: a test of
    /// a test folder must leave it alone.
    fn the_user_s_launchers() -> Option<Vec<u8>> {
        let data = plinth_infra::data_dir::DataDir::user()?;
        std::fs::read(launchers_path(&data)).ok()
    }

    #[test]
    fn importing_in_a_test_folder_stays_in_it() {
        use crate::panel::PANEL_SIZE;
        use plinth_infra::data_dir::DataDir;
        use plinth_infra::streamdeck::testing::{
            action, with_settings, PageBuilder, ProfileBuilder,
        };

        /// Deletes its folder when the test ends, passed or not.
        struct Gone(PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        fn names(dir: &Path) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
        /// `dir` as the data folder writes it: canonical, without the
        /// `\\?\` Windows puts before it.
        fn plain(dir: &Path) -> PathBuf {
            let path = dir.canonicalize().unwrap();
            match path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
                Some(plain) => PathBuf::from(plain),
                None => path,
            }
        }
        let root =
            std::env::temp_dir().join(format!("plinth-import-test-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _gone = Gone(root.clone());
        let (own, other) = (root.join("own"), root.join("other"));
        for dir in [&own, &other] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let users = the_user_s_launchers();
        let (data, neighbour) = (DataDir::test(&own).unwrap(), DataDir::test(&other).unwrap());
        // Before anything is written: this test never writes in the user's.
        let templates = TemplateDir::user_in(&data);
        for path in [data.import_dir(), templates.root(), &launchers_path(&data)] {
            assert!(path.starts_with(data.path()), "{}", path.display());
        }
        assert_eq!(data.path(), plain(&own));
        // One launcher, that no list of Plinth's has.
        std::fs::write(
            own.join("launchers.json"),
            r#"{ "launchers": [ { "name": "only-here", "target": "notepad.exe" } ] }"#,
        )
        .unwrap();
        let profile = root.join("Link.streamDeckProfile");
        let link = with_settings(
            action("com.elgato.streamdeck.system.website", "Website"),
            serde_json::json!({ "openInBrowser": true, "path": "https://example.com" }),
        );
        let bytes = ProfileBuilder::v3()
            .name("Link")
            .model("20GBA9901")
            .page(PageBuilder::new().key(0, 0, link))
            .build();
        std::fs::write(&profile, bytes).unwrap();

        // Prepared in the folder's own work folder.
        let pending = prepare_import(
            &profile,
            PANEL_SIZE,
            KeySize::Small,
            current_launchers(&data),
            data.import_dir(),
        )
        .unwrap();
        assert_eq!(names(&own), ["import", "launchers.json"]);
        assert_eq!(names(&own.join("import")), ["Link"]);

        // Imported to its own templates, and its launchers to its own file.
        templates.ensure_exists().unwrap();
        let done = finish_import(
            &pending,
            templates.root(),
            &TemplateFolders {
                builtin: TemplateDir::new(own.join("builtin")),
                user: TemplateDir::user_in(&data),
            },
            &["example-com".to_string()],
            Some(&launchers_path(&data)),
            UiLanguage::English,
        )
        .unwrap();
        cancel_import(pending);
        assert_eq!(done.launchers_error, None);
        assert_eq!(names(&own.join("templates")), ["Link"]);
        assert_eq!(names(&own.join("import")), Vec::<String>::new());
        let launchers = |data: &DataDir| -> Vec<String> {
            current_launchers(data)
                .iter()
                .map(|entry| entry.name.to_string())
                .collect()
        };
        assert_eq!(launchers(&data), ["only-here", "example-com"]);

        // Nothing of it is in another folder, nor in the user's.
        assert_eq!(names(&other), Vec::<String>::new());
        assert_eq!(current_launchers(&neighbour), default_launchers());
        assert_eq!(the_user_s_launchers(), users);

        // A file that is not valid gives none, not Plinth's own.
        std::fs::write(other.join("launchers.json"), "{ not json").unwrap();
        assert_eq!(current_launchers(&neighbour), Vec::new());
    }
}
