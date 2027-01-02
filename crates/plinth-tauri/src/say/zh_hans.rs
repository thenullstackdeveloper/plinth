//! Simplified Chinese.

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

pub struct SimplifiedChinese;

impl Catalogue for SimplifiedChinese {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "模板".into(),
            Label::BuiltIn => "内置".into(),
            Label::MyTemplates => "我的模板".into(),
            Label::NoTemplates => "（无）".into(),
            Label::LockedLine => "面板已锁定：解锁后才能切换模板".into(),
            Label::ImportItem => "导入 Stream Deck 配置文件…".into(),
            Label::ReloadTemplates => "重新加载模板".into(),
            Label::OpenTemplatesFolder => "打开模板文件夹".into(),
            Label::Settings => "设置…".into(),
            Label::Quit => "退出".into(),
            Label::PlinthSettings => "Plinth 设置".into(),
            Label::ImportProfile => "导入 Stream Deck 配置文件".into(),
            Label::ProfileFiles => "Stream Deck 配置文件".into(),
            Label::ChooseTemplateFolder => "选择模板的存放位置".into(),
            Label::SaveReport => "保存导入报告".into(),
            Label::ChooseProgram => "选择程序".into(),
            Label::ProgramFiles => "程序".into(),
            Label::ChoosePicture => "选择图片".into(),
            Label::PictureFiles => "图片".into(),
            Label::Invalid { name } => format!("{name}（无效）"),
            Label::Display { number } => format!("显示器 {number}"),
            Label::BlankHome => "主页".into(),
            Label::BlankBack => "返回".into(),
            Label::BlankLock => "锁定".into(),
            Label::BlankMouse => "鼠标".into(),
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
            ProfileError::NotAProfile => format!("`{file}` 不是 Stream Deck 配置文件"),
            ProfileError::Version(version) => {
                format!("`{file}` 是 {version} 版的 Stream Deck 配置文件，Plinth 暂时无法导入")
            }
            ProfileError::OutsideFolder => {
                format!("`{file}` 中有文件位于该配置文件的文件夹之外")
            }
            ProfileError::TooManyFiles => format!("`{file}` 中的文件过多"),
            ProfileError::TooLarge => format!("`{file}` 过大，无法导入"),
            ProfileError::FileTooLarge => {
                format!("`{file}` 中有文件过大，无法导入")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` 中有 Plinth 无法读取的文件 `{path}`：{why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` 中没有 Plinth 可以导入的内容")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => format!("Windows 没有接受按键：{}", input(error)),
            Failure::AlreadyThere { name } => format!("`{name}` 已在列表中"),
            Failure::NotAProgram { file } => format!("`{file}` 不是程序"),
            Failure::ExplorerRefused => "不能为 Windows 资源管理器设置模板".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}。修正后，请在托盘中选择“重新加载模板”；在此之前不会显示任何快捷方式。",
                launchers_file(error)
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::SimplifiedChinese), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "宽" } else { "高" };
                format!(
                    "这个显示器放不下 `{name}`：它的按钮需要 {needed} 像素{side}，但只有 {available} 像素"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("无法打开对话框：{why}"),
            Failure::NoImport => "当前没有正在导入的配置文件。".into(),
            Failure::NothingToImport { file } => {
                format!("`{file}` 中没有可导入的内容。")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl SimplifiedChinese {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("无法读取 `{file}`：{why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("无法处理 `{file}`：{why}"),
            ImportProblem::DoesNotLoad(error) => {
                format!("用 `{file}` 生成的模板无法加载：{}", template_error(error))
            }
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("无法写入模板：{why}"),
        NotWritten::Report(why) => format!("无法写入报告：{why}"),
        NotWritten::ReportOfATemplate => "此配置文件会生成模板：报告将保存在模板旁边。".into(),
        NotWritten::NoLaunchersFolder => {
            format!("没有可存放 {LAUNCHERS_FILE} 的文件夹，因此未添加模板的快捷方式。")
        }
        NotWritten::LaunchersKept(error) => {
            format!("{}，因此未添加模板的快捷方式。", launchers_file(error))
        }
        NotWritten::Launchers(why) => {
            format!("无法写入 {LAUNCHERS_FILE}（{why}），因此未添加模板的快捷方式。")
        }
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!("这是插件 {plugin} 的操作（{action}）：Plinth 不运行插件。")
        }
        NoteReason::Unsupported { action } => {
            format!("这是 Plinth 暂时无法转换的 Stream Deck 操作（{action}）。")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth 不认识这个按键（Qt 键 {qt}，虚拟键 {vk}）。")
        }
        NoteReason::ExtraHotkeys => "原本有多个组合键：只保留第一个。".into(),
        NoteReason::CmdBecameCtrl { original } => format!(
            "Cmd 已改为 Ctrl（原为 {original}）：macOS 应用的快捷键在这里可能有不同的作用。"
        ),
        NoteReason::DefaultPageIgnored => "配置文件的默认页面不会导入。".into(),
        NoteReason::EmptyPage => "此页面没有 Plinth 可以导入的内容，因此未导入。".into(),
        NoteReason::Dial => "旋钮和触控条不会导入。".into(),
        NoteReason::OrphanFolder => "模板中没有按钮能打开此文件夹，因此未导入。".into(),
        NoteReason::GoToMissing { index } => {
            format!("原本跳转到第 {index} 页，但模板中没有这一页。")
        }
        NoteReason::StepsDontFit { why } => {
            format!("这个多重操作无法转换为按钮的步骤：{}。", steps_problem(why))
        }
        NoteReason::ToggleSecondKey => {
            "第二个状态原本按另一个按键：现在两个状态都按第一个状态的按键。".into()
        }
        NoteReason::ImageRejected { why } => {
            format!("图片未导入：{}。", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "图片未导入：加上它，模板的图片会超过 64 个文件或 16 MiB。".into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "它会打开 `{target}`，而快捷方式只能打开网页链接，或 Windows 驱动器上不带参数的程序。"
        ),
    }
}

/// What is wrong with the steps, with no subject: it goes after a colon.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "其中有 Plinth 无法读取的操作".into(),
        StepsProblem::UnknownKey { qt, vk } => {
            format!("其中有快捷键使用了 Plinth 不认识的按键（Qt 键 {qt}，虚拟键 {vk}）")
        }
        StepsProblem::NotSendable(error) => format!(
            "其中有 Plinth 无法发送的快捷键（{}）",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "其中有 Plinth 无法读取的等待".into(),
        StepsProblem::OtherAction { action } => {
            format!("其中有既不是快捷键也不是等待的操作（{action}）")
        }
        StepsProblem::NoKeys => "没有发送任何按键".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("共有 {len} 步，最多只能有 {max} 步")
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "其中有 `{field}: {ms}`，必须在 1 到 {} 之间",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("执行需要 {ms} 毫秒，超过了每次按下最多可执行 {max} 毫秒的限制")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` 不在配置文件中"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` 不是 PNG、WebP、JPEG、GIF 或 SVG 文件")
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
            format!("`{name}` 不在显示的快捷方式中")
        }
        LaunchError::NotOpened { name, why } => format!("无法打开 {name}：{why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "扫描码 {} 在 Windows 中没有对应的按键，Plinth 无法发送",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("共有 {total} 个事件，SendInput 只送出了 {sent} 个")
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("无法读取 {file}：{why}"),
        StoreProblem::NotValid(why) => format!("{file} 无效：{why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} 无效：`{name}` 没有指定程序")
        }
        StoreProblem::NotWritten(why) => format!("无法写入 {file}：{why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => format!("无法读取 {LAUNCHERS_FILE}：{why}"),
        LaunchersFileError::NotValid(why) => format!("{LAUNCHERS_FILE} 无效：{why}"),
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE} 中的 `{name}` 不是有效的快捷方式名称：名称须为 1 到 32 个小写字母、\
             数字、`_` 或 `-`，并以字母或数字开头"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE} 中有两个名为 `{name}` 的快捷方式")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE} 中快捷方式 `{name}` 的目标为空")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` 已不在它的文件夹中"),
        Refusal::Locked => "面板已锁定：解锁后才能切换模板".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` 未能加载：{}", template_error(error)),
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "连续三次响应时间过长。",
        WidgetError::OutOfMemory => "连续三次占用过多内存。",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "连续三次运行失败。",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => {
            format!("`{file}` 不是 Plinth 能使用的格式：PNG、JPG、WebP、GIF 或 SVG。")
        }
        PictureProblem::Broken { file, reason } => {
            format!("无法读取 `{file}`：{}。", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "图标",
                ImageUse::ButtonImage => "按钮图片",
                ImageUse::Background => "背景",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` 的尺寸为 {measured}，{what}的上限为 {limit}。"),
                false => format!("`{file}` 的大小为 {measured}，{what}的上限为 {limit}。"),
            };
            format!("{why}动图和 SVG 不会缩小。")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!("`{file}` 太大，无法打开：上限为 {}。", weight(*max))
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` 的尺寸为 {width} × {height}：上限为 {} 百万像素。",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => format!("无法读取 `{file}`：{detail}"),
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
    super::weight(bytes, '.', ["KB", "MB"])
}

/// What is wrong with an image that is not read.
fn not_supported(reason: UnsupportedImage) -> &'static str {
    match reason {
        UnsupportedImage::Truncated => "文件不完整",
        UnsupportedImage::ZeroSize => "图片尺寸为零",
        UnsupportedImage::PngFirstChunk => "第一个数据块不是 IHDR",
        UnsupportedImage::WebpFirstChunk => "第一个数据块不是 VP8、VP8L 或 VP8X",
        UnsupportedImage::RiffSize => "RIFF 标明的大小与文件大小不符",
        UnsupportedImage::NotAKeyFrame => "其中的 VP8 帧不是关键帧",
        UnsupportedImage::NoVp8lSignature => "缺少 VP8L 签名",
        UnsupportedImage::NoFrameHeader => "缺少标明尺寸的帧头",
        UnsupportedImage::UnsupportedJpeg => "不支持这种 JPEG",
        UnsupportedImage::UnknownBlock => "含有未知的数据块",
        UnsupportedImage::NoSvgNamespace => "缺少 SVG 命名空间",
        UnsupportedImage::Undecodable => "其中的内容不是图片，或已损坏",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("文件 `{file}` 是链接，或者无法打开。"),
        ByHand::NotYaml => format!("文件 `{file}` 不是 Plinth 能读取的 YAML。"),
        ByHand::TooLarge => format!("文件 `{file}` 不能超过 64 KB。"),
        ByHand::UnknownVersion => format!("文件 `{file}` 中没有 `version: 1`。"),
        ByHand::WrongKind => format!("文件 `{file}` 中 `looks` 的写法不对。"),
        ByHand::TooMuch => {
            "此模板的 `widgets/` 中的内容超过了 Plinth 为修改它而读取的量。".to_string()
        }
        ByHand::Shortcuts => format!("文件 `{file}` 使用了 YAML 简写符号 & 和 *。"),
    };
    format!("{why}只能在文件中手动修改。")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => {
            format!("`{name}` 使用了 YAML 简写（& 和 * 符号），只能在文件中手动修改。")
        }
        EditError::Unreadable => format!("`{name}` 的写法只能在文件中手动修改。"),
        EditError::Changed => format!("`{name}` 的文件在打开后有改动，因此没有保存任何内容。"),
        EditError::WidgetChanged(file) => {
            format!("文件 `{file}` 在打开后有改动，因此没有保存任何内容。")
        }
        EditError::HalfSaved { file, why } => {
            format!("文件 `{file}` 已保存，但模板没有保存。请再次保存，以写入其余内容。（{why}）")
        }
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => {
            "写入此更改会影响文件中的其他内容。没有保存任何内容，请手动修改。".into()
        }
        EditError::OriginalGone => {
            "Plinth 已没有可恢复的先前内容，因此会缺少部分内容。没有保存任何内容，请放弃更改。"
                .into()
        }
        EditError::NoName(_) => "按钮需要一个名称。".into(),
        EditError::NoAction(_) => "请选择按钮的功能。".into(),
        EditError::NoFolderName(_) => "文件夹需要一个名称。".into(),
        EditError::NoWayIn(which) => format!("将没有任何按钮能打开文件夹 `{which}`。"),
        EditError::NoWayOut(which) => format!("将无法从文件夹 `{which}` 返回。"),
        EditError::EmptyPage { name: which, .. } => format!("页面 `{which}` 将没有按钮。"),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!(
            "模板要包含图片或小组件的颜色，必须是一个文件夹：`{folder}`。没有保存任何内容。"
        ),
        EditError::System(why) => format!("没有保存任何内容：{why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "含有换行",
        TitleProblem::Empty => "不能为空",
        TitleProblem::TooLong => "超过了 40 个字符",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` 在面板上，而面板已锁定：解锁后才能删除。")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("无法删除 `{name}`。可能有其他程序正在使用它：请关闭该程序后重试。（{why}）")
        }
        LibraryError::Bin(why) => format!("无法删除 `{name}`：{why}"),
        LibraryError::Builtin => {
            format!("`{name}` 是 Plinth 自带的模板，不能更改：请复制一份，再更改副本。")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("标题{}。", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("你的另一个模板已经叫 `{title}` 了。")
        }
        LibraryError::Read(error) => format!("无法复制 `{name}`：{}", template_error(error)),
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
        return format!("`{name}` 未能加载：{}", rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "这个显示器放不下 `{name}`：它的按钮需要 {needed} 像素宽，而侧边栏旁边只有 \
             {available} 像素"
        ),
        FitArea::PageHeight => format!(
            "这个显示器放不下 `{name}`：它的按钮需要 {needed} 像素高，而面板只有 \
             {available} 像素"
        ),
        FitArea::SidebarHeight => format!(
            "这个显示器放不下 `{name}`：它的侧边栏需要 {needed} 像素高，而面板只有 \
             {available} 像素"
        ),
        FitArea::SidebarWidth => format!(
            "`{name}` 的侧边栏太窄：它的按钮需要 {needed} 像素宽，而侧边栏只有 {available} 像素"
        ),
    }
}

