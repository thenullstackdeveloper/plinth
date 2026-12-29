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
use std::sync::Mutex;

use plinth_application::ports::{Clock, ConfigStore, InputSender, KeySize, Layout};
use plinth_application::GameKeybindProvider;
use plinth_domain::{contrast_failures, ContrastFailure, PanelSize, Template};
use plinth_infra::data_dir::DataDir;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::launchers::{
    default_launchers, launchers_json, launchers_path, merge_launchers, read_launchers,
    LauncherEntry,
};
use plinth_infra::streamdeck::{
    read_profile, translate, ImportOptions, LaunchKind, Note, NoteKind, ProfileError,
    ProposedLauncher, ReportOnly, Translation, MAX_PROFILE_BYTES,
};
use plinth_infra::template_dir::{TemplateDir, TemplatePackage, FOLDER_TEMPLATE_FILE};
use plinth_infra::template_fs::FsTemplateSource;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{AppPanel, ContrastFailureDto, Outputs, PANEL_CHANGED_EVENT};
use crate::panel::Panel;
use crate::say::{language_now, Label};
use crate::templates::{check_template, TemplateFolders};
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
}

impl<R: Runtime> RfdPicker<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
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
    let settings = app.get_webview_window(SETTINGS_WINDOW_LABEL);
    let picker = RfdPicker::new(app.clone());
    let title = picker.say(Label::ChooseProgram);
    let kind = picker.say(Label::ProgramFiles);
    picked_apart(move || {
        picker.wait_for(move || {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title(title)
                .add_filter(kind, &["exe"]);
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
/// breaks is told.
pub(crate) async fn picked_apart(
    pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
) -> Result<Option<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(pick)
        .await
        .map_err(|e| format!("the dialog could not be opened: {e}"))
}

/// A dialog as `rfd` gives it: a future of the file or folder picked.
type Dialog = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>;

impl<R: Runtime> ProfilePicker for RfdPicker<R> {
    fn pick_profile(&self) -> Option<PathBuf> {
        let title = self.say(Label::ImportProfile);
        let kind = self.say(Label::ProfileFiles);
        self.wait_for(move || {
            Box::pin(
                rfd::AsyncFileDialog::new()
                    .set_title(title)
                    .add_filter(kind, &["streamDeckProfile"])
                    .pick_file(),
            )
        })
    }

    fn pick_folder(&self, start: Option<&Path>) -> Option<PathBuf> {
        let start = start.map(Path::to_path_buf);
        let title = self.say(Label::ChooseTemplateFolder);
        self.wait_for(move || {
            let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
            if let Some(start) = start {
                dialog = dialog.set_directory(start);
            }
            Box::pin(dialog.pick_folder())
        })
    }

    fn pick_report_file(&self, start: Option<&Path>, name: &str) -> Option<PathBuf> {
        let start = start.map(Path::to_path_buf);
        let name = name.to_string();
        let title = self.say(Label::SaveReport);
        self.wait_for(move || {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title(title)
                .add_filter("JSON", &["json"])
                .set_file_name(name);
            if let Some(start) = start {
                dialog = dialog.set_directory(start);
            }
            Box::pin(dialog.save_file())
        })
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

/// The import the window shows, as Tauri state: none, one ready, or why
/// the profile picked cannot be imported.
pub type ImportState = Mutex<Option<Result<ImportReady, String>>>;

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
) -> Result<PendingImport, String> {
    match prepare(profile, size, key, launchers, staging_root)? {
        ImportReady::Template(pending) => Ok(pending),
        ImportReady::ReportOnly { file_name, report } => Err(format!(
            "`{file_name}` {}",
            ProfileError::NothingToImport { report }
        )),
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
) -> Result<ImportReady, String> {
    let file_name = profile.file_name().map_or_else(
        || profile.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let named = |why: String| format!("`{file_name}` {why}");
    let bytes = read_capped(profile).map_err(named)?;
    let sd = read_profile(&bytes).map_err(|e| named(e.to_string()))?;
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
        Err(e) => return Err(named(e.to_string())),
    };
    let mut translation = translation;
    let staging = staging_root.join(&translation.folder_name);
    write_template(&staging, &translation, false).map_err(|e| {
        remove_folder(&staging);
        named(format!("could not be prepared: {e}"))
    })?;
    let checked = TemplateDir::new(staging_root.to_path_buf())
        .read(&format!("{}/", translation.folder_name))
        .map_err(|e| e.to_string())
        .and_then(|package| {
            check_template(&package, size).map_err(|e| e.to_string())?;
            load_template(&package)
        });
    let template = match checked {
        Ok(template) => template,
        Err(why) => {
            remove_folder(&staging);
            return Err(named(format!("does not make a template that loads: {why}")));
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

/// The template of `package`, loaded as the panel
/// loads it.
fn load_template(package: &TemplatePackage) -> Result<Template, String> {
    FsTemplateSource::new(StaticKeybindProvider::none().catalog())
        .map_err(|e| e.to_string())?
        .load_package(package)
        .map_err(|e| e.to_string())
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
                failure.foreground, failure.background, failure.ratio, failure.required
            ),
            "action": serde_json::Value::Null,
        }));
    }
    let mut text = serde_json::to_string_pretty(&written).expect("a report is JSON");
    text.push('\n');
    text
}

/// Asks with `picker` for the file to save the report of `ready` as,
/// starting at `start` and named `<folder name>.import-report.json`, and
/// writes the report there as it is. Says where, or `None` if the dialog
/// was cancelled. Only a profile with nothing to import is saved this way.
pub fn save_report_with(
    picker: &dyn ProfilePicker,
    ready: &ImportReady,
    start: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let ImportReady::ReportOnly { report, .. } = ready else {
        return Err("This profile makes a template: its report goes next to it.".into());
    };
    let name = format!("{}.{REPORT_FILE}", report.folder_name);
    let Some(file) = picker.pick_report_file(start, &name) else {
        return Ok(None);
    };
    std::fs::write(&file, &report.report_json)
        .map_err(|e| format!("The report could not be written: {e}"))?;
    Ok(Some(file))
}

/// The bytes of the file at `path`, at most [`MAX_PROFILE_BYTES`].
fn read_capped(path: &Path) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("could not be read: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("could not be read: {e}"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PROFILE_BYTES {
        return Err(ProfileError::TooLarge.to_string());
    }
    Ok(bytes)
}

/// Writes `translation`'s template to the folder `dir`, made anew, with
/// its images and, when `report`, `import-report.json`.
fn write_template(dir: &Path, translation: &Translation, report: bool) -> std::io::Result<()> {
    if std::fs::symlink_metadata(dir).is_ok() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FOLDER_TEMPLATE_FILE), &translation.yaml)?;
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
/// `.<name>.importing`, then renamed. Says where it went, and whether that
/// is `my_templates`, where the tray lists it. Then every launcher the
/// template proposes goes to `launchers_file` ([`add_launchers`]), shown if
/// its name is in `accepted`; with none proposed, the file is not touched.
/// The template is written even when the launchers cannot be, and
/// `launchers_error` says why.
pub fn finish_import(
    pending: &PendingImport,
    dest: &Path,
    my_templates: &Path,
    accepted: &[String],
    launchers_file: Option<&Path>,
) -> Result<ImportDoneDto, String> {
    let base = &pending.translation.folder_name;
    let failed = |e: std::io::Error| format!("The template could not be written: {e}");
    let target = dest.join(free_name(dest, base));
    let temporary = dest.join(format!(".{base}.importing"));
    if let Err(e) = write_template(&temporary, &pending.translation, true) {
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
        match launchers_file {
            Some(file) => add_launchers(file, proposed, accepted).err(),
            None => Some(format!(
                "There is no folder for {}, so the template's launchers were not added.",
                plinth_infra::launchers::LAUNCHERS_FILE
            )),
        }
    };
    Ok(ImportDoneDto {
        path: Some(target.display().to_string()),
        in_my_templates: same_folder(dest, my_templates),
        launchers_error,
    })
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
) -> Result<(), String> {
    let current = read_launchers(file)
        .map_err(|e| format!("{e}, so the template's launchers were not added to it."))?;
    let text = launchers_json(&merge_launchers(current, proposed, accepted));
    let name = plinth_infra::launchers::LAUNCHERS_FILE;
    let failed = |e: std::io::Error| {
        format!("{name} could not be written ({e}), so the template's launchers were not added.")
    };
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let temporary = file.with_file_name(format!(".{name}.importing"));
    let written = std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, file));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(failed(e));
    }
    Ok(())
}

