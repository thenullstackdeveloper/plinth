//! Brazilian Portuguese.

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

use super::plural::{plural, Forms};
use super::{is_only_a_code, Catalogue, Failure, Label, UiLanguage};
use crate::import::{ImportError, ImportProblem, NotWritten};
use crate::library::LibraryError;
use crate::templates::Refusal;

pub struct BrazilianPortuguese;

impl Catalogue for BrazilianPortuguese {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Modelos".into(),
            Label::BuiltIn => "Incluídos".into(),
            Label::MyTemplates => "Meus modelos".into(),
            Label::NoTemplates => "(nenhum)".into(),
            Label::LockedLine => "Painel bloqueado: desbloqueie para mudar de modelo".into(),
            Label::ImportItem => "Importar perfil do Stream Deck…".into(),
            Label::ReloadTemplates => "Recarregar modelos".into(),
            Label::OpenTemplatesFolder => "Abrir a pasta de modelos".into(),
            Label::Settings => "Configurações…".into(),
            Label::Quit => "Sair".into(),
            Label::PlinthSettings => "Configurações do Plinth".into(),
            Label::ImportProfile => "Importar perfil do Stream Deck".into(),
            Label::ProfileFiles => "Perfil do Stream Deck".into(),
            Label::ChooseTemplateFolder => "Escolha onde colocar o modelo".into(),
            Label::SaveReport => "Salvar o relatório da importação".into(),
            Label::ChooseProgram => "Escolha um programa".into(),
            Label::ProgramFiles => "Programa".into(),
            Label::ChoosePicture => "Escolha uma imagem".into(),
            Label::PictureFiles => "Imagens".into(),
            Label::Invalid { name } => format!("{name} (inválido)"),
            Label::Display { number } => format!("Monitor {number}"),
            Label::BlankHome => "Início".into(),
            Label::BlankBack => "Voltar".into(),
            Label::BlankLock => "Bloquear".into(),
            Label::BlankMouse => "Mouse".into(),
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
            ProfileError::NotAProfile => format!("`{file}` não é um perfil do Stream Deck"),
            ProfileError::Version(version) => format!(
                "`{file}` é um perfil do Stream Deck da versão {version}, que o Plinth ainda não \
                 consegue importar"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` tem um arquivo fora da pasta dele")
            }
            ProfileError::TooManyFiles => format!("`{file}` tem arquivos demais"),
            ProfileError::TooLarge => format!("`{file}` é grande demais para importar"),
            ProfileError::FileTooLarge => {
                format!("`{file}` tem um arquivo grande demais para importar")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` tem um arquivo que o Plinth não consegue ler, `{path}`: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` não tem nada que o Plinth possa importar")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("O Windows não aceitou a tecla: {}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` já está na lista"),
            Failure::NotAProgram { file } => format!("`{file}` não é um programa"),
            Failure::ExplorerRefused => "O Explorador de Arquivos não pode ter um modelo".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. Nenhum programa ou link será mostrado até você corrigir isso e escolher Recarregar \
                 modelos na bandeja do sistema.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::BrazilianPortuguese), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "largura" } else { "altura" };
                let needed = pixels(needed);
                format!(
                    "`{name}` não cabe neste monitor: os botões precisam de {needed} de {side}, e têm \
                     {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => {
                format!("Não foi possível abrir a caixa de diálogo: {why}")
            }
            Failure::NoImport => "Nenhum perfil está sendo importado.".into(),
            Failure::NothingToImport { file } => {
                format!("Não há nada para importar de `{file}`.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl BrazilianPortuguese {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("Não foi possível ler `{file}`: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("Não foi possível preparar `{file}`: {why}"),
            ImportProblem::DoesNotLoad(error) => format!(
                "O modelo gerado de `{file}` não carrega: {}",
                template_error(error)
            ),
        }
    }
}

