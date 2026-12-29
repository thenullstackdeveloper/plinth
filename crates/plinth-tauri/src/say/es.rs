//! Spanish.

use plinth_application::{InputError, LaunchError, StoreError, StoreProblem};
use plinth_domain::{FitArea, InvalidCode, TemplateInvalid};
use plinth_infra::launchers::{LaunchersFileError, LAUNCHERS_FILE};

use super::{Catalogue, Failure, Label};
use crate::templates::{Refusal, TemplateRefusal};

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

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("Windows no aceptó la tecla: {}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` ya está en la lista"),
            Failure::NotAProgram { file } => format!("`{file}` no es un programa"),
            Failure::ExplorerRefused => {
                "El Explorador de Windows no puede tener una plantilla".into()
            }
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. No se muestra ningún programa hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => template(refusal),
            Failure::Technical(why) => why.into(),
        }
    }
}

fn launch(error: &LaunchError) -> String {
    match error {
        LaunchError::NotShown(name) => {
            format!("`{name}` no está entre los programas que se muestran")
        }
        LaunchError::NotOpened { name, why } => format!("No se pudo abrir {name}: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "el código {} no es de ninguna tecla de Windows y Plinth no sabe enviarlo",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("SendInput entregó {sent} de {total} eventos")
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("No se pudo leer {file}: {why}"),
        StoreProblem::NotValid(why) => format!("{file} no es válido: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} no es válido: `{name}` no tiene programa")
        }
        StoreProblem::NotWritten(why) => format!("No se pudo escribir {file}: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => format!("No se pudo leer {LAUNCHERS_FILE}: {why}"),
        LaunchersFileError::NotValid(why) => format!("{LAUNCHERS_FILE} no es válido: {why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` no es un nombre válido: de 1 a 32 letras minúsculas, \
             cifras, `_` o `-`, empezando por una letra o una cifra"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: el programa `{name}` está dos veces")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: el programa `{name}` tiene el destino vacío")
        }
    }
}

fn template(TemplateRefusal { name, why }: &TemplateRefusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` ya no está en su carpeta"),
        Refusal::Locked => "El panel está bloqueado: desbloquéalo para cambiar su plantilla".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` no se cargó: {}", error.0),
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
        return format!("`{name}` no se cargó: {error}");
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` no cabe en esta pantalla: sus botones necesitan {needed} píxeles de ancho \
             y junto a la barra lateral hay {available}"
        ),
        FitArea::PageHeight => format!(
            "`{name}` no cabe en esta pantalla: sus botones necesitan {needed} píxeles de alto \
             y el panel tiene {available}"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` no cabe en esta pantalla: su barra lateral necesita {needed} píxeles de alto \
             y el panel tiene {available}"
        ),
        FitArea::SidebarWidth => format!(
            "La barra lateral de `{name}` es demasiado estrecha: sus botones necesitan \
             {needed} píxeles de ancho y hay {available}"
        ),
    }
}
