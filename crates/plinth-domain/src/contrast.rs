//! Contrast as data: the WCAG 2.x ratio of two colours, the pairs of tokens
//! every theme, tone and state must meet, and the pairs a template falls
//! short of.
//!
//! For the catalog of themes it is a gate, which the tests of the tokens
//! file enforce. For a template it is a warning: a template whose colours
//! fall short still loads, and [`contrast_failures`] says where.

use crate::template::{ComponentId, Container, Template};
use crate::theme::{Rgba8, Srgb8, Theme, ThemeOverrides, TokenPath, TokenValue, Tone};

/// The WCAG 2.x relative luminance of an sRGB colour, from 0 to 1.
pub fn luminance(c: Srgb8) -> f64 {
    let linear = |byte: u8| {
        let v = f64::from(byte) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// The WCAG 2.x contrast ratio of two colours, in either order: from 1,
/// the same luminance, to 21, black and white.
pub fn contrast(a: Srgb8, b: Srgb8) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The colour closest to `colour` with a contrast of `minimum` or more against every one of
/// `grounds`: itself if it has it, or else one of its hue, lighter or darker, whichever changes it
/// less. A translucent one that falls short is made solid first. `None` if no lightness of its hue
/// has it.
pub fn nearest_told(colour: Rgba8, grounds: &[Srgb8], minimum: f64) -> Option<Rgba8> {
    let is_told = |c: Rgba8| {
        grounds
            .iter()
            .all(|&ground| contrast(c.over(ground), ground) >= minimum)
    };
    let solid = Rgba8 { a: 255, ..colour };
    if let Some(own) = [colour, solid].into_iter().find(|&c| is_told(c)) {
        return Some(own);
    }
    let change = |c: &Rgba8| -> u32 {
        [(c.r, colour.r), (c.g, colour.g), (c.b, colour.b)]
            .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
            .iter()
            .sum()
    };
    // The first one that has it on the way to white, and on the way to black.
    [255, 0]
        .into_iter()
        .filter_map(|end| {
            (1..=255)
                .map(|step| Rgba8::from(towards(solid, end, step)))
                .find(|&c| is_told(c))
        })
        .min_by_key(change)
}

/// `c` with its hue and its saturation, those of HSL, and its lightness `step` of 255 of the way to
/// that of `end`: 255, white, or 0, black.
fn towards(c: Rgba8, end: u8, step: u8) -> Srgb8 {
    let [r, g, b] = [c.r, c.g, c.b].map(f64::from);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    // Twice the lightness, and how far apart the channels can be with it.
    let sum = high + low;
    let room = |sum: f64| sum.min(510.0 - sum);
    let to = sum + (2.0 * f64::from(end) - sum) * f64::from(step) / 255.0;
    let scale = if high > low {
        room(to) / room(sum)
    } else {
        0.0
    };
    let channel = |own: f64| ((to + (2.0 * own - sum) * scale) / 2.0).round() as u8;
    Srgb8 {
        r: channel(r),
        g: channel(g),
        b: channel(b),
    }
}

/// What is behind a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// The colour of the pages.
    Page,
    /// The colour of the sidebar.
    Sidebar,
    /// A picture, which cannot be measured.
    Image,
}

impl Ground {
    /// The token of its colour; `None` for a picture, which has none.
    fn token(self) -> Option<&'static str> {
        match self {
            Ground::Page => Some(PANEL_BACKGROUND),
            Ground::Sidebar => Some(SIDEBAR_BACKGROUND),
            Ground::Image => None,
        }
    }
}

/// Whether something of a button with the colours `own` over `theme`'s depends on what is behind it:
/// a border of its own, or a translucent key under one of its colours. It is what [`button_failures`]
/// cannot measure over a picture.
pub fn needs_the_ground(theme: &Theme, own: &ThemeOverrides) -> bool {
    let is_own = |token: &str| own.get(token).is_some();
    let is_translucent =
        |token: &str| colour(theme, own, token).is_some_and(|c| c.opaque().is_none());
    is_own("color.button.border")
        || CONTRAST_PAIRS.iter().any(|&(_, foreground, background)| {
            (is_own(foreground) || is_own(background)) && is_translucent(background)
        })
        || CHIP_PAIRS.iter().any(|&(_, _, chip, key)| {
            is_own(chip) && colour(theme, own, chip).is_some_and(|c| c.a > 0) && is_translucent(key)
        })
}

/// How much contrast a pair needs, by WCAG 2.x at level AA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// Text on its background: 4.5:1 (success criterion 1.4.3).
    Text,
    /// What marks a button's edge on what is around it, and an icon on its
    /// key: 3:1 (1.4.11).
    NonText,
}

impl Requirement {
    /// The lowest ratio the pair may have.
    pub fn minimum(self) -> f64 {
        match self {
            Requirement::Text => 4.5,
            Requirement::NonText => 3.0,
        }
    }
}

/// The background of the pages, under every button but the sidebar's.
const PANEL_BACKGROUND: &str = "color.panel.background";

/// The background of the sidebar, under its buttons.
const SIDEBAR_BACKGROUND: &str = "color.sidebar.background";

/// Each pair of tokens that must contrast, foreground first: a button's
/// text at rest, pressed and toggled, the icon Plinth brings in the same
/// states, its sublabel in the same states, Quit's text at rest and pressed,
/// and a button's border on the panel and on the sidebar. A tone or a button's `style` changes the
/// button's tokens, so every pair must hold with each tone too.
pub const CONTRAST_PAIRS: &[(Requirement, &str, &str)] = &[
    (
        Requirement::Text,
        "color.button.text.rest",
        "color.button.background.rest",
    ),
    (
        Requirement::Text,
        "color.button.text.rest",
        "color.button.background.pressed",
    ),
    (
        Requirement::Text,
        "color.button.text.toggled",
        "color.button.background.toggled",
    ),
    (
        Requirement::NonText,
        "color.button.icon.rest",
        "color.button.background.rest",
    ),
    (
        Requirement::NonText,
        "color.button.icon.rest",
        "color.button.background.pressed",
    ),
    (
        Requirement::NonText,
        "color.button.icon.toggled",
        "color.button.background.toggled",
    ),
    (
        Requirement::Text,
        "color.button.secondary.text.rest",
        "color.button.background.rest",
    ),
    (
        Requirement::Text,
        "color.button.secondary.text.rest",
        "color.button.background.pressed",
    ),
    (
        Requirement::Text,
        "color.button.secondary.text.toggled",
        "color.button.background.toggled",
    ),
    (
        Requirement::Text,
        "color.quit.text",
        "color.quit.background",
    ),
    (Requirement::Text, "color.quit.text", "color.quit.pressed"),
    (
        Requirement::NonText,
        "color.button.border",
        PANEL_BACKGROUND,
    ),
    (
        Requirement::NonText,
        "color.button.border",
        SIDEBAR_BACKGROUND,
    ),
];

