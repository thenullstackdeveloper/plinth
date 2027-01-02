//! A template as the settings window edits it: its buttons, what each gesture
//! of them does and where they are, as the template writes them. It is made from
//! a file and never becomes one: what goes to the file is the list of
//! [`changes`] between the template that was opened and the draft of the user,
//! so what nobody touched stays as it is written.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use plinth_domain::theme::TokenValue;
use plinth_domain::{
    AfterPress, AppAction, ContrastFailure, ImageMeasure, ImagePath, ImageUse, LanguageTag,
    MemoryUnit, ParamValue, PartValue, Rgba8, TemplateInvalid, UnsupportedImage, WidgetName, Word,
};

use crate::dto::ThemeVar;
use crate::template_error::TemplateError;
use crate::widget_name::without_value;
use crate::widgets::WidgetRead;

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

/// What a gesture of a button does in another language than the one it was
/// opened in, to know where it leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditApart {
    pub gesture: EditGesture,
    /// `None` for what the button does on its own, beside its `languages`.
    pub language: Option<LanguageTag>,
    /// Whether it is what is shown, to who has no keys in their own language:
    /// changed the same there and here, it changes here and theirs is not made.
    pub shown: bool,
    pub action: EditAction,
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

/// The widget of a button, as its template writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditWidget {
    pub name: WidgetName,
    /// `None` for the first one of the widget.
    pub look: Option<Word>,
    pub params: BTreeMap<Word, ParamValue>,
    pub hide_value: bool,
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
    /// Whether it shows something Plinth reads, has two states or has a widget.
    pub shows: bool,
    /// What of the computer it shows as a text, which a widget can show too, and in what.
    pub reads: Option<(WidgetRead, MemoryUnit)>,
    /// Whether it reads that as often as it says, and not as often as a widget does.
    pub own_pace: bool,
    pub widget: Option<EditWidget>,
    pub look: Look,
    /// The button of the text the draft is made of that this one is a copy of.
    pub copy_of: Option<String>,
    /// The language its keys are those of, when they change with the one of
    /// Windows.
    pub keys_language: Option<LanguageTag>,
    /// Whether another kind of action takes the keys of every language away.
    pub changes_every_language: bool,
    /// What its gestures do in the other languages, if they have them apart.
    pub apart: Vec<EditApart>,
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

    /// What `gesture` does in the other languages.
    fn others(&self, gesture: EditGesture) -> impl Iterator<Item = &EditApart> {
        self.apart.iter().filter(move |one| one.gesture == gesture)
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
    /// The language `name` is written in, when the page has it in several: the
    /// one that changes. `None` for a page that is called the same in all.
    pub name_language: Option<LanguageTag>,
    pub rows: u16,
    pub cols: u16,
    pub min_rows: u16,
    pub min_cols: u16,
    /// The picture behind its buttons; without one of its own, that of every page.
    pub background: Option<Picture>,
}

/// A folder, and the one it is opened from, if it is not the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditFolder {
    pub id: String,
    pub name: Option<String>,
    /// The language `name` is written in, when the folder has it in several:
    /// the one that changes.
    pub name_language: Option<LanguageTag>,
    /// What it does once a button of its pages has sent its keys.
    pub after_press: AfterPress,
    pub parent: Option<String>,
}

/// The theme of a template: one of Plinth, and how many values of its own the template has over it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditTheme {
    /// The one it writes, if it writes any: without it, it is `default`.
    pub base: Option<String>,
    /// How many of its own values it keeps.
    pub own: usize,
}

impl EditTheme {
    /// What a template that writes no theme is on.
    pub const DEFAULT: &str = "default";

    /// The theme it is on, whether it writes it or not.
    pub fn name(&self) -> &str {
        self.base.as_deref().unwrap_or(Self::DEFAULT)
    }
}

/// What a template writes for a part of a look of a widget, as the page changes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditPart {
    /// As the format writes it, in small letters: `#rrggbb`, or `#rrggbbaa` if it is not opaque.
    Colour(String),
    /// A file is known by its path from the folder of the template, as any other picture of a
    /// draft; the `widget.yaml` writes it from its own folder.
    Image(Picture),
    /// In milliseconds.
    Time(u32),
}

