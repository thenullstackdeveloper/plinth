//! A template opened to edit it, and its file with what was changed. Nothing
//! is written here: what comes out has been read again and says what was asked
//! and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use plinth_application::{
    ByHand, Cell, Change, EditAction, EditButton, EditError, EditFace, EditFolder, EditLooks,
    EditPage, EditPart, EditStep, EditTemplate, EditTheme, Look, OnPanel, Picture, Place,
};
use plinth_domain::{AfterPress, GestureTimes, LanguageTag, NamedIcon, WidgetName};
use serde_json::Value;

use crate::strict_yaml;
use crate::template_change::{
    action_field, at, button_lists, entry_of, has_keys_apart, has_own_pace, items, others_of,
    own_count, read_action, read_reads, read_widget, text, Seg,
};
use crate::template_dir::{widget_path, would_be_read, TemplatePackage, Texts, MOST_OF_WIDGETS};
use crate::template_text::{comments_of, EditLanguages, TemplateText};
use crate::widget_yaml::{read_widget as read_looks, with_part};

/// The texts of a template when it was opened: it is written only over them. Two with the same texts are
/// the same one.
#[derive(Debug, Clone)]
pub struct Revision {
    texts: Texts,
    /// The widgets that had a file which could not be read.
    unread: BTreeSet<WidgetName>,
    /// What those take of what is read of all the files of widgets.
    unread_weight: u64,
}

impl PartialEq for Revision {
    fn eq(&self, other: &Self) -> bool {
        self.texts == other.texts
    }
}

impl Eq for Revision {}

impl Revision {
    pub fn new(yaml: &str) -> Self {
        Self::of(Texts::alone(yaml))
    }

    /// One that changes something of its widgets too.
    pub fn of(texts: Texts) -> Self {
        Self {
            texts,
            unread: BTreeSet::new(),
            unread_weight: 0,
        }
    }

    /// That of `package` as it is now.
    pub fn read(package: &TemplatePackage) -> Self {
        let texts = package.texts();
        let unread = package.assets.unread_widgets(&texts.widgets);
        Self {
            unread_weight: package.assets.weight_of_unread(&unread),
            texts,
            unread,
        }
    }

    /// The same, with the files that could not be read of `other`.
    pub fn with_unread_of(self, other: &Self) -> Self {
        Self {
            unread: other.unread.clone(),
            unread_weight: other.unread_weight,
            ..self
        }
    }

    pub fn unread(&self) -> &BTreeSet<WidgetName> {
        &self.unread
    }

    /// Whether the files of its widgets were more than what is read of them, so none was.
    pub fn has_too_much(&self) -> bool {
        self.unread_weight > MOST_OF_WIDGETS
    }

    /// The text of the template.
    pub fn text(&self) -> &str {
        &self.texts.template
    }

    /// That one and those of its widgets.
    pub fn texts(&self) -> &Texts {
        &self.texts
    }
}

/// A template opened to edit it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub template: EditTemplate,
    pub revision: Revision,
    /// Why it can only be looked at, if so.
    pub read_only: Option<EditError>,
}

/// Reads `package` to edit it, with its texts and its keys in `languages`.
pub fn open(package: &TemplatePackage, languages: &EditLanguages) -> Result<Opened, EditError> {
    let doc = strict_yaml::from_str(&package.yaml)?;
    // It loads, so whatever it is, it can be looked at.
    let read_only = TemplateText::parse(&package.yaml).err();
    let revision = Revision::read(package);
    Ok(Opened {
        template: EditTemplate {
            widget_looks: looks_in(revision.texts()),
            ..template_of(&doc, languages)
        },
        revision,
        read_only,
    })
}

/// The text of `revision` with `changes`, once it says that and nothing else.
pub fn edited(
    revision: &Revision,
    changes: &[Change],
    languages: &EditLanguages,
) -> Result<String, EditError> {
    let (text, wanted) = TemplateText::parse(revision.text())?.apply_both(changes, languages)?;
    says(&text, &wanted)?;
    if !keeps_the_comments(revision.text(), &text) {
        return Err(EditError::NotWhatWasAsked);
    }
    Ok(text)
}

