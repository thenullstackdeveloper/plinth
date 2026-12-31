//! A template as the settings window edits it: its buttons, what each gesture
//! of them does and where they are, as the template writes them. It is made from
//! a file and never becomes one: what goes to the file is the list of
//! [`changes`] between the template that was opened and the draft of the user,
//! so what nobody touched stays as it is written.

use std::collections::BTreeMap;

use plinth_domain::{
    AppAction, ContrastFailure, ImageMeasure, ImageUse, LanguageTag, TemplateInvalid,
    UnsupportedImage,
};

use crate::dto::ThemeVar;
use crate::template_error::TemplateError;

/// Where a button is: a page of the root, a page of a folder, or the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    Page {
        folder: Option<String>,
        page: String,
    },
    Sidebar,
}

/// The cells a button covers, from its first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
}

/// A gesture of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EditGesture {
    Tap,
    LongPress,
    DoubleTap,
}

impl EditGesture {
    pub const ALL: [Self; 3] = [Self::Tap, Self::LongPress, Self::DoubleTap];
}

/// A step of a macro. Keys are as the template writes them, `shift+m`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditStep {
    Keys {
        keys: Vec<String>,
        hold_ms: Option<u32>,
    },
    Wait(u32),
    /// An action of the panel, `app.back`.
    App(String),
    /// One the window does not know how to edit, with what the template says.
    Other(String),
}

/// What a gesture does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditAction {
    Keys(Vec<String>),
    Steps(Vec<EditStep>),
    Hold(String),
    Repeat {
        keys: Vec<String>,
        every_ms: u32,
    },
    Loop {
        steps: Vec<EditStep>,
        /// Whether the template writes its one step as `keys`.
        as_keys: bool,
        every_ms: u32,
    },
    /// An action of the panel, `app.toggle_lock`.
    App(String),
    /// One the window does not know how to edit, with what the template says.
    Other(String),
}

/// A picture of a button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// One Plinth brings, by its name: `lucide:swords`.
    Named(String),
    /// A file of the template: `images/a.png`.
    File(String),
    /// One that was chosen and is not saved yet, by its number.
    New(u64),
}

/// How a button looks, or one of its states, as the template writes it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    pub icon: Option<Picture>,
    pub image: Option<Picture>,
    /// Always `false` in a state.
    pub hide_label: bool,
    pub tone: Option<String>,
    /// Each token with its colour.
    pub style: BTreeMap<String, String>,
    /// The second text, only to read it.
    pub sublabel: Option<String>,
}

/// One of the faces of a button that shows something: what it does not have is
/// the button's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditFace {
    /// When it shows: `on`, `off`, `above 80` or `below 10`.
    pub value: String,
    pub label: Option<String>,
    /// The language `label` is written in, as that of the button.
    pub label_language: Option<LanguageTag>,
    pub tap: Option<EditAction>,
    pub look: Look,
}

impl EditFace {
    /// How a button is while it is on, with nothing of its own yet.
    fn on() -> Self {
        Self {
            value: "on".into(),
            label: None,
            label_language: None,
            tap: None,
            look: Look::default(),
        }
    }
}

/// Whether the panel shows a button of its template.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OnPanel {
    #[default]
    Shown,
    /// It opens an application this computer does not have, by its launcher.
    NoLauncher(String),
    /// It goes to a page or a folder the panel does not show either.
    LeadsNowhere,
}

/// A button, with its texts and its keys in the languages it was opened in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditButton {
    pub id: String,
    pub place: Place,
    pub cell: Cell,
    pub label: String,
    /// The language `label` is written in, when the button has it in several:
    /// the one that changes. `None` for a button that says the same in all.
    pub label_language: Option<LanguageTag>,
    pub tap: Option<EditAction>,
    pub long_press: Option<EditAction>,
    pub double_tap: Option<EditAction>,
    /// What it shows and sends in each of its states.
    pub faces: Vec<EditFace>,
    /// Whether it shows something Plinth reads, or has two states.
    pub shows: bool,
    pub look: Look,
    /// The button of the text the draft is made of that this one is a copy of.
    pub copy_of: Option<String>,
    /// The language its keys are those of, when they change with the one of
    /// Windows.
    pub keys_language: Option<LanguageTag>,
    /// Whether another kind of action takes the keys of every language away.
    pub changes_every_language: bool,
    pub on_panel: OnPanel,
}

