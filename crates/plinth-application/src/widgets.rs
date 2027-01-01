//! The widgets on the buttons: what each says it is, its settings, and when its
//! brain is asked.

use std::any::Any;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use plinth_domain::theme::Tone;
use plinth_domain::{
    contrast, nearest_told, ComponentId, LanguageTag, Level, ParamValue, Readings, Requirement,
    Rgba8, RuntimeState, Srgb8, Template, Theme, ThemeOverrides, TokenPath, TokenValue, Values,
    WidgetAnswer, WidgetAsk, WidgetName, WidgetUse, Word, STYLE_TOKENS,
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
    /// Whether `value` is one it can have: of its type, and within it.
    fn takes(&self, value: &ParamValue) -> bool {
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
    fn default(&self) -> ParamValue {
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
/// and by its worst. A part `fill_warn` takes the place of `fill` in that level; one
/// without another for a level is measured in it, painted then or not, which only
/// the brain knows.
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
    let own = theme.button_style(false, tone, style);
    let mut failures = Vec::new();
    for level in [Level::Ok, Level::Warn, Level::Alarm] {
        let painted = drawing_colours(look, Some(level), theme, &own, parts);
        let grounds = grounds_in(look, level, theme, &own, parts);
        for (part, colour) in painted {
            // Each level has its own, or the one that is for all.
            let is_of_level = match level_of(&part) {
                Some(of) => of == level,
                None => !has_own(look, &part, level),
            };
            let ratio = grounds
                .iter()
                .map(|&ground| contrast(colour.over(ground), ground))
                .fold(f64::INFINITY, f64::min);
            if is_of_level && ratio < Requirement::NonText.minimum() {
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
    let own = match level_style(look, level, theme, parts) {
        Some(of_level) => own.merged(&of_level),
        None => own.clone(),
    };
    let of = |token: &str| match own.get(token).or_else(|| theme.get(token))? {
        TokenValue::Color(colour) => Some(*colour),
        _ => None,
    };
    let page = of("color.panel.background").and_then(Rgba8::opaque);
    let [rest, _, _, pressed, ..] = STYLE_TOKENS;
    [rest, pressed]
        .into_iter()
        .filter_map(|token| {
            let key = of(token)?;
            key.opaque().or_else(|| Some(key.over(page?)))
        })
        .collect()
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
    if level == Level::Warn && !look.warn_key {
        return None;
    }
    let (end, _) = OF_LEVELS.iter().find(|(_, of)| *of == level)?;
    let nothing = ThemeOverrides::default();
    let colour = |token: &str, part: &str, from: Option<&str>| {
        let id = format!("{part}{end}");
        let part = look.parts.iter().find(|one| one.id.as_str() == id)?;
        let PartKind::Colour { from: own, tone } = &part.kind else {
            return None;
        };
        let token = TokenPath::new(token).ok()?;
        let from = from.map_or(Some(own.clone()), |from| TokenPath::new(from).ok())?;
        let written = parts.get(&part.id).copied();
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

/// No widget at all: every name is unknown.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoWidgets;

impl Widgets for NoWidgets {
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
        let ask = ask_of(used, &card, readings, mine.get(&used.name));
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
        // Who it stops for, and what is done then, is of who counts them.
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
/// with what the user chose.
fn ask_of(
    used: &WidgetUse,
    card: &WidgetCard,
    readings: &Readings,
    mine: Option<&Values>,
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
        settings: resolve(card, mine.unwrap_or(&nothing), &nothing).values,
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
}
