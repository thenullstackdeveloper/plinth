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

/// The dotted name of a token, like `color.button.background.rest`: 2 to 5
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

/// An sRGB colour with 8 bits per channel and an alpha byte: 255 is
/// opaque, 0 fully transparent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl From<Srgb8> for Rgba8 {
    fn from(c: Srgb8) -> Self {
        Self {
            r: c.r,
            g: c.g,
            b: c.b,
            a: 255,
        }
    }
}

impl Rgba8 {
    /// The colour without its alpha byte, if it is opaque.
    pub fn opaque(self) -> Option<Srgb8> {
        (self.a == 255).then_some(Srgb8 {
            r: self.r,
            g: self.g,
            b: self.b,
        })
    }

    /// This colour painted over the opaque `below`: "source over" in sRGB,
    /// channel by channel, `round(fg·a/255 + bg·(255−a)/255)`.
    pub fn over(self, below: Srgb8) -> Srgb8 {
        let a = u32::from(self.a);
        // The sum is at most 255·255, and `+ 127` rounds the division to the
        // nearest whole: it never lands on a half.
        let mix = |fg: u8, bg: u8| {
            let sum = u32::from(fg) * a + u32::from(bg) * (255 - a);
            u8::try_from((sum + 127) / 255).expect("a mix of two bytes is a byte")
        };
        Srgb8 {
            r: mix(self.r, below.r),
            g: mix(self.g, below.g),
            b: mix(self.b, below.b),
        }
    }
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
            TokenKind::Color => r##"a colour like "#1e1e2e", or "#1e1e2e80" with transparency"##,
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
    Color(Rgba8),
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
            TokenValue::Color(c) if c.a == 255 => write!(f, "#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
            TokenValue::Color(c) => {
                write!(f, "#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
            }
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
///
/// A token with an `alias` takes the value of that token, a role like
/// `color.surface.base`, wherever it has not been given one of its own; its
/// `default` is the role's default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpec {
    pub path: TokenPath,
    pub default: TokenValue,
    pub themeable: bool,
    pub fixed: bool,
    pub rule: TokenRule,
    pub alias: Option<TokenPath>,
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
/// groups. A tone is a named style: its seven colours go over the theme,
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

    /// The red Quit starts from, as a button's `style`: `color.quit.*` in its background, at rest and
    /// pressed, and in its text, which its icon and its sublabel follow
    /// ([`ThemeOverrides::with_icon_following_text`]); and no halo, no shadow and no chip. Its border
    /// is the theme's. A token the theme lacks is left out.
    pub fn quit_style(&self) -> ThemeOverrides {
        let [background, text, _border, pressed, _icon, halo, shadow, chip] = STYLE_TOKENS;
        let none = TokenValue::Color(Rgba8 {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        });
        [
            (background, self.get("color.quit.background")),
            (pressed, self.get("color.quit.pressed")),
            (text, self.get("color.quit.text")),
            (halo, Some(&none)),
            (shadow, Some(&none)),
            (chip, Some(&none)),
        ]
        .into_iter()
        .filter_map(|(token, value)| {
            let path = TokenPath::new(token).expect("a style token is a valid path");
            Some((path, value?.clone()))
        })
        .collect::<ThemeOverrides>()
        .with_icon_following_text()
    }

    /// What a button changes of the theme: the red if it `quits`, its tone over it and its `style`
    /// over both.
    pub fn button_style(
        &self,
        quits: bool,
        tone: Option<Tone>,
        style: &ThemeOverrides,
    ) -> ThemeOverrides {
        let red = if quits {
            self.quit_style()
        } else {
            ThemeOverrides::default()
        };
        let tone = tone.map(|tone| self.tone_style(tone)).unwrap_or_default();
        red.merged(&tone).merged(style)
    }

    /// The seven colours of `tone` in this theme as a button's style:
    /// `color.tone.<tone>.background.rest`, `.text`, `.border`,
    /// `.background.pressed`, `.icon`, `.halo` and `.chip.background` over
    /// the [`STYLE_TOKENS`] but the shadow, in their order; a tone gives no
    /// shadow. A tone token the theme lacks is left out. The sublabel follows the tone's text, and
    /// so does the icon where the theme gives the tone none of its own
    /// ([`ThemeOverrides::with_icon_following_text`]); every tone of the
    /// catalog has its icon.
    pub fn tone_style(&self, tone: Tone) -> ThemeOverrides {
        let [background, text, border, pressed, icon, halo, _shadow, chip] = STYLE_TOKENS;
        let tone = tone.as_str();
        ThemeOverrides(
            [
                (background, "background.rest"),
                (text, "text"),
                (border, "border"),
                (pressed, "background.pressed"),
                (icon, "icon"),
                (halo, "halo"),
                (chip, "chip.background"),
            ]
            .into_iter()
            .filter_map(|(style, own)| {
                let value = self.get(&format!("color.tone.{tone}.{own}"))?;
                let path = TokenPath::new(style).expect("a style token is a valid path");
                Some((path, value.clone()))
            })
            .collect(),
        )
        .with_icon_following_text()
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
    "size.touch-target.min",
    "size.button.min",
    "size.sidebar.width",
    "size.page.gap",
    "size.page.padding",
    "size.sidebar.gap",
    "size.sidebar.padding",
    "size.sidebar-indicator.height",
];

/// The roles: the colours, and the margin of the panel, a theme or a template
/// changes once for every component token that is an alias of one of them.
pub const ROLE_TOKENS: [&str; 7] = [
    "color.surface.base",
    "color.surface.raised",
    "color.surface.accent",
    "color.text.default",
    "color.text.on-accent",
    "color.border.default",
    "size.panel.padding",
];

/// The colours a button may change for itself with its `style`, and nothing
/// else: its size, shape and type stay those of the theme.
pub const STYLE_TOKENS: [&str; 8] = [
    "color.button.background.rest",
    "color.button.text.rest",
    "color.button.border",
    "color.button.background.pressed",
    "color.button.icon.rest",
    "color.button.halo.rest",
    "color.button.shadow",
    "color.button.chip.background.rest",
];

/// Each colour of a button's text and a colour that follows it in the same
/// state, its icon's and its sublabel's: each takes the text's where a layer
/// gives the text and not it ([`ThemeOverrides::with_icon_following_text`]).
const ICON_FOLLOWS_TEXT: [(&str, &str); 4] = [
    ("color.button.text.rest", "color.button.icon.rest"),
    ("color.button.text.toggled", "color.button.icon.toggled"),
    ("color.button.text.rest", "color.button.secondary.text.rest"),
    (
        "color.button.text.toggled",
        "color.button.secondary.text.toggled",
    ),
];

/// Why a colour token cannot take an alpha byte: see [`must_be_opaque`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueReason {
    /// Text or an icon: translucent, it would blur into what is under it.
    TextOrIcon,
    /// A background of the panel with nothing under it to show through.
    Surface,
}

impl fmt::Display for OpaqueReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OpaqueReason::TextOrIcon => {
                r##"is a text or icon colour and must be opaque, like "#e6e8f0""##
            }
            OpaqueReason::Surface => {
                r##"is a background with nothing under it and must be opaque, like "#11121a""##
            }
        })
    }
}