impl EditPart {
    /// `value`, of the widget `name`, as the page has it.
    pub fn of(name: &WidgetName, value: &PartValue) -> Self {
        match value {
            PartValue::Colour(colour) => Self::Colour(TokenValue::Color(*colour).to_string()),
            PartValue::Image(path) => {
                Self::Image(Picture::File(path.in_widget(name).as_str().to_string()))
            }
            PartValue::Time(time) => {
                Self::Time(u32::try_from(time.as_millis()).unwrap_or(u32::MAX))
            }
        }
    }

    /// It as the file of the widget `name` has it; `None` if it is nothing that can be written there: a
    /// colour that is none, or a picture that is not in the folder of the widget.
    pub fn value(&self, name: &WidgetName) -> Option<PartValue> {
        match self {
            Self::Colour(raw) => colour_in(raw).map(PartValue::Colour),
            Self::Time(ms) => Some(PartValue::Time(Duration::from_millis((*ms).into()))),
            Self::Image(Picture::File(path)) => {
                let own = path.strip_prefix("widgets/")?.strip_prefix(name.as_str())?;
                let path = ImagePath::parse(own.strip_prefix('/')?).ok()?;
                Some(PartValue::Image(path))
            }
            Self::Image(Picture::Named(_) | Picture::New(_)) => None,
        }
    }
}

/// The colour `raw` writes, `#rrggbb` or `#rrggbbaa`.
fn colour_in(raw: &str) -> Option<Rgba8> {
    let digits = raw.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|one| one.is_ascii_hexdigit()) {
        return None;
    }
    let all = u32::from_str_radix(digits, 16).ok()?;
    let [r, g, b, a] = match digits.len() {
        8 => all,
        _ => all << 8 | 0xff,
    }
    .to_be_bytes();
    Some(Rgba8 { r, g, b, a })
}

/// What a template changes of the looks of a widget: the parts of each look, by its name.
pub type EditLooks = BTreeMap<Word, BTreeMap<Word, EditPart>>;

/// A template, to edit it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditTemplate {
    pub pages: Vec<EditPage>,
    pub folders: Vec<EditFolder>,
    pub buttons: Vec<EditButton>,
    pub theme: EditTheme,
    /// The picture behind the buttons of every page that has none of its own.
    pub background: Option<Picture>,
    /// The one behind the whole panel, the sidebar too.
    pub panel_background: Option<Picture>,
    pub long_press_ms: u32,
    pub double_tap_ms: u32,
    /// What it changes of the looks of each widget, for all its buttons that have it. What its
    /// `widget.yaml` says besides is not of a draft: it stays in the file.
    pub widget_looks: BTreeMap<WidgetName, EditLooks>,
}

