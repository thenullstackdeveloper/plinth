//! German.

use plinth_application::{
    ByHand, EditError, IconProblem, ImageProblem, InputError, KeyProblem, LaunchError,
    PictureProblem, ReadProblem, ShapeProblem, ShapeType, StoreError, StoreProblem, TemplateError,
    ThemeProblem, VersionProblem, WidgetError,
};
use plinth_domain::{
    app_name, other_condition, AliasProblem, ByLanguage, DeckId, FitArea, IdProblem, ImageMeasure,
    ImageUse, InvalidCode, Location, NameProblem, NamedPart, OpaqueReason, PathProblem,
    TemplateInvalid, TitleProblem, TokenKind, UnsupportedImage, ViewKey,
};
use plinth_infra::launchers::{LaunchersFileError, LAUNCHERS_FILE};
use plinth_infra::streamdeck::{ImageRejection, NoteReason, ProfileError, StepsProblem};

use super::plural::{plural, Forms};
use super::{is_only_a_code, Catalogue, Failure, Label, UiLanguage};
use crate::import::{ImportError, ImportProblem, NotWritten};
use crate::library::LibraryError;
use crate::templates::Refusal;

pub struct German;

impl Catalogue for German {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Vorlagen".into(),
            Label::BuiltIn => "Integriert".into(),
            Label::MyTemplates => "Meine Vorlagen".into(),
            Label::NoTemplates => "(keine)".into(),
            Label::LockedLine => "Panel gesperrt: zum Vorlagenwechsel entsperren".into(),
            Label::ImportItem => "Stream Deck-Profil importieren…".into(),
            Label::ReloadTemplates => "Vorlagen neu laden".into(),
            Label::OpenTemplatesFolder => "Vorlagenordner öffnen".into(),
            Label::Settings => "Einstellungen…".into(),
            Label::Quit => "Beenden".into(),
            Label::PlinthSettings => "Plinth-Einstellungen".into(),
            Label::ImportProfile => "Stream Deck-Profil importieren".into(),
            Label::ProfileFiles => "Stream Deck-Profil".into(),
            Label::ChooseTemplateFolder => "Speicherort für die Vorlage wählen".into(),
            Label::SaveReport => "Importbericht speichern".into(),
            Label::ChooseProgram => "Programm wählen".into(),
            Label::ProgramFiles => "Programm".into(),
            Label::ChoosePicture => "Bild auswählen".into(),
            Label::PictureFiles => "Bilder".into(),
            Label::Invalid { name } => format!("{name} (ungültig)"),
            Label::Display { number } => format!("Bildschirm {number}"),
            Label::BlankHome => "Startseite".into(),
            Label::BlankBack => "Zurück".into(),
            Label::BlankLock => "Sperren".into(),
            Label::BlankMouse => "Maus".into(),
        }
    }

    fn template_error(&self, error: &TemplateError) -> String {
        template_error(error)
    }

    fn rule(&self, invalid: &TemplateInvalid) -> String {
        rule(invalid)
    }

    fn note(&self, reason: &NoteReason) -> String {
        note(reason)
    }

    fn profile_error(&self, file: &str, error: &ProfileError) -> String {
        match error {
            ProfileError::NotAProfile => format!("`{file}` ist kein Stream Deck-Profil"),
            ProfileError::Version(version) => format!(
                "`{file}` ist ein Stream Deck-Profil der Version {version}, die Plinth noch nicht \
                 importieren kann"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` enthält eine Datei außerhalb des eigenen Ordners")
            }
            ProfileError::TooManyFiles => format!("`{file}` enthält zu viele Dateien"),
            ProfileError::TooLarge => format!("`{file}` ist zu groß für den Import"),
            ProfileError::FileTooLarge => {
                format!("`{file}` enthält eine Datei, die zu groß für den Import ist")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` enthält eine Datei, die Plinth nicht lesen kann, `{path}`: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` enthält nichts, was Plinth importieren kann")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => {
                format!("Windows hat die Taste nicht angenommen: {}", input(error))
            }
            Failure::AlreadyThere { name } => format!("`{name}` steht schon in der Liste"),
            Failure::NotAProgram { file } => format!("`{file}` ist kein Programm"),
            Failure::ExplorerRefused => "Der Windows-Explorer kann keine Vorlage bekommen".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. Verknüpfungen erscheinen erst wieder, wenn du das behebst und im Infobereich \
                 „Vorlagen neu laden“ wählst.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => template(refusal.shown(UiLanguage::German), &refusal.why),
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "Breite" } else { "Höhe" };
                format!(
                    "`{name}` passt nicht auf diesen Bildschirm: Die Buttons brauchen {needed} Pixel \
                     {side}, vorhanden sind {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => {
                format!("Das Dialogfeld konnte nicht geöffnet werden: {why}")
            }
            Failure::NoImport => "Es wird gerade kein Profil importiert.".into(),
            Failure::NothingToImport { file } => {
                format!("In `{file}` gibt es nichts zu importieren.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl German {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => {
                format!("`{file}` konnte nicht gelesen werden: {why}")
            }
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => {
                format!("`{file}` konnte nicht vorbereitet werden: {why}")
            }
            ImportProblem::DoesNotLoad(error) => format!(
                "Aus `{file}` entsteht keine Vorlage, die sich laden lässt: {}",
                template_error(error)
            ),
        }
    }
}

/// `n` with its noun, `one` of them or `many`.
fn counted(n: usize, one: &str, many: &str) -> String {
    let forms = Forms {
        one,
        few: many,
        many,
    };
    let noun = plural(
        UiLanguage::German,
        u64::try_from(n).unwrap_or(u64::MAX),
        forms,
    );
    format!("{n} {noun}")
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => {
            format!("Die Vorlage konnte nicht gespeichert werden: {why}")
        }
        NotWritten::Report(why) => format!("Der Bericht konnte nicht gespeichert werden: {why}"),
        NotWritten::ReportOfATemplate => {
            "Aus diesem Profil entsteht eine Vorlage: Der Bericht liegt neben ihr.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "Für {LAUNCHERS_FILE} gibt es keinen Ordner. Die Verknüpfungen der Vorlage wurden \
             daher nicht hinzugefügt."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}. Die Verknüpfungen der Vorlage wurden daher nicht hinzugefügt.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "{LAUNCHERS_FILE} konnte nicht gespeichert werden ({why}). Die Verknüpfungen der \
             Vorlage wurden daher nicht hinzugefügt."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("Eine Aktion des Plugins {plugin} ({action}): Plinth führt keine Plugins aus.")
        }
        NoteReason::Unsupported { action } => {
            format!("Eine Stream Deck-Aktion, die Plinth noch nicht übersetzen kann ({action}).")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth kennt diese Taste nicht (Qt-Taste {qt}, virtuelle Taste {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Es gab mehr als eine Tastenkombination: Nur die erste bleibt erhalten.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Aus Cmd wurde Strg (vorher {original}): Ein Tastenkürzel einer macOS-App kann hier \
             etwas anderes tun."
        ),
        NoteReason::DefaultPageIgnored => {
            "Die Standardseite des Profils wird nicht importiert.".into()
        }
        NoteReason::EmptyPage => {
            "Die Seite enthielt nichts, was Plinth importieren kann, und fällt daher weg.".into()
        }
        NoteReason::Dial => "Drehregler und Touchleisten werden nicht importiert.".into(),
        NoteReason::OrphanFolder => {
            "Kein Button der Vorlage öffnet diesen Ordner, daher fällt er weg.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Das Ziel war Seite {index}, die es in der Vorlage nicht gibt.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "Die Multi-Aktion passt nicht in die Schritte eines Buttons: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "Der zweite Zustand drückte eine andere Taste: Jetzt drücken beide die erste.".into()
        }
        NoteReason::ImageRejected { why } => {
            format!("Das Bild fällt weg: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "Das Bild fällt weg: Mit ihm kämen die Bilder der Vorlage auf mehr als 64 Dateien \
             oder 16 MiB."
                .into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "Öffnet `{target}`. Eine Verknüpfung kann aber nur einen Weblink oder ein Programm \
             auf einem Windows-Laufwerk öffnen, ohne Argumente."
        ),
    }
}

/// After what it is about, which is feminine: a sentence without its full stop.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => {
            "Sie enthält eine Aktion, die Plinth nicht lesen kann".into()
        }
        StepsProblem::UnknownKey { qt, vk } => format!(
            "Sie enthält ein Tastenkürzel mit einer Taste, die Plinth nicht kennt (Qt-Taste {qt}, \
             virtuelle Taste {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "Sie enthält ein Tastenkürzel, das Plinth nicht senden kann: {}",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => {
            "Sie enthält eine Pause, die Plinth nicht lesen kann".into()
        }
        StepsProblem::OtherAction { action } => {
            format!("Sie enthält eine Aktion, die weder Tastenkürzel noch Pause ist ({action})")
        }
        StepsProblem::NoKeys => "Sie sendet keine Tasten".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => format!(
                    "Sie hat {}, erlaubt sind höchstens {max}",
                    counted(*len, "Schritt", "Schritte")
                ),
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "Sie enthält `{field}: {ms}`, erlaubt ist 1 bis {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("Sie dauert {ms} ms, pro Tippen sind höchstens {max} ms erlaubt")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` ist nicht im Profil"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` ist keine PNG-, WebP-, JPEG-, GIF- oder SVG-Datei")
        }
        ImageRejection::Rule(code) => of_the_template(code),
    }
}

