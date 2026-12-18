//! Design tokens as the domain sees them: a closed catalog of named values,
//! each with its kind and whether a template may change it, and the resolved
//! theme a template carries.
//!
//! Only integers live here (no floats), so `Template` stays `Eq`. Reading the
//! tokens file and formatting CSS belong to other layers.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;

use crate::error::{InvalidCode, TemplateInvalid};

/// The dotted name of a token, like `color.button.background`: 2 to 5
/// segments, each `[a-z][a-z0-9-]*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TokenPath(String);

impl TokenPath {
    pub const MIN_SEGMENTS: usize = 2;
    pub const MAX_SEGMENTS: usize = 5;

    pub fn new(raw: &str) -> Result<Self, TemplateInvalid> {
        let segments: Vec<&str> = raw.split('.').collect();
        let count_ok = (Self::MIN_SEGMENTS..=Self::MAX_SEGMENTS).contains(&segments.len());
        if count_ok && segments.iter().all(|s| is_segment(s)) {
            Ok(Self(raw.to_string()))
        } else {
            Err(InvalidCode::InvalidTokenPath(raw.to_string()).into())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for TokenPath {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TokenPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `[A-Za-z0-9][A-Za-z0-9 -]*`: a font name that cannot carry CSS syntax.
fn is_font_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-')
}

/// `[a-z][a-z0-9-]*`: the rule for one segment of a token path.
fn is_segment(segment: &str) -> bool {
    let mut chars = segment.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

/// An sRGB colour with 8 bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Srgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A number with two decimals, stored as hundredths: `120` is `1.2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hundredths(pub u16);

/// Without trailing zeros: `1.2`, `1`, `1.35`, `1.05`.
impl fmt::Display for Hundredths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, frac) = (self.0 / 100, self.0 % 100);
        match frac {
            0 => write!(f, "{whole}"),
            _ if frac % 10 == 0 => write!(f, "{whole}.{}", frac / 10),
            _ => write!(f, "{whole}.{frac:02}"),
        }
    }
}

/// The kind of value a token holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Color,
    Dimension,
    Duration,
    FontWeight,
    Number,
    FontFamily,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TokenKind::Color => r##"a colour like "#1e1e2e""##,
            TokenKind::Dimension => r#"a dimension in whole pixels, like "64px""#,
            TokenKind::Duration => r#"a duration in whole milliseconds, like "200ms""#,
            TokenKind::FontWeight => r#"a font weight from 1 to 1000 or a name like "bold""#,
            TokenKind::Number => "a number with at most two decimals, like 1.2",
            TokenKind::FontFamily => "a list of font names",
        })
    }
}

/// A token's value, already parsed and typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenValue {
    Color(Srgb8),
    Px(u16),
    Ms(u16),
    FontWeight(u16),
    Number(Hundredths),
    FontFamily(Vec<String>),
}

impl TokenValue {
    pub fn kind(&self) -> TokenKind {
        match self {
            TokenValue::Color(_) => TokenKind::Color,
            TokenValue::Px(_) => TokenKind::Dimension,
            TokenValue::Ms(_) => TokenKind::Duration,
            TokenValue::FontWeight(_) => TokenKind::FontWeight,
            TokenValue::Number(_) => TokenKind::Number,
            TokenValue::FontFamily(_) => TokenKind::FontFamily,
        }
    }

    /// The number a range rule bounds, for the kinds that have one.
    fn magnitude(&self) -> Option<u16> {
        match self {
            TokenValue::Px(n) | TokenValue::Ms(n) | TokenValue::FontWeight(n) => Some(*n),
            TokenValue::Number(h) => Some(h.0),
            TokenValue::Color(_) | TokenValue::FontFamily(_) => None,
        }
    }

    /// `n` written in this value's unit, to report a bound: `44px`, `1.6`.
    fn in_unit(&self, n: u16) -> String {
        match self {
            TokenValue::Px(_) => TokenValue::Px(n).to_string(),
            TokenValue::Ms(_) => TokenValue::Ms(n).to_string(),
            TokenValue::Number(_) => Hundredths(n).to_string(),
            _ => n.to_string(),
        }
    }
}

impl fmt::Display for TokenValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenValue::Color(c) => write!(f, "#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
            TokenValue::Px(n) => write!(f, "{n}px"),
            TokenValue::Ms(n) => write!(f, "{n}ms"),
            TokenValue::FontWeight(n) => write!(f, "{n}"),
            TokenValue::Number(h) => write!(f, "{h}"),
            TokenValue::FontFamily(names) => f.write_str(&names.join(", ")),
        }
    }
}

/// What values a token accepts beyond its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenRule {
    Any,
    /// Inclusive bounds, in the token's own unit (hundredths for a number).
    Range {
        min: u16,
        max: u16,
    },
}

/// One entry of the catalog: its default, whether a template may change it
/// (`themeable`), and whether a theme of the catalog may not change it either
/// (`fixed`). A token that is neither themeable nor fixed only a theme
/// changes, like the colours of a tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpec {
    pub path: TokenPath,
    pub default: TokenValue,
    pub themeable: bool,
    pub fixed: bool,
    pub rule: TokenRule,
}

