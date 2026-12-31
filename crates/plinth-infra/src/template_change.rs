//! What each [`Change`] of the editor is in the file of a template: a list of
//! [`Edit`]s, each on one field or one item. The same edits are done on the
//! text (`template_text`) and on its value here, so one can be checked
//! against the other.

use plinth_application::{
    Cell, Change, EditAction, EditButton, EditError, EditGesture, EditStep, Look, Picture, Place,
};
use plinth_domain::LanguageTag;
use serde_json::{json, Map, Value};

use crate::template_text::EditLanguages;

/// A step into a value: a field of a map or an item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seg {
    Key(String),
    Item(usize),
}

impl From<&str> for Seg {
    fn from(key: &str) -> Self {
        Self::Key(key.to_string())
    }
}

impl From<usize> for Seg {
    fn from(index: usize) -> Self {
        Self::Item(index)
    }
}

/// Where a value is in a template, from its root.
pub(crate) type Path = Vec<Seg>;

/// One edit of a template.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    /// The field or the item at the path is this; a field that is not there is
    /// added at the end of its map.
    Set(Path, Value),
    /// The field at the path is another one, in its place.
    Rename(Path, String, Value),
    /// The field or the item goes.
    Remove(Path),
    /// A new item of the list at the path, at this index.
    Insert(Path, usize, Value),
    /// The item goes to the end of the list at the second path.
    Move(Path, Path),
}

/// The fields that say what a gesture does; there is at most one.
pub(crate) const ACTION_FIELDS: [&str; 6] = ["keys", "action", "steps", "hold", "loop", "repeat"];

/// Those an entry of `languages` can have.
const LANGUAGE_FIELDS: [&str; 3] = ["keys", "action", "steps"];

/// `path` and `more` after it.
fn join(path: &[Seg], more: &[&str]) -> Path {
    let mut path = path.to_vec();
    path.extend(more.iter().map(|key| Seg::from(*key)));
    path
}

pub(crate) fn at<'a>(value: &'a Value, path: &[Seg]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, seg| match seg {
        Seg::Key(key) => value.get(key),
        Seg::Item(index) => value.get(index),
    })
}

fn at_mut<'a>(value: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    path.iter().try_fold(value, |value, seg| match seg {
        Seg::Key(key) => value.get_mut(key),
        Seg::Item(index) => value.get_mut(index),
    })
}

impl Edit {
    /// Does it on `doc`; `None` if what it changes is not there.
    pub(crate) fn on_value(&self, doc: &mut Value) -> Option<()> {
        match self {
            Self::Set(path, value) => {
                let (last, parent) = path.split_last()?;
                match (at_mut(doc, parent)?, last) {
                    (Value::Object(map), Seg::Key(key)) => {
                        map.insert(key.clone(), value.clone());
                    }
                    (Value::Array(items), Seg::Item(index)) => {
                        *items.get_mut(*index)? = value.clone();
                    }
                    _ => return None,
                }
            }
            Self::Rename(path, key, value) => {
                Self::Remove(path.clone()).on_value(doc)?;
                let (_, parent) = path.split_last()?;
                at_mut(doc, parent)?
                    .as_object_mut()?
                    .insert(key.clone(), value.clone());
            }
            Self::Remove(path) => {
                let (last, parent) = path.split_last()?;
                match (at_mut(doc, parent)?, last) {
                    (Value::Object(map), Seg::Key(key)) => {
                        map.remove(key)?;
                    }
                    (Value::Array(items), Seg::Item(index)) if *index < items.len() => {
                        items.remove(*index);
                    }
                    _ => return None,
                }
            }
            Self::Insert(path, index, value) => {
                let items = at_mut(doc, path)?.as_array_mut()?;
                if *index > items.len() {
                    return None;
                }
                items.insert(*index, value.clone());
            }
            Self::Move(from, to) => {
                let moved = at(doc, from)?.clone();
                at_mut(doc, to)?.as_array_mut()?.push(moved);
                Self::Remove(from.clone()).on_value(doc)?;
            }
        }
        Some(())
    }
}