impl EditButton {
    /// What `gesture` does.
    pub fn action(&self, gesture: EditGesture) -> Option<&EditAction> {
        match gesture {
            EditGesture::Tap => self.tap.as_ref(),
            EditGesture::LongPress => self.long_press.as_ref(),
            EditGesture::DoubleTap => self.double_tap.as_ref(),
        }
    }

    /// Whether a tap on it turns the lock or the mouse guard, as
    /// [`Component::panel_toggle`](plinth_domain::Component::panel_toggle).
    pub fn is_panel_toggle(&self) -> bool {
        let names = [AppAction::ToggleLock, AppAction::ToggleMouseGuard];
        matches!(&self.tap, Some(EditAction::App(action))
            if names.iter().any(|one| one.reserved_name() == action))
    }

    /// Whether its state `face`, or the button itself, is how it is seen while what it turns is on, as
    /// [`Component::is_on_with`](plinth_domain::Component::is_on_with). One without states is asked for
    /// the first one, which it does not have yet.
    pub fn is_on_in(&self, face: Option<usize>) -> bool {
        let has = |value: &str| self.faces.iter().any(|face| face.value == value);
        self.is_panel_toggle()
            && match face {
                None => has("off") && !has("on"),
                Some(at) => match self.faces.get(at) {
                    Some(face) => face.value == "on",
                    None => self.faces.is_empty() && at == 0,
                },
            }
    }

    /// The first of its states for being off, if it writes one.
    pub fn off_face(&self) -> Option<usize> {
        self.faces.iter().position(|face| face.value == "off")
    }
}

/// A page: its size now, and the least one the template asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditPage {
    pub place: Place,
    pub name: Option<String>,
    pub rows: u16,
    pub cols: u16,
    pub min_rows: u16,
    pub min_cols: u16,
}

/// A folder, and the one it is opened from, if it is not the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditFolder {
    pub id: String,
    pub name: Option<String>,
    pub parent: Option<String>,
}

/// A template, to edit it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditTemplate {
    pub pages: Vec<EditPage>,
    pub folders: Vec<EditFolder>,
    pub buttons: Vec<EditButton>,
    pub long_press_ms: u32,
    pub double_tap_ms: u32,
}

/// One thing to change in the file of a template.
// There are a handful at a time: a new button takes no room worth a box.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// What a gesture does, or the tap of the state `face`; `None` takes it away.
    Action {
        id: String,
        face: Option<usize>,
        gesture: EditGesture,
        action: Option<EditAction>,
    },
    /// The name of a button, or of the state `face` of it, in `language` if it has
    /// it in several; `None` goes back to that of the button.
    Label {
        id: String,
        face: Option<usize>,
        text: Option<String>,
        language: Option<LanguageTag>,
    },
    Cell {
        id: String,
        place: Place,
        cell: Cell,
    },
    Add(EditButton),
    /// The icon of a button, or of the state `face` of it; `None` takes it away.
    Icon {
        id: String,
        face: Option<usize>,
        icon: Option<Picture>,
    },
    /// Whether the name of a button is not seen on it.
    HideLabel {
        id: String,
        hidden: bool,
    },
    /// The tone of a button, or of the state `face` of it; `None` takes it away.
    Tone {
        id: String,
        face: Option<usize>,
        tone: Option<String>,
    },
    /// One of the colours of a button, or of the state `face` of it, by its
    /// token; `None` leaves the one of its tone.
    Colour {
        id: String,
        face: Option<usize>,
        token: String,
        colour: Option<String>,
    },
    /// Whether a button that turns the lock or the mouse guard has a state of its own for being on.
    States {
        id: String,
        on: bool,
    },
    /// The image of a button, or of the state `face` of it; `None` takes it away.
    Image {
        id: String,
        face: Option<usize>,
        image: Option<Picture>,
    },
    /// A button more, `id`, with all that `from` has.
    Copy {
        from: String,
        id: String,
        place: Place,
        cell: Cell,
    },
    Remove {
        id: String,
    },
    /// The size of a page.
    Grid {
        place: Place,
        rows: u16,
        cols: u16,
    },
}

/// Whether the card of a button that looks like `look` has to tell `failure`.
/// It leaves out what the button does not show: its texts, if they are hidden,
/// and an icon that is not of Plinth, whose colours are its own. Over an image
/// nothing can be measured but the border, which is outside of it.
pub fn tells(look: &Look, failure: &ContrastFailure) -> bool {
    let foreground = failure.foreground.as_str();
    if foreground == "color.button.border" {
        return true;
    }
    if look.image.is_some() {
        return false;
    }
    if foreground.starts_with("color.button.icon.") {
        return matches!(look.icon, Some(Picture::Named(_)));
    }
    let is_second = foreground.starts_with("color.button.secondary.");
    !look.hide_label && (!is_second || look.sublabel.is_some())
}

