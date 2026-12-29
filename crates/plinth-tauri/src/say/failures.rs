//! Why something failed while Plinth is used, for the person who sees it. What
//! the system says of it goes after, as it says it.

use plinth_application::ports::{InputError, LaunchError, StoreError};
use plinth_infra::launchers::LaunchersFileError;

/// One of those reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure<'a> {
    /// A launcher did not open.
    Launch(&'a LaunchError),
    /// The keys of a button were not sent.
    Press(&'a InputError),
    /// The application `name` has a template already.
    AlreadyThere { name: &'a str },
    /// The file `file` is not one of a program.
    NotAProgram { file: &'a str },
    /// The Explorer of Windows cannot have a template.
    ExplorerRefused,
    /// A file Plinth keeps was not read or written.
    Store(&'a StoreError),
    /// The launchers of the user cannot be used, so none is shown.
    LaunchersIgnored(&'a LaunchersFileError),
    /// Only of use to who looks for a fault: it is said as it is.
    Technical(&'a str),
}

#[cfg(test)]
mod tests {
    use plinth_application::ports::StoreProblem;
    use plinth_domain::{LauncherName, ScanCode};

    use super::super::{Label, UiLanguage};
    use super::*;

    fn launcher(name: &str) -> LauncherName {
        LauncherName::new(name).unwrap()
    }

    fn say(language: UiLanguage, failure: &Failure<'_>) -> String {
        language
            .catalogue()
            .expect("it has its texts")
            .failure(failure)
    }

    /// Checks what each of `table` is, in English and in Spanish, and tells
    /// all that are not as they should at once.
    fn check(table: &[(Failure<'_>, &str, &str)]) {
        let mut wrong = Vec::new();
        for (failure, english, spanish) in table {
            for (language, expected) in [
                (UiLanguage::English, english),
                (UiLanguage::Spanish, spanish),
            ] {
                let said = say(language, failure);
                if said != *expected {
                    wrong.push(format!("{failure:?}\n  said: {said}\n  not:  {expected}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_launcher_that_does_not_open_is_said_in_each_language() {
        let hidden = LaunchError::NotShown(launcher("discord"));
        let gone = LaunchError::NotOpened {
            name: launcher("chrome"),
            why: "The system cannot find the file specified. (0x80070002)".into(),
        };
        check(&[
            (
                Failure::Launch(&hidden),
                "no launcher `discord` is shown",
                "`discord` no está entre los programas que se muestran",
            ),
            (
                Failure::Launch(&gone),
                "chrome could not be opened: \
                 The system cannot find the file specified. (0x80070002)",
                "No se pudo abrir chrome: \
                 The system cannot find the file specified. (0x80070002)",
            ),
        ]);
    }

    #[test]
    fn a_key_that_is_not_accepted_is_said_in_each_language() {
        let no_key = InputError::NoKey {
            code: ScanCode::new(200),
        };
        let refused = InputError::Refused { sent: 1, total: 4 };
        let system = InputError::System("the input layer is gone".into());
        check(&[
            (
                Failure::Press(&no_key),
                "Windows did not accept the key: scancode 200 has no Windows key: \
                 Plinth does not know how to send it",
                "Windows no aceptó la tecla: el código 200 no es de ninguna tecla de Windows \
                 y Plinth no sabe enviarlo",
            ),
            (
                Failure::Press(&refused),
                "Windows did not accept the key: SendInput delivered 1 of 4 events",
                "Windows no aceptó la tecla: SendInput entregó 1 de 4 eventos",
            ),
            (
                Failure::Press(&system),
                "Windows did not accept the key: the input layer is gone",
                "Windows no aceptó la tecla: the input layer is gone",
            ),
        ]);
    }

    #[test]
    fn a_program_that_cannot_have_a_template_is_said_in_each_language() {
        check(&[
            (
                Failure::AlreadyThere { name: "The game" },
                "`The game` is already in the list",
                "`The game` ya está en la lista",
            ),
            (
                Failure::NotAProgram { file: "notes.txt" },
                "`notes.txt` is not a program",
                "`notes.txt` no es un programa",
            ),
            (
                Failure::ExplorerRefused,
                "Windows Explorer cannot have a template",
                "El Explorador de Windows no puede tener una plantilla",
            ),
        ]);
    }

    #[test]
    fn a_file_that_is_not_read_or_written_is_said_in_each_language() {
        let of = |file, problem| StoreError { file, problem };
        let unreadable = of(
            "applications.json",
            StoreProblem::Unreadable("Access is denied. (os error 5)".into()),
        );
        let not_valid = of(
            "applications.json",
            StoreProblem::NotValid("expected value at line 1 column 1".into()),
        );
        let no_program = of(
            "applications.json",
            StoreProblem::NoProgram { name: "Map".into() },
        );
        let not_written = of(
            "prefs.json",
            StoreProblem::NotWritten("Access is denied. (os error 5)".into()),
        );
        check(&[
            (
                Failure::Store(&unreadable),
                "applications.json cannot be read: Access is denied. (os error 5)",
                "No se pudo leer applications.json: Access is denied. (os error 5)",
            ),
            (
                Failure::Store(&not_valid),
                "applications.json is not valid: expected value at line 1 column 1",
                "applications.json no es válido: expected value at line 1 column 1",
            ),
            (
                Failure::Store(&no_program),
                "applications.json is not valid: `Map` has no program",
                "applications.json no es válido: `Map` no tiene programa",
            ),
            (
                Failure::Store(&not_written),
                "prefs.json could not be written: Access is denied. (os error 5)",
                "No se pudo escribir prefs.json: Access is denied. (os error 5)",
            ),
        ]);
    }

    /// Every way the launchers of the user can be wrong.
    fn launchers_errors() -> [LaunchersFileError; 5] {
        [
            LaunchersFileError::Unreadable("Access is denied. (os error 5)".into()),
            LaunchersFileError::NotValid("expected value at line 1 column 1".into()),
            LaunchersFileError::BadName {
                name: "Discord".into(),
            },
            LaunchersFileError::Twice {
                name: launcher("notes"),
            },
            LaunchersFileError::EmptyTarget {
                name: launcher("steam"),
            },
        ]
    }

    #[test]
    fn launchers_that_are_ignored_are_said_in_each_language() {
        let [unreadable, not_valid, bad_name, twice, empty] = launchers_errors();
        check(&[
            (
                Failure::LaunchersIgnored(&unreadable),
                "launchers.json cannot be read: Access is denied. (os error 5). \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "No se pudo leer launchers.json: Access is denied. (os error 5). \
                 No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&not_valid),
                "launchers.json is not valid: expected value at line 1 column 1. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json no es válido: expected value at line 1 column 1. \
                 No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&bad_name),
                "launchers.json: `Discord` is not a launcher name: 1 to 32 lower-case letters, \
                 digits, `_` or `-`, starting with a letter or a digit. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json: `Discord` no es un nombre válido: de 1 a 32 letras minúsculas, \
                 cifras, `_` o `-`, empezando por una letra o una cifra. \
                 No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&twice),
                "launchers.json: the launcher `notes` is there twice. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json: el programa `notes` está dos veces. \
                 No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&empty),
                "launchers.json: the launcher `steam` has an empty target. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json: el programa `steam` tiene el destino vacío. \
                 No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
        ]);
    }

    #[test]
    fn who_mends_the_launchers_is_sent_to_the_item_the_menu_has() {
        for language in UiLanguage::ALL {
            let Some(catalogue) = language.catalogue() else {
                continue;
            };
            let item = catalogue.label(&Label::ReloadTemplates);
            for error in &launchers_errors() {
                let said = catalogue.failure(&Failure::LaunchersIgnored(error));
                assert!(said.contains(&item), "{language:?}, `{item}`: {said}");
            }
        }
    }

    #[test]
    fn a_technical_reason_is_said_as_it_is() {
        let why = "action `demo.x` has no key bound to it";
        check(&[(Failure::Technical(why), why, why)]);
    }
}