/// Every list of buttons of `doc`, with where it is.
pub(crate) fn button_lists(doc: &Value) -> Vec<(Place, Path)> {
    let pages = |value: &Value, base: Path, folder: Option<&str>| -> Vec<(Place, Path)> {
        items(value, "pages")
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let mut path = join(&base, &["pages"]);
                path.push(index.into());
                let place = Place::Page {
                    folder: folder.map(str::to_string),
                    page: text(page, "id").unwrap_or_default(),
                };
                (place, join(&path, &["components"]))
            })
            .collect()
    };
    let mut all = pages(doc, Vec::new(), None);
    for (index, folder) in items(doc, "folders").iter().enumerate() {
        let id = text(folder, "id").unwrap_or_default();
        let base = vec![Seg::from("folders"), index.into()];
        all.extend(pages(folder, base, Some(&id)));
    }
    all.push((
        Place::Sidebar,
        vec![Seg::from("sidebar"), Seg::from("components")],
    ));
    all
}

pub(crate) fn items<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub(crate) fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field).and_then(Value::as_str).map(str::to_string)
}

fn list_of(doc: &Value, place: &Place) -> Option<Path> {
    button_lists(doc)
        .into_iter()
        .find_map(|(of, path)| (of == *place).then_some(path))
}

fn button_of(doc: &Value, id: &str) -> Option<(Place, Path)> {
    button_lists(doc).into_iter().find_map(|(place, mut path)| {
        let index = at(doc, &path)?
            .as_array()?
            .iter()
            .position(|button| button.get("id").and_then(Value::as_str) == Some(id))?;
        path.push(index.into());
        Some((place, path))
    })
}

/// Where what the button `id` shows and sends is: its own, or that of its state
/// `face`. `None` if there is no such button or state.
fn holder_of(doc: &Value, id: &str, face: Option<usize>) -> Option<Path> {
    let (_, mut path) = button_of(doc, id)?;
    if let Some(face) = face {
        path = join(&path, &["show", "states"]);
        path.push(face.into());
        at(doc, &path)?;
    }
    Some(path)
}

/// The edit that puts `button` at the end of the list of `place`.
fn added(doc: &Value, place: &Place, button: Value) -> Option<Edit> {
    let list = list_of(doc, place)?;
    Some(match at(doc, &list).and_then(Value::as_array) {
        Some(items) => Edit::Insert(list, items.len(), button),
        None => Edit::Set(list, Value::Array(vec![button])),
    })
}

/// The edits that take away, once `changes` are done on `doc`, what a button
/// can only have with what it did before: `stop_on_key`, which goes with a
/// `hold` of any of its gestures.
pub(crate) fn left_over(doc: &Value, changes: &[Change]) -> Vec<Edit> {
    let mut edits: Vec<Edit> = Vec::new();
    for change in changes {
        let Change::Action { id, .. } = change else {
            continue;
        };
        let Some((_, path)) = button_of(doc, id) else {
            continue;
        };
        let holds = [&[][..], &["long_press"], &["double_tap"]]
            .iter()
            .any(|gesture| at(doc, &join(&join(&path, gesture), &["hold"])).is_some());
        let edit = Edit::Remove(join(&path, &["stop_on_key"]));
        let is_there = at(doc, &join(&path, &["stop_on_key"])).is_some();
        if is_there && !holds && !edits.contains(&edit) {
            edits.push(edit);
        }
    }
    edits
}