/// `code`, with nobody to name.
fn of_the_template(code: &InvalidCode) -> String {
    rule(&TemplateInvalid {
        at: Location::Template,
        code: code.clone(),
    })
}

fn launch(error: &LaunchError) -> String {
    match error {
        LaunchError::NotShown(name) => {
            format!("Es wird keine Verknüpfung `{name}` angezeigt")
        }
        LaunchError::NotOpened { name, why } => {
            format!("{name} konnte nicht geöffnet werden: {why}")
        }
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => format!(
            "Zum Scancode {} kennt Windows keine Taste, daher kann Plinth ihn nicht senden",
            code.get()
        ),
        InputError::Refused { sent, total } => format!(
            "SendInput hat {sent} von {} übermittelt",
            counted(*total, "Ereignis", "Ereignissen")
        ),
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("{file} konnte nicht gelesen werden: {why}"),
        StoreProblem::NotValid(why) => format!("{file} ist ungültig: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} ist ungültig: `{name}` hat kein Programm")
        }
        StoreProblem::NotWritten(why) => {
            format!("{file} konnte nicht gespeichert werden: {why}")
        }
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("{LAUNCHERS_FILE} konnte nicht gelesen werden: {why}")
        }
        LaunchersFileError::NotValid(why) => format!("{LAUNCHERS_FILE} ist ungültig: {why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` ist kein gültiger Name. Erlaubt sind 1 bis 32 \
             Kleinbuchstaben, Ziffern, `_` oder `-`, am Anfang ein Buchstabe oder eine Ziffer"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: Die Verknüpfung `{name}` ist doppelt vorhanden")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: Die Verknüpfung `{name}` hat kein Ziel")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` ist nicht mehr im Ordner"),
        Refusal::Locked => {
            "Das Panel ist gesperrt: Entsperre es, um die Vorlage zu wechseln".into()
        }
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => {
            format!("`{name}` wurde nicht geladen: {}", template_error(error))
        }
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => {
            "Es hat dreimal hintereinander zu lange für eine Antwort gebraucht."
        }
        WidgetError::OutOfMemory => {
            "Es hat dreimal hintereinander zu viel Arbeitsspeicher verlangt."
        }
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Es ist dreimal hintereinander fehlgeschlagen.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!(
            "`{file}` hat kein Format, das Plinth verwenden kann: PNG, JPG, WebP, GIF oder SVG."
        ),
        PictureProblem::Broken { file, reason } => {
            format!("`{file}` ist nicht lesbar: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "ein Symbol",
                ImageUse::ButtonImage => "ein Button-Bild",
                ImageUse::Background => "einen Hintergrund",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => {
                    format!("`{file}` misst {measured}, erlaubt ist für {what} höchstens {limit}.")
                }
                false => {
                    format!("`{file}` hat {measured}, erlaubt sind für {what} höchstens {limit}.")
                }
            };
            format!("{why} Animierte Bilder und SVGs werden nicht verkleinert.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!(
                "`{file}` ist zu groß zum Öffnen: Erlaubt sind höchstens {}.",
                weight(*max)
            )
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` misst {width} × {height}: Erlaubt sind höchstens {} Megapixel.",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => {
            format!("`{file}` konnte nicht gelesen werden: {detail}")
        }
    }
}

