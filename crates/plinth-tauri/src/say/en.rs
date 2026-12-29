//! English.

use plinth_application::TemplateError;
use plinth_domain::{FitArea, InvalidCode, TemplateInvalid};

use super::{Catalogue, Failure, Label};
use crate::templates::{Refusal, TemplateRefusal};

pub struct English;

impl Catalogue for English {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Templates".into(),
            Label::BuiltIn => "Built-in".into(),
            Label::MyTemplates => "My templates".into(),
            Label::NoTemplates => "(none)".into(),
            Label::LockedLine => "Panel locked: unlock it to change template".into(),
            Label::ImportItem => "Import Stream Deck profile…".into(),
            Label::ReloadTemplates => "Reload templates".into(),
            Label::OpenTemplatesFolder => "Open templates folder".into(),
            Label::Settings => "Settings…".into(),
            Label::Quit => "Quit".into(),
            Label::PlinthSettings => "Plinth settings".into(),
            Label::ImportProfile => "Import Stream Deck profile".into(),
            Label::ProfileFiles => "Stream Deck profile".into(),
            Label::ChooseTemplateFolder => "Choose where to put the template".into(),
            Label::SaveReport => "Save the import report".into(),
            Label::ChooseProgram => "Choose a program".into(),
            Label::ProgramFiles => "Program".into(),
            Label::Invalid { name } => format!("{name} (invalid)"),
            Label::Display { number } => format!("Display {number}"),
        }
    }

    // What the errors say by themselves is English.
    fn template_error(&self, error: &TemplateError) -> String {
        error.to_string()
    }

    fn rule(&self, invalid: &TemplateInvalid) -> String {
        invalid.to_string()
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => error.to_string(),
            Failure::Press(error) => format!("Windows did not accept the key: {error}"),
            Failure::AlreadyThere { name } => format!("`{name}` is already in the list"),
            Failure::NotAProgram { file } => format!("`{file}` is not a program"),
            Failure::ExplorerRefused => "Windows Explorer cannot have a template".into(),
            Failure::Store(error) => error.to_string(),
            Failure::LaunchersIgnored(error) => format!(
                "{error}. No launcher is shown until it is mended and you pick Reload templates \
                 in the tray."
            ),
            Failure::Template(refusal) => template(refusal),
            Failure::Technical(why) => why.into(),
        }
    }
}

fn template(TemplateRefusal { name, why }: &TemplateRefusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` is no longer in its folder"),
        Refusal::Locked => "The panel is locked: unlock it to change its template".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` did not load: {}", error),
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
        return format!("`{name}` did not load: {error}");
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` does not fit this display: its buttons need {needed} pixels of width, \
             and there are {available} next to the sidebar"
        ),
        FitArea::PageHeight => format!(
            "`{name}` does not fit this display: its buttons need {needed} pixels of height, \
             and the panel has {available}"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` does not fit this display: its sidebar needs {needed} pixels of height, \
             and the panel has {available}"
        ),
        FitArea::SidebarWidth => format!(
            "The sidebar of `{name}` is too narrow: its buttons need {needed} pixels of width, \
             and there are {available}"
        ),
    }
}
