//! What Plinth says from Rust, in each of its languages: the tray, the titles
//! of its windows and, as text, what its commands answer. The pages have
//! their own texts, in `ui/src/texts`.
//!
//! Every language answers to every [`Label`] with a `match` that names them
//! all, so a text that is missing does not compile.

#![deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]

mod de;
mod en;
mod es;
mod failures;
mod fr;
#[cfg(test)]
mod importing;
mod ja;
mod ko;
mod labels;
mod pl;
mod plural;
mod pt_br;
mod reading;
mod ru;
#[cfg(test)]
mod rules;
#[cfg(test)]
mod ten;
mod zh_hans;

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use plinth_application::{BinError, EditError, TemplateError, ThemeProblem};
use plinth_domain::{choose, LanguageTag, TemplateInvalid};
use plinth_infra::streamdeck::{NoteReason, ProfileError};
use tauri::{Manager, Runtime};

pub use failures::{log_line, Failure};
pub use labels::Label;
pub use reading::ReasonDto;

use crate::library::LibraryError;
use crate::templates::{Refusal, TemplateRefusal};

/// The languages Plinth speaks, in the order its settings list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiLanguage {
    English,
    Spanish,
    BrazilianPortuguese,
    French,
    German,
    Polish,
    Russian,
    SimplifiedChinese,
    Japanese,
    Korean,
}

/// Whether Windows gave only the number of an error, `0x80270028`, as those of
/// the Recycle Bin are: it has no words for them.
fn is_only_a_code(why: &BinError) -> bool {
    why.0.starts_with("0x")
}

/// Every text of one language.
pub trait Catalogue: Sync {
    fn label(&self, label: &Label<'_>) -> String;
    fn failure(&self, failure: &Failure<'_>) -> String;
    /// Why the file of a template does not load. A technical detail stays in
    /// the original, in English.
    fn template_error(&self, error: &TemplateError) -> String;
    /// What the domain refuses of a template, and where: one whole sentence.
    fn rule(&self, invalid: &TemplateInvalid) -> String;
    /// Why something of a Stream Deck profile was left out or changed: one
    /// whole sentence, with its full stop.
    fn note(&self, reason: &NoteReason) -> String;
    /// Why the Stream Deck profile of the file `file` cannot be imported.
    fn profile_error(&self, file: &str, error: &ProfileError) -> String;
}

impl UiLanguage {
    pub const ALL: [UiLanguage; 10] = [
        Self::English,
        Self::Spanish,
        Self::BrazilianPortuguese,
        Self::French,
        Self::German,
        Self::Polish,
        Self::Russian,
        Self::SimplifiedChinese,
        Self::Japanese,
        Self::Korean,
    ];

    /// Those a person can have now.
    pub const OFFERED: &'static [UiLanguage] = &Self::ALL;

    /// How it is written in the preferences, and in the address of a page.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
            Self::BrazilianPortuguese => "pt-BR",
            Self::French => "fr",
            Self::German => "de",
            Self::Polish => "pl",
            Self::Russian => "ru",
            Self::SimplifiedChinese => "zh-Hans",
            Self::Japanese => "ja",
            Self::Korean => "ko",
        }
    }

    /// It as a language of a template or of the system.
    pub fn language(self) -> LanguageTag {
        LanguageTag::parse(self.tag()).expect("every tag of these is one")
    }