/// The texts of `revision` with `changes`: its own, as [`edited`] says it, and that of each widget they
/// change something of, each one once it says that and nothing else. A widget without a file has one then,
/// and one whose file is left with nothing has none.
pub fn edited_texts(
    revision: &Revision,
    changes: &[Change],
    languages: &EditLanguages,
) -> Result<Texts, EditError> {
    let mut widgets = revision.texts().widgets.clone();
    let size = revision.texts().size() - revision.text().len();
    for change in changes {
        let Change::WidgetPart {
            widget,
            look,
            part,
            value,
        } = change
        else {
            continue;
        };
        let text = widgets.get(widget).map_or("", String::as_str);
        let after = with_part(text, look, part, value.as_ref()).map_err(|error| {
            let file = widget_path(widget);
            match error {
                EditError::WidgetByHand { why, .. } => EditError::WidgetByHand { file, why },
                EditError::Shortcuts => EditError::WidgetByHand {
                    file,
                    why: ByHand::Shortcuts,
                },
                error => error,
            }
        })?;
        match after.is_empty() {
            true => widgets.remove(widget),
            false => widgets.insert(widget.clone(), after),
        };
        // Past what is read none of them could be changed again, nor this undone.
        let has_grown = widgets.values().map(String::len).sum::<usize>() > size;
        if has_grown && !would_be_read(&widgets, revision.unread_weight) {
            return Err(EditError::WidgetByHand {
                file: widget_path(widget),
                why: ByHand::TooMuch,
            });
        }
    }
    Ok(Texts {
        template: edited(revision, changes, languages)?,
        widgets,
    })
}

/// What `texts` change of the looks of each widget, as the page has it. What is wrong is left out.
fn looks_in(texts: &Texts) -> BTreeMap<WidgetName, EditLooks> {
    let all = texts.widgets.iter().filter_map(|(name, text)| {
        let (read, _) = read_looks(text);
        let looks = read
            .looks
            .into_iter()
            .filter(|(_, parts)| !parts.is_empty());
        let looks = looks.map(|(look, parts)| {
            let parts = parts.iter();
            let parts = parts.map(|(part, value)| (part.clone(), EditPart::of(name, value)));
            (look, parts.collect())
        });
        let looks: EditLooks = looks.collect();
        (!looks.is_empty()).then(|| (name.clone(), looks))
    });
    all.collect()
}

/// The template `yaml` with `title` as its title, for every language.
pub fn retitled(yaml: &str, title: &str) -> Result<String, EditError> {
    let title = Change::Title {
        text: title.to_string(),
        language: None,
    };
    edited(&Revision::new(yaml), &[title], &EditLanguages::default())
}

/// Whether every comment that fills a line of `before` is in `after`: what they
/// say is no part of the value, so nothing else would tell that one is lost.
fn keeps_the_comments(before: &str, after: &str) -> bool {
    let sorted = |text| {
        let mut all = comments_of(text);
        all.sort_unstable();
        all
    };
    let mut left = sorted(after).into_iter();
    // Both in order: each one is found after the one before.
    sorted(before)
        .iter()
        .all(|comment| left.any(|other| other == *comment))
}

/// Whether `text` is a template of the value `wanted`.
fn says(text: &str, wanted: &Value) -> Result<(), EditError> {
    match strict_yaml::from_str(text) {
        Ok(value) if value == *wanted => Ok(()),
        _ => Err(EditError::NotWhatWasAsked),
    }
}

