//! Which template the panel opens with, and the templates the binary brings
//! to seed the user's folder.

use plinth_application::GameKeybindProvider;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;

use crate::panel::{PANEL_SIZE, WOW_DEFAULT_KEYS_TEMPLATE, WOW_DEMO_TEMPLATE};

/// Written into the templates folder the first time it is created.
pub const BUNDLED_TEMPLATES: &[(&str, &str)] = &[
    ("wow-default-keys.yaml", WOW_DEFAULT_KEYS_TEMPLATE),
    ("wow-demo.yaml", WOW_DEMO_TEMPLATE),
];

/// The folder template to open when the user has not chosen one.
pub const DEFAULT_TEMPLATE_NAME: &str = "wow-default-keys.yaml";

/// The template to open: its name in the folder (`None` for the embedded
/// fallback) and what was read for it.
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

/// Tries the last chosen template, then the default one, from the folder; the
/// first one that reads and loads wins. If none does, the embedded default
/// opens, so the panel always starts.
pub fn pick_startup_template(
    dir: &TemplateDir,
    last: Option<&str>,
    package_loads: impl Fn(&TemplatePackage) -> bool,
) -> StartupTemplate {
    let candidates = last
        .into_iter()
        .chain(std::iter::once(DEFAULT_TEMPLATE_NAME));
    for name in candidates {
        if let Ok(package) = dir.read(name) {
            if package_loads(&package) {
                return StartupTemplate {
                    name: Some(name.to_string()),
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
    use crate::panel::WOW_PHASE1_TEMPLATE;
    use std::path::PathBuf;

    fn temp_root(test: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("plinth-startup-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// A seeded folder plus extra files.
    fn folder(test: &str, extra: &[(&str, &str)]) -> (PathBuf, TemplateDir) {
        let root = temp_root(test);
        let dir = TemplateDir::new(root.clone());
        dir.seed(BUNDLED_TEMPLATES).unwrap();
        for (name, yaml) in extra {
            std::fs::write(root.join(name), yaml).unwrap();
        }
        (root, dir)
    }

    #[test]
    fn last_template_wins_when_it_loads() {
        let (root, dir) = folder("last-wins", &[]);
        let picked = pick_startup_template(&dir, Some("wow-demo.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some("wow-demo.yaml"));
        assert_eq!(picked.package.yaml, WOW_DEMO_TEMPLATE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_missing() {
        let (root, dir) = folder("last-missing", &[]);
        let picked = pick_startup_template(&dir, Some("gone.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_NAME));
        assert_eq!(
            picked.package,
            TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_when_last_is_invalid() {
        let (root, dir) = folder("last-invalid", &[("broken.yaml", "pages: nope\n")]);
        let picked = pick_startup_template(&dir, Some("broken.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_NAME));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_default_without_a_last_template() {
        let (root, dir) = folder("no-last", &[]);
        let picked = pick_startup_template(&dir, None, loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_NAME));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn falls_back_to_the_embedded_default() {
        let root = temp_root("embedded");
        std::fs::create_dir_all(&root).unwrap();
        let dir = TemplateDir::new(root.clone());
        let picked = pick_startup_template(&dir, Some("wow-demo.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name, None);
        assert_eq!(
            picked.package,
            TemplatePackage::single_file(WOW_DEFAULT_KEYS_TEMPLATE)
        );
        let _ = std::fs::remove_dir_all(root);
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
        for (name, yaml) in BUNDLED_TEMPLATES {
            assert!(
                loads_with_wow_catalog(&TemplatePackage::single_file(*yaml)),
                "`{name}` must load"
            );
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

        let (root, dir) = folder("does-not-fit", &[("wide.yaml", &wide)]);
        let picked = pick_startup_template(&dir, Some("wide.yaml"), loads_with_wow_catalog);
        assert_eq!(picked.name.as_deref(), Some(DEFAULT_TEMPLATE_NAME));
        let _ = std::fs::remove_dir_all(root);
    }
}
