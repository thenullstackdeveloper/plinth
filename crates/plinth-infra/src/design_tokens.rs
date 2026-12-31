//! The design tokens: `design/tokens.json`, a DTCG 2025.10 file, embedded in
//! the binary and read into the domain's `ThemeCatalog`.
//!
//! The reader is a strict profile of the Design Tokens Format 2025.10: a
//! subset of the format, never an extension of it. `tests/dtcg_conformance.rs`
//! holds it to the official test suite (every negative fixture is rejected)
//! and checks the catalog's files against the official schema. It accepts:
//! - at the root, `$schema`, which it ignores, so a file can name the
//!   official schema for editors and validators;
//! - six `$type`s, inherited from the nearest group: `color` (`srgb`, with a
//!   six-digit `hex` that matches its `components` and an optional `alpha`
//!   from 0 to 1 with at most two decimals), `dimension` (whole `px`),
//!   `duration` (whole `ms`), `fontWeight` (a whole number), `number` (at most
//!   two decimals) and `fontFamily` (a list of names);
//! - group and token names in lowercase kebab case, and token paths of two to
//!   five names;
//! - a whole `$value` may be an alias, `"{color.surface.base}"`: the token
//!   takes the value of that one, which must have a value of the same
//!   `$type` in the same file;
//! - `$description` (a string), `$deprecated` (true, false or a string) and
//!   `$extensions` (an object), whose only entry it reads is Plinth's own,
//!   `$extensions["dev.plinth"]`: `themeable`, `fixed`, `min` and `max`.
//!
//! It rejects the rest of the format, each for a reason:
//! - the composite types (`border`, `shadow`, `typography`, `gradient`,
//!   `transition`, `strokeStyle`) and `cubicBezier`: the panel has nothing to
//!   paint with them, and every token becomes one CSS value written from
//!   numbers;
//! - other colour spaces and a colour without `hex`: the panel is sRGB,
//!   contrast is measured there, and the CSS is written as `#rrggbb` or, with
//!   an alpha, `#rrggbbaa`;
//! - `rem`, fractions of a pixel, seconds, font weight keywords, a font
//!   family as one string and negative numbers: each kind has one exact form,
//!   so a value never needs converting;
//! - one-name paths and names outside kebab case: a path is also the key a
//!   template writes and, with dashes, the CSS variable;
//! - an alias of an alias, a cycle, an alias to another type, an alias inside
//!   a value, `$ref`, `$extends` and `$root`: every alias resolves in one step
//!   when the catalog loads, and nothing inherits from elsewhere;
//! - any other `$` key, and `$schema` anywhere but the root.
//!
//! Each theme of the catalog is a delta over those tokens, in
//! `design/themes/<name>.tokens.json`: the same groups with `$type` and
//! tokens with `$value`, without `$extensions`, since what a token admits
//! comes from `tokens.json`. A delta cannot touch a `fixed` token. Its
//! aliases name tokens of `tokens.json`, and the catalog checks them.
//!
//! Every error starts with the path of the group or token it is about.

use plinth_application::{TemplateError, ThemeProblem};
use plinth_domain::theme::ThemeName;
use plinth_domain::{
    Hundredths, Rgba8, ThemeCatalog, ThemeDelta, TokenPath, TokenRule, TokenSpec, TokenValue,
};
use serde_json::{Map, Value};

use crate::theme_scalars::parse_hex_color;

/// The tokens file, embedded so a build always carries the catalog it was
/// tested with.
pub const TOKENS_SRC: &str = include_str!("../../../design/tokens.json");

/// The themes of the catalog, each its name and its delta, embedded like
/// the tokens.
pub const THEMES: [(&str, &str); 6] = [
    (
        "default",
        include_str!("../../../design/themes/default.tokens.json"),
    ),
    (
        "neon",
        include_str!("../../../design/themes/neon.tokens.json"),
    ),
    (
        "mosaico",
        include_str!("../../../design/themes/mosaico.tokens.json"),
    ),
    (
        "continuo",
        include_str!("../../../design/themes/continuo.tokens.json"),
    ),
    (
        "arte",
        include_str!("../../../design/themes/arte.tokens.json"),
    ),
    (
        "cristal",
        include_str!("../../../design/themes/cristal.tokens.json"),
    ),
];

/// The `$type`s the reader takes.
const TYPES: [&str; 6] = [
    "color",
    "dimension",
    "duration",
    "fontWeight",
    "number",
    "fontFamily",
];

/// The vendor key under `$extensions` that holds Plinth's own data.
const EXTENSION_KEY: &str = "dev.plinth";

/// The `$` keys a group may carry; everything else starting with `$` is out.
const GROUP_KEYS: [&str; 4] = ["$type", "$description", "$extensions", "$deprecated"];

/// The keys the root may carry: a group's, and `$schema`, which names the
/// schema of the file for editors and validators and means nothing here.
const ROOT_KEYS: [&str; 5] = [
    "$type",
    "$description",
    "$extensions",
    "$deprecated",
    "$schema",
];

/// The keys a token may carry.
const TOKEN_KEYS: [&str; 5] = [
    "$value",
    "$type",
    "$description",
    "$extensions",
    "$deprecated",
];

/// The keys `$extensions["dev.plinth"]` may carry.
const PLINTH_KEYS: [&str; 4] = ["themeable", "fixed", "min", "max"];

/// How far a colour component may sit from `round(byte / 255, 3)`.
const COMPONENT_TOLERANCE: f64 = 0.0005;

const LITERAL_HINT: &str = "write the value itself";
const DIMENSION_RULE: &str =
    r#"a dimension must be whole pixels, like { "value": 64, "unit": "px" }"#;
const DURATION_RULE: &str =
    r#"a duration must be whole milliseconds, like { "value": 200, "unit": "ms" }"#;
const FONT_WEIGHT_RULE: &str = "a font weight must be a whole number from 1 to 1000";
const NUMBER_RULE: &str = "a number needs at most two decimals, from 0 to 655.35";
const FONT_FAMILY_RULE: &str = "a font family must be a list of names";
const ALPHA_RULE: &str = "`alpha` must be a number from 0 to 1 with at most two decimals";

/// The catalog of the embedded tokens file and themes.
pub fn embedded_catalog() -> Result<ThemeCatalog, TemplateError> {
    load_catalog_with_themes(TOKENS_SRC, &THEMES)
}

/// Reads a tokens file and the deltas of its themes, each a name and its
/// file, into a catalog.
pub fn load_catalog_with_themes(
    tokens: &str,
    themes: &[(&str, &str)],
) -> Result<ThemeCatalog, TemplateError> {
    let specs = read_specs(tokens)?;
    let mut deltas = Vec::with_capacity(themes.len());
    for (name, src) in themes {
        let in_theme = |error: TemplateError| match error {
            TemplateError::Theme(ThemeProblem::Tokens { at, detail, .. }) => {
                TemplateError::Theme(ThemeProblem::Tokens {
                    theme: Some((*name).to_string()),
                    at,
                    detail,
                })
            }
            other => other,
        };
        let theme = ThemeName::new(name).map_err(|e| in_theme(invalid_file(e)))?;
        let delta = read_delta(src).map_err(in_theme)?;
        // Each delta on its own first, so an error names its theme.
        ThemeCatalog::with_themes(specs.clone(), vec![(theme.clone(), delta.clone())])
            .map_err(|e| in_theme(invalid_file(e)))?;
        deltas.push((theme, delta));
    }
    ThemeCatalog::with_themes(specs, deltas).map_err(invalid_file)
}

/// Reads a tokens file into a catalog whose only theme is `default`.
pub fn load_catalog(src: &str) -> Result<ThemeCatalog, TemplateError> {
    ThemeCatalog::new(read_specs(src)?).map_err(invalid_file)
}

/// A token's `$value` as its file writes it.
#[derive(Debug, Clone)]
enum Written {
    Value(TokenValue),
    /// `"{color.surface.base}"`: the value of that token.
    Alias(TokenPath),
}

/// One token as its file writes it, before any alias is followed.
#[derive(Debug, Clone)]
struct WrittenToken {
    path: TokenPath,
    /// The `$type`, its own or its group's.
    kind: String,
    value: Written,
    themeable: bool,
    fixed: bool,
    rule: TokenRule,
}

/// Every token of a tokens file, in the order it lists them. An alias
/// takes the value of its token, which must be one of the file with a
/// value of the same `$type`: one step, never an alias of an alias.
fn read_specs(src: &str) -> Result<Vec<TokenSpec>, TemplateError> {
    let written = read_written(src)?;
    written
        .iter()
        .map(|token| {
            let (default, alias) = match &token.value {
                Written::Value(value) => (value.clone(), None),
                Written::Alias(target) => {
                    (alias_value(&written, token, target)?, Some(target.clone()))
                }
            };
            let dotted = token.path.as_str();
            let spec = TokenSpec {
                path: token.path.clone(),
                default,
                themeable: token.themeable,
                fixed: token.fixed,
                rule: token.rule,
                alias,
            };
            // The domain checks the default against its rule; asking it per
            // token keeps the token's path at the front of the message.
            let alone = TokenSpec {
                alias: None,
                ..spec.clone()
            };
            ThemeCatalog::new(vec![alone]).map_err(|e| invalid(dotted, &e.to_string()))?;
            Ok(spec)
        })
        .collect()
}

/// The value `token` takes as an alias of `target`.
fn alias_value(
    written: &[WrittenToken],
    token: &WrittenToken,
    target: &TokenPath,
) -> Result<TokenValue, TemplateError> {
    let here = token.path.as_str();
    let find = |path: &TokenPath| written.iter().find(|t| &t.path == path);
    let Some(found) = find(target) else {
        return Err(invalid(
            here,
            &format!("the alias `{{{target}}}` names no token of this file"),
        ));
    };
    match &found.value {
        Written::Value(_) if found.kind != token.kind => Err(invalid(
            here,
            &format!(
                "`{{{target}}}` is a `{}`, not a `{}`",
                found.kind, token.kind
            ),
        )),
        Written::Value(value) => Ok(value.clone()),
        Written::Alias(_) => {
            // Follow the chain: back to `token` is a cycle, anything else
            // an alias two steps deep.
            let mut next = Some(found);
            let mut seen = Vec::new();
            while let Some(step) = next {
                if step.path == token.path {
                    return Err(invalid(
                        here,
                        &format!("the alias `{{{target}}}` leads back to it in a cycle"),
                    ));
                }
                if seen.contains(&&step.path) {
                    break;
                }
                seen.push(&step.path);
                next = match &step.value {
                    Written::Alias(path) => find(path),
                    Written::Value(_) => None,
                };
            }
            Err(invalid(
                here,
                &format!("`{{{target}}}` is an alias itself; an alias names a token with a value"),
            ))
        }
    }
}