/// A size of an image, by its sides or by its file.
fn measure(size: &ImageMeasure) -> String {
    match size {
        ImageMeasure::Pixels { width, height } => format!("{width} × {height}"),
        ImageMeasure::Bytes(bytes) => weight(*bytes),
    }
}

fn weight(bytes: u64) -> String {
    super::weight(bytes, ',', ["KB", "MB"])
}

/// What is wrong with an image that is not read.
fn not_supported(reason: UnsupportedImage) -> &'static str {
    match reason {
        UnsupportedImage::Truncated => "Die Datei ist unvollständig",
        UnsupportedImage::ZeroSize => "Die Bildgröße ist null",
        UnsupportedImage::PngFirstChunk => "Der erste Block ist nicht IHDR",
        UnsupportedImage::WebpFirstChunk => "Der erste Block ist weder VP8 noch VP8L oder VP8X",
        UnsupportedImage::RiffSize => "Die Größenangabe in RIFF stimmt nicht mit der Datei überein",
        UnsupportedImage::NotAKeyFrame => "Das VP8-Bild ist kein Keyframe",
        UnsupportedImage::NoVp8lSignature => "Die VP8L-Signatur fehlt",
        UnsupportedImage::NoFrameHeader => "Der Header mit der Bildgröße fehlt",
        UnsupportedImage::UnsupportedJpeg => "Diese Art von JPEG geht nicht",
        UnsupportedImage::UnknownBlock => "Die Datei enthält einen unbekannten Block",
        UnsupportedImage::NoSvgNamespace => "Der SVG-Namensraum fehlt",
        UnsupportedImage::Undecodable => "Der Inhalt ist kein Bild oder beschädigt",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("Die Datei `{file}` ist ein Link oder lässt sich nicht öffnen."),
        ByHand::NotYaml => format!("Die Datei `{file}` ist kein YAML, das Plinth lesen kann."),
        ByHand::TooLarge => format!("Die Datei `{file}` darf nicht größer als 64 KB sein."),
        ByHand::UnknownVersion => format!("In der Datei `{file}` steht nicht `version: 1`."),
        ByHand::WrongKind => {
            format!("In der Datei `{file}` ist `looks` nicht richtig geschrieben.")
        }
        ByHand::TooMuch => {
            "Diese Vorlage hat in `widgets/` mehr, als Plinth zum Ändern liest.".to_string()
        }
        ByHand::Shortcuts => format!("Die Datei `{file}` nutzt YAML-Kürzel, die Zeichen & und *."),
    };
    format!("{why} Sie lässt sich nur von Hand ändern.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` nutzt YAML-Kürzel, die Zeichen & und *. Das lässt sich nur von Hand ändern, in der Datei."),
        EditError::Unreadable => format!("So wie `{name}` geschrieben ist, lässt sich nur von Hand etwas ändern, in der Datei."),
        EditError::Changed => format!("Die Datei von `{name}` hat sich geändert, seit du sie geöffnet hast. Es wurde nichts gespeichert."),
        EditError::WidgetChanged(file) => format!("Die Datei `{file}` hat sich geändert, seit du sie geöffnet hast. Es wurde nichts gespeichert."),
        EditError::HalfSaved { file, why } => format!("Die Datei `{file}` wurde gespeichert, die Vorlage nicht. Speichere noch einmal, um den Rest zu schreiben. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Diese Änderung lässt sich nicht schreiben, ohne in der Datei noch etwas anderes zu ändern. Es wurde nichts gespeichert: Mach sie von Hand.".into(),
        EditError::OriginalGone => "Plinth hat den früheren Stand nicht mehr, daher würde etwas fehlen. Es wurde nichts gespeichert: Verwirf die Änderungen.".into(),
        EditError::NoName(_) => "Der Button braucht einen Namen.".into(),
        EditError::NoAction(_) => "Wähle, was der Button tut.".into(),
        EditError::NoFolderName(_) => "Der Ordner braucht einen Namen.".into(),
        EditError::NoWayIn(which) => format!("Nichts würde den Ordner `{which}` öffnen."),
        EditError::NoWayOut(which) => format!("Aus dem Ordner `{which}` gäbe es keinen Weg zurück."),
        EditError::EmptyPage { name: which, .. } => format!("Die Seite `{which}` hätte keine Buttons mehr."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Um Bilder oder Farben eines Widgets zu enthalten, muss die Vorlage ein Ordner sein: `{folder}`. Es wurde nichts gespeichert."),
        EditError::System(why) => format!("Es wurde nichts gespeichert: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "enthält einen Zeilenumbruch",
        TitleProblem::Empty => "ist leer",
        TitleProblem::TooLong => "hat mehr als 40 Zeichen",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` ist auf dem Panel, und das ist gesperrt: Entsperre es, um sie zu löschen.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("`{name}` konnte nicht gelöscht werden. Vielleicht hat ein anderes Programm sie geöffnet: Schließe es und versuche es noch einmal. ({why})")
        }
        LibraryError::Bin(why) => format!("`{name}` konnte nicht gelöscht werden: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` gehört zu Plinth und wird nicht geändert: Dupliziere sie und ändere die Kopie.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("Der Titel {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Eine andere deiner Vorlagen heißt schon `{title}`.")
        }
        LibraryError::Read(error) => format!(
            "`{name}` konnte nicht kopiert werden: {}",
            template_error(error)
        ),
    }
}

