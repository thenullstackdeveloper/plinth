//! The widgets on the buttons: what each says it is, its settings, and when its
//! brain is asked.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use plinth_domain::theme::Tone;
use plinth_domain::{
    contrast, nearest_told, Component, ComponentId, Container, ImageRef, LanguageTag, Level,
    ParamValue, PartValue, Readings, Requirement, Rgba8, RuntimeState, Srgb8, Template, Theme,
    ThemeOverrides, TokenPath, TokenValue, Values, WidgetAnswer, WidgetAsk, WidgetLooks,
    WidgetName, WidgetUse, Word, STYLE_TOKENS,
};

use crate::ports::SystemReadings;

/// How often the brain of a widget on screen may have something new to say: as
/// often as the CPU and the memory are read.
pub const ASK_EVERY: Duration = Duration::from_millis(2000);

/// What a widget can read of the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetRead {
    Cpu,
    Memory,
}

/// A text by language, English always among them.
pub type Said = BTreeMap<LanguageTag, String>;

/// What a widget says it is. Whoever makes one has checked that its looks are at
/// least one, and that the limits of a setting [`below`](Setting::below) another
/// leave room to move either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetCard {
    pub name: WidgetName,
    pub version: [u32; 3],
    pub author: String,
    pub title: Said,
    pub description: Said,
    pub reads: Vec<WidgetRead>,
    pub params: Vec<Setting>,
    pub settings: Vec<Setting>,
    pub looks: Vec<LookCard>,
}

/// One setting of a widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub id: Word,
    pub label: Said,
    pub kind: SettingKind,
    /// The setting it is always under.
    pub below: Option<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingKind {
    Number {
        min: i32,
        max: i32,
        default: i32,
        percent: bool,
    },
    Flag {
        default: bool,
    },
    Choice {
        of: Vec<(Word, Said)>,
        default: Word,
    },
}

impl SettingKind {
    /// Whether `value` is of its type, be it one it can have or not.
    fn is_of(&self, value: &ParamValue) -> bool {
        matches!(
            (self, value),
            (Self::Number { .. }, ParamValue::Number(_))
                | (Self::Flag { .. }, ParamValue::Flag(_))
                | (Self::Choice { .. }, ParamValue::Choice(_))
        )
    }

    /// Whether `value` is one it can have: of its type, and within it.
    pub fn takes(&self, value: &ParamValue) -> bool {
        match (self, value) {
            (Self::Number { min, max, .. }, ParamValue::Number(n)) => (min..=max).contains(&n),
            (Self::Flag { .. }, ParamValue::Flag(_)) => true,
            (Self::Choice { of, .. }, ParamValue::Choice(word)) => {
                of.iter().any(|(option, _)| option == word)
            }
            _ => false,
        }
    }

    /// The value it comes with.
    pub fn default(&self) -> ParamValue {
        match self {
            Self::Number { default, .. } => ParamValue::Number(*default),
            Self::Flag { default } => ParamValue::Flag(*default),
            Self::Choice { default, .. } => ParamValue::Choice(default.clone()),
        }
    }
}

/// One of the looks of a widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookCard {
    pub id: Word,
    pub label: Said,
    pub shape: Shape,
    /// Whether the warning changes the key.
    pub warn_key: bool,
    /// Whether the edge of the key beats in the alarm.
    pub beats: bool,
    pub parts: Vec<PartCard>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Square,
    Wide,
}

impl LookCard {
    /// Whether `level` changes the key of a button with it: always the alarm, and the
    /// warning only in the looks that say so.
    pub fn changes_key(&self, level: Level) -> bool {
        match level {
            Level::Ok => false,
            Level::Warn => self.warn_key,
            Level::Alarm => true,
        }
    }
}

impl WidgetCard {
    /// The look a button asks for, or the first one if it asks for none, or for
    /// one the widget does not have.
    pub fn look(&self, asked: Option<&Word>) -> Option<&LookCard> {
        self.looks
            .iter()
            .find(|look| Some(&look.id) == asked)
            .or_else(|| self.looks.first())
    }

    /// Of `readings`, those it says it reads.
    fn read_of(&self, readings: &Readings) -> Readings {
        Readings {
            cpu: readings
                .cpu
                .filter(|_| self.reads.contains(&WidgetRead::Cpu)),
            memory: readings
                .memory
                .filter(|_| self.reads.contains(&WidgetRead::Memory)),
        }
    }
}

/// A part of a look a template can change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartCard {
    pub id: Word,
    pub label: Said,
    /// Of the key, which Plinth paints, and not of the drawing.
    pub on_key: bool,
    pub kind: PartKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartKind {
    Colour {
        from: TokenPath,
        tone: Option<Tone>,
    },
    Image,
    Time {
        min_ms: u32,
        max_ms: u32,
        default_ms: u32,
    },
}

impl PartKind {
    /// Whether `value` is of its type, be it one it can have or not.
    fn is_of(&self, value: &PartValue) -> bool {
        matches!(
            (self, value),
            (Self::Colour { .. }, PartValue::Colour(_))
                | (Self::Image, PartValue::Image(_))
                | (Self::Time { .. }, PartValue::Time(_))
        )
    }

    /// Whether `value` is one it can have: of its type, and within it.
    fn takes(&self, value: &PartValue) -> bool {
        match (self, value) {
            (Self::Time { min_ms, max_ms, .. }, PartValue::Time(time)) => {
                (u128::from(*min_ms)..=u128::from(*max_ms)).contains(&time.as_millis())
            }
            _ => self.is_of(value),
        }
    }
}

/// Why a brain gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetError {
    BadAnswer(String),
    OutOfTime,
    OutOfMemory,
    Crashed(String),
    Off,
    Unknown,
}

/// A part of the drawing of a look that is not told from its key.
#[derive(Debug, Clone, PartialEq)]
pub struct LookFailure {
    pub look: Word,
    pub part: Word,
    /// The level the key and the part are so with.
    pub level: Level,
    /// The contrast of the two, from 1 to 21: the lowest of that of the key at
    /// rest and that of the key while it is touched.
    pub ratio: f64,
}

/// The colours of the drawing of `look` that fall short of 3:1 against the key
/// they are on, in `theme`, on a button with `tone` and `style` over it: each part
/// in each level, on the key that level leaves, at rest and as it is touched, once
/// and by its worst. A part `fill_warn` takes the place of `fill` in that level, and
/// the [`MARK`] is only of the warning; any other is measured in each level.
///
/// `parts` are the colours that somebody wrote over those the look comes with, of
/// the drawing and of the key: they are measured as they are. The others are as
/// [`drawing_colours`] paints them, so one of those is here only if no lightness of
/// its hue is told from that key.
///
/// Over a picture there is nothing to measure: who asks knows whether there is one.
pub fn look_failures(
    theme: &Theme,
    style: &ThemeOverrides,
    tone: Option<Tone>,
    look: &LookCard,
    parts: &BTreeMap<Word, Rgba8>,
) -> Vec<LookFailure> {
    failures_over(theme, &theme.button_style(false, tone, style), look, parts)
}

/// [`look_failures`] over `own`, the colours the button changes of the theme.
fn failures_over(
    theme: &Theme,
    own: &ThemeOverrides,
    look: &LookCard,
    parts: &BTreeMap<Word, Rgba8>,
) -> Vec<LookFailure> {
    let mut failures = Vec::new();
    for level in LEVELS {
        let painted = drawing_colours(look, Some(level), theme, own, parts);
        let grounds = grounds_in(look, level, theme, own, parts);
        for (part, colour) in painted {
            let ratio = worst_of(colour, &grounds);
            if is_painted_in(look, &part, level) && ratio < Requirement::NonText.minimum() {
                failures.push(LookFailure {
                    look: look.id.clone(),
                    part,
                    level,
                    ratio,
                });
            }
        }
    }
    failures
}

/// The colour of each part of the drawing of `look` as it is painted in `level`, in
/// `theme` and over `own`, the colours the button changes of it: the one of `parts`,
/// which somebody wrote, as it is; or the one it comes with, changed just enough to
/// be told from the key it is on ([`nearest_told`]).
///
/// Without a `level`, which is before the brain first answers, a part with a tone of
/// its own is as it comes: it is of a level there is not yet.
pub fn drawing_colours(
    look: &LookCard,
    level: Option<Level>,
    theme: &Theme,
    own: &ThemeOverrides,
    parts: &BTreeMap<Word, Rgba8>,
) -> BTreeMap<Word, Rgba8> {
    let of_drawing = look.parts.iter().filter(|part| !part.on_key);
    of_drawing
        .filter_map(|part| {
            let PartKind::Colour { from, tone } = &part.kind else {
                return None;
            };
            if let Some(written) = parts.get(&part.id) {
                return Some((part.id.clone(), *written));
            }
            let colour = colour_of(from, *tone, own, theme)?;
            if level.is_none() && tone.is_some() {
                return Some((part.id.clone(), colour));
            }
            let on = match level_of(&part.id) {
                Some(own) => own,
                // Where another takes its place it is not painted: it stays as it was.
                None => level
                    .filter(|&level| !has_own(look, &part.id, level))
                    .unwrap_or(Level::Ok),
            };
            let grounds = grounds_in(look, on, theme, own, parts);
            let told = nearest_told(colour, &grounds, Requirement::NonText.minimum());
            Some((part.id.clone(), told.unwrap_or(colour)))
        })
        .collect()
}

/// The contrast of `colour` over the one of `grounds` it is least told from.
fn worst_of(colour: Rgba8, grounds: &[Srgb8]) -> f64 {
    grounds
        .iter()
        .map(|&ground| contrast(colour.over(ground), ground))
        .fold(f64::INFINITY, f64::min)
}

/// The dot of a warning that does not change the key: the part a look paints in that
/// level alone, though its name does not end as those of a level.
const MARK: &str = "mark";

/// Whether the drawing of `look` has its part `id` in `level`: each level has its
/// own, or the one that is for all.
fn is_painted_in(look: &LookCard, id: &Word, level: Level) -> bool {
    match level_of(id) {
        Some(of) => of == level,
        None if id.as_str() == MARK => level == Level::Warn,
        None => !has_own(look, id, level),
    }
}

/// How the parts of a level end.
const OF_LEVELS: [(&str, Level); 2] = [("_warn", Level::Warn), ("_alarm", Level::Alarm)];

/// The level the part `id` is for, which its name says; `None` for one of any.
fn level_of(id: &Word) -> Option<Level> {
    let ends = |(end, _): &&(&str, Level)| id.as_str().ends_with(end);
    OF_LEVELS.iter().find(ends).map(|(_, level)| *level)
}

/// Whether `look` has another part that takes the place of `id` in `level`.
fn has_own(look: &LookCard, id: &Word, level: Level) -> bool {
    let end = OF_LEVELS.iter().find(|(_, of)| *of == level);
    end.is_some_and(|(end, _)| {
        let own = format!("{}{end}", id.as_str());
        look.parts.iter().any(|part| part.id.as_str() == own)
    })
}

/// What is behind the drawing of `look` in `level`: the key at rest and as it is
/// touched, over the page where they are translucent.
fn grounds_in(
    look: &LookCard,
    level: Level,
    theme: &Theme,
    own: &ThemeOverrides,
    parts: &BTreeMap<Word, Rgba8>,
) -> Vec<Srgb8> {
    let page = match theme.get("color.panel.background") {
        Some(TokenValue::Color(page)) => page.opaque(),
        _ => None,
    };
    let keys = keys_in(look, level, theme, own, parts).into_iter();
    keys.filter_map(|key| key.opaque().or_else(|| Some(key.over(page?))))
        .collect()
}