fn template_of(doc: &Value, languages: &EditLanguages) -> EditTemplate {
    let times = |field: &str, default: u128| {
        doc.get("gestures")
            .and_then(|times| times.get(field))
            .and_then(Value::as_u64)
            .and_then(|ms| u32::try_from(ms).ok())
            .unwrap_or_else(|| u32::try_from(default).unwrap_or(u32::MAX))
    };
    let default = GestureTimes::default();
    let mut pages = Vec::new();
    let mut buttons = Vec::new();
    for (place, path) in button_lists(doc) {
        let nodes = at(doc, &path).and_then(Value::as_array);
        let on_page: Vec<EditButton> = nodes
            .into_iter()
            .flatten()
            .filter_map(|node| button_of(node, &place, languages))
            .collect();
        if place != Place::Sidebar {
            if let Some(node) = at(doc, &path[..path.len() - 1]) {
                pages.push(page_of(doc, node, place, &on_page, languages));
            }
        }
        buttons.extend(on_page);
    }
    let folders = items(doc, "folders")
        .iter()
        .filter_map(|node| {
            let id = text(node, "id")?;
            let name = text_in(node, "name", languages.texts.as_ref());
            let (name, name_language) = name.map_or((None, None), |(name, tag)| (Some(name), tag));
            Some(EditFolder {
                name,
                name_language,
                after_press: match text(node, "after_press").as_deref() {
                    Some("home") => AfterPress::Home,
                    Some("stay") => AfterPress::Stay,
                    _ => AfterPress::Close,
                },
                parent: opened_from(&id, &buttons),
                id,
            })
        })
        .collect();
    EditTemplate {
        pages,
        folders,
        buttons,
        theme: theme_of(doc),
        background: background_of(doc, "background"),
        panel_background: background_of(doc, "panel_background"),
        long_press_ms: times("long_press_ms", default.long_press().as_millis()),
        double_tap_ms: times("double_tap_ms", default.double_tap().as_millis()),
        widget_looks: Default::default(),
    }
}

/// The theme `doc` writes, by its name or beside its own values.
fn theme_of(doc: &Value) -> EditTheme {
    let base = match doc.get("theme") {
        Some(Value::String(name)) => Some(name.clone()),
        Some(theme) => text(theme, "base"),
        None => None,
    };
    EditTheme {
        base,
        own: own_count(doc),
    }
}

fn page_of(
    doc: &Value,
    node: &Value,
    place: Place,
    buttons: &[EditButton],
    languages: &EditLanguages,
) -> EditPage {
    let grid = node.get("grid").or_else(|| doc.get("grid"));
    let least = |field: &str| grid.and_then(|grid| number(grid, field)).unwrap_or(0);
    let (min_rows, min_cols) = (least("rows"), least("cols"));
    let end = |of: fn(&Cell) -> u16| buttons.iter().map(|button| of(&button.cell)).max();
    let rows = end(|cell| cell.row.saturating_add(cell.row_span));
    let cols = end(|cell| cell.col.saturating_add(cell.col_span));
    let name = text_in(node, "name", languages.texts.as_ref());
    let (name, name_language) = name.map_or((None, None), |(name, tag)| (Some(name), tag));
    EditPage {
        place,
        name,
        name_language,
        rows: rows.unwrap_or(0).max(min_rows),
        cols: cols.unwrap_or(0).max(min_cols),
        min_rows,
        min_cols,
        background: background_of(node, "background"),
    }
}

/// The picture of the background `field` of `node`, which is always a file.
fn background_of(node: &Value, field: &str) -> Option<Picture> {
    text(node.get(field)?, "image").map(Picture::File)
}

fn number(node: &Value, field: &str) -> Option<u16> {
    node.get(field)
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
}

/// Whether the `languages` of `node` have a text `field` in any of them.
fn is_apart(node: &Value, field: &str) -> bool {
    let entries = node.get("languages").and_then(Value::as_object);
    entries.is_some_and(|all| all.values().any(|entry| entry.get(field).is_some()))
}

/// The text `field` of `node` in `language`, or its own, and the language it is
/// in when it says it.
fn text_in(
    node: &Value,
    field: &str,
    language: Option<&LanguageTag>,
) -> Option<(String, Option<LanguageTag>)> {
    if let Some(map) = node.get(field).and_then(Value::as_object) {
        let entry = entry_of(map, language)?;
        let tag = LanguageTag::parse(&entry).ok();
        return Some((map.get(&entry)?.as_str()?.to_string(), tag));
    }
    let apart = language.and_then(|language| {
        let entry = node.get("languages")?.get(language.as_str())?;
        Some((text(entry, field)?, Some(language.clone())))
    });
    // Beside texts in other languages, its own is the English one.
    let tag = is_apart(node, field)
        .then(|| LanguageTag::parse("en").ok())
        .flatten();
    apart.or_else(|| Some((text(node, field)?, tag)))
}