/// `base`, or the first of `base 2`, `base 3`… that is not in `dest`.
fn free_name(dest: &Path, base: &str) -> String {
    let taken = |name: &str| std::fs::symlink_metadata(dest.join(name)).is_ok();
    if !taken(base) {
        return base.to_string();
    }
    (2u32..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !taken(name))
        .expect("a free name")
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

/// The window's summary of `import`.
pub fn import_summary_of(import: &Result<ImportReady, String>) -> ImportSummaryDto {
    let pending = match import {
        Ok(ImportReady::Template(pending)) => pending,
        Ok(ImportReady::ReportOnly { report, .. }) => {
            return ImportSummaryDto {
                profile: report.profile.clone(),
                folder_name: report.folder_name.clone(),
                pages: 0,
                buttons: 0,
                notes: note_dtos(&report.notes),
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
                pages: 0,
                buttons: 0,
                notes: Vec::new(),
                launchers: Vec::new(),
                contrast: Vec::new(),
                report_only: false,
                error: Some(error.clone()),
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
        pages: translation.pages,
        buttons: translation.buttons,
        notes: note_dtos(&translation.notes),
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

/// `notes` as the window shows them.
fn note_dtos(notes: &[Note]) -> Vec<NoteDto> {
    notes
        .iter()
        .map(|note| NoteDto {
            kind: note.kind.as_str().into(),
            page: note.page.clone(),
            position: note.position.map(|(row, col)| format!("{row},{col}")),
            title: note.title.clone(),
            reason: note.reason.message(),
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
        let picked = RfdPicker::new(app.clone()).pick_profile();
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
fn prepare_for<R: Runtime>(app: &AppHandle<R>, profile: &Path) -> Result<ImportReady, String> {
    let (size, key) = {
        let panel = app.state::<Mutex<AppPanel>>();
        let panel = panel.lock().map_err(|e| e.to_string())?;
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
fn replace_pending<R: Runtime>(app: &AppHandle<R>, next: Option<Result<ImportReady, String>>) {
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
        match &*current {
            Some(Ok(ImportReady::Template(pending))) => pending.clone(),
            Some(Ok(ImportReady::ReportOnly { file_name, .. })) => {
                return Err(format!("There is nothing to import from `{file_name}`."))
            }
            Some(Err(error)) => return Err(error.clone()),
            None => return Err("No profile is being imported.".into()),
        }
    };
    let proposes_launchers = !pending.translation.launchers.is_empty();
    let my_templates = app.state::<TemplateFolders>().user.root().to_path_buf();
    let launchers = launchers_path(app.state::<DataDir>().inner());
    let written = launchers.clone();
    let handle = app.clone();
    let done = tauri::async_runtime::spawn_blocking(move || {
        let start = my_templates.is_dir().then(|| my_templates.clone());
        match RfdPicker::new(handle).pick_folder(start.as_deref()) {
            Some(dest) => finish_import(&pending, &dest, &my_templates, &accepted, Some(&written)),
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
        match &*current {
            Some(Ok(ready)) => ready.clone(),
            Some(Err(error)) => return Err(error.clone()),
            None => return Err("No profile is being imported.".into()),
        }
    };
    let documents = app.path().document_dir().ok().filter(|dir| dir.is_dir());
    let handle = app.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        save_report_with(&RfdPicker::new(handle), &ready, documents.as_deref())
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
        let summary = import_summary_of(&Ok(ImportReady::Template(pending())));
        assert_eq!(
            summary,
            ImportSummaryDto {
                profile: "MESH LIVE".into(),
                folder_name: "MESH".into(),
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
        assert_eq!(json["error"], serde_json::Value::Null);
        assert_eq!(json["reportOnly"], false);
    }

    #[test]
    fn the_summary_of_a_refused_profile_is_only_why() {
        let summary = import_summary_of(&Err("`x` is not a Stream Deck profile".into()));
        assert_eq!(
            summary.error.as_deref(),
            Some("`x` is not a Stream Deck profile")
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
        let summary = import_summary_of(&Ok(ready.clone()));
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
        let done = finish_import(&pending, &dest, &dest, &[], None).unwrap();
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
                "reason": format!(
                    "Low contrast: `{foreground}` on `{background}` is {ratio:.1}:1, \
                     and it needs {needs}:1."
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
            templates.root(),
            &["example-com".to_string()],
            Some(&launchers_path(&data)),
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