/// The edits that do `change` on `doc`. One that names what is not there
/// cannot be done.
pub(crate) fn plan(
    doc: &Value,
    change: &Change,
    languages: &EditLanguages,
) -> Result<Vec<Edit>, EditError> {
    let edits = match change {
        Change::Action {
            id,
            face,
            gesture,
            action,
        } => holder_of(doc, id, *face)
            // The other gestures of a state are those of the button.
            .filter(|_| face.is_none() || *gesture == EditGesture::Tap)
            .map(|holder| {
                let keys = languages.keys.as_ref();
                action_edits(doc, &holder, *gesture, action.as_ref(), keys)
            }),
        Change::Label {
            id,
            face,
            text: Some(text),
            language,
        } => holder_of(doc, id, *face)
            .map(|holder| label_edits(doc, &holder, text, language.as_ref())),
        // A button without a name has no other to go back to.
        Change::Label { face: None, .. } => None,
        Change::Label { id, face, .. } => {
            holder_of(doc, id, *face).map(|holder| without_label(doc, holder))
        }
        Change::Cell { id, place, cell } => button_of(doc, id).and_then(|(from, path)| {
            let mut edits = Vec::new();
            for (field, value) in [
                ("row", cell.row),
                ("col", cell.col),
                ("row_span", cell.row_span),
                ("col_span", cell.col_span),
            ] {
                let at_field = join(&path, &["position", field]);
                let was = at(doc, &at_field).cloned();
                let default = field.ends_with("span").then(|| json!(1));
                if was.or(default) != Some(json!(value)) {
                    edits.push(Edit::Set(at_field, json!(value)));
                }
            }
            if from != *place {
                edits.push(Edit::Move(path, list_of(doc, place)?));
            }
            Some(edits)
        }),
        // It has more than what is written of a new one.
        Change::Add(button) if !is_new(button) => return Err(EditError::OriginalGone),
        Change::Add(button) => button_value(button)
            .and_then(|value| added(doc, &button.place, value))
            .map(|edit| vec![edit]),
        Change::Icon { id, face, icon } => picture_edits(doc, id, *face, "icon", icon.as_ref()),
        Change::Image { id, face, image } => picture_edits(doc, id, *face, "image", image.as_ref()),
        Change::States { id, on } => button_of(doc, id)
            .map(|(_, path)| field_edits(doc, path, "show", on.then(|| on_value(json!({}))))),
        Change::HideLabel { id, hidden } => button_of(doc, id)
            .map(|(_, path)| field_edits(doc, path, "hide_label", hidden.then(|| json!(true)))),
        Change::Tone { id, face, tone } => holder_of(doc, id, *face).map(|holder| {
            let tone = tone.as_ref().map(|tone| json!(tone));
            field_edits(doc, holder, "tone", tone)
        }),
        Change::Colour {
            id,
            face,
            token,
            colour,
        } => holder_of(doc, id, *face)
            .map(|holder| colour_edits(doc, holder, token, colour.as_deref())),
        Change::Copy {
            from,
            id,
            place,
            cell,
        } => {
            let (_, path) = button_of(doc, from).ok_or(EditError::OriginalGone)?;
            at(doc, &path).cloned().and_then(|mut copy| {
                let fields = copy.as_object_mut()?;
                fields.insert("id".to_string(), json!(id));
                fields.insert("position".to_string(), position_value(*cell));
                Some(vec![added(doc, place, copy)?])
            })
        }
        Change::Remove { id } => button_of(doc, id).map(|(_, path)| vec![Edit::Remove(path)]),
        Change::Grid { place, rows, cols } => list_of(doc, place).map(|mut page| {
            page.pop();
            let grid = json!({ "rows": rows, "cols": cols });
            set_value(doc, join(&page, &["grid"]), grid)
        }),
    };
    edits.ok_or(EditError::NotWhatWasAsked)
}

/// The edits that leave `value` in the field `key` of `holder`, or no such field
/// for `None`.
fn field_edits(doc: &Value, holder: Path, key: &str, value: Option<Value>) -> Vec<Edit> {
    let field = join(&holder, &[key]);
    match value {
        Some(value) => set_value(doc, field, value),
        None if at(doc, &field).is_some() => vec![Edit::Remove(field)],
        None => Vec::new(),
    }
}