/// The name of a theme of the catalog, like `default`: `[a-z][a-z0-9-]*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThemeName(String);

impl ThemeName {
    /// The theme of a template that names none.
    const DEFAULT: &'static str = "default";

    /// One `[a-z][a-z0-9-]*` segment. A name no catalog can have is an
    /// unknown theme, without the list of the known ones, which only the
    /// catalog has.
    pub fn new(raw: &str) -> Result<Self, TemplateInvalid> {
        if is_segment(raw) {
            Ok(Self(raw.to_string()))
        } else {
            Err(InvalidCode::UnknownTheme {
                name: raw.to_string(),
                known: String::new(),
            }
            .into())
        }
    }

    /// `default`, the theme of a template that names none.
    pub fn default_name() -> Self {
        Self(Self::DEFAULT.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ThemeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A colour function a button asks for, whatever the theme: six of state,
/// which keep their family of colour in every theme, and six categorical
/// groups. A tone is a named style: its four colours go over the theme,
/// under the button's own `style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tone {
    Accent,
    Danger,
    Warning,
    Success,
    Info,
    Muted,
    Group1,
    Group2,
    Group3,
    Group4,
    Group5,
    Group6,
}

impl Tone {
    pub const ALL: [Tone; 12] = [
        Tone::Accent,
        Tone::Danger,
        Tone::Warning,
        Tone::Success,
        Tone::Info,
        Tone::Muted,
        Tone::Group1,
        Tone::Group2,
        Tone::Group3,
        Tone::Group4,
        Tone::Group5,
        Tone::Group6,
    ];

    /// The name a template writes, like `danger` or `group-1`.
    pub fn as_str(self) -> &'static str {
        match self {
            Tone::Accent => "accent",
            Tone::Danger => "danger",
            Tone::Warning => "warning",
            Tone::Success => "success",
            Tone::Info => "info",
            Tone::Muted => "muted",
            Tone::Group1 => "group-1",
            Tone::Group2 => "group-2",
            Tone::Group3 => "group-3",
            Tone::Group4 => "group-4",
            Tone::Group5 => "group-5",
            Tone::Group6 => "group-6",
        }
    }
}

impl fmt::Display for Tone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Tone {
    type Err = ();

    /// One of the twelve names of [`Tone::as_str`], and nothing else.
    fn from_str(raw: &str) -> Result<Self, ()> {
        Tone::ALL
            .into_iter()
            .find(|tone| tone.as_str() == raw)
            .ok_or(())
    }
}

/// A resolved theme: every token of the catalog with its value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Theme(BTreeMap<TokenPath, TokenValue>);

impl Theme {
    pub fn get(&self, path: &str) -> Option<&TokenValue> {
        self.0.get(path)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&TokenPath, &TokenValue)> {
        self.0.iter()
    }

    /// The token's value in pixels, if it is a dimension.
    pub fn px(&self, path: &str) -> Option<u16> {
        match self.get(path) {
            Some(TokenValue::Px(n)) => Some(*n),
            _ => None,
        }
    }

    /// The token's value in milliseconds, if it is a duration.
    pub fn ms(&self, path: &str) -> Option<u16> {
        match self.get(path) {
            Some(TokenValue::Ms(n)) => Some(*n),
            _ => None,
        }
    }

    /// The four colours of `tone` in this theme as a button's style:
    /// `color.tone.<tone>.background.rest`, `.text`, `.border` and
    /// `.background.pressed` over the four [`STYLE_TOKENS`], in their order.
    /// A tone token the theme lacks is left out.
    pub fn tone_style(&self, tone: Tone) -> ThemeOverrides {
        let [background, text, border, pressed] = STYLE_TOKENS;
        let tone = tone.as_str();
        ThemeOverrides(
            [
                (background, "background.rest"),
                (text, "text"),
                (border, "border"),
                (pressed, "background.pressed"),
            ]
            .into_iter()
            .filter_map(|(style, own)| {
                let value = self.get(&format!("color.tone.{tone}.{own}"))?;
                let path = TokenPath::new(style).expect("a style token is a valid path");
                Some((path, value.clone()))
            })
            .collect(),
        )
    }
}

/// The size of the panel window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelSize {
    pub width: u16,
    pub height: u16,
}

/// How many rows and columns a page's grid spans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub rows: u32,
    pub cols: u32,
}

/// The dimension tokens that decide whether a template fits the panel.
pub const LAYOUT_TOKENS: [&str; 8] = [
    "size.touch.min",
    "size.button.min",
    "size.sidebar.width",
    "space.page.gap",
    "space.page.padding",
    "space.sidebar.gap",
    "space.sidebar.padding",
    "size.sidebar.indicator",
];

/// The colours a button may change for itself with its `style`, and nothing
/// else: its size, shape and type stay those of the theme.
pub const STYLE_TOKENS: [&str; 4] = [
    "color.button.background",
    "color.button.text",
    "color.button.border",
    "color.button.pressed-background",
];

/// Some tokens with their values, checked like a theme's overrides but
/// without the defaults: what a button's `style` changes, and only that, so
/// the rest comes from the template's theme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeOverrides(Vec<(TokenPath, TokenValue)>);