fn button_of(node: &Value, place: &Place, languages: &EditLanguages) -> Option<EditButton> {
    let position = node.get("position")?;
    let keys = languages.keys.as_ref();
    let gesture = |field: &str| read_action(node.get(field)?, keys);
    let apart = has_keys_apart(node);
    // The tap of its language, when it has them apart.
    let tap = keys
        .filter(|_| apart)
        .and_then(|language| read_action(node.get("languages")?.get(language.as_str())?, None))
        .or_else(|| read_action(node, keys));
    let beside = [Some(node), node.get("long_press"), node.get("double_tap")]
        .into_iter()
        .flatten()
        .find_map(keys_beside);
    let label = text_in(node, "label", languages.texts.as_ref());
    let (label, label_language) = label.unwrap_or_default();
    let has = |field: &str| node.get(field).is_some();
    Some(EditButton {
        id: text(node, "id")?,
        place: place.clone(),
        cell: Cell {
            row: number(position, "row")?,
            col: number(position, "col")?,
            row_span: number(position, "row_span").unwrap_or(1),
            col_span: number(position, "col_span").unwrap_or(1),
        },
        label,
        label_language,
        tap,
        long_press: gesture("long_press"),
        double_tap: gesture("double_tap"),
        faces: faces_of(node, languages),
        shows: has("show") || has("widget"),
        reads: read_reads(node),
        own_pace: has_own_pace(node),
        widget: node.get("widget").and_then(read_widget),
        look: look_of(node),
        copy_of: None,
        keys_language: match beside {
            Some(map) => entry_of(map, keys).and_then(|tag| LanguageTag::parse(&tag).ok()),
            None => keys.filter(|_| apart).cloned(),
        },
        changes_every_language: apart || beside.is_some(),
        apart: others_of(node, keys),
        on_panel: OnPanel::Shown,
    })
}

/// How `node`, a button or one of its states, looks.
fn look_of(node: &Value) -> Look {
    let picture = |field: &str| {
        text(node, field).map(|raw| match NamedIcon::parse(&raw) {
            Some(_) => Picture::Named(raw),
            None => Picture::File(raw),
        })
    };
    let style = node.get("style").and_then(Value::as_object);
    Look {
        icon: picture("icon"),
        image: picture("image"),
        hide_label: node.get("hide_label") == Some(&Value::Bool(true)),
        tone: text(node, "tone"),
        style: style
            .into_iter()
            .flatten()
            .filter_map(|(token, colour)| Some((token.clone(), colour.as_str()?.to_string())))
            .collect(),
        // Its own, whatever the language: another one is no change of the
        // button. One only in other languages is there all the same.
        sublabel: text_in(node, "sublabel", None)
            .map(|(text, _)| text)
            .or_else(|| {
                (is_apart(node, "sublabel") || node.get("sublabel").is_some()).then(String::new)
            }),
    }
}

/// The keys of the gesture `node` by language, if it has them so.
fn keys_beside(node: &Value) -> Option<&serde_json::Map<String, Value>> {
    let (_, place) = action_field(node)?;
    let path: Vec<Seg> = place.into_iter().map(Seg::from).collect();
    at(node, &path)?.as_object()
}

fn faces_of(node: &Value, languages: &EditLanguages) -> Vec<EditFace> {
    let states = node.get("show").map(|show| items(show, "states"));
    states
        .unwrap_or_default()
        .iter()
        .map(|state| {
            let limit = |side: &str| {
                let limit = state.get("when")?.get(side)?.as_u64()?;
                Some(format!("{side} {limit}"))
            };
            let label = text_in(state, "label", languages.texts.as_ref());
            let (label, label_language) = label.unzip();
            EditFace {
                value: text(state, "value")
                    .or_else(|| limit("above"))
                    .or_else(|| limit("below"))
                    .unwrap_or_default(),
                label,
                // One it only has in others would be the English one here.
                label_language: label_language
                    .flatten()
                    .or_else(|| is_apart(state, "label").then(LanguageTag::english)),
                tap: read_action(state, languages.keys.as_ref()),
                look: look_of(state),
            }
        })
        .collect()
}