/// `n` with the word for what is counted.
fn count(n: u64, one: &str, many: &str) -> String {
    let forms = Forms {
        one,
        few: many,
        many,
    };
    let word = plural(UiLanguage::BrazilianPortuguese, n, forms);
    format!("{n} {word}")
}

fn steps(n: usize) -> String {
    count(n as u64, "etapa", "etapas")
}

fn events(n: usize) -> String {
    count(n as u64, "evento", "eventos")
}

fn pixels(n: u32) -> String {
    count(n.into(), "pixel", "pixels")
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("Não foi possível salvar o modelo: {why}"),
        NotWritten::Report(why) => format!("Não foi possível salvar o relatório: {why}"),
        NotWritten::ReportOfATemplate => {
            "Este perfil gera um modelo, e o relatório é salvo junto com ele.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "Não há pasta para {LAUNCHERS_FILE}, por isso os programas e links do modelo não \
             foram adicionados."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}, por isso os programas e links do modelo não foram adicionados.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "Não foi possível salvar {LAUNCHERS_FILE} ({why}), por isso os programas e links do \
             modelo não foram adicionados."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("É uma ação do plugin {plugin} ({action}): o Plinth não executa plugins.")
        }
        NoteReason::Unsupported { action } => {
            format!("É uma ação do Stream Deck que o Plinth ainda não sabe converter ({action}).")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("O Plinth não conhece esta tecla (tecla do Qt {qt}, tecla virtual {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Tinha mais de uma combinação de teclas: só a primeira foi mantida.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "O Cmd virou Ctrl (era {original}): o atalho de um aplicativo do macOS pode fazer \
             outra coisa aqui."
        ),
        NoteReason::DefaultPageIgnored => "A página padrão do perfil não é importada.".into(),
        NoteReason::EmptyPage => {
            "A página não tinha nada que o Plinth possa importar, por isso ficou de fora.".into()
        }
        NoteReason::Dial => "Os dials e as faixas de toque não são importados.".into(),
        NoteReason::OrphanFolder => {
            "Nenhum botão do modelo abre esta pasta, por isso ela ficou de fora.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Ia para a página {index}, que o modelo não tem.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "A ação múltipla não cabe nas etapas de um botão: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "O segundo estado pressionava outra tecla: os dois estados pressionam a primeira."
                .into()
        }
        NoteReason::ImageRejected { why } => {
            format!("A imagem ficou de fora: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "A imagem ficou de fora: com ela, as imagens do modelo passariam de 64 arquivos ou \
             de 16 MiB."
                .into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "Abre `{target}`, e um modelo só pode abrir um link da Web ou um programa em uma \
             unidade do Windows, sem argumentos."
        ),
    }
}

/// After what it is about, as what it has or does.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "tem uma ação que o Plinth não consegue ler".into(),
        StepsProblem::UnknownKey { qt, vk } => format!(
            "tem um atalho com uma tecla que o Plinth não conhece (tecla do Qt {qt}, tecla \
             virtual {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "tem um atalho que o Plinth não pode enviar ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "tem uma espera que o Plinth não consegue ler".into(),
        StepsProblem::OtherAction { action } => {
            format!("tem uma ação que não é atalho nem espera ({action})")
        }
        StepsProblem::NoKeys => "não envia nenhuma tecla".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("tem {}, e o máximo é {max}", steps(*len))
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "tem `{field}: {ms}`; o valor precisa estar entre 1 e {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("leva {ms} ms, e o máximo por toque é {max} ms")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` não está no perfil"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` não é um arquivo PNG, WebP, JPEG, GIF nem SVG")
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
            format!("`{name}` não está entre os programas e links mostrados")
        }
        LaunchError::NotOpened { name, why } => format!("Não foi possível abrir {name}: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "o código {} não é de nenhuma tecla do Windows, e o Plinth não sabe enviá-lo",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("o SendInput entregou {sent} de {}", events(*total))
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("Não foi possível ler {file}: {why}"),
        StoreProblem::NotValid(why) => format!("{file} não é válido: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} não é válido: `{name}` não tem programa")
        }
        StoreProblem::NotWritten(why) => format!("Não foi possível salvar {file}: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("Não foi possível ler {LAUNCHERS_FILE}: {why}")
        }
        LaunchersFileError::NotValid(why) => format!("{LAUNCHERS_FILE} não é válido: {why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` não é um nome válido: use de 1 a 32 letras minúsculas, \
             números, `_` ou `-`, começando com uma letra ou um número"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` aparece duas vezes")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` está com o destino vazio")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` não está mais na pasta"),
        Refusal::Locked => "O painel está bloqueado: desbloqueie para mudar de modelo".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` não carregou: {}", template_error(error)),
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "Demorou demais para responder três vezes seguidas.",
        WidgetError::OutOfMemory => "Pediu memória demais três vezes seguidas.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Falhou três vezes seguidas.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!(
            "`{file}` não está em um formato que o Plinth possa usar: PNG, JPG, WebP, GIF ou SVG."
        ),
        PictureProblem::Broken { file, reason } => {
            format!("Não é possível ler `{file}`: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "um ícone",
                ImageUse::ButtonImage => "a imagem de um botão",
                ImageUse::Background => "um fundo",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` mede {measured}, e o máximo para {what} é {limit}."),
                false => format!("`{file}` ocupa {measured}, e o máximo para {what} é {limit}."),
            };
            format!("{why} As animadas e os SVG não são reduzidos.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!(
                "`{file}` é grande demais para abrir: o máximo é {}.",
                weight(*max)
            )
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` mede {width} × {height}: o máximo são {} megapixels.",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => {
            format!("Não foi possível ler `{file}`: {detail}")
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
        UnsupportedImage::Truncated => "o arquivo está incompleto",
        UnsupportedImage::ZeroSize => "o tamanho é zero",
        UnsupportedImage::PngFirstChunk => "o primeiro bloco não é IHDR",
        UnsupportedImage::WebpFirstChunk => "o primeiro bloco não é VP8, VP8L nem VP8X",
        UnsupportedImage::RiffSize => "o tamanho indicado no RIFF não é o do arquivo",
        UnsupportedImage::NotAKeyFrame => "o quadro VP8 não é um quadro-chave",
        UnsupportedImage::NoVp8lSignature => "falta a assinatura VP8L",
        UnsupportedImage::NoFrameHeader => "falta o cabeçalho com o tamanho",
        UnsupportedImage::UnsupportedJpeg => "é um tipo de JPEG sem suporte",
        UnsupportedImage::UnknownBlock => "tem um bloco desconhecido",
        UnsupportedImage::NoSvgNamespace => "falta o namespace do SVG",
        UnsupportedImage::Undecodable => "o conteúdo não é uma imagem, ou está danificado",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("O arquivo `{file}` é um link ou não pode ser aberto."),
        ByHand::NotYaml => format!("O arquivo `{file}` não é um YAML que o Plinth consiga ler."),
        ByHand::TooLarge => format!("O arquivo `{file}` não pode passar de 64 KB."),
        ByHand::UnknownVersion => format!("O arquivo `{file}` não diz `version: 1`."),
        ByHand::WrongKind => {
            format!("O `looks` do arquivo `{file}` não está escrito como deveria.")
        }
        ByHand::TooMuch => {
            "Este modelo tem em `widgets/` mais do que o Plinth lê para mudá-lo.".to_string()
        }
        ByHand::Shortcuts => format!("O arquivo `{file}` usa atalhos de YAML, os sinais & e *."),
    };
    format!("{why} Só dá para mudar à mão.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` usa atalhos de YAML, os sinais & e *. Só dá para mudar à mão, no arquivo."),
        EditError::Unreadable => format!("Do jeito que `{name}` está escrito, só dá para mudar à mão, no arquivo."),
        EditError::Changed => format!("O arquivo de `{name}` mudou desde que você o abriu, então nada foi salvo."),
        EditError::WidgetChanged(file) => format!("O arquivo `{file}` mudou desde que você o abriu, então nada foi salvo."),
        EditError::HalfSaved { file, why } => format!("O arquivo `{file}` foi salvo e o modelo não. Salve de novo para gravar o que falta. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Não dá para escrever esta mudança sem mexer em mais alguma coisa do arquivo. Nada foi salvo: faça à mão.".into(),
        EditError::OriginalGone => "O Plinth não tem mais o que havia antes, então faltaria algo. Nada foi salvo: descarte as mudanças.".into(),
        EditError::NoName(_) => "Falta o nome do botão.".into(),
        EditError::NoAction(_) => "Falta escolher o que o botão faz.".into(),
        EditError::NoFolderName(_) => "Falta o nome da pasta.".into(),
        EditError::NoWayIn(which) => format!("Nada abriria a pasta `{which}`."),
        EditError::NoWayOut(which) => format!("Não haveria como voltar da pasta `{which}`."),
        EditError::EmptyPage { name: which, .. } => format!("A página `{which}` ficaria sem botões."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Para ter imagens ou cores de um widget, o modelo precisa ser uma pasta, `{folder}`. Nada foi salvo."),
        EditError::System(why) => format!("Nada foi salvo: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "tem uma quebra de linha",
        TitleProblem::Empty => "está vazio",
        TitleProblem::TooLong => "tem mais de 40 caracteres",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` está no painel, que está bloqueado: desbloqueie o painel para excluir o modelo.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("Não foi possível excluir `{name}`. Talvez outro programa esteja usando o modelo: feche esse programa e tente de novo. ({why})")
        }
        LibraryError::Bin(why) => format!("Não foi possível excluir `{name}`: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` vem com o Plinth e não muda: duplique e mude a cópia.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("O título {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Outro dos seus modelos já se chama `{title}`.")
        }
        LibraryError::Read(error) => format!(
            "Não foi possível copiar `{name}`: {}",
            template_error(error)
        ),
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
        return format!("`{name}` não carregou: {}", rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` não cabe neste monitor: os botões precisam de {} de largura, e ao lado da \
             barra lateral há {available}",
            pixels(*needed)
        ),
        FitArea::PageHeight => format!(
            "`{name}` não cabe neste monitor: os botões precisam de {} de altura, e o painel tem \
             {available}",
            pixels(*needed)
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` não cabe neste monitor: a barra lateral precisa de {} de altura, e o \
             painel tem {available}",
            pixels(*needed)
        ),
        FitArea::SidebarWidth => format!(
            "A barra lateral de `{name}` é estreita demais: os botões precisam de {} de largura, \
             e há {available}",
            pixels(*needed)
        ),
    }
}