/// Tokens as given, unchecked: a theme's delta, which the catalog checks
/// when it takes it ([`ThemeCatalog::with_themes`]).
impl FromIterator<(TokenPath, TokenValue)> for ThemeOverrides {
    fn from_iter<I: IntoIterator<Item = (TokenPath, TokenValue)>>(tokens: I) -> Self {
        ThemeOverrides(tokens.into_iter().collect())
    }
}

impl ThemeOverrides {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, path: &str) -> Option<&TokenValue> {
        self.0
            .iter()
            .find(|(p, _)| p.as_str() == path)
            .map(|(_, value)| value)
    }

    /// The tokens in the order they were given.
    pub fn iter(&self) -> impl Iterator<Item = (&TokenPath, &TokenValue)> {
        self.0.iter().map(|(path, value)| (path, value))
    }

    /// These tokens with `over` on top, token by token: each token `over`
    /// gives takes its value, in its place here or after these; the others
    /// keep theirs.
    pub fn merged(&self, over: &ThemeOverrides) -> ThemeOverrides {
        let mut merged = self.0.clone();
        for (path, value) in &over.0 {
            match merged.iter_mut().find(|(own, _)| own == path) {
                Some((_, own)) => *own = value.clone(),
                None => merged.push((path.clone(), value.clone())),
            }
        }
        ThemeOverrides(merged)
    }
}

/// The closed set of tokens, a template can only change what is here, and
/// the themes: each one the defaults with its own delta over them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCatalog {
    specs: Vec<TokenSpec>,
    themes: Vec<(ThemeName, ThemeOverrides)>,
}

impl ThemeCatalog {
    /// The tokens with a single theme, `default`, that changes none of them.
    pub fn new(specs: Vec<TokenSpec>) -> Result<Self, TemplateInvalid> {
        Self::with_themes(
            specs,
            vec![(ThemeName::default_name(), ThemeOverrides::default())],
        )
    }

    /// The tokens and the themes, each a name and its delta over the
    /// defaults. A delta may change any token but a `fixed` one, with a
    /// value of its kind that keeps to its rule.
    pub fn with_themes(
        specs: Vec<TokenSpec>,
        themes: Vec<(ThemeName, ThemeOverrides)>,
    ) -> Result<Self, TemplateInvalid> {
        let mut seen = std::collections::BTreeSet::new();
        for spec in &specs {
            if !seen.insert(spec.path.as_str()) {
                return Err(InvalidCode::DuplicateToken(spec.path.to_string()).into());
            }
            check_value(spec.path.as_str(), spec.rule, &spec.default)?;
        }
        let catalog = Self {
            specs,
            themes: Vec::new(),
        };
        for (_, delta) in &themes {
            for (path, value) in delta.iter() {
                let spec = catalog.known_spec(path.as_str())?;
                if spec.fixed {
                    return Err(InvalidCode::TokenNotThemeable(path.to_string()).into());
                }
                check_kind_and_rule(spec, path.as_str(), value)?;
            }
        }
        Ok(Self { themes, ..catalog })
    }

    /// The names of the themes, in the order the catalog was given them.
    pub fn theme_names(&self) -> Vec<&ThemeName> {
        self.themes.iter().map(|(name, _)| name).collect()
    }

    pub fn spec(&self, path: &str) -> Option<&TokenSpec> {
        self.specs.iter().find(|s| s.path.as_str() == path)
    }

    pub fn specs(&self) -> &[TokenSpec] {
        &self.specs
    }

    /// The theme of a template that changes nothing.
    pub fn defaults(&self) -> Theme {
        Theme(
            self.specs
                .iter()
                .map(|s| (s.path.clone(), s.default.clone()))
                .collect(),
        )
    }

    /// [`ThemeCatalog::resolve_with`] the `default` theme.
    pub fn resolve(&self, overrides: Vec<(String, TokenValue)>) -> Result<Theme, TemplateInvalid> {
        self.resolve_with(&ThemeName::default_name(), overrides)
    }

    /// The defaults, then the delta of the theme `base`, then a template's
    /// overrides. `base` must be a theme of the catalog. Each override must
    /// be the only one for its token, name a token of the catalog that a
    /// template may change, hold a value of its kind and keep to its rule.
    pub fn resolve_with(
        &self,
        base: &ThemeName,
        overrides: Vec<(String, TokenValue)>,
    ) -> Result<Theme, TemplateInvalid> {
        let Some((_, delta)) = self.themes.iter().find(|(name, _)| name == base) else {
            let known: Vec<&str> = self.themes.iter().map(|(name, _)| name.as_str()).collect();
            return Err(InvalidCode::UnknownTheme {
                name: base.to_string(),
                known: known.join(", "),
            }
            .into());
        };
        let mut theme = self.defaults();
        for (path, value) in delta.iter() {
            theme.0.insert(path.clone(), value.clone());
        }
        for (path, value) in self.check_overrides(overrides)? {
            theme.0.insert(path, value);
        }
        Ok(theme)
    }

