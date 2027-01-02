//! A template is changed in its own text: what is read back is what was asked,
//! and everything else, comments included, is as its author left it. It is
//! checked on every template of the repository, with both ends of line. What to
//! expect is worked out here on the JSON value, apart from the code under test.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use plinth_application::editing::{
    changes, BackgroundOf, Cell, Change, EditAction, EditApart, EditButton, EditError, EditFace,
    EditFolder, EditGesture, EditPage, EditStep, EditTemplate, EditTheme, Look, OnPanel, Picture,
    Place,
};
use plinth_domain::{ActionCatalog, ActionId, AfterPress, LanguageTag};
use plinth_infra::design_tokens::embedded_catalog;
use plinth_infra::strict_yaml;
use plinth_infra::template_dir::{TemplateAssets, TemplatePackage, FOLDER_TEMPLATE_FILE};
use plinth_infra::template_edit::{edited, open, retitled, Revision};
use plinth_infra::template_fs::{own_values, style_of, FsTemplateSource};
use plinth_infra::template_text::{EditLanguages, TemplateText};
use serde_json::{json, Map, Value};

/// What goes from their names.
#[path = "template_text/widget_units.rs"]
mod widget_units;
/// The widgets of the buttons, in the editor.
#[path = "template_text/widgets.rs"]
mod widgets;

// --- The templates of the repository ---

/// Fewer than these and the search is looking in the wrong place.
const LEAST_FILES: usize = 150;
const LEAST_THAT_LOAD: usize = 20;

/// A template of the repository, with `\n` at the end of its lines.
struct Found {
    path: PathBuf,
    yaml: String,
}

impl Found {
    fn name(&self) -> String {
        self.path.display().to_string()
    }

    fn package(&self, yaml: String) -> TemplatePackage {
        let folder = self.path.parent().unwrap().to_path_buf();
        let is_folder = self.path.ends_with(FOLDER_TEMPLATE_FILE);
        TemplatePackage {
            yaml,
            assets: if is_folder {
                TemplateAssets::Folder(folder)
            } else {
                TemplateAssets::None
            },
        }
    }
}

fn templates() -> Vec<Found> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    for part in ["crates", "ui/e2e"] {
        let before = found.len();
        collect(&repository.join(part), &mut found);
        assert!(found.len() > before, "no template under {part}");
    }
    assert!(found.len() >= LEAST_FILES, "only {} files", found.len());
    found
}

fn collect(folder: &Path, found: &mut Vec<Found>) {
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
        .map(|entry| entry.unwrap())
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        if entry.file_type().unwrap().is_dir() {
            if name != "target" && name != "node_modules" {
                collect(&path, found);
            }
        } else if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
            let yaml = std::fs::read_to_string(&path).unwrap();
            found.push(Found {
                yaml: yaml.replace("\r\n", "\n"),
                path,
            });
        }
    }
}

/// The templates that are YAML. The others are the ones of the messages about
/// what is not.
fn readable() -> Vec<(Found, Value)> {
    templates()
        .into_iter()
        .filter_map(|found| match strict_yaml::from_str(&found.yaml) {
            Ok(value) => Some((found, value)),
            Err(error) => {
                let name = found.path.file_name().unwrap().to_str().unwrap();
                assert!(name.starts_with("yaml-"), "{}: {error}", found.name());
                None
            }
        })
        .collect()
}

/// The templates the panel would show.
fn that_load() -> Vec<Found> {
    let catalog = ActionCatalog::from_actions(
        [
            "demo.open_map",
            "demo.open_bags",
            "v_eject",
            "v_toggle_shields",
        ]
        .map(ActionId::new),
    );
    let source = FsTemplateSource::new(catalog).unwrap();
    let found: Vec<_> = templates()
        .into_iter()
        .filter(|found| {
            source
                .load_package(&found.package(found.yaml.clone()))
                .is_ok()
        })
        .collect();
    assert!(found.len() >= LEAST_THAT_LOAD, "only {} load", found.len());
    found
}

/// `yaml` with each end of line there is.
fn both_ends(yaml: &str) -> [(&'static str, String); 2] {
    [
        ("LF", yaml.to_string()),
        ("CRLF", yaml.replace('\n', "\r\n")),
    ]
}

/// Runs `check` on every item, on every core, and says what failed.
fn on_every<T: Sync>(items: &[T], check: impl Fn(&T) -> Result<(), String> + Sync) {
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::SeqCst)) {
                    if let Err(why) = check(item) {
                        failures.lock().unwrap().push(why);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} failed:\n{}",
        failures.len(),
        failures[..failures.len().min(5)].join("\n")
    );
}

// --- The comments and the lines of a text ---

#[derive(Debug, Clone, PartialEq, Eq)]
struct Comment {
    line: usize,
    /// Whether it has the line for itself.
    whole: bool,
    text: String,
}

fn comments(yaml: &str) -> Vec<Comment> {
    let mut found = Vec::new();
    let mut quote = None;
    for (line, text) in yaml.lines().enumerate() {
        let mut before = None;
        let mut after_space = true;
        let mut chars = text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            match quote {
                Some('"') if c == '\\' => {
                    chars.next();
                }
                Some('\'') if c == '\'' && chars.peek().is_some_and(|(_, next)| *next == '\'') => {
                    chars.next();
                }
                Some(open) => {
                    if c == open {
                        quote = None;
                    }
                }
                None if c == '#' && after_space => {
                    found.push(Comment {
                        line,
                        whole: before.is_none(),
                        text: text[at..].trim_end().to_string(),
                    });
                    break;
                }
                None => {
                    // A quote opens a text only where a value starts.
                    let starts = before.is_none_or(|b| ":[{,-".contains(b));
                    if starts && (c == '"' || c == '\'') {
                        quote = Some(c);
                    }
                }
            }
            after_space = c.is_whitespace();
            if !after_space {
                before = Some(c);
            }
        }
    }
    found
}

fn texts(comments: &[Comment], whole: bool) -> Vec<String> {
    comments
        .iter()
        .filter(|comment| comment.whole == whole)
        .map(|comment| comment.text.clone())
        .collect()
}

fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts
}

/// `yaml` with a comment over each line and another at its end.
fn commented(yaml: &str) -> String {
    let own: BTreeSet<usize> = comments(yaml).iter().map(|c| c.line).collect();
    let mut out = String::new();
    for (n, line) in yaml.lines().enumerate() {
        let indent = &line[..line.len() - line.trim_start().len()];
        out += &format!("{indent}# over {n}.\n{line}");
        if !own.contains(&n) && !line.trim().is_empty() {
            out += &format!("  # beside {n}.");
        }
        out.push('\n');
    }
    out
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn says_nothing(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#')
}

/// The lines the button `id` takes, without the comments around it.
fn button_lines(yaml: &str, id: &str) -> Option<Range<usize>> {
    let lines: Vec<&str> = yaml.lines().collect();
    (0..lines.len()).find_map(|start| {
        let dash = indent_of(lines[start]);
        let first = lines[start].trim_start();
        let in_line = first.starts_with(&format!("- {{ id: {id},"));
        let in_block = first.split(" #").next().unwrap().trim_end() == format!("- id: {id}");
        if !in_line && !in_block {
            return None;
        }
        let mut end = start + 1;
        for (n, line) in lines.iter().enumerate().skip(start + 1) {
            if says_nothing(line) {
                continue;
            }
            if indent_of(line) <= dash {
                break;
            }
            end = n + 1;
        }
        // A page or a folder can have the same id.
        let is_button = in_line
            || lines[start..end].iter().any(|line| {
                indent_of(line) == dash + 2 && line.trim_start().starts_with("position:")
            });
        is_button.then_some(start..end)
    })
}

// --- What a change should do, on the JSON value ---

const ACTIONS: [&str; 6] = ["keys", "action", "steps", "hold", "loop", "repeat"];
/// What the old way of writing languages can change of a tap.
const OLD_ACTIONS: [&str; 3] = ["keys", "action", "steps"];

/// Each place and the pointer to the node with its `components`.
fn places(root: &Value) -> Vec<(Place, String)> {
    let list = |pointer: &str| {
        root.pointer(pointer)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let id = |node: &Value| node["id"].as_str().map(str::to_string);
    let mut all = Vec::new();
    for (n, page) in list("/pages").iter().enumerate() {
        if let Some(page) = id(page) {
            all.push((Place::Page { folder: None, page }, format!("/pages/{n}")));
        }
    }
    for (f, folder) in list("/folders").iter().enumerate() {
        for (n, page) in list(&format!("/folders/{f}/pages")).iter().enumerate() {
            if let (Some(folder), Some(page)) = (id(folder), id(page)) {
                let place = Place::Page {
                    folder: Some(folder),
                    page,
                };
                all.push((place, format!("/folders/{f}/pages/{n}")));
            }
        }
    }
    all.push((Place::Sidebar, "/sidebar".into()));
    let mut times = BTreeMap::new();
    for (place, _) in &all {
        *times.entry(place.clone()).or_insert(0) += 1;
    }
    all.retain(|(place, pointer)| {
        times[place] == 1
            && root
                .pointer(&format!("{pointer}/components"))
                .is_some_and(Value::is_array)
    });
    all
}

fn components<'a>(root: &'a mut Value, pointer: &str) -> &'a mut Vec<Value> {
    root.pointer_mut(&format!("{pointer}/components"))
        .and_then(Value::as_array_mut)
        .unwrap_or_else(|| panic!("no components in {pointer}"))
}

fn pointer_of(root: &Value, place: &Place) -> String {
    let found = places(root).into_iter().find(|(p, _)| p == place);
    found.unwrap_or_else(|| panic!("no {place:?}")).1
}

/// Where the button `id` is: its page and its number there.
fn find(root: &Value, id: &str) -> (Place, String, usize) {
    places(root)
        .into_iter()
        .find_map(|(place, pointer)| {
            let list = root.pointer(&format!("{pointer}/components"))?.as_array()?;
            let n = list.iter().position(|button| button["id"] == id)?;
            Some((place, pointer, n))
        })
        .unwrap_or_else(|| panic!("no button `{id}`"))
}

fn button<'a>(root: &'a mut Value, id: &str) -> &'a mut Map<String, Value> {
    let (_, pointer, n) = find(root, id);
    components(root, &pointer)[n].as_object_mut().unwrap()
}

fn keys_value(keys: &[String]) -> Value {
    match keys {
        [one] => json!(one),
        several => json!(several),
    }
}

fn step_value(step: &EditStep) -> Value {
    match step {
        EditStep::Keys {
            keys,
            hold_ms: None,
        } => json!({ "keys": keys_value(keys) }),
        EditStep::Keys {
            keys,
            hold_ms: Some(ms),
        } => json!({ "keys": keys_value(keys), "hold_ms": ms }),
        EditStep::Wait(ms) => json!({ "wait_ms": ms }),
        EditStep::App(action) => json!({ "action": action }),
        EditStep::Other(text) => panic!("`{text}` is not written here"),
    }
}

/// The field an action goes in, the one inside it that can be by language,
/// what goes there, and how often it runs.
type Written = (&'static str, Option<&'static str>, Value, Option<u32>);

fn written(action: &EditAction) -> Written {
    let steps = |steps: &[EditStep]| steps.iter().map(step_value).collect::<Value>();
    match action {
        EditAction::Keys(keys) => ("keys", None, keys_value(keys), None),
        EditAction::Steps(all) => ("steps", None, steps(all), None),
        EditAction::Hold(key) => ("hold", None, json!(key), None),
        EditAction::App(name) => ("action", None, json!(name), None),
        EditAction::Repeat { keys, every_ms } => {
            ("repeat", Some("keys"), keys_value(keys), Some(*every_ms))
        }
        EditAction::Loop {
            steps: all,
            as_keys: false,
            every_ms,
        } => ("loop", Some("steps"), steps(all), Some(*every_ms)),
        EditAction::Loop {
            steps, every_ms, ..
        } => match steps.as_slice() {
            [EditStep::Keys {
                keys,
                hold_ms: None,
            }] => ("loop", Some("keys"), keys_value(keys), Some(*every_ms)),
            other => panic!("{other:?} does not fit in `keys`"),
        },
        EditAction::Other(text) => panic!("`{text}` is not written here"),
    }
}

/// The action field of `holder`, and the one inside it.
fn field_of(holder: &Map<String, Value>) -> Option<(&'static str, Option<&'static str>)> {
    let field = *ACTIONS.iter().find(|field| holder.contains_key(**field))?;
    let inner = matches!(field, "loop" | "repeat").then(|| {
        if holder[field].get("steps").is_some() {
            "steps"
        } else {
            "keys"
        }
    });
    Some((field, inner))
}

/// The entries of the old way that change what the tap does.
fn old_entries(button: &Map<String, Value>) -> Vec<String> {
    let Some(languages) = button.get("languages").and_then(Value::as_object) else {
        return Vec::new();
    };
    languages
        .iter()
        .filter(|(_, entry)| OLD_ACTIONS.iter().any(|field| entry.get(field).is_some()))
        .map(|(tag, _)| tag.clone())
        .collect()
}

fn expect_action(
    button: &mut Map<String, Value>,
    gesture: EditGesture,
    action: Option<&EditAction>,
    language: Option<&str>,
) {
    let language = language.filter(|tag| *tag != "en");
    let name = match gesture {
        EditGesture::Tap => None,
        EditGesture::LongPress => Some("long_press"),
        EditGesture::DoubleTap => Some("double_tap"),
    };
    let Some(action) = action else {
        match name {
            Some(name) => button.remove(name),
            None => field_of(button).and_then(|(field, _)| button.remove(field)),
        };
        return;
    };
    let (field, inner, value, every_ms) = written(action);
    let old = match name {
        None => old_entries(button),
        Some(_) => Vec::new(),
    };
    let mine = language.filter(|tag| old.iter().any(|entry| entry == tag));
    let holder = match name {
        None => Some(&*button),
        Some(name) => button.get(name).and_then(Value::as_object),
    };
    let now = match mine {
        Some(tag) => field_of(button["languages"][tag].as_object().unwrap()),
        None => holder.and_then(field_of),
    };

    if now == Some((field, inner)) {
        if let (Some(tag), true) = (language, !old.is_empty()) {
            button["languages"][tag][field] = value;
            return;
        }
        let holder = match name {
            None => button,
            Some(name) => button[name].as_object_mut().unwrap(),
        };
        if let Some(ms) = every_ms {
            holder[field]["every_ms"] = json!(ms);
        }
        let leaf = match inner {
            None => &mut holder[field],
            Some(inner) => &mut holder[field][inner],
        };
        match leaf.as_object_mut() {
            Some(by_language) => {
                by_language.insert(language.unwrap_or("en").into(), value);
            }
            None => *leaf = value,
        }
        return;
    }

    let whole = match inner {
        None => value,
        Some(inner) => json!({ inner: value, "every_ms": every_ms }),
    };
    if let Some(name) = name {
        button.insert(name.into(), json!({ field: whole }));
        return;
    }
    button.retain(|key, _| !ACTIONS.contains(&key.as_str()));
    button.insert(field.into(), whole);
    if let Some(languages) = button.get_mut("languages").and_then(Value::as_object_mut) {
        for tag in &old {
            let entry = languages[tag].as_object_mut().unwrap();
            entry.retain(|key, _| !OLD_ACTIONS.contains(&key.as_str()));
        }
        languages.retain(|_, entry| entry.as_object().is_none_or(|entry| !entry.is_empty()));
        if languages.is_empty() {
            button.remove("languages");
        }
    }
}

fn cell_value(cell: Cell) -> Value {
    json!({
        "row": cell.row,
        "col": cell.col,
        "row_span": cell.row_span,
        "col_span": cell.col_span,
    })
}

/// What holds the look of the button `id`, or of its state `face`.
fn shown_by<'a>(root: &'a mut Value, id: &str, face: Option<usize>) -> &'a mut Map<String, Value> {
    let button = button(root, id);
    match face {
        None => button,
        Some(n) => button["show"]["states"][n].as_object_mut().unwrap(),
    }
}

fn expect(root: &mut Value, change: &Change, language: Option<&str>) {
    match change {
        Change::Widget { id, widget } => widgets::expect_changed(button(root, id), widget),
        Change::ToWidget { id, widget } => widgets::expect_converted(button(root, id), widget),
        // It is of another file.
        Change::WidgetPart { .. } => {}
        Change::States { id, on: true } => {
            let on = json!({ "source": "self.toggle", "states": [{ "value": "on" }] });
            button(root, id).insert("show".into(), on);
        }
        Change::States { id, on: false } => {
            button(root, id).remove("show");
        }
        Change::Action {
            id,
            face: Some(_),
            gesture: EditGesture::LongPress | EditGesture::DoubleTap,
            ..
        } => panic!("a state of `{id}` only has a tap"),
        // A state has its keys in no other language, so the one of the reader is of no matter.
        Change::Action {
            id,
            face: Some(n),
            action,
            ..
        } => {
            let state = shown_by(root, id, Some(*n));
            state.retain(|field, _| !ACTIONS.contains(&field.as_str()));
            if let Some(action) = action {
                expect_action(state, EditGesture::Tap, Some(action), None);
            }
        }
        Change::Action {
            id,
            face: None,
            gesture,
            action,
        } => expect_action(button(root, id), *gesture, action.as_ref(), language),
        Change::Label {
            id,
            face,
            text: None,
            ..
        } => {
            let holder = shown_by(root, id, *face);
            holder.remove("label");
            let Some(languages) = holder.get_mut("languages").and_then(Value::as_object_mut) else {
                return;
            };
            for entry in languages.values_mut() {
                entry.as_object_mut().unwrap().remove("label");
            }
            languages.retain(|_, entry| entry.as_object().is_some_and(|entry| !entry.is_empty()));
            if languages.is_empty() {
                holder.remove("languages");
            }
        }
        Change::Label {
            id,
            face,
            text: Some(text),
            language,
        } => {
            let button = shown_by(root, id, *face);
            match language {
                None => {
                    button.insert("label".into(), json!(text));
                }
                Some(tag) if button.get("label").is_some_and(Value::is_object) => {
                    button["label"][tag.as_str()] = json!(text);
                }
                Some(tag) => {
                    let languages = button.entry("languages").or_insert_with(|| json!({}));
                    languages[tag.as_str()]["label"] = json!(text);
                }
            }
        }
        Change::Cell { id, place, cell } => {
            let (from, pointer, n) = find(root, id);
            button(root, id).insert("position".into(), cell_value(*cell));
            if from != *place {
                let moved = components(root, &pointer).remove(n);
                let target = pointer_of(root, place);
                components(root, &target).push(moved);
            }
        }
        Change::Add(new) => {
            let mut added = Map::new();
            added.insert("id".into(), json!(new.id));
            added.insert("position".into(), cell_value(new.cell));
            added.insert("label".into(), json!(new.label));
            expect_action(&mut added, EditGesture::Tap, new.tap.as_ref(), None);
            let target = pointer_of(root, &new.place);
            components(root, &target).push(Value::Object(added));
        }
        Change::Icon {
            id,
            face,
            icon: picture,
        }
        | Change::Image {
            id,
            face,
            image: picture,
        } => {
            let field = match change {
                Change::Image { .. } => "image",
                _ => "icon",
            };
            let button = button(root, id);
            let holder = match face {
                None => button,
                Some(n) => button["show"]["states"][*n].as_object_mut().unwrap(),
            };
            match picture {
                None => {
                    holder.remove(field);
                }
                Some(Picture::Named(raw) | Picture::File(raw)) => {
                    holder.insert(field.into(), json!(raw));
                }
                Some(Picture::New(id)) => panic!("{id} is not written here"),
            }
        }
        Change::HideLabel { id, hidden } => {
            let button = button(root, id);
            match hidden {
                true => button.insert("hide_label".into(), json!(true)),
                false => button.remove("hide_label"),
            };
        }
        Change::Tone { id, face, tone } => {
            let holder = shown_by(root, id, *face);
            match tone {
                Some(tone) => holder.insert("tone".into(), json!(tone)),
                None => holder.remove("tone"),
            };
        }
        Change::Colour {
            id,
            face,
            token,
            colour,
        } => {
            let holder = shown_by(root, id, *face);
            match colour {
                Some(colour) => {
                    let style = holder.entry("style").or_insert_with(|| json!({}));
                    style[token.as_str()] = json!(colour);
                }
                None => {
                    let style = holder.get_mut("style").and_then(Value::as_object_mut);
                    let is_last = style
                        .is_some_and(|style| style.remove(token).is_some() && style.is_empty());
                    if is_last {
                        holder.remove("style");
                    }
                }
            }
        }
        Change::Copy {
            from,
            id,
            place,
            cell,
        } => {
            let mut copy = button(root, from).clone();
            copy.insert("id".into(), json!(id));
            copy.insert("position".into(), cell_value(*cell));
            let target = pointer_of(root, place);
            components(root, &target).push(Value::Object(copy));
        }
        Change::Remove { id } => {
            let (_, pointer, n) = find(root, id);
            components(root, &pointer).remove(n);
        }
        Change::Grid { place, rows, cols } => {
            let pointer = pointer_of(root, place);
            root.pointer_mut(&pointer).unwrap()["grid"] = json!({ "rows": rows, "cols": cols });
        }
        Change::AddFolder(new) => {
            let mut added = json!({ "id": new.id, "pages": [] });
            if let Some(name) = &new.name {
                added["name"] = json!(name);
            }
            if let Some(after) = said_after(new.after_press) {
                added["after_press"] = json!(after);
            }
            let folders = root.as_object_mut().unwrap();
            let folders = folders.entry("folders").or_insert_with(|| json!([]));
            folders.as_array_mut().unwrap().push(added);
        }
        Change::FolderName { id, text, language } => {
            name_page(folder_in(root, id), Some(text), language.as_ref());
        }
        Change::FolderAfterPress { id, after } => {
            let folder = folder_in(root, id);
            match said_after(*after) {
                Some(after) => folder.insert("after_press".into(), json!(after)),
                None => folder.remove("after_press"),
            };
        }
        // Each test of it says what it wants, whole.
        Change::ActionIn { .. } => panic!("not one of those done at random"),
        Change::AddPage(new) => {
            let mut added = json!({
                "id": page_id(&new.place),
                "grid": { "rows": new.rows, "cols": new.cols },
                "components": [],
            });
            if let Some(name) = &new.name {
                added["name"] = json!(name);
            }
            deck_of(root, folder_of(&new.place)).push(added);
        }
        Change::RemovePage { place } => {
            let id = page_id(place).to_string();
            deck_of(root, folder_of(place)).retain(|page| page["id"] != id);
        }
        Change::RemoveFolder { id } => {
            let folders = root["folders"].as_array_mut().unwrap();
            folders.retain(|folder| folder["id"] != *id);
            if folders.is_empty() {
                root.as_object_mut().unwrap().remove("folders");
            }
        }
        Change::OrderPages { folder, pages } => {
            let place = |page: &Value| pages.iter().position(|id| page["id"] == *id).unwrap();
            deck_of(root, folder.as_deref()).sort_by_key(place);
        }
        Change::PageName {
            place,
            text,
            language,
        } => {
            let id = page_id(place).to_string();
            let deck = deck_of(root, folder_of(place));
            let page = deck.iter_mut().find(|page| page["id"] == id).unwrap();
            name_page(
                page.as_object_mut().unwrap(),
                text.as_deref(),
                language.as_ref(),
            );
        }
        Change::Theme { base, keep_own } => {
            let root = root.as_object_mut().unwrap();
            let is_own = |(key, _): (&String, &Value)| key != "base";
            let theme = root.get_mut("theme").and_then(Value::as_object_mut);
            let theme = theme.filter(|theme| *keep_own && theme.iter().any(is_own));
            let written = base.as_deref().filter(|name| *name != "default");
            match (theme, base, written) {
                (Some(theme), Some(name), _) => {
                    theme.insert("base".into(), json!(name));
                }
                (Some(theme), None, _) => {
                    theme.remove("base");
                }
                (None, _, Some(name)) => {
                    root.insert("theme".into(), json!(name));
                }
                (None, _, None) => {
                    root.remove("theme");
                }
            }
        }
        Change::Background { of, image } => {
            let (holder, field) = match of {
                BackgroundOf::Panel => (root, "panel_background"),
                BackgroundOf::EveryPage => (root, "background"),
                BackgroundOf::Page(place) => {
                    let id = page_id(place).to_string();
                    let mut deck = deck_of(root, folder_of(place)).iter_mut();
                    (deck.find(|page| page["id"] == id).unwrap(), "background")
                }
            };
            let holder = holder.as_object_mut().unwrap();
            match image {
                None => {
                    holder.remove(field);
                }
                Some(Picture::File(path)) => {
                    holder.insert(field.into(), json!({ "image": path }));
                }
                Some(other) => panic!("{other:?} is not written here"),
            }
        }
        Change::Title { text, language } => match language {
            None => root["metadata"]["name"] = json!(text),
            Some(tag) => root["metadata"]["name"][tag.as_str()] = json!(text),
        },
        Change::Game(game) => root["metadata"]["game"] = json!(game),
    }
}

fn page_id(place: &Place) -> &str {
    match place {
        Place::Page { page, .. } => page,
        Place::Sidebar => panic!("the sidebar is no page"),
    }
}

fn folder_of(place: &Place) -> Option<&str> {
    match place {
        Place::Page { folder, .. } => folder.as_deref(),
        Place::Sidebar => None,
    }
}

/// The folder `id`, which is there.
fn folder_in<'a>(root: &'a mut Value, id: &str) -> &'a mut Map<String, Value> {
    let mut folders = root["folders"].as_array_mut().unwrap().iter_mut();
    let folder = folders.find(|folder| folder["id"] == id);
    folder.unwrap().as_object_mut().unwrap()
}

/// `after` as a template says it: without it, a folder closes.
fn said_after(after: AfterPress) -> Option<&'static str> {
    match after {
        AfterPress::Close => None,
        AfterPress::Home => Some("home"),
        AfterPress::Stay => Some("stay"),
    }
}

/// The pages of the root, or of `folder`.
fn deck_of<'a>(root: &'a mut Value, folder: Option<&str>) -> &'a mut Vec<Value> {
    let holder = match folder {
        None => root,
        Some(id) => {
            let folders = root["folders"].as_array_mut().unwrap();
            let folder = folders.iter_mut().find(|folder| folder["id"] == id);
            folder.unwrap()
        }
    };
    holder["pages"].as_array_mut().unwrap()
}

/// Calls `page` so, where it says it in `language`; without `text`, nowhere.
fn name_page(page: &mut Map<String, Value>, text: Option<&str>, language: Option<&LanguageTag>) {
    let Some(text) = text else {
        page.remove("name");
        if let Some(languages) = page.get_mut("languages").and_then(Value::as_object_mut) {
            for entry in languages.values_mut() {
                entry.as_object_mut().unwrap().remove("name");
            }
            languages.retain(|_, entry| *entry != json!({}));
            if languages.is_empty() {
                page.remove("languages");
            }
        }
        return;
    };
    let Some(tag) = language.map(LanguageTag::as_str) else {
        page.insert("name".into(), json!(text));
        return;
    };
    if page.get("name").is_some_and(Value::is_object) {
        page["name"][tag] = json!(text);
    } else if page["languages"].get(tag).is_some() {
        page["languages"][tag]["name"] = json!(text);
    } else {
        // Its own is the English one.
        assert_eq!(tag, "en");
        page.insert("name".into(), json!(text));
    }
}

/// `root` without the spans of one cell, which say nothing.
fn plain(mut root: Value) -> Value {
    fn walk(value: &mut Value) {
        match value {
            Value::Array(all) => all.iter_mut().for_each(walk),
            Value::Object(all) => {
                if let Some(position) = all.get_mut("position").and_then(Value::as_object_mut) {
                    position.retain(|key, span| !(key.ends_with("_span") && *span == 1));
                }
                all.values_mut().for_each(walk);
            }
            _ => {}
        }
    }
    walk(&mut root);
    root
}

/// The first place where `a` and `b` say different things.
fn difference(at: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            keys.into_iter().find_map(|key| {
                let (x, y) = (x.get(key), y.get(key));
                let at = format!("{at}/{key}");
                match (x, y) {
                    (Some(x), Some(y)) => difference(&at, x, y),
                    _ => Some(format!("{at}: expected {x:?}, got {y:?}")),
                }
            })
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(n, (x, y))| difference(&format!("{at}/{n}"), x, y)),
        _ if a == b => None,
        _ => Some(format!("{at}: expected {a}, got {b}")),
    }
}

// --- The sweep ---

/// A button a change can be asked of: in the templates with a mistake, not the
/// one with it.
struct Known {
    id: String,
    place: Place,
    fields: Map<String, Value>,
}

fn known(root: &Value) -> Vec<Known> {
    let mut times: BTreeMap<String, usize> = BTreeMap::new();
    let mut found = Vec::new();
    for (place, pointer) in places(root) {
        for node in components(&mut root.clone(), &pointer) {
            let (Some(id), Some(fields)) = (node["id"].as_str(), node.as_object()) else {
                continue;
            };
            *times.entry(id.to_string()).or_default() += 1;
            if is_well_made(fields) {
                found.push(Known {
                    id: id.to_string(),
                    place: place.clone(),
                    fields: fields.clone(),
                });
            }
        }
    }
    found.retain(|button| times[&button.id] == 1);
    found
}

fn is_well_made(fields: &Map<String, Value>) -> bool {
    let actions = |node: &Map<String, Value>| {
        let has = |field: &str| node.contains_key(field);
        ACTIONS.into_iter().filter(|field| has(field)).count()
    };
    let gesture = |name: &str| {
        fields.get(name).is_none_or(|node| {
            node.as_object()
                .is_some_and(|node| actions(node) == 1 && runs_well(node))
        })
    };
    fn runs_well(node: &Map<String, Value>) -> bool {
        ["loop", "repeat"].iter().all(|field| {
            node.get(*field).is_none_or(|run| {
                let has = |inner: &str| run.get(inner).is_some();
                run.is_object() && has("every_ms") && has("keys") != has("steps")
            })
        })
    }
    let languages = fields.get("languages").is_none_or(|all| {
        all.as_object().is_some_and(|all| {
            all.iter().all(|(tag, entry)| {
                tag != "en" && entry.as_object().is_some_and(|entry| actions(entry) <= 1)
            })
        })
    });
    fields.get("position").is_some_and(Value::is_object)
        && actions(fields) <= 1
        && runs_well(fields)
        && gesture("long_press")
        && gesture("double_tap")
        && languages
        // What a language adds to a button with no tap is a mistake.
        && (actions(fields) == 1 || old_entries(fields).is_empty())
}

fn owned(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| key.to_string()).collect()
}

fn keys(key: &str) -> EditAction {
    EditAction::Keys(owned(&[key]))
}

fn key_step(key: &str, hold_ms: Option<u32>) -> EditStep {
    EditStep::Keys {
        keys: owned(&[key]),
        hold_ms,
    }
}

fn some_steps() -> Vec<EditStep> {
    vec![
        EditStep::Keys {
            keys: owned(&["shift+f7", "f8"]),
            hold_ms: Some(850),
        },
        EditStep::Wait(350),
        EditStep::App("app.home".into()),
        key_step("#", None),
    ]
}

