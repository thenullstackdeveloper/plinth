//! Which template the panel opens with, and the two folders templates are
//! read from: the built-in ones installed next to the executable, and the
//! user's own.

use plinth_application::{GameKeybindProvider, TemplateError};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;

use crate::panel::{PANEL_SIZE, WOW_DEFAULT_KEYS_TEMPLATE};

/// Starts the key of a built-in template; the key of a user template is its
/// bare name in the folder. A name never holds `:`, so the two never clash.
pub const BUILTIN_PREFIX: &str = "builtin:";

/// The template to open when the user has not chosen one, or theirs fails.
pub const DEFAULT_TEMPLATE_KEY: &str = "builtin:wow-default-keys.yaml";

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
/// included, or does not fit the panel window: the loader's message or
/// `check_fit`'s, as the error card shows it.
pub fn check_with_wow_catalog(package: &TemplatePackage) -> Result<(), String> {
    let source =
        FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).map_err(|e| e.0)?;
    let template = source.load_package(package).map_err(|e| e.0)?;
    template.check_fit(PANEL_SIZE).map_err(|e| e.to_string())
}

/// Whether `package` loads as a template against the WoW catalog, images
/// included, and fits the panel window.
pub fn loads_with_wow_catalog(package: &TemplatePackage) -> bool {
    check_with_wow_catalog(package).is_ok()
}

/// Tries the last chosen template, then the default built-in one; the
/// first one that reads and loads wins. If none does, the embedded default
/// opens, so the panel always starts.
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
        package: TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{WOW_DEMO_TEMPLATE, WOW_PHASE1_TEMPLATE};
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

    /// Two folders of their own: `builtin/`, with the two built-in templates,
    /// and `user/`, with `user_files` (`(name, yaml)`).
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
        let picked = pick_startup_template(
            &folders,
            Some("builtin:wow-demo.yaml"),
            loads_with_wow_catalog,
        );
        assert_eq!(picked.name.as_deref(), Some("builtin:wow-demo.yaml"));
        assert_eq!(picked.package.yaml, WOW_DEMO_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_old_last_template_opens_the_user_copy() {
        // A copy left in the user's folder by an earlier Plinth, edited since.
        let (root, folders) = folders("old-last", &[("wow-default-keys.yaml", WOW_DEMO_TEMPLATE)]);
        let picked = pick_startup_template(
            &folders,
            Some("wow-default-keys.yaml"),
            loads_with_wow_catalog,
        );
        assert_eq!(picked.name.as_deref(), Some("wow-default-keys.yaml"));
        assert_eq!(picked.package.yaml, WOW_DEMO_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_missing() {
        let (root, folders) = folders("last-missing", &[]);
        let picked = pick_startup_template(&folders, Some("gone.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_KEY));
        assert_eq!(
            picked.name.as_deref(),
            Some("builtin:wow-default-keys.yaml")
        );
        assert_eq!(
            picked.package,
            TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_invalid() {
        let (root, folders) = folders("last-invalid", &[("broken.yaml", "pages: nope\n")]);
        let picked = pick_startup_template(&folders, Some("broken.yaml"), loads_with_wow_catalog);
        assert_eq!(
            picked.name.as_deref(),
            Some("builtin:wow-default-keys.yaml")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_without_a_last_template() {
        let (root, folders) = folders("no-last", &[]);
        let picked = pick_startup_template(&folders, None, loads_with_wow_catalog);
        assert_eq!(
            picked.name.as_deref(),
            Some("builtin:wow-default-keys.yaml")
        );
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
        let picked = pick_startup_template(
            &folders,
            Some("builtin:wow-demo.yaml"),
            loads_with_wow_catalog,
        );
        assert_eq!(picked.name, None);
        assert_eq!(
            picked.package,
            TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_embedded_default_is_the_shipped_file() {
        let dir = shipped_dir();
        assert_eq!(
            dir.list().unwrap(),
            vec!["wow-default-keys.yaml", "wow-demo.yaml"]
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
            assert!(loads_with_wow_catalog(&package), "`{name}` must load");
        }
        assert!(!loads_with_wow_catalog(&TemplatePackage::single_file(
            "pages: nope\n"
        )));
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

    /// A template of one page with `buttons` (component lines) and an empty
    /// sidebar.
    fn one_page_template(buttons: &str) -> String {
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - components:\n{buttons}sidebar: {{ default_side: right, components: [] }}\n"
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
            check_with_wow_catalog(&TemplatePackage::single_file(shared)),
            Err("components `a` and `b` share a cell on page 0".to_string())
        );
        assert_eq!(
            check_with_wow_catalog(&TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE)),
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
            check_with_wow_catalog(&TemplatePackage::single_file(wide)),
            Err(fit_error)
        );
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
        assert!(!loads_with_wow_catalog(&TemplatePackage::single_file(
            wide.as_str()
        )));

        let (root, folders) = folders("does-not-fit", &[("wide.yaml", &wide)]);
        let picked = pick_startup_template(&folders, Some("wide.yaml"), loads_with_wow_catalog);
        assert_eq!(
            picked.name.as_deref(),
            Some("builtin:wow-default-keys.yaml")
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