/// Each icon on the chip behind it, with the key under the chip: the icon
/// at rest on the chip at rest on the key at rest, and the toggled ones.
/// 3:1, as an icon on its key. Apart from [`CONTRAST_PAIRS`], as it takes
/// three layers: see [`chip_failures`].
const CHIP_PAIRS: [(Requirement, &str, &str, &str); 2] = [
    (
        Requirement::NonText,
        "color.button.icon.rest",
        "color.button.chip.background.rest",
        "color.button.background.rest",
    ),
    (
        Requirement::NonText,
        "color.button.icon.toggled",
        "color.button.chip.background.toggled",
        "color.button.background.toggled",
    ),
];

/// A pair of [`CONTRAST_PAIRS`], or of an icon on its chip, that falls
/// short: whose colours, the pair, the ratio it has and the one it needs.
/// For an icon on its chip the background is the chip's token.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastFailure {
    /// The button whose own colours fall short, with the face it shows;
    /// `None` for the theme's.
    pub component: Option<ComponentId>,
    /// The tone whose colours take part, `None` for none.
    pub tone: Option<Tone>,
    pub foreground: TokenPath,
    pub background: TokenPath,
    /// The ratio the pair has, from 1 to 21.
    pub ratio: f64,
    /// The ratio its [`Requirement`] asks for.
    pub required: f64,
}

/// The pairs of [`CONTRAST_PAIRS`] that `theme` falls short of, with the
/// colours of `tone` over it, or with its own for `None`, and then those of
/// an icon on its chip ([`chip_failures`]). A pair the theme has no colours
/// for is left out.
pub fn theme_failures(theme: &Theme, tone: Option<Tone>) -> Vec<ContrastFailure> {
    let style = tone_style(theme, tone);
    CONTRAST_PAIRS
        .iter()
        .filter_map(|&pair| failure(pair, theme, &style, Ground::Page))
        .chain(chip_failures(theme, &style, Ground::Page))
        .map(|failure| ContrastFailure { tone, ..failure })
        .collect()
}

/// Where an icon falls short on the chip behind it, with `style`'s colours
/// over `theme`'s, as a failure of no component and no tone: the icon at
/// rest on the chip at rest, and the toggled ones, each at 3:1. The chip is
/// measured as it looks, three layers: the chip over the key, and the key,
/// if translucent, over `ground`. A transparent chip is not
/// measured, since the icon's own pair on the key already is; nor is a pair
/// the colours are missing for, or one on a translucent key over a picture.
pub fn chip_failures(
    theme: &Theme,
    style: &ThemeOverrides,
    ground: Ground,
) -> Vec<ContrastFailure> {
    CHIP_PAIRS
        .iter()
        .filter_map(|&(requirement, icon, chip, key)| {
            let chip_colour = colour(theme, style, chip)?;
            if chip_colour.a == 0 {
                return None;
            }
            let below =
                chip_colour.over(on_ground(colour(theme, style, key)?, theme, style, ground)?);
            let ratio = contrast(colour(theme, style, icon)?.over(below), below);
            shortfall(requirement, icon, chip, ratio)
        })
        .collect()
}

/// What falls short in `template`, each failure once.
///
/// - First its theme: every pair of [`CONTRAST_PAIRS`], and its icon on its
///   chip.
/// - Then each button and each of its faces, with the tone it shows (the
///   face's, or else the button's) and its `style` over that tone, and both
///   over the red of Quit if it quits ([`Theme::button_style`]), and as they
///   go on what is on where it is how the lock or the mouse guard is seen
///   then ([`ThemeOverrides::as_toggled`]): the
///   pairs those colours take part in, at rest, pressed and toggled, and its
///   border on what is behind it; and its icon on its chip where those colours
///   touch the chip, the icon or the key under them. Behind a button of a page
///   is `color.panel.background`; behind one of the sidebar, its colour, or
///   the picture of the whole panel if there is one.
///
/// It warns and never refuses: a template that falls short still loads.
pub fn contrast_failures(template: &Template) -> Vec<ContrastFailure> {
    let theme = template.theme();
    let mut failures = theme_failures(theme, None);
    for container in template.containers() {
        let ground = match container {
            Container::Page { .. } => Ground::Page,
            Container::Sidebar(_) if template.panel_background().is_some() => Ground::Image,
            Container::Sidebar(_) => Ground::Sidebar,
        };
        for component in container.components() {
            let faces = component.show.as_ref().map_or(0, |show| show.faces.len());
            // With states and none written, the button itself is both.
            let itself_too =
                component.panel_toggle().is_some() && component.show.is_some() && faces == 0;
            let shown = std::iter::once((component.clone(), component.is_on_with(None)))
                .chain(itself_too.then(|| (component.clone(), true)))
                .chain((0..faces).map(|index| {
                    (
                        component.with_face(index),
                        component.is_on_with(Some(index)),
                    )
                }));
            for (button, is_on) in shown {
                let own = theme.button_style(button.quits(), button.tone, &button.style);
                let own = if is_on { own.as_toggled() } else { own };
                for failure in button_failures(theme, button.tone, &own, ground) {
                    let failure = ContrastFailure {
                        component: Some(button.id.clone()),
                        ..failure
                    };
                    if !failures.contains(&failure) {
                        failures.push(failure);
                    }
                }
            }
        }
    }
    failures
}

/// Where a button on `ground` with the colours `own` falls short in `theme`, as a
/// failure of no component: what [`contrast_failures`] says of it. `own` is what
/// [`Theme::button_style`] gives, and `tone` only says whose they are. Only the pairs
/// its own colours take part in; the rest is the theme's. Over a picture neither its
/// border nor what goes on a translucent key is measured: see [`needs_the_ground`].
pub fn button_failures(
    theme: &Theme,
    tone: Option<Tone>,
    own: &ThemeOverrides,
    ground: Ground,
) -> Vec<ContrastFailure> {
    let is_own = |token: &str| own.get(token).is_some();
    let is_behind = |background: &str| {
        ![PANEL_BACKGROUND, SIDEBAR_BACKGROUND].contains(&background)
            || ground.token() == Some(background)
    };
    let on_the_key = CONTRAST_PAIRS
        .iter()
        .filter(|(_, foreground, background)| {
            is_behind(background) && (is_own(foreground) || is_own(background))
        })
        .filter_map(|&pair| failure(pair, theme, own, ground));
    let on_the_chip = chip_failures(theme, own, ground)
        .into_iter()
        .filter(|failure| {
            CHIP_PAIRS.iter().any(|&(_, icon, chip, key)| {
                failure.background.as_str() == chip && [icon, chip, key].into_iter().any(is_own)
            })
        });
    on_the_key
        .chain(on_the_chip)
        .map(|failure| ContrastFailure { tone, ..failure })
        .collect()
}

/// The colours of `tone` in `theme` as a button's style; none for `None`.
fn tone_style(theme: &Theme, tone: Option<Tone>) -> ThemeOverrides {
    tone.map(|tone| theme.tone_style(tone)).unwrap_or_default()
}

/// The pair as a failure, of no component and no tone, if its colours,
/// `style`'s over `theme`'s, fall short of its requirement. Each is measured
/// as it looks: a translucent background over `ground`, and
/// a translucent foreground over that background. `None` too for what shows a
/// picture.
fn failure(
    (requirement, foreground, background): (Requirement, &str, &str),
    theme: &Theme,
    style: &ThemeOverrides,
    ground: Ground,
) -> Option<ContrastFailure> {
    // A translucent background shows what is under it, and a translucent
    // foreground the background it is measured against.
    let below = on_ground(colour(theme, style, background)?, theme, style, ground)?;
    let ratio = contrast(colour(theme, style, foreground)?.over(below), below);
    shortfall(requirement, foreground, background, ratio)
}