    /// Only the given overrides, checked like `resolve` checks them and, on
    /// top, each one a token of `STYLE_TOKENS`: what a button's `style` may
    /// change. The other tokens are left out, not filled with defaults, so
    /// they keep the template's theme.
    pub fn resolve_partial(
        &self,
        overrides: Vec<(String, TokenValue)>,
    ) -> Result<ThemeOverrides, TemplateInvalid> {
        let checked = self.check_overrides(overrides)?;
        if let Some((path, _)) = checked
            .iter()
            .find(|(path, _)| !STYLE_TOKENS.contains(&path.as_str()))
        {
            return Err(InvalidCode::StyleTokenNotAllowed {
                token: path.to_string(),
            }
            .into());
        }
        Ok(ThemeOverrides(checked))
    }

    /// Each override, in this order: the only one for its token, a token of
    /// the catalog, one a template may change, a value of its kind and
    /// within its rule.
    fn check_overrides(
        &self,
        overrides: Vec<(String, TokenValue)>,
    ) -> Result<Vec<(TokenPath, TokenValue)>, TemplateInvalid> {
        let mut seen = std::collections::BTreeSet::new();
        let mut checked = Vec::with_capacity(overrides.len());
        for (name, value) in overrides {
            if !seen.insert(name.clone()) {
                return Err(InvalidCode::DuplicateToken(name).into());
            }
            let spec = self.template_spec(&name)?;
            check_kind_and_rule(spec, &name, &value)?;
            checked.push((spec.path.clone(), value));
        }
        Ok(checked)
    }

    /// The spec of a token a template may change: one of the catalog, and
    /// neither fixed nor one only a theme changes.
    pub fn template_spec(&self, name: &str) -> Result<&TokenSpec, TemplateInvalid> {
        let spec = self.known_spec(name)?;
        match (spec.themeable, spec.fixed) {
            (true, _) => Ok(spec),
            (false, true) => Err(InvalidCode::TokenNotThemeable(name.to_string()).into()),
            (false, false) => Err(InvalidCode::TokenThemeOnly(name.to_string()).into()),
        }
    }

    fn known_spec(&self, name: &str) -> Result<&TokenSpec, TemplateInvalid> {
        self.spec(name)
            .ok_or_else(|| InvalidCode::UnknownToken(name.to_string()).into())
    }
}

/// A value of the token's kind that keeps to its rule.
fn check_kind_and_rule(
    spec: &TokenSpec,
    token: &str,
    value: &TokenValue,
) -> Result<(), TemplateInvalid> {
    let expected = spec.default.kind();
    if value.kind() != expected {
        return Err(InvalidCode::TokenKindMismatch {
            token: token.to_string(),
            expected,
        }
        .into());
    }
    check_value(token, spec.rule, value)
}

