//! English.

use super::{Catalogue, Label};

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
}