    /// How those who speak it call it.
    pub const fn own_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::BrazilianPortuguese => "Português (Brasil)",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Polish => "Polski",
            Self::Russian => "Русский",
            Self::SimplifiedChinese => "简体中文",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
        }
    }

    /// Its texts.
    pub fn catalogue(self) -> &'static dyn Catalogue {
        match self {
            Self::English => &en::English,
            Self::Spanish => &es::Spanish,
            Self::BrazilianPortuguese => &pt_br::BrazilianPortuguese,
            Self::French => &fr::French,
            Self::German => &de::German,
            Self::Polish => &pl::Polish,
            Self::Russian => &ru::Russian,
            Self::SimplifiedChinese => &zh_hans::SimplifiedChinese,
            Self::Japanese => &ja::Japanese,
            Self::Korean => &ko::Korean,
        }
    }

    /// The one of `offered` for who prefers `preferred`, in that order, by the
    /// rule of the templates ([`choose`]).
    pub fn among(preferred: &[LanguageTag], offered: &[UiLanguage]) -> Option<UiLanguage> {
        let declared: BTreeSet<LanguageTag> = offered
            .iter()
            .filter_map(|language| LanguageTag::parse(language.tag()).ok())
            .collect();
        let tag = choose(preferred, &declared)?;
        offered
            .iter()
            .copied()
            .find(|language| language.tag() == tag.as_str())
    }

    /// The one of `offered` for who chose `chosen`, or nothing, on a system in
    /// the languages of `system`, the one they prefer first
    /// ([`UiLanguage::among`]). English when none is theirs.
    pub fn pick(
        chosen: Option<&LanguageTag>,
        system: &[LanguageTag],
        offered: &[UiLanguage],
    ) -> UiLanguage {
        let preferred: Vec<LanguageTag> = chosen.into_iter().chain(system).cloned().collect();
        Self::among(&preferred, offered).unwrap_or(Self::English)
    }

    /// Why something failed, in this language.
    pub fn explain(self, failure: &Failure<'_>) -> String {
        self.catalogue().failure(failure)
    }

    /// Why something failed, in this language, with its original in English if
    /// it is of what a file of a template says.
    pub fn reason(self, failure: &Failure<'_>) -> ReasonDto {
        let mut reason = ReasonDto::from(self.explain(failure));
        if let Failure::Template(TemplateRefusal {
            why: Refusal::DidNotLoad(error),
            ..
        })
        | Failure::Edit {
            error: EditError::Template(error),
            ..
        }
        | Failure::Library {
            error: LibraryError::Read(error) | LibraryError::Edit(EditError::Template(error)),
            ..
        } = failure
        {
            reason.original = self.original(error);
        }
        reason
    }

    /// Why a template does not load, in this language, with its original in
    /// English.
    pub fn read(self, error: &TemplateError) -> ReasonDto {
        ReasonDto {
            message: self.template_error(error),
            original: self.original(error),
        }
    }

    fn template_error(self, error: &TemplateError) -> String {
        self.catalogue().template_error(error)
    }

    /// `error` in English, if this language says it in other words. What is
    /// inside another is what has them or not.
    fn original(self, error: &TemplateError) -> Option<String> {
        fn is_said(error: &TemplateError) -> bool {
            match error {
                TemplateError::Unexpected(_)
                | TemplateError::Theme(ThemeProblem::Tokens { .. }) => false,
                TemplateError::InLanguage { error, .. }
                | TemplateError::InStep { error, .. }
                | TemplateError::InState { error, .. }
                | TemplateError::InStyle { error, .. } => is_said(error),
                TemplateError::Read(_)
                | TemplateError::Yaml { .. }
                | TemplateError::Repeated { .. }
                | TemplateError::Version(_)
                | TemplateError::Shape { .. }
                | TemplateError::Missing { .. }
                | TemplateError::Number { .. }
                | TemplateError::Keys(_)
                | TemplateError::Image(_)
                | TemplateError::Icon(_)
                | TemplateError::Invalid(_)
                | TemplateError::Theme(_) => true,
            }
        }
        (self != Self::English && is_said(error)).then(|| error.to_string())
    }

    /// Why something of a Stream Deck profile was left out or changed, in this
    /// language.
    pub fn note(self, reason: &NoteReason) -> String {
        self.catalogue().note(reason)
    }

    /// The words of `label` in this language.
    pub fn say(self, label: &Label<'_>) -> String {
        self.catalogue().label(label)
    }
}

/// What decides the language of Plinth: the languages of the system, read
/// once when it starts, what the user chose, and those there are to choose.
/// What is chosen belongs to the panel, which keeps it; this is a copy for
/// whoever does not have the panel. It is locked last, after the panel, and
/// only to copy it or to change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    pub system: Vec<LanguageTag>,
    pub chosen: Option<LanguageTag>,
    pub offered: Vec<UiLanguage>,
}

impl Language {
    /// The one Plinth speaks.
    pub fn ui(&self) -> UiLanguage {
        UiLanguage::pick(self.chosen.as_ref(), &self.system, &self.offered)
    }

    /// The languages for the texts of a template: the one chosen, and then
    /// those of the system.
    pub fn texts(&self) -> Vec<LanguageTag> {
        self.chosen.iter().chain(&self.system).cloned().collect()
    }
}