/// The folder whose page has the button that opens the folder `id`; none if
/// one of the root or of the sidebar does.
fn opened_from(id: &str, buttons: &[EditButton]) -> Option<String> {
    let opens = format!("app.open_folder:{id}");
    let does = |action: &EditAction| match action {
        EditAction::App(action) => *action == opens,
        EditAction::Steps(steps) => steps
            .iter()
            .any(|step| matches!(step, EditStep::App(action) if *action == opens)),
        _ => false,
    };
    let from: Vec<Option<&String>> = buttons
        .iter()
        .filter(|button| {
            let faces = button.faces.iter().filter_map(|face| face.tap.as_ref());
            [&button.tap, &button.long_press, &button.double_tap]
                .into_iter()
                .flatten()
                .chain(faces)
                .any(does)
        })
        .map(|button| match &button.place {
            Place::Page { folder, .. } => folder.as_ref(),
            Place::Sidebar => None,
        })
        // One that opens itself says nothing of where it is.
        .filter(|folder| folder.is_none_or(|folder| folder != id))
        .collect();
    match from.contains(&None) {
        true => None,
        false => from.into_iter().flatten().next().cloned(),
    }
}

#[cfg(test)]
mod tests {
    use plinth_application::EditGesture;

    use super::*;

    /// A template with `button` written as it is, in lines.
    fn with(button: &str) -> Revision {
        Revision::new(&format!(
            "schema_version: \"1\"\npages:\n  - id: main\n    components:\n{button}sidebar: {{ default_side: right }}\n"
        ))
    }

    fn doing(action: EditAction) -> [Change; 1] {
        [Change::Action {
            id: "map".into(),
            face: None,
            gesture: EditGesture::Tap,
            action: Some(action),
        }]
    }

    #[test]
    fn a_text_that_says_something_else_is_not_given() {
        let wanted = serde_json::json!({ "a": 1 });
        assert_eq!(says("a: 1\n", &wanted), Ok(()));
        for text in ["a: 2\n", "a: 1\nb: 1\n", "a: [\n"] {
            assert_eq!(
                says(text, &wanted),
                Err(EditError::NotWhatWasAsked),
                "{text}"
            );
        }
    }

    #[test]
    fn a_comment_that_would_be_lost_is_told() {
        let before = "# one\na: 1 # beside\n  # two\n# one\n";
        for (after, kept) in [
            (before, true),
            ("# one\n# one\n# new\n# two\n", true),
            ("# one\n# two\n", false),
            ("a: 1\n", false),
        ] {
            assert_eq!(keeps_the_comments(before, after), kept, "{after}");
        }
    }

    /// There is nothing to keep beside it, whatever is asked.
    #[test]
    fn a_theme_alone_in_its_map_is_written_by_its_name() {
        let change = |keep_own| {
            [Change::Theme {
                base: Some("neon".into()),
                keep_own,
            }]
        };
        let languages = EditLanguages::default();
        for theme in ["theme: { base: arte }", "theme:\n  base: arte"] {
            for keep_own in [true, false] {
                let text = edited(&Revision::new(theme), &change(keep_own), &languages);
                assert_eq!(text.as_deref(), Ok("theme: \"neon\""), "{theme}");
            }
        }
    }

    /// Two buttons that share a line.
    #[test]
    fn a_comment_of_the_one_that_goes_stays_between_the_others() {
        let revision = Revision::new(
            "pages: [{ id: main, components: [{ id: map, position: { row: 0, col: 0 }, keys: [\n  # as in the game\n  \"m\" ] }, { id: bag, position: { row: 0, col: 1 }, keys: \"b\" }] }]\n",
        );
        let remove = |id: &str| [Change::Remove { id: id.into() }];
        let languages = EditLanguages::default();
        for id in ["map", "bag"] {
            let text = edited(&revision, &remove(id), &languages).unwrap();
            assert_eq!(comments_of(&text), ["# as in the game"], "{id}: {text}");
        }
    }

    /// What was done can be undone while what is opened is the same: a second
    /// text that is translated does not make another one of it. One that is only
    /// in other languages is there too, and what it says is not told.
    #[test]
    fn a_second_text_is_the_same_in_every_language() {
        let opened = |second: &str, tag: &str| {
            let revision = with(&format!(
                "      - id: map\n        position: {{ row: 0, col: 0 }}\n        keys: \"m\"\n        label: \"Map\"\n{second}"
            ));
            let languages = EditLanguages {
                texts: LanguageTag::parse(tag).ok(),
                ..EditLanguages::default()
            };
            let package = TemplatePackage::single_file(revision.text());
            open(&package, &languages).unwrap().template
        };
        for (second, own) in [
            (
                "        sublabel: { en: \"World\", es: \"Mundo\" }\n",
                Some("World"),
            ),
            (
                "        sublabel: \"World\"\n        languages: { es: { sublabel: \"Mundo\" } }\n",
                Some("World"),
            ),
            ("        sublabel: \"\"\n", Some("")),
            (
                "        languages: { es: { sublabel: \"Mundo\" } }\n",
                Some(""),
            ),
        ] {
            let english = opened(second, "en");
            assert_eq!(english.buttons[0].look.sublabel.as_deref(), own, "{second}");
            for tag in ["es", "fr"] {
                assert_eq!(opened(second, tag), english, "{tag}: {second}");
            }
        }
    }