/// The place `at` of a template, a JSON pointer: empty for all of it. It starts
/// a sentence, and brings the space that goes between a backtick and Chinese.
fn place(at: &str) -> String {
    if at.is_empty() {
        "模板顶层".into()
    } else {
        format!("`{at}` ")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "文件不是有效的 YAML".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!("文件不是有效的 YAML：第 {line} 行第 {column} 列有错误"),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("{}有两个 `{key}` 字段", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "{}（从第 {line} 行第 {column} 列开始）有两个 `{key}` 字段",
            place(path).trim_end()
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` 必须加引号，例如 "1.0""#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth 不支持格式版本 {version}")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("缺少 `{field}`"),
        TemplateError::Number { field } => format!("数字字段 `{field}` 无效"),
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{}（语言 `{language}`）", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("`{id}` 的第 {step} 步：{}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{}（状态 {state}）", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!("`{id}` 的样式无效：{}", template_error(error))
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => format!("无法读取 `{path}`：{detail}"),
        ReadProblem::Unreadable { reference, detail } => {
            format!("无法读取 `{reference}`：{detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` 不是模板文件名")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` 不是包含 template.yaml 文件的文件夹")
        }
        ReadProblem::NotAKey { key } => format!("`{key}` 不是任何模板的标识"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join("、")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("{}缺少 `{field}`", place(at)),
        ShapeProblem::NotAllowed { fields } => {
            format!("{}含有未知字段：{}", place(at), list(fields))
        }
        ShapeProblem::WrongType { expected } => {
            let what = place(at);
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what}的类型必须是{one}"),
                _ => format!("{what}的类型必须是以下之一：{}", types.join("、")),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{}的值不能是 {value}；可选的值有 {}",
            place(at),
            options.join("、")
        ),
        ShapeProblem::OutOfRange => {
            format!("{}的值超出了允许的范围", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("{}的值 {value} 格式不正确", place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "模板无效".into(),
        ShapeProblem::Other(_) => format!("{}的内容无效", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "空值",
        ShapeType::Boolean => "布尔值",
        ShapeType::Integer => "整数",
        ShapeType::Number => "数字",
        ShapeType::Text => "文本",
        ShapeType::List => "列表",
        ShapeType::Map => "映射",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("`{text}` 中的 `{name}` 不是按键名称")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("`{text}` 中的 `{name}` 不是修饰键（shift、ctrl、alt、win）")
        }
        KeyProblem::Twice { text, code } => {
            format!("`{text}` 中的按键 {code} 出现了两次")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "单文件模板不能使用图片；\
                                     请把模板放进文件夹，并将文件命名为 template.yaml"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` 指向了模板文件夹之外")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("无法读取 `{path}`：{detail}")
        }
        ImageProblem::NotARegularFile { path } => format!("`{path}` 不是普通文件"),
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` 过大：有 {bytes} 字节，上限为 {max} 字节")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` 超过了 {max} 字节"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` 是 Plinth 的图标：应写在 `icon` 中")
        }
        IconProblem::NoFolder { name } => {
            format!("`{name}` 缺少文件夹，应写成 `game:delapouite/backpack` 这样")
        }
        IconProblem::Malformed { name } => {
            format!("`{name}` 不是图标名称：应写成 `lucide:<名称>` 或 `game:<文件夹>/<名称>`")
        }
        IconProblem::Unknown { name } => format!("Plinth 没有图标 `{name}`"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "主题无效：`{token}` 没有值；颜色必须加引号，例如 \"#1e1e2e\"，\
             因为在 YAML 中，不加引号的 # 表示注释"
        ),
        ThemeProblem::BaseNotAName => "主题无效：`base` 必须是主题名称".into(),
        ThemeProblem::NotANameOrAMap => "主题无效：`theme` 必须是主题名称或映射".into(),
        ThemeProblem::Invalid(invalid) => format!("主题无效：{}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is. It brings the space that goes between a backtick
/// and Chinese.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}` ", id.as_str()),
        Location::Named(part) => format!("{} ", named(part)),
        Location::View(view) => format!("{} ", shown(view)),
        Location::Template => "某个按钮".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("页面 `{id}`"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("文件夹 `{folder}` 中的页面 `{id}`"),
        NamedPart::Folder(id) => format!("文件夹 `{id}`"),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("页面 `{}`", view.page()),
        DeckId::Folder(folder) => {
            format!("文件夹 `{folder}` 中的页面 `{}`", view.page())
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
        InvalidCode::UnknownAction(action) => format!("操作 `{action}` 不存在"),
        InvalidCode::EmptyTemplate => "模板中没有页面".into(),
        InvalidCode::DuplicateComponentId(id) => format!("有多个按钮的 id 是 `{id}`"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` 不能用作页面 id：{}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("有多个页面的 id 是 `{id}`"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("`{id}` 不能用作文件夹 id：{}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("有多个文件夹的 id 是 `{id}`"),
        InvalidCode::InvalidTitle { reason } => {
            format!("模板的标题无效：{}", bad_title(*reason))
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(_) | Location::View(_) => who(at),
                Location::Template | Location::Component(_) => "某个页面或文件夹".into(),
            };
            format!("{whose}的名称无效：{}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "按键序列为空".into(),
        InvalidCode::MacroTooLong { len, max } => {
            format!("按键序列过长：共有 {len} 步，最多只能有 {max} 步")
        }
        InvalidCode::InvalidChord { code } => {
            format!("按键 {code} 在一个组合键中出现了两次")
        }
        InvalidCode::InvalidPageReference(id) => format!("页面 `{id}` 不存在"),
        InvalidCode::InvalidFolderReference(id) => format!("文件夹 `{id}` 不存在"),
        InvalidCode::FolderUnreachable(id) => {
            format!("从页面和侧边栏都无法进入文件夹 `{id}`")
        }
        InvalidCode::FolderWithoutExit(view) => format!(
            "{} 无法返回：请在该页面或侧边栏中加入 `app.back`、`app.home` 或 `app.go_to_page`",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` 不是有效的 token 名称")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("token `{token}` 定义了两次")
        }
        InvalidCode::UnknownToken(token) => format!("token `{token}` 不存在"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "token `{token}` 的值必须是{}",
            match expected {
                TokenKind::Color => r##"颜色，例如 "#1e1e2e"，或带透明度的 "#1e1e2e80""##,
                TokenKind::Dimension => r#"以整数像素表示的尺寸，例如 "64px""#,
                TokenKind::Duration => r#"以整数毫秒表示的时长，例如 "200ms""#,
                TokenKind::FontWeight => r#"1 到 1000 的字重，或 "bold" 这样的名称"#,
                TokenKind::Number => "最多两位小数的数字，例如 1.2",
                TokenKind::FontFamily => "字体名称列表",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("token `{token}` 是固定的，模板不能更改")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("token `{token}` 只能由主题更改，模板不能更改")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => {
                format!("token `{token}` 是文字或图标的颜色，必须不透明，例如 \"#e6e8f0\"")
            }
            OpaqueReason::Surface => {
                format!("token `{token}` 是最底层的背景，必须不透明，例如 \"#11121a\"")
            }
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!("token `{token}` 不能作为 `{target}` 的别名：后者不存在")
            }
            AliasProblem::OfAlias => format!(
                "token `{token}` 不能作为 `{target}` 的别名：后者本身就是别名，\
                 别名必须指向有自己的值的 token"
            ),
            AliasProblem::OtherKind => {
                format!("token `{token}` 不能作为 `{target}` 的别名：两者的值类型不同")
            }
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("主题 `{name}` 不存在；可用的主题有：{known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("token `{token}` 的值是 {value}，必须在 {min} 到 {max} 之间")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "token `{token}` 需要一个至少包含一个字体名称的列表，\
             名称只能使用字母、数字、空格和连字符"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => {
                format!("{} 上的按钮 `{a}` 和 `{b}` 占用了同一个格子", shown(view))
            }
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("按钮 `{a}` 和 `{b}` 占用了同一个格子")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => format!("页面网格需要 {needed} 像素高"),
                FitArea::PageWidth => format!("页面网格需要 {needed} 像素宽"),
                FitArea::SidebarHeight => format!("侧边栏需要 {needed} 像素高"),
                FitArea::SidebarWidth => format!("侧边栏需要 {needed} 像素宽"),
            };
            format!("面板放不下这个主题：{what}，但只有 {available} 像素")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` 不是有效的图片路径：{}",
            match reason {
                PathProblem::Parent => "不能包含 `..`",
                PathProblem::TooManyParts => "超过了 4 段",
                PathProblem::BadPart => {
                    "每一段都必须以字母或数字开头，只能包含字母、数字、`.`、`_` 和 `-`，\
                     且不超过 64 个字符"
                }
                PathProblem::Extension => {
                    "必须以小写的 `.png`、`.webp`、`.jpg`、`.jpeg`、`.gif` 或 `.svg` 结尾"
                }
                PathProblem::Reserved => "使用了 Windows 为设备保留的名称",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "按钮图片",
                ImageUse::Icon => "图标",
                ImageUse::Background => "背景",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("尺寸为 {width}x{height}，上限为 {limit}")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("有 {bytes} 字节，上限为 {max} 字节")
                }
            };
            format!("`{path}` 过大，不能用作{what}：{size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => {
            format!("Plinth 不支持 `{path}`：{}", not_supported(*reason))
        }
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` 不是 {} 文件", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => "模板的图片超过了 64 个文件或 16 MiB".into(),
        InvalidCode::UnknownImage(index) => format!("模板中没有图片 {index}"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "按钮不能更改 token `{token}`；它的 `style` 只接受 \
             `color.button.background.rest`、`color.button.text.rest`、`color.button.border`、\
             `color.button.background.pressed`、`color.button.icon.rest`、\
             `color.button.halo.rest`、`color.button.shadow` 和 \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => {
            format!("{}位于侧边栏，侧边栏不允许使用 `{field}`", who(at))
        }
        InvalidCode::LockCannotBeDisabled => {
            format!("{}是锁定按钮，因此不能在面板锁定时停用", who(at))
        }
        InvalidCode::SequenceTooLong { len, max } => {
            format!("{}共有 {len} 步，最多只能有 {max} 步", who(at))
        }
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{}中有 `{field}: {ms}`，必须在 1 到 {} 之间",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{}要按住一串按键，但 `{field}` 只接受一个按键或一个组合键",
            who(at)
        ),
        InvalidCode::TwoRunningActions => {
            format!("{}只能使用 `hold`、`loop` 和 `repeat` 中的一个", who(at))
        }
        InvalidCode::StopOnKeyWithoutHold => {
            format!("{}有 `stop_on_key`，但没有按住任何按键", who(at))
        }
        InvalidCode::EveryTooShort { ms } => format!(
            "{}每 {ms} 毫秒重复一次，但间隔至少为 {} 毫秒",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{}的 `loop` 中不能有 `{action}`", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{}在按住时会重复，因此不能有 `long_press` 或 `double_tap`",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => {
            format!("{}的最后一步是等待，不起任何作用", who(at))
        }
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{}执行需要 {ms} 毫秒，超过了每次按下最多可执行 {max} 毫秒的限制",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{}的步骤中不能有 `{action}`", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => {
            format!("{}的 `{gesture}` 中不能有 `{}`", who(at), app_name(action))
        }
        InvalidCode::OnlyTap { gesture } => {
            format!("{}只支持点按，因此不能有 `{gesture}`", who(at))
        }
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures` 中有 `{field}: {ms}`，必须在 {min} 到 {max} 之间"),
        InvalidCode::BadLanguage { language } => format!(
            "{}使用了语言 `{language}`；语言应写成 `es`、`es-ES` 或 `zh-Hans` 这样",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{}按语言设置了{}，但缺少英语；请添加 `en`",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{}既有 `languages`，又按语言设置了{}；请只用其中一种写法",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{}的时钟格式是 `{format}`；只能使用 HH、mm、ss、dd、MM、yyyy，以及 \
             `:`、`/`、`-`、`.` 或空格",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{}为 `{source_name}` 设置了 `{param}`，但它不支持此参数",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{}不能同时使用 `show` 和 `hold`、`loop` 或 `repeat`",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => {
            format!("{}不能有 `show`：点按它执行的是面板操作", who(at))
        }
        InvalidCode::NothingToDoOrShow => {
            format!("{}既不执行操作，也不显示内容", who(at))
        }
        InvalidCode::WidgetWithField { field } => {
            format!("{}有 `widget`，不能同时使用 `{field}`", who(at))
        }
        InvalidCode::WidgetParamNotUnderstood { param } => format!(
            "{}为小组件设置的 `{param}` 不是整数、`true`、`false` 或选项",
            who(at)
        ),
        InvalidCode::GestureWithoutTap => {
            format!("{}有 `long_press` 或 `double_tap`，但没有点按操作", who(at))
        }
        InvalidCode::ToggleWithoutTap => {
            format!("{}显示 `self.toggle`，但没有能切换它的点按操作", who(at))
        }
        InvalidCode::RefreshNotForSource => format!(
            "{}为 `self.toggle` 设置了 `every_ms`，但它只在点按时改变",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{}没有点按操作，但它的语言 `{language}` 添加了一个",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{}为 `{source_name}` 设置了 `states`，但它显示的是文本",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{}有一个状态对 `{source_name}` 使用了 `{condition}`，应改用 `{}`",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!("{}的某个状态有点按操作，但按钮本身没有", who(at))
        }
        InvalidCode::PanelActionInState => format!(
            "{}的某个状态在点按时执行面板操作，但状态只能发送按键",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{}的某个状态有自己的点按操作，但它的点按操作始终不变",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{}（状态 {state}）", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{}（语言 `{language}`）", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth 不支持格式版本 {version}")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "文本",
        ByLanguage::Keys => "按键",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "id 不能为空",
        IdProblem::TooLong => "超过了 64 个字符",
        IdProblem::BadStart => "必须以小写字母开头",
        IdProblem::BadCharacter => "只能包含小写字母、数字和 `_`",
        IdProblem::Root => "Plinth 已将它保留给模板顶层",
        IdProblem::NoDeck => "必须写成 `<文件夹>/<页面>`",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "含有换行",
        NameProblem::Empty => "不能为空",
        NameProblem::TooLong => "超过了 24 个字符",
    }
}