/// How a button looks in a state, to know whether two are told apart.
pub struct Seen<'a> {
    pub look: &'a Look,
    pub label: &'a str,
    pub vars: &'a [ThemeVar],
}

/// Whether nobody would tell `on` from `off`, two states of a button with an image.
/// Its image covers what is behind it: a colour only counts where something is painted with it. How it
/// is touched does not count, as what is on does not change then.
pub fn seem_the_same(off: &Seen, on: &Seen) -> bool {
    if off.look.image.is_none() || on.look.image.is_none() {
        return false;
    }
    let is_same = |token: &str| {
        let of = |seen: &Seen| {
            let mut vars = seen.vars.iter();
            vars.find(|var| var.name.strip_prefix("--plinth-color-button-") == Some(token))
                .map(|var| var.value.clone())
        };
        of(off) == of(on)
    };
    let pictures = |seen: &Seen| (seen.look.image.clone(), seen.look.icon.clone());
    if pictures(off) != pictures(on) || !["border", "halo-rest", "shadow"].into_iter().all(is_same)
    {
        return false;
    }
    let icon = &off.look.icon;
    // The name of a state is hidden with that of the button.
    let named = off.look.hide_label
        || (off.label == on.label
            && off.look.sublabel == on.look.sublabel
            && is_same("text-rest")
            // Without an icon it goes over a strip of the colour of the key.
            && (icon.is_some() || is_same("background-rest")));
    let drawn = match icon {
        Some(Picture::Named(_)) => is_same("icon-rest") && is_same("chip-background-rest"),
        Some(_) => is_same("chip-background-rest"),
        None => true,
    };
    named && drawn
}

/// What makes `to` of `from`: first what is copied, while all of it is there,
/// and what goes; then what changes, what moves, what is new and the size of the
/// pages. A button is the same one while it keeps its id. A copy is made of what
/// `from` has, and what it has of its own is a change of it.
pub fn changes(from: &EditTemplate, to: &EditTemplate) -> Vec<Change> {
    let before = by_id(from);
    let after = by_id(to);
    let kept = || {
        to.buttons
            .iter()
            .filter_map(|button| Some((*before.get(button.id.as_str())?, button)))
    };
    // One whose original is not in `from` is a new button like any other.
    let copied = |button: &EditButton| {
        let first = button.copy_of.as_deref()?;
        match before.contains_key(button.id.as_str()) {
            true => None,
            false => before.get(first).copied(),
        }
    };
    let copies = || {
        to.buttons
            .iter()
            .filter_map(|button| Some((copied(button)?, button)))
    };
    let mut all: Vec<Change> = copies()
        .map(|(first, button)| Change::Copy {
            from: first.id.clone(),
            id: button.id.clone(),
            place: button.place.clone(),
            cell: button.cell,
        })
        .collect();
    all.extend(
        from.buttons
            .iter()
            .filter(|button| !after.contains_key(button.id.as_str()))
            .map(|button| Change::Remove {
                id: button.id.clone(),
            }),
    );
    for (old, new) in kept().chain(copies()) {
        for gesture in EditGesture::ALL {
            if old.action(gesture) != new.action(gesture) {
                all.push(Change::Action {
                    id: new.id.clone(),
                    face: None,
                    gesture,
                    action: new.action(gesture).cloned(),
                });
            }
        }
        // Its states are written before what each one has, and go all at once.
        let on = states_change(old, new);
        if let Some(on) = on {
            all.push(Change::States {
                id: new.id.clone(),
                on,
            });
        }
        if old.label != new.label {
            all.push(Change::Label {
                id: new.id.clone(),
                face: None,
                text: Some(new.label.clone()),
                language: new.label_language.clone(),
            });
        }
        if old.look.icon != new.look.icon {
            all.push(Change::Icon {
                id: new.id.clone(),
                face: None,
                icon: new.look.icon.clone(),
            });
        }
        if old.look.image != new.look.image {
            all.push(Change::Image {
                id: new.id.clone(),
                face: None,
                image: new.look.image.clone(),
            });
        }
        // In a state it is always as in the button.
        if old.look.hide_label != new.look.hide_label {
            all.push(Change::HideLabel {
                id: new.id.clone(),
                hidden: new.look.hide_label,
            });
        }
        all.extend(colour_changes(&new.id, None, &old.look, &new.look));
        let bare = [EditFace::on()];
        let was = match on {
            Some(true) => &bare[..],
            _ => &old.faces,
        };
        for (face, (was, now)) in was.iter().zip(&new.faces).enumerate() {
            if was.tap != now.tap {
                all.push(Change::Action {
                    id: new.id.clone(),
                    face: Some(face),
                    gesture: EditGesture::Tap,
                    action: now.tap.clone(),
                });
            }
            if was.label != now.label {
                all.push(Change::Label {
                    id: new.id.clone(),
                    face: Some(face),
                    text: now.label.clone(),
                    // Without a name there is no language it is in.
                    language: now.label.as_ref().and(now.label_language.clone()),
                });
            }
            all.extend(colour_changes(&new.id, Some(face), &was.look, &now.look));
            if was.look.icon != now.look.icon {
                all.push(Change::Icon {
                    id: new.id.clone(),
                    face: Some(face),
                    icon: now.look.icon.clone(),
                });
            }
            if was.look.image != now.look.image {
                all.push(Change::Image {
                    id: new.id.clone(),
                    face: Some(face),
                    image: now.look.image.clone(),
                });
            }
        }
    }
    for (old, new) in kept() {
        if (&old.place, old.cell) != (&new.place, new.cell) {
            all.push(Change::Cell {
                id: new.id.clone(),
                place: new.place.clone(),
                cell: new.cell,
            });
        }
    }
    all.extend(
        to.buttons
            .iter()
            .filter(|button| !before.contains_key(button.id.as_str()) && copied(button).is_none())
            .cloned()
            .map(Change::Add),
    );
    all.extend(
        to.pages
            .iter()
            .filter(|page| natural_size(page, from, to) != (page.rows, page.cols))
            .map(|page| Change::Grid {
                place: page.place.clone(),
                rows: page.rows,
                cols: page.cols,
            }),
    );
    all
}

