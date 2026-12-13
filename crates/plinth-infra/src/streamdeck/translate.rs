//! [`translate`]: a profile as a template. The pages of `Pages.Pages`
//! become `page_1`, `page_2`… by their place in it, and each key a button
//! `<page>_r<row>_c<col>` in the same cell. A shortcut becomes `keys`; any
//! other action is left out, and so is a page left with nothing. Every
//! button left out or changed is a [`Note`], with its action as the profile
//! wrote it. The sidebar is always the same five buttons.

use serde_json::{json, Value};

use super::keys::hotkey_keys;
use super::model::{SdAction, SdOs, SdPage, SdPlaced, SdProfile};
use super::yaml::{
    to_yaml, ButtonYaml, GridYaml, ImportedFromYaml, MetadataYaml, PageYaml, PositionYaml,
    SidebarYaml, TemplateYaml,
};
use super::{ImportOptions, Note, NoteReason, ProfileError, Translation};

/// The action of a keyboard shortcut.
const HOTKEY: &str = "com.elgato.streamdeck.system.hotkey";

/// What the actions of the app itself start with; any other is a plugin's.
const BUILT_IN: &str = "com.elgato.streamdeck.";

/// The name of a profile that has none, and the template's author.
const STREAM_DECK: &str = "Stream Deck";

/// The longest template folder name a profile's name gives.
const MAX_FOLDER_CHARS: usize = 56;

/// The controller of a page's keys; any other is dials or a touch strip.
const KEYPAD: &str = "Keypad";

/// The sidebar of every imported template: id, label and action.
const SIDEBAR: [(&str, &str, &str); 5] = [
    ("side_back", "Back", "app.back"),
    ("side_home", "Home", "app.home"),
    ("side_lock", "Lock", "app.toggle_lock"),
    ("side_side", "Side", "app.switch_sidebar"),
    ("side_quit", "Quit", "app.quit"),
];

/// `profile` as a template for a panel that takes `options.max_rows` by
/// `options.max_cols` keys, or why it has nothing to import.
pub fn translate(
    profile: &SdProfile,
    options: &ImportOptions,
) -> Result<Translation, ProfileError> {
    let name = if profile.name.is_empty() {
        STREAM_DECK
    } else {
        profile.name.as_str()
    };
    let mut notes = Vec::new();
    let mut pages = Vec::new();
    for (index, page) in profile.pages.iter().enumerate() {
        let id = format!("page_{}", index + 1);
        let components = translate_page(&id, page, profile.os, &mut notes);
        if components.is_empty() {
            notes.push(page_note(&id, &page.name, NoteReason::EmptyPage));
        } else {
            pages.push(PageYaml { id, components });
        }
    }
    if let Some(default) = &profile.default_page {
        if has_actions(default) {
            notes.push(page_note(
                "profile",
                &default.name,
                NoteReason::DefaultPageIgnored,
            ));
        }
    }
    if pages.is_empty() {
        return Err(ProfileError::NothingToImport);
    }

    let (rows, cols) = profile_grid(profile);
    let template = TemplateYaml {
        schema_version: "1".into(),
        metadata: MetadataYaml {
            game: name.into(),
            version: "1".into(),
            author: STREAM_DECK.into(),
            imported_from: ImportedFromYaml {
                app: "streamdeck".into(),
                format: profile.version.clone(),
                profile: name.into(),
            },
        },
        grid: GridYaml {
            rows: rows.min(options.max_rows).max(1),
            cols: cols.min(options.max_cols).max(1),
        },
        pages,
        sidebar: SidebarYaml {
            default_side: "right".into(),
            components: SIDEBAR
                .iter()
                .zip(0u8..)
                .map(|(&(id, label, action), row)| ButtonYaml {
                    id: id.into(),
                    position: PositionYaml { row, col: 0 },
                    label: label.into(),
                    keys: None,
                    action: Some(action.into()),
                })
                .collect(),
        },
    };
    let buttons = template
        .pages
        .iter()
        .map(|page| page.components.len())
        .sum::<usize>();
    Ok(Translation {
        folder_name: folder_name(&profile.name),
        yaml: to_yaml(&template),
        images: Vec::new(),
        report_json: report_json(name, &profile.version, &notes),
        notes,
        launchers: Vec::new(),
        pages: u32::try_from(template.pages.len()).unwrap_or(u32::MAX),
        buttons: u32::try_from(buttons).unwrap_or(u32::MAX),
    })
}

