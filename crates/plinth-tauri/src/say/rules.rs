//! The rules of a template that no fixture of `tests/messages` breaks, in each
//! language, and the check that every rule is in one place or the other.

use std::collections::BTreeSet;
use std::path::Path;

use plinth_application::{TemplateError, ThemeProblem};
use plinth_domain::{
    AliasProblem, AppAction, ByLanguage, ComponentId, DeckId, FitArea, FolderId, Gesture,
    IdProblem, ImageKind, ImageMeasure, ImageUse, InvalidCode, Location, NameProblem, NamedPart,
    OpaqueReason, PageId, PathProblem, TemplateInvalid, TitleProblem, TokenKind, UnsupportedImage,
    ViewKey,
};
use plinth_infra::template_dir::TemplateDir;

use super::{ten, ReasonDto, UiLanguage};
use crate::panel::PANEL_SIZE;
use crate::templates::{check_template, no_folders, Refusal, TemplateRefusal};

/// A type of which every variant has to be said in each language.
pub(super) trait Named {
    /// All of them, by their names.
    const ALL: &'static [&'static str];
    fn name(&self) -> &'static str;
}

/// Writes [`Named`] from one list of the variants. One that is not in the list
/// does not compile, and one that is has to have a case.
macro_rules! named {
    ($($type:ident { $($variant:ident),* $(,)? })*) => {$(
        impl Named for $type {
            const ALL: &'static [&'static str] =
                &[$(concat!(stringify!($type), "::", stringify!($variant))),*];

            fn name(&self) -> &'static str {
                match self {
                    $($type::$variant { .. } => {
                        concat!(stringify!($type), "::", stringify!($variant))
                    })*
                }
            }
        }
    )*};
}
pub(super) use named;

named! {
    InvalidCode {
        UnknownAction,
        EmptyTemplate,
        DuplicateComponentId,
        InvalidPageId,
        DuplicatePageId,
        InvalidFolderId,
        DuplicateFolderId,
        InvalidName,
        InvalidTitle,
        EmptyKeySequence,
        MacroTooLong,
        InvalidChord,
        InvalidPageReference,
        InvalidFolderReference,
        FolderUnreachable,
        FolderWithoutExit,
        InvalidTokenPath,
        DuplicateToken,
        UnknownToken,
        TokenKindMismatch,
        TokenNotThemeable,
        TokenThemeOnly,
        TokenMustBeOpaque,
        InvalidAlias,
        UnknownTheme,
        TokenOutOfRange,
        InvalidFontFamily,
        CellsOverlap,
        ThemeDoesNotFit,
        InvalidImagePath,
        ImageTooLarge,
        ImageNotSupported,
        ImageFormatMismatch,
        TemplateAssetsTooLarge,
        UnknownImage,
        StyleTokenNotAllowed,
        NotAllowedInSidebar,
        LockCannotBeDisabled,
        SequenceTooLong,
        StepOutOfRange,
        HoldNeedsOneChord,
        TwoRunningActions,
        StopOnKeyWithoutHold,
        EveryTooShort,
        NotAllowedInLoop,
        RepeatWithGestures,
        SequenceEndsWithWait,
        SequenceTooSlow,
        NotAllowedInSteps,
        NotAllowedInGesture,
        OnlyTap,
        GestureTimeOutOfRange,
        BadLanguage,
        MissingEnglish,
        TwoWaysToTranslate,
        BadClockFormat,
        ParamNotForSource,
        ShowWithRunningAction,
        ShowOnPanelAction,
        NothingToDoOrShow,
        WidgetWithField,
        WidgetParamNotUnderstood,
        GestureWithoutTap,
        ToggleWithoutTap,
        RefreshNotForSource,
        LanguageAddsATap,
        StatesNotForSource,
        ConditionNotForSource,
        StateAddsATap,
        PanelActionInState,
        TapInPanelToggle,
        InState,
        InLanguage,
        UnsupportedFormat,
    }
    IdProblem { Empty, TooLong, BadStart, BadCharacter, Root, NoDeck }
    NameProblem { LineBreak, Empty, TooLong }
    TitleProblem { LineBreak, Empty, TooLong }
    AliasProblem { Unknown, OfAlias, OtherKind }
    PathProblem { Parent, TooManyParts, BadPart, Extension, Reserved }
    UnsupportedImage {
        Truncated,
        ZeroSize,
        PngFirstChunk,
        WebpFirstChunk,
        RiffSize,
        NotAKeyFrame,
        NoVp8lSignature,
        NoFrameHeader,
        UnsupportedJpeg,
        UnknownBlock,
        NoSvgNamespace,
        Undecodable,
    }
    ImageMeasure { Pixels, Bytes }
    ImageUse { ButtonImage, Icon, Background }
    TokenKind { Color, Dimension, Duration, FontWeight, Number, FontFamily }
    OpaqueReason { TextOrIcon, Surface }
    FitArea { PageHeight, PageWidth, SidebarHeight, SidebarWidth }
    ByLanguage { Text, Keys }
}

