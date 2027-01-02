//! The reference templates, in `tests/reference/`: the living reference of
//! the template format. Every one of them has to load and fit the panel.
//! While the format is in development they are rewritten whenever the format
//! changes on purpose (see `docs/templates.md`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use plinth_application::GameKeybindProvider;
use plinth_domain::{
    contrast_failures, Action, AfterPress, AppAction, Component, GridSize, ImageKind, ImageOrigin,
    ImageRef, KeyChord, KeyMacro, NavIntent, PageTransition, PressEffect, ScanCode, Sequence, Step,
    Template, ViewKey,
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

/// Whether the entry `name` of the corpus is drawn with a theme and pictures of its own: the
/// reference template of a theme, `theme-<name>`, `niebla`, one for a game, or `contraband-dev`, one
/// for an application.
fn is_designed(name: &str) -> bool {
    let name = name.trim_end_matches('/');
    name.starts_with("theme-") || ["niebla", "contraband-dev"].contains(&name)
}

fn source() -> FsTemplateSource {
    FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap()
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
        "niebla/",
        "contraband-dev/",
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
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e));
        template
            .check_fit(PANEL_SIZE)
            .unwrap_or_else(|e| panic!("{name} no longer fits the panel: {e}"));
    }
}

/// The YAML code blocks of `markdown`, each without its fences.
fn yaml_blocks(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    // The language of the open block, and its lines so far.
    let mut open: Option<(String, String)> = None;
    for line in markdown.lines() {
        match (line.trim_start().strip_prefix("```"), &mut open) {
            (Some(language), None) => {
                open = Some((language.trim().to_lowercase(), String::new()));
            }
            (Some(_), Some(_)) => {
                let (language, text) = open.take().unwrap();
                if language == "yaml" || language == "yml" {
                    blocks.push(text);
                }
            }
            (None, Some((_, text))) => {
                text.push_str(line);
                text.push('\n');
            }
            (None, None) => {}
        }
    }
    assert!(open.is_none(), "a code block is never closed");
    blocks
}

/// The first template `docs/your-templates.md` explains, its only YAML, works as it is: copied into
/// a file, it loads and fits the panel.
#[test]
fn the_first_template_of_the_docs_loads() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/your-templates.md");
    let markdown = std::fs::read_to_string(&page)
        .unwrap_or_else(|e| panic!("{} cannot be read: {e}", page.display()));
    let blocks = yaml_blocks(&markdown);
    assert_eq!(blocks.len(), 1, "not one YAML block: {blocks:#?}");
    let template = source()
        .load_str(&blocks[0])
        .unwrap_or_else(|e| panic!("the first template of the docs does not load: {}", e));
    template
        .check_fit(PANEL_SIZE)
        .unwrap_or_else(|e| panic!("the first template of the docs does not fit the panel: {e}"));
}

/// The reference template of each theme, a folder `theme-<name>/`, `niebla/` and `contraband-dev/`
/// meet every contrast pair: the theme's own colours, and whatever the template writes over them.
#[test]
fn theme_reference_templates_have_no_contrast_failures() {
    let dir = corpus();
    let source = source();
    let themed: Vec<String> = dir
        .list()
        .unwrap()
        .into_iter()
        .filter(|name| is_designed(name))
        .collect();
    assert!(
        themed.iter().any(|name| name.starts_with("theme-")),
        "the corpus has no theme reference template"
    );
    for designed in ["niebla/", "contraband-dev/"] {
        assert!(
            themed.iter().any(|name| name == designed),
            "the corpus has no `{designed}`"
        );
    }
    for name in &themed {
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e));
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
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        source()
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e))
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

/// `niebla/`, a template for a game.
fn niebla() -> Template {
    let package = corpus()
        .read("niebla/")
        .unwrap_or_else(|e| panic!("niebla/ cannot be read: {}", e));
    source()
        .load_package(&package)
        .unwrap_or_else(|e| panic!("niebla/ no longer loads: {}", e))
}

/// The component of `template` with the id `id`.
fn component<'a>(template: &'a Template, id: &str) -> &'a Component {
    template
        .components()
        .find(|component| component.id.as_str() == id)
        .unwrap_or_else(|| panic!("no component `{id}`"))
}