/// Whether how `new`, that turns the lock or the mouse guard, is while it is on is written now, or goes
/// with all it had. Of any other button the states are only what its file has: nothing makes them, and one
/// that is asked for is told as what could not be written.
fn states_change(old: &EditButton, new: &EditButton) -> Option<bool> {
    if new.is_panel_toggle() && old.faces.is_empty() && !new.faces.is_empty() {
        return Some(true);
    }
    (old.is_panel_toggle() && old.shows && !new.shows).then_some(false)
}

/// What changes of the tone and the colours of the button `id`, or of its state
/// `face`, between `was` and `now`.
fn colour_changes(id: &str, face: Option<usize>, was: &Look, now: &Look) -> Vec<Change> {
    let mut all = Vec::new();
    if was.tone != now.tone {
        all.push(Change::Tone {
            id: id.to_string(),
            face,
            tone: now.tone.clone(),
        });
    }
    let colour = |token: &String, colour: Option<&String>| Change::Colour {
        id: id.to_string(),
        face,
        token: token.clone(),
        colour: colour.cloned(),
    };
    // First what is put, so a style that changes whole is not taken away and
    // written again.
    let put = now.style.iter();
    all.extend(
        put.filter(|(token, hex)| was.style.get(*token) != Some(hex))
            .map(|(token, hex)| colour(token, Some(hex))),
    );
    let gone = was.style.keys();
    all.extend(
        gone.filter(|token| !now.style.contains_key(*token))
            .map(|token| colour(token, None)),
    );
    all
}

fn by_id(template: &EditTemplate) -> BTreeMap<&str, &EditButton> {
    template
        .buttons
        .iter()
        .map(|button| (button.id.as_str(), button))
        .collect()
}

/// The rows and the columns `page` of `to` has by itself: where its buttons end,
/// and at least what it declares in `from`, which is what its file says.
fn natural_size(page: &EditPage, from: &EditTemplate, to: &EditTemplate) -> (u16, u16) {
    let declared = from.pages.iter().find(|one| one.place == page.place);
    let least = declared.map_or((0, 0), |page| (page.min_rows, page.min_cols));
    to.buttons
        .iter()
        .filter(|button| button.place == page.place)
        .fold(least, |(rows, cols), button| {
            let cell = button.cell;
            (
                rows.max(cell.row.saturating_add(cell.row_span)),
                cols.max(cell.col.saturating_add(cell.col_span)),
            )
        })
}

