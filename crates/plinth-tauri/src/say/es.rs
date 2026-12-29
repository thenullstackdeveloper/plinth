//! Spanish.

use plinth_application::{
    IconProblem, ImageProblem, InputError, KeyProblem, LaunchError, ReadProblem, ShapeProblem,
    ShapeType, StoreError, StoreProblem, TemplateError, ThemeProblem, VersionProblem,
};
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

    fn template_error(&self, error: &TemplateError) -> String {
        template_error(error)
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
        Refusal::DidNotLoad(error) => format!("`{name}` no se cargó: {}", template_error(error)),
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

/// The place `at` of a template, a JSON pointer: empty for all of it.
fn place(at: &str) -> String {
    if at.is_empty() {
        "la raíz de la plantilla".into()
    } else {
        format!("`{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "el archivo no es YAML válido".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!(
            "el archivo no es YAML válido: hay un error en la línea {line}, columna {column}"
        ),
        TemplateError::Repeated { path, key, at: None } => {
            format!("la clave `{key}` está dos veces en {}", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "la clave `{key}` está dos veces en {}, que empieza en la línea {line}, columna {column}",
            place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` tiene que ir entre comillas, como "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth no admite el formato {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("falta `{field}`"),
        TemplateError::Number { field } => format!("el campo numérico `{field}` no es válido"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => invalid.to_string(),
        TemplateError::InLanguage { language, error } => {
            format!("{} (idioma `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("paso {step} de `{id}`: {}", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!("el estilo de `{id}` no es válido: {}", template_error(error))
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => format!("no se pudo leer `{path}`: {detail}"),
        ReadProblem::Unreadable { reference, detail } => {
            format!("no se pudo leer `{reference}`: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` no es un nombre de archivo de plantilla")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` no es una carpeta con un archivo template.yaml")
        }
        ReadProblem::NotAKey { key } => format!("`{key}` no es la clave de ninguna plantilla"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("falta `{field}` en {}", place(at)),
        ShapeProblem::NotAllowed { fields } => format!(
            "en {} hay campos que no existen: {}",
            place(at),
            list(fields)
        ),
        ShapeProblem::WrongType { expected } => {
            let what = if at.is_empty() {
                "la plantilla".into()
            } else {
                place(at)
            };
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what} tiene que ser de tipo {one}"),
                _ => format!(
                    "{what} tiene que ser de uno de estos tipos: {}",
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{value} no vale en {}; las opciones son {}",
            place(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("el valor de {} está fuera del rango permitido", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("{value} no tiene el formato que se espera en {}", place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "la plantilla no es válida".into(),
        ShapeProblem::Other(_) => format!("lo que hay en {} no es válido", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "nulo",
        ShapeType::Boolean => "booleano",
        ShapeType::Integer => "número entero",
        ShapeType::Number => "número",
        ShapeType::Text => "texto",
        ShapeType::List => "lista",
        ShapeType::Map => "mapa",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("en `{text}`, `{name}` no es el nombre de ninguna tecla")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("en `{text}`, `{name}` no es un modificador (shift, ctrl, alt, win)")
        }
        KeyProblem::Twice { text, code } => {
            format!("en `{text}`, la tecla {code} está dos veces")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "una plantilla de un solo archivo no puede usar imágenes; \
                                     ponla en una carpeta con template.yaml"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` se sale de la carpeta de la plantilla")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("no se pudo leer `{path}`: {detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` no es un archivo normal"),
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` es demasiado grande: ocupa {bytes} bytes y el máximo son {max}")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` ocupa más de {max} bytes"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` es un icono de Plinth: va en `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("a `{name}` le falta su carpeta, como en `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` no es un nombre de icono: se escribe `lucide:<nombre>` o \
             `game:<carpeta>/<nombre>`"
        ),
        IconProblem::Unknown { name } => format!("Plinth no tiene ningún icono `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "el tema no es válido: `{token}` no tiene valor; un color va entre comillas, como \
             \"#1e1e2e\", porque en YAML una # sin comillas empieza un comentario"
        ),
        ThemeProblem::BaseNotAName => {
            "el tema no es válido: `base` tiene que ser el nombre de un tema".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "el tema no es válido: `theme` tiene que ser el nombre de un tema o un mapa".into()
        }
        ThemeProblem::Invalid(_) | ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}