/// The edits that leave `picture` in the field `key` of the button `id`, or of its
/// state `face`. `None` if there is no such button or state, or if it is not a
/// file yet.
fn picture_edits(
    doc: &Value,
    id: &str,
    face: Option<usize>,
    key: &str,
    picture: Option<&Picture>,
) -> Option<Vec<Edit>> {
    let holder = holder_of(doc, id, face)?;
    let value = match picture {
        Some(picture) => Some(json!(written(picture)?)),
        None => None,
    };
    Some(field_edits(doc, holder, key, value))
}

/// The edits that give `token` this `colour` in the `style` of `holder`, or take
/// it away for `None`. The last one takes `style` with it, which cannot be empty.
fn colour_edits(doc: &Value, holder: Path, token: &str, colour: Option<&str>) -> Vec<Edit> {
    let style = join(&holder, &["style"]);
    let there = at(doc, &style).and_then(Value::as_object);
    match (there, colour) {
        (None, Some(colour)) => vec![Edit::Set(style, json!({ token: colour }))],
        (Some(there), None) if there.len() == 1 && there.contains_key(token) => {
            vec![Edit::Remove(style)]
        }
        _ => field_edits(doc, style, token, colour.map(|colour| json!(colour))),
    }
}

/// The edits that leave `new` at `path`: only the fields that change, when
/// what is there and `new` are maps with a field in common.
fn set_value(doc: &Value, path: Path, new: Value) -> Vec<Edit> {
    let Some(old) = at(doc, &path) else {
        return vec![Edit::Set(path, new)];
    };
    if *old == new {
        return Vec::new();
    }
    match (old, &new) {
        (Value::Object(old), Value::Object(fields))
            if fields.keys().any(|key| old.contains_key(key)) =>
        {
            let mut edits = Vec::new();
            for (key, value) in fields {
                edits.extend(set_value(doc, join(&path, &[key.as_str()]), value.clone()));
            }
            for key in old.keys().filter(|key| !fields.contains_key(*key)) {
                edits.push(Edit::Remove(join(&path, &[key.as_str()])));
            }
            edits
        }
        (Value::Array(old), Value::Array(new)) if is_steps(&path) && !new.is_empty() => {
            steps_edits(doc, &path, old, new)
        }
        _ => vec![Edit::Set(path, new)],
    }
}

fn is_steps(path: &[Seg]) -> bool {
    path.contains(&Seg::from("steps"))
}

/// The edits that make the steps `new` of `old`, without those that are the
/// same at both ends.
fn steps_edits(doc: &Value, path: &Path, old: &[Value], new: &[Value]) -> Vec<Edit> {
    // A step can be written in more than one way and say the same.
    let same = |a: &Value, b: &Value| read_step(a) == read_step(b);
    let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| same(a, b))
        .count();
    let (old_end, new_end) = (old.len() - end, new.len() - end);
    let item = |index: usize| {
        let mut path = path.clone();
        path.push(index.into());
        path
    };
    let both = old_end.min(new_end);
    let mut edits = Vec::new();
    for (index, step) in new.iter().enumerate().take(both).skip(start) {
        edits.extend(set_value(doc, item(index), step.clone()));
    }
    edits.extend((both..old_end).rev().map(|index| Edit::Remove(item(index))));
    edits.extend((both..new_end).map(|at| Edit::Insert(path.clone(), at, new[at].clone())));
    edits
}

/// The field at `field` of a gesture that has the keys, for the field that says
/// what it does.
fn keys_place(field: &str, value: &Value) -> Vec<&'static str> {
    match field {
        "keys" => vec!["keys"],
        "action" => vec!["action"],
        "steps" => vec!["steps"],
        "hold" => vec!["hold"],
        "loop" if value.get("steps").is_some() => vec!["loop", "steps"],
        "loop" => vec!["loop", "keys"],
        "repeat" => vec!["repeat", "keys"],
        _ => Vec::new(),
    }
}