/// Where a background goes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackgroundOf {
    /// Behind the whole panel, the sidebar too.
    Panel,
    /// Behind the pages without one of their own.
    EveryPage,
    /// Behind that page.
    Page(Place),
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
    /// What a gesture does in one of the other languages of the button.
    ActionIn {
        id: String,
        apart: EditApart,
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
    /// What the widget of a button measures, its look, or whether its number is seen. With what it
    /// measures goes its name, in each language where it is the one Plinth gives it.
    Widget {
        id: String,
        widget: EditWidget,
    },
    /// A button that shows the CPU or the memory as a text has a widget from now on: what a widget
    /// does not take goes, and the value goes from its name, in every language.
    ToWidget {
        id: String,
        widget: EditWidget,
    },
    /// A part of a look of a widget, in the `widget.yaml` of the template and not in its text; `None`
    /// leaves the one the widget comes with.
    WidgetPart {
        widget: WidgetName,
        look: Word,
        part: Word,
        value: Option<PartValue>,
    },
    /// A folder more, at the end of the others, without pages: each of them is
    /// an `AddPage`.
    AddFolder(EditFolder),
    /// A page more, at the end of those of its place, without buttons.
    AddPage(EditPage),
    /// A page goes, with its buttons.
    RemovePage {
        place: Place,
    },
    /// A folder goes, with its pages and their buttons.
    RemoveFolder {
        id: String,
    },
    /// The pages of the root or of `folder` go in this order.
    OrderPages {
        folder: Option<String>,
        pages: Vec<String>,
    },
    /// The name of a page, in `language` if it has it in several; without
    /// `text` it has none, in any language.
    PageName {
        place: Place,
        text: Option<String>,
        language: Option<LanguageTag>,
    },
    /// The name of a folder, in `language` if it has it in several.
    FolderName {
        id: String,
        text: String,
        language: Option<LanguageTag>,
    },
    /// What a folder does after one of its buttons.
    FolderAfterPress {
        id: String,
        after: AfterPress,
    },
    /// The theme the template goes on; its own values stay over it, or all of them go.
    Theme {
        base: Option<String>,
        keep_own: bool,
    },
    /// The picture of a background; `None` takes it away.
    Background {
        of: BackgroundOf,
        image: Option<Picture>,
    },
    /// The size of a page.
    Grid {
        place: Place,
        rows: u16,
        cols: u16,
    },
    /// The title of the template, in `language` if it has it in several;
    /// `None` is the whole title, for every language.
    Title {
        text: String,
        language: Option<LanguageTag>,
    },
    /// The game it is for.
    Game(String),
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

/// What makes `to` of `from`: first the new folders and pages, what is copied, while
/// all of it is there, and what goes; then what changes, what moves and what is new;
/// and last, once nothing is taken from them, the pages and the folders that go, with
/// what changes of the others. A button is the same one while it keeps its
/// id. A copy is made of what `from` has, and what it has of its own is a change
/// of it.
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
    let is_new = |page: &&EditPage| page_at(from, &page.place).is_none();
    let new_folders = to.folders.iter();
    let new_folders = new_folders.filter(|folder| folder_at(from, &folder.id).is_none());
    let mut all: Vec<Change> = new_folders.cloned().map(Change::AddFolder).collect();
    let new_pages = to.pages.iter().filter(is_new);
    all.extend(new_pages.cloned().map(Change::AddPage));
    all.extend(copies().map(|(first, button)| Change::Copy {
        from: first.id.clone(),
        id: button.id.clone(),
        place: button.place.clone(),
        cell: button.cell,
    }));
    // Those of a page that goes, go with it.
    let goes = |place: &Place| page_at(from, place).is_some() && page_at(to, place).is_none();
    all.extend(
        from.buttons
            .iter()
            .filter(|button| !after.contains_key(button.id.as_str()) && !goes(&button.place))
            .map(|button| Change::Remove {
                id: button.id.clone(),
            }),
    );
    for (old, new) in kept().chain(copies()) {
        for gesture in EditGesture::ALL {
            all.extend(action_changes(old, new, gesture));
        }
        // What goes with the text it was goes in that change too.
        let bare = without_text(old, new);
        let old = bare.as_ref().unwrap_or(old);
        all.extend(widget_change(old, new));
        // Its states are written before what each one has, and go all at once.
        let on = states_change(old, new);
        if let Some(on) = on {
            all.push(Change::States {
                id: new.id.clone(),
                on,
            });
        }
        // What is changed of its widget may change its name too: one that is not the one it leaves is
        // said after it. One without a name is given none, which would be an empty one.
        if name_left(old, new).as_ref() != Some(&new.label) {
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
    all.extend(page_changes(from, to));
    all.extend(theme_change(&from.theme, &to.theme));
    all.extend(background_changes(from, to));
    all.extend(
        to.pages
            .iter()
            .filter(|page| !is_new(page) && natural_size(page, from, to) != (page.rows, page.cols))
            .map(|page| Change::Grid {
                place: page.place.clone(),
                rows: page.rows,
                cols: page.cols,
            }),
    );
    all.extend(look_changes(from, to));
    all
}

/// The parts of the looks of the widgets of `template`, each by its widget, its look and its name; `None`
/// for one that cannot be written.
pub fn parts_of(
    template: &EditTemplate,
) -> BTreeMap<(&WidgetName, &Word, &Word), Option<PartValue>> {
    let looks = template.widget_looks.iter();
    let looks = looks.flat_map(|(name, looks)| looks.iter().map(move |look| (name, look)));
    let parts = looks.flat_map(|(name, (look, parts))| {
        let parts = parts.iter();
        parts.map(move |(part, value)| ((name, look, part), value.value(name)))
    });
    parts.collect()
}

/// What changes of the looks of the widgets, part by part, in the order of their names. One that cannot be
/// written is no change: [`parts_of`] says which.
fn look_changes(from: &EditTemplate, to: &EditTemplate) -> Vec<Change> {
    let (was, now) = (parts_of(from), parts_of(to));
    let all: BTreeSet<_> = was.keys().chain(now.keys()).copied().collect();
    let changed = all.into_iter().filter_map(|at| {
        let value = match (was.get(&at), now.get(&at)) {
            (was, Some(Some(now))) if was != Some(&Some(now.clone())) => Some(now.clone()),
            (Some(_), None) => None,
            _ => return None,
        };
        let (widget, look, part) = at;
        Some(Change::WidgetPart {
            widget: widget.clone(),
            look: look.clone(),
            part: part.clone(),
            value,
        })
    });
    changed.collect()
}

/// `old` with nothing of what a widget does not take, if `new` is that button with a
/// widget it did not have.
fn without_text(old: &EditButton, new: &EditButton) -> Option<EditButton> {
    let is_converted = old.widget.is_none() && new.widget.is_some();
    is_converted.then(|| EditButton {
        look: Look {
            icon: None,
            sublabel: None,
            ..old.look.clone()
        },
        ..old.clone()
    })
}

/// What changes of the widget of a button. Nothing takes one away: what was a text is
/// one again in the text it comes from.
fn widget_change(old: &EditButton, new: &EditButton) -> Option<Change> {
    let widget = new.widget.clone()?;
    let id = new.id.clone();
    match &old.widget {
        None => Some(Change::ToWidget { id, widget }),
        Some(was) => (*was != widget).then_some(Change::Widget { id, widget }),
    }
}

/// What `old` is called once it has the widget of `new`, in the language it was opened in: as what
/// [`widget_change`] gives leaves it in the file. `None` if it is not known: a text without a name
/// may have an empty one in the file, or none.
fn name_left(old: &EditButton, new: &EditButton) -> Option<String> {
    let plinths = new.widget.as_ref().and_then(EditWidget::plinths_name);
    match (&old.widget, &new.widget) {
        (None, Some(_)) if old.label.is_empty() => None,
        (None, Some(_)) => {
            let left = without_value(&old.label, old.label_language.as_ref());
            match left.is_empty() {
                true => plinths.map(str::to_string),
                false => Some(left),
            }
        }
        (Some(was), Some(_)) if was.plinths_name() == Some(&old.label) => {
            Some(plinths.unwrap_or(&old.label).to_string())
        }
        _ => Some(old.label.clone()),
    }
}

/// What changes of what `gesture` does between `old` and `new`, in every language.
fn action_changes(old: &EditButton, new: &EditButton, gesture: EditGesture) -> Vec<Change> {
    let mut all = Vec::new();
    let (was, is) = (old.action(gesture), new.action(gesture));
    let others: Vec<&EditApart> = new
        .others(gesture)
        .filter(|one| {
            let mut before = old.others(gesture);
            before.any(|was| was.language == one.language && was.action != one.action)
        })
        .collect();
    // It is what is shown for want of one of their own: it changes where it is.
    let is_there = others
        .iter()
        .any(|one| one.shown && Some(&one.action) == is);
    // What it did in the others went with what it did before: written alone, what it does
    // now would leave them, and so would saying nothing, if it does the same again.
    let have_gone = old.others(gesture).next().is_some() && new.others(gesture).next().is_none();
    let is_again = have_gone && is.is_some();
    if (was != is && !is_there) || is_again {
        let change = |action: Option<&EditAction>| Change::Action {
            id: new.id.clone(),
            face: None,
            gesture,
            action: action.cloned(),
        };
        // Another kind of action takes them away; one of the same kind, put in its place,
        // would leave them.
        let is_alike = was.zip(is).is_some_and(|(was, is)| is_of_a_kind(was, is));
        if have_gone && is_alike {
            all.push(change(None));
        }
        all.push(change(is));
    }
    all.extend(others.into_iter().map(|one| Change::ActionIn {
        id: new.id.clone(),
        apart: one.clone(),
    }));
    all
}

/// Whether two actions are written in the same field.
fn is_of_a_kind(a: &EditAction, b: &EditAction) -> bool {
    let is_named =
        |action: &EditAction| matches!(action, EditAction::App(_) | EditAction::Other(_));
    is_named(a) && is_named(b) || std::mem::discriminant(a) == std::mem::discriminant(b)
}

fn folder_at<'a>(template: &'a EditTemplate, id: &str) -> Option<&'a EditFolder> {
    template.folders.iter().find(|folder| folder.id == id)
}