/// `bytes` as people say it, in one of `units`, kilobytes and megabytes. It goes
/// up to the next tenth: what is a little over a limit does not say it is that.
fn weight(bytes: u64, decimal: char, [kilobytes, megabytes]: [&str; 2]) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    let (unit, name) = match bytes {
        bytes if bytes < MIB => (KIB, kilobytes),
        _ => (MIB, megabytes),
    };
    let tenths = bytes.saturating_mul(10).div_ceil(unit);
    match tenths % 10 {
        0 => format!("{} {name}", tenths / 10),
        tenth => format!("{}{decimal}{tenth} {name}", tenths / 10),
    }
}

/// The language Plinth speaks now, or English before it is known.
pub(crate) fn language_now<R: Runtime, M: Manager<R>>(manager: &M) -> UiLanguage {
    manager
        .try_state::<Mutex<Language>>()
        .map_or(UiLanguage::English, |language| {
            language.lock().unwrap_or_else(PoisonError::into_inner).ui()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ten, in the order the setting lists them.
    const TEN: [(UiLanguage, &str, &str); 10] = [
        (UiLanguage::English, "en", "English"),
        (UiLanguage::Spanish, "es", "Español"),
        (
            UiLanguage::BrazilianPortuguese,
            "pt-BR",
            "Português (Brasil)",
        ),
        (UiLanguage::French, "fr", "Français"),
        (UiLanguage::German, "de", "Deutsch"),
        (UiLanguage::Polish, "pl", "Polski"),
        (UiLanguage::Russian, "ru", "Русский"),
        (UiLanguage::SimplifiedChinese, "zh-Hans", "简体中文"),
        (UiLanguage::Japanese, "ja", "日本語"),
        (UiLanguage::Korean, "ko", "한국어"),
    ];

    fn tags(raw: &[&str]) -> Vec<LanguageTag> {
        raw.iter()
            .map(|raw| LanguageTag::parse(raw).unwrap())
            .collect()
    }

    #[test]
    fn the_ten_languages_are_called_in_their_own() {
        assert_eq!(UiLanguage::ALL, TEN.map(|(language, _, _)| language));
        for (language, tag, name) in TEN {
            assert_eq!(language.tag(), tag);
            assert_eq!(language.own_name(), name);
            assert!(LanguageTag::parse(tag).is_ok(), "{tag}");
        }
    }

    #[test]
    fn the_ten_languages_are_offered_in_their_order() {
        assert_eq!(UiLanguage::OFFERED, TEN.map(|(language, _, _)| language));
        // A Windows in English still has Plinth in English.
        assert_eq!(
            UiLanguage::pick(None, &tags(&["en-US", "es-ES"]), UiLanguage::OFFERED),
            UiLanguage::English
        );
    }

    #[test]
    fn plinth_speaks_the_first_language_it_knows() {
        use UiLanguage::*;
        let all = TEN.map(|(language, _, _)| language);
        let two = [English, Spanish];
        for (chosen, system, offered, expected) in [
            // What Windows says, with nothing chosen.
            (None, &["es-MX"][..], &all[..], Spanish),
            (None, &["en-GB"], &all, English),
            (None, &["pt-PT"], &all, BrazilianPortuguese),
            (None, &["ca-ES", "es-ES"], &all, Spanish),
            (None, &["ca-ES"], &all, English),
            (None, &[], &all, English),
            (None, &["zh-CN"], &all, SimplifiedChinese),
            (None, &["zh-TW"], &all, English),
            (None, &["zh-TW", "ja-JP"], &all, Japanese),
            // The one chosen, whatever Windows says.
            (Some("es"), &["en-US"], &all, Spanish),
            (Some("en"), &["es-ES"], &all, English),
            (Some("ko"), &["es-ES", "en-US"], &all, Korean),
            // One that is not offered counts for nothing, chosen or not.
            (None, &["fr-FR", "es-ES"], &two, Spanish),
            (Some("fr"), &["es-ES"], &two, Spanish),
            (Some("fr"), &["fr-FR"], &two, English),
            (Some("es"), &["es-ES"], &[English], English),
        ] {
            let chosen = chosen.map(|raw| LanguageTag::parse(raw).unwrap());
            assert_eq!(
                UiLanguage::pick(chosen.as_ref(), &tags(system), offered),
                expected,
                "{chosen:?}, {system:?}, {offered:?}"
            );
        }
    }

    #[test]
    fn the_language_chosen_goes_before_those_of_windows() {
        let mut language = Language {
            system: tags(&["es-ES", "en-US"]),
            chosen: None,
            offered: UiLanguage::ALL.to_vec(),
        };
        assert_eq!(language.ui(), UiLanguage::Spanish);
        assert_eq!(language.texts(), tags(&["es-ES", "en-US"]));

        language.chosen = Some(LanguageTag::parse("fr").unwrap());
        assert_eq!(language.ui(), UiLanguage::French);
        assert_eq!(language.texts(), tags(&["fr", "es-ES", "en-US"]));
    }

    #[test]
    fn a_label_is_said_in_each_language() {
        assert_eq!(UiLanguage::English.say(&Label::Quit), "Quit");
        assert_eq!(UiLanguage::Spanish.say(&Label::Quit), "Salir");
        assert_eq!(
            UiLanguage::English.say(&Label::PlinthSettings),
            "Plinth settings"
        );
        let spanish = UiLanguage::Spanish.say(&Label::PlinthSettings);
        assert!(spanish.contains("Plinth"), "{spanish}");
        assert_ne!(spanish, "Plinth settings");
    }

    #[test]
    fn what_is_a_little_over_a_limit_does_not_say_it_is_the_limit() {
        let weight = |bytes| weight(bytes, ',', ["KB", "MB"]);
        for (bytes, said) in [
            (256 * 1024, "256 KB"),
            (256 * 1024 + 1, "256,1 KB"),
            (1 << 20, "1 MB"),
            ((1 << 20) + 1, "1,1 MB"),
            (32 << 20, "32 MB"),
            (0, "0 KB"),
        ] {
            assert_eq!(weight(bytes), said, "{bytes}");
        }
    }

    #[test]
    fn the_menu_the_dialogs_and_the_displays_are_said_in_each_language() {
        let mut wrong = Vec::new();
        for (label, english, spanish) in [
            (Label::Templates, "Templates", "Plantillas"),
            (Label::BuiltIn, "Built-in", "Incluidas"),
            (Label::MyTemplates, "My templates", "Mis plantillas"),
            (Label::NoTemplates, "(none)", "(ninguna)"),
            (
                Label::Invalid { name: "raid" },
                "raid (invalid)",
                "raid (no válida)",
            ),
            (
                Label::LockedLine,
                "Panel locked: unlock it to change template",
                "Panel bloqueado: desbloquéalo para cambiar de plantilla",
            ),
            (
                Label::ImportItem,
                "Import Stream Deck profile…",
                "Importar perfil de Stream Deck…",
            ),
            (
                Label::ReloadTemplates,
                "Reload templates",
                "Recargar plantillas",
            ),
            (
                Label::OpenTemplatesFolder,
                "Open templates folder",
                "Abrir la carpeta de plantillas",
            ),
            (
                Label::ChooseProgram,
                "Choose a program",
                "Elige un programa",
            ),
            (Label::ProgramFiles, "Program", "Programa"),
            (Label::ChoosePicture, "Choose a picture", "Elige una imagen"),
            (Label::PictureFiles, "Pictures", "Imágenes"),
            (
                Label::ProfileFiles,
                "Stream Deck profile",
                "Perfil de Stream Deck",
            ),
            (
                Label::ChooseTemplateFolder,
                "Choose where to put the template",
                "Elige dónde poner la plantilla",
            ),
            (
                Label::SaveReport,
                "Save the import report",
                "Guardar el informe de la importación",
            ),
            (Label::Display { number: 3 }, "Display 3", "Pantalla 3"),
            (Label::BlankHome, "Home", "Inicio"),
            (Label::BlankBack, "Back", "Atrás"),
            (Label::BlankLock, "Lock", "Bloquear"),
            (Label::BlankMouse, "Mouse", "Ratón"),
        ] {
            assert_eq!(UiLanguage::English.say(&label), english, "{label:?}");
            assert_eq!(UiLanguage::Spanish.say(&label), spanish, "{label:?}");
            wrong.extend(ten::problems(english, spanish, |its| its.label(&label)));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
