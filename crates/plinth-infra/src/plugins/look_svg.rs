//! What a look may have: a figure, with its style. Nothing that runs, nothing
//! from outside and no other document.
//!
//! The page puts the look in the panel as it is, and its policy
//! (`tauri.conf.json`) stops a program and what is outside; an element that brings
//! another document, or that is of another language, only this stops.

use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::reader::NsReader;

use crate::image_check::SVG_NAMESPACE;

/// The elements of SVG that run something or bring another document, in lower
/// case. Those of any other language are all refused.
const REFUSED: [&str; 3] = ["script", "foreignobject", "iframe"];

/// What brings a picture or another style into a style, in lower case, but for
/// `url(`, which may point to the look itself.
const BRINGS: [&str; 4] = ["@import", "image-set(", "image(", "src("];

/// The most a look may weigh, in bytes.
pub const MAX_LOOK: usize = 64 * 1024;

/// Why a look is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookProblem {
    TooLarge {
        bytes: usize,
    },
    /// It is not well-formed XML, or its root is not `svg`.
    NotSvg(String),
    /// An element it may not have, as it is written.
    Element(String),
    /// An attribute that runs something, as it is written.
    Attribute(String),
    /// Something that is not in the look itself: what it points to, or the
    /// style that brings it.
    Outside(String),
}

fn not_svg(why: impl std::fmt::Display) -> LookProblem {
    LookProblem::NotSvg(why.to_string())
}

/// The text of the `style` that is open, and how deep it is.
type OpenStyle = Option<(usize, String)>;

/// Whether `svg` is a look that can be shown.
pub fn check_look(svg: &str) -> Result<(), LookProblem> {
    if svg.len() > MAX_LOOK {
        return Err(LookProblem::TooLarge { bytes: svg.len() });
    }
    let mut reader = NsReader::from_str(svg);
    let (mut has_root, mut depth) = (false, 0usize);
    let mut style: OpenStyle = None;
    loop {
        let (namespace, event) = reader.read_resolved_event().map_err(not_svg)?;
        let in_svg = namespace == ResolveResult::Bound(Namespace(SVG_NAMESPACE));
        let stays_open = matches!(event, Event::Start(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let name = element.name();
                let name = std::str::from_utf8(name.as_ref()).map_err(not_svg)?;
                let local = local_of(name);
                if depth == 0 && (has_root || !in_svg || local != "svg") {
                    return Err(not_svg(format!("`{name}` is not its one `svg`")));
                }
                has_root = true;
                // The browser leaves out of a style what is in an element inside it, and
                // joins what it parts: read here as one text, it would hide that.
                let in_style = style.is_some();
                if !in_svg || in_style || REFUSED.contains(&local.to_ascii_lowercase().as_str()) {
                    return Err(LookProblem::Element(name.to_string()));
                }
                check_attributes(&element)?;
                if stays_open {
                    depth += 1;
                    if local == "style" {
                        style = Some((depth, String::new()));
                    }
                }
            }
            Event::End(_) => {
                if let Some((_, css)) = style.take_if(|(from, _)| *from == depth) {
                    check_css(&css)?;
                }
                depth = depth.saturating_sub(1);
            }
            Event::Text(text) => take_text(&text.decode().map_err(not_svg)?, depth, &mut style)?,
            Event::CData(text) => take_text(&text.decode().map_err(not_svg)?, depth, &mut style)?,
            Event::GeneralRef(letter) => {
                let letter = format!("&{};", letter.decode().map_err(not_svg)?);
                take_text(&unescape(&letter).map_err(not_svg)?, depth, &mut style)?;
            }
            // It can write what is refused in parts.
            Event::DocType(_) => return Err(not_svg("it has a `DOCTYPE`")),
            // One can bring a style from outside.
            Event::PI(_) => return Err(LookProblem::Outside("`<?`".into())),
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof if has_root && depth == 0 => return Ok(()),
            Event::Eof => return Err(not_svg("it does not end")),
        }
    }
}

