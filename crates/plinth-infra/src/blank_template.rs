//! A template with nothing but what every one needs: a page with the time, and
//! a sidebar to leave a folder, lock the panel, let the mouse in and quit.

use plinth_domain::DisplayName;
use serde_json::Value;

/// What it has written, in the language of who makes it: the name of its page
/// and those of the buttons of its sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankWords<'a> {
    pub home: &'a str,
    pub back: &'a str,
    pub lock: &'a str,
    pub mouse: &'a str,
    pub quit: &'a str,
}

/// `text` between double quotes, as JSON writes it, which YAML reads the same.
/// The characters JSON leaves as they are and YAML refuses go by their number.
fn quoted(text: &str) -> String {
    let mut quoted = String::new();
    for c in Value::from(text).to_string().chars() {
        match c {
            '\u{7f}'..='\u{9f}' | '\u{fffe}' | '\u{ffff}' => {
                quoted.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => quoted.push(c),
        }
    }
    quoted
}

/// The text of a blank template called `title`, for `game`. Its page goes
/// without a name if `home` cannot be one, so that it always loads.
pub fn blank_template(title: &str, game: &str, words: &BlankWords<'_>) -> String {
    let name = match DisplayName::new(words.home) {
        Ok(name) => format!("\n    name: {}", quoted(name.as_str())),
        Err(_) => String::new(),
    };
    let [title, game] = [title, game].map(quoted);
    let [back, lock, mouse, quit] = [words.back, words.lock, words.mouse, words.quit].map(quoted);
    format!(
        r#"schema_version: "1"
metadata:
  name: {title}
  game: {game}
  version: "1"
  author: ""
grid: {{ rows: 2, cols: 5 }}
pages:
  - id: page_1{name}
    components:
      - {{ id: clock, position: {{ row: 0, col: 0 }}, label: "{{value}}", show: {{ source: clock }} }}
sidebar:
  default_side: right
  components:
    - {{ id: back, position: {{ row: 0, col: 0 }}, action: "app.back", label: {back}, icon: "lucide:arrow-left", hide_label: true }}
    - {{ id: lock, position: {{ row: 1, col: 0 }}, action: "app.toggle_lock", label: {lock}, icon: "lucide:lock", hide_label: true }}
    - {{ id: mouse, position: {{ row: 2, col: 0 }}, action: "app.toggle_mouse_guard", label: {mouse}, icon: "lucide:mouse-pointer-ban", hide_label: true }}
    - {{ id: quit, position: {{ row: 3, col: 0 }}, action: "app.quit", label: {quit} }}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use plinth_application::editing::{Cell, Change, EditAction, EditButton, Look, OnPanel, Place};
    use plinth_application::ports::KeySize;
    use plinth_application::GameKeybindProvider;
    use plinth_domain::{LanguageTag, PanelSize, Template};
    use serde_json::{json, Value};

    use crate::keybinds_static::StaticKeybindProvider;
    use crate::strict_yaml;
    use crate::template_dir::TemplatePackage;
    use crate::template_edit::{edited, open, Revision};
    use crate::template_fs::FsTemplateSource;
    use crate::template_head::{head_of, Titles};
    use crate::template_text::EditLanguages;

    /// The one Plinth starts with: the sidebar of a blank one has its buttons, without its pictures.
    const DESKTOP: &str =
        include_str!("../../plinth-tauri/bundled-templates/desktop/template.yaml");

    /// The panel as a window, the smallest every template has to fit.
    const WINDOW: PanelSize = PanelSize {
        width: 900,
        height: 300,
    };

    const LANGUAGES: [&str; 10] = [
        "en", "es", "pt-BR", "fr", "de", "pl", "ru", "zh-Hans", "ja", "ko",
    ];

    const ENGLISH: BlankWords<'static> = BlankWords {
        home: "Home",
        back: "Back",
        lock: "Lock",
        mouse: "Mouse",
        quit: "Quit",
    };

    fn said(yaml: &str) -> Value {
        strict_yaml::from_str(yaml).unwrap_or_else(|error| panic!("{error}\n{yaml}"))
    }

    fn load(yaml: &str) -> Template {
        FsTemplateSource::new(StaticKeybindProvider::none().catalog())
            .unwrap()
            .load_str(yaml)
            .unwrap_or_else(|error| panic!("{error}\n{yaml}"))
    }

    /// The sidebar of [`DESKTOP`], with its labels in `language` alone and nothing of how it looks: what
    /// it is drawn with are pictures of its folder.
    fn desktop_sidebar(language: &str) -> Value {
        let mut sidebar = said(DESKTOP)["sidebar"].take();
        for button in sidebar["components"].as_array_mut().unwrap() {
            let label = button["label"][language].take();
            assert!(label.is_string(), "{language}: {button}");
            button["label"] = label;
            for look in ["image", "style", "show", "hide_label"] {
                button.as_object_mut().unwrap().remove(look);
            }
        }
        sidebar
    }

    #[test]
    fn a_blank_one_loads_in_every_language() {
        for language in LANGUAGES {
            let sidebar = desktop_sidebar(language);
            let word = |at: usize| sidebar["components"][at]["label"].as_str().unwrap();
            let words = BlankWords {
                home: "Home",
                back: word(0),
                lock: word(1),
                mouse: word(2),
                quit: word(3),
            };
            // Without a game, the window sends an empty one.
            let yaml = blank_template("霧の谷 🐺", "", &words);
            load(&yaml);

            let said = said(&yaml);
            assert_eq!(said["schema_version"], "1", "{language}");
            let metadata = json!({ "name": "霧の谷 🐺", "game": "", "version": "1", "author": "" });
            assert_eq!(said["metadata"], metadata, "{language}");
            assert_eq!(said["grid"], json!({ "rows": 2, "cols": 5 }), "{language}");
            // One page, with the time as `desktop` shows it.
            let pages = said["pages"].as_array().unwrap();
            assert_eq!(pages.len(), 1, "{language}");
            assert_eq!(pages[0]["id"], "page_1", "{language}");
            let clock = json!([{
                "id": "clock", "position": { "row": 0, "col": 0 },
                "label": "{value}", "show": { "source": "clock" },
            }]);
            assert_eq!(pages[0]["components"], clock, "{language}");
            // And its four buttons: with an icon in place of the name, but the one that quits.
            let mut own = said["sidebar"].clone();
            let mut icons = Vec::new();
            for button in own["components"].as_array_mut().unwrap() {
                let button = button.as_object_mut().unwrap();
                icons.push(button.remove("icon"));
                let hidden = button.remove("hide_label");
                assert_eq!(hidden.is_some(), icons.last().unwrap().is_some());
            }
            assert_eq!(own, sidebar, "{language}");
            let lucide = |name: &str| Some(json!(format!("lucide:{name}")));
            let wanted = [
                lucide("arrow-left"),
                lucide("lock"),
                lucide("mouse-pointer-ban"),
                None,
            ];
            assert_eq!(icons, wanted, "{language}");
        }
    }

    #[test]
    fn its_page_has_a_name() {
        let name = |home: &str| {
            let yaml = blank_template("Mist", "", &BlankWords { home, ..ENGLISH });
            load(&yaml);
            said(&yaml)["pages"][0]["name"].take()
        };
        assert_eq!(name("Home"), "Home");
        assert_eq!(name(r#"The "\" page"#), r#"The "\" page"#);
        // Of the longest a page can have, and of one it cannot.
        assert_eq!(name(&"主".repeat(24)), "主".repeat(24));
        for home in ["主".repeat(25), " ".into(), "Ho\nme".into()] {
            assert_eq!(name(&home), Value::Null, "{home:?}");
        }
    }

    #[test]
    fn it_fits_the_window_with_every_key_size() {
        let template = load(&blank_template("Mist", "Enshrouded", &ENGLISH));
        for key in [KeySize::Small, KeySize::Medium, KeySize::Large] {
            let fits = template.check_fit_keys(WINDOW, key.px());
            assert_eq!(fits, Ok(()), "{key:?}");
        }
        // The page is measured whole: it says its size, and not only its clock.
        let narrow = PanelSize {
            width: 400,
            ..WINDOW
        };
        assert!(template
            .check_fit_keys(narrow, KeySize::Small.px())
            .is_err());
    }

    #[test]
    fn quotes_and_backslashes_in_the_title_are_safe() {
        for text in [
            r#"The "wolf" of \ the valley"#,
            r#"\"#,
            r#"""#,
            r"C:\new\table\x41",
            "it's: { a, [b] } # no comment",
            "- &one *two !three %four @five `six`",
            "null",
            "2",
            "{value}",
            "Tab\there",
        ] {
            // In every text it writes: a language may have them in its words.
            let words = BlankWords {
                home: text,
                back: text,
                lock: text,
                mouse: text,
                quit: text,
            };
            let yaml = blank_template(text, text, &words);
            load(&yaml);
            let head = head_of(&yaml);
            assert_eq!(head.title, Some(Titles::One(text.into())), "{text}");
            assert_eq!(head.game, text);
            let said = said(&yaml);
            let buttons = said["sidebar"]["components"].as_array().unwrap();
            assert_eq!(buttons.len(), 4, "{text}");
            for button in buttons {
                assert_eq!(button["label"], text);
            }
        }
    }

    #[test]
    fn the_characters_yaml_refuses_are_safe_too() {
        for c in [
            '\0', '\u{1b}', '\u{7f}', '\u{85}', '\u{9f}', '\u{2028}', '\u{feff}', '\u{ffff}',
        ] {
            let text = format!("Mi{c}st");
            let yaml = blank_template(&text, &text, &ENGLISH);
            load(&yaml);
            let metadata = said(&yaml)["metadata"].take();
            assert_eq!(metadata["name"], text, "{c:?}");
            assert_eq!(metadata["game"], text, "{c:?}");
        }
    }

    #[test]
    fn it_can_be_edited() {
        let yaml = blank_template("Mist", "", &ENGLISH);
        let languages = EditLanguages {
            texts: LanguageTag::parse("es").ok(),
            keys: None,
        };
        let opened = open(&TemplatePackage::single_file(&yaml), &languages).unwrap();
        assert_eq!(opened.read_only, None);
        let ids = opened.template.buttons.iter().map(|one| one.id.as_str());
        assert_eq!(
            ids.collect::<Vec<_>>(),
            ["clock", "back", "lock", "mouse", "quit"]
        );
        let page = Place::Page {
            folder: None,
            page: "page_1".into(),
        };
        let size = |page: &plinth_application::editing::EditPage| (page.rows, page.cols);
        assert_eq!(
            opened.template.pages.iter().map(size).collect::<Vec<_>>(),
            [(2, 5)]
        );

        // What the buttons and the row of a template do to one.
        let map = EditButton {
            id: "map".into(),
            place: page.clone(),
            cell: Cell {
                row: 1,
                col: 4,
                row_span: 1,
                col_span: 1,
            },
            label: "Map".into(),
            label_language: None,
            tap: Some(EditAction::Keys(vec!["m".into()])),
            long_press: None,
            double_tap: None,
            faces: Vec::new(),
            shows: false,
            reads: None,
            own_pace: false,
            widget: None,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            apart: Vec::new(),
            on_panel: OnPanel::default(),
        };
        let changes = [
            Change::Remove { id: "clock".into() },
            Change::Label {
                id: "lock".into(),
                face: None,
                text: Some("Close".into()),
                language: None,
            },
            Change::Add(map),
            Change::Grid {
                place: page,
                rows: 2,
                cols: 6,
            },
            Change::Title {
                text: "Fog".into(),
                language: None,
            },
            Change::Game("Palworld".into()),
        ];
        let after = edited(&Revision::new(&yaml), &changes, &languages).unwrap();
        load(&after);
        let head = head_of(&after);
        assert_eq!(head.title, Some(Titles::One("Fog".into())));
        assert_eq!(head.game, "Palworld");
        let (before, after) = (said(&yaml), said(&after));
        let buttons = after["pages"][0]["components"].as_array().unwrap();
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0]["id"], "map");
        assert_eq!(after["sidebar"]["components"][1]["label"], "Close");
        for same in [0, 2, 3] {
            let of = |all: &Value| all["sidebar"]["components"][same].clone();
            assert_eq!(of(&after), of(&before));
        }
        // Each change alone too: one of them could make room for another.
        for change in changes {
            let alone = [change];
            let after = edited(&Revision::new(&yaml), &alone, &languages);
            // Without its clock the page has no button, which no template can have.
            if !matches!(alone[0], Change::Remove { .. }) {
                load(&after.unwrap_or_else(|error| panic!("{alone:?}: {error:?}")));
            }
        }
    }
}