fn page_at<'a>(template: &'a EditTemplate, place: &Place) -> Option<&'a EditPage> {
    template.pages.iter().find(|page| page.place == *place)
}

/// The pages and the folders of `from` that are not in `to`, and what changes of
/// those that are: their order, their names and what a folder does.
fn page_changes(from: &EditTemplate, to: &EditTemplate) -> Vec<Change> {
    let gone_folders: Vec<&str> = from
        .folders
        .iter()
        .map(|folder| folder.id.as_str())
        .filter(|id| folder_at(to, id).is_none())
        .collect();
    let mut all = Vec::new();
    for page in &from.pages {
        // Those of a folder that goes, go with it.
        let with_folder = matches!(
            &page.place,
            Place::Page { folder: Some(folder), .. } if gone_folders.contains(&folder.as_str())
        );
        if !with_folder && page_at(to, &page.place).is_none() {
            all.push(Change::RemovePage {
                place: page.place.clone(),
            });
        }
    }
    all.extend(gone_folders.iter().map(|id| Change::RemoveFolder {
        id: (*id).to_string(),
    }));

    let mut decks: Vec<Option<&str>> = Vec::new();
    for (deck, _) in to.pages.iter().filter_map(|page| in_deck(&page.place)) {
        if !decks.contains(&deck) {
            decks.push(deck);
        }
    }
    for deck in decks {
        let of = |template: &'_ EditTemplate| -> Vec<String> {
            let pages = template.pages.iter();
            let pages = pages.filter_map(|page| in_deck(&page.place));
            let mine = pages.filter(|(of, _)| *of == deck);
            mine.map(|(_, id)| id.to_string()).collect()
        };
        let (was, is) = (of(from), of(to));
        // As they are once the others are gone and the new ones are at the end.
        let kept = was.iter().filter(|id| is.contains(id));
        let new = is.iter().filter(|id| !was.contains(id));
        if !kept.chain(new).eq(is.iter()) {
            all.push(Change::OrderPages {
                folder: deck.map(str::to_string),
                pages: is,
            });
        }
    }

    for page in &to.pages {
        if page_at(from, &page.place).is_some_and(|was| was.name != page.name) {
            all.push(Change::PageName {
                place: page.place.clone(),
                text: page.name.clone(),
                language: page.name_language.clone(),
            });
        }
    }
    let kept = || {
        let folders = to.folders.iter();
        folders.filter_map(|folder| Some((folder_at(from, &folder.id)?, folder)))
    };
    let named = kept().filter(|(was, is)| was.name != is.name);
    all.extend(named.map(|(_, folder)| Change::FolderName {
        id: folder.id.clone(),
        text: folder.name.clone().unwrap_or_default(),
        language: folder.name_language.clone(),
    }));
    let does = kept().filter(|(was, is)| was.after_press != is.after_press);
    all.extend(does.map(|(_, folder)| Change::FolderAfterPress {
        id: folder.id.clone(),
        after: folder.after_press,
    }));
    all
}

