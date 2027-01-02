//! French.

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

pub struct French;

impl Catalogue for French {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Modèles".into(),
            Label::BuiltIn => "Intégrés".into(),
            Label::MyTemplates => "Mes modèles".into(),
            Label::NoTemplates => "(aucun)".into(),
            Label::LockedLine => {
                "Panneau verrouillé : déverrouillez-le pour changer de modèle".into()
            }
            Label::ImportItem => "Importer un profil Stream Deck…".into(),
            Label::ReloadTemplates => "Recharger les modèles".into(),
            Label::OpenTemplatesFolder => "Ouvrir le dossier des modèles".into(),
            Label::Settings => "Paramètres…".into(),
            Label::Quit => "Quitter".into(),
            Label::PlinthSettings => "Paramètres de Plinth".into(),
            Label::ImportProfile => "Importer un profil Stream Deck".into(),
            Label::ProfileFiles => "Profil Stream Deck".into(),
            Label::ChooseTemplateFolder => "Choisir où placer le modèle".into(),
            Label::SaveReport => "Enregistrer le rapport d’importation".into(),
            Label::ChooseProgram => "Choisir un programme".into(),
            Label::ProgramFiles => "Programme".into(),
            Label::ChoosePicture => "Choisir une image".into(),
            Label::PictureFiles => "Images".into(),
            Label::Invalid { name } => format!("{name} (non valide)"),
            Label::Display { number } => format!("Écran {number}"),
            Label::BlankHome => "Accueil".into(),
            Label::BlankBack => "Retour".into(),
            Label::BlankLock => "Verrou".into(),
            Label::BlankMouse => "Souris".into(),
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
            ProfileError::NotAProfile => format!("`{file}` n’est pas un profil Stream Deck"),
            ProfileError::Version(version) => format!(
                "`{file}` est un profil Stream Deck de version {version}, que Plinth ne peut pas \
                 encore importer"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` contient un fichier dont le chemin sort du profil")
            }
            ProfileError::TooManyFiles => format!("`{file}` contient trop de fichiers"),
            ProfileError::TooLarge => format!("`{file}` est trop volumineux pour être importé"),
            ProfileError::FileTooLarge => {
                format!("`{file}` contient un fichier trop volumineux pour être importé")
            }
            ProfileError::BadFile { path, why } => {
                format!(
                    "`{file}` contient un fichier que Plinth ne peut pas lire, `{path}` : {why}"
                )
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` ne contient rien que Plinth puisse importer")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("Windows a refusé la touche : {}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` est déjà dans la liste"),
            Failure::NotAProgram { file } => format!("`{file}` n’est pas un programme"),
            Failure::ExplorerRefused => "L’Explorateur Windows ne peut pas avoir de modèle".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. Aucun lanceur ne s’affichera tant que vous n’aurez pas corrigé le fichier \
                 et choisi « Recharger les modèles » dans la zone de notification.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => template(refusal.shown(UiLanguage::French), &refusal.why),
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "large" } else { "haut" };
                let needed = pixels(needed);
                format!(
                    "`{name}` ne tient pas sur cet écran : ses boutons ont besoin de {needed} de \
                     {side}, et ils en ont {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => {
                format!("Impossible d’ouvrir la boîte de dialogue : {why}")
            }
            Failure::NoImport => "Aucun profil n’est en cours d’importation.".into(),
            Failure::NothingToImport { file } => {
                format!("Il n’y a rien à importer de `{file}`.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl French {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("Impossible de lire `{file}` : {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("Impossible de préparer `{file}` : {why}"),
            ImportProblem::DoesNotLoad(error) => format!(
                "Le modèle obtenu avec `{file}` ne peut pas être chargé : {}",
                template_error(error)
            ),
        }
    }
}

/// `n` and the word for it: 0 and 1 take the singular.
fn count(n: u64, one: &str, many: &str) -> String {
    let forms = Forms {
        one,
        few: many,
        many,
    };
    format!("{n} {}", plural(UiLanguage::French, n, forms))
}

fn steps(n: usize) -> String {
    count(n as u64, "étape", "étapes")
}

fn pixels(n: u32) -> String {
    count(n.into(), "pixel", "pixels")
}

fn bytes_of(n: u64) -> String {
    count(n, "octet", "octets")
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("Impossible d’écrire le modèle : {why}"),
        NotWritten::Report(why) => format!("Impossible d’écrire le rapport : {why}"),
        NotWritten::ReportOfATemplate => {
            "Ce profil donne un modèle : son rapport se place à côté de lui.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "Il n’y a pas de dossier pour {LAUNCHERS_FILE} : les lanceurs du modèle n’ont pas \
             été ajoutés."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}. Les lanceurs du modèle n’y ont donc pas été ajoutés.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "Impossible d’écrire {LAUNCHERS_FILE} ({why}) : les lanceurs du modèle n’ont pas été \
             ajoutés."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => format!(
            "C’est une action du plugin {plugin} ({action}) : Plinth n’exécute pas les plugins."
        ),
        NoteReason::Unsupported { action } => format!(
            "C’est une action de Stream Deck que Plinth ne sait pas encore convertir ({action})."
        ),
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth ne connaît pas cette touche (touche Qt {qt}, touche virtuelle {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Il y avait plusieurs combinaisons de touches : seule la première est conservée.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Cmd est devenu Ctrl (c’était {original}) : un raccourci d’une application macOS peut \
             avoir un autre effet ici."
        ),
        NoteReason::DefaultPageIgnored => {
            "La page par défaut du profil n’est pas importée.".into()
        }
        NoteReason::EmptyPage => {
            "La page ne contenait rien que Plinth puisse importer : elle n’est pas importée.".into()
        }
        NoteReason::Dial => "Les molettes et les bandes tactiles ne sont pas importées.".into(),
        NoteReason::OrphanFolder => {
            "Aucun bouton du modèle n’ouvre ce dossier : il n’est pas importé.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Ce bouton menait à la page {index}, que le modèle n’a pas.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "Son action multiple n’est pas convertible en étapes de bouton : {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "Son second état envoyait une autre touche : les deux états envoient celle du premier.".into()
        }
        NoteReason::ImageRejected { why } => {
            format!("Son image n’est pas importée : {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "Son image n’est pas importée : avec elle, les images du modèle dépasseraient \
             64 fichiers ou 16 Mio."
                .into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "Ce bouton ouvre `{target}`, alors qu’un lanceur n’ouvre qu’un lien web ou un programme situé \
             sur un lecteur Windows, sans arguments."
        ),
    }
}

/// After what it is about, the multi action, which is the subject.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => {
            "elle contient une action que Plinth ne peut pas lire".into()
        }
        StepsProblem::UnknownKey { qt, vk } => format!(
            "elle contient un raccourci dont Plinth ne connaît pas la touche (touche Qt {qt}, \
             touche virtuelle {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "elle contient un raccourci que Plinth ne peut pas envoyer ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => {
            "elle contient une attente que Plinth ne peut pas lire".into()
        }
        StepsProblem::OtherAction { action } => {
            format!("elle contient une action qui n’est ni un raccourci ni une attente ({action})")
        }
        StepsProblem::NoKeys => "elle n’envoie aucune touche".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("elle a {}, pour un maximum de {max}", steps(*len))
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "elle a `{field}: {ms}`, qui doit être compris entre 1 et {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("elle dure {ms} ms, alors qu’un appui ne peut pas dépasser {max} ms")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` n’est pas dans le profil"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` n’est pas un fichier PNG, WebP, JPEG, GIF ou SVG")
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
            format!("`{name}` ne fait pas partie des lanceurs affichés")
        }
        LaunchError::NotOpened { name, why } => format!("Impossible d’ouvrir {name} : {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "le code {} ne correspond à aucune touche de Windows et Plinth ne sait pas \
                 l’envoyer",
                code.get()
            )
        }
        InputError::Refused { sent, total } => format!(
            "SendInput a transmis {} sur {total}",
            count(*sent as u64, "événement", "événements")
        ),
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("Impossible de lire {file} : {why}"),
        StoreProblem::NotValid(why) => format!("{file} n’est pas valide : {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} n’est pas valide : `{name}` n’a pas de programme")
        }
        StoreProblem::NotWritten(why) => format!("Impossible d’écrire {file} : {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("Impossible de lire {LAUNCHERS_FILE} : {why}")
        }
        LaunchersFileError::NotValid(why) => format!("{LAUNCHERS_FILE} n’est pas valide : {why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE} : `{name}` n’est pas un nom valide ; il faut de 1 à 32 lettres \
             minuscules, chiffres, `_` ou `-`, en commençant par une lettre ou un chiffre"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE} : le lanceur `{name}` y figure deux fois")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE} : la cible du lanceur `{name}` est vide")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` n’est plus dans son dossier"),
        Refusal::Locked => {
            "Le panneau est verrouillé : déverrouillez-le pour changer de modèle".into()
        }
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => not_loaded(name, &template_error(error)),
    }
}

fn not_loaded(name: &str, why: &str) -> String {
    format!("`{name}` n’a pas pu être chargé : {why}")
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "Il a mis trop de temps à répondre trois fois de suite.",
        WidgetError::OutOfMemory => "Il a demandé trop de mémoire trois fois de suite.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Il a échoué trois fois de suite.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!("`{file}` n’est pas dans un format que Plinth peut utiliser : PNG, JPG, WebP, GIF ou SVG."),
        PictureProblem::Broken { file, reason } => {
            format!("Impossible de lire `{file}` : {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "une icône",
                ImageUse::ButtonImage => "une image de bouton",
                ImageUse::Background => "un fond",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` mesure {measured}, et le maximum pour {what} est de {limit}."),
                false => format!("`{file}` pèse {measured}, et le maximum pour {what} est de {limit}."),
            };
            format!("{why} Les images animées et les SVG ne sont pas réduits.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!("`{file}` est trop lourd pour être ouvert : le maximum est de {}.", weight(*max))
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!("`{file}` mesure {width} × {height} : le maximum est de {} mégapixels.", max / 1_000_000),
        PictureProblem::Unreadable { file, detail } => format!("Impossible de lire `{file}` : {detail}"),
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
    super::weight(bytes, ',', ["Ko", "Mo"])
}

