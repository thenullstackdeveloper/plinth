//! The reference templates, in `tests/reference/`: the living reference of
//! the template format. Every one of them has to load and fit the panel.
//! While the format is in development they are rewritten whenever the format
//! changes on purpose (see `docs/templates.md`).

use std::path::PathBuf;

use plinth_application::GameKeybindProvider;
use plinth_domain::{
    contrast_failures, Action, AfterPress, AppAction, Component, GridSize, ImageKind, ImageOrigin,
    ImageRef, NavIntent, PageTransition, PressEffect, Template, ViewKey,
};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::strict_yaml;
use plinth_infra::template_dir::TemplateDir;
use plinth_infra::template_fs::FsTemplateSource;
use plinth_tauri_lib::panel::PANEL_SIZE;

fn corpus() -> TemplateDir {
    TemplateDir::new(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("reference"),
    )
}

fn source() -> FsTemplateSource {
    FsTemplateSource::new(StaticKeybindProvider::wow_defaults().catalog()).unwrap()
}

#[test]
fn every_reference_template_loads_and_fits() {
    let dir = corpus();
    let names = dir.list().unwrap();
    assert!(
        names.len() >= 2,
        "the corpus has {} templates: {names:?}",
        names.len()
    );
    for expected in [
        "full/",
        "minimal.yaml",
        "theme-neon/",
        "theme-mosaico/",
        "theme-continuo/",
        "theme-arte/",
        "theme-cristal/",
        "theme-cristal-motion/",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected} is not in {names:?}"
        );
    }
    let source = source();
    for name in &names {
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e.0));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e.0));
        template
            .check_fit(PANEL_SIZE)
            .unwrap_or_else(|e| panic!("{name} no longer fits the panel: {e}"));
    }
}

/// The reference template of each theme, a folder `theme-<name>/`, meets every contrast pair:
/// the theme's own colours, and whatever the template writes over them.
#[test]
fn theme_reference_templates_have_no_contrast_failures() {
    let dir = corpus();
    let source = source();
    let themed: Vec<String> = dir
        .list()
        .unwrap()
        .into_iter()
        .filter(|name| name.starts_with("theme-"))
        .collect();
    assert!(
        !themed.is_empty(),
        "the corpus has no theme reference template"
    );
    for name in &themed {
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e.0));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e.0));
        let failures = contrast_failures(&template);
        assert!(failures.is_empty(), "{name}: {failures:#?}");
    }
}

/// The reference template of `continuo` draws one picture behind the whole panel: a panel
/// background, no page with a background of its own, and two pages to change between.
#[test]
fn the_continuo_reference_uses_the_panel_background() {
    let package = corpus().read("theme-continuo/").unwrap();
    let template = source().load_package(&package).unwrap();
    assert!(template.panel_background().is_some(), "no panel background");
    assert_eq!(template.pages().len(), 2, "not two pages");
    for page in template.pages() {
        let view = ViewKey::root(page.id().clone());
        assert_eq!(
            template.page_background(&view),
            None,
            "the page `{}` has a background of its own",
            page.id()
        );
    }
}

/// The reference template of `arte` frames every key with one picture: every button of its
/// pages has an `image` and an `icon` over it, every `image` is the same, and the template reads
/// one file of its folder, the frame, however many keys show it.
#[test]
fn the_arte_reference_frames_every_key_with_one_image() {
    let package = corpus().read("theme-arte/").unwrap();
    let template = source().load_package(&package).unwrap();
    let buttons: Vec<&Component> = template
        .pages()
        .iter()
        .flat_map(|page| page.components())
        .collect();
    assert!(!buttons.is_empty(), "no page has a button");
    for button in &buttons {
        assert!(
            button.visual.image.is_some(),
            "`{}` has no image",
            button.id.as_str()
        );
        assert!(
            button.visual.icon.is_some(),
            "`{}` has no icon",
            button.id.as_str()
        );
    }
    let frame = buttons[0].visual.image;
    for button in &buttons {
        assert_eq!(
            button.visual.image,
            frame,
            "`{}` has another image than `{}`",
            button.id.as_str(),
            buttons[0].id.as_str()
        );
    }
    let files: Vec<&ImageOrigin> = template
        .images()
        .iter()
        .map(|image| &image.origin)
        .filter(|origin| matches!(origin, ImageOrigin::File(_)))
        .collect();
    assert_eq!(files.len(), 1, "not one image from a file: {files:?}");
}

