//! Spanish.

use super::{Catalogue, Label};

pub struct Spanish;

impl Catalogue for Spanish {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Plantillas".into(),
            Label::BuiltIn => "Incluidas".into(),
            Label::MyTemplates => "Mis plantillas".into(),
            Label::NoTemplates => "(ninguna)".into(),
            Label::LockedLine => "Panel bloqueado: desbloquéalo para cambiar de plantilla".into(),
            Label::ImportItem => "Importar perfil de Stream Deck…".into(),
            Label::ReloadTemplates => "Recargar plantillas".into(),
            Label::OpenTemplatesFolder => "Abrir la carpeta de plantillas".into(),
            Label::Settings => "Ajustes…".into(),
            Label::Quit => "Salir".into(),
            Label::PlinthSettings => "Ajustes de Plinth".into(),
            Label::ImportProfile => "Importar perfil de Stream Deck".into(),
            Label::ProfileFiles => "Perfil de Stream Deck".into(),
            Label::ChooseTemplateFolder => "Elige dónde poner la plantilla".into(),
            Label::SaveReport => "Guardar el informe de la importación".into(),
            Label::ChooseProgram => "Elige un programa".into(),
            Label::ProgramFiles => "Programa".into(),
            Label::Invalid { name } => format!("{name} (no válida)"),
            Label::Display { number } => format!("Pantalla {number}"),
        }
    }
}