/// The backgrounds of the panel with nothing under them: the window shows
/// them as they are, so they must be opaque.
const OPAQUE_SURFACES: [&str; 4] = [
    "color.surface.base",
    "color.surface.raised",
    "color.panel.background",
    "color.sidebar.background",
];

/// Whether the colour token `path` must be opaque, and why: a token with a
/// `text` or `icon` segment, like `color.tone.danger.text`, and the four
/// surfaces of [`OPAQUE_SURFACES`]. Backgrounds, borders and shadows may be
/// translucent.
pub fn must_be_opaque(path: &str) -> Option<OpaqueReason> {
    if path
        .split('.')
        .any(|segment| matches!(segment, "text" | "icon"))
    {
        Some(OpaqueReason::TextOrIcon)
    } else if OPAQUE_SURFACES.contains(&path) {
        Some(OpaqueReason::Surface)
    } else {
        None
    }
}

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

    /// These colours as they go on a toggle that is on: each one in its `.toggled`, but for the
    /// border and the shadow, which have none, and the one it has while it is touched, which goes.
    pub fn as_toggled(&self) -> ThemeOverrides {
        self.iter()
            .filter(|(path, _)| !path.as_str().ends_with(".pressed"))
            .map(|(path, value)| {
                let on = path.as_str().strip_suffix(".rest").map(|part| {
                    TokenPath::new(&format!("{part}.toggled"))
                        .expect("the pair of a token is a valid path")
                });
                (on.unwrap_or_else(|| path.clone()), value.clone())
            })
            .collect()
    }

    /// These tokens with the icon and the sublabel following the text:
    /// where they give `color.button.text.rest` and not
    /// `color.button.icon.rest`, the icon takes the text's value, right
    /// after it, and the same with `.toggled` and with the sublabel's
    /// `color.button.secondary.text.*`. Applied to each layer on its own,
    /// so a layer that changes a button's text changes its icon and its
    /// sublabel too, unless it gives them.
    pub fn with_icon_following_text(self) -> ThemeOverrides {
        let mut tokens = self.0;
        for (text, follower) in ICON_FOLLOWS_TEXT {
            if tokens.iter().any(|(path, _)| path.as_str() == follower) {
                continue;
            }
            let Some(at) = tokens.iter().position(|(path, _)| path.as_str() == text) else {
                continue;
            };
            let path = TokenPath::new(follower).expect("a following token is a valid path");
            let value = tokens[at].1.clone();
            // Right after its text, so the order of a layer stays the one
            // it was written in.
            tokens.insert(at + 1, (path, value));
        }
        ThemeOverrides(tokens)
    }
}

/// Why an alias is refused: see [`InvalidCode::InvalidAlias`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasProblem {
    /// It names no token of the catalog.
    Unknown,
    /// It names a token that is an alias itself.
    OfAlias,
    /// It names a token with another type of value.
    OtherKind,
}

impl fmt::Display for AliasProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unknown => "it is not a token of the catalog",
            Self::OfAlias => "it is an alias itself, and an alias names a token with a value",
            Self::OtherKind => "it holds another type of value",
        })
    }
}