/// The reference template of `cristal` lays glass keys over one picture across the panel: a
/// panel background, readings that show a value with its name in a `sublabel` under it, and a
/// key with a tone and an icon, so its tinted chip shows.
#[test]
fn the_cristal_reference_shows_readings_with_sublabels() {
    let package = corpus().read("theme-cristal/").unwrap();
    let template = source().load_package(&package).unwrap();
    assert!(template.panel_background().is_some(), "no panel background");
    let buttons: Vec<&Component> = template
        .pages()
        .iter()
        .flat_map(|page| page.components())
        .collect();
    let readings = buttons
        .iter()
        .filter(|button| button.show.is_some() && button.visual.sublabel.is_some())
        .count();
    assert!(
        readings >= 3,
        "{readings} buttons show a value with a sublabel, not three"
    );
    assert!(
        buttons
            .iter()
            .any(|button| button.tone.is_some() && button.visual.icon.is_some()),
        "no button has a tone and an icon"
    );
}

/// `theme-cristal-motion` is `theme-cristal` with a picture that moves behind the panel: the
/// pages, the keys, the sidebar, the grid and the theme are the same.
#[test]
fn the_moving_cristal_is_cristal_with_another_background() {
    let load = |name: &str| {
        let package = corpus()
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e.0));
        source()
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e.0))
    };
    let still = load("theme-cristal/");
    let moving = load("theme-cristal-motion/");

    assert_eq!(moving.pages(), still.pages(), "the pages differ");
    let grids = |template: &Template| -> Vec<GridSize> {
        template
            .pages()
            .iter()
            .map(|page| page.grid_size())
            .collect()
    };
    assert_eq!(grids(&moving), grids(&still), "the grids differ");
    assert_eq!(moving.folders(), still.folders(), "the folders differ");
    assert_eq!(moving.sidebar(), still.sidebar(), "the sidebars differ");
    assert_eq!(moving.theme_name(), still.theme_name());
    assert_eq!(moving.theme(), still.theme(), "the themes differ");
    assert_eq!(moving.effects(), still.effects(), "the effects differ");

    let background = |template: &Template| {
        let image = template.panel_background().expect("no panel background");
        template.images()[image.0].clone()
    };
    let (picture, animation) = (background(&still), background(&moving));
    assert_ne!(animation.origin, picture.origin, "the same background");
    assert!(!picture.animated, "the background of `theme-cristal` moves");
    assert!(
        animation.animated,
        "the background of `theme-cristal-motion` does not move"
    );
    // A component points at its icon by its place among the images, so the others are the same.
    let others = |template: &Template| -> Vec<ImageOrigin> {
        let background = template.panel_background().unwrap().0;
        template
            .images()
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != background)
            .map(|(_, image)| image.origin.clone())
            .collect()
    };
    assert_eq!(others(&moving), others(&still), "the icons differ");
}

/// The pictures of the theme reference templates are plain drawings: no text, no script, no
/// embedded image and no external reference. The validation of a template's images only checks
/// an SVG's namespace and size, so this is where what one holds is checked.
#[test]
fn reference_svgs_are_plain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("reference");
    let mut svgs = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let folder = entry.unwrap().path();
        let themed = folder
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("theme-"));
        if !themed || !folder.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "svg") {
                svgs.push(path);
            }
        }
    }
    assert!(!svgs.is_empty(), "no theme reference template has an SVG");
    for path in &svgs {
        let svg = std::fs::read_to_string(path).unwrap();
        for forbidden in ["<text", "<script", "<image", "href=\"http"] {
            assert!(
                !svg.contains(forbidden),
                "{} holds `{forbidden}`",
                path.display()
            );
        }
    }
}