/// The field that says what `node`, a gesture or an entry of `languages`,
/// does, with where its keys are in it.
pub(crate) fn action_field(node: &Value) -> Option<(&'static str, Vec<&'static str>)> {
    ACTION_FIELDS.into_iter().find_map(|field| {
        let value = node.get(field)?;
        Some((field, keys_place(field, value)))
    })
}

/// The entry of `map`, by language, that is shown to who has `language`: its
/// own, or the English one.
pub(crate) fn entry_of(map: &Map<String, Value>, language: Option<&LanguageTag>) -> Option<String> {
    language
        .map(|language| language.as_str())
        .filter(|tag| map.contains_key(*tag))
        .map(str::to_string)
        .or_else(|| english_of(map))
}

/// The entry of `map` in English: `en`, or the first of its variants.
fn english_of(map: &Map<String, Value>) -> Option<String> {
    let mut english: Vec<&String> = map
        .keys()
        .filter(|tag| LanguageTag::parse(tag).is_ok_and(|tag| tag.is_english()))
        .collect();
    english.sort();
    english.first().map(|tag| (*tag).clone())
}

/// The entry of `map` a key of who has `language` is written in: a new one
/// when it has none, so nobody else's changes.
fn entry_to_write(map: &Map<String, Value>, language: Option<&LanguageTag>) -> String {
    match language {
        Some(language) if map.contains_key(language.as_str()) || !language.is_english() => {
            language.as_str().to_string()
        }
        _ => english_of(map).unwrap_or_else(|| LanguageTag::english().as_str().to_string()),
    }
}

/// Whether an entry of the `languages` of `button` has keys of its own.
pub(crate) fn has_keys_apart(button: &Value) -> bool {
    button
        .get("languages")
        .and_then(Value::as_object)
        .is_some_and(|entries| {
            entries
                .values()
                .any(|entry| LANGUAGE_FIELDS.iter().any(|f| entry.get(f).is_some()))
        })
}

fn action_edits(
    doc: &Value,
    button: &Path,
    gesture: EditGesture,
    action: Option<&EditAction>,
    language: Option<&LanguageTag>,
) -> Vec<Edit> {
    let base = match gesture {
        EditGesture::Tap => button.clone(),
        EditGesture::LongPress => join(button, &["long_press"]),
        EditGesture::DoubleTap => join(button, &["double_tap"]),
    };
    let node = at(doc, &base);
    let current = node.and_then(action_field);
    let is_tap = gesture == EditGesture::Tap;
    let Some(action) = action else {
        return match (is_tap, current) {
            (false, _) => node.map(|_| Edit::Remove(base)).into_iter().collect(),
            (true, None) => Vec::new(),
            (true, Some((field, _))) => {
                let mut edits = vec![Edit::Remove(join(&base, &[field]))];
                edits.extend(without_apart(doc, button, &LANGUAGE_FIELDS));
                edits
            }
        };
    };
    let (field, value) = write_action(action);
    let (Some(node), Some((was, was_at))) = (node, current) else {
        return vec![match is_tap {
            true => Edit::Set(join(&base, &[field]), value),
            false => Edit::Set(base, json!({ field: value })),
        }];
    };
    let new_at = keys_place(field, &value);
    let own = |value: Value| match field == was {
        true => set_value(doc, join(&base, &[field]), value),
        false => vec![Edit::Rename(join(&base, &[was]), field.to_string(), value)],
    };

    // Keys by language beside them.
    let inside: Path = was_at.iter().map(|key| Seg::from(*key)).collect();
    if let Some(Value::Object(map)) = at(node, &inside) {
        if new_at != was_at {
            return vec![Edit::Rename(join(&base, &[was]), field.to_string(), value)];
        }
        let whole = json!({ field: value });
        let entry = entry_to_write(map, language);
        let Some(keys) = at(&whole, &inside) else {
            return Vec::new();
        };
        let mut path = join(&base, &was_at);
        path.push(Seg::Key(entry));
        let mut edits = set_value(doc, path, keys.clone());
        if let Some(every) = whole[field].get("every_ms") {
            edits.extend(set_value(
                doc,
                join(&base, &[field, "every_ms"]),
                every.clone(),
            ));
        }
        return edits;
    }

    // Keys by language in `languages`, which only the tap has.
    if !is_tap || !has_keys_apart(node) {
        return own(value);
    }
    let entry = language.and_then(|language| {
        let path = join(button, &["languages", language.as_str()]);
        let shown = at(doc, &path).and_then(action_field).map(|(f, _)| f);
        (!language.is_english() || shown.is_some()).then_some((path, shown))
    });
    match entry {
        Some((path, Some(shown))) if shown == field => set_value(doc, join(&path, &[field]), value),
        // The one of nobody else: a new entry, if it can have it.
        Some((path, None)) if was == field && LANGUAGE_FIELDS.contains(&field) => {
            match at(doc, &path) {
                Some(_) => vec![Edit::Set(join(&path, &[field]), value)],
                None => vec![Edit::Set(path, json!({ field: value }))],
            }
        }
        Some((_, None)) | None if was == field => own(value),
        _ => {
            let mut edits = own(value);
            edits.extend(without_apart(doc, button, &LANGUAGE_FIELDS));
            edits
        }
    }
}

