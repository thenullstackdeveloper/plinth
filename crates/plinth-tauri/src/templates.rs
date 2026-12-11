//! Which template the panel opens with, and the two folders templates are
//! read from: the built-in ones installed next to the executable, and the
//! user's own.

use plinth_application::ports::{DisplayPrefs, KeySize};
use plinth_application::{GameKeybindProvider, TemplateError};
use plinth_domain::PanelSize;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;

use crate::panel::{DESKTOP_FALLBACK_TEMPLATE, PANEL_SIZE};
use crate::window::{panel_size, placement, MonitorInfo, Placement};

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
            None => Err(TemplateError(format!("`{key}` is not a template key"))),
        }
    }
}

/// The template to open: its key (`None` for the embedded fallback) and
/// what was read for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupTemplate {
    pub name: Option<String>,
    pub package: TemplatePackage,
}

/// Why `package` does not load as a template against the WoW catalog, images
/// included, or does not fit a panel of `size` with keys of `key`: the
/// loader's message or `check_fit_keys`'s, as the error card shows it.
pub fn check_with_wow_catalog(
    package: &TemplatePackage,
    size: PanelSize,
    key: KeySize,
) -> Result<(), String> {
    let source =
        FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).map_err(|e| e.0)?;
    let template = source.load_package(package).map_err(|e| e.0)?;
    template
        .check_fit_keys(size, key.px())
        .map_err(|e| e.to_string())
}

/// Whether `package` loads as a template against the WoW catalog, images
/// included, and fits a panel of `size` with keys of `key`.
pub fn loads_with_wow_catalog(package: &TemplatePackage, size: PanelSize, key: KeySize) -> bool {
    check_with_wow_catalog(package, size, key).is_ok()
}

/// Tries the last chosen template, then the default built-in one; the
/// first one that reads and loads wins. If none does, the embedded
/// [`DESKTOP_FALLBACK_TEMPLATE`] opens, so the panel always starts.
pub fn pick_startup_template(
    folders: &TemplateFolders,
    last: Option<&str>,
    package_loads: impl Fn(&TemplatePackage) -> bool,
) -> StartupTemplate {
    let candidates = last
        .into_iter()
        .chain(std::iter::once(DEFAULT_TEMPLATE_KEY));
    for key in candidates {
        if let Ok(package) = folders.read(key) {
            if package_loads(&package) {
                return StartupTemplate {
                    name: Some(key.to_string()),
                    package,
                };
            }
        }
    }
    StartupTemplate {
        name: None,
        package: TemplatePackage::single_file(DESKTOP_FALLBACK_TEMPLATE),
    }
}