#[test]
fn the_containers_hold_every_reference_component_in_order() {
    let dir = corpus();
    let source = source();
    for name in &dir.list().unwrap() {
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e.0));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e.0));
        // The walk written out here as the oracle: the root's pages, then
        // each folder's pages, then the sidebar.
        let folder_pages = template.folders().iter().flat_map(|f| f.pages());
        let expected: Vec<&str> = template
            .pages()
            .iter()
            .chain(folder_pages.clone())
            .flat_map(|p| p.components())
            .chain(template.sidebar().components.iter())
            .map(|c| c.id.as_str())
            .collect();
        let walked: Vec<&str> = template.components().map(|c| c.id.as_str()).collect();
        assert_eq!(walked, expected, "{name}: the components are not in order");
        assert_eq!(
            template.containers().count(),
            template.page_count() + folder_pages.count() + 1,
            "{name}: not one container per page, of the root and of every folder, plus the sidebar"
        );
    }
}

#[test]
fn the_full_reference_template_uses_every_feature() {
    let package = corpus().read("full/").unwrap();
    let template = source().load_package(&package).unwrap();
    let components: Vec<&Component> = template.components().collect();

    let images: Vec<ImageRef> = components.iter().filter_map(|c| c.visual.image).collect();
    let icons: Vec<ImageRef> = components.iter().filter_map(|c| c.visual.icon).collect();
    assert!(!images.is_empty(), "no button has an image");
    assert!(!icons.is_empty(), "no button has an icon");
    assert!(
        images
            .iter()
            .chain(&icons)
            .any(|image| template.images()[image.0].kind == ImageKind::Webp),
        "neither an image nor an icon is a WebP"
    );
    assert!(
        components.iter().any(|c| c.visual.hide_label),
        "no button hides its label"
    );
    assert!(
        components.iter().any(|c| !c.style.is_empty()),
        "no button has a style"
    );
    assert!(
        components
            .iter()
            .any(|c| c.position.row_span > 1 || c.position.col_span > 1),
        "no button spans more than one cell"
    );

    let effects = template.effects();
    assert_ne!(effects.page_transition, PageTransition::Slide);
    assert_ne!(effects.press, PressEffect::Lighten);

    // A folder, with an `after_press` other than the default, and the ways
    // in and out of it.
    assert!(!template.folders().is_empty(), "no folder");
    assert!(
        template
            .folders()
            .iter()
            .any(|f| f.after_press() != AfterPress::default()),
        "every folder closes after a press, the default"
    );
    let navigates = |wanted: fn(&NavIntent) -> bool| {
        components.iter().any(
            |c| matches!(&c.action, Some(Action::App(AppAction::Navigate(intent))) if wanted(intent)),
        )
    };
    assert!(
        navigates(|i| matches!(i, NavIntent::OpenFolder(_))),
        "no button opens a folder"
    );
    assert!(navigates(|i| *i == NavIntent::Back), "no `app.back`");
    assert!(navigates(|i| *i == NavIntent::Home), "no `app.home`");

    // The two settings a button changes: the sidebar's side and the mouse
    // guard.
    let does = |wanted: AppAction| {
        components
            .iter()
            .any(|c| c.action == Some(Action::App(wanted.clone())))
    };
    assert!(
        does(AppAction::SwitchSidebarSide),
        "no `app.switch_sidebar`"
    );
    assert!(
        does(AppAction::ToggleMouseGuard),
        "no `app.toggle_mouse_guard`"
    );

    // A default background, a page with its own, and a page that shows the
    // default.
    let doc = strict_yaml::from_str(&package.yaml).unwrap();
    assert!(doc.get("background").is_some(), "no default background");
    let own: Vec<bool> = doc["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|page| page.get("background").is_some())
        .collect();
    let with_own = own
        .iter()
        .position(|&has| has)
        .expect("no page has a background of its own");
    let with_default = own
        .iter()
        .position(|&has| !has)
        .expect("every page has its own background, so none shows the default");
    let view = |index: usize| ViewKey::root(template.pages()[index].id().clone());
    let default = template.page_background(&view(with_default));
    assert!(default.is_some(), "the default background is not shown");
    assert!(template.page_background(&view(with_own)).is_some());
    assert_ne!(template.page_background(&view(with_own)), default);
}