/// What is wrong with an image that is not read.
fn not_supported(reason: UnsupportedImage) -> &'static str {
    match reason {
        UnsupportedImage::Truncated => "le fichier est incomplet",
        UnsupportedImage::ZeroSize => "sa taille est nulle",
        UnsupportedImage::PngFirstChunk => "son premier bloc n’est pas IHDR",
        UnsupportedImage::WebpFirstChunk => "son premier bloc n’est ni VP8, ni VP8L, ni VP8X",
        UnsupportedImage::RiffSize => "la taille indiquée par RIFF n’est pas celle du fichier",
        UnsupportedImage::NotAKeyFrame => "son image VP8 n’est pas une image clé",
        UnsupportedImage::NoVp8lSignature => "il manque la signature VP8L",
        UnsupportedImage::NoFrameHeader => "il manque l’en-tête qui donne ses dimensions",
        UnsupportedImage::UnsupportedJpeg => "ce type de JPEG n’est pas compatible",
        UnsupportedImage::UnknownBlock => "il contient un bloc inconnu",
        UnsupportedImage::NoSvgNamespace => "il manque l’espace de noms SVG",
        UnsupportedImage::Undecodable => "son contenu n’est pas une image, ou il est endommagé",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("Le fichier `{file}` est un lien ou ne peut pas être ouvert."),
        ByHand::NotYaml => format!("Le fichier `{file}` n’est pas un YAML que Plinth peut lire."),
        ByHand::TooLarge => format!("Le fichier `{file}` ne peut pas dépasser 64 Ko."),
        ByHand::UnknownVersion => format!("Le fichier `{file}` n’indique pas `version: 1`."),
        ByHand::WrongKind => {
            format!("Dans le fichier `{file}`, `looks` n’est pas écrit comme il faut.")
        }
        ByHand::TooMuch => {
            "Ce modèle a dans `widgets/` plus que ce que Plinth lit pour le modifier.".to_string()
        }
        ByHand::Shortcuts => {
            format!("Le fichier `{file}` utilise des raccourcis YAML, les signes & et *.")
        }
    };
    format!("{why} On ne peut le modifier qu’à la main.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` utilise des raccourcis YAML, les signes & et *. On ne peut le modifier qu’à la main, dans son fichier."),
        EditError::Unreadable => format!("Tel qu’il est écrit, `{name}` ne peut être modifié qu’à la main, dans son fichier."),
        EditError::Changed => format!("Le fichier de `{name}` a changé depuis que vous l’avez ouvert : rien n’a été enregistré."),
        EditError::WidgetChanged(file) => format!("Le fichier `{file}` a changé depuis que vous l’avez ouvert : rien n’a été enregistré."),
        EditError::HalfSaved { file, why } => format!("Le fichier `{file}` a été enregistré, mais pas le modèle. Enregistrez à nouveau pour écrire ce qui manque. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Impossible d’écrire ce changement sans toucher à autre chose dans le fichier. Rien n’a été enregistré : faites-le à la main.".into(),
        EditError::OriginalGone => "Plinth n’a plus la version à laquelle revenir : il manquerait quelque chose. Rien n’a été enregistré : abandonnez les modifications.".into(),
        EditError::NoName(_) => "Il manque le nom du bouton.".into(),
        EditError::NoAction(_) => "Choisissez ce que fait le bouton.".into(),
        EditError::NoFolderName(_) => "Il manque le nom du dossier.".into(),
        EditError::NoWayIn(which) => format!("Plus rien n’ouvrirait le dossier `{which}`."),
        EditError::NoWayOut(which) => format!("Il n’y aurait aucun moyen de revenir du dossier `{which}`."),
        EditError::EmptyPage { name: which, .. } => format!("La page `{which}` n’aurait plus de boutons."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Pour contenir des images ou les couleurs d’un widget, le modèle doit être un dossier, `{folder}`. Rien n’a été enregistré."),
        EditError::System(why) => format!("Rien n’a été enregistré : {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "contient un saut de ligne",
        TitleProblem::Empty => "est vide",
        TitleProblem::TooLong => "dépasse 40 caractères",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` est sur le panneau, qui est verrouillé : déverrouillez-le pour supprimer ce modèle.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("Impossible de supprimer `{name}`. Un autre programme l’utilise peut-être : fermez ce programme et réessayez. ({why})")
        }
        LibraryError::Bin(why) => format!("Impossible de supprimer `{name}` : {why}"),
        LibraryError::Builtin => {
            format!("`{name}` est fourni avec Plinth et ne change pas : dupliquez-le et modifiez la copie.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("Le titre {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Un autre de vos modèles s’appelle déjà `{title}`.")
        }
        LibraryError::Read(error) => {
            format!("Impossible de copier `{name}` : {}", template_error(error))
        }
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
        return not_loaded(name, &rule(error));
    };
    let needed = pixels(*needed);
    match area {
        FitArea::PageWidth => format!(
            "`{name}` ne tient pas sur cet écran : ses boutons ont besoin de {needed} de large, \
             et il y en a {available} à côté de la barre latérale"
        ),
        FitArea::PageHeight => format!(
            "`{name}` ne tient pas sur cet écran : ses boutons ont besoin de {needed} de haut, \
             et le panneau en a {available}"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` ne tient pas sur cet écran : sa barre latérale a besoin de {needed} de \
             haut, et le panneau en a {available}"
        ),
        FitArea::SidebarWidth => format!(
            "La barre latérale de `{name}` est trop étroite : ses boutons ont besoin de {needed} \
             de large, et il y en a {available}"
        ),
    }
}

