//! Which template the panel opens with, and the two folders templates are
//! read from: the built-in ones installed next to the executable, and the
//! user's own.

use std::collections::BTreeSet;

use plinth_application::ports::{DisplayPrefs, KeySize};
use plinth_application::{GameKeybindProvider, ReadProblem, TemplateError};
use plinth_domain::{FitArea, InvalidCode, PanelSize, Room, TemplateInvalid, TemplateTitle};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{given_name, numbered, TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use plinth_infra::template_head::{head_of, TemplateHead, Titles};

use crate::commands::is_listed;
use crate::panel::{DESKTOP_FALLBACK_TEMPLATE, PANEL_SIZE};
use crate::say::{Failure, ReasonDto, UiLanguage};
use crate::tray::{keys_in, template_label};
use crate::window::{chosen_monitor, panel_size, placement, MonitorInfo, Placement};

/// Starts the key of a built-in template; the key of a user template is its
/// bare name in the folder. A name never holds `:`, so the two never clash.
pub const BUILTIN_PREFIX: &str = "builtin:";

/// The template to open when the user has not chosen one, or theirs fails.
pub const DEFAULT_TEMPLATE_KEY: &str = "builtin:desktop/";

/// Which folder a template key points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateSource {
    /// The read-only folder installed next to the executable.
    Builtin,
    /// The user's folder, `%APPDATA%\plinth\templates` on Windows.
    User,
}

/// The folder and the name in it a template key stands for: `builtin:x.yaml`
/// is the built-in `x.yaml`, and `x.yaml` or `x/` a user template. A key with
/// no name gives `None`.
pub fn parse_template_key(key: &str) -> Option<(TemplateSource, &str)> {
    match key.strip_prefix(BUILTIN_PREFIX) {
        Some("") => None,
        Some(name) => Some((TemplateSource::Builtin, name)),
        None if key.is_empty() => None,
        None => Some((TemplateSource::User, key)),
    }
}

/// The two folders templates are read from.
pub struct TemplateFolders {
    pub builtin: TemplateDir,
    pub user: TemplateDir,
}

impl TemplateFolders {
    /// Reads the template `key` (see [`parse_template_key`]) from its folder.
    pub fn read(&self, key: &str) -> Result<TemplatePackage, TemplateError> {
        match parse_template_key(key) {
            Some((TemplateSource::Builtin, name)) => self.builtin.read(name),
            Some((TemplateSource::User, name)) => self.user.read(name),
            None => Err(TemplateError::Read(ReadProblem::NotAKey {
                key: key.to_string(),
            })),
        }
    }

    /// What the template `key` says of itself; nothing if it cannot be read.
    pub fn head(&self, key: &str) -> TemplateHead {
        self.read(key)
            .map(|package| head_of(&package.yaml))
            .unwrap_or_default()
    }

    /// What people call the template `key` in `language`: its title or, without
    /// one, its name in the folder. `None` is the one compiled into Plinth.
    pub fn title_of(&self, key: Option<&str>, language: UiLanguage) -> String {
        title_in(&self.head_or_embedded(key), key, language)
    }

    fn head_or_embedded(&self, key: Option<&str>) -> TemplateHead {
        key.map_or_else(|| head_of(DESKTOP_FALLBACK_TEMPLATE), |key| self.head(key))
    }

    /// What people call the user's templates, by their keys: each one in every
    /// language it has a title in.
    pub fn titles_of_user(&self) -> Vec<(String, Vec<String>)> {
        let titled = |key: String| {
            let titles = self.titles_of(Some(&key));
            (key, titles)
        };
        keys_in(&self.user, "").into_iter().map(titled).collect()
    }

    fn titles_of(&self, key: Option<&str>) -> Vec<String> {
        match self.head_or_embedded(key).title {
            Some(Titles::One(title)) => vec![title],
            Some(Titles::ByLanguage(titles)) => titles
                .values()
                .filter_map(|title| title.as_str().map(str::to_string))
                .collect(),
            None => vec![label_of(key).to_string()],
        }
    }

    /// The title and the folder of a new template called `base`, both with the
    /// same number: the first that leaves both free. The templates of Plinth
    /// count, the one compiled into it too, each in all its languages, and
    /// capitals do not.
    pub fn free_title(&self, base: &str) -> FreeTitle {
        // One with nothing to be called by is called as its folder would be.
        let title = TemplateTitle::numbered(base, None)
            .map_or_else(|| given_name(base), |title| title.as_str().to_string());
        self.free_title_in(&title, &given_name(&title))
    }

    /// [`TemplateFolders::free_title`], for one that says its `folder` apart.
    pub fn free_title_in(&self, base: &str, folder: &str) -> FreeTitle {
        let mut taken: BTreeSet<String> = [None]
            .into_iter()
            .chain(keys_in(&self.builtin, BUILTIN_PREFIX).into_iter().map(Some))
            .flat_map(|key| self.titles_of(key.as_deref()))
            .map(|title| same_title(&title))
            .collect();
        let mine = self.titles_of_user().into_iter();
        taken.extend(
            mine.flat_map(|(_, titles)| titles)
                .map(|title| same_title(&title)),
        );
        let with = |n: Option<u32>| {
            let title = TemplateTitle::numbered(base, n)?;
            Some(FreeTitle {
                title: title.as_str().to_string(),
                folder: n.map_or_else(|| folder.to_string(), |n| numbered(folder, n)),
            })
        };
        std::iter::once(None)
            .chain((2u32..).map(Some))
            .filter_map(with)
            .find(|free| {
                !taken.contains(&same_title(&free.title)) && self.user.is_free(&free.folder)
            })
            .expect("a free title")
    }

    /// The title and the folder a copy of the template `key` gets.
    pub fn free_title_of_copy(&self, key: Option<&str>, language: UiLanguage) -> FreeTitle {
        let title = self.title_of(key, language);
        self.free_title(without_slash(&title))
    }
}

/// What people call the template `key`, of head `head`, in `language`.
pub(crate) fn title_in(head: &TemplateHead, key: Option<&str>, language: UiLanguage) -> String {
    match &head.title {
        Some(title) => title.shown(&language.language()).to_string(),
        None => label_of(key).to_string(),
    }
}

/// How a template without a title is called: by its name in the folder.
pub(crate) fn label_of(key: Option<&str>) -> &str {
    key.map_or("desktop", template_label)
}

/// `title` without the `/` of a folder, which only the name of one can have at
/// its end.
fn without_slash(title: &str) -> &str {
    title.strip_suffix('/').unwrap_or(title)
}

/// `title` as it is compared with others: they are the same whatever their
/// capitals and the spaces around them, and one called as its folder is so
/// without its `/`.
pub(crate) fn same_title(title: &str) -> String {
    without_slash(title.trim()).to_lowercase()
}

/// The titles of `all`, templates of one folder by their keys, in their order.
/// Two that say the same, as only one written by hand can, have their folder
/// or their file after it.
pub(crate) fn told_apart(all: &[(String, String)]) -> Vec<String> {
    all.iter()
        .map(|(key, title)| {
            let same = all.iter().filter(|(_, other)| other == title).count();
            match same {
                0 | 1 => title.clone(),
                _ => format!("{title} ({})", template_label(key)),
            }
        })
        .collect()
}

/// A title no template has, and a folder for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeTitle {
    pub title: String,
    pub folder: String,
}

/// The template to open: its key (`None` for the embedded fallback), what
/// was read for it and, if it is not the last one chosen, what to tell the
/// user about that one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupTemplate {
    pub name: Option<String>,
    pub package: TemplatePackage,
    pub refused: Option<TemplateRefusal>,
}

/// A template that cannot be on the panel: how the tray menu calls it,
/// without `(invalid)`, and why. It is kept and given as it is, and said in
/// the language of when it is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRefusal {
    pub name: Box<str>,
    /// What people call it, if it says it: what is shown, and not in the log.
    pub title: Option<Box<Titles>>,
    pub why: Refusal,
}

/// Why a template cannot be on the panel.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// It is no longer in its folder.
    #[error("it is no longer in its folder")]
    Gone,
    /// The panel is locked, and nothing changes its template.
    #[error("the panel is locked")]
    Locked,
    /// It is valid, but larger than the panel. Apart, because one that does
    /// not fit now can fit another display.
    #[error("{0}")]
    DoesNotFit(Box<TemplateInvalid>),
    /// It could not be read, or it is not a valid template.
    #[error("{0}")]
    DidNotLoad(TemplateError),
}

impl TemplateRefusal {
    /// Why the template `key`, or the embedded one, cannot be on the panel.
    pub fn of(folders: &TemplateFolders, key: Option<&str>, why: Refusal) -> Self {
        Self::titled(key, folders.head_or_embedded(key).title, why)
    }

    /// [`TemplateRefusal::of`], for who knows its `title`, or cannot read it now.
    pub(crate) fn titled(key: Option<&str>, title: Option<Titles>, why: Refusal) -> Self {
        Self {
            name: label_of(key).into(),
            title: title.map(Box::new),
            why,
        }
    }

    /// What people call it in `language`.
    pub fn shown(&self, language: UiLanguage) -> &str {
        match &self.title {
            Some(title) => title.shown(&language.language()),
            None => &self.name,
        }
    }

    /// It, in `language`, where its name is told already: under the title of
    /// the error card, or next to the application that uses it.
    pub fn reason(&self, language: UiLanguage) -> ReasonDto {
        match &self.why {
            Refusal::DidNotLoad(error) => language.read(error),
            Refusal::Gone | Refusal::Locked | Refusal::DoesNotFit(_) => {
                language.reason(&Failure::Template(self))
            }
        }
    }

    /// [`TemplateRefusal::reason`] on a device, whose sidebar may be in a row: the
    /// page is not said to be next to it.
    pub fn reason_on_a_device(&self, language: UiLanguage) -> ReasonDto {
        let too_large = match &self.why {
            Refusal::DoesNotFit(why) => &why.code,
            _ => return self.reason(language),
        };
        let InvalidCode::ThemeDoesNotFit {
            area: area @ (FitArea::PageWidth | FitArea::PageHeight),
            needed,
            available,
        } = too_large
        else {
            return self.reason(language);
        };
        language.reason(&Failure::PageOnADevice {
            name: self.shown(language),
            across: *area == FitArea::PageWidth,
            needed: *needed,
            available: *available,
        })
    }
}

/// Why `package` does not load as a template, images
/// included, or does not fit a panel with `room` and `Small` keys, the only
/// ones it has to fit: what the loader or `check_fit_in` says. The size of a
/// panel is the room of the one of this computer.
pub fn check_template(package: &TemplatePackage, room: impl Into<Room>) -> Result<(), Refusal> {
    let source = FsTemplateSource::new(StaticKeybindProvider::none().catalog())
        .map_err(Refusal::DidNotLoad)?;
    let template = source.load_package(package).map_err(Refusal::DidNotLoad)?;
    template
        .check_fit_in(room.into(), KeySize::Small.px())
        .map_err(|e| Refusal::DoesNotFit(Box::new(e)))
}

/// Whether `package` loads as a template, images
/// included, and fits a panel with `room` and `Small` keys.
pub fn template_loads(package: &TemplatePackage, room: impl Into<Room>) -> bool {
    check_template(package, room).is_ok()
}

/// Why the template `key` was not read, for `error`: one that is there and
/// cannot be read is not gone.
pub(crate) fn unread(folders: &TemplateFolders, key: &str, error: TemplateError) -> Refusal {
    if is_listed(folders, key) {
        Refusal::DidNotLoad(error)
    } else {
        Refusal::Gone
    }
}

/// Tries the last chosen template, then the default built-in one; the
/// first one that reads and loads wins. If none does, the embedded
/// [`DESKTOP_FALLBACK_TEMPLATE`] opens, so the panel always starts. If the
/// last one did not open, `refused` says which one and why.
pub fn pick_startup_template(
    folders: &TemplateFolders,
    last: Option<&str>,
    check: impl Fn(&TemplatePackage) -> Result<(), Refusal>,
) -> StartupTemplate {
    pick_and_tell(folders, last, check, |_| true)
}

/// [`pick_startup_template`], with what was wrong with the last template
/// told only if `tell` says so.
fn pick_and_tell(
    folders: &TemplateFolders,
    last: Option<&str>,
    check: impl Fn(&TemplatePackage) -> Result<(), Refusal>,
    tell: impl Fn(&Refusal) -> bool,
) -> StartupTemplate {
    let open = |key: &str| {
        let package = folders.read(key).map_err(|e| unread(folders, key, e))?;
        check(&package)?;
        Ok(package)
    };
    let refused = match last.map(|key| (key, open(key))) {
        Some((key, Ok(package))) => {
            return StartupTemplate {
                name: Some(key.to_string()),
                package,
                refused: None,
            }
        }
        Some((key, Err(why))) => tell(&why).then(|| TemplateRefusal::of(folders, Some(key), why)),
        None => None,
    };
    match open(DEFAULT_TEMPLATE_KEY) {
        Ok(package) => StartupTemplate {
            name: Some(DEFAULT_TEMPLATE_KEY.to_string()),
            package,
            refused,
        },
        Err(_) => StartupTemplate {
            name: None,
            package: TemplatePackage::single_file(DESKTOP_FALLBACK_TEMPLATE),
            refused,
        },
    }
}

/// Where the panel opens, its size and its template, for the saved
/// `display` among `monitors`. The saved choice is kept when one of the
/// templates [`pick_startup_template`] tries fits the panel it gives. If none
/// does, not even the default built-in one, the panel opens as the window on
/// the primary display (`DisplayPrefs::default()`, 900×300), so it always
/// starts; what is saved does not change, and the choice applies again once
/// a template fits.
///
/// A last template that did not open is told, for the panel it was tried on
/// at the end. Not when it is only too large and the display the panel was to
/// fill is not connected: it is waiting for it.
pub fn startup_display(
    display: &DisplayPrefs,
    monitors: &[MonitorInfo],
    folders: &TemplateFolders,
    last: Option<&str>,
) -> (DisplayPrefs, PanelSize, StartupTemplate) {
    let size = panel_size(display, monitors);
    // In the window the panel measures the same on any display.
    let waits = display.full_screen
        && display.monitor.is_some()
        && chosen_monitor(display, monitors).is_none();
    let tell = |why: &Refusal| !(waits && matches!(why, Refusal::DoesNotFit(_)));
    let pick = |size| pick_and_tell(folders, last, |package| check_template(package, size), tell);
    let startup = pick(size);
    // A template of the folders fits; the embedded one is only the last resort.
    if startup.name.is_some() {
        return (display.clone(), size, startup);
    }
    (DisplayPrefs::default(), PANEL_SIZE, pick(PANEL_SIZE))
}

/// What the panel becomes when the displays change: its size, its template
/// and where its window goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follow {
    pub size: PanelSize,
    pub template: StartupTemplate,
    pub placement: Placement,
}

/// The startup decision, made again for the displays connected now: what
/// [`startup_display`] gives for the `saved` display among `monitors`, and
/// the window placed for the display it gives back, which is the window on
/// the primary display when no template fits the saved one. What is saved
/// does not change: when its display comes back, the next call gives it.
/// Nothing is told of a template: only the start tells it.
pub fn follow_displays(
    saved: &DisplayPrefs,
    monitors: &[MonitorInfo],
    folders: &TemplateFolders,
    last: Option<&str>,
) -> Follow {
    let (display, size, mut template) = startup_display(saved, monitors, folders, last);
    template.refused = None;
    Follow {
        size,
        template,
        placement: placement(&display, monitors),
    }
}

/// The template `wanted` by the application in use, if it reads, loads and
/// fits a panel with `room`.
pub fn app_template(
    folders: &TemplateFolders,
    wanted: Option<&str>,
    room: impl Into<Room>,
) -> Option<StartupTemplate> {
    let key = wanted?;
    let package = folders.read(key).ok()?;
    template_loads(&package, room).then(|| StartupTemplate {
        name: Some(key.to_string()),
        package,
        refused: None,
    })
}

/// [`follow_displays`], with the template `wanted` by the application in use
/// in place of the user's when it fits the size the panel gets. Only one is
/// ever put on the panel, so one that is already there stays as it is.
pub fn follow_with_app(
    saved: &DisplayPrefs,
    monitors: &[MonitorInfo],
    folders: &TemplateFolders,
    last: Option<&str>,
    wanted: Option<&str>,
) -> Follow {
    let mut follow = follow_displays(saved, monitors, folders, last);
    if let Some(template) = app_template(folders, wanted, follow.size) {
        follow.template = template;
    }
    follow
}

/// What the panel shows on a display the user picks while an application has
/// its template on it, for the `size` the panel gets there. The display is
/// judged by the user's own template, `last`, which is the one that stays:
/// if it does not fit, `Err` says why. The `wanted` one comes up if it fits,
/// and the user's if not.
pub fn choose_for_display(
    folders: &TemplateFolders,
    wanted: Option<&str>,
    last: Option<&str>,
    size: PanelSize,
) -> Result<StartupTemplate, TemplateRefusal> {
    if let Some((key, package)) = last.and_then(|key| Some((key, folders.read(key).ok()?))) {
        if let Err(why @ Refusal::DoesNotFit(_)) = check_template(&package, size) {
            return Err(TemplateRefusal::of(folders, Some(key), why));
        }
    }
    if let Some(template) = app_template(folders, wanted, size) {
        return Ok(template);
    }
    let check = |package: &TemplatePackage| check_template(package, size);
    let startup = pick_startup_template(folders, last, check);
    match startup.name {
        Some(_) => Ok(startup),
        None => match check(&startup.package) {
            Ok(()) => Ok(startup),
            Err(why) => Err(TemplateRefusal::of(folders, None, why)),
        },
    }
}

/// `yaml` with `name`, as YAML, for its title, for the tests.
#[cfg(test)]
pub(crate) fn titled(yaml: &str, name: &str) -> String {
    let titled = match yaml.contains("metadata: {") {
        true => yaml.replacen("metadata: {", &format!("metadata: {{ name: {name},"), 1),
        false => yaml.replacen("metadata:\n", &format!("metadata:\n  name: {name}\n"), 1),
    };
    assert_ne!(titled, yaml);
    titled
}

/// Two folders with no template in them, for the tests of what is said of one.
#[cfg(test)]
pub(crate) fn no_folders() -> TemplateFolders {
    let nowhere = std::env::temp_dir().join("plinth-no-such-folder");
    TemplateFolders {
        builtin: TemplateDir::new(nowhere.join("builtin")),
        user: TemplateDir::new(nowhere.join("user")),
    }
}

/// A template of one page with ten buttons in a row, for the tests: 10·64 +
/// 9·8 + 2·8 = 728px. It fits the 772px the 900×300 window has next to the
/// sidebar with `Small` keys, not the 725px of a display of 853×480 logical
/// pixels.
#[cfg(test)]
pub(crate) fn ten_columns_template() -> String {
    columns_template(10)
}