/// Takes `text`, found at `depth`, into the `style` that is open, if one is. Out
/// of the root there is only white space.
fn take_text(text: &str, depth: usize, style: &mut OpenStyle) -> Result<(), LookProblem> {
    if let Some((_, css)) = style {
        css.push_str(text);
    }
    if depth == 0 && !text.trim().is_empty() {
        return Err(not_svg("it has text out of its `svg`"));
    }
    Ok(())
}

/// `name` without its prefix.
fn local_of(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// Whether the attribute `local`, in lower case, points to something.
fn points(local: &str) -> bool {
    ["href", "src"].contains(&local)
}

/// What the attributes of `element` may not say. Any of them is read as a style:
/// `fill` is one, as much as `style`.
fn check_attributes(element: &BytesStart<'_>) -> Result<(), LookProblem> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(not_svg)?;
        let name = std::str::from_utf8(attribute.key.as_ref()).map_err(not_svg)?;
        let value = std::str::from_utf8(&attribute.value).map_err(not_svg)?;
        let value = unescape(value).map_err(not_svg)?;
        let lower = name.to_ascii_lowercase();
        let local = local_of(&lower);
        if local.starts_with("on") {
            return Err(LookProblem::Attribute(name.to_string()));
        }
        // An animation may change what another element points to, and `xml:base`,
        // from where it is read.
        let is_outside = (points(local) && !value.starts_with('#'))
            || (local == "attributename" && points(local_of(&value.to_ascii_lowercase())))
            || lower == "xml:base";
        if is_outside || check_css(&value).is_err() {
            return Err(LookProblem::Outside(format!("`{name}`: {value}")));
        }
    }
    Ok(())
}