/// The place `at` of a template, a JSON pointer: empty for all of it.
fn place(at: &str) -> String {
    if at.is_empty() {
        "la racine du modèle".into()
    } else {
        format!("`{at}`")
    }
}

/// The same place, as where something is.
fn within(at: &str) -> String {
    if at.is_empty() {
        "à la racine du modèle".into()
    } else {
        format!("dans `{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "le fichier n’est pas du YAML valide".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!(
            "le fichier n’est pas du YAML valide : erreur à la ligne {line}, colonne {column}"
        ),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("la clé `{key}` figure deux fois {}", within(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "la clé `{key}` figure deux fois {}, qui commence à la ligne {line}, colonne {column}",
            within(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` doit être entre guillemets, comme "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth ne prend pas en charge le format {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("il manque `{field}`"),
        TemplateError::Number { field } => {
            format!("le champ numérique `{field}` n’est pas valide")
        }
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (langue `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("étape {step} de `{id}` : {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (état {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!(
                "le style de `{id}` n’est pas valide : {}",
                template_error(error)
            )
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => format!("impossible de lire `{path}` : {detail}"),
        ReadProblem::Unreadable { reference, detail } => {
            format!("impossible de lire `{reference}` : {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` n’est pas un nom de fichier de modèle")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` n’est pas un dossier contenant un fichier template.yaml")
        }
        ReadProblem::NotAKey { key } => format!("`{key}` n’est la clé d’aucun modèle"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("il manque `{field}` {}", within(at)),
        ShapeProblem::NotAllowed { fields } => {
            let forms = Forms {
                one: "champ inconnu",
                few: "champs inconnus",
                many: "champs inconnus",
            };
            format!(
                "{} {} : {}",
                plural(UiLanguage::French, fields.len() as u64, forms),
                within(at),
                list(fields)
            )
        }
        ShapeProblem::WrongType { expected } => {
            let what = if at.is_empty() {
                "le modèle".into()
            } else {
                place(at)
            };
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what} doit être de type {one}"),
                _ => format!(
                    "{what} doit être de l’un de ces types : {}",
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{value} n’est pas accepté {} ; les valeurs possibles sont {}",
            within(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("la valeur de {} est hors des limites permises", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("{value} n’a pas le format attendu {}", within(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "le modèle n’est pas valide".into(),
        ShapeProblem::Other(_) => format!("le contenu de {} n’est pas valide", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "null",
        ShapeType::Boolean => "booléen",
        ShapeType::Integer => "nombre entier",
        ShapeType::Number => "nombre",
        ShapeType::Text => "texte",
        ShapeType::List => "liste",
        ShapeType::Map => "dictionnaire",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("dans `{text}`, `{name}` n’est le nom d’aucune touche")
        }
        KeyProblem::NotAModifier { name, text } => format!(
            "dans `{text}`, `{name}` n’est pas une touche de modification (shift, ctrl, alt, win)"
        ),
        KeyProblem::Twice { text, code } => {
            format!("dans `{text}`, la touche {code} figure deux fois")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "un modèle d’un seul fichier ne peut pas utiliser d’images ; \
                                     placez-le dans un dossier, sous le nom template.yaml"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` sort du dossier du modèle")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("impossible de lire `{path}` : {detail}")
        }
        ImageProblem::NotARegularFile { path } => {
            format!("`{path}` n’est pas un fichier ordinaire")
        }
        ImageProblem::TooLarge { path, bytes, max } => format!(
            "`{path}` est trop volumineux : il pèse {}, pour un maximum de {max}",
            bytes_of(*bytes)
        ),
        ImageProblem::Grew { path, max } => format!("`{path}` dépasse {}", bytes_of(*max)),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` est une icône de Plinth : elle se met dans `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("`{name}` doit inclure son dossier, comme `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` n’est pas un nom d’icône : il s’écrit `lucide:<nom>` ou \
             `game:<dossier>/<nom>`"
        ),
        IconProblem::Unknown { name } => format!("Plinth n’a pas d’icône `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "le thème n’est pas valide : `{token}` n’a pas de valeur ; une couleur se met entre \
             guillemets, comme \"#1e1e2e\", car en YAML un # sans guillemets commence un \
             commentaire"
        ),
        ThemeProblem::BaseNotAName => {
            "le thème n’est pas valide : `base` doit être le nom d’un thème".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "le thème n’est pas valide : `theme` doit être le nom d’un thème ou un dictionnaire"
                .into()
        }
        ThemeProblem::Invalid(invalid) => {
            format!("le thème n’est pas valide : {}", rule(invalid))
        }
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
        Location::Template => "un bouton".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("la page `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("la page `{id}` du dossier `{folder}`"),
        NamedPart::Folder(id) => format!("le dossier `{id}`"),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("la page `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("la page `{}` du dossier `{folder}`", view.page())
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
        InvalidCode::UnknownAction(action) => format!("l’action `{action}` n’existe pas"),
        InvalidCode::EmptyTemplate => "le modèle n’a aucune page".into(),
        InvalidCode::DuplicateComponentId(id) => {
            format!("plusieurs boutons ont l’identifiant `{id}`")
        }
        InvalidCode::InvalidPageId { id, reason } => format!(
            "`{id}` ne convient pas comme identifiant de page : {}",
            bad_id(*reason)
        ),
        InvalidCode::DuplicatePageId(id) => format!("plusieurs pages ont l’identifiant `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => format!(
            "`{id}` ne convient pas comme identifiant de dossier : {}",
            bad_id(*reason)
        ),
        InvalidCode::DuplicateFolderId(id) => {
            format!("plusieurs dossiers ont l’identifiant `{id}`")
        }
        InvalidCode::InvalidTitle { reason } => {
            format!(
                "le titre du modèle n’est pas valide : il {}",
                bad_title(*reason)
            )
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "une page ou un dossier".into(),
            };
            format!("{whose} a un nom non valide : {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "la séquence de touches est vide".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "la séquence de touches est trop longue : elle a {}, pour un maximum de {max}",
            steps(*len)
        ),
        InvalidCode::InvalidChord { code } => {
            format!("la touche {code} figure deux fois dans une combinaison")
        }
        InvalidCode::InvalidPageReference(id) => format!("la page `{id}` n’existe pas"),
        InvalidCode::InvalidFolderReference(id) => format!("le dossier `{id}` n’existe pas"),
        InvalidCode::FolderUnreachable(id) => format!(
            "rien ne mène au dossier `{id}`, ni depuis les pages ni depuis la barre latérale"
        ),
        InvalidCode::FolderWithoutExit(view) => format!(
            "impossible de revenir en arrière depuis {} : mettez `app.back`, `app.home` ou \
             `app.go_to_page` sur cette page ou dans la barre latérale",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` n’est pas un nom de token valide")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("le token `{token}` est défini deux fois")
        }
        InvalidCode::UnknownToken(token) => format!("le token `{token}` n’existe pas"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "la valeur du token `{token}` doit être {}",
            match expected {
                TokenKind::Color =>
                    r##"une couleur, comme "#1e1e2e", ou "#1e1e2e80" avec transparence"##,
                TokenKind::Dimension => r#"une dimension en pixels entiers, comme "64px""#,
                TokenKind::Duration => r#"une durée en millisecondes entières, comme "200ms""#,
                TokenKind::FontWeight =>
                    r#"une graisse de police de 1 à 1000 ou un nom comme "bold""#,
                TokenKind::Number => "un nombre à deux décimales au maximum, par exemple 1.2",
                TokenKind::FontFamily => "une liste de noms de polices",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("le token `{token}` est fixe et un modèle ne peut pas le modifier")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("seul un thème peut modifier le token `{token}`, pas un modèle")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "le token `{token}` est une couleur de texte ou d’icône et doit être opaque, \
                 comme \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "le token `{token}` est un fond sans rien en dessous et doit être opaque, \
                 comme \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => {
            match reason {
                AliasProblem::Unknown => {
                    format!("le token `{token}` ne peut pas être un alias de `{target}`, qui n’existe pas")
                }
                AliasProblem::OfAlias => format!(
                    "le token `{token}` ne peut pas être un alias de `{target}`, qui est déjà un \
                 alias : il faut un token qui a sa propre valeur"
                ),
                AliasProblem::OtherKind => format!(
                "le token `{token}` ne peut pas être un alias de `{target}`, qui a un autre type \
                 de valeur"
            ),
            }
        }
        InvalidCode::UnknownTheme { name, known } => {
            format!("le thème `{name}` n’existe pas ; les thèmes sont : {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => format!(
            "la valeur du token `{token}` est {value} et doit être comprise entre {min} et {max}"
        ),
        InvalidCode::InvalidFontFamily(token) => format!(
            "le token `{token}` demande une liste d’au moins un nom de police, avec seulement \
             des lettres, des chiffres, des espaces et des tirets"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "les boutons `{a}` et `{b}` partagent une case sur {}",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("les boutons `{a}` et `{b}` partagent une case")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("la grille de la page a besoin de {needed} px de haut")
                }
                FitArea::PageWidth => {
                    format!("la grille de la page a besoin de {needed} px de large")
                }
                FitArea::SidebarHeight => {
                    format!("la barre latérale a besoin de {needed} px de haut")
                }
                FitArea::SidebarWidth => {
                    format!("la barre latérale a besoin de {needed} px de large")
                }
            };
            format!("le thème ne tient pas dans le panneau : {what} et il n’y en a que {available}")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` n’est pas un chemin d’image valide : {}",
            match reason {
                PathProblem::Parent => "il ne peut pas contenir `..`",
                PathProblem::TooManyParts => "il a plus de 4 parties",
                PathProblem::BadPart => {
                    "chaque partie doit commencer par une lettre ou un chiffre et ne contenir que \
                     des lettres, des chiffres, `.`, `_` et `-`, jusqu’à 64 caractères"
                }
                PathProblem::Extension => {
                    "il doit se terminer par `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` ou `.svg`, \
                     en minuscules"
                }
                PathProblem::Reserved => "il utilise un nom que Windows réserve à un périphérique",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "d’image de bouton",
                ImageUse::Icon => "d’icône",
                ImageUse::Background => "de fond",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("il mesure {width}x{height}, pour un maximum de {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("il pèse {}, pour un maximum de {max}", bytes_of(*bytes))
                }
            };
            format!("`{path}` est trop grand pour servir {what} : {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth ne prend pas en charge `{path}` : {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` n’est pas un fichier {}", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "les images du modèle dépassent 64 fichiers ou 16 Mio".into()
        }
        InvalidCode::UnknownImage(index) => format!("le modèle n’a pas d’image {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "un bouton ne peut pas modifier le token `{token}` ; son `style` n’accepte que \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow` et \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} est dans la barre latérale, qui n’accepte pas `{field}`",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} est le bouton de verrouillage : il doit rester actif quand le panneau est \
             verrouillé",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => {
            format!("{} a {}, pour un maximum de {max}", who(at), steps(*len))
        }
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{} a `{field}: {ms}`, qui doit être compris entre 1 et {}",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} maintient une liste de touches, alors que `{field}` n’accepte qu’une touche ou \
             une combinaison",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{} ne peut avoir qu’un seul de ces champs : `hold`, `loop` ou `repeat`",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{} a `stop_on_key`, mais ne maintient aucune touche",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{} se répète toutes les {ms} ms, et le minimum est de {} ms",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{} ne peut pas avoir `{action}` dans son `loop`", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} se répète tant que l’appui dure et ne peut donc avoir ni `long_press` ni \
             `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "{} termine ses étapes par une attente, qui ne sert à rien",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{} dure {ms} ms, alors qu’un appui ne peut pas dépasser {max} ms",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{} ne peut pas avoir `{action}` dans ses étapes", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{} ne peut pas avoir `{}` dans son `{gesture}`",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} n’accepte que l’appui simple et ne peut donc pas avoir `{gesture}`",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` a `{field}: {ms}`, qui doit être compris entre {min} et {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "{} a la langue `{language}` ; une langue s’écrit comme `es`, `es-ES` ou `zh-Hans`",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{} a {} par langue, mais rien pour l’anglais ; ajoutez `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{} a `languages` et aussi {} par langue ; n’utilisez qu’une des deux formes",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{} a le format d’heure `{format}` ; il s’écrit avec HH, mm, ss, dd, MM, yyyy et \
             `:`, `/`, `-`, `.` ou une espace",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} donne `{param}` à `{source_name}`, qui ne l’accepte pas",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{} ne peut pas avoir `show` avec `hold`, `loop` ou `repeat`",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{} ne peut pas avoir `show` : son appui simple est une action du panneau",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{} ne fait rien et n’affiche rien", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{} a un `widget`, qui n’accepte pas `{field}`", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} donne à son widget un `{param}` qui n’est ni un nombre entier, ni `true`, ni `false`, ni une option", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{} a un `long_press` ou un `double_tap`, mais il manque l’appui simple",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} affiche `self.toggle`, mais n’a pas d’appui simple pour le changer",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} donne `every_ms` à `self.toggle`, qui change avec un appui simple",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{} n’a pas d’appui simple, mais sa langue `{language}` lui en donne un",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{} a `states` pour `{source_name}`, qui affiche du texte",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{} a un état avec `{condition}` pour `{source_name}`, qui utilise `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => format!(
            "{} n’a pas d’appui simple, mais un de ses états lui en donne un",
            who(at)
        ),
        InvalidCode::PanelActionInState => format!(
            "{} a un état dont l’appui simple est une action du panneau, alors qu’un état ne peut \
             qu’envoyer des touches",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{} a un état avec son propre appui simple, alors que cet appui fait toujours la même chose",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (état {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (langue `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth ne prend pas en charge le format {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "un texte",
        ByLanguage::Keys => "des touches",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "il est vide",
        IdProblem::TooLong => "il dépasse 64 caractères",
        IdProblem::BadStart => "il doit commencer par une lettre minuscule",
        IdProblem::BadCharacter => {
            "il ne peut contenir que des lettres minuscules, des chiffres et `_`"
        }
        IdProblem::Root => "Plinth le réserve à la racine du modèle",
        IdProblem::NoDeck => "il doit s’écrire `<dossier>/<page>`",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "il contient un saut de ligne",
        NameProblem::Empty => "il est vide",
        NameProblem::TooLong => "il dépasse 24 caractères",
    }
}