/// What a template needs and what there is, for who does not write them.
fn does_not_fit(name: &str, error: &TemplateInvalid) -> String {
    let InvalidCode::ThemeDoesNotFit {
        area,
        needed,
        available,
    } = &error.code
    else {
        return format!("`{name}` wurde nicht geladen: {}", rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` passt nicht auf diesen Bildschirm: Die Buttons brauchen {needed} Pixel \
             Breite, neben der Seitenleiste sind {available} frei"
        ),
        FitArea::PageHeight => format!(
            "`{name}` passt nicht auf diesen Bildschirm: Die Buttons brauchen {needed} Pixel \
             Höhe, das Panel hat {available}"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` passt nicht auf diesen Bildschirm: Die Seitenleiste braucht {needed} Pixel \
             Höhe, das Panel hat {available}"
        ),
        FitArea::SidebarWidth => format!(
            "Die Seitenleiste von `{name}` ist zu schmal: Die Buttons brauchen {needed} Pixel \
             Breite, vorhanden sind {available}"
        ),
    }
}

/// In the place `at` of a template, a JSON pointer: empty for all of it.
fn within(at: &str) -> String {
    if at.is_empty() {
        "auf der obersten Ebene der Vorlage".into()
    } else {
        format!("in `{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "Die Datei ist kein gültiges YAML".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!("Die Datei ist kein gültiges YAML: Fehler in Zeile {line}, Spalte {column}"),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("Der Schlüssel `{key}` steht doppelt {}", within(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "Der Schlüssel `{key}` steht doppelt {} (Abschnitt ab Zeile {line}, Spalte {column})",
            within(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` muss in Anführungszeichen stehen, wie "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth unterstützt das Format {version} nicht")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("`{field}` fehlt"),
        TemplateError::Number { field } => format!("Das Feld `{field}` enthält keine gültige Zahl"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (Sprache `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("Schritt {step} von `{id}`: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (Zustand {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!(
                "Der Stil von `{id}` ist ungültig: {}",
                template_error(error)
            )
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => {
            format!("`{path}` konnte nicht gelesen werden: {detail}")
        }
        ReadProblem::Unreadable { reference, detail } => {
            format!("`{reference}` konnte nicht gelesen werden: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` ist kein Dateiname für eine Vorlage")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` ist kein Ordner mit einer Datei template.yaml")
        }
        ReadProblem::NotAKey { key } => format!("Zum Schlüssel `{key}` gibt es keine Vorlage"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("`{field}` fehlt {}", within(at)),
        ShapeProblem::NotAllowed { fields } => {
            let unknown = if fields.len() == 1 {
                "Unbekanntes Feld"
            } else {
                "Unbekannte Felder"
            };
            format!("{unknown} {}: {}", within(at), list(fields))
        }
        ShapeProblem::WrongType { expected } => {
            let what = if at.is_empty() {
                "Die Vorlage".into()
            } else {
                format!("`{at}`")
            };
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what} muss vom Typ {one} sein"),
                _ => format!(
                    "{what} muss von einem dieser Typen sein: {}",
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{value} ist {} nicht erlaubt, möglich sind {}",
            within(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!(
                "Der Wert {} liegt außerhalb des erlaubten Bereichs",
                within(at)
            )
        }
        ShapeProblem::BadPattern { value } => {
            format!(
                "{value} hat nicht das Format, das {} erwartet wird",
                within(at)
            )
        }
        ShapeProblem::Other(_) if at.is_empty() => "Die Vorlage ist ungültig".into(),
        ShapeProblem::Other(_) => format!("Der Inhalt {} ist ungültig", within(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "`null`",
        ShapeType::Boolean => "Wahrheitswert",
        ShapeType::Integer => "Ganzzahl",
        ShapeType::Number => "Zahl",
        ShapeType::Text => "Text",
        ShapeType::List => "Liste",
        ShapeType::Map => "Zuordnung",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("Die Taste `{name}` in `{text}` gibt es nicht")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("`{name}` in `{text}` ist keine Zusatztaste (shift, ctrl, alt, win)")
        }
        KeyProblem::Twice { text, code } => {
            format!("Die Taste {code} kommt in `{text}` doppelt vor")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "Eine Vorlage aus einer einzelnen Datei kann keine Bilder \
                                     verwenden. Lege sie als template.yaml in einen Ordner"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` führt aus dem Ordner der Vorlage hinaus")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("`{path}` konnte nicht gelesen werden: {detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` ist keine normale Datei"),
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` ist zu groß: {bytes} Byte, erlaubt sind höchstens {max}")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` ist größer als {max} Byte"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` ist ein Symbol von Plinth und gehört in `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("`{name}` braucht seinen Ordner, zum Beispiel `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` ist kein Symbolname: Die Form ist `lucide:<Name>` oder \
             `game:<Ordner>/<Name>`"
        ),
        IconProblem::Unknown { name } => format!("Plinth hat kein Symbol `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "Das Design ist ungültig: `{token}` hat keinen Wert. Eine Farbe steht in \
             Anführungszeichen, wie \"#1e1e2e\", denn ohne sie beginnt # in YAML einen Kommentar"
        ),
        ThemeProblem::BaseNotAName => {
            "Das Design ist ungültig: `base` muss der Name eines Designs sein".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "Das Design ist ungültig: `theme` muss der Name eines Designs oder eine Zuordnung sein"
                .into()
        }
        ThemeProblem::Invalid(invalid) => format!("Das Design ist ungültig: {}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}`", id.as_str()),
        Location::Named(part) => named(part),
        Location::View(view) => format!("Die {}", shown(view)),
        Location::Template => "Ein Button".into(),
    }
}

/// At the start of a sentence.
fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("Die Seite `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("Die Seite `{id}` des Ordners `{folder}`"),
        NamedPart::Folder(id) => format!("Der Ordner `{id}`"),
    }
}

/// A page as it is on screen, without its article: it is feminine.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("Seite `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("Seite `{}` des Ordners `{folder}`", view.page())
        }
    }
}