/// Why a picture the user chose is not put on a button. `file` is its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureProblem {
    /// It is in no format Plinth reads, or is no picture.
    NotAPicture { file: String },
    /// It starts like one and breaks the rules of its format.
    Broken {
        file: String,
        reason: UnsupportedImage,
    },
    /// It is animated or an SVG, which are not made smaller, and is over what `use_` allows.
    TooLarge {
        file: String,
        use_: ImageUse,
        measured: ImageMeasure,
        limit: ImageMeasure,
    },
    /// Its file has more than `max` bytes.
    TooHeavy { file: String, max: u64 },
    /// It has more than `max` pixels.
    TooManyPixels {
        file: String,
        width: u32,
        height: u32,
        max: u64,
    },
    /// Its file cannot be read: what the system says.
    Unreadable { file: String, detail: String },
}

/// Why a template was not opened, or what was done to it not saved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// It is written with anchors and aliases, `&` and `*`, so a change in one
    /// place would be one in others.
    #[error("the template uses YAML anchors or aliases (`&`, `*`): it can only be edited by hand")]
    Shortcuts,
    /// It is written in a way whose pieces cannot be told apart, though it
    /// loads.
    #[error("the template is written in a way that can only be edited by hand")]
    Unreadable,
    /// Its file is not as it was when it was opened.
    #[error("the file changed since it was opened")]
    Changed,
    /// Its file, changed, would not say what was asked, so it was not written.
    #[error("the change could not be written without touching something else")]
    NotWhatWasAsked,
    /// What it goes back to is no longer there to be read, and without it
    /// something nobody took away would be missing.
    #[error("what this goes back to is no longer there, so something would be missing")]
    OriginalGone,
    /// The button has no name.
    #[error("`{0}` has no name")]
    NoName(String),
    /// The new button does nothing yet.
    #[error("`{0}` has no action")]
    NoAction(String),
    /// The panel is locked, and no button would unlock it.
    #[error("the panel is locked and no button would unlock it")]
    NoUnlock,
    /// Nothing opens the folder any more, by its name.
    #[error("nothing would open the folder `{0}`")]
    NoWayIn(String),
    /// There is no way back from the folder, by its name.
    #[error("there would be no way back from the folder `{0}`")]
    NoWayOut(String),
    /// The page is left without buttons, by its name, or its id without one.
    #[error("the page `{0}` would have no buttons")]
    EmptyPage(String),
    /// It does not load.
    #[error("{0}")]
    Template(TemplateError),
    /// It is larger than the panel.
    #[error("{0}")]
    DoesNotFit(Box<TemplateInvalid>),
    /// It is a file alone and has a picture now: it has to be a folder, which would be called so.
    #[error("the template has to be the folder `{0}` to have pictures")]
    NeedsFolder(String),
    /// Its file was not written: what the system says.
    #[error("nothing was saved: {0}")]
    System(String),
}

impl From<TemplateError> for EditError {
    fn from(error: TemplateError) -> Self {
        Self::Template(error)
    }
}

#[cfg(test)]
mod tests {
    use plinth_domain::TokenPath;

    use super::*;

    fn menus() -> Place {
        Place::Page {
            folder: None,
            page: "menus".into(),
        }
    }

    fn button(id: &str, row: u16, col: u16) -> EditButton {
        EditButton {
            id: id.into(),
            place: menus(),
            cell: Cell {
                row,
                col,
                row_span: 1,
                col_span: 1,
            },
            label: id.into(),
            label_language: None,
            tap: Some(EditAction::Keys(vec!["m".into()])),
            long_press: None,
            double_tap: None,
            faces: Vec::new(),
            shows: false,
            look: Look::default(),
            copy_of: None,
            keys_language: None,
            changes_every_language: false,
            on_panel: OnPanel::Shown,
        }
    }

    /// A page of two rows and three columns that declares no size: `far` is what
    /// makes it that large.
    fn two_by_three() -> EditTemplate {
        EditTemplate {
            pages: vec![EditPage {
                place: menus(),
                name: Some("Menus".into()),
                rows: 2,
                cols: 3,
                min_rows: 0,
                min_cols: 0,
            }],
            folders: Vec::new(),
            buttons: vec![
                button("map", 0, 0),
                button("build", 0, 1),
                button("far", 1, 2),
            ],
            long_press_ms: 400,
            double_tap_ms: 300,
        }
    }

    fn without(id: &str) -> EditTemplate {
        let mut draft = two_by_three();
        draft.buttons.retain(|button| button.id != id);
        draft
    }

