//! Polish.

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

pub struct Polish;

impl Catalogue for Polish {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Szablony".into(),
            Label::BuiltIn => "Wbudowane".into(),
            Label::MyTemplates => "Moje szablony".into(),
            Label::NoTemplates => "(brak)".into(),
            Label::LockedLine => "Panel zablokowany: odblokuj go, aby zmienić szablon".into(),
            Label::ImportItem => "Importuj profil Stream Deck…".into(),
            Label::ReloadTemplates => "Odśwież szablony".into(),
            Label::OpenTemplatesFolder => "Otwórz folder szablonów".into(),
            Label::Settings => "Ustawienia…".into(),
            Label::Quit => "Wyjdź".into(),
            Label::PlinthSettings => "Ustawienia Plinth".into(),
            Label::ImportProfile => "Importuj profil Stream Deck".into(),
            Label::ProfileFiles => "Profil Stream Deck".into(),
            Label::ChooseTemplateFolder => "Wybierz, gdzie umieścić szablon".into(),
            Label::SaveReport => "Zapisz raport z importu".into(),
            Label::ChooseProgram => "Wybierz program".into(),
            Label::ProgramFiles => "Program".into(),
            Label::ChoosePicture => "Wybierz obraz".into(),
            Label::PictureFiles => "Obrazy".into(),
            Label::Invalid { name } => format!("{name} (błędny)"),
            Label::Display { number } => format!("Ekran {number}"),
            Label::BlankHome => "Start".into(),
            Label::BlankBack => "Wstecz".into(),
            Label::BlankLock => "Blokada".into(),
            Label::BlankMouse => "Mysz".into(),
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
            ProfileError::NotAProfile => format!("`{file}` nie jest profilem Stream Deck"),
            ProfileError::Version(version) => format!(
                "`{file}` to profil Stream Deck w wersji {version}, której Plinth jeszcze nie \
                 potrafi importować"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` zawiera plik spoza swojego folderu")
            }
            ProfileError::TooManyFiles => format!("`{file}` zawiera za dużo plików"),
            ProfileError::TooLarge => format!("`{file}` ma za duży rozmiar, aby go zaimportować"),
            ProfileError::FileTooLarge => {
                format!("`{file}` zawiera plik zbyt duży, aby go zaimportować")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` zawiera plik, którego Plinth nie może odczytać, `{path}`: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` nie zawiera nic, co Plinth mógłby zaimportować")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("Windows nie przyjął klawisza: {}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` już jest na liście"),
            Failure::NotAProgram { file } => format!("`{file}` nie jest programem"),
            Failure::ExplorerRefused => "Eksplorator Windows nie może mieć szablonu".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. Żaden program ani link nie będzie widoczny, dopóki nie poprawisz pliku i nie \
                 wybierzesz „Odśwież szablony” w zasobniku.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => template(refusal.shown(UiLanguage::Polish), &refusal.why),
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "szerokości" } else { "wysokości" };
                let needed = pixels(needed);
                format!(
                    "Szablon `{name}` nie mieści się na tym ekranie: przyciski potrzebują {needed} \
                     {side}, a mają {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("Nie udało się otworzyć okna dialogowego: {why}"),
            Failure::NoImport => "Żaden profil nie jest teraz importowany.".into(),
            Failure::NothingToImport { file } => {
                format!("W pliku `{file}` nie ma nic do zaimportowania.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl Polish {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => {
                format!("Nie udało się odczytać pliku `{file}`: {why}")
            }
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => {
                format!("Nie udało się przygotować pliku `{file}`: {why}")
            }
            ImportProblem::DoesNotLoad(error) => format!(
                "Z pliku `{file}` nie powstaje szablon, który da się wczytać: {}",
                template_error(error)
            ),
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("Nie udało się zapisać szablonu: {why}"),
        NotWritten::Report(why) => format!("Nie udało się zapisać raportu: {why}"),
        NotWritten::ReportOfATemplate => {
            "Z tego profilu powstaje szablon: raport trafi obok niego.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "Nie ma folderu na plik {LAUNCHERS_FILE}, więc programy i linki szablonu nie zostały \
             dodane."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}, więc programy i linki szablonu nie zostały dodane.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "Nie udało się zapisać pliku {LAUNCHERS_FILE} ({why}), więc programy i linki szablonu \
             nie zostały dodane."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("To akcja wtyczki {plugin} ({action}): Plinth nie uruchamia wtyczek.")
        }
        NoteReason::Unsupported { action } => {
            format!(
                "To akcja Stream Deck, której Plinth jeszcze nie potrafi przekształcić ({action})."
            )
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth nie zna tego klawisza (klawisz Qt {qt}, klawisz wirtualny {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Była tu więcej niż jedna kombinacja klawiszy: zostaje tylko pierwsza.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Zamiast Cmd jest teraz Ctrl (było: {original}): skrót z aplikacji na macOS może tu \
             działać inaczej."
        ),
        NoteReason::DefaultPageIgnored => "Domyślna strona profilu nie jest importowana.".into(),
        NoteReason::EmptyPage => {
            "Na tej stronie nie było nic, co Plinth mógłby zaimportować, więc została pominięta."
                .into()
        }
        NoteReason::Dial => "Pokrętła i paski dotykowe nie są importowane.".into(),
        NoteReason::OrphanFolder => {
            "Żaden przycisk szablonu nie otwiera tego folderu, więc został pominięty.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Otwierał stronę {index}, której nie ma w szablonie.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "Akcji wielokrotnej nie da się zapisać w krokach przycisku: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "Drugi stan naciskał inny klawisz: teraz oba stany naciskają klawisz pierwszego.".into()
        }
        NoteReason::ImageRejected { why } => {
            format!("Obraz został pominięty: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "Obraz został pominięty: razem z nim obrazy szablonu przekroczyłyby 64 pliki lub 16 \
             MiB."
                .into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "Otwiera `{target}`, a szablon może otwierać tylko link internetowy albo program z \
             dysku Windows, bez argumentów."
        ),
    }
}

/// After what it is about, which is left out: "sends no keys".
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "zawiera akcję, której Plinth nie może odczytać".into(),
        StepsProblem::UnknownKey { qt, vk } => format!(
            "zawiera skrót z klawiszem, którego Plinth nie zna (klawisz Qt {qt}, klawisz wirtualny \
             {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "zawiera skrót, którego Plinth nie może wysłać ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "zawiera pauzę, której Plinth nie może odczytać".into(),
        StepsProblem::OtherAction { action } => {
            format!("zawiera akcję, która nie jest skrótem ani pauzą ({action})")
        }
        StepsProblem::NoKeys => "nie wysyła żadnych klawiszy".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("ma {}, a może mieć najwyżej {max}", steps(*len))
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "ma `{field}: {ms}`; dozwolone wartości: od 1 do {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("trwa {ms} ms, a naciśnięcie może trwać najwyżej {max} ms")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("pliku `{path}` nie ma w profilu"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` nie jest plikiem PNG, WebP, JPEG, GIF ani SVG")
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
            format!("`{name}` nie należy do pokazywanych programów i linków")
        }
        LaunchError::NotOpened { name, why } => format!("Nie udało się otworzyć „{name}”: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "kod {} nie odpowiada żadnemu klawiszowi Windows, więc Plinth nie potrafi go wysłać",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("SendInput dostarczył {sent} z {}", events(*total))
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("Nie udało się odczytać pliku {file}: {why}"),
        StoreProblem::NotValid(why) => format!("Plik {file} jest nieprawidłowy: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("Plik {file} jest nieprawidłowy: `{name}` nie ma programu")
        }
        StoreProblem::NotWritten(why) => format!("Nie udało się zapisać pliku {file}: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("Nie udało się odczytać pliku {LAUNCHERS_FILE}: {why}")
        }
        LaunchersFileError::NotValid(why) => {
            format!("Plik {LAUNCHERS_FILE} jest nieprawidłowy: {why}")
        }
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` nie jest prawidłową nazwą: od 1 do 32 małych liter, cyfr, \
             `_` lub `-`, a na początku litera lub cyfra"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` występuje dwa razy")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` ma puste pole `target`")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("Szablonu `{name}` nie ma już w jego folderze"),
        Refusal::Locked => "Panel jest zablokowany: odblokuj go, aby zmienić szablon".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!(
            "Szablon `{name}` nie wczytał się: {}",
            template_error(error)
        ),
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "Trzy razy z rzędu odpowiedź trwała zbyt długo.",
        WidgetError::OutOfMemory => "Trzy razy z rzędu potrzebna była zbyt duża ilość pamięci.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Trzy razy z rzędu wystąpił błąd.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!(
            "`{file}` nie jest w formacie, którego Plinth może użyć: PNG, JPG, WebP, GIF ani SVG."
        ),
        PictureProblem::Broken { file, reason } => {
            format!("Nie można odczytać `{file}`: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "ikony",
                ImageUse::ButtonImage => "obrazu przycisku",
                ImageUse::Background => "tła",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` ma wymiary {measured}, a limit dla {what} to {limit}."),
                false => format!("`{file}` zajmuje {measured}, a limit dla {what} to {limit}."),
            };
            format!("{why} Animowanych obrazów i plików SVG Plinth nie zmniejsza.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!(
                "`{file}` jest za duży, żeby go otworzyć: limit to {}.",
                weight(*max)
            )
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` ma wymiary {width} × {height}: limit to {} megapikseli.",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => {
            format!("Nie udało się odczytać `{file}`: {detail}")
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
        UnsupportedImage::Truncated => "plik jest niekompletny",
        UnsupportedImage::ZeroSize => "jego rozmiar to zero",
        UnsupportedImage::PngFirstChunk => "pierwszy blok to nie IHDR",
        UnsupportedImage::WebpFirstChunk => "pierwszy blok to nie VP8, VP8L ani VP8X",
        UnsupportedImage::RiffSize => "rozmiar podany w RIFF nie zgadza się z rozmiarem pliku",
        UnsupportedImage::NotAKeyFrame => "klatka VP8 nie jest klatką kluczową",
        UnsupportedImage::NoVp8lSignature => "brakuje sygnatury VP8L",
        UnsupportedImage::NoFrameHeader => "brakuje nagłówka z rozmiarem",
        UnsupportedImage::UnsupportedJpeg => "ten rodzaj JPEG nie jest obsługiwany",
        UnsupportedImage::UnknownBlock => "zawiera nieznany blok",
        UnsupportedImage::NoSvgNamespace => "brakuje przestrzeni nazw SVG",
        UnsupportedImage::Undecodable => "jego zawartość nie jest obrazem albo jest uszkodzona",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("Plik `{file}` jest dowiązaniem albo nie da się go otworzyć."),
        ByHand::NotYaml => {
            format!("Plik `{file}` nie jest plikiem YAML, który Plinth potrafi odczytać.")
        }
        ByHand::TooLarge => format!("Plik `{file}` nie może mieć ponad 64 KB."),
        ByHand::UnknownVersion => format!("W pliku `{file}` nie ma `version: 1`."),
        ByHand::WrongKind => {
            format!("W pliku `{file}` pole `looks` nie jest zapisane tak, jak trzeba.")
        }
        ByHand::TooMuch => {
            "Ten szablon ma w `widgets/` więcej, niż Plinth odczytuje, aby go zmieniać.".to_string()
        }
        ByHand::Shortcuts => format!("Plik `{file}` używa skrótów YAML, znaków & i *."),
    };
    format!("{why} Można to zmienić tylko ręcznie.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` używa skrótów YAML, znaków & i *. Można to zmienić tylko ręcznie, w pliku."),
        EditError::Unreadable => format!("Sposób zapisu `{name}` pozwala zmieniać go tylko ręcznie, w pliku."),
        EditError::Changed => format!("Plik `{name}` zmienił się od otwarcia, więc nic nie zapisano."),
        EditError::WidgetChanged(file) => format!("Plik `{file}` zmienił się od otwarcia, więc nic nie zapisano."),
        EditError::HalfSaved { file, why } => format!("Plik `{file}` zapisano, a szablonu nie. Zapisz jeszcze raz, aby dopisać resztę. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Tej zmiany nie da się zapisać bez ruszania czegoś innego w pliku. Nic nie zapisano: zrób ją ręcznie.".into(),
        EditError::OriginalGone => "Plinth nie ma już wcześniejszej wersji, więc czegoś by brakowało. Nic nie zapisano: odrzuć zmiany.".into(),
        EditError::NoName(_) => "Przycisk potrzebuje nazwy.".into(),
        EditError::NoAction(_) => "Wybierz, co robi przycisk.".into(),
        EditError::NoFolderName(_) => "Folder potrzebuje nazwy.".into(),
        EditError::NoWayIn(which) => format!("Nic nie otwierałoby folderu `{which}`."),
        EditError::NoWayOut(which) => format!("Z folderu `{which}` nie byłoby powrotu."),
        EditError::EmptyPage { name: which, .. } => format!("Strona `{which}` zostałaby bez przycisków."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Aby mieć obrazy lub kolory widgetu, szablon musi być folderem `{folder}`. Nic nie zapisano."),
        EditError::System(why) => format!("Nic nie zapisano: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "zawiera podział wiersza",
        TitleProblem::Empty => "jest pusty",
        TitleProblem::TooLong => "ma ponad 40 znaków",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` jest na panelu, który jest zablokowany: odblokuj panel, aby usunąć ten szablon.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("Nie udało się usunąć `{name}`. Być może używa go inny program: zamknij ten program i spróbuj ponownie. ({why})")
        }
        LibraryError::Bin(why) => format!("Nie udało się usunąć `{name}`: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` jest częścią Plinth i się nie zmienia: powiel go i zmień kopię.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("Tytuł {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Inny z twoich szablonów nazywa się już `{title}`.")
        }
        LibraryError::Read(error) => format!(
            "Nie udało się skopiować `{name}`: {}",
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
        return format!("Szablon `{name}` nie wczytał się: {}", rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "Szablon `{name}` nie mieści się na tym ekranie: przyciski potrzebują {} szerokości, a \
             obok paska bocznego mają {available}", pixels(*needed)
        ),
        FitArea::PageHeight => format!(
            "Szablon `{name}` nie mieści się na tym ekranie: przyciski potrzebują {} wysokości, a \
             panel ma {available}",
            pixels(*needed)
        ),
        FitArea::SidebarHeight => format!(
            "Szablon `{name}` nie mieści się na tym ekranie: pasek boczny potrzebuje {} wysokości, \
             a panel ma {available}", pixels(*needed)
        ),
        FitArea::SidebarWidth => format!(
            "Pasek boczny szablonu `{name}` jest za wąski: przyciski potrzebują {} szerokości, a \
             mają {available}",
            pixels(*needed)
        ),
    }
}

/// In the place `at` of a template, a JSON pointer, with its preposition: empty
/// for all of it.
fn place(at: &str) -> String {
    if at.is_empty() {
        "na najwyższym poziomie szablonu".into()
    } else {
        format!("w `{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "plik nie jest prawidłowym plikiem YAML".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!(
            "plik nie jest prawidłowym plikiem YAML: błąd w wierszu {line}, w kolumnie {column}"
        ),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("klucz `{key}` występuje dwa razy {}", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "klucz `{key}` występuje dwa razy {} (ten fragment zaczyna się w wierszu {line}, w kolumnie {column})",
            place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"wartość `schema_version` musi być w cudzysłowie, np. "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth nie obsługuje formatu {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("brakuje pola `{field}`"),
        TemplateError::Number { field } => format!("pole liczbowe `{field}` jest nieprawidłowe"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (język `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("krok {step} w `{id}`: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (stan {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!("nieprawidłowy styl w `{id}`: {}", template_error(error))
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => {
            format!("nie udało się odczytać `{path}`: {detail}")
        }
        ReadProblem::Unreadable { reference, detail } => {
            format!("nie udało się odczytać `{reference}`: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` nie jest nazwą pliku szablonu")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` nie jest folderem z plikiem template.yaml")
        }
        ReadProblem::NotAKey { key } => {
            format!("`{key}` nie jest identyfikatorem żadnego szablonu")
        }
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("brakuje pola `{field}` {}", place(at)),
        ShapeProblem::NotAllowed { fields } => match fields[..] {
            [_] => format!("{} jest nieznane pole: {}", place(at), list(fields)),
            _ => format!("{} są nieznane pola: {}", place(at), list(fields)),
        },
        ShapeProblem::WrongType { expected } => {
            let what = if at.is_empty() {
                "szablon".into()
            } else {
                format!("`{at}`")
            };
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what} ma zły typ; wymagany typ: {one}"),
                _ => format!("{what} ma zły typ; dozwolone typy: {}", types.join(", ")),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "wartość {value} jest niedozwolona {}; możliwe wartości: {}",
            place(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("wartość {} jest poza dozwolonym zakresem", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("wartość {value} {} nie ma wymaganego formatu", place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "szablon jest nieprawidłowy".into(),
        ShapeProblem::Other(_) => format!("to, co jest {}, jest nieprawidłowe", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "wartość pusta",
        ShapeType::Boolean => "wartość logiczna",
        ShapeType::Integer => "liczba całkowita",
        ShapeType::Number => "liczba",
        ShapeType::Text => "tekst",
        ShapeType::List => "lista",
        ShapeType::Map => "mapa",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("w `{text}`: `{name}` nie jest nazwą żadnego klawisza")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("w `{text}`: `{name}` nie jest klawiszem modyfikującym (shift, ctrl, alt, win)")
        }
        KeyProblem::Twice { text, code } => {
            format!("w `{text}`: klawisz o kodzie {code} występuje dwa razy")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => {
            "szablon w jednym pliku nie może używać obrazów; umieść go w folderze z plikiem \
             template.yaml"
                .into()
        }
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` wychodzi poza folder szablonu")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("nie udało się odczytać `{path}`: {detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` nie jest zwykłym plikiem"),
        ImageProblem::TooLarge { path, bytes, max } => {
            format!(
                "plik `{path}` jest za duży: ma {}, a limit to {max}",
                count_bytes(*bytes)
            )
        }
        ImageProblem::Grew { path, max } => format!("plik `{path}` ma ponad {}", count_bytes(*max)),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` to ikona Plinth: jej miejsce jest w `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("w `{name}` brakuje folderu; pisze się np. `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` nie jest nazwą ikony: pisze się `lucide:<nazwa>` lub \
             `game:<folder>/<nazwa>`"
        ),
        IconProblem::Unknown { name } => format!("Plinth nie ma ikony `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "nieprawidłowy motyw: `{token}` nie ma wartości; kolor trzeba podać w cudzysłowie, np. \
             \"#1e1e2e\", bo w YAML znak # bez cudzysłowu zaczyna komentarz"
        ),
        ThemeProblem::BaseNotAName => "nieprawidłowy motyw: `base` musi być nazwą motywu".into(),
        ThemeProblem::NotANameOrAMap => {
            "nieprawidłowy motyw: `theme` musi być nazwą motywu lub mapą".into()
        }
        ThemeProblem::Invalid(invalid) => format!("nieprawidłowy motyw: {}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}`", id.as_str()),
        Location::Named(part) => named(part),
        Location::View(view) => shown(view),
        Location::Template => "przycisk".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("strona `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("strona `{id}` w folderze `{folder}`"),
        NamedPart::Folder(id) => format!("folder `{id}`"),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("strona `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("strona `{}` w folderze `{folder}`", view.page())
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
        InvalidCode::UnknownAction(action) => format!("akcja `{action}` nie istnieje"),
        InvalidCode::EmptyTemplate => "szablon nie ma żadnej strony".into(),
        InvalidCode::DuplicateComponentId(id) => format!(
            "więcej niż jeden przycisk ma id `{id}`"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` nie może być id strony: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("więcej niż jedna strona ma id `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("`{id}` nie może być id folderu: {}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("więcej niż jeden folder ma id `{id}`"),
        InvalidCode::InvalidTitle { reason } => {
            format!("tytuł szablonu jest nieprawidłowy: {}", bad_title(*reason))
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "strona lub folder".into(),
            };
            format!("{whose} ma nieprawidłową nazwę: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "sekwencja klawiszy jest pusta".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "sekwencja klawiszy jest za długa: ma {}, a może mieć najwyżej {max}", steps(*len)
        ),
        InvalidCode::InvalidChord { code } => {
            format!("klawisz o kodzie {code} występuje dwa razy w jednej kombinacji")
        }
        InvalidCode::InvalidPageReference(id) => format!("strona `{id}` nie istnieje"),
        InvalidCode::InvalidFolderReference(id) => format!("folder `{id}` nie istnieje"),
        InvalidCode::FolderUnreachable(id) => format!(
            "do folderu `{id}` nie da się wejść ani ze stron, ani z paska bocznego"
        ),
        InvalidCode::FolderWithoutExit(view) => format!(
            "{} nie ma drogi powrotnej: dodaj `app.back`, `app.home` lub `app.go_to_page` na niej \
             albo na pasku bocznym",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` nie jest prawidłową nazwą tokenu")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("token `{token}` jest zdefiniowany dwa razy")
        }
        InvalidCode::UnknownToken(token) => format!("token `{token}` nie istnieje"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "token `{token}` wymaga {}",
            match expected {
                TokenKind::Color =>
                    r##"koloru, np. "#1e1e2e" lub "#1e1e2e80" z przezroczystością"##,
                TokenKind::Dimension => r#"rozmiaru w pełnych pikselach, np. "64px""#,
                TokenKind::Duration => r#"czasu w pełnych milisekundach, np. "200ms""#,
                TokenKind::FontWeight =>
                    r#"grubości pisma od 1 do 1000 lub nazwy, np. "bold""#,
                TokenKind::Number => "liczby z najwyżej dwoma miejscami po przecinku, np. 1.2",
                TokenKind::FontFamily => "listy nazw czcionek",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("token `{token}` jest stały i szablon nie może go zmienić")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("token `{token}` może zmienić tylko motyw, a nie szablon")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "token `{token}` to kolor tekstu lub ikony i musi być nieprzezroczysty, np. \
                 \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "token `{token}` to tło, pod którym nic nie ma, i musi być nieprzezroczysty, np. \
                 \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!(
                    "token `{token}` nie może być aliasem `{target}`: taki token nie istnieje")
            }
            AliasProblem::OfAlias => format!(
                "token `{token}` nie może być aliasem `{target}`: to też jest alias, a alias musi \
                 wskazywać token z własną wartością"
            ),
            AliasProblem::OtherKind => format!(
                "token `{token}` nie może być aliasem `{target}`: ten token ma wartość innego \
                 typu"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("motyw `{name}` nie istnieje; dostępne motywy: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!(
                "token `{token}` ma wartość {value}; dozwolone wartości: od {min} do {max}")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "token `{token}` wymaga listy z co najmniej jedną nazwą czcionki, złożoną tylko z \
             liter, cyfr, spacji i łączników"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "{}: przyciski `{a}` i `{b}` zajmują tę samą komórkę",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("przyciski `{a}` i `{b}` zajmują tę samą komórkę")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("siatka strony wymaga {needed} px wysokości")
                }
                FitArea::PageWidth => {
                    format!("siatka strony wymaga {needed} px szerokości")
                }
                FitArea::SidebarHeight => {
                    format!("pasek boczny wymaga {needed} px wysokości")
                }
                FitArea::SidebarWidth => {
                    format!("pasek boczny wymaga {needed} px szerokości")
                }
            };
            format!(
                "motyw nie mieści się na panelu: {what}, a dostępne jest tylko {available} px")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` nie jest prawidłową ścieżką obrazu: {}",
            match reason {
                PathProblem::Parent => "nie może zawierać `..`",
                PathProblem::TooManyParts => "ma więcej niż 4 części",
                PathProblem::BadPart => {
                    "każda część musi zaczynać się od litery lub cyfry i może zawierać tylko \
                     litery, cyfry, `.`, `_` i `-`, najwyżej 64 znaki"
                }
                PathProblem::Extension => {
                    "musi kończyć się na `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` lub `.svg`, \
                     małymi literami"
                }
                PathProblem::Reserved =>
                    "zawiera nazwę, którą Windows rezerwuje dla urządzenia",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "obraz przycisku",
                ImageUse::Icon => "ikona",
                ImageUse::Background => "tło",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("ma {width}x{height}, a limit to {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("ma {}, a limit to {max}", count_bytes(*bytes))
                }
            };
            format!("plik `{path}` jest za duży jako {what}: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth nie obsługuje pliku `{path}`: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` nie jest plikiem {}", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "obrazy szablonu przekraczają 64 pliki lub 16 MiB".into()
        }
        InvalidCode::UnknownImage(index) => format!("szablon nie ma obrazu {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "przycisk nie może zmieniać tokenu `{token}`; jego `style` przyjmuje tylko \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, `color.button.halo.rest`, \
             `color.button.shadow` i `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} jest na pasku bocznym, który nie przyjmuje `{field}`",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} to przycisk blokady, więc nie może być nieaktywny przy zablokowanym panelu",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => format!(
            "{} ma {steps}, a może mieć najwyżej {max}",
            who(at), steps = steps(*len)
        ),
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{} ma `{field}: {ms}`; dozwolone wartości: od 1 do {}",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} przytrzymuje listę klawiszy, a `{field}` przyjmuje tylko jeden klawisz lub jedną \
             kombinację",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{} może mieć tylko jedno z tych pól: `hold`, `loop` lub `repeat`",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{} ma `stop_on_key`, ale nie przytrzymuje żadnego klawisza",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{} powtarza się co {ms} ms, a minimum to {} ms",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{} nie może mieć `{action}` w `loop`", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} powtarza się podczas przytrzymania, więc nie może mieć `long_press` ani \
             `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "{}: kroki kończą się pauzą, która nic nie daje",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{} trwa {ms} ms, a naciśnięcie może trwać najwyżej {max} ms",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{} nie może mieć `{action}` w swoich krokach", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{} nie może mieć `{}` w `{gesture}`",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} przyjmuje tylko stuknięcie, więc nie może mieć `{gesture}`",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` ma `{field}: {ms}`; dozwolone wartości: od {min} do {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "{} ma język `{language}`; język zapisuje się jako `es`, `es-ES` lub `zh-Hans`",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{} ma {} w różnych językach, ale bez angielskiego; dodaj `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{} ma `languages`, a do tego {} w różnych językach; użyj tylko jednego z tych \
             sposobów",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{} ma format zegara `{format}`; można w nim użyć HH, mm, ss, dd, MM, yyyy oraz `:`, \
             `/`, `-`, `.` lub spacji",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} podaje `{param}` dla `{source_name}`, a to źródło go nie przyjmuje",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{} nie może mieć `show` razem z `hold`, `loop` lub `repeat`",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{} nie może mieć `show`: stuknięcie wywołuje akcję panelu",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{} nic nie robi i nic nie pokazuje", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{} ma `widget`, który nie przyjmuje `{field}`", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} podaje widgetowi `{param}`, a to nie jest liczba całkowita, `true`, `false` ani opcja", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{} ma `long_press` lub `double_tap`, ale nie ma zwykłego stuknięcia",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} pokazuje `self.toggle`, ale nie ma stuknięcia, które by go zmieniało",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} podaje `every_ms` dla `self.toggle`, a to źródło zmienia się po stuknięciu",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{} nie ma stuknięcia, ale dodaje je język `{language}`",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{} ma `states` dla `{source_name}`, a to źródło pokazuje tekst",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{} ma stan z `{condition}` dla `{source_name}`, a to źródło używa `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!("{}: jeden ze stanów ma stuknięcie, a sam przycisk nie", who(at))
        }
        InvalidCode::PanelActionInState => format!(
            "{}: stuknięcie w jednym ze stanów wywołuje akcję panelu, a stan może tylko wysyłać \
             klawisze",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{} ma stan z własnym stuknięciem, a ono zawsze robi to samo",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (stan {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (język `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth nie obsługuje formatu {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "tekst",
        ByLanguage::Keys => "klawisze",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "jest puste",
        IdProblem::TooLong => "ma ponad 64 znaki",
        IdProblem::BadStart => "musi zaczynać się od małej litery",
        IdProblem::BadCharacter => "może zawierać tylko małe litery, cyfry i `_`",
        IdProblem::Root => "Plinth rezerwuje je dla głównego poziomu szablonu",
        IdProblem::NoDeck => "musi mieć postać `<folder>/<strona>`",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "zawiera podział wiersza",
        NameProblem::Empty => "jest pusta",
        NameProblem::TooLong => "ma ponad 24 znaki",
    }
}

/// `n` and the word for it.
fn count(n: u64, forms: Forms<'_>) -> String {
    format!("{n} {}", plural(UiLanguage::Polish, n, forms))
}

fn steps(n: usize) -> String {
    count(
        u64::try_from(n).unwrap_or(u64::MAX),
        Forms {
            one: "krok",
            few: "kroki",
            many: "kroków",
        },
    )
}

fn count_bytes(n: u64) -> String {
    count(
        n,
        Forms {
            one: "bajt",
            few: "bajty",
            many: "bajtów",
        },
    )
}

/// In the genitive, after what needs them.
fn pixels(n: u32) -> String {
    count(
        n.into(),
        Forms {
            one: "piksela",
            few: "pikseli",
            many: "pikseli",
        },
    )
}

/// In the genitive, after "out of".
fn events(n: usize) -> String {
    count(
        u64::try_from(n).unwrap_or(u64::MAX),
        Forms {
            one: "zdarzenia",
            few: "zdarzeń",
            many: "zdarzeń",
        },
    )
}
