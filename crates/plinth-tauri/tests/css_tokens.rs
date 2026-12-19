//! `--plinth-` names design tokens and nothing else, checked both ways between `ui/src/panel.css`
//! and the token catalog:
//!
//! - every `--plinth-*` name the stylesheet writes is the CSS name of a token; a value the UI
//!   computes at runtime goes in a `--rt-*` property instead;
//! - every token has a use: a `var()` in the stylesheet, or a way in that is not one: the layout
//!   tokens (Rust sizes the grid with them), the roles (they reach the components through the
//!   aliases) and the `color.tone` group (it reaches a button through its tone's style);
//! - no selector depends on `data-plinth-theme`, which `.panel` carries only for tests: a theme
//!   changes the panel through its tokens, never through a rule of its own.
//!
//! Comments are left out, so a name a comment mentions is neither a use nor a stray name.

use std::collections::BTreeSet;

use plinth_application::theme_css::css_variable;
use plinth_domain::{
    ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue, LAYOUT_TOKENS, ROLE_TOKENS,
};
use plinth_infra::design_tokens::embedded_catalog;

const PANEL_CSS: &str = include_str!("../../../ui/src/panel.css");

/// The prefix of a token's CSS name.
const TOKEN_PREFIX: &str = "--plinth-";

/// The group whose tokens reach a button through its tone's style.
const TONE_GROUP: &str = "color.tone.";

/// The attribute `.panel` names its theme with, for tests only.
const THEME_ATTRIBUTE: &str = "[data-plinth-theme";

fn catalog() -> ThemeCatalog {
    embedded_catalog().expect("the embedded catalog loads")
}

/// `css` without its `/* … */` comments.
fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Each `--plinth-*` name in `css`, where it is written or read, with whether a `var()` reads it
/// there.
fn plinth_names(css: &str) -> Vec<(String, bool)> {
    let code = without_comments(css);
    code.match_indices(TOKEN_PREFIX)
        .map(|(at, _)| {
            let name: String = code[at..]
                .chars()
                .enumerate()
                .take_while(|(i, c)| *i < 2 || c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .map(|(_, c)| c)
                .collect();
            (name, code[..at].ends_with("var("))
        })
        .collect()
}

/// The CSS names of the catalog's tokens.
fn token_names(catalog: &ThemeCatalog) -> BTreeSet<String> {
    catalog
        .specs()
        .iter()
        .map(|spec| css_variable(&spec.path))
        .collect()
}

/// The `--plinth-*` names in `css` that are no token of `catalog`.
fn stray_names(css: &str, catalog: &ThemeCatalog) -> Vec<String> {
    let tokens = token_names(catalog);
    let stray: BTreeSet<String> = plinth_names(css)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| !tokens.contains(name))
        .collect();
    stray.into_iter().collect()
}

/// Whether the token reaches the panel some way other than a `var()` in the stylesheet.
fn used_elsewhere(path: &str) -> bool {
    LAYOUT_TOKENS.contains(&path) || ROLE_TOKENS.contains(&path) || path.starts_with(TONE_GROUP)
}

/// The tokens of `catalog` that nothing uses: no `var()` in `css` reads them and they come in
/// no other way.
fn unused_tokens(catalog: &ThemeCatalog, css: &str) -> Vec<String> {
    let read: BTreeSet<String> = plinth_names(css)
        .into_iter()
        .filter(|(_, by_var)| *by_var)
        .map(|(name, _)| name)
        .collect();
    catalog
        .specs()
        .iter()
        .filter(|spec| {
            !read.contains(&css_variable(&spec.path)) && !used_elsewhere(spec.path.as_str())
        })
        .map(|spec| spec.path.as_str().to_string())
        .collect()
}

/// The selectors of `css` (and the preludes of its at-rules) that mention `THEME_ATTRIBUTE`.
fn theme_selectors(css: &str) -> Vec<String> {
    let code = without_comments(css);
    let mut found = Vec::new();
    let mut start = 0;
    for (at, c) in code.char_indices() {
        match c {
            '{' => {
                let selector = code[start..at].trim();
                if selector.contains(THEME_ATTRIBUTE) {
                    found.push(selector.to_string());
                }
                start = at + 1;
            }
            '}' | ';' => start = at + 1,
            _ => {}
        }
    }
    found
}

/// The embedded catalog with one more token, which nothing uses.
fn catalog_with_an_unused_token() -> ThemeCatalog {
    let mut specs = catalog().specs().to_vec();
    specs.push(TokenSpec {
        path: TokenPath::new("size.nobody.min").expect("a valid path"),
        default: TokenValue::Px(4),
        themeable: true,
        fixed: false,
        rule: TokenRule::Any,
        alias: None,
    });
    ThemeCatalog::new(specs).expect("the catalog with one more token loads")
}

#[test]
fn every_plinth_var_in_css_is_a_token() {
    let catalog = catalog();
    assert_eq!(
        stray_names(PANEL_CSS, &catalog),
        Vec::<String>::new(),
        "`--plinth-` is only for tokens; a runtime value goes in `--rt-*`"
    );

    let planted = format!("{PANEL_CSS}\n.x {{ width: var(--plinth-nope); }}\n");
    assert_eq!(stray_names(&planted, &catalog), vec!["--plinth-nope"]);
    let in_a_comment = format!("{PANEL_CSS}\n/* var(--plinth-nope) */\n");
    assert_eq!(stray_names(&in_a_comment, &catalog), Vec::<String>::new());
}

#[test]
fn every_token_is_used() {
    assert_eq!(
        unused_tokens(&catalog(), PANEL_CSS),
        Vec::<String>::new(),
        "every token is read by a `var()` in panel.css, or is a layout token, a role or a tone colour"
    );

    assert_eq!(
        unused_tokens(&catalog_with_an_unused_token(), PANEL_CSS),
        vec!["size.nobody.min"]
    );
}

#[test]
fn no_css_selector_depends_on_the_theme() {
    assert_eq!(
        theme_selectors(PANEL_CSS),
        Vec::<String>::new(),
        "`data-plinth-theme` is for tests; a theme changes the panel only through its tokens"
    );

    let planted = format!("{PANEL_CSS}\n.panel[data-plinth-theme=\"neon\"] .x {{ color: red; }}\n");
    assert_eq!(
        theme_selectors(&planted),
        vec![".panel[data-plinth-theme=\"neon\"] .x"]
    );
}
