//! Spanish.

use super::{Catalogue, Label};

pub struct Spanish;

impl Catalogue for Spanish {
    fn label(&self, label: &Label) -> String {
        match label {
            Label::Settings => "Ajustes…".into(),
            Label::Quit => "Salir".into(),
            Label::PlinthSettings => "Ajustes de Plinth".into(),
            Label::ImportProfile => "Importar perfil de Stream Deck".into(),
        }
    }
}
