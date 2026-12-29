//! English.

use super::{Catalogue, Label};

pub struct English;

impl Catalogue for English {
    fn label(&self, label: &Label) -> String {
        match label {
            Label::Settings => "Settings…".into(),
            Label::Quit => "Quit".into(),
            Label::PlinthSettings => "Plinth settings".into(),
            Label::ImportProfile => "Import Stream Deck profile".into(),
        }
    }
}