/// What changes of the theme between `was` and `is`. To write none and to write
/// `default` are the same.
fn theme_change(was: &EditTheme, is: &EditTheme) -> Option<Change> {
    let changes = was.name() != is.name() || was.own != is.own;
    changes.then(|| Change::Theme {
        base: is.base.clone(),
        keep_own: is.own > 0,
    })
}

/// The backgrounds that are another one in `to`: that of the panel, that of every
/// page and those of the pages both have. A new page is written with its own.
fn background_changes(from: &EditTemplate, to: &EditTemplate) -> Vec<Change> {
    let pages = to.pages.iter().filter_map(|page| {
        let was = page_at(from, &page.place)?;
        let of = BackgroundOf::Page(page.place.clone());
        Some((of, &was.background, &page.background))
    });
    [
        (
            BackgroundOf::Panel,
            &from.panel_background,
            &to.panel_background,
        ),
        (BackgroundOf::EveryPage, &from.background, &to.background),
    ]
    .into_iter()
    .chain(pages)
    .filter(|(_, was, is)| was != is)
    .map(|(of, _, image)| Change::Background {
        of,
        image: image.clone(),
    })
    .collect()
}

/// The folder of the page at `place`, none for one of the root, and its id.
fn in_deck(place: &Place) -> Option<(Option<&str>, &str)> {
    match place {
        Place::Page { folder, page } => Some((folder.as_deref(), page)),
        Place::Sidebar => None,
    }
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

/// Why a picture the user chose is not put on a button or behind it. `file` is its name.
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

/// Why the `widget.yaml` of a template can only be changed by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByHand {
    /// It is a link, or cannot be opened.
    NotRead,
    /// It is no YAML Plinth reads, or is written in a way that it cannot change.
    NotYaml,
    /// It is as large as one can be, or larger.
    TooLarge,
    UnknownVersion,
    /// Its `looks`, or one of them, are not parts with their values.
    WrongKind,
    /// It uses `&` or `*`.
    Shortcuts,
    /// The template has more of its widgets, all together, than what is read to change it.
    TooMuch,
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
    /// What it changes of this widget is not as it was when it was opened.
    #[error("the file `{0}` changed since it was opened")]
    WidgetChanged(String),
    /// The `widget.yaml` of this widget is the new one and the template is the one there was: the
    /// second could not be written, nor the first one put back.
    #[error("the file `{file}` was written and the template was not: {why}")]
    HalfSaved { file: String, why: String },
    /// What it changes of this widget is in `file`, and is not changed here.
    #[error("the file `{file}` can only be changed by hand: {why:?}")]
    WidgetByHand { file: String, why: ByHand },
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
    /// Nothing opens the folder any more, by its name.
    #[error("nothing would open the folder `{0}`")]
    NoWayIn(String),
    /// There is no way back from the folder, by its name.
    #[error("there would be no way back from the folder `{0}`")]
    NoWayOut(String),
    /// The page is left without buttons, by its name, or its id without one.
    #[error("the page `{name}` would have no buttons")]
    EmptyPage { place: Place, name: String },
    /// The folder has no name, by its id: a new one, or one that had it.
    #[error("the folder `{0}` has no name")]
    NoFolderName(String),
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

    /// A page of two rows and three columns that declares no size: `far` is what
    /// makes it that large.
    fn two_by_three() -> EditTemplate {
        EditTemplate {
            pages: vec![EditPage {
                place: menus(),
                name: Some("Menus".into()),
                name_language: None,
                rows: 2,
                cols: 3,
                min_rows: 0,
                min_cols: 0,
                background: None,
            }],
            folders: Vec::new(),
            buttons: vec![
                button("map", 0, 0),
                button("build", 0, 1),
                button("far", 1, 2),
            ],
            theme: EditTheme::default(),
            background: None,
            panel_background: None,
            long_press_ms: 400,
            double_tap_ms: 300,
            widget_looks: BTreeMap::new(),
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