/// What no template can have: one is of a view as the transport writes it, and the
/// other, of a picture the user chooses, which `failures` says.
const NOT_OF_A_TEMPLATE: [&str; 2] = ["IdProblem::NoDeck", "UnsupportedImage::Undecodable"];

/// The names of `code` and of what it holds.
fn names_of(code: &InvalidCode) -> Vec<&'static str> {
    use InvalidCode::*;
    let mut names = vec![code.name()];
    if let InvalidPageId { reason, .. } | InvalidFolderId { reason, .. } = code {
        names.push(reason.name());
    } else if let InvalidName { reason } = code {
        names.push(reason.name());
    } else if let InvalidTitle { reason } = code {
        names.push(reason.name());
    } else if let InvalidAlias { reason, .. } = code {
        names.push(reason.name());
    } else if let InvalidImagePath { reason, .. } = code {
        names.push(reason.name());
    } else if let ImageNotSupported { reason, .. } = code {
        names.push(reason.name());
    } else if let ImageTooLarge { use_, measured, .. } = code {
        names.extend([use_.name(), measured.name()]);
    } else if let TokenKindMismatch { expected, .. } = code {
        names.push(expected.name());
    } else if let TokenMustBeOpaque { reason, .. } = code {
        names.push(reason.name());
    } else if let ThemeDoesNotFit { area, .. } = code {
        names.push(area.name());
    } else if let MissingEnglish { what } | TwoWaysToTranslate { what } = code {
        names.push(what.name());
    } else if let InState { code, .. } | InLanguage { code, .. } = code {
        names.extend(names_of(code));
    }
    names
}

/// The rule of the domain in `error`, if it is one, wherever it is.
fn rule_in(error: &TemplateError) -> Option<&TemplateInvalid> {
    if let TemplateError::Invalid(invalid) | TemplateError::Theme(ThemeProblem::Invalid(invalid)) =
        error
    {
        Some(invalid)
    } else if let TemplateError::InLanguage { error, .. }
    | TemplateError::InStep { error, .. }
    | TemplateError::InState { error, .. }
    | TemplateError::InStyle { error, .. } = error
    {
        rule_in(error)
    } else {
        None
    }
}

/// The names of all that the fixtures of `tests/messages` break: each has its
/// row in `tests/messages.rs`. What does not fit is not told there as a rule.
fn names_of_the_fixtures() -> BTreeSet<&'static str> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages");
    let fixtures = TemplateDir::new(folder);
    let mut names = BTreeSet::new();
    for name in fixtures.list().unwrap() {
        let package = fixtures.read(&name).unwrap();
        if let Err(Refusal::DidNotLoad(error)) = check_template(&package, PANEL_SIZE) {
            names.extend(
                rule_in(&error)
                    .into_iter()
                    .flat_map(|rule| names_of(&rule.code)),
            );
        }
    }
    names
}

fn page(id: &str) -> PageId {
    PageId::declared(id).unwrap()
}

fn folder(id: &str) -> FolderId {
    FolderId::new(id).unwrap()
}

