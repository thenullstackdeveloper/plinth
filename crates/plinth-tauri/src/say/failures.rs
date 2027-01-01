//! Why something failed while Plinth is used, for the person who sees it. What
//! the system says of it goes after, as it says it.

use plinth_application::ports::{InputError, LaunchError, StoreError};
use plinth_application::{EditError, PictureProblem, WidgetError};
use plinth_infra::launchers::LaunchersFileError;

use super::UiLanguage;
use crate::import::{ImportError, NotWritten};
use crate::library::LibraryError;
use crate::templates::{Refusal, TemplateRefusal};

/// One of those reasons.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// A template cannot be on the panel.
    Template(&'a TemplateRefusal),
    /// The pages of the template `name` are too large for a device: too wide, if
    /// `across`, or too high. It is true wherever the sidebar goes.
    PageOnADevice {
        name: &'a str,
        across: bool,
        needed: u32,
        available: u32,
    },
    /// The template `name` was not opened to change it, or what was changed
    /// of it not saved.
    Edit { name: &'a str, error: &'a EditError },
    /// Something was not done to the whole template `name`.
    Library {
        name: &'a str,
        error: &'a LibraryError,
    },
    /// A Stream Deck profile cannot be imported.
    Import(&'a ImportError),
    /// Something of an import was not written.
    NotWritten(&'a NotWritten),
    /// The dialog that asks for a file broke.
    DialogBroke(&'a str),
    /// The window of an import has none to show.
    NoImport,
    /// The profile of the file `file` has nothing Plinth can import.
    NothingToImport { file: &'a str },
    /// A picture was not put on a button.
    Picture(&'a PictureProblem),
    /// A plugin failed three times in a row, this being the last, so it is off.
    /// Its name is told already, and what its program said is for the log.
    PluginStopped(&'a WidgetError),
    /// Only of use to who looks for a fault: it is said as it is.
    Technical(&'a str),
}

/// What the log says of `refusal`, always in English and with the words of
/// who writes templates. `ui/scripts/measure.mjs` reads it.
pub fn log_line(refusal: &TemplateRefusal) -> String {
    let said = match &refusal.why {
        Refusal::Gone | Refusal::Locked => {
            // By the name of this line, and not by its title.
            let untitled = TemplateRefusal {
                title: None,
                ..refusal.clone()
            };
            UiLanguage::English.explain(&Failure::Template(&untitled))
        }
        Refusal::DoesNotFit(error) => error.to_string(),
        Refusal::DidNotLoad(error) => error.to_string(),
    };
    format!("plinth: `{}` did not load: {said}", refusal.name)
}

#[cfg(test)]
mod tests {
    use plinth_application::ports::StoreProblem;
    use plinth_application::{
        BinError, GameKeybindProvider, KeyProblem, ReadProblem, TemplateError,
    };
    use plinth_domain::{
        FitArea, ImageMeasure, ImageUse, InvalidCode, LauncherName, Location, PageId, ScanCode,
        TemplateInvalid, TitleProblem, UnsupportedImage, ViewKey,
    };
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_fs::FsTemplateSource;
    use plinth_infra::template_head::Titles;

    use super::super::{ten, Label, ReasonDto};
    use super::*;
    use crate::panel::{StartupError, PANEL_SIZE};

    fn launcher(name: &str) -> LauncherName {
        LauncherName::new(name).unwrap()
    }

    fn say(language: UiLanguage, failure: &Failure<'_>) -> String {
        language.catalogue().failure(failure)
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
            wrong.extend(ten::problems(english, spanish, |its| its.failure(failure)));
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
                "`discord` no está entre los programas y enlaces que se muestran",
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
    fn why_a_change_is_not_saved_is_said_in_each_language() {
        let edit = |error| Failure::Edit {
            name: "raid",
            error,
        };
        let map = "map".to_string();
        let (no_name, no_action) = (EditError::NoName(map.clone()), EditError::NoAction(map));
        let denied = EditError::System("`raid.yaml`: Access is denied. (os error 5)".into());
        let table = [
            (
                edit(&EditError::Shortcuts),
                "`raid` uses YAML shortcuts, the signs & and *. \
                 It can only be edited by hand, in its file.",
                "`raid` usa atajos de YAML, los signos & y *. \
                 Solo se puede cambiar a mano, en su archivo.",
            ),
            (
                edit(&EditError::Unreadable),
                "The way `raid` is written can only be changed by hand, in its file.",
                "La forma en que está escrita `raid` solo se puede cambiar a mano, en su archivo.",
            ),
            (
                edit(&EditError::Changed),
                "The file of `raid` changed since you opened it, so nothing was saved.",
                "El archivo de `raid` ha cambiado desde que lo abriste, \
                 así que no se ha guardado nada.",
            ),
            (
                edit(&EditError::NotWhatWasAsked),
                "This change cannot be written without touching something else in the file. \
                 Nothing was saved: make it by hand.",
                "Este cambio no se puede escribir sin tocar algo más del archivo. \
                 No se ha guardado nada: hazlo a mano.",
            ),
            (
                edit(&EditError::OriginalGone),
                "Plinth no longer has what this goes back to, so something would be missing. \
                 Nothing was saved: discard the changes.",
                "Plinth ya no tiene lo que había antes, así que faltaría algo. \
                 No se ha guardado nada: descarta los cambios.",
            ),
            (
                edit(&no_name),
                "The button needs a name.",
                "Falta el nombre del botón.",
            ),
            (
                edit(&no_action),
                "Choose what the button does.",
                "Falta elegir qué hace el botón.",
            ),
            (
                edit(&denied),
                "Nothing was saved: `raid.yaml`: Access is denied. (os error 5)",
                "No se ha guardado nada: `raid.yaml`: Access is denied. (os error 5)",
            ),
        ];
        check(&table);
    }

    #[test]
    fn why_a_whole_template_is_left_as_it_is_is_said_in_each_language() {
        let of = |error| Failure::Library {
            name: "raid",
            error,
        };
        let denied = || "Access is denied. (os error 5)".to_string();
        let not_written = LibraryError::Edit(EditError::System(format!("`raid 2`: {}", denied())));
        let taken = LibraryError::TitleTaken("Mist".into());
        let not_expected = LibraryError::Read(TemplateError::Unexpected("0x80070005".into()));
        let not_binned = LibraryError::Bin(BinError("The disk is full. (0x80070070)".into()));
        let not_read = LibraryError::Read(TemplateError::Read(ReadProblem::System {
            path: "raid.yaml".into(),
            detail: denied(),
        }));
        check(&[
            (
                of(&LibraryError::NotListed),
                "`raid` is no longer in its folder",
                "`raid` ya no está en su carpeta",
            ),
            (
                of(&LibraryError::Builtin),
                "`raid` comes with Plinth, so it does not change: \
                 duplicate it and change the copy.",
                "`raid` viene con Plinth y no se cambia: duplícala y cambia la copia.",
            ),
            (
                of(&not_written),
                "Nothing was saved: `raid 2`: Access is denied. (os error 5)",
                "No se ha guardado nada: `raid 2`: Access is denied. (os error 5)",
            ),
            (
                of(&not_read),
                "`raid` could not be copied: \
                 `raid.yaml`: Access is denied. (os error 5)",
                "No se pudo copiar `raid`: \
                 no se pudo leer `raid.yaml`: Access is denied. (os error 5)",
            ),
            (
                of(&taken),
                "Another of your templates is already called `Mist`.",
                "Otra de tus plantillas ya se llama `Mist`.",
            ),
            (
                of(&LibraryError::BadTitle(TitleProblem::Empty)),
                "The title is empty.",
                "El título está vacío.",
            ),
            (
                of(&LibraryError::BadTitle(TitleProblem::TooLong)),
                "The title is longer than 40 characters.",
                "El título tiene más de 40 caracteres.",
            ),
            (
                of(&LibraryError::BadTitle(TitleProblem::LineBreak)),
                "The title has a line break.",
                "El título tiene un salto de línea.",
            ),
            (
                of(&LibraryError::Edit(EditError::Shortcuts)),
                "`raid` uses YAML shortcuts, the signs & and *. \
                 It can only be edited by hand, in its file.",
                "`raid` usa atajos de YAML, los signos & y *. \
                 Solo se puede cambiar a mano, en su archivo.",
            ),
            (
                of(&LibraryError::Locked),
                "`raid` is on the panel, which is locked: unlock it to delete it.",
                "`raid` está en el panel, que está bloqueado: desbloquéalo para borrarla.",
            ),
            (
                of(&not_binned),
                "`raid` could not be deleted: The disk is full. (0x80070070)",
                "No se pudo borrar `raid`: The disk is full. (0x80070070)",
            ),
            // What no language has words for, so all that is left is of each one.
            (
                of(&not_expected),
                "`raid` could not be copied: 0x80070005",
                "No se pudo copiar `raid`: 0x80070005",
            ),
        ]);

        // What its file says has its original in English, as in any other reason.
        let reason = UiLanguage::Spanish.reason(&of(&not_read));
        assert_eq!(
            reason.original.as_deref(),
            Some("`raid.yaml`: Access is denied. (os error 5)")
        );
        assert_eq!(UiLanguage::Spanish.reason(&of(&not_written)).original, None);
        assert_eq!(UiLanguage::English.reason(&of(&not_read)).original, None);
    }

    /// The bin of Windows gives a number and no words for one that is open
    /// somewhere else, which is why most are not deleted.
    #[test]
    fn a_number_alone_is_said_with_what_to_do() {
        let error = LibraryError::Bin(BinError("0x80270028".into()));
        check(&[(
            Failure::Library {
                name: "raid",
                error: &error,
            },
            "`raid` could not be deleted. Another program may have it open: \
             close it and try again. (0x80270028)",
            "No se pudo borrar `raid`. Puede que otro programa la tenga abierta: \
             ciérralo y vuelve a intentarlo. (0x80270028)",
        )]);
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
                 No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&not_valid),
                "launchers.json is not valid: expected value at line 1 column 1. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json no es válido: expected value at line 1 column 1. \
                 No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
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
                 No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&twice),
                "launchers.json: the launcher `notes` is there twice. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json: `notes` está dos veces. \
                 No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
            (
                Failure::LaunchersIgnored(&empty),
                "launchers.json: the launcher `steam` has an empty target. \
                 No launcher is shown until it is mended and you pick Reload templates \
                 in the tray.",
                "launchers.json: `steam` tiene el destino vacío. \
                 No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
            ),
        ]);
    }

    #[test]
    fn who_mends_the_launchers_is_sent_to_the_item_the_menu_has() {
        for language in UiLanguage::ALL {
            let catalogue = language.catalogue();
            let item = catalogue.label(&Label::ReloadTemplates);
            for error in &launchers_errors() {
                let said = catalogue.failure(&Failure::LaunchersIgnored(error));
                assert!(said.contains(&item), "{language:?}, `{item}`: {said}");
            }
        }
    }

    /// Why the template `yaml` does not fit the window of the panel, as the
    /// check of its size says it.
    fn too_large(yaml: &str) -> Refusal {
        let error = FsTemplateSource::new(StaticKeybindProvider::demo().catalog())
            .unwrap()
            .load_str(yaml)
            .expect("it loads")
            .check_fit(PANEL_SIZE)
            .expect_err("it does not fit");
        Refusal::DoesNotFit(Box::new(error))
    }

    /// Pages 800px wide, next to a sidebar that leaves them 772.
    fn too_wide() -> Refusal {
        too_large(include_str!("../../tests/messages/fit-page-width.yaml"))
    }

    /// No template that loads has a sidebar this narrow: the format does not
    /// let it. The check of the size has the case all the same.
    fn sidebar_too_narrow() -> Refusal {
        Refusal::DoesNotFit(Box::new(TemplateInvalid::from(
            InvalidCode::ThemeDoesNotFit {
                area: FitArea::SidebarWidth,
                needed: 44,
                available: 43,
            },
        )))
    }

    const SHARED_CELL: &str = "components `a` and `b` share a cell on page main";
    const SHARED_CELL_IN_SPANISH: &str =
        "los botones `a` y `b` comparten una celda en la página `main`";

    fn did_not_load() -> Refusal {
        let shared_cell = TemplateInvalid {
            at: Location::View(ViewKey::root(PageId::declared("main").unwrap())),
            code: InvalidCode::CellsOverlap {
                a: "a".into(),
                b: "b".into(),
            },
        };
        Refusal::DidNotLoad(TemplateError::Invalid(Box::new(shared_cell)))
    }

    fn refusal(name: &str, why: Refusal) -> TemplateRefusal {
        TemplateRefusal {
            name: name.into(),
            title: None,
            why,
        }
    }

    /// Every way a template cannot be on the panel, in English and Spanish.
    fn template_refusals() -> [(TemplateRefusal, &'static str, &'static str); 7] {
        [
            (
                refusal("gone", Refusal::Gone),
                "`gone` is no longer in its folder",
                "`gone` ya no está en su carpeta",
            ),
            (
                refusal("raid", Refusal::Locked),
                "The panel is locked: unlock it to change its template",
                "El panel está bloqueado: desbloquéalo para cambiar su plantilla",
            ),
            (
                refusal("wide", too_wide()),
                "`wide` does not fit this display: its buttons need 800 pixels of width, \
                 and there are 772 next to the sidebar",
                "`wide` no cabe en esta pantalla: sus botones necesitan 800 píxeles de ancho \
                 y junto a la barra lateral hay 772",
            ),
            (
                refusal(
                    "tall",
                    too_large(include_str!("../../tests/messages/fit-page-height.yaml")),
                ),
                "`tall` does not fit this display: its buttons need 368 pixels of height, \
                 and the panel has 300",
                "`tall` no cabe en esta pantalla: sus botones necesitan 368 píxeles de alto \
                 y el panel tiene 300",
            ),
            (
                refusal(
                    "full/",
                    too_large(include_str!("../../tests/messages/fit-sidebar-height.yaml")),
                ),
                "`full/` does not fit this display: its sidebar needs 320 pixels of height, \
                 and the panel has 300",
                "`full/` no cabe en esta pantalla: su barra lateral necesita 320 píxeles de alto \
                 y el panel tiene 300",
            ),
            (
                refusal("narrow", sidebar_too_narrow()),
                "The sidebar of `narrow` is too narrow: its buttons need 44 pixels of width, \
                 and there are 43",
                "La barra lateral de `narrow` es demasiado estrecha: sus botones necesitan \
                 44 píxeles de ancho y hay 43",
            ),
            (
                refusal("broken", did_not_load()),
                "`broken` did not load: components `a` and `b` share a cell on page main",
                "`broken` no se cargó: los botones `a` y `b` comparten una celda en la página `main`",
            ),
        ]
    }

    #[test]
    fn a_template_that_cannot_be_on_the_panel_is_said_in_each_language() {
        let refusals = template_refusals();
        let table = refusals
            .each_ref()
            .map(|(refusal, english, spanish)| (Failure::Template(refusal), *english, *spanish));
        check(&table);
    }

    /// On a device the sidebar may be under the page, not next to it. What is not of
    /// a page is said as on the panel of this computer.
    #[test]
    fn a_template_that_does_not_fit_a_device_says_nothing_of_a_side() {
        check(&[
            (
                Failure::PageOnADevice {
                    name: "wide",
                    across: true,
                    needed: 512,
                    available: 480,
                },
                "`wide` does not fit this display: its buttons need 512 pixels of width, \
                 and they have 480",
                "`wide` no cabe en esta pantalla: sus botones necesitan 512 píxeles de ancho \
                 y tienen 480",
            ),
            (
                Failure::PageOnADevice {
                    name: "tall",
                    across: false,
                    needed: 728,
                    available: 700,
                },
                "`tall` does not fit this display: its buttons need 728 pixels of height, \
                 and they have 700",
                "`tall` no cabe en esta pantalla: sus botones necesitan 728 píxeles de alto \
                 y tienen 700",
            ),
        ]);
        let wide = refusal("wide", too_wide());
        for language in UiLanguage::ALL {
            let on_a_device = wide.reason_on_a_device(language);
            assert_ne!(on_a_device, wide.reason(language), "{language:?}");
            for number in ["800", "772"] {
                assert!(on_a_device.message.contains(number), "{on_a_device:?}");
            }
            for (other, ..) in template_refusals() {
                if matches!(&*other.name, "wide" | "tall") {
                    continue;
                }
                assert_eq!(
                    other.reason_on_a_device(language),
                    other.reason(language),
                    "{language:?}: {other:?}"
                );
            }
        }
    }

    /// People know a template by its title, in the language of what is said; the
    /// log goes on with the name `measure.mjs` looks for.
    #[test]
    fn a_template_with_a_title_is_said_by_it_and_not_in_the_log() {
        let entries = [("en", "Mist"), ("es", "Niebla")];
        let entries = entries.map(|(tag, title)| (tag.to_string(), title.into()));
        for (title, [english, spanish]) in [
            (Titles::One("V Rising".into()), ["V Rising", "V Rising"]),
            (
                Titles::ByLanguage(entries.into_iter().collect()),
                ["Mist", "Niebla"],
            ),
        ] {
            let refusal = |why| TemplateRefusal {
                title: Some(Box::new(title.clone())),
                ..refusal("raid/", why)
            };
            let (gone, wide) = (refusal(Refusal::Gone), refusal(too_wide()));
            let explain = |language: UiLanguage, refusal| {
                // As it gets to who sees it.
                language.explain(&Failure::Template(refusal))
            };
            assert_eq!(
                explain(UiLanguage::English, &gone),
                format!("`{english}` is no longer in its folder")
            );
            assert_eq!(
                explain(UiLanguage::Spanish, &gone),
                format!("`{spanish}` ya no está en su carpeta")
            );
            let said = explain(UiLanguage::Spanish, &wide);
            let does_not_fit = format!("`{spanish}` no cabe en esta pantalla");
            assert!(said.starts_with(&does_not_fit), "{said}");
            for refusal in [gone, wide, refusal(did_not_load())] {
                let line = log_line(&refusal);
                assert!(line.starts_with("plinth: `raid/` did not load: "), "{line}");
                assert!(!line.contains(english), "{line}");
                assert!(read_by_measure(&line).is_some(), "{line}");
                let card = StartupError::from(refusal);
                assert_eq!(card.card(UiLanguage::English).name, english);
                assert_eq!(card.card(UiLanguage::Spanish).name, spanish);
            }
        }
    }

    /// A template whose size cannot be told is not said to be too large.
    #[test]
    fn a_size_that_cannot_be_told_is_not_said_to_be_too_large() {
        let unknown = refusal(
            "odd",
            Refusal::DoesNotFit(Box::new(
                InvalidCode::UnknownToken("size.page.gap".into()).into(),
            )),
        );
        for (language, rule, too_large) in [
            (
                UiLanguage::English,
                "unknown theme token `size.page.gap`",
                "does not fit",
            ),
            (
                UiLanguage::Spanish,
                "no existe el token `size.page.gap`",
                "no cabe",
            ),
        ] {
            let said = say(language, &Failure::Template(&unknown));
            assert!(said.contains("`odd`"), "{said}");
            assert!(said.contains(rule), "{said}");
            assert!(!said.contains(too_large), "{said}");
        }
    }

    /// The title of the card says already that the template did not load, so
    /// under it there is only the reason.
    #[test]
    fn the_card_of_a_template_tells_its_reason_in_each_language() {
        for (refusal, english, spanish) in template_refusals() {
            let only_reason = matches!(refusal.why, Refusal::DidNotLoad(_));
            let name = refusal.name.to_string();
            let error = StartupError::from(refusal);
            for (language, whole, shared_cell) in [
                (UiLanguage::English, english, SHARED_CELL),
                (UiLanguage::Spanish, spanish, SHARED_CELL_IN_SPANISH),
            ] {
                let card = error.card(language);
                assert_eq!(card.name, name, "{language:?}");
                let expected = if only_reason { shared_cell } else { whole };
                assert_eq!(card.message, expected, "{language:?}");
            }
        }
    }

    /// What `measure.mjs` takes from a line of the log, by its pattern:
    /// `^plinth: (`.*` did not load: .*)$`.
    fn read_by_measure(line: &str) -> Option<&str> {
        let refusal = line.strip_prefix("plinth: ")?;
        let (name, _) = refusal.split_once("` did not load: ")?;
        (name.starts_with('`') && !line.contains('\n')).then_some(refusal)
    }

    #[test]
    fn the_log_stays_in_english() {
        let measure = include_str!("../../../../ui/scripts/measure.mjs");
        assert!(
            measure.contains("/^plinth: (`.*` did not load: .*)$/m"),
            "the pattern of measure.mjs is another: change `read_by_measure` with it"
        );
        // For who writes templates: what is too large, by its name.
        for (refusal, expected) in [
            (
                refusal("gone", Refusal::Gone),
                "`gone` did not load: `gone` is no longer in its folder",
            ),
            (
                refusal("raid", Refusal::Locked),
                "`raid` did not load: The panel is locked: unlock it to change its template",
            ),
            (
                refusal("wide", too_wide()),
                "`wide` did not load: the theme does not fit the panel: \
                 page grid width needs 800px but only 772px are available",
            ),
            (
                refusal("broken", did_not_load()),
                "`broken` did not load: components `a` and `b` share a cell on page main",
            ),
        ] {
            let line = log_line(&refusal);
            assert_eq!(read_by_measure(&line), Some(expected), "{line}");
        }
    }

    /// Whatever kind of error it is, who is told of it in English and the log
    /// have the same words, with nothing before them.
    #[test]
    fn a_template_that_did_not_load_is_told_with_the_words_of_its_error() {
        let key = TemplateError::Keys(KeyProblem::UnknownName {
            name: "nokey".into(),
            text: "nokey".into(),
        });
        let in_step = TemplateError::InStep {
            id: "map".into(),
            step: 2,
            error: Box::new(key),
        };
        for (error, reason) in [
            (
                TemplateError::Number {
                    field: "row".into(),
                },
                "invalid numeric field `row`",
            ),
            (
                TemplateError::InLanguage {
                    language: "es".into(),
                    error: Box::new(in_step),
                },
                "`map` step 2: unknown key name `nokey` in `nokey` (language `es`)",
            ),
        ] {
            let why = Refusal::DidNotLoad(error);
            assert_eq!(why.to_string(), reason);
            let refused = refusal("raid", why);
            assert_eq!(
                refused.reason(UiLanguage::English),
                ReasonDto {
                    message: reason.into(),
                    original: None,
                }
            );
            let line = format!("`raid` did not load: {reason}");
            assert_eq!(
                UiLanguage::English.explain(&Failure::Template(&refused)),
                line
            );
            assert_eq!(log_line(&refused), format!("plinth: {line}"));
        }
    }

    #[test]
    fn an_import_that_cannot_go_on_is_said_in_each_language() {
        check(&[
            (
                Failure::DialogBroke("task 7 panicked"),
                "the dialog could not be opened: task 7 panicked",
                "No se pudo abrir el cuadro de diálogo: task 7 panicked",
            ),
            (
                Failure::NoImport,
                "No profile is being imported.",
                "No se está importando ningún perfil.",
            ),
            (
                Failure::NothingToImport {
                    file: "MESH.streamDeckProfile",
                },
                "There is nothing to import from `MESH.streamDeckProfile`.",
                "No hay nada que importar de `MESH.streamDeckProfile`.",
            ),
        ]);
    }

    /// Without a word of what its program said, which nobody else would understand.
    #[test]
    fn why_a_plugin_stopped_is_said_in_each_language() {
        let trap = || "wasm trap: unreachable".to_string();
        let failed = (
            "It failed three times in a row.",
            "Ha fallado tres veces seguidas.",
        );
        let (bad, crashed) = (WidgetError::BadAnswer(trap()), WidgetError::Crashed(trap()));
        check(&[
            (
                Failure::PluginStopped(&WidgetError::OutOfTime),
                "It took too long to answer three times in a row.",
                "Ha tardado demasiado en responder tres veces seguidas.",
            ),
            (
                Failure::PluginStopped(&WidgetError::OutOfMemory),
                "It asked for too much memory three times in a row.",
                "Ha pedido demasiada memoria tres veces seguidas.",
            ),
            (Failure::PluginStopped(&bad), failed.0, failed.1),
            (Failure::PluginStopped(&crashed), failed.0, failed.1),
        ]);
    }

    #[test]
    fn a_technical_reason_is_said_as_it_is() {
        let why = "action `demo.x` has no key bound to it";
        check(&[(Failure::Technical(why), why, why)]);
    }

    #[test]
    fn why_a_button_cannot_go_is_said_in_each_language() {
        let no_way_in = EditError::NoWayIn("Raid".into());
        let no_way_out = EditError::NoWayOut("Raid".into());
        let empty_page = EditError::EmptyPage {
            place: plinth_application::Place::Page {
                folder: None,
                page: "combat".into(),
            },
            name: "Combat".into(),
        };
        let edit = |error| Failure::Edit {
            name: "mine",
            error,
        };
        let table = [
            (
                edit(&no_way_in),
                "Nothing would open the folder `Raid`.",
                "Nada abriría la carpeta `Raid`.",
            ),
            (
                edit(&no_way_out),
                "There would be no way back from the folder `Raid`.",
                "No habría forma de volver de la carpeta `Raid`.",
            ),
            (
                edit(&empty_page),
                "The page `Combat` would have no buttons.",
                "La página `Combat` se quedaría sin botones.",
            ),
        ];
        check(&table);
    }

    /// The page says which folder it is, by its place in the tree: its id is of no use to people, who never
    /// gave it one.
    #[test]
    fn a_folder_without_a_name_is_said_in_each_language() {
        let unnamed = EditError::NoFolderName("folder_1".into());
        let edit = || Failure::Edit {
            name: "mine",
            error: &unnamed,
        };
        let table = [(
            edit(),
            "The folder needs a name.",
            "Falta el nombre de la carpeta.",
        )];
        check(&table);
        for language in UiLanguage::ALL {
            let said = language.reason(&edit()).message;
            assert!(!said.contains("folder_1"), "{language:?}: {said}");
            let button = EditError::NoName("folder_1".into());
            let of_button = language.reason(&Failure::Edit {
                name: "mine",
                error: &button,
            });
            assert_ne!(said, of_button.message, "{language:?}: it is of a folder");
        }
    }

    /// Each says which file it is and, if it is over one, the limit it is over.
    #[test]
    fn why_a_picture_is_not_put_says_its_limit_in_each_language() {
        let file = || "my photo.gif".to_string();
        let too_large = |use_, measured, limit| PictureProblem::TooLarge {
            file: file(),
            use_,
            measured,
            limit,
        };
        let pixels = |side| ImageMeasure::Pixels {
            width: side,
            height: side,
        };
        let problems: [(PictureProblem, &[&str]); 10] = [
            (
                PictureProblem::NotAPicture { file: file() },
                &["PNG", "WebP", "GIF", "SVG"],
            ),
            (
                PictureProblem::Broken {
                    file: file(),
                    reason: UnsupportedImage::Truncated,
                },
                &[],
            ),
            (
                PictureProblem::Broken {
                    file: file(),
                    reason: UnsupportedImage::Undecodable,
                },
                &[],
            ),
            (
                too_large(ImageUse::ButtonImage, pixels(1300), pixels(1024)),
                &["1300", "1024"],
            ),
            (
                too_large(ImageUse::Icon, pixels(300), pixels(256)),
                &["300", "256"],
            ),
            (
                too_large(
                    ImageUse::ButtonImage,
                    ImageMeasure::Bytes(3 << 20),
                    ImageMeasure::Bytes(1 << 20),
                ),
                &["3", "1"],
            ),
            (
                too_large(
                    ImageUse::Icon,
                    ImageMeasure::Bytes(300 << 10),
                    ImageMeasure::Bytes(256 << 10),
                ),
                &["300", "256"],
            ),
            (
                PictureProblem::TooHeavy {
                    file: file(),
                    max: 32 << 20,
                },
                &["32"],
            ),
            (
                PictureProblem::TooManyPixels {
                    file: file(),
                    width: 12_000,
                    height: 9_000,
                    max: 50_000_000,
                },
                &["50"],
            ),
            (
                PictureProblem::Unreadable {
                    file: file(),
                    detail: "Access is denied. (os error 5)".into(),
                },
                &["Access is denied. (os error 5)"],
            ),
        ];
        for language in UiLanguage::ALL {
            let mut all = std::collections::BTreeSet::new();
            for (problem, parts) in &problems {
                let failure = Failure::Picture(problem);
                let said = say(language, &failure);
                assert!(said.contains("`my photo.gif`"), "{language:?}: {said}");
                for part in *parts {
                    assert!(said.contains(part), "{language:?}, `{part}`: {said}");
                }
                if language != UiLanguage::English {
                    let english = say(UiLanguage::English, &failure);
                    assert_ne!(said, english, "{language:?}");
                }
                all.insert(said);
            }
            assert_eq!(all.len(), problems.len(), "{language:?}: two say the same");
        }
    }

    /// Of a background it is not said that it is of a button, nor the other way round: the limits are others.
    #[test]
    fn what_a_background_is_over_is_said_of_a_background() {
        let of = |use_, bytes: bool| PictureProblem::TooLarge {
            file: "mist.gif".into(),
            use_,
            measured: match bytes {
                true => ImageMeasure::Bytes(5 << 20),
                false => ImageMeasure::Pixels {
                    width: 2049,
                    height: 10,
                },
            },
            limit: match bytes {
                true => ImageMeasure::Bytes(4 << 20),
                false => ImageMeasure::Pixels {
                    width: 2048,
                    height: 2048,
                },
            },
        };
        for language in UiLanguage::ALL {
            for (bytes, parts) in [(true, ["5", "4"]), (false, ["2049", "2048"])] {
                let said = |use_| say(language, &Failure::Picture(&of(use_, bytes)));
                let behind = said(ImageUse::Background);
                for part in ["`mist.gif`", parts[0], parts[1]] {
                    assert!(behind.contains(part), "{language:?}, `{part}`: {behind}");
                }
                assert_ne!(behind, said(ImageUse::ButtonImage), "{language:?}");
                assert_ne!(behind, said(ImageUse::Icon), "{language:?}");
            }
        }
    }

    #[test]
    fn the_folder_a_template_would_be_is_said_in_each_language() {
        let error = EditError::NeedsFolder("Nebla".into());
        let failure = Failure::Edit {
            name: "Níebla",
            error: &error,
        };
        let english = say(UiLanguage::English, &failure);
        for language in UiLanguage::ALL {
            let said = say(language, &failure);
            assert!(said.contains("`Nebla`"), "{language:?}: {said}");
            assert_eq!(said == english, language == UiLanguage::English, "{said}");
        }
    }
}