/// One action of each kind. The last one is only for a tap.
fn every_action() -> [EditAction; 8] {
    [
        keys("ctrl+shift+f9"),
        EditAction::Keys(owned(&["f7", "shift+f8"])),
        EditAction::Steps(some_steps()),
        EditAction::Hold("shift+f6".into()),
        EditAction::Loop {
            steps: vec![key_step("f5", None)],
            as_keys: true,
            every_ms: 1750,
        },
        EditAction::Loop {
            steps: some_steps(),
            as_keys: false,
            every_ms: 9000,
        },
        EditAction::App("app.go_to_page:other".into()),
        EditAction::Repeat {
            keys: owned(&["f4"]),
            every_ms: 175,
        },
    ]
}

/// A text with everything that could be taken for YAML.
const HARD_TEXT: &str = "Nuevo: \"é\" # 1, {a} [b] & *c \\ 'd'";

const KINDS: usize = 31;

/// The change number `kind` on `button`, if it can be asked of it.
fn change_of(
    kind: usize,
    button: &Known,
    places: &[(Place, String)],
    language: Option<&str>,
) -> Option<Change> {
    let id = button.id.clone();
    let fields = &button.fields;
    let has_old = !old_entries(fields).is_empty();
    let action = |gesture, action: Option<EditAction>| {
        // `stop_on_key` is only for a button that holds.
        let holds = matches!(action, Some(EditAction::Hold(_)));
        (holds || !fields.contains_key("stop_on_key")).then(|| Change::Action {
            id: id.clone(),
            face: None,
            gesture,
            action,
        })
    };
    let number = |name: &str| {
        let value = fields["position"].get(name).and_then(Value::as_u64);
        u16::try_from(value.unwrap_or(1)).unwrap()
    };
    let cell = Cell {
        row: 11,
        col: 12,
        row_span: number("row_span"),
        col_span: number("col_span"),
    };
    let to = |place: &Place, cell| {
        Some(Change::Cell {
            id: id.clone(),
            place: place.clone(),
            cell,
        })
    };
    match kind {
        0..=7 => action(EditGesture::Tap, Some(every_action()[kind].clone())),
        8..=14 => action(
            EditGesture::LongPress,
            Some(every_action()[kind - 8].clone()),
        ),
        15..=21 => action(
            EditGesture::DoubleTap,
            Some(every_action()[kind - 15].clone()),
        ),
        22 if field_of(fields).is_some() && !has_old => action(EditGesture::Tap, None),
        23 if fields.contains_key("long_press") => action(EditGesture::LongPress, None),
        24 if fields.contains_key("double_tap") => action(EditGesture::DoubleTap, None),
        25 => {
            let by_language = match fields.get("label") {
                Some(Value::Object(_)) => Some(language.unwrap_or("en")),
                Some(_) if fields.contains_key("languages") => language,
                _ => None,
            };
            Some(Change::Label {
                id: id.clone(),
                face: None,
                text: Some(HARD_TEXT.into()),
                language: by_language.map(tag),
            })
        }
        26 => to(&button.place, cell),
        27 => to(
            &button.place,
            Cell {
                row_span: 3,
                col_span: 2,
                ..cell
            },
        ),
        28 | 29 => {
            let now = places
                .iter()
                .position(|(place, _)| *place == button.place)?;
            let next = &places[(now + kind - 27) % places.len()].0;
            to(next, cell)
        }
        30 => Some(Change::Remove { id: id.clone() }),
        _ => None,
    }
}

/// The order `changes` gives them in.
fn rank(change: &Change) -> usize {
    match change {
        Change::AddFolder(_) | Change::AddPage(_) => 0,
        Change::Copy { .. } => 0,
        Change::Remove { .. } => 1,
        Change::Action { .. }
        | Change::ActionIn { .. }
        | Change::Label { .. }
        | Change::Icon { .. }
        | Change::Image { .. }
        | Change::Widget { .. }
        | Change::ToWidget { .. }
        | Change::States { .. } => 2,
        Change::HideLabel { .. } | Change::Tone { .. } | Change::Colour { .. } => 2,
        Change::Cell { .. } => 3,
        Change::Add(_) => 4,
        Change::RemovePage { .. } | Change::RemoveFolder { .. } => 5,
        Change::OrderPages { .. } | Change::PageName { .. } => 5,
        Change::FolderName { .. } | Change::FolderAfterPress { .. } => 5,
        Change::Theme { .. } | Change::Background { .. } => 5,
        Change::Grid { .. } | Change::WidgetPart { .. } => 5,
        // Of the whole template: never in the changes of a draft.
        Change::Title { .. } | Change::Game(_) => 6,
    }
}

fn id_of(change: &Change) -> Option<&str> {
    match change {
        Change::Action { id, .. }
        | Change::ActionIn { id, .. }
        | Change::Label { id, .. }
        | Change::Cell { id, .. }
        | Change::Icon { id, .. }
        | Change::HideLabel { id, .. }
        | Change::Tone { id, .. }
        | Change::Colour { id, .. }
        | Change::Image { id, .. }
        | Change::States { id, .. }
        | Change::Widget { id, .. }
        | Change::ToWidget { id, .. }
        | Change::Remove { id } => Some(id),
        // What is copied stays as it is, with its comments.
        Change::Add(_) | Change::Copy { .. } | Change::Grid { .. } => None,
        Change::AddFolder(_)
        | Change::AddPage(_)
        | Change::FolderName { .. }
        | Change::FolderAfterPress { .. }
        | Change::RemovePage { .. }
        | Change::RemoveFolder { .. }
        | Change::OrderPages { .. }
        | Change::PageName { .. } => None,
        Change::Theme { .. } | Change::Background { .. } | Change::WidgetPart { .. } => None,
        Change::Title { .. } | Change::Game(_) => None,
    }
}

/// Makes `all` in `yaml`, which says `before`, and checks what comes out.
fn check(yaml: &str, before: &Value, all: &[Change], language: Option<&str>) -> Result<(), String> {
    let text = TemplateText::parse(yaml)
        .and_then(|text| text.apply(all, &reading_in(language)))
        .map_err(|error| format!("{error:?}"))?;
    let read = strict_yaml::from_str(&text).map_err(|error| format!("{error}\n{text}"))?;
    let mut expected = before.clone();
    for change in all {
        expect(&mut expected, change, language);
    }
    if let Some(why) = difference("", &plain(expected), &plain(read)) {
        return Err(why);
    }
    let bare = text.replace("\r\n", "");
    if bare.contains('\r') || (yaml.contains('\r') && bare.contains('\n')) {
        return Err("the ends of line are mixed".into());
    }
    check_comments(yaml, before, all, &text)
}

fn check_comments(yaml: &str, root: &Value, all: &[Change], text: &str) -> Result<(), String> {
    let (was, is) = (comments(yaml), comments(text));
    let moves = all.iter().any(|change| match change {
        Change::Cell { id, place, .. } => find(root, id).0 != *place,
        _ => false,
    });
    // A button that moves takes its own with it.
    let in_order = |texts| if moves { sorted(texts) } else { texts };
    let (whole_was, whole_is) = (in_order(texts(&was, true)), in_order(texts(&is, true)));
    if whole_was != whole_is {
        return Err(format!(
            "comments of a whole line: {whole_was:?} are now {whole_is:?}"
        ));
    }

    let (mut may_go, mut must_go) = (BTreeSet::new(), BTreeSet::new());
    for change in all {
        let Some(id) = id_of(change) else { continue };
        let lines = button_lines(yaml, id).ok_or_else(|| format!("where is `{id}`?"))?;
        match change {
            Change::Remove { .. } => must_go.extend(lines),
            // The one beside a picture goes with it.
            Change::Action { .. }
            | Change::Icon { icon: None, .. }
            | Change::Image { image: None, .. } => may_go.extend(lines),
            Change::Label { text: None, .. }
            | Change::HideLabel { hidden: false, .. }
            | Change::Tone { tone: None, .. }
            | Change::Colour { colour: None, .. }
            | Change::ToWidget { .. }
            | Change::States { on: false, .. } => may_go.extend(lines),
            // What was beside a setting that goes.
            Change::Widget { widget, .. } if widget.params.is_empty() => may_go.extend(lines),
            _ => {}
        }
    }
    let mut left = sorted(texts(&is, false));
    for comment in was.iter().filter(|comment| !comment.whole) {
        let kept = left.iter().position(|text| *text == comment.text);
        match kept {
            Some(_) if must_go.contains(&comment.line) => {
                return Err(format!("`{}` was not taken away", comment.text));
            }
            Some(n) => {
                left.remove(n);
            }
            None if may_go.contains(&comment.line) || must_go.contains(&comment.line) => {}
            None => return Err(format!("`{}` is lost", comment.text)),
        }
    }
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("new comments: {left:?}"))
    }
}

/// [`check`], and if it fails, which of the changes does by itself.
fn check_and_blame(
    name: &str,
    yaml: &str,
    before: &Value,
    all: &[Change],
    language: Option<&str>,
) -> Result<(), String> {
    check(yaml, before, all, language).map_err(|why| {
        let alone = all.iter().find_map(|change| {
            let why = check(yaml, before, std::slice::from_ref(change), language).err()?;
            Some(format!("{change:?} alone: {why}"))
        });
        let what = alone.unwrap_or_else(|| format!("only together: {why}"));
        format!("{name}, in {language:?}: {what}")
    })
}

/// The groups of changes of the sweep: in each one every button has another
/// kind of change. A template with few buttons has every kind on each; one
/// with many, every kind on several.
fn rounds(root: &Value, language: Option<&str>) -> Vec<Vec<Change>> {
    let (buttons, places) = (known(root), places(root));
    let count = if buttons.len() >= KINDS { 4 } else { KINDS };
    (0..count)
        .map(|round| {
            let mut all: Vec<Change> = buttons
                .iter()
                .enumerate()
                .filter_map(|(n, button)| {
                    change_of((n + round * 7) % KINDS, button, &places, language)
                })
                .collect();
            all.sort_by_key(rank);
            all
        })
        .filter(|all| !all.is_empty())
        .collect()
}

fn new_button(id: &str, place: Place) -> EditButton {
    EditButton {
        id: id.into(),
        place,
        cell: Cell {
            row: 13,
            col: 14,
            row_span: 1,
            col_span: 2,
        },
        label: HARD_TEXT.into(),
        label_language: None,
        tap: Some(keys("shift+f3")),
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
        on_panel: OnPanel::Shown,
    }
}

/// A button more in every place, and another size for every page.
fn growth(root: &Value) -> Vec<Change> {
    let places = places(root);
    let added = places
        .iter()
        .enumerate()
        .map(|(n, (place, _))| Change::Add(new_button(&format!("added_{n}"), place.clone())));
    let grids = places
        .iter()
        .filter(|(place, _)| *place != Place::Sidebar)
        .map(|(place, _)| Change::Grid {
            place: place.clone(),
            rows: 14,
            cols: 16,
        });
    added.chain(grids).collect()
}

fn emptying(root: &Value) -> Vec<Change> {
    known(root)
        .into_iter()
        .map(|button| Change::Remove { id: button.id })
        .collect()
}

fn tag(raw: &str) -> LanguageTag {
    LanguageTag::parse(raw).unwrap()
}

fn reading_in(language: Option<&str>) -> EditLanguages {
    EditLanguages {
        texts: language.map(tag),
        keys: language.map(tag),
    }
}

#[test]
fn every_kind_of_change_is_asked() {
    // So that a condition of the sweep never leaves a kind out in silence.
    let mut asked = BTreeSet::new();
    for (_, root) in readable() {
        let (buttons, places) = (known(&root), places(&root));
        for kind in 0..KINDS {
            if buttons
                .iter()
                .any(|button| change_of(kind, button, &places, Some("es")).is_some())
            {
                asked.insert(kind);
            }
        }
    }
    assert_eq!(asked, (0..KINDS).collect());
}