/// The edits that take `fields` away from every entry of the `languages` of
/// `holder`, with the entries they leave empty.
fn without_apart(doc: &Value, holder: &Path, fields: &[&str]) -> Vec<Edit> {
    let languages = join(holder, &["languages"]);
    let Some(entries) = at(doc, &languages).and_then(Value::as_object) else {
        return Vec::new();
    };
    let is_one = |field: &String| fields.contains(&field.as_str());
    let goes = |entry: &Value| {
        entry
            .as_object()
            .is_some_and(|fields| !fields.is_empty() && fields.keys().all(is_one))
    };
    if entries.values().all(goes) {
        return vec![Edit::Remove(languages)];
    }
    let mut edits = Vec::new();
    for (tag, entry) in entries {
        let path = join(&languages, &[tag.as_str()]);
        if goes(entry) {
            edits.push(Edit::Remove(path));
            continue;
        }
        let there = entry.as_object().into_iter().flat_map(Map::keys);
        edits.extend(
            there
                .filter(|field| is_one(field))
                .map(|field| Edit::Remove(join(&path, &[field.as_str()]))),
        );
    }
    edits
}

fn label_edits(
    doc: &Value,
    button: &Path,
    text: &str,
    language: Option<&LanguageTag>,
) -> Vec<Edit> {
    let own = join(button, &["label"]);
    let path = match (at(doc, &own), language) {
        (Some(Value::Object(map)), _) => {
            let entry = match language {
                Some(language) => Some(language.as_str().to_string()),
                None => english_of(map),
            };
            entry.map(|entry| join(&own, &[entry.as_str()]))
        }
        (_, Some(language)) if at(doc, &join(button, &["languages"])).is_some() => {
            let entry = join(button, &["languages", language.as_str()]);
            match at(doc, &entry) {
                Some(_) => Some(join(&entry, &["label"])),
                // The button's own is the English one.
                None if language.is_english() => Some(own),
                None => return vec![Edit::Set(entry, json!({ "label": text }))],
            }
        }
        _ => Some(own),
    };
    path.map(|path| set_value(doc, path, json!(text)))
        .unwrap_or_default()
}

/// The edits that take the name of `holder`, a state, away in every language: one
/// that stayed would be what is read in it.
fn without_label(doc: &Value, holder: Path) -> Vec<Edit> {
    let mut edits = without_apart(doc, &holder, &["label"]);
    edits.extend(field_edits(doc, holder, "label", None));
    edits
}