/// In the place `at` of a template, a JSON pointer: empty for all of it.
fn in_place(at: &str) -> String {
    if at.is_empty() {
        "na raiz do modelo".into()
    } else {
        format!("em `{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "o arquivo não é um YAML válido".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!("o arquivo não é um YAML válido: há um erro na linha {line}, coluna {column}"),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("a chave `{key}` aparece duas vezes {}", in_place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "a chave `{key}` aparece duas vezes {}, que começa na linha {line}, coluna {column}",
            in_place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"o valor de `schema_version` precisa estar entre aspas, como "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("o Plinth não aceita o formato {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("falta `{field}`"),
        TemplateError::Number { field } => format!("o campo numérico `{field}` não é válido"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (idioma `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("etapa {step} de `{id}`: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (estado {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!("o estilo de `{id}` não é válido: {}", template_error(error))
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => format!("não foi possível ler `{path}`: {detail}"),
        ReadProblem::Unreadable { reference, detail } => {
            format!("não foi possível ler `{reference}`: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` não é um nome de arquivo de modelo")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` não é uma pasta com um arquivo template.yaml")
        }
        ReadProblem::NotAKey { key } => format!("`{key}` não é a chave de nenhum modelo"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("falta `{field}` {}", in_place(at)),
        ShapeProblem::NotAllowed { fields } if fields.len() == 1 => {
            format!(
                "{} há um campo desconhecido: {}",
                in_place(at),
                list(fields)
            )
        }
        ShapeProblem::NotAllowed { fields } => {
            format!("{} há campos desconhecidos: {}", in_place(at), list(fields))
        }
        ShapeProblem::WrongType { expected } => {
            let what = if at.is_empty() {
                "o modelo".into()
            } else {
                format!("`{at}`")
            };
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what} precisa ser do tipo {one}"),
                _ => format!(
                    "{what} precisa ser de um destes tipos: {}",
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{value} não é aceito {}; as opções são {}",
            in_place(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("o valor {} está fora do intervalo permitido", in_place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("{value} não tem o formato esperado {}", in_place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "o modelo não é válido".into(),
        ShapeProblem::Other(_) => format!("o conteúdo {} não é válido", in_place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "nulo",
        ShapeType::Boolean => "booleano",
        ShapeType::Integer => "número inteiro",
        ShapeType::Number => "número",
        ShapeType::Text => "texto",
        ShapeType::List => "lista",
        ShapeType::Map => "mapa",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("em `{text}`, `{name}` não é o nome de nenhuma tecla")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("em `{text}`, `{name}` não é um modificador (shift, ctrl, alt, win)")
        }
        KeyProblem::Twice { text, code } => {
            format!("em `{text}`, a tecla {code} aparece duas vezes")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "um modelo de um único arquivo não pode usar imagens; \
                                     coloque-o em uma pasta com template.yaml"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` aponta para fora da pasta do modelo")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("não foi possível ler `{path}`: {detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` não é um arquivo comum"),
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` é grande demais: tem {bytes} bytes, e o máximo é {max}")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` tem mais de {max} bytes"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` é um ícone do Plinth: use-o em `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("falta a pasta no nome `{name}`: escreva-o como `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` não é um nome de ícone: escreva `lucide:<nome>` ou `game:<pasta>/<nome>`"
        ),
        IconProblem::Unknown { name } => format!("o Plinth não tem nenhum ícone `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "o tema não é válido: `{token}` está sem valor; uma cor precisa estar entre aspas, \
             como \"#1e1e2e\", porque em YAML um # sem aspas inicia um comentário"
        ),
        ThemeProblem::BaseNotAName => {
            "o tema não é válido: `base` precisa ser o nome de um tema".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "o tema não é válido: `theme` precisa ser o nome de um tema ou um mapa".into()
        }
        ThemeProblem::Invalid(invalid) => format!("o tema não é válido: {}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}`", id.as_str()),
        Location::Named(part) => format!("a {}", named(part)),
        Location::View(view) => format!("a {}", shown(view)),
        Location::Template => "um botão".into(),
    }
}

/// A page or a folder without its article, which joins the word before it.
fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("página `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("página `{id}` da pasta `{folder}`"),
        NamedPart::Folder(id) => format!("pasta `{id}`"),
    }
}

/// A page as it is on screen, without its article either.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("página `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("página `{}` da pasta `{folder}`", view.page())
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
        InvalidCode::UnknownAction(action) => format!("a ação `{action}` não existe"),
        InvalidCode::EmptyTemplate => "o modelo não tem nenhuma página".into(),
        InvalidCode::DuplicateComponentId(id) => format!("há mais de um botão com o id `{id}`"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` não serve como id de página: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("há mais de uma página com o id `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("`{id}` não serve como id de pasta: {}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("há mais de uma pasta com o id `{id}`"),
        InvalidCode::InvalidTitle { reason } => {
            format!("o título do modelo não é válido: {}", bad_title(*reason))
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "página ou pasta".into(),
            };
            format!("o nome da {whose} não é válido: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "a sequência de teclas está vazia".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "a sequência de teclas é longa demais: tem {}, e o máximo é {max}",
            steps(*len)
        ),
        InvalidCode::InvalidChord { code } => {
            format!("a tecla {code} aparece duas vezes em uma combinação")
        }
        InvalidCode::InvalidPageReference(id) => format!("a página `{id}` não existe"),
        InvalidCode::InvalidFolderReference(id) => format!("a pasta `{id}` não existe"),
        InvalidCode::FolderUnreachable(id) => {
            format!("não há como chegar à pasta `{id}` pelas páginas nem pela barra lateral")
        }
        InvalidCode::FolderWithoutExit(view) => format!(
            "não há como voltar da {}: coloque `app.back`, `app.home` ou `app.go_to_page` nela \
             ou na barra lateral",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` não é um nome de token válido")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("o token `{token}` está definido duas vezes")
        }
        InvalidCode::UnknownToken(token) => format!("o token `{token}` não existe"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "o valor do token `{token}` precisa ser {}",
            match expected {
                TokenKind::Color =>
                    r##"uma cor, como "#1e1e2e", ou "#1e1e2e80" com transparência"##,
                TokenKind::Dimension => r#"uma medida em pixels inteiros, como "64px""#,
                TokenKind::Duration => r#"uma duração em milissegundos inteiros, como "200ms""#,
                TokenKind::FontWeight =>
                    r#"uma espessura de fonte de 1 a 1000 ou um nome como "bold""#,
                TokenKind::Number =>
                    "um número com no máximo duas casas decimais, por exemplo \
                                      1.2",
                TokenKind::FontFamily => "uma lista de nomes de fontes",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("o token `{token}` é fixo, e um modelo não pode mudá-lo")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("o token `{token}` só pode ser mudado por um tema, não por um modelo")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "o token `{token}` é uma cor de texto ou de ícone e precisa ser opaco, como \
                 \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "o token `{token}` é um fundo sem nada por baixo e precisa ser opaco, como \
                 \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!("o token `{token}` não pode ser um alias de `{target}`, que não existe")
            }
            AliasProblem::OfAlias => format!(
                "o token `{token}` não pode ser um alias de `{target}`, que já é um alias: use \
                 um token com valor próprio"
            ),
            AliasProblem::OtherKind => format!(
                "o token `{token}` não pode ser um alias de `{target}`, que tem outro tipo de \
                 valor"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("o tema `{name}` não existe; os temas são: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("o valor do token `{token}` é {value} e precisa estar entre {min} e {max}")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "o token `{token}` precisa de uma lista com pelo menos um nome de fonte, só com \
             letras, números, espaços e hifens"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "os botões `{a}` e `{b}` ocupam a mesma célula na {}",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("os botões `{a}` e `{b}` ocupam a mesma célula")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("a grade da página precisa de {needed} px de altura")
                }
                FitArea::PageWidth => {
                    format!("a grade da página precisa de {needed} px de largura")
                }
                FitArea::SidebarHeight => {
                    format!("a barra lateral precisa de {needed} px de altura")
                }
                FitArea::SidebarWidth => {
                    format!("a barra lateral precisa de {needed} px de largura")
                }
            };
            format!("o tema não cabe no painel: {what}, e só há {available}")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` não é um caminho de imagem válido: {}",
            match reason {
                PathProblem::Parent => "não pode ter `..`",
                PathProblem::TooManyParts => "tem mais de 4 partes",
                PathProblem::BadPart => {
                    "cada parte precisa começar com uma letra ou um número e ter só letras, \
                     números, `.`, `_` e `-`, até 64 caracteres"
                }
                PathProblem::Extension => {
                    "precisa terminar em `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` ou `.svg`, em \
                     minúsculas"
                }
                PathProblem::Reserved => "usa um nome que o Windows reserva para um dispositivo",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "a imagem de um botão",
                ImageUse::Icon => "um ícone",
                ImageUse::Background => "um fundo",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("mede {width}x{height}, e o máximo é {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("tem {bytes} bytes, e o máximo é {max}")
                }
            };
            format!("`{path}` é grande demais para {what}: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "o Plinth não aceita `{path}`: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` não é um arquivo {}", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "as imagens do modelo passam de 64 arquivos ou de 16 MiB".into()
        }
        InvalidCode::UnknownImage(index) => format!("o modelo não tem a imagem {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "um botão não pode mudar o token `{token}`; o `style` dele só aceita \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow` e \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} está na barra lateral, que não aceita `{field}`",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} é o botão de bloqueio, por isso não pode ficar desativado com o painel bloqueado",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => {
            format!("{} tem {}, e o máximo é {max}", who(at), steps(*len))
        }
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{} tem `{field}: {ms}`; o valor precisa estar entre 1 e {}",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} mantém pressionada uma lista de teclas, e `{field}` só aceita uma tecla ou uma combinação",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{} só pode ter um destes: `hold`, `loop` ou `repeat`",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{} tem `stop_on_key`, mas não mantém nenhuma tecla pressionada",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{} repete a cada {ms} ms, e o mínimo é {} ms",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{} não pode ter `{action}` no `loop`", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} repete enquanto está pressionado, por isso não pode ter `long_press` nem \
             `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "{} tem etapas que terminam com uma espera, que não faz nada",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => {
            format!("{} leva {ms} ms, e o máximo por toque é {max} ms", who(at))
        }
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{} não pode ter `{action}` nas etapas", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{} não pode ter `{}` no `{gesture}`",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} só aceita um toque simples, por isso não pode ter `{gesture}`",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` tem `{field}: {ms}`; o valor precisa estar entre {min} e {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "{} tem o idioma `{language}`; um idioma se escreve como `es`, `es-ES` ou `zh-Hans`",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{} tem {} por idioma sem o inglês; adicione `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{} tem `languages` e também {} por idioma; use só uma das duas formas",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{} tem o formato de relógio `{format}`; ele se escreve com HH, mm, ss, dd, MM, yyyy \
             e `:`, `/`, `-`, `.` ou um espaço",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} passa `{param}` para `{source_name}`, que não aceita esse campo",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{} não pode ter `show` junto com `hold`, `loop` ou `repeat`",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{} não pode ter `show`: o toque é uma ação do painel",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{} não faz nem mostra nada", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{} tem um `widget`, que não aceita `{field}`", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} passa ao seu widget um `{param}` que não é um número inteiro, `true`, `false` nem uma opção", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{} tem um `long_press` ou um `double_tap`, mas falta o toque",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} mostra `self.toggle`, mas não tem um toque para alterná-lo",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} passa `every_ms` para `self.toggle`, que muda com um toque",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{} não tem toque, mas o idioma `{language}` adiciona um",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{} tem `states` para `{source_name}`, que mostra texto",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{} tem um estado com `{condition}` para `{source_name}`, que usa `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!("{} não tem toque, mas um dos estados tem", who(at))
        }
        InvalidCode::PanelActionInState => format!(
            "{} tem um estado com uma ação do painel no toque, e um estado só envia teclas",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{} tem um estado com um toque próprio, e o toque desse botão é sempre o mesmo",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (estado {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (idioma `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("o Plinth não aceita o formato {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "um texto",
        ByLanguage::Keys => "teclas",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "está vazio",
        IdProblem::TooLong => "tem mais de 64 caracteres",
        IdProblem::BadStart => "precisa começar com uma letra minúscula",
        IdProblem::BadCharacter => "só pode ter letras minúsculas, números e `_`",
        IdProblem::Root => "o Plinth reserva esse id para a raiz do modelo",
        IdProblem::NoDeck => "precisa ser `<pasta>/<página>`",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "tem uma quebra de linha",
        NameProblem::Empty => "está vazio",
        NameProblem::TooLong => "tem mais de 24 caracteres",
    }
}