    fn remove(id: &str) -> Change {
        Change::Remove { id: id.into() }
    }

    #[test]
    fn the_size_stays_when_the_farthest_button_goes() {
        let from = two_by_three();
        assert_eq!(
            changes(&from, &without("far")),
            [
                remove("far"),
                Change::Grid {
                    place: menus(),
                    rows: 2,
                    cols: 3,
                },
            ]
        );
        // Another one leaves the page as large as it was by itself.
        assert_eq!(changes(&from, &without("build")), [remove("build")]);
    }

    #[test]
    fn a_button_in_a_gap_does_not_write_a_size() {
        let mut draft = two_by_three();
        draft.buttons.push(button("button_1", 1, 1));
        assert_eq!(
            changes(&two_by_three(), &draft),
            [Change::Add(button("button_1", 1, 1))]
        );
    }

    // --- What the card tells of the colours ---

    /// A pair that falls short; how much is of no matter here.
    fn failure(foreground: &str, background: &str) -> ContrastFailure {
        ContrastFailure {
            component: None,
            tone: None,
            foreground: TokenPath::new(foreground).unwrap(),
            background: TokenPath::new(background).unwrap(),
            ratio: 1.5,
            required: 3.0,
        }
    }

    /// What of a button can fall short, at rest and touched: its name, its second
    /// text, its icon, on the key and on its disc, and its border.
    fn told(look: &Look) -> Vec<&'static str> {
        const REST: &str = "color.button.background.rest";
        const PRESSED: &str = "color.button.background.pressed";
        const CHIP: &str = "color.button.chip.background.rest";
        const PANEL: &str = "color.panel.background";
        let name = "color.button.text.rest";
        let second = "color.button.secondary.text.rest";
        let icon = "color.button.icon.rest";
        [
            ("name", name, REST),
            ("name touched", name, PRESSED),
            ("second", second, REST),
            ("second touched", second, PRESSED),
            ("icon", icon, REST),
            ("icon touched", icon, PRESSED),
            ("icon on its disc", icon, CHIP),
            ("border", "color.button.border", PANEL),
        ]
        .into_iter()
        .filter(|(_, foreground, background)| tells(look, &failure(foreground, background)))
        .map(|(what, ..)| what)
        .collect()
    }

    const NAME: [&str; 2] = ["name", "name touched"];
    const SECOND: [&str; 2] = ["second", "second touched"];
    const ICON: [&str; 3] = ["icon", "icon touched", "icon on its disc"];

    /// A button with an icon of Plinth and a second text.
    fn full() -> Look {
        Look {
            icon: Some(Picture::Named("lucide:map".into())),
            sublabel: Some("Of the world".into()),
            ..Look::default()
        }
    }

    #[test]
    fn all_a_button_shows_is_told() {
        let all = [&NAME[..], &SECOND, &ICON, &["border"]].concat();
        assert_eq!(told(&full()), all);
        // Its colours and its tone change what falls short, not what is told.
        let toned = Look {
            tone: Some("danger".into()),
            style: BTreeMap::from([("color.button.border".into(), "#80808080".into())]),
            ..full()
        };
        assert_eq!(told(&toned), all);
    }

    #[test]
    fn over_an_image_only_the_border_is_told() {
        for image in [Picture::File("images/a.png".into()), Picture::New(7)] {
            let look = Look {
                image: Some(image),
                ..full()
            };
            assert_eq!(told(&look), ["border"]);
        }
    }

    #[test]
    fn an_icon_from_a_file_is_not_measured() {
        let rest = [&NAME[..], &SECOND, &["border"]].concat();
        for icon in [
            Some(Picture::File("images/a.png".into())),
            Some(Picture::New(7)),
            None,
        ] {
            let look = Look { icon, ..full() };
            assert_eq!(told(&look), rest, "{look:?}");
        }
    }

    #[test]
    fn a_hidden_name_is_not_measured() {
        let look = Look {
            hide_label: true,
            ..full()
        };
        // Its second text goes with it.
        assert_eq!(told(&look), [&ICON[..], &["border"]].concat());
    }

    #[test]
    fn a_second_text_is_measured_if_there_is_one_in_any_language() {
        // Empty is that only other languages than the one of the window have it.
        let empty = Look {
            sublabel: Some(String::new()),
            ..full()
        };
        assert_eq!(told(&empty), told(&full()));
        let none = Look {
            sublabel: None,
            ..full()
        };
        assert_eq!(told(&none), [&NAME[..], &ICON, &["border"]].concat());
    }
}