/// A template of one page with `cols` buttons in a row and an empty
/// sidebar, for the tests.
#[cfg(test)]
pub(crate) fn columns_template(cols: u16) -> String {
    let buttons: String = (0..cols)
        .map(|col| {
            format!(
                "      - {{ id: b{col}, position: {{ row: 0, col: {col} }}, keys: \"m\", label: \"B\" }}\n"
            )
        })
        .collect();
    format!(
        "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{buttons}sidebar: {{ default_side: right, components: [] }}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::TemplateErrorPayload;
    use crate::panel::StartupError;
    use crate::panel::{Panel, FOLDERS_TEMPLATE, KEYS_TEMPLATE, ONE_BUTTON_TEMPLATE};
    use plinth_application::ports::{ConfigStore, KeySize, Layout, Prefs};
    use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
    use plinth_application::ReadProblem;
    use plinth_domain::{
        contrast_failures, Action, AfterPress, AppAction, ComponentId, DisplayName, FitArea,
        FolderId, GridSize, IconSet, ImageOrigin, InvalidCode, LanguageTag, Location, NavIntent,
        PageId, ParamValue, PressEffect, SidebarSide, Template, ViewKey, Word,
    };
    use plinth_infra::template_dir::TemplateAssets;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn temp_root(test: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("plinth-startup-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// The templates Plinth installs, as shipped in the repository.
    fn shipped_dir() -> TemplateDir {
        TemplateDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates"))
    }

    /// The shipped folder template `name`, `template.yaml` and its icons.
    fn shipped_dir_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("bundled-templates")
            .join(name)
    }

    /// The shipped `desktop/` folder, `template.yaml` and its icons.
    fn shipped_desktop() -> PathBuf {
        shipped_dir_path("desktop")
    }

    /// Copies the folder `from`, and every folder below it, to `to`.
    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    /// Two folders of their own: `builtin/`, with the built-in templates
    /// (`desktop/`, `first-keys.yaml` and `folders.yaml`), and `user/`, with `user_files`
    /// (`(name, yaml)`).
    fn folders(test: &str, user_files: &[(&str, &str)]) -> (PathBuf, TemplateFolders) {
        let root = temp_root(test);
        let builtin = root.join("builtin");
        let user = root.join("user");
        std::fs::create_dir_all(&builtin).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(builtin.join("first-keys.yaml"), KEYS_TEMPLATE).unwrap();
        std::fs::write(builtin.join("folders.yaml"), FOLDERS_TEMPLATE).unwrap();
        copy_dir(&shipped_desktop(), &builtin.join("desktop"));
        for (name, yaml) in user_files {
            std::fs::write(user.join(name), yaml).unwrap();
        }
        let folders = TemplateFolders {
            builtin: TemplateDir::new(builtin),
            user: TemplateDir::new(user),
        };
        (root, folders)
    }

    #[test]
    fn template_keys_tell_builtin_from_user() {
        assert_eq!(
            parse_template_key("builtin:folders.yaml"),
            Some((TemplateSource::Builtin, "folders.yaml"))
        );
        assert_eq!(
            parse_template_key("x.yaml"),
            Some((TemplateSource::User, "x.yaml"))
        );
        assert_eq!(parse_template_key("x/"), Some((TemplateSource::User, "x/")));
        assert_eq!(parse_template_key("builtin:"), None);
    }

    #[test]
    fn last_template_wins_when_it_loads() {
        let (root, folders) = folders("last-wins", &[]);
        let picked = pick_startup_template(&folders, Some("builtin:folders.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:folders.yaml"));
        assert_eq!(picked.package.yaml, FOLDERS_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_old_last_template_opens_the_user_copy() {
        // A copy left in the user's folder by an earlier Plinth, edited since.
        let (root, folders) = folders("old-last", &[("first-keys.yaml", FOLDERS_TEMPLATE)]);
        let picked = pick_startup_template(&folders, Some("first-keys.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("first-keys.yaml"));
        assert_eq!(picked.package.yaml, FOLDERS_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    /// `desktop/` was another drawing before: whoever had it chosen has its key saved, and gets
    /// the one Plinth brings now, with its picture behind the panel.
    #[test]
    fn who_had_the_desktop_sees_the_new_one() {
        let (root, folders) = folders("had-desktop", &[]);
        let picked = pick_startup_template(&folders, Some("builtin:desktop/"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        assert_eq!(picked.refused, None);
        assert_eq!(
            picked.package.yaml,
            std::fs::read_to_string(shipped_desktop().join("template.yaml")).unwrap()
        );
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let opened = source.load_package(&picked.package).unwrap();
        assert_eq!(
            opened
                .panel_background()
                .map(|image| opened.images()[image.0].origin.to_string())
                .as_deref(),
            Some("images/cabin.webp")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// A folder of the user's with the name of Plinth's own is another template: it opens as they
    /// left it.
    #[test]
    fn a_copy_is_left_alone() {
        let (root, folders) = folders("copy-of-desktop", &[]);
        let copy = root.join("user").join("desktop");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::write(copy.join("template.yaml"), DESKTOP_FALLBACK_TEMPLATE).unwrap();
        let picked = pick_startup_template(&folders, Some("desktop/"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("desktop/"));
        assert_eq!(picked.refused, None);
        assert_eq!(
            picked.package,
            TemplatePackage {
                yaml: DESKTOP_FALLBACK_TEMPLATE.to_string(),
                assets: TemplateAssets::Folder(copy.clone()),
            }
        );
        // Nothing was written to it.
        assert_eq!(
            std::fs::read_to_string(copy.join("template.yaml")).unwrap(),
            DESKTOP_FALLBACK_TEMPLATE
        );
        assert_eq!(std::fs::read_dir(&copy).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_missing() {
        let (root, folders) = folders("last-missing", &[]);
        let picked = pick_startup_template(&folders, Some("gone.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        assert_eq!(
            picked.package.assets,
            TemplateAssets::Folder(root.join("builtin").join("desktop"))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_invalid() {
        let (root, folders) = folders("last-invalid", &[("broken.yaml", "pages: nope\n")]);
        let picked = pick_startup_template(&folders, Some("broken.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_without_a_last_template() {
        let (root, folders) = folders("no-last", &[]);
        let picked = pick_startup_template(&folders, None, |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_the_embedded_default() {
        let root = temp_root("embedded");
        std::fs::create_dir_all(&root).unwrap();
        let folders = TemplateFolders {
            builtin: TemplateDir::new(root.join("builtin")),
            user: TemplateDir::new(root.join("user")),
        };
        let picked = pick_startup_template(&folders, Some("builtin:folders.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name, None);
        assert_eq!(
            picked.package,
            TemplatePackage::single_file(DESKTOP_FALLBACK_TEMPLATE)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_bundled_folder_holds_the_shipped_templates() {
        let dir = shipped_dir();
        assert_eq!(
            dir.list().unwrap(),
            vec!["contraband/", "desktop/", "features.yaml", "v-rising/"]
        );
    }

    #[test]
    fn bundled_templates_still_load() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        for (name, yaml) in [
            ("first-keys.yaml", KEYS_TEMPLATE),
            ("folders.yaml", FOLDERS_TEMPLATE),
            ("one-button.yaml", ONE_BUTTON_TEMPLATE),
        ] {
            if let Err(error) = source.load_str(yaml) {
                panic!("`{name}` must load with the strict reader: {}", error);
            }
        }
    }

    #[test]
    fn bundled_templates_all_load() {
        let dir = shipped_dir();
        let names = dir.list().unwrap();
        assert!(!names.is_empty(), "bundled-templates/ has no templates");
        for name in &names {
            let package = dir.read(name).unwrap();
            assert!(template_loads(&package, PANEL_SIZE), "`{name}` must load");
        }
        assert!(!template_loads(
            &TemplatePackage::single_file("pages: nope\n"),
            PANEL_SIZE
        ));
    }

    #[test]
    fn bundled_templates_fit_the_panel() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        for (name, yaml) in [
            ("first-keys.yaml", KEYS_TEMPLATE),
            ("folders.yaml", FOLDERS_TEMPLATE),
            ("one-button.yaml", ONE_BUTTON_TEMPLATE),
        ] {
            let template = source.load_str(yaml).unwrap();
            if let Err(error) = template.check_fit(PANEL_SIZE) {
                panic!("`{name}` must fit the panel: {error}");
            }
        }
    }

    #[test]
    fn folders_template_brings_its_folders() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = source.load_str(FOLDERS_TEMPLATE).unwrap();
        // `tools` closes after a key and opens `marks`, which goes home after one.
        let folders: Vec<(&str, AfterPress, Vec<&str>)> = template
            .folders()
            .iter()
            .map(|folder| {
                let pages = folder
                    .pages()
                    .iter()
                    .map(|page| page.id().as_str())
                    .collect();
                (folder.id().as_str(), folder.after_press(), pages)
            })
            .collect();
        assert_eq!(
            folders,
            [
                ("tools", AfterPress::Close, vec!["group"]),
                ("marks", AfterPress::Home, vec!["party", "more"]),
            ]
        );
        // Back and home in the sidebar, the way out of every folder page.
        let sidebar: Vec<&str> = template
            .sidebar()
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect();
        assert_eq!(sidebar, ["lock", "mouse", "back", "home", "quit"]);
    }

    #[test]
    fn folders_template_names_its_pages_and_folders() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = source.load_str(FOLDERS_TEMPLATE).unwrap();
        let folder = |id: &str| template.folder(&FolderId::new(id).unwrap()).unwrap();
        fn name(name: Option<&DisplayName>) -> Option<&str> {
            name.map(DisplayName::as_str)
        }

        assert_eq!(name(folder("tools").name()), Some("Tools"));
        assert_eq!(name(folder("marks").name()), Some("Marks"));
        assert_eq!(name(template.pages()[0].name()), Some("World"));
        assert_eq!(name(folder("marks").pages()[0].name()), Some("Party"));
    }

    /// A template of one page with `buttons` (component lines) and an empty
    /// sidebar.
    fn one_page_template(buttons: &str) -> String {
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{buttons}sidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    /// A button with the id `id` in the cell `row`, `col`.
    fn button(id: &str, row: u32, col: u32) -> String {
        format!(
            "      - {{ id: {id}, position: {{ row: {row}, col: {col} }}, keys: \"m\", label: \"B\" }}\n"
        )
    }

    /// Eleven buttons in a row: 11·64 + 10·8 + 2·8 = 800px, wider than the
    /// 772px the page has next to the sidebar. It loads, but does not fit.
    fn wide_template() -> String {
        let buttons: String = (0..11)
            .map(|col| button(&format!("b{col}"), 0, col))
            .collect();
        one_page_template(&buttons)
    }

    #[test]
    fn check_template_gives_the_validation_message() {
        let refused = check_template(&TemplatePackage::single_file(shared_cell()), PANEL_SIZE)
            .expect_err("two buttons share a cell");
        assert_eq!(
            refused,
            Refusal::DidNotLoad(TemplateError::Invalid(Box::new(TemplateInvalid {
                at: Location::View(ViewKey::root(PageId::declared("main").unwrap())),
                code: InvalidCode::CellsOverlap {
                    a: "a".into(),
                    b: "b".into(),
                },
            })))
        );
        assert_eq!(refused.to_string(), SHARED_CELL_REASON);
        assert_eq!(
            check_template(&TemplatePackage::single_file(KEYS_TEMPLATE), PANEL_SIZE),
            Ok(())
        );
    }

    #[test]
    fn check_template_reports_a_template_that_does_not_fit() {
        let wide = wide_template();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let fit_error = source
            .load_str(&wide)
            .expect("the wide template loads")
            .check_fit(PANEL_SIZE)
            .expect_err("the wide template does not fit");
        let refused = check_template(&TemplatePackage::single_file(wide), PANEL_SIZE)
            .expect_err("the wide template does not fit");
        assert_eq!(refused, Refusal::DoesNotFit(Box::new(fit_error)));
    }

    #[test]
    fn a_template_too_wide_for_the_panel_is_invalid() {
        let ten = TemplatePackage::single_file(ten_columns_template());
        assert_eq!(check_template(&ten, PANEL_SIZE), Ok(()));
        let small = PanelSize {
            width: 853,
            height: 480,
        };
        let message = check_template(&ten, small).expect_err("it does not fit 853×480");
        assert!(message.to_string().contains("page grid width"), "{message}");
    }

    fn monitor(
        id: &str,
        x: i32,
        width: u32,
        height: u32,
        scale: f64,
        primary: bool,
    ) -> MonitorInfo {
        MonitorInfo {
            id: Some(id.to_string()),
            x,
            y: 0,
            width,
            height,
            scale,
            primary,
        }
    }

    fn full_screen_on(id: &str) -> DisplayPrefs {
        DisplayPrefs {
            monitor: Some(id.to_string()),
            full_screen: true,
        }
    }

    #[test]
    fn the_panel_always_starts() {
        // The only template there is, in both folders, needs 736px of width;
        // the display has 853×480 logical pixels, 725px next to the sidebar.
        let ten = ten_columns_template();
        let root = temp_root("always-starts");
        let (builtin, user) = (root.join("builtin"), root.join("user"));
        std::fs::create_dir_all(&builtin).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(builtin.join("first-keys.yaml"), &ten).unwrap();
        std::fs::write(user.join("ten.yaml"), &ten).unwrap();
        let folders = TemplateFolders {
            builtin: TemplateDir::new(builtin),
            user: TemplateDir::new(user),
        };
        let small = monitor(r"\\.\DISPLAY2", 1920, 1280, 720, 1.5, false);
        let monitors = [monitor(r"\\.\DISPLAY1", 0, 1920, 1080, 1.0, true), small];

        let (display, size, startup) = startup_display(
            &full_screen_on(r"\\.\DISPLAY2"),
            &monitors,
            &folders,
            Some("ten.yaml"),
        );

        assert_eq!(display, DisplayPrefs::default());
        assert_eq!(size, PANEL_SIZE);
        assert_eq!(startup.name.as_deref(), Some("ten.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn startup_keeps_the_display_when_a_template_fits() {
        let (root, folders) = folders("keeps-display", &[]);
        let monitors = [
            monitor(r"\\.\DISPLAY1", 0, 1920, 1080, 1.0, true),
            monitor(r"\\.\DISPLAY2", 1920, 2560, 1440, 1.5, false),
        ];

        let (display, size, startup) = startup_display(
            &full_screen_on(r"\\.\DISPLAY2"),
            &monitors,
            &folders,
            Some("builtin:folders.yaml"),
        );

        assert_eq!(display, full_screen_on(r"\\.\DISPLAY2"));
        assert_eq!(
            size,
            PanelSize {
                width: 1706,
                height: 960
            }
        );
        assert_eq!(startup.name.as_deref(), Some("builtin:folders.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_template_that_does_not_fit_is_not_picked_at_startup() {
        let wide = wide_template();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        assert!(
            source.load_str(&wide).is_ok(),
            "the wide template must load"
        );
        assert!(!template_loads(
            &TemplatePackage::single_file(wide.as_str()),
            PANEL_SIZE
        ));

        let (root, folders) = folders("does-not-fit", &[("wide.yaml", &wide)]);
        let picked = pick_startup_template(&folders, Some("wide.yaml"), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_checks_use_the_smallest_key_size() {
        // Nine columns: 656px with `Small` keys, 800px with `Medium` ones,
        // against the 772px next to the sidebar. Eleven: 800px with `Small`.
        let nine = columns_template(9);
        let eleven = columns_template(11);
        let package = TemplatePackage::single_file(nine.as_str());
        assert_eq!(check_template(&package, PANEL_SIZE), Ok(()));
        assert!(template_loads(&package, PANEL_SIZE));
        let package = TemplatePackage::single_file(eleven.as_str());
        let message =
            check_template(&package, PANEL_SIZE).expect_err("eleven columns of 64px do not fit");
        assert!(message.to_string().contains("page grid width"), "{message}");
        assert!(message.to_string().contains("800px"), "{message}");
        assert!(!template_loads(&package, PANEL_SIZE));
    }

    /// A panel that opens with what is saved: `Large` keys and the last
    /// template, which was not opened before for the size of its keys.
    #[test]
    fn a_last_template_opens_whatever_the_saved_key_size() {
        let (root, folders) = folders(
            "startup-key-size",
            &[
                ("nine.yaml", &columns_template(9)),
                ("eleven.yaml", &columns_template(11)),
            ],
        );
        for layout in [Layout::Fill, Layout::FixedKeys] {
            let open = |last: &str| {
                let (display, size, startup) =
                    startup_display(&DisplayPrefs::default(), &[], &folders, Some(last));
                assert_eq!((display, size), (DisplayPrefs::default(), PANEL_SIZE));
                let saved = Prefs {
                    key_size: KeySize::Large,
                    layout,
                    last_template: Some(last.to_string()),
                    ..InMemoryConfigStore::default().load().unwrap()
                };
                let panel = Panel::new(
                    &startup.package,
                    StaticKeybindProvider::demo(),
                    FakeInputSender::new(),
                    FakeClock::new(),
                    InMemoryConfigStore::new(saved),
                    size,
                )
                .unwrap_or_else(|e| panic!("{last} with {layout:?}: {e}"))
                .named(startup.name.clone());
                assert_eq!(panel.key_size(), KeySize::Large);
                (startup, panel)
            };

            let (nine, panel) = open("nine.yaml");
            assert_eq!(nine.name.as_deref(), Some("nine.yaml"), "{layout:?}");
            assert_eq!(nine.refused, None, "{layout:?}");
            assert_eq!(panel.render().view.page.cols, 9);
            assert_eq!(panel.render().grid.key_size, 64);

            let (eleven, _) = open("eleven.yaml");
            assert_eq!(eleven.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
            let refused = eleven.refused.expect("the one that does not fit is told");
            assert_eq!(&*refused.name, "eleven");
            assert!(matches!(refused.why, Refusal::DoesNotFit(_)), "{refused:?}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_key_that_is_not_one_is_not_read() {
        let (root, folders) = folders("not-a-key", &[]);
        for key in ["", "builtin:"] {
            let error = folders.read(key).unwrap_err();
            assert_eq!(error.to_string(), format!("`{key}` is not a template key"));
            assert_eq!(
                error,
                TemplateError::Read(ReadProblem::NotAKey { key: key.into() })
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    // --- What is told of the last template at startup ---

    /// Two buttons `a` and `b` in the same cell of the only page.
    fn shared_cell() -> String {
        one_page_template(&(button("a", 0, 0) + &button("b", 0, 0)))
    }

    const SHARED_CELL_REASON: &str = "components `a` and `b` share a cell on page main";

    /// 853×480 logical pixels: 725px next to the sidebar, too few for ten
    /// `Small` keys, which do fit the window.
    const SMALL_DISPLAY: PanelSize = PanelSize {
        width: 853,
        height: 480,
    };

    /// The primary display, and [`SMALL_DISPLAY`] as `\\.\DISPLAY2`.
    fn with_a_small_display() -> [MonitorInfo; 2] {
        [
            monitor(r"\\.\DISPLAY1", 0, 1920, 1080, 1.0, true),
            monitor(r"\\.\DISPLAY2", 1920, 1280, 720, 1.5, false),
        ]
    }

    /// The error card of `name`, with `reason`.
    fn card(name: &str, reason: &str) -> Option<TemplateErrorPayload> {
        Some(TemplateErrorPayload {
            name: name.into(),
            message: reason.into(),
            original: None,
            deleting: None,
        })
    }

    /// The error card of `refused`, in English.
    fn told(refused: Option<TemplateRefusal>) -> Option<TemplateErrorPayload> {
        refused.map(|refusal| StartupError::Template(refusal).card(UiLanguage::English))
    }

    /// Why the template `name`, written as `yaml`, does not fit a panel of `size`.
    fn does_not_fit(name: &str, yaml: &str, size: PanelSize) -> String {
        match check_template(&TemplatePackage::single_file(yaml), size) {
            Err(why @ Refusal::DoesNotFit(_)) => {
                let refusal = TemplateRefusal::of(&no_folders(), Some(name), why);
                refusal.reason(UiLanguage::English).message
            }
            other => panic!("it must load and not fit: {other:?}"),
        }
    }

    #[test]
    fn a_last_template_that_does_not_load_is_told_with_its_reason() {
        let (root, folders) = folders("told-broken", &[("broken.yaml", &shared_cell())]);
        std::fs::write(root.join("builtin").join("broken.yaml"), "pages: nope\n").unwrap();
        let decks = root.join("user").join("decks");
        std::fs::create_dir_all(&decks).unwrap();
        std::fs::write(decks.join("template.yaml"), shared_cell()).unwrap();
        let start = |last| {
            let (_, _, startup) =
                startup_display(&DisplayPrefs::default(), &[], &folders, Some(last));
            assert_eq!(startup.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
            told(startup.refused)
        };

        assert_eq!(start("broken.yaml"), card("broken", SHARED_CELL_REASON));

        // Named as in the tray menu, wherever it comes from.
        let builtin = start("builtin:broken.yaml").expect("the built-in one is told");
        assert_eq!(builtin.name, "broken");
        assert_ne!(builtin.message, SHARED_CELL_REASON);
        assert_eq!(
            start("decks/"),
            card(crate::tray::template_label("decks/"), SHARED_CELL_REASON)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_missing_last_template_is_told() {
        let (root, folders) = folders("told-missing", &[]);
        let start = || {
            let (_, _, startup) =
                startup_display(&DisplayPrefs::default(), &[], &folders, Some("gone.yaml"));
            startup
        };
        // Not the path and the system's own words: that it is not there.
        let reason = "`gone` is no longer in its folder";

        let without = start();
        assert_eq!(without.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
        assert_eq!(told(without.refused), card("gone", reason));

        // Back in its folder, it opens and there is nothing to tell.
        std::fs::write(root.join("user").join("gone.yaml"), FOLDERS_TEMPLATE).unwrap();
        let back = start();
        assert_eq!(back.name.as_deref(), Some("gone.yaml"));
        assert_eq!(back.refused, None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// One that is there and cannot be read says why, not that it is gone.
    #[test]
    fn a_last_template_that_cannot_be_read_is_not_said_to_be_gone() {
        let (root, folders) = folders("told-unreadable", &[]);
        std::fs::write(root.join("user").join("bytes.yaml"), [0xff, 0xfe]).unwrap();
        let reason = folders.user.read("bytes.yaml").unwrap_err().to_string();
        assert!(!reason.contains("no longer"), "{reason}");
        let (_, _, startup) =
            startup_display(&DisplayPrefs::default(), &[], &folders, Some("bytes.yaml"));
        assert_eq!(told(startup.refused), card("bytes", &reason));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The templates an earlier Plinth installed: whoever had one of them on
    /// gets the default one and is told so at every start, and what they chose
    /// stays saved until they choose another.
    #[test]
    fn a_built_in_that_is_gone_opens_the_default_one() {
        let root = temp_root("gone-built-in");
        let folders = TemplateFolders {
            builtin: shipped_dir(),
            user: TemplateDir::new(root.join("user")),
        };
        for (key, name, reason) in [
            (
                "builtin:wow-demo.yaml",
                "wow-demo",
                "`wow-demo` is no longer in its folder",
            ),
            (
                "builtin:wow-default-keys.yaml",
                "wow-default-keys",
                "`wow-default-keys` is no longer in its folder",
            ),
        ] {
            let mut saved = Prefs {
                last_template: Some(key.to_string()),
                ..InMemoryConfigStore::default().load().unwrap()
            };
            for (start, side) in [(1, SidebarSide::Left), (2, SidebarSide::Right)] {
                let (_, size, startup) = startup_display(
                    &saved.display,
                    &[],
                    &folders,
                    saved.last_template.as_deref(),
                );
                assert_eq!(
                    startup.name.as_deref(),
                    Some("builtin:desktop/"),
                    "{key}, start {start}"
                );
                assert_eq!(
                    told(startup.refused),
                    card(name, reason),
                    "{key}, start {start}"
                );

                let mut panel = Panel::new(
                    &startup.package,
                    StaticKeybindProvider::new(Vec::new()),
                    FakeInputSender::new(),
                    FakeClock::new(),
                    InMemoryConfigStore::new(saved.clone()),
                    size,
                )
                .unwrap_or_else(|e| panic!("{key}, start {start}: {e}"))
                .named(startup.name);
                // Any other preference writes them all again, the choice too.
                panel.set_sidebar_side(side);
                saved = panel.config().load().unwrap();
                assert_eq!(saved.sidebar_side, side, "{key}, start {start}");
                assert_eq!(
                    saved.last_template.as_deref(),
                    Some(key),
                    "{key}, start {start}"
                );
            }
        }
    }

    #[test]
    fn without_a_last_template_nothing_is_told() {
        // The default one is refused too, and the embedded one opens: it is
        // not the user's choice, so it is never told.
        let (root, folders) = folders("told-no-last", &[]);
        std::fs::write(
            root.join("builtin").join("desktop").join("template.yaml"),
            shared_cell(),
        )
        .unwrap();
        let start = |last| {
            let (_, _, startup) = startup_display(&DisplayPrefs::default(), &[], &folders, last);
            assert_eq!(startup.name, None);
            told(startup.refused)
        };

        assert_eq!(start(None), None);
        // With a last one, it is that one that is told, not the default.
        let reason = "`gone` is no longer in its folder";
        assert_eq!(start(Some("gone.yaml")), card("gone", reason));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The start told it already: a cable that moves does not tell it again.
    #[test]
    fn a_change_of_displays_tells_no_template() {
        let (root, folders) = folders("follow-tells-nothing", &[("broken.yaml", "pages: nope\n")]);
        let monitors = [monitor("A", 0, 1920, 1080, 1.0, true)];
        let saved = DisplayPrefs::default();
        let last = Some("broken.yaml");
        let (_, _, start) = startup_display(&saved, &monitors, &folders, last);
        assert!(start.refused.is_some(), "the start tells it");

        let follow = follow_displays(&saved, &monitors, &folders, last);

        assert_eq!(follow.template.refused, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_template_that_waits_for_its_display_is_not_told() {
        // Twenty columns fit DISPLAY2 in full screen and not the window.
        let big = columns_template(20);
        let (root, folders) = folders(
            "told-waits",
            &[("big.yaml", &big), ("broken.yaml", &shared_cell())],
        );
        let primary = [monitor(r"\\.\DISPLAY1", 0, 1920, 1080, 1.0, true)];
        let start = |display: &DisplayPrefs, monitors: &[MonitorInfo], last| {
            let (_, _, startup) = startup_display(display, monitors, &folders, Some(last));
            assert_eq!(startup.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
            told(startup.refused)
        };
        let away = full_screen_on(r"\\.\DISPLAY2");

        assert_eq!(start(&away, &primary, "big.yaml"), None);
        // The same when the displays could not be read.
        assert_eq!(start(&away, &[], "big.yaml"), None);

        // One that does not load is not waiting for anything.
        assert_eq!(
            start(&away, &primary, "broken.yaml"),
            card("broken", SHARED_CELL_REASON)
        );
        // Nor is one whose saved display, with the window on it, is here.
        let here = DisplayPrefs {
            monitor: Some(r"\\.\DISPLAY1".into()),
            full_screen: false,
        };
        assert_eq!(
            start(&here, &primary, "big.yaml"),
            card("big", &does_not_fit("big.yaml", &big, PANEL_SIZE))
        );
        // Nor one on the window of a display that is away: the window is the
        // same on any, so it would not fit there either.
        let window_away = DisplayPrefs {
            full_screen: false,
            ..away
        };
        assert_eq!(
            start(&window_away, &primary, "big.yaml"),
            card("big", &does_not_fit("big.yaml", &big, PANEL_SIZE))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_template_too_large_for_its_display_is_told() {
        let ten = ten_columns_template();
        let wide = wide_template();
        let eleven = columns_template(11);
        let (root, folders) = folders(
            "told-too-large",
            &[
                ("ten.yaml", &ten),
                ("wide.yaml", &wide),
                ("eleven.yaml", &eleven),
            ],
        );
        let start = |display: &DisplayPrefs, last| {
            let (opened, _, startup) =
                startup_display(display, &with_a_small_display(), &folders, Some(last));
            assert_eq!(&opened, display);
            assert_eq!(startup.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
            told(startup.refused)
        };

        // Its display is connected, and it is the one it does not fit.
        assert_eq!(
            start(&full_screen_on(r"\\.\DISPLAY2"), "ten.yaml"),
            card("ten", &does_not_fit("ten.yaml", &ten, SMALL_DISPLAY))
        );
        // No display saved: it is the window it does not fit, whatever is connected.
        let window = DisplayPrefs::default();
        assert_eq!(
            start(&window, "wide.yaml"),
            card("wide", &does_not_fit("wide.yaml", &wide, PANEL_SIZE))
        );
        // Eleven columns do not fit it even with the smallest keys.
        assert_eq!(
            start(&window, "eleven.yaml"),
            card("eleven", &does_not_fit("eleven.yaml", &eleven, PANEL_SIZE))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_last_template_that_opens_in_the_window_is_not_told() {
        // No template fits the small display, not even the default one, so
        // the panel opens as the window, where the last one fits.
        let ten = ten_columns_template();
        let wide = wide_template();
        let (root, folders) = folders("told-window", &[("ten.yaml", &ten), ("wide.yaml", &wide)]);
        std::fs::write(
            root.join("builtin").join("desktop").join("template.yaml"),
            &ten,
        )
        .unwrap();
        let start = |last| {
            let (opened, size, startup) = startup_display(
                &full_screen_on(r"\\.\DISPLAY2"),
                &with_a_small_display(),
                &folders,
                Some(last),
            );
            assert_eq!(opened, DisplayPrefs::default());
            assert_eq!(size, PANEL_SIZE);
            startup
        };

        let opens = start("ten.yaml");
        assert_eq!(opens.name.as_deref(), Some("ten.yaml"));
        assert_eq!(opens.refused, None);

        // One that fits neither is told for the window, which is what opens,
        // not for the display.
        let neither = start("wide.yaml");
        let for_the_window = does_not_fit("wide.yaml", &wide, PANEL_SIZE);
        assert_ne!(
            for_the_window,
            does_not_fit("wide.yaml", &wide, SMALL_DISPLAY)
        );
        assert_eq!(neither.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
        assert_eq!(told(neither.refused), card("wide", &for_the_window));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_default_is_the_desktop_template() {
        assert_eq!(DEFAULT_TEMPLATE_KEY, "builtin:desktop/");
        let (root, folders) = folders("default-desktop", &[]);
        let picked = pick_startup_template(&folders, None, |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let desktop = root.join("builtin").join("desktop");
        assert_eq!(
            picked.package,
            TemplatePackage {
                yaml: std::fs::read_to_string(desktop.join("template.yaml")).unwrap(),
                assets: TemplateAssets::Folder(desktop),
            }
        );
        let _ = std::fs::remove_dir_all(root);
    }

    fn load_desktop() -> Template {
        let package = shipped_dir().read("desktop/").unwrap();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`desktop/` must load with its icons: {}", error),
        }
    }

    /// The labels the page `home` of `template` shows once its buttons are
    /// read with the CPU at 17 % and 24 GiB in use of 32 GiB, and how many
    /// times each reading was asked.
    fn home_page_read(template: &Template) -> (BTreeMap<String, String>, (usize, usize)) {
        use plinth_application::testing::FakeReadings;
        use plinth_application::{query_render_state, read_sources};
        use plinth_domain::{MemoryUse, PageId, RuntimeState, SidebarSide};
        const GIB: u64 = 1024 * 1024 * 1024;

        let home = PageId::declared("home").unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, home.clone());
        let readings = FakeReadings::new();
        readings.set_cpu_load(Ok(Some(17)));
        readings.set_memory(Some(MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 8 * GIB,
        }));
        let page = template
            .pages()
            .iter()
            .find(|page| *page.id() == home)
            .expect("no page `home`");
        let due: Vec<ComponentId> = page
            .components()
            .iter()
            .filter(|c| c.show.is_some())
            .map(|c| c.id.clone())
            .collect();
        read_sources(&due, template, &mut state, &readings);
        let labels = query_render_state(template, &state, 1, false)
            .view
            .page
            .components
            .into_iter()
            .map(|c| (c.id, c.label.unwrap_or_default()))
            .collect();
        (labels, (readings.cpu_load_calls(), readings.memory_calls()))
    }

    /// The rows and columns the panel is sent for the page `main` of the
    /// folder `folder`, once it is opened from `home`.
    fn folder_grid(template: &Template, folder: &str) -> (u32, u32) {
        use plinth_application::{navigate, query_render_state};
        use plinth_domain::{PageId, RuntimeState, SidebarSide};

        let mut state = RuntimeState::new(SidebarSide::Right, PageId::declared("home").unwrap());
        let open = NavIntent::OpenFolder(FolderId::new(folder).unwrap());
        navigate(&mut state, template, &open).unwrap();
        let page = query_render_state(template, &state, 1, false).view.page;
        (page.rows, page.cols)
    }

    /// The five folders of `desktop/`, in order.
    const DESKTOP_FOLDERS: [&str; 5] = ["apps", "games", "browser", "windows", "media"];

    /// The template the panel opens when no other does.
    fn load_fallback() -> Template {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        match source.load_str(DESKTOP_FALLBACK_TEMPLATE) {
            Ok(template) => template,
            Err(error) => panic!("the fallback must load as a single file: {}", error),
        }
    }

    /// Only the fallback: `desktop/` was laid out like this too, and is now three rows of eight,
    /// as `the_desktop_folders_are_three_rows_of_eight` says.
    #[test]
    fn the_desktop_folders_are_two_rows_of_five() {
        let fallback = load_fallback();
        for folder in DESKTOP_FOLDERS {
            // `games` has three buttons in one row and `media` five: both
            // keep the grid of the others, with keys of the same size.
            assert_eq!(folder_grid(&fallback, folder), (2, 5), "{folder}");
        }
    }

    #[test]
    fn the_desktop_folders_are_three_rows_of_eight() {
        let desktop = load_desktop();
        for folder in DESKTOP_FOLDERS {
            // `games` and `media` have fewer buttons: they keep the grid of the others.
            assert_eq!(folder_grid(&desktop, folder), (3, 8), "{folder}");
        }
    }

    /// The window of the cabin is seen in every folder: no key covers the row of the middle, nor
    /// the one above but for its last two columns.
    #[test]
    fn the_desktop_folders_keep_the_window_free() {
        let desktop = load_desktop();
        let mut keys = 0;
        for folder in desktop.folders() {
            for button in folder.pages().iter().flat_map(|page| page.components()) {
                let at = button.position;
                let what = format!("`{}` of `{}`: {at:?}", button.id.as_str(), folder.id());
                let rows = at.row..at.row + at.row_span;
                assert!(!rows.contains(&1), "{what} covers the window");
                assert!(
                    !rows.contains(&0) || at.col >= 6,
                    "{what} covers the window"
                );
                keys += 1;
            }
        }
        assert_eq!(keys, 38);
    }

    /// The picture of a key covers it, so on one twice as wide it would lose its edges: those of
    /// the folders have one drawn for them, and only them.
    #[test]
    fn a_double_key_has_a_double_picture() {
        let desktop = load_desktop();
        let mut wrong = Vec::new();
        let mut double = 0;
        for folder in desktop.folders() {
            for page in folder.pages() {
                let images = images_of(&desktop, page.components());
                for button in page.components() {
                    let (id, cols) = (button.id.as_str(), button.position.col_span);
                    let image = images.get(id).map_or("no picture", String::as_str);
                    if image.ends_with("-wide.webp") != (cols == 2) {
                        wrong.push(format!("{}/{id}, {cols} wide: {image}", folder.id()));
                    }
                    if cols == 2 {
                        double += 1;
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        assert_eq!(double, 6, "the three of Games and three of Media");

        for name in ["bone-wide", "orange-wide"] {
            let file = shipped_desktop().join(format!("images/{name}.webp"));
            let facts = plinth_infra::image_check::describe(&std::fs::read(file).unwrap()).unwrap();
            assert_eq!((facts.width, facts.height), (852, 300), "{name}");
        }
    }

    /// Only the fallback: `desktop/` said them as texts too, and has them as radars now
    /// (`the_home_has_two_radars`).
    #[test]
    fn the_fallback_shows_the_cpu_and_the_memory() {
        let (labels, calls) = home_page_read(&load_fallback());
        let label = |id: &str| labels.get(id).map(String::as_str);
        assert_eq!(label("cpu"), Some("CPU 17%"));
        assert_eq!(label("memory"), Some("RAM 75%"));
        // One reading of the CPU and one of the memory for the page.
        assert_eq!(calls, (1, 1));
    }

    /// The colours of the two radars, those of the sheet they were agreed on, and the picture of
    /// each level. There is nothing else in its `widget.yaml`: the limits and the speed are as the
    /// widget comes.
    #[test]
    fn the_home_has_two_radars() {
        let template = load_desktop();
        assert_eq!(
            changed_in_two_meters(&template, "radar"),
            (
                colours(&[
                    ("signal", 0x7dffa0),
                    ("signal_alarm", 0xff7a5c),
                    ("mark", 0xff5a3c),
                    ("key_alarm", 0x5e1409),
                    ("text_alarm", 0xfff1dc),
                    ("border_alarm", 0xff9a7a),
                ]),
                pictures(&["glass", "glass_alarm"], &DESKTOP_GLASSES),
            )
        );
    }

    /// The colours a template gives the parts of a drawing, by their names.
    type Colours = BTreeMap<String, plinth_domain::Rgba8>;
    /// The pictures it gives them, by their path from its folder.
    type Pictures = BTreeMap<String, String>;

    /// Each of `all`, a colour without transparency, written as `0xrrggbb`.
    fn colours(all: &[(&str, u32)]) -> Colours {
        all.iter()
            .map(|(part, hex)| {
                let [_, r, g, b] = hex.to_be_bytes();
                (part.to_string(), plinth_domain::Rgba8 { r, g, b, a: 255 })
            })
            .collect()
    }

    /// Each of `parts` with the one of `files` in its place.
    fn pictures(parts: &[&str], files: &[&str]) -> Pictures {
        assert_eq!(parts.len(), files.len());
        let all = parts.iter().zip(files);
        all.map(|(part, file)| (part.to_string(), file.to_string()))
            .collect()
    }

    /// The processor and the memory of `template` are the meter with the drawing `look`, each with
    /// its measure and its name, which is the same in every language, and no picture of their own.
    /// That drawing is all the template changes of the widget, and no limit: what comes back is the
    /// colours and the pictures it gives it.
    fn changed_in_two_meters(template: &Template, look: &str) -> (Colours, Pictures) {
        use plinth_domain::testing::{choice, values, word};
        use plinth_domain::{PartValue, WidgetName, WidgetUse};

        let meter = WidgetName::new("performance-meter").unwrap();
        for (id, label, measure) in [("cpu", "CPU", "cpu"), ("memory", "RAM", "memory")] {
            let button = template.find_component(&ComponentId::new(id)).unwrap();
            let Some(WidgetUse {
                name,
                look: its,
                params,
                hide_value,
            }) = &button.widget
            else {
                panic!("{id} is no widget");
            };
            assert_eq!((name, *hide_value), (&meter, false), "{id}");
            // What it is when nothing is written may be written or not.
            let its = its.clone().unwrap_or(word("radar"));
            assert_eq!(its, word(look), "{id}");
            let mut all = values(&[("measure", choice("cpu"))]);
            all.extend(params.clone());
            assert_eq!(all, values(&[("measure", choice(measure))]), "{id}");
            assert_eq!(button.visual.label.as_deref(), Some(label), "{id}");
            assert_eq!(
                button.visual.image, None,
                "{id}: its glass is of the {look}"
            );
            assert!(button.languages.is_empty(), "{id}: it says the same in all");
        }

        let changed = template.widgets();
        assert_eq!(changed.keys().collect::<Vec<_>>(), [&meter]);
        let changed = &changed[&meter];
        assert!(changed.settings.is_empty(), "{:?}", changed.settings);
        assert_eq!(changed.looks.keys().collect::<Vec<_>>(), [&word(look)]);
        let (mut colours, mut pictures) = (Colours::new(), Pictures::new());
        for (part, value) in &changed.looks[&word(look)] {
            let part = part.as_str().to_string();
            match value {
                PartValue::Colour(colour) => {
                    colours.insert(part, *colour);
                }
                PartValue::Image(path) => {
                    let image = template.widget_picture(&meter, path).expect(&part);
                    let file = template.images()[image.0].origin.to_string();
                    pictures.insert(part, file);
                }
                other => panic!("{part} is {other:?}"),
            }
        }
        (colours, pictures)
    }

    /// The pictures of the two radars, calm and in the alarm, in the folder of their widget.
    const DESKTOP_GLASSES: [&str; 2] = [
        "widgets/performance-meter/green.webp",
        "widgets/performance-meter/red.webp",
    ];

    /// Each button of `desktop/` that had an icon of its own, `icons/<x>.png`,
    /// and the Lucide icon it names now, `lucide:<x>`: the same picture. The five
    /// that open a folder had one too, and so had three of the sidebar, and no
    /// longer do: their image is the picture.
    const DESKTOP_ICONS: [(&str, &str); 40] = [
        ("volume_down", "lucide:volume-1"),
        ("volume_up", "lucide:volume-2"),
        ("launch_browser", "lucide:globe"),
        ("launch_explorer", "lucide:folder"),
        ("launch_calculator", "lucide:calculator"),
        ("launch_onepassword", "lucide:key-round"),
        ("launch_gemini", "lucide:sparkles"),
        ("launch_slack", "lucide:message-square"),
        ("launch_telegram", "lucide:send"),
        ("launch_whatsapp", "lucide:phone"),
        ("launch_discord", "lucide:message-circle"),
        ("launch_spotify", "lucide:headphones"),
        ("launch_steam", "lucide:gamepad-2"),
        ("launch_battlenet", "lucide:swords"),
        ("launch_razer", "lucide:mouse"),
        ("new_tab", "lucide:plus"),
        ("close_tab", "lucide:x"),
        ("reopen_tab", "lucide:rotate-ccw"),
        ("previous_tab", "lucide:arrow-left-to-line"),
        ("next_tab", "lucide:arrow-right-to-line"),
        ("reload", "lucide:refresh-cw"),
        ("full_screen", "lucide:maximize"),
        ("address_bar", "lucide:link"),
        ("history", "lucide:clock"),
        ("downloads", "lucide:download"),
        ("copy", "lucide:copy"),
        ("cut", "lucide:scissors"),
        ("paste", "lucide:clipboard-paste"),
        ("undo", "lucide:undo-2"),
        ("redo", "lucide:redo-2"),
        ("select_all", "lucide:square-dashed"),
        ("find", "lucide:search"),
        ("task_manager", "lucide:activity"),
        ("show_desktop", "lucide:monitor"),
        ("screenshot", "lucide:crop"),
        ("prev_track", "lucide:skip-back"),
        ("play_pause", "lucide:play"),
        ("next_track", "lucide:skip-forward"),
        ("stop_media", "lucide:square"),
        ("mute", "lucide:volume-x"),
    ];

    #[test]
    fn each_desktop_button_names_the_icon_it_had() {
        let template = load_desktop();
        let mut components: Vec<&plinth_domain::Component> = template
            .pages()
            .iter()
            .chain(template.folders().iter().flat_map(|folder| folder.pages()))
            .flat_map(|page| page.components())
            .collect();
        components.extend(&template.sidebar().components);
        // By their ids: where each is written in the file says nothing.
        let icons: BTreeMap<&str, String> = components
            .iter()
            .filter_map(|c| {
                c.visual
                    .icon
                    .map(|icon| (c.id.as_str(), template.images()[icon.0].origin.to_string()))
            })
            .collect();
        let expected: BTreeMap<&str, String> = DESKTOP_ICONS
            .iter()
            .map(|(id, icon)| (*id, icon.to_string()))
            .collect();
        assert_eq!(icons, expected);
    }

    /// The pictures of `desktop/`, files of its own.
    const DESKTOP_IMAGES: [&str; 22] = [
        "images/apps.webp",
        "images/bar-back.webp",
        "images/bar-lock-off.webp",
        "images/bar-lock-on.webp",
        "images/bar-mouse-off.webp",
        "images/bar-mouse-on.webp",
        "images/bar-quit.webp",
        "images/bone-old.webp",
        "images/bone-sun.webp",
        "images/bone-tall.webp",
        "images/bone-wide.webp",
        "images/bone.webp",
        "images/cabin.webp",
        "images/games.webp",
        "images/media.webp",
        "images/orange-tall.webp",
        "images/orange-wide.webp",
        "images/orange.webp",
        "images/scope.webp",
        "images/timer.webp",
        "images/umber.webp",
        "images/windows.webp",
    ];

    /// In the window it fits with the smallest keys alone: it was two rows of five, which fitted
    /// with all three sizes, and is four rows of eight. With fixed keys the panel then takes the
    /// largest ones that fit, so none of the sizes takes the template away.
    #[test]
    fn the_desktop_template_fits_the_window() {
        let template = load_desktop();
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            let fits = template.check_fit_keys(PANEL_SIZE, key.px());
            assert_eq!(fits.is_ok(), key == KeySize::Small, "{key:?}: {fits:?}");
        }

        // Its pictures are files of its own, all of them used, and its icons are Lucide's, by name.
        let mut files = Vec::new();
        let mut icons = 0;
        for image in template.images() {
            match &image.origin {
                ImageOrigin::File(path) => files.push(path.as_str().to_string()),
                ImageOrigin::Library(icon) => {
                    assert_eq!(icon.set, IconSet::Lucide, "{}", image.origin);
                    icons += 1;
                }
            }
        }
        files.sort();
        assert_eq!(files, [&DESKTOP_IMAGES[..], &DESKTOP_GLASSES].concat());
        assert_eq!(icons, DESKTOP_ICONS.len(), "one image per icon");
        let mut shipped: Vec<String> = std::fs::read_dir(shipped_desktop().join("images"))
            .unwrap()
            .map(|entry| format!("images/{}", entry.unwrap().file_name().to_string_lossy()))
            .collect();
        shipped.sort();
        assert_eq!(shipped, DESKTOP_IMAGES, "a file no key shows");
        assert!(
            !shipped_desktop().join("icons").exists(),
            "`desktop/` keeps no icon files"
        );
    }

    /// The smallest panel `desktop/` fits, sidebar included, is 640 × 272, and not a pixel less.
    #[test]
    fn the_desktop_asks_for_640_by_272() {
        let template = load_desktop();
        let fit = |width, height| template.check_fit(PanelSize { width, height });
        assert_eq!(fit(640, 272), Ok(()));
        let lacks = |area, needed, available| {
            Err(InvalidCode::ThemeDoesNotFit {
                area,
                needed,
                available,
            }
            .into())
        };
        // The page has what the sidebar leaves of the width, 96 less.
        assert_eq!(fit(639, 272), lacks(FitArea::PageWidth, 544, 543));
        assert_eq!(fit(640, 271), lacks(FitArea::PageHeight, 272, 271));
    }

    /// What is wrong in the source of a drawing whose pictures have to be all ours: a text, a
    /// picture that is not drawn there or an address, but for the one of the namespace of SVG.
    fn not_drawn_here(source: &str) -> Vec<&'static str> {
        let source = source
            .replace("http://www.w3.org/2000/svg", "")
            .to_lowercase();
        ["<text", "<image", "http:", "https:", "www."]
            .into_iter()
            .filter(|forbidden| source.contains(forbidden))
            .collect()
    }

    /// The scripts that draw the pictures of a template, in `folder` of `ui/scripts`: all but the one
    /// that writes them, the one of the sheet where they are seen together, and the tests.
    fn drawings_in(folder: &str) -> Vec<String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../ui/scripts/{folder}"));
        let entries = std::fs::read_dir(&path)
            .unwrap_or_else(|e| panic!("{} cannot be read: {e}", path.display()));
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter_map(|file| Some(file.strip_suffix(".mjs")?.to_string()))
            .filter(|name| !["render", "sheet"].contains(&name.as_str()))
            .filter(|name| !name.ends_with(".test"))
            .collect();
        names.sort();
        names
    }

    /// The pictures of `desktop/`, of `contraband/` and of `contraband-dev/` hold no word, no logo and
    /// nothing from elsewhere.
    #[test]
    fn the_drawing_holds_no_text() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0"/></svg>"#;
        assert!(not_drawn_here(svg).is_empty());
        for (added, found) in [
            ("<text x='0'>FM</text>", "<text"),
            ("<image href='a.png'/>", "<image"),
            ("https://example.com/a.svg", "https:"),
            ("http://www.w3.org/1999/xlink", "http:"),
        ] {
            assert!(
                not_drawn_here(&format!("{svg}{added}")).contains(&found),
                "{added}"
            );
        }

        // That of each Contraband is in several files, and both take from the same ones.
        for (folder, some) in [
            ("night-shift", &["drawing"][..]),
            (
                "contraband",
                &["drawing", "kit", "city", "pieces", "controls"],
            ),
            ("contraband-dev", &["drawing"]),
        ] {
            let files = drawings_in(folder);
            for file in some {
                assert!(files.iter().any(|one| one == file), "{folder}/{file}.mjs");
            }
            let mut drawn = String::new();
            for file in files {
                let drawing = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../ui/scripts/{folder}/{file}.mjs"));
                let source = std::fs::read_to_string(&drawing)
                    .unwrap_or_else(|e| panic!("{} cannot be read: {e}", drawing.display()));
                assert_eq!(not_drawn_here(&source), [""; 0], "{folder}/{file}.mjs");
                drawn.push_str(&source);
            }
            assert!(drawn.contains("<path"), "{folder} draws nothing");
        }
    }

    /// The colours of every template Plinth brings, the embedded one too, meet their contrast.
    #[test]
    fn the_built_in_templates_have_no_contrast_failures() {
        let names = shipped_dir().list().unwrap();
        assert!(names.iter().any(|name| name == "desktop/"));
        let built_in = names.iter().map(|name| (name.as_str(), load_bundled(name)));
        for (name, template) in built_in.chain([("fallback", load_fallback())]) {
            let failures = contrast_failures(&template);
            assert!(failures.is_empty(), "{name}: {failures:#?}");
        }
    }

    /// The keys of Night Shift sink under the finger. Those of the other templates Plinth brings, the
    /// embedded one too, get lighter, as they did.
    #[test]
    fn only_the_keys_of_the_desktop_sink() {
        let names = shipped_dir().list().unwrap();
        let built_in = names.iter().map(|name| (name.as_str(), load_bundled(name)));
        let pressed: Vec<(&str, PressEffect)> = built_in
            .chain([("fallback", load_fallback())])
            .map(|(name, template)| (name, template.effects().press))
            .collect();
        assert_eq!(
            pressed,
            [
                ("contraband/", PressEffect::Lighten),
                ("desktop/", PressEffect::Sink),
                ("features.yaml", PressEffect::Lighten),
                ("v-rising/", PressEffect::Lighten),
                ("fallback", PressEffect::Lighten),
            ]
        );
    }

    /// Where a button is: (row, col, how many rows, how many columns).
    type Cell = (u16, u16, u16, u16);

    /// A button as the tests of `desktop/` compare it: (id, cell, tap,
    /// what it shows, label, Spanish label, icon). What it shows goes without
    /// its images, which are looked at apart.
    type DesktopButton = (
        String,
        Cell,
        Option<Action>,
        Option<plinth_domain::Show>,
        String,
        String,
        String,
    );

    /// Each button of `components` of `template`, as [`DesktopButton`], by its id.
    fn desktop_buttons(
        template: &Template,
        components: &[plinth_domain::Component],
    ) -> Vec<DesktopButton> {
        let mut buttons: Vec<DesktopButton> = components
            .iter()
            .map(without_other_languages)
            .map(|c| {
                let icon = c
                    .visual
                    .icon
                    .map(|icon| template.images()[icon.0].origin.to_string());
                // What it says in Spanish: a text written once says the same.
                let spanish_label = c
                    .languages
                    .get(&spanish())
                    .and_then(|entry| entry.label.clone())
                    .or_else(|| c.visual.label.clone());
                let at = c.position;
                let mut show = c.show.clone();
                for face in show.iter_mut().flat_map(|show| &mut show.faces) {
                    face.image = None;
                }
                (
                    c.id.as_str().to_string(),
                    (at.row, at.col, at.row_span, at.col_span),
                    c.action.clone(),
                    show,
                    c.visual.label.clone().unwrap_or_default(),
                    spanish_label.unwrap_or_default(),
                    icon.unwrap_or_default(),
                )
            })
            .collect();
        buttons.sort_by(|a, b| a.0.cmp(&b.0));
        buttons
    }

    /// `buttons` by their ids, as [`desktop_buttons`] gives them.
    fn by_id(mut buttons: Vec<DesktopButton>) -> Vec<DesktopButton> {
        buttons.sort_by(|a, b| a.0.cmp(&b.0));
        buttons
    }

    /// The button `id` at `cell` that does what `what` says in a
    /// template (`keys: "ctrl+c"`, `action: "app.launch:steam"` or a `show`),
    /// read by the strict reader, with its labels and its icon, if any.
    fn desktop_button(
        id: &str,
        cell: Cell,
        what: &str,
        (label, spanish_label): (&str, &str),
        icon: &str,
    ) -> DesktopButton {
        let yaml = format!(
            r#"
schema_version: "1"
metadata: {{ game: "Windows", version: "test", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: {id}, position: {{ row: 0, col: 0 }}, {what}, label: "x" }}
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#
        );
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = match source.load_str(&yaml) {
            Ok(template) => template,
            Err(error) => panic!("`{what}` must load: {}", error),
        };
        let button = &template.pages()[0].components()[0];
        (
            id.to_string(),
            cell,
            button.action.clone(),
            button.show.clone(),
            label.to_string(),
            spanish_label.to_string(),
            if icon.is_empty() {
                String::new()
            } else {
                format!("lucide:{icon}")
            },
        )
    }

    /// A button of `desktop/` that opens the folder `folder`.
    fn opens(
        id: &str,
        cell: Cell,
        folder: &str,
        labels: (&str, &str),
        icon: &str,
    ) -> DesktopButton {
        let mut button = desktop_button(id, cell, "keys: \"a\"", labels, icon);
        button.2 = Some(Action::App(AppAction::Navigate(NavIntent::OpenFolder(
            FolderId::new(folder).unwrap(),
        ))));
        button
    }

    /// What `open_browser` says under its name in each language.
    const HOLD_TO_OPEN: [(&str, &str); 10] = [
        ("en", "Hold to open it"),
        ("es", "Mantén para abrirlo"),
        ("pt-BR", "Segure para abrir"),
        ("fr", "Maintenir : ouvrir"),
        ("de", "Halten zum Öffnen"),
        ("pl", "Trzymaj: otwórz"),
        ("ru", "Держать: открыть"),
        ("zh-Hans", "长按打开"),
        ("ja", "長押しで開く"),
        ("ko", "길게 눌러 열기"),
    ];

    /// The file of the image of each button of `components`, by its id.
    fn images_of<'a>(
        template: &Template,
        components: &'a [plinth_domain::Component],
    ) -> BTreeMap<&'a str, String> {
        components
            .iter()
            .filter_map(|c| {
                let image = c.visual.image?;
                Some((c.id.as_str(), template.images()[image.0].origin.to_string()))
            })
            .collect()
    }

    /// `desktop/` opens on one page, `home`, with what is looked at and
    /// pressed most, and a button for each of its five folders; the sidebar
    /// starts with `back`. The buttons are the ten there were, in the four rows
    /// of eight of the cabin: `cpu`, which only showed its reading, opens the
    /// Task Manager, and those of the folders have a picture and no icon.
    #[test]
    fn the_desktop_template_has_a_home() {
        let template = load_desktop();
        let pages: Vec<&str> = template
            .pages()
            .iter()
            .map(|page| page.id().as_str())
            .collect();
        assert_eq!(pages, ["home"]);
        let home = &template.pages()[0];
        assert_eq!(home.name(), None);
        assert!(home.names().is_empty());
        assert_eq!((home.grid_size().rows, home.grid_size().cols), (4, 8));
        let b = desktop_button;
        assert_eq!(
            desktop_buttons(&template, home.components()),
            by_id(vec![
                opens(
                    "open_browser",
                    (0, 0, 4, 2),
                    "browser",
                    ("Browser", "Navegador"),
                    ""
                ),
                opens(
                    "open_apps",
                    (2, 2, 2, 1),
                    "apps",
                    ("Apps", "Aplicaciones"),
                    ""
                ),
                opens("open_games", (2, 3, 2, 1), "games", ("Games", "Juegos"), ""),
                opens(
                    "open_windows",
                    (2, 4, 2, 1),
                    "windows",
                    ("Windows", "Escritorio"),
                    ""
                ),
                opens(
                    "open_media",
                    (2, 5, 2, 1),
                    "media",
                    ("Media", "Multimedia"),
                    ""
                ),
                b(
                    "clock",
                    (0, 6, 2, 1),
                    "show: { source: clock }",
                    ("{value}", "{value}"),
                    ""
                ),
                b(
                    "cpu",
                    (0, 7, 1, 1),
                    "keys: \"ctrl+shift+esc\"",
                    ("CPU", "CPU"),
                    ""
                ),
                // With nothing to do, and no reading as a text: it has a widget
                // (`the_home_has_two_radars`).
                (
                    "memory".to_string(),
                    (1, 7, 1, 1),
                    None,
                    None,
                    "RAM".to_string(),
                    "RAM".to_string(),
                    String::new()
                ),
                b(
                    "volume_down",
                    (2, 6, 2, 1),
                    "keys: \"volumedown\"",
                    ("Volume down", "Bajar volumen"),
                    "volume-1"
                ),
                b(
                    "volume_up",
                    (2, 7, 2, 1),
                    "keys: \"volumeup\"",
                    ("Volume up", "Subir volumen"),
                    "volume-2"
                ),
            ])
        );

        // Each with its picture, but for the two whose widget has them.
        assert_eq!(
            images_of(&template, home.components()),
            [
                ("clock", "timer"),
                ("open_apps", "apps"),
                ("open_browser", "scope"),
                ("open_games", "games"),
                ("open_media", "media"),
                ("open_windows", "windows"),
                ("volume_down", "bone-tall"),
                ("volume_up", "orange-tall"),
            ]
            .map(|(id, image)| (id, format!("images/{image}.webp")))
            .into()
        );
        let of = |id: &str| template.find_component(&ComponentId::new(id)).unwrap();
        // At rest they have the colours they had.
        let green = features_button(
            "x",
            (0, 0),
            r##"keys: "a", style: { color.button.background.rest: "#0a2415", color.button.background.pressed: "#114a2a", color.button.text.rest: "#d8ffe2", color.button.icon.rest: "#7dffa0", color.button.border: "#cdb88c" }"##,
            ("x", "x"),
        )
        .style;
        for id in ["cpu", "memory"] {
            assert_eq!(of(id).style, green, "{id}");
        }

        // Held, `open_browser` opens the browser itself, and says so. No other does more than its tap.
        let browser = b(
            "x",
            (0, 0, 1, 1),
            "action: \"app.launch:browser\"",
            ("", ""),
            "",
        )
        .2;
        assert!(browser.is_some());
        let open_browser = of("open_browser");
        assert_eq!(open_browser.long_press, browser);
        for (language, says) in HOLD_TO_OPEN {
            let sublabel = match language {
                "en" => open_browser.visual.sublabel.as_deref(),
                _ => open_browser
                    .languages
                    .get(&LanguageTag::parse(language).unwrap())
                    .and_then(|entry| entry.sublabel.as_deref()),
            };
            assert_eq!(sublabel, Some(says), "{language}");
        }
        for button in template.components() {
            let id = button.id.as_str();
            assert_eq!(button.long_press.is_some(), id == "open_browser", "{id}");
            assert_eq!(button.double_tap, None, "{id}");
        }

        // The volume is told by its icon alone; its name is still there for a screen reader.
        let mut only_icon: Vec<&str> = template
            .pages()
            .iter()
            .chain(template.folders().iter().flat_map(|folder| folder.pages()))
            .flat_map(|page| page.components())
            .filter(|c| c.visual.hide_label)
            .map(|c| c.id.as_str())
            .collect();
        only_icon.sort();
        assert_eq!(only_icon, ["volume_down", "volume_up"]);

        // The sidebar: `back`, dimmed on the home page, then as before. Each has a picture and no
        // icon, and those that turn something another one while it is on
        // (`the_desktop_bar_is_the_controls_of_a_ship`).
        let sidebar = &template.sidebar().components;
        let app = |action: AppAction| Some(Action::App(action));
        let sidebar_buttons = desktop_buttons(&template, sidebar);
        let side = |id: &str, row: u16, action, labels: (&str, &str)| -> DesktopButton {
            let turns = matches!(action, AppAction::ToggleLock | AppAction::ToggleMouseGuard);
            (
                id.to_string(),
                (row, 0, 1, 1),
                app(action),
                turns.then(shows_while_on),
                labels.0.to_string(),
                labels.1.to_string(),
                String::new(),
            )
        };
        assert_eq!(
            sidebar_buttons,
            by_id(vec![
                side(
                    "back",
                    0,
                    AppAction::Navigate(NavIntent::Back),
                    ("Back", "Atrás"),
                ),
                side("lock", 1, AppAction::ToggleLock, ("Lock", "Bloquear")),
                side("mouse", 2, AppAction::ToggleMouseGuard, ("Mouse", "Ratón")),
                side("quit", 3, AppAction::Quit, ("Quit", "Salir")),
            ])
        );
        let hidden: Vec<(&str, bool)> = sidebar
            .iter()
            .map(|c| (c.id.as_str(), c.visual.hide_label))
            .collect();
        assert_eq!(
            hidden,
            [
                ("back", true),
                ("lock", true),
                ("mouse", true),
                ("quit", true)
            ]
        );
    }

    /// The `show` of a button that turns something of the panel, with one state, while it is on, and
    /// nothing in it but its picture, which is looked at apart.
    fn shows_while_on() -> plinth_domain::Show {
        let button = desktop_button(
            "x",
            (0, 0, 1, 1),
            r#"action: "app.toggle_lock", show: { source: self.toggle, states: [{ value: on }] }"#,
            ("", ""),
            "",
        );
        button.3.expect("it shows whether it is on")
    }

    /// What each button of the sidebar of `desktop/` is called, by `UiLanguage::ALL`: what they
    /// said before they had a picture.
    const BAR_NAMES: [(&str, [&str; 4]); 10] = [
        ("en", ["Back", "Lock", "Mouse", "Quit"]),
        ("es", ["Atrás", "Bloquear", "Ratón", "Salir"]),
        ("pt-BR", ["Voltar", "Bloquear", "Mouse", "Sair"]),
        ("fr", ["Retour", "Verrou", "Souris", "Quitter"]),
        ("de", ["Zurück", "Sperren", "Maus", "Beenden"]),
        ("pl", ["Wstecz", "Blokada", "Mysz", "Wyjdź"]),
        ("ru", ["Назад", "Блокировка", "Мышь", "Выход"]),
        ("zh-Hans", ["返回", "锁定", "鼠标", "退出"]),
        ("ja", ["戻る", "ロック", "マウス", "終了"]),
        ("ko", ["뒤로", "잠금", "마우스", "종료"]),
    ];

    /// The sidebar of `desktop/` is four controls of the ship: a push button, a key, a lever and a
    /// lid. They do what they did, in the order they were and with the names they had, which are not
    /// read on them but said by a screen reader.
    #[test]
    fn the_desktop_bar_is_the_controls_of_a_ship() {
        let template = load_desktop();
        let file = |image: Option<plinth_domain::ImageRef>| {
            image.map(|image| template.images()[image.0].origin.to_string())
        };
        let bar: Vec<_> = template
            .sidebar()
            .components
            .iter()
            .map(|c| {
                let faces = c.show.iter().flat_map(|show| &show.faces);
                (
                    c.id.as_str(),
                    c.action.clone(),
                    file(c.visual.image),
                    faces.map(|face| file(face.image)).collect::<Vec<_>>(),
                )
            })
            .collect();
        let control = |id, action, image: &str, on: Option<&str>| {
            let picture = |name: &str| Some(format!("images/bar-{name}.webp"));
            let on: Vec<_> = on.into_iter().map(picture).collect();
            (id, Some(Action::App(action)), picture(image), on)
        };
        assert_eq!(
            bar,
            [
                control("back", AppAction::Navigate(NavIntent::Back), "back", None),
                control("lock", AppAction::ToggleLock, "lock-off", Some("lock-on")),
                control(
                    "mouse",
                    AppAction::ToggleMouseGuard,
                    "mouse-off",
                    Some("mouse-on")
                ),
                control("quit", AppAction::Quit, "quit", None),
            ]
        );
        for button in &template.sidebar().components {
            let id = button.id.as_str();
            assert_eq!(
                button.visual.icon, None,
                "{id}: it would be over the picture"
            );
            assert!(button.visual.hide_label, "{id}");
            for face in button.show.iter().flat_map(|show| &show.faces) {
                assert_eq!(face.icon, None, "{id}: it would be over the picture");
            }
        }

        assert_eq!(BAR_NAMES.len(), UiLanguage::ALL.len());
        for (language, names) in BAR_NAMES {
            let spoken = template.in_language(Some(&LanguageTag::parse(language).unwrap()), None);
            let said: Vec<&str> = spoken
                .sidebar()
                .components
                .iter()
                .map(|c| c.visual.label.as_deref().unwrap_or_default())
                .collect();
            assert_eq!(said, names, "{language}");
        }
    }

    /// The key turns and the lever changes sides as soon as there is something to tell, however it
    /// was turned on, and `back` is the same one, dimmed, with nowhere to go back to.
    #[test]
    fn each_control_changes_with_its_switch() {
        let package = shipped_dir().read("desktop/").unwrap();
        let mut panel = Panel::new(
            &package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap();
        type Shown = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;
        let template = load_desktop();
        // Each button of the sidebar: its picture, by its file, and whether it can be pressed.
        let bar = |panel: &Shown| -> BTreeMap<String, (String, bool)> {
            let view = panel.render();
            let buttons = view.sidebar.iter().map(|button| {
                let image = button.image_id.as_deref().and_then(|id| id.split_once('i'));
                let file = image.map_or("no picture".to_string(), |(_, index)| {
                    let image = &template.images()[index.parse::<usize>().unwrap()];
                    image.origin.to_string()
                });
                (button.id.clone(), (file, button.enabled))
            });
            buttons.collect()
        };
        let seen = |name: &str, enabled| (format!("images/bar-{name}.webp"), enabled);
        let is = |lock: &str, mouse: &str, back, quit| -> BTreeMap<String, (String, bool)> {
            [
                ("back", seen("back", back)),
                ("lock", seen(lock, true)),
                ("mouse", seen(mouse, true)),
                ("quit", seen("quit", quit)),
            ]
            .map(|(id, seen)| (id.to_string(), seen))
            .into()
        };
        let tap = |panel: &mut Shown, id: &str| {
            let key = panel.render().view.key;
            panel
                .answer_press(id, &key, false, plinth_domain::Gesture::Tap)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
        };

        // The mouse is kept off to begin with, and on the first page there is nowhere to go back to.
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", false, true));
        tap(&mut panel, "mouse");
        assert_eq!(bar(&panel), is("lock-off", "mouse-off", false, true));
        tap(&mut panel, "lock");
        assert_eq!(bar(&panel), is("lock-on", "mouse-off", false, false));
        // From the settings.
        panel.set_keep_mouse_off(true);
        assert_eq!(bar(&panel), is("lock-on", "mouse-on", false, false));
        // Behind each picture, whose corners are round, there is the dark of the wall, on or off: the
        // theme has orange for what is on and red for `quit`. It has the shadow of the others too.
        let view = serde_json::to_value(panel.render()).unwrap();
        for button in view["sidebar"].as_array().unwrap() {
            let id = button["id"].as_str().unwrap();
            let state = if ["lock", "mouse"].contains(&id) {
                "toggled"
            } else {
                "rest"
            };
            let own =
                |token: &str| button["style"][format!("--plinth-color-button-{token}")].clone();
            assert_eq!(own(&format!("background-{state}")), "#24160c", "{id}");
            assert_eq!(own("border"), "#0b0603", "{id}");
            if id == "quit" {
                assert_eq!(own("shadow"), "#000000b3");
            }
        }
        tap(&mut panel, "lock");
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", false, true));

        let folder = "windows".to_string();
        panel
            .navigate(&crate::panel::NavIntentDto::OpenFolder { folder })
            .unwrap();
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", true, true));
        tap(&mut panel, "back");
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", false, true));
    }

    /// Each folder of `desktop/` holds, on its one page `main`, the buttons
    /// of the page it replaces, sending what they sent, with their labels
    /// and their icons; it stays open after a press. They are no longer where
    /// they were: the first eight are a row at the bottom, and the rest, two at
    /// the right of the top. One name is shorter, for it to fit: the one of
    /// `task_manager` in Spanish.
    #[test]
    fn the_desktop_folders_keep_their_buttons() {
        let template = load_desktop();
        let b = desktop_button;
        let keys = |raw: &str| format!("keys: \"{raw}\"");
        let launch = |name: &str| format!("action: \"app.launch:{name}\"");
        let launcher =
            |id: &str, cell, name: &str, labels, icon| b(id, cell, &launch(name), labels, icon);
        let key = |id: &str, cell, raw: &str, labels, icon| b(id, cell, &keys(raw), labels, icon);
        let expected: [(&str, (&str, &str), Vec<DesktopButton>); 5] = [
            (
                "apps",
                ("Apps", "Aplicaciones"),
                vec![
                    launcher(
                        "launch_browser",
                        (2, 0, 1, 1),
                        "browser",
                        ("Browser", "Navegador"),
                        "globe",
                    ),
                    launcher(
                        "launch_explorer",
                        (2, 1, 1, 1),
                        "explorer",
                        ("Explorer", "Explorador"),
                        "folder",
                    ),
                    launcher(
                        "launch_calculator",
                        (2, 2, 1, 1),
                        "calculator",
                        ("Calculator", "Calculadora"),
                        "calculator",
                    ),
                    launcher(
                        "launch_onepassword",
                        (2, 3, 1, 1),
                        "onepassword",
                        ("1Password", "1Password"),
                        "key-round",
                    ),
                    launcher(
                        "launch_gemini",
                        (2, 4, 1, 1),
                        "gemini",
                        ("Gemini", "Gemini"),
                        "sparkles",
                    ),
                    launcher(
                        "launch_slack",
                        (2, 5, 1, 1),
                        "slack",
                        ("Slack", "Slack"),
                        "message-square",
                    ),
                    launcher(
                        "launch_telegram",
                        (2, 6, 1, 1),
                        "telegram",
                        ("Telegram", "Telegram"),
                        "send",
                    ),
                    launcher(
                        "launch_whatsapp",
                        (2, 7, 1, 1),
                        "whatsapp",
                        ("WhatsApp", "WhatsApp"),
                        "phone",
                    ),
                    launcher(
                        "launch_discord",
                        (0, 6, 1, 1),
                        "discord",
                        ("Discord", "Discord"),
                        "message-circle",
                    ),
                    launcher(
                        "launch_spotify",
                        (0, 7, 1, 1),
                        "spotify",
                        ("Spotify", "Spotify"),
                        "headphones",
                    ),
                ],
            ),
            (
                "games",
                ("Games", "Juegos"),
                vec![
                    launcher(
                        "launch_steam",
                        (2, 1, 1, 2),
                        "steam",
                        ("Steam", "Steam"),
                        "gamepad-2",
                    ),
                    launcher(
                        "launch_battlenet",
                        (2, 3, 1, 2),
                        "battlenet",
                        ("Battle.net", "Battle.net"),
                        "swords",
                    ),
                    launcher(
                        "launch_razer",
                        (2, 5, 1, 2),
                        "razer",
                        ("Razer", "Razer"),
                        "mouse",
                    ),
                ],
            ),
            (
                "browser",
                ("Browser", "Navegador"),
                vec![
                    key(
                        "new_tab",
                        (2, 0, 1, 1),
                        "ctrl+t",
                        ("New tab", "Nueva pestaña"),
                        "plus",
                    ),
                    key(
                        "close_tab",
                        (2, 1, 1, 1),
                        "ctrl+w",
                        ("Close tab", "Cerrar pestaña"),
                        "x",
                    ),
                    key(
                        "reopen_tab",
                        (2, 2, 1, 1),
                        "ctrl+shift+t",
                        ("Reopen tab", "Reabrir pestaña"),
                        "rotate-ccw",
                    ),
                    key(
                        "previous_tab",
                        (2, 3, 1, 1),
                        "ctrl+shift+tab",
                        ("Previous tab", "Pestaña anterior"),
                        "arrow-left-to-line",
                    ),
                    key(
                        "next_tab",
                        (2, 4, 1, 1),
                        "ctrl+tab",
                        ("Next tab", "Pestaña siguiente"),
                        "arrow-right-to-line",
                    ),
                    key(
                        "reload",
                        (2, 5, 1, 1),
                        "f5",
                        ("Reload", "Recargar"),
                        "refresh-cw",
                    ),
                    b(
                        "full_screen",
                        (2, 7, 1, 1),
                        r#"keys: "f11", show: { source: self.toggle, states: [{ value: on, label: "Exit full screen", languages: { es: { label: "Pantalla normal" } } }] }"#,
                        ("Full screen", "Pantalla completa"),
                        "maximize",
                    ),
                    key(
                        "address_bar",
                        (2, 6, 1, 1),
                        "ctrl+l",
                        ("Address bar", "Dirección web"),
                        "link",
                    ),
                    key(
                        "history",
                        (0, 6, 1, 1),
                        "ctrl+h",
                        ("History", "Historial"),
                        "clock",
                    ),
                    key(
                        "downloads",
                        (0, 7, 1, 1),
                        "ctrl+j",
                        ("Downloads", "Descargas"),
                        "download",
                    ),
                ],
            ),
            (
                "windows",
                ("Windows", "Escritorio"),
                vec![
                    key("copy", (2, 0, 1, 1), "ctrl+c", ("Copy", "Copiar"), "copy"),
                    key("cut", (2, 1, 1, 1), "ctrl+x", ("Cut", "Cortar"), "scissors"),
                    key(
                        "paste",
                        (2, 2, 1, 1),
                        "ctrl+v",
                        ("Paste", "Pegar"),
                        "clipboard-paste",
                    ),
                    key(
                        "undo",
                        (2, 3, 1, 1),
                        "ctrl+z",
                        ("Undo", "Deshacer"),
                        "undo-2",
                    ),
                    key(
                        "redo",
                        (2, 4, 1, 1),
                        "ctrl+y",
                        ("Redo", "Rehacer"),
                        "redo-2",
                    ),
                    key(
                        "select_all",
                        (2, 5, 1, 1),
                        "ctrl+a",
                        ("Select all", "Seleccionar todo"),
                        "square-dashed",
                    ),
                    key("find", (2, 6, 1, 1), "ctrl+f", ("Find", "Buscar"), "search"),
                    key(
                        "task_manager",
                        (0, 6, 1, 1),
                        "ctrl+shift+esc",
                        ("Task Manager", "Admin. de tareas"),
                        "activity",
                    ),
                    key(
                        "show_desktop",
                        (0, 7, 1, 1),
                        "win+d",
                        ("Show desktop", "Mostrar escritorio"),
                        "monitor",
                    ),
                    key(
                        "screenshot",
                        (2, 7, 1, 1),
                        "win+shift+s",
                        ("Screenshot", "Recorte"),
                        "crop",
                    ),
                ],
            ),
            (
                "media",
                ("Media", "Multimedia"),
                vec![
                    key(
                        "prev_track",
                        (2, 0, 1, 2),
                        "prevtrack",
                        ("Previous", "Anterior"),
                        "skip-back",
                    ),
                    key(
                        "play_pause",
                        (2, 2, 1, 2),
                        "playpause",
                        ("Play/Pause", "Reproducir / Pausa"),
                        "play",
                    ),
                    key(
                        "next_track",
                        (2, 4, 1, 2),
                        "nexttrack",
                        ("Next", "Siguiente"),
                        "skip-forward",
                    ),
                    key(
                        "stop_media",
                        (2, 6, 1, 1),
                        "stop",
                        ("Stop", "Detener"),
                        "square",
                    ),
                    key(
                        "mute",
                        (2, 7, 1, 1),
                        "mute",
                        ("Mute", "Silenciar"),
                        "volume-x",
                    ),
                ],
            ),
        ];
        let folders: Vec<&str> = template
            .folders()
            .iter()
            .map(|folder| folder.id().as_str())
            .collect();
        assert_eq!(folders, DESKTOP_FOLDERS);
        let mut plastics = 0;
        for (folder, (id, (name, spanish_name), buttons)) in template.folders().iter().zip(expected)
        {
            assert_eq!(folder.id().as_str(), id);
            assert_eq!(folder.name().map(DisplayName::as_str), Some(name), "{id}");
            assert_eq!(
                folder.names().get(&spanish()).map(DisplayName::as_str),
                Some(spanish_name),
                "{id}"
            );
            assert_eq!(folder.after_press(), AfterPress::Stay, "{id}");
            let pages: Vec<(&str, Option<&DisplayName>)> = folder
                .pages()
                .iter()
                .map(|page| (page.id().as_str(), page.name()))
                .collect();
            assert_eq!(pages, [("main", None)], "{id}");
            assert_eq!(
                desktop_buttons(&template, folder.pages()[0].components()),
                by_id(buttons),
                "{id}"
            );
            // Its plastic: orange for the first one, or the one that plays, brown for those that
            // are apart from the rest, and bone for these.
            for (button, image) in images_of(&template, folder.pages()[0].components()) {
                let plastic = match button {
                    "new_tab" | "copy" | "launch_browser" | "play_pause" => "orange",
                    "history" | "downloads" | "task_manager" | "show_desktop"
                    | "launch_discord" | "launch_spotify" | "full_screen" | "screenshot"
                    | "mute" => "umber",
                    _ => "bone",
                };
                let name = image
                    .trim_start_matches("images/")
                    .trim_end_matches(".webp");
                assert_eq!(name.split('-').next(), Some(plastic), "{button}: {image}");
                plastics += 1;
            }
        }
        assert_eq!(plastics, 38, "a key with no picture");
    }

    #[test]
    fn the_v_rising_template_fits_every_key_size() {
        let package = match shipped_dir().read("v-rising/") {
            Ok(package) => package,
            Err(error) => panic!("`v-rising/` must be a bundled template: {}", error),
        };
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`v-rising/` must load: {}", error),
        };
        let pages: Vec<&str> = template
            .pages()
            .iter()
            .map(|page| page.id().as_str())
            .collect();
        assert_eq!(pages, ["menus", "emotes"]);
        // The powers go home after a press; inventory and build stay open,
        // which is not the default.
        let folders: Vec<(&str, AfterPress)> = template
            .folders()
            .iter()
            .map(|folder| (folder.id().as_str(), folder.after_press()))
            .collect();
        assert_eq!(
            folders,
            [
                ("powers", AfterPress::Home),
                ("inventory", AfterPress::Stay),
                ("build", AfterPress::Stay)
            ]
        );
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            if let Err(error) = template.check_fit_keys(PANEL_SIZE, key.px()) {
                panic!("`v-rising/` must fit the window with {key:?} keys: {error}");
            }
        }
    }

    #[test]
    fn the_v_rising_powers_keep_the_forms_above_the_rest() {
        let package = shipped_dir().read("v-rising/").unwrap();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = source.load_package(&package).unwrap();
        let folder = template
            .folders()
            .iter()
            .find(|folder| folder.id().as_str() == "powers")
            .expect("`v-rising/` has a `powers` folder");
        let row = |row: u16| -> Vec<&str> {
            let mut buttons: Vec<_> = folder.pages()[0]
                .components()
                .iter()
                .filter(|c| c.position.row == row)
                .collect();
            buttons.sort_by_key(|c| c.position.col);
            buttons.iter().map(|c| c.id.as_str()).collect()
        };
        assert_eq!(row(0), ["wolf", "bear", "rat"]);
        assert_eq!(row(1), ["domination", "blood_heal", "offer_vein"]);
        // Blood heal is on the first page too.
        assert!(template.pages()[0]
            .components()
            .iter()
            .any(|c| c.id.as_str() == "blood_heal_main"));
    }

    /// V Rising's autorun holds W on the first page until the button is used
    /// again, and goes off by itself when W is let go on the keyboard.
    #[test]
    fn the_v_rising_autorun_holds_w() {
        let package = shipped_dir().read("v-rising/").unwrap();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let template = source.load_package(&package).unwrap();
        let autorun = template.pages()[0]
            .components()
            .iter()
            .find(|c| c.id.as_str() == "autorun")
            .expect("`v-rising/` has an autorun on its first page");
        let w = plinth_domain::KeyChord::single(plinth_domain::ScanCode(17));
        assert_eq!(
            autorun.action,
            Some(Action::Hold(plinth_domain::KeyMacro::new(vec![w]).unwrap()))
        );
        assert!(autorun.stops_on_key());
    }

    /// Each button of `v-rising/` and the icon it names, the one its PNG
    /// `icons/<x>.png` was drawn from: `game:<folder>/<name>` or
    /// `lucide:<name>`.
    const V_RISING_ICONS: [(&str, &str); 41] = [
        ("character", "game:delapouite/character"),
        ("map", "game:lorc/treasure-map"),
        ("build_menu", "game:lorc/anvil"),
        ("spellbook", "game:delapouite/spell-book"),
        ("v_blood", "game:skoll/blood"),
        ("clan", "game:lorc/minions"),
        ("autorun", "game:lorc/sprint"),
        ("chat", "game:delapouite/chat-bubble"),
        ("console", "game:lorc/scroll-unfurled"),
        ("close_menu", "game:delapouite/exit-door"),
        ("open_inventory", "game:delapouite/backpack"),
        ("open_build", "game:lorc/anvil"),
        ("open_powers", "game:delapouite/vampire-cape"),
        ("blood_heal_main", "game:lorc/heart-drop"),
        ("emote_1", "game:delapouite/vampire-dracula"),
        ("emote_2", "game:delapouite/vampire-dracula"),
        ("emote_3", "game:delapouite/vampire-dracula"),
        ("emote_4", "game:delapouite/vampire-dracula"),
        ("emote_5", "game:delapouite/vampire-dracula"),
        ("emote_6", "game:delapouite/vampire-dracula"),
        ("emote_7", "game:delapouite/vampire-dracula"),
        ("emote_8", "game:delapouite/vampire-dracula"),
        ("wolf", "game:lorc/wolf-head"),
        ("bear", "game:delapouite/bear-head"),
        ("rat", "game:delapouite/rat"),
        ("domination", "game:lorc/brain"),
        ("blood_heal", "game:lorc/heart-drop"),
        ("offer_vein", "game:lorc/bleeding-wound"),
        ("take_all", "game:delapouite/chest"),
        ("transfer_all", "game:lorc/knapsack"),
        ("sort", "game:delapouite/stack"),
        ("drop", "game:skoll/drop-weapon"),
        ("rotate_left", "game:delapouite/anticlockwise-rotation"),
        ("rotate_right", "game:delapouite/clockwise-rotation"),
        ("repair", "game:lorc/hammer-nails"),
        ("dismantle", "game:delapouite/hammer-break"),
        ("exit_build", "game:delapouite/exit-door"),
        ("lock", "lucide:lock"),
        ("mouse", "lucide:mouse-pointer-ban"),
        ("back", "lucide:undo-2"),
        ("home", "game:lorc/castle"),
    ];

    #[test]
    fn each_v_rising_button_names_the_icon_it_had() {
        let template = load_bundled("v-rising/");
        let mut components: Vec<&plinth_domain::Component> = template
            .pages()
            .iter()
            .chain(template.folders().iter().flat_map(|folder| folder.pages()))
            .flat_map(|page| page.components())
            .collect();
        components.extend(&template.sidebar().components);
        // Every button has an icon, except `quit`, which the format does not allow.
        for component in &components {
            assert_eq!(
                component.visual.icon.is_some(),
                component.id.as_str() != "quit",
                "`{}`",
                component.id.as_str()
            );
        }
        let icons: Vec<(&str, String)> = components
            .iter()
            .filter_map(|c| {
                c.visual
                    .icon
                    .map(|icon| (c.id.as_str(), template.images()[icon.0].origin.to_string()))
            })
            .collect();
        let expected: Vec<(&str, String)> = V_RISING_ICONS
            .iter()
            .map(|(id, icon)| (*id, icon.to_string()))
            .collect();
        assert_eq!(icons, expected);
        // Each icon is one Plinth brings, once, and the folder has no files of icons.
        for image in template.images() {
            assert!(
                matches!(&image.origin, ImageOrigin::Library(_)),
                "{}",
                image.origin
            );
        }
        assert_eq!(template.images().len(), 31, "one image per icon");
        assert!(
            !shipped_dir_path("v-rising").join("icons").exists(),
            "`v-rising/` keeps no icon files"
        );
    }

    // --- `features.yaml`: one page for each thing a button can do ---

    /// The button `id` at (`row`, `col`) that does what `what` says in a
    /// template (`keys: "a"`, `hold: "shift"`, a `show`, …), with its label
    /// and its Spanish label, read by the strict reader.
    fn features_button(
        id: &str,
        (row, col): (u16, u16),
        what: &str,
        (label, spanish_label): (&str, &str),
    ) -> plinth_domain::Component {
        // A text that is the same in both is written once.
        let languages = if label == spanish_label {
            String::new()
        } else {
            format!(", languages: {{ es: {{ label: \"{spanish_label}\" }} }}")
        };
        let yaml = format!(
            r#"
schema_version: "1"
metadata: {{ game: "Windows", version: "test", author: "plinth" }}
pages:
  - id: main
    components:
      - {{ id: {id}, position: {{ row: {row}, col: {col} }}, {what}, label: "{label}"{languages} }}
sidebar:
  default_side: right
  components:
    - {{ id: test_lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"#
        );
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        match source.load_str(&yaml) {
            Ok(template) => template.pages()[0].components()[0].clone(),
            Err(error) => panic!("`{what}` must load: {}", error),
        }
    }

    /// A button of `features.yaml` that opens the folder `folder`.
    fn features_opens(
        id: &str,
        cell: (u16, u16),
        folder: &str,
        labels: (&str, &str),
    ) -> plinth_domain::Component {
        let mut button = features_button(id, cell, "keys: \"a\"", labels);
        button.action = Some(Action::App(AppAction::Navigate(NavIntent::OpenFolder(
            FolderId::new(folder).unwrap(),
        ))));
        button
    }

    /// A button of the page `icons` of `features.yaml`: [`features_button`]
    /// with an `icon` in `what`, which is the image `image` of the whole
    /// template rather than the only one of its own.
    fn features_icon(
        id: &str,
        cell: (u16, u16),
        what: &str,
        labels: (&str, &str),
        image: usize,
    ) -> plinth_domain::Component {
        let mut button = features_button(id, cell, what, labels);
        assert_eq!(button.visual.icon, Some(plinth_domain::ImageRef(0)), "{id}");
        button.visual.icon = Some(plinth_domain::ImageRef(image));
        button
    }

    /// `features.yaml` shows each thing a button can do on a page of its
    /// own, named in English and in Spanish, with two folders that close or
    /// stay after a key, and `back`, `lock` and `quit` in the sidebar.
    #[test]
    fn the_features_template_shows_every_function() {
        let template = load_bundled("features.yaml");
        if let Err(error) = template.check_fit_keys(PANEL_SIZE, KeySize::Small.px()) {
            panic!("`features.yaml` must fit the window with Small keys: {error}");
        }
        // Its only images are the icons Plinth brings: those the page `icons`
        // names, one of Lucide and two of game-icons.net, and the sidebar's.
        let images: Vec<String> = template
            .images()
            .iter()
            .map(|image| {
                assert!(matches!(image.origin, ImageOrigin::Library(_)));
                image.origin.to_string()
            })
            .collect();
        assert_eq!(
            images,
            [
                "lucide:clock",
                "game:lorc/processor",
                "game:lorc/ram",
                "lucide:arrow-left",
                "lucide:lock",
                "lucide:mouse-pointer-ban"
            ]
        );
        assert_eq!(template.metadata().game, "Windows");
        assert_eq!(template.metadata().version, "features");
        let names = |page: &plinth_domain::Page| {
            (
                page.id().as_str().to_string(),
                page.name().map(|name| name.as_str().to_string()),
                page.names()
                    .get(&spanish())
                    .map(|name| name.as_str().to_string()),
            )
        };
        let named = |id: &str, name: &str, spanish_name: &str| {
            (
                id.to_string(),
                Some(name.to_string()),
                Some(spanish_name.to_string()),
            )
        };
        assert_eq!(
            template.pages().iter().map(names).collect::<Vec<_>>(),
            [
                named("keys", "Keys", "Teclas"),
                named("steps", "Steps", "Pasos"),
                named("running", "Hold and repeat", "Mantener y repetir"),
                named("gestures", "Gestures", "Gestos"),
                named("widgets", "Readings", "Lecturas"),
                named("meters", "Meters", "Medidores"),
                named("folders", "Folders", "Carpetas"),
                named("launchers", "Launchers", "Lanzadores"),
                named("icons", "Icons", "Iconos"),
            ]
        );
        let buttons_of = |components: &[plinth_domain::Component]| -> Vec<_> {
            components.iter().map(without_other_languages).collect()
        };
        let b = features_button;
        let expected: [Vec<plinth_domain::Component>; 8] = [
            vec![
                b("one_key", (0, 0), "keys: \"a\"", ("One key", "Una tecla")),
                b(
                    "chord",
                    (0, 1),
                    "keys: \"shift+a\"",
                    ("Chord", "Combinación"),
                ),
                b(
                    "word",
                    (0, 2),
                    r#"keys: ["h", "o", "l", "a"]"#,
                    ("Word", "Palabra"),
                ),
                b(
                    "arrows",
                    (0, 3),
                    r#"keys: ["left", "left"]"#,
                    ("Left twice", "Dos veces a la izq."),
                ),
                b(
                    "explorer",
                    (0, 4),
                    "keys: \"win+e\"",
                    ("Explorer", "Explorador"),
                ),
            ],
            vec![
                b(
                    "slow_word",
                    (0, 0),
                    r#"steps: [{ keys: "h" }, { wait_ms: 300 }, { keys: "o" }, { wait_ms: 300 }, { keys: "l" }, { wait_ms: 300 }, { keys: "a" }]"#,
                    ("Slow word", "Palabra lenta"),
                ),
                b(
                    "held_key",
                    (0, 1),
                    r#"steps: [{ keys: "a", hold_ms: 800 }]"#,
                    ("Held key", "Tecla mantenida"),
                ),
            ],
            vec![
                b(
                    "shift_held",
                    (0, 0),
                    "hold: \"shift\"",
                    ("Hold Shift", "Mantener Mayús"),
                ),
                b(
                    "dot_loop",
                    (0, 1),
                    r#"loop: { keys: ".", every_ms: 500 }"#,
                    ("Dot loop", "Bucle de puntos"),
                ),
                b(
                    "erase",
                    (0, 2),
                    r#"repeat: { keys: "backspace", every_ms: 100 }"#,
                    ("Erase", "Borrar"),
                ),
            ],
            vec![b(
                "abc",
                (0, 0),
                r#"keys: "a", long_press: { keys: "b" }, double_tap: { keys: "c" }"#,
                ("Tap, hold, twice", "Toque, mantener, doble"),
            )],
            vec![
                b(
                    "clock_seconds",
                    (0, 0),
                    r#"show: { source: clock, params: { format: "HH:mm:ss" } }"#,
                    ("{value}", "{value}"),
                ),
                b(
                    "date",
                    (0, 1),
                    r#"show: { source: clock, params: { format: "dd/MM/yyyy" }, every_ms: 60000 }"#,
                    ("{value}", "{value}"),
                ),
                b(
                    "cpu",
                    (0, 2),
                    r##"show: { source: system.cpu, states: [{ when: { above: 80 }, style: { color.button.background.rest: "#7a1f1f" } }] }"##,
                    ("CPU {value}%", "CPU {value}%"),
                ),
                b(
                    "memory_gb",
                    (0, 3),
                    "show: { source: system.memory, params: { unit: gb } }",
                    ("{value} GB", "{value} GB"),
                ),
                b(
                    "caps",
                    (0, 4),
                    r#"keys: "capslock", show: { source: self.toggle, states: [{ value: on, label: "Caps on", languages: { es: { label: "Mayús activadas" } } }] }"#,
                    ("Caps off", "Mayús desactivadas"),
                ),
            ],
            vec![
                features_opens("open_once", (0, 0), "once", ("Once", "Una vez")),
                features_opens("open_stay", (0, 1), "stay", ("Stay", "Se queda")),
            ],
            vec![
                b(
                    "calculator",
                    (0, 0),
                    "action: \"app.launch:calculator\"",
                    ("Calculator", "Calculadora"),
                ),
                b(
                    "files",
                    (0, 1),
                    "action: \"app.launch:explorer\"",
                    ("Files", "Archivos"),
                ),
            ],
            // Readings, which send no key, with an icon of each collection;
            // the memory's text, and so its icon, in blue.
            vec![
                features_icon(
                    "lucide_clock",
                    (0, 0),
                    r#"icon: "lucide:clock", show: { source: clock }"#,
                    ("{value}", "{value}"),
                    0,
                ),
                features_icon(
                    "game_cpu",
                    (0, 1),
                    r#"icon: "game:lorc/processor", show: { source: system.cpu }"#,
                    ("CPU {value}%", "CPU {value}%"),
                    1,
                ),
                features_icon(
                    "game_memory",
                    (0, 2),
                    r##"icon: "game:lorc/ram", style: { color.button.text.rest: "#8ecbff" }, show: { source: system.memory }"##,
                    ("RAM {value}%", "RAM {value}%"),
                    2,
                ),
            ],
        ];
        // That of the meters is looked at with what it shows, in `tests/night_shift.rs`.
        let pages: Vec<Vec<_>> = template
            .pages()
            .iter()
            .filter(|page| page.id().as_str() != "meters")
            .map(|page| buttons_of(page.components()))
            .collect();
        assert_eq!(pages, expected);
        // Every page, the root's and each folder's, is two rows of five,
        // however few its buttons.
        let folder_pages = template.folders().iter().flat_map(|f| f.pages());
        for page in template.pages().iter().chain(folder_pages) {
            assert_eq!(
                page.grid_size(),
                GridSize { rows: 2, cols: 5 },
                "{}",
                page.id().as_str()
            );
        }

        // The folders: `once` closes after a key, `stay` stays open; each
        // has one page, `main`, with `x` and `y`.
        let folders: Vec<_> = template
            .folders()
            .iter()
            .map(|folder| {
                let pages: Vec<_> = folder
                    .pages()
                    .iter()
                    .map(|page| {
                        (
                            page.id().as_str().to_string(),
                            buttons_of(page.components()),
                        )
                    })
                    .collect();
                (
                    folder.id().as_str().to_string(),
                    folder.name().map(|name| name.as_str().to_string()),
                    folder
                        .names()
                        .get(&spanish())
                        .map(|name| name.as_str().to_string()),
                    folder.after_press(),
                    pages,
                )
            })
            .collect();
        let folder = |id: &str, names: (&str, &str), after_press, keys: [(&str, &str); 2]| {
            let buttons = keys
                .iter()
                .enumerate()
                .map(|(col, (button, key))| {
                    b(
                        button,
                        (0, col as u16),
                        &format!("keys: \"{key}\""),
                        (&format!("Send {key}"), &format!("Enviar {key}")),
                    )
                })
                .collect();
            (
                id.to_string(),
                Some(names.0.to_string()),
                Some(names.1.to_string()),
                after_press,
                vec![("main".to_string(), buttons)],
            )
        };
        assert_eq!(
            folders,
            [
                folder(
                    "once",
                    ("Once", "Una vez"),
                    AfterPress::Close,
                    [("once_x", "x"), ("once_y", "y")]
                ),
                folder(
                    "stay",
                    ("Stay", "Se queda"),
                    AfterPress::Stay,
                    [("stay_x", "x"), ("stay_y", "y")]
                ),
            ]
        );

        // The sidebar: the way back from the folders, the lock and the mouse
        // guard, each only its icon, and quit.
        assert_eq!(
            template.sidebar().default_side,
            plinth_domain::SidebarSide::Right
        );
        assert_eq!(
            buttons_of(&template.sidebar().components),
            [
                features_icon(
                    "back",
                    (0, 0),
                    r#"action: "app.back", icon: "lucide:arrow-left", hide_label: true"#,
                    ("Back", "Atrás"),
                    3,
                ),
                features_icon(
                    "lock",
                    (1, 0),
                    r#"action: "app.toggle_lock", icon: "lucide:lock", hide_label: true"#,
                    ("Lock", "Bloquear"),
                    4,
                ),
                features_icon(
                    "mouse",
                    (2, 0),
                    r#"action: "app.toggle_mouse_guard", icon: "lucide:mouse-pointer-ban", hide_label: true"#,
                    ("Mouse", "Ratón"),
                    5,
                ),
                b("quit", (3, 0), "action: \"app.quit\"", ("Quit", "Salir")),
            ]
        );
    }

    /// The page `widgets` of `features.yaml`, read on 2026-12-10 at 13:05:09
    /// with the CPU at 90 % and 24 GiB in use of 32 GiB, shows the time with
    /// its seconds, the date, the CPU in red and the GB in use.
    #[test]
    fn the_features_readings_show_what_they_read() {
        use plinth_application::testing::FakeReadings;
        use plinth_application::{query_render_state, read_sources};
        use plinth_domain::{LocalTime, MemoryUse, PageId, RuntimeState, SidebarSide};
        const GIB: u64 = 1024 * 1024 * 1024;

        let template = load_bundled("features.yaml");
        let widgets = PageId::declared("widgets").unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, widgets.clone());
        let readings = FakeReadings::at(LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour: 13,
            minute: 5,
            second: 9,
        });
        readings.set_cpu_load(Ok(Some(90)));
        readings.set_memory(Some(MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 8 * GIB,
        }));
        let page = template
            .pages()
            .iter()
            .find(|page| *page.id() == widgets)
            .expect("no page `widgets`");
        let due: Vec<ComponentId> = page
            .components()
            .iter()
            .filter(|c| c.show.is_some())
            .map(|c| c.id.clone())
            .collect();
        read_sources(&due, &template, &mut state, &readings);
        let shown: BTreeMap<String, (String, Vec<(String, String)>)> =
            query_render_state(&template, &state, 1, false)
                .view
                .page
                .components
                .into_iter()
                .map(|c| {
                    let style = c
                        .style
                        .into_iter()
                        .map(|var| (var.name, var.value))
                        .collect();
                    (c.id, (c.label.unwrap_or_default(), style))
                })
                .collect();
        let label = |id: &str| shown.get(id).map(|(label, _)| label.as_str());
        let style = |id: &str| shown.get(id).map(|(_, style)| style.clone());
        assert_eq!(label("clock_seconds"), Some("13:05:09"));
        assert_eq!(label("date"), Some("10/12/2026"));
        assert_eq!(label("cpu"), Some("CPU 90%"));
        assert_eq!(
            style("cpu"),
            Some(vec![(
                "--plinth-color-button-background-rest".to_string(),
                "#7a1f1f".to_string()
            )])
        );
        assert_eq!(label("memory_gb"), Some("24.0 GB"));
        // The key of two states is never read: it starts off.
        assert_eq!(label("caps"), Some("Caps off"));
        assert_eq!(style("clock_seconds"), Some(vec![]));
    }

    /// The bundled template `name` with its icons.
    fn load_bundled(name: &str) -> Template {
        let package = shipped_dir().read(name).unwrap();
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`{name}` must load: {}", error),
        }
    }

    fn spanish() -> LanguageTag {
        LanguageTag::parse("es").unwrap()
    }

    /// `component` with its texts in English and in Spanish alone: what these
    /// tests write by hand. That none lacks a language is looked at in
    /// `packaging.rs`.
    fn without_other_languages(component: &plinth_domain::Component) -> plinth_domain::Component {
        let mut component = component.clone();
        component.languages.retain(|tag, _| *tag == spanish());
        if let Some(show) = &mut component.show {
            for face in &mut show.faces {
                face.languages.retain(|tag, _| *tag == spanish());
            }
        }
        component
    }

    /// What each button of a template says and does, and nothing of how it is drawn: by the folder
    /// it is in, `root` or `sidebar`, and its id, each thing it has by its name. A folder is there
    /// too, under [`THE_FOLDER`].
    type Said = BTreeMap<(String, String), BTreeMap<String, String>>;

    /// The id of what [`Said`] keeps of a folder itself.
    const THE_FOLDER: &str = "(the folder)";

    /// What the buttons of `template` say and do: their texts in every language, the second line too,
    /// what a tap does, their icon, where their reading comes from and when it changes them, whether
    /// their widget says its number, and the `after_press` of their folder. Not their cell, their
    /// image, their colours, `hide_label` nor their long press, which each drawing has as it likes.
    fn said_by(template: &Template) -> Said {
        let mut said = Said::new();
        for folder in template.folders() {
            let mut has = BTreeMap::new();
            has.insert(
                "after_press".to_string(),
                format!("{:?}", folder.after_press()),
            );
            if let Some(name) = folder.name() {
                has.insert("name".to_string(), name.as_str().to_string());
            }
            for (language, name) in folder.names() {
                has.insert(format!("name in {language}"), name.as_str().to_string());
            }
            said.insert((folder.id().to_string(), THE_FOLDER.to_string()), has);
        }
        let root = template
            .pages()
            .iter()
            .map(|page| ("root", page.components()));
        let folders = template.folders().iter().flat_map(|folder| {
            let pages = folder.pages().iter();
            pages.map(|page| (folder.id().as_str(), page.components()))
        });
        let sidebar = std::iter::once(("sidebar", &template.sidebar().components[..]));
        for (place, components) in root.chain(folders).chain(sidebar) {
            for button in components {
                let key = (place.to_string(), button.id.as_str().to_string());
                said.insert(key, said_by_button(template, button));
            }
        }
        said
    }

    /// What `button` of `template` says and does, as [`said_by`] tells it.
    fn said_by_button(
        template: &Template,
        button: &plinth_domain::Component,
    ) -> BTreeMap<String, String> {
        let icon = |image: plinth_domain::ImageRef| template.images()[image.0].origin.to_string();
        let does = |action: &Action| format!("{action:?}");
        let mut has: Vec<(String, Option<String>)> = vec![
            ("label".into(), button.visual.label.clone()),
            ("sublabel".into(), button.visual.sublabel.clone()),
            ("icon".into(), button.visual.icon.map(icon)),
            ("tap".into(), button.action.as_ref().map(does)),
            ("double tap".into(), button.double_tap.as_ref().map(does)),
            (
                "disabled_when_locked".into(),
                button.disabled_when_locked.map(|on| on.to_string()),
            ),
            (
                "block_other_presses".into(),
                button.block_other_presses.map(|on| on.to_string()),
            ),
            (
                "stop_on_key".into(),
                button.stop_on_key.map(|on| on.to_string()),
            ),
        ];
        for (language, entry) in &button.languages {
            has.push((format!("label in {language}"), entry.label.clone()));
            has.push((format!("sublabel in {language}"), entry.sublabel.clone()));
            has.push((
                format!("tap in {language}"),
                entry.action.as_ref().map(does),
            ));
            has.push((
                format!("double tap in {language}"),
                entry.double_tap.as_ref().map(does),
            ));
        }
        // Which drawing it has, its `look`, is of each template.
        if let Some(widget) = &button.widget {
            has.push(("widget".into(), Some(widget.name.as_str().to_string())));
            has.push((
                "widget, without its number".into(),
                widget.hide_value.then(|| "true".to_string()),
            ));
            for (param, value) in &widget.params {
                has.push((
                    format!("widget: {}", param.as_str()),
                    Some(format!("{value:?}")),
                ));
            }
        }
        if let Some(show) = &button.show {
            has.push(("source".into(), Some(format!("{:?}", show.source))));
            has.push(("every_ms".into(), show.every_ms.map(|ms| ms.to_string())));
            for (index, face) in show.faces.iter().enumerate() {
                let state = format!("state {}", index + 1);
                has.push((
                    format!("{state}: limit"),
                    Some(format!("{:?}", face.condition)),
                ));
                has.push((format!("{state}: label"), face.label.clone()));
                has.push((format!("{state}: sublabel"), face.sublabel.clone()));
                has.push((format!("{state}: icon"), face.icon.map(icon)));
                has.push((format!("{state}: tap"), face.tap.as_ref().map(does)));
                for (language, entry) in &face.languages {
                    has.push((format!("{state}: label in {language}"), entry.label.clone()));
                    has.push((
                        format!("{state}: sublabel in {language}"),
                        entry.sublabel.clone(),
                    ));
                }
            }
        }
        has.into_iter()
            .filter_map(|(what, value)| Some((what, value?)))
            .collect()
    }

    /// Whether `a` and `b` say the same; the error names each button that does not and what
    /// differs in it.
    fn same_said(a: &Said, b: &Said) -> Result<(), String> {
        let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
        let mut differ = Vec::new();
        for key in keys {
            let name = format!("`{}` of `{}`", key.1, key.0);
            let (one, other) = match (a.get(key), b.get(key)) {
                (Some(one), Some(other)) => (one, other),
                (Some(_), None) => {
                    differ.push(format!("{name}: only in the first"));
                    continue;
                }
                _ => {
                    differ.push(format!("{name}: only in the second"));
                    continue;
                }
            };
            let things: std::collections::BTreeSet<_> = one.keys().chain(other.keys()).collect();
            for what in things {
                let (one, other) = (one.get(what), other.get(what));
                if one != other {
                    differ.push(format!("{name}: {what}: {one:?} and {other:?}"));
                }
            }
        }
        if differ.is_empty() {
            Ok(())
        } else {
            Err(differ.join("\n"))
        }
    }

    /// Whether the templates `a` and `b` have the same buttons in the same folders, however each
    /// draws them: what [`said_by`] tells of both. The error names the button and what differs.
    fn same_buttons(a: &Template, b: &Template) -> Result<(), String> {
        same_said(&said_by(a), &said_by(b))
    }

    /// Changes in `said` what the button `id` of `place` has as `what`, which has to be `from`, to
    /// `to`: a difference between two templates that is meant.
    fn except(
        said: &mut Said,
        (place, id): (&str, &str),
        what: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) {
        let has = said
            .get_mut(&(place.to_string(), id.to_string()))
            .unwrap_or_else(|| panic!("no `{id}` in `{place}`"));
        assert_eq!(has.get(what).map(String::as_str), from, "{id}: {what}");
        match to {
            Some(to) => has.insert(what.to_string(), to.to_string()),
            None => has.remove(what),
        };
    }

    /// Each name of `desktop/` that is shorter than it was, for it to fit its key: (its folder and
    /// its id, the language, how it was, how it is).
    const SHORTER: [((&str, &str), &str, &str, &str); 4] = [
        (
            ("windows", "task_manager"),
            "label in es",
            "Administrador de tareas",
            "Admin. de tareas",
        ),
        (
            ("browser", "previous_tab"),
            "label in ru",
            "Предыдущая вкладка",
            "Пред. вкладка",
        ),
        (
            ("browser", "next_tab"),
            "label in ru",
            "Следующая вкладка",
            "След. вкладка",
        ),
        (
            ("windows", "show_desktop"),
            "label in ru",
            "Показать рабочий стол",
            "Рабочий стол",
        ),
    ];

    /// What the buttons of `desktop/` say and do but for what only it has: the tap of `cpu`, which
    /// sends what `task_manager` does, the second line of `open_browser`, which tells what it does
    /// held, and the two radars, which the others say as texts.
    fn said_by_desktop_but_for_the_meters() -> Said {
        let mut said = said_by(&load_desktop());
        let task_manager = &said[&("windows".to_string(), "task_manager".to_string())];
        let sent = task_manager["tap"].clone();
        except(&mut said, ("root", "cpu"), "tap", Some(&sent), None);
        let browser = ("root", "open_browser");
        for (language, line) in HOLD_TO_OPEN {
            let what = match language {
                "en" => "sublabel".to_string(),
                language => format!("sublabel in {language}"),
            };
            except(&mut said, browser, &what, Some(line), None);
        }
        for (id, label, source, limit) in [
            ("cpu", "CPU", "SystemCpu", "Above(80)"),
            ("memory", "RAM", "SystemMemory(Percent)", "Above(85)"),
        ] {
            let text = format!("{label} {{value}}%");
            except(&mut said, ("root", id), "label", Some(label), Some(&text));
            for (what, was) in [("source", source), ("state 1: limit", limit)] {
                except(&mut said, ("root", id), what, None, Some(was));
            }
            let measure = format!("{:?}", ParamValue::Choice(Word::new(id).unwrap()));
            for (what, is) in [
                ("widget", "performance-meter"),
                ("widget: measure", &measure),
            ] {
                except(&mut said, ("root", id), what, Some(is), None);
            }
        }
        said
    }

    /// Takes from `said`, what `desktop/` says, that its lock and its mouse button have a look of
    /// their own while they are on: it is another picture, and a template with no pictures has no
    /// other look to give them. Nothing else in that state may differ.
    fn without_the_look_of_what_is_on(said: &mut Said) {
        for id in ["lock", "mouse"] {
            for (what, is) in [("source", "SelfToggle"), ("state 1: limit", "Value(true)")] {
                except(said, ("sidebar", id), what, Some(is), None);
            }
        }
    }

    #[test]
    fn same_buttons_tells_what_differs() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let load = |yaml: &str| match source.load_str(yaml) {
            Ok(template) => template,
            Err(error) => panic!("it must load: {}", error),
        };
        // The fallback with `from`, which it has once, written as `to`.
        let changed = |from: &str, to: &str| {
            assert_eq!(DESKTOP_FALLBACK_TEMPLATE.matches(from).count(), 1, "{from}");
            load(&DESKTOP_FALLBACK_TEMPLATE.replace(from, to))
        };
        let whole = load(DESKTOP_FALLBACK_TEMPLATE);
        assert_eq!(same_buttons(&whole, &whole), Ok(()));

        let razer = DESKTOP_FALLBACK_TEMPLATE
            .lines()
            .find(|line| line.contains("id: launch_razer"))
            .unwrap();
        let clock = r#"label: "{value}", show: { source: clock }"#;
        // (what is written, what is written instead, all that is told)
        let differ = [
            (razer, "", "`launch_razer` of `games`: only in the first"),
            (
                r#"pl: "Wklej""#,
                r#"pl: "Wklei""#,
                r#"`paste` of `windows`: label in pl: Some("Wklej") and Some("Wklei")"#,
            ),
            (
                "above: 80",
                "above: 81",
                "`cpu` of `root`: state 1: limit: Some(\"Above(80)\") and Some(\"Above(81)\")",
            ),
            (
                "source: system.cpu",
                "source: system.memory",
                "`cpu` of `root`: source: ",
            ),
            (
                r#"keys: "ctrl+v""#,
                r#"keys: "ctrl+b""#,
                "`paste` of `windows`: tap: ",
            ),
            (
                clock,
                r#"label: "{value}", icon: "lucide:clock", show: { source: clock }"#,
                r#"`clock` of `root`: icon: None and Some("lucide:clock")"#,
            ),
            (
                r#"ko: "전체 화면 종료""#,
                r#"ko: "전체 화면""#,
                "`full_screen` of `browser`: state 1: label in ko: ",
            ),
            (
                clock,
                r#"label: "{value}", sublabel: "now", show: { source: clock }"#,
                r#"`clock` of `root`: sublabel: None and Some("now")"#,
            ),
            (
                "ko: \"게임\" }\n    after_press: stay",
                "ko: \"게임\" }\n    after_press: close",
                "`(the folder)` of `games`: after_press: ",
            ),
        ];
        for (from, to, told) in differ {
            let other = changed(from, to);
            let error = same_buttons(&whole, &other).expect_err(to);
            assert!(error.starts_with(told), "{to}: {error}");
            assert_eq!(error.lines().count(), 1, "{to}: {error}");
            // The other way round it is told too.
            assert!(same_buttons(&other, &whole).is_err(), "{to}");
        }
        let less = changed(razer, "");
        assert_eq!(
            same_buttons(&less, &whole),
            Err("`launch_razer` of `games`: only in the second".to_string())
        );

        // How a button is drawn, and what it does held, are of each template.
        let moved = razer.replace("col: 2", "col: 4");
        assert_ne!(moved, razer);
        for (from, to) in [
            (razer, moved.as_str()),
            (
                clock,
                r##"label: "{value}", style: { color.button.text.rest: "#ffffff" }, show: { source: clock }"##,
            ),
            (
                r#"keys: "f5","#,
                r#"keys: "f5", long_press: { keys: "ctrl+f5" },"#,
            ),
        ] {
            let other = changed(from, to);
            assert_ne!(other, whole, "{to}");
            assert_eq!(same_buttons(&whole, &other), Ok(()), "{to}");
        }
    }

    /// The widget of a button is what it shows: which one, what it is asked for and whether its number
    /// is said. How it looks is of each drawing.
    #[test]
    fn same_buttons_looks_at_the_widgets() {
        let whole = load_desktop();
        let yaml = shipped_dir().read("desktop/").unwrap().yaml;
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let cpu = r#"label: "CPU", widget: { name: performance-meter, look: radar, params: { measure: cpu } }"#;
        assert_eq!(yaml.matches(cpu).count(), 1);
        // `desktop/` with its CPU written as `to`.
        let changed = |to: &str| {
            let package = TemplatePackage {
                yaml: yaml.replace(cpu, to),
                assets: TemplateAssets::Folder(shipped_desktop()),
            };
            let template = match source.load_package(&package) {
                Ok(template) => template,
                Err(error) => panic!("`{to}` must load: {}", error),
            };
            assert_ne!(template, whole, "{to}");
            template
        };
        // None, another one, and the same one asked for something else, or for nothing.
        for to in [
            r#"label: "CPU""#.to_string(),
            cpu.replace("performance-meter", "other-meter"),
            cpu.replace("measure: cpu", "measure: memory"),
            cpu.replace(", params: { measure: cpu }", ""),
            // The same one without its number.
            cpu.replace("look: radar,", "look: radar, hide_value: true,"),
        ] {
            let other = changed(&to);
            for (one, two) in [(&whole, &other), (&other, &whole)] {
                let error = same_buttons(one, two).expect_err(&to);
                for told in error.lines() {
                    assert!(told.starts_with("`cpu` of `root`: widget"), "{to}: {error}");
                }
            }
        }

        let bar = changed(&cpu.replace("look: radar", "look: bar"));
        assert_eq!(same_buttons(&whole, &bar), Ok(()));
    }

    /// The smallest panel the two of two rows of five fit, `desktop-simple.yaml` and the fallback:
    /// 496 × 248, and not a pixel less.
    fn fits_from_496_by_248(template: &Template) {
        let fit = |width, height| template.check_fit(PanelSize { width, height });
        assert_eq!(fit(496, 248), Ok(()));
        assert!(fit(495, 248).is_err());
        assert!(fit(496, 247).is_err());
    }

    /// `desktop/` as it was before its drawing is kept among the reference templates, for whoever
    /// wants it: its buttons are the ones of now, with an icon in those of the folders and the
    /// four names as long as they were, where they were.
    #[test]
    fn the_simple_desktop_is_the_one_of_before() {
        let name = "desktop-simple.yaml";
        let dir = TemplateDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference"));
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let simple = match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`{name}` must load as a single file: {}", error),
        };

        let mut said = said_by_desktop_but_for_the_meters();
        for (button, what, was, is) in SHORTER {
            except(&mut said, button, what, Some(is), Some(was));
        }
        for (id, icon) in [
            ("open_apps", "lucide:layout-grid"),
            ("open_games", "lucide:gamepad-2"),
            ("open_browser", "lucide:globe"),
            ("open_windows", "lucide:app-window"),
            ("open_media", "lucide:audio-lines"),
        ] {
            except(&mut said, ("root", id), "icon", None, Some(icon));
        }
        for (id, icon) in [
            ("back", "lucide:arrow-left"),
            ("lock", "lucide:lock"),
            ("mouse", "lucide:mouse-pointer-ban"),
        ] {
            except(&mut said, ("sidebar", id), "icon", None, Some(icon));
        }
        without_the_look_of_what_is_on(&mut said);
        assert_eq!(same_said(&said_by(&simple), &said), Ok(()));

        let home = simple.pages()[0].grid_size();
        assert_eq!((home.rows, home.cols), (2, 5));
        for folder in DESKTOP_FOLDERS {
            assert_eq!(folder_grid(&simple, folder), (2, 5), "{folder}");
        }
        fits_from_496_by_248(&simple);
        assert_eq!(simple.panel_background(), None);
        for image in simple.images() {
            assert!(
                matches!(image.origin, ImageOrigin::Library(_)),
                "{}",
                image.origin
            );
        }
    }

    /// Each template Plinth brings has the mouse button in its sidebar,
    /// where the one that switched the side was: `mouse`, labelled "Mouse"
    /// ("Ratón" where the template speaks Spanish), with the Lucide icon of
    /// a barred pointer except in `desktop/` and `contraband/`, where it is a
    /// picture, and in the fallback, which has no icons.
    #[test]
    fn the_plinth_templates_have_the_mouse_button_in_their_sidebar() {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let fallback = match source.load_str(DESKTOP_FALLBACK_TEMPLATE) {
            Ok(template) => template,
            Err(error) => panic!("the fallback must load: {}", error),
        };
        let icon = "lucide:mouse-pointer-ban";
        let templates = [
            ("desktop/", load_desktop(), Some("Ratón"), None),
            (CONTRABAND, load_bundled(CONTRABAND), Some("Ratón"), None),
            (
                "v-rising/",
                load_bundled("v-rising/"),
                Some("Ratón"),
                Some(icon),
            ),
            ("desktop-fallback.yaml", fallback, Some("Ratón"), None),
        ];
        for (name, template, spanish_label, icon) in templates {
            let sidebar = &template.sidebar().components;
            assert!(
                sidebar
                    .iter()
                    .all(|c| c.action != Some(Action::App(AppAction::SwitchSidebarSide))),
                "`{name}` still switches the side"
            );
            let mouse: Vec<_> = sidebar
                .iter()
                .filter(|c| c.action == Some(Action::App(AppAction::ToggleMouseGuard)))
                .collect();
            assert_eq!(mouse.len(), 1, "`{name}`");
            let mouse = mouse[0];
            assert_eq!(mouse.id.as_str(), "mouse", "`{name}`");
            assert_eq!(mouse.visual.label.as_deref(), Some("Mouse"), "`{name}`");
            assert_eq!(
                mouse
                    .languages
                    .get(&spanish())
                    .and_then(|entry| entry.label.as_deref()),
                spanish_label,
                "`{name}`"
            );
            assert_eq!(
                mouse
                    .visual
                    .icon
                    .map(|icon| template.images()[icon.0].origin.to_string())
                    .as_deref(),
                icon,
                "`{name}`"
            );
        }
    }

    /// The folder of Contraband: the buttons of Night Shift, drawn and placed in another way.
    const CONTRABAND: &str = "contraband/";

    /// A folder of Contraband, the button that opens it and its picture, and the button of the folder
    /// that is the same piece and its own, which is taller but for the planet.
    type Piece = (
        &'static str,
        (&'static str, &'static str),
        (&'static str, &'static str),
    );

    const PIECES: [Piece; 5] = [
        (
            "apps",
            ("open_apps", "case"),
            ("launch_explorer", "case-tall"),
        ),
        (
            "browser",
            ("open_browser", "planet"),
            ("address_bar", "planet"),
        ),
        ("games", ("open_games", "pad"), ("launch_steam", "pad-tall")),
        (
            "media",
            ("open_media", "stereo"),
            ("play_pause", "stereo-tall"),
        ),
        (
            "windows",
            ("open_windows", "terminal"),
            ("show_desktop", "terminal-tall"),
        ),
    ];

    /// The cell of each button of `components`, by its id.
    fn cells(components: &[plinth_domain::Component]) -> BTreeMap<&str, Cell> {
        components
            .iter()
            .map(|c| {
                let at = c.position;
                let cell = (at.row, at.col, at.row_span, at.col_span);
                (c.id.as_str(), cell)
            })
            .collect()
    }

    /// The buttons of the one page of the folder `id` of `template`.
    fn buttons_in<'a>(template: &'a Template, id: &str) -> &'a [plinth_domain::Component] {
        let mut folders = template.folders().iter();
        let folder = folders
            .find(|folder| folder.id().as_str() == id)
            .unwrap_or_else(|| panic!("no folder `{id}`"));
        assert_eq!(folder.pages().len(), 1, "{id}");
        folder.pages()[0].components()
    }

    /// Contraband does what Night Shift does, button by button and folder by folder, and says it with
    /// the same words. Two things are meant to differ: the piece of each folder is its own picture,
    /// with no icon over it, and the time has one beside it. What a button does held, which
    /// [`same_buttons`] leaves to each drawing, is the same here too.
    #[test]
    fn contraband_has_the_buttons_of_night_shift() {
        let desktop = load_desktop();
        let contraband = load_bundled(CONTRABAND);
        let mut said = said_by(&desktop);
        for (folder, _, (piece, _)) in PIECES {
            let (_, icon) = DESKTOP_ICONS.iter().find(|(id, _)| *id == piece).unwrap();
            except(&mut said, (folder, piece), "icon", Some(icon), None);
        }
        except(
            &mut said,
            ("root", "clock"),
            "icon",
            None,
            Some("lucide:clock"),
        );
        assert_eq!(same_said(&said, &said_by(&contraband)), Ok(()));

        // Each button that does something held, with what it does, in every language.
        let held = |template: &Template| -> BTreeMap<String, Vec<Option<Action>>> {
            let mut held = BTreeMap::new();
            for button in template.components() {
                let languages = button.languages.values();
                let mut does = vec![button.long_press.clone()];
                does.extend(languages.map(|entry| entry.long_press.clone()));
                if does.iter().any(Option::is_some) {
                    held.insert(button.id.as_str().to_string(), does);
                }
            }
            held
        };
        assert_eq!(held(&desktop).len(), 1, "or there is nothing to compare");
        assert_eq!(held(&contraband), held(&desktop));
        // How long it has to be held is of the whole template.
        assert_eq!(contraband.gestures(), desktop.gestures());
    }

    /// The smallest panel `template` fits, sidebar included, is 826 × 286, and not a pixel less.
    /// A screen of 1920 × 480 gives that at 150 %, and not at 250 %.
    fn asks_for_826_by_286(template: &Template) {
        let fit = |width, height| template.check_fit(PanelSize { width, height });
        assert_eq!(fit(826, 286), Ok(()));
        let lacks = |area, needed, available| {
            Err(InvalidCode::ThemeDoesNotFit {
                area,
                needed,
                available,
            }
            .into())
        };
        // The page has what the sidebar leaves of the width, 120 less.
        assert_eq!(fit(825, 286), lacks(FitArea::PageWidth, 706, 705));
        assert_eq!(fit(826, 285), lacks(FitArea::PageHeight, 286, 285));
        assert_eq!(fit(1280, 320), Ok(()));
        assert!(fit(768, 192).is_err());
        assert_eq!(template.check_fit(PANEL_SIZE), Ok(()));
    }

    #[test]
    fn contraband_asks_for_826_by_286() {
        asks_for_826_by_286(&load_bundled(CONTRABAND));
    }

    /// The counter of Contraband, over the roof: the planet, the other four pieces, and above them
    /// what is looked at most.
    #[test]
    fn contraband_has_a_home() {
        let template = load_bundled(CONTRABAND);
        let pages: Vec<&str> = template.pages().iter().map(|p| p.id().as_str()).collect();
        assert_eq!(pages, ["home"]);
        let home = &template.pages()[0];
        assert_eq!((home.grid_size().rows, home.grid_size().cols), (4, 10));
        assert_eq!(
            cells(home.components()),
            [
                ("clock", (0, 0, 1, 2)),
                ("open_browser", (0, 2, 4, 2)),
                ("cpu", (0, 4, 1, 2)),
                ("memory", (0, 6, 1, 2)),
                ("volume_down", (0, 8, 1, 1)),
                ("volume_up", (0, 9, 1, 1)),
                ("open_apps", (1, 0, 3, 2)),
                ("open_games", (1, 4, 3, 2)),
                ("open_windows", (1, 6, 3, 2)),
                ("open_media", (1, 8, 3, 2)),
            ]
            .into()
        );

        let images = images_of(&template, home.components());
        for (_, (opens, picture), _) in PIECES {
            let picture = format!("images/{picture}.webp");
            assert_eq!(images.get(opens), Some(&picture), "{opens}");
            let button = template.find_component(&ComponentId::new(opens)).unwrap();
            assert_eq!(button.visual.icon, None, "{opens}: over the picture");
        }
        let clock = images.get("clock").map(String::as_str);
        assert_eq!(clock, Some("images/hour.webp"));
        let behind = template.panel_background().expect("the roof is behind");
        assert_eq!(
            template.images()[behind.0].origin.to_string(),
            "images/city.webp"
        );
    }

    /// The glasses of the two bars of Contraband, calm, in the warning and in the alarm, in the
    /// folder of their widget.
    const CONTRABAND_GLASSES: [&str; 3] = [
        "widgets/performance-meter/cyan.webp",
        "widgets/performance-meter/amber.webp",
        "widgets/performance-meter/red.webp",
    ];

    /// The processor and the memory of Contraband are bars on the screen of an old tube, cyan, amber
    /// in the warning and red in the alarm, with the limits the widget comes with. The processor opens
    /// the Task Manager, and the memory does nothing.
    #[test]
    fn the_meters_of_contraband_are_bars() {
        let template = load_bundled(CONTRABAND);
        assert_eq!(
            changed_in_two_meters(&template, "bar"),
            (
                colours(&[
                    ("fill", 0x7fe3e0),
                    ("fill_warn", 0xf3c94b),
                    ("fill_alarm", 0xffb0bd),
                    ("key_warn", 0x2c2206),
                    ("text_warn", 0xffeebb),
                    ("key_alarm", 0x541422),
                    ("text_alarm", 0xfff1ee),
                ]),
                pictures(&["glass", "glass_warn", "glass_alarm"], &CONTRABAND_GLASSES),
            )
        );

        let does = |id: &str| {
            let button = template.find_component(&ComponentId::new(id)).unwrap();
            button.action.clone()
        };
        let task_manager = does("task_manager");
        assert!(task_manager.is_some(), "the folder Windows opens it too");
        assert_eq!(does("cpu"), task_manager);
        assert_eq!(does("memory"), None);
    }

    /// In each folder of Contraband the piece has the first two columns, whole, and the others have
    /// two columns each, four to a row, in this order.
    #[test]
    fn the_folders_of_contraband_are_three_rows_of_ten() {
        const OTHERS: [(&str, &[&str]); 5] = [
            (
                "apps",
                &[
                    "launch_browser",
                    "launch_calculator",
                    "launch_onepassword",
                    "launch_gemini",
                    "launch_slack",
                    "launch_telegram",
                    "launch_whatsapp",
                    "launch_discord",
                    "launch_spotify",
                ],
            ),
            (
                "browser",
                &[
                    "new_tab",
                    "reopen_tab",
                    "close_tab",
                    "full_screen",
                    "previous_tab",
                    "next_tab",
                    "reload",
                    "history",
                    "downloads",
                ],
            ),
            ("games", &["launch_battlenet", "launch_razer"]),
            ("media", &["prev_track", "next_track", "stop_media", "mute"]),
            (
                "windows",
                &[
                    "copy",
                    "cut",
                    "paste",
                    "undo",
                    "redo",
                    "select_all",
                    "find",
                    "screenshot",
                    "task_manager",
                ],
            ),
        ];
        let template = load_bundled(CONTRABAND);
        assert_eq!(template.folders().len(), OTHERS.len());
        for ((folder, others), (of, _, (piece, _))) in OTHERS.into_iter().zip(PIECES) {
            assert_eq!(folder, of);
            assert_eq!(folder_grid(&template, folder), (3, 10), "{folder}");
            let mut expected = BTreeMap::from([(piece, (0, 0, 3, 2))]);
            for (at, id) in (0u16..).zip(others) {
                expected.insert(id, (at / 4, 2 + 2 * (at % 4), 1, 2));
            }
            assert_eq!(cells(buttons_in(&template, folder)), expected, "{folder}");
        }
    }

    /// The piece that opens a folder is in it too, before the others, and there it is a button as any
    /// other. It has its picture whole, and no icon over it.
    #[test]
    fn a_piece_is_the_first_key_of_its_folder() {
        let template = load_bundled(CONTRABAND);
        for (folder, _, (piece, picture)) in PIECES {
            let buttons = buttons_in(&template, folder);
            let first = buttons
                .iter()
                .min_by_key(|button| (button.position.row, button.position.col))
                .unwrap();
            assert_eq!(first.id.as_str(), piece, "{folder}");
            assert!(first.action.is_some(), "{piece} does nothing");
            assert_eq!(first.visual.icon, None, "{piece}: over the picture");
            let picture = format!("images/{picture}.webp");
            let images = images_of(&template, buttons);
            let with_it: Vec<&str> = images
                .iter()
                .filter(|(_, image)| **image == picture)
                .map(|(id, _)| *id)
                .collect();
            assert_eq!(with_it, [piece], "{picture}");
        }
    }

    /// The pictures of Contraband, each with its width and its height: all there are in its folder and
    /// in that of its widget, every one on some button or behind the panel. Six of them move.
    #[test]
    fn the_pictures_of_contraband_are_all_used_and_six_move() {
        const PICTURES: [(&str, u32, u32); 19] = [
            ("bar-back", 264, 254),
            ("bar-lock-off", 264, 254),
            ("bar-lock-on", 264, 254),
            ("bar-mouse-off", 264, 254),
            ("bar-mouse-on", 264, 254),
            ("bar-quit", 264, 254),
            ("case-tall", 344, 660),
            ("case", 344, 339),
            ("city", 1920, 480),
            ("hour", 353, 112),
            ("pad-tall", 344, 660),
            ("pad", 344, 339),
            ("panel", 353, 152),
            ("planet", 310, 410),
            ("plate", 173, 112),
            ("stereo-tall", 344, 660),
            ("stereo", 344, 339),
            ("terminal-tall", 344, 660),
            ("terminal", 344, 339),
        ];
        const MOVING: [&str; 6] = [
            "case",
            "case-tall",
            "city",
            "planet",
            "stereo",
            "stereo-tall",
        ];
        let mut expected: Vec<(String, u32, u32)> = PICTURES
            .map(|(name, width, height)| (format!("images/{name}.webp"), width, height))
            .into();
        expected.extend(CONTRABAND_GLASSES.map(|file| (file.to_string(), 353, 112)));
        expected.sort();

        let template = load_bundled(CONTRABAND);
        let mut used = Vec::new();
        let mut moving = Vec::new();
        for image in template.images() {
            match &image.origin {
                ImageOrigin::File(path) => {
                    if image.animated {
                        moving.push(path.as_str().to_string());
                    }
                    used.push((path.as_str().to_string(), image.width, image.height));
                }
                ImageOrigin::Library(icon) => {
                    assert_eq!(icon.set, IconSet::Lucide, "{}", image.origin);
                }
            }
        }
        used.sort();
        assert_eq!(used, expected);
        moving.sort();
        let mut expected_moving = MOVING.map(|name| format!("images/{name}.webp"));
        expected_moving.sort();
        assert_eq!(moving, expected_moving, "the ones that move");

        let mut shipped = Vec::new();
        for folder in ["images", "widgets/performance-meter"] {
            let path = shipped_dir_path("contraband").join(folder);
            let entries = std::fs::read_dir(&path);
            for entry in entries.unwrap_or_else(|e| panic!("{}: {e}", path.display())) {
                let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                // What the template says of its widget is no picture.
                if name != "widget.yaml" {
                    shipped.push(format!("{folder}/{name}"));
                }
            }
        }
        shipped.sort();
        let expected: Vec<String> = expected.into_iter().map(|(file, ..)| file).collect();
        assert_eq!(shipped, expected, "a file no key shows");
    }

    /// The sidebar of `template` is four controls of the same workshop: an arrow of neon, a bolt, a
    /// plug and an emergency button. They are in the order of those of Night Shift, each does the
    /// same, and a screen reader says the same name.
    fn has_the_bar_of_the_workshop(template: &Template) {
        let file = |image: Option<plinth_domain::ImageRef>| {
            image.map(|image| template.images()[image.0].origin.to_string())
        };
        let sidebar = &template.sidebar().components;
        let bar: Vec<_> = sidebar
            .iter()
            .map(|c| {
                let faces = c.show.iter().flat_map(|show| &show.faces);
                (
                    c.id.as_str(),
                    c.action.clone(),
                    file(c.visual.image),
                    faces.map(|face| file(face.image)).collect::<Vec<_>>(),
                )
            })
            .collect();
        let control = |id, action, image: &str, on: Option<&str>| {
            let picture = |name: &str| Some(format!("images/bar-{name}.webp"));
            let on: Vec<_> = on.into_iter().map(picture).collect();
            (id, Some(Action::App(action)), picture(image), on)
        };
        assert_eq!(
            bar,
            [
                control("back", AppAction::Navigate(NavIntent::Back), "back", None),
                control("lock", AppAction::ToggleLock, "lock-off", Some("lock-on")),
                control(
                    "mouse",
                    AppAction::ToggleMouseGuard,
                    "mouse-off",
                    Some("mouse-on")
                ),
                control("quit", AppAction::Quit, "quit", None),
            ]
        );
        for button in sidebar {
            let id = button.id.as_str();
            assert_eq!(button.visual.icon, None, "{id}: over the picture");
            assert!(button.visual.hide_label, "{id}");
            for face in button.show.iter().flat_map(|show| &show.faces) {
                assert_eq!(face.icon, None, "{id}: over the picture");
            }
        }
        for (language, names) in BAR_NAMES {
            let spoken = template.in_language(Some(&LanguageTag::parse(language).unwrap()), None);
            let said: Vec<&str> = spoken
                .sidebar()
                .components
                .iter()
                .map(|c| c.visual.label.as_deref().unwrap_or_default())
                .collect();
            assert_eq!(said, names, "{language}");
        }
    }

    #[test]
    fn the_bar_of_contraband_is_drawn() {
        has_the_bar_of_the_workshop(&load_bundled(CONTRABAND));
    }

    /// The bolt of `template`, which `package` has, slides and its plug comes out as soon as there is
    /// something to tell, and `back` is dimmed with nowhere to go back to, which there is in `folder`.
    fn its_controls_change_with_their_switch(
        package: &TemplatePackage,
        template: &Template,
        folder: &str,
    ) {
        let mut panel = Panel::new(
            package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap();
        type Shown = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;
        // The pictures of the sidebar, in order, and the buttons that cannot be pressed.
        let bar = |panel: &Shown| -> (Vec<String>, Vec<String>) {
            let sidebar = panel.render().sidebar;
            let picture = |id: Option<&str>| {
                let (_, index) = id.and_then(|id| id.split_once('i')).expect("a picture");
                let image = &template.images()[index.parse::<usize>().unwrap()];
                image.origin.to_string()
            };
            let pictures = sidebar.iter().map(|b| picture(b.image_id.as_deref()));
            let dimmed = sidebar.iter().filter(|b| !b.enabled).map(|b| b.id.clone());
            (pictures.collect(), dimmed.collect())
        };
        let is = |lock: &str, mouse: &str, dimmed: &[&str]| {
            let pictures = ["back", lock, mouse, "quit"];
            (
                pictures
                    .map(|name| format!("images/bar-{name}.webp"))
                    .to_vec(),
                dimmed.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            )
        };
        let tap = |panel: &mut Shown, id: &str| {
            let key = panel.render().view.key;
            panel
                .answer_press(id, &key, false, plinth_domain::Gesture::Tap)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
        };

        // The mouse is kept off to begin with.
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", &["back"]));
        tap(&mut panel, "mouse");
        assert_eq!(bar(&panel), is("lock-off", "mouse-off", &["back"]));
        tap(&mut panel, "lock");
        assert_eq!(bar(&panel), is("lock-on", "mouse-off", &["back", "quit"]));
        // From the settings.
        panel.set_keep_mouse_off(true);
        assert_eq!(bar(&panel), is("lock-on", "mouse-on", &["back", "quit"]));
        tap(&mut panel, "lock");

        let folder = folder.to_string();
        panel
            .navigate(&crate::panel::NavIntentDto::OpenFolder { folder })
            .unwrap();
        assert_eq!(bar(&panel), is("lock-off", "mouse-on", &[]));
    }

    #[test]
    fn the_controls_of_contraband_change_with_their_switch() {
        let package = shipped_dir().read(CONTRABAND).unwrap();
        its_controls_change_with_their_switch(&package, &load_bundled(CONTRABAND), "windows");
    }

    // --- Contraband for developers ---

    /// The folder of Contraband for developers, which is not installed.
    const CONTRABAND_DEV: &str = "contraband-dev/";

    /// Where it is.
    fn contraband_dev_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference/contraband-dev")
    }

    fn contraband_dev_package() -> TemplatePackage {
        let dir = TemplateDir::new(contraband_dev_path().parent().unwrap().to_path_buf());
        dir.read(CONTRABAND_DEV)
            .unwrap_or_else(|e| panic!("{CONTRABAND_DEV} cannot be read: {e}"))
    }

    fn load_contraband_dev() -> Template {
        let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        source
            .load_package(&contraband_dev_package())
            .unwrap_or_else(|e| panic!("{CONTRABAND_DEV} must load: {e}"))
    }

    /// Its four folders: the id of each, the button that opens it and its name in Spanish.
    const DEV_FOLDERS: [(&str, &str, &str); 4] = [
        ("agents", "open_agents", "Agentes"),
        ("spaces", "open_spaces", "Espacios"),
        ("tabs", "open_tabs", "Pestañas"),
        ("panes", "open_panes", "Paneles"),
    ];

    /// Its home: the agents at the sides of their hologram, the folders over the bench, and in its
    /// drawers what is used every day. The pieces are seen whole, each on the button of its folder.
    #[test]
    fn contraband_dev_has_a_home() {
        let template = load_contraband_dev();
        let pages: Vec<&str> = template.pages().iter().map(|p| p.id().as_str()).collect();
        assert_eq!(pages, ["home"]);
        let home = &template.pages()[0];
        assert_eq!((home.grid_size().rows, home.grid_size().cols), (4, 10));
        assert_eq!(
            cells(home.components()),
            [
                ("clock", (0, 0, 1, 2)),
                ("cpu", (0, 2, 1, 2)),
                ("memory", (0, 4, 1, 2)),
                ("launch_onepassword", (0, 6, 1, 1)),
                ("launch_slack", (0, 7, 1, 1)),
                ("volume_down", (0, 8, 1, 1)),
                ("volume_up", (0, 9, 1, 1)),
                ("previous_agent", (1, 0, 2, 1)),
                ("open_agents", (1, 1, 2, 2)),
                ("next_agent", (1, 3, 2, 1)),
                ("open_spaces", (1, 4, 2, 2)),
                ("open_tabs", (1, 6, 2, 2)),
                ("open_panes", (1, 8, 2, 2)),
                ("terminal", (3, 0, 1, 2)),
                ("claude", (3, 2, 1, 2)),
                ("new_worktree", (3, 4, 1, 1)),
                ("open_worktree", (3, 5, 1, 1)),
                ("previous_tab", (3, 6, 1, 1)),
                ("next_tab", (3, 7, 1, 1)),
                ("changes", (3, 8, 1, 2)),
            ]
            .into()
        );

        let images = images_of(&template, home.components());
        for (folder, opens, _) in DEV_FOLDERS {
            let picture = format!("images/{folder}.webp");
            assert_eq!(images.get(opens), Some(&picture), "{opens}");
            let button = template.find_component(&ComponentId::new(opens)).unwrap();
            assert_eq!(button.visual.icon, None, "{opens}: over the picture");
            let to = NavIntent::OpenFolder(FolderId::new(folder).unwrap());
            let to = Some(Action::App(AppAction::Navigate(to)));
            assert_eq!(button.action, to, "{opens}");
        }
        let behind = template.panel_background().expect("the roof is behind");
        assert_eq!(
            template.images()[behind.0].origin.to_string(),
            "images/roof.webp"
        );
    }

    /// Each folder has three rows of ten, as those of Contraband. The first has nothing: the roof is
    /// seen there. No button has the id of another, here or in the home.
    #[test]
    fn the_folders_of_contraband_dev_leave_the_roof_to_be_seen() {
        let numbered =
            |what: &str| -> Vec<String> { (1..=9).map(|at| format!("{what}_{at}")).collect() };
        // Of each: those of the second row, with their column, and those of the last, two columns each.
        type Row = Vec<(String, u16)>;
        let in_order = |ids: Vec<String>| -> Row { ids.into_iter().zip(0..).collect() };
        let sides =
            |what: &str| ["left", "down", "up", "right"].map(|side| format!("{what}_{side}"));
        let expected: [(&str, Row, &[&str]); 4] = [
            (
                "agents",
                Vec::new(),
                &["agents_previous", "agents_next", "go_to"],
            ),
            (
                "spaces",
                in_order(numbered("space")),
                &["new_space", "previous_space", "next_space", "rename_space"],
            ),
            (
                "tabs",
                in_order(numbered("tab")),
                &[
                    "tabs_terminal",
                    "tabs_previous",
                    "tabs_next",
                    "rename_tab",
                    "close_tab",
                ],
            ),
            (
                "panes",
                sides("go")
                    .into_iter()
                    .zip(0..)
                    .chain(sides("swap").into_iter().zip(5..))
                    .collect(),
                &[
                    "split_right",
                    "split_down",
                    "zoom_pane",
                    "files",
                    "close_pane",
                ],
            ),
        ];
        let template = load_contraband_dev();
        let folders: Vec<&str> = template.folders().iter().map(|f| f.id().as_str()).collect();
        assert_eq!(folders, expected.each_ref().map(|(folder, ..)| *folder));
        for (folder, second, last) in &expected {
            assert_eq!(folder_grid(&template, folder), (3, 10), "{folder}");
            let mut cells_of: BTreeMap<&str, Cell> = second
                .iter()
                .map(|(id, col)| (id.as_str(), (1, *col, 1, 1)))
                .collect();
            cells_of.extend(
                last.iter()
                    .zip(0..)
                    .map(|(id, at)| (*id, (2, 2 * at, 1, 2))),
            );
            assert_eq!(cells(buttons_in(&template, folder)), cells_of, "{folder}");
        }

        let mut ids: Vec<&str> = template.components().map(|c| c.id.as_str()).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all, "two buttons have the same id");
    }

    /// A folder is open until Back is tapped, whatever is tapped in it: one goes through several tabs
    /// or panes at a time.
    #[test]
    fn a_folder_of_contraband_dev_stays_until_back() {
        let template = load_contraband_dev();
        for folder in template.folders() {
            assert_eq!(folder.after_press(), AfterPress::Stay, "{}", folder.id());
        }
        let mut panel = Panel::new(
            &contraband_dev_package(),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            PANEL_SIZE,
        )
        .unwrap();
        type Dev = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;
        let tap = |panel: &mut Dev, id: &str| -> String {
            let key = panel.render().view.key;
            panel
                .answer_press(id, &key, false, plinth_domain::Gesture::Tap)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            panel.render().view.key
        };
        for (folder, opens, _) in DEV_FOLDERS {
            let open = format!("{folder}/main");
            assert_eq!(tap(&mut panel, opens), open);
            let buttons = buttons_in(&template, folder);
            assert!(!buttons.is_empty(), "{folder}");
            for button in buttons {
                let id = button.id.as_str();
                assert_eq!(tap(&mut panel, id), open, "after {id}");
            }
            assert_eq!(tap(&mut panel, "back"), "root/home", "{folder}");
        }
    }

    /// What its buttons are called where the words are the ones that were agreed on.
    #[test]
    fn contraband_dev_says_what_was_agreed() {
        let template = load_contraband_dev().in_language(Some(&spanish()), None);
        let label = |id: &str| {
            let button = template.find_component(&ComponentId::new(id));
            let button = button.unwrap_or_else(|| panic!("no `{id}`"));
            button.visual.label.clone().unwrap_or_default()
        };
        for (id, said) in [
            ("claude", "Claude"),
            ("new_worktree", "Nuevo worktree"),
            ("open_worktree", "Abrir worktree"),
            ("changes", "Cambios"),
            ("files", "Ficheros"),
            ("go_to", "Ir a…"),
        ] {
            assert_eq!(label(id), said, "{id}");
        }
        for (folder, opens, name) in DEV_FOLDERS {
            assert_eq!(label(opens), name, "{opens}");
            let mut folders = template.folders().iter();
            let its = folders.find(|one| one.id().as_str() == folder).unwrap();
            assert_eq!(its.name().map(|name| name.as_str()), Some(name), "{folder}");
        }
    }

    /// The two programs have only their icon, as their name does not fit in one column, and a screen
    /// reader says it. They are opened by their launcher.
    #[test]
    fn the_programs_of_contraband_dev_have_only_their_icon() {
        let template = load_contraband_dev();
        for (id, launcher, name) in [
            ("launch_onepassword", "onepassword", "1Password"),
            ("launch_slack", "slack", "Slack"),
        ] {
            let button = template.find_component(&ComponentId::new(id)).unwrap();
            let opens = plinth_domain::LauncherName::new(launcher).unwrap();
            let opens = Some(Action::App(AppAction::Launch(opens)));
            assert_eq!(button.action, opens, "{id}");
            assert!(button.visual.icon.is_some(), "{id} has no icon");
            assert!(button.visual.hide_label, "{id}: its name is written");
            assert_eq!(button.visual.label.as_deref(), Some(name), "{id}");
        }
    }

    /// The keys of a number have it drawn, each its own, and under it what they are called.
    #[test]
    fn the_numbers_of_contraband_dev_are_drawn() {
        let template = load_contraband_dev();
        for what in ["space", "tab"] {
            for digit in 1..=9 {
                let id = format!("{what}_{digit}");
                let button = template.find_component(&ComponentId::new(&id)).unwrap();
                let drawn = button.visual.icon;
                let drawn = drawn.map(|image| template.images()[image.0].origin.to_string());
                let digit_s = format!("images/digit-{digit}.webp");
                assert_eq!(drawn, Some(digit_s), "{id}");
                assert!(!button.visual.hide_label, "{id}: its name is not read");
                let label = button.visual.label.as_deref().unwrap_or_default();
                assert!(label.contains(&digit.to_string()), "{id} is `{label}`");
            }
        }
    }

    /// Its processor and its memory are those of Contraband: the same bars, with the same limits, on
    /// the same screens, and the same tap. What is looked at of those is true of these.
    #[test]
    fn the_meters_of_contraband_dev_are_those_of_contraband() {
        let (dev, contraband) = (load_contraband_dev(), load_bundled(CONTRABAND));
        for id in ["cpu", "memory"] {
            let of = |template: &Template| {
                let button = template.find_component(&ComponentId::new(id)).unwrap();
                let said = said_by_button(template, button);
                let size = (button.position.row_span, button.position.col_span);
                (said, button.widget.clone(), button.style.clone(), size)
            };
            assert_eq!(of(&dev), of(&contraband), "{id}");
            let (_, widget, ..) = of(&dev);
            let look = widget.expect("a widget").look;
            assert_eq!(look, Some(plinth_domain::testing::word("bar")), "{id}");
        }
        assert!(!dev.widgets().is_empty(), "no screen in any level");
        assert_eq!(dev.widgets(), contraband.widgets());

        let files = |template: PathBuf| -> BTreeMap<String, Vec<u8>> {
            let folder = template.join("widgets/performance-meter");
            let entries = std::fs::read_dir(&folder)
                .unwrap_or_else(|e| panic!("{} cannot be read: {e}", folder.display()));
            let paths = entries.map(|entry| entry.unwrap().path());
            paths
                .map(|path| {
                    let name = path.file_name().unwrap().to_string_lossy().into_owned();
                    (name, std::fs::read(path).unwrap())
                })
                .collect()
        };
        let (its, those) = (
            files(contraband_dev_path()),
            files(shipped_dir_path("contraband")),
        );
        let names = ["amber.webp", "cyan.webp", "red.webp", "widget.yaml"];
        assert_eq!(its.keys().collect::<Vec<_>>(), names);
        for (name, bytes) in &its {
            assert!(Some(bytes) == those.get(name), "{name} is another one");
        }
    }

    /// Its pictures: every file of its folder is on some button or behind the panel, and the rest of
    /// what it shows comes from Lucide. Four of them move, and that of the spaces is still.
    #[test]
    fn the_pictures_of_contraband_dev_are_all_used_and_four_move() {
        const MOVING: [&str; 4] = ["agents", "panes", "roof", "tabs"];
        let template = load_contraband_dev();
        let (mut used, mut moving) = (BTreeMap::new(), Vec::new());
        for image in template.images() {
            match &image.origin {
                ImageOrigin::File(path) => {
                    let path = path.as_str().to_string();
                    if image.animated {
                        moving.push(path.clone());
                    }
                    used.insert(path, (image.width, image.height));
                }
                ImageOrigin::Library(icon) => {
                    assert_eq!(icon.set, IconSet::Lucide, "{}", image.origin);
                }
            }
        }
        moving.sort();
        assert_eq!(moving, MOVING.map(|name| format!("images/{name}.webp")));

        let size = |name: &str| used.get(&format!("images/{name}.webp")).copied();
        assert_eq!(size("roof"), Some((1920, 480)));
        for (folder, ..) in DEV_FOLDERS {
            assert_eq!(size(folder), Some((353, 231)), "{folder}");
        }
        for digit in 1..=9 {
            assert!(size(&format!("digit-{digit}")).is_some(), "no {digit}");
        }

        let mut there = Vec::new();
        for folder in ["images", "widgets/performance-meter"] {
            for entry in std::fs::read_dir(contraband_dev_path().join(folder)).unwrap() {
                let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                // What the template says of its widget is no picture.
                if name != "widget.yaml" {
                    there.push(format!("{folder}/{name}"));
                }
            }
        }
        there.sort();
        assert_eq!(
            used.into_keys().collect::<Vec<_>>(),
            there,
            "the files some key shows, and the ones there are"
        );
    }

    #[test]
    fn contraband_dev_asks_for_826_by_286() {
        asks_for_826_by_286(&load_contraband_dev());
    }

    #[test]
    fn the_bar_of_contraband_dev_is_drawn() {
        has_the_bar_of_the_workshop(&load_contraband_dev());
    }

    #[test]
    fn the_controls_of_contraband_dev_change_with_their_switch() {
        let package = contraband_dev_package();
        its_controls_change_with_their_switch(&package, &load_contraband_dev(), "panes");
    }

    /// It is not one of those Plinth brings. Whoever copies its folder among their templates finds it
    /// in "My templates", in every language, by its name and with the application it is for.
    #[test]
    fn contraband_dev_is_one_of_mine() {
        use crate::commands::{template_list_of, OnPanel};

        let (root, folders) = folders("contraband-dev", &[]);
        let list = |language| {
            let folders = TemplateFolders {
                builtin: shipped_dir(),
                user: TemplateDir::new(root.join("user")),
            };
            template_list_of(&folders, &[], OnPanel::default(), PANEL_SIZE, language)
        };
        assert_eq!(list(UiLanguage::English).user, [], "nothing is copied yet");

        copy_dir(
            &contraband_dev_path(),
            &root.join("user").join("contraband-dev"),
        );
        for language in UiLanguage::ALL {
            let list = list(language);
            let brought = list.builtin.iter().map(|one| one.label.as_str());
            assert!(
                brought.clone().any(|name| name == "Contraband"),
                "{language:?}"
            );
            assert!(
                !brought.clone().any(|name| name == "Contraband Dev"),
                "{language:?}: Plinth brings it"
            );
            let [mine] = &list.user[..] else {
                panic!("{language:?}: {:?}", list.user);
            };
            assert_eq!(mine.key, CONTRABAND_DEV);
            assert_eq!(mine.label, "Contraband Dev", "{language:?}");
            assert_eq!(mine.game, "herdr-app", "{language:?}");
            assert!(mine.problem.is_none(), "{language:?}: {:?}", mine.problem);
        }

        // And it is the one that opens, once it is the one chosen.
        let picked = pick_startup_template(&folders, Some(CONTRABAND_DEV), |package| {
            check_template(package, PANEL_SIZE)
        });
        assert_eq!(picked.name.as_deref(), Some(CONTRABAND_DEV));
        assert_eq!(picked.refused, None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The fallback was `desktop/` without its icons, cell by cell. It keeps its own two rows of
    /// five now, and what it has the same is its buttons: all but the tap of `cpu`, the icons,
    /// which a single file could name but its panel does without, and how the lock and the mouse
    /// button are while they are on, which without pictures is as the theme says.
    #[test]
    fn the_fallback_has_the_buttons_of_the_desktop() {
        let fallback = load_fallback();
        let desktop = load_desktop();
        let mut said = said_by_desktop_but_for_the_meters();
        for (button, what, _, is) in SHORTER {
            // As short in both, not only the same.
            except(&mut said, button, what, Some(is), Some(is));
        }
        for has in said.values_mut() {
            has.remove("icon");
        }
        without_the_look_of_what_is_on(&mut said);
        assert_eq!(same_said(&said_by(&fallback), &said), Ok(()));

        let pages = |template: &Template| -> Vec<PageId> {
            template
                .pages()
                .iter()
                .map(|page| page.id().clone())
                .collect()
        };
        assert_eq!(pages(&fallback), pages(&desktop));
        assert_eq!(fallback.metadata().game, desktop.metadata().game);
        // It is not Night Shift, which is only the one with the pictures: it says what it is, in each language.
        let title = |template: &Template| {
            let title = template.metadata().title.as_ref();
            title.map(|title| title.as_str().to_string())
        };
        assert_eq!(title(&fallback).as_deref(), Some("Desktop"));
        assert_eq!(title(&desktop).as_deref(), Some("Night Shift"));
        assert_ne!(fallback.metadata().titles, desktop.metadata().titles);
        let home = fallback.pages()[0].grid_size();
        assert_eq!((home.rows, home.cols), (2, 5));
        fits_from_496_by_248(&fallback);
        assert!(fallback.images().is_empty());
        for component in fallback.components() {
            assert_eq!(component.visual.icon, None, "{}", component.id.as_str());
        }
    }

    // --- Following the displays while Plinth runs ---

    const DISPLAY1: &str = r"\\.\DISPLAY1";
    const DISPLAY2: &str = r"\\.\DISPLAY2";

    #[test]
    fn a_missing_display_gives_the_window_on_the_primary() {
        let (root, folders) = folders("follow-missing", &[]);
        let monitors = [monitor(DISPLAY1, 0, 1920, 1080, 1.0, true)];

        let follow = follow_displays(&full_screen_on(DISPLAY2), &monitors, &folders, None);

        assert_eq!(follow.size, PANEL_SIZE);
        assert_eq!(
            follow.placement,
            placement(&DisplayPrefs::default(), &monitors)
        );
        assert_eq!(
            follow.placement,
            Placement {
                monitor: None,
                x: 100,
                y: 100,
                width: 900,
                height: 300,
            }
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_display_that_returns_gives_its_saved_mode() {
        let (root, folders) = folders("follow-returns", &[]);
        let monitors = [
            monitor(DISPLAY1, 0, 1920, 1080, 1.0, true),
            monitor(DISPLAY2, 1920, 2560, 1440, 1.0, false),
        ];

        let follow = follow_displays(&full_screen_on(DISPLAY2), &monitors, &folders, None);

        assert_eq!(
            follow.placement,
            Placement {
                monitor: Some(DISPLAY2.to_string()),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
            }
        );
        assert_eq!(
            follow.size,
            PanelSize {
                width: 2560,
                height: 1440
            }
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_saved_template_too_big_for_the_window_gives_the_desktop() {
        // Twenty columns: 20·64 + 19·8 + 2·8 = 1448px with `Small` keys,
        // which fit DISPLAY2 in full screen and not the 900×300 window.
        let big = columns_template(20);
        let (root, folders) = folders("follow-big", &[("big.yaml", &big)]);
        let primary = monitor(DISPLAY1, 0, 1920, 1080, 1.0, true);
        let second = monitor(DISPLAY2, 1920, 2560, 1440, 1.0, false);
        let follow = |monitors: &[MonitorInfo]| {
            follow_displays(
                &full_screen_on(DISPLAY2),
                monitors,
                &folders,
                Some("big.yaml"),
            )
        };

        let without = follow(std::slice::from_ref(&primary));
        let with = follow(&[primary.clone(), second]);

        assert_eq!(without.template.name.as_deref(), Some("builtin:desktop/"));
        assert_eq!(with.template.name.as_deref(), Some("big.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn nothing_fits_the_saved_display_gives_the_window() {
        // As in `the_panel_always_starts`: the only template there is needs
        // 736px of width, and DISPLAY2 in full screen has 725px for it.
        let ten = ten_columns_template();
        let root = temp_root("follow-nothing-fits");
        let (builtin, user) = (root.join("builtin"), root.join("user"));
        std::fs::create_dir_all(&builtin).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(builtin.join("first-keys.yaml"), &ten).unwrap();
        std::fs::write(user.join("ten.yaml"), &ten).unwrap();
        let folders = TemplateFolders {
            builtin: TemplateDir::new(builtin),
            user: TemplateDir::new(user),
        };
        let monitors = [
            monitor(DISPLAY1, 0, 1920, 1080, 1.0, true),
            monitor(DISPLAY2, 1920, 1280, 720, 1.5, false),
        ];

        let follow = follow_displays(
            &full_screen_on(DISPLAY2),
            &monitors,
            &folders,
            Some("ten.yaml"),
        );

        // The display `startup_display` gives back, not the saved one.
        assert_eq!(
            follow.placement,
            placement(&DisplayPrefs::default(), &monitors)
        );
        assert_ne!(
            follow.placement,
            placement(&full_screen_on(DISPLAY2), &monitors)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    // --- The template of the application in front ---

    #[test]
    fn the_app_template_needs_to_load_and_fit() {
        let ten = ten_columns_template();
        let (root, folders) = folders(
            "app-template",
            &[("ten.yaml", &ten), ("broken.yaml", "pages: nope\n")],
        );

        assert_eq!(
            app_template(&folders, Some("ten.yaml"), PANEL_SIZE),
            Some(StartupTemplate {
                name: Some("ten.yaml".into()),
                package: folders.read("ten.yaml").unwrap(),
                refused: None,
            })
        );
        let builtin = app_template(&folders, Some("builtin:desktop/"), PANEL_SIZE);
        assert_eq!(
            builtin.and_then(|template| template.name).as_deref(),
            Some("builtin:desktop/")
        );
        // Ten columns do not fit the smaller display.
        assert_eq!(
            app_template(&folders, Some("ten.yaml"), SMALL_DISPLAY),
            None
        );
        for key in ["broken.yaml", "gone.yaml", "gone/", "builtin:gone.yaml", ""] {
            assert_eq!(app_template(&folders, Some(key), PANEL_SIZE), None, "{key}");
        }
        assert_eq!(app_template(&folders, None, PANEL_SIZE), None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The primary display, and DISPLAY2, of 2560×1440.
    fn with_a_large_display() -> [MonitorInfo; 2] {
        [
            monitor(DISPLAY1, 0, 1920, 1080, 1.0, true),
            monitor(DISPLAY2, 1920, 2560, 1440, 1.0, false),
        ]
    }

    #[test]
    fn without_an_app_the_displays_are_followed_as_before() {
        let big = columns_template(20);
        let (root, folders) = folders("app-none", &[("big.yaml", &big)]);
        let monitors = with_a_large_display();
        for monitors in [&monitors[..], &monitors[..1]] {
            for last in [Some("big.yaml"), Some("builtin:folders.yaml"), None] {
                let before = follow_displays(&full_screen_on(DISPLAY2), monitors, &folders, last);
                // Nor with one whose template is not there.
                for wanted in [None, Some("gone.yaml")] {
                    assert_eq!(
                        follow_with_app(
                            &full_screen_on(DISPLAY2),
                            monitors,
                            &folders,
                            last,
                            wanted
                        ),
                        before,
                        "{last:?}, {wanted:?}"
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_display_gone_keeps_the_app_template_if_it_fits() {
        let (ten, big) = (ten_columns_template(), columns_template(20));
        let (root, folders) = folders("app-gone", &[("ten.yaml", &ten), ("big.yaml", &big)]);
        let monitors = with_a_large_display();
        let follow = |monitors: &[MonitorInfo], wanted: &str| {
            let follow = follow_with_app(
                &full_screen_on(DISPLAY2),
                monitors,
                &folders,
                Some("builtin:folders.yaml"),
                Some(wanted),
            );
            assert_eq!(follow.template.refused, None);
            follow
        };
        let window = placement(&DisplayPrefs::default(), &monitors[..1]);
        let large = PanelSize {
            width: 2560,
            height: 1440,
        };

        // Ten columns fit the window: they stay without the display.
        let there = follow(&monitors, "ten.yaml");
        assert_eq!(there.template.name.as_deref(), Some("ten.yaml"));
        assert_eq!(there.size, large);
        let gone = follow(&monitors[..1], "ten.yaml");
        assert_eq!(gone.template.name.as_deref(), Some("ten.yaml"));
        assert_eq!(gone.template.package.yaml, ten);
        assert_eq!((gone.size, &gone.placement), (PANEL_SIZE, &window));

        // Twenty do not: the user's comes, and they come back with it.
        let gone = follow(&monitors[..1], "big.yaml");
        assert_eq!(gone.template.name.as_deref(), Some("builtin:folders.yaml"));
        assert_eq!((gone.size, &gone.placement), (PANEL_SIZE, &window));
        let back = follow(&monitors, "big.yaml");
        assert_eq!(back.template.name.as_deref(), Some("big.yaml"));
        assert_eq!(back.size, large);
        assert_eq!(back.placement.monitor.as_deref(), Some(DISPLAY2));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_app_does_not_decide_where_the_panel_goes() {
        // No template of the user's fits DISPLAY2, where the application's
        // three columns would: the panel is the window all the same.
        let (ten, three) = (ten_columns_template(), columns_template(3));
        let root = temp_root("app-size");
        let (builtin, user) = (root.join("builtin"), root.join("user"));
        std::fs::create_dir_all(&builtin).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("ten.yaml"), &ten).unwrap();
        std::fs::write(user.join("three.yaml"), &three).unwrap();
        std::fs::write(user.join("also-ten.yaml"), &ten).unwrap();
        let folders = TemplateFolders {
            builtin: TemplateDir::new(builtin),
            user: TemplateDir::new(user),
        };
        let monitors = with_a_small_display();

        // Nor is the application's tried on DISPLAY2, which ten columns do
        // not fit either.
        for wanted in ["three.yaml", "also-ten.yaml"] {
            let follow = follow_with_app(
                &full_screen_on(DISPLAY2),
                &monitors,
                &folders,
                Some("ten.yaml"),
                Some(wanted),
            );

            assert_eq!(follow.template.name.as_deref(), Some(wanted));
            assert_eq!(follow.size, PANEL_SIZE, "{wanted}");
            assert_eq!(
                follow.placement,
                placement(&DisplayPrefs::default(), &monitors),
                "{wanted}"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn another_display_changes_nothing() {
        let (root, folders) = folders("app-another", &[("keys.yaml", KEYS_TEMPLATE)]);
        let [primary, second] = with_a_large_display();
        let third = monitor(r"\\.\DISPLAY3", -1280, 1280, 1024, 1.0, false);
        let follow = |monitors: &[MonitorInfo]| {
            follow_with_app(
                &full_screen_on(DISPLAY2),
                monitors,
                &folders,
                Some("builtin:folders.yaml"),
                Some("keys.yaml"),
            )
        };
        let before = follow(&[primary.clone(), second.clone()]);
        assert_eq!(before.template.name.as_deref(), Some("keys.yaml"));
        let mut panel = Panel::new(
            &before.template.package,
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            before.size,
        )
        .unwrap()
        .named(before.template.name.clone());
        panel
            .navigate(&crate::panel::NavIntentDto::NextPage)
            .unwrap();
        let shown = serde_json::to_value(panel.render()).unwrap();
        assert_eq!(panel.render().view.location.page_index, 1);

        // Connected, and removed again.
        for monitors in [
            vec![primary.clone(), second.clone(), third],
            vec![primary, second],
        ] {
            let after = follow(&monitors);
            assert_eq!(after, before);
            panel
                .show_for_display(
                    after.size,
                    after.template.name.as_deref(),
                    &after.template.package,
                )
                .unwrap();
            assert_eq!(serde_json::to_value(panel.render()).unwrap(), shown);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_display_is_accepted_if_the_chosen_one_fits() {
        let (ten, three) = (ten_columns_template(), columns_template(3));
        let (root, folders) = folders(
            "app-choose",
            &[
                ("ten.yaml", &ten),
                ("three.yaml", &three),
                ("two.yaml", &columns_template(2)),
                ("broken.yaml", "pages: nope\n"),
            ],
        );
        let choose = |wanted: Option<&str>, last: Option<&str>, size: PanelSize| {
            choose_for_display(&folders, wanted, last, size)
                .map(|template| template.name.expect("a template of the folders"))
                .map_err(|refusal| UiLanguage::English.explain(&Failure::Template(&refusal)))
        };

        // The user's fits: the application's comes with it if it fits too.
        assert_eq!(
            choose(Some("two.yaml"), Some("three.yaml"), SMALL_DISPLAY),
            Ok("two.yaml".into())
        );
        for wanted in [
            None,
            Some("ten.yaml"),
            Some("broken.yaml"),
            Some("gone.yaml"),
        ] {
            assert_eq!(
                choose(wanted, Some("three.yaml"), SMALL_DISPLAY),
                Ok("three.yaml".into()),
                "{wanted:?}"
            );
        }

        // It does not: the display is refused for it, whatever the
        // application's does.
        let why = does_not_fit("ten.yaml", &ten, SMALL_DISPLAY);
        assert!(
            why.starts_with("`ten` does not fit this display: "),
            "{why}"
        );
        for wanted in [None, Some("two.yaml"), Some("ten.yaml")] {
            assert_eq!(
                choose(wanted, Some("ten.yaml"), SMALL_DISPLAY),
                Err(why.clone()),
                "{wanted:?}"
            );
        }
        assert_eq!(
            choose(None, Some("ten.yaml"), PANEL_SIZE),
            Ok("ten.yaml".into())
        );

        // One that does not load refuses no display.
        for last in [Some("broken.yaml"), Some("gone.yaml"), None] {
            assert_eq!(
                choose(Some("two.yaml"), last, SMALL_DISPLAY),
                Ok("two.yaml".into()),
                "{last:?}"
            );
            assert_eq!(
                choose(None, last, PANEL_SIZE),
                Ok(DEFAULT_TEMPLATE_KEY.into()),
                "{last:?}"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    // --- What people call them ---

    /// Two folders of the test alone, with `builtin` and `user` in them: each
    /// file by its path, with its text.
    struct Named {
        root: PathBuf,
        folders: TemplateFolders,
    }

    impl Named {
        fn new(test: &str, builtin: &[(&str, String)], user: &[(&str, String)]) -> Self {
            let root = temp_root(test);
            for (folder, files) in [("builtin", builtin), ("user", user)] {
                std::fs::create_dir_all(root.join(folder)).unwrap();
                for (path, yaml) in files {
                    let file = root.join(folder).join(path);
                    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                    std::fs::write(file, yaml).unwrap();
                }
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            Self { root, folders }
        }

        /// The title and the folder a new one called `base` gets.
        fn free(&self, base: &str) -> (String, String) {
            let FreeTitle { title, folder } = self.folders.free_title(base);
            (title, folder)
        }
    }

    impl Drop for Named {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn called(name: &str) -> String {
        titled(KEYS_TEMPLATE, name)
    }

    fn both(title: &str, folder: &str) -> (String, String) {
        (title.into(), folder.into())
    }

    const DESKTOP: &str = "{ en: Desktop, es: Escritorio }";

    #[test]
    fn the_title_and_the_folder_have_the_same_number() {
        let desk = Named::new(
            "same-number",
            &[("desktop/template.yaml", called(DESKTOP))],
            &[
                ("mist/template.yaml", called("Mist")),
                // The folder of the second one is of another, and the title of
                // the third too.
                ("Mist 2/template.yaml", called("Raid")),
                ("fog.yaml", called("Mist 3")),
                ("plain.yaml", KEYS_TEMPLATE.into()),
                ("template/template.yaml", called("霧の谷")),
            ],
        );
        assert_eq!(desk.free("Bruma"), both("Bruma", "Bruma"));
        assert_eq!(desk.free("Mist"), both("Mist 4", "Mist 4"));
        assert_eq!(desk.free("Raid"), both("Raid 2", "Raid 2"));
        // The title is free, and its folder is of a file, or of nobody.
        assert_eq!(desk.free("fog"), both("fog 2", "fog 2"));
        assert_eq!(desk.free("NUL.x"), both("NUL.x 2", "NUL 2.x"));
        // One without a title is called as its file.
        assert_eq!(desk.free("plain"), both("plain 2", "plain 2"));
        // Those of Plinth count, by what they are called in any language.
        assert_eq!(desk.free("Desktop"), both("Desktop 2", "Desktop 2"));
        assert_eq!(
            desk.free("Escritorio"),
            both("Escritorio 2", "Escritorio 2")
        );
        // Of a title without a Latin letter, the folder has the number alone.
        assert_eq!(desk.free("霧の谷"), both("霧の谷 2", "template 2"));
        assert_eq!(desk.free("霧"), both("霧 2", "template 2"));

        // At forty, the title gives way to its number, and the folder has it too.
        let longest = "a".repeat(40);
        let desk = Named::new("same-number-long", &[], &[("a.yaml", called(&longest))]);
        let (title, folder) = desk.free(&longest);
        assert_eq!(title, "a".repeat(38) + " 2");
        assert!(
            folder.starts_with("aaa") && folder.ends_with("a 2"),
            "{folder}"
        );
        assert!(desk.folders.user.is_free(&folder));
    }

    #[test]
    fn a_title_is_taken_whatever_its_capitals() {
        let desk = Named::new(
            "capitals",
            &[("desktop/template.yaml", called(DESKTOP))],
            &[
                ("one.yaml", called("Mist")),
                ("two.yaml", called("Туман")),
                ("three.yaml", called("ÁRBOL")),
            ],
        );
        for (base, title) in [
            ("mist", "mist 2"),
            ("MIST", "MIST 2"),
            ("туман", "туман 2"),
            ("árbol", "árbol 2"),
            ("DESKTOP", "DESKTOP 2"),
            // Another word, and not another way to write it.
            ("Misty", "Misty"),
            ("arbol", "arbol"),
        ] {
            assert_eq!(desk.free(base).0, title);
        }
    }

    /// A title is of its template in every language, whichever is spoken now, and
    /// the spaces around it are not seen.
    #[test]
    fn a_title_is_taken_in_every_language() {
        let desk = Named::new(
            "every-language",
            &[("desktop/template.yaml", called(DESKTOP))],
            &[
                ("one.yaml", called("{ en: Mist, es: Niebla, ja: \"霧\" }")),
                ("two.yaml", called("\" Raid  \"")),
            ],
        );
        for (base, title) in [
            ("Desktop", "Desktop 2"),
            ("escritorio", "escritorio 2"),
            ("Mist", "Mist 2"),
            ("霧", "霧 2"),
            ("Raid", "Raid 2"),
            ("Bruma", "Bruma"),
        ] {
            assert_eq!(desk.free(base).0, title);
        }
    }

    /// What Plinth calls its own, and the one compiled into it. A title can be one
    /// text for all, as the name of a game is, and those of Night Shift and Contraband.
    #[test]
    fn the_built_in_titles_are_in_the_ten_languages() {
        let folders = TemplateFolders {
            builtin: shipped_dir(),
            user: no_folders().user,
        };
        let ten: Vec<&str> = {
            let mut ten = UiLanguage::ALL.map(UiLanguage::tag).to_vec();
            ten.sort_unstable();
            ten
        };
        for (key, english, spanish) in [
            ("builtin:desktop/", "Night Shift", "Night Shift"),
            ("builtin:contraband/", "Contraband", "Contraband"),
            ("builtin:v-rising/", "V Rising", "V Rising"),
            ("builtin:features.yaml", "Features", "Funciones"),
        ] {
            assert_eq!(folders.title_of(Some(key), UiLanguage::English), english);
            assert_eq!(folders.title_of(Some(key), UiLanguage::Spanish), spanish);
            match folders.head(key).title.expect("it has a title") {
                Titles::One(title) => {
                    assert_eq!(english, spanish, "{key} is not the same in all");
                    assert_eq!(title, english);
                }
                Titles::ByLanguage(titles) => {
                    let mut tags: Vec<&String> = titles.keys().collect();
                    tags.sort_unstable();
                    assert_eq!(tags, ten, "{key}");
                }
            }
        }
        for language in UiLanguage::ALL {
            let of = |key| folders.title_of(key, language);
            assert_eq!(of(Some("builtin:v-rising/")), "V Rising", "{language:?}");
            assert_eq!(
                of(Some("builtin:contraband/")),
                "Contraband",
                "{language:?}"
            );
            assert_eq!(
                of(Some(DEFAULT_TEMPLATE_KEY)),
                "Night Shift",
                "{language:?}"
            );
        }
        // The one compiled into Plinth is not Night Shift, but a plain one.
        assert_eq!(folders.title_of(None, UiLanguage::English), "Desktop");
        assert_eq!(folders.title_of(None, UiLanguage::Spanish), "Escritorio");
        // With other letters, it is not left in English.
        for language in [UiLanguage::Russian, UiLanguage::Japanese] {
            for key in [None, Some("builtin:features.yaml")] {
                let title = folders.title_of(key, language);
                assert!(!title.is_ascii(), "{key:?}, {language:?}: {title}");
            }
        }
        // It is there with no folder at all.
        assert_eq!(
            no_folders().title_of(None, UiLanguage::Spanish),
            "Escritorio"
        );
    }

    #[test]
    fn one_without_a_title_is_called_as_its_folder() {
        let too_long = format!("\"{}\"", "a".repeat(41));
        let desk = Named::new(
            "untitled",
            &[("features.yaml", KEYS_TEMPLATE.into())],
            &[
                ("raid.yaml", KEYS_TEMPLATE.into()),
                ("mist/template.yaml", KEYS_TEMPLATE.into()),
                ("words.yaml", "pages: [".into()),
                ("long.yaml", called(&too_long)),
                ("titled/template.yaml", called("Bruma")),
                // It does not load, and says its title all the same.
                ("broken.yaml", "metadata: { name: Fog }\npages: 3\n".into()),
            ],
        );
        for (key, called) in [
            ("raid.yaml", "raid"),
            ("mist/", "mist/"),
            ("builtin:features.yaml", "features"),
            ("words.yaml", "words"),
            ("long.yaml", "long"),
            ("titled/", "Bruma"),
            ("broken.yaml", "Fog"),
            // Nobody can read it any more.
            ("gone.yaml", "gone"),
        ] {
            for language in [UiLanguage::English, UiLanguage::Spanish] {
                assert_eq!(desk.folders.title_of(Some(key), language), called);
            }
        }
        assert_eq!(desk.folders.head("gone.yaml"), TemplateHead::default());
        assert_eq!(desk.folders.head("titled/").game, "Desktop");
    }

    /// People see the title, in the language of when it is told; the log, what
    /// `measure.mjs` looks for.
    #[test]
    fn a_template_that_does_not_load_is_told_by_its_title() {
        let broken = "metadata: { name: { en: Mist, es: Niebla } }\npages: 3\n";
        let desk = Named::new(
            "told-title",
            &[],
            &[
                ("raid/template.yaml", broken.into()),
                ("plain.yaml", "pages: 3\n".into()),
            ],
        );
        let of = |key, why| TemplateRefusal::of(&desk.folders, Some(key), why);
        let refusal = of("raid/", Refusal::Locked);
        assert_eq!(&*refusal.name, "raid/");
        assert_eq!(refusal.shown(UiLanguage::English), "Mist");
        assert_eq!(refusal.shown(UiLanguage::Spanish), "Niebla");
        assert_eq!(
            of("plain.yaml", Refusal::Gone).shown(UiLanguage::English),
            "plain"
        );

        let (_, _, startup) =
            startup_display(&DisplayPrefs::default(), &[], &desk.folders, Some("raid/"));
        let refused = startup.refused.expect("it does not load");
        assert_eq!(
            crate::say::log_line(&refused).find("`raid/` did not load"),
            Some(8)
        );
        let error = StartupError::Template(refused);
        assert_eq!(error.card(UiLanguage::English).name, "Mist");
        assert_eq!(error.card(UiLanguage::Spanish).name, "Niebla");

        let big = titled(&columns_template(30), "{ en: Wide, es: Ancha }");
        std::fs::write(desk.root.join("user/big.yaml"), big).unwrap();
        let package = desk.folders.read("big.yaml").unwrap();
        let why = check_template(&package, PANEL_SIZE).unwrap_err();
        let said = of("big.yaml", why).reason(UiLanguage::Spanish).message;
        assert!(
            said.starts_with("`Ancha` no cabe en esta pantalla"),
            "{said}"
        );
    }
}
