//! Spanish.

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

use super::{is_only_a_code, Catalogue, Failure, Label, UiLanguage};
use crate::import::{ImportError, ImportProblem, NotWritten};
use crate::library::LibraryError;
use crate::templates::Refusal;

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
            Label::ChoosePicture => "Elige una imagen".into(),
            Label::PictureFiles => "Imágenes".into(),
            Label::Invalid { name } => format!("{name} (no válida)"),
            Label::Display { number } => format!("Pantalla {number}"),
            Label::BlankHome => "Inicio".into(),
            Label::BlankBack => "Atrás".into(),
            Label::BlankLock => "Bloquear".into(),
            Label::BlankMouse => "Ratón".into(),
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
            ProfileError::NotAProfile => format!("`{file}` no es un perfil de Stream Deck"),
            ProfileError::Version(version) => format!(
                "`{file}` es un perfil de Stream Deck de la versión {version}, que Plinth \
                 todavía no puede importar"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` tiene un archivo fuera de su carpeta")
            }
            ProfileError::TooManyFiles => format!("`{file}` tiene demasiados archivos"),
            ProfileError::TooLarge => format!("`{file}` es demasiado grande para importarlo"),
            ProfileError::FileTooLarge => {
                format!("`{file}` tiene un archivo demasiado grande para importarlo")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` tiene un archivo que Plinth no puede leer, `{path}`: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` no tiene nada que Plinth pueda importar")
            }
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
                "{}. No se muestra ningún programa ni enlace hasta que lo arregles y elijas \
                 Recargar plantillas en la bandeja.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::Spanish), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "ancho" } else { "alto" };
                format!(
                    "`{name}` no cabe en esta pantalla: sus botones necesitan {needed} píxeles de \
                     {side} y tienen {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("No se pudo abrir el cuadro de diálogo: {why}"),
            Failure::NoImport => "No se está importando ningún perfil.".into(),
            Failure::NothingToImport { file } => {
                format!("No hay nada que importar de `{file}`.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl Spanish {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("No se pudo leer `{file}`: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("No se pudo preparar `{file}`: {why}"),
            ImportProblem::DoesNotLoad(error) => format!(
                "Con `{file}` no sale una plantilla que se cargue: {}",
                template_error(error)
            ),
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("No se pudo escribir la plantilla: {why}"),
        NotWritten::Report(why) => format!("No se pudo escribir el informe: {why}"),
        NotWritten::ReportOfATemplate => {
            "Con este perfil sale una plantilla: su informe va junto a ella.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "No hay carpeta para {LAUNCHERS_FILE}, así que no se añadieron los programas ni los \
             enlaces de la plantilla."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}, así que no se añadieron los programas ni los enlaces de la plantilla.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "No se pudo escribir {LAUNCHERS_FILE} ({why}), así que no se añadieron los programas \
             ni los enlaces de la plantilla."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("Es una acción del plugin {plugin} ({action}): Plinth no ejecuta plugins.")
        }
        NoteReason::Unsupported { action } => {
            format!("Es una acción de Stream Deck que Plinth todavía no sabe traducir ({action}).")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth no conoce esta tecla (tecla de Qt {qt}, tecla virtual {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Tenía más de una combinación de teclas: solo se conserva la primera.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Su Cmd ahora es Ctrl (era {original}): un atajo de una aplicación de macOS puede \
             hacer otra cosa aquí."
        ),
        NoteReason::DefaultPageIgnored => {
            "La página predeterminada del perfil no se importa.".into()
        }
        NoteReason::EmptyPage => {
            "La página no tenía nada que Plinth pueda importar, así que se queda fuera.".into()
        }
        NoteReason::Dial => "Los diales y las tiras táctiles no se importan.".into(),
        NoteReason::OrphanFolder => {
            "Ningún botón de la plantilla abre esta carpeta, así que se queda fuera.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Iba a la página {index}, que la plantilla no tiene.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "Su acción múltiple no se puede pasar a los pasos de un botón: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "Su segundo estado pulsaba otra tecla: los dos estados pulsan la primera.".into()
        }
        NoteReason::ImageRejected { why } => {
            format!("Su imagen se queda fuera: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "Su imagen se queda fuera: con ella, las imágenes de la plantilla pasarían de \
             64 archivos o de 16 MiB."
                .into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "Abre `{target}`, y una plantilla solo puede abrir un enlace web o un programa de una \
             unidad de Windows, sin argumentos."
        ),
    }
}

/// After what it is about: "no envía ninguna tecla".
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "tiene una acción que Plinth no puede leer".into(),
        StepsProblem::UnknownKey { qt, vk } => format!(
            "tiene un atajo con una tecla que Plinth no conoce (tecla de Qt {qt}, tecla virtual \
             {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "tiene un atajo que Plinth no puede enviar ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "tiene una espera que Plinth no puede leer".into(),
        StepsProblem::OtherAction { action } => {
            format!("tiene una acción que no es un atajo ni una espera ({action})")
        }
        StepsProblem::NoKeys => "no envía ninguna tecla".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("tiene {len} pasos, y como máximo puede tener {max}")
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "tiene `{field}: {ms}`; tiene que estar entre 1 y {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("tarda {ms} ms, más de los {max} ms que puede durar una pulsación")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` no está en el perfil"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` no es un archivo PNG, WebP, JPEG, GIF ni SVG")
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
            format!("`{name}` no está entre los programas y enlaces que se muestran")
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
            format!("{LAUNCHERS_FILE}: `{name}` está dos veces")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` tiene el destino vacío")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` ya no está en su carpeta"),
        Refusal::Locked => "El panel está bloqueado: desbloquéalo para cambiar su plantilla".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` no se cargó: {}", template_error(error)),
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "Ha tardado demasiado en responder tres veces seguidas.",
        WidgetError::OutOfMemory => "Ha pedido demasiada memoria tres veces seguidas.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Ha fallado tres veces seguidas.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!(
            "`{file}` no está en un formato que Plinth pueda usar: PNG, JPG, WebP, GIF o SVG."
        ),
        PictureProblem::Broken { file, reason } => {
            format!("No se puede leer `{file}`: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "un icono",
                ImageUse::ButtonImage => "la imagen de un botón",
                ImageUse::Background => "un fondo",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` mide {measured} y el máximo para {what} es {limit}."),
                false => format!("`{file}` ocupa {measured} y el máximo para {what} es {limit}."),
            };
            format!("{why} Las animadas y los SVG no se reducen.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!(
                "`{file}` ocupa demasiado para abrirlo: el máximo es {}.",
                weight(*max)
            )
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` mide {width} × {height}: el máximo son {} megapíxeles.",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => {
            format!("No se ha podido leer `{file}`: {detail}")
        }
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
    super::weight(bytes, ',', ["KB", "MB"])
}

/// What is wrong with an image that is not read.
fn not_supported(reason: UnsupportedImage) -> &'static str {
    match reason {
        UnsupportedImage::Truncated => "el archivo está incompleto",
        UnsupportedImage::ZeroSize => "su tamaño es cero",
        UnsupportedImage::PngFirstChunk => "su primer bloque no es IHDR",
        UnsupportedImage::WebpFirstChunk => "su primer bloque no es VP8, VP8L ni VP8X",
        UnsupportedImage::RiffSize => "el tamaño que indica RIFF no es el del archivo",
        UnsupportedImage::NotAKeyFrame => "su fotograma VP8 no es un fotograma clave",
        UnsupportedImage::NoVp8lSignature => "le falta la firma VP8L",
        UnsupportedImage::NoFrameHeader => "le falta la cabecera con su tamaño",
        UnsupportedImage::UnsupportedJpeg => "es un tipo de JPEG no compatible",
        UnsupportedImage::UnknownBlock => "tiene un bloque desconocido",
        UnsupportedImage::NoSvgNamespace => "le falta el espacio de nombres de SVG",
        UnsupportedImage::Undecodable => "lo que contiene no es una imagen, o está dañado",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("El archivo `{file}` es un enlace o no se puede abrir."),
        ByHand::NotYaml => format!("El archivo `{file}` no es un YAML que Plinth pueda leer."),
        ByHand::TooLarge => format!("El archivo `{file}` no puede pasar de 64 KB."),
        ByHand::UnknownVersion => format!("El archivo `{file}` no dice `version: 1`."),
        ByHand::WrongKind => format!("El `looks` del archivo `{file}` no está escrito como debe."),
        ByHand::TooMuch => {
            "Esta plantilla tiene en `widgets/` más de lo que Plinth lee para cambiarla."
                .to_string()
        }
        ByHand::Shortcuts => format!("El archivo `{file}` usa atajos de YAML, los signos & y *."),
    };
    format!("{why} Solo se puede cambiar a mano.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` usa atajos de YAML, los signos & y *. Solo se puede cambiar a mano, en su archivo."),
        EditError::Unreadable => format!("La forma en que está escrita `{name}` solo se puede cambiar a mano, en su archivo."),
        EditError::Changed => format!("El archivo de `{name}` ha cambiado desde que lo abriste, así que no se ha guardado nada."),
        EditError::WidgetChanged(file) => format!("El archivo `{file}` ha cambiado desde que lo abriste, así que no se ha guardado nada."),
        EditError::HalfSaved { file, why } => format!("El archivo `{file}` se ha guardado y la plantilla no. Guarda otra vez para escribir lo que falta. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Este cambio no se puede escribir sin tocar algo más del archivo. No se ha guardado nada: hazlo a mano.".into(),
        EditError::OriginalGone => "Plinth ya no tiene lo que había antes, así que faltaría algo. No se ha guardado nada: descarta los cambios.".into(),
        EditError::NoName(_) => "Falta el nombre del botón.".into(),
        EditError::NoAction(_) => "Falta elegir qué hace el botón.".into(),
        EditError::NoFolderName(_) => "Falta el nombre de la carpeta.".into(),
        EditError::NoWayIn(which) => format!("Nada abriría la carpeta `{which}`."),
        EditError::NoWayOut(which) => format!("No habría forma de volver de la carpeta `{which}`."),
        EditError::EmptyPage { name: which, .. } => format!("La página `{which}` se quedaría sin botones."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Para llevar imágenes o colores de un widget, la plantilla tiene que ser una carpeta, `{folder}`. No se ha guardado nada."),
        EditError::System(why) => format!("No se ha guardado nada: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "tiene un salto de línea",
        TitleProblem::Empty => "está vacío",
        TitleProblem::TooLong => "tiene más de 40 caracteres",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` está en el panel, que está bloqueado: desbloquéalo para borrarla.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("No se pudo borrar `{name}`. Puede que otro programa la tenga abierta: ciérralo y vuelve a intentarlo. ({why})")
        }
        LibraryError::Bin(why) => format!("No se pudo borrar `{name}`: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` viene con Plinth y no se cambia: duplícala y cambia la copia.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("El título {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Otra de tus plantillas ya se llama `{title}`.")
        }
        LibraryError::Read(error) => {
            format!("No se pudo copiar `{name}`: {}", template_error(error))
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
        return format!("`{name}` no se cargó: {}", rule(error));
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
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (idioma `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("paso {step} de `{id}`: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (estado {state})", template_error(error))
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
        ShapeProblem::NotAllowed { fields } if fields.len() == 1 => {
            format!(
                "en {} hay un campo desconocido: {}",
                place(at),
                list(fields)
            )
        }
        ShapeProblem::NotAllowed { fields } => {
            format!("en {} hay campos desconocidos: {}", place(at), list(fields))
        }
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
            "{value} no es válido en {}; las opciones son {}",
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
        ThemeProblem::Invalid(invalid) => format!("el tema no es válido: {}", rule(invalid)),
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
        Location::Template => "un botón".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("la página `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("la página `{id}` de la carpeta `{folder}`"),
        NamedPart::Folder(id) => format!("la carpeta `{id}`"),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("la página `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("la página `{}` de la carpeta `{folder}`", view.page())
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
        InvalidCode::UnknownAction(action) => format!("no existe la acción `{action}`"),
        InvalidCode::EmptyTemplate => "la plantilla no tiene ninguna página".into(),
        InvalidCode::DuplicateComponentId(id) => format!("hay más de un botón con el id `{id}`"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` no es válido como id de página: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("hay más de una página con el id `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!(
                "`{id}` no es válido como id de carpeta: {}",
                bad_id(*reason)
            )
        }
        InvalidCode::DuplicateFolderId(id) => format!("hay más de una carpeta con el id `{id}`"),
        InvalidCode::InvalidTitle { reason } => {
            format!(
                "el título de la plantilla no es válido: {}",
                bad_title(*reason)
            )
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "una página o una carpeta".into(),
            };
            format!("el nombre de {whose} no es válido: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "la secuencia de teclas está vacía".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "la secuencia de teclas es demasiado larga: tiene {len} pasos, y como máximo puede \
             tener {max}"
        ),
        InvalidCode::InvalidChord { code } => {
            format!("la tecla {code} está dos veces en una combinación")
        }
        InvalidCode::InvalidPageReference(id) => format!("no existe la página `{id}`"),
        InvalidCode::InvalidFolderReference(id) => format!("no existe la carpeta `{id}`"),
        InvalidCode::FolderUnreachable(id) => format!(
            "no se puede llegar a la carpeta `{id}` desde las páginas ni desde la barra lateral"
        ),
        InvalidCode::FolderWithoutExit(view) => format!(
            "no se puede volver desde {}: pon `app.back`, `app.home` o `app.go_to_page` en ella \
             o en la barra lateral",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` no es un nombre de token válido")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("el token `{token}` está definido dos veces")
        }
        InvalidCode::UnknownToken(token) => format!("no existe el token `{token}`"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "el valor del token `{token}` tiene que ser {}",
            match expected {
                TokenKind::Color =>
                    r##"un color, como "#1e1e2e", o "#1e1e2e80" con transparencia"##,
                TokenKind::Dimension => r#"una medida en píxeles enteros, como "64px""#,
                TokenKind::Duration => r#"una duración en milisegundos enteros, como "200ms""#,
                TokenKind::FontWeight =>
                    r#"un grosor de letra de 1 a 1000 o un nombre como "bold""#,
                TokenKind::Number => "un número con dos decimales como máximo, por ejemplo 1.2",
                TokenKind::FontFamily => "una lista de nombres de fuentes",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("el token `{token}` es fijo y una plantilla no puede cambiarlo")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("el token `{token}` solo lo puede cambiar un tema, no una plantilla")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "el token `{token}` es un color de texto o de icono y tiene que ser opaco, \
                 como \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "el token `{token}` es un fondo sin nada debajo y tiene que ser opaco, \
                 como \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!("el token `{token}` no puede ser un alias de `{target}`, que no existe")
            }
            AliasProblem::OfAlias => format!(
                "el token `{token}` no puede ser un alias de `{target}`, que ya es un alias: \
                 tiene que serlo de un token con valor propio"
            ),
            AliasProblem::OtherKind => format!(
                "el token `{token}` no puede ser un alias de `{target}`, que tiene otro tipo de \
                 valor"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("no existe el tema `{name}`; los temas son: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("el valor del token `{token}` es {value} y tiene que estar entre {min} y {max}")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "el token `{token}` necesita una lista con al menos un nombre de fuente, solo con \
             letras, cifras, espacios y guiones"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "los botones `{a}` y `{b}` comparten una celda en {}",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("los botones `{a}` y `{b}` comparten una celda")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("la cuadrícula de la página necesita {needed} px de alto")
                }
                FitArea::PageWidth => {
                    format!("la cuadrícula de la página necesita {needed} px de ancho")
                }
                FitArea::SidebarHeight => {
                    format!("la barra lateral necesita {needed} px de alto")
                }
                FitArea::SidebarWidth => {
                    format!("la barra lateral necesita {needed} px de ancho")
                }
            };
            format!("el tema no cabe en el panel: {what} y solo hay {available}")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` no es una ruta de imagen válida: {}",
            match reason {
                PathProblem::Parent => "no puede tener `..`",
                PathProblem::TooManyParts => "tiene más de 4 partes",
                PathProblem::BadPart => {
                    "cada parte tiene que empezar por una letra o una cifra y tener solo letras, \
                     cifras, `.`, `_` y `-`, hasta 64 caracteres"
                }
                PathProblem::Extension => {
                    "tiene que terminar en `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` o `.svg`, \
                     en minúsculas"
                }
                PathProblem::Reserved => "usa un nombre que Windows reserva para un dispositivo",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "la imagen de un botón",
                ImageUse::Icon => "un icono",
                ImageUse::Background => "un fondo",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("mide {width}x{height} y el máximo es {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("ocupa {bytes} bytes y el máximo son {max}")
                }
            };
            format!("`{path}` es demasiado grande para {what}: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => {
            format!("Plinth no admite `{path}`: {}", not_supported(*reason))
        }
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` no es un archivo {}", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "las imágenes de la plantilla pasan de 64 archivos o de 16 MiB".into()
        }
        InvalidCode::UnknownImage(index) => format!("la plantilla no tiene la imagen {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "un botón no puede cambiar el token `{token}`; su `style` solo admite \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow` y \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} está en la barra lateral, que no admite `{field}`",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} es el botón del bloqueo, así que no puede desactivarse con el panel bloqueado",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => format!(
            "{} tiene {len} pasos, y como máximo puede tener {max}",
            who(at)
        ),
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{} tiene `{field}: {ms}`; tiene que estar entre 1 y {}",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} mantiene una lista de teclas, y `{field}` solo admite una tecla o una combinación",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{} solo puede tener uno de estos: `hold`, `loop` o `repeat`",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{} tiene `stop_on_key`, pero no mantiene ninguna tecla",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{} se repite cada {ms} ms, y el mínimo es de {} ms",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{} no puede tener `{action}` en su `loop`", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} se repite mientras se mantiene pulsado, así que no puede tener `long_press` ni \
             `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "los pasos de {} terminan con una espera, que no hace nada",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{} tarda {ms} ms, más de los {max} ms que puede durar una pulsación",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{} no puede tener `{action}` en sus pasos", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{} no puede tener `{}` en su `{gesture}`",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} solo admite un toque, así que no puede tener `{gesture}`",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` tiene `{field}: {ms}`; tiene que estar entre {min} y {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "{} tiene el idioma `{language}`; un idioma se escribe como `es`, `es-ES` o `zh-Hans`",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{} tiene {} por idiomas sin el inglés; añade `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{} tiene `languages` y además {} por idiomas; usa solo una de las dos formas",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{} tiene el formato de reloj `{format}`; se escribe con HH, mm, ss, dd, MM, yyyy y \
             `:`, `/`, `-`, `.` o un espacio",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} le da `{param}` a `{source_name}`, que no lo admite",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{} no puede tener `show` junto con `hold`, `loop` o `repeat`",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{} no puede tener `show`: su toque es una acción del panel",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{} no hace ni muestra nada", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{} tiene un `widget`, que no admite `{field}`", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} da a su widget un `{param}` que no es un número entero, `true`, `false` ni una opción", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{} tiene un `long_press` o un `double_tap`, pero le falta el toque",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} muestra `self.toggle`, pero no tiene un toque que lo cambie",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} le da `every_ms` a `self.toggle`, que cambia con un toque",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{} no tiene toque, pero su idioma `{language}` le da uno",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{} tiene `states` para `{source_name}`, que muestra texto",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{} tiene un estado con `{condition}` para `{source_name}`, que usa `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!("un estado de {} tiene toque, pero el botón no", who(at))
        }
        InvalidCode::PanelActionInState => format!(
            "el toque de un estado de {} es una acción del panel, y un estado solo envía teclas",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{} tiene un estado con su propio toque, y el suyo es siempre el mismo",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (estado {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (idioma `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth no admite el formato {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "un texto",
        ByLanguage::Keys => "teclas",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "está vacío",
        IdProblem::TooLong => "tiene más de 64 caracteres",
        IdProblem::BadStart => "tiene que empezar por una letra minúscula",
        IdProblem::BadCharacter => "solo puede tener letras minúsculas, cifras y `_`",
        IdProblem::Root => "Plinth lo reserva para la raíz de la plantilla",
        IdProblem::NoDeck => "tiene que ser `<carpeta>/<página>`",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "tiene un salto de línea",
        NameProblem::Empty => "está vacío",
        NameProblem::TooLong => "tiene más de 24 caracteres",
    }
}