/// The buttons of `page`, whose id is `id`, with a note in `notes` for
/// each key left out or changed, and one for each controller of dials or
/// of a touch strip that has actions.
fn translate_page(id: &str, page: &SdPage, os: SdOs, notes: &mut Vec<Note>) -> Vec<ButtonYaml> {
    let mut buttons = Vec::new();
    for controller in &page.controllers {
        if controller.kind != KEYPAD {
            if !controller.actions.is_empty() {
                notes.push(page_note(id, &controller.kind, NoteReason::Dial));
            }
            continue;
        }
        for placed in &controller.actions {
            match translate_key(id, placed, os) {
                Ok((button, changes)) => {
                    buttons.push(button);
                    notes.extend(changes);
                }
                Err(lost) => notes.push(*lost),
            }
        }
    }
    buttons
}

/// The button of the key `placed` on the page `page`, and the notes of
/// what changed in it; or the note of why it is left out.
fn translate_key(
    page: &str,
    placed: &SdPlaced,
    os: SdOs,
) -> Result<(ButtonYaml, Vec<Note>), Box<Note>> {
    let action = &placed.action;
    let uuid = action.uuid();
    let note = |title: &str, reason: NoteReason| Note {
        kind: reason.kind(),
        page: page.to_string(),
        position: Some((placed.row, placed.col)),
        title: title.to_string(),
        reason,
        action: Some(action.clone()),
    };
    let titled = title_of(action);
    let shown = titled.clone().unwrap_or_else(|| action.name().to_string());
    if uuid != HOTKEY {
        let reason = if uuid.is_empty() || uuid.starts_with(BUILT_IN) {
            NoteReason::Unsupported {
                action: uuid.to_string(),
            }
        } else {
            NoteReason::Plugin {
                plugin: plugin_name(action),
                action: uuid.to_string(),
            }
        };
        return Err(Box::new(note(&shown, reason)));
    }
    let slots = action.hotkeys();
    let first = slots.first().copied().unwrap_or_default();
    let chord = hotkey_keys(&first, os).map_err(|reason| Box::new(note(&shown, reason)))?;
    let label = titled.unwrap_or_else(|| chord.keys.clone());
    let mut changes = Vec::new();
    if slots.iter().skip(1).any(|slot| !slot.is_empty()) {
        changes.push(note(&label, NoteReason::ExtraHotkeys));
    }
    if let Some(original) = chord.cmd_became_ctrl {
        changes.push(note(&label, NoteReason::CmdBecameCtrl { original }));
    }
    let button = ButtonYaml {
        id: format!("{page}_r{}_c{}", placed.row, placed.col),
        position: PositionYaml {
            row: placed.row,
            col: placed.col,
        },
        label,
        keys: Some(chord.keys),
        action: None,
    };
    Ok((button, changes))
}

/// A note about a whole page, or a part of it, that has no cell.
fn page_note(page: &str, title: &str, reason: NoteReason) -> Note {
    Note {
        kind: reason.kind(),
        page: page.to_string(),
        position: None,
        title: title.to_string(),
        reason,
        action: None,
    }
}

/// The title of the action's first state, its lines and runs of spaces
/// each one space: `"Screen\n\n\n\nShot"` is `"Screen Shot"`. `None` when
/// it has none, or only spaces.
fn title_of(action: &SdAction) -> Option<String> {
    let title = action.first_state()?.title.as_deref()?;
    let joined = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!joined.is_empty()).then_some(joined)
}