/// `code` in the whole of the template.
fn alone(code: InvalidCode) -> TemplateInvalid {
    code.into()
}

/// `code` in the button `map`.
fn on_map(code: InvalidCode) -> TemplateInvalid {
    TemplateInvalid {
        at: Location::Component(ComponentId::new("map")),
        code,
    }
}

fn on_view(view: ViewKey, code: InvalidCode) -> TemplateInvalid {
    TemplateInvalid {
        at: Location::View(view),
        code,
    }
}

fn on_part(part: NamedPart, code: InvalidCode) -> TemplateInvalid {
    TemplateInvalid {
        at: Location::Named(Box::new(part)),
        code,
    }
}

type Row = (TemplateInvalid, &'static str, &'static str);

/// Ids, names and what one part of a template says of another.
fn ids_and_pages() -> Vec<Row> {
    use InvalidCode::*;
    let page_id = |id: &str, reason| {
        alone(InvalidPageId {
            id: id.into(),
            reason,
        })
    };
    let folder_id = |id: &str, reason| {
        alone(InvalidFolderId {
            id: id.into(),
            reason,
        })
    };
    let overlap = || CellsOverlap {
        a: "map".into(),
        b: "bag".into(),
    };
    let in_the_raid = || ViewKey::new(DeckId::Folder(folder("raid")), page("boss"));
    vec![
        (
            alone(EmptyTemplate),
            "the template has no pages",
            "la plantilla no tiene ninguna página",
        ),
        (
            page_id("", IdProblem::Empty),
            "`` is not a valid page id: it is empty",
            "`` no es válido como id de página: está vacío",
        ),
        (
            page_id("a_very_long_id", IdProblem::TooLong),
            "`a_very_long_id` is not a valid page id: it is longer than 64 characters",
            "`a_very_long_id` no es válido como id de página: tiene más de 64 caracteres",
        ),
        (
            page_id("ma-in", IdProblem::BadCharacter),
            "`ma-in` is not a valid page id: it may hold only lower-case letters, digits and _",
            "`ma-in` no es válido como id de página: solo puede tener letras minúsculas, cifras y `_`",
        ),
        (
            page_id("root", IdProblem::Root),
            "`root` is not a valid page id: it is `root`, which names the root deck",
            "`root` no es válido como id de página: Plinth lo reserva para la raíz de la plantilla",
        ),
        (
            folder_id("root", IdProblem::Root),
            "`root` is not a valid folder id: it is `root`, which names the root deck",
            "`root` no es válido como id de carpeta: Plinth lo reserva para la raíz de la plantilla",
        ),
        (
            on_view(
                ViewKey::root(page("main")),
                FolderWithoutExit(in_the_raid()),
            ),
            "page boss of folder raid has no way back: put `app.back`, `app.home` or \
             `app.go_to_page` on it or in the sidebar",
            "no se puede volver desde la página `boss` de la carpeta `raid`: pon `app.back`, \
             `app.home` o `app.go_to_page` en ella o en la barra lateral",
        ),
        (
            on_view(in_the_raid(), overlap()),
            "components `map` and `bag` share a cell on page boss of folder raid",
            "los botones `map` y `bag` comparten una celda en la página `boss` de la carpeta \
             `raid`",
        ),
        (
            alone(overlap()),
            "components `map` and `bag` share a cell",
            "los botones `map` y `bag` comparten una celda",
        ),
        (
            alone(UnsupportedFormat("2".into())),
            "format 2 is not supported",
            "Plinth no admite el formato 2",
        ),
        // Parts with a name, with what else can be wrong with them.
        (
            on_part(
                NamedPart::Page {
                    id: page("boss"),
                    folder: Some(folder("raid")),
                },
                MissingEnglish {
                    what: ByLanguage::Text,
                },
            ),
            "page `boss` of folder `raid` has a text by language without English; add `en`",
            "la página `boss` de la carpeta `raid` tiene un texto por idiomas sin el inglés; \
             añade `en`",
        ),
        (
            on_part(
                NamedPart::Folder(folder("raid")),
                TwoWaysToTranslate {
                    what: ByLanguage::Text,
                },
            ),
            "folder `raid` has `languages` and a text by language; write it one way",
            "la carpeta `raid` tiene `languages` y además un texto por idiomas; \
             usa solo una de las dos formas",
        ),
        (
            on_part(
                NamedPart::Folder(folder("raid")),
                BadLanguage {
                    language: "Es".into(),
                },
            ),
            "folder `raid` has the language `Es`; a language is written like `es`, `es-ES` or \
             `zh-Hans`",
            "la carpeta `raid` tiene el idioma `Es`; un idioma se escribe como `es`, `es-ES` o \
             `zh-Hans`",
        ),
        (
            alone(InvalidTitle {
                reason: TitleProblem::TooLong,
            }),
            "the template has an invalid title: it is longer than 40 characters",
            "el título de la plantilla no es válido: tiene más de 40 caracteres",
        ),
        (
            alone(InLanguage {
                language: "ja".into(),
                code: Box::new(InvalidTitle {
                    reason: TitleProblem::Empty,
                }),
            }),
            "the template has an invalid title: it is empty (language `ja`)",
            "el título de la plantilla no es válido: está vacío (idioma `ja`)",
        ),
    ]
}