/// Every token of a file as it writes it.
fn read_written(src: &str) -> Result<Vec<WrittenToken>, TemplateError> {
    let doc: Value = serde_json::from_str(src).map_err(invalid_file)?;
    let root = doc
        .as_object()
        .ok_or_else(|| invalid_file("the root is not an object"))?;
    let mut tokens = Vec::new();
    read_group(root, &mut Vec::new(), None, &mut tokens)?;
    Ok(tokens)
}

/// A theme's delta: read like a tokens file, each token only its path and
/// its value or alias, and without `$extensions` anywhere. Its aliases name
/// tokens of the catalog, which checks them.
fn read_delta(src: &str) -> Result<ThemeDelta, TemplateError> {
    let doc: Value = serde_json::from_str(src).map_err(invalid_file)?;
    check_no_extensions(&doc, &mut Vec::new())?;
    let mut delta = ThemeDelta::default();
    let mut values = Vec::new();
    for token in read_written(src)? {
        match token.value {
            Written::Value(value) => values.push((token.path, value)),
            Written::Alias(target) => delta.aliases.push((token.path, target)),
        }
    }
    delta.values = values.into_iter().collect();
    Ok(delta)
}

/// No group or token of a theme's delta has `$extensions`.
fn check_no_extensions(node: &Value, path: &mut Vec<String>) -> Result<(), TemplateError> {
    let Some(map) = node.as_object() else {
        return Ok(());
    };
    if map.contains_key("$extensions") {
        return Err(invalid(
            &display_path(path),
            "a theme cannot have `$extensions`; what a token admits comes from tokens.json",
        ));
    }
    for (name, child) in map.iter().filter(|(name, _)| !name.starts_with('$')) {
        path.push(name.clone());
        check_no_extensions(child, path)?;
        path.pop();
    }
    Ok(())
}

/// Walks a group: a child with `$value` is a token, any other child a group.
fn read_group(
    group: &Map<String, Value>,
    path: &mut Vec<String>,
    inherited_type: Option<&str>,
    tokens: &mut Vec<WrittenToken>,
) -> Result<(), TemplateError> {
    let here = display_path(path);
    if path.is_empty() {
        check_dollar_keys(group, &ROOT_KEYS, &here)?;
        if group.get("$schema").is_some_and(|s| !s.is_string()) {
            return Err(invalid(&here, "`$schema` must be a string"));
        }
    } else {
        check_dollar_keys(group, &GROUP_KEYS, &here)?;
    }
    check_metadata(group, &here)?;
    let group_type = match group.get("$type") {
        Some(t) => Some(
            t.as_str()
                .ok_or_else(|| invalid(&here, "`$type` must be a string"))?,
        ),
        None => inherited_type,
    };
    for (name, node) in group {
        if name.starts_with('$') {
            continue;
        }
        path.push(name.clone());
        let dotted = path.join(".");
        if !is_kebab(name) {
            return Err(invalid(
                &dotted,
                &format!("`{name}` is not a lowercase kebab-case name like `button-min`"),
            ));
        }
        let child = node
            .as_object()
            .ok_or_else(|| invalid(&dotted, "is not an object"))?;
        if child.contains_key("$value") {
            tokens.push(read_token(child, &dotted, group_type)?);
        } else {
            read_group(child, path, group_type, tokens)?;
        }
        path.pop();
    }
    Ok(())
}

fn read_token(
    token: &Map<String, Value>,
    dotted: &str,
    group_type: Option<&str>,
) -> Result<WrittenToken, TemplateError> {
    check_dollar_keys(token, &TOKEN_KEYS, dotted)?;
    check_metadata(token, dotted)?;
    if let Some(child) = token.keys().find(|k| !k.starts_with('$')) {
        return Err(invalid(
            dotted,
            &format!("a token cannot have children, but it has `{child}`"),
        ));
    }
    let kind = match token.get("$type") {
        Some(t) => t
            .as_str()
            .ok_or_else(|| invalid(dotted, "`$type` must be a string"))?,
        None => group_type.ok_or_else(|| invalid(dotted, "has no $type"))?,
    };
    let value = &token["$value"];
    let written = |value| -> Result<WrittenToken, TemplateError> {
        let (themeable, fixed, rule) = read_extensions(token, dotted, kind)?;
        Ok(WrittenToken {
            path: TokenPath::new(dotted).map_err(|e| invalid(dotted, &e.to_string()))?,
            kind: kind.to_string(),
            value,
            themeable,
            fixed,
            rule,
        })
    };
    if let Some(target) = read_alias(value, dotted)? {
        if !TYPES.contains(&kind) {
            return Err(invalid(dotted, &format!("unsupported $type `{kind}`")));
        }
        return written(Written::Alias(target));
    }
    check_no_references(value, dotted)?;
    let default = match kind {
        "color" => read_color(value, dotted)?,
        "dimension" => TokenValue::Px(
            read_unit_value(value, "px").ok_or_else(|| invalid(dotted, DIMENSION_RULE))?,
        ),
        "duration" => TokenValue::Ms(
            read_unit_value(value, "ms").ok_or_else(|| invalid(dotted, DURATION_RULE))?,
        ),
        "fontWeight" => TokenValue::FontWeight(
            whole(value)
                .filter(|w| (1..=1000).contains(w))
                .ok_or_else(|| invalid(dotted, FONT_WEIGHT_RULE))?,
        ),
        "number" => {
            TokenValue::Number(hundredths(value).ok_or_else(|| invalid(dotted, NUMBER_RULE))?)
        }
        "fontFamily" => TokenValue::FontFamily(
            read_font_family(value).ok_or_else(|| invalid(dotted, FONT_FAMILY_RULE))?,
        ),
        other => return Err(invalid(dotted, &format!("unsupported $type `{other}`"))),
    };
    written(Written::Value(default))
}

/// A whole `$value` like `"{color.surface.base}"`: the path it names.
fn read_alias(value: &Value, path: &str) -> Result<Option<TokenPath>, TemplateError> {
    let Some(inner) = value
        .as_str()
        .and_then(|s| s.strip_prefix('{'))
        .and_then(|s| s.strip_suffix('}'))
    else {
        return Ok(None);
    };
    TokenPath::new(inner)
        .map(Some)
        .map_err(|_| invalid(path, &format!("`{{{inner}}}` does not name a token")))
}

/// Rejects the `$` keys outside `allowed`, naming the references DTCG has and
/// Plinth does not support.
fn check_dollar_keys(
    node: &Map<String, Value>,
    allowed: &[&str],
    path: &str,
) -> Result<(), TemplateError> {
    for key in node.keys().filter(|k| k.starts_with('$')) {
        if matches!(key.as_str(), "$ref" | "$extends" | "$root") {
            return Err(invalid(
                path,
                &format!("`{key}` is not supported; {LITERAL_HINT}"),
            ));
        }
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(path, &format!("unknown key `{key}`")));
        }
    }
    Ok(())
}

/// `$description`, `$deprecated` and `$extensions` of a group or token
/// have the types DTCG gives them, even where the reader does not use them.
fn check_metadata(node: &Map<String, Value>, path: &str) -> Result<(), TemplateError> {
    if node.get("$description").is_some_and(|d| !d.is_string()) {
        return Err(invalid(path, "`$description` must be a string"));
    }
    if node
        .get("$deprecated")
        .is_some_and(|d| !d.is_boolean() && !d.is_string())
    {
        return Err(invalid(
            path,
            "`$deprecated` must be true, false or a string",
        ));
    }
    if node.get("$extensions").is_some_and(|e| !e.is_object()) {
        return Err(invalid(path, "`$extensions` must be an object"));
    }
    Ok(())
}

/// A `$value` holds literals only: no `{group.token}` alias and no `$ref`,
/// at any depth.
fn check_no_references(value: &Value, path: &str) -> Result<(), TemplateError> {
    match value {
        Value::String(s) if s.starts_with('{') && s.ends_with('}') => Err(invalid(
            path,
            &format!("aliases like `{{group.token}}` are not supported; {LITERAL_HINT}"),
        )),
        Value::Array(items) => items.iter().try_for_each(|v| check_no_references(v, path)),
        Value::Object(map) => {
            if map.contains_key("$ref") {
                return Err(invalid(
                    path,
                    &format!("`$ref` is not supported; {LITERAL_HINT}"),
                ));
            }
            map.values().try_for_each(|v| check_no_references(v, path))
        }
        _ => Ok(()),
    }
}