/// What a theme changes over the catalog: tokens with a value of their own,
/// and tokens that become an alias of another one, `{color.surface.base}`
/// in its file. A token with a value here is no longer an alias.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeDelta {
    pub values: ThemeOverrides,
    pub aliases: Vec<(TokenPath, TokenPath)>,
}

impl From<ThemeOverrides> for ThemeDelta {
    fn from(values: ThemeOverrides) -> Self {
        Self {
            values,
            aliases: Vec::new(),
        }
    }
}

/// The closed set of tokens, a template can only change what is here, and
/// the themes: each one the defaults with its own delta over them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCatalog {
    specs: Vec<TokenSpec>,
    themes: Vec<(ThemeName, ThemeDelta)>,
}

impl ThemeCatalog {
    /// The tokens with a single theme, `default`, that changes none of them.
    pub fn new(specs: Vec<TokenSpec>) -> Result<Self, TemplateInvalid> {
        Self::with_themes(
            specs,
            vec![(ThemeName::default_name(), ThemeDelta::default())],
        )
    }

    /// The tokens and the themes, each a name and its delta over the
    /// defaults. A delta may change any token but a `fixed` one, with a
    /// value of its kind that keeps to its rule.
    pub fn with_themes(
        specs: Vec<TokenSpec>,
        themes: Vec<(ThemeName, ThemeDelta)>,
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
        catalog.check_aliases(&catalog.aliases(&ThemeDelta::default(), &[]))?;
        for (_, delta) in &themes {
            let mut touched = std::collections::BTreeSet::new();
            let values = delta.values.iter().map(|(path, value)| (path, Some(value)));
            let aliases = delta.aliases.iter().map(|(path, _)| (path, None));
            for (path, value) in values.chain(aliases) {
                if !touched.insert(path) {
                    return Err(InvalidCode::DuplicateToken(path.to_string()).into());
                }
                let spec = catalog.known_spec(path.as_str())?;
                if spec.fixed {
                    return Err(InvalidCode::TokenNotThemeable(path.to_string()).into());
                }
                if let Some(value) = value {
                    check_kind_and_rule(spec, path.as_str(), value)?;
                }
            }
            catalog.check_aliases(&catalog.aliases(delta, &[]))?;
        }
        Ok(Self { themes, ..catalog })
    }