/// Whether [`button_value`] writes all that `button` has: one the editor made
/// has no second text or languages, and no states but how the lock or the
/// mouse guard is while it is on.
fn is_new(button: &EditButton) -> bool {
    let its_states = match &button.faces[..] {
        [] => !button.shows,
        [on] => {
            button.shows
                && button.is_panel_toggle()
                && on.value == "on"
                && on.tap.is_none()
                && on.label_language.is_none()
                && on.look.sublabel.is_none()
        }
        _ => false,
    };
    button.look.sublabel.is_none()
        && its_states
        && button.label_language.is_none()
        && button.keys_language.is_none()
        && !button.changes_every_language
}

/// `picture` as a template writes it; one that is not a file yet cannot be.
fn written(picture: &Picture) -> Option<&str> {
    match picture {
        Picture::Named(name) => Some(name),
        Picture::File(path) => Some(path),
        Picture::New(_) => None,
    }
}

/// `cell` as a template writes it: a span of one is not said, and the sidebar
/// takes none.
fn position_value(cell: Cell) -> Value {
    let mut value = json!({ "row": cell.row, "col": cell.col });
    for (field, span) in [("row_span", cell.row_span), ("col_span", cell.col_span)] {
        if span > 1 {
            value[field] = json!(span);
        }
    }
    value
}

/// A new button, as it goes in the file; `None` if it has a picture that cannot
/// be written.
fn button_value(button: &EditButton) -> Option<Value> {
    let mut value = json!({
        "id": button.id,
        "position": position_value(button.cell),
        "label": button.label,
    });
    look_value(&mut value, &button.look)?;
    if let Some((field, action)) = button.tap.as_ref().map(write_action) {
        value[field] = action;
    }
    for (field, gesture) in [
        ("long_press", &button.long_press),
        ("double_tap", &button.double_tap),
    ] {
        if let Some((action, does)) = gesture.as_ref().map(write_action) {
            value[field] = json!({ action: does });
        }
    }
    if let [on] = &button.faces[..] {
        let mut own = json!({});
        if let Some(label) = &on.label {
            own["label"] = json!(label);
        }
        look_value(&mut own, &on.look)?;
        value["show"] = on_value(own);
    }
    Some(value)
}

/// What a button that turns the lock or the mouse guard shows, with `own` for
/// while it is on.
fn on_value(own: Value) -> Value {
    let mut on = json!({ "value": "on" });
    if let (Some(on), Value::Object(own)) = (on.as_object_mut(), own) {
        on.extend(own);
    }
    json!({ "source": "self.toggle", "states": [on] })
}

/// Writes in `value`, a button or a state of it, how it looks; `None` if it has
/// a picture that cannot be written.
fn look_value(value: &mut Value, look: &Look) -> Option<()> {
    let Look {
        icon,
        image,
        hide_label,
        tone,
        style,
        sublabel: _,
    } = look;
    for (field, picture) in [("icon", icon), ("image", image)] {
        if let Some(picture) = picture {
            value[field] = json!(written(picture)?);
        }
    }
    if *hide_label {
        value["hide_label"] = json!(true);
    }
    if let Some(tone) = tone {
        value["tone"] = json!(tone);
    }
    if !style.is_empty() {
        value["style"] = json!(style);
    }
    Some(())
}

/// `keys` as a template writes them: a text for one, a list for several.
fn write_keys(keys: &[String]) -> Value {
    match keys {
        [key] => json!(key),
        keys => json!(keys),
    }
}

fn write_step(step: &EditStep) -> Value {
    match step {
        EditStep::Keys {
            keys,
            hold_ms: None,
        } => json!({ "keys": write_keys(keys) }),
        EditStep::Keys {
            keys,
            hold_ms: Some(ms),
        } => json!({ "keys": write_keys(keys), "hold_ms": ms }),
        EditStep::Wait(ms) => json!({ "wait_ms": ms }),
        EditStep::App(action) | EditStep::Other(action) => json!({ "action": action }),
    }
}