/// A value keeps to its token's rule, and a font family list is plain names.
fn check_value(token: &str, rule: TokenRule, value: &TokenValue) -> Result<(), TemplateInvalid> {
    if let TokenValue::FontFamily(names) = value {
        if names.is_empty() || !names.iter().all(|n| is_font_name(n)) {
            return Err(InvalidCode::InvalidFontFamily(token.to_string()).into());
        }
    }
    if let TokenRule::Range { min, max } = rule {
        let inside = value.magnitude().is_some_and(|n| (min..=max).contains(&n));
        if !inside {
            return Err(InvalidCode::TokenOutOfRange {
                token: token.to_string(),
                value: value.to_string(),
                min: value.in_unit(min),
                max: value.in_unit(max),
            }
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON_BACKGROUND: &str = "color.button.background";

    fn colour(r: u8, g: u8, b: u8) -> TokenValue {
        TokenValue::Color(Srgb8 { r, g, b })
    }

    fn spec(path: &str, default: TokenValue) -> TokenSpec {
        TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default,
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
        }
    }

    fn catalog() -> ThemeCatalog {
        ThemeCatalog::new(vec![spec(BUTTON_BACKGROUND, colour(38, 42, 59))]).unwrap()
    }

    #[test]
    fn token_path_accepts_dotted_kebab_segments() {
        for raw in [
            "color.button",
            "color.button.background",
            "color.button.pressed-background",
            "a.b2.c-3.d",
        ] {
            assert_eq!(TokenPath::new(raw).unwrap().as_str(), raw);
        }
    }

    #[test]
    fn token_path_rejects_bad_segments() {
        for raw in [
            "color",
            "Color.button",
            "color..button",
            "color.button{",
            "a.b.c.d.e.f",
        ] {
            assert_eq!(
                TokenPath::new(raw).unwrap_err(),
                InvalidCode::InvalidTokenPath(raw.to_string()).into(),
                "`{raw}` must be rejected"
            );
        }
        // Five segments are the most: the state of a tone's colour.
        let tone = "color.tone.danger.background.rest";
        assert_eq!(TokenPath::new(tone).map(|p| p.to_string()), Ok(tone.into()));
    }

    #[test]
    fn tone_parses_every_name_and_rejects_others() {
        let names = [
            "accent", "danger", "warning", "success", "info", "muted", "group-1", "group-2",
            "group-3", "group-4", "group-5", "group-6",
        ];
        assert_eq!(Tone::ALL.map(Tone::as_str), names);
        for tone in Tone::ALL {
            assert_eq!(tone.as_str().parse::<Tone>(), Ok(tone), "{tone}");
        }
        for raw in ["red", "Danger", "group-7", "group1", ""] {
            assert_eq!(raw.parse::<Tone>(), Err(()), "`{raw}`");
        }
    }

    #[test]
    fn theme_name_is_one_lowercase_segment() {
        assert_eq!(ThemeName::default_name().as_str(), "default");
        assert_eq!(ThemeName::new("neon").unwrap().as_str(), "neon");
        for raw in ["", "Neon", "neon.dark", "neon dark", "2d"] {
            assert!(ThemeName::new(raw).is_err(), "`{raw}` must be rejected");
        }
    }

    fn theme(name: &str) -> ThemeName {
        ThemeName::new(name).unwrap()
    }

    #[test]
    fn an_unknown_theme_lists_the_known_ones() {
        let err = catalog().resolve_with(&theme("neon"), vec![]).unwrap_err();
        assert_eq!(
            err,
            InvalidCode::UnknownTheme {
                name: "neon".into(),
                known: "default".into(),
            }
            .into()
        );
        assert_eq!(
            err.to_string(),
            "unknown theme `neon`; the themes are: default"
        );
    }

    /// A catalog of a themeable colour, a theme-only colour and a fixed
    /// one, with `default` and a `dark` theme that changes the first two.
    fn themed_catalog() -> ThemeCatalog {
        let dark = ThemeOverrides(vec![
            (TokenPath::new(BUTTON_BACKGROUND).unwrap(), colour(1, 1, 1)),
            (TokenPath::new(TONE_TEXT).unwrap(), colour(2, 2, 2)),
        ]);
        ThemeCatalog::with_themes(
            vec![
                spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
                theme_only(TONE_TEXT, colour(247, 227, 229)),
                fixed(QUIT_BACKGROUND, colour(178, 58, 72)),
            ],
            vec![
                (ThemeName::default_name(), ThemeOverrides::default()),
                (theme("dark"), dark),
            ],
        )
        .unwrap()
    }

    #[test]
    fn a_theme_layers_its_delta_under_the_template() {
        let catalog = themed_catalog();
        assert_eq!(
            catalog.theme_names(),
            vec![&ThemeName::default_name(), &theme("dark")]
        );
        assert_eq!(catalog.resolve(vec![]).unwrap(), catalog.defaults());
        let dark = catalog
            .resolve_with(
                &theme("dark"),
                vec![(BUTTON_BACKGROUND.into(), colour(3, 3, 3))],
            )
            .unwrap();
        assert_eq!(dark.get(BUTTON_BACKGROUND), Some(&colour(3, 3, 3)));
        assert_eq!(dark.get(TONE_TEXT), Some(&colour(2, 2, 2)));
        assert_eq!(dark.get(QUIT_BACKGROUND), Some(&colour(178, 58, 72)));
        let known = catalog
            .resolve_with(&theme("neon"), vec![])
            .unwrap_err()
            .to_string();
        assert_eq!(known, "unknown theme `neon`; the themes are: default, dark");
    }

    #[test]
    fn a_template_cannot_change_a_theme_only_token() {
        let err = themed_catalog()
            .resolve(vec![(TONE_TEXT.into(), colour(255, 255, 255))])
            .unwrap_err();
        assert_eq!(err, InvalidCode::TokenThemeOnly(TONE_TEXT.into()).into());
        assert_eq!(
            err.to_string(),
            "theme token `color.tone.danger.text` can only be changed by a theme, not by a template"
        );
        // A fixed token keeps its own message.
        let err = themed_catalog()
            .resolve(vec![(QUIT_BACKGROUND.into(), colour(0, 0, 0))])
            .unwrap_err();
        assert_eq!(
            err,
            InvalidCode::TokenNotThemeable(QUIT_BACKGROUND.into()).into()
        );
    }

    #[test]
    fn a_theme_delta_is_checked_against_the_catalog() {
        let specs = || {
            vec![
                spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
                fixed(QUIT_BACKGROUND, colour(178, 58, 72)),
                ranged(BUTTON_MIN, TokenValue::Px(64), 44, 96),
            ]
        };
        let with = |path: &str, value: TokenValue| {
            ThemeCatalog::with_themes(
                specs(),
                vec![(
                    theme("x"),
                    ThemeOverrides(vec![(TokenPath::new(path).unwrap(), value)]),
                )],
            )
        };
        assert_eq!(
            with(QUIT_BACKGROUND, colour(0, 0, 0)),
            Err(InvalidCode::TokenNotThemeable(QUIT_BACKGROUND.into()).into())
        );
        assert_eq!(
            with("color.button.nope", colour(0, 0, 0)),
            Err(InvalidCode::UnknownToken("color.button.nope".into()).into())
        );
        assert_eq!(
            with(BUTTON_MIN, colour(0, 0, 0)),
            Err(InvalidCode::TokenKindMismatch {
                token: BUTTON_MIN.into(),
                expected: TokenKind::Dimension,
            }
            .into())
        );
        assert!(matches!(
            with(BUTTON_MIN, TokenValue::Px(40)),
            Err(TemplateInvalid {
                code: InvalidCode::TokenOutOfRange { .. },
                ..
            })
        ));
        assert!(with(BUTTON_BACKGROUND, colour(0, 0, 0)).is_ok());
    }

    #[test]
    fn tone_style_takes_the_four_tone_colours_in_style_order() {
        let paths = [
            ("color.tone.danger.background.rest", 1),
            ("color.tone.danger.background.pressed", 2),
            ("color.tone.danger.text", 3),
            ("color.tone.danger.border", 4),
            ("color.tone.success.text", 5),
        ];
        let catalog = ThemeCatalog::new(
            paths
                .iter()
                .map(|(path, n)| theme_only(path, colour(*n, *n, *n)))
                .collect(),
        )
        .unwrap();
        let style = catalog.defaults().tone_style(Tone::Danger);
        let got: Vec<(&str, &TokenValue)> = style.iter().map(|(p, v)| (p.as_str(), v)).collect();
        assert_eq!(
            got,
            vec![
                (STYLE_TOKENS[0], &colour(1, 1, 1)),
                (STYLE_TOKENS[1], &colour(3, 3, 3)),
                (STYLE_TOKENS[2], &colour(4, 4, 4)),
                (STYLE_TOKENS[3], &colour(2, 2, 2)),
            ]
        );
        // A tone whose colours the theme lacks gives only what it has.
        let success = catalog.defaults().tone_style(Tone::Success);
        assert_eq!(
            success.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
            vec![STYLE_TOKENS[1]]
        );
        assert!(catalog.defaults().tone_style(Tone::Muted).is_empty());
    }

    #[test]
    fn catalog_rejects_duplicate_paths() {
        let err = ThemeCatalog::new(vec![
            spec(BUTTON_BACKGROUND, colour(1, 2, 3)),
            spec(BUTTON_BACKGROUND, colour(4, 5, 6)),
        ])
        .unwrap_err();
        assert_eq!(
            err,
            InvalidCode::DuplicateToken(BUTTON_BACKGROUND.into()).into()
        );
    }

    #[test]
    fn resolve_without_overrides_returns_defaults() {
        let theme = catalog().resolve(vec![]).unwrap();
        assert_eq!(theme, catalog().defaults());
        assert_eq!(
            theme.get(BUTTON_BACKGROUND),
            Some(&TokenValue::Color(Srgb8 {
                r: 38,
                g: 42,
                b: 59
            }))
        );
        assert_eq!(theme.iter().count(), 1);
    }

    #[test]
    fn resolve_applies_an_override() {
        let theme = catalog()
            .resolve(vec![(BUTTON_BACKGROUND.into(), colour(30, 30, 46))])
            .unwrap();
        assert_eq!(theme.get(BUTTON_BACKGROUND), Some(&colour(30, 30, 46)));
        assert_eq!(theme.iter().count(), 1);
    }

    #[test]
    fn resolve_rejects_unknown_token() {
        let err = catalog()
            .resolve(vec![("color.button.nope".into(), colour(30, 30, 46))])
            .unwrap_err();
        assert_eq!(
            err,
            InvalidCode::UnknownToken("color.button.nope".into()).into()
        );
        assert_eq!(err.to_string(), "unknown theme token `color.button.nope`");
    }

    const BUTTON_MIN: &str = "size.button.min";
    const PAGE_TRANSITION: &str = "motion.page-transition";
    const LABEL_WEIGHT: &str = "font.weight.label";
    const LINE_HEIGHT: &str = "font.line-height.label";
    const QUIT_BACKGROUND: &str = "color.quit.background";
    const LABEL_FAMILY: &str = "font.family.label";
    const TONE_TEXT: &str = "color.tone.danger.text";

    fn ranged(path: &str, default: TokenValue, min: u16, max: u16) -> TokenSpec {
        TokenSpec {
            rule: TokenRule::Range { min, max },
            ..spec(path, default)
        }
    }

    fn fixed(path: &str, default: TokenValue) -> TokenSpec {
        TokenSpec {
            themeable: false,
            fixed: true,
            ..spec(path, default)
        }
    }

    fn theme_only(path: &str, default: TokenValue) -> TokenSpec {
        TokenSpec {
            themeable: false,
            ..spec(path, default)
        }
    }

    fn family(names: &[&str]) -> TokenValue {
        TokenValue::FontFamily(names.iter().map(|n| n.to_string()).collect())
    }

    /// One token of every kind, with the bounds of the real catalog.
    fn full_catalog() -> ThemeCatalog {
        ThemeCatalog::new(vec![
            spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
            fixed(QUIT_BACKGROUND, colour(178, 58, 72)),
            ranged(BUTTON_MIN, TokenValue::Px(64), 44, 96),
            ranged(PAGE_TRANSITION, TokenValue::Ms(200), 0, 400),
            ranged(LABEL_WEIGHT, TokenValue::FontWeight(600), 300, 900),
            ranged(LINE_HEIGHT, TokenValue::Number(Hundredths(120)), 100, 160),
            fixed(
                LABEL_FAMILY,
                family(&["system-ui", "Segoe UI", "Roboto", "sans-serif"]),
            ),
        ])
        .unwrap()
    }

    fn resolve_err(overrides: Vec<(&str, TokenValue)>) -> TemplateInvalid {
        full_catalog()
            .resolve(
                overrides
                    .into_iter()
                    .map(|(name, value)| (name.to_string(), value))
                    .collect(),
            )
            .unwrap_err()
    }

    #[test]
    fn resolve_rejects_non_themeable_token() {
        let err = resolve_err(vec![(QUIT_BACKGROUND, colour(38, 42, 59))]);
        assert_eq!(
            err,
            InvalidCode::TokenNotThemeable(QUIT_BACKGROUND.into()).into()
        );
        assert_eq!(
            err.to_string(),
            "theme token `color.quit.background` is fixed and cannot be changed by a template"
        );
        let err = resolve_err(vec![(LABEL_FAMILY, family(&["Arial"]))]);
        assert_eq!(
            err,
            InvalidCode::TokenNotThemeable(LABEL_FAMILY.into()).into()
        );
    }

    #[test]
    fn resolve_rejects_wrong_kind() {
        let err = resolve_err(vec![(BUTTON_BACKGROUND, TokenValue::Px(64))]);
        assert_eq!(
            err,
            InvalidCode::TokenKindMismatch {
                token: BUTTON_BACKGROUND.into(),
                expected: TokenKind::Color,
            }
            .into()
        );
        let err = resolve_err(vec![(BUTTON_MIN, TokenValue::Ms(64))]);
        assert_eq!(
            err.to_string(),
            r#"theme token `size.button.min` expects a dimension in whole pixels, like "64px""#
        );
    }

    #[test]
    fn resolve_rejects_below_min() {
        let err = resolve_err(vec![(BUTTON_MIN, TokenValue::Px(30))]);
        assert_eq!(
            err,
            InvalidCode::TokenOutOfRange {
                token: BUTTON_MIN.into(),
                value: "30px".into(),
                min: "44px".into(),
                max: "96px".into(),
            }
            .into()
        );
        assert_eq!(
            err.to_string(),
            "theme token `size.button.min`: 30px is outside the allowed range 44px to 96px"
        );
    }

    #[test]
    fn resolve_rejects_above_max_duration() {
        let err = resolve_err(vec![(PAGE_TRANSITION, TokenValue::Ms(500))]);
        assert_eq!(
            err.to_string(),
            "theme token `motion.page-transition`: 500ms is outside the allowed range 0ms to 400ms"
        );
    }

    #[test]
    fn resolve_rejects_number_out_of_range() {
        let err = resolve_err(vec![(LINE_HEIGHT, TokenValue::Number(Hundredths(170)))]);
        assert_eq!(
            err.to_string(),
            "theme token `font.line-height.label`: 1.7 is outside the allowed range 1 to 1.6"
        );
        let err = resolve_err(vec![(LABEL_WEIGHT, TokenValue::FontWeight(950))]);
        assert_eq!(
            err.to_string(),
            "theme token `font.weight.label`: 950 is outside the allowed range 300 to 900"
        );
    }

    #[test]
    fn resolve_rejects_duplicate_override() {
        let err = resolve_err(vec![
            (BUTTON_MIN, TokenValue::Px(72)),
            (BUTTON_MIN, TokenValue::Px(80)),
        ]);
        assert_eq!(err, InvalidCode::DuplicateToken(BUTTON_MIN.into()).into());
    }

    #[test]
    fn resolve_accepts_the_bounds() {
        for (px, ms, weight, number) in [(44, 0, 300, 100), (96, 400, 900, 160)] {
            let theme = full_catalog()
                .resolve(vec![
                    (BUTTON_MIN.into(), TokenValue::Px(px)),
                    (PAGE_TRANSITION.into(), TokenValue::Ms(ms)),
                    (LABEL_WEIGHT.into(), TokenValue::FontWeight(weight)),
                    (LINE_HEIGHT.into(), TokenValue::Number(Hundredths(number))),
                ])
                .unwrap();
            assert_eq!(theme.get(BUTTON_MIN), Some(&TokenValue::Px(px)));
            assert_eq!(theme.get(PAGE_TRANSITION), Some(&TokenValue::Ms(ms)));
            assert_eq!(
                theme.get(LABEL_WEIGHT),
                Some(&TokenValue::FontWeight(weight))
            );
            assert_eq!(
                theme.get(LINE_HEIGHT),
                Some(&TokenValue::Number(Hundredths(number)))
            );
            assert_eq!(theme.iter().count(), full_catalog().specs().len());
        }
    }

    #[test]
    fn catalog_rejects_default_out_of_range() {
        let err =
            ThemeCatalog::new(vec![ranged(BUTTON_MIN, TokenValue::Px(40), 44, 96)]).unwrap_err();
        assert_eq!(
            err,
            InvalidCode::TokenOutOfRange {
                token: BUTTON_MIN.into(),
                value: "40px".into(),
                min: "44px".into(),
                max: "96px".into(),
            }
            .into()
        );
    }

    #[test]
    fn catalog_rejects_injected_font_family() {
        for names in [&["Arial;}"][..], &[][..], &["Arial", "Segoe UI", "'x'"][..]] {
            let err = ThemeCatalog::new(vec![fixed(LABEL_FAMILY, family(names))]).unwrap_err();
            assert_eq!(
                err,
                InvalidCode::InvalidFontFamily(LABEL_FAMILY.into()).into(),
                "{names:?} must be rejected"
            );
        }
        assert_eq!(
            TemplateInvalid::from(InvalidCode::InvalidFontFamily(LABEL_FAMILY.into())).to_string(),
            "theme token `font.family.label` needs a non-empty list of plain font names"
        );
    }

    #[test]
    fn number_displays_without_trailing_zeros() {
        for (hundredths, text) in [
            (120, "1.2"),
            (100, "1"),
            (135, "1.35"),
            (105, "1.05"),
            (0, "0"),
        ] {
            assert_eq!(Hundredths(hundredths).to_string(), text);
            assert_eq!(TokenValue::Number(Hundredths(hundredths)).to_string(), text);
        }
        assert_eq!(TokenValue::Px(64).to_string(), "64px");
        assert_eq!(TokenValue::Ms(200).to_string(), "200ms");
        assert_eq!(TokenValue::FontWeight(600).to_string(), "600");
    }

    #[test]
    fn resolve_partial_checks_like_resolve_before_the_four_tokens() {
        let partial = |name: &str, value: TokenValue| {
            full_catalog().resolve_partial(vec![(name.to_string(), value)])
        };
        // One of the four, alone and without the defaults of the others.
        let style = partial(BUTTON_BACKGROUND, colour(122, 31, 43)).unwrap();
        assert_eq!(
            style.iter().collect::<Vec<_>>(),
            vec![(
                &TokenPath::new(BUTTON_BACKGROUND).unwrap(),
                &colour(122, 31, 43)
            )]
        );
        assert_eq!(style.get(BUTTON_MIN), None);

        // The checks of `resolve` come first, in its order: unknown, fixed,
        // kind and range, whether the token is one of the four or not.
        for (name, value, err) in [
            (
                "color.button.nope",
                colour(1, 2, 3),
                InvalidCode::UnknownToken("color.button.nope".into()).into(),
            ),
            (
                QUIT_BACKGROUND,
                colour(1, 2, 3),
                InvalidCode::TokenNotThemeable(QUIT_BACKGROUND.into()).into(),
            ),
            (
                BUTTON_BACKGROUND,
                TokenValue::Px(64),
                InvalidCode::TokenKindMismatch {
                    token: BUTTON_BACKGROUND.into(),
                    expected: TokenKind::Color,
                }
                .into(),
            ),
            (
                BUTTON_MIN,
                TokenValue::Px(40),
                InvalidCode::TokenOutOfRange {
                    token: BUTTON_MIN.into(),
                    value: "40px".into(),
                    min: "44px".into(),
                    max: "96px".into(),
                }
                .into(),
            ),
            // Only then, a valid token outside the four.
            (
                BUTTON_MIN,
                TokenValue::Px(64),
                InvalidCode::StyleTokenNotAllowed {
                    token: BUTTON_MIN.into(),
                }
                .into(),
            ),
        ] {
            assert_eq!(partial(name, value.clone()), Err(err), "{name}: {value}");
        }
        let twice = full_catalog().resolve_partial(vec![
            (BUTTON_BACKGROUND.into(), colour(1, 2, 3)),
            (BUTTON_BACKGROUND.into(), colour(4, 5, 6)),
        ]);
        assert_eq!(
            twice,
            Err(InvalidCode::DuplicateToken(BUTTON_BACKGROUND.into()).into())
        );
    }

    #[test]
    fn a_style_merges_over_another_token_by_token() {
        const TEXT: &str = "color.button.text";
        const BORDER: &str = "color.button.border";
        let catalog = ThemeCatalog::new(vec![
            spec(BUTTON_BACKGROUND, colour(0, 0, 0)),
            spec(TEXT, colour(0, 0, 0)),
            spec(BORDER, colour(0, 0, 0)),
        ])
        .unwrap();
        let style = |tokens: &[(&str, TokenValue)]| {
            catalog
                .resolve_partial(
                    tokens
                        .iter()
                        .map(|(name, value)| (name.to_string(), value.clone()))
                        .collect(),
                )
                .unwrap()
        };
        let button = style(&[
            (BUTTON_BACKGROUND, colour(1, 1, 1)),
            (TEXT, colour(2, 2, 2)),
        ]);
        let face = style(&[
            (BORDER, colour(3, 3, 3)),
            (BUTTON_BACKGROUND, colour(4, 4, 4)),
        ]);
        assert_eq!(
            button.merged(&face),
            style(&[
                (BUTTON_BACKGROUND, colour(4, 4, 4)),
                (TEXT, colour(2, 2, 2)),
                (BORDER, colour(3, 3, 3)),
            ])
        );
        assert_eq!(button.merged(&ThemeOverrides::default()), button);
        assert_eq!(ThemeOverrides::default().merged(&face), face);
    }

    #[test]
    fn theme_px_reads_dimensions() {
        let theme = full_catalog().defaults();
        assert_eq!(theme.px(BUTTON_MIN), Some(64));
        assert_eq!(theme.px(PAGE_TRANSITION), None);
        assert_eq!(theme.px(BUTTON_BACKGROUND), None);
        assert_eq!(theme.px("size.button.nope"), None);
        assert_eq!(theme.ms(PAGE_TRANSITION), Some(200));
        assert_eq!(theme.ms(BUTTON_MIN), None);
    }
}
