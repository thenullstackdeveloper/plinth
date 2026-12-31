//! The theme as CSS: custom property names and values, written from the
//! domain's typed values. Nothing a template wrote reaches the UI as text;
//! only what is formatted here.

use plinth_domain::{Theme, ThemeOverrides, TokenPath, TokenValue, STYLE_TOKENS};

use crate::dto::ThemeVar;

/// `color.button.background.rest` → `--plinth-color-button-background-rest`.
pub fn css_variable(path: &TokenPath) -> String {
    format!("--plinth-{}", path.as_str().replace('.', "-"))
}

/// The one CSS spelling of a value, the only text that reaches the UI: the
/// domain's own [`Display`](std::fmt::Display). A colour is `#rrggbb` in
/// lowercase, or `#rrggbbaa` with an alpha below 255, a dimension `{n}px`, a
/// duration `{n}ms`, a weight `{n}`, a number without trailing zeros, and a
/// font family its names joined with `, `, unquoted.
pub fn css_value(value: &TokenValue) -> String {
    value.to_string()
}

/// Every token of the theme as a CSS custom property, in token order.
pub fn theme_vars(theme: &Theme) -> Vec<ThemeVar> {
    theme
        .iter()
        .map(|(path, value)| ThemeVar {
            name: css_variable(path),
            value: css_value(value),
        })
        .collect()
}

/// Only the tokens a button's `style` gives, as CSS custom properties in the
/// order it gives them: set on the button, they win over the theme there.
pub fn override_vars(overrides: &ThemeOverrides) -> Vec<ThemeVar> {
    overrides
        .iter()
        .map(|(path, value)| ThemeVar {
            name: css_variable(path),
            value: css_value(value),
        })
        .collect()
}