/// The colours of the key of a button with `look` in `level`: at rest and as it is
/// touched.
fn keys_in(
    look: &LookCard,
    level: Level,
    theme: &Theme,
    own: &ThemeOverrides,
    parts: &BTreeMap<Word, Rgba8>,
) -> Vec<Rgba8> {
    let own = match level_style(look, level, theme, parts) {
        Some(of_level) => own.merged(&of_level),
        None => own.clone(),
    };
    let [rest, _, _, pressed, ..] = STYLE_TOKENS;
    let of = |token: &str| match own.get(token).or_else(|| theme.get(token))? {
        TokenValue::Color(colour) => Some(*colour),
        _ => None,
    };
    [rest, pressed].into_iter().filter_map(of).collect()
}

/// The colours the key of a button with `look` has with `level`, or `None` if it
/// does not change: always in the alarm, and with the warning only in the looks that
/// say so. They are the parts `key_…`, `text_…` and `border_…` of the level, those of
/// `parts` if somebody wrote them there; what the key has while it is touched goes
/// with the first, and its icon and its second text with its text.
pub(crate) fn level_style(
    look: &LookCard,
    level: Level,
    theme: &Theme,
    parts: &BTreeMap<Word, Rgba8>,
) -> Option<ThemeOverrides> {
    if !look.changes_key(level) {
        return None;
    }
    let (end, _) = OF_LEVELS.iter().find(|(_, of)| *of == level)?;
    let colour = |token: &str, part: &str, from: Option<&str>| {
        let id = format!("{part}{end}");
        let part = look.parts.iter().find(|one| one.id.as_str() == id)?;
        let PartKind::Colour { from: own, tone } = &part.kind else {
            return None;
        };
        let token = TokenPath::new(token).ok()?;
        let from = from.map_or(Some(own.clone()), |from| TokenPath::new(from).ok())?;
        let written = parts.get(&part.id).copied();
        let nothing = ThemeOverrides::default();
        let colour = written.or_else(|| colour_of(&from, *tone, &nothing, theme))?;
        Some((token, TokenValue::Color(colour)))
    };
    let [background, text, border, pressed, ..] = STYLE_TOKENS;
    let colours: ThemeOverrides = [
        colour(background, "key", None),
        colour(pressed, "key", Some(pressed)),
        colour(text, "text", None),
        colour(border, "border", None),
    ]
    .into_iter()
    .flatten()
    .collect();
    Some(colours.with_icon_following_text())
}

/// The colour of the token `from` for a part of a widget: that of `tone` in
/// `theme`, whatever the button says; or, without one, that of the button, whose
/// own colours are `own`. `None` if it is not a colour.
fn colour_of(
    from: &TokenPath,
    tone: Option<Tone>,
    own: &ThemeOverrides,
    theme: &Theme,
) -> Option<Rgba8> {
    let toned = tone.map(|tone| theme.tone_style(tone));
    let over = toned.as_ref().unwrap_or(own);
    match over
        .get(from.as_str())
        .or_else(|| theme.get(from.as_str()))?
    {
        TokenValue::Color(colour) => Some(*colour),
        _ => None,
    }
}

/// `own`, the colours of a button, as they are seen while what its tap turns is on:
/// those of the theme for a toggle that is on, in the place of those of rest and of
/// the one it has while it is touched, which then it has not.
pub(crate) fn toggled_at_rest(theme: &Theme, own: &ThemeOverrides) -> ThemeOverrides {
    let [background, _, _, pressed, ..] = STYLE_TOKENS;
    let on = |token: &str, from: &str| {
        let on = theme.get(&format!("{}.toggled", from.strip_suffix(".rest")?))?;
        Some((TokenPath::new(token).ok()?, on.clone()))
    };
    let at_rest = STYLE_TOKENS.iter().filter_map(|token| on(token, token));
    own.merged(&at_rest.chain(on(pressed, background)).collect())
}

/// The widgets there are.
pub trait Widgets: Send + Sync {
    /// What each of them says it is, by their names.
    fn cards(&self) -> Vec<Arc<WidgetCard>>;

    /// What the widget says it is.
    fn card(&self, name: &WidgetName) -> Option<Arc<WidgetCard>>;

    fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError>;

    /// The drawing of a look, as SVG, already checked.
    fn look(&self, name: &WidgetName, look: &Word) -> Option<Arc<str>>;

    /// Notes how a question ended. At the third failure in a row, in all the
    /// panels, it gives why the widget stops.
    fn settle(&self, name: &WidgetName, result: Result<(), &WidgetError>) -> Option<Stopped>;
}

/// A widget that is asked no more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    pub why: WidgetError,
}

/// What the drawing of `look` of the widget `name` is called where it is asked
/// for: `performance-meter/radar`.
pub fn look_key(name: &WidgetName, look: &Word) -> String {
    format!("{}/{}", name.as_str(), look.as_str())
}

/// Something of what a template says of a widget that is not used as it is written.
/// Each thing is named as its file writes it: a part by its look, `radar.turn`, and a
/// setting by itself, `cpu_warn`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WidgetNote {
    /// Its file is a link, or cannot be opened.
    NotRead,
    NotYaml,
    TooLarge,
    /// One more widget than those a template can change something of.
    TooMany,
    UnknownVersion,
    /// The file says something that is none of what it has.
    UnknownKey {
        at: String,
    },
    UnknownLook(String),
    UnknownPart {
        look: String,
        part: String,
    },
    UnknownSetting(String),
    WrongKind {
        at: String,
    },
    OutOfRange {
        at: String,
    },
    ImageNotRead {
        at: String,
    },
    /// A limit that is not under the one it has to be, and is moved there.
    Crossed {
        at: String,
    },
    /// A button asks for a widget nobody has.
    Missing {
        button: ComponentId,
        name: String,
    },
}

/// What `template` says of its widgets that `widgets` do not take, each thing once:
/// what its buttons ask for, in their order, and then what it changes of each widget.
/// Of one nobody has, only that, for each of its buttons.
pub fn check_widgets(template: &Template, widgets: &dyn Widgets) -> Vec<(WidgetName, WidgetNote)> {
    let mut notes = Vec::new();
    // A file of somebody else may have thousands of them.
    let mut told = HashSet::new();
    let mut note = |name: &WidgetName, note: WidgetNote| {
        let said = (name.clone(), note);
        if told.insert(said.clone()) {
            notes.push(said);
        }
    };
    for button in template.components() {
        let Some(used) = &button.widget else { continue };
        let Some(card) = widgets.card(&used.name) else {
            let missing = WidgetNote::Missing {
                button: button.id.clone(),
                name: used.name.as_str().to_string(),
            };
            note(&used.name, missing);
            continue;
        };
        let asked = used.look.as_ref();
        if let Some(unknown) = asked.filter(|asked| look_of(&card, asked).is_none()) {
            let unknown = unknown.as_str().to_string();
            note(&used.name, WidgetNote::UnknownLook(unknown));
        }
        for (id, value) in &used.params {
            if let Some(wrong) = wrong_setting(&card.params, id, value) {
                note(&used.name, wrong);
            }
        }
    }
    for (name, changed) in template.widgets() {
        let Some(card) = widgets.card(name) else {
            continue;
        };
        for (id, value) in &changed.settings {
            if let Some(wrong) = wrong_setting(&card.settings, id, value) {
                note(name, wrong);
            }
        }
        for id in resolve(&card, &Values::new(), &changed.settings).moved {
            let at = id.as_str().to_string();
            note(name, WidgetNote::Crossed { at });
        }
        for (id, parts) in &changed.looks {
            let Some(look) = look_of(&card, id) else {
                note(name, WidgetNote::UnknownLook(id.as_str().to_string()));
                continue;
            };
            for (part, value) in parts {
                if let Some(wrong) = wrong_part(look, part, value) {
                    note(name, wrong);
                }
            }
        }
    }
    notes
}

/// The look `id` of `card`, and no other in its place.
fn look_of<'a>(card: &'a WidgetCard, id: &Word) -> Option<&'a LookCard> {
    card.looks.iter().find(|look| look.id == *id)
}

/// What is wrong with `value` for the one of `settings` called `id`, if anything is.
fn wrong_setting(settings: &[Setting], id: &Word, value: &ParamValue) -> Option<WidgetNote> {
    let at = id.as_str().to_string();
    let Some(setting) = settings.iter().find(|setting| setting.id == *id) else {
        return Some(WidgetNote::UnknownSetting(at));
    };
    if !setting.kind.is_of(value) {
        return Some(WidgetNote::WrongKind { at });
    }
    (!setting.kind.takes(value)).then_some(WidgetNote::OutOfRange { at })
}

/// What is wrong with `value` for the part `id` of `look`, if anything is.
fn wrong_part(look: &LookCard, id: &Word, value: &PartValue) -> Option<WidgetNote> {
    let Some(part) = look.parts.iter().find(|part| part.id == *id) else {
        return Some(WidgetNote::UnknownPart {
            look: look.id.as_str().to_string(),
            part: id.as_str().to_string(),
        });
    };
    let at = format!("{}.{}", look.id.as_str(), id.as_str());
    if !part.kind.is_of(value) {
        return Some(WidgetNote::WrongKind { at });
    }
    (!part.kind.takes(value)).then_some(WidgetNote::OutOfRange { at })
}

/// What a template changes of one look of a widget: of each part, only what the look
/// takes there.
pub(crate) struct Changed<'a> {
    pub(crate) look: &'a LookCard,
    /// The colours it writes, of the drawing and of the key.
    pub(crate) colours: BTreeMap<Word, Rgba8>,
    name: &'a WidgetName,
    template: &'a Template,
    parts: Option<&'a BTreeMap<Word, PartValue>>,
}

impl<'a> Changed<'a> {
    /// What `template` changes of `look`, of the widget `name`.
    pub(crate) fn of(template: &'a Template, name: &'a WidgetName, look: &'a LookCard) -> Self {
        let changed: Option<&WidgetLooks> = template.widgets().get(name);
        let mut changed = Self {
            look,
            colours: BTreeMap::new(),
            name,
            template,
            parts: changed.and_then(|changed| changed.looks.get(&look.id)),
        };
        let parts = look.parts.iter();
        let colours = parts.filter_map(|part| match changed.value(part)? {
            PartValue::Colour(colour) => Some((part.id.clone(), *colour)),
            _ => None,
        });
        changed.colours = colours.collect();
        changed
    }

    /// The value the template gives to `part`, if it is one it can have.
    fn value(&self, part: &PartCard) -> Option<&'a PartValue> {
        let written = self.parts?.get(&part.id)?;
        part.kind.takes(written).then_some(written)
    }

    /// Each time of the look, in milliseconds: the one it writes, or the one it comes
    /// with.
    pub(crate) fn times(&self) -> Vec<(Word, u128)> {
        let parts = self.look.parts.iter();
        let times = parts.filter_map(|part| {
            let PartKind::Time { default_ms, .. } = part.kind else {
                return None;
            };
            let ms = match self.value(part) {
                Some(PartValue::Time(time)) => time.as_millis(),
                _ => default_ms.into(),
            };
            Some((part.id.clone(), ms))
        });
        times.collect()
    }

    /// The picture of the key in `level`, `own` being that of the button: the `glass`
    /// of the template, or `own`. Where the level changes the key they would hide its
    /// colours, so there it is only the one the template has for that level,
    /// `glass_warn` or `glass_alarm`.
    pub(crate) fn picture(&self, level: Level, own: Option<ImageRef>) -> Option<ImageRef> {
        if !self.look.changes_key(level) {
            return self.glass("glass").or(own);
        }
        let (end, _) = OF_LEVELS.iter().find(|(_, of)| *of == level)?;
        self.glass(&format!("glass{end}"))
    }

    /// The image of the part `id` of the key.
    fn glass(&self, id: &str) -> Option<ImageRef> {
        let mut parts = self.look.parts.iter();
        let part = parts.find(|part| part.on_key && part.id.as_str() == id)?;
        match self.value(part)? {
            PartValue::Image(path) => self.template.widget_picture(self.name, path),
            _ => None,
        }
    }
}