    /// The aliases left once `delta` and then a template's `overrides` have
    /// given their values: the catalog's, less the tokens given a value,
    /// with the delta's own aliases on top. Token to the token it takes.
    fn aliases<'a>(
        &'a self,
        delta: &'a ThemeDelta,
        overrides: &[(TokenPath, TokenValue)],
    ) -> BTreeMap<&'a TokenPath, &'a TokenPath> {
        let mut aliases: BTreeMap<&TokenPath, &TokenPath> = self
            .specs
            .iter()
            .filter_map(|spec| Some((&spec.path, spec.alias.as_ref()?)))
            .collect();
        for (path, _) in delta.values.iter() {
            aliases.remove(path);
        }
        for (path, target) in &delta.aliases {
            aliases.insert(path, target);
        }
        for (path, _) in overrides {
            aliases.remove(path);
        }
        aliases
    }

    /// Each alias names a token of the catalog, of its own kind, that is
    /// not an alias itself: one step, so no chain and no cycle.
    fn check_aliases(
        &self,
        aliases: &BTreeMap<&TokenPath, &TokenPath>,
    ) -> Result<(), TemplateInvalid> {
        for (&token, &target) in aliases {
            let invalid = |reason| {
                Err(InvalidCode::InvalidAlias {
                    token: token.to_string(),
                    target: target.to_string(),
                    reason,
                }
                .into())
            };
            let (Some(spec), Some(target_spec)) =
                (self.spec(token.as_str()), self.spec(target.as_str()))
            else {
                return invalid(AliasProblem::Unknown);
            };
            if aliases.contains_key(target) {
                return invalid(AliasProblem::OfAlias);
            }
            if spec.default.kind() != target_spec.default.kind() {
                return invalid(AliasProblem::OtherKind);
            }
        }
        Ok(())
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
    /// overrides, each with the icon following its text, then the aliases
    /// still left take their token's value and keep to their own rule.
    /// `base` must be a theme of the catalog. Each override must be the
    /// only one for its token, name a token of the catalog that a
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
        // The icon follows the text in each layer: the theme's delta, then
        // the template's overrides.
        let delta = &ThemeDelta {
            values: self.with_icon_following_text(delta.values.clone()),
            aliases: delta.aliases.clone(),
        };
        let overrides = self
            .with_icon_following_text(ThemeOverrides(self.check_overrides(overrides)?))
            .0;
        let mut theme = self.defaults();
        let given = overrides.iter().map(|(path, value)| (path, value));
        for (path, value) in delta.values.iter().chain(given) {
            theme.0.insert(path.clone(), value.clone());
        }
        // Every alias left takes its token's value, which is final: an
        // alias never names another alias. Then each keeps to its own rule.
        for (token, target) in self.aliases(delta, &overrides) {
            let value = theme.0[target].clone();
            let rule = self.spec(token.as_str()).map_or(TokenRule::Any, |s| s.rule);
            check_value(token.as_str(), rule, &value)?;
            theme.0.insert(token.clone(), value);
        }
        Ok(theme)
    }

    /// Only the given overrides, checked like `resolve` checks them and, on
    /// top, each one a token of `STYLE_TOKENS`: what a button's `style` may
    /// change, with the icon following the text. The other tokens are left
    /// out, not filled with defaults, so they keep the template's theme.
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
        Ok(self.with_icon_following_text(ThemeOverrides(checked)))
    }

    /// `layer`, whose tokens are all of this catalog, with the icon
    /// following its text ([`ThemeOverrides::with_icon_following_text`]) as
    /// long as this catalog has the icon's token.
    fn with_icon_following_text(&self, layer: ThemeOverrides) -> ThemeOverrides {
        let mut followed = layer.with_icon_following_text();
        followed
            .0
            .retain(|(path, _)| self.spec(path.as_str()).is_some());
        followed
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

/// A value keeps to its token's rule, a font family list is plain names, and
/// a colour that must be opaque ([`must_be_opaque`]) is.
fn check_value(token: &str, rule: TokenRule, value: &TokenValue) -> Result<(), TemplateInvalid> {
    if let TokenValue::Color(colour) = value {
        if let (None, Some(reason)) = (colour.opaque(), must_be_opaque(token)) {
            return Err(InvalidCode::TokenMustBeOpaque {
                token: token.to_string(),
                reason,
            }
            .into());
        }
    }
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

    const BUTTON_BACKGROUND: &str = "color.button.background.rest";

    fn colour(r: u8, g: u8, b: u8) -> TokenValue {
        TokenValue::Color(Srgb8 { r, g, b }.into())
    }

    fn spec(path: &str, default: TokenValue) -> TokenSpec {
        TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default,
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }
    }

    fn catalog() -> ThemeCatalog {
        ThemeCatalog::new(vec![spec(BUTTON_BACKGROUND, colour(38, 42, 59))]).unwrap()
    }

    #[test]
    fn token_path_accepts_dotted_kebab_segments() {
        for raw in [
            "color.button",
            "color.button.background.rest",
            "color.button.background.pressed",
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
                (ThemeName::default_name(), ThemeDelta::default()),
                (theme("dark"), dark.into()),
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
                    ThemeOverrides(vec![(TokenPath::new(path).unwrap(), value)]).into(),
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

    const ROLE: &str = "color.text.default";
    const BUTTON_TEXT: &str = "color.button.text.rest";

    fn path(raw: &str) -> TokenPath {
        TokenPath::new(raw).unwrap()
    }

    fn alias_of(token: &str, role: &str, default: TokenValue) -> TokenSpec {
        TokenSpec {
            alias: Some(path(role)),
            ..spec(token, default)
        }
    }

    /// A role, a component token that is its alias, and a theme `dark` that
    /// gives the role a value of its own.
    fn aliased_catalog(dark: ThemeDelta) -> Result<ThemeCatalog, TemplateInvalid> {
        ThemeCatalog::with_themes(
            vec![
                spec(ROLE, colour(230, 232, 240)),
                alias_of(BUTTON_TEXT, ROLE, colour(230, 232, 240)),
                spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
            ],
            vec![
                (ThemeName::default_name(), ThemeDelta::default()),
                (theme("dark"), dark),
            ],
        )
    }

    fn value(theme: &Theme, token: &str) -> TokenValue {
        theme.get(token).cloned().unwrap()
    }

    #[test]
    fn an_alias_takes_its_role_unless_it_is_given_a_value() {
        let catalog =
            aliased_catalog(ThemeOverrides(vec![(path(ROLE), colour(1, 1, 1))]).into()).unwrap();
        let resolve = |base: &str, overrides: Vec<(&str, TokenValue)>| {
            catalog
                .resolve_with(
                    &theme(base),
                    overrides
                        .into_iter()
                        .map(|(t, v)| (t.to_string(), v))
                        .collect(),
                )
                .unwrap()
        };
        // The theme's role reaches the alias.
        assert_eq!(
            value(&resolve("dark", vec![]), BUTTON_TEXT),
            colour(1, 1, 1)
        );
        // So does the template's.
        let role = resolve("dark", vec![(ROLE, colour(2, 2, 2))]);
        assert_eq!(value(&role, BUTTON_TEXT), colour(2, 2, 2));
        // A value of the alias's own wins, and the role keeps its own.
        let own = resolve("default", vec![(BUTTON_TEXT, colour(3, 3, 3))]);
        assert_eq!(value(&own, BUTTON_TEXT), colour(3, 3, 3));
        assert_eq!(value(&own, ROLE), colour(230, 232, 240));

        // A theme can give the alias a value, or make it the alias of
        // another token.
        let valued =
            aliased_catalog(ThemeOverrides(vec![(path(BUTTON_TEXT), colour(4, 4, 4))]).into())
                .unwrap();
        let dark = valued.resolve_with(&theme("dark"), vec![(ROLE.into(), colour(5, 5, 5))]);
        assert_eq!(value(&dark.unwrap(), BUTTON_TEXT), colour(4, 4, 4));
        let repointed = aliased_catalog(ThemeDelta {
            values: ThemeOverrides::default(),
            aliases: vec![(path(BUTTON_TEXT), path(BUTTON_BACKGROUND))],
        })
        .unwrap();
        let dark = repointed.resolve_with(&theme("dark"), vec![]).unwrap();
        assert_eq!(value(&dark, BUTTON_TEXT), colour(38, 42, 59));
    }

    #[test]
    fn an_alias_keeps_to_its_own_rule() {
        const ROLE_SIZE: &str = "size.role.min";
        let catalog = ThemeCatalog::new(vec![
            ranged(ROLE_SIZE, TokenValue::Px(64), 0, 200),
            TokenSpec {
                alias: Some(path(ROLE_SIZE)),
                ..ranged(BUTTON_MIN, TokenValue::Px(64), 44, 96)
            },
        ])
        .unwrap();
        let err = catalog
            .resolve(vec![(ROLE_SIZE.into(), TokenValue::Px(120))])
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "theme token `size.button.min`: 120px is outside the allowed range 44px to 96px"
        );
    }

    #[test]
    fn why_an_alias_is_refused_is_said_in_english() {
        for (reason, said) in [
            (AliasProblem::Unknown, "it is not a token of the catalog"),
            (
                AliasProblem::OfAlias,
                "it is an alias itself, and an alias names a token with a value",
            ),
            (AliasProblem::OtherKind, "it holds another type of value"),
        ] {
            assert_eq!(reason.to_string(), said);
        }
    }

    #[test]
    fn an_alias_names_a_token_with_a_value_of_its_kind() {
        let invalid = |token: &str, target: &str, reason: AliasProblem| {
            Err(InvalidCode::InvalidAlias {
                token: token.into(),
                target: target.into(),
                reason,
            }
            .into())
        };
        let delta = |aliases: &[(&str, &str)]| ThemeDelta {
            values: ThemeOverrides::default(),
            aliases: aliases.iter().map(|(a, b)| (path(a), path(b))).collect(),
        };
        // In a theme's delta.
        assert_eq!(
            aliased_catalog(delta(&[(BUTTON_BACKGROUND, "color.text.nope")])),
            invalid(BUTTON_BACKGROUND, "color.text.nope", AliasProblem::Unknown)
        );
        assert_eq!(
            aliased_catalog(delta(&[(BUTTON_BACKGROUND, BUTTON_TEXT)])),
            invalid(BUTTON_BACKGROUND, BUTTON_TEXT, AliasProblem::OfAlias)
        );
        assert_eq!(
            aliased_catalog(delta(&[(ROLE, BUTTON_TEXT)])),
            invalid(BUTTON_TEXT, ROLE, AliasProblem::OfAlias),
            "a role made an alias leaves its own aliases two deep"
        );
        // In the tokens themselves.
        let base = |specs: Vec<TokenSpec>| ThemeCatalog::new(specs);
        assert_eq!(
            base(vec![
                spec(ROLE, colour(0, 0, 0)),
                alias_of(BUTTON_TEXT, "size.button.min", colour(0, 0, 0)),
                ranged(BUTTON_MIN, TokenValue::Px(64), 44, 96),
            ]),
            invalid(BUTTON_TEXT, BUTTON_MIN, AliasProblem::OtherKind)
        );
        assert_eq!(
            base(vec![
                alias_of(ROLE, BUTTON_TEXT, colour(0, 0, 0)),
                alias_of(BUTTON_TEXT, ROLE, colour(0, 0, 0)),
            ]),
            invalid(BUTTON_TEXT, ROLE, AliasProblem::OfAlias)
        );
        assert_eq!(
            TemplateInvalid::from(InvalidCode::InvalidAlias {
                token: BUTTON_TEXT.into(),
                target: ROLE.into(),
                reason: AliasProblem::OfAlias,
            })
            .to_string(),
            "theme token `color.button.text.rest` cannot be an alias of `color.text.default`: it is an alias itself, and an alias names a token with a value"
        );
        assert!(aliased_catalog(delta(&[(BUTTON_BACKGROUND, ROLE)])).is_ok());
    }

    #[test]
    fn tone_style_takes_the_seven_tone_colours_in_style_order() {
        let paths = [
            ("color.tone.danger.background.rest", 1),
            ("color.tone.danger.background.pressed", 2),
            ("color.tone.danger.text", 3),
            ("color.tone.danger.border", 4),
            ("color.tone.success.text", 5),
            ("color.tone.danger.icon", 6),
            ("color.tone.danger.halo", 7),
            ("color.tone.danger.chip.background", 8),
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
                // The sublabel follows the tone's text, right after it.
                ("color.button.secondary.text.rest", &colour(3, 3, 3)),
                (STYLE_TOKENS[2], &colour(4, 4, 4)),
                (STYLE_TOKENS[3], &colour(2, 2, 2)),
                ("color.button.icon.rest", &colour(6, 6, 6)),
                (STYLE_TOKENS[5], &colour(7, 7, 7)),
                (STYLE_TOKENS[7], &colour(8, 8, 8)),
            ]
        );
        // A tone whose colours the theme lacks gives only what it has, and
        // the sublabel and the icon follow its text.
        let success = catalog.defaults().tone_style(Tone::Success);
        assert_eq!(
            success.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
            vec![
                STYLE_TOKENS[1],
                "color.button.secondary.text.rest",
                "color.button.icon.rest"
            ]
        );
        assert!(catalog.defaults().tone_style(Tone::Muted).is_empty());
    }

    /// A theme with Quit's three colours and, of the tone `danger`, its background, its text and its
    /// icon.
    fn theme_that_quits() -> Theme {
        let paths = [
            ("color.quit.background", 1),
            ("color.quit.pressed", 2),
            ("color.quit.text", 3),
            ("color.tone.danger.background.rest", 4),
            ("color.tone.danger.background.pressed", 5),
            ("color.tone.danger.text", 6),
            ("color.tone.danger.icon", 7),
            (BUTTON_BACKGROUND, 8),
        ];
        let specs = paths.map(|(path, n)| fixed(path, colour(n, n, n)));
        ThemeCatalog::new(specs.to_vec()).unwrap().defaults()
    }

    /// The tokens `style` gives, by their name.
    fn by_name(style: &ThemeOverrides) -> BTreeMap<&str, TokenValue> {
        style.iter().map(|(p, v)| (p.as_str(), v.clone())).collect()
    }

    fn transparent() -> TokenValue {
        TokenValue::Color(rgba(0, 0, 0, 0))
    }

    #[test]
    fn quit_starts_red_and_plain() {
        // Its border is not here: it is the theme's.
        let wanted = BTreeMap::from([
            ("color.button.background.rest", colour(1, 1, 1)),
            ("color.button.background.pressed", colour(2, 2, 2)),
            ("color.button.text.rest", colour(3, 3, 3)),
            ("color.button.secondary.text.rest", colour(3, 3, 3)),
            ("color.button.icon.rest", colour(3, 3, 3)),
            ("color.button.halo.rest", transparent()),
            ("color.button.shadow", transparent()),
            ("color.button.chip.background.rest", transparent()),
        ]);
        let theme = theme_that_quits();
        assert_eq!(by_name(&theme.quit_style()), wanted);
        let plain = theme.button_style(true, None, &ThemeOverrides::default());
        assert_eq!(by_name(&plain), wanted);

        // A token the theme lacks is left out, as a tone's.
        let bare = ThemeCatalog::new(vec![fixed("color.quit.text", colour(3, 3, 3))]).unwrap();
        let style = bare.defaults().quit_style();
        assert_eq!(style.get("color.button.text.rest"), Some(&colour(3, 3, 3)));
        assert_eq!(style.get("color.button.background.rest"), None);
        assert_eq!(style.get("color.button.background.pressed"), None);
    }

    #[test]
    fn a_tone_goes_over_the_red_and_a_colour_over_the_tone() {
        let theme = theme_that_quits();
        let own = ThemeOverrides(vec![(path(BUTTON_BACKGROUND), colour(9, 9, 9))]);
        let style = theme.button_style(true, Some(Tone::Danger), &own);
        let of = |token: &str| style.get(token).cloned();
        assert_eq!(of("color.button.background.rest"), Some(colour(9, 9, 9)));
        assert_eq!(of("color.button.background.pressed"), Some(colour(5, 5, 5)));
        assert_eq!(of("color.button.text.rest"), Some(colour(6, 6, 6)));
        assert_eq!(
            of("color.button.secondary.text.rest"),
            Some(colour(6, 6, 6))
        );
        assert_eq!(of("color.button.icon.rest"), Some(colour(7, 7, 7)));
        // What neither gives is still Quit's.
        assert_eq!(of("color.button.shadow"), Some(transparent()));

        // Without a tone, its colour goes over the red.
        let style = theme.button_style(true, None, &own);
        assert_eq!(style.get(BUTTON_BACKGROUND), Some(&colour(9, 9, 9)));
        assert_eq!(style.get(BUTTON_TEXT), Some(&colour(3, 3, 3)));
    }

    #[test]
    fn a_button_that_does_not_quit_has_no_red() {
        let theme = theme_that_quits();
        let none = ThemeOverrides::default();
        assert!(theme.button_style(false, None, &none).is_empty());
        assert_eq!(
            theme.button_style(false, Some(Tone::Danger), &none),
            theme.tone_style(Tone::Danger)
        );
        let own = ThemeOverrides(vec![(path(BUTTON_BACKGROUND), colour(9, 9, 9))]);
        assert_eq!(theme.button_style(false, None, &own), own);
        assert_eq!(
            theme.button_style(false, Some(Tone::Danger), &own),
            theme.tone_style(Tone::Danger).merged(&own)
        );
    }

    /// The border and the shadow have no other one for on, and what is on does not change as it is
    /// touched.
    #[test]
    fn as_toggled_moves_each_colour_to_its_pair() {
        let all: Vec<(&str, u8)> = STYLE_TOKENS
            .into_iter()
            .chain(["color.button.secondary.text.rest"])
            .zip(1..)
            .collect();
        let style: ThemeOverrides = all
            .iter()
            .map(|(token, n)| (path(token), colour(*n, *n, *n)))
            .collect();
        let of = |token: &str| {
            let (_, n) = all.iter().find(|(one, _)| *one == token).unwrap();
            colour(*n, *n, *n)
        };
        let wanted = BTreeMap::from([
            (
                "color.button.background.toggled",
                of("color.button.background.rest"),
            ),
            ("color.button.text.toggled", of("color.button.text.rest")),
            (
                "color.button.secondary.text.toggled",
                of("color.button.secondary.text.rest"),
            ),
            ("color.button.icon.toggled", of("color.button.icon.rest")),
            ("color.button.halo.toggled", of("color.button.halo.rest")),
            (
                "color.button.chip.background.toggled",
                of("color.button.chip.background.rest"),
            ),
            ("color.button.border", of("color.button.border")),
            ("color.button.shadow", of("color.button.shadow")),
        ]);
        assert_eq!(by_name(&style.as_toggled()), wanted);

        // Only what is there: the rest is the theme's.
        assert!(ThemeOverrides::default().as_toggled().is_empty());
        let text = ThemeOverrides(vec![(path(BUTTON_TEXT), colour(9, 9, 9))]);
        assert_eq!(
            by_name(&text.as_toggled()),
            BTreeMap::from([("color.button.text.toggled", colour(9, 9, 9))])
        );
        let pressed = ThemeOverrides(vec![(
            path("color.button.background.pressed"),
            colour(9, 9, 9),
        )]);
        assert!(pressed.as_toggled().is_empty());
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
            Some(&TokenValue::Color(
                Srgb8 {
                    r: 38,
                    g: 42,
                    b: 59
                }
                .into()
            ))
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
    const PAGE_TRANSITION: &str = "motion.page-transition.duration";
    const LABEL_WEIGHT: &str = "font.label.weight";
    const LINE_HEIGHT: &str = "font.label.line-height";
    const QUIT_BACKGROUND: &str = "color.quit.background";
    const LABEL_FAMILY: &str = "font.label.family";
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
            "theme token `motion.page-transition.duration`: 500ms is outside the allowed range 0ms to 400ms"
        );
    }

    #[test]
    fn resolve_rejects_number_out_of_range() {
        let err = resolve_err(vec![(LINE_HEIGHT, TokenValue::Number(Hundredths(170)))]);
        assert_eq!(
            err.to_string(),
            "theme token `font.label.line-height`: 1.7 is outside the allowed range 1 to 1.6"
        );
        let err = resolve_err(vec![(LABEL_WEIGHT, TokenValue::FontWeight(950))]);
        assert_eq!(
            err.to_string(),
            "theme token `font.label.weight`: 950 is outside the allowed range 300 to 900"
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
            "theme token `font.label.family` needs a non-empty list of plain font names"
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
    fn resolve_partial_checks_like_resolve_before_the_eight_tokens() {
        let partial = |name: &str, value: TokenValue| {
            full_catalog().resolve_partial(vec![(name.to_string(), value)])
        };
        // One of the eight, alone and without the defaults of the others.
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
        // kind and range, whether the token is one of the eight or not.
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
            // Only then, a valid token outside the eight.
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
        const TEXT: &str = "color.button.text.rest";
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

    // --- Colours with an alpha byte ---

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba8 {
        Rgba8 { r, g, b, a }
    }

    #[test]
    fn rgba_over_composites_source_over() {
        let black = Srgb8 { r: 0, g: 0, b: 0 };
        let grey = Srgb8 {
            r: 0x80,
            g: 0x80,
            b: 0x80,
        };
        assert_eq!(rgba(0xff, 0xff, 0xff, 0x80).over(black), grey);
        let blue = Srgb8 {
            r: 0x26,
            g: 0x2a,
            b: 0x3b,
        };
        assert_eq!(rgba(0x26, 0x2a, 0x3b, 255).over(black), blue);
        assert_eq!(rgba(0x26, 0x2a, 0x3b, 0).over(grey), grey);
    }

    #[test]
    fn a_colour_with_alpha_is_written_with_eight_digits() {
        let translucent = TokenValue::Color(rgba(0x26, 0x2a, 0x3b, 0x80));
        assert_eq!(translucent.to_string(), "#262a3b80");
        let opaque = TokenValue::Color(rgba(0x26, 0x2a, 0x3b, 0xff));
        assert_eq!(opaque.to_string(), "#262a3b");
    }

    #[test]
    fn text_icon_and_surface_tokens_must_be_opaque() {
        for path in [
            "color.button.text.rest",
            "color.text.default",
            "color.tone.danger.text",
            "color.quit.text",
            "color.button.icon.rest",
        ] {
            assert_eq!(
                must_be_opaque(path),
                Some(OpaqueReason::TextOrIcon),
                "`{path}`"
            );
        }
        for path in [
            "color.surface.base",
            "color.surface.raised",
            "color.panel.background",
            "color.sidebar.background",
        ] {
            assert_eq!(
                must_be_opaque(path),
                Some(OpaqueReason::Surface),
                "`{path}`"
            );
        }
        for path in [
            "color.button.background.rest",
            "color.button.border",
            "color.tone.danger.border",
        ] {
            assert_eq!(must_be_opaque(path), None, "`{path}`");
        }
    }

    #[test]
    fn a_template_text_colour_with_alpha_is_refused() {
        let catalog = ThemeCatalog::new(vec![
            spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
            spec("color.button.text.rest", colour(230, 232, 240)),
        ])
        .unwrap();
        let translucent = || {
            vec![(
                "color.button.text.rest".to_string(),
                TokenValue::Color(rgba(0xff, 0xff, 0xff, 0x80)),
            )]
        };
        let refused: TemplateInvalid = InvalidCode::TokenMustBeOpaque {
            token: "color.button.text.rest".into(),
            reason: OpaqueReason::TextOrIcon,
        }
        .into();
        assert_eq!(catalog.resolve(translucent()).unwrap_err(), refused);
        assert_eq!(catalog.resolve_partial(translucent()).unwrap_err(), refused);
        // A background may be translucent, in `theme` and in `style`.
        let background = || {
            vec![(
                BUTTON_BACKGROUND.to_string(),
                TokenValue::Color(rgba(0x26, 0x2a, 0x3b, 0x80)),
            )]
        };
        assert!(catalog.resolve(background()).is_ok());
        assert!(catalog.resolve_partial(background()).is_ok());
    }

    // --- The icon's colour ---

    #[test]
    fn an_icon_follows_the_text_of_its_layer() {
        const ON_ACCENT: &str = "color.text.on-accent";
        const TEXT_TOGGLED: &str = "color.button.text.toggled";
        const ICON: &str = "color.button.icon.rest";
        const ICON_TOGGLED: &str = "color.button.icon.toggled";
        let red = || TokenValue::Color(rgba(0xff, 0, 0, 0xff));
        let blue = || TokenValue::Color(rgba(0, 0, 0xff, 0xff));
        let dark = || TokenValue::Color(rgba(0x11, 0x11, 0x11, 0xff));
        // The text and the icon of a button, each an alias of its role, a
        // tone `danger` with its text and its icon, and a theme `paper`
        // whose delta changes the text and not the icon.
        let catalog = ThemeCatalog::with_themes(
            vec![
                spec(ROLE, colour(230, 232, 240)),
                spec(ON_ACCENT, colour(21, 22, 30)),
                spec(BUTTON_BACKGROUND, colour(38, 42, 59)),
                alias_of(BUTTON_TEXT, ROLE, colour(230, 232, 240)),
                alias_of(TEXT_TOGGLED, ON_ACCENT, colour(21, 22, 30)),
                alias_of(ICON, ROLE, colour(230, 232, 240)),
                alias_of(ICON_TOGGLED, ON_ACCENT, colour(21, 22, 30)),
                theme_only("color.tone.danger.text", colour(247, 227, 229)),
                theme_only("color.tone.danger.icon", colour(226, 54, 69)),
            ],
            vec![
                (ThemeName::default_name(), ThemeDelta::default()),
                (
                    theme("paper"),
                    ThemeOverrides(vec![(path(BUTTON_TEXT), colour(1, 1, 1))]).into(),
                ),
            ],
        )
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
        // A `style` with the text and no icon: the icon takes the text.
        assert_eq!(style(&[(BUTTON_TEXT, red())]).get(ICON), Some(&red()));
        // With an icon of its own, the icon keeps it.
        let both = style(&[(BUTTON_TEXT, red()), (ICON, blue())]);
        assert_eq!(both.get(ICON), Some(&blue()));
        // A `style` without the text leaves the icon to the theme.
        assert_eq!(style(&[(BUTTON_BACKGROUND, red())]).get(ICON), None);
        // A template's `theme` with the toggled text: the toggled icon too.
        let toggled = catalog
            .resolve(vec![(TEXT_TOGGLED.into(), dark())])
            .unwrap();
        assert_eq!(toggled.get(ICON_TOGGLED), Some(&dark()));
        assert_eq!(toggled.get(ICON), Some(&colour(230, 232, 240)));
        // A theme's delta with the text: its icon too.
        let paper = catalog.resolve_with(&theme("paper"), vec![]).unwrap();
        assert_eq!(paper.get(ICON), Some(&colour(1, 1, 1)));
        // A tone without a `style`: the tone's own icon.
        let danger = catalog.defaults().tone_style(Tone::Danger);
        assert_eq!(danger.get(ICON), Some(&colour(226, 54, 69)));
        // The rule itself, layer by layer.
        let layer = ThemeOverrides(vec![
            (path(TEXT_TOGGLED), dark()),
            (path(ICON), blue()),
            (path(BUTTON_TEXT), red()),
        ])
        .with_icon_following_text();
        assert_eq!(layer.get(ICON), Some(&blue()));
        assert_eq!(layer.get(ICON_TOGGLED), Some(&dark()));
        assert_eq!(
            ThemeOverrides::default().with_icon_following_text(),
            ThemeOverrides::default()
        );
    }
}
