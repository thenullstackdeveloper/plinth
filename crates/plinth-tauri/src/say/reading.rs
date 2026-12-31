//! Why the file of a template was not read, for who writes it: in the language
//! of Plinth, with the words in English behind it, which are the ones to look
//! for and to ask with.

use serde::Serialize;

/// Why something failed, as a page gets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReasonDto {
    /// In the language of Plinth.
    pub message: String,
    /// The same in English, when `message` is not.
    pub original: Option<String>,
}

/// Said once: there is no other text of it.
impl From<String> for ReasonDto {
    fn from(message: String) -> Self {
        Self {
            message,
            original: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use plinth_application::{
        IconProblem, ImageProblem, KeyProblem, ReadProblem, ShapeProblem, ShapeType, TemplateError,
        ThemeProblem, VersionProblem,
    };
    use plinth_domain::{InvalidCode, TemplateInvalid};

    use super::super::ten;
    use super::super::{Failure, UiLanguage};
    use super::*;
    use crate::templates::{no_folders, Refusal, TemplateRefusal};

    /// The template `raid`, which did not load for `error`.
    fn refused(error: &TemplateError) -> TemplateRefusal {
        TemplateRefusal::of(
            &no_folders(),
            Some("raid.yaml"),
            Refusal::DidNotLoad(error.clone()),
        )
    }

    fn reason(message: &str, original: Option<&str>) -> ReasonDto {
        ReasonDto {
            message: message.into(),
            original: original.map(str::to_string),
        }
    }

    /// Checks what the card says of each error of `table`, in English and in
    /// Spanish, and tells all that are not as they should at once. In English
    /// it is said once; in Spanish, with the English behind it.
    fn check(table: &[(TemplateError, &str, &str)]) {
        let mut wrong = Vec::new();
        for (error, english, spanish) in table {
            for (language, expected) in [
                (UiLanguage::English, reason(english, None)),
                (UiLanguage::Spanish, reason(spanish, Some(english))),
            ] {
                let said = refused(error).reason(language);
                if said != expected {
                    wrong.push(format!("{error:?}\n  said: {said:?}\n  not:  {expected:?}"));
                }
            }
            wrong.extend(ten::problems(english, spanish, |its| {
                its.template_error(error)
            }));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn unknown_key() -> TemplateError {
        TemplateError::Keys(KeyProblem::UnknownName {
            name: "nokey".into(),
            text: "ctrl+nokey".into(),
        })
    }

    fn unknown_token() -> Box<TemplateInvalid> {
        Box::new(InvalidCode::UnknownToken("color.button.nope".into()).into())
    }

    fn in_step(error: TemplateError) -> TemplateError {
        TemplateError::InStep {
            id: "map".into(),
            step: 2,
            error: Box::new(error),
        }
    }

    fn in_state(error: TemplateError) -> TemplateError {
        TemplateError::InState {
            state: 1,
            error: Box::new(error),
        }
    }

    fn in_style(error: TemplateError) -> TemplateError {
        TemplateError::InStyle {
            id: "map".into(),
            error: Box::new(error),
        }
    }

    #[test]
    fn a_file_that_is_not_read_is_said_in_each_language() {
        let denied = || "Access is denied. (os error 5)".to_string();
        check(&[
            (
                TemplateError::Read(ReadProblem::System {
                    path: "raid.yaml".into(),
                    detail: denied(),
                }),
                "`raid.yaml`: Access is denied. (os error 5)",
                "no se pudo leer `raid.yaml`: Access is denied. (os error 5)",
            ),
            (
                TemplateError::Read(ReadProblem::Unreadable {
                    reference: "raid.yaml".into(),
                    detail: denied(),
                }),
                "could not read `raid.yaml`: Access is denied. (os error 5)",
                "no se pudo leer `raid.yaml`: Access is denied. (os error 5)",
            ),
            (
                TemplateError::Read(ReadProblem::NotAName {
                    name: "a b.txt".into(),
                }),
                "`a b.txt` is not a template file name",
                "`a b.txt` no es un nombre de archivo de plantilla",
            ),
            (
                TemplateError::Read(ReadProblem::NotAFolder {
                    name: "raid/".into(),
                }),
                "`raid/` is not a folder with a template.yaml file",
                "`raid/` no es una carpeta con un archivo template.yaml",
            ),
            (
                TemplateError::Read(ReadProblem::NotAKey { key: "raid".into() }),
                "`raid` is not a template key",
                "`raid` no es la clave de ninguna plantilla",
            ),
        ]);
    }

    /// Where it is, if its reader knows, and what the reader says of it only
    /// in the original.
    #[test]
    fn a_file_badly_written_is_said_with_its_place() {
        let detail = "did not find expected ',' or '}' at line 6 column 1";
        let repeated = |path: &str, at| TemplateError::Repeated {
            path: path.into(),
            key: "label".into(),
            at,
        };
        check(&[
            (
                TemplateError::Yaml {
                    at: Some((6, 1)),
                    detail: detail.into(),
                },
                "invalid YAML: did not find expected ',' or '}' at line 6 column 1",
                "el archivo no es YAML válido: hay un error en la línea 6, columna 1",
            ),
            (
                TemplateError::Yaml {
                    at: None,
                    detail: "EOF while parsing a value".into(),
                },
                "invalid YAML: EOF while parsing a value",
                "el archivo no es YAML válido",
            ),
            (
                repeated("pages[0]", Some((5, 9))),
                "invalid YAML: pages[0]: duplicate key `label` at line 5 column 9",
                "la clave `label` está dos veces en `pages[0]`, que empieza en la línea 5, columna 9",
            ),
            (
                repeated("pages[0]", None),
                "invalid YAML: pages[0]: duplicate key `label`",
                "la clave `label` está dos veces en `pages[0]`",
            ),
            (
                repeated("", Some((2, 1))),
                "invalid YAML: duplicate key `label` at line 2 column 1",
                "la clave `label` está dos veces en la raíz de la plantilla, \
                 que empieza en la línea 2, columna 1",
            ),
            (
                repeated("", None),
                "invalid YAML: duplicate key `label`",
                "la clave `label` está dos veces en la raíz de la plantilla",
            ),
        ]);
    }

    #[test]
    fn a_version_or_a_field_is_said_in_each_language() {
        check(&[
            (
                TemplateError::Version(VersionProblem::NotQuoted),
                r#"`schema_version` must be quoted, like "1.0""#,
                r#"`schema_version` tiene que ir entre comillas, como "1.0""#,
            ),
            (
                TemplateError::Version(VersionProblem::NotSupported {
                    version: "2".into(),
                }),
                "format 2 is not supported",
                "Plinth no admite el formato 2",
            ),
            (
                TemplateError::Missing {
                    field: "metadata".into(),
                },
                "missing `metadata`",
                "falta `metadata`",
            ),
            (
                TemplateError::Number {
                    field: "row".into(),
                },
                "invalid numeric field `row`",
                "el campo numérico `row` no es válido",
            ),
        ]);
    }

    /// What the checker says is only in the original. The place of the whole
    /// template is an empty pointer, which says nothing to a person.
    #[test]
    fn a_shape_is_said_in_each_language() {
        use ShapeProblem::*;
        let at_a_place = "the template does not satisfy the schema at `/pages/0`: boom";
        let at_the_root = "the template does not satisfy the schema at ``: boom";
        let table: Vec<_> = [
            (
                "/pages/0",
                Missing { field: "id".into() },
                "falta `id` en `/pages/0`",
            ),
            (
                "",
                Missing { field: "id".into() },
                "falta `id` en la raíz de la plantilla",
            ),
            (
                "/pages/0",
                NotAllowed {
                    fields: vec!["glow".into()],
                },
                "en `/pages/0` hay un campo desconocido: `glow`",
            ),
            (
                "",
                NotAllowed {
                    fields: vec!["glow".into(), "shine".into()],
                },
                "en la raíz de la plantilla hay campos desconocidos: `glow`, `shine`",
            ),
            (
                "/pages/0",
                NotOneOf {
                    value: "\"red\"".into(),
                    options: vec!["\"accent\"".into(), "\"danger\"".into()],
                },
                r#""red" no es válido en `/pages/0`; las opciones son "accent", "danger""#,
            ),
            (
                "/pages/0",
                OutOfRange,
                "el valor de `/pages/0` está fuera del rango permitido",
            ),
            (
                "/pages/0",
                BadPattern {
                    value: "\"Es\"".into(),
                },
                r#""Es" no tiene el formato que se espera en `/pages/0`"#,
            ),
            (
                "/pages/0",
                Other("boom".into()),
                "lo que hay en `/pages/0` no es válido",
            ),
            ("", Other("boom".into()), "la plantilla no es válida"),
        ]
        .into_iter()
        .map(|(at, problem, spanish)| {
            let error = TemplateError::Shape {
                at: at.into(),
                problem,
                said: "boom".into(),
            };
            let english = if at.is_empty() {
                at_the_root
            } else {
                at_a_place
            };
            (error, english, spanish)
        })
        .collect();
        check(&table);
    }

    #[test]
    fn a_wrong_type_is_said_by_the_names_of_the_types() {
        use ShapeType::*;
        let english = "the template does not satisfy the schema at `/pages`: boom";
        let wrong = |at: &str, expected: &[ShapeType]| TemplateError::Shape {
            at: at.into(),
            problem: ShapeProblem::WrongType {
                expected: expected.to_vec(),
            },
            said: "boom".into(),
        };
        let one = |of, spanish| (wrong("/pages", &[of]), english, spanish);
        check(&[
            one(Null, "`/pages` tiene que ser de tipo nulo"),
            one(Boolean, "`/pages` tiene que ser de tipo booleano"),
            one(Integer, "`/pages` tiene que ser de tipo número entero"),
            one(Number, "`/pages` tiene que ser de tipo número"),
            one(Text, "`/pages` tiene que ser de tipo texto"),
            one(List, "`/pages` tiene que ser de tipo lista"),
            one(Map, "`/pages` tiene que ser de tipo mapa"),
            (
                wrong("/pages", &[Text, Map]),
                english,
                "`/pages` tiene que ser de uno de estos tipos: texto, mapa",
            ),
            (
                wrong("", &[Map]),
                "the template does not satisfy the schema at ``: boom",
                "la plantilla tiene que ser de tipo mapa",
            ),
        ]);
    }

    #[test]
    fn a_step_of_keys_is_said_in_each_language() {
        check(&[
            (
                unknown_key(),
                "unknown key name `nokey` in `ctrl+nokey`",
                "en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla",
            ),
            (
                TemplateError::Keys(KeyProblem::NotAModifier {
                    name: "a".into(),
                    text: "a+b".into(),
                }),
                "`a` in `a+b` is not a modifier (shift, ctrl, alt, win)",
                "en `a+b`, `a` no es un modificador (shift, ctrl, alt, win)",
            ),
            (
                TemplateError::Keys(KeyProblem::Twice {
                    text: "shift+shift+1".into(),
                    code: 42,
                }),
                "`shift+shift+1`: key 42 appears twice in a chord",
                "en `shift+shift+1`, la tecla 42 está dos veces",
            ),
        ]);
    }

    #[test]
    fn an_image_that_is_not_read_is_said_in_each_language() {
        let path = || "images/x.png".to_string();
        check(&[
            (
                TemplateError::Image(ImageProblem::SingleFile),
                "a single-file template cannot reference images; \
                 put it in a folder with template.yaml",
                "una plantilla de un solo archivo no puede usar imágenes; \
                 ponla en una carpeta con template.yaml",
            ),
            (
                TemplateError::Image(ImageProblem::LeavesTheFolder { path: path() }),
                "`images/x.png` leaves the template folder",
                "`images/x.png` se sale de la carpeta de la plantilla",
            ),
            (
                TemplateError::Image(ImageProblem::Unreadable {
                    path: path(),
                    detail: "Access is denied. (os error 5)".into(),
                }),
                "`images/x.png` could not be read: Access is denied. (os error 5)",
                "no se pudo leer `images/x.png`: Access is denied. (os error 5)",
            ),
            (
                TemplateError::Image(ImageProblem::NotARegularFile { path: path() }),
                "`images/x.png` is not a regular file",
                "`images/x.png` no es un archivo normal",
            ),
            (
                TemplateError::Image(ImageProblem::TooLarge {
                    path: path(),
                    bytes: 262_145,
                    max: 262_144,
                }),
                "`images/x.png` is too large: 262145 bytes > 262144 bytes",
                "`images/x.png` es demasiado grande: ocupa 262145 bytes y el máximo son 262144",
            ),
            (
                TemplateError::Image(ImageProblem::Grew {
                    path: path(),
                    max: 1024,
                }),
                "`images/x.png` is larger than 1024 bytes",
                "`images/x.png` ocupa más de 1024 bytes",
            ),
        ]);
    }

    #[test]
    fn the_name_of_an_icon_is_said_in_each_language() {
        check(&[
            (
                TemplateError::Icon(IconProblem::OutOfPlace {
                    name: "lucide:map".into(),
                }),
                "`lucide:map` is an icon of Plinth: it goes in `icon`",
                "`lucide:map` es un icono de Plinth: va en `icon`",
            ),
            (
                TemplateError::Icon(IconProblem::NoFolder {
                    name: "game:backpack".into(),
                }),
                "`game:backpack` needs its folder, as in `game:delapouite/backpack`",
                "a `game:backpack` le falta su carpeta, como en `game:delapouite/backpack`",
            ),
            (
                TemplateError::Icon(IconProblem::Malformed {
                    name: "lucide:Map".into(),
                }),
                "`lucide:Map` is not an icon name: \
                 it is `lucide:<name>` or `game:<folder>/<name>`",
                "`lucide:Map` no es un nombre de icono: \
                 se escribe `lucide:<nombre>` o `game:<carpeta>/<nombre>`",
            ),
            (
                TemplateError::Icon(IconProblem::Unknown {
                    name: "lucide:mapp".into(),
                }),
                "`lucide:mapp` is not an icon Plinth has",
                "Plinth no tiene ningún icono `lucide:mapp`",
            ),
        ]);
    }

    #[test]
    fn a_theme_badly_written_is_said_in_each_language() {
        check(&[
            (
                TemplateError::Theme(ThemeProblem::NoValue {
                    token: "color.button.border".into(),
                }),
                "invalid theme: `color.button.border` has no value; a colour must be quoted, \
                 like \"#1e1e2e\", because an unquoted # starts a YAML comment",
                "el tema no es válido: `color.button.border` no tiene valor; un color va entre \
                 comillas, como \"#1e1e2e\", porque en YAML una # sin comillas empieza un \
                 comentario",
            ),
            (
                TemplateError::Theme(ThemeProblem::BaseNotAName),
                "invalid theme: `base` must be the name of a theme",
                "el tema no es válido: `base` tiene que ser el nombre de un tema",
            ),
            (
                TemplateError::Theme(ThemeProblem::NotANameOrAMap),
                "invalid theme: `theme` must be a theme's name or a map",
                "el tema no es válido: `theme` tiene que ser el nombre de un tema o un mapa",
            ),
        ]);
    }

    /// The one inside is in Spanish too, and the original is the whole.
    #[test]
    fn an_error_inside_another_is_said_with_where_it_is_in_each_language() {
        check(&[
            (
                unknown_key().in_language("es"),
                "unknown key name `nokey` in `ctrl+nokey` (language `es`)",
                "en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla (idioma `es`)",
            ),
            (
                in_step(unknown_key()),
                "`map` step 2: unknown key name `nokey` in `ctrl+nokey`",
                "paso 2 de `map`: en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla",
            ),
            (
                in_style(TemplateError::Theme(ThemeProblem::BaseNotAName)),
                "invalid style on `map`: invalid theme: `base` must be the name of a theme",
                "el estilo de `map` no es válido: el tema no es válido: \
                 `base` tiene que ser el nombre de un tema",
            ),
            (
                in_state(in_step(unknown_key())),
                "`map` step 2: unknown key name `nokey` in `ctrl+nokey` (state 1)",
                "paso 2 de `map`: en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla \
                 (estado 1)",
            ),
            (
                in_step(unknown_key()).in_language("es"),
                "`map` step 2: unknown key name `nokey` in `ctrl+nokey` (language `es`)",
                "paso 2 de `map`: en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla \
                 (idioma `es`)",
            ),
        ]);
    }

    /// The rules have more cases in `tests/messages.rs` and in `rules.rs`.
    #[test]
    fn a_rule_is_said_in_each_language_wherever_it_is() {
        let rule = || TemplateError::Invalid(unknown_token());
        check(&[
            (
                rule(),
                "unknown theme token `color.button.nope`",
                "no existe el token `color.button.nope`",
            ),
            (
                TemplateError::Theme(ThemeProblem::Invalid(unknown_token())),
                "invalid theme: unknown theme token `color.button.nope`",
                "el tema no es válido: no existe el token `color.button.nope`",
            ),
            (
                rule().in_language("es"),
                "unknown theme token `color.button.nope` (language `es`)",
                "no existe el token `color.button.nope` (idioma `es`)",
            ),
            (
                in_step(rule()),
                "`map` step 2: unknown theme token `color.button.nope`",
                "paso 2 de `map`: no existe el token `color.button.nope`",
            ),
            (
                in_style(rule()).in_language("es"),
                "invalid style on `map`: unknown theme token `color.button.nope` (language `es`)",
                "el estilo de `map` no es válido: no existe el token `color.button.nope` \
                 (idioma `es`)",
            ),
        ]);
    }

    /// Only who changes Plinth sees it: there is no other text to put in the
    /// original, not even when its place is in Spanish.
    #[test]
    fn what_only_who_changes_plinth_sees_is_said_once_in_each_language() {
        let tokens = || {
            TemplateError::Theme(ThemeProblem::Tokens {
                theme: Some("neon".into()),
                at: Some("color.button".into()),
                detail: "boom".into(),
            })
        };
        let unexpected = || TemplateError::Unexpected("a page has no `components`".into());
        for (error, english, spanish) in [
            (
                tokens(),
                "invalid design tokens in theme `neon` at `color.button`: boom",
                "invalid design tokens in theme `neon` at `color.button`: boom",
            ),
            (
                unexpected(),
                "a page has no `components`",
                "a page has no `components`",
            ),
            (
                in_step(unexpected()),
                "`map` step 2: a page has no `components`",
                "paso 2 de `map`: a page has no `components`",
            ),
        ] {
            for (language, said) in [
                (UiLanguage::English, english),
                (UiLanguage::Spanish, spanish),
            ] {
                assert_eq!(
                    refused(&error).reason(language),
                    reason(said, None),
                    "{error:?}, {language:?}"
                );
            }
        }
    }

    /// At the foot of Plinth settings the template is named, but not in the
    /// original, which is only what is wrong with it.
    #[test]
    fn a_template_refused_in_the_settings_is_told_with_its_original() {
        let refusal = refused(&unknown_key());
        assert_eq!(
            UiLanguage::Spanish.reason(&Failure::Template(&refusal)),
            reason(
                "`raid` no se cargó: en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla",
                Some("unknown key name `nokey` in `ctrl+nokey`"),
            )
        );
        assert_eq!(
            UiLanguage::English.reason(&Failure::Template(&refusal)),
            reason(
                "`raid` did not load: unknown key name `nokey` in `ctrl+nokey`",
                None,
            )
        );
        // So is a rule.
        let refusal = refused(&TemplateError::Invalid(unknown_token()));
        assert_eq!(
            UiLanguage::Spanish.reason(&Failure::Template(&refusal)),
            reason(
                "`raid` no se cargó: no existe el token `color.button.nope`",
                Some("unknown theme token `color.button.nope`"),
            )
        );
    }

    #[test]
    fn a_reason_is_sent_with_its_original_or_null() {
        assert_eq!(
            serde_json::to_string(&reason("vaya", Some("boom"))).unwrap(),
            r#"{"message":"vaya","original":"boom"}"#
        );
        assert_eq!(
            serde_json::to_string(&reason("boom", None)).unwrap(),
            r#"{"message":"boom","original":null}"#
        );
    }
}