fn keys_and_gestures() -> Vec<Row> {
    use InvalidCode::*;
    vec![
        (
            alone(EmptyKeySequence),
            "empty key sequence",
            "la secuencia de teclas está vacía",
        ),
        (
            alone(MacroTooLong { len: 17, max: 16 }),
            "macro too long: 17 steps, max 16",
            "la secuencia de teclas es demasiado larga: tiene 17 pasos, y como máximo puede \
             tener 16",
        ),
        (
            alone(InvalidChord { code: 42 }),
            "key 42 appears twice in a chord",
            "la tecla 42 está dos veces en una combinación",
        ),
        (
            on_map(SequenceTooLong { len: 17, max: 16 }),
            "`map` has 17 steps, more than 16",
            "`map` tiene 17 pasos, y como máximo puede tener 16",
        ),
        (
            on_map(StepOutOfRange {
                field: "wait_ms",
                ms: 3001,
            }),
            "`map` has `wait_ms: 3001`; it must be from 1 to 3000",
            "`map` tiene `wait_ms: 3001`; tiene que estar entre 1 y 3000",
        ),
        (
            alone(GestureTimeOutOfRange {
                field: "long_press_ms",
                ms: 200,
                min: 300,
                max: 1500,
            }),
            "`gestures` has `long_press_ms: 200`; it must be from 300 to 1500",
            "`gestures` tiene `long_press_ms: 200`; tiene que estar entre 300 y 1500",
        ),
        (
            on_map(NotAllowedInGesture {
                gesture: Gesture::DoubleTap,
                action: AppAction::ToggleMouseGuard,
            }),
            "`map` cannot have `app.toggle_mouse_guard` in its double_tap",
            "`map` no puede tener `app.toggle_mouse_guard` en su `double_tap`",
        ),
        (
            on_map(OnlyTap {
                gesture: Gesture::DoubleTap,
            }),
            "`map` takes only a tap, so it cannot have a double_tap",
            "`map` solo admite un toque, así que no puede tener `double_tap`",
        ),
        // One inside another, with the place of all of them only once.
        (
            on_map(InLanguage {
                language: "es".into(),
                code: Box::new(InState {
                    state: 2,
                    code: Box::new(NotAllowedInSidebar { field: "sublabel" }),
                }),
            }),
            "`map` is in the sidebar, which does not allow `sublabel` (state 2) (language `es`)",
            "`map` está en la barra lateral, que no admite `sublabel` (estado 2) (idioma `es`)",
        ),
    ]
}

