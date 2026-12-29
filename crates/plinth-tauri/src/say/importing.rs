//! What is said of a Stream Deck profile, in each language: why it cannot be
//! imported, and why something of it was left out or changed.

use std::collections::BTreeSet;

use plinth_application::{KeyProblem, TemplateError};
use plinth_domain::{ImageKind, ImageMeasure, ImageUse, InvalidCode, UnsupportedImage};
use plinth_infra::streamdeck::{
    ImageRejection, NoteReason, ProfileError, ReportOnly, StepsProblem,
};

use super::rules::{named, Named};
use super::{ten, Catalogue, UiLanguage};

named! {
    NoteReason {
        Plugin,
        Unsupported,
        UnknownKey,
        ExtraHotkeys,
        CmdBecameCtrl,
        DefaultPageIgnored,
        EmptyPage,
        Dial,
        OrphanFolder,
        GoToMissing,
        StepsDontFit,
        ToggleSecondKey,
        ImageRejected,
        ImageLimit,
        NotAWindowsTarget,
    }
    StepsProblem {
        UnreadableAction,
        UnknownKey,
        NotSendable,
        UnreadableWait,
        OtherAction,
        NoKeys,
        Rule,
    }
    ImageRejection { NotInTheProfile, UnknownFormat, Rule }
    ProfileError {
        NotAProfile,
        Version,
        OutsideFolder,
        TooManyFiles,
        TooLarge,
        FileTooLarge,
        BadFile,
        NothingToImport,
    }
}

