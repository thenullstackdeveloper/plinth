//! Korean.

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

pub struct Korean;

impl Catalogue for Korean {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "템플릿".into(),
            Label::BuiltIn => "기본 제공".into(),
            Label::MyTemplates => "내 템플릿".into(),
            Label::NoTemplates => "(없음)".into(),
            Label::LockedLine => "패널 잠김: 템플릿을 바꾸려면 잠금을 해제하세요".into(),
            Label::ImportItem => "Stream Deck 프로필 가져오기…".into(),
            Label::ReloadTemplates => "템플릿 다시 불러오기".into(),
            Label::OpenTemplatesFolder => "템플릿 폴더 열기".into(),
            Label::Settings => "설정…".into(),
            Label::Quit => "종료".into(),
            Label::PlinthSettings => "Plinth 설정".into(),
            Label::ImportProfile => "Stream Deck 프로필 가져오기".into(),
            Label::ProfileFiles => "Stream Deck 프로필".into(),
            Label::ChooseTemplateFolder => "템플릿을 저장할 위치 선택".into(),
            Label::SaveReport => "가져오기 보고서 저장".into(),
            Label::ChooseProgram => "프로그램 선택".into(),
            Label::ProgramFiles => "프로그램".into(),
            Label::ChoosePicture => "이미지 고르기".into(),
            Label::PictureFiles => "이미지".into(),
            Label::Invalid { name } => format!("{name} (잘못됨)"),
            Label::Display { number } => format!("모니터 {number}"),
            Label::BlankHome => "홈".into(),
            Label::BlankBack => "뒤로".into(),
            Label::BlankLock => "잠금".into(),
            Label::BlankMouse => "마우스".into(),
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
            ProfileError::NotAProfile => {
                format!("`{file}` 파일은 Stream Deck 프로필이 아니에요")
            }
            ProfileError::Version(version) => format!(
                "`{file}` 파일은 버전이 {version}인 Stream Deck 프로필이라 Plinth가 아직 가져올 수 \
                 없어요"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` 프로필에 폴더 밖을 가리키는 파일이 있어요")
            }
            ProfileError::TooManyFiles => format!("`{file}` 프로필에 파일이 너무 많아요"),
            ProfileError::TooLarge => format!("`{file}` 파일이 너무 커서 가져올 수 없어요"),
            ProfileError::FileTooLarge => {
                format!("`{file}` 프로필에 너무 커서 가져올 수 없는 파일이 있어요")
            }
            ProfileError::BadFile { path, why } => {
                format!("`{file}` 프로필의 `{path}` 파일을 Plinth가 읽을 수 없어요: {why}")
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` 프로필에는 Plinth가 가져올 수 있는 항목이 없어요")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => {
                format!("Windows가 키 입력을 받아들이지 않았어요: {}", input(error))
            }
            Failure::AlreadyThere { name } => format!("`{name}` 앱은 이미 목록에 있어요"),
            Failure::NotAProgram { file } => format!("`{file}` 파일은 프로그램이 아니에요"),
            Failure::ExplorerRefused => "Windows 파일 탐색기에는 템플릿을 지정할 수 없어요".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}. 파일을 고친 뒤 트레이에서 ‘템플릿 다시 불러오기’를 선택해야 실행 항목이 \
                 표시돼요.",
                launchers_file(error)
            ),
            Failure::Template(refusal) => template(refusal.shown(UiLanguage::Korean), &refusal.why),
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "너비는" } else { "높이는" };
                format!(
                    "`{name}` 템플릿이 이 모니터에 맞지 않아요: 버튼에 필요한 {side} {needed}픽셀인데 \
                     쓸 수 있는 {side} {available}픽셀이에요"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("대화 상자를 열지 못했어요: {why}"),
            Failure::NoImport => "가져오고 있는 프로필이 없어요.".into(),
            Failure::NothingToImport { file } => {
                format!("`{file}` 파일에는 가져올 항목이 없어요.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl Korean {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("`{file}` 파일을 읽지 못했어요: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => {
                format!("`{file}` 파일을 가져올 준비를 하지 못했어요: {why}")
            }
            ImportProblem::DoesNotLoad(error) => format!(
                "`{file}` 파일로 만든 템플릿을 불러올 수 없어요: {}",
                template_error(error)
            ),
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("템플릿을 저장하지 못했어요: {why}"),
        NotWritten::Report(why) => format!("보고서를 저장하지 못했어요: {why}"),
        NotWritten::ReportOfATemplate => {
            "이 프로필로는 템플릿이 만들어져서, 보고서도 템플릿 옆에 저장돼요.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "{LAUNCHERS_FILE} 파일을 둘 폴더가 없어서 템플릿의 실행 항목을 추가하지 못했어요."
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}. 그래서 템플릿의 실행 항목을 추가하지 못했어요.",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "{LAUNCHERS_FILE} 파일을 저장하지 못해서({why}) 템플릿의 실행 항목을 추가하지 \
             못했어요."
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!(
                "{plugin} 플러그인의 동작이에요({action}). Plinth는 플러그인을 실행하지 않아요."
            )
        }
        NoteReason::Unsupported { action } => {
            format!("Plinth가 아직 변환하지 못하는 Stream Deck 동작이에요({action}).")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth가 모르는 키예요(Qt 키 {qt}, 가상 키 {vk}).")
        }
        NoteReason::ExtraHotkeys => "키 조합이 여러 개 있어서 첫 번째만 남겼어요.".into(),
        NoteReason::CmdBecameCtrl { original } => format!(
            "Cmd를 Ctrl로 바꿨어요(원래 {original}). macOS 앱의 단축키는 여기서 다르게 작동할 수 \
             있어요."
        ),
        NoteReason::DefaultPageIgnored => "프로필의 기본 페이지는 가져오지 않아요.".into(),
        NoteReason::EmptyPage => {
            "Plinth가 가져올 수 있는 항목이 없는 페이지라서 제외했어요.".into()
        }
        NoteReason::Dial => "다이얼과 터치 스트립은 가져오지 않아요.".into(),
        NoteReason::OrphanFolder => "템플릿에 이 폴더를 여는 버튼이 없어서 제외했어요.".into(),
        NoteReason::GoToMissing { index } => {
            format!("{index}페이지로 이동하는 버튼이었지만, 템플릿에 그 페이지가 없어요.")
        }
        NoteReason::StepsDontFit { why } => format!(
            "다중 동작을 버튼의 단계로 옮길 수 없어요: {}.",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => {
            "두 번째 상태가 다른 키를 눌렀어요. 이제 두 상태 모두 첫 번째 상태의 키를 눌러요."
                .into()
        }
        NoteReason::ImageRejected { why } => {
            format!("이미지를 제외했어요: {}.", image_rejection(why))
        }
        NoteReason::ImageLimit => {
            "이미지를 제외했어요: 추가하면 템플릿의 이미지가 파일 64개 또는 16 MiB를 넘어요.".into()
        }
        NoteReason::NotAWindowsTarget { target } => format!(
            "`{target}` 항목은 열 수 없어요. 실행 항목으로는 웹 링크나 Windows 드라이브에 있는 \
             프로그램만 인수 없이 열 수 있어요."
        ),
    }
}

/// After what it is about, and before a full stop.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "Plinth가 읽을 수 없는 동작이 있어요".into(),
        StepsProblem::UnknownKey { qt, vk } => {
            format!("Plinth가 모르는 키를 쓰는 단축키가 있어요(Qt 키 {qt}, 가상 키 {vk})")
        }
        StepsProblem::NotSendable(error) => format!(
            "Plinth가 보낼 수 없는 단축키가 있어요({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "Plinth가 읽을 수 없는 대기 단계가 있어요".into(),
        StepsProblem::OtherAction { action } => {
            format!("단축키도 대기도 아닌 동작이 있어요({action})")
        }
        StepsProblem::NoKeys => "보내는 키가 없어요".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("단계가 {len}개인데 최대 {max}개까지 쓸 수 있어요")
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "`{field}: {ms}` 값은 1에서 {} 사이여야 해요",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("{ms}ms가 걸려서 한 번 누를 때의 최대 시간인 {max}ms를 넘어요")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("프로필에 `{path}` 파일이 없어요"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` 파일은 PNG, WebP, JPEG, GIF, SVG 중 어느 형식도 아니에요")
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
            format!("표시 중인 실행 항목에 `{name}` 항목이 없어요")
        }
        LaunchError::NotOpened { name, why } => format!("{name} 항목을 열지 못했어요: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "스캔 코드 {}에 해당하는 키가 Windows에 없어서 Plinth가 보낼 수 없어요",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("SendInput이 이벤트 {total}개 중 {sent}개만 보냈어요")
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("{file} 파일을 읽지 못했어요: {why}"),
        StoreProblem::NotValid(why) => format!("{file} 파일이 올바르지 않아요: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} 파일이 올바르지 않아요: `{name}` 항목에 프로그램이 없어요")
        }
        StoreProblem::NotWritten(why) => format!("{file} 파일을 저장하지 못했어요: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("{LAUNCHERS_FILE} 파일을 읽지 못했어요: {why}")
        }
        LaunchersFileError::NotValid(why) => {
            format!("{LAUNCHERS_FILE} 파일이 올바르지 않아요: {why}")
        }
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: 실행 항목 이름으로 `{name}` 값을 쓸 수 없어요. 영문 소문자, 숫자, \
             `_`, `-`만 써서 1~32자로 짓고, 영문자나 숫자로 시작해야 해요"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` 실행 항목이 두 번 나와요")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: `{name}` 실행 항목의 대상이 비어 있어요")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` 템플릿이 이제 폴더에 없어요"),
        Refusal::Locked => "패널이 잠겨 있어요: 템플릿을 바꾸려면 잠금을 해제하세요".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => did_not_load(name, &template_error(error)),
    }
}

fn did_not_load(name: &str, why: &str) -> String {
    format!("`{name}` 템플릿을 불러오지 못했어요: {why}")
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "세 번 연속으로 응답이 너무 오래 걸렸어요.",
        WidgetError::OutOfMemory => "세 번 연속으로 메모리를 너무 많이 썼어요.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "세 번 연속으로 실패했어요.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!("`{file}` 파일은 Plinth가 쓸 수 있는 형식이 아니에요. PNG, JPG, WebP, GIF, SVG만 쓸 수 있어요."),
        PictureProblem::Broken { file, reason } => {
            format!("`{file}` 파일을 읽을 수 없어요: {}.", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "아이콘",
                ImageUse::ButtonImage => "버튼 이미지",
                ImageUse::Background => "배경",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` 파일의 크기는 {measured}이고, {what}의 최대 크기는 {limit}예요."),
                false => format!("`{file}` 파일의 용량은 {measured}이고, {what}의 최대 용량은 {limit}예요."),
            };
            format!("{why} 움직이는 이미지와 SVG는 줄이지 않아요.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!("`{file}` 파일은 너무 커서 열 수 없어요. 최대 {}예요.", weight(*max))
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!("`{file}` 파일의 크기는 {width} × {height}예요. 최대 {}메가픽셀이에요.", max / 1_000_000),
        PictureProblem::Unreadable { file, detail } => format!("`{file}` 파일을 읽지 못했어요: {detail}"),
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
        UnsupportedImage::Truncated => "파일이 중간에 잘려 있어요",
        UnsupportedImage::ZeroSize => "이미지 크기가 0이에요",
        UnsupportedImage::PngFirstChunk => "첫 번째 블록이 IHDR이 아니에요",
        UnsupportedImage::WebpFirstChunk => "첫 번째 블록이 VP8, VP8L, VP8X 중 어느 것도 아니에요",
        UnsupportedImage::RiffSize => "RIFF에 적힌 크기가 파일 크기와 달라요",
        UnsupportedImage::NotAKeyFrame => "VP8 프레임이 키 프레임이 아니에요",
        UnsupportedImage::NoVp8lSignature => "VP8L 서명이 없어요",
        UnsupportedImage::NoFrameHeader => "크기가 적힌 프레임 헤더가 없어요",
        UnsupportedImage::UnsupportedJpeg => "지원하지 않는 종류의 JPEG예요",
        UnsupportedImage::UnknownBlock => "알 수 없는 블록이 있어요",
        UnsupportedImage::NoSvgNamespace => "SVG 네임스페이스가 없어요",
        UnsupportedImage::Undecodable => "내용이 이미지가 아니거나 손상되었어요",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("`{file}`: 파일이 링크이거나 열 수 없어요."),
        ByHand::NotYaml => format!("`{file}`: Plinth가 읽을 수 있는 YAML이 아니에요."),
        ByHand::TooLarge => format!("`{file}`: 파일은 64 KB를 넘을 수 없어요."),
        ByHand::UnknownVersion => format!("`{file}`: 파일에 `version: 1`이 없어요."),
        ByHand::WrongKind => format!("`{file}`: `looks`를 쓰는 방식이 잘못됐어요."),
        ByHand::TooMuch => {
            "이 템플릿의 `widgets/`에는 Plinth가 고치려고 읽는 양보다 많은 내용이 있어요."
                .to_string()
        }
        ByHand::Shortcuts => format!("`{file}`: YAML 축약 기호(&와 *)를 쓰고 있어요."),
    };
    format!("{why} 파일에서 직접 고칠 수밖에 없어요.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}`: YAML 축약 기호(&와 *)를 쓰고 있어서 파일에서 직접 고칠 수밖에 없어요."),
        EditError::Unreadable => format!("`{name}`: 쓰인 방식 때문에 파일에서 직접 고칠 수밖에 없어요."),
        EditError::Changed => format!("`{name}`: 연 뒤에 파일이 바뀌어서 아무것도 저장하지 않았어요."),
        EditError::WidgetChanged(file) => format!("`{file}`: 연 뒤에 파일이 바뀌어서 아무것도 저장하지 않았어요."),
        EditError::HalfSaved { file, why } => format!("`{file}`: 이 파일은 저장했지만 템플릿은 저장하지 못했어요. 나머지를 쓰려면 다시 저장하세요. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "이 변경을 쓰면 파일의 다른 부분도 바뀌어요. 아무것도 저장하지 않았으니 파일에서 직접 고치세요.".into(),
        EditError::OriginalGone => "Plinth에 되돌릴 이전 내용이 남아 있지 않아 일부가 빠지게 돼요. 아무것도 저장하지 않았으니 변경 사항을 버리세요.".into(),
        EditError::NoName(_) => "버튼 이름이 필요해요.".into(),
        EditError::NoAction(_) => "버튼이 할 일을 고르세요.".into(),
        EditError::NoFolderName(_) => "폴더 이름이 필요해요.".into(),
        EditError::NoWayIn(which) => format!("`{which}` 폴더를 열 방법이 없어져요."),
        EditError::NoWayOut(which) => format!("`{which}` 폴더에서 돌아올 방법이 없어져요."),
        EditError::EmptyPage { name: which, .. } => format!("`{which}` 페이지에 버튼이 하나도 없게 돼요."),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("이미지나 위젯의 색을 넣으려면 템플릿이 `{folder}` 폴더여야 해요. 아무것도 저장하지 않았어요."),
        EditError::System(why) => format!("아무것도 저장하지 않았어요: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "줄바꿈이 있어요",
        TitleProblem::Empty => "비어 있어요",
        TitleProblem::TooLong => "40자를 넘어요",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!(
                "`{name}` 템플릿이 잠긴 패널에 표시 중이에요. 삭제하려면 패널 잠금을 해제하세요."
            )
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("`{name}` 템플릿을 삭제하지 못했어요. 다른 프로그램이 사용 중일 수 있어요. 그 프로그램을 닫고 다시 시도하세요. ({why})")
        }
        LibraryError::Bin(why) => format!("`{name}` 템플릿을 삭제하지 못했어요: {why}"),
        LibraryError::Builtin => {
            format!("`{name}`: Plinth에 들어 있는 템플릿이라 바꿀 수 없어요. 복제해서 복사본을 바꾸세요.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => {
            format!("이 제목은 쓸 수 없어요: {}.", bad_title(*problem))
        }
        LibraryError::TitleTaken(title) => {
            format!("`{title}` 제목을 쓰는 다른 템플릿이 이미 있어요.")
        }
        LibraryError::Read(error) => format!(
            "`{name}` 템플릿을 복사하지 못했어요: {}",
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
        return did_not_load(name, &rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` 템플릿이 이 모니터에 맞지 않아요: 버튼에 필요한 너비는 {needed}픽셀인데 \
             사이드바 옆 공간은 {available}픽셀이에요"
        ),
        FitArea::PageHeight => format!(
            "`{name}` 템플릿이 이 모니터에 맞지 않아요: 버튼에 필요한 높이는 {needed}픽셀인데 \
             패널 높이는 {available}픽셀이에요"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` 템플릿이 이 모니터에 맞지 않아요: 사이드바에 필요한 높이는 {needed}픽셀인데 \
             패널 높이는 {available}픽셀이에요"
        ),
        FitArea::SidebarWidth => format!(
            "`{name}` 템플릿의 사이드바가 너무 좁아요: 버튼에 필요한 너비는 {needed}픽셀인데 \
             사이드바 너비는 {available}픽셀이에요"
        ),
    }
}

/// The place `at` of a template, a JSON pointer: empty for all of it.
fn place(at: &str) -> String {
    if at.is_empty() {
        "템플릿 최상위".into()
    } else {
        format!("`{at}`")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "올바른 YAML 파일이 아니에요".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!("올바른 YAML 파일이 아니에요: {line}행 {column}열에 오류가 있어요"),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("{}에 `{key}` 필드가 두 번 나와요", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "{}에 `{key}` 필드가 두 번 나와요({line}행 {column}열에서 시작하는 부분)",
            place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` 값은 "1.0"처럼 따옴표로 묶어야 해요"#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            unsupported_format(version)
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("`{field}` 필드가 없어요"),
        TemplateError::Number { field } => {
            format!("숫자 필드 `{field}` 값이 올바르지 않아요")
        }
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{}(언어 `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("`{id}` 버튼의 {step}단계: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{}(상태 {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!(
                "`{id}` 버튼의 스타일이 올바르지 않아요: {}",
                template_error(error)
            )
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn unsupported_format(version: &impl std::fmt::Display) -> String {
    format!("Plinth가 지원하지 않는 형식 버전이에요: {version}")
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => {
            format!("`{path}` 파일을 읽지 못했어요: {detail}")
        }
        ReadProblem::Unreadable { reference, detail } => {
            format!("`{reference}` 템플릿을 읽지 못했어요: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("템플릿 파일 이름으로 `{name}` 값을 쓸 수 없어요")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` 경로는 template.yaml 파일이 있는 폴더가 아니에요")
        }
        ReadProblem::NotAKey { key } => format!("`{key}`에 해당하는 템플릿이 없어요"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join(", ")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("{}에 `{field}` 필드가 없어요", place(at)),
        ShapeProblem::NotAllowed { fields } => {
            format!("{}에 알 수 없는 필드가 있어요: {}", place(at), list(fields))
        }
        ShapeProblem::WrongType { expected } => {
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{}에는 {one} 형식의 값을 써야 해요", place(at)),
                _ => format!(
                    "{}에는 다음 중 한 형식의 값을 써야 해요: {}",
                    place(at),
                    types.join(", ")
                ),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{}에는 {value} 값을 쓸 수 없어요. 쓸 수 있는 값: {}",
            place(at),
            options.join(", ")
        ),
        ShapeProblem::OutOfRange => {
            format!("{}의 값이 허용 범위를 벗어났어요", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!(
                "{}에 쓴 {value} 값이 정해진 표기법에 맞지 않아요",
                place(at)
            )
        }
        ShapeProblem::Other(_) if at.is_empty() => "템플릿이 올바르지 않아요".into(),
        ShapeProblem::Other(_) => format!("{}의 내용이 올바르지 않아요", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "null",
        ShapeType::Boolean => "불리언",
        ShapeType::Integer => "정수",
        ShapeType::Number => "숫자",
        ShapeType::Text => "텍스트",
        ShapeType::List => "목록",
        ShapeType::Map => "맵",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("`{text}`에 있는 `{name}` 키를 찾을 수 없어요")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("`{text}`에 있는 `{name}` 키는 보조 키(shift, ctrl, alt, win)가 아니에요")
        }
        KeyProblem::Twice { text, code } => {
            format!("`{text}`에 같은 키(코드 {code})가 두 번 나와요")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "파일 하나로 된 템플릿에는 이미지를 쓸 수 없어요. \
                                     폴더를 만들고 그 안에 template.yaml 파일로 저장하세요"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` 경로가 템플릿 폴더를 벗어나요")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("`{path}` 파일을 읽지 못했어요: {detail}")
        }
        ImageProblem::NotARegularFile { path } => {
            format!("`{path}` 경로에 있는 것은 일반 파일이 아니에요")
        }
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` 파일이 너무 커요: {bytes}바이트(최대 {max}바이트)")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` 파일이 {max}바이트를 넘어요"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` 아이콘은 Plinth에 포함된 아이콘이라 `icon` 필드에 써야 해요")
        }
        IconProblem::NoFolder { name } => format!(
            "`{name}` 아이콘 이름에 폴더가 빠졌어요. `game:delapouite/backpack`처럼 써야 해요"
        ),
        IconProblem::Malformed { name } => format!(
            "아이콘 이름 `{name}` 형식이 올바르지 않아요. `lucide:<이름>` 또는 \
             `game:<폴더>/<이름>` 형식으로 써야 해요"
        ),
        IconProblem::Unknown { name } => format!("Plinth에 `{name}` 아이콘이 없어요"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "테마가 올바르지 않아요: `{token}` 토큰에 값이 없어요. YAML에서는 따옴표 없는 # \
             뒤가 주석이 되므로 색은 \"#1e1e2e\"처럼 따옴표로 묶어야 해요"
        ),
        ThemeProblem::BaseNotAName => {
            "테마가 올바르지 않아요: `base` 값은 테마 이름이어야 해요".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "테마가 올바르지 않아요: `theme` 값은 테마 이름이나 맵이어야 해요".into()
        }
        ThemeProblem::Invalid(invalid) => {
            format!("테마가 올바르지 않아요: {}", rule(invalid))
        }
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is. Some of them end in a vowel and some do not, so
/// what goes after has to be a particle with a single form.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}` 버튼", id.as_str()),
        Location::Named(part) => named(part),
        Location::View(view) => shown(view),
        Location::Template => "한 버튼".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("`{id}` 페이지"),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("`{folder}` 폴더의 `{id}` 페이지"),
        NamedPart::Folder(id) => format!("`{id}` 폴더"),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("`{}` 페이지", view.page()),
        DeckId::Folder(folder) => format!("`{folder}` 폴더의 `{}` 페이지", view.page()),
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
        InvalidCode::UnknownAction(action) => format!("`{action}` 동작이 없어요"),
        InvalidCode::EmptyTemplate => "템플릿에 페이지가 없어요".into(),
        InvalidCode::DuplicateComponentId(id) => format!("id가 `{id}`인 버튼이 둘 이상 있어요"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("페이지 id로 `{id}` 값을 쓸 수 없어요: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("id가 `{id}`인 페이지가 둘 이상 있어요"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!("폴더 id로 `{id}` 값을 쓸 수 없어요: {}", bad_id(*reason))
        }
        InvalidCode::DuplicateFolderId(id) => format!("id가 `{id}`인 폴더가 둘 이상 있어요"),
        InvalidCode::InvalidTitle { reason } => {
            format!("템플릿의 제목이 올바르지 않아요: {}", bad_title(*reason))
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "페이지 또는 폴더".into(),
            };
            format!("{whose}의 이름이 올바르지 않아요: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "키 시퀀스가 비어 있어요".into(),
        InvalidCode::MacroTooLong { len, max } => {
            format!("키 시퀀스가 너무 길어요: 단계가 {len}개인데 최대 {max}개까지 쓸 수 있어요")
        }
        InvalidCode::InvalidChord { code } => {
            format!("한 키 조합에 같은 키(코드 {code})가 두 번 나와요")
        }
        InvalidCode::InvalidPageReference(id) => format!("`{id}` 페이지가 없어요"),
        InvalidCode::InvalidFolderReference(id) => format!("`{id}` 폴더가 없어요"),
        InvalidCode::FolderUnreachable(id) => {
            format!("페이지에도 사이드바에도 `{id}` 폴더로 가는 버튼이 없어요")
        }
        InvalidCode::FolderWithoutExit(view) => format!(
            "{}에서 돌아갈 방법이 없어요. 이 페이지나 사이드바에 `app.back`, `app.home`, \
             `app.go_to_page` 중 하나를 넣으세요",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("토큰 이름으로 `{path}` 값을 쓸 수 없어요")
        }
        InvalidCode::DuplicateToken(token) => format!("`{token}` 토큰이 두 번 정의돼 있어요"),
        InvalidCode::UnknownToken(token) => format!("`{token}` 토큰이 없어요"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "`{token}` 토큰의 값은 {} 해요",
            match expected {
                TokenKind::Color =>
                    r##""#1e1e2e" 같은 색이거나 "#1e1e2e80"처럼 투명도를 넣은 색이어야"##,
                TokenKind::Dimension => r#""64px"처럼 픽셀 단위의 정수여야"#,
                TokenKind::Duration => r#""200ms"처럼 밀리초 단위의 정수여야"#,
                TokenKind::FontWeight =>
                    r#"1에서 1000 사이의 글꼴 두께거나 "bold" 같은 이름이어야"#,
                TokenKind::Number => "1.2처럼 소수점 아래 두 자리까지의 숫자여야",
                TokenKind::FontFamily => "글꼴 이름 목록이어야",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("`{token}` 토큰은 고정돼 있어서 템플릿에서 바꿀 수 없어요")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!("`{token}` 토큰은 템플릿에서 바꿀 수 없고 테마에서만 바꿀 수 있어요")
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => {
                format!("`{token}` 토큰은 텍스트나 아이콘의 색이라 \"#e6e8f0\"처럼 불투명해야 해요")
            }
            OpaqueReason::Surface => format!(
                "`{token}` 토큰은 뒤에 아무것도 없는 배경이라 \"#11121a\"처럼 불투명해야 해요"
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => {
            let why = match reason {
                AliasProblem::Unknown => "별칭이 가리키는 토큰이 없어요",
                AliasProblem::OfAlias => {
                    "그 토큰도 별칭이에요. 별칭은 값이 있는 토큰을 가리켜야 해요"
                }
                AliasProblem::OtherKind => "값의 종류가 달라요",
            };
            format!("`{token}` 토큰을 `{target}` 토큰의 별칭으로 쓸 수 없어요: {why}")
        }
        InvalidCode::UnknownTheme { name, known } => {
            format!("`{name}` 테마가 없어요. 쓸 수 있는 테마: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!("`{token}` 토큰의 값 {value}: {min}에서 {max} 사이여야 해요")
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "`{token}` 토큰에는 글꼴 이름이 하나 이상 있는 목록이 필요하고, 이름에는 글자, 숫자, \
             공백, 하이픈만 쓸 수 있어요"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => {
                format!(
                    "{}에서 `{a}` 버튼과 `{b}` 버튼이 같은 칸을 써요",
                    shown(view)
                )
            }
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("`{a}` 버튼과 `{b}` 버튼이 같은 칸을 써요")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => "페이지 그리드에 필요한 높이는",
                FitArea::PageWidth => "페이지 그리드에 필요한 너비는",
                FitArea::SidebarHeight => "사이드바에 필요한 높이는",
                FitArea::SidebarWidth => "사이드바에 필요한 너비는",
            };
            format!(
                "테마가 패널에 맞지 않아요: {what} {needed}px인데 쓸 수 있는 공간은 \
                 {available}px뿐이에요"
            )
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "이미지 경로로 `{path}` 값을 쓸 수 없어요: {}",
            match reason {
                PathProblem::Parent => "`..` 표기는 쓸 수 없어요",
                PathProblem::TooManyParts => "경로가 4단계를 넘어요",
                PathProblem::BadPart => {
                    "경로의 각 부분은 영문자나 숫자로 시작하고 영문자, 숫자, `.`, `_`, `-`만 써서 \
                     64자 이하여야 해요"
                }
                PathProblem::Extension => {
                    "소문자 `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif`, `.svg` 중 하나로 끝나야 해요"
                }
                PathProblem::Reserved => "Windows가 장치용으로 예약한 이름이 들어 있어요",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "버튼 이미지로",
                ImageUse::Icon => "아이콘으로",
                ImageUse::Background => "배경으로",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("{width}x{height}(최대 {limit})")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("{bytes}바이트(최대 {max}바이트)")
                }
            };
            format!("`{path}` 파일은 {what} 쓰기에 너무 커요: {size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth가 `{path}` 파일을 지원하지 않아요: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` 파일은 {} 형식이 아니에요", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "템플릿의 이미지가 파일 64개 또는 16 MiB를 넘어요".into()
        }
        InvalidCode::UnknownImage(index) => format!("템플릿에 {index}번 이미지가 없어요"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "버튼에서는 `{token}` 토큰을 바꿀 수 없어요. `style`에 쓸 수 있는 토큰: \
             `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, \
             `color.button.background.pressed`, `color.button.icon.rest`, \
             `color.button.halo.rest`, `color.button.shadow`, \
             `color.button.chip.background.rest`"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "사이드바에서는 `{field}` 필드를 쓸 수 없는데 {}에 있어요",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{}에는 잠금 기능이 있어서, 패널이 잠겼을 때 비활성화되게 할 수 없어요",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => format!(
            "{}에 단계가 {len}개 있는데 최대 {max}개까지 쓸 수 있어요",
            who(at)
        ),
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{}의 `{field}: {ms}` 값은 1에서 {} 사이여야 해요",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{}의 `{field}`에는 키 목록을 쓸 수 없고, 키 하나나 키 조합 하나만 쓸 수 있어요",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{}에는 `hold`, `loop`, `repeat` 중 하나만 쓸 수 있어요",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{}에 `stop_on_key` 필드가 있지만 누르고 있을 키가 없어요",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{}의 반복 간격이 {ms}ms인데 최소 {}ms여야 해요",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{}의 `loop`에는 `{action}` 동작을 쓸 수 없어요", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{}에는 누르고 있는 동안 반복하는 동작이 있어서 `long_press`, `double_tap` 필드를 쓸 \
             수 없어요",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => {
            format!("{}의 마지막 단계가 아무 효과 없는 대기예요", who(at))
        }
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{}의 단계에 {ms}ms가 걸려서 한 번 누를 때의 최대 시간인 {max}ms를 넘어요",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{}의 단계에는 `{action}` 동작을 쓸 수 없어요", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{}의 `{gesture}`에는 `{}` 동작을 쓸 수 없어요",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{}에는 탭 동작만 쓸 수 있어서 `{gesture}` 필드를 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!("`gestures`의 `{field}: {ms}` 값은 {min}에서 {max} 사이여야 해요"),
        InvalidCode::BadLanguage { language } => format!(
            "{}에 쓴 언어 `{language}` 형식이 올바르지 않아요. `es`, `es-ES`, `zh-Hans`처럼 써야 \
             해요",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{}의 언어별 {}에 영어가 없어요. `en` 항목을 추가하세요",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{}에 `languages` 필드와 언어별 {}가 함께 있어요. 둘 중 한 방식만 쓰세요",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{}의 시계 형식 `{format}` 값이 올바르지 않아요. HH, mm, ss, dd, MM, yyyy와 `:`, \
             `/`, `-`, `.`, 공백만 쓸 수 있어요",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{}의 `{source_name}`에는 `{param}` 필드를 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{}에는 `show` 필드를 `hold`, `loop`, `repeat` 필드와 함께 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{}의 탭은 패널 동작이라서 `show` 필드를 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => {
            format!("{}에 실행할 동작도 표시할 내용도 없어요", who(at))
        }
        InvalidCode::WidgetWithField { field } => format!("{}에는 `widget` 필드가 있어서 `{field}` 필드를 쓸 수 없어요", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{}의 위젯에 지정한 `{param}` 값이 정수, `true`, `false`, 선택 항목 중 어느 것도 아니에요", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{}에 `long_press` 또는 `double_tap` 필드가 있지만 탭 동작이 없어요",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{}에 `self.toggle` 상태를 표시하지만 그 상태를 바꿀 탭 동작이 없어요",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{}의 `self.toggle` 상태는 탭할 때 바뀌므로 `every_ms` 필드를 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{}에 탭 동작이 없는데 언어 `{language}`에는 탭 동작이 있어요",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{}의 `{source_name}`에는 텍스트가 표시되므로 `states` 필드를 쓸 수 없어요",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{}의 상태에서 `{source_name}`에는 `{condition}` 조건 대신 `{}` 조건을 써야 해요",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!(
                "{}에 탭 동작이 없는데 한 상태에는 탭 동작이 있어요",
                who(at)
            )
        }
        InvalidCode::PanelActionInState => format!(
            "{}의 한 상태에서 탭이 패널 동작이에요. 상태에서는 키만 보낼 수 있어요",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{}의 한 상태에 따로 정한 탭 동작이 있는데, 이 버튼의 탭 동작은 항상 같아요",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{}(상태 {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{}(언어 `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => unsupported_format(version),
    }
}

/// Both end in a vowel: the particle after them is the same.
fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "텍스트",
        ByLanguage::Keys => "키",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "비어 있어요",
        IdProblem::TooLong => "64자를 넘어요",
        IdProblem::BadStart => "영문 소문자로 시작해야 해요",
        IdProblem::BadCharacter => "영문 소문자, 숫자, `_`만 쓸 수 있어요",
        IdProblem::Root => "Plinth가 템플릿의 최상위를 가리키는 데 쓰는 이름이에요",
        IdProblem::NoDeck => "`<폴더>/<페이지>` 형식이어야 해요",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "줄바꿈이 있어요",
        NameProblem::Empty => "비어 있어요",
        NameProblem::TooLong => "24자를 넘어요",
    }
}
