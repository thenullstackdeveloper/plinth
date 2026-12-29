//! English.

use super::{Catalogue, Failure, Label};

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
            Failure::Technical(why) => why.into(),
        }
    }
}