/// Where the panel opens, its size and its template, for the saved
/// `display` among `monitors`, with keys of `key`. The saved choice is kept when one of the
/// templates [`pick_startup_template`] tries fits the panel it gives. If none
/// does, not even the default built-in one, the panel opens as the window on
/// the primary display (`DisplayPrefs::default()`, 900×300), so it always
/// starts; what is saved does not change, and the choice applies again once
/// a template fits.
pub fn startup_display(
    display: &DisplayPrefs,
    monitors: &[MonitorInfo],
    folders: &TemplateFolders,
    last: Option<&str>,
    key: KeySize,
) -> (DisplayPrefs, PanelSize, StartupTemplate) {
    let size = panel_size(display, monitors);
    let startup = pick_startup_template(folders, last, |package| {
        loads_with_wow_catalog(package, size, key)
    });
    // A template of the folders fits; the embedded one is only the last resort.
    if startup.name.is_some() {
        return (display.clone(), size, startup);
    }
    let startup = pick_startup_template(folders, last, |package| {
        loads_with_wow_catalog(package, PANEL_SIZE, key)
    });
    (DisplayPrefs::default(), PANEL_SIZE, startup)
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
pub fn follow_displays(
    saved: &DisplayPrefs,
    monitors: &[MonitorInfo],
    folders: &TemplateFolders,
    last: Option<&str>,
    key: KeySize,
) -> Follow {
    let (display, size, template) = startup_display(saved, monitors, folders, last, key);
    Follow {
        size,
        template,
        placement: placement(&display, monitors),
    }
}

/// A template of one page with ten buttons in a row, for the tests: 10·64 +
/// 9·8 + 2·12 = 736px. It fits the 772px the 900×300 window has next to the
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
    use crate::panel::{WOW_DEFAULT_KEYS_TEMPLATE, WOW_DEMO_TEMPLATE, WOW_PHASE1_TEMPLATE};
    use plinth_domain::{
        Action, AfterPress, AppAction, ComponentId, ComponentPosition, DisplayName, FolderId,
        LanguageEntry, LanguageTag, LauncherName, Template,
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
    /// (`desktop/` and the two WoW ones), and `user/`, with `user_files`
    /// (`(name, yaml)`).
    fn folders(test: &str, user_files: &[(&str, &str)]) -> (PathBuf, TemplateFolders) {
        let root = temp_root(test);
        let builtin = root.join("builtin");
        let user = root.join("user");
        std::fs::create_dir_all(&builtin).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(
            builtin.join("wow-default-keys.yaml"),
            WOW_DEFAULT_KEYS_TEMPLATE,
        )
        .unwrap();
        std::fs::write(builtin.join("wow-demo.yaml"), WOW_DEMO_TEMPLATE).unwrap();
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
            parse_template_key("builtin:wow-demo.yaml"),
            Some((TemplateSource::Builtin, "wow-demo.yaml"))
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
        let picked = pick_startup_template(&folders, Some("builtin:wow-demo.yaml"), |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:wow-demo.yaml"));
        assert_eq!(picked.package.yaml, WOW_DEMO_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_old_last_template_opens_the_user_copy() {
        // A copy left in the user's folder by an earlier Plinth, edited since.
        let (root, folders) = folders("old-last", &[("wow-default-keys.yaml", WOW_DEMO_TEMPLATE)]);
        let picked = pick_startup_template(&folders, Some("wow-default-keys.yaml"), |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
        });
        assert_eq!(picked.name.as_deref(), Some("wow-default-keys.yaml"));
        assert_eq!(picked.package.yaml, WOW_DEMO_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_missing() {
        let (root, folders) = folders("last-missing", &[]);
        let picked = pick_startup_template(&folders, Some("gone.yaml"), |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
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
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_without_a_last_template() {
        let (root, folders) = folders("no-last", &[]);
        let picked = pick_startup_template(&folders, None, |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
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
        let picked = pick_startup_template(&folders, Some("builtin:wow-demo.yaml"), |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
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
            vec![
                "desktop/",
                "v-rising/",
                "wow-default-keys.yaml",
                "wow-demo.yaml"
            ]
        );
        assert_eq!(
            dir.read("wow-default-keys.yaml").unwrap().yaml.as_bytes(),
            WOW_DEFAULT_KEYS_TEMPLATE.as_bytes()
        );
        assert_eq!(
            dir.read("wow-demo.yaml").unwrap().yaml.as_bytes(),
            WOW_DEMO_TEMPLATE.as_bytes()
        );
    }

    #[test]
    fn bundled_templates_still_load() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        for (name, yaml) in [
            ("wow-default-keys.yaml", WOW_DEFAULT_KEYS_TEMPLATE),
            ("wow-demo.yaml", WOW_DEMO_TEMPLATE),
            ("wow-phase1.yaml", WOW_PHASE1_TEMPLATE),
        ] {
            if let Err(error) = source.load_str(yaml) {
                panic!("`{name}` must load with the strict reader: {}", error.0);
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
            assert!(
                loads_with_wow_catalog(&package, PANEL_SIZE, KeySize::Small),
                "`{name}` must load"
            );
        }
        assert!(!loads_with_wow_catalog(
            &TemplatePackage::single_file("pages: nope\n"),
            PANEL_SIZE,
            KeySize::Small
        ));
    }

    #[test]
    fn bundled_templates_fit_the_panel() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        for (name, yaml) in [
            ("wow-default-keys.yaml", WOW_DEFAULT_KEYS_TEMPLATE),
            ("wow-demo.yaml", WOW_DEMO_TEMPLATE),
            ("wow-phase1.yaml", WOW_PHASE1_TEMPLATE),
        ] {
            let template = source.load_str(yaml).unwrap();
            if let Err(error) = template.check_fit(PANEL_SIZE) {
                panic!("`{name}` must fit the panel: {error}");
            }
        }
    }

    #[test]
    fn wow_demo_brings_its_folders() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let template = source.load_str(WOW_DEMO_TEMPLATE).unwrap();
        // `raid` closes after a key and opens `marks`, which goes home after one.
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
                ("raid", AfterPress::Close, vec!["group"]),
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
        assert_eq!(sidebar, ["lock", "switch_side", "back", "home", "quit"]);
    }

    #[test]
    fn wow_demo_names_its_pages_and_folders() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let template = source.load_str(WOW_DEMO_TEMPLATE).unwrap();
        let folder = |id: &str| template.folder(&FolderId::new(id).unwrap()).unwrap();
        fn name(name: Option<&DisplayName>) -> Option<&str> {
            name.map(DisplayName::as_str)
        }

        assert_eq!(name(folder("raid").name()), Some("Raid"));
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

    /// Eleven buttons in a row: 11·64 + 10·8 + 2·12 = 808px, wider than the
    /// 772px the page has next to the sidebar. It loads, but does not fit.
    fn wide_template() -> String {
        let buttons: String = (0..11)
            .map(|col| button(&format!("b{col}"), 0, col))
            .collect();
        one_page_template(&buttons)
    }

    #[test]
    fn check_with_wow_catalog_gives_the_validation_message() {
        let shared = one_page_template(&(button("a", 0, 0) + &button("b", 0, 0)));
        assert_eq!(
            check_with_wow_catalog(
                &TemplatePackage::single_file(shared),
                PANEL_SIZE,
                KeySize::Small
            ),
            Err("components `a` and `b` share a cell on page main".to_string())
        );
        assert_eq!(
            check_with_wow_catalog(
                &TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE),
                PANEL_SIZE,
                KeySize::Small
            ),
            Ok(())
        );
    }

    #[test]
    fn check_with_wow_catalog_reports_a_template_that_does_not_fit() {
        let wide = wide_template();
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let fit_error = source
            .load_str(&wide)
            .expect("the wide template loads")
            .check_fit(PANEL_SIZE)
            .expect_err("the wide template does not fit")
            .to_string();
        assert!(fit_error.contains("does not fit the panel"), "{fit_error}");
        assert_eq!(
            check_with_wow_catalog(
                &TemplatePackage::single_file(wide),
                PANEL_SIZE,
                KeySize::Small
            ),
            Err(fit_error)
        );
    }

    #[test]
    fn a_template_too_wide_for_the_panel_is_invalid() {
        let ten = TemplatePackage::single_file(ten_columns_template());
        assert_eq!(
            check_with_wow_catalog(&ten, PANEL_SIZE, KeySize::Small),
            Ok(())
        );
        let small = PanelSize {
            width: 853,
            height: 480,
        };
        let message = check_with_wow_catalog(&ten, small, KeySize::Small)
            .expect_err("it does not fit 853×480");
        assert!(message.contains("page grid width"), "{message}");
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
        std::fs::write(builtin.join("wow-default-keys.yaml"), &ten).unwrap();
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
            KeySize::Small,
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
            Some("builtin:wow-demo.yaml"),
            KeySize::Small,
        );

        assert_eq!(display, full_screen_on(r"\\.\DISPLAY2"));
        assert_eq!(
            size,
            PanelSize {
                width: 1706,
                height: 960
            }
        );
        assert_eq!(startup.name.as_deref(), Some("builtin:wow-demo.yaml"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_template_that_does_not_fit_is_not_picked_at_startup() {
        let wide = wide_template();
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        assert!(
            source.load_str(&wide).is_ok(),
            "the wide template must load"
        );
        assert!(!loads_with_wow_catalog(
            &TemplatePackage::single_file(wide.as_str()),
            PANEL_SIZE,
            KeySize::Small
        ));

        let (root, folders) = folders("does-not-fit", &[("wide.yaml", &wide)]);
        let picked = pick_startup_template(&folders, Some("wide.yaml"), |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Small)
        });
        assert_eq!(picked.name.as_deref(), Some("builtin:desktop/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_checks_use_the_key_size() {
        // Nine columns: 664px with `Small` keys, 808px with `Medium` ones,
        // against the 772px next to the sidebar.
        let nine = columns_template(9);
        let package = TemplatePackage::single_file(nine.as_str());
        assert_eq!(
            check_with_wow_catalog(&package, PANEL_SIZE, KeySize::Small),
            Ok(())
        );
        let message = check_with_wow_catalog(&package, PANEL_SIZE, KeySize::Medium)
            .expect_err("nine columns of 80px do not fit");
        assert!(message.contains("page grid width"), "{message}");
        assert!(!loads_with_wow_catalog(
            &package,
            PANEL_SIZE,
            KeySize::Medium
        ));

        // At startup, the last template is passed over for the default one
        // when it does not fit the saved key size.
        let (root, folders) = folders("startup-key-size", &[("nine.yaml", &nine)]);
        let open = |key| {
            let (_, _, startup) = startup_display(
                &DisplayPrefs::default(),
                &[],
                &folders,
                Some("nine.yaml"),
                key,
            );
            startup.name
        };
        assert_eq!(open(KeySize::Small).as_deref(), Some("nine.yaml"));
        assert_eq!(open(KeySize::Medium).as_deref(), Some(DEFAULT_TEMPLATE_KEY));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_default_is_the_desktop_template() {
        assert_eq!(DEFAULT_TEMPLATE_KEY, "builtin:desktop/");
        let (root, folders) = folders("default-desktop", &[]);
        let picked = pick_startup_template(&folders, None, |package| {
            loads_with_wow_catalog(package, PANEL_SIZE, KeySize::Medium)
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
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`desktop/` must load with its icons: {}", error.0),
        }
    }

    /// The labels the page `system` of `template` shows once its buttons
    /// are read with the CPU at 17 % and 24 GiB in use of 32 GiB, and how
    /// many times each reading was asked.
    fn system_page_read(template: &Template) -> (BTreeMap<String, String>, (usize, usize)) {
        use plinth_application::testing::FakeReadings;
        use plinth_application::{query_render_state, read_sources};
        use plinth_domain::{MemoryUse, PageId, RuntimeState, SidebarSide};
        const GIB: u64 = 1024 * 1024 * 1024;

        let system = PageId::declared("system").unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, system.clone());
        let readings = FakeReadings::new();
        readings.set_cpu_load(Ok(Some(17)));
        readings.set_memory(Some(MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 8 * GIB,
        }));
        let page = template
            .pages()
            .iter()
            .find(|page| *page.id() == system)
            .expect("no page `system`");
        let due: Vec<ComponentId> = page
            .components()
            .iter()
            .filter(|c| c.show.is_some())
            .map(|c| c.id.clone())
            .collect();
        read_sources(&due, template, &mut state, &readings);
        let labels = query_render_state(template, &state, 1)
            .view
            .page
            .components
            .into_iter()
            .map(|c| (c.id, c.label.unwrap_or_default()))
            .collect();
        (labels, (readings.cpu_load_calls(), readings.memory_calls()))
    }

    #[test]
    fn the_system_page_shows_the_cpu_and_the_memory() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let fallback = source.load_str(DESKTOP_FALLBACK_TEMPLATE).unwrap();
        for (name, template) in [("desktop/", load_desktop()), ("fallback", fallback)] {
            let (labels, calls) = system_page_read(&template);
            let label = |id: &str| labels.get(id).map(String::as_str);
            assert_eq!(label("cpu"), Some("CPU 17%"), "{name}");
            assert_eq!(label("memory"), Some("RAM 75%"), "{name}");
            assert_eq!(label("memory_gb"), Some("24.0 GB"), "{name}");
            // One reading of the CPU and one of the memory for the page.
            assert_eq!(calls, (1, 1), "{name}");
        }
    }

    /// The file names, without their extension, of the files of `dir` that
    /// end in `.{extension}`, sorted.
    fn stems(dir: &Path, extension: &str) -> Vec<String> {
        let mut stems: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        stems.sort();
        stems
    }

    #[test]
    fn the_desktop_template_fits_every_key_size_in_the_window() {
        let template = load_desktop();
        let images = template.images();
        assert_eq!(images.len(), 42, "one image per icon");
        for image in images {
            assert_eq!(
                (image.width, image.height),
                (128, 128),
                "{}",
                image.path.as_str()
            );
        }
        // One PNG per Lucide SVG copied into the repository, and no other.
        let lucide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/lucide");
        let svgs = stems(&lucide, "svg");
        assert_eq!(svgs.len(), 42);
        assert_eq!(stems(&shipped_desktop().join("icons"), "png"), svgs);
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            if let Err(error) = template.check_fit_keys(PANEL_SIZE, key.px()) {
                panic!("`desktop/` must fit the window with {key:?} keys: {error}");
            }
        }
    }

    #[test]
    fn the_desktop_template_has_apps_and_games() {
        let template = load_desktop();
        let pages: Vec<&str> = template
            .pages()
            .iter()
            .map(|page| page.id().as_str())
            .collect();
        assert_eq!(
            pages,
            ["editing", "browser", "apps", "games", "media", "system"]
        );
        // Each button of a page as (id, row, col, action, label, icon).
        let buttons = |id: &str| -> Vec<(String, u16, u16, Action, String, String)> {
            let page = template
                .pages()
                .iter()
                .find(|page| page.id().as_str() == id)
                .unwrap();
            page.components()
                .iter()
                .map(|c| {
                    let icon = c
                        .visual
                        .icon
                        .map(|icon| template.images()[icon.0].path.as_str().to_string());
                    (
                        c.id.as_str().to_string(),
                        c.position.row,
                        c.position.col,
                        c.action.clone().expect("every button of `apps` has a tap"),
                        c.visual.label.clone().unwrap_or_default(),
                        icon.unwrap_or_default(),
                    )
                })
                .collect()
        };
        let launcher = |row: u16, col: u16, name: &str, label: &str, icon: &str| {
            (
                format!("launch_{name}"),
                row,
                col,
                Action::App(AppAction::Launch(LauncherName::new(name).unwrap())),
                label.to_string(),
                format!("icons/{icon}.png"),
            )
        };
        assert_eq!(
            buttons("apps"),
            [
                launcher(0, 0, "browser", "Browser", "globe"),
                launcher(0, 1, "explorer", "Explorer", "folder"),
                launcher(0, 2, "calculator", "Calculator", "calculator"),
                launcher(0, 3, "onepassword", "1Password", "key-round"),
                launcher(0, 4, "gemini", "Gemini", "sparkles"),
                launcher(1, 0, "slack", "Slack", "message-square"),
                launcher(1, 1, "telegram", "Telegram", "send"),
                launcher(1, 2, "whatsapp", "WhatsApp", "phone"),
                launcher(1, 3, "discord", "Discord", "message-circle"),
                launcher(1, 4, "spotify", "Spotify", "headphones"),
            ]
        );
        assert_eq!(
            buttons("games"),
            [
                launcher(0, 0, "steam", "Steam", "gamepad-2"),
                launcher(0, 1, "battlenet", "Battle.net", "swords"),
                launcher(0, 2, "razer", "Razer", "mouse"),
            ]
        );
    }

    /// The page `media` of `desktop/` sends the media keys, and `editing`
    /// ends with two shortcuts of Win, each key with its icon and its
    /// Spanish label.
    #[test]
    fn the_desktop_template_has_media_keys_and_win_shortcuts() {
        use plinth_domain::{KeyChord, KeyMacro, ScanCode};
        let template = load_desktop();
        let page = |id: &str| {
            template
                .pages()
                .iter()
                .find(|page| page.id().as_str() == id)
                .unwrap_or_else(|| panic!("`desktop/` has no page `{id}`"))
        };
        let media = page("media");
        assert_eq!(media.name().map(DisplayName::as_str), Some("Media"));
        assert_eq!(
            media.names().get(&spanish()).map(DisplayName::as_str),
            Some("Multimedia")
        );
        // Each button of a page as (id, row, col, action, label, Spanish label, icon).
        type Key = (String, u16, u16, Action, String, String, String);
        let buttons = |id: &str| -> Vec<Key> {
            page(id)
                .components()
                .iter()
                .map(|c| {
                    let icon = c
                        .visual
                        .icon
                        .map(|icon| template.images()[icon.0].path.as_str().to_string());
                    let spanish_label = c
                        .languages
                        .get(&spanish())
                        .and_then(|entry| entry.label.clone());
                    (
                        c.id.as_str().to_string(),
                        c.position.row,
                        c.position.col,
                        c.action.clone().expect("every button here has a tap"),
                        c.visual.label.clone().unwrap_or_default(),
                        spanish_label.unwrap_or_default(),
                        icon.unwrap_or_default(),
                    )
                })
                .collect()
        };
        let key = |id: &str,
                   (row, col): (u16, u16),
                   modifiers: &[u16],
                   code: u16,
                   labels: (&str, &str),
                   icon: &str|
         -> Key {
            let chord = KeyChord::new(
                modifiers.iter().copied().map(ScanCode).collect(),
                ScanCode(code),
            )
            .unwrap();
            (
                id.to_string(),
                row,
                col,
                Action::Keys(KeyMacro::new(vec![chord]).unwrap()),
                labels.0.to_string(),
                labels.1.to_string(),
                format!("icons/{icon}.png"),
            )
        };
        assert_eq!(
            buttons("media"),
            [
                key(
                    "prev_track",
                    (0, 0),
                    &[],
                    165,
                    ("Previous", "Anterior"),
                    "skip-back"
                ),
                key(
                    "play_pause",
                    (0, 1),
                    &[],
                    164,
                    ("Play/Pause", "Reproducir/Pausa"),
                    "play"
                ),
                key(
                    "next_track",
                    (0, 2),
                    &[],
                    163,
                    ("Next", "Siguiente"),
                    "skip-forward"
                ),
                key(
                    "stop_media",
                    (0, 3),
                    &[],
                    166,
                    ("Stop", "Detener"),
                    "square"
                ),
                key(
                    "volume_down",
                    (1, 0),
                    &[],
                    114,
                    ("Volume down", "Bajar volumen"),
                    "volume-1"
                ),
                key("mute", (1, 1), &[], 113, ("Mute", "Silenciar"), "volume-x"),
                key(
                    "volume_up",
                    (1, 2),
                    &[],
                    115,
                    ("Volume up", "Subir volumen"),
                    "volume-2"
                ),
            ]
        );
        // Win+D and Win+Shift+S, after the eight keys `editing` had.
        let editing = buttons("editing");
        assert_eq!(editing.len(), 10);
        assert_eq!(
            editing[8..],
            [
                key(
                    "show_desktop",
                    (1, 3),
                    &[125],
                    32,
                    ("Show desktop", "Mostrar escritorio"),
                    "monitor"
                ),
                key(
                    "screenshot",
                    (1, 4),
                    &[125, 42],
                    31,
                    ("Screenshot", "Recorte"),
                    "crop"
                ),
            ]
        );
    }

    #[test]
    fn the_v_rising_template_fits_every_key_size() {
        let package = match shipped_dir().read("v-rising/") {
            Ok(package) => package,
            Err(error) => panic!("`v-rising/` must be a bundled template: {}", error.0),
        };
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let template = match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`v-rising/` must load: {}", error.0),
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
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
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
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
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

    #[test]
    fn the_v_rising_icons_come_from_the_manifest() {
        let package = shipped_dir().read("v-rising/").unwrap();
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let template = match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`v-rising/` must load with its icons: {}", error.0),
        };
        // Every button has an icon, except `quit`, which the format does not allow.
        for component in template.components() {
            if component.id.as_str() == "quit" {
                continue;
            }
            assert!(
                component.visual.icon.is_some(),
                "`{}` has no icon",
                component.id.as_str()
            );
        }
        // The manifest of `pnpm --dir ui icons v-rising`: each PNG and the SVG it comes from.
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest: std::collections::BTreeMap<String, String> = serde_json::from_str(
            &std::fs::read_to_string(repo.join("ui/scripts/icons/v-rising.json")).unwrap(),
        )
        .unwrap();
        assert!(!manifest.is_empty());
        for (png, svg) in &manifest {
            assert!(
                svg.starts_with("game-icons/") || svg.starts_with("lucide/"),
                "{png} comes from {svg}"
            );
            let file = repo.join("assets/icons").join(format!("{svg}.svg"));
            assert!(file.is_file(), "{png} comes from {}, which is missing", svg);
        }
        // The PNG files of the folder are those of the manifest, and no other.
        let icons = shipped_dir_path("v-rising").join("icons");
        let pngs: Vec<String> = stems(&icons, "png")
            .into_iter()
            .map(|stem| format!("{stem}.png"))
            .collect();
        assert_eq!(pngs, manifest.keys().cloned().collect::<Vec<_>>());
        // The template uses every one of them, each the largest an icon may be.
        let mut used: Vec<&str> = template
            .images()
            .iter()
            .map(|image| image.path.as_str())
            .collect();
        used.sort();
        let expected: Vec<String> = pngs.iter().map(|png| format!("icons/{png}")).collect();
        assert_eq!(used, expected);
        for image in template.images() {
            assert_eq!(
                (image.width, image.height),
                (256, 256),
                "{}",
                image.path.as_str()
            );
        }
    }

    /// Labels that read the same in Spanish: proper names, and words Spanish
    /// uses as they are.
    const SAME_IN_SPANISH: &[&str] = &[
        "Discord",
        "Steam",
        "Battle.net",
        "1Password",
        "WhatsApp",
        "Telegram",
        "Slack",
        "Spotify",
        "Gemini",
        "Razer",
        "V Blood",
        "Clan",
        "Chat",
        "{value}",
        "CPU {value}%",
        "RAM {value}%",
        "{value} GB",
    ];

    /// The bundled template `name` with its icons.
    fn load_bundled(name: &str) -> Template {
        let package = shipped_dir().read(name).unwrap();
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        match source.load_package(&package) {
            Ok(template) => template,
            Err(error) => panic!("`{name}` must load: {}", error.0),
        }
    }

    fn spanish() -> LanguageTag {
        LanguageTag::parse("es").unwrap()
    }

    /// Every button with a label of `desktop/` and `v-rising/` has a Spanish
    /// label, which only changes the label: a proper name stays as it is, and
    /// any other label reads differently.
    #[test]
    fn every_bundled_button_speaks_spanish() {
        for name in ["desktop/", "v-rising/"] {
            let template = load_bundled(name);
            let mut labelled = 0;
            for component in template.components() {
                let id = component.id.as_str();
                let Some(label) = component.visual.label.as_deref() else {
                    continue;
                };
                labelled += 1;
                let entry = match component.languages.get(&spanish()) {
                    Some(entry) => entry,
                    None => panic!("`{name}` `{id}` has no Spanish entry"),
                };
                assert_eq!(entry.action, None, "`{name}` `{id}` changes its tap");
                let spanish_label = match entry.label.as_deref() {
                    Some(label) => label,
                    None => panic!("`{name}` `{id}` has no Spanish label"),
                };
                if SAME_IN_SPANISH.contains(&label) {
                    assert_eq!(spanish_label, label, "`{name}` `{id}`");
                } else {
                    assert_ne!(spanish_label, label, "`{name}` `{id}` is not translated");
                }
                let others: Vec<&LanguageTag> = component
                    .languages
                    .keys()
                    .filter(|language| **language != spanish())
                    .collect();
                assert!(others.is_empty(), "`{name}` `{id}` has {others:?}");
            }
            assert!(labelled > 0, "`{name}` has no labels");
            assert_eq!(
                template.languages().into_iter().collect::<Vec<_>>(),
                [spanish()],
                "`{name}`"
            );
        }
    }

    /// Every page and folder of `desktop/` and `v-rising/` that has a name has
    /// a Spanish one that reads differently; a page without a name has none.
    #[test]
    fn every_bundled_name_speaks_spanish() {
        fn check(
            template: &str,
            place: &str,
            name: Option<&DisplayName>,
            names: &BTreeMap<LanguageTag, DisplayName>,
        ) {
            match name {
                None => assert!(
                    names.is_empty(),
                    "`{template}` {place} has no name but has {names:?}"
                ),
                Some(name) => {
                    let spanish_name = match names.get(&spanish()) {
                        Some(spanish_name) => spanish_name,
                        None => panic!("`{template}` {place} has no Spanish name"),
                    };
                    assert_ne!(spanish_name, name, "`{template}` {place} is not translated");
                    assert_eq!(names.len(), 1, "`{template}` {place} has {names:?}");
                }
            }
        }
        let mut named = 0;
        for template_name in ["desktop/", "v-rising/"] {
            let template = load_bundled(template_name);
            let pages = template.pages().iter().map(|page| (page, String::new()));
            let folder_pages = template.folders().iter().flat_map(|folder| {
                folder
                    .pages()
                    .iter()
                    .map(move |page| (page, format!(" of folder `{}`", folder.id().as_str())))
            });
            for (page, of) in pages.chain(folder_pages) {
                let place = format!("page `{}`{of}", page.id().as_str());
                named += usize::from(page.name().is_some());
                check(template_name, &place, page.name(), page.names());
            }
            for folder in template.folders() {
                let place = format!("folder `{}`", folder.id().as_str());
                named += usize::from(folder.name().is_some());
                check(template_name, &place, folder.name(), folder.names());
            }
        }
        // `desktop/`: the pages `media` and `system`; `v-rising/`: two
        // pages, three folders and the page of each.
        assert_eq!(named, 10);
    }

    /// What a button does and where it is, and its languages, without how it
    /// looks.
    type ButtonPlan = (
        ComponentId,
        ComponentPosition,
        Option<Action>,
        Option<plinth_domain::Show>,
        Option<String>,
        BTreeMap<LanguageTag, LanguageEntry>,
    );

    /// The buttons of each page, the root's and then each folder's, then
    /// those of the sidebar.
    fn button_plans(template: &Template) -> Vec<Vec<ButtonPlan>> {
        let plan = |components: &[plinth_domain::Component]| -> Vec<ButtonPlan> {
            components
                .iter()
                .map(|c| {
                    (
                        c.id.clone(),
                        c.position,
                        c.action.clone(),
                        c.show.clone(),
                        c.visual.label.clone(),
                        c.languages.clone(),
                    )
                })
                .collect()
        };
        template
            .containers()
            .map(|container| plan(container.components()))
            .collect()
    }

    #[test]
    fn the_fallback_is_the_desktop_without_icons() {
        let source =
            FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap();
        let fallback = match source.load_str(DESKTOP_FALLBACK_TEMPLATE) {
            Ok(template) => template,
            Err(error) => panic!("the fallback must load as a single file: {}", error.0),
        };
        let desktop = load_desktop();
        assert_eq!(button_plans(&fallback), button_plans(&desktop));
        let names = |template: &Template| -> Vec<_> {
            template
                .pages()
                .iter()
                .map(|page| {
                    (
                        page.id().clone(),
                        page.name().cloned(),
                        page.names().clone(),
                    )
                })
                .collect()
        };
        assert_eq!(names(&fallback), names(&desktop));
        assert_eq!(fallback.metadata().game, desktop.metadata().game);
        assert!(fallback.images().is_empty());
        let components = fallback
            .pages()
            .iter()
            .flat_map(|page| page.components())
            .chain(&fallback.sidebar().components);
        for component in components {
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

        let follow = follow_displays(
            &full_screen_on(DISPLAY2),
            &monitors,
            &folders,
            None,
            KeySize::Small,
        );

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

        let follow = follow_displays(
            &full_screen_on(DISPLAY2),
            &monitors,
            &folders,
            None,
            KeySize::Small,
        );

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
        // Twenty columns: 20·64 + 19·8 + 2·12 = 1456px with `Small` keys,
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
                KeySize::Small,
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
        std::fs::write(builtin.join("wow-default-keys.yaml"), &ten).unwrap();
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
            KeySize::Small,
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
}