/// The field that says `action`, and what it says.
fn write_action(action: &EditAction) -> (&'static str, Value) {
    let steps = |steps: &[EditStep]| Value::Array(steps.iter().map(write_step).collect());
    match action {
        EditAction::Keys(keys) => ("keys", write_keys(keys)),
        EditAction::Steps(all) => ("steps", steps(all)),
        EditAction::Hold(key) => ("hold", json!(key)),
        EditAction::Repeat { keys, every_ms } => (
            "repeat",
            json!({ "keys": write_keys(keys), "every_ms": every_ms }),
        ),
        EditAction::Loop {
            steps: all,
            as_keys,
            every_ms,
        } => match (as_keys, all.as_slice()) {
            (
                true,
                [EditStep::Keys {
                    keys,
                    hold_ms: None,
                }],
            ) => (
                "loop",
                json!({ "keys": write_keys(keys), "every_ms": every_ms }),
            ),
            _ => ("loop", json!({ "steps": steps(all), "every_ms": every_ms })),
        },
        EditAction::App(action) | EditAction::Other(action) => ("action", json!(action)),
    }
}

/// The keys `value` writes, a text or a list of them.
fn read_keys(value: &Value) -> Vec<String> {
    match value {
        Value::String(key) => vec![key.clone()],
        Value::Array(keys) => keys
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn read_ms(value: &Value, field: &str) -> Option<u32> {
    value
        .get(field)
        .and_then(Value::as_u64)
        .and_then(|ms| u32::try_from(ms).ok())
}

fn is_app(action: &str) -> bool {
    action.starts_with("app.")
}

fn read_step(value: &Value) -> EditStep {
    if let Some(keys) = value.get("keys") {
        return EditStep::Keys {
            keys: read_keys(keys),
            hold_ms: read_ms(value, "hold_ms"),
        };
    }
    if let Some(ms) = read_ms(value, "wait_ms") {
        return EditStep::Wait(ms);
    }
    match text(value, "action") {
        Some(action) if is_app(&action) => EditStep::App(action),
        Some(action) => EditStep::Other(action),
        None => EditStep::Other(value.to_string()),
    }
}

/// What `node`, a gesture, a face or an entry of `languages`, does, with the
/// keys of `language` when it has them by language.
pub(crate) fn read_action(node: &Value, language: Option<&LanguageTag>) -> Option<EditAction> {
    let (field, place) = action_field(node)?;
    let inside: Path = place.iter().map(|key| Seg::from(*key)).collect();
    let mut keys = at(node, &inside)?;
    if let Value::Object(map) = keys {
        keys = map.get(&entry_of(map, language)?)?;
    }
    let steps = |value: &Value| -> Vec<EditStep> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(read_step)
            .collect()
    };
    let every_ms = read_ms(&node[field], "every_ms").unwrap_or(0);
    Some(match field {
        "keys" => EditAction::Keys(read_keys(keys)),
        "steps" => EditAction::Steps(steps(keys)),
        "hold" => EditAction::Hold(read_keys(keys).into_iter().next().unwrap_or_default()),
        "repeat" => EditAction::Repeat {
            keys: read_keys(keys),
            every_ms,
        },
        "loop" if place.contains(&"steps") => EditAction::Loop {
            steps: steps(keys),
            as_keys: false,
            every_ms,
        },
        "loop" => EditAction::Loop {
            steps: vec![EditStep::Keys {
                keys: read_keys(keys),
                hold_ms: None,
            }],
            as_keys: true,
            every_ms,
        },
        _ => match keys.as_str() {
            Some(action) if is_app(action) => EditAction::App(action.to_string()),
            Some(action) => EditAction::Other(action.to_string()),
            None => EditAction::Other(keys.to_string()),
        },
    })
}