/// An `srgb` colour, read from its six-digit `hex`, whose `components` must
/// be `round(byte / 255, 3)` within the tolerance, and its `alpha`, from 0 to
/// 1 with at most two decimals, 1 if it has none. The alpha byte is
/// `round(alpha × 255)`: `0.85` is `0xd9`.
fn read_color(value: &Value, path: &str) -> Result<TokenValue, TemplateError> {
    let color = value
        .as_object()
        .ok_or_else(|| invalid(path, "a colour must be an object"))?;
    if let Some(key) = color
        .keys()
        .find(|k| !matches!(k.as_str(), "colorSpace" | "components" | "alpha" | "hex"))
    {
        return Err(invalid(path, &format!("unknown key `{key}` in a colour")));
    }
    if color.get("colorSpace").and_then(Value::as_str) != Some("srgb") {
        return Err(invalid(path, "a colour must be in the `srgb` colour space"));
    }
    let alpha = match color.get("alpha") {
        None => 255,
        Some(alpha) => hundredths(alpha)
            .filter(|h| h.0 <= 100)
            .map(|h| {
                let byte = (u32::from(h.0) * 255 + 50) / 100;
                u8::try_from(byte).expect("an alpha from 0 to 1 is a byte")
            })
            .ok_or_else(|| invalid(path, ALPHA_RULE))?,
    };
    // Six digits, as DTCG asks: the alpha has its own key.
    let hex = color.get("hex").and_then(Value::as_str);
    let rgb = hex
        .filter(|hex| hex.len() == 7)
        .and_then(parse_hex_color)
        .and_then(Rgba8::opaque)
        .ok_or_else(|| invalid(path, r##"a colour needs a `hex` like "#262a3b""##))?;
    let expected =
        [rgb.r, rgb.g, rgb.b].map(|byte| (f64::from(byte) / 255.0 * 1000.0).round() / 1000.0);
    let components: Option<Vec<f64>> = color
        .get("components")
        .and_then(Value::as_array)
        .filter(|c| c.len() == 3)
        .and_then(|c| c.iter().map(Value::as_f64).collect());
    let matches = components.is_some_and(|c| {
        c.iter()
            .zip(expected)
            .all(|(got, want)| (got - want).abs() <= COMPONENT_TOLERANCE)
    });
    if !matches {
        let want: Vec<String> = expected.iter().map(f64::to_string).collect();
        return Err(invalid(
            path,
            &format!(
                "`hex` {} needs `components` [{}]",
                hex.unwrap_or_default(),
                want.join(", ")
            ),
        ));
    }
    Ok(TokenValue::Color(Rgba8 {
        a: alpha,
        ..rgb.into()
    }))
}

/// `{ "value": <whole number>, "unit": <unit> }` and nothing else.
fn read_unit_value(value: &Value, unit: &str) -> Option<u16> {
    let map = value.as_object()?;
    if map.len() != 2 || map.get("unit")?.as_str()? != unit {
        return None;
    }
    whole(map.get("value")?)
}

/// A non-empty list of strings; the domain checks each name.
fn read_font_family(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()
        .filter(|names| !names.is_empty())?
        .iter()
        .map(|n| n.as_str().map(str::to_string))
        .collect()
}

/// A whole JSON number that fits a `u16`; `64.0` is not whole here.
fn whole(value: &Value) -> Option<u16> {
    value.as_u64().and_then(|n| u16::try_from(n).ok())
}

/// A non-negative number with at most two decimals, as hundredths.
fn hundredths(value: &Value) -> Option<Hundredths> {
    let n = value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)?;
    let scaled = n * 100.0;
    let rounded = scaled.round();
    if (scaled - rounded).abs() > 1e-6 || rounded > f64::from(u16::MAX) {
        return None;
    }
    // In range and whole, so the cast is exact.
    Some(Hundredths(rounded as u16))
}

/// `themeable`, `fixed`, `min` and `max` from `$extensions["dev.plinth"]`.
/// A token without them is not themeable, not fixed, and takes any value of
/// its kind.
fn read_extensions(
    token: &Map<String, Value>,
    path: &str,
    kind: &str,
) -> Result<(bool, bool, TokenRule), TemplateError> {
    let Some(plinth) = token.get("$extensions").and_then(|e| e.get(EXTENSION_KEY)) else {
        return Ok((false, false, TokenRule::Any));
    };
    let plinth = plinth.as_object().ok_or_else(|| {
        invalid(
            path,
            &format!("`$extensions.{EXTENSION_KEY}` must be an object"),
        )
    })?;
    if let Some(key) = plinth.keys().find(|k| !PLINTH_KEYS.contains(&k.as_str())) {
        return Err(invalid(
            path,
            &format!("unknown key `{key}` in `$extensions.{EXTENSION_KEY}`"),
        ));
    }
    let themeable = match plinth.get("themeable") {
        Some(t) => t
            .as_bool()
            .ok_or_else(|| invalid(path, "`themeable` must be true or false"))?,
        None => false,
    };
    let rule = match (plinth.get("min"), plinth.get("max")) {
        (None, None) => TokenRule::Any,
        (Some(min), Some(max)) => TokenRule::Range {
            min: read_bound(min, "min", path, kind)?,
            max: read_bound(max, "max", path, kind)?,
        },
        _ => return Err(invalid(path, "`min` and `max` go together")),
    };
    let fixed = match plinth.get("fixed") {
        Some(f) => f
            .as_bool()
            .ok_or_else(|| invalid(path, "`fixed` must be true or false"))?,
        None => false,
    };
    Ok((themeable, fixed, rule))
}

/// A bound in the token's own unit: whole for px, ms and weights, hundredths
/// for a number. Colours and font families have no range.
fn read_bound(bound: &Value, name: &str, path: &str, kind: &str) -> Result<u16, TemplateError> {
    let read = match kind {
        "dimension" | "duration" | "fontWeight" => whole(bound),
        "number" => hundredths(bound).map(|h| h.0),
        _ => {
            return Err(invalid(
                path,
                "only a number-like token can have `min` and `max`",
            ))
        }
    };
    read.ok_or_else(|| {
        invalid(
            path,
            &format!("`{name}` must be a number in the token's unit"),
        )
    })
}

/// `[a-z][a-z0-9-]*`, the same rule as a segment of a `TokenPath`.
fn is_kebab(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

/// The dotted path of a group, or `(root)` for the top of the file.
fn display_path(path: &[String]) -> String {
    if path.is_empty() {
        "(root)".to_string()
    } else {
        path.join(".")
    }
}

fn invalid(path: &str, reason: &str) -> TemplateError {
    TemplateError::Theme(ThemeProblem::Tokens {
        theme: None,
        at: Some(path.to_string()),
        detail: reason.to_string(),
    })
}

/// What is wrong with a whole file.
fn invalid_file(reason: impl std::fmt::Display) -> TemplateError {
    TemplateError::Theme(ThemeProblem::Tokens {
        theme: None,
        at: None,
        detail: reason.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::theme_css::css_variable;
    use plinth_domain::theme::Tone;
    use plinth_domain::{
        button_failures, contrast, contrast_failures, must_be_opaque, needs_the_ground,
        theme_failures, ContrastFailure, Ground, Hundredths, Srgb8, ThemeOverrides, TokenKind,
        CONTRAST_PAIRS,
    };

    #[test]
    fn embedded_tokens_parse() {
        let catalog = embedded_catalog().unwrap();
        let spec = catalog.spec("color.button.background.rest").unwrap();
        assert_eq!(
            spec.default,
            TokenValue::Color(
                Srgb8 {
                    r: 38,
                    g: 42,
                    b: 59
                }
                .into()
            )
        );
        assert!(spec.themeable);
    }

    #[test]
    fn group_type_is_inherited() {
        let src = r##"{
          "color": {
            "$type": "color",
            "panel": {
              "background": {
                "$value": { "colorSpace": "srgb", "components": [0.067, 0.071, 0.102], "hex": "#11121a" }
              }
            }
          }
        }"##;
        let catalog = load_catalog(src).unwrap();
        let spec = catalog.spec("color.panel.background").unwrap();
        assert_eq!(spec.default.kind(), TokenKind::Color);
        assert!(!spec.themeable);
    }

    #[test]
    fn token_without_type_is_rejected() {
        let src = r##"{
          "color": {
            "panel": {
              "background": {
                "$value": { "colorSpace": "srgb", "components": [0.067, 0.071, 0.102], "hex": "#11121a" }
              }
            }
          }
        }"##;
        let err = load_catalog(src).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid design tokens at `color.panel.background`: has no $type"
        );
    }

    /// A tokens file whose only token is `group.token`, with the given body.
    fn one_token(body: &str) -> String {
        format!(r#"{{ "group": {{ "token": {body} }} }}"#)
    }

    fn rejection(src: &str) -> String {
        load_catalog(src).unwrap_err().to_string()
    }

    #[test]
    fn parses_every_supported_type() {
        let src = r##"{
          "color": { "$type": "color", "ink": {
            "$value": { "colorSpace": "srgb", "components": [0.902, 0.91, 0.941], "alpha": 1, "hex": "#e6e8f0" },
            "$description": "Label text.",
            "$deprecated": false
          } },
          "size": { "$type": "dimension", "min": { "$value": { "value": 64, "unit": "px" } } },
          "motion": { "$type": "duration", "page": { "$value": { "value": 200, "unit": "ms" } } },
          "font": {
            "weight": { "$type": "fontWeight", "$value": 600 },
            "line-height": { "$type": "number", "$value": 1.2 },
            "family": { "$type": "fontFamily", "$value": ["system-ui", "Segoe UI"] }
          }
        }"##;
        let catalog = load_catalog(src).unwrap();
        let default = |path: &str| catalog.spec(path).unwrap().default.clone();
        assert_eq!(
            default("color.ink"),
            TokenValue::Color(
                Srgb8 {
                    r: 230,
                    g: 232,
                    b: 240
                }
                .into()
            )
        );
        assert_eq!(default("size.min"), TokenValue::Px(64));
        assert_eq!(default("motion.page"), TokenValue::Ms(200));
        assert_eq!(default("font.weight"), TokenValue::FontWeight(600));
        assert_eq!(
            default("font.line-height"),
            TokenValue::Number(Hundredths(120))
        );
        assert_eq!(
            default("font.family"),
            TokenValue::FontFamily(vec!["system-ui".into(), "Segoe UI".into()])
        );
        assert_eq!(catalog.specs().len(), 6);
        for (kind, value, reason) in [
            ("fontWeight", "0", FONT_WEIGHT_RULE),
            ("fontWeight", "1001", FONT_WEIGHT_RULE),
            ("fontWeight", "600.5", FONT_WEIGHT_RULE),
            ("fontWeight", r#""bold""#, FONT_WEIGHT_RULE),
            ("number", "1.205", NUMBER_RULE),
            ("number", "-1", NUMBER_RULE),
            ("number", r#""1.2""#, NUMBER_RULE),
            ("fontFamily", r#""system-ui""#, FONT_FAMILY_RULE),
            ("fontFamily", "[]", FONT_FAMILY_RULE),
            ("fontFamily", r#"["Arial", 3]"#, FONT_FAMILY_RULE),
        ] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "{kind}", "$value": {value} }}"#
                ))),
                format!("invalid design tokens at `group.token`: {reason}"),
                "{kind} {value}"
            );
        }
    }

    #[test]
    fn reads_bounds_and_themeable_from_extensions() {
        let src = r##"{
          "size": { "$type": "dimension",
            "button": { "$value": { "value": 64, "unit": "px" },
              "$extensions": { "dev.plinth": { "themeable": true, "min": 44, "max": 96 }, "org.example": { "note": 1 } } },
            "touch": { "$value": { "value": 44, "unit": "px" } }
          },
          "font": {
            "line-height": { "$type": "number", "$value": 1.2,
              "$extensions": { "dev.plinth": { "themeable": true, "min": 1.0, "max": 1.6 } } },
            "weight": { "$type": "fontWeight", "$value": 600,
              "$extensions": { "dev.plinth": { "min": 300, "max": 900 } } }
          }
        }"##;
        let catalog = load_catalog(src).unwrap();
        let button = catalog.spec("size.button").unwrap();
        assert!(button.themeable);
        assert_eq!(button.rule, TokenRule::Range { min: 44, max: 96 });
        let touch = catalog.spec("size.touch").unwrap();
        assert!(!touch.themeable);
        assert_eq!(touch.rule, TokenRule::Any);
        let line_height = catalog.spec("font.line-height").unwrap();
        assert_eq!(line_height.rule, TokenRule::Range { min: 100, max: 160 });
        let weight = catalog.spec("font.weight").unwrap();
        assert!(!weight.themeable);
        assert_eq!(weight.rule, TokenRule::Range { min: 300, max: 900 });
        assert!(!button.fixed && !touch.fixed && !weight.fixed);
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "dimension", "$value": { "value": 30, "unit": "px" },
                     "$extensions": { "dev.plinth": { "min": 44, "max": 96 } } }"#
            )),
            "invalid design tokens at `group.token`: theme token `group.token`: 30px is outside the allowed range 44px to 96px"
        );
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "dimension", "$value": { "value": 64, "unit": "px" },
                     "$extensions": { "dev.plinth": { "themable": true } } }"#
            )),
            "invalid design tokens at `group.token`: unknown key `themable` in `$extensions.dev.plinth`"
        );
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "dimension", "$value": { "value": 64, "unit": "px" },
                     "$extensions": { "dev.plinth": { "min": 44 } } }"#
            )),
            "invalid design tokens at `group.token`: `min` and `max` go together"
        );
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "dimension", "$value": { "value": 64, "unit": "px" },
                     "$extensions": { "dev.plinth": { "themeable": "yes" } } }"#
            )),
            "invalid design tokens at `group.token`: `themeable` must be true or false"
        );
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "number", "$value": 1.2,
                     "$extensions": { "dev.plinth": { "min": 1, "max": 1.605 } } }"#
            )),
            "invalid design tokens at `group.token`: `max` must be a number in the token's unit"
        );
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" },
                     "$extensions": { "dev.plinth": { "min": 0, "max": 1 } } }"##
            )),
            "invalid design tokens at `group.token`: only a number-like token can have `min` and `max`"
        );
    }

    #[test]
    fn reads_fixed_from_extensions() {
        let catalog = load_catalog(&one_token(
            r#"{ "$type": "dimension", "$value": { "value": 44, "unit": "px" },
                 "$extensions": { "dev.plinth": { "themeable": false, "fixed": true } } }"#,
        ))
        .unwrap();
        let spec = catalog.spec("group.token").unwrap();
        assert!(spec.fixed && !spec.themeable);
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "dimension", "$value": { "value": 44, "unit": "px" },
                     "$extensions": { "dev.plinth": { "fixed": 1 } } }"#
            )),
            "invalid design tokens at `group.token`: `fixed` must be true or false"
        );
    }

    #[test]
    fn rejects_curly_alias_inside_a_value() {
        // A whole `$value` may be an alias; a part of one may not.
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": ["{a.r}", 0, 0], "hex": "#000000" } }"##
            )),
            "invalid design tokens at `group.token`: aliases like `{group.token}` are not supported; write the value itself"
        );
    }

    /// Two colours, `group.a` and `group.b`, plus whatever `more` adds to
    /// the group: a tokens file to try aliases on.
    fn aliases(a: &str, b: &str, more: &str) -> String {
        format!(
            r##"{{ "group": {{ "$type": "color",
                "a": {{ "$value": {a} }},
                "b": {{ "$value": {b} }}{more} }} }}"##
        )
    }

    const BLACK: &str = r##"{ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" }"##;

    #[test]
    fn an_alias_takes_the_value_of_its_token() {
        let catalog = load_catalog(&aliases(r#""{group.b}""#, BLACK, "")).unwrap();
        let a = catalog.spec("group.a").unwrap();
        assert_eq!(a.alias, Some(TokenPath::new("group.b").unwrap()));
        assert_eq!(
            a.default,
            TokenValue::Color(Srgb8 { r: 0, g: 0, b: 0 }.into())
        );
        assert_eq!(catalog.spec("group.b").unwrap().alias, None);
        assert_eq!(
            rejection(&aliases(r#""{group.nope}""#, BLACK, "")),
            "invalid design tokens at `group.a`: the alias `{group.nope}` names no token of this file"
        );
    }

    #[test]
    fn an_alias_chain_longer_than_one_is_rejected() {
        let chain = aliases(
            r#""{group.b}""#,
            r#""{group.c}""#,
            &format!(r#", "c": {{ "$value": {BLACK} }}"#),
        );
        assert_eq!(
            rejection(&chain),
            "invalid design tokens at `group.a`: `{group.b}` is an alias itself; an alias names a token with a value"
        );
    }

    #[test]
    fn an_alias_cycle_is_rejected() {
        assert_eq!(
            rejection(&aliases(r#""{group.b}""#, r#""{group.a}""#, "")),
            "invalid design tokens at `group.a`: the alias `{group.b}` leads back to it in a cycle"
        );
        assert_eq!(
            rejection(&aliases(r#""{group.a}""#, BLACK, "")),
            "invalid design tokens at `group.a`: the alias `{group.a}` leads back to it in a cycle"
        );
    }

    #[test]
    fn an_alias_to_another_type_is_rejected() {
        let other = aliases(
            r#""{size.min}""#,
            BLACK,
            r#" }, "size": { "$type": "dimension", "min": { "$value": { "value": 44, "unit": "px" } }"#,
        );
        assert_eq!(
            rejection(&other),
            "invalid design tokens at `group.a`: `{size.min}` is a `dimension`, not a `color`"
        );
    }

    #[test]
    fn rejects_json_pointer_ref() {
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "$ref": "#/color/button/background/$value" } }"##
            )),
            "invalid design tokens at `group.token`: `$ref` is not supported; write the value itself"
        );
        assert_eq!(
            rejection(r##"{ "group": { "$ref": "#/other" } }"##),
            "invalid design tokens at `group`: `$ref` is not supported; write the value itself"
        );
    }

    #[test]
    fn rejects_extends_and_root() {
        assert_eq!(
            rejection(
                r##"{ "group": { "$extends": "{base}", "token": { "$type": "fontWeight", "$value": 600 } } }"##
            ),
            "invalid design tokens at `group`: `$extends` is not supported; write the value itself"
        );
        assert_eq!(
            rejection(r##"{ "group": { "$root": { "$type": "fontWeight", "$value": 600 } } }"##),
            "invalid design tokens at `group`: `$root` is not supported; write the value itself"
        );
    }

    #[test]
    fn rejects_unknown_dollar_key() {
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "fontWeight", "$value": 600, "$themeable": true }"#
            )),
            "invalid design tokens at `group.token`: unknown key `$themeable`"
        );
        assert_eq!(
            rejection(
                r#"{ "group": { "$comment": "x", "token": { "$type": "fontWeight", "$value": 600 } } }"#
            ),
            "invalid design tokens at `group`: unknown key `$comment`"
        );
    }

    #[test]
    fn metadata_keys_take_their_dtcg_types() {
        for (key, bad, rule) in [
            ("$description", "1", "`$description` must be a string"),
            (
                "$deprecated",
                "1",
                "`$deprecated` must be true, false or a string",
            ),
            ("$extensions", r#""x""#, "`$extensions` must be an object"),
        ] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "fontWeight", "$value": 600, "{key}": {bad} }}"#
                ))),
                format!("invalid design tokens at `group.token`: {rule}")
            );
            assert_eq!(
                rejection(&format!(
                    r#"{{ "group": {{ "{key}": {bad}, "token": {{ "$type": "fontWeight", "$value": 600 }} }} }}"#
                )),
                format!("invalid design tokens at `group`: {rule}")
            );
        }
        // The forms DTCG allows load.
        load_catalog(&one_token(
            r#"{ "$type": "fontWeight", "$value": 600, "$description": "Bold.", "$deprecated": "Use another.", "$extensions": { "org.example": 1 } }"#,
        ))
        .unwrap();
    }

    #[test]
    fn a_root_schema_key_is_accepted() {
        let schema = r#""$schema": "https://www.designtokens.org/schemas/2025.10/format.json""#;
        let catalog = load_catalog(&format!(
            r#"{{ {schema}, "font": {{ "weight": {{ "$type": "fontWeight", "$value": 600 }} }} }}"#
        ))
        .unwrap();
        assert_eq!(
            catalog.spec("font.weight").unwrap().default,
            TokenValue::FontWeight(600)
        );
        // A theme's delta takes it too.
        load_catalog_with_themes(TOKENS_SRC, &[("plain", &format!("{{ {schema} }}"))]).unwrap();
        assert_eq!(
            rejection(r#"{ "$schema": 1 }"#),
            "invalid design tokens at `(root)`: `$schema` must be a string"
        );
        // Only at the root: inside a group it is still an unknown key.
        assert_eq!(
            rejection(&format!(r#"{{ "group": {{ {schema} }} }}"#)),
            "invalid design tokens at `group`: unknown key `$schema`"
        );
    }

    #[test]
    fn rejects_token_with_children() {
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "fontWeight", "$value": 600, "bold": { "$value": 700 } }"#
            )),
            "invalid design tokens at `group.token`: a token cannot have children, but it has `bold`"
        );
    }

    #[test]
    fn rejects_unknown_type() {
        for kind in ["shadow", "typography", "border", "colour"] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "{kind}", "$value": 1 }}"#
                ))),
                format!("invalid design tokens at `group.token`: unsupported $type `{kind}`")
            );
        }
    }

    #[test]
    fn rejects_name_outside_kebab() {
        for (src, path, name) in [
            (
                r#"{ "Group": { "token": { "$type": "fontWeight", "$value": 600 } } }"#,
                "Group",
                "Group",
            ),
            (
                r#"{ "group": { "big_token": { "$type": "fontWeight", "$value": 600 } } }"#,
                "group.big_token",
                "big_token",
            ),
            (
                r#"{ "group": { "2x": { "$type": "fontWeight", "$value": 600 } } }"#,
                "group.2x",
                "2x",
            ),
            (
                r#"{ "group": { "empty_group": {} } }"#,
                "group.empty_group",
                "empty_group",
            ),
        ] {
            assert_eq!(
                rejection(src),
                format!("invalid design tokens at `{path}`: `{name}` is not a lowercase kebab-case name like `button-min`")
            );
        }
    }

    #[test]
    fn rejects_non_srgb_colour() {
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "display-p3", "components": [0.149, 0.165, 0.231], "hex": "#262a3b" } }"##
            )),
            "invalid design tokens at `group.token`: a colour must be in the `srgb` colour space"
        );
    }

    #[test]
    fn reads_alpha_below_one() {
        let catalog = load_catalog(&one_token(
            r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.149, 0.165, 0.231], "alpha": 0.5, "hex": "#262a3b" } }"##,
        ))
        .unwrap();
        assert_eq!(
            catalog
                .spec("group.token")
                .map(|spec| spec.default.to_string()),
            Some("#262a3b80".to_string())
        );
    }

    #[test]
    fn rejects_alpha_out_of_range_or_with_more_than_two_decimals() {
        for alpha in ["1.2", "-0.1", "0.333"] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r##"{{ "$type": "color", "$value": {{ "colorSpace": "srgb", "components": [0.149, 0.165, 0.231], "alpha": {alpha}, "hex": "#262a3b" }} }}"##
                ))),
                "invalid design tokens at `group.token`: `alpha` must be a number from 0 to 1 with at most two decimals",
                "alpha {alpha}"
            );
        }
    }

    #[test]
    fn the_catalog_hex_must_have_six_digits() {
        // The alpha goes in `alpha`, never in `hex`, even an opaque one.
        for value in [
            r##"{ "colorSpace": "srgb", "components": [0.149, 0.165, 0.231], "alpha": 0.5, "hex": "#262a3b80" }"##,
            r##"{ "colorSpace": "srgb", "components": [0.149, 0.165, 0.231], "hex": "#262a3bff" }"##,
        ] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "color", "$value": {value} }}"#
                ))),
                r##"invalid design tokens at `group.token`: a colour needs a `hex` like "#262a3b""##,
                "{value}"
            );
        }
    }

    #[test]
    fn a_catalog_text_colour_with_alpha_is_rejected() {
        let delta = r##"{ "color": { "$type": "color", "text": { "default": { "$value": { "colorSpace": "srgb", "components": [0.902, 0.91, 0.941], "alpha": 0.5, "hex": "#e6e8f0" } } } } }"##;
        assert_eq!(
            load_catalog_with_themes(TOKENS_SRC, &[("default", "{}"), ("warm", delta)])
                .unwrap_err()
                .to_string(),
            r##"invalid design tokens in theme `warm`: theme token `color.text.default` is a text or icon colour and must be opaque, like "#e6e8f0""##
        );
    }

    #[test]
    fn colour_requires_hex() {
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000" } }"##
            )),
            r##"invalid design tokens at `group.token`: a colour needs a `hex` like "#262a3b""##
        );
        assert_eq!(
            rejection(&one_token(
                r#"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.149, 0.165, 0.231] } }"#
            )),
            r##"invalid design tokens at `group.token`: a colour needs a `hex` like "#262a3b""##
        );
    }

    #[test]
    fn colour_hex_must_match_components() {
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.149, 0.165, 0.232], "hex": "#262a3b" } }"##
            )),
            "invalid design tokens at `group.token`: `hex` #262a3b needs `components` [0.149, 0.165, 0.231]"
        );
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.149, 0.165], "hex": "#262a3b" } }"##
            )),
            "invalid design tokens at `group.token`: `hex` #262a3b needs `components` [0.149, 0.165, 0.231]"
        );
        assert_eq!(
            rejection(&one_token(
                r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.149, 0.165, 0.231], "hex": "#262a3b", "name": "x" } }"##
            )),
            "invalid design tokens at `group.token`: unknown key `name` in a colour"
        );
        // Within the tolerance of 0.0005 it still matches.
        assert!(load_catalog(&one_token(
            r##"{ "$type": "color", "$value": { "colorSpace": "srgb", "components": [0.1494, 0.165, 0.2306], "hex": "#262a3b" } }"##
        ))
        .is_ok());
    }

    #[test]
    fn rejects_rem_and_fractional_px() {
        for value in [
            r#"{ "value": 4, "unit": "rem" }"#,
            r#"{ "value": 64.5, "unit": "px" }"#,
            r#"{ "value": -1, "unit": "px" }"#,
            r#""64px""#,
        ] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "dimension", "$value": {value} }}"#
                ))),
                r#"invalid design tokens at `group.token`: a dimension must be whole pixels, like { "value": 64, "unit": "px" }"#,
                "{value}"
            );
        }
    }

    #[test]
    fn rejects_seconds_duration() {
        for value in [
            r#"{ "value": 0.2, "unit": "s" }"#,
            r#"{ "value": 1, "unit": "s" }"#,
            r#"{ "value": 200.5, "unit": "ms" }"#,
        ] {
            assert_eq!(
                rejection(&one_token(&format!(
                    r#"{{ "$type": "duration", "$value": {value} }}"#
                ))),
                r#"invalid design tokens at `group.token`: a duration must be whole milliseconds, like { "value": 200, "unit": "ms" }"#,
                "{value}"
            );
        }
    }

    // --- The embedded catalog: its tokens, safety floors and contrast ---

    /// The six tokens no template may change: `Quit` stays recognisable, a
    /// target never shrinks below a finger, the sidebar's indicator strip
    /// keeps its height, and the font is the system one.
    const FIXED_TOKENS: [&str; 6] = [
        "color.quit.background",
        "color.quit.pressed",
        "color.quit.text",
        "size.touch-target.min",
        "size.sidebar-indicator.height",
        "font.label.family",
    ];

    fn catalog() -> ThemeCatalog {
        embedded_catalog().expect("design/tokens.json loads")
    }

    fn spec<'a>(catalog: &'a ThemeCatalog, path: &str) -> &'a TokenSpec {
        catalog
            .spec(path)
            .unwrap_or_else(|| panic!("`{path}` is not in design/tokens.json"))
    }

    fn px(catalog: &ThemeCatalog, path: &str) -> u16 {
        match spec(catalog, path).default {
            TokenValue::Px(n) => n,
            ref other => panic!("`{path}` is not a dimension: {other:?}"),
        }
    }

    fn range(catalog: &ThemeCatalog, path: &str) -> (u16, u16) {
        match spec(catalog, path).rule {
            TokenRule::Range { min, max } => (min, max),
            TokenRule::Any => panic!("`{path}` has no range"),
        }
    }

    /// A catalog entry as the test writes it: path, default as CSS, whether a
    /// template may change it, and its range in the token's own unit.
    type Entry = (String, String, bool, Option<(u16, u16)>);

    /// The colours of each tone in the `default` theme: its background at
    /// rest and pressed, its text, its border and its icon, the colour of
    /// its text.
    const DEFAULT_TONES: [(&str, [&str; 5]); 12] = [
        (
            "accent",
            ["#493c1d", "#635127", "#f7f1e3", "#e2af36", "#f7f1e3"],
        ),
        (
            "danger",
            ["#491d20", "#63272c", "#f7e3e5", "#e23645", "#f7e3e5"],
        ),
        (
            "warning",
            ["#49331d", "#634527", "#f7ede3", "#e28c36", "#f7ede3"],
        ),
        (
            "success",
            ["#1d492c", "#27633b", "#e3f7ea", "#36e270", "#e3f7ea"],
        ),
        (
            "info",
            ["#1d3349", "#274563", "#e3edf7", "#368ce2", "#e3edf7"],
        ),
        (
            "muted",
            ["#2d2f39", "#3d3f4d", "#eaebf0", "#70758f", "#eaebf0"],
        ),
        (
            "group-1",
            ["#2f1d49", "#402763", "#ece3f7", "#985ee8", "#ece3f7"],
        ),
        (
            "group-2",
            ["#1d4649", "#275e63", "#e3f5f7", "#36d4e2", "#e3f5f7"],
        ),
        (
            "group-3",
            ["#491d3a", "#63274f", "#f7e3f0", "#e236a9", "#f7e3f0"],
        ),
        (
            "group-4",
            ["#37491d", "#4a6327", "#eff7e3", "#9be236", "#eff7e3"],
        ),
        (
            "group-5",
            ["#49281d", "#633627", "#f7e8e3", "#e26136", "#f7e8e3"],
        ),
        (
            "group-6",
            ["#1d493e", "#276354", "#e3f7f2", "#36e2b7", "#e3f7f2"],
        ),
    ];

    /// The five tokens of a tone, in the order of `DEFAULT_TONES`.
    const TONE_PARTS: [&str; 5] = [
        "background.rest",
        "background.pressed",
        "text",
        "border",
        "icon",
    ];

    /// The categories of the grammar, `{category}.[{subject}].[{variant}]
    /// .{property}.[{variant}].[{state}]`.
    const CATEGORIES: [&str; 4] = ["color", "size", "font", "motion"];

    /// The states a property can have, always its last segment.
    const STATES: [&str; 3] = ["rest", "pressed", "toggled"];

    #[test]
    fn every_token_follows_the_grammar() {
        let catalog = catalog();
        let paths: Vec<&str> = catalog.specs().iter().map(|s| s.path.as_str()).collect();
        for path in &paths {
            let segments: Vec<&str> = path.split('.').collect();
            assert!(
                CATEGORIES.contains(&segments[0]),
                "`{path}` must start with one of {CATEGORIES:?}"
            );
            for (i, segment) in segments.iter().enumerate() {
                let last = i == segments.len() - 1;
                assert!(
                    last || !STATES.contains(segment),
                    "`{path}`: the state `{segment}` must be the last segment"
                );
                assert!(
                    !STATES
                        .iter()
                        .any(|state| segment.starts_with(&format!("{state}-"))),
                    "`{path}`: `{segment}` joins a state to a property; the state goes last"
                );
            }
            // A property with states has its `.rest`.
            if let Some((property, state)) = path.rsplit_once('.') {
                // Quit's resting background is `color.quit.background`, a token already, which
                // leaves no place under it for a state.
                if STATES.contains(&state) && *path != "color.quit.pressed" {
                    let rest = format!("{property}.rest");
                    assert!(
                        paths.contains(&rest.as_str()),
                        "`{path}` has a state, so `{rest}` must exist"
                    );
                }
            }
        }
    }

    /// Each component token of `default` and the role it is an alias of.
    const COMPONENT_ALIASES: [(&str, &str); 11] = [
        ("color.panel.background", "color.surface.base"),
        ("color.sidebar.background", "color.surface.raised"),
        ("color.button.background.toggled", "color.surface.accent"),
        ("color.button.text.rest", "color.text.default"),
        ("color.button.icon.rest", "color.text.default"),
        ("color.button.text.toggled", "color.text.on-accent"),
        ("color.button.icon.toggled", "color.text.on-accent"),
        (
            "color.button.secondary.text.toggled",
            "color.text.on-accent",
        ),
        ("color.button.border", "color.border.default"),
        ("size.page.padding", "size.panel.padding"),
        ("size.sidebar.padding", "size.panel.padding"),
    ];

    #[test]
    fn component_tokens_alias_their_role() {
        let catalog = catalog();
        // Every role has its component tokens, each role once in this list.
        let mut roles: Vec<&str> = COMPONENT_ALIASES.iter().map(|(_, role)| *role).collect();
        roles.dedup();
        assert_eq!(roles, plinth_domain::ROLE_TOKENS.to_vec());
        for (token, role) in COMPONENT_ALIASES {
            let spec = spec(&catalog, token);
            assert_eq!(
                spec.alias.as_ref().map(TokenPath::as_str),
                Some(role),
                "`{token}` must be an alias of `{role}`"
            );
            let role = self::spec(&catalog, role);
            assert!(role.themeable && role.alias.is_none(), "`{}`", role.path);
            assert_eq!(
                spec.default, role.default,
                "`{token}` takes its role's value"
            );
        }
        let aliased: Vec<&str> = catalog
            .specs()
            .iter()
            .filter(|s| s.alias.is_some())
            .map(|s| s.path.as_str())
            .collect();
        assert_eq!(aliased.len(), COMPONENT_ALIASES.len(), "{aliased:?}");
    }

    /// The value of `token` in the CSS the theme gives the UI.
    fn emitted(theme: &plinth_domain::Theme, token: &str) -> Option<String> {
        let name = css_variable(&TokenPath::new(token).unwrap());
        plinth_application::theme_css::theme_vars(theme)
            .into_iter()
            .find(|var| var.name == name)
            .map(|var| var.value)
    }

    fn white() -> TokenValue {
        TokenValue::Color(
            Srgb8 {
                r: 255,
                g: 255,
                b: 255,
            }
            .into(),
        )
    }

    #[test]
    fn a_template_override_of_a_role_reaches_its_aliases() {
        let theme = catalog()
            .resolve(vec![("color.text.default".into(), white())])
            .unwrap();
        assert_eq!(
            emitted(&theme, "color.button.text.rest").as_deref(),
            Some("#ffffff")
        );
        assert_eq!(
            css_variable(&TokenPath::new("color.button.text.rest").unwrap()),
            "--plinth-color-button-text-rest"
        );
        // A role of size moves both margins, the page's and the sidebar's.
        let theme = catalog()
            .resolve(vec![("size.panel.padding".into(), TokenValue::Px(16))])
            .unwrap();
        for alias in ["size.page.padding", "size.sidebar.padding"] {
            assert_eq!(emitted(&theme, alias).as_deref(), Some("16px"), "`{alias}`");
        }
    }

    #[test]
    fn a_template_override_of_an_aliased_token_wins() {
        let eee = TokenValue::Color(
            Srgb8 {
                r: 0xee,
                g: 0xee,
                b: 0xee,
            }
            .into(),
        );
        let theme = catalog()
            .resolve(vec![("color.button.text.rest".into(), eee)])
            .unwrap();
        assert_eq!(
            emitted(&theme, "color.button.text.rest").as_deref(),
            Some("#eeeeee")
        );
        assert_eq!(
            emitted(&theme, "color.text.default").as_deref(),
            Some("#e6e8f0"),
            "the role keeps its value"
        );
    }

    #[test]
    fn a_theme_delta_may_alias_a_token() {
        let delta = r#"{ "color": { "$type": "color", "button": { "border": { "$value": "{color.surface.accent}" } } } }"#;
        let themed =
            load_catalog_with_themes(TOKENS_SRC, &[("default", "{}"), ("warm", delta)]).unwrap();
        let warm = themed
            .resolve_with(&ThemeName::new("warm").unwrap(), vec![])
            .unwrap();
        assert_eq!(
            warm.get("color.button.border").map(ToString::to_string),
            Some("#e0b05c".to_string())
        );
        let unknown = delta.replace("color.surface.accent", "color.surface.nope");
        assert_eq!(
            load_catalog_with_themes(TOKENS_SRC, &[("warm", &unknown)])
                .unwrap_err()
                .to_string(),
            "invalid design tokens in theme `warm`: theme token `color.button.border` cannot be an alias of `color.surface.nope`: it is not a token of the catalog"
        );
    }

    /// The 26 tokens from before the grammar: the name each had, the name
    /// it has, and its value in `default` then. Written out, not read from
    /// the catalog, so a value that moves is caught.
    const RENAMED: [(&str, &str, &str); 26] = [
        (
            "color.panel.background",
            "color.panel.background",
            "#11121a",
        ),
        (
            "color.sidebar.background",
            "color.sidebar.background",
            "#191b26",
        ),
        (
            "color.button.background",
            "color.button.background.rest",
            "#262a3b",
        ),
        (
            "color.button.pressed-background",
            "color.button.background.pressed",
            "#343a55",
        ),
        (
            "color.button.toggled-background",
            "color.button.background.toggled",
            "#e0b05c",
        ),
        ("color.button.text", "color.button.text.rest", "#e6e8f0"),
        (
            "color.button.toggled-text",
            "color.button.text.toggled",
            "#15161e",
        ),
        ("color.button.border", "color.button.border", "#626a90"),
        ("color.quit.background", "color.quit.background", "#b23a48"),
        ("color.quit.text", "color.quit.text", "#ffffff"),
        ("size.sidebar.width", "size.sidebar.width", "128px"),
        (
            "size.sidebar.indicator",
            "size.sidebar-indicator.height",
            "24px",
        ),
        ("size.button.min", "size.button.min", "64px"),
        (
            "size.button.border-width",
            "size.button.border-width",
            "1px",
        ),
        ("size.touch.min", "size.touch-target.min", "44px"),
        ("radius.button", "size.button.radius", "10px"),
        ("space.page.padding", "size.page.padding", "8px"),
        ("space.page.gap", "size.page.gap", "8px"),
        ("space.sidebar.padding", "size.sidebar.padding", "8px"),
        ("space.sidebar.gap", "size.sidebar.gap", "8px"),
        ("font.size.label", "font.label.size", "16px"),
        ("font.weight.label", "font.label.weight", "600"),
        ("font.line-height.label", "font.label.line-height", "1.2"),
        (
            "font.family.label",
            "font.label.family",
            "system-ui, Segoe UI, Roboto, sans-serif",
        ),
        (
            "motion.page-transition",
            "motion.page-transition.duration",
            "200ms",
        ),
        (
            "motion.press-feedback",
            "motion.press-feedback.duration",
            "80ms",
        ),
    ];

    #[test]
    fn default_values_did_not_change() {
        let catalog = catalog();
        let default = catalog
            .resolve_with(&ThemeName::default_name(), vec![])
            .unwrap();
        for (old, new, value) in RENAMED {
            assert_eq!(
                default.get(new).map(ToString::to_string).as_deref(),
                Some(value),
                "`{old}`, now `{new}`, must keep {value}"
            );
            if old != new {
                assert!(catalog.spec(old).is_none(), "`{old}` must be gone");
            }
        }
    }

    #[test]
    fn embedded_catalog_has_the_expected_tokens() {
        let expected: [(&str, &str, bool, _); 47] = [
            ("color.surface.base", "#11121a", true, None),
            ("color.surface.raised", "#191b26", true, None),
            ("color.surface.accent", "#e0b05c", true, None),
            ("color.text.default", "#e6e8f0", true, None),
            ("color.text.on-accent", "#15161e", true, None),
            ("color.border.default", "#626a90", true, None),
            ("color.panel.background", "#11121a", true, None),
            ("color.sidebar.background", "#191b26", true, None),
            ("color.button.background.rest", "#262a3b", true, None),
            ("color.button.border", "#626a90", true, None),
            ("color.button.text.rest", "#e6e8f0", true, None),
            ("color.button.background.pressed", "#343a55", true, None),
            ("color.button.background.toggled", "#e0b05c", true, None),
            ("color.button.text.toggled", "#15161e", true, None),
            ("color.button.icon.rest", "#e6e8f0", true, None),
            ("color.button.icon.toggled", "#15161e", true, None),
            ("color.button.secondary.text.rest", "#a9b0c3", true, None),
            ("color.button.secondary.text.toggled", "#15161e", true, None),
            ("color.button.halo.rest", "#00000000", true, None),
            ("color.button.halo.toggled", "#00000000", true, None),
            ("color.button.shadow", "#00000000", true, None),
            ("color.button.chip.background.rest", "#00000000", true, None),
            (
                "color.button.chip.background.toggled",
                "#00000000",
                true,
                None,
            ),
            ("color.label.shadow", "#00000000", true, None),
            ("color.quit.background", "#b23a48", false, None),
            ("color.quit.pressed", "#c64a58", false, None),
            ("color.quit.text", "#ffffff", false, None),
            ("size.panel.padding", "8px", true, Some((0, 24))),
            ("size.sidebar.width", "128px", true, Some((96, 240))),
            ("size.sidebar-indicator.height", "24px", false, None),
            ("size.button.min", "64px", true, Some((44, 96))),
            ("size.button.border-width", "1px", true, Some((0, 4))),
            ("size.touch-target.min", "44px", false, None),
            ("size.button.radius", "10px", true, Some((0, 48))),
            ("size.button.halo", "12px", true, Some((0, 24))),
            ("size.button.backdrop-blur", "0px", true, Some((0, 24))),
            ("size.page.padding", "8px", true, Some((0, 24))),
            ("size.page.gap", "8px", true, Some((4, 16))),
            ("size.sidebar.padding", "8px", true, Some((0, 24))),
            ("size.sidebar.gap", "8px", true, Some((4, 16))),
            ("font.label.size", "16px", true, Some((12, 48))),
            ("font.label.weight", "600", true, Some((300, 900))),
            ("font.label.line-height", "1.2", true, Some((100, 160))),
            ("font.sublabel.size", "12px", true, Some((8, 24))),
            (
                "font.label.family",
                "system-ui, Segoe UI, Roboto, sans-serif",
                false,
                None,
            ),
            (
                "motion.page-transition.duration",
                "200ms",
                true,
                Some((0, 400)),
            ),
            (
                "motion.press-feedback.duration",
                "80ms",
                true,
                Some((0, 200)),
            ),
        ];
        let catalog = catalog();
        let mut actual: Vec<Entry> = catalog
            .specs()
            .iter()
            .map(|s| {
                let range = match s.rule {
                    TokenRule::Range { min, max } => Some((min, max)),
                    TokenRule::Any => None,
                };
                (
                    s.path.to_string(),
                    s.default.to_string(),
                    s.themeable,
                    range,
                )
            })
            .collect();
        let mut expected: Vec<Entry> = expected
            .iter()
            .map(|(p, v, t, r)| (p.to_string(), v.to_string(), *t, *r))
            .collect();
        // Every tone, which only a theme changes.
        for (tone, colours) in DEFAULT_TONES {
            for (part, colour) in TONE_PARTS.iter().zip(colours) {
                expected.push((
                    format!("color.tone.{tone}.{part}"),
                    colour.to_string(),
                    false,
                    None,
                ));
            }
            // And its halo and its chip, transparent in `default`.
            for part in ["halo", "chip.background"] {
                expected.push((
                    format!("color.tone.{tone}.{part}"),
                    "#00000000".to_string(),
                    false,
                    None,
                ));
            }
        }
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected);
        // The halo's range holds at its edge: 24px is the largest it takes.
        let halo = |px: u16| {
            catalog.resolve_with(
                &ThemeName::default_name(),
                vec![("size.button.halo".to_string(), TokenValue::Px(px))],
            )
        };
        assert!(halo(24).is_ok());
        assert_eq!(
            halo(25).unwrap_err().to_string(),
            "theme token `size.button.halo`: 25px is outside the allowed range 0px to 24px"
        );
        // So does the backdrop blur's, 0px by default: 24px is the largest.
        let blur = |px: u16| {
            catalog.resolve_with(
                &ThemeName::default_name(),
                vec![("size.button.backdrop-blur".to_string(), TokenValue::Px(px))],
            )
        };
        assert!(blur(24).is_ok());
        assert_eq!(
            blur(25).unwrap_err().to_string(),
            "theme token `size.button.backdrop-blur`: 25px is outside the allowed range 0px to 24px"
        );
        // And the sublabel's size, 12px by default: from 8px to 24px.
        let sublabel = |px: u16| {
            catalog.resolve_with(
                &ThemeName::default_name(),
                vec![("font.sublabel.size".to_string(), TokenValue::Px(px))],
            )
        };
        assert!(sublabel(8).is_ok());
        assert!(sublabel(24).is_ok());
        assert_eq!(
            sublabel(25).unwrap_err().to_string(),
            "theme token `font.sublabel.size`: 25px is outside the allowed range 8px to 24px"
        );
        assert_eq!(
            sublabel(7).unwrap_err().to_string(),
            "theme token `font.sublabel.size`: 7px is outside the allowed range 8px to 24px"
        );
    }

    #[test]
    fn fixed_tokens_are_not_themeable() {
        let catalog = catalog();
        for path in FIXED_TOKENS {
            let spec = spec(&catalog, path);
            assert!(spec.fixed && !spec.themeable, "`{path}` must be fixed");
        }
        for s in catalog.specs() {
            if FIXED_TOKENS.contains(&s.path.as_str()) {
                continue;
            }
            assert!(!s.fixed, "`{}` should not be fixed", s.path);
            // A tone's colours only a theme changes; the rest a template too.
            let tone = s.path.as_str().starts_with("color.tone.");
            assert_eq!(
                s.themeable, !tone,
                "`{}` should be themeable unless it is a tone's",
                s.path
            );
        }
    }

    #[test]
    fn theme_tone_style_maps_the_seven_tone_tokens() {
        let theme = catalog()
            .resolve_with(&ThemeName::default_name(), vec![])
            .unwrap();
        let style = theme.tone_style(plinth_domain::theme::Tone::Danger);
        let got: Vec<(String, String)> = style
            .iter()
            .map(|(path, value)| (path.to_string(), value.to_string()))
            .collect();
        let pair = |path: &str, value: &str| (path.to_string(), value.to_string());
        assert_eq!(
            got,
            vec![
                pair("color.button.background.rest", "#491d20"),
                pair("color.button.text.rest", "#f7e3e5"),
                // The sublabel follows the tone's text.
                pair("color.button.secondary.text.rest", "#f7e3e5"),
                pair("color.button.border", "#e23645"),
                pair("color.button.background.pressed", "#63272c"),
                pair("color.button.icon.rest", "#f7e3e5"),
                pair("color.button.halo.rest", "#00000000"),
                pair("color.button.chip.background.rest", "#00000000"),
            ]
        );
    }

    /// A delta that sets `color.panel.background` to `#000000`, or, with a
    /// fixed token's group, `color.quit.background`.
    fn black_delta(group: &str, token: &str) -> String {
        format!(
            r##"{{ "color": {{ "$type": "color", "{group}": {{ "{token}": {{ "$value": {{ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" }} }} }} }} }}"##
        )
    }

    #[test]
    fn a_theme_delta_cannot_touch_a_fixed_token() {
        let err =
            load_catalog_with_themes(TOKENS_SRC, &[("x", &black_delta("quit", "background"))])
                .unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid design tokens in theme `x`: theme token `color.quit.background` is fixed and cannot be changed by a template"
        );
    }

    #[test]
    fn a_theme_delta_layers_over_the_defaults() {
        let themed = load_catalog_with_themes(
            TOKENS_SRC,
            &[
                ("default", "{}"),
                ("dark", &black_delta("panel", "background")),
            ],
        )
        .unwrap();
        let names: Vec<&str> = themed.theme_names().iter().map(|n| n.as_str()).collect();
        assert_eq!(names, ["default", "dark"]);
        let dark = themed
            .resolve_with(&ThemeName::new("dark").unwrap(), vec![])
            .unwrap();
        assert_eq!(
            dark.get("color.panel.background").map(ToString::to_string),
            Some("#000000".to_string())
        );
        assert_eq!(themed.resolve(vec![]).unwrap(), themed.defaults());
        // The embedded catalog has its themes, `default` the first.
        let embedded = catalog();
        let names: Vec<&str> = embedded.theme_names().iter().map(|n| n.as_str()).collect();
        assert_eq!(
            names,
            ["default", "neon", "mosaico", "continuo", "arte", "cristal"]
        );
    }

    #[test]
    fn a_theme_delta_is_read_like_the_tokens_without_extensions() {
        let with_extensions = r##"{ "color": { "$type": "color", "panel": { "background": {
            "$value": { "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" },
            "$extensions": { "dev.plinth": { "themeable": false } } } } } }"##;
        assert_eq!(
            load_catalog_with_themes(TOKENS_SRC, &[("dark", with_extensions)])
                .unwrap_err()
                .to_string(),
            "invalid design tokens in theme `dark` at `color.panel.background`: a theme cannot have `$extensions`; what a token admits comes from tokens.json"
        );
        let unknown = black_delta("panel", "nope");
        assert_eq!(
            load_catalog_with_themes(TOKENS_SRC, &[("dark", &unknown)])
                .unwrap_err()
                .to_string(),
            "invalid design tokens in theme `dark`: unknown theme token `color.panel.nope`"
        );
        assert_eq!(
            load_catalog_with_themes(TOKENS_SRC, &[("Dark", "{}")])
                .unwrap_err()
                .to_string(),
            "invalid design tokens in theme `Dark`: unknown theme `Dark`; the themes are: "
        );
    }

    /// The pairs of tokens that would share one CSS custom property.
    fn css_name_collisions(paths: &[TokenPath]) -> Vec<(String, String)> {
        let mut seen: std::collections::BTreeMap<String, &TokenPath> = Default::default();
        let mut collisions = Vec::new();
        for path in paths {
            if let Some(other) = seen.insert(css_variable(path), path) {
                collisions.push((other.to_string(), path.to_string()));
            }
        }
        collisions
    }

    #[test]
    fn css_variable_names_are_unique() {
        let paths: Vec<TokenPath> = catalog().specs().iter().map(|s| s.path.clone()).collect();
        assert_eq!(paths.len(), 131);
        assert_eq!(css_name_collisions(&paths), vec![]);
        // `a.b-c` and `a.b.c` are two tokens but one `--plinth-a-b-c`.
        let clash = [
            TokenPath::new("a.b-c").unwrap(),
            TokenPath::new("a.b.c").unwrap(),
        ];
        assert_eq!(
            css_name_collisions(&clash),
            vec![("a.b-c".to_string(), "a.b.c".to_string())]
        );
    }

    #[test]
    fn button_min_never_goes_below_the_touch_floor() {
        let catalog = catalog();
        let touch = px(&catalog, "size.touch-target.min");
        assert_eq!(touch, 44, "WCAG 2.5.5 target size");
        let (min, _) = range(&catalog, "size.button.min");
        assert!(min >= touch, "size.button.min can go down to {min}px");
    }

    #[test]
    fn sidebar_width_always_leaves_a_touch_target() {
        let catalog = catalog();
        let (narrowest, _) = range(&catalog, "size.sidebar.width");
        let (_, widest_padding) = range(&catalog, "size.sidebar.padding");
        let touch = px(&catalog, "size.touch-target.min");
        // 96 - 2 * 16 = 64 >= 44
        assert!(
            narrowest.saturating_sub(2 * widest_padding) >= touch,
            "a {narrowest}px sidebar with {widest_padding}px padding leaves less than {touch}px"
        );
    }

    #[test]
    fn gaps_never_merge_targets() {
        // Two targets closer than this read as one under a finger.
        const MIN_GAP_PX: u16 = 4;
        let catalog = catalog();
        for path in ["size.page.gap", "size.sidebar.gap"] {
            let (min, _) = range(&catalog, path);
            assert!(min >= MIN_GAP_PX, "`{path}` can go down to {min}px");
        }
    }

    #[test]
    fn every_themeable_scalar_token_has_a_range() {
        for s in catalog().specs() {
            let scalar = !matches!(s.default.kind(), TokenKind::Color | TokenKind::FontFamily);
            if s.themeable && scalar {
                assert!(
                    matches!(s.rule, TokenRule::Range { .. }),
                    "`{}` can be themed to any value",
                    s.path
                );
            }
        }
    }

    /// Every pair of `CONTRAST_PAIRS`, and of an icon on its chip, a theme
    /// of `catalog` falls short of, with no tone and with each tone of
    /// `Tone::ALL`, as `theme `t`, tone `x`: `fg` on `bg` is r:1, below m:1`.
    fn catalog_contrast_failures(catalog: &ThemeCatalog) -> Vec<String> {
        let mut failures = Vec::new();
        for name in catalog.theme_names() {
            let theme = catalog
                .resolve_with(name, vec![])
                .unwrap_or_else(|e| panic!("theme `{name}` resolves: {e}"));
            let tones = std::iter::once(None).chain(Tone::ALL.map(Some));
            for tone in tones {
                for f in theme_failures(&theme, tone) {
                    failures.push(format!(
                        "theme `{name}`, tone `{}`: `{}` on `{}` is {:.2}:1, below {}:1",
                        tone.map_or("none", Tone::as_str),
                        f.foreground,
                        f.background,
                        f.ratio,
                        f.required
                    ));
                }
            }
        }
        failures
    }

    #[test]
    fn every_contrast_pair_names_two_colours_of_the_catalog() {
        let catalog = catalog();
        for (_, foreground, background) in CONTRAST_PAIRS {
            for path in [foreground, background] {
                assert_eq!(
                    spec(&catalog, path).default.kind(),
                    TokenKind::Color,
                    "`{path}` of a contrast pair must be a colour"
                );
            }
        }
    }

    #[test]
    fn every_theme_tone_and_state_meets_its_pair() {
        let failures = catalog_contrast_failures(&catalog());
        assert!(failures.is_empty(), "{failures:#?}");

        // A theme whose tone `danger` writes its text in its background's
        // colour falls short, and the failure says where.
        let broken = r##"{ "color": { "$type": "color", "tone": { "danger": { "text": { "$value": { "colorSpace": "srgb", "components": [0.286, 0.114, 0.125], "hex": "#491d20" } } } } } }"##;
        let catalog =
            load_catalog_with_themes(TOKENS_SRC, &[("default", "{}"), ("broken", broken)]).unwrap();
        let failures = catalog_contrast_failures(&catalog);
        assert_eq!(
            failures,
            [
                "theme `broken`, tone `danger`: `color.button.text.rest` on `color.button.background.rest` is 1.00:1, below 4.5:1",
                "theme `broken`, tone `danger`: `color.button.text.rest` on `color.button.background.pressed` is 1.25:1, below 4.5:1",
                // The sublabel follows the tone's text, so it falls short too.
                "theme `broken`, tone `danger`: `color.button.secondary.text.rest` on `color.button.background.rest` is 1.00:1, below 4.5:1",
                "theme `broken`, tone `danger`: `color.button.secondary.text.rest` on `color.button.background.pressed` is 1.25:1, below 4.5:1",
            ]
        );
    }

    /// With no look of its own, in the sidebar and on a page, in every theme there is.
    #[test]
    fn plain_quit_never_falls_short() {
        let catalog = catalog();
        for name in catalog.theme_names() {
            let theme = catalog.resolve_with(name, vec![]).unwrap();
            let own = theme.button_style(true, None, &ThemeOverrides::default());
            for ground in [Ground::Page, Ground::Sidebar, Ground::Image] {
                let failures = button_failures(&theme, None, &own, ground);
                assert_eq!(failures, [], "theme `{name}`, {ground:?}");
            }
            assert!(!needs_the_ground(&theme, &own), "theme `{name}`");
        }
    }

    /// A template with one button on its page, written with `body`.
    fn one_button(body: &str) -> String {
        format!(
            r#"
schema_version: "1"
metadata:
  game: "Test"
  version: "1.0"
  author: "dev"
pages:
  - id: main
    components:
      - id: dim
        position: {{ row: 0, col: 0 }}
        keys: "m"
        {body}
sidebar:
  default_side: right
  components:
    - id: lock
      position: {{ row: 0, col: 0 }}
      action: "app.toggle_lock"
"#
        )
    }

    fn load(yaml: &str) -> Result<plinth_domain::Template, TemplateError> {
        crate::template_fs::FsTemplateSource::new(plinth_domain::ActionCatalog::from_actions([]))
            .unwrap()
            .load_str(yaml)
    }

    #[test]
    fn the_label_shadow_is_transparent_by_default() {
        assert_eq!(
            emitted(&catalog().defaults(), "color.label.shadow").as_deref(),
            Some("#00000000")
        );
    }

    #[test]
    fn radius_and_label_size_reach_48px() {
        for (token, min) in [("size.button.radius", 0), ("font.label.size", 12)] {
            let with = |px: u16| {
                let yaml = one_button("");
                load(&format!("{yaml}theme:\n  {token}: \"{px}px\"\n"))
            };
            let template = with(48).unwrap_or_else(|e| panic!("`{token}` at 48px: {}", e));
            assert_eq!(template.theme().px(token), Some(48), "{token}");
            assert_eq!(
                with(49).unwrap_err().to_string(),
                format!(
                    "invalid theme: theme token `{token}`: 49px is outside the allowed range {min}px to 48px"
                )
            );
        }
    }

    const DIM_TEXT: &str = r##"style: { color.button.text.rest: "#333333" }"##;

    #[test]
    fn a_template_with_low_contrast_reports_its_pairs() {
        let template = load(&one_button(DIM_TEXT)).unwrap();
        let failures = contrast_failures(&template);
        // The text at rest and pressed, and the icon and the sublabel,
        // which follow the text of the `style`, in the same two states.
        let [rest, pressed, icon_rest, icon_pressed, secondary_rest, secondary_pressed] =
            failures.as_slice()
        else {
            panic!("six pairs fall short: {failures:#?}");
        };
        let dim = Srgb8 {
            r: 0x33,
            g: 0x33,
            b: 0x33,
        };
        const TEXT: &str = "color.button.text.rest";
        const ICON: &str = "color.button.icon.rest";
        const SECONDARY: &str = "color.button.secondary.text.rest";
        const REST: (&str, (u8, u8, u8)) = ("color.button.background.rest", (0x26, 0x2a, 0x3b));
        const PRESSED: (&str, (u8, u8, u8)) =
            ("color.button.background.pressed", (0x34, 0x3a, 0x55));
        for (failure, foreground, (background, colour), required) in [
            (rest, TEXT, REST, 4.5),
            (pressed, TEXT, PRESSED, 4.5),
            (icon_rest, ICON, REST, 3.0),
            (icon_pressed, ICON, PRESSED, 3.0),
            (secondary_rest, SECONDARY, REST, 4.5),
            (secondary_pressed, SECONDARY, PRESSED, 4.5),
        ] {
            let (r, g, b) = colour;
            assert_eq!(
                failure,
                &ContrastFailure {
                    component: Some(plinth_domain::ComponentId::new("dim")),
                    tone: None,
                    foreground: TokenPath::new(foreground).unwrap(),
                    background: TokenPath::new(background).unwrap(),
                    ratio: contrast(dim, Srgb8 { r, g, b }),
                    required,
                }
            );
        }
        assert_eq!(format!("{:.2}", rest.ratio), "1.13");
    }

    #[test]
    fn a_template_with_low_contrast_still_loads() {
        let loaded = load(&one_button(DIM_TEXT));
        let template = loaded.unwrap_or_else(|e| panic!("it loads: {}", e));
        assert!(!contrast_failures(&template).is_empty());
        // The same template with its own colours left out falls short of
        // nothing.
        let plain = load(&one_button("label: \"Dim\"")).unwrap();
        assert_eq!(contrast_failures(&plain), vec![]);
    }

    #[test]
    fn layout_tokens_exist_in_tokens_json() {
        let catalog = embedded_catalog().unwrap();
        for path in plinth_domain::LAYOUT_TOKENS {
            let spec = catalog
                .spec(path)
                .unwrap_or_else(|| panic!("`{path}` is missing from tokens.json"));
            assert_eq!(
                spec.default.kind(),
                TokenKind::Dimension,
                "`{path}` must be a dimension"
            );
        }
    }

    // --- The theming guide must not drift from the catalog ---

    /// The guide for template authors, checked against the embedded catalog.
    const THEMING_DOC: &str = include_str!("../../../docs/theming.md");

    /// The header of the guide's token table.
    const TOKEN_TABLE_HEADER: &str = "| token | type | allowed |";

    /// The rows of the guide's token table, as `token -> (type, allowed)`,
    /// with the backticks around the cells dropped.
    fn theming_doc_rows() -> std::collections::BTreeMap<String, (String, String)> {
        let mut lines = THEMING_DOC
            .lines()
            .skip_while(|line| line.trim() != TOKEN_TABLE_HEADER);
        assert!(
            lines.next().is_some(),
            "docs/theming.md has no `{TOKEN_TABLE_HEADER}` table"
        );
        let mut rows = std::collections::BTreeMap::new();
        for line in lines.skip(1).take_while(|line| line.starts_with('|')) {
            let cells: Vec<String> = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().trim_matches('`').to_string())
                .collect();
            let [token, kind, allowed] = <[String; 3]>::try_from(cells)
                .unwrap_or_else(|cells| panic!("a row needs three cells: {cells:?}"));
            assert!(
                rows.insert(token.clone(), (kind, allowed)).is_none(),
                "`{token}` is listed twice"
            );
        }
        rows
    }

    /// The token's `$type`, as `tokens.json` spells it.
    fn dtcg_type(kind: TokenKind) -> &'static str {
        match kind {
            TokenKind::Color => "color",
            TokenKind::Dimension => "dimension",
            TokenKind::Duration => "duration",
            TokenKind::FontWeight => "fontWeight",
            TokenKind::Number => "number",
            TokenKind::FontFamily => "fontFamily",
        }
    }

    /// What the guide must say a template may write for `spec`.
    fn allowed(spec: &TokenSpec) -> String {
        match (spec.themeable, spec.fixed) {
            (false, true) => return "fixed".to_string(),
            (false, false) => return "theme only".to_string(),
            (true, _) => {}
        }
        let in_unit = |n: u16| match spec.default {
            TokenValue::Px(_) => TokenValue::Px(n).to_string(),
            TokenValue::Ms(_) => TokenValue::Ms(n).to_string(),
            TokenValue::Number(_) => Hundredths(n).to_string(),
            _ => n.to_string(),
        };
        match (spec.default.kind(), spec.rule) {
            (TokenKind::Color, _) if must_be_opaque(spec.path.as_str()).is_some() => {
                "#rrggbb".to_string()
            }
            (TokenKind::Color, _) => "#rrggbb or #rrggbbaa".to_string(),
            (_, TokenRule::Range { min, max }) => format!("{} to {}", in_unit(min), in_unit(max)),
            (_, TokenRule::Any) => panic!("`{}` is themeable without a range", spec.path),
        }
    }

    #[test]
    fn theming_doc_lists_every_themeable_token() {
        let rows = theming_doc_rows();
        let catalog = catalog();
        let themeable: Vec<&TokenSpec> = catalog.specs().iter().filter(|s| s.themeable).collect();
        // A tone's colours, which only a theme changes, are listed too.
        let theme_only: Vec<&TokenSpec> = catalog
            .specs()
            .iter()
            .filter(|s| !s.themeable && !s.fixed)
            .collect();
        for spec in themeable.iter().chain(&theme_only) {
            let expected = (dtcg_type(spec.default.kind()).to_string(), allowed(spec));
            assert_eq!(
                rows.get(spec.path.as_str()),
                Some(&expected),
                "docs/theming.md must list `{}` as {expected:?}",
                spec.path
            );
        }
        for token in rows.keys() {
            assert!(
                catalog.spec(token).is_some(),
                "docs/theming.md lists `{token}`, which is not in design/tokens.json"
            );
        }
    }

    #[test]
    fn theming_doc_does_not_list_fixed_tokens_as_themeable() {
        let rows = theming_doc_rows();
        let catalog = catalog();
        for path in FIXED_TOKENS {
            let kind = dtcg_type(spec(&catalog, path).default.kind()).to_string();
            assert_eq!(
                rows.get(path),
                Some(&(kind, "fixed".to_string())),
                "docs/theming.md must list `{path}` as fixed"
            );
        }
        let fixed_rows: Vec<&String> = rows
            .iter()
            .filter(|(_, (_, allowed))| allowed == "fixed")
            .map(|(token, _)| token)
            .collect();
        assert_eq!(fixed_rows, {
            let mut fixed: Vec<&str> = FIXED_TOKENS.to_vec();
            fixed.sort();
            fixed
        });
    }

    /// The sentence over the table says how many there are.
    #[test]
    fn the_theming_guide_counts_the_fixed_tokens() {
        let numbers = ["four", "five", "six", "seven", "eight", "nine"];
        let many = numbers[FIXED_TOKENS.len() - 4];
        let said = format!("`fixed` for the {many} tokens");
        let guide = THEMING_DOC.replace("\r\n", "\n");
        assert!(guide.contains(&said), "docs/theming.md must say {said:?}");
    }

    /// The heading of the guide's section on a button's own `style`.
    const STYLE_SECTION: &str = "## Per-button style";

    /// The tokens the guide's `style` section lists, one `- `token`` bullet
    /// each, in the order it lists them.
    fn theming_doc_style_tokens() -> Vec<String> {
        let mut lines = THEMING_DOC
            .lines()
            .skip_while(|line| line.trim() != STYLE_SECTION);
        assert!(
            lines.next().is_some(),
            "docs/theming.md has no `{STYLE_SECTION}` section"
        );
        lines
            .take_while(|line| !line.starts_with("## "))
            .filter_map(|line| line.strip_prefix("- `"))
            .filter_map(|rest| rest.split('`').next())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn theming_doc_lists_the_eight_style_tokens() {
        let listed = theming_doc_style_tokens();
        assert_eq!(listed, plinth_domain::STYLE_TOKENS.to_vec());
        // Each one a colour a template may change, so a style takes it like
        // a theme does.
        let catalog = catalog();
        for path in plinth_domain::STYLE_TOKENS {
            let spec = spec(&catalog, path);
            assert!(spec.themeable, "`{path}` must be themeable");
            assert_eq!(spec.default.kind(), TokenKind::Color, "`{path}`");
        }
    }
}