/// The colours a button may change, the eight of them, as CSS custom
/// properties: `own`, with what it takes from its tone, and the theme's for the rest.
pub fn button_vars(theme: &Theme, own: &ThemeOverrides) -> Vec<ThemeVar> {
    let colours: ThemeOverrides = STYLE_TOKENS
        .iter()
        .filter_map(|token| {
            let value = own.get(token).or_else(|| theme.get(token))?;
            Some((TokenPath::new(token).ok()?, value.clone()))
        })
        .collect();
    override_vars(&colours)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_domain::{Hundredths, Srgb8, ThemeCatalog, TokenRule, TokenSpec};

    #[test]
    fn override_vars_writes_only_the_given_tokens() {
        let colour = |r, g, b| TokenValue::Color(Srgb8 { r, g, b }.into());
        let spec = |path: &str| TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default: colour(38, 42, 59),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        };
        let catalog = ThemeCatalog::new(vec![
            spec("color.button.background.rest"),
            spec("color.button.text.rest"),
            spec("color.button.border"),
        ])
        .unwrap();
        let style = catalog
            .resolve_partial(vec![
                ("color.button.text.rest".into(), colour(0xFF, 0xFF, 0xFF)),
                (
                    "color.button.background.rest".into(),
                    colour(0x7A, 0x1F, 0x2B),
                ),
            ])
            .unwrap();
        let var = |name: &str, value: &str| ThemeVar {
            name: name.into(),
            value: value.into(),
        };
        assert_eq!(
            override_vars(&style),
            vec![
                var("--plinth-color-button-text-rest", "#ffffff"),
                var("--plinth-color-button-background-rest", "#7a1f2b"),
            ]
        );
        assert_eq!(override_vars(&ThemeOverrides::default()), vec![]);
    }

    #[test]
    fn button_vars_are_the_eight_a_button_may_change() {
        let grey = |n| TokenValue::Color(Srgb8 { r: n, g: n, b: n }.into());
        let spec = |path: &str, n: u8| TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default: grey(n),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        };
        let mut specs: Vec<TokenSpec> = STYLE_TOKENS.iter().map(|path| spec(path, 1)).collect();
        specs.push(spec("color.panel.background", 1));
        let catalog = ThemeCatalog::new(specs).unwrap();
        let own = catalog
            .resolve_partial(vec![("color.button.border".into(), grey(2))])
            .unwrap();
        let vars = button_vars(&catalog.defaults(), &own);
        let wanted = STYLE_TOKENS.map(|token| {
            let value = if token == "color.button.border" {
                "#020202"
            } else {
                "#010101"
            };
            (
                format!("--plinth-{}", token.replace('.', "-")),
                value.to_string(),
            )
        });
        let vars: Vec<(String, String)> = vars.into_iter().map(|v| (v.name, v.value)).collect();
        assert_eq!(vars, wanted);
    }

    #[test]
    fn css_variable_maps_dots_to_dashes() {
        let path = TokenPath::new("color.button.background.pressed").unwrap();
        assert_eq!(
            css_variable(&path),
            "--plinth-color-button-background-pressed"
        );
    }

    #[test]
    fn css_value_formats_colour_lowercase() {
        let value = TokenValue::Color(
            Srgb8 {
                r: 0xAB,
                g: 0x0C,
                b: 0xEF,
            }
            .into(),
        );
        assert_eq!(css_value(&value), "#ab0cef");
    }

    #[test]
    fn a_translucent_colour_is_emitted_with_eight_digits() {
        let value = TokenValue::Color(plinth_domain::Rgba8 {
            r: 0x26,
            g: 0x2a,
            b: 0x3b,
            a: 0x80,
        });
        assert_eq!(css_value(&value), "#262a3b80");
    }

    #[test]
    fn css_value_formats_px() {
        assert_eq!(css_value(&TokenValue::Px(0)), "0px");
        assert_eq!(css_value(&TokenValue::Px(64)), "64px");
    }

    #[test]
    fn css_value_formats_ms() {
        assert_eq!(css_value(&TokenValue::Ms(0)), "0ms");
        assert_eq!(css_value(&TokenValue::Ms(200)), "200ms");
    }

    #[test]
    fn css_value_formats_font_weight() {
        assert_eq!(css_value(&TokenValue::FontWeight(600)), "600");
        assert_eq!(css_value(&TokenValue::FontWeight(1000)), "1000");
    }

    #[test]
    fn css_value_formats_hundredths() {
        let number = |h| css_value(&TokenValue::Number(Hundredths(h)));
        assert_eq!(number(120), "1.2");
        assert_eq!(number(100), "1");
        assert_eq!(number(135), "1.35");
        assert_eq!(number(105), "1.05");
    }

    #[test]
    fn css_value_joins_font_family() {
        let one = TokenValue::FontFamily(vec!["Inter".to_string()]);
        assert_eq!(css_value(&one), "Inter");
        let many = TokenValue::FontFamily(vec![
            "Segoe UI".to_string(),
            "Helvetica Neue".to_string(),
            "sans-serif".to_string(),
        ]);
        assert_eq!(css_value(&many), "Segoe UI, Helvetica Neue, sans-serif");
    }

    #[test]
    fn css_value_never_emits_css_syntax() {
        let values = [
            TokenValue::Color(Srgb8 { r: 0, g: 0, b: 0 }.into()),
            TokenValue::Color(
                Srgb8 {
                    r: 255,
                    g: 255,
                    b: 255,
                }
                .into(),
            ),
            TokenValue::Px(0),
            TokenValue::Px(u16::MAX),
            TokenValue::Ms(0),
            TokenValue::Ms(u16::MAX),
            TokenValue::FontWeight(1),
            TokenValue::FontWeight(1000),
            TokenValue::Number(Hundredths(0)),
            TokenValue::Number(Hundredths(105)),
            TokenValue::Number(Hundredths(u16::MAX)),
            TokenValue::FontFamily(vec!["Inter".to_string()]),
            TokenValue::FontFamily(vec!["Segoe UI".to_string(), "sans-serif".to_string()]),
        ];
        let forbidden = ['(', ')', ';', '{', '}', '\'', '"', '!', '\\'];
        for value in &values {
            let css = css_value(value);
            assert!(!css.is_empty(), "{value:?} gave an empty value");
            assert!(
                !css.contains(&forbidden[..]),
                "{value:?} gave {css:?}, which holds CSS syntax"
            );
        }
    }
}
