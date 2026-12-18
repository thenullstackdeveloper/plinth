//! Contrast as data: the WCAG 2.x ratio of two colours, the pairs of tokens
//! every theme, tone and state must meet, and the pairs a template falls
//! short of.
//!
//! For the catalog of themes it is a gate, which the tests of the tokens
//! file enforce. For a template it is a warning: a template whose colours
//! fall short still loads, and [`contrast_failures`] says where.

use crate::template::{ComponentId, Template};
use crate::theme::{Srgb8, Theme, ThemeOverrides, TokenPath, TokenValue, Tone};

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

/// How much contrast a pair needs, by WCAG 2.x at level AA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// Text on its background: 4.5:1 (success criterion 1.4.3).
    Text,
    /// What marks a button's edge on what is around it: 3:1 (1.4.11).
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
/// text at rest, pressed and toggled, Quit's text, and a button's border on
/// the panel and on the sidebar. A tone or a button's `style` changes the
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
        Requirement::Text,
        "color.quit.text",
        "color.quit.background",
    ),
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

/// A pair of [`CONTRAST_PAIRS`] that falls short: whose colours, the pair,
/// the ratio it has and the one it needs.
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
/// colours of `tone` over it, or with its own for `None`. A pair the theme
/// has no colours for is left out.
pub fn theme_failures(theme: &Theme, tone: Option<Tone>) -> Vec<ContrastFailure> {
    let style = tone_style(theme, tone);
    CONTRAST_PAIRS
        .iter()
        .filter_map(|&pair| failure(pair, theme, &style))
        .map(|failure| ContrastFailure { tone, ..failure })
        .collect()
}

/// What falls short in `template`, each failure once.
///
/// - First its theme: every pair of [`CONTRAST_PAIRS`].
/// - Then each button and each of its faces, with the tone it shows (the
///   face's, or else the button's) and its `style` over that tone: the
///   pairs those colours take part in, at rest, pressed and toggled, and its
///   border on the panel. A button with colours of its own is always on a
///   page, since the sidebar takes no tone and no `style`.
///
/// It warns and never refuses: a template that falls short still loads.
pub fn contrast_failures(template: &Template) -> Vec<ContrastFailure> {
    let theme = template.theme();
    let mut failures = theme_failures(theme, None);
    for component in template.components() {
        let faces = component.show.as_ref().map_or(0, |show| show.faces.len());
        let shown = std::iter::once(component.clone())
            .chain((0..faces).map(|index| component.with_face(index)));
        for button in shown {
            let style = tone_style(theme, button.tone).merged(&button.style);
            for &pair in CONTRAST_PAIRS {
                let (_, foreground, background) = pair;
                let its_own = style.get(foreground).is_some() || style.get(background).is_some();
                if !its_own || background == SIDEBAR_BACKGROUND {
                    continue;
                }
                let Some(failure) = failure(pair, theme, &style) else {
                    continue;
                };
                let failure = ContrastFailure {
                    component: Some(button.id.clone()),
                    tone: button.tone,
                    ..failure
                };
                if !failures.contains(&failure) {
                    failures.push(failure);
                }
            }
        }
    }
    failures
}

/// The colours of `tone` in `theme` as a button's style; none for `None`.
fn tone_style(theme: &Theme, tone: Option<Tone>) -> ThemeOverrides {
    tone.map(|tone| theme.tone_style(tone)).unwrap_or_default()
}

/// The pair as a failure, of no component and no tone, if its colours,
/// `style`'s over `theme`'s, fall short of its requirement.
fn failure(
    (requirement, foreground, background): (Requirement, &str, &str),
    theme: &Theme,
    style: &ThemeOverrides,
) -> Option<ContrastFailure> {
    let ratio = contrast(
        colour(theme, style, foreground)?,
        colour(theme, style, background)?,
    );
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
fn colour(theme: &Theme, style: &ThemeOverrides, path: &str) -> Option<Srgb8> {
    match style.get(path).or_else(|| theme.get(path))? {
        TokenValue::Color(c) => Some(*c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// The colours of the `default` theme the pairs use, and the tone
    /// `danger`'s.
    const DEFAULTS: [(&str, &str); 14] = [
        (PANEL, "#11121a"),
        (SIDEBAR, "#191b26"),
        (BACKGROUND, "#262a3b"),
        (PRESSED, "#343a55"),
        ("color.button.background.toggled", "#e0b05c"),
        (TEXT, "#e6e8f0"),
        ("color.button.text.toggled", "#15161e"),
        (BORDER, "#626a90"),
        ("color.quit.background", "#b23a48"),
        ("color.quit.text", "#ffffff"),
        ("color.tone.danger.background.rest", "#491d20"),
        ("color.tone.danger.background.pressed", "#63272c"),
        ("color.tone.danger.text", "#f7e3e5"),
        ("color.tone.danger.border", "#e23645"),
    ];

    fn rgb(hex: &str) -> Srgb8 {
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        Srgb8 {
            r: byte(1),
            g: byte(3),
            b: byte(5),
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
                    default: TokenValue::Color(rgb(hex)),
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
            .map(|(token, hex)| (path(token), TokenValue::Color(rgb(hex))))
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
        }
    }

    fn face(style: ThemeOverrides, tone: Option<Tone>) -> Face {
        Face {
            condition: Condition::Above(80),
            label: None,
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
        // The tone's text as dark as its background.
        let broken = theme(&[("color.tone.danger.text", "#491d20")]);
        let failures = theme_failures(&broken, Some(Tone::Danger));
        assert_eq!(
            pairs(&failures),
            [
                "- danger: color.button.text.rest on color.button.background.rest needs 4.5",
                "- danger: color.button.text.rest on color.button.background.pressed needs 4.5",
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
}