    /// Its texts in other languages are beside its own, which is the English one.
    #[test]
    fn a_name_beside_those_of_other_languages_is_the_english_one() {
        let revision = with(
            "      - id: map\n        position: { row: 0, col: 0 }\n        keys: \"m\"\n        label: \"Map\"\n        languages: { fr: { label: \"Carte\" } }\n",
        );
        let spanish = EditLanguages {
            texts: LanguageTag::parse("es").ok(),
            ..EditLanguages::default()
        };
        let package = TemplatePackage::single_file(revision.text());
        let button = open(&package, &spanish).unwrap().template.buttons[0].clone();
        assert_eq!(button.label, "Map");
        let language = button.label_language.unwrap();
        assert_eq!(language.as_str(), "en");

        let named = Change::Label {
            id: "map".into(),
            face: None,
            text: Some("Atlas".into()),
            language: Some(language),
        };
        let text = edited(&revision, &[named], &spanish).unwrap();
        assert!(
            text.contains("label: \"Atlas\"") || text.contains("label: Atlas"),
            "{text}"
        );
        assert!(text.contains("Carte") && !text.contains("en:"), "{text}");
    }

    /// A line of a text can start as a comment does.
    #[test]
    fn a_text_in_lines_is_not_taken_for_comments() {
        let revision = with(
            "      - id: map\n        position: { row: 0, col: 0 }\n        keys: \"m\"\n        label: |\n          # 1\n          Map\n",
        );
        let named = Change::Label {
            id: "map".into(),
            face: None,
            text: Some("Atlas".into()),
            language: None,
        };
        let text = edited(&revision, &[named], &EditLanguages::default()).unwrap();
        assert!(text.contains("Atlas") && !text.contains("# 1"), "{text}");
    }

    /// YAML lets a key go after a `?`, which nobody writes and the cut does not know.
    #[test]
    fn a_way_of_writing_it_does_not_know_is_not_spoiled() {
        let revision = with(
            "      - id: map\n        position: { row: 0, col: 0 }\n        ? keys\n        : \"m\"\n",
        );
        let languages = EditLanguages::default();
        let macro_of_one = doing(EditAction::Steps(vec![EditStep::Wait(10)]));
        assert_eq!(
            edited(&revision, &macro_of_one, &languages),
            Err(EditError::NotWhatWasAsked)
        );
        let another_key = doing(EditAction::Keys(vec!["h".into()]));
        let text = edited(&revision, &another_key, &languages).unwrap();
        assert_eq!(text, revision.text().replace("\"m\"", "\"h\""));
    }

    /// The schema has no place for them, so they are refused before they are written.
    #[test]
    fn a_state_has_no_gesture_but_the_tap() {
        let yaml = TEMPLATE_WITH_A_STATE;
        let change = |face, gesture| {
            let action = Some(EditAction::Keys(vec!["n".into()]));
            let id = "map".to_string();
            let change = Change::Action {
                id,
                face,
                gesture,
                action,
            };
            edited(&Revision::new(yaml), &[change], &EditLanguages::default())
        };
        for gesture in [EditGesture::LongPress, EditGesture::DoubleTap] {
            assert_eq!(change(Some(0), gesture), Err(EditError::NotWhatWasAsked));
            assert!(change(None, gesture).is_ok(), "the button has it");
        }
        assert!(change(Some(0), EditGesture::Tap).is_ok());
    }

    const TEMPLATE_WITH_A_STATE: &str = r#"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - id: map
        position: { row: 0, col: 0 }
        label: "Map"
        keys: "m"
        show: { source: self.toggle, states: [{ value: on, label: "On" }] }
sidebar: { default_side: right, components: [] }
"#;
}