fn theme() -> Vec<Row> {
    use InvalidCode::*;
    let alias = |reason| {
        alone(InvalidAlias {
            token: "color.button.border".into(),
            target: "color.text.muted".into(),
            reason,
        })
    };
    let does_not_fit = |area, needed, available| {
        alone(ThemeDoesNotFit {
            area,
            needed,
            available,
        })
    };
    vec![
        (
            alone(InvalidTokenPath("Color".into())),
            "invalid theme token path `Color`",
            "`Color` no es un nombre de token válido",
        ),
        (
            alone(DuplicateToken("size.button.min".into())),
            "theme token `size.button.min` is defined twice",
            "el token `size.button.min` está definido dos veces",
        ),
        (
            alone(TokenKindMismatch {
                token: "font.family.label".into(),
                expected: TokenKind::FontFamily,
            }),
            "theme token `font.family.label` expects a list of font names",
            "el valor del token `font.family.label` tiene que ser una lista de nombres de fuentes",
        ),
        (
            alone(TokenMustBeOpaque {
                token: "color.surface.base".into(),
                reason: OpaqueReason::Surface,
            }),
            "theme token `color.surface.base` is a background with nothing under it and must be \
             opaque, like \"#11121a\"",
            "el token `color.surface.base` es un fondo sin nada debajo y tiene que ser opaco, \
             como \"#11121a\"",
        ),
        (
            alias(AliasProblem::Unknown),
            "theme token `color.button.border` cannot be an alias of `color.text.muted`: \
             it is not a token of the catalog",
            "el token `color.button.border` no puede ser un alias de `color.text.muted`, \
             que no existe",
        ),
        (
            alias(AliasProblem::OfAlias),
            "theme token `color.button.border` cannot be an alias of `color.text.muted`: \
             it is an alias itself, and an alias names a token with a value",
            "el token `color.button.border` no puede ser un alias de `color.text.muted`, \
             que ya es un alias: tiene que serlo de un token con valor propio",
        ),
        (
            alias(AliasProblem::OtherKind),
            "theme token `color.button.border` cannot be an alias of `color.text.muted`: \
             it holds another type of value",
            "el token `color.button.border` no puede ser un alias de `color.text.muted`, \
             que tiene otro tipo de valor",
        ),
        (
            alone(UnknownTheme {
                name: "paper".into(),
                known: "default, neon".into(),
            }),
            "unknown theme `paper`; the themes are: default, neon",
            "no existe el tema `paper`; los temas son: default, neon",
        ),
        (
            alone(InvalidFontFamily("font.family.label".into())),
            "theme token `font.family.label` needs a non-empty list of plain font names",
            "el token `font.family.label` necesita una lista con al menos un nombre de fuente, \
             solo con letras, cifras, espacios y guiones",
        ),
        (
            does_not_fit(FitArea::PageHeight, 368, 300),
            "the theme does not fit the panel: page grid height needs 368px but only 300px are \
             available",
            "el tema no cabe en el panel: la cuadrícula de la página necesita 368 px de alto \
             y solo hay 300",
        ),
        (
            does_not_fit(FitArea::PageWidth, 800, 772),
            "the theme does not fit the panel: page grid width needs 800px but only 772px are \
             available",
            "el tema no cabe en el panel: la cuadrícula de la página necesita 800 px de ancho \
             y solo hay 772",
        ),
        (
            does_not_fit(FitArea::SidebarHeight, 320, 300),
            "the theme does not fit the panel: sidebar height needs 320px but only 300px are \
             available",
            "el tema no cabe en el panel: la barra lateral necesita 320 px de alto \
             y solo hay 300",
        ),
        (
            does_not_fit(FitArea::SidebarWidth, 44, 43),
            "the theme does not fit the panel: sidebar width needs 44px but only 43px are \
             available",
            "el tema no cabe en el panel: la barra lateral necesita 44 px de ancho \
             y solo hay 43",
        ),
    ]
}