/// `niebla` is for Enshrouded, which its metadata says and its name does not: its keys, over
/// the theme `cristal`, are in English, and its fog and its bonfire move.
#[test]
fn niebla_is_the_enshrouded_template() {
    let template = niebla();
    assert_eq!(template.metadata().game, "Enshrouded");
    assert_eq!(template.theme_name().to_string(), "cristal");

    let labels: Vec<Option<&str>> = template
        .components()
        .map(|component| component.visual.label.as_deref())
        .collect();
    assert_eq!(
        labels,
        [
            "Return to base",
            "Map",
            "Journal",
            "Crafting",
            "Backpack",
            "Character",
            "Skills",
            "{value}",
            "Lock",
            "Switch side",
            "Quit",
        ]
        .map(Some)
    );
    let return_to_base = component(&template, "return_to_base");
    assert_eq!(
        return_to_base.visual.sublabel.as_deref(),
        Some("To the last altar")
    );
    let hidden: Vec<&str> = template
        .components()
        .filter(|component| component.visual.hide_label)
        .map(|component| component.id.as_str())
        .collect();
    assert_eq!(
        hidden,
        ["lock", "switch_side"],
        "the keys with only an icon"
    );

    let background = template.panel_background().expect("no panel background");
    assert!(
        template.images()[background.0].animated,
        "the background does not move"
    );
    let bonfire = return_to_base
        .visual
        .image
        .expect("`return_to_base` has no image");
    assert_ne!(bonfire, background, "the bonfire is the background");
    assert!(
        template.images()[bonfire.0].animated,
        "the image of `return_to_base` does not move"
    );
}

/// The keys of the game, by their scancodes: each key of `niebla` taps its own, and
/// `return_to_base` opens the map, waits for it and holds the key that travels.
#[test]
fn niebla_sends_the_keys_of_the_game() {
    const M: u16 = 50;
    const J: u16 = 36;
    const V: u16 = 47;
    const B: u16 = 48;
    const N: u16 = 49;
    const H: u16 = 35;
    const R: u16 = 19;
    let key = |code: u16| KeyMacro::new(vec![KeyChord::single(ScanCode::new(code))]).unwrap();

    let template = niebla();
    for (id, code) in [
        ("map", M),
        ("journal", J),
        ("crafting", V),
        ("backpack", B),
        ("character", N),
        ("skills", H),
    ] {
        assert_eq!(
            component(&template, id).action,
            Some(Action::Keys(key(code))),
            "`{id}`"
        );
    }
    let travel = Sequence::new(vec![
        Step::Keys {
            keys: key(M),
            hold: Duration::ZERO,
        },
        Step::Wait(Duration::from_millis(2000)),
        Step::Keys {
            keys: key(R),
            hold: Duration::from_millis(900),
        },
    ])
    .unwrap();
    assert_eq!(
        component(&template, "return_to_base").action,
        Some(Action::Sequence(travel))
    );
}

/// Whoever opens `niebla/template.yaml` reads in its comments that it is a fan's and not the
/// game's.
#[test]
fn niebla_says_it_is_unofficial() {
    let package = corpus()
        .read("niebla/")
        .unwrap_or_else(|e| panic!("niebla/ cannot be read: {}", e));
    // One line of text, however the comment is wrapped.
    let comments = package
        .yaml
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('#'))
        .flat_map(str::split_whitespace)
        .collect::<Vec<&str>>()
        .join(" ");
    let notice = "Unofficial fan template, free, not affiliated with or endorsed by Keen Games. \
                  Enshrouded is a trademark of Keen Games GmbH. All the drawings are original.";
    assert!(comments.contains(notice), "not in {comments:?}");
}

/// Every SVG under `folder`, in its own folders too.
fn svgs_under(folder: &Path) -> Vec<PathBuf> {
    let mut svgs = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            svgs.extend(svgs_under(&path));
        } else if path.extension().is_some_and(|ext| ext == "svg") {
            svgs.push(path);
        }
    }
    svgs
}

/// The pictures of the theme reference templates, of `niebla` and of `contraband-dev` are plain drawings: no text, no
/// script, no embedded image and no external reference. The validation of a template's images only
/// checks an SVG's namespace and size, so this is where what one holds is checked.
#[test]
fn reference_svgs_are_plain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("reference");
    let mut svgs = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let folder = entry.unwrap().path();
        let designed = folder
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_designed);
        if designed && folder.is_dir() {
            svgs.extend(svgs_under(&folder));
        }
    }
    let of = |folder: &str| {
        svgs.iter()
            .filter(|path| path.strip_prefix(&root).unwrap().starts_with(folder))
            .count()
    };
    assert!(
        of("theme-arte") > 0,
        "no SVG of a theme reference template is read"
    );
    // One for each key but the clock and `return_to_base`, whose picture is a WebP.
    assert_eq!(of("niebla/images"), 6, "the SVGs of `niebla/images/`");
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
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        let template = source
            .load_package(&package)
            .unwrap_or_else(|e| panic!("{name} no longer loads: {}", e));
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