#[test]
fn every_change_on_every_template_reads_back() {
    on_every(&readable(), |(found, root)| {
        for (end, yaml) in both_ends(&found.yaml) {
            let name = format!("{} ({end})", found.name());
            for language in [None, Some("es")] {
                for all in rounds(root, language) {
                    check_and_blame(&name, &yaml, root, &all, language)?;
                }
            }
            for all in [growth(root), emptying(root)] {
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
}

#[test]
fn every_comment_stays_but_those_of_what_goes() {
    on_every(&readable(), |(found, root)| {
        let commented = commented(&found.yaml);
        assert_eq!(
            strict_yaml::from_str(&commented).as_ref(),
            Ok(root),
            "{}: the comments of the test changed it",
            found.name()
        );
        for (end, yaml) in both_ends(&commented) {
            let name = format!("{} commented ({end})", found.name());
            for all in rounds(root, Some("es")) {
                check_and_blame(&name, &yaml, root, &all, Some("es"))?;
            }
            for all in [growth(root), emptying(root)] {
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
}

// --- One change at a time ---

/// Two pages, a folder and the sidebar, with a comment in each kind of place.
const COMMENTED: &str = r##"schema_version: "1"
# Made by hand.
metadata: { game: "Game", version: "1", author: "me" }   # the game
grid: { rows: 2, cols: 4 }
pages:
  - id: main
    name: "Main"
    components:
      # Opens the map.
      - id: map
        position: { row: 0, col: 0 }  # top left
        keys:   "m"  # as in the game
        label: 'Map'
        long_press: { keys: "n" }  # the big one
        double_tap: { action: "app.home" }
      # Not used much.
      - { id: bag, position: { row: 0, col: 1 }, keys: "b", label: "Bag & #1" }  # the bag
  - id: more
    grid: { rows: 1, cols: 2 }
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "w", label: { en: "Run", es: "Correr" } }
folders:
  - id: tools
    name: "Tools"
    pages:
      - id: main
        components:
          - { id: hammer, position: { row: 0, col: 0 }, keys: "h", label: "Hammer" }  # the hammer
          # The way out.
          - { id: out, position: { row: 0, col: 1 }, action: "app.back", label: "Out" }
sidebar:
  default_side: right
  components:
    # Always at hand.
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }  # the lock
    - { id: open_tools, position: { row: 1, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
"##;

fn read(yaml: &str) -> Value {
    strict_yaml::from_str(yaml).unwrap_or_else(|error| panic!("{error}\n{yaml}"))
}

/// `yaml` with `all` made in it, by the text and by the whole way, which
/// checks it.
fn changed(yaml: &str, all: &[Change], language: Option<&str>) -> String {
    let languages = reading_in(language);
    let text = TemplateText::parse(yaml)
        .and_then(|text| text.apply(all, &languages))
        .unwrap_or_else(|error| panic!("{all:?}: {error:?}"));
    assert_eq!(
        edited(&Revision::new(yaml), all, &languages).as_ref(),
        Ok(&text),
        "{all:?}"
    );
    text
}

fn tap(id: &str, action: EditAction) -> Change {
    gesture(id, EditGesture::Tap, Some(action))
}

fn gesture(id: &str, gesture: EditGesture, action: Option<EditAction>) -> Change {
    Change::Action {
        id: id.into(),
        face: None,
        gesture,
        action,
    }
}

fn page(folder: Option<&str>, page: &str) -> Place {
    Place::Page {
        folder: folder.map(str::to_string),
        page: page.into(),
    }
}

fn cell(row: u16, col: u16) -> Cell {
    Cell {
        row,
        col,
        row_span: 1,
        col_span: 1,
    }
}

fn remove(id: &str) -> Change {
    Change::Remove { id: id.into() }
}

/// The line of `yaml` with `what`, which is in one only.
fn line_with<'a>(yaml: &'a str, what: &str) -> &'a str {
    let lines: Vec<&str> = yaml.lines().filter(|line| line.contains(what)).collect();
    assert_eq!(lines.len(), 1, "`{what}` in {lines:?}");
    lines[0]
}

#[test]
fn a_comment_between_brackets_stays() {
    for (written, wanted) in [
        (
            "keys: [\n          # as in the game\n          \"m\"\n        ]",
            "        keys: \"h\"\n        # as in the game\n        label",
        ),
        (
            "keys: [\n          # as in the game\n          \"m\"  # beside\n        ]  # after",
            "        keys: \"h\"  # after\n        # as in the game\n        label",
        ),
    ] {
        let yaml = COMMENTED.replace(r#"keys:   "m"  # as in the game"#, written);
        assert_ne!(yaml, COMMENTED);
        for yaml in [yaml.clone(), yaml.replace('\n', "\r\n")] {
            let text = changed(&yaml, &[tap("map", keys("h"))], None);
            assert!(text.replace("\r\n", "\n").contains(wanted), "{text}");
        }
    }
    // In a button between braces, and to another kind of action.
    let bag = r#"{ id: bag, position: { row: 0, col: 1 }, keys: "b", label: "Bag & #1" }"#;
    let yaml = COMMENTED.replace(
        bag,
        "{ id: bag, position: { row: 0, col: 1 }, keys: [\n          # the old one\n          \"b\" ], label: \"Bag & #1\" }",
    );
    assert_ne!(yaml, COMMENTED);
    for action in [keys("h"), EditAction::Hold("w".into())] {
        let text = changed(&yaml, &[tap("bag", action)], None);
        assert!(text.contains("\n      # the old one\n"), "{text}");
    }
}

/// Ways of writing it that Plinth loads, some of which YAML itself does not
/// take: brackets and quotes that go on in a line not further in than their key.
#[test]
fn a_template_is_changed_however_it_is_laid_out() {
    let map = r#"        keys:   "m"  # as in the game"#;
    for written in [
        "        keys: [\n          \"m\"\n        ]",
        "        keys: [\n        \"m\",\n        ]  # as in the game",
        "        keys:\n        - \"m\"",
        "        keys: [ # it's one\n      \"m\" ]",
        "        keys:\n          \"m\"",
        "        sublabel: \"one: [\n        two\"\n        keys: [\n          \"m\"\n        ]",
        "        sublabel: 'it''s {\n      two'\n        keys: [\n          \"m\"\n        ]",
        "        sublabel: |\n          it's [\n          - {\n        keys: [\n          \"m\"\n        ]",
        "        sublabel: it's [ {\n        keys: [\n          \"m\"\n        ]",
        "        loop: {\n          keys: \"m\",\n          every_ms: 1000\n        }",
    ] {
        let yaml = COMMENTED.replace(map, written);
        assert_ne!(yaml, COMMENTED);
        for yaml in [yaml.clone(), yaml.replace('\n', "\r\n")] {
            let package = TemplatePackage::single_file(yaml.as_str());
            let opened = open(&package, &EditLanguages::default()).unwrap();
            assert_eq!(opened.read_only, None, "{yaml}");
            let all = [
                tap("map", EditAction::Hold("w".into())),
                Change::Label {
                    id: "map".into(),
                    face: None,
                    text: Some("Chart".into()),
                    language: None,
                },
                Change::Remove { id: "run".into() },
                tap("hammer", keys("shift+h")),
            ];
            let text = changed(&yaml, &all, None);
            let doc = read(&text);
            let button = &doc["pages"][0]["components"][0];
            assert_eq!(button["hold"], json!("w"), "{text}");
            assert_eq!(button["label"], json!("Chart"), "{text}");
            assert_eq!(button["sublabel"], read(&yaml)["pages"][0]["components"][0]["sublabel"]);
            assert_eq!(doc["folders"][0]["pages"][0]["components"][0]["keys"], json!("shift+h"));
        }
    }
}

#[test]
fn only_the_changed_button_changes() {
    for (_, yaml) in both_ends(COMMENTED) {
        // Only the value: not the spaces before it nor the comment after.
        assert_eq!(
            changed(&yaml, &[tap("map", keys("shift+7"))], None),
            yaml.replace(r#""m"  #"#, r#""shift+7"  #"#)
        );
        assert_eq!(
            changed(&yaml, &[tap("bag", keys("h"))], None),
            yaml.replace(r#"keys: "b""#, r#"keys: "h""#)
        );
        assert_eq!(
            changed(&yaml, &[tap("hammer", keys("j"))], None),
            yaml.replace(r#"keys: "h""#, r#"keys: "j""#)
        );
    }

    on_every(&readable(), |(found, root)| {
        for (end, yaml) in both_ends(&found.yaml) {
            let lines: Vec<&str> = yaml.split_inclusive('\n').collect();
            for button in known(root) {
                let name = format!("{} ({end}), `{}`", found.name(), button.id);
                let Some(change) = change_of(0, &button, &[], None) else {
                    continue;
                };
                let text = TemplateText::parse(&yaml)
                    .and_then(|text| text.apply(&[change], &reading_in(None)))
                    .map_err(|error| format!("{name}: {error:?}"))?;
                let own = button_lines(&yaml, &button.id).ok_or(format!("{name}: where?"))?;
                let (before, after) = (lines[..own.start].concat(), lines[own.end..].concat());
                if text == yaml
                    || !text.starts_with(&before)
                    || !text[before.len()..].ends_with(&after)
                {
                    return Err(format!("{name} changed something else, or nothing"));
                }
            }
        }
        Ok(())
    });
}

#[test]
fn a_new_value_is_written_in_line() {
    let steps = EditAction::Steps(vec![
        key_step("a", Some(800)),
        EditStep::Wait(300),
        EditStep::App("app.home".into()),
    ]);
    let expected = json!([
        { "keys": "a", "hold_ms": 800 },
        { "wait_ms": 300 },
        { "action": "app.home" },
    ]);

    // One step in each line of a button in block…
    let text = changed(COMMENTED, &[tap("map", steps.clone())], None);
    let map = &read(&text)["pages"][0]["components"][0];
    assert_eq!(map["steps"], expected);
    assert_eq!(map.get("keys"), None);
    let own = button_lines(&text, "map").unwrap();
    let dashes: Vec<&str> = text
        .lines()
        .skip(own.start + 1)
        .take(own.len() - 1)
        .map(str::trim_start)
        .filter(|line| line.starts_with("- "))
        .collect();
    assert_eq!(dashes.len(), 3, "{text}");
    for (line, what) in dashes.iter().zip([r#""a""#, "300", r#""app.home""#]) {
        assert!(line.contains(what), "`{line}` has no {what}");
    }

    // …and all in the line of one that is in line.
    let text = changed(COMMENTED, &[tap("bag", steps)], None);
    assert_eq!(read(&text)["pages"][0]["components"][1]["steps"], expected);
    assert_eq!(text.lines().count(), COMMENTED.lines().count());
    assert!(line_with(&text, "id: bag").ends_with("  # the bag"));

    let moved = Change::Cell {
        id: "map".into(),
        place: page(None, "main"),
        cell: cell(1, 3),
    };
    assert_eq!(
        changed(COMMENTED, &[moved], None),
        COMMENTED.replace("{ row: 0, col: 0 }  # top", "{ row: 1, col: 3 }  # top")
    );
    let named = Change::Label {
        id: "map".into(),
        face: None,
        text: Some("Carta".into()),
        language: None,
    };
    assert_eq!(
        changed(COMMENTED, &[named], None),
        COMMENTED.replace("label: 'Map'", r#"label: "Carta""#)
    );
}

#[test]
fn a_label_is_written_in_its_language() {
    let label = |id: &str, language: Option<&str>| Change::Label {
        id: id.into(),
        face: None,
        text: Some(HARD_TEXT.into()),
        language: language.map(tag),
    };
    let run = "/pages/1/components/0/label";
    for (language, expected) in [
        ("es", json!({ "en": "Run", "es": HARD_TEXT })),
        ("en", json!({ "en": HARD_TEXT, "es": "Correr" })),
        (
            "fr",
            json!({ "en": "Run", "es": "Correr", "fr": HARD_TEXT }),
        ),
    ] {
        let mut whole = read(COMMENTED);
        *whole.pointer_mut(run).unwrap() = expected;
        let text = changed(COMMENTED, &[label("run", Some(language))], Some(language));
        assert_eq!(read(&text), whole, "{language}");
        assert_eq!(comments(&text), comments(COMMENTED), "{language}");
    }

    let mut whole = read(OLD_WAY);
    whole["pages"][0]["components"][0]["languages"]["es"]["label"] = json!(HARD_TEXT);
    let text = changed(OLD_WAY, &[label("find", Some("es"))], Some("es"));
    assert_eq!(read(&text), whole);
    let mut whole = read(OLD_WAY);
    whole["pages"][0]["components"][0]["label"] = json!(HARD_TEXT);
    let text = changed(OLD_WAY, &[label("find", None)], None);
    assert_eq!(read(&text), whole);
}

#[test]
fn the_other_gestures_are_changed_added_and_taken_away() {
    let map = |text: &str| read(text)["pages"][0]["components"][0].clone();
    let long = |action| gesture("map", EditGesture::LongPress, action);

    assert_eq!(
        changed(COMMENTED, &[long(Some(keys("x")))], None),
        COMMENTED.replace(r#"keys: "n""#, r#"keys: "x""#)
    );
    let text = changed(COMMENTED, &[long(None)], None);
    assert_eq!(map(&text).get("long_press"), None);
    assert_eq!(map(&text)["double_tap"], json!({ "action": "app.home" }));
    assert!(!text.contains("# the big one"), "{text}");
    assert!(text.contains("# as in the game"), "{text}");

    let double = |id: &str, action| gesture(id, EditGesture::DoubleTap, Some(action));
    let held = double("map", EditAction::Hold("shift".into()));
    let text = changed(COMMENTED, &[held], None);
    assert_eq!(map(&text)["double_tap"], json!({ "hold": "shift" }));
    assert_eq!(map(&text)["keys"], "m");
    // On a button with no gesture but its tap.
    let text = changed(COMMENTED, &[double("bag", keys("x"))], None);
    let bag = &read(&text)["pages"][0]["components"][1];
    assert_eq!(bag["double_tap"], json!({ "keys": "x" }));
    assert_eq!(bag["keys"], "b");
    assert_eq!(comments(&text), comments(COMMENTED));
}

#[test]
fn a_button_moves_to_another_page_with_its_comments() {
    let to = |id: &str, place: Place| Change::Cell {
        id: id.into(),
        place,
        cell: cell(0, 2),
    };
    let ids = |text: &str, pointer: &str| -> Vec<String> {
        let root = read(text);
        let list = root.pointer(pointer).unwrap().as_array().unwrap();
        list.iter()
            .map(|button| button["id"].as_str().unwrap().to_string())
            .collect()
    };
    for (_, yaml) in both_ends(COMMENTED) {
        let text = changed(&yaml, &[to("map", page(Some("tools"), "main"))], None);
        assert_eq!(ids(&text, "/pages/0/components"), ["bag"]);
        let there = "/folders/0/pages/0/components";
        assert_eq!(ids(&text, there), ["hammer", "out", "map"]);
        let mut map = read(COMMENTED)["pages"][0]["components"][0].clone();
        map["position"] = json!({ "row": 0, "col": 2 });
        assert_eq!(read(&text).pointer(there).unwrap()[2], map);
        assert!(line_with(&text, r#""m""#).ends_with("  # as in the game"));
        assert!(line_with(&text, "# top left").contains("position:"));
        assert_eq!(
            sorted(texts(&comments(&text), true)),
            sorted(texts(&comments(COMMENTED), true))
        );
    }

    // The last one of a page leaves it with none.
    let text = changed(COMMENTED, &[to("run", Place::Sidebar)], None);
    assert_eq!(read(&text)["pages"][1]["components"], json!([]));
    assert_eq!(
        ids(&text, "/sidebar/components"),
        ["lock", "open_tools", "run"]
    );
}

#[test]
fn the_size_of_a_page_is_written_in_that_page() {
    let grid = |place| Change::Grid {
        place,
        rows: 3,
        cols: 5,
    };
    let size = json!({ "rows": 3, "cols": 5 });
    assert_eq!(
        changed(COMMENTED, &[grid(page(None, "more"))], None),
        COMMENTED.replace("{ rows: 1, cols: 2 }", "{ rows: 3, cols: 5 }")
    );
    // One without its own takes one, and the one of all stays.
    for (place, pointer) in [
        (page(None, "main"), "/pages/0"),
        (page(Some("tools"), "main"), "/folders/0/pages/0"),
    ] {
        let mut expected = read(COMMENTED);
        expected.pointer_mut(pointer).unwrap()["grid"] = size.clone();
        let text = changed(COMMENTED, &[grid(place)], None);
        assert_eq!(read(&text), expected, "{pointer}");
        assert_eq!(expected["grid"], json!({ "rows": 2, "cols": 4 }));
        assert_eq!(texts(&comments(&text), true).len(), 5);
    }
}

#[test]
fn the_sidebar_is_emptied_and_filled() {
    let empty = changed(COMMENTED, &[remove("lock"), remove("open_tools")], None);
    let mut expected = read(COMMENTED);
    expected["sidebar"]["components"] = json!([]);
    assert_eq!(read(&empty), expected);
    assert!(empty.contains("# Always at hand."), "{empty}");
    assert!(!empty.contains("# the lock"), "{empty}");

    let filled = changed(
        &empty,
        &[
            Change::Add(new_button("first", Place::Sidebar)),
            Change::Add(new_button("second", Place::Sidebar)),
        ],
        None,
    );
    let added = |id: &str| {
        json!({
            "id": id,
            "position": { "row": 13, "col": 14, "col_span": 2 },
            "label": HARD_TEXT,
            "keys": "shift+f3",
        })
    };
    expected["sidebar"]["components"] = json!([added("first"), added("second")]);
    assert_eq!(plain(read(&filled)), expected);
    assert!(filled.contains("# Always at hand."), "{filled}");
}

// --- Keys by language ---

/// Keys and texts with their languages beside them.
const NEW_WAY: &str = r#"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - id: edit
        position: { row: 0, col: 0 }
        # The game follows the language.
        keys: { en: "ctrl+a", es: "ctrl+e" }  # by language
        long_press: { keys: { en: "x", es: "y" } }
        double_tap: { loop: { keys: { en: "c", es: "d" }, every_ms: 1000 } }
        label: { en: "Select all", es: "Seleccionar todo" }
      - { id: run, position: { row: 0, col: 1 }, hold: { en: "w", es: "e" }, label: "Run" }
      - { id: zoom, position: { row: 0, col: 2 }, repeat: { keys: { en: "q", es: "r" }, every_ms: 120 }, label: "Zoom" }
      - id: anvil
        position: { row: 0, col: 3 }
        steps:
          en:
            - keys: "j"
          es:
            - keys: "k"
              hold_ms: 100
        label: "Anvil"
      - { id: go, position: { row: 1, col: 0 }, action: { en: "app.home", es: "app.back" }, label: "Go" }
      - { id: plain, position: { row: 1, col: 1 }, keys: "p", label: { en: "Plain", es: "Normal" } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

/// The same with `languages`, as templates were written before.
const OLD_WAY: &str = r#"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - id: find
        position: { row: 0, col: 0 }
        keys: "ctrl+f"
        label: "Find"
        languages:
          # In Spanish.
          es: { keys: "ctrl+b", label: "Buscar" }
          de: { label: "Suchen" }
      - { id: hammer, position: { row: 0, col: 1 }, keys: "h", label: "Hammer", languages: { es: { action: "app.home" } } }
      - { id: anvil, position: { row: 0, col: 2 }, keys: "j", label: "Anvil", languages: { es: { steps: [{ keys: "j" }, { wait_ms: 50 }] }, de: { keys: "k" } } }
      - { id: torch, position: { row: 0, col: 3 }, keys: "t", label: "Torch", languages: { es: { label: "Antorcha" } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

/// `yaml` read, with the fields of its button `n` in `fields` instead of the
/// ones it has; one that is `null` goes.
fn with_fields(yaml: &str, n: usize, fields: Value) -> Value {
    let mut root = read(yaml);
    let button = root["pages"][0]["components"][n].as_object_mut().unwrap();
    for (name, value) in fields.as_object().unwrap() {
        if value.is_null() {
            assert!(button.remove(name).is_some(), "it had no `{name}`");
        } else {
            button.insert(name.clone(), value.clone());
        }
    }
    root
}

#[test]
fn keys_by_language_change_only_in_mine() {
    let looped = |key: &str| EditAction::Loop {
        steps: vec![key_step(key, None)],
        as_keys: true,
        every_ms: 1000,
    };
    let repeated = EditAction::Repeat {
        keys: owned(&["h"]),
        every_ms: 120,
    };
    let stepped = EditAction::Steps(vec![key_step("h", None)]);
    let edit = |action| tap("edit", action);
    let other = |g, action| gesture("edit", g, Some(action));
    let old_steps = json!([{ "keys": "j" }, { "wait_ms": 50 }]);
    #[rustfmt::skip]
    let cases = [
        // Beside the keys: the entry of the language, a new one, or English.
        (NEW_WAY, 0, Some("es"), edit(keys("h")), json!({ "keys": { "en": "ctrl+a", "es": "h" } })),
        (NEW_WAY, 0, Some("en"), edit(keys("h")), json!({ "keys": { "en": "h", "es": "ctrl+e" } })),
        (NEW_WAY, 0, None, edit(keys("h")), json!({ "keys": { "en": "h", "es": "ctrl+e" } })),
        (NEW_WAY, 0, Some("fr"), edit(keys("h")), json!({ "keys": { "en": "ctrl+a", "es": "ctrl+e", "fr": "h" } })),
        (NEW_WAY, 0, Some("es"), other(EditGesture::LongPress, keys("h")), json!({ "long_press": { "keys": { "en": "x", "es": "h" } } })),
        (NEW_WAY, 0, Some("es"), other(EditGesture::DoubleTap, looped("h")), json!({ "double_tap": { "loop": { "keys": { "en": "c", "es": "h" }, "every_ms": 1000 } } })),
        (NEW_WAY, 1, Some("es"), tap("run", EditAction::Hold("h".into())), json!({ "hold": { "en": "w", "es": "h" } })),
        (NEW_WAY, 2, Some("es"), tap("zoom", repeated), json!({ "repeat": { "keys": { "en": "q", "es": "h" }, "every_ms": 120 } })),
        (NEW_WAY, 3, Some("es"), tap("anvil", stepped.clone()), json!({ "steps": { "en": [{ "keys": "j" }], "es": [{ "keys": "h" }] } })),
        (NEW_WAY, 4, Some("es"), tap("go", EditAction::App("app.next_page".into())), json!({ "action": { "en": "app.home", "es": "app.next_page" } })),
        // Its texts are by language, but not its keys.
        (NEW_WAY, 5, Some("es"), tap("plain", keys("h")), json!({ "keys": "h" })),

        // In `languages`: the same.
        (OLD_WAY, 0, Some("es"), tap("find", keys("h")), json!({ "languages": { "es": { "keys": "h", "label": "Buscar" }, "de": { "label": "Suchen" } } })),
        (OLD_WAY, 0, Some("en"), tap("find", keys("h")), json!({ "keys": "h" })),
        (OLD_WAY, 0, None, tap("find", keys("h")), json!({ "keys": "h" })),
        (OLD_WAY, 0, Some("de"), tap("find", keys("h")), json!({ "languages": { "es": { "keys": "ctrl+b", "label": "Buscar" }, "de": { "label": "Suchen", "keys": "h" } } })),
        (OLD_WAY, 0, Some("fr"), tap("find", keys("h")), json!({ "languages": { "es": { "keys": "ctrl+b", "label": "Buscar" }, "de": { "label": "Suchen" }, "fr": { "keys": "h" } } })),
        (OLD_WAY, 1, None, tap("hammer", keys("x")), json!({ "keys": "x" })),
        (OLD_WAY, 1, Some("es"), tap("hammer", EditAction::App("app.back".into())), json!({ "languages": { "es": { "action": "app.back" } } })),
        (OLD_WAY, 2, Some("es"), tap("anvil", stepped), json!({ "languages": { "es": { "steps": [{ "keys": "h" }] }, "de": { "keys": "k" } } })),
        (OLD_WAY, 2, Some("de"), tap("anvil", keys("h")), json!({ "languages": { "es": { "steps": old_steps }, "de": { "keys": "h" } } })),
        (OLD_WAY, 3, Some("es"), tap("torch", keys("h")), json!({ "keys": "h" })),
    ];
    for (yaml, n, language, change, fields) in cases {
        for (end, yaml) in both_ends(yaml) {
            let text = changed(&yaml, std::slice::from_ref(&change), language);
            let what = format!("{change:?} in {language:?} ({end})");
            assert_eq!(read(&text), with_fields(&yaml, n, fields.clone()), "{what}");
            assert_eq!(comments(&text), comments(&yaml), "{what}");
        }
    }
}

#[test]
fn another_kind_of_action_changes_every_language() {
    let steps = || EditAction::Steps(vec![key_step("h", None), EditStep::Wait(60)]);
    let written = json!([{ "keys": "h" }, { "wait_ms": 60 }]);
    let loop_of_steps = EditAction::Loop {
        steps: vec![key_step("h", None), EditStep::Wait(60)],
        as_keys: false,
        every_ms: 1000,
    };
    let double = |action| gesture("edit", EditGesture::DoubleTap, Some(action));
    let long = |action| gesture("edit", EditGesture::LongPress, Some(action));
    #[rustfmt::skip]
    let cases = [
        (NEW_WAY, 0, Some("es"), tap("edit", steps()), json!({ "keys": null, "steps": written })),
        (NEW_WAY, 0, None, tap("edit", EditAction::Hold("h".into())), json!({ "keys": null, "hold": "h" })),
        (NEW_WAY, 0, Some("es"), long(steps()), json!({ "long_press": { "steps": written } })),
        (NEW_WAY, 0, Some("es"), double(loop_of_steps), json!({ "double_tap": { "loop": { "steps": written, "every_ms": 1000 } } })),
        (NEW_WAY, 1, Some("es"), tap("run", keys("h")), json!({ "hold": null, "keys": "h" })),
        (NEW_WAY, 3, Some("es"), tap("anvil", keys("h")), json!({ "steps": null, "keys": "h" })),

        // The texts of an entry stay, and what is left empty goes.
        (OLD_WAY, 0, Some("es"), tap("find", steps()), json!({ "keys": null, "steps": written, "languages": { "es": { "label": "Buscar" }, "de": { "label": "Suchen" } } })),
        (OLD_WAY, 0, None, tap("find", steps()), json!({ "keys": null, "steps": written, "languages": { "es": { "label": "Buscar" }, "de": { "label": "Suchen" } } })),
        (OLD_WAY, 1, None, tap("hammer", steps()), json!({ "keys": null, "steps": written, "languages": null })),
        // In Spanish it is another kind of action already.
        (OLD_WAY, 1, Some("es"), tap("hammer", keys("x")), json!({ "keys": "x", "languages": null })),
        (OLD_WAY, 2, None, tap("anvil", EditAction::Hold("h".into())), json!({ "keys": null, "hold": "h", "languages": null })),
        (OLD_WAY, 3, Some("es"), tap("torch", steps()), json!({ "keys": null, "steps": written })),
    ];
    for (yaml, n, language, change, fields) in cases {
        for (end, yaml) in both_ends(yaml) {
            let text = changed(&yaml, std::slice::from_ref(&change), language);
            let what = format!("{change:?} in {language:?} ({end})");
            assert_eq!(read(&text), with_fields(&yaml, n, fields.clone()), "{what}");
            let whole = |yaml: &str| texts(&comments(yaml), true);
            assert_eq!(whole(&text), whole(&yaml), "{what}");
        }
    }
}

// --- Opening and saving ---

#[test]
fn a_template_is_opened_as_it_is_written() {
    let opened = open(
        &TemplatePackage::single_file(COMMENTED),
        &EditLanguages::default(),
    )
    .unwrap();
    assert_eq!(opened.read_only, None);
    let template = opened.template;
    let button = |id: &str| template.buttons.iter().find(|b| b.id == id).unwrap();

    let map = button("map");
    assert_eq!(map.place, page(None, "main"));
    assert_eq!(map.cell, cell(0, 0));
    assert_eq!(map.label, "Map");
    assert_eq!(map.tap, Some(keys("m")));
    assert_eq!(map.long_press, Some(keys("n")));
    assert_eq!(map.double_tap, Some(EditAction::App("app.home".into())));
    assert_eq!(button("run").tap, Some(EditAction::Hold("w".into())));
    assert_eq!(button("hammer").place, page(Some("tools"), "main"));
    assert_eq!(button("lock").place, Place::Sidebar);

    // The size of a page is what its buttons take, or more if it says so.
    let size = |place: Place| {
        let page = template.pages.iter().find(|p| p.place == place).unwrap();
        (page.rows, page.cols, page.min_rows, page.min_cols)
    };
    assert_eq!(size(page(None, "main")), (2, 4, 2, 4));
    assert_eq!(size(page(None, "more")), (1, 2, 1, 2));
    let [tools] = template.folders.as_slice() else {
        panic!("{:?}", template.folders);
    };
    assert_eq!(
        (tools.id.as_str(), tools.name.as_deref(), &tools.parent),
        ("tools", Some("Tools"), &None)
    );
}

#[test]
fn a_template_is_opened_in_the_languages_asked() {
    for (yaml, id, own, spanish) in [
        (
            NEW_WAY,
            "edit",
            ("Select all", "ctrl+a"),
            ("Seleccionar todo", "ctrl+e"),
        ),
        (OLD_WAY, "find", ("Find", "ctrl+f"), ("Buscar", "ctrl+b")),
    ] {
        for (language, (label, key)) in [("en", own), ("es", spanish)] {
            let package = TemplatePackage::single_file(yaml);
            let opened = open(&package, &reading_in(Some(language))).unwrap();
            let buttons = opened.template.buttons;
            let button = buttons.iter().find(|b| b.id == id).unwrap();
            assert_eq!(button.label, label, "{id} in {language}");
            assert_eq!(button.tap, Some(keys(key)), "{id} in {language}");
            assert!(button.changes_every_language, "{id} in {language}");
            let lock = buttons.iter().find(|b| b.id == "lock").unwrap();
            assert_eq!(lock.label_language, None);
            assert_eq!(lock.keys_language, None);
            assert!(!lock.changes_every_language);
            if language == "es" {
                assert_eq!(button.label_language, Some(tag("es")), "{id}");
                assert_eq!(button.keys_language, Some(tag("es")), "{id}");
            }
        }
    }
}

#[test]
fn opening_and_saving_untouched_writes_the_same_bytes() {
    on_every(&that_load(), |found| {
        for (end, yaml) in both_ends(&found.yaml) {
            for language in [None, Some("es")] {
                let name = format!("{} ({end}), in {language:?}", found.name());
                let languages = reading_in(language);
                let opened = open(&found.package(yaml.clone()), &languages)
                    .map_err(|error| format!("{name}: {error:?}"))?;
                if opened.read_only.is_some() || opened.revision.text() != yaml {
                    return Err(format!("{name}: was not opened as it is"));
                }
                let root = read(&yaml);
                let ids: BTreeSet<String> = known(&root).into_iter().map(|b| b.id).collect();
                let seen: BTreeSet<String> = opened
                    .template
                    .buttons
                    .iter()
                    .map(|button| button.id.clone())
                    .collect();
                if ids.is_empty() || seen != ids {
                    return Err(format!("{name}: has {ids:?}, but {seen:?} are seen"));
                }
                let untouched = changes(&opened.template, &opened.template.clone());
                if !untouched.is_empty() {
                    return Err(format!("{name}: {untouched:?} was asked by nobody"));
                }
                match edited(&opened.revision, &untouched, &languages) {
                    Ok(saved) if saved == yaml => {}
                    Ok(_) => return Err(format!("{name}: other bytes")),
                    Err(error) => return Err(format!("{name}: {error:?}")),
                }
            }
        }
        Ok(())
    });
}

#[test]
fn what_was_not_asked_is_not_written() {
    let revision = Revision::new(COMMENTED);
    let to = |id: &str, place| Change::Cell {
        id: id.into(),
        place,
        cell: cell(0, 3),
    };
    let good = tap("map", keys("h"));
    assert!(edited(&revision, std::slice::from_ref(&good), &reading_in(None)).is_ok());

    // Changes of what is not in the file: none of them could be read back.
    let tricked = [
        tap("nobody", keys("h")),
        gesture("nobody", EditGesture::LongPress, None),
        Change::Label {
            id: "nobody".into(),
            face: None,
            text: Some("Nobody".into()),
            language: None,
        },
        to("nobody", page(None, "main")),
        to("map", page(None, "nowhere")),
        to("map", page(Some("nowhere"), "main")),
        Change::Add(new_button("new", page(None, "nowhere"))),
        remove("nobody"),
        Change::Grid {
            place: page(None, "nowhere"),
            rows: 3,
            cols: 3,
        },
    ];
    for change in tricked {
        // With one that is right too: it is all or nothing.
        for all in [vec![change.clone()], vec![good.clone(), change.clone()]] {
            assert_eq!(
                edited(&revision, &all, &reading_in(None)),
                Err(EditError::NotWhatWasAsked),
                "{all:?}"
            );
        }
    }
}

#[test]
fn an_alias_is_seen_and_not_edited() {
    let aliased = COMMENTED
        .replace(r#"keys:   "m""#, r#"keys: &map "m""#)
        .replace(r#"keys: "b""#, "keys: *map");
    let package = TemplatePackage::single_file(aliased.clone());
    let opened = open(&package, &EditLanguages::default()).unwrap();
    assert_eq!(opened.read_only, Some(EditError::Shortcuts));
    let bag = opened.template.buttons.iter().find(|b| b.id == "bag");
    assert_eq!(bag.unwrap().tap, Some(keys("m")));

    let only_the_anchor = COMMENTED.replace(r#"keys:   "m""#, r#"keys: &map "m""#);
    for yaml in [aliased, only_the_anchor] {
        assert_eq!(
            TemplateText::parse(&yaml).err(),
            Some(EditError::Shortcuts),
            "{yaml}"
        );
        assert_eq!(
            edited(
                &Revision::new(&yaml),
                &[tap("lock", keys("h"))],
                &EditLanguages::default()
            ),
            Err(EditError::Shortcuts)
        );
    }

    // In a text or in a comment they are only signs.
    let signs = COMMENTED
        .replace("# Made by hand.", "# Made by hand: &one *two.")
        .replace("'Map'", "'&map *map'");
    let package = TemplatePackage::single_file(signs.clone());
    assert_eq!(
        open(&package, &EditLanguages::default()).unwrap().read_only,
        None
    );
    assert_eq!(
        changed(&signs, &[tap("bag", keys("*"))], None),
        signs.replace(r#"keys: "b""#, r#"keys: "*""#)
    );
}

// --- What goes along with an action ---

/// Buttons that hold a key with each gesture, written in a line and in several.
const HELD: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "w", stop_on_key: false, label: "Run" }
      - id: walk
        position: { row: 0, col: 1 }
        # As in the game.
        hold: "shift+w"
        stop_on_key: true
        label: "Walk"
      - { id: aim, position: { row: 0, col: 2 }, keys: "a", long_press: { hold: "e" }, stop_on_key: false, label: "Aim" }
      - id: dive
        position: { row: 0, col: 3 }
        keys: "d"
        double_tap: { hold: "c" }
        label: "Dive"
        stop_on_key: false
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

/// Whether the panel would show `yaml`, and why not.
fn loads(yaml: &str) -> Result<(), String> {
    let catalog = ActionCatalog::from_actions([ActionId::new("demo.open_map")]);
    FsTemplateSource::new(catalog)
        .unwrap()
        .load_package(&TemplatePackage::single_file(yaml))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Makes `all` in [`HELD`], with each end of line: the button `id` has
/// `stop_on_key` only if it `stays`, and nothing else is touched.
fn check_stop_on_key(id: &str, all: &[Change], stays: bool) {
    for (end, yaml) in both_ends(HELD) {
        let text = changed(&yaml, all, None);
        let mut expected = read(&yaml);
        for change in all {
            expect(&mut expected, change, None);
        }
        if !stays {
            let gone = button(&mut expected, id).remove("stop_on_key");
            assert!(gone.is_some(), "`{id}` had it");
        }
        assert_eq!(read(&text), expected, "{all:?} ({end})");
        assert_eq!(loads(&text), Ok(()), "{all:?} ({end})\n{text}");
        assert_eq!(comments(&text).len(), 1, "{all:?} ({end})\n{text}");
    }
}

#[test]
fn changing_a_hold_takes_stop_on_key_away() {
    assert_eq!(loads(HELD), Ok(()));
    let looped = EditAction::Loop {
        steps: vec![key_step("f", None)],
        as_keys: true,
        every_ms: 500,
    };
    let steps = EditAction::Steps(vec![
        key_step("f", None),
        EditStep::Wait(100),
        key_step("g", None),
    ]);
    let repeated = EditAction::Repeat {
        keys: owned(&["f"]),
        every_ms: 500,
    };
    let app = EditAction::App("app.switch_sidebar".into());
    let any_gesture = [keys("f"), steps, looped, app];

    for id in ["run", "walk"] {
        for action in any_gesture.iter().chain([&repeated]) {
            check_stop_on_key(id, &[tap(id, action.clone())], false);
        }
    }
    for (id, its) in [
        ("aim", EditGesture::LongPress),
        ("dive", EditGesture::DoubleTap),
    ] {
        for action in &any_gesture {
            check_stop_on_key(id, &[gesture(id, its, Some(action.clone()))], false);
        }
        check_stop_on_key(id, &[gesture(id, its, None)], false);
    }
}

#[test]
fn stop_on_key_stays_while_a_gesture_holds() {
    let hold = |key: &str| EditAction::Hold(key.into());
    // Another key.
    check_stop_on_key("run", &[tap("run", hold("s"))], true);
    check_stop_on_key("walk", &[tap("walk", hold("s"))], true);
    check_stop_on_key(
        "aim",
        &[gesture("aim", EditGesture::LongPress, Some(hold("s")))],
        true,
    );
    // Another gesture than the one that holds.
    check_stop_on_key("aim", &[tap("aim", keys("s"))], true);
    check_stop_on_key(
        "aim",
        &[gesture("aim", EditGesture::DoubleTap, Some(keys("s")))],
        true,
    );
    check_stop_on_key(
        "run",
        &[gesture("run", EditGesture::LongPress, Some(keys("s")))],
        true,
    );
}

/// A game action and a macro with one, which are read and not made here.
const UNKNOWN: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, action: "demo.open_map", long_press: { keys: "n" }, label: "Map" }
      - id: combo
        position: { row: 0, col: 1 }
        steps:
          - action: demo.open_map  # the map
          - wait_ms: 100
          - keys: "c"
        label: "Combo"
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

#[test]
fn an_unknown_action_is_kept() {
    let languages = EditLanguages::default();
    let package = TemplatePackage::single_file(UNKNOWN);
    let opened = open(&package, &languages).unwrap();
    let unknown = EditAction::Other("demo.open_map".into());
    let combo = EditAction::Steps(vec![
        EditStep::Other("demo.open_map".into()),
        EditStep::Wait(100),
        key_step("c", None),
    ]);
    let tap_of = |all: &[EditButton], id: &str| {
        let found = all.iter().find(|button| button.id == id);
        found.unwrap().tap.clone()
    };
    assert_eq!(
        tap_of(&opened.template.buttons, "map"),
        Some(unknown.clone())
    );
    assert_eq!(
        tap_of(&opened.template.buttons, "combo"),
        Some(combo.clone())
    );

    // Everything else of both buttons is changed.
    let mut draft = opened.template.clone();
    for button in &mut draft.buttons {
        match button.id.as_str() {
            "map" => button.long_press = Some(keys("x")),
            "combo" => button.double_tap = Some(EditAction::Hold("c".into())),
            _ => continue,
        }
        button.label = format!("{} 2", button.label);
        // They change places.
        button.cell.col = 1 - button.cell.col;
    }
    let asked = changes(&opened.template, &draft);
    let text = edited(&opened.revision, &asked, &languages).unwrap();
    assert_eq!(loads(&text), Ok(()), "{text}");
    assert!(
        text.contains("- action: demo.open_map  # the map"),
        "{text}"
    );
    let again = open(&TemplatePackage::single_file(text), &languages).unwrap();
    assert_eq!(again.template.buttons, draft.buttons);
    assert_eq!(tap_of(&again.template.buttons, "map"), Some(unknown));
    assert_eq!(tap_of(&again.template.buttons, "combo"), Some(combo));

    // One that is known can take its place.
    let text = changed(UNKNOWN, &[tap("map", keys("m"))], None);
    let mut root = read(&text);
    let map = button(&mut root, "map");
    assert_eq!((map.get("action"), &map["keys"]), (None, &json!("m")));
    assert_eq!(map["long_press"], json!({ "keys": "n" }));
}

/// `yaml` opened by who reads in `language`.
fn opened_in(yaml: &str, language: &str) -> EditTemplate {
    open(
        &TemplatePackage::single_file(yaml),
        &reading_in(Some(language)),
    )
    .unwrap()
    .template
}

fn name_in(yaml: &str, language: &str, id: &str) -> String {
    let buttons = opened_in(yaml, language).buttons;
    let button = buttons.into_iter().find(|button| button.id == id);
    button.unwrap().label
}

/// `yaml` once who reads in `language` calls the button `id` `name`: opened,
/// changed and written, as the settings do it.
fn renamed(yaml: &str, language: &str, id: &str, name: &str) -> String {
    let from = opened_in(yaml, language);
    let mut draft = from.clone();
    let button = draft.buttons.iter_mut().find(|button| button.id == id);
    button.unwrap().label = name.into();
    changed(yaml, &changes(&from, &draft), Some(language))
}

/// `yaml` read, with `name` at `pointer`, where there is a text already.
fn with_name(yaml: &str, pointer: &str, name: &str) -> Value {
    let mut root = read(yaml);
    let place = root.pointer_mut(pointer).unwrap();
    assert!(place.is_string(), "{pointer}: {place}");
    *place = json!(name);
    root
}

/// The button `edit` of [`NEW_WAY`] and `find` of [`OLD_WAY`] are the first ones.
const FIRST: &str = "/pages/0/components/0";

#[test]
fn the_name_changes_in_the_language_shown() {
    for (yaml, id, language, place) in [
        (NEW_WAY, "edit", "en", "label/en"),
        (NEW_WAY, "edit", "es", "label/es"),
        (OLD_WAY, "find", "en", "label"),
        (OLD_WAY, "find", "es", "languages/es/label"),
        (OLD_WAY, "find", "de", "languages/de/label"),
    ] {
        let text = renamed(yaml, language, id, "Another");
        let case = format!("{id} in {language}");
        assert_eq!(
            read(&text),
            with_name(yaml, &format!("{FIRST}/{place}"), "Another"),
            "{case}"
        );
        assert_eq!(name_in(&text, language, id), "Another", "{case}");
    }
}

#[test]
fn the_other_languages_stay() {
    for (yaml, id, languages) in [
        (NEW_WAY, "edit", &["en", "es"][..]),
        (OLD_WAY, "find", &["en", "es", "de"][..]),
    ] {
        for mine in languages {
            let text = renamed(yaml, mine, id, "Another");
            for other in languages.iter().filter(|other| *other != mine) {
                assert_eq!(
                    name_in(&text, other, id),
                    name_in(yaml, other, id),
                    "{id} in {other}, changed in {mine}"
                );
            }
            assert_eq!(comments(&text), comments(yaml), "{id} in {mine}");
        }
    }
}

#[test]
fn a_name_not_in_my_language_changes_the_english() {
    let edit = |language: &str| {
        let buttons = opened_in(NEW_WAY, language).buttons;
        buttons
            .into_iter()
            .find(|button| button.id == "edit")
            .unwrap()
    };
    // It is said, so that the card can say it too.
    assert_eq!(edit("fr").label, "Select all");
    assert_eq!(edit("fr").label_language, Some(tag("en")));

    // The first two have no French, each in its way; the last one has no languages.
    for (yaml, id, pointer) in [
        (NEW_WAY, "edit", format!("{FIRST}/label/en")),
        (OLD_WAY, "find", format!("{FIRST}/label")),
        (NEW_WAY, "run", "/pages/0/components/1/label".into()),
    ] {
        let text = renamed(yaml, "fr", id, "Another");
        assert_eq!(read(&text), with_name(yaml, &pointer, "Another"), "{id}");
        assert_eq!(name_in(&text, "en", id), "Another", "{id}");
        assert_eq!(name_in(&text, "es", id), {
            match id {
                "run" => "Another".to_string(),
                _ => name_in(yaml, "es", id),
            }
        });
    }
}

/// A page with a button, and nothing of the sidebar, which a template has to have.
const WITHOUT_SIDEBAR: &str = r#"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
"#;

#[test]
fn an_empty_sidebar_takes_a_button() {
    for sidebar in [
        "sidebar: { default_side: right }\n",
        "sidebar: { default_side: right, components: [] }\n",
        "sidebar:\n  default_side: right\n",
        "sidebar:\n  default_side: right\n  components: []\n",
    ] {
        for (end, yaml) in both_ends(&format!("{WITHOUT_SIDEBAR}{sidebar}")) {
            let from = opened_in(&yaml, "en");
            assert!(from.buttons.iter().all(|b| b.place != Place::Sidebar));
            let mut draft = from.clone();
            let mut new = new_button("button_1", Place::Sidebar);
            new.cell = cell(0, 0);
            draft.buttons.push(new.clone());

            let text = changed(&yaml, &changes(&from, &draft), Some("en"));

            assert_eq!(loads(&text), Ok(()), "{sidebar} ({end})");
            let there: Vec<EditButton> = opened_in(&text, "en")
                .buttons
                .into_iter()
                .filter(|button| button.place == Place::Sidebar)
                .collect();
            assert_eq!(there, [new], "{sidebar} ({end})");
            let mut others = read(&text);
            others["sidebar"] = read(&yaml)["sidebar"].clone();
            assert_eq!(others, read(&yaml), "{sidebar} ({end})");
        }
    }
}

// --- The title and the game ---

/// The lines of the `metadata` of `yaml`, the one of the template.
fn metadata_lines(yaml: &str) -> Range<usize> {
    let lines: Vec<&str> = yaml.lines().collect();
    let starts = |line: &&str| line.starts_with("metadata:") || line.starts_with("\"metadata\":");
    let start = lines.iter().position(starts).expect("it has metadata");
    let after = lines.iter().skip(start + 1);
    let within = after.take_while(|line| {
        let closes = line.starts_with(['}', ']']);
        says_nothing(line) || indent_of(line) > 0 || closes
    });
    start..start + 1 + within.count()
}

/// Whether `after` is `before` line by line but for its `metadata`.
fn only_the_metadata_changes(before: &str, after: &str) -> Result<(), String> {
    // With their ends: `lines` would take the `\r` away.
    let was: Vec<&str> = before.split_inclusive('\n').collect();
    let is: Vec<&str> = after.split_inclusive('\n').collect();
    let metadata = metadata_lines(before);
    let rest = was.len() - metadata.end;
    if is.len() < metadata.start + rest {
        return Err("lines are lost".into());
    }
    if was[..metadata.start] != is[..metadata.start] {
        return Err("what is before the metadata changed".into());
    }
    if was[metadata.end..] != is[is.len() - rest..] {
        return Err("what is after the metadata changed".into());
    }
    Ok(())
}

fn retitle(text: &str, language: Option<&str>) -> Change {
    Change::Title {
        text: text.into(),
        language: language.map(tag),
    }
}

/// Those of the repository with one line, or lines, of `metadata`.
fn with_metadata() -> Vec<(Found, Value)> {
    let mut all = readable();
    all.retain(|(_, root)| root.get("metadata").is_some_and(Value::is_object));
    assert!(all.len() >= LEAST_FILES, "only {}", all.len());
    all
}

/// With no title it gets one, and with one, or one for each language, it has
/// this alone.
#[test]
fn titling_every_template_changes_only_its_title() {
    on_every(&with_metadata(), |(found, root)| {
        for (end, yaml) in both_ends(&found.yaml) {
            for title in ["Mist 2", "霧の谷 🐺", HARD_TEXT] {
                let change = [retitle(title, None)];
                let name = format!("{} ({end}), {title}", found.name());
                check_and_blame(&name, &yaml, root, &change, None)?;
                let text = retitled(&yaml, title).map_err(|error| format!("{name}: {error:?}"))?;
                let said = strict_yaml::from_str(&text).map_err(|error| error.to_string())?;
                if said["metadata"]["name"] != json!(title) {
                    return Err(format!("{name}: {}", said["metadata"]));
                }
                only_the_metadata_changes(&yaml, &text).map_err(|why| format!("{name}: {why}"))?;
                // Titled again, it is as if it had been so at first.
                let again = retitled(&text, "Raid").and_then(|text| retitled(&text, title));
                if again.as_deref() != Ok(text.as_str()) {
                    return Err(format!("{name}: titled three times it is another"));
                }
            }
        }
        Ok(())
    });
}

/// The ways a title by language is written: each with the text it is in.
const BY_LANGUAGE: [&str; 4] = [
    "metadata: { name: { en: \"Mist\", es: 'Niebla' }, game: \"Demo\" }   # the head\n",
    "metadata:\n  # What people call it.\n  name: { en: \"Mist\", es: 'Niebla' }  # by language\n  game: \"Demo\"\n",
    "metadata:\n  game: \"Demo\"\n  name:\n    en: \"Mist\"\n    es: 'Niebla'\n",
    "metadata:\n  name: { en: \"Mist\",\n    es: 'Niebla' }\n  game: \"Demo\"\n",
];

#[test]
fn a_title_by_language_becomes_one() {
    for head in BY_LANGUAGE {
        let yaml = format!("# Mine.\n{head}# The pages.\npages: []  # none\n");
        let root = read(&yaml);
        for (end, yaml) in both_ends(&yaml) {
            let name = format!("{head} ({end})");
            for (change, title) in [
                (retitle("Mist 2", None), json!("Mist 2")),
                // For who has it by language, only theirs.
                (
                    retitle("Bruma", Some("es")),
                    json!({ "en": "Mist", "es": "Bruma" }),
                ),
                (
                    retitle("Fog", Some("en")),
                    json!({ "en": "Fog", "es": "Niebla" }),
                ),
            ] {
                let all = [change];
                check_and_blame(&name, &yaml, &root, &all, None).unwrap();
                let text = changed(&yaml, &all, None);
                assert_eq!(read(&text)["metadata"]["name"], title, "{name}");
                assert_eq!(read(&text)["metadata"]["game"], json!("Demo"), "{name}");
                only_the_metadata_changes(&yaml, &text)
                    .unwrap_or_else(|why| panic!("{name}: {why}"));
            }
        }
    }
}

#[test]
fn the_game_changes_alone() {
    let game = [Change::Game("V Rising".into())];
    let text = changed(COMMENTED, &game, None);
    assert_eq!(
        text,
        COMMENTED.replace("game: \"Game\"", "game: \"V Rising\"")
    );
    // With the title, both are written.
    let both = [retitle("Mist", None), Change::Game("V Rising".into())];
    let text = changed(COMMENTED, &both, None);
    let metadata = json!({ "game": "V Rising", "version": "1", "author": "me", "name": "Mist" });
    assert_eq!(read(&text)["metadata"], metadata);
    only_the_metadata_changes(COMMENTED, &text).unwrap();

    on_every(&with_metadata(), |(found, root)| {
        for (end, yaml) in both_ends(&found.yaml) {
            let name = format!("{} ({end})", found.name());
            for game in ["V Rising", "", HARD_TEXT] {
                let change = Change::Game(game.into());
                check_and_blame(&name, &yaml, root, &[change], None)?;
            }
        }
        Ok(())
    });
}

/// A change in one place would be one in others.
#[test]
fn one_with_aliases_is_not_titled() {
    let yaml = "metadata: &head { game: \"Demo\" }\nother: *head\n";
    assert_eq!(retitled(yaml, "Mist"), Err(EditError::Shortcuts));
    for yaml in ["pages: [", "just words", "metadata: Demo\n"] {
        assert!(retitled(yaml, "Mist").is_err(), "{yaml}");
    }
}

// --- The icon, and a button copied whole ---

fn icon(id: &str, face: Option<usize>, icon: Option<Picture>) -> Change {
    Change::Icon {
        id: id.into(),
        face,
        icon,
    }
}

fn named(name: &str) -> Option<Picture> {
    Some(Picture::Named(name.into()))
}

fn copy(from: &str, id: &str, place: Place, cell: Cell) -> Change {
    Change::Copy {
        from: from.into(),
        id: id.into(),
        place,
        cell,
    }
}

/// How many states `button` has that can be changed.
fn states_of(button: &Known) -> usize {
    let states = button
        .fields
        .get("show")
        .and_then(|show| show.get("states"));
    let states = states.and_then(Value::as_array).map(Vec::as_slice);
    let states = states.unwrap_or_default();
    match states.iter().all(Value::is_object) {
        true => states.len(),
        false => 0,
    }
}

#[test]
fn every_icon_change_on_every_template_reads_back() {
    let news = [
        named("lucide:swords"),
        named("game:lorc/crossed-swords"),
        Some(Picture::File("img/a fire #1.png".into())),
        None,
    ];
    let asked = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let buttons = known(root);
        for (end, yaml) in both_ends(&found.yaml) {
            let name = format!("{} ({end})", found.name());
            for round in 0..news.len() {
                let mut all = Vec::new();
                for (n, button) in buttons.iter().enumerate() {
                    let new = |more: usize| news[(n + more + round) % news.len()].clone();
                    all.push(icon(&button.id, None, new(0)));
                    all.extend(
                        (0..states_of(button)).map(|at| icon(&button.id, Some(at), new(at + 1))),
                    );
                }
                asked.fetch_add(all.len(), Ordering::SeqCst);
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked > 2_000, "only {asked} changes were asked");
}

#[test]
fn a_copy_has_everything_the_first_one_has() {
    let asked = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let places = places(root);
        // With comments of its own, that are not copied.
        for yaml in [found.yaml.clone(), commented(&found.yaml)] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{} ({end})", found.name());
                // At once, each to its own page and to the next one.
                let all: Vec<Change> = known(root)
                    .iter()
                    .enumerate()
                    .map(|(n, button)| {
                        let own = places.iter().position(|(place, _)| *place == button.place);
                        let to = &places[(own.unwrap() + n % 2) % places.len()].0;
                        let wide = Cell {
                            row_span: 2,
                            ..cell(21, 22)
                        };
                        let cell = if n % 3 == 0 { wide } else { cell(21, 22) };
                        copy(&button.id, &format!("copy_{n}"), to.clone(), cell)
                    })
                    .collect();
                asked.fetch_add(all.len(), Ordering::SeqCst);
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked > 1_000, "only {asked} copies were asked");
}

/// Icons written in each way there is, some with a comment beside.
const ICONS: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      # The map.
      - id: map
        position: { row: 0, col: 0 }
        icon:   'lucide:map'  # of paper
        label: "Map"
        sublabel: "Of the world"
        style: { color.button.background.rest: "#202020" }
        keys: "m"
      - { id: bag, position: { row: 0, col: 1 }, keys: "b", icon: "lucide:backpack", label: "Bag" }  # the bag
      - id: mute
        position: { row: 0, col: 2 }
        label: "Mute"
        keys: "f13"
        show:
          source: self.toggle
          states:
            - { value: on, icon: "lucide:mic-off", tone: danger }  # quiet
            - { value: off }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

#[test]
fn only_the_icon_changes_in_the_file() {
    for (_, yaml) in both_ends(ICONS) {
        for (change, from, to) in [
            (
                icon("map", None, named("lucide:swords")),
                "'lucide:map'",
                r#""lucide:swords""#,
            ),
            (
                icon("map", None, Some(Picture::File("img/a.png".into()))),
                "'lucide:map'",
                r#""img/a.png""#,
            ),
            (
                icon("bag", None, named("game:lorc/crossed-swords")),
                "lucide:backpack",
                "game:lorc/crossed-swords",
            ),
            (icon("bag", None, None), r#", icon: "lucide:backpack""#, ""),
            (
                icon("mute", Some(0), named("lucide:mic")),
                "lucide:mic-off",
                "lucide:mic",
            ),
        ] {
            let wanted = yaml.replace(from, to);
            assert_ne!(wanted, yaml);
            assert_eq!(changed(&yaml, &[change], None), wanted);
        }
        // Where there was none it is one more field, and every line of before is there as it was.
        for change in [
            icon("mute", None, named("lucide:mic")),
            icon("lock", None, named("lucide:lock")),
            icon("mute", Some(1), named("lucide:mic")),
        ] {
            let text = changed(&yaml, std::slice::from_ref(&change), None);
            let own = |line: &str| line.contains("id: lock") || line.contains("value: off");
            let now: BTreeSet<&str> = text.lines().collect();
            for line in yaml.lines().filter(|line| !own(line)) {
                assert!(
                    now.contains(line),
                    "{change:?}: `{line}` is lost
{text}"
                );
            }
        }
        // With its icon the line goes, and nothing else.
        let text = changed(&yaml, &[icon("map", None, None)], None);
        let icons = line_with(&yaml, "of paper");
        let left: Vec<&str> = yaml.lines().filter(|line| *line != icons).collect();
        assert_eq!(text.lines().collect::<Vec<_>>(), left);
    }
}

#[test]
fn the_first_can_be_taken_away_after_copying_it() {
    for (_, yaml) in both_ends(ICONS) {
        for id in ["map", "bag", "mute"] {
            let all = [
                copy(id, "button_1", page(None, "main"), cell(1, 0)),
                Change::Remove { id: id.into() },
            ];
            let text = changed(&yaml, &all, None);
            let (mut first, mut second) = (read(&yaml), read(&text));
            let mut was = button(&mut first, id).clone();
            was.insert("id".into(), json!("button_1"));
            was.insert("position".into(), json!({ "row": 1, "col": 0 }));
            assert_eq!(*button(&mut second, "button_1"), was, "{text}");
            assert_eq!(button_lines(&text, id), None, "{text}");
            // In one line, without the comments of inside.
            let line = line_with(&text, "button_1");
            assert!(!line.contains('#') || line.contains("#202020"), "{line}");
            assert!(line.ends_with('}'), "{line}");
            for part in ["position", "label", "keys"] {
                assert!(line.contains(part), "`{part}` is in another line: {text}");
            }
        }
    }
}

/// In the sidebar a span is refused, even of one cell.
#[test]
fn a_copy_in_the_sidebar_writes_no_span() {
    for (id, place, cells) in [
        ("lock", Place::Sidebar, cell(1, 0)),
        ("bag", page(None, "main"), cell(1, 0)),
    ] {
        let text = changed(ICONS, &[copy(id, "button_1", place, cells)], None);
        assert!(!text.contains("_span"), "{text}");
        assert_eq!(text.lines().count(), ICONS.lines().count() + 1, "{text}");
        assert_eq!(loads(&text), Ok(()), "{text}");
    }
    // One that covers more than a cell says so.
    let wide = Cell {
        col_span: 2,
        ..cell(1, 0)
    };
    let copied = copy("bag", "button_1", page(None, "main"), wide);
    let text = changed(ICONS, &[copied], None);
    let position = json!({ "row": 1, "col": 0, "col_span": 2 });
    assert_eq!(button(&mut read(&text), "button_1")["position"], position);
}

#[test]
fn what_is_changed_in_a_copy_leaves_the_first_one() {
    let all = [
        copy("mute", "button_1", page(None, "main"), cell(1, 0)),
        icon("button_1", Some(0), None),
        icon("button_1", None, named("lucide:mic")),
        tap("button_1", keys("h")),
    ];
    let text = changed(ICONS, &all, None);
    let mut doc = read(&text);
    let copied = button(&mut doc, "button_1").clone();
    assert_eq!(copied["icon"], json!("lucide:mic"));
    assert_eq!(copied["keys"], json!("h"));
    assert_eq!(
        copied["show"]["states"][0],
        json!({ "value": "on", "tone": "danger" })
    );
    let first = button(&mut read(ICONS), "mute").clone();
    assert_eq!(*button(&mut doc, "mute"), first);
}

#[test]
fn what_cannot_be_written_of_a_picture_or_a_copy_is_told() {
    let languages = EditLanguages::default();
    let why = |change: Change| edited(&Revision::new(ICONS), &[change], &languages).err();
    // One that is not a file yet.
    assert_eq!(
        why(icon("map", None, Some(Picture::New(7)))),
        Some(EditError::NotWhatWasAsked)
    );
    assert_eq!(
        why(copy("gone", "button_1", page(None, "main"), cell(1, 0))),
        Some(EditError::OriginalGone)
    );
    for change in [
        icon("gone", None, None),
        icon("mute", Some(2), named("lucide:mic")),
        icon("bag", Some(0), named("lucide:mic")),
    ] {
        assert_eq!(why(change), Some(EditError::NotWhatWasAsked));
    }
}

/// A new button can have a look before it is saved, but not a second text or a picture that is no file yet.
#[test]
fn a_new_button_is_written_with_its_look() {
    let mut new = new_button("button_1", page(None, "main"));
    new.look = Look {
        icon: named("lucide:swords"),
        image: Some(Picture::File("img/a.png".into())),
        hide_label: true,
        tone: Some("danger".into()),
        style: BTreeMap::from([("color.button.border".into(), "#80808080".into())]),
        sublabel: None,
    };
    let text = changed(ICONS, &[Change::Add(new.clone())], None);
    let written = button(&mut read(&text), "button_1").clone();
    for (field, value) in [
        ("icon", json!("lucide:swords")),
        ("image", json!("img/a.png")),
        ("hide_label", json!(true)),
        ("tone", json!("danger")),
        ("style", json!({ "color.button.border": "#80808080" })),
    ] {
        assert_eq!(written[field], value, "{field}: {text}");
    }
    let why = |look: Look| {
        let add = Change::Add(EditButton {
            look,
            ..new.clone()
        });
        edited(&Revision::new(ICONS), &[add], &EditLanguages::default()).err()
    };
    let sublabel = Some("Of the world".into());
    assert_eq!(
        why(Look {
            sublabel,
            ..Look::default()
        }),
        Some(EditError::OriginalGone)
    );
    for unsaved in [
        Look {
            icon: Some(Picture::New(7)),
            ..Look::default()
        },
        Look {
            image: Some(Picture::New(7)),
            ..Look::default()
        },
    ] {
        assert_eq!(why(unsaved), Some(EditError::NotWhatWasAsked));
    }
}

// --- The tone, the colours and the name that is not seen ---

fn hide(id: &str, hidden: bool) -> Change {
    Change::HideLabel {
        id: id.into(),
        hidden,
    }
}

fn tone(id: &str, face: Option<usize>, tone: Option<&str>) -> Change {
    Change::Tone {
        id: id.into(),
        face,
        tone: tone.map(str::to_string),
    }
}

fn colour(id: &str, face: Option<usize>, token: &str, colour: Option<&str>) -> Change {
    Change::Colour {
        id: id.into(),
        face,
        token: token.into(),
        colour: colour.map(str::to_string),
    }
}

const REST: &str = "color.button.background.rest";
const BORDER: &str = "color.button.border";

/// The tokens the look of `holder`, a button or a state, gives a colour to.
fn colours_of(holder: &Value) -> Vec<String> {
    let style = holder.get("style").and_then(Value::as_object);
    style
        .into_iter()
        .flat_map(|style| style.keys().cloned())
        .collect()
}

#[test]
fn every_look_change_on_every_template_reads_back() {
    let asked = AtomicUsize::new(0);
    let emptied = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let buttons = known(root);
        for (end, yaml) in both_ends(&found.yaml) {
            let name = format!("{} ({end})", found.name());
            // Everything put, everything taken away, and what there is changed for another.
            for round in 0..3 {
                let mut all = Vec::new();
                for button in &buttons {
                    let id = button.id.as_str();
                    all.push(hide(id, round != 1));
                    let whole = Value::Object(button.fields.clone());
                    let faces = (0..states_of(button)).map(Some);
                    for face in [None].into_iter().chain(faces) {
                        let holder = match face {
                            None => &whole,
                            Some(n) => &whole["show"]["states"][n],
                        };
                        let there = colours_of(holder);
                        let put = |token: &str, hex: &str| colour(id, face, token, Some(hex));
                        match round {
                            0 => {
                                all.push(image(id, face, file("images/fire.png")));
                                all.push(tone(id, face, Some("group-4")));
                                all.push(put(REST, "#102030"));
                                all.push(put(BORDER, "#10203040"));
                            }
                            1 => {
                                emptied.fetch_add(there.len().min(1), Ordering::SeqCst);
                                all.push(image(id, face, None));
                                all.push(tone(id, face, None));
                                all.extend(there.iter().map(|one| colour(id, face, one, None)));
                                // One that is not there is not taken away from anywhere.
                                all.push(colour(id, face, "color.button.shadow", None));
                            }
                            _ => {
                                all.push(image(id, face, named("lucide:swords")));
                                all.push(tone(id, face, Some("danger")));
                                all.extend(there.iter().map(|one| put(one, "#aabbcc")));
                            }
                        }
                    }
                }
                asked.fetch_add(all.len(), Ordering::SeqCst);
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
    let (asked, emptied) = (asked.into_inner(), emptied.into_inner());
    assert!(asked > 5_000, "only {asked} changes were asked");
    assert!(emptied > 20, "only {emptied} styles were emptied");
}

/// The quit button of a sidebar and one of a page with all a look can have, written over a file that
/// had none, and taken away.
#[test]
fn a_dressed_quit_loads() {
    let yaml = COLOURED.replace(
        "label: \"Lock\" }\n",
        "label: \"Lock\" }\n    - { id: quit, position: { row: 1, col: 0 }, action: \"app.quit\", label: \"Quit\" }  # the way out\n",
    );
    let yaml = yaml.replace(
        "      # The map.\n",
        "      - { id: bye, position: { row: 1, col: 0 }, action: \"app.quit\" }\n      # The map.\n",
    );
    assert_eq!(loads(&yaml), Ok(()));
    for (_, yaml) in both_ends(&yaml) {
        for id in ["quit", "bye"] {
            let all = [
                icon(id, None, named("lucide:power")),
                hide(id, true),
                tone(id, None, Some("danger")),
                colour(id, None, REST, Some("#102030")),
                colour(id, None, BORDER, Some("#10203040")),
            ];
            let text = changed(&yaml, &all, None);
            assert_eq!(loads(&text), Ok(()), "{text}");
            let written = button(&mut read(&text), id).clone();
            assert_eq!(written["icon"], "lucide:power");
            assert_eq!(written["hide_label"], true);
            assert_eq!(written["tone"], "danger");
            let style = json!({ REST: "#102030", BORDER: "#10203040" });
            assert_eq!(written["style"], style);
            // Only its line is another one.
            let others = |text: &str| -> Vec<String> {
                let its = format!("id: {id},");
                let lines = text.lines().filter(|line| !line.contains(&its));
                lines.map(str::to_string).collect()
            };
            assert_eq!(others(&text), others(&yaml));

            let bare = [
                icon(id, None, None),
                hide(id, false),
                tone(id, None, None),
                colour(id, None, REST, None),
                colour(id, None, BORDER, None),
            ];
            assert_eq!(changed(&text, &bare, None), yaml);
        }
    }
}

/// Colours in each way they are written: in a line, one below the other with a
/// comment, and in a state.
const COLOURED: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      # The map.
      - id: map
        position: { row: 0, col: 0 }
        label: "Map"
        hide_label: true
        tone: info   # as the sea
        style:
          color.button.background.rest: "#202020"
          color.button.border: '#80808080'
        icon: "lucide:map"
        keys: "m"
      - { id: bag, position: { row: 0, col: 1 }, keys: "b", label: "Bag", style: { color.button.border: "#ffffff" } }  # the bag
      - id: mute
        position: { row: 0, col: 2 }
        label: "Mute"
        keys: "f13"
        show:
          source: self.toggle
          states:
            - { value: on, tone: danger, style: { color.button.border: "#ff0000", color.button.background.rest: "#300000" } }  # quiet
            - { value: off }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

/// `yaml` with `to` in place of `from`, which is there once.
fn once(yaml: &str, from: &str, to: &str) -> String {
    assert_eq!(yaml.matches(from).count(), 1, "`{from}`");
    yaml.replace(from, to)
}

/// `yaml` without the lines that have any of `gone`.
fn without_lines(yaml: &str, gone: &[&str]) -> String {
    yaml.split_inclusive('\n')
        .filter(|line| !gone.iter().any(|what| line.contains(what)))
        .collect()
}

#[test]
fn only_what_is_changed_of_a_look_changes_in_the_file() {
    for (_, yaml) in both_ends(COLOURED) {
        for (change, from, to) in [
            (tone("map", None, Some("group-2")), "info", r#""group-2""#),
            (
                tone("mute", Some(0), Some("warning")),
                "danger",
                r#""warning""#,
            ),
            (
                colour("map", None, REST, Some("#123456")),
                "#202020",
                "#123456",
            ),
            (
                colour("mute", Some(0), REST, Some("#123456")),
                "#300000",
                "#123456",
            ),
        ] {
            let wanted = once(&yaml, from, to);
            assert_eq!(changed(&yaml, &[change], None), wanted);
        }
        // Each in its line, which goes with it.
        assert_eq!(
            changed(&yaml, &[hide("map", false)], None),
            without_lines(&yaml, &["hide_label"])
        );
        assert_eq!(
            changed(&yaml, &[tone("map", None, None)], None),
            without_lines(&yaml, &["tone: info"])
        );
        // What says so already is not written again, nor what is not there taken away.
        for nothing in [
            hide("map", true),
            hide("bag", false),
            tone("bag", None, None),
            tone("map", None, Some("info")),
            colour("map", None, REST, Some("#202020")),
            colour("map", None, "color.button.shadow", None),
            colour("lock", None, REST, None),
        ] {
            assert_eq!(
                changed(&yaml, std::slice::from_ref(&nothing), None),
                yaml,
                "{nothing:?}"
            );
        }
        // Where there is no such button or state, it is told.
        for nowhere in [
            hide("gone", true),
            tone("gone", None, None),
            tone("mute", Some(2), Some("info")),
            colour("bag", Some(0), REST, Some("#123456")),
        ] {
            let languages = EditLanguages::default();
            assert_eq!(
                edited(&Revision::new(&yaml), &[nowhere], &languages).err(),
                Some(EditError::NotWhatWasAsked)
            );
        }
    }
}

#[test]
fn the_last_colour_takes_the_style_away() {
    for (_, yaml) in both_ends(COLOURED) {
        // One of two leaves the other, and what holds them.
        let one = changed(&yaml, &[colour("map", None, BORDER, None)], None);
        assert_eq!(one, without_lines(&yaml, &["#80808080"]));
        let none = changed(&one, &[colour("map", None, REST, None)], None);
        assert_eq!(
            none,
            without_lines(&yaml, &["#80808080", "#202020", "        style:"])
        );
        // Both at once, in either order.
        for tokens in [[REST, BORDER], [BORDER, REST]] {
            let all = tokens.map(|token| colour("map", None, token, None));
            assert_eq!(changed(&yaml, &all, None), none);
            let all = tokens.map(|token| colour("mute", Some(0), token, None));
            let text = changed(&yaml, &all, None);
            assert_eq!(
                button(&mut read(&text), "mute")["show"]["states"][0],
                json!({ "value": "on", "tone": "danger" }),
                "{text}"
            );
        }
        // In a line, with the comma.
        assert_eq!(
            changed(&yaml, &[colour("bag", None, BORDER, None)], None),
            once(
                &yaml,
                r##", style: { color.button.border: "#ffffff" }"##,
                ""
            )
        );
        assert_eq!(loads(&none), Ok(()));
    }
}

#[test]
fn a_colour_keeps_its_opacity() {
    for (hex, there) in [
        ("#11223380", "#80808080"),
        ("#11223300", "#80808080"),
        ("#112233fe", "#80808080"),
        // Opaque, it is written with six figures.
        ("#112233", "#80808080"),
    ] {
        let text = changed(COLOURED, &[colour("map", None, BORDER, Some(hex))], None);
        let style = button(&mut read(&text), "map")["style"].clone();
        assert_eq!(style[BORDER], json!(hex), "{text}");
        assert_eq!(style[REST], json!("#202020"), "{text}");
        assert!(!text.contains(there), "{text}");
        let opened = opened_in(&text, "en");
        let map = opened.buttons.iter().find(|one| one.id == "map").unwrap();
        assert_eq!(map.look.style[BORDER], hex);
        assert_eq!(loads(&text), Ok(()), "{text}");
    }
    // Read and not touched, it is not lost either.
    let text = changed(
        COLOURED,
        &[colour("map", None, REST, Some("#112233"))],
        None,
    );
    assert!(text.contains("'#80808080'"), "{text}");
}

#[test]
fn the_colours_of_a_draft_are_read_as_those_of_a_file() {
    let style = |all: &[(&str, &str)]| {
        let all = all
            .iter()
            .map(|(token, hex)| (token.to_string(), hex.to_string()));
        style_of(&all.collect()).map(|style| {
            let all = style.iter();
            all.map(|(path, value)| (path.to_string(), value.to_string()))
                .collect::<BTreeMap<_, _>>()
        })
    };
    let read = |all: &[(&str, &str)]| style(all).unwrap();
    let text = "color.button.text.rest";
    assert_eq!(read(&[]), BTreeMap::new());
    assert_eq!(
        read(&[(BORDER, "#80808080")]),
        BTreeMap::from([(BORDER.to_string(), "#80808080".to_string())])
    );
    // The icon and the second text take the one of the text.
    let followed = read(&[(text, "#112233")]);
    for token in [
        text,
        "color.button.icon.rest",
        "color.button.secondary.text.rest",
    ] {
        assert_eq!(followed[token], "#112233", "{token}");
    }
    let own = read(&[(text, "#112233"), ("color.button.icon.rest", "#445566")]);
    assert_eq!(own["color.button.icon.rest"], "#445566");
    // What the loader refuses is refused.
    for (token, hex) in [
        (text, "#11223380"),
        ("color.button.icon.rest", "#112233fe"),
        (BORDER, "#12345"),
        (BORDER, "red"),
        ("color.panel.background", "#112233"),
        ("color.button.nothing", "#112233"),
    ] {
        assert!(style(&[(token, hex)]).is_err(), "{token}: {hex}");
    }
}

// --- An image of the user ---

fn image(id: &str, face: Option<usize>, image: Option<Picture>) -> Change {
    Change::Image {
        id: id.into(),
        face,
        image,
    }
}

fn file(path: &str) -> Option<Picture> {
    Some(Picture::File(path.into()))
}

#[test]
fn every_image_change_on_every_template_reads_back() {
    let news = [file("images/fire.png"), file("images/fire-2.webp"), None];
    let asked = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let buttons = known(root);
        for (end, yaml) in both_ends(&found.yaml) {
            let name = format!("{} ({end})", found.name());
            for round in 0..news.len() {
                let mut all = Vec::new();
                for (n, button) in buttons.iter().enumerate() {
                    let new = |more: usize| news[(n + more + round) % news.len()].clone();
                    all.push(image(&button.id, None, new(0)));
                    all.extend(
                        (0..states_of(button)).map(|at| image(&button.id, Some(at), new(at + 1))),
                    );
                }
                asked.fetch_add(all.len(), Ordering::SeqCst);
                check_and_blame(&name, &yaml, root, &all, None)?;
            }
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked > 1_500, "only {asked} changes were asked");
}

#[test]
fn only_the_image_changes_in_the_file() {
    let with_image = ICONS.replace("icon:   'lucide:map'", "image:   'img/map.png'");
    assert_ne!(with_image, ICONS);
    for (_, yaml) in both_ends(&with_image) {
        let new = image("map", None, file("images/fire.png"));
        let wanted = yaml.replace("'img/map.png'", r#""images/fire.png""#);
        assert_ne!(wanted, yaml);
        assert_eq!(changed(&yaml, &[new], None), wanted);
        // With it the line goes, and nothing else.
        let text = changed(&yaml, &[image("map", None, None)], None);
        let gone = line_with(&yaml, "of paper");
        let left: Vec<&str> = yaml.lines().filter(|line| *line != gone).collect();
        assert_eq!(text.lines().collect::<Vec<_>>(), left);
        // The icon there is stays beside it.
        let text = changed(&yaml, &[image("bag", None, file("images/a.png"))], None);
        let bag = button(&mut read(&text), "bag").clone();
        assert_eq!(bag["icon"], json!("lucide:backpack"));
        assert_eq!(bag["image"], json!("images/a.png"));
    }
}

#[test]
fn an_image_that_cannot_be_written_is_told() {
    let languages = EditLanguages::default();
    for change in [
        // One that is not a file yet.
        image("map", None, Some(Picture::New(7))),
        image("gone", None, None),
        image("mute", Some(2), file("images/a.png")),
    ] {
        let why = edited(&Revision::new(ICONS), &[change], &languages).err();
        assert_eq!(why, Some(EditError::NotWhatWasAsked));
    }
}

// --- Pages ---

/// Everything a page can have around it: comments over it, in it, beside it and
/// after its last button, blank lines, both kinds of quotes, and its name in one
/// language, beside its others or in entries of their own.
const PAGED: &str = r##"schema_version: "1"
# Made by hand.
metadata: { game: "Game", version: "1", author: "me" }   # the game
grid: { rows: 2, cols: 5 }
pages:
  # The one that opens.
  - id: main
    name: 'Main'   # as people say it
    components:
      - { id: map, position: { row: 0, col: 0 }, keys:   "m", label: 'Map' }  # as in the game
      - { id: to_more, position: { row: 0, col: 1 }, action: "app.go_to_page:more", label: "More" }

  # Rarely.
  - id: more  # the second
    # Small.
    grid: { rows: 1, cols: 2 }
    name: { en: "More", es: 'Más' }  # in two
    components:
      # It runs.
      - id: run
        position: { row: 0, col: 0 }  # top left
        hold: "w"
        label: { en: "Run", es: "Correr" }
      # Not used yet.
  - id: last
    name: "Last"
    languages:
      # Of the south.
      es: { name: "Última" }
      fr: { name: "Dernière" }
    components:
      - { id: jump, position: { row: 0, col: 0 }, keys: "space", label: "Jump" }
folders:
  # With the hammer.
  - id: tools
    name: "Tools"
    pages:
      - id: main
        components:
          - { id: hammer, position: { row: 0, col: 0 }, keys: "h", label: "Hammer" }  # the hammer
          - { id: out, position: { row: 0, col: 1 }, action: "app.back", label: "Out" }
      - { id: more, components: [{ id: home, position: { row: 0, col: 0 }, action: "app.home", label: "Home" }] }
  - id: bags
    pages:
      - id: main
        components:
          # The way out.
          - { id: back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: open_tools, position: { row: 0, col: 0 }, action: "app.open_folder:tools", label: "Tools" }  # to work
    - { id: open_bags, position: { row: 1, col: 0 }, action: "app.open_folder:bags", label: "Bags" }
"##;

/// A page without buttons at `place`, as the settings make it.
fn new_page(place: Place, name: Option<&str>, rows: u16, cols: u16) -> EditPage {
    EditPage {
        place,
        name: name.map(str::to_string),
        name_language: None,
        rows,
        cols,
        min_rows: 0,
        min_cols: 0,
        background: None,
    }
}

/// A button with a key, as the settings make a new one.
fn small_button(id: &str, place: Place, cell: Cell) -> EditButton {
    EditButton {
        cell,
        label: "Fishing".into(),
        tap: Some(keys("n")),
        ..new_button(id, place)
    }
}

fn remove_page(place: Place) -> Change {
    Change::RemovePage { place }
}

fn remove_folder(id: &str) -> Change {
    Change::RemoveFolder { id: id.into() }
}

fn order(folder: Option<&str>, pages: &[&str]) -> Change {
    Change::OrderPages {
        folder: folder.map(str::to_string),
        pages: owned(pages),
    }
}

fn page_name(place: Place, text: Option<&str>, language: Option<&str>) -> Change {
    Change::PageName {
        place,
        text: text.map(str::to_string),
        language: language.map(tag),
    }
}

/// `yaml` once the settings, in `language`, have done `edit` to it: opened,
/// changed and written, and read again as the draft it was.
fn after(yaml: &str, language: &str, edit: impl FnOnce(&mut EditTemplate)) -> String {
    let from = opened_in(yaml, language);
    let mut draft = from.clone();
    edit(&mut draft);
    let text = changed(yaml, &changes(&from, &draft), Some(language));
    let left = changes(&opened_in(&text, language), &draft);
    assert_eq!(left, [], "it is not the draft yet:\n{text}");
    text
}

/// `yaml` with `to` in place of the lines from the one with `first` to the one
/// before the next with `next`, both there once in all.
fn with_lines(yaml: &str, first: &str, next: &str, to: &str) -> String {
    for mark in [first, next] {
        assert_eq!(yaml.matches(mark).count(), 1, "`{mark}`");
    }
    let start = yaml.find(first).unwrap();
    let end = yaml.find(next).unwrap();
    assert!(start < end, "`{first}` goes before `{next}`");
    format!("{}{to}{}", &yaml[..start], &yaml[end..])
}

/// Checks that `text` is `wanted`, whole, showing where it is not.
fn is_whole(text: &str, wanted: &str, what: &str) {
    if let Some((n, (a, b))) = text
        .split('\n')
        .zip(wanted.split('\n'))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("{what}: line {} is {a:?} and not {b:?}\n{text}", n + 1);
    }
    assert_eq!(text, wanted, "{what}");
}

/// [`PAGED`] with each end of line, and what `wanted`, written with `\n`, is
/// with it.
fn paged_ends(wanted: &str) -> [(&'static str, String, String); 2] {
    let [(lf, a), (crlf, b)] = both_ends(PAGED);
    [
        (lf, a, wanted.to_string()),
        (crlf, b, wanted.replace('\n', "\r\n")),
    ]
}

#[test]
fn a_new_page_has_a_button_in_each_line() {
    // At the end of the root: before the folders, and after what there is.
    let place = page(None, "page_1");
    let mut wide = small_button("button_2", place.clone(), cell(0, 1));
    wide.cell.col_span = 2;
    let all = [
        Change::AddPage(new_page(place.clone(), None, 2, 5)),
        Change::Add(small_button("button_1", place.clone(), cell(0, 0))),
        Change::Add(wide),
    ];
    let new = r#"  - id: "page_1"
    grid: { rows: 2, cols: 5 }
    components:
      - { id: "button_1", position: { row: 0, col: 0 }, keys: "n", label: "Fishing" }
      - { id: "button_2", position: { row: 0, col: 1, col_span: 2 }, keys: "n", label: "Fishing" }
folders:
"#;
    for (end, yaml, wanted) in paged_ends(&once(PAGED, "folders:\n", new)) {
        is_whole(&changed(&yaml, &all, None), &wanted, end);
    }

    // In a folder, as far in as its pages, and with a name.
    let place = page(Some("bags"), "page_1");
    let all = [
        Change::AddPage(new_page(place.clone(), Some(HARD_TEXT), 1, 2)),
        Change::Add(small_button("button_1", place, cell(0, 0))),
    ];
    let new = format!(
        r#"      - id: "page_1"
        name: {}
        grid: {{ rows: 1, cols: 2 }}
        components:
          - {{ id: "button_1", position: {{ row: 0, col: 0 }}, keys: "n", label: "Fishing" }}
sidebar:
"#,
        json!(HARD_TEXT)
    );
    for (end, yaml, wanted) in paged_ends(&once(PAGED, "sidebar:\n", &new)) {
        is_whole(&changed(&yaml, &all, None), &wanted, end);
    }
}

/// One without buttons is never saved, but what is written of it is a page:
/// `components` says it has none.
#[test]
fn a_new_page_can_be_the_last_thing_of_the_file() {
    let bare = "schema_version: \"1\"\nsidebar: { default_side: right, components: [] }\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: \"m\", label: \"Map\" }";
    let place = page(None, "page_1");
    let all = [
        Change::AddPage(new_page(place.clone(), None, 1, 1)),
        Change::Add(small_button("button_1", place.clone(), cell(0, 0))),
    ];
    let new = "\n  - id: \"page_1\"\n    grid: { rows: 1, cols: 1 }\n    components:\n      - { id: \"button_1\", position: { row: 0, col: 0 }, keys: \"n\", label: \"Fishing\" }";
    for last in ["", "\n", "\n# The end.\n"] {
        for (end, yaml) in both_ends(&format!("{bare}{last}")) {
            let [_, (_, crlf)] = both_ends(&format!("{bare}{new}{last}"));
            let wanted = match end {
                "LF" => format!("{bare}{new}{last}"),
                _ => crlf,
            };
            let text = changed(&yaml, &all, None);
            is_whole(&text, &wanted, &format!("{end}, ending in {last:?}"));
            // And it goes away as it came.
            let gone = changed(&text, &[remove_page(place.clone())], None);
            let kept = gone.trim_end_matches(['\r', '\n']);
            assert_eq!(kept, yaml.trim_end_matches(['\r', '\n']), "{end}");
        }
    }
}

#[test]
fn a_page_smaller_than_the_grid_keeps_its_size() {
    // Those of the general one, less, more, and one side of each.
    for (rows, cols) in [(1, 2), (2, 5), (3, 6), (1, 6), (3, 2)] {
        for folder in [None, Some("bags")] {
            let place = page(folder, "page_1");
            let text = after(PAGED, "en", |draft| {
                draft.pages.push(new_page(place.clone(), None, rows, cols));
                draft
                    .buttons
                    .push(small_button("button_1", place.clone(), cell(0, 0)));
            });
            let read = opened_in(&text, "en");
            let new = read.pages.iter().find(|page| page.place == place).unwrap();
            assert_eq!((new.rows, new.cols), (rows, cols), "{place:?}");
            // The one of all stays, and so do the sizes of the others.
            for old in opened_in(PAGED, "en").pages {
                assert!(read.pages.contains(&old), "{old:?}");
            }
        }
    }
}

#[test]
fn a_page_that_goes_takes_its_lines_and_no_other() {
    // Between two others, with what is over it and after its last button.
    let wanted = with_lines(
        PAGED,
        "  - id: more  # the second\n",
        "      # Not used yet.\n",
        "    # Small.\n      # It runs.\n",
    );
    for (end, yaml, wanted) in paged_ends(&wanted) {
        let text = changed(&yaml, &[remove_page(page(None, "more"))], None);
        is_whole(&text, &wanted, end);
    }
    // The first one: the next is the one that opens.
    let wanted = with_lines(
        PAGED,
        "  - id: main\n    name: 'Main'",
        "\n  # Rarely.\n",
        "",
    );
    for (end, yaml, wanted) in paged_ends(&wanted) {
        let text = changed(&yaml, &[remove_page(page(None, "main"))], None);
        is_whole(&text, &wanted, end);
        assert_eq!(read(&text)["pages"][0]["id"], "more");
    }
    // One of a folder, called as one of the root, written in a line.
    let wanted = without_lines(PAGED, &["{ id: more, components:"]);
    for (end, yaml, wanted) in paged_ends(&wanted) {
        let text = changed(&yaml, &[remove_page(page(Some("tools"), "more"))], None);
        is_whole(&text, &wanted, end);
    }
}

#[test]
fn the_comments_of_a_page_that_goes_stay() {
    for (_, yaml) in both_ends(PAGED) {
        for place in opened_in(PAGED, "en").pages.into_iter().map(|p| p.place) {
            let name = format!("{place:?}");
            let text = changed(&yaml, &[remove_page(place)], None);
            assert_eq!(
                texts(&comments(&text), true),
                texts(&comments(PAGED), true),
                "{name}"
            );
        }
        // So do those of a folder.
        for id in ["tools", "bags"] {
            let text = changed(&yaml, &[remove_folder(id)], None);
            assert_eq!(
                texts(&comments(&text), true),
                texts(&comments(PAGED), true),
                "{id}"
            );
        }
    }
}

#[test]
fn the_last_folder_takes_the_field_with_it() {
    // With another one left, the field stays.
    let one_left = with_lines(
        PAGED,
        "  - id: bags\n",
        "sidebar:\n",
        "          # The way out.\n",
    );
    for (end, yaml, wanted) in paged_ends(&one_left) {
        is_whole(
            &changed(&yaml, &[remove_folder("bags")], None),
            &wanted,
            end,
        );
    }
    let none_left = with_lines(
        PAGED,
        "folders:\n",
        "sidebar:\n",
        "  # With the hammer.\n          # The way out.\n",
    );
    for (end, yaml, wanted) in paged_ends(&none_left) {
        for all in [["tools", "bags"], ["bags", "tools"]] {
            let gone = all.map(remove_folder);
            let text = changed(&yaml, &gone, None);
            let root = read(&text);
            assert_eq!(root.get("folders"), None, "{end}: it cannot be empty");
            // Whatever the order, the comments of both are there.
            assert_eq!(
                sorted(text.lines().map(str::to_string).collect()),
                sorted(wanted.lines().map(str::to_string).collect()),
                "{end}"
            );
        }
    }
}

/// The page `place` as `yaml` has it, by who reads in `language`.
fn page_read(yaml: &str, language: &str, place: &Place) -> EditPage {
    let mut pages = opened_in(yaml, language).pages.into_iter();
    pages.find(|page| page.place == *place).unwrap()
}

#[test]
fn a_page_says_the_language_of_its_name() {
    for (id, language, name, of) in [
        ("main", "en", Some("Main"), None),
        ("main", "es", Some("Main"), None),
        ("more", "en", Some("More"), Some("en")),
        ("more", "es", Some("Más"), Some("es")),
        // There is none in French: it is the English one that is shown.
        ("more", "fr", Some("More"), Some("en")),
        ("last", "en", Some("Last"), Some("en")),
        ("last", "es", Some("Última"), Some("es")),
        ("last", "de", Some("Last"), Some("en")),
    ] {
        let page = page_read(PAGED, language, &page(None, id));
        assert_eq!(
            (page.name.as_deref(), page.name_language),
            (name, of.map(tag)),
            "{id} in {language}"
        );
    }
    let unnamed = page_read(PAGED, "es", &page(Some("bags"), "main"));
    assert_eq!((unnamed.name, unnamed.name_language), (None, None));
}

#[test]
fn a_page_is_named_where_its_name_is() {
    for (id, language, from, to) in [
        ("main", "es", "name: 'Main'  ", "name: \"New\"  "),
        ("more", "es", "'Más'", "\"New\""),
        ("more", "en", "en: \"More\"", "en: \"New\""),
        ("more", "fr", "en: \"More\"", "en: \"New\""),
        ("last", "es", "\"Última\"", "\"New\""),
        ("last", "en", "name: \"Last\"", "name: \"New\""),
        ("last", "de", "name: \"Last\"", "name: \"New\""),
    ] {
        for (end, yaml, wanted) in paged_ends(&once(PAGED, from, to)) {
            let text = after(&yaml, language, |draft| {
                let named = draft.pages.iter_mut().find(|p| p.place == page(None, id));
                named.unwrap().name = Some("New".into());
            });
            is_whole(&text, &wanted, &format!("{id} in {language}, {end}"));
        }
    }
    // One without a name gets one that is the same in all.
    for place in [page(Some("bags"), "main"), page(Some("tools"), "more")] {
        for (end, yaml) in both_ends(PAGED) {
            let text = after(&yaml, "es", |draft| {
                let named = draft.pages.iter_mut().find(|p| p.place == place);
                named.unwrap().name = Some("New".into());
            });
            let mut expected = read(PAGED);
            let deck = deck_of(&mut expected, folder_of(&place));
            let named = deck.iter_mut().find(|page| page["id"] == page_id(&place));
            named.unwrap()["name"] = json!("New");
            assert_eq!(read(&text), expected, "{place:?}, {end}");
            let lines = |text: &str| text.lines().count();
            assert!(lines(&text) <= lines(PAGED) + 1, "{text}");
        }
    }
}

#[test]
fn a_name_taken_away_goes_in_every_language() {
    let unnamed = |yaml: &str, language: &str, id: &str| {
        after(yaml, language, |draft| {
            let named = draft.pages.iter_mut().find(|p| p.place == page(None, id));
            named.unwrap().name = None;
        })
    };
    let last = with_lines(
        PAGED,
        "    name: \"Last\"\n",
        "    components:\n      - { id: jump,",
        "      # Of the south.\n",
    );
    for (id, wanted) in [
        ("main", without_lines(PAGED, &["name: 'Main'"])),
        ("more", without_lines(PAGED, &["en: \"More\""])),
        ("last", last),
    ] {
        for language in ["en", "es", "fr", "de"] {
            for (end, yaml, wanted) in paged_ends(&wanted) {
                let text = unnamed(&yaml, language, id);
                is_whole(&text, &wanted, &format!("{id} in {language}, {end}"));
                // For nobody is there one left.
                for other in ["en", "es", "fr", "ja"] {
                    let page = page_read(&text, other, &page(None, id));
                    assert_eq!((page.name, page.name_language), (None, None), "{other}");
                }
            }
        }
    }
    // Only in some languages, and with nothing of its own.
    let yaml = once(PAGED, "    name: \"Last\"\n", "");
    let text = unnamed(&yaml, "es", "last");
    assert_eq!(read(&text)["pages"][2].get("languages"), None);
}

/// The lines of the page `id` of the root of [`PAGED`], from its dash to its last button.
fn lines_of_page(id: &str) -> Vec<&'static str> {
    let lines: Vec<&str> = PAGED.lines().collect();
    let dash = format!("  - id: {id}");
    let is_first = |line: &&str| line.split("  #").next().unwrap().trim_end() == dash;
    let start = lines.iter().position(is_first).unwrap();
    let is_next = |line: &&str| indent_of(line) <= 2 && !line.trim().is_empty();
    let next = lines[start + 1..].iter().position(is_next).unwrap();
    let mut mine = &lines[start..start + 1 + next];
    while says_nothing(mine.last().unwrap()) {
        mine = &mine[..mine.len() - 1];
    }
    mine.to_vec()
}

/// Every order there is of three: each page goes whole, with its comments in it.
#[test]
fn the_pages_go_in_their_order_and_whole() {
    let all = ["main", "more", "last"];
    for wanted in [
        ["main", "last", "more"],
        ["more", "main", "last"],
        ["more", "last", "main"],
        ["last", "main", "more"],
        ["last", "more", "main"],
    ] {
        for (end, yaml) in both_ends(PAGED) {
            let text = changed(&yaml, &[order(None, &wanted)], None);
            let mut expected = read(PAGED);
            deck_of(&mut expected, None).sort_by_key(|page| {
                let id = page["id"].as_str().unwrap();
                wanted.iter().position(|one| *one == id)
            });
            assert_eq!(read(&text), expected, "{wanted:?}, {end}");
            let lines: Vec<&str> = text.lines().collect();
            for id in all {
                let mine = lines_of_page(id);
                assert!(mine.len() > 3, "{mine:?}");
                assert!(
                    lines.windows(mine.len()).any(|some| some == mine),
                    "{wanted:?}, {end}: `{id}` is not as it was:\n{text}"
                );
            }
            assert_eq!(
                sorted(lines.iter().map(|line| line.to_string()).collect()),
                sorted(PAGED.lines().map(str::to_string).collect()),
                "{wanted:?}, {end}: not a line more or less"
            );
            assert_eq!(text.contains("\r\n"), end == "CRLF");
            assert_eq!(text.matches('\n').count(), yaml.matches('\n').count());
        }
    }
    // One written in a line with one in several.
    let text = changed(PAGED, &[order(Some("tools"), &["more", "main"])], None);
    let mut expected = read(PAGED);
    deck_of(&mut expected, Some("tools")).reverse();
    assert_eq!(read(&text), expected);
    assert_eq!(text.matches("# the hammer").count(), 1);
}

/// Everything a page can be asked, one by one, for the pages of `root` that are
/// alone with their id in their deck.
fn page_changes(root: &Value) -> Vec<(&'static str, Change)> {
    let mut all = Vec::new();
    let decks = |root: &Value| -> Vec<Option<String>> {
        let folders = root["folders"].as_array().cloned().unwrap_or_default();
        let ids = folders.iter().map(|folder| folder["id"].as_str());
        let ids: Vec<&str> = ids.flatten().collect();
        let alone = |id: &&str| ids.iter().filter(|one| *one == id).count() == 1;
        let ids = ids.iter().copied().filter(alone);
        std::iter::once(None)
            .chain(ids.map(|id| Some(id.to_string())))
            .collect()
    };
    for folder in decks(root) {
        let deck = match &folder {
            None => &root["pages"],
            Some(id) => {
                let mut folders = root["folders"].as_array().unwrap().iter();
                &folders.find(|folder| folder["id"] == *id).unwrap()["pages"]
            }
        };
        let Some(deck) = deck.as_array() else {
            continue;
        };
        let ids: Vec<&str> = deck.iter().filter_map(|page| page["id"].as_str()).collect();
        let distinct: BTreeSet<&&str> = ids.iter().collect();
        let folder = folder.as_deref();
        if ids.is_empty() || distinct.len() != deck.len() {
            continue;
        }
        for name in [None, Some(HARD_TEXT)] {
            let new = new_page(page(folder, "page_new"), name, 3, 4);
            all.push(("add", Change::AddPage(new)));
        }
        for (n, id) in ids.iter().enumerate() {
            let place = page(folder, id);
            let is_map = deck[n].is_object();
            if !is_map {
                continue;
            }
            all.push(("no name", page_name(place.clone(), None, None)));
            let by_language = match deck[n].get("name") {
                Some(Value::Object(names)) => names.keys().next().map(String::as_str),
                _ => None,
            };
            if deck[n]
                .get("name")
                .is_none_or(|name| name.is_string() || by_language.is_some())
            {
                all.push((
                    "name",
                    page_name(place.clone(), Some(HARD_TEXT), by_language),
                ));
            }
            if ids.len() > 1 {
                all.push(("remove", remove_page(place)));
                // It to the end, and one up.
                let mut last = ids.clone();
                let one = last.remove(n);
                last.push(one);
                all.push(("order", order(folder, &last)));
                if n > 0 {
                    let mut up = ids.clone();
                    up.swap(n - 1, n);
                    all.push(("order", order(folder, &up)));
                }
            }
        }
        if let Some(id) = folder {
            all.push(("folder", remove_folder(id)));
        }
    }
    all
}

/// What `kind` of change may do to the lines, `yaml` being written in lines: a page
/// more is some lines more, all together; one less, some less, but for the
/// comments; and an order, the same lines.
fn check_lines(kind: &str, yaml: &str, text: &str) -> Result<(), String> {
    let was: Vec<&str> = yaml.lines().collect();
    let is: Vec<&str> = text.lines().collect();
    let least = was.len().min(is.len());
    let start = was.iter().zip(&is).take_while(|(a, b)| a == b).count();
    let end = was
        .iter()
        .rev()
        .zip(is.iter().rev())
        .take(least - start)
        .take_while(|(a, b)| a == b)
        .count();
    let gone = &was[start..was.len() - end];
    let new = &is[start..is.len() - end];
    let whole = |lines: &[&str]| -> Vec<String> {
        let comments = lines.iter().filter(|line| line.trim().starts_with('#'));
        comments.map(|line| line.trim().to_string()).collect()
    };
    let fine = match kind {
        "add" => gone.is_empty() && !new.is_empty(),
        "remove" | "folder" => {
            new.iter().all(|line| line.trim().starts_with('#')) && whole(gone) == whole(new)
        }
        "order" => {
            let sort = |lines: &[&str]| sorted(lines.iter().map(|line| line.to_string()).collect());
            sort(gone) == sort(new)
        }
        _ => {
            new.iter()
                .filter(|line| !line.trim().starts_with('#'))
                .count()
                <= 1
        }
    };
    match fine {
        true => Ok(()),
        false => Err(format!(
            "these lines:\n{}\nare now:\n{}",
            gone.join("\n"),
            new.join("\n")
        )),
    }
}

/// The plan for the pages was made on what this looks at: each change of a page
/// alone, on every template there is that can be edited, commented or not.
#[test]
fn every_change_of_pages_reads_back() {
    let done = Mutex::new(BTreeMap::<&str, usize>::new());
    on_every(&readable(), |(found, root)| {
        if TemplateText::parse(&found.yaml).is_err() {
            return Ok(());
        }
        // Between brackets a page has no lines of its own.
        let in_lines = !found.yaml.contains("pages: [") && !found.yaml.contains("folders: [");
        for (kind, change) in page_changes(root) {
            for (how, yaml) in [
                ("", found.yaml.clone()),
                (" commented", commented(&found.yaml)),
            ] {
                for (end, yaml) in both_ends(&yaml) {
                    let name = format!("{}{how} ({end}), {change:?}", found.name());
                    let one = std::slice::from_ref(&change);
                    let languages = EditLanguages::default();
                    let text = edited(&Revision::new(&yaml), one, &languages)
                        .map_err(|error| format!("{name}: {error:?}"))?;
                    let read = strict_yaml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
                    let mut expected = root.clone();
                    expect(&mut expected, &change, None);
                    if let Some(why) = difference("", &expected, &read) {
                        return Err(format!("{name}: {why}"));
                    }
                    let whole = |text: &str| sorted(texts(&comments(text), true));
                    if whole(&yaml) != whole(&text) {
                        return Err(format!("{name}: a comment is lost or new\n{text}"));
                    }
                    let bare = text.replace("\r\n", "");
                    if bare.contains('\r') || (end == "CRLF" && bare.contains('\n')) {
                        return Err(format!("{name}: the ends of line are mixed"));
                    }
                    if in_lines {
                        check_lines(kind, &yaml, &text).map_err(|why| format!("{name}: {why}"))?;
                    }
                    *done.lock().unwrap().entry(kind).or_default() += 1;
                }
            }
        }
        Ok(())
    });
    let done = done.into_inner().unwrap();
    for (kind, least) in [
        ("add", 1500),
        ("name", 800),
        ("no name", 800),
        ("remove", 140),
        ("order", 240),
        ("folder", 100),
    ] {
        let times = done.get(kind).copied().unwrap_or_default();
        assert!(times >= least, "{kind}: only {times} of {done:?}");
    }
}

/// A page is made, filled, named and put first, others go and are named, and a
/// folder goes with one, all in one save: over [`PAGED`], whole.
#[test]
fn several_at_once_read_back() {
    let new = page(None, "page_1");
    let wanted = with_lines(
        &with_lines(
            PAGED,
            "  - id: main\n    name: 'Main'",
            "\n  # Rarely.\n",
            r#"  - id: "page_1"
    name: "Fishing"
    grid: { rows: 1, cols: 3 }
    components:
      - { id: map, position: { row: 0, col: 1 }, keys:   "m", label: 'Map' }  # as in the game
      - { id: "button_1", position: { row: 0, col: 0 }, keys: "n", label: "Fishing" }
"#,
        ),
        "  - id: bags\n",
        "sidebar:\n",
        "          # The way out.\n",
    );
    let wanted = once(&wanted, "'Más'", "\"Otra\"");
    let wanted = without_lines(&wanted, &["id: open_bags"]);
    for (end, yaml, wanted) in paged_ends(&wanted) {
        let text = after(&yaml, "es", |draft| {
            let mut made = new_page(new.clone(), Some("Fishing"), 1, 3);
            made.name_language = None;
            draft.pages.insert(0, made);
            let new_one = small_button("button_1", new.clone(), cell(0, 0));
            let map = draft.buttons.iter_mut().find(|b| b.id == "map").unwrap();
            (map.place, map.cell.col) = (new.clone(), 1);
            draft.buttons.push(new_one);
            draft
                .pages
                .retain(|p| p.place != page(None, "main") && folder_of(&p.place) != Some("bags"));
            draft.folders.retain(|folder| folder.id != "bags");
            draft
                .buttons
                .retain(|b| !["to_more", "back", "open_bags"].contains(&b.id.as_str()));
            let more = draft
                .pages
                .iter_mut()
                .find(|p| p.place == page(None, "more"));
            more.unwrap().name = Some("Otra".into());
        });
        // Where the comments of what went are is not looked at here: they are all there.
        let bare = |text: &str| -> String {
            let lines = text.lines().filter(|line| !says_nothing(line));
            lines.map(|line| format!("{line}\n")).collect()
        };
        let in_order =
            |text: &str| -> Vec<Value> { read(text)["pages"].as_array().unwrap().clone() };
        assert_eq!(in_order(&text), in_order(&wanted), "{end}");
        assert_eq!(read(&text), read(&wanted), "{end}");
        assert_eq!(
            sorted(bare(&text).lines().map(str::to_string).collect()),
            sorted(bare(&wanted).lines().map(str::to_string).collect()),
            "{end}: a line that nobody touched changed\n{text}"
        );
        assert_eq!(
            sorted(texts(&comments(&text), true)),
            sorted(texts(&comments(PAGED), true)),
            "{end}"
        );
    }
}

/// The same in a file between brackets, where a page is part of a line.
#[test]
fn the_pages_between_brackets_change_too() {
    let yaml = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages: [{ id: main, components: [{ id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }] }, { id: more, name: "More", components: [{ id: run, position: { row: 0, col: 0 }, keys: "r", label: "Run" }] }]
folders: [
  { id: bags, pages: [{ id: main, components: [{ id: back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }] }] },  # to look in
]
sidebar: { default_side: right, components: [{ id: open, position: { row: 0, col: 0 }, action: "app.open_folder:bags", label: "Bags" }] }
"##;
    let root = read(yaml);
    let new = page(None, "page_1");
    let filled = vec![
        Change::AddPage(new_page(new.clone(), Some("Fishing"), 1, 1)),
        Change::Add(small_button("button_1", new.clone(), cell(0, 0))),
        remove_page(page(None, "main")),
        order(None, &["page_1", "more"]),
    ];
    let mut all: Vec<Vec<Change>> = page_changes(&root)
        .into_iter()
        .map(|(_, change)| vec![change])
        .collect();
    assert!(all.len() > 10, "{}", all.len());
    all.push(filled);
    for (end, yaml) in both_ends(yaml) {
        for changes in &all {
            let text = changed(&yaml, changes, None);
            let mut expected = root.clone();
            for change in changes {
                expect(&mut expected, change, None);
            }
            let why = difference("", &plain(expected), &plain(read(&text)));
            assert_eq!(why, None, "{end}: {changes:?}\n{text}");
        }
    }
}

/// What is not there cannot go, be named or be put in order, and nothing is written.
#[test]
fn a_change_of_a_page_that_is_not_there_is_told() {
    for change in [
        remove_page(page(None, "nowhere")),
        remove_page(page(Some("nowhere"), "main")),
        remove_page(Place::Sidebar),
        remove_folder("nowhere"),
        page_name(page(None, "nowhere"), Some("New"), None),
        Change::AddPage(new_page(page(Some("nowhere"), "page_1"), None, 1, 1)),
        order(Some("nowhere"), &["main"]),
        order(None, &["main", "nowhere", "more", "last"]),
        // One that is not said would have no place.
        order(None, &["last", "main"]),
    ] {
        let languages = EditLanguages::default();
        assert_eq!(
            edited(
                &Revision::new(PAGED),
                std::slice::from_ref(&change),
                &languages
            ),
            Err(EditError::NotWhatWasAsked),
            "{change:?}"
        );
    }
}

/// The other names of a page that comes from another text are not in the draft: they would be lost in silence.
#[test]
fn a_new_page_with_a_name_in_several_languages_is_told() {
    let mut new = new_page(page(None, "page_1"), Some("Pesca"), 1, 1);
    let write = |page: &EditPage| {
        let add = [Change::AddPage(page.clone())];
        edited(&Revision::new(PAGED), &add, &EditLanguages::default())
    };
    assert!(write(&new).is_ok());
    new.name_language = Some(tag("es"));
    assert_eq!(write(&new), Err(EditError::OriginalGone));
}

// --- Folders ---

/// A folder of each kind: its name in one language, in two and in entries of
/// their own, and none; and each thing it can do after a key, said and not.
const FOLDERED: &str = r##"schema_version: "1"
# Made by hand.
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys:   "m", label: 'Map' }  # as in the game
      - { id: to_raid, position: { row: 0, col: 1 }, action: "app.open_folder:raid", label: "Raid" }
folders:
  # With the hammer.
  - id: tools  # the first
    name: 'Tools'   # as people say it
    # To build again.
    after_press:   home  # back to work
    pages:
      - id: main
        components:
          - { id: out, position: { row: 0, col: 0 }, action: "app.back", label: 'Out' }  # the way out
          - { id: to_last, position: { row: 0, col: 1 }, action: "app.open_folder:last", label: "Last" }

  # Of the south.
  - id: raid
    after_press: 'stay'
    name: { en: "Raid", es: 'Banda' }  # in two
    pages:
      - id: main
        components:
          - { id: raid_out, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
  - id: bags
    pages:
      - id: main
        components:
          # The way out.
          - { id: back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
  - id: last
    after_press: close   # as if it said nothing
    name: "Last"
    languages:
      # Of the north.
      es: { name: "Última" }
    pages: [{ id: main, components: [{ id: home, position: { row: 0, col: 0 }, action: "app.home", label: "Home" }] }]
sidebar:
  default_side: right
  components:
    - { id: open_tools, position: { row: 0, col: 0 }, action: "app.open_folder:tools", label: "Tools" }  # to work
    - { id: open_bags, position: { row: 1, col: 0 }, action: "app.open_folder:bags", label: "Bags" }
"##;

const EVERY_AFTER: [AfterPress; 3] = [AfterPress::Close, AfterPress::Home, AfterPress::Stay];

/// A folder without pages, as the settings make it.
fn new_folder(id: &str, name: Option<&str>, after_press: AfterPress) -> EditFolder {
    EditFolder {
        id: id.into(),
        name: name.map(str::to_string),
        name_language: None,
        after_press,
        parent: None,
    }
}

fn folder_name(id: &str, text: &str, language: Option<&str>) -> Change {
    Change::FolderName {
        id: id.into(),
        text: text.into(),
        language: language.map(tag),
    }
}

fn after_press(id: &str, after: AfterPress) -> Change {
    Change::FolderAfterPress {
        id: id.into(),
        after,
    }
}

/// A button that does `action`, called so.
fn leading(id: &str, place: Place, at: Cell, label: &str, action: &str) -> EditButton {
    EditButton {
        label: label.into(),
        tap: Some(EditAction::App(action.into())),
        ..small_button(id, place, at)
    }
}

/// `yaml` with each end of line, and `wanted` with the same one.
fn ends_of(yaml: &str, wanted: &str) -> [(&'static str, String, String); 2] {
    let [(lf, a), (crlf, b)] = both_ends(yaml);
    let [(_, c), (_, d)] = both_ends(wanted);
    [(lf, a, c), (crlf, b, d)]
}

/// What the settings send for a new folder: it, its page, its way out and what
/// opens it from `from`.
fn whole_folder(name: &str, after: AfterPress, from: Place, at: Cell) -> Vec<Change> {
    let inside = page(Some("folder_1"), "page_1");
    let back = leading("button_1", inside.clone(), cell(0, 0), "Back", "app.back");
    let open = leading("button_2", from, at, name, "app.open_folder:folder_1");
    vec![
        Change::AddFolder(new_folder("folder_1", Some(name), after)),
        Change::AddPage(new_page(inside, None, 2, 3)),
        Change::Add(back),
        Change::Add(open),
    ]
}

/// After the others, with a field in each line, and nothing said of what is as
/// it would be without it.
#[test]
fn a_new_folder_closes_after_a_key_and_does_not_write_it() {
    for (after, line) in [
        (AfterPress::Close, ""),
        (AfterPress::Home, "    after_press: \"home\"\n"),
        (AfterPress::Stay, "    after_press: \"stay\"\n"),
    ] {
        let new = format!(
            r#"  - id: "folder_1"
    name: "Fishing"
{line}    pages:
      - id: "page_1"
        grid: {{ rows: 2, cols: 3 }}
        components:
          - {{ id: "button_1", position: {{ row: 0, col: 0 }}, action: "app.back", label: "Back" }}
sidebar:
"#
        );
        let opens = r#"      - { id: "button_2", position: { row: 1, col: 0 }, action: "app.open_folder:folder_1", label: "Fishing" }
folders:
"#;
        let wanted = once(&once(FOLDERED, "sidebar:\n", &new), "folders:\n", opens);
        let all = whole_folder("Fishing", after, page(None, "main"), cell(1, 0));
        for (end, yaml, wanted) in ends_of(FOLDERED, &wanted) {
            let text = changed(&yaml, &all, None);
            is_whole(&text, &wanted, &format!("{after:?}, {end}"));
            let read = opened_in(&text, "en");
            let made = read.folders.last().unwrap();
            assert_eq!((made.id.as_str(), made.after_press), ("folder_1", after));
        }
    }
}

/// The settings make it with a draft, inside another folder too, and what is
/// written says the draft.
#[test]
fn a_folder_inside_a_folder_reads_back() {
    for (from, parent) in [
        (page(None, "main"), None),
        (page(Some("bags"), "main"), Some("bags")),
        (page(Some("last"), "main"), Some("last")),
        (Place::Sidebar, None),
    ] {
        for (end, yaml) in both_ends(FOLDERED) {
            let text = after(&yaml, "en", |draft| {
                let inside = page(Some("folder_1"), "page_1");
                let mut new = new_folder("folder_1", Some("Fishing"), AfterPress::Stay);
                new.parent = parent.map(str::to_string);
                draft.folders.push(new);
                draft.pages.push(new_page(inside.clone(), None, 1, 2));
                let opens = "app.open_folder:folder_1";
                let at = match from {
                    Place::Sidebar => cell(2, 0),
                    _ => cell(1, 0),
                };
                // The button is in a row more.
                let its = draft.pages.iter_mut().filter(|page| page.place == from);
                its.for_each(|page| page.rows = 2);
                draft
                    .buttons
                    .push(leading("button_1", inside, cell(0, 0), "Back", "app.back"));
                draft
                    .buttons
                    .push(leading("button_2", from.clone(), at, "Fishing", opens));
            });
            let read = opened_in(&text, "en");
            let was = opened_in(FOLDERED, "en");
            assert_eq!(read.folders[..was.folders.len()], was.folders, "{end}");
            let made = read.folders.last().unwrap();
            assert_eq!(made.parent.as_deref(), parent, "from {from:?}, {end}");
            // What there was is all there, in its order.
            let mut lines = text.lines();
            for line in FOLDERED.lines().filter(|line| !line.contains("pages: [{")) {
                assert!(
                    lines.any(|one| one == line),
                    "{from:?}, {end}: {line}\n{text}"
                );
            }
        }
    }
}

/// The field is made with the first folder, wherever the file ends, and goes
/// with it.
#[test]
fn a_template_without_folders_gets_them() {
    let bare = "schema_version: \"1\"\npages:\n  - id: main\n    components:\n      - { id: map, position: { row: 0, col: 0 }, keys: 'm', label: \"Map\" }  # as in the game\nsidebar: { default_side: right, components: [] }";
    let opens = "      - { id: \"button_2\", position: { row: 0, col: 1 }, action: \"app.open_folder:folder_1\", label: \"Fishing\" }\nsidebar:";
    let folders = "\nfolders:\n  - id: \"folder_1\"\n    name: \"Fishing\"\n    pages:\n      - id: \"page_1\"\n        grid: { rows: 2, cols: 3 }\n        components:\n          - { id: \"button_1\", position: { row: 0, col: 0 }, action: \"app.back\", label: \"Back\" }";
    let place = page(None, "main");
    let all = whole_folder("Fishing", AfterPress::Close, place, cell(0, 1));
    for last in ["", "\n", "\n# The end.\n", "\n\n"] {
        let was = format!("{bare}{last}");
        for (end, yaml) in both_ends(&was) {
            let name = format!("{end}, ending in {last:?}");
            let text = changed(&yaml, &all, None);
            // Where the comment at the end is, over it or under it, says nothing of a folder.
            let lines = |text: &str| -> Vec<String> {
                let lines = text.lines().filter(|line| !line.is_empty());
                sorted(lines.map(str::to_string).collect())
            };
            let wanted = format!("{}{folders}{last}", once(bare, "sidebar:", opens));
            assert_eq!(lines(&text), lines(&wanted), "{name}\n{text}");
            assert!(!text.replace("\r\n", "").contains('\r'), "{name}");
            assert_eq!(text.contains("\r\n"), end == "CRLF", "{name}");
            let bare_ends = text.replace("\r\n", "").contains('\n');
            assert_eq!(bare_ends, end == "LF", "{name}: the ends are mixed");
            // And it goes away as it came.
            let gone = [
                Change::Remove {
                    id: "button_2".into(),
                },
                remove_folder("folder_1"),
            ];
            let back = changed(&text, &gone, None);
            let bare = |text: &str| text.trim_end_matches(['\r', '\n']).to_string();
            assert_eq!(bare(&back), bare(&yaml), "{name}");
        }
    }
}

/// Before it is said which one, each goes where its name is, and nothing else moves.
#[test]
fn a_folder_is_named_where_its_name_is() {
    for (id, language, from, to) in [
        ("tools", "en", "name: 'Tools'  ", "name: \"New\"  "),
        ("tools", "es", "name: 'Tools'  ", "name: \"New\"  "),
        ("raid", "es", "'Banda'", "\"New\""),
        ("raid", "en", "en: \"Raid\"", "en: \"New\""),
        ("raid", "fr", "en: \"Raid\"", "en: \"New\""),
        ("last", "es", "\"Última\"", "\"New\""),
        ("last", "en", "name: \"Last\"", "name: \"New\""),
        ("last", "de", "name: \"Last\"", "name: \"New\""),
    ] {
        for (end, yaml, wanted) in ends_of(FOLDERED, &once(FOLDERED, from, to)) {
            let text = after(&yaml, language, |draft| {
                let named = draft.folders.iter_mut().find(|folder| folder.id == id);
                named.unwrap().name = Some("New".into());
            });
            is_whole(&text, &wanted, &format!("{id} in {language}, {end}"));
        }
    }
    // One without a name gets one that is the same in all.
    for (end, yaml) in both_ends(FOLDERED) {
        let text = after(&yaml, "es", |draft| {
            let named = draft.folders.iter_mut().find(|folder| folder.id == "bags");
            named.unwrap().name = Some(HARD_TEXT.into());
        });
        let mut expected = read(FOLDERED);
        folder_in(&mut expected, "bags").insert("name".into(), json!(HARD_TEXT));
        assert_eq!(read(&text), expected, "{end}");
        let new: Vec<&str> = {
            let was: Vec<&str> = FOLDERED.lines().collect();
            text.lines().filter(|line| !was.contains(line)).collect()
        };
        assert_eq!(new.len(), 1, "{end}: {new:?}");
        assert_eq!(text.lines().count(), FOLDERED.lines().count() + 1, "{end}");
    }
}

#[test]
fn a_folder_says_the_language_of_its_name_and_what_it_does() {
    for (id, language, name, of, after) in [
        ("tools", "es", Some("Tools"), None, AfterPress::Home),
        ("raid", "en", Some("Raid"), Some("en"), AfterPress::Stay),
        ("raid", "es", Some("Banda"), Some("es"), AfterPress::Stay),
        ("raid", "fr", Some("Raid"), Some("en"), AfterPress::Stay),
        ("bags", "es", None, None, AfterPress::Close),
        ("last", "es", Some("Última"), Some("es"), AfterPress::Close),
        ("last", "de", Some("Last"), Some("en"), AfterPress::Close),
    ] {
        let folders = opened_in(FOLDERED, language).folders;
        let folder = folders.into_iter().find(|folder| folder.id == id).unwrap();
        assert_eq!(
            (
                folder.name.as_deref(),
                folder.name_language,
                folder.after_press
            ),
            (name, of.map(tag), after),
            "{id} in {language}"
        );
    }
}

/// What closes says nothing, unless somebody wrote it and nobody touches it.
#[test]
fn what_a_folder_does_changes_alone() {
    let home = "    after_press:   home  # back to work\n";
    let last = "    after_press: close   # as if it said nothing\n";
    for (id, after_is, wanted) in [
        (
            "tools",
            AfterPress::Stay,
            once(
                FOLDERED,
                home,
                "    after_press:   \"stay\"  # back to work\n",
            ),
        ),
        ("tools", AfterPress::Close, once(FOLDERED, home, "")),
        (
            "raid",
            AfterPress::Home,
            once(FOLDERED, "'stay'", "\"home\""),
        ),
        (
            "raid",
            AfterPress::Close,
            once(FOLDERED, "    after_press: 'stay'\n", ""),
        ),
        (
            "last",
            AfterPress::Stay,
            once(FOLDERED, last, &last.replace("close", "\"stay\"")),
        ),
    ] {
        for (end, yaml, wanted) in ends_of(FOLDERED, &wanted) {
            let text = after(&yaml, "en", |draft| {
                let folder = draft.folders.iter_mut().find(|folder| folder.id == id);
                folder.unwrap().after_press = after_is;
            });
            is_whole(&text, &wanted, &format!("{id} is {after_is:?}, {end}"));
        }
    }
    // As they are, there is nothing to write: the one that says that it closes goes on saying it.
    let same = after(FOLDERED, "en", |draft| draft.pages[0].rows += 0);
    assert_eq!(same, FOLDERED);
    // One that says nothing gets a line.
    for after_is in [AfterPress::Home, AfterPress::Stay] {
        let text = changed(FOLDERED, &[after_press("bags", after_is)], None);
        let mut expected = read(FOLDERED);
        let said = json!(said_after(after_is).unwrap());
        folder_in(&mut expected, "bags").insert("after_press".into(), said);
        assert_eq!(read(&text), expected);
        assert_eq!(text.lines().count(), FOLDERED.lines().count() + 1);
    }
}

/// A folder and the one inside it go at once, with what opened them, and the
/// comments stay.
#[test]
fn a_folder_goes_with_the_one_inside_it() {
    for (end, yaml) in both_ends(FOLDERED) {
        let text = after(&yaml, "en", |draft| {
            let gone = |place: &Place| matches!(folder_of(place), Some("tools" | "last"));
            draft.pages.retain(|page| !gone(&page.place));
            draft
                .buttons
                .retain(|one| !gone(&one.place) && one.id != "open_tools");
            draft
                .folders
                .retain(|one| one.id != "tools" && one.id != "last");
        });
        let mut expected = read(FOLDERED);
        let folders = expected["folders"].as_array_mut().unwrap();
        folders.retain(|one| one["id"] != "tools" && one["id"] != "last");
        let side = expected["sidebar"]["components"].as_array_mut().unwrap();
        side.remove(0);
        assert_eq!(read(&text), expected, "{end}");
        assert_eq!(
            texts(&comments(&text), true),
            texts(&comments(FOLDERED), true),
            "{end}"
        );
        // Not a line that was not there.
        for line in text.lines() {
            assert!(FOLDERED.lines().any(|was| was == line), "{end}: {line}");
        }
    }
}

/// Everything a folder can be asked, for each one of `root` that is alone with
/// its id.
fn folder_changes(root: &Value) -> Vec<(&'static str, Vec<Change>)> {
    let mut all = Vec::new();
    let nothing = Vec::new();
    let folders = root["folders"].as_array().unwrap_or(&nothing);
    let is_free = |id: &str| folders.iter().all(|folder| folder["id"] != id);
    if (root.get("folders").is_none() || !folders.is_empty()) && is_free("folder_1") {
        for (name, after) in [None, Some(HARD_TEXT)]
            .into_iter()
            .flat_map(|name| EVERY_AFTER.map(|after| (name, after)))
        {
            let new = new_folder("folder_1", name, after);
            all.push(("add", vec![Change::AddFolder(new)]));
        }
        // With its page and its way out, as it is saved.
        let mut whole = whole_folder(HARD_TEXT, AfterPress::Stay, Place::Sidebar, cell(0, 0));
        whole.pop();
        all.push(("add", whole));
    }
    for folder in folders {
        let Some(id) = folder["id"].as_str() else {
            continue;
        };
        if folders.iter().filter(|one| one["id"] == id).count() > 1 {
            continue;
        }
        let language = match folder.get("name") {
            Some(Value::Object(names)) => names.keys().next().map(String::as_str),
            None | Some(Value::String(_)) => None,
            Some(_) => continue,
        };
        all.push(("name", vec![folder_name(id, HARD_TEXT, language)]));
        let is = folder.get("after_press").and_then(Value::as_str);
        for after in EVERY_AFTER {
            // One that says that it closes is not written again for that.
            if is != Some("close") || after != AfterPress::Close {
                all.push(("after", vec![after_press(id, after)]));
            }
        }
    }
    all
}

#[test]
fn every_change_of_folders_reads_back() {
    let done = Mutex::new(BTreeMap::<&str, usize>::new());
    on_every(&readable(), |(found, root)| {
        if TemplateText::parse(&found.yaml).is_err() {
            return Ok(());
        }
        let in_lines = !found.yaml.contains("pages: [") && !found.yaml.contains("folders: [");
        for (kind, all) in folder_changes(root) {
            for (how, yaml) in [
                ("", found.yaml.clone()),
                (" commented", commented(&found.yaml)),
            ] {
                for (end, yaml) in both_ends(&yaml) {
                    let name = format!("{}{how} ({end}), {all:?}", found.name());
                    let languages = EditLanguages::default();
                    let text = edited(&Revision::new(&yaml), &all, &languages)
                        .map_err(|error| format!("{name}: {error:?}"))?;
                    let read = strict_yaml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
                    let mut expected = root.clone();
                    for change in &all {
                        expect(&mut expected, change, None);
                    }
                    if let Some(why) = difference("", &plain(expected), &plain(read)) {
                        return Err(format!("{name}: {why}"));
                    }
                    let whole = |text: &str| sorted(texts(&comments(text), true));
                    if whole(&yaml) != whole(&text) {
                        return Err(format!("{name}: a comment is lost or new\n{text}"));
                    }
                    let bare = text.replace("\r\n", "");
                    if bare.contains('\r') || (end == "CRLF" && bare.contains('\n')) {
                        return Err(format!("{name}: the ends of line are mixed"));
                    }
                    if in_lines {
                        check_lines(kind, &yaml, &text).map_err(|why| format!("{name}: {why}"))?;
                    }
                    *done.lock().unwrap().entry(kind).or_default() += 1;
                }
            }
        }
        Ok(())
    });
    let done = done.into_inner().unwrap();
    for (kind, least) in [("add", 1500), ("name", 100), ("after", 300)] {
        let times = done.get(kind).copied().unwrap_or_default();
        assert!(times >= least, "{kind}: only {times} of {done:?}");
    }
}

/// The same between brackets, where a folder is part of a line.
#[test]
fn the_folders_between_brackets_change_too() {
    let yaml = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages: [{ id: main, components: [{ id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }] }]
folders: [
  { id: bags, after_press: home, pages: [{ id: main, components: [{ id: back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }] }] },  # to look in
]
sidebar: { default_side: right, components: [{ id: open, position: { row: 0, col: 0 }, action: "app.open_folder:bags", label: "Bags" }] }
"##;
    let root = read(yaml);
    let mut all: Vec<Vec<Change>> = folder_changes(&root)
        .into_iter()
        .map(|(_, changes)| changes)
        .collect();
    assert!(all.len() > 9, "{}", all.len());
    let place = page(None, "main");
    let mut whole = whole_folder("Fishing", AfterPress::Home, place, cell(0, 1));
    whole.push(folder_name("bags", "Bags", None));
    all.push(whole);
    for (end, yaml) in both_ends(yaml) {
        for changes in &all {
            let text = changed(&yaml, changes, None);
            let mut expected = root.clone();
            for change in changes {
                expect(&mut expected, change, None);
            }
            let why = difference("", &plain(expected), &plain(read(&text)));
            assert_eq!(why, None, "{end}: {changes:?}\n{text}");
            assert_eq!(text.matches("# to look in").count(), 1, "{end}: {text}");
        }
    }
}

#[test]
fn a_change_of_a_folder_that_is_not_there_is_told() {
    let write = |change: Change| {
        let languages = EditLanguages::default();
        edited(&Revision::new(FOLDERED), &[change], &languages)
    };
    for change in [
        folder_name("nowhere", "New", None),
        after_press("nowhere", AfterPress::Stay),
        after_press("nowhere", AfterPress::Close),
    ] {
        let what = format!("{change:?}");
        assert_eq!(write(change), Err(EditError::NotWhatWasAsked), "{what}");
    }
    // The other names of one that comes from another text are not in the draft: they would be lost in silence.
    let mut new = new_folder("folder_1", Some("Pesca"), AfterPress::Close);
    assert!(write(Change::AddFolder(new.clone())).is_ok());
    new.name_language = Some(tag("es"));
    let written = write(Change::AddFolder(new));
    assert_eq!(written, Err(EditError::OriginalGone));
}

// --- What leads to what goes ---

/// The steps left of a macro are as they were written, also those between two
/// that go.
#[test]
fn a_step_between_two_that_go_is_not_touched() {
    let go = "- { action: \"app.go_to_page:more\" }";
    let of = |steps: &[&str]| {
        let lines: String = steps
            .iter()
            .map(|step| format!("          {step}\n"))
            .collect();
        once(
            PAGED,
            "      - { id: to_more,",
            &format!("      - id: twice\n        position: {{ row: 1, col: 0 }}\n        label: \"Twice\"\n        steps:\n{lines}      - {{ id: to_more,"),
        )
    };
    let b = "- keys:   'b'  # jump";
    let c = "- { keys: 'c', hold_ms:  80 }  # and hold";
    let wait = "- wait_ms:   100  # a moment";
    let there = |id: &str| EditStep::App(format!("app.go_to_page:{id}"));
    type Case<'a> = (&'a [&'a str], &'a [&'a str]);
    let cases: [Case<'_>; 6] = [
        (&[go, b, go, c], &[b, c]),
        (&[b, go, c, go], &[b, c]),
        (&[go, b, go, wait, go, c, go], &[b, wait, c]),
        (&[go, b, c, go], &[b, c]),
        // The waits it is left with at its end go too.
        (&[go, b, go, wait], &[b]),
        // Two that say the same are two.
        (&[b, go, b, go, b], &[b, b, b]),
    ];
    for (steps, left) in cases {
        for (end, yaml, wanted) in ends_of(&of(steps), &of(left)) {
            let text = after(&yaml, "en", |draft| {
                let mut buttons = draft.buttons.iter_mut();
                let twice = buttons.find(|one| one.id == "twice").unwrap();
                let Some(EditAction::Steps(steps)) = &mut twice.tap else {
                    panic!("it is a macro");
                };
                steps.retain(|step| *step != there("more"));
                while matches!(steps.last(), Some(EditStep::Wait(_))) {
                    steps.pop();
                }
            });
            is_whole(&text, &wanted, &format!("{steps:?}, {end}"));
        }
    }
}

/// Buttons whose keys are others in other languages, in both ways there are to
/// write them, some of which lead to a page in one language alone.
const LEADING_APART: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      - id: macro
        position: { row: 0, col: 0 }
        label: "Macro"
        steps:
          en:
            - keys:   'a'  # in English
            - { action: "app.go_to_page:more" }
          es:
            - { action: "app.go_to_page:more" }
            - keys:   'b'  # en español
            - { action: "app.go_to_page:more" }
            - { keys: 'c' }
          fr: [{ keys: 'd' }]  # as it was
      - id: press
        position: { row: 0, col: 1 }
        label: "Press"
        keys: "k"
        long_press: { action: { en: "app.next_page", es: "app.go_to_page:more" } }
      - id: old
        position: { row: 0, col: 2 }
        label: "Old"
        keys: 'o'
        languages:
          # Of the south.
          es: { steps: [{ keys: 'x' }, { action: "app.go_to_page:more" }], label: "Viejo" }
      - { id: plain, position: { row: 0, col: 3 }, keys: "p", label: "Plain" }
  - id: more
    components:
      - { id: run, position: { row: 0, col: 0 }, keys: "r", label: "Run" }
sidebar: { default_side: right }
"##;

/// `LEADING_APART` opened by who has the keys and the texts of `language`.
fn apart_in(language: &str) -> BTreeMap<String, Vec<EditApart>> {
    let languages = EditLanguages {
        texts: Some(tag(language)),
        keys: Some(tag(language)),
    };
    let package = TemplatePackage::single_file(LEADING_APART);
    let buttons = open(&package, &languages).unwrap().template.buttons;
    let its = buttons.into_iter().map(|one| (one.id, one.apart));
    its.filter(|(_, apart)| !apart.is_empty()).collect()
}

/// The languages that are not the one shown: what leads somewhere in one of
/// them leads there too.
#[test]
fn what_a_button_does_in_its_other_languages_is_read() {
    let go = || EditStep::App("app.go_to_page:more".into());
    let step = |key: &str| EditStep::Keys {
        keys: owned(&[key]),
        hold_ms: None,
    };
    let steps = |language: &str| {
        EditAction::Steps(match language {
            "en" => vec![step("a"), go()],
            "es" => vec![go(), step("b"), go(), step("c")],
            _ => vec![step("d")],
        })
    };
    let app = |action: &str| EditAction::App(action.into());
    let old_es = || EditAction::Steps(vec![step("x"), go()]);
    for (language, others, press, old) in [
        (
            "en",
            ["es", "fr"],
            ("es", "app.go_to_page:more"),
            (Some("es"), old_es()),
        ),
        (
            "es",
            ["en", "fr"],
            ("en", "app.next_page"),
            (None, keys("o")),
        ),
    ] {
        let apart = |gesture, language: Option<&str>, action| EditApart {
            gesture,
            language: language.map(tag),
            shown: false,
            action,
        };
        let mut read = apart_in(language);
        for all in read.values_mut() {
            all.sort_by_key(|one| one.language.as_ref().map(|tag| tag.as_str().to_string()));
        }
        let wanted = BTreeMap::from([
            (
                "macro".to_string(),
                others
                    .map(|one| apart(EditGesture::Tap, Some(one), steps(one)))
                    .to_vec(),
            ),
            (
                "press".to_string(),
                vec![apart(EditGesture::LongPress, Some(press.0), app(press.1))],
            ),
            (
                "old".to_string(),
                vec![apart(EditGesture::Tap, old.0, old.1)],
            ),
        ]);
        assert_eq!(read, wanted, "{language}");
    }
    // There is none in German, and what is shown is the English one, or the one of the button: it is there
    // too, told apart, since changed as the others it is not a new one in German.
    let mut read = Vec::new();
    for (id, apart) in apart_in("de") {
        for one in apart {
            let of = one.language.map(|tag| tag.as_str().to_string());
            let of = of.unwrap_or("its own".into());
            read.push(format!("{id} {of} {}", one.shown));
        }
    }
    assert_eq!(
        sorted(read),
        [
            "macro en true",
            "macro es false",
            "macro fr false",
            "old es false",
            "old its own true",
            "press en true",
            "press es false",
        ]
    );
}

/// Who has no keys in their language and gives it some makes one of their own,
/// as before: only what goes with a page changes the ones there are.
#[test]
fn a_macro_changed_by_who_has_none_is_still_a_new_one() {
    let languages = EditLanguages {
        texts: Some(tag("de")),
        keys: Some(tag("de")),
    };
    let package = TemplatePackage::single_file(LEADING_APART);
    let from = open(&package, &languages).unwrap().template;
    let mut to = from.clone();
    to.buttons[0].tap = Some(EditAction::Steps(vec![EditStep::Wait(50)]));
    let all = changes(&from, &to);
    let text = edited(&Revision::new(LEADING_APART), &all, &languages).unwrap();
    let mut expected = read(LEADING_APART);
    expected["pages"][0]["components"][0]["steps"]["de"] = json!([{ "wait_ms": 50 }]);
    assert_eq!(read(&text), expected);
}

/// Each step goes from the language it is in, whoever has it opened, and the
/// others are as they were written.
#[test]
fn a_step_goes_from_every_language() {
    let go = "            - { action: \"app.go_to_page:more\" }\n";
    let wanted = LEADING_APART.replace(go, "");
    let wanted = once(
        &wanted,
        "[{ keys: 'x' }, { action: \"app.go_to_page:more\" }]",
        "[{ keys: 'x' }]",
    );
    let wanted = once(
        &wanted,
        "        long_press: { action: { en: \"app.next_page\", es: \"app.go_to_page:more\" } }\n",
        "",
    );
    let without = |action: &mut EditAction| {
        if let EditAction::Steps(steps) = action {
            steps.retain(|step| *step != EditStep::App("app.go_to_page:more".into()));
        }
    };
    for language in ["en", "es", "fr", "de"] {
        for (end, yaml, wanted) in ends_of(LEADING_APART, &wanted) {
            let languages = EditLanguages {
                texts: Some(tag(language)),
                keys: Some(tag(language)),
            };
            let package = TemplatePackage::single_file(yaml.as_str());
            let from = open(&package, &languages).unwrap().template;
            let mut to = from.clone();
            for button in &mut to.buttons {
                button.tap.iter_mut().for_each(without);
                for apart in &mut button.apart {
                    without(&mut apart.action);
                }
                if button.id == "press" {
                    button.long_press = None;
                    button.apart.clear();
                }
            }
            let text = edited(&Revision::new(&yaml), &changes(&from, &to), &languages);
            let name = format!("{language}, {end}");
            is_whole(&text.unwrap(), &wanted, &name);
        }
    }
}

/// A step that goes and another one that changes, with one between them that nobody touched.
#[test]
fn a_step_between_one_that_goes_and_one_that_changes_is_not_touched() {
    let of = |first: &str, last: &str| {
        once(
            PAGED,
            "      - { id: to_more,",
            &format!("      - id: some\n        position: {{ row: 1, col: 0 }}\n        label: \"Some\"\n        steps:\n{first}          - keys:   'b'  # jump\n          - {{ keys: {last}, hold_ms:  80 }}  # and hold\n      - {{ id: to_more,"),
        )
    };
    let go = "          - { action: \"app.go_to_page:more\" }\n";
    for (end, yaml, wanted) in ends_of(&of(go, "'c'"), &of("", "\"x\"")) {
        let text = after(&yaml, "en", |draft| {
            let some = draft.buttons.iter_mut().find(|one| one.id == "some");
            let Some(EditAction::Steps(steps)) = &mut some.unwrap().tap else {
                panic!("it is a macro");
            };
            steps.remove(0);
            steps[1] = EditStep::Keys {
                keys: owned(&["x"]),
                hold_ms: Some(80),
            };
        });
        is_whole(&text, &wanted, end);
    }
}

/// The page a long press led to in Spanish is gone, and the long press with it: another one put there is
/// not that one again.
#[test]
fn a_gesture_put_again_does_not_bring_the_other_languages_back() {
    let languages = EditLanguages {
        texts: Some(tag("en")),
        keys: Some(tag("en")),
    };
    let package = TemplatePackage::single_file(LEADING_APART);
    let from = open(&package, &languages).unwrap().template;
    let mut to = from.clone();
    let press = to.buttons.iter_mut().find(|one| one.id == "press").unwrap();
    press.long_press = Some(EditAction::App("app.home".into()));
    press.apart.clear();
    let wanted = once(
        LEADING_APART,
        "{ action: { en: \"app.next_page\", es: \"app.go_to_page:more\" } }",
        "{ action: \"app.home\" }",
    );
    let text = edited(
        &Revision::new(LEADING_APART),
        &changes(&from, &to),
        &languages,
    );
    assert_eq!(read(&text.unwrap()), read(&wanted));
}

#[test]
fn a_change_in_a_language_that_is_not_there_is_told() {
    let write = |id: &str, gesture, language: Option<&str>, action| {
        let change = Change::ActionIn {
            id: id.into(),
            apart: EditApart {
                gesture,
                language: language.map(tag),
                shown: false,
                action,
            },
        };
        let languages = EditLanguages::default();
        edited(&Revision::new(LEADING_APART), &[change], &languages)
    };
    let wait = || EditAction::Steps(vec![EditStep::Wait(50)]);
    let (tap, long) = (EditGesture::Tap, EditGesture::LongPress);
    assert!(write("macro", tap, Some("es"), wait()).is_ok());
    assert!(write("old", tap, None, keys("h")).is_ok());
    for (id, gesture, language, action) in [
        ("nowhere", tap, Some("es"), wait()),
        ("macro", tap, Some("de"), wait()),
        ("macro", tap, None, wait()),
        // Of another kind, which would be another in every language.
        ("macro", tap, Some("es"), keys("h")),
        ("old", tap, Some("fr"), wait()),
        ("old", tap, Some("es"), keys("h")),
        ("press", long, Some("es"), keys("h")),
        ("plain", long, Some("es"), keys("h")),
        ("plain", tap, Some("es"), keys("h")),
    ] {
        let what = format!("{id} in {language:?}: {action:?}");
        let written = write(id, gesture, language, action);
        assert_eq!(written, Err(EditError::NotWhatWasAsked), "{what}");
    }
}

// --- The states of a button ---

/// What the state `face` of the button `id` sends.
fn state_sends(id: &str, face: usize, action: Option<EditAction>) -> Change {
    Change::Action {
        id: id.into(),
        face: Some(face),
        gesture: EditGesture::Tap,
        action,
    }
}

/// What the state `face` of the button `id` is called.
fn state_called(id: &str, face: usize, name: Option<&str>, language: Option<&str>) -> Change {
    Change::Label {
        id: id.into(),
        face: Some(face),
        text: name.map(str::to_string),
        language: language.map(tag),
    }
}

/// The language the name of `state` is written in for who reads in `language`.
fn language_of_name<'a>(state: &Value, language: Option<&'a str>) -> Option<&'a str> {
    match state.get("label") {
        Some(Value::Object(_)) => Some(language.unwrap_or("en")),
        Some(_) if state.get("languages").is_some() => language,
        _ => None,
    }
}

#[test]
fn every_state_change_on_every_template_reads_back() {
    let news = [
        Some(keys("shift+x")),
        Some(EditAction::Steps(some_steps())),
        None,
        Some(EditAction::Keys(vec!["x".into(), "y".into()])),
    ];
    let asked = AtomicUsize::new(0);
    let taken_away = AtomicUsize::new(0);
    let emptied = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        let buttons = known(root);
        // With comments of its own too: those of what goes are the only ones that do.
        for yaml in [found.yaml.clone(), commented(&found.yaml)] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{} ({end})", found.name());
                for language in [None, Some("es")] {
                    for round in 0..news.len() {
                        let mut all = Vec::new();
                        for (n, button) in buttons.iter().enumerate() {
                            for at in 0..states_of(button) {
                                let state = &button.fields["show"]["states"][at];
                                let new = news[(n + at + round) % news.len()].clone();
                                let is_named = (n + at + round) % 2 == 0;
                                // A name may be empty: the button then shows none in that state.
                                let name = if (n + at + round) % 4 == 0 {
                                    ""
                                } else {
                                    HARD_TEXT
                                };
                                emptied.fetch_add(
                                    usize::from(is_named && name.is_empty()),
                                    Ordering::SeqCst,
                                );
                                let has = ["label", "keys", "steps", "action"];
                                let goes = (new.is_none() || !is_named)
                                    && has.iter().any(|field| state.get(field).is_some());
                                taken_away.fetch_add(usize::from(goes), Ordering::SeqCst);
                                all.push(state_sends(&button.id, at, new));
                                all.push(state_called(
                                    &button.id,
                                    at,
                                    is_named.then_some(name),
                                    language_of_name(state, language).filter(|_| is_named),
                                ));
                            }
                        }
                        asked.fetch_add(all.len(), Ordering::SeqCst);
                        check_and_blame(&name, &yaml, root, &all, language)?;
                    }
                }
            }
        }
        Ok(())
    });
    let (asked, taken_away) = (asked.into_inner(), taken_away.into_inner());
    assert!(asked > 1_000, "only {asked} changes were asked");
    assert!(taken_away > 50, "only {taken_away} took something away");
    let emptied = emptied.into_inner();
    assert!(emptied > 100, "only {emptied} names were emptied");
}

/// Buttons whose states have their name and their keys in each way they are
/// written, with a comment beside most of them.
const STATED: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      # Talking or not.
      - id: mute
        position: { row: 0, col: 0 }
        label: "Mute"
        keys: "f13"  # of the game
        show:
          source: self.toggle
          states:
            # Nobody hears.
            - value: on
              label: 'Muted'  # in red
              keys: "f14"  # another one
              tone: danger
            - { value: off, label: { en: "Talking", es: "Hablando" }, keys: ["f15", "f16"] }  # as always
      - id: load
        position: { row: 0, col: 1 }
        label: "Load"
        keys: "l"
        show:
          source: system.cpu
          states:
            - when: { above: 80 }
              label: "Hot"
              sublabel: "Too much"
              languages:
                es: { label: "Caliente" }
                fr: { label: "Chaud", sublabel: "Trop" }
            - { when: { below: 10 } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"##;

#[test]
fn a_state_changes_only_its_own() {
    assert_eq!(loads(STATED), Ok(()));
    for (_, yaml) in both_ends(STATED) {
        for (change, from, to) in [
            (state_sends("mute", 0, Some(keys("h"))), "\"f14\"", "\"h\""),
            (
                state_sends("mute", 1, Some(keys("shift+h"))),
                r#"["f15", "f16"]"#,
                r#""shift+h""#,
            ),
            (
                state_called("mute", 0, Some("Quiet"), None),
                "'Muted'",
                r#""Quiet""#,
            ),
        ] {
            let wanted = once(&yaml, from, to);
            assert_eq!(
                changed(&yaml, std::slice::from_ref(&change), None),
                wanted,
                "{change:?}"
            );
            assert_eq!(loads(&wanted), Ok(()));
        }
        // A macro in the place of its keys, and the button and the other one as they were.
        let steps = Some(EditAction::Steps(vec![
            key_step("a", None),
            EditStep::Wait(20),
            key_step("b", None),
        ]));
        let mut whole = read(&yaml);
        let state = shown_by(&mut whole, "mute", Some(0));
        state.remove("keys");
        state.insert(
            "steps".into(),
            json!([{ "keys": "a" }, { "wait_ms": 20 }, { "keys": "b" }]),
        );
        let text = changed(&yaml, &[state_sends("mute", 0, steps)], None);
        assert_eq!(read(&text), whole, "{text}");
        assert_eq!(loads(&text), Ok(()));
        // One that had nothing of its own has it now, whatever the language: its keys have none.
        for language in [None, Some("es")] {
            let all = [
                state_sends("load", 1, Some(keys("i"))),
                state_called("load", 1, Some("Idle"), None),
            ];
            let mut whole = read(&yaml);
            let state = shown_by(&mut whole, "load", Some(1));
            state.insert("keys".into(), json!("i"));
            state.insert("label".into(), json!("Idle"));
            let text = changed(&yaml, &all, language);
            assert_eq!(read(&text), whole, "{text}");
            assert_eq!(loads(&text), Ok(()));
        }
        // What the button does is changed alone, and so its states keep theirs.
        let text = changed(&yaml, &[tap("mute", keys("h"))], None);
        assert_eq!(text, once(&yaml, "\"f13\"", "\"h\""));
        // Where there is no such state, it is told.
        for nowhere in [
            state_sends("mute", 2, Some(keys("h"))),
            state_sends("lock", 0, None),
            state_called("mute", 2, Some("Quiet"), None),
            state_called("gone", 0, None, None),
        ] {
            let why = edited(
                &Revision::new(&yaml),
                std::slice::from_ref(&nowhere),
                &EditLanguages::default(),
            );
            assert_eq!(why.err(), Some(EditError::NotWhatWasAsked), "{nowhere:?}");
        }
    }
}

#[test]
fn a_state_goes_back_to_what_the_button_does() {
    for (_, yaml) in both_ends(STATED) {
        // Its line goes, with what is said beside it.
        assert_eq!(
            changed(&yaml, &[state_sends("mute", 0, None)], None),
            without_lines(&yaml, &["# another one"])
        );
        assert_eq!(
            changed(&yaml, &[state_called("mute", 0, None, None)], None),
            without_lines(&yaml, &["# in red"])
        );
        // In a line, with its comma; and the last thing it had leaves the state there.
        let text = changed(&yaml, &[state_sends("mute", 1, None)], None);
        assert_eq!(text, once(&yaml, r#", keys: ["f15", "f16"]"#, ""));
        let text = changed(&text, &[state_called("mute", 1, None, None)], None);
        let bare = button(&mut read(&text), "mute")["show"]["states"][1].clone();
        assert_eq!(bare, json!({ "value": "off" }));
        assert_eq!(loads(&text), Ok(()));
        // What it does not have is not taken away.
        for nothing in [
            state_sends("load", 0, None),
            state_sends("load", 1, None),
            state_called("load", 1, None, None),
        ] {
            assert_eq!(changed(&yaml, &[nothing], None), yaml);
        }
    }
    // Opened again it has none of its own, and does what the button does.
    let all = [
        state_sends("mute", 0, None),
        state_called("mute", 0, None, None),
    ];
    let opened = opened_in(&changed(STATED, &all, None), "en");
    let face = &opened.buttons[0].faces[0];
    assert_eq!((&face.tap, &face.label), (&None, &None));
    assert_eq!(face.look.tone.as_deref(), Some("danger"));
}

/// As who reads in `language` changes it: opened, changed and written.
fn state_renamed(language: &str, id: &str, face: usize, name: Option<&str>) -> String {
    let from = opened_in(STATED, language);
    let mut draft = from.clone();
    let mut buttons = draft.buttons.iter_mut();
    let button = buttons.find(|button| button.id == id).unwrap();
    button.faces[face].label = name.map(str::to_string);
    changed(STATED, &changes(&from, &draft), Some(language))
}

#[test]
fn the_name_of_a_state_changes_only_in_its_language() {
    // What it is called and the language it is in, as that of the button.
    let face = |language: &str, id: &str, n: usize| {
        let buttons = opened_in(STATED, language).buttons;
        let face = buttons.iter().find(|one| one.id == id).unwrap().faces[n].clone();
        let tag = face.label_language.map(|tag| tag.as_str().to_string());
        (face.label, tag)
    };
    let is =
        |name: &str, language: Option<&str>| (Some(name.to_string()), language.map(str::to_string));
    assert_eq!(face("es", "mute", 0), is("Muted", None));
    assert_eq!(face("es", "mute", 1), is("Hablando", Some("es")));
    assert_eq!(face("fr", "mute", 1), is("Talking", Some("en")));
    assert_eq!(face("es", "load", 0), is("Caliente", Some("es")));
    assert_eq!(face("de", "load", 0), is("Hot", Some("en")));
    assert_eq!(face("es", "load", 1), (None, None));

    let load = "/pages/0/components/1/show/states/0";
    let mute = "/pages/0/components/0/show/states/1";
    for (language, id, n, place) in [
        ("es", "mute", 1, format!("{mute}/label/es")),
        ("en", "mute", 1, format!("{mute}/label/en")),
        // It has none in French: the one that is shown is the one that changes.
        ("fr", "mute", 1, format!("{mute}/label/en")),
        ("es", "load", 0, format!("{load}/languages/es/label")),
        ("fr", "load", 0, format!("{load}/languages/fr/label")),
        ("en", "load", 0, format!("{load}/label")),
        ("de", "load", 0, format!("{load}/label")),
    ] {
        let text = state_renamed(language, id, n, Some("Another"));
        assert_eq!(
            read(&text),
            with_name(STATED, &place, "Another"),
            "{id} in {language}"
        );
        assert_eq!(comments(&text), comments(STATED), "{id} in {language}");
        assert_eq!(loads(&text), Ok(()));
    }
}

/// The one of a language that stayed would be what is read in it.
#[test]
fn the_name_of_a_state_taken_away_goes_in_every_language() {
    for language in ["en", "es", "fr", "de"] {
        let mut whole = read(STATED);
        shown_by(&mut whole, "mute", Some(1)).remove("label");
        let text = state_renamed(language, "mute", 1, None);
        assert_eq!(read(&text), whole, "{language}: {text}");
        assert_eq!(loads(&text), Ok(()));

        // An entry with something else stays with it, and one that has nothing left goes.
        let mut whole = read(STATED);
        let hot = shown_by(&mut whole, "load", Some(0));
        hot.remove("label");
        hot.insert("languages".into(), json!({ "fr": { "sublabel": "Trop" } }));
        let text = state_renamed(language, "load", 0, None);
        assert_eq!(read(&text), whole, "{language}: {text}");
        assert_eq!(loads(&text), Ok(()));
        for reader in ["en", "es", "fr", "de"] {
            let opened = opened_in(&text, reader);
            assert_eq!(opened.buttons[1].faces[0].label, None, "{reader}");
        }
    }
    // Without anything else in any of them, `languages` goes too: it cannot be empty.
    let bare = once(STATED, r#", sublabel: "Trop""#, "");
    let text = changed(&bare, &[state_called("load", 0, None, None)], None);
    let state = button(&mut read(&text), "load")["show"]["states"][0].clone();
    assert_eq!(
        state,
        json!({ "when": { "above": 80 }, "sublabel": "Too much" })
    );
    assert_eq!(loads(&text), Ok(()));
}

// --- The theme ---

const THEMES: [&str; 6] = ["default", "neon", "mosaico", "continuo", "arte", "cristal"];

fn theme(base: Option<&str>, keep_own: bool) -> Change {
    Change::Theme {
        base: base.map(str::to_string),
        keep_own,
    }
}

/// A template with `lines` as its `theme`, between a comment and its pages.
fn with_theme(lines: &str) -> String {
    format!(
        r##"schema_version: "1"
# Made by hand.
metadata: {{ game: 'Game', version: "1", author: "me" }}   # mine
# How it looks.
{lines}
# What it has.
pages:
  - id: main
    components:
      - {{ id: map, position: {{ row: 0, col: 0 }}, keys:   "m", label: 'Map' }}  # as in the game
sidebar:
  default_side: right
  components:
    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: "app.toggle_lock", label: "Lock" }}
"##
    )
}

/// The ways a template writes its theme, as [`with_theme`] takes it, with what is read of it.
const WRITTEN: [(&str, Option<&str>, usize); 14] = [
    ("", None, 0),
    ("theme: default", Some("default"), 0),
    ("theme:   'arte'   # the frames", Some("arte"), 0),
    ("\"theme\": \"arte\"", Some("arte"), 0),
    ("theme:\n  base: arte", Some("arte"), 0),
    ("theme: { base: arte }  # the frames", Some("arte"), 0),
    (IN_LINES, Some("arte"), 3),
    (NO_BASE, None, 2),
    (BETWEEN_BRACKETS, Some("arte"), 2),
    ("theme: { size.button.radius: \"12px\" }", None, 1),
    (
        "theme: {\n  color.button.border: \"#8a6a2a\",  # gold\n  base: arte\n}",
        Some("arte"),
        1,
    ),
    (BESIDE_IT, Some("arte"), 2),
    ("theme:  # my colours\n  base: arte", Some("arte"), 0),
    (
        "\"theme\":\t# my colours\n  # Dark.\n  size.button.radius: \"12px\"",
        None,
        1,
    ),
];

/// What it says of the whole is in the line of the field, over the map.
const BESIDE_IT: &str = r##"theme:  # my colours
  base: arte   # the frames
  color.panel.background: "#14141c"  # the night
  # Rounder than theirs.
  size.button.radius: '12px'"##;

const IN_LINES: &str = r##"theme:
  # Over the frames.
  base:   'arte'   # the frames
  color.panel.background: "#14141c"  # the night

  # Rounder than theirs.
  size.button.radius: '12px'
  font.label.line-height: 1.3"##;

const NO_BASE: &str = r##"theme:
  # The night.
  color.panel.background: "#14141c"   # dark
  size.button.radius: "12px""##;

const BETWEEN_BRACKETS: &str = r##"theme: { base: "arte", color.panel.background: '#14141c', size.button.radius: "12px" }  # mine"##;

#[test]
fn the_theme_is_opened_as_it_is_written() {
    for (lines, base, own) in WRITTEN {
        for (end, yaml) in both_ends(&with_theme(lines)) {
            let read = opened_in(&yaml, "en").theme;
            let wanted = EditTheme {
                base: base.map(str::to_string),
                own,
            };
            assert_eq!(read, wanted, "{lines} ({end})");
        }
    }
}

/// `yaml` as the settings leave it on the theme `base`, its own values kept or not.
fn on_theme(yaml: &str, base: Option<&str>, keep_own: bool) -> String {
    after(yaml, "en", |draft| {
        draft.theme.base = base.map(str::to_string);
        if !keep_own {
            draft.theme.own = 0;
        }
    })
}

/// Checks that the file with `was` as its `theme` has `is` once `base` is chosen, and that nothing else of it
/// changes. Nothing, for a theme it does not write any more, takes its line too.
fn becomes(was: &str, base: Option<&str>, keep_own: bool, is: &str) {
    let (from, to) = (with_theme(was), with_theme(is));
    let to = if is.is_empty() {
        once(&to, "\n\n", "\n")
    } else {
        to
    };
    for (end, yaml, wanted) in ends_of(&from, &to) {
        let text = on_theme(&yaml, base, keep_own);
        is_whole(&text, &wanted, &format!("{was}\non {base:?} ({end})"));
    }
}

#[test]
fn only_the_theme_changes_in_the_file() {
    for (was, is) in [
        ("theme: default", "theme: \"neon\""),
        (
            "theme:   'arte'   # the frames",
            "theme:   \"neon\"   # the frames",
        ),
        ("\"theme\": \"arte\"", "\"theme\": \"neon\""),
        (
            "theme: { base: arte }  # the frames",
            "theme: \"neon\"  # the frames",
        ),
    ] {
        becomes(was, Some("neon"), true, is);
        becomes(was, Some("neon"), false, is);
    }
}

/// One that says nothing gets a line at the end, whatever its last one is.
#[test]
fn a_template_without_a_theme_gets_one() {
    let bare = once(&with_theme("theme: arte"), "theme: arte\n", "");
    for tail in ["", "\n# The end.\n", "effects:\n  press: ripple\n"] {
        let from = format!("{bare}{tail}");
        for (end, yaml) in both_ends(&from) {
            let text = on_theme(&yaml, Some("neon"), true);
            assert_eq!(read(&text)["theme"], json!("neon"));
            let line = if end == "CRLF" {
                "theme: \"neon\"\r\n"
            } else {
                "theme: \"neon\"\n"
            };
            is_whole(&once(&text, line, ""), &yaml, &format!("{tail:?} ({end})"));
            // And taken away again, it is as it was.
            assert_eq!(on_theme(&text, None, true), yaml, "{tail:?} ({end})");
        }
    }
}

#[test]
fn the_own_values_stay() {
    becomes(
        IN_LINES,
        Some("neon"),
        true,
        &once(IN_LINES, "'arte'", "\"neon\""),
    );
    becomes(
        IN_LINES,
        Some("default"),
        true,
        &once(IN_LINES, "'arte'", "\"default\""),
    );
    becomes(
        BETWEEN_BRACKETS,
        Some("neon"),
        true,
        &once(BETWEEN_BRACKETS, "\"arte\"", "\"neon\""),
    );
    // One that writes no theme of Plinth gets it beside them.
    becomes(
        NO_BASE,
        Some("neon"),
        true,
        &format!("{NO_BASE}\n  base: \"neon\""),
    );
    // And they are the ones there were, read as the panel reads them.
    for lines in [IN_LINES, NO_BASE, BETWEEN_BRACKETS] {
        let yaml = with_theme(lines);
        let own = own_values(&yaml).unwrap();
        for name in THEMES {
            let text = on_theme(&yaml, Some(name), true);
            assert_eq!(own_values(&text).unwrap(), own, "{lines} on {name}");
        }
    }
}

/// All of them at once, and only what they say of themselves in a line of its own stays: it may say more than that.
#[test]
fn they_go_when_asked() {
    let comments = "# Over the frames.\n# Rounder than theirs.";
    for name in ["arte", "neon"] {
        becomes(
            IN_LINES,
            Some(name),
            false,
            &format!("theme: \"{name}\"\n{comments}"),
        );
        becomes(
            BETWEEN_BRACKETS,
            Some(name),
            false,
            &format!("theme: \"{name}\"  # mine"),
        );
        becomes(
            NO_BASE,
            Some(name),
            false,
            &format!("theme: \"{name}\"\n# The night."),
        );
    }
}

/// What is said beside the field is of the theme, whichever it is and whatever it is written as: it stays in its line.
#[test]
fn what_is_said_beside_the_theme_stays_in_its_line() {
    for name in ["arte", "neon"] {
        becomes(
            BESIDE_IT,
            Some(name),
            false,
            &format!("theme: \"{name}\"  # my colours\n# Rounder than theirs."),
        );
        becomes(
            NO_BASE.replacen("theme:", "theme:   # mine", 1).as_str(),
            Some(name),
            false,
            &format!("theme: \"{name}\"   # mine\n# The night."),
        );
    }
    // Only its name changes while there is something else in it.
    becomes(
        BESIDE_IT,
        Some("neon"),
        true,
        &once(BESIDE_IT, "base: arte", "base: \"neon\""),
    );
    // With nothing but its name in the map, it is a name alone.
    for keep_own in [true, false] {
        becomes(
            "theme:  # my colours\n  base: arte",
            Some("neon"),
            keep_own,
            "theme: \"neon\"  # my colours",
        );
    }
}

#[test]
fn the_default_without_own_values_takes_the_field_away() {
    for base in [None, Some("default")] {
        for was in [
            "theme:   'arte'   # the frames",
            "\"theme\": \"arte\"",
            "theme:\n  base: arte",
        ] {
            becomes(was, base, true, "");
        }
        becomes(BETWEEN_BRACKETS, base, false, "");
        // What they say of themselves in lines of their own stays where it is.
        becomes(NO_BASE, base, false, "  # The night.");
        becomes(
            IN_LINES,
            base,
            false,
            "  # Over the frames.\n  # Rounder than theirs.",
        );
    }
}

/// The one it is on already is no change, however it writes it: nobody asked to write it in another way.
#[test]
fn the_theme_it_is_on_writes_nothing() {
    for (lines, base, own) in WRITTEN {
        for (end, yaml) in both_ends(&with_theme(lines)) {
            let same = match base {
                None | Some("default") => vec![None, Some("default")],
                Some(name) => vec![Some(name)],
            };
            for base in same {
                assert_eq!(
                    on_theme(&yaml, base, true),
                    yaml,
                    "{lines} on {base:?} ({end})"
                );
                if own == 0 {
                    assert_eq!(on_theme(&yaml, base, false), yaml, "{lines} ({end})");
                }
            }
        }
    }
}

// --- How the lock and the mouse button are while they are on ---

fn states(id: &str, on: bool) -> Change {
    Change::States { id: id.into(), on }
}

/// All that a state may have, in the only one of the button `id`.
fn all_of_on(id: &str) -> Vec<Change> {
    vec![
        states(id, true),
        state_called(id, 0, Some(HARD_TEXT), None),
        tone(id, Some(0), Some("warning")),
        colour(id, Some(0), BORDER, Some("#ffb04080")),
        colour(id, Some(0), REST, Some("#102030")),
        icon(id, Some(0), named("lucide:lock-open")),
        image(id, Some(0), file("images/on.webp")),
    ]
}

/// Whether a tap on `button` turns the lock or the mouse guard.
fn is_panel_toggle(button: &Known) -> bool {
    let action = button.fields.get("action").and_then(Value::as_str);
    matches!(action, Some("app.toggle_lock" | "app.toggle_mouse_guard"))
}

/// It is written on every lock and every mouse button of every template, and on some of the others, since
/// what is looked at is how each one is laid out; and once it goes, the file is the same one, byte by byte.
#[test]
fn the_on_state_on_every_template_reads_back_and_goes_away() {
    let (put, toggles) = (AtomicUsize::new(0), AtomicUsize::new(0));
    on_every(&readable(), |(found, root)| {
        let buttons: Vec<Known> = known(root)
            .into_iter()
            .filter(|button| !button.fields.contains_key("show"))
            .enumerate()
            // Each change reads the whole text again: a few are enough for the others.
            .filter(|(n, button)| is_panel_toggle(button) || n % 9 == 0)
            .map(|(_, button)| button)
            .collect();
        if buttons.is_empty() {
            return Ok(());
        }
        for yaml in [found.yaml.clone(), commented(&found.yaml)] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{} ({end})", found.name());
                let ids: Vec<&str> = buttons.iter().map(|button| button.id.as_str()).collect();
                let all: Vec<Change> = ids.iter().flat_map(|id| all_of_on(id)).collect();
                check_and_blame(&name, &yaml, root, &all, None)?;
                let gone = |ids: &[&str]| -> Vec<Change> {
                    ids.iter().map(|id| states(id, false)).collect()
                };
                let text = changed(&yaml, &all, None);
                if changed(&text, &gone(&ids), None) != yaml {
                    return Err(format!("{name}: all at once, it is not the same text"));
                }
                // Alone, with one thing or with all of them, and one after another.
                for button in buttons.iter().filter(|button| is_panel_toggle(button)) {
                    let id = button.id.as_str();
                    toggles.fetch_add(1, Ordering::SeqCst);
                    for many in [2, 4] {
                        let text = changed(&yaml, &all_of_on(id)[..many], None);
                        if changed(&text, &gone(&[id]), None) != yaml {
                            return Err(format!("{name}: `{id}` with {many} is not the same text"));
                        }
                    }
                }
                put.fetch_add(ids.len(), Ordering::SeqCst);
            }
        }
        Ok(())
    });
    let (put, toggles) = (put.into_inner(), toggles.into_inner());
    assert!(put > 1_000, "only {put} buttons had it");
    assert!(
        toggles > 200,
        "only {toggles} were of the lock or the mouse"
    );
}

/// And with it each template goes on loading.
#[test]
fn a_template_with_an_on_state_loads() {
    let asked = AtomicUsize::new(0);
    let catalog = ActionCatalog::from_actions(
        [
            "demo.open_map",
            "demo.open_bags",
            "v_eject",
            "v_toggle_shields",
        ]
        .map(ActionId::new),
    );
    let source = FsTemplateSource::new(catalog).unwrap();
    on_every(&that_load(), |found| {
        let root = strict_yaml::from_str(&found.yaml).unwrap();
        let toggles: Vec<Known> = known(&root)
            .into_iter()
            .filter(|button| is_panel_toggle(button) && !button.fields.contains_key("show"))
            .collect();
        // Any image would have to be in its folder.
        let all: Vec<Change> = toggles
            .iter()
            .flat_map(|button| all_of_on(&button.id))
            .filter(|change| !matches!(change, Change::Image { .. }))
            .collect();
        asked.fetch_add(toggles.len(), Ordering::SeqCst);
        for (end, yaml) in both_ends(&found.yaml) {
            let package = found.package(changed(&yaml, &all, None));
            source
                .load_package(&package)
                .map_err(|why| format!("{} ({end}): {why}", found.name()))?;
        }
        Ok(())
    });
    let asked = asked.into_inner();
    assert!(asked >= LEAST_THAT_LOAD, "only {asked} buttons");
}

/// The lock and the mouse button in each way they are written: a field below the other with something
/// after it, in a line with a comment beside it, in a line that takes several, and at the end of a text
/// that has no end of line.
const TOGGLED: &str = r##"schema_version: "1"
metadata: { game: "Game", version: "1", author: "me" }
pages:
  - id: main
    components:
      # The lock of the page.
      - id: page_lock
        position: { row: 0, col: 0 }
        label: "Lock"   # its name
        action: "app.toggle_lock"

      # After it.
      - { id: map, position: { row: 0, col: 1 }, keys: "m" }
      - {
          id: page_mouse,
          position: { row: 0, col: 2 },
          action: "app.toggle_mouse_guard"
        }
sidebar:
  default_side: right
  components:
    - { id: mouse, position: { row: 0, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse" }  # the mouse
    - { id: lock, position: { row: 1, col: 0 }, action: "app.toggle_lock", label: "Lock" }"##;

#[test]
fn the_on_state_touches_nothing_else_of_the_file() {
    for (end, yaml) in both_ends(TOGGLED) {
        for id in ["page_lock", "page_mouse", "mouse", "lock"] {
            let its = match id {
                // Its id is in a line of its own, inside of the braces.
                "page_mouse" => {
                    let start = yaml.lines().position(|line| line.trim() == "- {").unwrap();
                    start..start + 5
                }
                _ => button_lines(&yaml, id).unwrap(),
            };
            let all = &all_of_on(id)[..6];
            let text = changed(&yaml, all, None);
            assert_eq!(loads(&text), Ok(()), "{text}");
            // Above and below its lines every one is as it was, blank ones and comments too.
            let (was, is): (Vec<&str>, Vec<&str>) =
                (yaml.split('\n').collect(), text.split('\n').collect());
            assert_eq!(is[..its.start], was[..its.start], "{id}, {end}");
            let below = was.len() - its.end;
            assert_eq!(
                is[is.len() - below..],
                was[its.end..],
                "{id}, {end}: {text}"
            );
            for comment in ["# its name", "# After it.", "# the mouse"] {
                assert!(text.contains(comment), "{id}, {end}: {text}");
            }
            let show = button(&mut read(&text), id)["show"].clone();
            assert_eq!(
                show,
                json!({ "source": "self.toggle", "states": [{
                    "value": "on",
                    "label": HARD_TEXT,
                    "tone": "warning",
                    "style": { BORDER: "#ffb04080", REST: "#102030" },
                    "icon": "lucide:lock-open",
                }] })
            );
            assert_eq!(
                changed(&text, &[states(id, false)], None),
                yaml,
                "{id}, {end}"
            );
            // Each thing taken away alone, and the state with the last one.
            let one_by_one = [
                state_called(id, 0, None, None),
                tone(id, Some(0), None),
                colour(id, Some(0), BORDER, None),
                colour(id, Some(0), REST, None),
                icon(id, Some(0), None),
                states(id, false),
            ];
            let mut left = text;
            for change in one_by_one {
                left = changed(&left, &[change], None);
            }
            assert_eq!(left, yaml, "{id}, {end}");
        }
    }
}

/// The lines of the `theme` of `yaml`, with the comments after what is in it; none without it.
fn theme_lines(yaml: &str) -> Option<Range<usize>> {
    let lines: Vec<&str> = yaml.lines().collect();
    let starts = |line: &&str| line.starts_with("theme:") || line.starts_with("\"theme\":");
    let start = lines.iter().position(starts)?;
    let within = lines[start + 1..].iter().take_while(|line| {
        says_nothing(line) || indent_of(line) > 0 || line.starts_with(['}', ']'])
    });
    Some(start..start + 1 + within.count())
}

/// Every theme, with the values the template has and without them, on every template there is, commented or not.
#[test]
fn every_theme_on_every_template_reads_back() {
    let done = Mutex::new(BTreeMap::<&str, usize>::new());
    on_every(&readable(), |(found, root)| {
        if TemplateText::parse(&found.yaml).is_err() || !root.is_object() {
            return Ok(());
        }
        let kind = match root.get("theme") {
            None => "none",
            Some(Value::String(_)) => "a name",
            Some(Value::Object(_)) => "a map",
            Some(_) => return Ok(()),
        };
        for (how, yaml) in [
            ("", found.yaml.clone()),
            (" commented", commented(&found.yaml)),
        ] {
            for (end, yaml) in both_ends(&yaml) {
                for (base, keep_own) in std::iter::once(None)
                    .chain(THEMES.map(Some))
                    .flat_map(|base| [(base, true), (base, false)])
                {
                    let change = [theme(base, keep_own)];
                    let name = format!("{}{how} ({end}), {change:?}", found.name());
                    let languages = EditLanguages::default();
                    let text = edited(&Revision::new(&yaml), &change, &languages)
                        .map_err(|error| format!("{name}: {error:?}"))?;
                    let read = strict_yaml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
                    let mut expected = root.clone();
                    expect(&mut expected, &change[0], None);
                    if let Some(why) = difference("", &expected, &read) {
                        return Err(format!("{name}: {why}"));
                    }
                    let whole = |text: &str| texts(&comments(text), true);
                    if whole(&yaml) != whole(&text) {
                        return Err(format!(
                            "{name}: a comment is lost, new or in another place\n{text}"
                        ));
                    }
                    let bare = text.replace("\r\n", "");
                    if bare.contains('\r') || (end == "CRLF" && bare.contains('\n')) {
                        return Err(format!("{name}: the ends of line are mixed"));
                    }
                    // What is before and after its lines is as it was.
                    let was: Vec<&str> = yaml.split_inclusive('\n').collect();
                    let is: Vec<&str> = text.split_inclusive('\n').collect();
                    let is_right = match theme_lines(&yaml) {
                        Some(lines) => {
                            let rest = was.len() - lines.end;
                            is.len() >= lines.start + rest
                                && was[..lines.start] == is[..lines.start]
                                && was[lines.end..] == is[is.len() - rest..]
                        }
                        None => {
                            let mut left = is.clone();
                            left.retain(|line| !line.starts_with("theme: "));
                            left.concat().trim_end() == yaml.trim_end()
                        }
                    };
                    if !is_right {
                        return Err(format!("{name}: another line changed\n{text}"));
                    }
                    *done.lock().unwrap().entry(kind).or_default() += 1;
                }
            }
        }
        Ok(())
    });
    let done = done.into_inner().unwrap();
    for (kind, least) in [("none", 8000), ("a name", 300), ("a map", 800)] {
        let times = done.get(kind).copied().unwrap_or_default();
        assert!(times >= least, "{kind}: only {times} of {done:?}");
    }
}

/// The values are those the loader puts over the theme: with it, they make the one of the panel.
#[test]
fn the_own_values_are_read_as_the_panel_reads_them() {
    let source = FsTemplateSource::new(ActionCatalog::default()).unwrap();
    let catalog = embedded_catalog().unwrap();
    let written = WRITTEN.map(|(lines, ..)| (lines.to_string(), with_theme(lines)));
    let of_the_repository = that_load()
        .into_iter()
        .map(|found| (found.name(), found.yaml));
    let mut with_some = 0;
    for (name, yaml) in written.into_iter().chain(of_the_repository) {
        let doc = read(&yaml);
        let (base, theme) = source.map_theme(doc.get("theme")).unwrap();
        let own = own_values(&yaml).unwrap_or_else(|error| panic!("{name}: {error}"));
        with_some += usize::from(!own.is_empty());
        let base = base.unwrap_or_else(plinth_domain::theme::ThemeName::default_name);
        assert_eq!(
            catalog.resolve_with(&base, own.clone()).unwrap(),
            theme,
            "{name}"
        );
        let opened = opened_in(&yaml, "en").theme;
        assert_eq!(opened.own, own.len(), "{name}");
    }
    assert!(with_some >= 7, "only {with_some}");
}

/// Those that no template could have are an error, and so is what is no template.
#[test]
fn own_values_that_cannot_be_are_told() {
    for wrong in [
        "theme: { color.button.nope: \"#7a1f2b\" }",
        "theme: { color.quit.background: \"#7a1f2b\" }",
        "theme: { color.button.background.rest: \"#fff\" }",
        "theme: { base: arte, size.button.radius: 12 }",
        "theme: [",
    ] {
        assert!(own_values(&with_theme(wrong)).is_err(), "{wrong}");
    }
}

// --- The backgrounds ---

const NEW: &str = "images/b.png";

fn background(of: &BackgroundOf, image: Option<Picture>) -> Change {
    Change::Background {
        of: of.clone(),
        image,
    }
}

/// The places a background has in [`backed`]: behind the whole panel, behind every page, behind the page `main` and
/// behind a page of a folder.
fn behind_what() -> [BackgroundOf; 4] {
    [
        BackgroundOf::Panel,
        BackgroundOf::EveryPage,
        BackgroundOf::Page(page(None, "main")),
        BackgroundOf::Page(page(Some("tools"), "main")),
    ]
}

/// The ways a background is written, with `F` for the name of its field; its picture is `images/a.png`.
const BACKGROUNDS: [&str; 7] = [
    "F: { image: \"images/a.png\" }",
    "F:   { image:   'images/a.png' }   # the stone",
    "F:\n  image: images/a.png",
    "F:   # behind\n  # Of the old one.\n  image:   'images/a.png'   # the stone",
    "\"F\": { \"image\": \"images/a.png\" }",
    "F: {\n  image: \"images/a.png\",  # the stone\n}",
    "F: {image: images/a.png}",
];

/// How `images/a.png` is written in `lines`, quotes and all.
fn as_written(lines: &str) -> &'static str {
    ["\"images/a.png\"", "'images/a.png'", "images/a.png"]
        .into_iter()
        .find(|one| lines.contains(one))
        .unwrap()
}

/// A template with each of `lines` as the background of the place of [`behind_what`] it is of, between comments of its
/// author; nothing for one that has none.
fn backed(lines: [&str; 4]) -> String {
    let at = |lines: &str, field: &str, indent: usize| -> String {
        let lines = lines.replace('F', field);
        let lines = lines.lines().map(|line| format!("{:indent$}{line}\n", ""));
        lines.collect()
    };
    let [panel, every, main, inside] = lines;
    format!(
        r##"schema_version: "1"
# Made by hand.
metadata: {{ game: 'Game', version: "1", author: "me" }}   # mine
# What is behind.
{}{}# What it has.
pages:
  - id: main   # the first
{}    # Its buttons.
    components:
      - {{ id: map, position: {{ row: 0, col: 0 }}, keys:   "m", label: 'Map' }}  # as in the game
  - id: more
    components:
      - {{ id: run, position: {{ row: 0, col: 0 }}, hold: "w", label: "Run" }}
folders:
  - id: tools
    name: 'Tools'
    pages:
      - id: main
{}        components:
          - {{ id: back, position: {{ row: 0, col: 0 }}, action: "app.back", label: "Back" }}
sidebar:
  default_side: right
  components:
    - {{ id: open_tools, position: {{ row: 0, col: 0 }}, action: "app.open_folder:tools", label: "Tools" }}
"##,
        at(panel, "panel_background", 0),
        at(every, "background", 0),
        at(main, "background", 4),
        at(inside, "background", 8),
    )
}

/// [`backed`] with `lines` only at the place `n`, and nothing or something else in the others.
fn backed_at(n: usize, lines: &str, others: bool) -> String {
    let mut all = match others {
        true => [
            "F: { image: 'o/panel.png' }  # 1",
            "F: { image: o/every.png }  # 2",
            "F:\n  image: \"o/main.png\"",
            "F: { image: \"o/in.png\" }  # 4",
        ],
        false => [""; 4],
    };
    all[n] = lines;
    backed(all)
}

/// What a draft has at each place of [`behind_what`].
fn backgrounds_of(template: &EditTemplate) -> [Option<Picture>; 4] {
    let of = |place: Place| {
        let mut pages = template.pages.iter();
        pages
            .find(|page| page.place == place)
            .unwrap()
            .background
            .clone()
    };
    [
        template.panel_background.clone(),
        template.background.clone(),
        of(page(None, "main")),
        of(page(Some("tools"), "main")),
    ]
}

fn put_backgrounds(template: &mut EditTemplate, all: [Option<Picture>; 4]) {
    let [panel, every, main, inside] = all;
    template.panel_background = panel;
    template.background = every;
    for (place, image) in [
        (page(None, "main"), main),
        (page(Some("tools"), "main"), inside),
    ] {
        let mut pages = template.pages.iter_mut();
        pages.find(|page| page.place == place).unwrap().background = image;
    }
}

/// `yaml` as the settings leave it with `image` at the place `n`.
fn with_background(yaml: &str, n: usize, image: Option<Picture>) -> String {
    after(yaml, "en", |draft| {
        let mut all = backgrounds_of(draft);
        all[n] = image;
        put_backgrounds(draft, all);
    })
}

#[test]
fn a_background_is_opened_as_it_is_written() {
    for n in 0..4 {
        for lines in BACKGROUNDS {
            for (end, yaml) in both_ends(&backed_at(n, lines, false)) {
                let mut wanted = [None, None, None, None];
                wanted[n] = file("images/a.png");
                let read = opened_in(&yaml, "en");
                assert_eq!(backgrounds_of(&read), wanted, "{lines} at {n} ({end})");
                // No other page has it: they only show that of the template.
                let more = read
                    .pages
                    .iter()
                    .find(|one| one.place == page(None, "more"));
                assert_eq!(more.unwrap().background, None);
            }
        }
    }
    let all = opened_in(&backed_at(0, BACKGROUNDS[0], true), "en");
    let wanted = ["images/a.png", "o/every.png", "o/main.png", "o/in.png"];
    assert_eq!(backgrounds_of(&all), wanted.map(file));
}

/// The path of its picture and nothing else: not its quotes, but for its own, nor what is said beside it.
#[test]
fn only_the_picture_of_a_background_changes_in_the_file() {
    for n in 0..4 {
        for lines in BACKGROUNDS {
            for others in [false, true] {
                let yaml = backed_at(n, lines, others);
                let changed = once(&yaml, as_written(lines), &format!("\"{NEW}\""));
                for (end, yaml, wanted) in ends_of(&yaml, &changed) {
                    let text = with_background(&yaml, n, file(NEW));
                    is_whole(&text, &wanted, &format!("{lines} at {n} ({end})"));
                    // The one it has already writes nothing, however it is written.
                    assert_eq!(with_background(&yaml, n, file("images/a.png")), yaml);
                }
            }
        }
    }
}

/// All of it goes, and nothing else. What is said in a line of its own stays: it may say more than that.
#[test]
fn a_background_that_is_taken_away_takes_its_lines() {
    for n in 0..4 {
        for lines in BACKGROUNDS {
            for others in [false, true] {
                let (yaml, bare) = (backed_at(n, lines, others), backed_at(n, "", others));
                for (end, yaml, bare) in ends_of(&yaml, &bare) {
                    let what = format!("{lines} at {n} ({end})");
                    let text = with_background(&yaml, n, None);
                    let said = "# Of the old one.";
                    assert_eq!(text.contains(said), lines.contains(said), "{what}");
                    let left = without_lines(&text, &[said]);
                    is_whole(&left, &bare, &what);
                }
            }
        }
    }
}

/// What `text` has that `yaml` has not, which is all together.
fn put_in<'a>(yaml: &str, text: &'a str) -> &'a str {
    let is_same = |(a, b): &(char, char)| a == b;
    let before = yaml.chars().zip(text.chars()).take_while(is_same);
    let before: usize = before.map(|(c, _)| c.len_utf8()).sum();
    let added = text.len() - yaml.len();
    // What is added can end as what is before it does.
    let start = (0..=before).rev().find(|at| {
        yaml.is_char_boundary(*at)
            && text.is_char_boundary(at + added)
            && text[at + added..] == yaml[*at..]
    });
    let start = start.unwrap_or_else(|| panic!("more than that has changed:\n{text}"));
    &text[start..start + added]
}

/// Where there is none it is written in lines of its own, and all the others are as they were. Taken away again, it is
/// the file it was.
#[test]
fn a_new_background_only_adds_its_lines() {
    for n in 0..4 {
        for others in [false, true] {
            for (end, yaml) in both_ends(&backed_at(n, "", others)) {
                let text = with_background(&yaml, n, file(NEW));
                let what = format!("at {n}, {others} ({end})\n{text}");
                let added = put_in(&yaml, &text);
                assert_eq!(added.matches(NEW).count(), 1, "{what}");
                assert_eq!(added.matches("background").count(), 1, "{what}");
                assert!(!added.contains('#'), "{what}");
                let bare = text.replace("\r\n", "");
                assert!(
                    !bare.contains('\r') && !(end == "CRLF" && bare.contains('\n')),
                    "{what}"
                );
                assert_eq!(with_background(&text, n, None), yaml, "{what}");
            }
        }
    }
}

/// From any of what the four places can have to any other: 81 ways each, with every pair of them.
#[test]
fn every_background_reads_back() {
    let news = [None, file("images/a.png"), file(NEW)];
    let every: Vec<[Option<Picture>; 4]> = (0..81)
        .map(|n: usize| [0, 1, 2, 3].map(|at| news[n / 3usize.pow(at) % 3].clone()))
        .collect();
    let bare = backed([""; 4]);
    on_every(&every, |from| {
        for yaml in both_ends(&bare).map(|(_, yaml)| yaml) {
            let was = after(&yaml, "en", |draft| put_backgrounds(draft, from.clone()));
            assert_eq!(&backgrounds_of(&opened_in(&was, "en")), from);
            for to in &every {
                let text = after(&was, "en", |draft| put_backgrounds(draft, to.clone()));
                let read = opened_in(&text, "en");
                assert_eq!(&backgrounds_of(&read), to, "from {from:?}");
                // It is what the panel would read too.
                let doc = read_backgrounds(&text);
                let wanted = to.clone().map(|picture| match picture {
                    Some(Picture::File(path)) => json!({ "image": path }),
                    _ => Value::Null,
                });
                assert_eq!(doc, wanted, "from {from:?}");
            }
        }
        Ok(())
    });
}

/// The backgrounds of `yaml` as they are in the file, in the order of [`behind_what`].
fn read_backgrounds(yaml: &str) -> [Value; 4] {
    let doc = read(yaml);
    [
        doc["panel_background"].clone(),
        doc["background"].clone(),
        doc["pages"][0]["background"].clone(),
        doc["folders"][0]["pages"][0]["background"].clone(),
    ]
}

#[test]
fn moving_it_leaves_one() {
    for (from, to) in [(0, 1), (1, 0)] {
        for lines in BACKGROUNDS {
            let bare = backed([""; 4]);
            for (end, yaml, bare) in ends_of(&backed_at(from, lines, false), &bare) {
                let what = format!("{lines} from {from} ({end})");
                let move_it = |yaml: &str| {
                    after(yaml, "en", |draft| {
                        let mut all = backgrounds_of(draft);
                        all.swap(0, 1);
                        put_backgrounds(draft, all);
                    })
                };
                let text = move_it(&yaml);
                let mut wanted = [Value::Null, Value::Null, Value::Null, Value::Null];
                wanted[to] = json!({ "image": "images/a.png" });
                assert_eq!(read_backgrounds(&text), wanted, "{what}\n{text}");
                // Only it: the rest of the file is that of one without any.
                let without = without_lines(&text, &["# Of the old one."]);
                let added = put_in(&bare, &without);
                assert_eq!(added.matches("images/a.png").count(), 1, "{what}\n{text}");
                assert_eq!(
                    text.contains("# Of the old one."),
                    lines.contains("# Of the old one.")
                );
                // And back, there is one still.
                let mut back = [Value::Null, Value::Null, Value::Null, Value::Null];
                back[from] = json!({ "image": "images/a.png" });
                assert_eq!(read_backgrounds(&move_it(&text)), back, "{what}");
            }
        }
    }
}

#[test]
fn one_of_two_changes_alone() {
    // The same picture in both, so that only its place tells one from the other.
    for lines in BACKGROUNDS {
        for (n, other) in [(0, 1), (1, 0), (2, 1), (1, 2), (3, 2), (2, 0)] {
            let mut both = [""; 4];
            (both[n], both[other]) = (lines, lines);
            let mut alone = [""; 4];
            alone[other] = lines;
            let new = lines.replace(as_written(lines), &format!("\"{NEW}\""));
            let mut changed = both;
            changed[n] = &new;
            for (end, yaml, wanted) in ends_of(&backed(both), &backed(changed)) {
                let what = format!("{lines} at {n} and {other} ({end})");
                is_whole(&with_background(&yaml, n, file(NEW)), &wanted, &what);
            }
            if lines.contains("# Of the old one.") {
                continue;
            }
            for (end, yaml, wanted) in ends_of(&backed(both), &backed(alone)) {
                let what = format!("without {lines} at {n} and {other} ({end})");
                is_whole(&with_background(&yaml, n, None), &wanted, &what);
            }
        }
    }
}

/// Checks that `yaml`, which says `root`, says it with `all` once they are done, that each comment in a line of its own
/// is where it was, and that no end of line is another one.
fn is_all_that_changes(name: &str, yaml: &str, root: &Value, all: &[Change]) -> Result<(), String> {
    let name = format!("{name}, {all:?}");
    let text = edited(&Revision::new(yaml), all, &EditLanguages::default())
        .map_err(|error| format!("{name}: {error:?}"))?;
    let mut expected = root.clone();
    for change in all {
        expect(&mut expected, change, None);
    }
    if let Some(why) = difference("", &expected, &read(&text)) {
        return Err(format!("{name}: {why}"));
    }
    let whole = |text: &str| texts(&comments(text), true);
    if whole(yaml) != whole(&text) {
        return Err(format!(
            "{name}: a comment is lost, new or in another place\n{text}"
        ));
    }
    let bare = text.replace("\r\n", "");
    if bare.contains('\r') || (yaml.contains('\r') && bare.contains('\n')) {
        return Err(format!("{name}: the ends of line are mixed"));
    }
    Ok(())
}

/// Every place of every template there is, commented or not: put, changed for another one and taken away.
#[test]
fn a_background_goes_in_every_template() {
    let done = AtomicUsize::new(0);
    on_every(&readable(), |(found, root)| {
        if TemplateText::parse(&found.yaml).is_err() || !root["pages"].is_array() {
            return Ok(());
        }
        let pages = places(root).into_iter().map(|(place, _)| place);
        let pages = pages.filter(|place| *place != Place::Sidebar);
        let mut all = vec![BackgroundOf::Panel, BackgroundOf::EveryPage];
        all.extend(pages.map(BackgroundOf::Page));
        for (how, yaml) in [
            ("", found.yaml.clone()),
            (" commented", commented(&found.yaml)),
        ] {
            for (end, yaml) in both_ends(&yaml) {
                let name = format!("{}{how} ({end})", found.name());
                for image in [file("images/a.png"), None] {
                    let each = all.iter().map(|of| background(of, image.clone()));
                    let each: Vec<Change> = each.collect();
                    let alone = each.iter().map(std::slice::from_ref);
                    for some in alone.chain([&each[..]]) {
                        is_all_that_changes(&name, &yaml, root, some)?;
                    }
                    done.fetch_add(each.len(), Ordering::SeqCst);
                }
            }
        }
        Ok(())
    });
    let done = done.into_inner();
    assert!(done > 3_000, "only {done}");
}

/// One Plinth brings by its name is an icon, and no template with it as a background loads; one that is not a file yet
/// cannot be written; and the sidebar, or a page that is not there, has none.
#[test]
fn a_background_that_cannot_be_written_is_told() {
    let languages = EditLanguages::default();
    let yaml = backed_at(1, BACKGROUNDS[3], false);
    let refused = |change: Change| edited(&Revision::new(&yaml), &[change], &languages).err();
    for of in behind_what() {
        for picture in [Picture::Named("lucide:map".into()), Picture::New(7)] {
            let why = refused(background(&of, Some(picture.clone())));
            assert_eq!(
                why,
                Some(EditError::NotWhatWasAsked),
                "{picture:?} at {of:?}"
            );
        }
    }
    for place in [
        Place::Sidebar,
        page(None, "gone"),
        page(Some("gone"), "main"),
        page(Some("tools"), "more"),
    ] {
        for image in [file(NEW), None] {
            let why = refused(background(&BackgroundOf::Page(place.clone()), image));
            assert_eq!(why, Some(EditError::NotWhatWasAsked), "{place:?}");
        }
    }
}

/// A page that is made with a background has it, in the root and in a folder, and it is the only one that does.
#[test]
fn a_new_page_has_its_background() {
    for folder in [None, Some("tools")] {
        let place = page(folder, "page_1");
        for (end, yaml) in both_ends(&backed([""; 4])) {
            let text = after(&yaml, "en", |draft| {
                let mut new = new_page(place.clone(), Some("Fishing"), 2, 3);
                new.background = file(NEW);
                // At the end of those of its place.
                let last = draft
                    .pages
                    .iter()
                    .rposition(|page| folder_of(&page.place) == folder);
                draft.pages.insert(last.unwrap() + 1, new);
                let mut one = small_button("button_1", place.clone(), cell(0, 0));
                one.tap = Some(EditAction::App("app.home".into()));
                draft.buttons.push(one);
            });
            let new = page_read(&text, "en", &place);
            assert_eq!(new.background, file(NEW), "{folder:?} ({end})\n{text}");
            assert_eq!((new.rows, new.cols), (2, 3));
            assert_eq!(text.matches(NEW).count(), 1);
            assert_eq!(
                backgrounds_of(&opened_in(&text, "en")),
                [None, None, None, None]
            );
        }
    }
}

/// With the page go its lines, and with the folder those of its pages; those of the others stay.
#[test]
fn the_background_of_a_page_goes_with_it() {
    let yaml = backed([
        "F: { image: p.png }",
        "F: { image: e.png }",
        BACKGROUNDS[3],
        "F:\n  image: 'in.png'",
    ]);
    for (end, yaml) in both_ends(&yaml) {
        let text = after(&yaml, "en", |draft| {
            draft.pages.retain(|one| one.place != page(None, "main"));
            draft.buttons.retain(|one| one.place != page(None, "main"));
        });
        assert!(!text.contains("images/a.png"), "{end}\n{text}");
        let doc = read(&text);
        assert_eq!(doc["pages"][0]["id"], "more");
        assert_eq!(doc["background"]["image"], "e.png");
        assert_eq!(doc["panel_background"]["image"], "p.png");
        assert_eq!(
            doc["folders"][0]["pages"][0]["background"]["image"],
            "in.png"
        );
        // And the pages in another order take each its own.
        let text = after(&yaml, "en", |draft| draft.pages.swap(0, 1));
        let doc = read(&text);
        assert_eq!(doc["pages"][0].get("background"), None);
        assert_eq!(doc["pages"][1]["background"]["image"], "images/a.png");
    }
}

/// A comma after the last thing between braces of several lines, with a comment or not: all of them go, and no brace is
/// left behind.
#[test]
fn a_theme_with_a_comma_at_its_end_goes_whole() {
    let own = "\n  size.button.radius: '12px',";
    for comment in ["", "  # the frames"] {
        for own in ["", own] {
            let was = format!("theme: {{{own}\n  base: 'arte',{comment}\n}}  # mine");
            becomes(&was, None, false, "");
            becomes(&was, Some("neon"), false, "theme: \"neon\"  # mine");
        }
        let was = format!("theme: {{{own}\n  base: 'arte',{comment}\n}}");
        let is = was.replace("'arte'", "\"neon\"");
        becomes(&was, Some("neon"), true, &is);
    }
}

/// The same where a line in braces ends with a comma, as a list of several lines often does.
#[test]
fn the_on_state_goes_away_from_a_button_that_ends_with_a_comma() {
    let its = r#"action: "app.toggle_mouse_guard""#;
    let yaml = once(TOGGLED, &format!("{its}\n"), &format!("{its},\n"));
    let in_line = once(&yaml, r#"label: "Lock" }"#, r#"label: "Lock", }"#);
    for (end, yaml) in both_ends(&in_line) {
        for id in ["page_mouse", "lock"] {
            let text = changed(&yaml, &all_of_on(id)[..6], None);
            assert_eq!(loads(&text), Ok(()), "{text}");
            assert_eq!(
                changed(&text, &[states(id, false)], None),
                yaml,
                "{id}, {end}"
            );
        }
    }
}

/// One written by hand that shows itself in no state yet has one, and it goes with all it had.
#[test]
fn a_lock_that_already_shows_itself_takes_the_state() {
    let shows = r#"label: "Lock", show: { source: self.toggle } }"#;
    let at_the_end = TOGGLED.rfind(r#"label: "Lock" }"#).unwrap();
    let yaml = format!("{}{shows}\n", &TOGGLED[..at_the_end]);
    assert_eq!(loads(&yaml), Ok(()));
    for (_, yaml) in both_ends(&yaml) {
        let text = changed(
            &yaml,
            &[states("lock", true), tone("lock", Some(0), Some("info"))],
            None,
        );
        assert_eq!(loads(&text), Ok(()), "{text}");
        assert_eq!(
            button(&mut read(&text), "lock")["show"],
            json!({ "source": "self.toggle", "states": [{ "value": "on", "tone": "info" }] })
        );
        let gone = changed(&text, &[states("lock", false)], None);
        assert_eq!(button(&mut read(&gone), "lock").get("show"), None);
        assert_eq!(loads(&gone), Ok(()), "{gone}");
    }
    let nowhere = edited(
        &Revision::new(TOGGLED),
        &[states("gone", true)],
        &EditLanguages::default(),
    );
    assert_eq!(nowhere.err(), Some(EditError::NotWhatWasAsked));
}

/// A new one of the two can have how it is while it is on before it is saved, and nothing more of states.
#[test]
fn a_new_lock_is_written_with_its_on_state() {
    let face = |value: &str| EditFace {
        value: value.into(),
        label: Some("Locked".into()),
        label_language: None,
        tap: None,
        look: Look {
            icon: named("lucide:lock"),
            image: file("img/on.png"),
            tone: Some("warning".into()),
            style: BTreeMap::from([(BORDER.into(), "#80808080".into())]),
            ..Look::default()
        },
    };
    let new = |action: &str, faces: Vec<EditFace>| EditButton {
        tap: Some(EditAction::App(action.into())),
        shows: !faces.is_empty(),
        faces,
        ..new_button("button_1", page(None, "main"))
    };
    let languages = EditLanguages::default();
    let added =
        |button: EditButton| edited(&Revision::new(TOGGLED), &[Change::Add(button)], &languages);
    for action in ["app.toggle_lock", "app.toggle_mouse_guard"] {
        let text = added(new(action, vec![face("on")])).unwrap();
        let written = button(&mut read(&text), "button_1").clone();
        assert_eq!(written["action"], action);
        assert_eq!(
            written["show"],
            json!({ "source": "self.toggle", "states": [{
                "value": "on",
                "label": "Locked",
                "icon": "lucide:lock",
                "image": "img/on.png",
                "tone": "warning",
                "style": { BORDER: "#80808080" },
            }] }),
            "{text}"
        );
        // An empty name is one of its own.
        let mut mute = face("on");
        mute.label = Some(String::new());
        mute.look = Look::default();
        let text = added(new(action, vec![mute])).unwrap();
        assert_eq!(
            button(&mut read(&text), "button_1")["show"]["states"][0],
            json!({ "value": "on", "label": "" })
        );
        // Without one, nothing is said of it.
        let text = added(new(action, vec![])).unwrap();
        assert_eq!(button(&mut read(&text), "button_1").get("show"), None);
        assert_eq!(loads(&text), Ok(()), "{text}");
    }

    let tapping = EditFace {
        tap: Some(keys("x")),
        ..face("on")
    };
    let told = EditFace {
        label_language: Some(tag("es")),
        ..face("on")
    };
    let lock = |faces| new("app.toggle_lock", faces);
    let mut counts = lock(vec![face("on")]);
    counts.tap = Some(keys("x"));
    for (what, button) in [
        ("off", lock(vec![face("off")])),
        ("both", lock(vec![face("on"), face("off")])),
        ("on twice", lock(vec![face("on"), face("on")])),
        ("a tap in it", lock(vec![tapping])),
        ("a name in a language", lock(vec![told])),
        ("of a button that counts its taps", counts),
        ("of one that quits", new("app.quit", vec![face("on")])),
    ] {
        assert_eq!(added(button).err(), Some(EditError::OriginalGone), "{what}");
    }
    // A picture that is no file yet.
    let mut unsaved = face("on");
    unsaved.look.image = Some(Picture::New(7));
    assert_eq!(
        added(lock(vec![unsaved])).err(),
        Some(EditError::NotWhatWasAsked)
    );
}

/// The last one of its line, before a comma that ends it: that comma stays, with what is beside it.
#[test]
fn a_field_that_ends_its_line_goes_without_leaving_a_space() {
    let its = "action: \"app.toggle_mouse_guard\"\n";
    let with = |end: &str| {
        let written = format!("action: \"app.toggle_mouse_guard\", tone: info{end}\n");
        let left = format!("action: \"app.toggle_mouse_guard\"{end}\n");
        (once(TOGGLED, its, &written), once(TOGGLED, its, &left))
    };
    for end in ["", ",", ",  # beside it", "  # beside it"] {
        let (yaml, wanted) = with(end);
        for ((_, yaml), (_, wanted)) in both_ends(&yaml).into_iter().zip(both_ends(&wanted)) {
            assert_eq!(
                changed(&yaml, &[tone("page_mouse", None, None)], None),
                wanted,
                "{end:?}"
            );
        }
    }
}

// --- A button with a widget ---

const WITH_A_WIDGET: &str = r#"schema_version: "1"
metadata: { game: "Windows", version: "1", author: "me" }
pages:
  - id: main
    components:
      # The load of the computer.
      - id: cpu
        position: { row: 0, col: 0 }
        label: "CPU"
        keys: "ctrl+shift+esc"
        widget:            # the radar
          name: performance-meter
          params: { measure: cpu }   # and not the memory
          hide_value: true
      - { id: ram, position: { row: 0, col: 1 }, label: "RAM", widget: { name: performance-meter, look: radar, params: { measure: memory } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

/// The editor does not show it yet: whatever else is changed, it stays as it is
/// written, and a copy of the button has it too.
#[test]
fn a_widget_stays_as_it_is_written_when_its_button_changes() {
    let languages = EditLanguages::default();
    let package = TemplatePackage::single_file(WITH_A_WIDGET);
    let opened = open(&package, &languages).unwrap();
    assert_eq!(opened.read_only, None);
    let before = opened.template;
    let mut draft = before.clone();
    {
        let of = |id: &str| draft.buttons.iter().position(|one| one.id == id).unwrap();
        let (cpu, ram) = (of("cpu"), of("ram"));
        // It shows something, so it may have no tap.
        assert!(draft.buttons[cpu].shows && draft.buttons[ram].shows);
        draft.buttons[cpu].label = "Load".into();
        draft.buttons[cpu].tap = None;
        draft.buttons[cpu].cell.col = 3;
        draft.buttons[cpu].look.tone = Some("success".into());
        draft.buttons[ram].tap = Some(keys("m"));
        draft.buttons[ram].long_press = Some(keys("a"));
        let mut copy = draft.buttons[cpu].clone();
        copy.id = "cpu_2".into();
        copy.copy_of = Some("cpu".into());
        copy.cell.col = 4;
        draft.buttons.push(copy);
    }

    let text = edited(&opened.revision, &changes(&before, &draft), &languages).unwrap();

    let was = strict_yaml::from_str(WITH_A_WIDGET).unwrap();
    let is = strict_yaml::from_str(&text).unwrap();
    let widget = |root: &Value, at: usize| root["pages"][0]["components"][at]["widget"].clone();
    assert_eq!(widget(&is, 0), widget(&was, 0));
    assert_eq!(widget(&is, 1), widget(&was, 1));
    assert_eq!(widget(&is, 2), widget(&was, 0));
    for comment in ["# the radar", "# and not the memory"] {
        assert!(text.contains(comment), "{text}");
    }
    let source = FsTemplateSource::new(ActionCatalog::from_actions([])).unwrap();
    let loaded = source.load_package(&TemplatePackage::single_file(text.clone()));
    let loaded = loaded.unwrap_or_else(|e| panic!("{e}\n{text}"));
    let page = loaded.pages()[0].components();
    assert!(page.iter().all(|button| button.widget.is_some()), "{text}");
}

/// Once it is not in the file, the editor writes it again with its widget; and where it
/// does not know all that it had, it is told and not written.
#[test]
fn a_button_with_a_widget_is_never_written_without_it() {
    let languages = EditLanguages::default();
    let package = TemplatePackage::single_file(WITH_A_WIDGET);
    let opened = open(&package, &languages).unwrap();
    let ram = opened.template.buttons.iter().find(|one| one.id == "ram");
    let again = EditButton {
        id: "again".into(),
        cell: Cell {
            col: 5,
            ..ram.unwrap().cell
        },
        ..ram.unwrap().clone()
    };
    let add = |button: &EditButton| {
        let change = Change::Add(button.clone());
        edited(&opened.revision, &[change], &languages)
    };
    let root = strict_yaml::from_str(&add(&again).unwrap()).unwrap();
    let all = &root["pages"][0]["components"];
    assert!(all[2]["widget"].is_object());
    assert_eq!(all[2]["widget"], all[1]["widget"]);

    let translated = EditButton {
        label_language: Some(LanguageTag::english()),
        ..again
    };
    assert_eq!(add(&translated), Err(EditError::OriginalGone));
}

/// C10: over a picture nothing of a drawing is measured, and the editor says so of
/// any button that has one: it is told of it with a widget too.
#[test]
fn a_widget_over_a_picture_is_opened_with_its_picture() {
    let pictured = WITH_A_WIDGET.replace(r#"keys: "ctrl+shift+esc""#, r#"image: "img/glass.webp""#);
    let package = TemplatePackage::single_file(&pictured);
    let opened = open(&package, &EditLanguages::default()).unwrap();
    let of = |id: &str| {
        let button = opened.template.buttons.iter().find(|one| one.id == id);
        button.unwrap().look.image.clone()
    };
    assert_eq!(of("cpu"), Some(Picture::File("img/glass.webp".into())));
    assert_eq!(of("ram"), None);
}