fn images() -> Vec<Row> {
    use InvalidCode::*;
    let not_supported = |path: &str, reason| {
        alone(ImageNotSupported {
            path: path.into(),
            reason,
        })
    };
    vec![
        (
            alone(ImageTooLarge {
                path: "images/heavy.png".into(),
                use_: ImageUse::Icon,
                measured: ImageMeasure::Bytes(300_000),
                limit: ImageMeasure::Bytes(262_144),
            }),
            "`images/heavy.png` is too large for an icon: 300000 bytes > 262144 bytes",
            "`images/heavy.png` es demasiado grande para un icono: ocupa 300000 bytes \
             y el máximo son 262144",
        ),
        (
            alone(ImageTooLarge {
                path: "images/wide.png".into(),
                use_: ImageUse::Background,
                measured: ImageMeasure::Pixels {
                    width: 4096,
                    height: 600,
                },
                limit: ImageMeasure::Pixels {
                    width: 2048,
                    height: 2048,
                },
            }),
            "`images/wide.png` is too large for a background: 4096x600 > 2048x2048",
            "`images/wide.png` es demasiado grande para un fondo: mide 4096x600 y el máximo es \
             2048x2048",
        ),
        (
            not_supported("images/x.jpg", UnsupportedImage::NoFrameHeader),
            "`images/x.jpg` is not supported: no frame header",
            "Plinth no admite `images/x.jpg`: le falta la cabecera con su tamaño",
        ),
        (
            not_supported("images/x.gif", UnsupportedImage::UnknownBlock),
            "`images/x.gif` is not supported: unknown block",
            "Plinth no admite `images/x.gif`: tiene un bloque desconocido",
        ),
        (
            alone(ImageFormatMismatch {
                path: "images/x.jpg".into(),
                kind: ImageKind::Jpeg,
            }),
            "`images/x.jpg` is not a jpeg file",
            "`images/x.jpg` no es un archivo jpeg",
        ),
        (
            alone(TemplateAssetsTooLarge {
                files: 65,
                bytes: 4_485,
            }),
            "the template's images exceed 64 files or 16 MiB",
            "las imágenes de la plantilla pasan de 64 archivos o de 16 MiB",
        ),
        (
            alone(UnknownImage(3)),
            "image 3 is not one of the template's images",
            "la plantilla no tiene la imagen 3",
        ),
    ]
}

fn table() -> Vec<Row> {
    [ids_and_pages(), keys_and_gestures(), theme(), images()].concat()
}

/// The rule by itself, and what the card says of a template that breaks it: in
/// Spanish, with the English behind it.
#[test]
fn every_rule_is_said_in_each_language() {
    let mut wrong = Vec::new();
    for (invalid, english, spanish) in table() {
        let refusal = TemplateRefusal::of(
            &no_folders(),
            Some("raid.yaml"),
            Refusal::DidNotLoad(TemplateError::from(invalid.clone())),
        );
        for (language, message, original) in [
            (UiLanguage::English, english, None),
            (UiLanguage::Spanish, spanish, Some(english)),
        ] {
            let rule = language.catalogue().rule(&invalid);
            let card = refusal.reason(language);
            let expected = ReasonDto {
                message: message.into(),
                original: original.map(str::to_string),
            };
            if rule != message || card != expected {
                wrong.push(format!(
                    "{invalid:?}, {language:?}\n  rule: {rule:?}\n  card: {card:?}\n  \
                     not:  {expected:?}"
                ));
            }
        }
        wrong.extend(ten::problems(english, spanish, |its| its.rule(&invalid)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A rule nobody has read in another language is not known to be said well.
#[test]
fn every_rule_has_a_case() {
    let mut with_a_case = names_of_the_fixtures();
    for (invalid, _, _) in table() {
        with_a_case.extend(names_of(&invalid.code));
    }
    let without: Vec<&str> = [
        InvalidCode::ALL,
        IdProblem::ALL,
        NameProblem::ALL,
        TitleProblem::ALL,
        AliasProblem::ALL,
        PathProblem::ALL,
        UnsupportedImage::ALL,
        ImageMeasure::ALL,
        ImageUse::ALL,
        TokenKind::ALL,
        OpaqueReason::ALL,
        FitArea::ALL,
        ByLanguage::ALL,
    ]
    .concat()
    .into_iter()
    .filter(|name| !with_a_case.contains(name) && !NOT_OF_A_TEMPLATE.contains(name))
    .collect();
    assert!(
        without.is_empty(),
        "add a fixture to `tests/messages`, or a row here, of: {without:#?}"
    );
}