fn rule(TemplateInvalid { at, code }: &TemplateInvalid) -> String {
    let inner = |code: &InvalidCode| {
        rule(&TemplateInvalid {
            at: at.clone(),
            code: code.clone(),
        })
    };
    match code {
        InvalidCode::UnknownAction(action) => format!("Die Aktion `{action}` gibt es nicht"),
        InvalidCode::EmptyTemplate => "Die Vorlage hat keine Seiten".into(),
        InvalidCode::DuplicateComponentId(id) => {
            format!("Mehr als ein Button hat die ID `{id}`")
        }
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` ist keine gültige Seiten-ID: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("Mehr als eine Seite hat die ID `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("`{id}` ist keine gültige Ordner-ID: {}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("Mehr als ein Ordner hat die ID `{id}`"),
        InvalidCode::InvalidTitle { reason } => {
            format!(
                "Der Titel der Vorlage ist ungültig: Er {}",
                bad_title(*reason)
            )
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(_) | Location::View(_) => who(at),
                Location::Template | Location::Component(_) => "Eine Seite oder ein Ordner".into(),
            };
            format!("{whose} hat einen ungültigen Namen: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "Die Tastenfolge ist leer".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "Die Tastenfolge ist zu lang: Sie hat {}, erlaubt sind höchstens {max}",
            counted(*len, "Schritt", "Schritte")
        ),
        InvalidCode::InvalidChord { code } => {
            format!("Die Taste {code} kommt in einer Tastenkombination doppelt vor")
        }
        InvalidCode::InvalidPageReference(id) => format!("Die Seite `{id}` gibt es nicht"),
        InvalidCode::InvalidFolderReference(id) => format!("Den Ordner `{id}` gibt es nicht"),
        InvalidCode::FolderUnreachable(id) => format!(
            "Der Ordner `{id}` ist weder von den Seiten noch von der Seitenleiste aus erreichbar"
        ),
        InvalidCode::FolderWithoutExit(view) => format!(
            "Die {} hat keinen Weg zurück: Setze `app.back`, `app.home` oder `app.go_to_page` auf \
             die Seite oder in die Seitenleiste",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` ist kein gültiger Token-Name")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("Das Token `{token}` ist doppelt definiert")
        }
        InvalidCode::UnknownToken(token) => format!("Das Token `{token}` gibt es nicht"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "Das Token `{token}` erwartet {}",
            match expected {
                TokenKind::Color =>
                    r##"eine Farbe wie "#1e1e2e" oder, mit Transparenz, "#1e1e2e80""##,
                TokenKind::Dimension => r#"ein Maß in ganzen Pixeln wie "64px""#,
                TokenKind::Duration => r#"eine Dauer in ganzen Millisekunden wie "200ms""#,
                TokenKind::FontWeight =>
                    r#"eine Schriftstärke von 1 bis 1000 oder einen Namen wie "bold""#,
                TokenKind::Number => "eine Zahl mit höchstens zwei Nachkommastellen, etwa 1.2",
                TokenKind::FontFamily => "eine Liste von Schriftnamen",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("Das Token `{token}` ist fest, eine Vorlage kann es nicht ändern")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("Das Token `{token}` kann nur ein Design ändern, keine Vorlage")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "Das Token `{token}` ist eine Text- oder Symbolfarbe und muss deckend sein, \
                 wie \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "Das Token `{token}` ist ein Hintergrund, unter dem nichts liegt, und muss \
                 deckend sein, wie \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => format!(
                "Das Token `{token}` kann kein Alias des unbekannten Tokens `{target}` sein"
            ),
            AliasProblem::OfAlias => format!(
                "Das Token `{token}` kann kein Alias von `{target}` sein: `{target}` ist selbst \
                 ein Alias, nötig ist ein Token mit eigenem Wert"
            ),
            AliasProblem::OtherKind => format!(
                "Das Token `{token}` kann kein Alias von `{target}` sein: Dessen Wert hat einen \
                 anderen Typ"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("Das Design `{name}` gibt es nicht. Verfügbar sind: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("Das Token `{token}` hat den Wert {value}, erlaubt ist {min} bis {max}")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "Das Token `{token}` braucht eine Liste mit mindestens einem Schriftnamen, nur aus \
             Buchstaben, Ziffern, Leerzeichen und Bindestrichen"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "Die Buttons `{a}` und `{b}` belegen dieselbe Zelle ({})",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("Die Buttons `{a}` und `{b}` belegen dieselbe Zelle")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("Das Raster der Seite braucht {needed} px Höhe")
                }
                FitArea::PageWidth => {
                    format!("Das Raster der Seite braucht {needed} px Breite")
                }
                FitArea::SidebarHeight => {
                    format!("Die Seitenleiste braucht {needed} px Höhe")
                }
                FitArea::SidebarWidth => {
                    format!("Die Seitenleiste braucht {needed} px Breite")
                }
            };
            format!("Das Design passt nicht ins Panel: {what}, frei sind nur {available}")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` ist kein gültiger Bildpfad: {}",
            match reason {
                PathProblem::Parent => "Er darf kein `..` enthalten",
                PathProblem::TooManyParts => "Er hat mehr als 4 Teile",
                PathProblem::BadPart => {
                    "Jeder Teil muss mit einem Buchstaben oder einer Ziffer beginnen und darf nur \
                     Buchstaben, Ziffern, `.`, `_` und `-` enthalten, höchstens 64 Zeichen"
                }
                PathProblem::Extension => {
                    "Er muss auf `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` oder `.svg` enden, \
                     kleingeschrieben"
                }
                PathProblem::Reserved => {
                    "Er enthält einen Namen, den Windows für ein Gerät reserviert"
                }
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "ein Button-Bild",
                ImageUse::Icon => "ein Symbol",
                ImageUse::Background => "einen Hintergrund",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("{width}x{height}, erlaubt ist höchstens {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("{bytes} Byte, erlaubt sind höchstens {max}")
                }
            };
            format!("`{path}` ist zu groß für {what}: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth unterstützt `{path}` nicht: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` ist keine {}-Datei", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "Die Bilder der Vorlage umfassen mehr als 64 Dateien oder 16 MiB".into()
        }
        InvalidCode::UnknownImage(index) => {
            format!("Bild {index} gibt es in der Vorlage nicht")
        }
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "Ein Button kann das Token `{token}` nicht ändern. In `style` sind nur erlaubt: \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow` und \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} ist in der Seitenleiste, dort ist `{field}` nicht erlaubt",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} ist der Button zum Sperren und muss auch bei gesperrtem Panel aktiv bleiben",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => format!(
            "{} hat {}, erlaubt sind höchstens {max}",
            who(at),
            counted(*len, "Schritt", "Schritte")
        ),
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{} hat `{field}: {ms}`, erlaubt ist 1 bis {}",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} hält eine Liste von Tasten, aber `{field}` erlaubt nur eine Taste oder eine \
             Tastenkombination",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{} kann nur eines davon haben: `hold`, `loop` oder `repeat`",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => {
            format!("{} hat `stop_on_key`, hält aber keine Taste", who(at))
        }
        InvalidCode::EveryTooShort { ms } => format!(
            "{} wiederholt sich alle {ms} ms, das Minimum sind {} ms",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{} darf in `loop` kein `{action}` haben", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} wiederholt sich beim Halten und kann daher weder `long_press` noch `double_tap` \
             haben",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "{} hat als letzten Schritt eine Pause, die nichts bewirkt",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{} dauert {ms} ms, pro Tippen sind höchstens {max} ms erlaubt",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{} darf in den Schritten kein `{action}` haben", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{} darf in `{gesture}` kein `{}` haben",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} reagiert nur auf einfaches Tippen und kann daher kein `{gesture}` haben",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` hat `{field}: {ms}`, erlaubt ist {min} bis {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "{} hat die Sprache `{language}`. Eine Sprache schreibt man wie `es`, `es-ES` oder \
             `zh-Hans`",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{} hat {} je Sprache, aber Englisch fehlt. Ergänze `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{} hat `languages` und außerdem {} je Sprache. Nutze nur eine der beiden Formen",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{} hat das Uhrformat `{format}`. Erlaubt sind HH, mm, ss, dd, MM, yyyy und `:`, `/`, \
             `-`, `.` oder ein Leerzeichen",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} hat `{param}` für `{source_name}`, dort ist es nicht erlaubt",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{} kann `show` nicht zusammen mit `hold`, `loop` oder `repeat` haben",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{} kann kein `show` haben: Das Tippen löst eine Aktion des Panels aus",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{} tut nichts und zeigt nichts an", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{} hat ein `widget`, dort ist `{field}` nicht erlaubt", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} gibt seinem Widget ein `{param}`, das weder eine ganze Zahl noch `true`, `false` oder eine Option ist", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{} hat `long_press` oder `double_tap`, aber keine Aktion fürs Tippen",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} zeigt `self.toggle` an, hat aber keine Aktion fürs Tippen, die es umschaltet",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} hat `every_ms` für `self.toggle`, das sich nur beim Tippen ändert",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{} hat keine Aktion fürs Tippen, in der Sprache `{language}` aber schon",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{} hat `states` für `{source_name}`, das Text anzeigt",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{} hat einen Zustand mit `{condition}` für `{source_name}`, dort gilt `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => format!(
            "{} hat keine Aktion fürs Tippen, in einem Zustand aber schon",
            who(at)
        ),
        InvalidCode::PanelActionInState => format!(
            "{} löst in einem Zustand beim Tippen eine Aktion des Panels aus, ein Zustand sendet \
             aber nur Tasten",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{} hat einen Zustand mit eigener Aktion fürs Tippen, sie ist aber immer dieselbe",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (Zustand {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (Sprache `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth unterstützt das Format {version} nicht")
        }
    }
}

/// What somebody has, one for each language.
fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "einen Text",
        ByLanguage::Keys => "Tasten",
    }
}

/// Of an id, which is feminine.
fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "Sie ist leer",
        IdProblem::TooLong => "Sie hat mehr als 64 Zeichen",
        IdProblem::BadStart => "Sie muss mit einem Kleinbuchstaben beginnen",
        IdProblem::BadCharacter => "Sie darf nur Kleinbuchstaben, Ziffern und `_` enthalten",
        IdProblem::Root => "Plinth reserviert sie für die oberste Ebene der Vorlage",
        IdProblem::NoDeck => "Sie muss die Form `<Ordner>/<Seite>` haben",
    }
}

/// Of a name, which is masculine.
fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "Er enthält einen Zeilenumbruch",
        NameProblem::Empty => "Er ist leer",
        NameProblem::TooLong => "Er hat mehr als 24 Zeichen",
    }
}