/// What is wrong in what each language says of the cases of `table`, all at
/// once: nothing when each says its own.
fn check<Case: std::fmt::Debug>(
    table: &[(Case, &str, &str)],
    say: impl Fn(&dyn Catalogue, &Case) -> String,
) {
    let mut wrong = Vec::new();
    for (case, english, spanish) in table {
        for (language, expected) in [
            (UiLanguage::English, english),
            (UiLanguage::Spanish, spanish),
        ] {
            let said = say(language.catalogue(), case);
            if said != *expected {
                wrong.push(format!("{case:?}\n  said: {said}\n  not:  {expected}"));
            }
        }
        wrong.extend(ten::problems(english, spanish, |its| say(its, case)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Checks that `said` names every one of `T`.
fn all_said<T: Named>(said: impl Iterator<Item = &'static str>) {
    let said: BTreeSet<&str> = said.collect();
    let all: BTreeSet<&str> = T::ALL.iter().copied().collect();
    assert_eq!(said, all);
}

fn steps(why: StepsProblem) -> NoteReason {
    NoteReason::StepsDontFit { why }
}

fn image(why: ImageRejection) -> NoteReason {
    NoteReason::ImageRejected { why }
}

/// Every reason of a note, in English, as `import-report.json` has it, and in
/// Spanish.
fn notes() -> Vec<(NoteReason, &'static str, &'static str)> {
    let path = || "Images/KEY.png".to_string();
    vec![
        (
            NoteReason::Plugin {
                plugin: "Weather".into(),
                action: "com.example.weather.now".into(),
            },
            "An action of the plugin Weather (com.example.weather.now): \
             Plinth does not run plugins.",
            "Es una acción del plugin Weather (com.example.weather.now): \
             Plinth no ejecuta plugins.",
        ),
        (
            NoteReason::Unsupported {
                action: "com.elgato.streamdeck.system.text".into(),
            },
            "A Stream Deck action Plinth cannot translate yet \
             (com.elgato.streamdeck.system.text).",
            "Es una acción de Stream Deck que Plinth todavía no sabe traducir \
             (com.elgato.streamdeck.system.text).",
        ),
        (
            NoteReason::UnknownKey { qt: 1234, vk: 255 },
            "A key Plinth does not know (Qt key 1234, virtual key 255).",
            "Plinth no conoce esta tecla (tecla de Qt 1234, tecla virtual 255).",
        ),
        (
            NoteReason::ExtraHotkeys,
            "It had more than one key combination: only the first is kept.",
            "Tenía más de una combinación de teclas: solo se conserva la primera.",
        ),
        (
            NoteReason::CmdBecameCtrl {
                original: "cmd+c".into(),
            },
            "Its Cmd became Ctrl (it was cmd+c): a shortcut of a macOS app may do something \
             else here.",
            "Su Cmd ahora es Ctrl (era cmd+c): un atajo de una aplicación de macOS puede hacer \
             otra cosa aquí.",
        ),
        (
            NoteReason::DefaultPageIgnored,
            "The profile's default page is not imported.",
            "La página predeterminada del perfil no se importa.",
        ),
        (
            NoteReason::EmptyPage,
            "The page had nothing Plinth can import, so it is left out.",
            "La página no tenía nada que Plinth pueda importar, así que se queda fuera.",
        ),
        (
            NoteReason::Dial,
            "Dials and touch strips are not imported.",
            "Los diales y las tiras táctiles no se importan.",
        ),
        (
            NoteReason::OrphanFolder,
            "No key of the template opens this folder, so it is left out.",
            "Ningún botón de la plantilla abre esta carpeta, así que se queda fuera.",
        ),
        (
            NoteReason::GoToMissing { index: 9 },
            "It went to page 9, which the template does not have.",
            "Iba a la página 9, que la plantilla no tiene.",
        ),
        (
            NoteReason::ToggleSecondKey,
            "Its second state pressed another key: both states press the first one.",
            "Su segundo estado pulsaba otra tecla: los dos estados pulsan la primera.",
        ),
        (
            NoteReason::ImageLimit,
            "Its image is left out: the template's images would exceed 64 files or 16 MiB.",
            "Su imagen se queda fuera: con ella, las imágenes de la plantilla pasarían de \
             64 archivos o de 16 MiB.",
        ),
        (
            NoteReason::NotAWindowsTarget {
                target: "/Applications/Notes.app".into(),
            },
            "It opens `/Applications/Notes.app`, and a launcher opens only a web link or a \
             program on a Windows drive, without arguments.",
            "Abre `/Applications/Notes.app`, y una plantilla solo puede abrir un enlace web o un \
             programa de una unidad de Windows, sin argumentos.",
        ),
        (
            steps(StepsProblem::UnreadableAction),
            "Its multi action does not fit in a button's steps: \
             it has an action Plinth cannot read.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene una acción que Plinth no puede leer.",
        ),
        (
            steps(StepsProblem::UnknownKey { qt: 1234, vk: 255 }),
            "Its multi action does not fit in a button's steps: \
             it has a shortcut whose key Plinth does not know (Qt key 1234, virtual key 255).",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene un atajo con una tecla que Plinth no conoce \
             (tecla de Qt 1234, tecla virtual 255).",
        ),
        (
            steps(StepsProblem::NotSendable(TemplateError::Keys(
                KeyProblem::UnknownName {
                    name: "nokey".into(),
                    text: "ctrl+nokey".into(),
                },
            ))),
            "Its multi action does not fit in a button's steps: \
             it has a shortcut Plinth cannot send (unknown key name `nokey` in `ctrl+nokey`).",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene un atajo que Plinth no puede enviar \
             (en `ctrl+nokey`, `nokey` no es el nombre de ninguna tecla).",
        ),
        (
            steps(StepsProblem::UnreadableWait),
            "Its multi action does not fit in a button's steps: \
             it has a wait Plinth cannot read.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene una espera que Plinth no puede leer.",
        ),
        (
            steps(StepsProblem::OtherAction {
                action: "com.elgato.streamdeck.page.next".into(),
            }),
            "Its multi action does not fit in a button's steps: \
             it has an action that is not a shortcut or a wait (com.elgato.streamdeck.page.next).",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene una acción que no es un atajo ni una espera (com.elgato.streamdeck.page.next).",
        ),
        (
            steps(StepsProblem::NoKeys),
            "Its multi action does not fit in a button's steps: it sends no keys.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: no envía ninguna tecla.",
        ),
        (
            steps(StepsProblem::Rule(InvalidCode::SequenceTooLong {
                len: 17,
                max: 16,
            })),
            "Its multi action does not fit in a button's steps: it has 17 steps, more than 16.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene 17 pasos, y como máximo puede tener 16.",
        ),
        (
            steps(StepsProblem::Rule(InvalidCode::StepOutOfRange {
                field: "wait_ms",
                ms: 11_300,
            })),
            "Its multi action does not fit in a button's steps: \
             it has `wait_ms: 11300`; it must be from 1 to 3000.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tiene `wait_ms: 11300`; tiene que estar entre 1 y 3000.",
        ),
        (
            steps(StepsProblem::Rule(InvalidCode::SequenceTooSlow {
                ms: 3140,
                max: 3000,
            })),
            "Its multi action does not fit in a button's steps: \
             it takes 3140 ms, more than the 3000 ms a press may take.",
            "Su acción múltiple no se puede pasar a los pasos de un botón: \
             tarda 3140 ms, más de los 3000 ms que puede durar una pulsación.",
        ),
        (
            image(ImageRejection::NotInTheProfile { path: path() }),
            "Its image is left out: `Images/KEY.png` is not in the profile.",
            "Su imagen se queda fuera: `Images/KEY.png` no está en el perfil.",
        ),
        (
            image(ImageRejection::UnknownFormat { path: path() }),
            "Its image is left out: \
             `Images/KEY.png` is not a PNG, WebP, JPEG, GIF or SVG file.",
            "Su imagen se queda fuera: \
             `Images/KEY.png` no es un archivo PNG, WebP, JPEG, GIF ni SVG.",
        ),
        (
            image(ImageRejection::Rule(InvalidCode::ImageNotSupported {
                path: path(),
                reason: UnsupportedImage::Truncated,
            })),
            "Its image is left out: `Images/KEY.png` is not supported: truncated.",
            "Su imagen se queda fuera: \
             Plinth no admite `Images/KEY.png`: el archivo está incompleto.",
        ),
        (
            image(ImageRejection::Rule(InvalidCode::ImageFormatMismatch {
                path: path(),
                kind: ImageKind::Png,
            })),
            "Its image is left out: `Images/KEY.png` is not a png file.",
            "Su imagen se queda fuera: `Images/KEY.png` no es un archivo png.",
        ),
        (
            image(ImageRejection::Rule(InvalidCode::ImageTooLarge {
                path: path(),
                use_: ImageUse::ButtonImage,
                measured: ImageMeasure::Pixels {
                    width: 2000,
                    height: 1500,
                },
                limit: ImageMeasure::Pixels {
                    width: 1024,
                    height: 1024,
                },
            })),
            "Its image is left out: \
             `Images/KEY.png` is too large for a button image: 2000x1500 > 1024x1024.",
            "Su imagen se queda fuera: \
             `Images/KEY.png` es demasiado grande para la imagen de un botón: \
             mide 2000x1500 y el máximo es 1024x1024.",
        ),
    ]
}

#[test]
fn every_note_is_said_in_each_language() {
    check(&notes(), |catalogue, reason| catalogue.note(reason));
}

#[test]
fn no_reason_of_a_note_is_without_its_case() {
    let notes = notes();
    all_said::<NoteReason>(notes.iter().map(|(reason, ..)| reason.name()));
    all_said::<StepsProblem>(notes.iter().filter_map(|(reason, ..)| {
        if let NoteReason::StepsDontFit { why } = reason {
            Some(why.name())
        } else {
            None
        }
    }));
    all_said::<ImageRejection>(notes.iter().filter_map(|(reason, ..)| {
        if let NoteReason::ImageRejected { why } = reason {
            Some(why.name())
        } else {
            None
        }
    }));
}

/// The report takes its words from the reason itself, whatever Plinth speaks.
#[test]
fn a_note_of_the_report_is_what_the_window_says_in_english() {
    for (reason, english, _) in notes() {
        assert_eq!(reason.to_string(), english);
    }
}

#[test]
fn a_profile_that_cannot_be_imported_is_said_in_each_language() {
    let table = [
        (
            ProfileError::NotAProfile,
            "`x.streamDeckProfile` is not a Stream Deck profile",
            "`x.streamDeckProfile` no es un perfil de Stream Deck",
        ),
        (
            ProfileError::Version("1.0".into()),
            "`x.streamDeckProfile` is a Stream Deck profile of version 1.0, which Plinth cannot \
             import yet",
            "`x.streamDeckProfile` es un perfil de Stream Deck de la versión 1.0, que Plinth \
             todavía no puede importar",
        ),
        (
            ProfileError::OutsideFolder,
            "`x.streamDeckProfile` has a file outside its folder",
            "`x.streamDeckProfile` tiene un archivo fuera de su carpeta",
        ),
        (
            ProfileError::TooManyFiles,
            "`x.streamDeckProfile` has too many files",
            "`x.streamDeckProfile` tiene demasiados archivos",
        ),
        (
            ProfileError::TooLarge,
            "`x.streamDeckProfile` is too large to import",
            "`x.streamDeckProfile` es demasiado grande para importarlo",
        ),
        (
            ProfileError::FileTooLarge,
            "`x.streamDeckProfile` has a file too large to import",
            "`x.streamDeckProfile` tiene un archivo demasiado grande para importarlo",
        ),
        (
            ProfileError::BadFile {
                path: "manifest.json".into(),
                why: "expected value at line 1 column 1".into(),
            },
            "`x.streamDeckProfile` has a file Plinth cannot read, `manifest.json`: \
             expected value at line 1 column 1",
            "`x.streamDeckProfile` tiene un archivo que Plinth no puede leer, `manifest.json`: \
             expected value at line 1 column 1",
        ),
        (
            ProfileError::NothingToImport {
                report: ReportOnly {
                    profile: "x".into(),
                    folder_name: "x".into(),
                    notes: Vec::new(),
                    report_json: String::new(),
                },
            },
            "`x.streamDeckProfile` has nothing Plinth can import",
            "`x.streamDeckProfile` no tiene nada que Plinth pueda importar",
        ),
    ];
    all_said::<ProfileError>(table.iter().map(|(error, ..)| error.name()));
    check(&table, |catalogue, error| {
        catalogue.profile_error("x.streamDeckProfile", error)
    });
}