/// `c` as it shows on `ground`: itself if opaque, or else over the colour of
/// `ground`. `None` without an opaque one, as over a picture.
fn on_ground(c: Rgba8, theme: &Theme, style: &ThemeOverrides, ground: Ground) -> Option<Srgb8> {
    match c.opaque() {
        Some(opaque) => Some(opaque),
        None => Some(c.over(colour(theme, style, ground.token()?)?.opaque()?)),
    }
}

/// The pair `foreground` on `background` as a failure, of no component and
/// no tone, if `ratio` falls short of `requirement`.
fn shortfall(
    requirement: Requirement,
    foreground: &str,
    background: &str,
    ratio: f64,
) -> Option<ContrastFailure> {
    let required = requirement.minimum();
    (ratio < required).then(|| ContrastFailure {
        component: None,
        tone: None,
        foreground: TokenPath::new(foreground).expect("a contrast pair names a token path"),
        background: TokenPath::new(background).expect("a contrast pair names a token path"),
        ratio,
        required,
    })
}

/// The colour of the token `path`: the one `style` gives, or else the
/// theme's. `None` if neither has a colour for it.
fn colour(theme: &Theme, style: &ThemeOverrides, path: &str) -> Option<Rgba8> {
    match style.get(path).or_else(|| theme.get(path))? {
        TokenValue::Color(c) => Some(*c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, AppAction};
    use crate::image::{ImageAsset, ImagePath, ImageRef};
    use crate::show::{Condition, Face, Show, Source};
    use crate::testing::{ComponentBuilder, TemplateFixture};
    use crate::theme::{ThemeCatalog, TokenRule, TokenSpec};
    use std::collections::BTreeMap;

    const PANEL: &str = "color.panel.background";
    const SIDEBAR: &str = "color.sidebar.background";
    const BACKGROUND: &str = "color.button.background.rest";
    const PRESSED: &str = "color.button.background.pressed";
    const TEXT: &str = "color.button.text.rest";
    const BORDER: &str = "color.button.border";
    const ICON: &str = "color.button.icon.rest";
    const SECONDARY: &str = "color.button.secondary.text.rest";
    const CHIP: &str = "color.button.chip.background.rest";
    const QUIT_PRESSED: &str = "color.quit.pressed";
    const CHIP_TOGGLED: &str = "color.button.chip.background.toggled";

    /// The colours of the `default` theme the pairs use, and the tone
    /// `danger`'s.
    const DEFAULTS: [(&str, &str); 22] = [
        (PANEL, "#11121a"),
        (SIDEBAR, "#191b26"),
        (BACKGROUND, "#262a3b"),
        (PRESSED, "#343a55"),
        ("color.button.background.toggled", "#e0b05c"),
        (TEXT, "#e6e8f0"),
        ("color.button.text.toggled", "#15161e"),
        (ICON, "#e6e8f0"),
        ("color.button.icon.toggled", "#15161e"),
        (SECONDARY, "#a9b0c3"),
        ("color.button.secondary.text.toggled", "#15161e"),
        (CHIP, "#00000000"),
        (CHIP_TOGGLED, "#00000000"),
        (BORDER, "#626a90"),
        ("color.quit.background", "#b23a48"),
        (QUIT_PRESSED, "#c64a58"),
        ("color.quit.text", "#ffffff"),
        ("color.tone.danger.background.rest", "#491d20"),
        ("color.tone.danger.background.pressed", "#63272c"),
        ("color.tone.danger.text", "#f7e3e5"),
        ("color.tone.danger.border", "#e23645"),
        ("color.tone.danger.icon", "#f7e3e5"),
    ];

    /// `#rrggbb`, which must be opaque.
    fn rgb(hex: &str) -> Srgb8 {
        rgba(hex).opaque().expect("an opaque colour")
    }

    /// `#rrggbb`, opaque, or `#rrggbbaa`.
    fn rgba(hex: &str) -> Rgba8 {
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        Rgba8 {
            r: byte(1),
            g: byte(3),
            b: byte(5),
            a: if hex.len() == 9 { byte(7) } else { 255 },
        }
    }

    fn path(raw: &str) -> TokenPath {
        TokenPath::new(raw).unwrap()
    }

    /// The `default` colours with `changes` over them.
    fn theme(changes: &[(&str, &str)]) -> Theme {
        let specs = DEFAULTS
            .iter()
            .map(|(token, hex)| {
                let hex = changes
                    .iter()
                    .find(|(changed, _)| changed == token)
                    .map_or(*hex, |(_, hex)| *hex);
                TokenSpec {
                    path: path(token),
                    default: TokenValue::Color(rgba(hex)),
                    themeable: true,
                    fixed: false,
                    rule: TokenRule::Any,
                    alias: None,
                }
            })
            .collect();
        ThemeCatalog::new(specs).unwrap().defaults()
    }

    fn style(tokens: &[(&str, &str)]) -> ThemeOverrides {
        tokens
            .iter()
            .map(|(token, hex)| (path(token), TokenValue::Color(rgba(hex))))
            .collect()
    }

    /// A template with `theme` and these buttons on its one page.
    fn template(theme: Theme, buttons: Vec<crate::Component>) -> Template {
        TemplateFixture::new()
            .page(buttons)
            .builder()
            .theme(theme)
            .build()
            .unwrap()
    }

    fn button(id: &str, row: u16) -> crate::Component {
        ComponentBuilder::button(id).at(row, 0).build()
    }

    /// The CPU with these faces.
    fn cpu(faces: Vec<Face>) -> Show {
        Show {
            source: Source::SystemCpu,
            every_ms: None,
            faces,
            decimal_mark: '.',
        }
    }

    fn face(style: ThemeOverrides, tone: Option<Tone>) -> Face {
        Face {
            condition: Condition::Above(80),
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style,
            tone,
            tap: None,
            languages: BTreeMap::new(),
        }
    }

    /// Each failure as `component tone: foreground on background needs
    /// required`, with `-` for no component or no tone.
    fn pairs(failures: &[ContrastFailure]) -> Vec<String> {
        failures
            .iter()
            .map(|f| {
                format!(
                    "{} {}: {} on {} needs {}",
                    f.component.as_ref().map_or("-", |id| id.as_str()),
                    f.tone.map_or("-", Tone::as_str),
                    f.foreground,
                    f.background,
                    f.required
                )
            })
            .collect()
    }

    #[test]
    fn contrast_follows_the_wcag_formula() {
        let black = rgb("#000000");
        let white = rgb("#ffffff");
        assert!((contrast(black, white) - 21.0).abs() < 1e-9);
        assert!((contrast(white, black) - 21.0).abs() < 1e-9);
        assert!((contrast(white, white) - 1.0).abs() < 1e-9);
        assert!((luminance(white) - 1.0).abs() < 1e-9);
        // Mid grey, on both sides of the sRGB curve's linear part.
        assert!((luminance(rgb("#777777")) - 0.184).abs() < 1e-3);
        assert!((luminance(rgb("#0a0a0a")) - 0.003).abs() < 1e-3);
        // `#767676` is the lightest grey with 4.5:1 on white.
        assert!(contrast(rgb("#767676"), white) >= 4.5);
        assert!(contrast(rgb("#777777"), white) < 4.5);
    }

    /// The failure of `failures` for the pair `foreground` on `background`.
    fn failure_of<'a>(
        failures: &'a [ContrastFailure],
        foreground: &str,
        background: &str,
    ) -> Option<&'a ContrastFailure> {
        failures
            .iter()
            .find(|f| f.foreground.as_str() == foreground && f.background.as_str() == background)
    }

    #[test]
    fn a_translucent_background_is_composited_before_measuring() {
        // White text on a black key over a white panel: 21:1.
        let solid = theme(&[
            (TEXT, "#ffffff"),
            (PANEL, "#ffffff"),
            (BACKGROUND, "#000000"),
        ]);
        assert_eq!(
            failure_of(&theme_failures(&solid, None), TEXT, BACKGROUND),
            None
        );
        // The same key at 20 % is `#cccccc` over the panel: 1.6:1.
        let faint = theme(&[
            (TEXT, "#ffffff"),
            (PANEL, "#ffffff"),
            (BACKGROUND, "#00000033"),
        ]);
        let failures = theme_failures(&faint, None);
        let failure = failure_of(&failures, TEXT, BACKGROUND).expect("the faint key falls short");
        let ratio = contrast(rgb("#ffffff"), rgb("#cccccc"));
        assert!((failure.ratio - ratio).abs() < 1e-9, "{}", failure.ratio);
        assert!(ratio < 1.7);
    }

    #[test]
    fn a_translucent_border_is_composited_over_what_it_is_measured_against() {
        // A white border at 25 % over the panel is `#4d4d53`.
        let faint = theme(&[(BORDER, "#ffffff40")]);
        let failures = theme_failures(&faint, None);
        let failure = failure_of(&failures, BORDER, PANEL).expect("the faint border falls short");
        let ratio = contrast(rgb("#4d4d53"), rgb("#11121a"));
        assert!((failure.ratio - ratio).abs() < 1e-9, "{}", failure.ratio);
    }

    /// The hue of a colour in degrees, as HSL has it.
    fn hue(c: Rgba8) -> f64 {
        let [r, g, b] = [c.r, c.g, c.b].map(f64::from);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let part = match high {
            _ if high == r => (g - b) / (high - low),
            _ if high == g => 2.0 + (b - r) / (high - low),
            _ => 4.0 + (r - g) / (high - low),
        };
        (part * 60.0).rem_euclid(360.0)
    }

    #[test]
    fn a_colour_told_from_what_is_behind_it_is_left_as_it_is() {
        let grounds = [rgb("#262a3b"), rgb("#343a55")];
        for colour in ["#e6e8f0", "#ffffffc0"] {
            assert_eq!(
                nearest_told(rgba(colour), &grounds, 3.0),
                Some(rgba(colour)),
                "{colour}"
            );
        }
        assert_eq!(nearest_told(rgba(BLACK), &[], 3.0), Some(rgba(BLACK)));
    }

    const BLACK: &str = "#000000";

    /// A red on the red keys of two themes, a blue on a light key, and a grey, which has no hue.
    #[test]
    fn a_colour_that_falls_short_changes_as_little_as_it_can_and_keeps_its_hue() {
        for (colour, grounds, is_lighter) in [
            ("#e23645", ["#491d20", "#63272c"], true),
            ("#ff6b60", ["#b3261e", "#cc3b31"], true),
            ("#8ab4f8", ["#ffffff", "#e0e0e0"], false),
            ("#707070", ["#000000", "#505050"], true),
        ] {
            let colour = rgba(colour);
            let grounds = grounds.map(rgb);
            let lowest = |c: Rgba8| {
                let c = c.opaque().unwrap();
                grounds
                    .iter()
                    .fold(21.0, |low: f64, &g| low.min(contrast(c, g)))
            };
            assert!(lowest(colour) < 3.0, "{colour:?}");
            let told = nearest_told(colour, &grounds, 3.0).expect("there is one");
            assert!(lowest(told) >= 3.0, "{told:?}");
            // Just enough: a step less is not.
            assert!(lowest(told) < 3.1, "{told:?} has {}", lowest(told));
            let light = |c: Rgba8| luminance(c.opaque().unwrap());
            assert_eq!(light(told) > light(colour), is_lighter, "{told:?}");
            if colour.r != colour.g {
                let turned = (hue(told) - hue(colour)).abs();
                assert!(turned.min(360.0 - turned) < 2.0, "{told:?}");
            } else {
                assert_eq!([told.g, told.b], [told.r; 2]);
            }
        }
    }

    /// From between the two, to the nearest.
    #[test]
    fn it_goes_to_the_side_where_it_changes_less() {
        let on = |ground: &str| nearest_told(rgba("#808080"), &[rgb(ground)], 3.0).unwrap();
        assert!(on("#707070").r > 0x80);
        assert!(on("#a0a0a0").r < 0x80);
    }

    #[test]
    fn a_faint_colour_is_made_solid_before_it_is_changed() {
        let black = [rgb(BLACK)];
        assert_eq!(
            nearest_told(rgba("#ff000020"), &black, 3.0),
            Some(rgba("#ff0000"))
        );
    }

    #[test]
    fn with_no_lightness_that_is_told_there_is_none() {
        let all = [rgb(BLACK), rgb("#777777"), rgb("#ffffff")];
        assert_eq!(nearest_told(rgba("#e23645"), &all, 4.5), None);
    }

    #[test]
    fn requirements_are_those_of_wcag_aa() {
        assert_eq!(Requirement::Text.minimum(), 4.5);
        assert_eq!(Requirement::NonText.minimum(), 3.0);
    }

    #[test]
    fn the_default_colours_report_nothing() {
        let mut toned = button("toned", 0);
        toned.tone = Some(Tone::Danger);
        assert_eq!(
            contrast_failures(&template(theme(&[]), vec![toned])),
            vec![]
        );
        assert_eq!(theme_failures(&theme(&[]), Some(Tone::Danger)), vec![]);
    }

    #[test]
    fn a_theme_that_falls_short_reports_its_pair_once() {
        // A border as dark as the panel, and a button whose style leaves
        // the border alone: the theme's failure, and nothing of the button.
        let dark = theme(&[(BORDER, "#1a1b24")]);
        let mut styled = button("styled", 0);
        styled.style = style(&[(BACKGROUND, "#303030")]);
        let failures = contrast_failures(&template(dark.clone(), vec![styled]));
        assert_eq!(
            pairs(&failures),
            [
                "- -: color.button.border on color.panel.background needs 3",
                "- -: color.button.border on color.sidebar.background needs 3",
            ]
        );
        let ratio = contrast(rgb("#1a1b24"), rgb("#11121a"));
        assert!((failures[0].ratio - ratio).abs() < 1e-9);
        assert!(ratio < 3.0);
        assert_eq!(theme_failures(&dark, None), failures);
    }

    #[test]
    fn a_tone_over_the_theme_is_checked_in_each_state() {
        // The tone's text as dark as its background, and the sublabel,
        // which follows it.
        let broken = theme(&[("color.tone.danger.text", "#491d20")]);
        let failures = theme_failures(&broken, Some(Tone::Danger));
        assert_eq!(
            pairs(&failures),
            [
                "- danger: color.button.text.rest on color.button.background.rest needs 4.5",
                "- danger: color.button.text.rest on color.button.background.pressed needs 4.5",
                "- danger: color.button.secondary.text.rest on color.button.background.rest needs 4.5",
                "- danger: color.button.secondary.text.rest on color.button.background.pressed needs 4.5",
            ]
        );
        assert!((failures[0].ratio - 1.0).abs() < 1e-9);
        // Without the tone, the theme's own colours hold.
        assert_eq!(theme_failures(&broken, None), vec![]);
    }

    #[test]
    fn a_button_is_checked_with_its_tone_and_its_style() {
        // Its style's text over the tone's backgrounds, at rest and
        // pressed; the toggled colours stay the theme's.
        let mut toned = button("toned", 0);
        toned.tone = Some(Tone::Danger);
        toned.style = style(&[(TEXT, "#5a2a2e")]);
        let failures = contrast_failures(&template(theme(&[]), vec![toned]));
        assert_eq!(
            pairs(&failures),
            [
                "toned danger: color.button.text.rest on color.button.background.rest needs 4.5",
                "toned danger: color.button.text.rest on color.button.background.pressed needs 4.5",
            ]
        );
        let ratio = contrast(rgb("#5a2a2e"), rgb("#491d20"));
        assert!((failures[0].ratio - ratio).abs() < 1e-9);
        assert_eq!(failures[0].required, 4.5);
    }

    #[test]
    fn each_face_is_checked_with_its_own_colours_once() {
        // The button holds; its first face's border melts into the panel,
        // its second asks for a tone, its third changes nothing.
        let mut cpu_button = button("cpu", 0);
        cpu_button.action = None;
        cpu_button.show = Some(cpu(vec![
            face(style(&[(BORDER, "#16171f")]), None),
            face(ThemeOverrides::default(), Some(Tone::Danger)),
            face(ThemeOverrides::default(), None),
        ]));
        // A button that falls short, and a face that keeps its colours:
        // reported once.
        let mut dim = button("dim", 1);
        dim.action = None;
        dim.style = style(&[(TEXT, "#3a3d4f")]);
        dim.show = Some(cpu(vec![face(ThemeOverrides::default(), None)]));
        let failures = contrast_failures(&template(theme(&[]), vec![cpu_button, dim]));
        assert_eq!(
            pairs(&failures),
            [
                "cpu -: color.button.border on color.panel.background needs 3",
                "dim -: color.button.text.rest on color.button.background.rest needs 4.5",
                "dim -: color.button.text.rest on color.button.background.pressed needs 4.5",
            ]
        );
    }

    /// A button that turns the lock, whose faces are of `on` or of `off`.
    fn lock_with(faces: Vec<(bool, ThemeOverrides, Option<Tone>)>) -> crate::Component {
        let faces = faces.into_iter().map(|(on, style, tone)| Face {
            condition: Condition::Value(on),
            ..face(style, tone)
        });
        let mut lock = ComponentBuilder::button("lock")
            .tap(Action::App(AppAction::ToggleLock))
            .build();
        lock.show = Some(Show {
            source: Source::SelfToggle,
            ..cpu(faces.collect())
        });
        lock
    }

    #[test]
    fn the_on_state_is_measured_with_its_colours() {
        const TEXT_ON: &str = "color.button.text.toggled";
        const KEY_ON: &str = "color.button.background.toggled";
        let none = ThemeOverrides::default;
        let told = |lock: crate::Component| {
            let failures = contrast_failures(&template(theme(&[]), vec![lock]));
            pairs(&failures)
        };
        let bad =
            |on: &str, behind: &str, least: &str| format!("lock -: {on} on {behind} needs {least}");

        // Its text at rest reads well on what is behind it at rest, and not on what it has on, which
        // is the theme's while the state gives none.
        let light = style(&[(TEXT, "#e6e8f0")]);
        // Nothing follows it here: a style does that as it is read.
        assert_eq!(
            told(lock_with(vec![(true, light.clone(), None)])),
            [bad(TEXT_ON, KEY_ON, "4.5")]
        );
        // The same is said of the button itself, when it only writes how it is while off…
        let mut only_off = lock_with(vec![(false, none(), None)]);
        only_off.style = light.clone();
        assert!(
            told(only_off).contains(&bad(TEXT_ON, KEY_ON, "4.5")),
            "the button itself is the one that is on"
        );
        // …and not of the state of off, nor of one that writes none, which is on as the theme says.
        assert_eq!(told(lock_with(vec![(false, light.clone(), None)])), [""; 0]);
        let mut plain = lock_with(vec![]);
        (plain.show, plain.style) = (None, light.clone());
        assert_eq!(told(plain), [""; 0]);

        // With both its own, they are measured together, and what it has while it is touched is not:
        // it does not change.
        let both = style(&[
            (TEXT, "#8a8a8a"),
            (BACKGROUND, "#808080"),
            (PRESSED, "#8a8a8a"),
        ]);
        let on = told(lock_with(vec![(true, both, None)]));
        assert!(on.contains(&bad(TEXT_ON, KEY_ON, "4.5")), "{on:?}");
        assert!(!on.iter().any(|one| one.contains(PRESSED)), "{on:?}");
        assert!(!on.iter().any(|one| one.contains(BACKGROUND)), "{on:?}");

        // A border has no other one: it is the one it writes, on what is behind the button.
        let border = style(&[(BORDER, "#16171f")]);
        assert_eq!(
            told(lock_with(vec![(true, border, None)])),
            [bad(BORDER, PANEL, "3")]
        );
        // One that counts its taps is never painted as on.
        let mut counts = lock_with(vec![(true, light, None)]);
        counts.action = Some(Action::Keys(
            crate::KeyMacro::new(vec![crate::KeyChord::single(crate::ScanCode(50))]).unwrap(),
        ));
        assert_eq!(told(counts), [""; 0]);
    }

    /// One that shows itself in no state is seen on with its own colours too.
    #[test]
    fn a_lock_with_no_states_is_measured_on_and_off() {
        let mut lock = lock_with(vec![]);
        lock.style = style(&[(TEXT, "#8a8a8a"), (BACKGROUND, "#808080")]);
        let failures = contrast_failures(&template(theme(&[]), vec![lock]));
        let told = pairs(&failures);
        for (text, key) in [
            (TEXT, BACKGROUND),
            (
                "color.button.text.toggled",
                "color.button.background.toggled",
            ),
        ] {
            let one = format!("lock -: {text} on {key} needs 4.5");
            assert!(told.contains(&one), "{one}: {told:?}");
        }
    }

    #[test]
    fn an_icon_that_falls_short_reports_its_pairs() {
        // A grey icon on the default keys: below 3:1 at rest and pressed;
        // the toggled icon stays the theme's and holds.
        let grey = theme(&[(ICON, "#30323c")]);
        let failures = theme_failures(&grey, None);
        assert_eq!(
            pairs(&failures),
            [
                "- -: color.button.icon.rest on color.button.background.rest needs 3",
                "- -: color.button.icon.rest on color.button.background.pressed needs 3",
            ]
        );
        let ratio = contrast(rgb("#30323c"), rgb("#262a3b"));
        assert!((failures[0].ratio - ratio).abs() < 1e-9);
        assert!(ratio < 3.0);
        // The toggled icon on the toggled background, at 3:1 too.
        let dim = theme(&[("color.button.icon.toggled", "#c0a050")]);
        assert_eq!(
            pairs(&theme_failures(&dim, None)),
            ["- -: color.button.icon.toggled on color.button.background.toggled needs 3"]
        );
    }

    #[test]
    fn a_secondary_text_that_fails_is_reported() {
        // The sublabel in the colour of the key: 1:1 at rest, and below
        // 4.5:1 pressed too; the toggled one stays the theme's and holds.
        let melted = theme(&[(SECONDARY, "#262a3b")]);
        let failures = theme_failures(&melted, None);
        assert_eq!(
            pairs(&failures),
            [
                "- -: color.button.secondary.text.rest on color.button.background.rest needs 4.5",
                "- -: color.button.secondary.text.rest on color.button.background.pressed needs 4.5",
            ]
        );
        assert!((failures[0].ratio - 1.0).abs() < 1e-9);
        // The toggled one on the toggled background, at 4.5:1 too.
        let dim = theme(&[("color.button.secondary.text.toggled", "#c0a050")]);
        assert_eq!(
            pairs(&theme_failures(&dim, None)),
            ["- -: color.button.secondary.text.toggled on color.button.background.toggled needs 4.5"]
        );
    }

    #[test]
    fn an_icon_on_its_chip_is_measured() {
        // A chip in the colour of the theme's icon: 1:1 at rest; the
        // toggled chip stays transparent and is not measured.
        let chip = style(&[(CHIP, "#e6e8f0")]);
        let failures = chip_failures(&theme(&[]), &chip, Ground::Page);
        assert_eq!(
            pairs(&failures),
            ["- -: color.button.icon.rest on color.button.chip.background.rest needs 3"]
        );
        assert!((failures[0].ratio - 1.0).abs() < 1e-9);
        // On a button with that `style`, as the button's, and nothing else.
        let mut chipped = button("chipped", 0);
        chipped.style = chip;
        assert_eq!(
            pairs(&contrast_failures(&template(theme(&[]), vec![chipped]))),
            ["chipped -: color.button.icon.rest on color.button.chip.background.rest needs 3"]
        );
        // The toggled icon on the toggled chip, at 3:1 too, in the theme;
        // a button whose colours leave the chip, the icon and the key alone
        // adds nothing to it.
        let toggled = theme(&[(CHIP_TOGGLED, "#15161e")]);
        let mut bordered = button("bordered", 0);
        bordered.style = style(&[(BORDER, "#e6e8f0")]);
        assert_eq!(
            pairs(&contrast_failures(&template(
                toggled.clone(),
                vec![bordered]
            ))),
            ["- -: color.button.icon.toggled on color.button.chip.background.toggled needs 3"]
        );
        assert_eq!(
            pairs(&theme_failures(&toggled, None)),
            ["- -: color.button.icon.toggled on color.button.chip.background.toggled needs 3"]
        );
        // The theme's light chip holds on its dark key, and falls short on a
        // button whose `style` lightens the key under it.
        let tinted = theme(&[(CHIP, "#e6e8f040")]);
        let mut light = button("light", 0);
        light.style = style(&[(BACKGROUND, "#c0c4d0")]);
        let failures = pairs(&contrast_failures(&template(tinted, vec![light])));
        assert!(
            failures.contains(
                &"light -: color.button.icon.rest on color.button.chip.background.rest needs 3"
                    .to_string()
            ),
            "{failures:#?}"
        );
        assert!(
            failures.iter().all(|f| f.starts_with("light ")),
            "{failures:#?}"
        );
    }

    #[test]
    fn a_translucent_chip_is_composited_over_the_key_and_the_panel() {
        // A black chip at 25 % on a light key at 50 % over the dark panel:
        // three layers, the chip's over the key's over the panel's.
        let glass = theme(&[(BACKGROUND, "#e6e8f080"), (ICON, "#303030")]);
        let chip = style(&[(CHIP, "#00000040")]);
        let failures = chip_failures(&glass, &chip, Ground::Page);
        let failure = failures.first().expect("the icon falls short on its chip");
        let under = rgba("#00000040").over(rgba("#e6e8f080").over(rgb("#11121a")));
        let ratio = contrast(rgb("#303030"), under);
        assert!((failure.ratio - ratio).abs() < 1e-9, "{}", failure.ratio);
        assert!(ratio < 3.0);
        // The same chip on the opaque key holds.
        let opaque = theme(&[(BACKGROUND, "#e6e8f0"), (ICON, "#303030")]);
        assert_eq!(chip_failures(&opaque, &chip, Ground::Page), vec![]);
    }

    #[test]
    fn a_transparent_chip_is_not_measured() {
        // The icon in the colour of the key: its own pairs fall short, and
        // the transparent chip under it adds nothing.
        let melted = theme(&[(ICON, "#262a3b")]);
        let chip = style(&[(CHIP, "#e6e8f000")]);
        assert_eq!(chip_failures(&melted, &chip, Ground::Page), vec![]);
        assert_eq!(
            chip_failures(&melted, &ThemeOverrides::default(), Ground::Page),
            vec![]
        );
        let mut chipped = button("chipped", 0);
        chipped.style = chip;
        assert_eq!(
            pairs(&contrast_failures(&template(melted, vec![chipped]))),
            [
                "- -: color.button.icon.rest on color.button.background.rest needs 3",
                "- -: color.button.icon.rest on color.button.background.pressed needs 3",
            ]
        );
    }

    #[test]
    fn a_button_border_is_checked_on_the_panel_and_not_the_sidebar() {
        // A grey that holds on the panel and not on the lighter sidebar.
        let grey = "#636363";
        assert!(contrast(rgb(grey), rgb("#11121a")) >= 3.0);
        assert!(contrast(rgb(grey), rgb("#191b26")) < 3.0);
        let mut bordered = button("bordered", 0);
        bordered.style = style(&[(BORDER, grey)]);
        assert_eq!(
            contrast_failures(&template(theme(&[]), vec![bordered])),
            vec![]
        );
        // Darker, it falls short on the panel.
        let mut darker = button("darker", 0);
        darker.style = style(&[(BORDER, "#3a3a3a")]);
        assert_eq!(
            pairs(&contrast_failures(&template(theme(&[]), vec![darker]))),
            ["darker -: color.button.border on color.panel.background needs 3"]
        );
    }

    // --- One button by itself, as its card measures it ---

    /// What the template says of a button with these colours, and what is said of
    /// it by itself, with the ratios.
    fn both_ways(
        theme: &Theme,
        tone: Option<Tone>,
        style: &ThemeOverrides,
    ) -> [Vec<ContrastFailure>; 2] {
        let mut one = button("one", 0);
        (one.tone, one.style) = (tone, style.clone());
        let of_the_template = contrast_failures(&template(theme.clone(), vec![one]))
            .into_iter()
            .filter(|failure| failure.component.is_some())
            .map(|failure| ContrastFailure {
                component: None,
                ..failure
            })
            .collect();
        // What is told of a button is what it is painted with: its colours over its tone's.
        let own = tone
            .map(|tone| theme.tone_style(tone))
            .unwrap_or_default()
            .merged(style);
        [
            of_the_template,
            button_failures(theme, tone, &own, Ground::Page),
        ]
    }

    #[test]
    fn a_button_by_itself_falls_short_as_in_its_template() {
        let bad = theme(&[
            ("color.tone.danger.text", "#5a2a2e"),
            (BORDER, "#1a1b24"),
            (CHIP, "#e6e8f0"),
        ]);
        let mut told = 0;
        for theme in [theme(&[]), bad] {
            for tone in [None, Some(Tone::Danger)] {
                for colours in [
                    style(&[]),
                    style(&[(TEXT, "#3a3d4f")]),
                    style(&[(BACKGROUND, "#c0c4d0"), (ICON, "#c0c4d0")]),
                    style(&[(BORDER, "#16171f"), (SECONDARY, "#262a3b")]),
                    style(&[(CHIP, "#e6e8f0")]),
                    style(&[(BACKGROUND, "#e6e8f080"), (PRESSED, "#e6e8f0")]),
                ] {
                    let [wanted, alone] = both_ways(&theme, tone, &colours);
                    assert_eq!(alone, wanted, "{tone:?} {colours:?}");
                    told += alone.len();
                }
            }
        }
        assert!(told > 20, "only {told}");
    }

    /// A theme that falls short is told of the theme, not of a button that only
    /// has its colours.
    #[test]
    fn a_button_without_colours_of_its_own_says_nothing() {
        let bad = theme(&[(TEXT, "#262a3b"), (BORDER, "#11121a")]);
        assert_ne!(theme_failures(&bad, None), vec![]);
        assert_eq!(
            button_failures(&bad, None, &ThemeOverrides::default(), Ground::Page),
            vec![]
        );
    }

    /// On both sides of each limit, with the greys next to one another there.
    #[test]
    fn a_button_is_told_just_below_each_limit() {
        for (token, enough, short, pair) in [
            // On the key as it is touched, the lighter one.
            (TEXT, "#a5a5a5", "#a4a4a4", (TEXT, PRESSED)),
            (SECONDARY, "#a5a5a5", "#a4a4a4", (SECONDARY, PRESSED)),
            (ICON, "#858585", "#848484", (ICON, PRESSED)),
            // On the panel, and never on the sidebar, which is lighter.
            (BORDER, "#616161", "#606060", (BORDER, PANEL)),
        ] {
            let told = |hex: &str| {
                button_failures(&theme(&[]), None, &style(&[(token, hex)]), Ground::Page)
            };
            assert_eq!(told(enough), vec![], "{token}");
            let failures = told(short);
            assert_eq!(failures.len(), 1, "{token}: {failures:?}");
            let failure = &failures[0];
            assert_eq!(
                (failure.foreground.as_str(), failure.background.as_str()),
                pair
            );
            assert!(failure.ratio < failure.required, "{failure:?}");
            assert!(failure.required - failure.ratio < 0.05, "{failure:?}");
        }
    }

    #[test]
    fn the_icon_follows_the_text_in_the_card_too() {
        // As the style of a file is read: only the text is written, and the icon and
        // the second text take it.
        let specs = DEFAULTS.map(|(token, hex)| TokenSpec {
            path: path(token),
            default: TokenValue::Color(rgba(hex)),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        });
        let catalog = ThemeCatalog::new(specs.to_vec()).unwrap();
        let read = |tokens: &[(&str, &str)]| {
            let tokens = tokens
                .iter()
                .map(|(token, hex)| (token.to_string(), TokenValue::Color(rgba(hex))));
            catalog.resolve_partial(tokens.collect()).unwrap()
        };
        let dark = |style: &ThemeOverrides| -> Vec<String> {
            let mut icons = pairs(&button_failures(
                &catalog.defaults(),
                None,
                style,
                Ground::Page,
            ));
            icons.retain(|pair| pair.contains(": color.button.icon.rest "));
            icons
        };
        assert_eq!(
            dark(&read(&[(TEXT, "#30323c")])),
            [
                "- -: color.button.icon.rest on color.button.background.rest needs 3",
                "- -: color.button.icon.rest on color.button.background.pressed needs 3",
            ]
        );
        // With a colour of its own it does not.
        assert_eq!(
            dark(&read(&[(TEXT, "#30323c"), (ICON, "#e6e8f0")])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_translucent_key_is_measured_over_the_panel() {
        let white = theme(&[(PANEL, "#ffffff"), (TEXT, "#ffffff")]);
        let told = |hex: &str| {
            let failures =
                button_failures(&white, None, &style(&[(BACKGROUND, hex)]), Ground::Page);
            failure_of(&failures, TEXT, BACKGROUND).map(|failure| failure.ratio)
        };
        // Black it holds; at 20 % it is `#cccccc` over the panel.
        assert_eq!(told("#000000"), None);
        let ratio = told("#00000033").expect("the faint key falls short");
        let wanted = contrast(rgb("#ffffff"), rgb("#cccccc"));
        assert!((ratio - wanted).abs() < 1e-9, "{ratio}");
        // `#767676` is the lightest grey white is read on, and `#777777` is not.
        assert_eq!(told("#00000089"), None);
        assert!(told("#00000088").is_some_and(|ratio| ratio > 4.4));
    }

    // --- What is behind a button ---

    /// A template with `sidebar` in its sidebar, and a picture behind the whole panel if `pictured`.
    fn with_sidebar(theme: Theme, sidebar: Vec<crate::Component>, pictured: bool) -> Template {
        let builder = TemplateFixture::new()
            .page(vec![button("on_page", 0)])
            .sidebar(sidebar)
            .builder()
            .theme(theme);
        let builder = if pictured {
            let picture = ImageAsset {
                origin: crate::image::ImageOrigin::File(ImagePath::parse("a.png").unwrap()),
                kind: crate::image::ImageKind::Png,
                bytes: vec![1].into(),
                width: 1,
                height: 1,
                animated: false,
            };
            builder
                .images(vec![picture])
                .panel_background(Some(ImageRef(0)))
        } else {
            builder
        };
        builder.build().unwrap()
    }

    fn quit(style: ThemeOverrides, tone: Option<Tone>) -> crate::Component {
        let mut quit = ComponentBuilder::button("quit")
            .tap(Action::App(AppAction::Quit))
            .build();
        (quit.style, quit.tone) = (style, tone);
        quit
    }

    #[test]
    fn in_the_sidebar_a_border_is_measured_on_the_sidebar() {
        // This grey holds on the panel's `#11121a` and not on the sidebar's `#191b26`.
        let grey = style(&[(BORDER, "#636363")]);
        let on = |ground| pairs(&button_failures(&theme(&[]), None, &grey, ground));
        assert_eq!(on(Ground::Page), Vec::<String>::new());
        let on_the_sidebar = "color.button.border on color.sidebar.background needs 3";
        assert_eq!(on(Ground::Sidebar), [format!("- -: {on_the_sidebar}")]);

        // And the other way round, with a sidebar that is light.
        let light = theme(&[(SIDEBAR, "#e6e8f0")]);
        let dark = style(&[(BORDER, "#16171f")]);
        let on = |ground| pairs(&button_failures(&light, None, &dark, ground));
        let on_the_page = "- -: color.button.border on color.panel.background needs 3";
        assert_eq!(on(Ground::Page), [on_the_page]);
        assert_eq!(on(Ground::Sidebar), Vec::<String>::new());

        // The template says the same of a button of each place.
        let mut bordered = button("side", 0);
        bordered.style = grey.clone();
        assert_eq!(
            pairs(&contrast_failures(&with_sidebar(
                theme(&[]),
                vec![bordered.clone()],
                false
            ))),
            [format!("side -: {on_the_sidebar}")]
        );
        assert_eq!(
            contrast_failures(&template(theme(&[]), vec![bordered])),
            vec![]
        );
    }

    #[test]
    fn a_translucent_key_of_the_sidebar_is_measured_over_it() {
        // White on a black key at 20 %: read on it over a black sidebar, and not over a white panel.
        let theme = theme(&[
            (PANEL, "#ffffff"),
            (SIDEBAR, "#000000"),
            (TEXT, "#ffffff"),
            (ICON, "#ffffff"),
            (SECONDARY, "#ffffff"),
            (PRESSED, "#000000"),
        ]);
        let faint = style(&[(BACKGROUND, "#00000033")]);
        let on = |own: &ThemeOverrides, ground| button_failures(&theme, None, own, ground);
        let on_the_page = on(&faint, Ground::Page);
        let ratio = failure_of(&on_the_page, TEXT, BACKGROUND).map(|failure| failure.ratio);
        assert!(ratio.is_some_and(|ratio| {
            (ratio - contrast(rgb("#ffffff"), rgb("#cccccc"))).abs() < 1e-9
        }));
        assert_eq!(on(&faint, Ground::Sidebar), vec![]);

        // The chip too, over the key and over the sidebar.
        let chipped = style(&[(BACKGROUND, "#00000033"), (CHIP, "#00000001")]);
        let icon_on_chip = |ground| {
            chip_failures(&theme, &chipped, ground)
                .first()
                .map(|failure| failure.background.to_string())
        };
        assert_eq!(icon_on_chip(Ground::Page).as_deref(), Some(CHIP));
        assert_eq!(icon_on_chip(Ground::Sidebar), None);
    }

    #[test]
    fn over_an_image_neither_is_measured() {
        let on =
            |own: &ThemeOverrides| pairs(&button_failures(&theme(&[]), None, own, Ground::Image));
        // A border that melts into both colours, and a key that lets everything through.
        assert_eq!(on(&style(&[(BORDER, "#16171f")])), Vec::<String>::new());
        let glass = style(&[(BACKGROUND, "#e6e8f033"), (TEXT, "#e6e8f0")]);
        assert_eq!(on(&glass), Vec::<String>::new());
        let chipped = style(&[(BACKGROUND, "#e6e8f0b3"), (CHIP, "#e6e8f080")]);
        assert_eq!(chip_failures(&theme(&[]), &chipped, Ground::Image), vec![]);

        // What goes on an opaque key is the same whatever is behind it.
        let dim = style(&[(TEXT, "#3a3d4f"), (CHIP, "#e6e8f0")]);
        let all = pairs(&button_failures(&theme(&[]), None, &dim, Ground::Page));
        assert_eq!(all.len(), 3, "{all:?}");
        assert_eq!(on(&dim), all);

        // A button of the sidebar of a template with a picture behind its panel; one of a page is
        // measured on the colour of the pages, as ever.
        let mut side = button("side", 0);
        side.style = style(&[(BORDER, "#16171f")]);
        let pictured = with_sidebar(theme(&[]), vec![side.clone()], true);
        assert_eq!(contrast_failures(&pictured), vec![]);
        let plain = with_sidebar(theme(&[]), vec![side], false);
        assert_eq!(contrast_failures(&plain).len(), 1);
    }

    #[test]
    fn what_depends_on_the_picture_is_a_border_or_a_translucent_key() {
        let theme = theme(&[]);
        let needs = |own: &[(&str, &str)]| needs_the_ground(&theme, &style(own));
        assert!(!needs(&[]));
        assert!(!needs(&[(BACKGROUND, "#303030"), (TEXT, "#ffffff")]));
        assert!(needs(&[(BORDER, "#e6e8f0")]));
        assert!(needs(&[(BACKGROUND, "#30303080")]));
        assert!(needs(&[(PRESSED, "#30303080")]));
        // Quit as it starts is opaque, with the border of the theme.
        let red = theme.button_style(true, None, &ThemeOverrides::default());
        assert!(!needs_the_ground(&theme, &red));
    }

    #[test]
    fn a_text_of_its_own_on_quit_is_measured_on_its_red() {
        // The theme's own text holds on its dark key; this one, only on it and not on the red.
        let own = style(&[(TEXT, "#f0b0b0"), (SECONDARY, "#ffffff"), (ICON, "#ffffff")]);
        let red = [
            "quit -: color.button.text.rest on color.button.background.rest needs 4.5",
            "quit -: color.button.text.rest on color.button.background.pressed needs 4.5",
        ];
        let told = |place: fn(Theme, Vec<crate::Component>) -> Template| {
            let failures = contrast_failures(&place(theme(&[]), vec![quit(own.clone(), None)]));
            let ratio = failures.first().map(|failure| failure.ratio);
            (pairs(&failures), ratio)
        };
        let ratio = contrast(rgb("#f0b0b0"), rgb("#b23a48"));
        for place in [
            template as fn(Theme, Vec<crate::Component>) -> Template,
            |theme, buttons| with_sidebar(theme, buttons, false),
        ] {
            let (pairs, first) = told(place);
            assert_eq!(pairs, red);
            assert!(first.is_some_and(|first| (first - ratio).abs() < 1e-9));
        }
        // Any other button with that text is measured on the theme's key, where it holds.
        let mut other = button("other", 0);
        other.style = own.clone();
        assert_eq!(
            contrast_failures(&template(theme(&[]), vec![other])),
            vec![]
        );
        // With a tone, on the tone's.
        let toned = quit(own, Some(Tone::Danger));
        assert_eq!(
            contrast_failures(&template(theme(&[]), vec![toned])),
            vec![]
        );
    }

    #[test]
    fn the_text_of_quit_is_measured_as_it_is_pressed_too() {
        let faint = theme(&[(QUIT_PRESSED, "#e8a0a8")]);
        assert_eq!(
            pairs(&theme_failures(&faint, None)),
            ["- -: color.quit.text on color.quit.pressed needs 4.5"]
        );
    }
}