/// The plugin an action belongs to: its name, or its UUID, or what the
/// action's UUID starts with.
fn plugin_name(action: &SdAction) -> String {
    let field = |key: &str| {
        action
            .plugin
            .as_ref()
            .and_then(|plugin| plugin.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    field("Name").or_else(|| field("UUID")).unwrap_or_else(|| {
        let uuid = action.uuid();
        uuid.rsplit_once('.')
            .map_or(uuid, |(plugin, _)| plugin)
            .to_string()
    })
}

/// Whether any controller of `page` has an action.
fn has_actions(page: &SdPage) -> bool {
    page.controllers.iter().any(|c| !c.actions.is_empty())
}

/// The keys of the profile's device, rows by columns: by its model, or the
/// last row and column its pages use.
fn profile_grid(profile: &SdProfile) -> (u8, u8) {
    match profile.device_model.as_str() {
        "20GAA9901" | "20GAA9902" | "20GBA9901" | "20GBL9901" => (3, 5),
        "20GAI9901" | "20GAI9902" => (2, 3),
        "20GAT9901" | "20GAT9902" => (4, 8),
        "20GBJ9901" | "20GBD9901" => (2, 4),
        "20GBX9901" => (4, 9),
        "VSD2/WiFi" | "VSD/WiFi" => (8, 8),
        _ => {
            let cells = profile
                .pages
                .iter()
                .chain(&profile.other_pages)
                .flat_map(|page| &page.controllers)
                .filter(|controller| controller.kind == KEYPAD)
                .flat_map(|controller| &controller.actions);
            cells.fold((1, 1), |(rows, cols), placed| {
                (
                    rows.max(placed.row.saturating_add(1)),
                    cols.max(placed.col.saturating_add(1)),
                )
            })
        }
    }
}

/// The template folder's name for a profile named `name`: only
/// `A-Z a-z 0-9 . _ -` and spaces, from its first letter or digit, at most
/// 56 characters; `Stream Deck` when nothing is left.
pub(crate) fn folder_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .skip_while(|c| !c.is_ascii_alphanumeric())
        .take(MAX_FOLDER_CHARS)
        .collect();
    if kept.is_empty() {
        STREAM_DECK.into()
    } else {
        kept
    }
}

/// `import-report.json`: the profile, its format and every note.
fn report_json(profile: &str, version: &str, notes: &[Note]) -> String {
    let notes: Vec<Value> = notes
        .iter()
        .map(|note| {
            json!({
                "kind": note.kind.as_str(),
                "page": note.page,
                "position": note.position.map(|(row, col)| format!("{row},{col}")),
                "title": note.title,
                "reason": note.reason.message(),
                "action": note.action.as_ref().map(|action| json!({
                    "UUID": action.uuid,
                    "Name": action.name,
                    "Plugin": action.plugin,
                    "Settings": action.settings,
                })),
            })
        })
        .collect();
    let report = json!({ "profile": profile, "version": version, "notes": notes });
    let mut text = serde_json::to_string_pretty(&report).expect("a report is JSON");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streamdeck::read_profile;
    use crate::streamdeck::testing::{
        action, hotkey, hotkey_on_windows, hotkey_slots, titled, with_plugin, with_settings,
        PageBuilder, ProfileBuilder, Slot,
    };
    use crate::streamdeck::NoteKind;

    const CTRL_C: i64 = 67;

    fn options() -> ImportOptions {
        ImportOptions {
            max_rows: 3,
            max_cols: 10,
            launchers: Vec::new(),
        }
    }

    fn translated(builder: ProfileBuilder) -> Translation {
        translate(&read_profile(&builder.build()).unwrap(), &options()).unwrap()
    }

    fn yaml(translation: &Translation) -> serde_yaml_ng::Value {
        serde_yaml_ng::from_str(&translation.yaml).unwrap()
    }

    fn report(translation: &Translation) -> Value {
        serde_json::from_str(&translation.report_json).unwrap()
    }

    /// The `(id, row, col, label, keys)` of each button of the page `page`.
    fn buttons(doc: &serde_yaml_ng::Value, page: usize) -> Vec<(String, u64, u64, String, String)> {
        doc["pages"][page]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["id"].as_str().unwrap().to_string(),
                    b["position"]["row"].as_u64().unwrap(),
                    b["position"]["col"].as_u64().unwrap(),
                    b["label"].as_str().unwrap().to_string(),
                    b["keys"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn reasons(translation: &Translation) -> Vec<NoteReason> {
        translation.notes.iter().map(|n| n.reason.clone()).collect()
    }

    #[test]
    fn shortcuts_on_two_pages_become_a_template() {
        let translation = translated(
            ProfileBuilder::v3()
                .name("MESH")
                .model("20GBA9901")
                .page(
                    PageBuilder::new()
                        .key(0, 0, titled(hotkey(Slot::qt(68)), "Dash"))
                        .key(4, 2, titled(hotkey(Slot::qt(69).ctrl()), "Use")),
                )
                .page(PageBuilder::new().key(2, 1, hotkey(Slot::qt(CTRL_C).ctrl()))),
        );
        let doc = yaml(&translation);
        assert_eq!(doc["schema_version"].as_str(), Some("1"));
        let metadata: serde_yaml_ng::Value = serde_yaml_ng::from_str(
            "{ game: MESH, version: '1', author: Stream Deck, \
               imported_from: { app: streamdeck, format: '3.0', profile: MESH } }",
        )
        .unwrap();
        assert_eq!(doc["metadata"], metadata);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(3));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(5));
        assert_eq!(doc["pages"][0]["id"].as_str(), Some("page_1"));
        assert_eq!(doc["pages"][1]["id"].as_str(), Some("page_2"));
        // `"col,row"` in the profile, `{row, col}` in the template.
        let s = |text: &str| text.to_string();
        assert_eq!(
            buttons(&doc, 0),
            [
                (s("page_1_r0_c0"), 0, 0, s("Dash"), s("d")),
                (s("page_1_r2_c4"), 2, 4, s("Use"), s("ctrl+e")),
            ]
        );
        assert_eq!(
            buttons(&doc, 1),
            [(s("page_2_r1_c2"), 1, 2, s("ctrl+c"), s("ctrl+c"))]
        );
        let sidebar: Vec<(&str, &str, &str)> = doc["sidebar"]["components"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["id"].as_str().unwrap(),
                    b["label"].as_str().unwrap(),
                    b["action"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(sidebar, SIDEBAR);
        assert_eq!(doc["sidebar"]["default_side"].as_str(), Some("right"));
        assert_eq!((translation.pages, translation.buttons), (2, 3));
        assert_eq!(translation.folder_name, "MESH");
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert_eq!(report(&translation)["profile"], "MESH");
        assert_eq!(report(&translation)["version"], "3.0");
    }

    #[test]
    fn a_v2_profile_of_windows_becomes_a_template_by_its_virtual_keys() {
        let translation = translated(
            ProfileBuilder::v2().name("Lights").model("20GAA9901").page(
                PageBuilder::new()
                    // The numpad's 0: `Key_0` for Qt, `VK_NUMPAD0` for Windows.
                    .key(0, 0, titled(hotkey_on_windows(Slot::qt(48).vk(96)), "Zero"))
                    .key(1, 0, hotkey_on_windows(Slot::qt(49).vk(49).ctrl().cmd())),
            ),
        );
        let doc = yaml(&translation);
        let metadata: serde_yaml_ng::Value = serde_yaml_ng::from_str(
            "{ game: Lights, version: '1', author: Stream Deck, \
               imported_from: { app: streamdeck, format: '2.0', profile: Lights } }",
        )
        .unwrap();
        assert_eq!(doc["metadata"], metadata);
        assert_eq!(doc["grid"]["rows"].as_u64(), Some(3));
        assert_eq!(doc["grid"]["cols"].as_u64(), Some(5));
        let s = |text: &str| text.to_string();
        assert_eq!(
            buttons(&doc, 0),
            [
                (s("page_1_r0_c0"), 0, 0, s("Zero"), s("num0")),
                (s("page_1_r0_c1"), 0, 1, s("ctrl+win+1"), s("ctrl+win+1")),
            ]
        );
        // Cmd is the Windows key on Windows: nothing changed.
        assert!(translation.notes.is_empty(), "{:?}", translation.notes);
        assert_eq!(report(&translation)["version"], "2.0");
    }

    #[test]
    fn what_cannot_be_translated_is_left_out_with_its_data() {
        let plugin = with_settings(
            with_plugin(
                titled(action("com.example.weather.now", "Weather"), "Sky"),
                "Weather",
                "com.example.weather",
            ),
            json!({ "city": "Madrid", "units": ["c"] }),
        );
        let text = with_settings(
            action("com.elgato.streamdeck.system.text", "Text"),
            json!({ "pastedText": "typed words", "isSendingEnter": true }),
        );
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(1, 0, plugin)
                    .key(2, 1, text),
            ),
        );
        let doc = yaml(&translation);
        assert_eq!(
            doc["pages"][0]["components"].as_sequence().unwrap().len(),
            1
        );
        assert!(!translation.yaml.contains("Sky"));
        assert!(!translation.yaml.contains("typed words"));
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::Plugin {
                    plugin: "Weather".into(),
                    action: "com.example.weather.now".into(),
                },
                NoteReason::Unsupported {
                    action: "com.elgato.streamdeck.system.text".into(),
                },
            ]
        );
        assert!(translation.notes.iter().all(|n| n.kind == NoteKind::Lost));
        let report = report(&translation);
        assert_eq!(
            report["notes"][0],
            json!({
                "kind": "lost",
                "page": "page_1",
                "position": "0,1",
                "title": "Sky",
                "reason": "An action of the plugin Weather (com.example.weather.now): Plinth does not run plugins.",
                "action": {
                    "UUID": "com.example.weather.now",
                    "Name": "Weather",
                    "Plugin": { "Name": "Weather", "UUID": "com.example.weather", "Version": "1.0" },
                    "Settings": { "city": "Madrid", "units": ["c"] },
                },
            })
        );
        assert_eq!(report["notes"][1]["position"], "1,2");
        assert_eq!(report["notes"][1]["title"], "Text");
        assert_eq!(
            report["notes"][1]["action"]["Settings"],
            json!({ "pastedText": "typed words", "isSendingEnter": true })
        );
        assert_eq!(report["notes"][1]["action"]["Plugin"], Value::Null);
    }

    #[test]
    fn a_page_with_nothing_to_import_is_left_out_but_keeps_its_number() {
        let translation = translated(
            ProfileBuilder::v3()
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))))
                .page(PageBuilder::new().name("Weather").key(
                    0,
                    0,
                    action("com.example.weather.now", "Weather"),
                ))
                .page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(69)))),
        );
        let doc = yaml(&translation);
        let ids: Vec<&str> = doc["pages"]
            .as_sequence()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["page_1", "page_3"]);
        let empty = translation.notes.last().unwrap();
        assert_eq!(empty.reason, NoteReason::EmptyPage);
        assert_eq!(
            (empty.page.as_str(), empty.position, empty.title.as_str()),
            ("page_2", None, "Weather")
        );
        assert_eq!(empty.kind, NoteKind::Lost);
    }

    #[test]
    fn a_profile_with_nothing_to_import_is_refused() {
        let profile = read_profile(
            &ProfileBuilder::v3()
                .page(PageBuilder::new().key(0, 0, action("com.example.x", "X")))
                .build(),
        )
        .unwrap();
        let error = translate(&profile, &options()).unwrap_err();
        assert_eq!(error.to_string(), "has nothing Plinth can import");
    }

    #[test]
    fn the_default_page_is_not_imported_and_says_so_when_it_has_buttons() {
        let builder = ProfileBuilder::v3().page(PageBuilder::new().key(0, 0, hotkey(Slot::qt(68))));
        // An empty default page, as the app writes it, tells nothing.
        assert!(translated(builder.clone()).notes.is_empty());
        let translation = translated(builder.default_page(PageBuilder::new().name("Start").key(
            3,
            0,
            titled(hotkey(Slot::qt(77)), "Secret"),
        )));
        assert!(!translation.yaml.contains("Secret"));
        assert_eq!(translation.pages, 1);
        let note = &translation.notes[0];
        assert_eq!(note.reason, NoteReason::DefaultPageIgnored);
        assert_eq!(
            (note.page.as_str(), note.position, note.title.as_str()),
            ("profile", None, "Start")
        );
    }

    #[test]
    fn a_title_is_one_line_and_a_shortcut_without_one_shows_its_keys() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, titled(hotkey(Slot::qt(80)), "Screen\n\n\n\nShot"))
                    .key(1, 0, hotkey(Slot::qt(CTRL_C).ctrl()))
                    .key(2, 0, titled(hotkey(Slot::qt(81)), " \n ")),
            ),
        );
        let labels: Vec<String> = buttons(&yaml(&translation), 0)
            .into_iter()
            .map(|b| b.3)
            .collect();
        assert_eq!(labels, ["Screen Shot", "ctrl+c", "q"]);
    }

    #[test]
    fn extra_slots_and_cmd_are_changes() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(
                        0,
                        0,
                        hotkey_slots([Slot::qt(68), Slot::qt(69), Slot::empty(), Slot::empty()]),
                    )
                    .key(1, 0, titled(hotkey(Slot::qt(CTRL_C).cmd()), "Copy")),
            ),
        );
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::ExtraHotkeys,
                NoteReason::CmdBecameCtrl {
                    original: "cmd+c".into()
                },
            ]
        );
        assert!(translation
            .notes
            .iter()
            .all(|n| n.kind == NoteKind::Changed));
        assert_eq!(translation.notes[1].title, "Copy");
        assert_eq!(translation.notes[1].position, Some((0, 1)));
        assert_eq!(buttons(&yaml(&translation), 0)[1].4, "ctrl+c");
        // On Windows, Cmd is the Windows key, and nothing changed.
        let windows = translated(
            ProfileBuilder::v3()
                .os("Windows")
                .page(PageBuilder::new().key(1, 0, hotkey(Slot::qt(CTRL_C).cmd()))),
        );
        assert!(windows.notes.is_empty());
        assert_eq!(buttons(&yaml(&windows), 0)[0].4, "win+c");
    }

    #[test]
    fn an_unknown_key_and_a_dial_are_left_out() {
        let translation = translated(
            ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(1, 0, hotkey(Slot::empty()))
                    .controller(
                        "Encoder",
                        json!({ "0,0": action("com.elgato.streamdeck.dial.stack", "Stack") }),
                    )
                    .controller("Neo", json!({})),
            ),
        );
        assert_eq!(
            reasons(&translation),
            [
                NoteReason::UnknownKey {
                    qt: 33_554_431,
                    vk: -1
                },
                NoteReason::Dial,
            ]
        );
        assert_eq!(translation.notes[1].title, "Encoder");
        assert_eq!(translation.buttons, 1);
    }

    #[test]
    fn the_grid_is_the_device_cut_to_the_panel() {
        let one_key = |model: Option<&str>| {
            let mut builder = ProfileBuilder::v3().page(
                PageBuilder::new()
                    .key(0, 0, hotkey(Slot::qt(68)))
                    .key(6, 1, hotkey(Slot::qt(69))),
            );
            if let Some(model) = model {
                builder = builder.model(model);
            }
            let doc = yaml(&translated(builder));
            (
                doc["grid"]["rows"].as_u64().unwrap(),
                doc["grid"]["cols"].as_u64().unwrap(),
            )
        };
        assert_eq!(one_key(Some("20GAI9901")), (2, 3));
        assert_eq!(one_key(Some("20GBX9901")), (3, 9));
        assert_eq!(one_key(Some("VSD2/WiFi")), (3, 8));
        // A device Plinth does not know: the last row and column used.
        assert_eq!(one_key(None), (2, 7));
    }

    #[test]
    fn the_folder_name_comes_from_the_profile_name() {
        assert_eq!(folder_name("MESH LIVE TTDM 2026"), "MESH LIVE TTDM 2026");
        assert_eq!(folder_name("  ~My: Deck/2!"), "My Deck2");
        assert_eq!(folder_name("--_x.y"), "x.y");
        assert_eq!(folder_name("¡¿?"), "Stream Deck");
        assert_eq!(folder_name(""), "Stream Deck");
        assert_eq!(folder_name(&"a".repeat(80)).len(), 56);
    }
}