/// Whether the style `css` brings nothing from out of the look. One that writes a
/// letter by its number, as `\75rl(`, is refused, whatever it says.
fn check_css(css: &str) -> Result<(), LookProblem> {
    let outside = |what: &str| Err(LookProblem::Outside(what.to_string()));
    let css = css.to_ascii_lowercase();
    if css.contains('\\') {
        return outside("a letter written with `\\`");
    }
    if let Some(what) = BRINGS.into_iter().find(|what| css.contains(what)) {
        return outside(what);
    }
    for (at, url) in css.match_indices("url(") {
        let to = css[at + url.len()..].trim_start();
        let to = to.strip_prefix(['"', '\'']).unwrap_or(to);
        if !to.starts_with('#') {
            let start: String = to.chars().take(60).collect();
            return outside(&format!("url({start}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::LOOK;
    use super::*;

    /// A look with `inside`.
    fn with(inside: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 100 100">{inside}</svg>"#
        )
    }

    fn styled(css: &str) -> String {
        with(&format!("<style>{css}</style>"))
    }

    #[test]
    fn a_figure_with_its_style_passes() {
        assert_eq!(check_look(LOOK), Ok(()));
        for inside in [
            "",
            r##"<use href="#a"/>"##,
            r##"<use xlink:href="#a"/>"##,
            r#"<path d="M0 0h1" style="fill: url(#a)"/>"#,
            r##"<path fill="url('#a')"/>"##,
            // Words that only look like what is refused.
            r#"<title>An online script: @import, url, href</title>"#,
            r#"<g id="once" data-on="1" class="one"/>"#,
        ] {
            assert_eq!(check_look(&with(inside)), Ok(()), "{inside}");
        }
        for css in [
            "@keyframes turn { to { transform: rotate(360deg) } } .a { animation: turn var(--w-turn) linear infinite }",
            ":host([data-level='alarm']) .a { filter: url(#a); fill: var(--w-signal_alarm) }",
        ] {
            assert_eq!(check_look(&styled(css)), Ok(()), "{css}");
        }
    }

    #[test]
    fn an_element_that_brings_another_thing_is_refused() {
        // The page reads it as HTML, where capitals do not count.
        for (inside, element) in [
            ("<script>alert(1)</script>", "script"),
            ("<SCRIPT/>", "script"),
            ("<g><g><script/></g></g>", "script"),
            (
                r#"<s:script xmlns:s="http://www.w3.org/2000/svg"/>"#,
                "script",
            ),
            ("<foreignObject><p/></foreignObject>", "foreignobject"),
            ("<foreignobject/>", "foreignobject"),
            (r#"<iframe srcdoc="x"/>"#, "iframe"),
            ("<IFrame/>", "iframe"),
        ] {
            match check_look(&with(inside)) {
                Err(LookProblem::Element(name)) => {
                    assert!(name.to_lowercase().contains(element), "{inside}: {name}");
                }
                other => panic!("{inside}: {other:?}"),
            }
        }
    }

    #[test]
    fn an_attribute_that_runs_something_is_refused() {
        for (inside, attribute) in [
            (r#"<g onload="a()"/>"#, "onload"),
            (r#"<g onclick="a()"/>"#, "onclick"),
            (r#"<g ONCLICK="a()"/>"#, "onclick"),
            (r#"<animate onbegin="a()"/>"#, "onbegin"),
            (r#"<g id="a" onfocusin=""/>"#, "onfocusin"),
        ] {
            match check_look(&with(inside)) {
                Err(LookProblem::Attribute(name)) => {
                    assert_eq!(name.to_lowercase(), attribute, "{inside}");
                }
                other => panic!("{inside}: {other:?}"),
            }
        }
        // On the first element too.
        let root = LOOK.replacen("<svg ", "<svg onload='a()' ", 1);
        assert!(
            matches!(check_look(&root), Err(LookProblem::Attribute(_))),
            "{:?}",
            check_look(&root)
        );
    }

    #[test]
    fn what_is_outside_the_look_is_refused() {
        for inside in [
            r#"<image href="https://example.com/a.png"/>"#,
            r#"<image href="data:image/png;base64,AAAA"/>"#,
            r#"<image href="a.png"/>"#,
            r#"<use href="other.svg#a"/>"#,
            r#"<use xlink:href="https://example.com/a.svg#a"/>"#,
            r#"<a href="javascript:alert(1)"/>"#,
            r#"<a href="java&#115;cript:alert(1)"/>"#,
            r#"<a HREF="https://example.com"/>"#,
            r#"<image src="a.png"/>"#,
            r#"<path fill="url(https://example.com/a.svg#a)"/>"#,
            r#"<path fill="url(a.svg#a)"/>"#,
            r#"<path fill="u&#114;l(a.svg#a)"/>"#,
            r#"<path style="fill: URL( 'a.svg#a' )"/>"#,
        ] {
            let checked = check_look(&with(inside));
            assert!(
                matches!(checked, Err(LookProblem::Outside(_))),
                "{inside}: {checked:?}"
            );
        }
        for css in [
            "@import 'a.css';",
            "@IMPORT url(#a);",
            ".a { background: url(https://example.com/a.png) }",
            ".a { background: url(\"data:image/png;base64,AAAA\") }",
            ".a { background: url(//example.com/a.png) }",
            ".a { fill: url(#a); mask: url(a.svg#a) }",
            // A style can write its letters by their number.
            "@\\69mport 'a.css';",
            ".a { background: \\75rl(https://example.com/a.png) }",
            ".a { background: u\\72 l(https://example.com/a.png) }",
        ] {
            let checked = check_look(&styled(css));
            assert!(
                matches!(checked, Err(LookProblem::Outside(_))),
                "{css}: {checked:?}"
            );
        }
        let in_cdata = styled("<![CDATA[ @import 'a.css'; ]]>");
        assert!(
            matches!(check_look(&in_cdata), Err(LookProblem::Outside(_))),
            "{:?}",
            check_look(&in_cdata)
        );
    }

    #[test]
    fn what_is_not_a_drawing_is_refused() {
        for svg in [
            "",
            "hello",
            "<svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg"><g></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg"/><svg/>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"/>"#,
            // It can write what is refused in parts.
            r#"<!DOCTYPE svg [<!ENTITY a "x">]><svg xmlns="http://www.w3.org/2000/svg">&a;</svg>"#,
        ] {
            let checked = check_look(svg);
            assert!(
                matches!(checked, Err(LookProblem::NotSvg(_))),
                "{svg}: {checked:?}"
            );
        }
    }

    #[test]
    fn a_look_of_more_than_64_kb_is_refused() {
        let empty = with("").len();
        let of = |bytes: usize| with(&" ".repeat(bytes - empty));
        assert_eq!(check_look(&of(65536)), Ok(()));
        assert_eq!(
            check_look(&of(65537)),
            Err(LookProblem::TooLarge { bytes: 65537 })
        );
    }

    #[test]
    fn the_looks_of_plinth_pass() {
        let looks = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../plugins/performance-meter/looks"
        );
        let found = std::fs::read_dir(looks)
            .unwrap_or_else(|why| panic!("plugins/performance-meter/looks is not there: {why}"));
        let mut names = Vec::new();
        for file in found {
            let path = file.unwrap().path();
            let svg = std::fs::read_to_string(&path).unwrap();
            assert_eq!(check_look(&svg), Ok(()), "{}", path.display());
            names.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
        assert!(names.contains(&"radar.svg".to_string()), "{names:?}");
    }

    /// The policy of the page does not stop an element of HTML: one may take the
    /// panel somewhere else.
    #[test]
    fn an_element_that_is_not_of_svg_is_refused() {
        for inside in [
            r#"<h:meta xmlns:h="http://www.w3.org/1999/xhtml" http-equiv="refresh" content="0"/>"#,
            r#"<p xmlns="http://www.w3.org/1999/xhtml">x</p>"#,
            r#"<g xmlns=""/>"#,
        ] {
            let checked = check_look(&with(inside));
            assert!(
                matches!(checked, Err(LookProblem::Element(_))),
                "{inside}: {checked:?}"
            );
        }
        let bare = check_look("<svg><g/></svg>");
        assert!(matches!(bare, Err(LookProblem::NotSvg(_))), "{bare:?}");
    }

    #[test]
    fn the_other_ways_out_of_the_look_are_refused() {
        for inside in [
            r#"<g style="background: image-set('a.png' 1x)"/>"#,
            r#"<g style="background: image('a.png')"/>"#,
            r#"<g style="background: src('a.png')"/>"#,
            r#"<g xml:base="https://example.com/"/>"#,
            // What it points to is changed once it is there.
            r##"<image href="#a"><animate attributeName="href" to="data:,x"/></image>"##,
            r##"<use href="#a"><set attributeName="xlink:href" to="b.svg#a"/></use>"##,
            r#"<animate attributeName="fill" values="url(#a);url(b.svg#a)"/>"#,
            r#"<?xml-stylesheet href="a.css"?>"#,
            // A comment does not part a style.
            "<style>@imp<!-- -->ort 'a.css';</style>",
            "<style><![CDATA[@imp]]>ort 'a.css';</style>",
            "<style>&#64;import 'a.css';</style>",
        ] {
            let checked = check_look(&with(inside));
            assert!(
                matches!(checked, Err(LookProblem::Outside(_))),
                "{inside}: {checked:?}"
            );
        }
        // Animating anything else is what a look is for.
        let turns = r#"<animateTransform attributeName="transform" type="rotate" to="360"/>"#;
        assert_eq!(check_look(&with(turns)), Ok(()));
    }

    /// What is in it is no part of the style for the browser, and would be for
    /// who reads it here: it would hide what it parts in two.
    #[test]
    fn a_style_has_no_element_in_it() {
        for css in [
            "@im<title>x</title>port 'a.css';",
            ".a { background: u<title>x</title>rl(a.png) }",
            "<g/>.a { fill: red }",
            "<style>.a { fill: red }</style>",
        ] {
            let checked = check_look(&styled(css));
            assert!(
                matches!(checked, Err(LookProblem::Element(_))),
                "{css}: {checked:?}"
            );
        }
    }

    /// It can give an element an attribute that is not written in it.
    #[test]
    fn a_doctype_is_refused_whatever_it_says() {
        for says in ["", r#" [<!ATTLIST g onload CDATA "a()">]"#] {
            let svg = format!("<!DOCTYPE svg{says}>{}", with("<g/>"));
            let checked = check_look(&svg);
            assert!(
                matches!(checked, Err(LookProblem::NotSvg(_))),
                "{checked:?}"
            );
        }
    }
}