/// What there is to say of the colours a template writes for a widget.
#[derive(Debug, Clone, PartialEq)]
pub enum ColourNote {
    /// The one of `part` is not told from the key it is on in `level`: the `ratio` they
    /// have, the lowest of all the buttons with that look, and the one they need.
    NotTold {
        look: Word,
        part: Word,
        level: Level,
        ratio: f64,
        required: f64,
    },
    /// Some of them are over a picture, where nobody can measure them.
    OverImage { look: Word },
}

/// What `template` writes for its widgets and is not told from the key, or cannot be
/// measured, each thing once: the colours of the drawings, at 3:1, and those of the
/// text of a key it changes, at 4.5:1. Each button is measured with its own colours and,
/// if its tap turns something, also as it is while that is on. What the template does
/// not write, Plinth chooses so that it is told ([`drawing_colours`]).
pub fn check_colours(template: &Template, widgets: &dyn Widgets) -> Vec<(WidgetName, ColourNote)> {
    // By the widget, the look and the part, and then the level.
    let mut short: BTreeMap<(&WidgetName, Word, Word, usize), (f64, f64)> = BTreeMap::new();
    let mut over: BTreeSet<(&WidgetName, Word)> = BTreeSet::new();
    for container in template.containers() {
        let has_background = has_background(template, &container);
        for button in container.components() {
            let Some(used) = &button.widget else { continue };
            let card = widgets.card(&used.name);
            let card = card.as_deref();
            let Some(look) = card.and_then(|card| card.look(used.look.as_ref())) else {
                continue;
            };
            let changed = Changed::of(template, &used.name, look);
            let behind = Behind {
                image: button.visual.image,
                has_background,
            };
            let measured = measured(template.theme(), button, &changed, behind);
            if measured.is_over_image {
                over.insert((&used.name, look.id.clone()));
            }
            for ((part, place), (ratio, needed)) in measured.short {
                let worst = short
                    .entry((&used.name, look.id.clone(), part, place))
                    .or_insert((f64::INFINITY, needed));
                worst.0 = worst.0.min(ratio);
            }
        }
    }
    let short = short
        .into_iter()
        .map(|((name, look, part, place), (ratio, required))| {
            let level = LEVELS[place];
            let note = ColourNote::NotTold {
                look,
                part,
                level,
                ratio,
                required,
            };
            (name.clone(), note)
        });
    let over = over.into_iter();
    let over = over.map(|(name, look)| (name.clone(), ColourNote::OverImage { look }));
    short.chain(over).collect()
}

const LEVELS: [Level; 3] = [Level::Ok, Level::Warn, Level::Alarm];

/// The pictures that may be behind what a button shows: its own, and that of its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Behind {
    pub image: Option<ImageRef>,
    pub has_background: bool,
}

/// What falls short of the colours somebody wrote for the look of one button.
struct Measured {
    /// By the part and the place of its level in [`LEVELS`]: the lowest contrast there is, and the one it
    /// needs.
    short: BTreeMap<(Word, usize), (f64, f64)>,
    /// Whether some of them are over a picture, and are not measured.
    is_over_image: bool,
}

/// Measures the colours `changed` writes on the key of `button`, in each way it is seen, in `theme`.
fn measured(theme: &Theme, button: &Component, changed: &Changed<'_>, behind: Behind) -> Measured {
    let (look, written) = (changed.look, &changed.colours);
    let mut all = Measured {
        short: BTreeMap::new(),
        is_over_image: false,
    };
    for own in looks_of_key(theme, button) {
        let of_drawing = failures_over(theme, &own, look, written)
            .into_iter()
            .filter(|failure| written.contains_key(&failure.part))
            .map(|failure| (failure, Requirement::NonText));
        let of_text = text_failures(theme, &own, look, written)
            .into_iter()
            .map(|failure| (failure, Requirement::Text));
        let failures: Vec<_> = of_drawing.chain(of_text).collect();
        for (place, level) in LEVELS.into_iter().enumerate() {
            let on_picture = changed.picture(level, behind.image).is_some()
                || behind.has_background
                    && keys_in(look, level, theme, &own, written)
                        .iter()
                        .any(|key| key.opaque().is_none());
            if on_picture {
                all.is_over_image |= is_written_in(look, level, written);
                continue;
            }
            for (failure, needed) in failures.iter().filter(|(one, _)| one.level == level) {
                let worst = all
                    .short
                    .entry((failure.part.clone(), place))
                    .or_insert((f64::INFINITY, needed.minimum()));
                worst.0 = worst.0.min(failure.ratio);
            }
        }
    }
    all
}

/// How the colours of the look of one button are.
#[derive(Debug, Clone, PartialEq)]
pub struct LookColours {
    /// Each one as it is painted in the level it is of, of the drawing and of the key.
    pub colours: BTreeMap<Word, Rgba8>,
    /// Those somebody wrote that are not told from their key, each once and by its worst, with the
    /// contrast they need.
    pub failures: Vec<(Word, f64, f64)>,
    /// Whether some of those somebody wrote are over a picture, where nobody can measure them.
    pub is_over_image: bool,
}

/// How each colour of the look of `button` is painted, and which of those `template` writes are not told
/// from the key it is on, as [`check_colours`] measures them; `None` without a widget there is.
pub fn look_colours(
    template: &Template,
    button: &Component,
    widgets: &dyn Widgets,
    behind: Behind,
) -> Option<LookColours> {
    let used = button.widget.as_ref()?;
    let card = widgets.card(&used.name)?;
    let look = card.look(used.look.as_ref())?;
    let changed = Changed::of(template, &used.name, look);
    let (theme, written) = (template.theme(), &changed.colours);
    let own = theme.button_style(button.quits(), button.tone, &button.style);
    let drawn = LEVELS.map(|level| drawing_colours(look, Some(level), theme, &own, written));
    let colours = look.parts.iter().filter_map(|part| {
        let PartKind::Colour { from, tone } = &part.kind else {
            return None;
        };
        let place = LEVELS
            .iter()
            .position(|&level| is_painted_in(look, &part.id, level))?;
        let painted = match part.on_key {
            false => drawn[place].get(&part.id).copied(),
            true => written
                .get(&part.id)
                .copied()
                .or_else(|| colour_of(from, *tone, &ThemeOverrides::default(), theme)),
        };
        Some((part.id.clone(), painted?))
    });
    let mut worst: BTreeMap<Word, (f64, f64)> = BTreeMap::new();
    let measured = measured(theme, button, &changed, behind);
    for ((part, _), (ratio, needed)) in measured.short {
        let one = worst.entry(part).or_insert((f64::INFINITY, needed));
        one.0 = one.0.min(ratio);
    }
    Some(LookColours {
        is_over_image: measured.is_over_image,
        colours: colours.collect(),
        failures: worst
            .into_iter()
            .map(|(part, (ratio, needed))| (part, ratio, needed))
            .collect(),
    })
}

/// Whether the look `look` of the widget `name` takes `value` as its part `part`.
pub fn takes_part(
    widgets: &dyn Widgets,
    name: &WidgetName,
    look: &Word,
    part: &Word,
    value: &PartValue,
) -> bool {
    let card = widgets.card(name);
    let look = card.as_deref().and_then(|card| look_of(card, look));
    look.is_some_and(|look| wrong_part(look, part, value).is_none())
}

/// Whether there is a picture behind the buttons of `container`.
fn has_background(template: &Template, container: &Container<'_>) -> bool {
    let of_page = match container {
        Container::Page { key, .. } => template.page_background(key),
        Container::Sidebar(_) => None,
    };
    of_page.or(template.panel_background()).is_some()
}

/// The colours `button` changes of `theme` in each way its key is seen: as it is and, if
/// its tap turns something, while that is on.
fn looks_of_key(theme: &Theme, button: &Component) -> Vec<ThemeOverrides> {
    let own = theme.button_style(button.quits(), button.tone, &button.style);
    let on = button.panel_toggle().map(|_| toggled_at_rest(theme, &own));
    std::iter::once(own).chain(on).collect()
}

/// The text of each level that changes the key of `look`, where it is not told from that
/// key and somebody wrote either of the two in `parts`.
fn text_failures(
    theme: &Theme,
    own: &ThemeOverrides,
    look: &LookCard,
    parts: &BTreeMap<Word, Rgba8>,
) -> Vec<LookFailure> {
    let [_, text, ..] = STYLE_TOKENS;
    let of_level = |(end, level): (&str, Level)| {
        let [part, key] = ["text", "key"].map(|part| Word::new(&format!("{part}{end}")));
        let part = part?;
        if !parts.contains_key(&part) && !parts.contains_key(&key?) {
            return None;
        }
        let style = level_style(look, level, theme, parts)?;
        let Some(TokenValue::Color(colour)) = style.get(text) else {
            return None;
        };
        let ratio = worst_of(*colour, &grounds_in(look, level, theme, own, parts));
        (ratio < Requirement::Text.minimum()).then(|| LookFailure {
            look: look.id.clone(),
            part,
            level,
            ratio,
        })
    };
    OF_LEVELS.into_iter().filter_map(of_level).collect()
}

/// Whether `parts` has a colour that is measured in `level`: of what the drawing has then,
/// or of the key and its text, if that level changes them.
fn is_written_in(look: &LookCard, level: Level, parts: &BTreeMap<Word, Rgba8>) -> bool {
    look.parts
        .iter()
        .filter(|part| parts.contains_key(&part.id))
        .any(|part| match part.on_key {
            true => {
                look.changes_key(level)
                    && level_of(&part.id) == Some(level)
                    && !part.id.as_str().starts_with("border")
            }
            false => is_painted_in(look, &part.id, level),
        })
}

/// `widgets`, noting which of them stop as they are asked: [`ask_widgets`] says only what
/// changed in the buttons.
pub struct NotingStops<'a> {
    widgets: &'a dyn Widgets,
    stopped: Mutex<Vec<(WidgetName, Stopped)>>,
}

impl<'a> NotingStops<'a> {
    pub fn new(widgets: &'a dyn Widgets) -> Self {
        Self {
            widgets,
            stopped: Mutex::default(),
        }
    }

    /// Those that stopped since it was made, each once, with why.
    pub fn stopped(self) -> Vec<(WidgetName, Stopped)> {
        self.stopped
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Widgets for NotingStops<'_> {
    fn cards(&self) -> Vec<Arc<WidgetCard>> {
        self.widgets.cards()
    }

    fn card(&self, name: &WidgetName) -> Option<Arc<WidgetCard>> {
        self.widgets.card(name)
    }

    fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        self.widgets.ask(ask)
    }

