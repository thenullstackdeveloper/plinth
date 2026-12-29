//! Every kind of `TemplateError`, made by what makes it in the program: a
//! template, its folder or the files of tokens. Each is compared whole, and so
//! is its message in English, word for word.

use std::path::PathBuf;

use plinth_application::{
    IconProblem, ImageProblem, KeyProblem, ReadProblem, ShapeProblem, ShapeType, TemplateError,
    TemplateSource, ThemeProblem, VersionProblem,
};
use plinth_domain::{
    ActionCatalog, ActionId, ByLanguage, ComponentId, FolderId, ImagePath, InvalidCode, Location,
    TemplateInvalid,
};
use plinth_infra::design_tokens::load_catalog_with_themes;
use plinth_infra::key_names::parse_chord;
use plinth_infra::template_dir::{TemplateAssets, TemplateDir};
use plinth_infra::template_fs::FsTemplateSource;
use serde_json::json;

fn source() -> FsTemplateSource {
    FsTemplateSource::new(ActionCatalog::from_actions([ActionId::new("v_eject")])).unwrap()
}

/// Why the template `yaml` does not load.
fn refused(yaml: &str) -> TemplateError {
    match source().load_str(yaml) {
        Ok(_) => panic!("it loads:\n{yaml}"),
        Err(error) => error,
    }
}

const SIDEBAR: &str = "sidebar: { default_side: right, components: [] }\n";

/// A template of one page, `main`, with `page` in it, its only button as
/// `button`, and `extra` at the end.
fn template(page: &str, button: &str, extra: &str) -> String {
    format!(
        "schema_version: \"1.0\"\n\
         metadata: {{ game: \"G\", version: \"1.0\", author: \"a\" }}\n\
         pages:\n  - id: main\n{page}    components:\n      - {button}\n{SIDEBAR}{extra}"
    )
}

/// A template whose only button is `map`, with `rest` after its position.
fn with_button(rest: &str) -> String {
    template(
        "",
        &format!("{{ id: map, position: {{ row: 0, col: 0 }}, {rest} }}"),
        "",
    )
}

/// One with a button that is right, and `extra` at the end.
fn with_extra(extra: &str) -> String {
    template(
        "",
        r#"{ id: map, position: { row: 0, col: 0 }, keys: "m" }"#,
        extra,
    )
}

/// Each error says its message and is what it is expected to be. The messages
/// go first, all of them: they are the ones of before the errors had a type.
fn check(rows: Vec<(TemplateError, &str, TemplateError)>) {
    for (error, said, _) in &rows {
        assert_eq!(error.to_string(), *said);
    }
    for (error, said, expected) in &rows {
        assert_eq!(error, expected, "{said}");
    }
}

fn invalid(at: Location, code: InvalidCode) -> TemplateError {
    TemplateError::Invalid(Box::new(TemplateInvalid { at, code }))
}

fn unknown_key(name: &str) -> TemplateError {
    TemplateError::Keys(KeyProblem::UnknownName {
        name: name.into(),
        text: name.into(),
    })
}

fn in_language(language: &str, error: TemplateError) -> TemplateError {
    TemplateError::InLanguage {
        language: language.into(),
        error: Box::new(error),
    }
}

fn in_step(step: usize, error: TemplateError) -> TemplateError {
    TemplateError::InStep {
        id: "map".into(),
        step,
        error: Box::new(error),
    }
}

