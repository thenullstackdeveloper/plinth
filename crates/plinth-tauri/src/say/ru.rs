//! Russian.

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

pub struct Russian;

/// The form of what is counted that goes with `n`.
fn form(n: u64, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    plural(UiLanguage::Russian, n, Forms { one, few, many })
}

/// As many steps as `len`.
fn steps(len: usize) -> String {
    let word = form(as_count(len), "шаг", "шага", "шагов");
    format!("{len} {word}")
}

fn as_count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn pixels(n: u32) -> String {
    let word = form(n.into(), "пиксель", "пикселя", "пикселей");
    format!("{n} {word}")
}

fn bytes_of(n: u64) -> String {
    let word = form(n, "байт", "байта", "байт");
    format!("{n} {word}")
}

impl Catalogue for Russian {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Шаблоны".into(),
            Label::BuiltIn => "Встроенные".into(),
            Label::MyTemplates => "Мои шаблоны".into(),
            Label::NoTemplates => "(нет)".into(),
            Label::LockedLine => {
                "Панель заблокирована: разблокируй её, чтобы сменить шаблон".into()
            }
            Label::ImportItem => "Импорт профиля Stream Deck…".into(),
            Label::ReloadTemplates => "Перезагрузить шаблоны".into(),
            Label::OpenTemplatesFolder => "Открыть папку с шаблонами".into(),
            Label::Settings => "Настройки…".into(),
            Label::Quit => "Выход".into(),
            Label::PlinthSettings => "Настройки Plinth".into(),
            Label::ImportProfile => "Импорт профиля Stream Deck".into(),
            Label::ProfileFiles => "Профиль Stream Deck".into(),
            Label::ChooseTemplateFolder => "Выбери, куда поместить шаблон".into(),
            Label::SaveReport => "Сохранить отчёт об импорте".into(),
            Label::ChooseProgram => "Выбери программу".into(),
            Label::ProgramFiles => "Программа".into(),
            Label::ChoosePicture => "Выбери изображение".into(),
            Label::PictureFiles => "Изображения".into(),
            Label::Invalid { name } => format!("{name} (с ошибкой)"),
            Label::Display { number } => format!("Монитор {number}"),
            Label::BlankHome => "Главная".into(),
            Label::BlankBack => "Назад".into(),
            Label::BlankLock => "Блокировка".into(),
            Label::BlankMouse => "Мышь".into(),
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
            ProfileError::NotAProfile => format!("`{file}` — не профиль Stream Deck"),
            ProfileError::Version(version) => format!(
                "`{file}` — профиль Stream Deck версии {version}, а такие Plinth пока не импортирует"
            ),
            ProfileError::OutsideFolder => {
                format!("В `{file}` есть файл за пределами папки профиля")
            }
            ProfileError::TooManyFiles => format!("В `{file}` слишком много файлов"),
            ProfileError::TooLarge => {
                format!("Файл `{file}` слишком большой, импортировать его нельзя")
            }
            ProfileError::FileTooLarge => {
                format!("В `{file}` есть слишком большой файл, импортировать его нельзя")
            }
            ProfileError::BadFile { path, why } => {
                format!("Plinth не может прочитать файл `{path}` в `{file}`: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("В `{file}` нет ничего, что Plinth может импортировать")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("Windows не приняла нажатие: {}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` уже есть в списке"),
            Failure::NotAProgram { file } => format!("`{file}` — не программа"),
            Failure::ExplorerRefused => "Проводнику Windows нельзя назначить шаблон".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. Ярлыки не появятся, пока ты не исправишь файл и не выберешь \
                 «Перезагрузить шаблоны» в трее.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::Russian), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across {
                    "ширину"
                } else {
                    "высоту"
                };
                let needed = pixels(needed);
                format!(
                    "Шаблон `{name}` не помещается на этом мониторе: его кнопки вместе занимают \
                     {needed} в {side}, а доступно только {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("Не удалось открыть диалоговое окно: {why}"),
            Failure::NoImport => "Сейчас никакой профиль не импортируется.".into(),
            Failure::NothingToImport { file } => {
                format!("В `{file}` нечего импортировать.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl Russian {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("Не удалось прочитать `{file}`: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("Не удалось подготовить `{file}`: {why}"),
            ImportProblem::DoesNotLoad(error) => format!(
                "Шаблон, который получается из `{file}`, не загружается: {}",
                template_error(error)
            ),
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("Не удалось записать шаблон: {why}"),
        NotWritten::Report(why) => format!("Не удалось записать отчёт: {why}"),
        NotWritten::ReportOfATemplate => {
            "Из этого профиля получается шаблон: отчёт сохраняется рядом с ним.".into()
        }
        NotWritten::NoLaunchersFolder => {
            format!("Для {LAUNCHERS_FILE} нет папки, поэтому ярлыки шаблона не добавлены.")
        }
        NotWritten::LaunchersKept(error) => format!(
            "{}, поэтому ярлыки шаблона не добавлены.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "Не удалось записать {LAUNCHERS_FILE} ({why}), поэтому ярлыки шаблона не добавлены."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("Это действие плагина {plugin} ({action}): Plinth не запускает плагины.")
        }
        NoteReason::Unsupported { action } => {
            format!("Это действие Stream Deck, которое Plinth пока не умеет переносить ({action}).")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth не знает эту клавишу (клавиша Qt {qt}, виртуальная клавиша {vk}).")
        }
        NoteReason::ExtraHotkeys => {
            "Здесь было несколько сочетаний клавиш: осталось только первое.".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Вместо Cmd теперь Ctrl (было {original}): сочетание клавиш из приложения для macOS \
             здесь может делать что-то другое."
        ),
        NoteReason::DefaultPageIgnored => {
            "Страница по умолчанию из профиля не импортируется.".into()
        }
        NoteReason::EmptyPage => {
            "На странице нет ничего, что Plinth может импортировать, поэтому она не вошла.".into()
        }
        NoteReason::Dial => "Поворотные ручки и сенсорные полосы не импортируются.".into(),
        NoteReason::OrphanFolder => {
            "Ни одна кнопка шаблона не открывает эту папку, поэтому она не вошла.".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("Кнопка вела на страницу {index}, которой в шаблоне нет.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "Мультидействие нельзя превратить в шаги кнопки: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => "Во втором состоянии нажималась другая клавиша: теперь \
                                        оба состояния нажимают первую."
            .into(),
        NoteReason::ImageRejected { why } => {
            format!("Изображение не вошло: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => "Изображение не вошло: с ним изображения шаблона превысили бы \
                                   предел в 64 файла или 16 МиБ."
            .into(),
        NoteReason::NotAWindowsTarget { target } => format!(
            "Кнопка открывает `{target}`, а ярлык может открыть только веб-ссылку или программу \
             на диске Windows, без аргументов."
        ),
    }
}

/// After what it is about, a multi action, which is neuter.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => {
            "в нём есть действие, которое Plinth не может прочитать".into()
        }
        StepsProblem::UnknownKey { qt, vk } => format!(
            "в нём есть сочетание с клавишей, которую Plinth не знает (клавиша Qt {qt}, \
             виртуальная клавиша {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "в нём есть сочетание клавиш, которое Plinth не может отправить ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => {
            "в нём есть пауза, которую Plinth не может прочитать".into()
        }
        StepsProblem::OtherAction { action } => {
            format!("в нём есть другое действие, кроме сочетаний клавиш и пауз ({action})")
        }
        StepsProblem::NoKeys => "оно не нажимает ни одной клавиши".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("в нём {}, а можно не больше {max}", steps(*len))
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "в нём указано `{field}: {ms}`, а можно от 1 до {}",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("оно длится {ms} мс, а нажатие может длиться не дольше {max} мс")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("в профиле нет файла `{path}`"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` — не файл PNG, WebP, JPEG, GIF или SVG")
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
        LaunchError::NotShown(name) => format!("`{name}` нет среди показанных ярлыков"),
        LaunchError::NotOpened { name, why } => format!("Не удалось открыть {name}: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "коду {} не соответствует ни одна клавиша Windows, и Plinth не знает, как его \
                 отправить",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            // After "из", the genitive.
            let events = form(as_count(*total), "события", "событий", "событий");
            format!("SendInput доставила {sent} из {total} {events}")
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("Не удалось прочитать {file}: {why}"),
        StoreProblem::NotValid(why) => format!("В файле {file} ошибка: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("В файле {file} ошибка: для `{name}` не указана программа")
        }
        StoreProblem::NotWritten(why) => format!("Не удалось записать {file}: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("Не удалось прочитать {LAUNCHERS_FILE}: {why}")
        }
        LaunchersFileError::NotValid(why) => format!("В файле {LAUNCHERS_FILE} ошибка: {why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` не подходит как имя ярлыка: нужно от 1 до 32 строчных \
             латинских букв, цифр, `_` или `-`, и первой должна быть буква или цифра"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: ярлык `{name}` указан дважды")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: ярлык `{name}` ничего не открывает, его цель пуста")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("Шаблона `{name}` больше нет в его папке"),
        Refusal::Locked => "Панель заблокирована: разблокируй её, чтобы сменить шаблон".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => {
            format!("Шаблон `{name}` не загрузился: {}", template_error(error))
        }
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "Три раза подряд отвечал слишком долго.",
        WidgetError::OutOfMemory => "Три раза подряд запросил слишком много памяти.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "Три раза подряд завершился ошибкой.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!("Plinth не может использовать формат файла `{file}`: подходят PNG, JPG, WebP, GIF и SVG."),
        PictureProblem::Broken { file, reason } => {
            format!("Не удаётся прочитать `{file}`: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "значка",
                ImageUse::ButtonImage => "изображения кнопки",
                ImageUse::Background => "фона",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("Размер `{file}` — {measured}, а для {what} можно не больше {limit}."),
                false => format!("`{file}` занимает {measured}, а для {what} можно не больше {limit}."),
            };
            format!("{why} Анимированные изображения и SVG не уменьшаются.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!("`{file}` слишком большой, чтобы его открыть: можно не больше {}.", weight(*max))
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!("Размер `{file}` — {width} × {height}: можно не больше {} мегапикселей.", max / 1_000_000),
        PictureProblem::Unreadable { file, detail } => format!("Не удалось прочитать `{file}`: {detail}"),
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
    super::weight(bytes, ',', ["КБ", "МБ"])
}

/// What is wrong with an image that is not read.
fn not_supported(reason: UnsupportedImage) -> &'static str {
    match reason {
        UnsupportedImage::Truncated => "файл неполный",
        UnsupportedImage::ZeroSize => "размер изображения равен нулю",
        UnsupportedImage::PngFirstChunk => "первый блок — не IHDR",
        UnsupportedImage::WebpFirstChunk => "первый блок — не VP8, VP8L или VP8X",
        UnsupportedImage::RiffSize => "размер в RIFF не совпадает с размером файла",
        UnsupportedImage::NotAKeyFrame => "кадр VP8 — не ключевой",
        UnsupportedImage::NoVp8lSignature => "нет подписи VP8L",
        UnsupportedImage::NoFrameHeader => "нет заголовка с размером изображения",
        UnsupportedImage::UnsupportedJpeg => "такой вид JPEG не поддерживается",
        UnsupportedImage::UnknownBlock => "в файле есть неизвестный блок",
        UnsupportedImage::NoSvgNamespace => "не указано пространство имён SVG",
        UnsupportedImage::Undecodable => "внутри не изображение, или файл повреждён",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("Файл `{file}` — это ссылка, или его не удаётся открыть."),
        ByHand::NotYaml => format!("Файл `{file}` — не YAML, который Plinth может прочитать."),
        ByHand::TooLarge => format!("Файл `{file}` не может быть больше 64 КБ."),
        ByHand::UnknownVersion => format!("В файле `{file}` нет `version: 1`."),
        ByHand::WrongKind => format!("В файле `{file}` поле `looks` записано не так, как нужно."),
        ByHand::TooMuch => {
            "В `widgets/` этого шаблона больше, чем Plinth читает, чтобы его менять.".to_string()
        }
        ByHand::Shortcuts => format!("В файле `{file}` есть сокращения YAML, знаки & и *."),
    };
    format!("{why} Изменить это можно только вручную.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("В `{name}` есть сокращения YAML, знаки & и *. Изменить это можно только вручную, в файле."),
        EditError::Unreadable => format!("`{name}` записан так, что менять его можно только вручную, в файле."),
        EditError::Changed => format!("Файл `{name}` изменился с тех пор, как был открыт, поэтому ничего не сохранено."),
        EditError::WidgetChanged(file) => format!("Файл `{file}` изменился с тех пор, как был открыт, поэтому ничего не сохранено."),
        EditError::HalfSaved { file, why } => format!("Файл `{file}` сохранён, а шаблон нет. Сохрани ещё раз, чтобы записать остальное. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "Это изменение нельзя записать, не затронув что-то ещё в файле. Ничего не сохранено: внеси его вручную.".into(),
        EditError::OriginalGone => "У Plinth больше нет прежней версии, поэтому чего-то бы не хватало. Ничего не сохранено: откажись от изменений.".into(),
        EditError::NoName(_) => "Кнопке нужно название.".into(),
        EditError::NoAction(_) => "Выбери, что делает кнопка.".into(),
        EditError::NoFolderName(_) => "Папке нужно название.".into(),
        EditError::NoWayIn(which) => format!("Папку `{which}` ничто бы не открывало."),
        EditError::NoWayOut(which) => format!("Из папки `{which}` не было бы пути назад."),
        EditError::EmptyPage { name: which, .. } => format!("Страница `{which}` осталась бы без кнопок."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("Чтобы в шаблоне были изображения или цвета виджета, он должен быть папкой `{folder}`. Ничего не сохранено."),
        EditError::System(why) => format!("Ничего не сохранено: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "содержит перенос строки",
        TitleProblem::Empty => "пустое",
        TitleProblem::TooLong => "длиннее 40 символов",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("Шаблон `{name}` на панели, а она заблокирована: разблокируй её, чтобы удалить шаблон.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("Не удалось удалить `{name}`. Возможно, шаблон открыт в другой программе: закрой её и попробуй ещё раз. ({why})")
        }
        LibraryError::Bin(why) => format!("Не удалось удалить `{name}`: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` входит в Plinth и не меняется: сделай копию и меняй её.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("Название {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Другой твой шаблон уже называется `{title}`.")
        }
        LibraryError::Read(error) => {
            format!("Не удалось скопировать `{name}`: {}", template_error(error))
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
        return format!("Шаблон `{name}` не загрузился: {}", rule(error));
    };
    let needed = pixels(*needed);
    match area {
        FitArea::PageWidth => format!(
            "Шаблон `{name}` не помещается на этом мониторе: его кнопки вместе занимают {needed} \
             в ширину, а рядом с боковой панелью есть только {available}"
        ),
        FitArea::PageHeight => format!(
            "Шаблон `{name}` не помещается на этом мониторе: его кнопки вместе занимают {needed} \
             в высоту, а доступно только {available}"
        ),
        FitArea::SidebarHeight => format!(
            "Шаблон `{name}` не помещается на этом мониторе: высота его боковой панели — \
             {needed}, а доступно только {available}"
        ),
        FitArea::SidebarWidth => format!(
            "Боковая панель шаблона `{name}` слишком узкая: её кнопки занимают {needed} в ширину, \
             а доступно только {available}"
        ),
    }
}

/// The place `at` of a template, a JSON pointer: empty for all of it. It goes after "в".
fn place(at: &str) -> String {
    if at.is_empty() {
        "корне шаблона".into()
    } else {
        format!("`{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "в файле ошибка YAML".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!("в файле ошибка YAML: строка {line}, столбец {column}"),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("ключ `{key}` указан дважды в {}", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "ключ `{key}` указан дважды в {} (начало блока: строка {line}, столбец {column})",
            place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"значение `schema_version` нужно писать в кавычках, например "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth не поддерживает формат {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("не хватает `{field}`"),
        TemplateError::Number { field } => format!("в поле `{field}` неверное число"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (язык `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("кнопка `{id}`, шаг {step}: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (состояние {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!("ошибка в стиле кнопки `{id}`: {}", template_error(error))
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => format!("не удалось прочитать `{path}`: {detail}"),
        ReadProblem::Unreadable { reference, detail } => {
            format!("не удалось прочитать `{reference}`: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` не подходит как имя файла шаблона")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` — не папка с файлом template.yaml")
        }
        ReadProblem::NotAKey { key } => format!("нет шаблона с ключом `{key}`"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("в {} не хватает `{field}`", place(at)),
        ShapeProblem::NotAllowed { fields } if fields.len() == 1 => {
            format!("в {} есть неизвестное поле: {}", place(at), list(fields))
        }
        ShapeProblem::NotAllowed { fields } => {
            format!("в {} есть неизвестные поля: {}", place(at), list(fields))
        }
        ShapeProblem::WrongType { expected } => {
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("нужный тип значения в {}: {one}", place(at)),
                _ => format!(
                    "в {} нужен один из этих типов значения: {}",
                    place(at),
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "в {} нельзя указать {value}; варианты: {}",
            place(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("значение в {} выходит за допустимые пределы", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("значение {value} в {} записано не в том формате", place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "в шаблоне ошибка".into(),
        ShapeProblem::Other(_) => format!("в {} ошибка", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "null",
        ShapeType::Boolean => "логическое значение",
        ShapeType::Integer => "целое число",
        ShapeType::Number => "число",
        ShapeType::Text => "текст",
        ShapeType::List => "список",
        ShapeType::Map => "словарь",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("в `{text}` неизвестная клавиша `{name}`")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("`{name}` в `{text}` — не модификатор (shift, ctrl, alt, win)")
        }
        KeyProblem::Twice { text, code } => {
            format!("в `{text}` клавиша {code} указана дважды")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "в шаблоне из одного файла не может быть изображений; \
                                     помести его в папку с template.yaml"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("путь `{path}` ведёт за пределы папки шаблона")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("не удалось прочитать `{path}`: {detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` — не обычный файл"),
        ImageProblem::TooLarge { path, bytes, max } => format!(
            "файл `{path}` слишком большой: {}, а можно не больше {max}",
            bytes_of(*bytes)
        ),
        ImageProblem::Grew { path, max } => {
            // After "больше", the genitive.
            let bytes = form(*max, "байта", "байт", "байт");
            format!("файл `{path}` больше {max} {bytes}")
        }
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` — это значок Plinth, его указывают в `icon`")
        }
        IconProblem::NoFolder { name } => {
            format!("для `{name}` нужно указать и папку, например `game:delapouite/backpack`")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` не подходит как имя значка: нужно `lucide:<имя>` или `game:<папка>/<имя>`"
        ),
        IconProblem::Unknown { name } => format!("в Plinth нет значка `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "ошибка в теме: у `{token}` нет значения; цвет пишут в кавычках, например \
             \"#1e1e2e\", потому что в YAML знак # без кавычек начинает комментарий"
        ),
        ThemeProblem::BaseNotAName => "ошибка в теме: в `base` нужно указать имя темы".into(),
        ThemeProblem::NotANameOrAMap => {
            "ошибка в теме: в `theme` нужно указать имя темы или словарь".into()
        }
        ThemeProblem::Invalid(invalid) => format!("ошибка в теме: {}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// The case of who breaks a rule. A button, a page and a folder are all
/// feminine, so what is said of them agrees with any of the three.
#[derive(Clone, Copy)]
enum Case {
    Nominative,
    Genitive,
    Prepositional,
}

impl Case {
    fn button(self) -> &'static str {
        match self {
            Case::Nominative => "кнопка",
            Case::Genitive => "кнопки",
            Case::Prepositional => "кнопке",
        }
    }

    fn page(self) -> &'static str {
        match self {
            Case::Nominative => "страница",
            Case::Genitive => "страницы",
            Case::Prepositional => "странице",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Case::Nominative => "папка",
            Case::Genitive => "папки",
            Case::Prepositional => "папке",
        }
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is.
fn who(at: &Location) -> String {
    whom(at, Case::Nominative)
}

/// The same, after "у" or after what is of it.
fn whose(at: &Location) -> String {
    whom(at, Case::Genitive)
}

fn whom(at: &Location, case: Case) -> String {
    match at {
        Location::Component(id) => format!("{} `{}`", case.button(), id.as_str()),
        Location::Named(part) => named(part, case),
        Location::View(view) => shown(view, case),
        Location::Template => case.button().into(),
    }
}

fn named(part: &NamedPart, case: Case) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("{} `{id}`", case.page()),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("{} `{id}` в папке `{folder}`", case.page()),
        NamedPart::Folder(id) => format!("{} `{id}`", case.folder()),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey, case: Case) -> String {
    let page = case.page();
    match view.deck() {
        DeckId::Root => format!("{page} `{}`", view.page()),
        DeckId::Folder(folder) => format!("{page} `{}` в папке `{folder}`", view.page()),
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
        InvalidCode::UnknownAction(action) => format!("действия `{action}` не существует"),
        InvalidCode::EmptyTemplate => "в шаблоне нет ни одной страницы".into(),
        InvalidCode::DuplicateComponentId(id) => format!("id `{id}` есть у нескольких кнопок"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` не подходит как id страницы: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("id `{id}` есть у нескольких страниц"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("`{id}` не подходит как id папки: {}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("id `{id}` есть у нескольких папок"),
        InvalidCode::InvalidTitle { reason } => {
            format!("название шаблона не подходит: оно {}", bad_title(*reason))
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part, Case::Genitive),
                Location::View(view) => shown(view, Case::Genitive),
                Location::Template | Location::Component(_) => "страницы или папки".into(),
            };
            format!("название {whose} не подходит: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "последовательность клавиш пуста".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "последовательность клавиш слишком длинная: в ней {}, а можно не больше {max}",
            steps(*len)
        ),
        InvalidCode::InvalidChord { code } => {
            format!("клавиша {code} указана в сочетании дважды")
        }
        InvalidCode::InvalidPageReference(id) => format!("страницы `{id}` не существует"),
        InvalidCode::InvalidFolderReference(id) => format!("папки `{id}` не существует"),
        InvalidCode::FolderUnreachable(id) => {
            format!("в папку `{id}` нельзя попасть ни со страниц, ни с боковой панели")
        }
        InvalidCode::FolderWithoutExit(view) => format!(
            "со {} нельзя вернуться: добавь `app.back`, `app.home` или `app.go_to_page` на неё \
             или на боковую панель",
            shown(view, Case::Genitive)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` не подходит как имя токена")
        }
        InvalidCode::DuplicateToken(token) => format!("токен `{token}` задан дважды"),
        InvalidCode::UnknownToken(token) => format!("токена `{token}` не существует"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "для токена `{token}` {}",
            match expected {
                TokenKind::Color =>
                    r##"нужен цвет, например "#1e1e2e" или, с прозрачностью, "#1e1e2e80""##,
                TokenKind::Dimension => r#"нужен размер в целых пикселях, например "64px""#,
                TokenKind::Duration =>
                    r#"нужна длительность в целых миллисекундах, например "200ms""#,
                TokenKind::FontWeight =>
                    r#"нужна толщина шрифта от 1 до 1000 или её название, например "bold""#,
                TokenKind::Number => "нужно число, не больше двух знаков после точки, например 1.2",
                TokenKind::FontFamily => "нужен список названий шрифтов",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("токен `{token}` постоянный, шаблон не может его менять")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("токен `{token}` может менять только тема, но не шаблон")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "токен `{token}` — это цвет текста или значка, он должен быть непрозрачным, \
                 например \"#e6e8f0\""
            ),
            OpaqueReason::Surface => format!(
                "токен `{token}` — это фон, под которым ничего нет, он должен быть непрозрачным, \
                 например \"#11121a\""
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!("токен `{token}` не может ссылаться на `{target}`: такого токена нет")
            }
            AliasProblem::OfAlias => format!(
                "токен `{token}` не может ссылаться на `{target}`: это тоже ссылка, а нужен токен \
                 с собственным значением"
            ),
            AliasProblem::OtherKind => format!(
                "токен `{token}` не может ссылаться на `{target}`: там значение другого типа"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("темы `{name}` не существует; доступные темы: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("значение токена `{token}` — {value}, а можно от {min} до {max}")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "для токена `{token}` нужен список хотя бы с одним названием шрифта, и в названиях \
             могут быть только латинские буквы, цифры, пробелы и дефисы"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "кнопки `{a}` и `{b}` занимают одну и ту же ячейку на {}",
                shown(view, Case::Prepositional)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("кнопки `{a}` и `{b}` занимают одну и ту же ячейку")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => format!("сетке страницы нужно {needed} px в высоту"),
                FitArea::PageWidth => format!("сетке страницы нужно {needed} px в ширину"),
                FitArea::SidebarHeight => format!("боковой панели нужно {needed} px в высоту"),
                FitArea::SidebarWidth => format!("боковой панели нужно {needed} px в ширину"),
            };
            format!("тема не помещается на панели: {what}, а есть только {available}")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` не подходит как путь к изображению: {}",
            match reason {
                PathProblem::Parent => "в нём не может быть `..`",
                PathProblem::TooManyParts => "в нём больше 4 частей",
                PathProblem::BadPart => {
                    "каждая часть должна начинаться с латинской буквы или цифры и состоять только \
                     из латинских букв, цифр, `.`, `_` и `-`, не больше 64 символов"
                }
                PathProblem::Extension => {
                    "он должен заканчиваться на `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` или \
                     `.svg`, строчными буквами"
                }
                PathProblem::Reserved => "в нём есть имя, которое Windows отводит устройству",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "изображения кнопки",
                ImageUse::Icon => "значка",
                ImageUse::Background => "фона",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("{width}x{height}, а можно не больше {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("{}, а можно не больше {max}", bytes_of(*bytes))
                }
            };
            format!("файл `{path}` слишком большой для {what}: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth не поддерживает `{path}`: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` — не файл {}", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "изображения шаблона превышают предел в 64 файла или 16 МиБ".into()
        }
        InvalidCode::UnknownImage(index) => format!("в шаблоне нет изображения {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "кнопка не может менять токен `{token}`; в её `style` можно указать только \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow` и \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{} находится на боковой панели, а там нельзя использовать `{field}`",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{} управляет блокировкой, поэтому её нельзя отключать на заблокированной панели",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => {
            format!("у {} {}, а можно не больше {max}", whose(at), steps(*len))
        }
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "у {} указано `{field}: {ms}`, а можно от 1 до {}",
            whose(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{} удерживает список клавиш, а в `{field}` можно указать только одну клавишу или \
             одно сочетание",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "у {} может быть только что-то одно: `hold`, `loop` или `repeat`",
            whose(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "у {} есть `stop_on_key`, но она не удерживает клавиш",
            whose(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "интервал повтора у {} — {ms} мс, а можно не меньше {} мс",
            whose(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("в `loop` у {} нельзя использовать `{action}`", whose(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{} повторяет нажатие, пока её держат, поэтому у неё не может быть ни `long_press`, \
             ни `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "шаги {} заканчиваются паузой, которая ничего не делает",
            whose(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "нажатие {} длится {ms} мс, а можно не дольше {max} мс",
            whose(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("в шагах {} нельзя использовать `{action}`", whose(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "в `{gesture}` у {} нельзя использовать `{}`",
            whose(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{} реагирует только на одно короткое касание, поэтому у неё не может быть `{gesture}`",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("в `gestures` указано `{field}: {ms}`, а можно от {min} до {max}"),
        InvalidCode::BadLanguage { language } => format!(
            "у {} указан язык `{language}`; язык записывают так: `es`, `es-ES` или `zh-Hans`",
            whose(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "у {} есть {} по языкам, но нет английского варианта; добавь `en`",
            whose(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "у {} есть `languages` и ещё {} по языкам; оставь что-то одно",
            whose(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "у {} указан формат часов `{format}`; в нём могут быть только HH, mm, ss, dd, MM, \
             yyyy и `:`, `/`, `-`, `.` или пробел",
            whose(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{} передаёт `{param}` в `{source_name}`, а там такого параметра нет",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "у {} не может быть `show` вместе с `hold`, `loop` или `repeat`",
            whose(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "у {} не может быть `show`: по касанию она выполняет действие панели",
            whose(at)
        ),
        InvalidCode::NothingToDoOrShow => {
            format!("{} ничего не делает и не показывает", who(at))
        }
        InvalidCode::WidgetWithField { field } => format!("у {} есть `widget`, а с ним нельзя использовать `{field}`", whose(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{} передаёт виджету `{param}`, а это не целое число, не `true`, не `false` и не вариант из списка", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "у {} есть `long_press` или `double_tap`, но нет действия по касанию",
            whose(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{} показывает `self.toggle`, но у неё нет касания, которое его переключает",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{} задаёт `every_ms` для `self.toggle`, а он меняется только по касанию",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "у {} нет действия по касанию, но оно появляется в языке `{language}`",
            whose(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "у {} есть `states` для `{source_name}`, а этот источник показывает текст",
            whose(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "у {} есть состояние с `{condition}` для `{source_name}`, а там нужно `{}`",
            whose(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => format!(
            "у состояния {} есть действие по касанию, а у неё самой — нет",
            whose(at)
        ),
        InvalidCode::PanelActionInState => format!(
            "касание в состоянии {} выполняет действие панели, а состояние может только нажимать \
             клавиши",
            whose(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "у состояния {} есть своё действие по касанию, а оно всегда одно и то же",
            whose(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (состояние {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (язык `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth не поддерживает формат {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "текст",
        ByLanguage::Keys => "клавиши",
    }
}

/// Of an id, which is masculine.
fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "он пустой",
        IdProblem::TooLong => "в нём больше 64 символов",
        IdProblem::BadStart => "он должен начинаться со строчной латинской буквы",
        IdProblem::BadCharacter => "в нём могут быть только строчные латинские буквы, цифры и `_`",
        IdProblem::Root => "Plinth использует его для корня шаблона",
        IdProblem::NoDeck => "нужно `<папка>/<страница>`",
    }
}

/// Of a name, which is neuter.
fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "в нём есть перенос строки",
        NameProblem::Empty => "оно пустое",
        NameProblem::TooLong => "в нём больше 24 символов",
    }
}