    fn look(&self, name: &WidgetName, look: &Word) -> Option<Arc<str>> {
        self.widgets.look(name, look)
    }

    fn settle(&self, name: &WidgetName, result: Result<(), &WidgetError>) -> Option<Stopped> {
        let stopped = self.widgets.settle(name, result)?;
        let mut all = self.stopped.lock().unwrap_or_else(PoisonError::into_inner);
        all.push((name.clone(), stopped.clone()));
        Some(stopped)
    }
}

/// No widget at all: every name is unknown.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoWidgets;

impl Widgets for NoWidgets {
    fn cards(&self) -> Vec<Arc<WidgetCard>> {
        Vec::new()
    }

    fn card(&self, _name: &WidgetName) -> Option<Arc<WidgetCard>> {
        None
    }

    fn ask(&self, _ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        Err(WidgetError::Unknown)
    }

    fn look(&self, _name: &WidgetName, _look: &Word) -> Option<Arc<str>> {
        None
    }

    fn settle(&self, _name: &WidgetName, _result: Result<(), &WidgetError>) -> Option<Stopped> {
        None
    }
}

/// The value of each setting of `card`: the user's (`mine`), or the template's,
/// or the one it comes with. One the setting cannot have counts as not said.
///
/// Where a number is not below the one it has to be, the one that is not the
/// user's moves next to the other; with both of them of the user, or neither,
/// the lower one.
pub fn resolve(card: &WidgetCard, mine: &Values, template: &Values) -> Resolved {
    let mut values = Values::new();
    let mut from = BTreeMap::new();
    for setting in &card.settings {
        let said = |by: &Values| {
            by.get(&setting.id)
                .filter(|v| setting.kind.takes(v))
                .cloned()
        };
        let (value, origin) = said(mine)
            .map(|value| (value, Origin::User))
            .or_else(|| said(template).map(|value| (value, Origin::Template)))
            .unwrap_or_else(|| (setting.kind.default(), Origin::BuiltIn));
        values.insert(setting.id.clone(), value);
        from.insert(setting.id.clone(), origin);
    }
    let mut moved = Vec::new();
    for low in &card.settings {
        let Some(high) = &low.below else { continue };
        let low = &low.id;
        let (Some(ParamValue::Number(under)), Some(ParamValue::Number(over))) =
            (values.get(low), values.get(high))
        else {
            continue;
        };
        if under < over {
            continue;
        }
        let of_the_user = |id: &Word| from.get(id) == Some(&Origin::User);
        let (id, to) = if of_the_user(low) && !of_the_user(high) {
            (high, under.saturating_add(1))
        } else {
            (low, over.saturating_sub(1))
        };
        values.insert(id.clone(), ParamValue::Number(to));
        if !moved.contains(id) {
            moved.push(id.clone());
        }
    }
    Resolved {
        values,
        from,
        moved,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub values: Values,
    /// Who said each value.
    pub from: BTreeMap<Word, Origin>,
    /// Those moved to keep a setting below another.
    pub moved: Vec<Word>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    BuiltIn,
    Template,
    User,
}

/// What the widgets of the buttons of `due` read, through `readings`: each thing
/// is asked once, and only if one of them says it reads it. What cannot be read,
/// or is not read, is not there.
pub fn read_for_widgets(
    due: &[ComponentId],
    template: &Template,
    widgets: &dyn Widgets,
    readings: &dyn SystemReadings,
) -> Readings {
    let cards: Vec<Arc<WidgetCard>> = due
        .iter()
        .filter_map(|id| template.find_component(id)?.widget.as_ref())
        .filter_map(|used| widgets.card(&used.name))
        .collect();
    let is_read = |what| cards.iter().any(|card| card.reads.contains(&what));
    Readings {
        cpu: is_read(WidgetRead::Cpu)
            .then(|| readings.cpu_load().ok().flatten())
            .flatten()
            .map(|load| load.min(100)),
        memory: is_read(WidgetRead::Memory)
            .then(|| readings.memory().ok())
            .flatten(),
    }
}

/// Asks the brain of the widget of each button of `due` that has something new
/// to be asked, while `go_on` says so, and keeps what they answer in `state`.
///
/// A brain is told only what its card reads, and is not asked what it has
/// answered already. `go_on` is asked before each question: after it says no
/// nobody else is asked, and who was to be is in [`Asked::left`].
///
/// A question that fails leaves its button without an answer, so it is asked
/// again the next time it is due, and the others are asked all the same; also
/// when what fails is Plinth, which counts as the brain breaking. A widget nobody
/// has is never asked, nor fails. It never sends anything: an answer only
/// changes what a button shows.
pub fn ask_widgets(
    due: &[ComponentId],
    template: &Template,
    state: &mut RuntimeState,
    readings: &Readings,
    widgets: &dyn Widgets,
    mine: &BTreeMap<WidgetName, Values>,
    go_on: &mut dyn FnMut() -> bool,
) -> Asked {
    let mut asked = Asked {
        changed: false,
        left: Vec::new(),
    };
    for id in due {
        let component = template.find_component(id);
        let Some(used) = component.and_then(|one| one.widget.as_ref()) else {
            continue;
        };
        let Some(card) = widgets.card(&used.name) else {
            asked.changed |= state.forget_widget(id);
            continue;
        };
        let of_template = template.widgets().get(&used.name);
        let of_template = of_template.map(|changed| &changed.settings);
        let ask = ask_of(used, &card, readings, mine.get(&used.name), of_template);
        let before = state.widgets().get(id);
        if before.is_some_and(|(question, _)| *question == ask) {
            continue;
        }
        if !asked.left.is_empty() || !go_on() {
            asked.left.push(id.clone());
            continue;
        }
        let answer = catch_unwind(AssertUnwindSafe(|| widgets.ask(&ask)))
            .unwrap_or_else(|panic| Err(WidgetError::Crashed(said_in(panic.as_ref()))));
        // Who it stops for, and what is done then, is of who counts them: see `NotingStops`.
        let _ = widgets.settle(&used.name, answer.as_ref().map(|_| ()));
        match answer {
            Ok(answer) => {
                asked.changed |= before.is_none_or(|(_, said)| *said != answer);
                state.set_widget(id.clone(), ask, answer);
            }
            Err(_) => asked.changed |= state.forget_widget(id),
        }
    }
    asked
}

/// What the brain of `card` is asked for a button that uses it as `used` says,
/// with what the user chose and what its template says.
fn ask_of(
    used: &WidgetUse,
    card: &WidgetCard,
    readings: &Readings,
    mine: Option<&Values>,
    of_template: Option<&Values>,
) -> WidgetAsk {
    let nothing = Values::new();
    let params = card.params.iter().map(|param| {
        let written = used.params.get(&param.id);
        let value = written.filter(|value| param.kind.takes(value)).cloned();
        let value = value.unwrap_or_else(|| param.kind.default());
        (param.id.clone(), value)
    });
    WidgetAsk {
        name: used.name.clone(),
        params: params.collect(),
        settings: resolve(
            card,
            mine.unwrap_or(&nothing),
            of_template.unwrap_or(&nothing),
        )
        .values,
        readings: card.read_of(readings),
    }
}

/// What a panic said, if it is a text.
fn said_in(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("it broke")
        .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// Whether what a button shows changed.
    pub changed: bool,
    /// Those there was no time for: they go in the next round.
    pub left: Vec<ComponentId>,
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::testing::{performance_meter_card, FakeWidgets};
    use plinth_domain::testing::{
        choice, performance_meter, values, word, ComponentBuilder, TemplateFixture,
    };
    use plinth_domain::{
        contrast, Component, Level, MemoryUse, PageId, ParamValue, SidebarSide, Srgb8,
        ThemeCatalog, TokenRule, TokenSpec, TokenValue, WidgetUse, WidgetValue,
    };

    const GIB: u64 = 1024 * 1024 * 1024;

    // --- The settings ---

    fn number(n: i32) -> ParamValue {
        ParamValue::Number(n)
    }

    /// The warning and the alarm of the CPU that `mine` and `template` leave,
    /// and the names of those moved.
    fn cpu_limits(
        mine: &[(&str, ParamValue)],
        template: &[(&str, ParamValue)],
    ) -> ([ParamValue; 2], Vec<String>) {
        let resolved = resolve(&performance_meter_card(), &values(mine), &values(template));
        let limits = ["cpu_warn", "cpu_alarm"].map(|id| resolved.values[&word(id)].clone());
        let moved = resolved.moved.iter().map(|id| id.as_str().to_string());
        (limits, moved.collect())
    }

    #[test]
    fn the_first_that_says_it_wins() {
        let mine = values(&[("cpu_warn", number(60))]);
        let template = values(&[("cpu_warn", number(65)), ("cpu_alarm", number(90))]);

        let resolved = resolve(&performance_meter_card(), &mine, &template);

        assert_eq!(
            resolved.values,
            values(&[
                // The user's, over the template's.
                ("cpu_warn", number(60)),
                // The template's, over the one it comes with.
                ("cpu_alarm", number(90)),
                // Nobody says them.
                ("memory_warn", number(85)),
                ("memory_alarm", number(95)),
            ])
        );
        assert_eq!(
            resolved.from,
            BTreeMap::from([
                (word("cpu_warn"), Origin::User),
                (word("cpu_alarm"), Origin::Template),
                (word("memory_warn"), Origin::BuiltIn),
                (word("memory_alarm"), Origin::BuiltIn),
            ])
        );
        assert_eq!(resolved.moved, vec![]);
    }

    /// A limit the user did not say gives way to the one they did.
    #[test]
    fn a_limit_that_crosses_gives_way_to_the_users() {
        let moved = |id: &str| vec![id.to_string()];
        // The alarm of the user is under the warning it comes with.
        assert_eq!(
            cpu_limits(&[("cpu_alarm", number(60))], &[]),
            ([number(59), number(60)], moved("cpu_warn"))
        );
        // Their warning is over the alarm.
        assert_eq!(
            cpu_limits(&[("cpu_warn", number(90))], &[]),
            ([number(90), number(91)], moved("cpu_alarm"))
        );
        // The same over those of the template.
        assert_eq!(
            cpu_limits(&[("cpu_warn", number(90))], &[("cpu_alarm", number(85))]),
            ([number(90), number(91)], moved("cpu_alarm"))
        );
        // With none of the user, the warning.
        assert_eq!(
            cpu_limits(&[], &[("cpu_warn", number(85))]),
            ([number(79), number(80)], moved("cpu_warn"))
        );
    }

    /// The warning is under the alarm, and not at it.
    #[test]
    fn two_limits_cross_from_the_same_number() {
        assert_eq!(
            cpu_limits(&[("cpu_warn", number(80))], &[]),
            ([number(80), number(81)], vec!["cpu_alarm".to_string()])
        );
        assert_eq!(
            cpu_limits(&[("cpu_warn", number(79))], &[]),
            ([number(79), number(80)], vec![])
        );
    }

    /// Every pair of limits the meter can have, each said by the user or by the template:
    /// the warning is always under the alarm, both are numbers the card takes, and the only
    /// one of the user stays as it was said.
    #[test]
    fn whoever_says_them_two_limits_never_cross() {
        let mut card = performance_meter_card();
        for (setting, (from, to)) in card.settings.iter_mut().zip([(10, 99), (11, 100)]) {
            let SettingKind::Number { min, max, .. } = &mut setting.kind else {
                panic!("{setting:?}");
            };
            (*min, *max) = (from, to);
        }
        let (low, high) = (word("cpu_warn"), word("cpu_alarm"));
        for warn in 10..=99 {
            for alarm in 11..=100 {
                let [warning, alarming] = [("cpu_warn", warn), ("cpu_alarm", alarm)]
                    .map(|(id, n)| values(&[(id, number(n))]));
                let both = values(&[("cpu_warn", number(warn)), ("cpu_alarm", number(alarm))]);
                let nothing = Values::new();
                for (mine, template) in [
                    (&warning, &alarming),
                    (&alarming, &warning),
                    (&warning, &both),
                    (&alarming, &both),
                    (&both, &nothing),
                    (&nothing, &both),
                ] {
                    let what = format!("mine {mine:?}, of the template {template:?}");
                    let resolved = resolve(&card, mine, template);
                    let of = |id: &Word| match resolved.values[id] {
                        ParamValue::Number(n) => n,
                        ref other => panic!("{what}: {other:?}"),
                    };
                    let (under, over) = (of(&low), of(&high));
                    assert!(10 <= under && under < over && over <= 100, "{what}");
                    assert_eq!(resolved.moved.is_empty(), warn < alarm, "{what}");
                    if mine.len() == 1 {
                        for (id, value) in mine {
                            assert_eq!(resolved.values[id], *value, "{what}");
                            assert!(!resolved.moved.contains(id), "{what}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn what_the_widget_does_not_have_is_left_out() {
        let resolved = resolve(
            &performance_meter_card(),
            &values(&[("volume", number(3)), ("cpu_warn", ParamValue::Flag(true))]),
            &values(&[("glow", choice("red")), ("cpu_alarm", choice("high"))]),
        );
        assert_eq!(
            resolved.values,
            values(&[
                ("cpu_warn", number(70)),
                ("cpu_alarm", number(80)),
                ("memory_warn", number(85)),
                ("memory_alarm", number(95)),
            ])
        );
        assert!(resolved.from.values().all(|from| *from == Origin::BuiltIn));
    }

    // --- The questions ---

    /// A button `id` with no tap that shows `widget`.
    fn shows(id: &str, col: u16, widget: WidgetUse) -> Component {
        ComponentBuilder::button(id)
            .at(0, col)
            .no_tap()
            .label(id)
            .widget(widget)
            .build()
    }

    /// A page with a button for each of `all`: its id and its `params`.
    fn page_of(all: &[(&str, &[(&str, ParamValue)])]) -> Template {
        let buttons = (0..).zip(all);
        let buttons = buttons.map(|(col, (id, params))| shows(id, col, performance_meter(params)));
        TemplateFixture::new().page(buttons.collect()).build()
    }

    /// Four buttons, each with something of its own to ask.
    fn four() -> Template {
        page_of(&[
            ("a", &[("measure", choice("cpu"))]),
            ("b", &[("measure", choice("memory"))]),
            ("c", &[("unit", choice("gb"))]),
            (
                "d",
                &[("measure", choice("memory")), ("unit", choice("gb"))],
            ),
        ])
    }

    fn ids(raw: &[&str]) -> Vec<ComponentId> {
        raw.iter().map(|id| ComponentId::new(*id)).collect()
    }

    fn fresh() -> RuntimeState {
        RuntimeState::new(SidebarSide::Right, PageId::declared("p0").unwrap())
    }

    /// The CPU at `cpu`, and `memory_used` GiB in use of 100.
    fn read(cpu: u8, memory_used: u64) -> Readings {
        Readings {
            cpu: Some(cpu),
            memory: Some(MemoryUse {
                total_bytes: 100 * GIB,
                available_bytes: (100 - memory_used) * GIB,
            }),
        }
    }

    /// Asks with all the time there is, and with nothing of the user.
    fn ask_all(
        due: &[&str],
        template: &Template,
        state: &mut RuntimeState,
        readings: &Readings,
        widgets: &FakeWidgets,
    ) -> Asked {
        ask_widgets(
            &ids(due),
            template,
            state,
            readings,
            widgets,
            &BTreeMap::new(),
            &mut || true,
        )
    }

    /// The value the button `id` shows, `None` for the dash.
    fn value_of(state: &RuntimeState, id: &str) -> Option<WidgetValue> {
        let (_, answer) = state.widgets().get(&ComponentId::new(id))?;
        answer.value
    }

    fn all_told(changed: bool) -> Asked {
        Asked {
            changed,
            left: vec![],
        }
    }

    #[test]
    fn a_brain_is_asked_with_its_settings_and_what_it_reads() {
        let template = page_of(&[("ram", &[("measure", choice("memory"))])]);
        let widgets = FakeWidgets::new();
        let mut state = fresh();
        let readings = read(46, 61);

        let asked = ask_all(&["ram"], &template, &mut state, &readings, &widgets);

        assert_eq!(asked, all_told(true));
        let ask = WidgetAsk {
            name: WidgetName::new("performance-meter").unwrap(),
            // The one the template does not write has the one it comes with.
            params: values(&[("measure", choice("memory")), ("unit", choice("percent"))]),
            settings: values(&[
                ("cpu_warn", number(70)),
                ("cpu_alarm", number(80)),
                ("memory_warn", number(85)),
                ("memory_alarm", number(95)),
            ]),
            readings,
        };
        assert_eq!(widgets.asks(), vec![ask.clone()]);
        assert_eq!(widgets.settled(), vec![Ok(())]);
        let kept = state.widgets().get(&ComponentId::new("ram"));
        assert_eq!(kept, Some(&(ask.clone(), FakeWidgets::measured(&ask))));
        assert_eq!(value_of(&state, "ram"), Some(WidgetValue::Percent(61)));
    }

    /// A template made for another version of the widget is shown all the same.
    #[test]
    fn a_param_the_widget_does_not_have_is_the_one_it_comes_with() {
        let params = [
            ("measure", choice("network")),
            ("unit", number(7)),
            ("glow", ParamValue::Flag(true)),
        ];
        let template = page_of(&[("cpu", &params)]);
        let widgets = FakeWidgets::new();

        ask_all(&["cpu"], &template, &mut fresh(), &read(46, 61), &widgets);

        let params: Vec<Values> = widgets.asks().into_iter().map(|ask| ask.params).collect();
        assert_eq!(
            params,
            vec![values(&[
                ("measure", choice("cpu")),
                ("unit", choice("percent"))
            ])]
        );
    }

    #[test]
    fn what_the_user_chose_reaches_the_brain() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::new();
        let mut state = fresh();
        let name = WidgetName::new("performance-meter").unwrap();
        let mut ask_with = |mine: &[(&str, ParamValue)]| {
            ask_widgets(
                &ids(&["cpu"]),
                &template,
                &mut state,
                &read(46, 61),
                &widgets,
                &BTreeMap::from([(name.clone(), values(mine))]),
                &mut || true,
            );
            let (_, answer) = &state.widgets()[&ComponentId::new("cpu")];
            answer.level
        };
        assert_eq!(ask_with(&[]), Level::Ok);
        // The reading is the same, and what is asked is not.
        assert_eq!(ask_with(&[("cpu_warn", number(40))]), Level::Warn);
        assert_eq!(widgets.asks().len(), 2);
    }

    #[test]
    fn a_brain_is_not_asked_twice_for_the_same() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::new();
        let mut state = fresh();
        let mut round = |readings: Readings| {
            let asked = ask_all(&["cpu"], &template, &mut state, &readings, &widgets);
            (asked.changed, widgets.asks().len())
        };
        assert_eq!(round(read(46, 61)), (true, 1));
        assert_eq!(round(read(46, 61)), (false, 1));
        assert_eq!(round(read(47, 61)), (true, 2));
        assert_eq!(round(read(47, 61)), (false, 2));
    }

    /// What it does not say it reads is not told to it, nor asks it again.
    #[test]
    fn a_brain_is_told_only_what_its_card_reads() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::with_card(WidgetCard {
            reads: vec![WidgetRead::Cpu],
            ..performance_meter_card()
        });
        let mut state = fresh();
        for memory in [61, 62] {
            ask_all(&["cpu"], &template, &mut state, &read(46, memory), &widgets);
        }
        let told: Vec<Readings> = widgets.asks().iter().map(|ask| ask.readings).collect();
        assert_eq!(
            told,
            vec![Readings {
                cpu: Some(46),
                memory: None
            }]
        );
    }

    #[test]
    fn the_same_answer_tells_nothing() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::new();
        let same = |level| WidgetAnswer {
            value: None,
            level,
            numbers: BTreeMap::new(),
        };
        widgets.set_brain(move |_| Ok(same(Level::Warn)));
        let mut state = fresh();
        let mut round =
            |cpu: u8| ask_all(&["cpu"], &template, &mut state, &read(cpu, 61), &widgets).changed;
        assert!(round(46));
        assert!(!round(47));
        // Asked, all the same.
        assert_eq!(widgets.asks().len(), 2);
        widgets.set_brain(move |_| Ok(same(Level::Alarm)));
        assert!(round(48));
    }

    #[test]
    fn what_cannot_be_read_is_told_and_never_a_zero() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::new();
        let mut state = fresh();
        ask_all(&["cpu"], &template, &mut state, &read(46, 61), &widgets);
        assert_eq!(value_of(&state, "cpu"), Some(WidgetValue::Percent(46)));

        let nothing = Readings::default();
        let asked = ask_all(&["cpu"], &template, &mut state, &nothing, &widgets);

        assert_eq!(asked, all_told(true));
        assert_eq!(widgets.asks()[1].readings, nothing);
        assert_eq!(value_of(&state, "cpu"), None);
    }

    /// The time is what has been asked, never that of a clock.
    fn ask_up_to(
        most: usize,
        due: &[ComponentId],
        template: &Template,
        state: &mut RuntimeState,
        widgets: &FakeWidgets,
    ) -> Asked {
        let before = widgets.asks().len();
        ask_widgets(
            due,
            template,
            state,
            &read(46, 61),
            widgets,
            &BTreeMap::new(),
            &mut || widgets.asks().len() - before < most,
        )
    }

    #[test]
    fn a_page_of_slow_ones_lets_the_panel_go() {
        let (template, widgets, mut state) = (four(), FakeWidgets::new(), fresh());
        let due = ids(&["a", "b", "c", "d"]);

        let asked = ask_up_to(2, &due, &template, &mut state, &widgets);

        assert_eq!(widgets.asks().len(), 2);
        assert_eq!(
            asked,
            Asked {
                changed: true,
                left: ids(&["c", "d"])
            }
        );
        // The first have theirs already.
        assert_eq!(value_of(&state, "a"), Some(WidgetValue::Percent(46)));
        assert_eq!(value_of(&state, "b"), Some(WidgetValue::Percent(61)));
        assert_eq!(value_of(&state, "c"), None);

        // With no time at all, nobody is asked and nobody is forgotten.
        let (widgets, mut state) = (FakeWidgets::new(), fresh());
        let asked = ask_up_to(0, &due, &template, &mut state, &widgets);
        assert_eq!(widgets.asks(), vec![]);
        assert_eq!(
            asked,
            Asked {
                changed: false,
                left: due
            }
        );
    }

    #[test]
    fn what_was_left_is_asked_in_the_next_round() {
        let (template, widgets, mut state) = (four(), FakeWidgets::new(), fresh());
        let first = ask_up_to(
            3,
            &ids(&["a", "b", "c", "d"]),
            &template,
            &mut state,
            &widgets,
        );
        assert_eq!(first.left, ids(&["d"]));

        let second = ask_up_to(3, &first.left, &template, &mut state, &widgets);

        assert_eq!(second, all_told(true));
        assert_eq!(value_of(&state, "d"), Some(WidgetValue::Percent(61)));
        // Each was asked once, in the order they are in.
        let asked: Vec<Values> = widgets.asks().into_iter().map(|ask| ask.params).collect();
        let of = |measure: &str, unit: &str| {
            values(&[("measure", choice(measure)), ("unit", choice(unit))])
        };
        assert_eq!(
            asked,
            vec![
                of("cpu", "percent"),
                of("memory", "percent"),
                of("cpu", "gb"),
                of("memory", "gb")
            ]
        );
    }

    /// Whatever goes wrong in one, the others of the same round are asked and show
    /// what they read, and it goes back to the dash.
    #[test]
    fn one_that_fails_does_not_touch_the_others() {
        let template = page_of(&[
            ("a", &[("measure", choice("cpu"))]),
            ("bad", &[("unit", choice("gb"))]),
            ("z", &[("measure", choice("memory"))]),
        ]);
        for error in [
            WidgetError::OutOfTime,
            WidgetError::OutOfMemory,
            WidgetError::BadAnswer("x".into()),
            WidgetError::Crashed("y".into()),
        ] {
            let widgets = FakeWidgets::new();
            let mut state = fresh();
            let all = ["a", "bad", "z"];
            ask_all(&all, &template, &mut state, &read(10, 20), &widgets);
            assert_eq!(value_of(&state, "bad"), Some(WidgetValue::Percent(10)));

            let why = error.clone();
            widgets.set_brain(move |ask| {
                if ask.params[&word("unit")] == choice("gb") {
                    Err(why.clone())
                } else {
                    Ok(FakeWidgets::measured(ask))
                }
            });
            let asked = ask_all(&all, &template, &mut state, &read(46, 61), &widgets);

            assert_eq!(asked, all_told(true), "{error:?}");
            assert_eq!(value_of(&state, "a"), Some(WidgetValue::Percent(46)));
            assert_eq!(value_of(&state, "bad"), None, "{error:?}");
            assert_eq!(value_of(&state, "z"), Some(WidgetValue::Percent(61)));
            // Each is told apart, so that only what fails is counted.
            assert_eq!(widgets.settled()[3..], [Ok(()), Err(error), Ok(())]);
        }
    }

    #[test]
    fn a_widget_nobody_has_leaves_its_button_with_a_dash() {
        let gone = WidgetUse {
            name: WidgetName::new("gone").unwrap(),
            ..performance_meter(&[])
        };
        let template = TemplateFixture::new()
            .page(vec![
                shows("gone", 0, gone),
                shows("cpu", 1, performance_meter(&[])),
            ])
            .build();
        let widgets = FakeWidgets::new();
        let mut state = fresh();

        let asked = ask_all(
            &["gone", "cpu"],
            &template,
            &mut state,
            &read(46, 61),
            &widgets,
        );

        assert_eq!(asked.left, vec![]);
        assert_eq!(value_of(&state, "gone"), None);
        assert_eq!(value_of(&state, "cpu"), Some(WidgetValue::Percent(46)));
    }

    #[test]
    fn a_button_without_a_widget_is_not_asked() {
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("plain").build()])
            .build();
        let widgets = FakeWidgets::new();
        let mut state = fresh();

        let asked = ask_all(
            &["plain", "gone"],
            &template,
            &mut state,
            &read(46, 61),
            &widgets,
        );

        assert_eq!(asked, all_told(false));
        assert_eq!(widgets.asks(), vec![]);
        assert_eq!(state, fresh());
    }

    #[test]
    fn with_no_widgets_every_name_is_unknown() {
        let name = WidgetName::new("performance-meter").unwrap();
        assert_eq!(NoWidgets.card(&name), None);
        assert_eq!(NoWidgets.look(&name, &word("radar")), None);
        let ask = WidgetAsk {
            name: name.clone(),
            params: Values::new(),
            settings: Values::new(),
            readings: Readings::default(),
        };
        assert_eq!(NoWidgets.ask(&ask), Err(WidgetError::Unknown));
        for _ in 0..4 {
            assert_eq!(NoWidgets.settle(&name, Err(&WidgetError::Unknown)), None);
        }
    }

    /// What breaks may be the interpreter itself: it counts as the brain's failure,
    /// and nobody else notices.
    #[test]
    fn a_question_that_panics_is_a_failure_as_any_other() {
        let template = page_of(&[
            ("a", &[("measure", choice("cpu"))]),
            ("bad", &[("unit", choice("gb"))]),
            ("z", &[("measure", choice("memory"))]),
        ]);
        let widgets = FakeWidgets::new();
        widgets.set_brain(|ask| {
            assert!(ask.params[&word("unit")] != choice("gb"), "the brain broke");
            Ok(FakeWidgets::measured(ask))
        });
        let mut state = fresh();

        let asked = ask_all(
            &["a", "bad", "z"],
            &template,
            &mut state,
            &read(46, 61),
            &widgets,
        );

        assert_eq!(asked, all_told(true));
        assert_eq!(value_of(&state, "a"), Some(WidgetValue::Percent(46)));
        assert_eq!(state.widgets().get(&ComponentId::new("bad")), None);
        assert_eq!(value_of(&state, "z"), Some(WidgetValue::Percent(61)));
        let settled = widgets.settled();
        assert!(
            matches!(&settled[1], Err(WidgetError::Crashed(why)) if why.contains("the brain broke")),
            "{settled:?}"
        );
    }

    /// It is not taken for an answer: the next time it is due it is asked the same
    /// again, and it may have one.
    #[test]
    fn a_question_that_failed_is_asked_again() {
        let template = page_of(&[("cpu", &[])]);
        let widgets = FakeWidgets::new();
        let mut state = fresh();
        let mut round = || ask_all(&["cpu"], &template, &mut state, &read(46, 61), &widgets);
        widgets.set_brain(|_| Err(WidgetError::OutOfTime));
        assert_eq!(round(), all_told(false));
        assert_eq!(round(), all_told(false));
        widgets.set_brain(|ask| Ok(FakeWidgets::measured(ask)));
        assert_eq!(round(), all_told(true));
        assert_eq!(widgets.asks().len(), 3);
    }

    /// One that its card would not take is as if nobody had said it.
    #[test]
    fn a_limit_out_of_its_range_is_not_said() {
        for out in [0, 101, i32::MIN, i32::MAX] {
            assert_eq!(
                cpu_limits(&[("cpu_warn", number(out))], &[("cpu_warn", number(65))]),
                ([number(65), number(80)], vec![]),
                "{out}"
            );
        }
    }

    /// Each thing is asked of the system once, and only what somebody reads.
    #[test]
    fn only_what_a_widget_reads_is_read() {
        use crate::testing::FakeReadings;

        let template = four();
        let all = ids(&["a", "b", "c", "d"]);
        let system = || {
            let readings = FakeReadings::new();
            readings.set_cpu_load(Ok(Some(46)));
            readings.set_memory(read(0, 61).memory);
            readings
        };
        let readings = system();
        let both = read_for_widgets(&all, &template, &FakeWidgets::new(), &readings);
        assert_eq!(both, read(46, 61));
        assert_eq!((readings.cpu_load_calls(), readings.memory_calls()), (1, 1));

        let readings = system();
        let only_memory = FakeWidgets::with_card(WidgetCard {
            reads: vec![WidgetRead::Memory],
            ..performance_meter_card()
        });
        let one = read_for_widgets(&all, &template, &only_memory, &readings);
        assert_eq!((one.cpu, one.memory), (None, read(0, 61).memory));
        assert_eq!((readings.cpu_load_calls(), readings.memory_calls()), (0, 1));

        let readings = system();
        let none = read_for_widgets(&all, &template, &NoWidgets, &readings);
        assert_eq!(none, Readings::default());
        assert_eq!((readings.cpu_load_calls(), readings.memory_calls()), (0, 0));
    }

    // --- The colours of a drawing ---

    const KEY: &str = "color.button.background.rest";
    const TOUCHED: &str = "color.button.background.pressed";
    const ICON: &str = "color.button.icon.rest";

    fn grey(level: u8) -> Rgba8 {
        Rgba8 {
            r: level,
            g: level,
            b: level,
            a: 255,
        }
    }

    /// A theme of dark keys with a light icon and light keys for the tone `muted`,
    /// where everything of a drawing is told from its key, but for `changes`.
    fn theme_with(changes: &[(&str, Rgba8)]) -> Theme {
        let red = Rgba8 {
            r: 0xe0,
            g: 0x20,
            b: 0x20,
            a: 255,
        };
        let mut colours: BTreeMap<&str, Rgba8> = BTreeMap::from([
            ("color.panel.background", grey(0)),
            (KEY, grey(0)),
            (TOUCHED, grey(0x10)),
            (ICON, grey(0xff)),
            ("color.button.text.rest", grey(0xff)),
            ("color.button.border", grey(0xff)),
            ("color.tone.danger.background.rest", grey(0x04)),
            ("color.tone.danger.background.pressed", grey(0x08)),
            ("color.tone.danger.text", grey(0xff)),
            ("color.tone.danger.icon", grey(0xff)),
            ("color.tone.danger.border", red),
            ("color.tone.warning.background.rest", grey(0x04)),
            ("color.tone.warning.background.pressed", grey(0x08)),
            ("color.tone.warning.text", grey(0xff)),
            ("color.tone.warning.icon", grey(0xff)),
            ("color.tone.warning.border", grey(0xff)),
            ("color.tone.muted.background.rest", grey(0xf0)),
            ("color.tone.muted.background.pressed", grey(0xff)),
            ("color.tone.muted.text", grey(0)),
            ("color.tone.muted.icon", grey(0)),
            ("color.tone.muted.border", grey(0)),
        ]);
        colours.extend(changes.iter().copied());
        let specs = colours.into_iter().map(|(path, colour)| TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default: TokenValue::Color(colour),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        });
        ThemeCatalog::new(specs.collect()).unwrap().defaults()
    }

    /// What a button changes of the theme.
    fn own(colours: &[(&str, Rgba8)]) -> ThemeOverrides {
        let colours = colours.iter().map(|(path, colour)| {
            let path = TokenPath::new(path).unwrap();
            (path, TokenValue::Color(*colour))
        });
        colours.collect()
    }

    /// Each part of `look` that is not told from its key, with its level and what
    /// it has, in order.
    fn failures_of(
        look: &str,
        theme: &Theme,
        style: &ThemeOverrides,
        tone: Option<Tone>,
        parts: &[(&str, Rgba8)],
    ) -> Vec<(String, &'static str, f64)> {
        let card = performance_meter_card();
        let look = card.look(Some(&word(look))).unwrap();
        let parts = parts.iter().map(|(id, colour)| (word(id), *colour));
        let mut all: Vec<_> = look_failures(theme, style, tone, look, &parts.collect())
            .into_iter()
            .map(|failure| {
                assert_eq!(failure.look, look.id);
                let level = match failure.level {
                    Level::Ok => "ok",
                    Level::Warn => "warn",
                    Level::Alarm => "alarm",
                };
                // Two decimals, as a contrast is said.
                let ratio = (failure.ratio * 100.0).round() / 100.0;
                (failure.part.as_str().to_string(), level, ratio)
            })
            .collect();
        all.sort_by(|a, b| a.partial_cmp(b).unwrap());
        all
    }

    /// Of the theme with `changes`, with nothing of the button, and `parts` as somebody
    /// wrote them: those the look comes with are always told.
    fn written_failures(
        look: &str,
        changes: &[(&str, Rgba8)],
        parts: &[(&str, Rgba8)],
    ) -> Vec<(String, &'static str, f64)> {
        let nothing = ThemeOverrides::default();
        failures_of(look, &theme_with(changes), &nothing, None, parts)
    }

    fn of(a: Rgba8, b: Rgba8) -> f64 {
        let opaque = |colour: Rgba8| -> Srgb8 { colour.opaque().unwrap() };
        (contrast(opaque(a), opaque(b)) * 100.0).round() / 100.0
    }

    /// Neither its images nor its times have a contrast.
    #[test]
    fn a_drawing_told_from_its_key_says_nothing() {
        for look in ["radar", "gauge"] {
            assert_eq!(written_failures(look, &[], &[]), [], "{look}");
        }
    }

    /// Once, by the worst of the two.
    #[test]
    fn a_drawing_is_measured_on_its_key_at_rest_and_as_it_is_touched() {
        let dim = grey(0x70);
        for (rest, touched) in [(grey(0), grey(0x50)), (grey(0x50), grey(0))] {
            assert!(of(dim, grey(0)) > 3.0 && of(dim, grey(0x50)) < 3.0);
            let key = [(KEY, rest), (TOUCHED, touched)];
            let failures = written_failures("gauge", &key, &[("fill", dim)]);
            let ratio = of(dim, grey(0x50));
            assert_eq!(failures, [("fill".to_string(), "ok", ratio)]);
        }
    }

    /// 3:1, as an icon.
    #[test]
    fn a_drawing_is_told_just_under_its_limit() {
        let fails = |level: u8| {
            let parts = [("fill", grey(level))];
            !written_failures("gauge", &[(TOUCHED, grey(0))], &parts).is_empty()
        };
        let on_black =
            |level: u8| contrast(grey(level).opaque().unwrap(), grey(0).opaque().unwrap());
        assert!(on_black(0x59) < 3.0 && on_black(0x5a) > 3.0);
        assert!(fails(0x59));
        assert!(!fails(0x5a));
    }

    /// The key of the warning only where the look changes it.
    #[test]
    fn each_level_is_measured_on_the_key_it_leaves() {
        let light = [
            ("color.tone.warning.background.rest", grey(0xff)),
            ("color.tone.warning.background.pressed", grey(0xff)),
        ];
        assert_eq!(
            written_failures("gauge", &light, &[("fill_warn", grey(0xff))]),
            [("fill_warn".to_string(), "warn", 1.0)]
        );
        // The radar warns with a dot, on the key it had.
        assert_eq!(
            written_failures("radar", &light, &[("signal", grey(0xff))]),
            []
        );
        // So does any that says so, though it has a colour for it.
        let calm = LookCard {
            warn_key: false,
            ..performance_meter_card()
                .look(Some(&word("gauge")))
                .unwrap()
                .clone()
        };
        let (theme, nothing) = (theme_with(&light), ThemeOverrides::default());
        assert_eq!(
            look_failures(
                &theme,
                &nothing,
                None,
                &calm,
                &[(word("fill_warn"), grey(0xff))].into()
            ),
            []
        );
        let light = [("color.tone.danger.background.pressed", grey(0xff))];
        for (look, part) in [("gauge", "fill_alarm"), ("radar", "signal_alarm")] {
            let failures = written_failures(look, &light, &[(part, grey(0xff))]);
            assert!(
                failures.contains(&(part.to_string(), "alarm", 1.0)),
                "{failures:?}"
            );
            assert!(failures.iter().all(|(_, level, _)| *level == "alarm"));
        }
    }

    /// The dot of the warning is on the key of the button, whatever it is.
    #[test]
    fn the_dot_of_the_warning_is_measured_too() {
        let failures = written_failures("radar", &[], &[("mark", grey(0x08))]);
        assert!(
            failures
                .iter()
                .any(|(part, level, _)| part == "mark" && *level == "warn"),
            "{failures:?}"
        );
        assert!(
            failures.iter().all(|(part, ..)| part == "mark"),
            "{failures:?}"
        );
    }

    /// Over those it comes with, whichever they are.
    #[test]
    fn the_colours_somebody_changed_are_the_ones_measured() {
        let theme = theme_with(&[]);
        let nothing = ThemeOverrides::default();
        let changed = |parts: &[(&str, Rgba8)]| failures_of("radar", &theme, &nothing, None, parts);
        // One drawing for the two levels: it is not told in either.
        assert_eq!(
            changed(&[("signal", grey(0))]),
            ["ok", "warn"].map(|level| ("signal".to_string(), level, 1.0))
        );
        let white = grey(0xff);
        // What the look comes with is told from the key somebody wrote.
        assert_eq!(changed(&[("key_alarm", white)]), []);
        let failures = changed(&[("key_alarm", white), ("signal_alarm", white)]);
        assert!(
            failures.contains(&("signal_alarm".to_string(), "alarm", 1.0)),
            "{failures:?}"
        );
        assert!(failures.iter().all(|(_, level, _)| *level == "alarm"));
    }

    /// A part with a tone of its own is not of the button, nor is the key of the
    /// alarm.
    #[test]
    fn the_colours_of_the_button_are_those_of_its_calm() {
        let theme = theme_with(&[]);
        let nothing = ThemeOverrides::default();
        let on = |style: &ThemeOverrides, tone, parts: &[(&str, Rgba8)]| {
            failures_of("gauge", &theme, style, tone, parts)
        };
        let white = [("fill", grey(0xff)), ("fill_warn", grey(0xff))];
        let light = own(&[(KEY, grey(0xff)), (TOUCHED, grey(0xff))]);
        assert_eq!(on(&light, None, &[]), []);
        assert_eq!(on(&light, None, &white), [("fill".to_string(), "ok", 1.0)]);
        // The tone brings its key and its icon, and the style goes over it.
        let muted = Some(Tone::Muted);
        assert_eq!(on(&nothing, muted, &[]), []);
        assert_eq!(on(&own(&[(ICON, grey(0xf0))]), muted, &[]), []);
        let light = [("fill", grey(0xf0))];
        assert_eq!(
            on(&nothing, muted, &light),
            [("fill".to_string(), "ok", 1.0)]
        );
    }

    #[test]
    fn a_translucent_key_shows_the_page_under_it() {
        let clear = Rgba8 { a: 0, ..grey(0) };
        let light = [("color.panel.background", grey(0xff))];
        let seen = own(&[(KEY, clear)]);
        let white = [("fill", grey(0xff))];
        let on =
            |page: &[(&str, Rgba8)]| failures_of("gauge", &theme_with(page), &seen, None, &white);
        assert_eq!(on(&[]), []);
        assert_eq!(on(&light), [("fill".to_string(), "ok", 1.0)]);
    }

    // --- What a template changes of a widget ---

    use plinth_domain::{
        Action, AfterPress, AppAction, FolderId, NavIntent, PartValue, WidgetLooks,
    };

    /// A page with the meters `uses`, by their ids, in a template that changes of them what
    /// `settings` and `looks` say.
    fn that_changes(
        uses: &[(&str, WidgetUse)],
        settings: &[(&str, ParamValue)],
        looks: &[(&str, &[(&str, PartValue)])],
    ) -> Template {
        let buttons = (0..).zip(uses);
        let buttons = buttons.map(|(col, (id, used))| shows(id, col, used.clone()));
        let looks = looks.iter().map(|(look, parts)| {
            let parts = parts.iter().map(|(id, value)| (word(id), value.clone()));
            (word(look), parts.collect())
        });
        let changed = WidgetLooks {
            settings: values(settings),
            looks: looks.collect(),
        };
        TemplateFixture::new()
            .page(buttons.collect())
            .builder()
            .widgets(BTreeMap::from([(performance_meter(&[]).name, changed)]))
            .build()
            .unwrap()
    }

    fn one_meter() -> Vec<(&'static str, WidgetUse)> {
        vec![("cpu", performance_meter(&[]))]
    }

    /// What is said of `template`, all of `performance-meter`, in an order of its own.
    fn said_of(template: &Template) -> Vec<WidgetNote> {
        let notes = check_widgets(template, &FakeWidgets::new());
        let meter = performance_meter(&[]).name;
        assert!(notes.iter().all(|(name, _)| *name == meter), "{notes:?}");
        sorted(notes.into_iter().map(|(_, note)| note).collect())
    }

    fn sorted(mut notes: Vec<WidgetNote>) -> Vec<WidgetNote> {
        notes.sort_by_key(|note| format!("{note:?}"));
        notes
    }

    fn seconds(tenths: u64) -> PartValue {
        PartValue::Time(Duration::from_millis(tenths * 100))
    }

    fn glass() -> PartValue {
        PartValue::Image(plinth_domain::ImagePath::parse("glass.png").unwrap())
    }

    /// C17: the limits of the template are those of its brains, but for what the user says.
    #[test]
    fn the_limits_of_the_template_reach_the_brain() {
        let template = that_changes(
            &one_meter(),
            &[("cpu_warn", number(30)), ("cpu_alarm", number(40))],
            &[],
        );
        let asked = |mine: &[(&str, ParamValue)]| {
            let widgets = FakeWidgets::new();
            let mine = BTreeMap::from([(performance_meter(&[]).name, values(mine))]);
            ask_widgets(
                &ids(&["cpu"]),
                &template,
                &mut fresh(),
                &read(35, 61),
                &widgets,
                &mine,
                &mut || true,
            );
            let settings = widgets.asks()[0].settings.clone();
            ["cpu_warn", "cpu_alarm", "memory_warn"].map(|id| settings[&word(id)].clone())
        };
        assert_eq!(asked(&[]), [number(30), number(40), number(85)]);
        assert_eq!(
            asked(&[("cpu_alarm", number(50))]),
            [number(30), number(50), number(85)]
        );
        // The one that gives way is not that of the user.
        assert_eq!(
            asked(&[("cpu_warn", number(60))]),
            [number(60), number(61), number(85)]
        );
    }

    #[test]
    fn a_template_that_changes_what_there_is_says_nothing() {
        let all = that_changes(
            &[
                ("cpu", performance_meter(&[("measure", choice("cpu"))])),
                (
                    "ram",
                    WidgetUse {
                        look: Some(word("gauge")),
                        ..performance_meter(&[("unit", choice("gb"))])
                    },
                ),
            ],
            // The ends of the range are in it.
            &[("cpu_warn", number(1)), ("cpu_alarm", number(100))],
            &[
                (
                    "radar",
                    &[
                        ("signal", PartValue::Colour(grey(0xff))),
                        ("key_alarm", PartValue::Colour(grey(0))),
                        ("glass", glass()),
                        ("turn", seconds(200)),
                    ],
                ),
                (
                    "gauge",
                    &[("glass_warn", glass()), ("glass_alarm", glass())],
                ),
            ],
        );
        assert_eq!(said_of(&all), []);
        let quickest = that_changes(&one_meter(), &[], &[("radar", &[("turn", seconds(10))])]);
        assert_eq!(said_of(&quickest), []);
        // And one that changes nothing.
        let nothing = page_of(&[("cpu", &[])]);
        assert_eq!(check_widgets(&nothing, &FakeWidgets::new()), []);
        let without = TemplateFixture::new().page(vec![ComponentBuilder::button("map").build()]);
        assert_eq!(check_widgets(&without.build(), &FakeWidgets::new()), []);
    }

    /// C19: what the widget does not have, or cannot have, each by its name.
    #[test]
    fn what_the_widget_does_not_take_is_told() {
        let at = |at: &str| at.to_string();
        let white = PartValue::Colour(grey(0xff));
        let in_settings = [
            (
                "cpu_wran",
                number(75),
                WidgetNote::UnknownSetting(at("cpu_wran")),
            ),
            // It is of the button, and not of the widget.
            (
                "measure",
                choice("cpu"),
                WidgetNote::UnknownSetting(at("measure")),
            ),
            (
                "cpu_warn",
                ParamValue::Flag(true),
                WidgetNote::WrongKind { at: at("cpu_warn") },
            ),
            (
                "cpu_warn",
                choice("high"),
                WidgetNote::WrongKind { at: at("cpu_warn") },
            ),
            (
                "cpu_warn",
                number(0),
                WidgetNote::OutOfRange { at: at("cpu_warn") },
            ),
            (
                "cpu_alarm",
                number(101),
                WidgetNote::OutOfRange {
                    at: at("cpu_alarm"),
                },
            ),
            (
                "cpu_alarm",
                number(-5),
                WidgetNote::OutOfRange {
                    at: at("cpu_alarm"),
                },
            ),
        ];
        for (id, value, said) in in_settings {
            let template = that_changes(&one_meter(), &[(id, value.clone())], &[]);
            assert_eq!(said_of(&template), [said], "{id}: {value:?}");
        }
        let unknown = |part: &str| WidgetNote::UnknownPart {
            look: at("radar"),
            part: at(part),
        };
        let wrong = |place: &str| WidgetNote::WrongKind { at: at(place) };
        let out = |place: &str| WidgetNote::OutOfRange { at: at(place) };
        let in_radar = [
            ("sinal", white.clone(), unknown("sinal")),
            // Another look has it.
            ("fill", white.clone(), unknown("fill")),
            ("key_warn", white.clone(), unknown("key_warn")),
            // Its warning does not change the key.
            ("glass_warn", glass(), unknown("glass_warn")),
            ("signal", glass(), wrong("radar.signal")),
            ("signal", seconds(20), wrong("radar.signal")),
            ("key_alarm", glass(), wrong("radar.key_alarm")),
            ("glass", white.clone(), wrong("radar.glass")),
            ("turn", white.clone(), wrong("radar.turn")),
            ("turn", seconds(9), out("radar.turn")),
            ("turn", seconds(201), out("radar.turn")),
            ("turn", seconds(0), out("radar.turn")),
        ];
        for (id, value, said) in in_radar {
            let template = that_changes(&one_meter(), &[], &[("radar", &[(id, value.clone())])]);
            assert_eq!(said_of(&template), [said], "{id}: {value:?}");
        }
        let sonar = that_changes(&one_meter(), &[], &[("sonar", &[("signal", white)])]);
        assert_eq!(said_of(&sonar), [WidgetNote::UnknownLook(at("sonar"))]);
    }

    /// C19: with several, all of them.
    #[test]
    fn all_that_the_widget_does_not_take_is_told() {
        let white = PartValue::Colour(grey(0xff));
        let template = that_changes(
            &one_meter(),
            &[("cpu_wran", number(75)), ("memory_warn", number(0))],
            &[
                (
                    "radar",
                    &[
                        ("sinal", white.clone()),
                        ("turn", seconds(500)),
                        ("mark", white),
                    ],
                ),
                ("sonar", &[]),
            ],
        );
        let expected = vec![
            WidgetNote::UnknownSetting("cpu_wran".into()),
            WidgetNote::OutOfRange {
                at: "memory_warn".into(),
            },
            WidgetNote::UnknownPart {
                look: "radar".into(),
                part: "sinal".into(),
            },
            WidgetNote::OutOfRange {
                at: "radar.turn".into(),
            },
            WidgetNote::UnknownLook("sonar".into()),
        ];
        assert_eq!(said_of(&template), sorted(expected));
    }

    /// The warning is the one that moves, and so the one that is named.
    #[test]
    fn limits_of_the_template_that_cross_are_told() {
        let crossed =
            |settings: &[(&str, ParamValue)]| said_of(&that_changes(&one_meter(), settings, &[]));
        let at = |at: &str| vec![WidgetNote::Crossed { at: at.into() }];
        assert_eq!(
            crossed(&[("cpu_warn", number(90)), ("cpu_alarm", number(50))]),
            at("cpu_warn")
        );
        // They cross from the same number.
        assert_eq!(
            crossed(&[("memory_warn", number(50)), ("memory_alarm", number(50))]),
            at("memory_warn")
        );
        // It is not under the alarm the widget comes with, 80.
        assert_eq!(crossed(&[("cpu_warn", number(85))]), at("cpu_warn"));
        assert_eq!(
            crossed(&[("cpu_warn", number(49)), ("cpu_alarm", number(50))]),
            []
        );
    }

    /// C22: the one of each button, wherever it is, and nothing of what it would change, which
    /// nobody here can tell.
    #[test]
    fn a_widget_nobody_has_is_told_by_its_button() {
        let gone = WidgetUse {
            name: WidgetName::new("not-here").unwrap(),
            look: Some(word("dial")),
            ..performance_meter(&[("speed", number(3))])
        };
        let changed = WidgetLooks {
            settings: values(&[("speed", number(3))]),
            looks: BTreeMap::from([(
                word("dial"),
                BTreeMap::from([(word("hand"), PartValue::Colour(grey(0)))]),
            )]),
        };
        let open = Action::App(AppAction::Navigate(NavIntent::OpenFolder(
            FolderId::new("more").unwrap(),
        )));
        let back = Action::App(AppAction::Navigate(NavIntent::Back));
        let template = TemplateFixture::new()
            .page(vec![
                shows("first", 0, gone.clone()),
                shows("cpu", 1, performance_meter(&[])),
                ComponentBuilder::button("open").at(0, 2).tap(open).build(),
            ])
            .folder(
                "more",
                AfterPress::Close,
                vec![vec![
                    shows("second", 0, gone.clone()),
                    ComponentBuilder::button("back").at(0, 1).tap(back).build(),
                ]],
            )
            .builder()
            .widgets(BTreeMap::from([(gone.name.clone(), changed)]))
            .build()
            .unwrap();
        let missing = |id: &str| {
            (
                gone.name.clone(),
                WidgetNote::Missing {
                    button: ComponentId::new(id),
                    name: "not-here".into(),
                },
            )
        };
        assert_eq!(
            check_widgets(&template, &FakeWidgets::new()),
            [missing("first"), missing("second")]
        );
        assert_eq!(check_widgets(&template, &NoWidgets).len(), 3);
    }

    /// A button that asks for what its widget does not have has what it comes with, and it is
    /// told: its look, and each of its `params`, by its name.
    #[test]
    fn what_a_button_asks_for_and_is_not_there_is_told() {
        let dial = WidgetUse {
            look: Some(word("dial")),
            ..performance_meter(&[])
        };
        let notes = said_of(&that_changes(&[("cpu", dial)], &[], &[]));
        assert_eq!(notes, [WidgetNote::UnknownLook("dial".into())]);
        for (param, value) in [("measure", choice("network")), ("glow", number(3))] {
            let used = performance_meter(&[(param, value)]);
            let notes = said_of(&that_changes(&[("cpu", used)], &[], &[]));
            assert_eq!(notes.len(), 1, "{param}: {notes:?}");
            assert!(format!("{notes:?}").contains(param), "{notes:?}");
        }
    }

    /// C20: a translucent key lets through what is behind it, and a picture there cannot be
    /// measured either; a solid one hides it.
    #[test]
    fn a_picture_seen_through_the_key_is_not_measured() {
        let clear = Rgba8 { a: 0x80, ..grey(0) };
        let black = BTreeMap::from([(word("signal"), PartValue::Colour(grey(0)))]);
        let changed = WidgetLooks {
            settings: Values::new(),
            looks: BTreeMap::from([(word("radar"), black)]),
        };
        let behind = plinth_domain::ImageAsset {
            origin: plinth_domain::ImageOrigin::File(
                plinth_domain::ImagePath::parse("behind.png").unwrap(),
            ),
            kind: plinth_domain::ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: Arc::from(&b"png"[..]),
        };
        let said = |key: Rgba8, of_the_page: bool, of_the_panel: bool| {
            let mut button = shows("cpu", 0, performance_meter(&[]));
            button.style = own(&[(KEY, key), (TOUCHED, key)]);
            let image = |has: bool| has.then_some(ImageRef(0));
            let template = TemplateFixture::new()
                .page(vec![button])
                .builder()
                .images(vec![behind.clone()])
                .theme(theme_with(&[]))
                .background(image(of_the_page))
                .panel_background(image(of_the_panel))
                .widgets(BTreeMap::from([(
                    performance_meter(&[]).name,
                    changed.clone(),
                )]))
                .build()
                .unwrap();
            let notes = check_colours(&template, &FakeWidgets::new()).into_iter();
            let notes = notes.map(|(_, note)| match note {
                ColourNote::NotTold { level, .. } => format!("{level:?}"),
                ColourNote::OverImage { .. } => "over".into(),
            });
            notes.collect::<Vec<_>>()
        };
        assert_eq!(said(clear, false, false), ["Ok", "Warn"]);
        assert_eq!(said(clear, true, false), ["over"]);
        assert_eq!(said(clear, false, true), ["over"]);
        assert_eq!(said(grey(0), true, true), ["Ok", "Warn"]);
    }

    /// What a key says on a colour the template writes is read too, though the template does
    /// not write its text.
    #[test]
    fn the_text_of_a_key_it_changes_is_measured() {
        let of = |parts: &[(&str, PartValue)]| {
            let template = that_changes(&one_meter(), &[], &[("radar", parts)]);
            let template = TemplateFixture::new()
                .page(template.pages()[0].components().to_vec())
                .builder()
                .theme(theme_with(&[]))
                .widgets(template.widgets().clone())
                .build()
                .unwrap();
            let notes = check_colours(&template, &FakeWidgets::new()).into_iter();
            let notes = notes.map(|(_, note)| match note {
                ColourNote::NotTold {
                    part,
                    level,
                    required,
                    ..
                } => (part.as_str().to_string(), level, required),
                ColourNote::OverImage { .. } => panic!("there is no picture"),
            });
            notes.collect::<Vec<_>>()
        };
        let text = |required| ("text_alarm".to_string(), Level::Alarm, required);
        // Its text is white, and nobody says another.
        let white = ("key_alarm", PartValue::Colour(grey(0xff)));
        assert_eq!(of(std::slice::from_ref(&white)), [text(4.5)]);
        let black = ("text_alarm", PartValue::Colour(grey(0)));
        assert_eq!(of(&[white, black]), []);
        // 4:1 is enough for a drawing, and not to read.
        let dim = grey(0x70);
        assert!(of_grey(dim) > 3.0 && of_grey(dim) < 4.5);
        assert_eq!(of(&[("text_alarm", PartValue::Colour(dim))]), [text(4.5)]);
        assert_eq!(of(&[("signal_alarm", PartValue::Colour(dim))]), []);
    }

    /// The contrast of `colour` on the key of the alarm of [`theme_with`], the worst of two.
    fn of_grey(colour: Rgba8) -> f64 {
        of(colour, grey(0x08))
    }
}