/// A fresh folder of `test` under the temporary one of the system.
fn temp_root(test: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "plinth-template-errors-{}-{test}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// What the system says of a file that is not there.
fn not_found() -> String {
    std::io::Error::from_raw_os_error(2).to_string()
}

// --- The file ---

#[test]
fn a_file_that_is_not_read() {
    let root = temp_root("read");
    std::fs::create_dir(root.join("empty")).unwrap();
    let dir = TemplateDir::new(root.clone());
    let gone = root.join("gone.yaml").display().to_string();
    let gone_folder = root.join("gone").display().to_string();
    let missing = not_found();

    check(vec![
        (
            dir.read("gone.yaml").unwrap_err(),
            &format!("`{gone}`: {missing}"),
            TemplateError::Read(ReadProblem::System {
                path: gone.clone(),
                detail: missing.clone(),
            }),
        ),
        (
            dir.read("gone/").unwrap_err(),
            &format!("`{gone_folder}`: {missing}"),
            TemplateError::Read(ReadProblem::System {
                path: gone_folder.clone(),
                detail: missing.clone(),
            }),
        ),
        (
            source().load(&gone).unwrap_err(),
            &format!("could not read `{gone}`: {missing}"),
            TemplateError::Read(ReadProblem::Unreadable {
                reference: gone.clone(),
                detail: missing.clone(),
            }),
        ),
        (
            dir.read("../x.yaml").unwrap_err(),
            "`../x.yaml` is not a template file name",
            TemplateError::Read(ReadProblem::NotAName {
                name: "../x.yaml".into(),
            }),
        ),
        (
            dir.read(".hidden/").unwrap_err(),
            "`.hidden/` is not a template file name",
            TemplateError::Read(ReadProblem::NotAName {
                name: ".hidden/".into(),
            }),
        ),
        (
            dir.read("empty/").unwrap_err(),
            "`empty/` is not a folder with a template.yaml file",
            TemplateError::Read(ReadProblem::NotAFolder {
                name: "empty/".into(),
            }),
        ),
    ]);
    let _ = std::fs::remove_dir_all(root);
}

// --- YAML ---

#[test]
fn a_file_that_is_not_yaml_says_the_line() {
    let yaml = |at, detail: &str| TemplateError::Yaml {
        at,
        detail: detail.into(),
    };
    check(vec![
        (
            refused("a: 1\nb: [1, 2\n"),
            "invalid YAML: did not find expected ',' or ']' at line 3 column 1, \
             while parsing a flow sequence at line 2 column 4",
            yaml(
                Some((3, 1)),
                "did not find expected ',' or ']' at line 3 column 1, \
                 while parsing a flow sequence at line 2 column 4",
            ),
        ),
        // Its reader gives no place for this one.
        (
            refused("a: 1\n---\nb: 1\n"),
            "invalid YAML: deserializing from YAML containing more than one document \
             is not supported",
            yaml(
                None,
                "deserializing from YAML containing more than one document is not supported",
            ),
        ),
        // Words of the template are not taken for those of the reader.
        (
            refused("a: !!int \"duplicate key `b`\"\n"),
            "invalid YAML: a: invalid value: string \"duplicate key `b`\", \
             expected an integer at line 1 column 4",
            yaml(
                Some((1, 4)),
                "a: invalid value: string \"duplicate key `b`\", \
                 expected an integer at line 1 column 4",
            ),
        ),
    ]);
}

#[test]
fn a_key_written_twice() {
    let repeated = |path: &str, key: &str, at| TemplateError::Repeated {
        path: path.into(),
        key: key.into(),
        at,
    };
    check(vec![
        (
            refused(&with_button(r#"keys: "m", label: "A", label: "B""#)),
            "invalid YAML: pages[0].components[0]: duplicate key `label` at line 6 column 9",
            repeated("pages[0].components[0]", "label", Some((6, 9))),
        ),
        // A key with dots in it is one key.
        (
            refused(&with_extra(
                "theme:\n  size.button.min: 64px\n  size.button.min: 65px\n",
            )),
            "invalid YAML: theme: duplicate key `size.button.min` at line 9 column 3",
            repeated("theme", "size.button.min", Some((9, 3))),
        ),
        // At the root, with no path and no place.
        (
            refused(&with_extra(SIDEBAR)),
            "invalid YAML: duplicate key `sidebar`",
            repeated("", "sidebar", None),
        ),
    ]);
}

// --- The version ---

#[test]
fn a_version_plinth_does_not_read() {
    let version = |written: &str| {
        refused(&with_extra("").replace(
            "schema_version: \"1.0\"",
            &format!("schema_version: {written}"),
        ))
    };
    check(vec![
        (
            version("1.0"),
            r#"`schema_version` must be quoted, like "1.0""#,
            TemplateError::Version(VersionProblem::NotQuoted),
        ),
        (
            version("\"1.01\""),
            "format 1.01 is not supported",
            TemplateError::Version(VersionProblem::NotSupported {
                version: "1.01".into(),
            }),
        ),
    ]);
}

// --- The shape ---

/// The rows of `check` for errors of shape: the template, where, the sentence
/// after it and the problem.
fn check_shape(rows: Vec<(String, &str, &str, ShapeProblem)>) {
    let whole: Vec<String> = rows
        .iter()
        .map(|(_, at, said, _)| {
            format!("the template does not satisfy the schema at `{at}`: {said}")
        })
        .collect();
    check(
        rows.into_iter()
            .zip(&whole)
            .map(|((yaml, at, said, problem), whole)| {
                (
                    refused(&yaml),
                    whole.as_str(),
                    TemplateError::Shape {
                        at: at.into(),
                        problem,
                        said: said.into(),
                    },
                )
            })
            .collect(),
    );
}

#[test]
fn a_field_that_is_missing_or_not_allowed() {
    check_shape(vec![
        (
            with_extra("").replace("id: map, ", ""),
            "/pages/0/components/0",
            r#""id" is a required property"#,
            ShapeProblem::Missing { field: "id".into() },
        ),
        (
            with_extra("").replace(SIDEBAR, ""),
            "",
            r#""sidebar" is a required property"#,
            ShapeProblem::Missing {
                field: "sidebar".into(),
            },
        ),
        (
            with_extra("glow: true\n"),
            "",
            "Additional properties are not allowed ('glow' was unexpected)",
            ShapeProblem::NotAllowed {
                fields: vec!["glow".into()],
            },
        ),
    ]);
}

#[test]
fn a_value_of_another_type() {
    let button = "/pages/0/components/0";
    let of = |expected: &[ShapeType]| ShapeProblem::WrongType {
        expected: expected.to_vec(),
    };
    check_shape(vec![
        (
            with_button(r#"keys: "m", icon: 5"#),
            &format!("{button}/icon"),
            r#"5 is not of type "string""#,
            of(&[ShapeType::Text]),
        ),
        (
            with_button(r#"keys: "m", label: 5"#),
            &format!("{button}/label"),
            r#"5 is not of types "object", "string""#,
            of(&[ShapeType::Map, ShapeType::Text]),
        ),
        (
            with_extra("").replace("row: 0", "row: 1.5"),
            &format!("{button}/position/row"),
            r#"1.5 is not of type "integer""#,
            of(&[ShapeType::Integer]),
        ),
        (
            with_button(r#"keys: "m", hide_label: "yes""#),
            &format!("{button}/hide_label"),
            r#""yes" is not of type "boolean""#,
            of(&[ShapeType::Boolean]),
        ),
        (
            with_extra("folders: 5\n"),
            "/folders",
            r#"5 is not of type "array""#,
            of(&[ShapeType::List]),
        ),
    ]);
}

#[test]
fn a_value_that_is_not_one_of_those_there_are() {
    let one_of = |value: &str, options: &[&str]| ShapeProblem::NotOneOf {
        value: format!("\"{value}\""),
        options: options.iter().map(|o| format!("\"{o}\"")).collect(),
    };
    let themes = ["default", "neon", "mosaico", "continuo", "arte", "cristal"];
    let unknown_theme =
        r#""paper" is not one of "default", "neon", "mosaico", "continuo", "arte" or "cristal""#;
    check_shape(vec![
        (
            with_extra("").replace("default_side: right", "default_side: top"),
            "/sidebar/default_side",
            r#""top" is not one of "left" or "right""#,
            one_of("top", &["left", "right"]),
        ),
        // The checker shortens a long list; what it knows is all of it.
        (
            with_button(r#"keys: "m", tone: red"#),
            "/pages/0/components/0/tone",
            r#""red" is not one of "accent", "danger" or 10 other candidates"#,
            one_of(
                "red",
                &[
                    "accent", "danger", "warning", "success", "info", "muted", "group-1",
                    "group-2", "group-3", "group-4", "group-5", "group-6",
                ],
            ),
        ),
        // Plinth names every theme itself.
        (
            with_extra("theme: paper\n"),
            "/theme",
            unknown_theme,
            one_of("paper", &themes),
        ),
        (
            with_extra("theme: { base: paper }\n"),
            "/theme/base",
            unknown_theme,
            one_of("paper", &themes),
        ),
    ]);
}

#[test]
fn a_number_out_of_its_range() {
    check_shape(vec![
        (
            with_extra("gestures: { long_press_ms: 1501 }\n"),
            "/gestures/long_press_ms",
            "1501 is greater than the maximum of 1500",
            ShapeProblem::OutOfRange,
        ),
        (
            with_extra("").replace("row: 0", "row: -1"),
            "/pages/0/components/0/position/row",
            "-1 is less than the minimum of 0",
            ShapeProblem::OutOfRange,
        ),
    ]);
}

#[test]
fn a_text_that_is_not_written_like_it_has_to_be() {
    check_shape(vec![
        (
            with_button(r#"keys: "m", label: { en: "Map", Es: "Mapa" }"#),
            "/pages/0/components/0/label",
            r#""Es" does not match "^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$""#,
            ShapeProblem::BadPattern {
                value: "\"Es\"".into(),
            },
        ),
        (
            with_extra("theme: { nope: \"64px\" }\n"),
            "/theme",
            r#""nope" does not match "^(base|[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*){1,4})$""#,
            ShapeProblem::BadPattern {
                value: "\"nope\"".into(),
            },
        ),
    ]);
}

#[test]
fn any_other_shape_keeps_the_words_of_its_checker() {
    let said = "5 is not valid under any of the schemas listed in the 'oneOf' keyword";
    check_shape(vec![(
        with_button("keys: 5"),
        "/pages/0/components/0/keys",
        said,
        ShapeProblem::Other(said.into()),
    )]);
}

// --- The fields ---

#[test]
fn a_number_plinth_does_not_take() {
    check(vec![(
        refused(&with_extra("").replace("row: 0", "row: 65536")),
        "invalid numeric field `row`",
        TemplateError::Number {
            field: "row".into(),
        },
    )]);
}

#[test]
fn keys_that_are_not_ones() {
    let not_a_modifier = TemplateError::Keys(KeyProblem::NotAModifier {
        name: "a".into(),
        text: "A+b".into(),
    });
    let twice = TemplateError::Keys(KeyProblem::Twice {
        text: "shift+shift+1".into(),
        code: 42,
    });
    check(vec![
        (
            refused(&with_button(r#"keys: "F25""#)),
            "unknown key name `f25` in `F25`",
            TemplateError::Keys(KeyProblem::UnknownName {
                name: "f25".into(),
                text: "F25".into(),
            }),
        ),
        (
            refused(&with_button(r#"keys: ["m", "A+b"]"#)),
            "`a` in `A+b` is not a modifier (shift, ctrl, alt, win)",
            not_a_modifier.clone(),
        ),
        (
            refused(&with_button(r#"hold: "shift+shift+1""#)),
            "`shift+shift+1`: key 42 appears twice in a chord",
            twice,
        ),
        // The importer of profiles reads them on their own.
        (
            parse_chord("A+b").unwrap_err(),
            "`a` in `A+b` is not a modifier (shift, ctrl, alt, win)",
            not_a_modifier,
        ),
    ]);
}

// --- Images and icons ---

#[test]
fn an_image_file_that_is_not_read() {
    let root = temp_root("images");
    std::fs::create_dir(root.join("folder.png")).unwrap();
    std::fs::write(root.join("heavy.png"), [0u8; 11]).unwrap();
    let assets = TemplateAssets::Folder(root.clone());
    let read = |path: &str| {
        assets
            .read(&ImagePath::parse(path).unwrap(), 10)
            .unwrap_err()
    };
    let missing = not_found();
    check(vec![
        (
            refused(&with_button(r#"keys: "m", image: "images/x.png""#)),
            "a single-file template cannot reference images; \
             put it in a folder with template.yaml",
            TemplateError::Image(ImageProblem::SingleFile),
        ),
        (
            read("missing.png"),
            &format!("`missing.png` could not be read: {missing}"),
            TemplateError::Image(ImageProblem::Unreadable {
                path: "missing.png".into(),
                detail: missing.clone(),
            }),
        ),
        (
            read("folder.png"),
            "`folder.png` is not a regular file",
            TemplateError::Image(ImageProblem::NotARegularFile {
                path: "folder.png".into(),
            }),
        ),
        (
            read("heavy.png"),
            "`heavy.png` is too large: 11 bytes > 10 bytes",
            TemplateError::Image(ImageProblem::TooLarge {
                path: "heavy.png".into(),
                bytes: 11,
                max: 10,
            }),
        ),
    ]);
    let _ = std::fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn an_image_that_is_a_link_leaves_the_folder() {
    let root = temp_root("link");
    let folder = root.join("case");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(root.join("outside.png"), [0u8]).unwrap();
    std::os::unix::fs::symlink(root.join("outside.png"), folder.join("x.png")).unwrap();
    let error = TemplateAssets::Folder(folder)
        .read(&ImagePath::parse("x.png").unwrap(), 10)
        .unwrap_err();
    check(vec![(
        error,
        "`x.png` leaves the template folder",
        TemplateError::Image(ImageProblem::LeavesTheFolder {
            path: "x.png".into(),
        }),
    )]);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_name_that_is_not_of_an_icon() {
    let with = |field: &str, name: &str| {
        refused(&with_button(&format!(r#"keys: "m", {field}: "{name}""#)))
    };
    check(vec![
        (
            with("image", "lucide:map"),
            "`lucide:map` is an icon of Plinth: it goes in `icon`",
            TemplateError::Icon(IconProblem::OutOfPlace {
                name: "lucide:map".into(),
            }),
        ),
        (
            with("icon", "game:backpack"),
            "`game:backpack` needs its folder, as in `game:delapouite/backpack`",
            TemplateError::Icon(IconProblem::NoFolder {
                name: "game:backpack".into(),
            }),
        ),
        (
            with("icon", "lucide:Map"),
            "`lucide:Map` is not an icon name: \
             it is `lucide:<name>` or `game:<folder>/<name>`",
            TemplateError::Icon(IconProblem::Malformed {
                name: "lucide:Map".into(),
            }),
        ),
        (
            with("icon", "lucide:mapp"),
            "`lucide:mapp` is not an icon Plinth has",
            TemplateError::Icon(IconProblem::Unknown {
                name: "lucide:mapp".into(),
            }),
        ),
    ]);
}

// --- The theme ---

#[test]
fn a_theme_that_is_not_one() {
    let map_theme = |node| source().map_theme(Some(&node)).unwrap_err();
    check(vec![
        (
            refused(&with_extra("theme:\n  color.button.border: #1e1e2e\n")),
            "invalid theme: `color.button.border` has no value; a colour must be quoted, \
             like \"#1e1e2e\", because an unquoted # starts a YAML comment",
            TemplateError::Theme(ThemeProblem::NoValue {
                token: "color.button.border".into(),
            }),
        ),
        (
            refused(&with_extra("theme: { color.button.nope: \"64px\" }\n")),
            "invalid theme: unknown theme token `color.button.nope`",
            TemplateError::Theme(ThemeProblem::Invalid(Box::new(
                InvalidCode::UnknownToken("color.button.nope".into()).into(),
            ))),
        ),
        // The schema refuses these two before, in a template.
        (
            map_theme(json!({ "base": 5 })),
            "invalid theme: `base` must be the name of a theme",
            TemplateError::Theme(ThemeProblem::BaseNotAName),
        ),
        (
            map_theme(json!(5)),
            "invalid theme: `theme` must be a theme's name or a map",
            TemplateError::Theme(ThemeProblem::NotANameOrAMap),
        ),
    ]);
}

#[test]
fn the_files_of_tokens_say_the_theme_and_the_token() {
    let load = |tokens: &str, themes: &[(&str, &str)]| {
        load_catalog_with_themes(tokens, themes).unwrap_err()
    };
    let tokens = |theme: Option<&str>, at: Option<&str>, detail: &str| {
        TemplateError::Theme(ThemeProblem::Tokens {
            theme: theme.map(str::to_string),
            at: at.map(str::to_string),
            detail: detail.into(),
        })
    };
    let no_extensions =
        "a theme cannot have `$extensions`; what a token admits comes from tokens.json";
    check(vec![
        (
            load("[]", &[]),
            "invalid design tokens: the root is not an object",
            tokens(None, None, "the root is not an object"),
        ),
        (
            load(r#"{ "group": { "token": { "$value": 1 } } }"#, &[]),
            "invalid design tokens at `group.token`: has no $type",
            tokens(None, Some("group.token"), "has no $type"),
        ),
        (
            load("{}", &[("dark", "[]")]),
            "invalid design tokens in theme `dark`: the root is not an object",
            tokens(Some("dark"), None, "the root is not an object"),
        ),
        (
            load("{}", &[("dark", r#"{ "color": { "$extensions": {} } }"#)]),
            &format!("invalid design tokens in theme `dark` at `color`: {no_extensions}"),
            tokens(Some("dark"), Some("color"), no_extensions),
        ),
    ]);
}

// --- What the domain refuses ---

#[test]
fn what_the_domain_refuses_keeps_its_type() {
    let on_map = || Location::Component(ComponentId::new("map"));
    check(vec![
        (
            refused(&with_button(r#"action: "demo.nope""#)),
            "unknown action: `demo.nope` (not in the catalog)",
            invalid(
                Location::Template,
                InvalidCode::UnknownAction("demo.nope".into()),
            ),
        ),
        (
            refused(&with_button(r#"keys: "m", label: { es: "Mapa" }"#)),
            "`map` has a text by language without English; add `en`",
            invalid(
                on_map(),
                InvalidCode::MissingEnglish {
                    what: ByLanguage::Text,
                },
            ),
        ),
        // Checked with the button in its language, by the domain.
        (
            refused(&with_button(
                r#"keys: "m", languages: { es: { action: "app.open_folder:boss" } }"#,
            )),
            "invalid folder reference: boss (language `es`)",
            invalid(
                Location::Template,
                InvalidCode::InLanguage {
                    language: "es".into(),
                    code: Box::new(InvalidCode::InvalidFolderReference(
                        FolderId::new("boss").unwrap(),
                    )),
                },
            ),
        ),
    ]);
}

/// The code of an error of the domain, wherever it is said to be.
fn code_of(error: &TemplateError) -> &InvalidCode {
    match error {
        TemplateError::Invalid(invalid) => &invalid.code,
        other => panic!("not of the domain: {other:?}"),
    }
}

/// Where a page or a folder is said is not told here: only the message is.
#[test]
fn what_is_wrong_with_the_name_of_a_page_or_a_folder_keeps_its_type() {
    let named = |name: &str| {
        refused(&with_extra("").replace(
            "  - id: main\n",
            &format!("  - id: main\n    name: {name}\n"),
        ))
    };
    let without_english = named(r#"{ es: "Principal" }"#);
    let empty = named("\"\"");
    let folder = refused(&with_extra(
        "folders:\n  - id: raid\n    name: { es: \"Banda\" }\n    pages:\n      \
         - { id: p0, components: [{ id: b, position: { row: 0, col: 0 }, keys: m }] }\n",
    ));
    let empty_in_spanish = named(r#"{ en: "Main", es: "" }"#);

    assert_eq!(
        without_english.to_string(),
        "page `main` has a text by language without English; add `en`"
    );
    assert_eq!(
        folder.to_string(),
        "folder `raid` has a text by language without English; add `en`"
    );
    assert_eq!(
        empty.to_string(),
        "page `main` has an invalid name: it is empty"
    );
    assert_eq!(
        empty_in_spanish.to_string(),
        "page `main` has an invalid name: it is empty (language `es`)"
    );

    let text = InvalidCode::MissingEnglish {
        what: ByLanguage::Text,
    };
    assert_eq!(code_of(&without_english), &text);
    assert_eq!(code_of(&folder), &text);
    assert!(matches!(code_of(&empty), InvalidCode::InvalidName { .. }));
    let TemplateError::InLanguage { language, error } = &empty_in_spanish else {
        panic!("not in a language: {empty_in_spanish:?}");
    };
    assert_eq!(language, "es");
    assert!(matches!(code_of(error), InvalidCode::InvalidName { .. }));
}

// --- One inside another ---

#[test]
fn an_error_in_a_language() {
    let expected = || in_language("es", unknown_key("nokey"));
    let said = "unknown key name `nokey` in `nokey` (language `es`)";
    check(vec![
        // Apart, beside the keys, and in another gesture.
        (
            refused(&with_button(
                r#"keys: "m", languages: { es: { keys: "nokey" } }"#,
            )),
            said,
            expected(),
        ),
        (
            refused(&with_button(r#"keys: { en: "m", es: "nokey" }"#)),
            said,
            expected(),
        ),
        (
            refused(&with_button(
                r#"keys: "m", long_press: { keys: { en: "m", es: "nokey" } }"#,
            )),
            said,
            expected(),
        ),
    ]);
}

#[test]
fn an_error_in_a_step() {
    check(vec![
        (
            refused(&with_button(r#"steps: [{ keys: "m" }, { keys: "nokey" }]"#)),
            "`map` step 2: unknown key name `nokey` in `nokey`",
            in_step(2, unknown_key("nokey")),
        ),
        (
            refused(&with_button(r#"steps: [{ action: "demo.nope" }]"#)),
            "`map` step 1: unknown action: `demo.nope` (not in the catalog)",
            in_step(
                1,
                invalid(
                    Location::Template,
                    InvalidCode::UnknownAction("demo.nope".into()),
                ),
            ),
        ),
    ]);
}

#[test]
fn an_error_in_the_steps_of_a_language() {
    check(vec![
        (
            refused(&with_button(
                r#"keys: "m", languages: { es: { steps: [{ keys: "m" }, { keys: "nokey" }] } }"#,
            )),
            "`map` step 2: unknown key name `nokey` in `nokey` (language `es`)",
            in_language("es", in_step(2, unknown_key("nokey"))),
        ),
        // A rule of all of them, and not of one.
        (
            refused(&with_button(
                r#"keys: "m", languages: { es: { steps: [{ action: "app.quit" }] } }"#,
            )),
            "`map` cannot have `app.quit` in its steps (language `es`)",
            in_language(
                "es",
                invalid(
                    Location::Component(ComponentId::new("map")),
                    InvalidCode::NotAllowedInSteps { action: "app.quit" },
                ),
            ),
        ),
    ]);
}

#[test]
fn an_error_in_a_style() {
    let expected = || TemplateError::InStyle {
        id: "map".into(),
        error: Box::new(invalid(
            Location::Template,
            InvalidCode::UnknownToken("color.button.nope".into()),
        )),
    };
    let said = "invalid style on `map`: unknown theme token `color.button.nope`";
    check(vec![
        (
            refused(&with_button(
                r##"keys: "m", style: { color.button.nope: "#1e1e2e" }"##,
            )),
            said,
            expected(),
        ),
        // In the face of a button that shows something.
        (
            refused(&with_button(
                r##"keys: "m", show: { source: self.toggle, states: [{ value: "on", style: { color.button.nope: "#1e1e2e" } }] }"##,
            )),
            said,
            expected(),
        ),
    ]);
}

/// Its reader names a list at the root with a dot before.
#[test]
fn a_key_written_twice_in_a_list_keeps_its_path() {
    let error = refused("- { a: 1, a: 2 }\n");
    assert_eq!(
        error.to_string(),
        "invalid YAML: .[0]: duplicate key `a` at line 1 column 3"
    );
    assert!(
        matches!(&error, TemplateError::Repeated { key, at: Some((1, 3)), .. } if key == "a"),
        "{error:?}"
    );
}
