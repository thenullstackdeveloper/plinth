//! Japanese.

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

pub struct Japanese;

impl Catalogue for Japanese {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "テンプレート".into(),
            Label::BuiltIn => "標準".into(),
            Label::MyTemplates => "マイテンプレート".into(),
            Label::NoTemplates => "(なし)".into(),
            Label::LockedLine => "パネルはロック中: テンプレートの変更にはロック解除が必要".into(),
            Label::ImportItem => "Stream Deck プロファイルをインポート…".into(),
            Label::ReloadTemplates => "テンプレートを再読込".into(),
            Label::OpenTemplatesFolder => "テンプレートフォルダーを開く".into(),
            Label::Settings => "設定…".into(),
            Label::Quit => "終了".into(),
            Label::PlinthSettings => "Plinth の設定".into(),
            Label::ImportProfile => "Stream Deck プロファイルをインポート".into(),
            Label::ProfileFiles => "Stream Deck プロファイル".into(),
            Label::ChooseTemplateFolder => "テンプレートの保存先を選択".into(),
            Label::SaveReport => "インポートのレポートを保存".into(),
            Label::ChooseProgram => "プログラムを選択".into(),
            Label::ProgramFiles => "プログラム".into(),
            Label::ChoosePicture => "画像を選択".into(),
            Label::PictureFiles => "画像".into(),
            Label::Invalid { name } => format!("{name} (エラー)"),
            Label::Display { number } => format!("ディスプレイ {number}"),
            Label::BlankHome => "ホーム".into(),
            Label::BlankBack => "戻る".into(),
            Label::BlankLock => "ロック".into(),
            Label::BlankMouse => "マウス".into(),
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
                format!("`{file}` は Stream Deck プロファイルではありません")
            }
            ProfileError::Version(version) => format!(
                "`{file}` はバージョン {version} の Stream Deck プロファイルで\
                 す。Plinth ではまだインポートできません"
            ),
            ProfileError::OutsideFolder => {
                format!("`{file}` に、フォルダーの外を指すファイルが含まれています")
            }
            ProfileError::TooManyFiles => format!("`{file}` に含まれるファイルが多すぎます"),
            ProfileError::TooLarge => format!("`{file}` は大きすぎるため、インポートできません"),
            ProfileError::FileTooLarge => {
                format!("`{file}` に、大きすぎてインポートできないファイルが含まれています")
            }
            ProfileError::BadFile { path, why } => {
                format!(
                    "`{file}` に、Plinth が読み取れないファイル `{path}` \
                     が含まれています: {why}"
                )
            }
            ProfileError::NothingToImport { .. } => {
                format!("`{file}` には、Plinth がインポートできるものがありません")
            }
        }
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => launch(error),
            Failure::Press(error) => {
                format!("Windows がキーを受け付けませんでした: {}", input(error))
            }
            Failure::AlreadyThere { name } => format!("`{name}` はすでに一覧にあります"),
            Failure::NotAProgram { file } => format!("`{file}` はプログラムではありません"),
            Failure::ExplorerRefused => "エクスプローラーにはテンプレートを設定できません".into(),
            Failure::Store(error) => store(error),
            Failure::LaunchersIgnored(error) => format!(
                "{}。ファイルを修正し、通知領域で「テンプレートを再読込」\
                 を選ぶまで、ランチャーは表示されません。",
                launchers_file(error)
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::Japanese), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "幅" } else { "高さ" };
                format!(
                    "`{name}` はこのディスプレイに収まりません。ボタンに\
                     は{side} {needed} ピクセルが必要ですが、{available} ピクセルしかありません"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("ダイアログを開けませんでした: {why}"),
            Failure::NoImport => "インポート中のプロファイルはありません。".into(),
            Failure::NothingToImport { file } => {
                format!("`{file}` にはインポートできるものがありません。")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl Japanese {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("`{file}` を読み取れませんでした: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => {
                format!("`{file}` のインポートを準備できませんでした: {why}")
            }
            ImportProblem::DoesNotLoad(error) => format!(
                "`{file}` から作ったテンプレートを読み込めません: {}",
                template_error(error)
            ),
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("テンプレートを書き込めませんでした: {why}"),
        NotWritten::Report(why) => format!("レポートを書き込めませんでした: {why}"),
        NotWritten::ReportOfATemplate => {
            "このプロファイルからはテンプレートが作成されます。レポートは\
             テンプレートと同じ場所に保存されます。"
                .into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "{LAUNCHERS_FILE} を置くフォルダーがないため、テンプレートの\
             ランチャーは追加されませんでした。"
        ),
        NotWritten::LaunchersKept(error) => format!(
            "{}。そのため、テンプレートのランチャーは追加されませんでした。",
            launchers_file(error)
        ),
        NotWritten::Launchers(why) => format!(
            "{LAUNCHERS_FILE} を書き込めなかったため ({why})、テンプレートの\
             ランチャーは追加されませんでした。"
        ),
    }
}

fn note(reason: &NoteReason) -> String {
    match reason {
        NoteReason::Plugin { plugin, action } => {
            format!(
                "プラグイン {plugin} のアクション ({action}) です。\
                 Plinth はプラグインを実行しません。"
            )
        }
        NoteReason::Unsupported { action } => {
            format!("Plinth がまだ変換できない Stream Deck のアクション ({action}) です。")
        }
        NoteReason::UnknownKey { qt, vk } => {
            format!("Plinth が認識できないキーです (Qt キー {qt}、仮想キー {vk})。")
        }
        NoteReason::ExtraHotkeys => {
            "キーの組み合わせが複数ありました。最初のものだけを残します。".into()
        }
        NoteReason::CmdBecameCtrl { original } => format!(
            "Cmd を Ctrl に置き換えました (元は {original})。\
             macOS アプリのショートカットは、ここでは別の動作になることがあります。"
        ),
        NoteReason::DefaultPageIgnored => {
            "プロファイルの既定のページはインポートされません。".into()
        }
        NoteReason::EmptyPage => {
            "Plinth がインポートできるものがないページのため、除外されます。".into()
        }
        NoteReason::Dial => "ダイヤルとタッチストリップはインポートされません。".into(),
        NoteReason::OrphanFolder => {
            "このフォルダーを開くボタンがテンプレートにないため、除外されます。".into()
        }
        NoteReason::GoToMissing { index } => {
            format!("移動先のページ {index} がテンプレートにありません。")
        }
        NoteReason::StepsDontFit { why } => format!(
            "マルチアクションをボタンのステップにできません: {}。",
            steps_problem(why)
        ),
        NoteReason::ToggleSecondKey => "2 つ目の状態では別のキーを押していました。どちらの状態で\
                                        も最初のキーを押します。"
            .into(),
        NoteReason::ImageRejected { why } => {
            format!("画像は除外されます: {}。", image_rejection(why))
        }
        NoteReason::ImageLimit => "画像は除外されます。追加すると、テンプレートの画像が \
                                   64 ファイルまたは 16 MiB を超えます。"
            .into(),
        NoteReason::NotAWindowsTarget { target } => format!(
            "`{target}` を開きます。ランチャーで開けるのは、Web \
             リンクか、Windows ドライブにあるプログラム (引数なし) だけです。"
        ),
    }
}

/// After what it is about, with no full stop of its own.
fn steps_problem(why: &StepsProblem) -> String {
    match why {
        StepsProblem::UnreadableAction => "Plinth が読み取れないアクションがあります".into(),
        StepsProblem::UnknownKey { qt, vk } => format!(
            "Plinth が認識できないキーのショートカットがあります \
             (Qt キー {qt}、仮想キー {vk})"
        ),
        StepsProblem::NotSendable(error) => format!(
            "Plinth が送信できないショートカットがあります ({})",
            template_error(error)
        ),
        StepsProblem::UnreadableWait => "Plinth が読み取れない待機があります".into(),
        StepsProblem::OtherAction { action } => {
            format!("ショートカットでも待機でもないアクションがあります ({action})")
        }
        StepsProblem::NoKeys => "送信するキーがありません".into(),
        StepsProblem::Rule(code) => {
            #[allow(clippy::wildcard_enum_match_arm)] // The rest are not of `steps`.
            match code {
                InvalidCode::SequenceTooLong { len, max } => {
                    format!("ステップ数が {len} で、上限の {max} を超えています")
                }
                InvalidCode::StepOutOfRange { field, ms } => format!(
                    "`{field}: {ms}` があります。1 から {} までの値にしてください",
                    plinth_domain::key::limits::MAX_STEP_MS.as_millis()
                ),
                InvalidCode::SequenceTooSlow { ms, max } => {
                    format!("{ms} ミリ秒かかり、1 回のタップの上限 {max} ミリ秒を超えています")
                }
                other => of_the_template(other),
            }
        }
    }
}

fn image_rejection(why: &ImageRejection) -> String {
    match why {
        ImageRejection::NotInTheProfile { path } => format!("`{path}` がプロファイルにありません"),
        ImageRejection::UnknownFormat { path } => {
            format!("`{path}` は PNG、WebP、JPEG、GIF、SVG のどのファイルでもありません")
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
            format!("表示中のランチャーに `{name}` はありません")
        }
        LaunchError::NotOpened { name, why } => format!("{name} を開けませんでした: {why}"),
    }
}

fn input(error: &InputError) -> String {
    match error {
        InputError::NoKey { code } => {
            format!(
                "スキャンコード {} に対応する Windows のキーがないため、\
                 Plinth は送信できません",
                code.get()
            )
        }
        InputError::Refused { sent, total } => {
            format!("SendInput が送信できたイベントは {total} 件中 {sent} 件です")
        }
        InputError::System(why) => why.clone(),
    }
}

fn store(StoreError { file, problem }: &StoreError) -> String {
    match problem {
        StoreProblem::Unreadable(why) => format!("{file} を読み取れませんでした: {why}"),
        StoreProblem::NotValid(why) => format!("{file} の内容が正しくありません: {why}"),
        StoreProblem::NoProgram { name } => {
            format!("{file} の内容が正しくありません: `{name}` にプログラムがありません")
        }
        StoreProblem::NotWritten(why) => format!("{file} を書き込めませんでした: {why}"),
    }
}

fn launchers_file(error: &LaunchersFileError) -> String {
    match error {
        LaunchersFileError::Unreadable(why) => {
            format!("{LAUNCHERS_FILE} を読み取れませんでした: {why}")
        }
        LaunchersFileError::NotValid(why) => {
            format!("{LAUNCHERS_FILE} の内容が正しくありません: {why}")
        }
        LaunchersFileError::BadName { name } => format!(
            "{LAUNCHERS_FILE}: `{name}` はランチャー名として使えません。\
             小文字の英字、数字、`_`、`-` を使って 1 から 32 文字で、\
             先頭は英字か数字にしてください"
        ),
        LaunchersFileError::Twice { name } => {
            format!("{LAUNCHERS_FILE}: ランチャー `{name}` が重複しています")
        }
        LaunchersFileError::EmptyTarget { name } => {
            format!("{LAUNCHERS_FILE}: ランチャー `{name}` の開く対象が空です")
        }
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` はもうフォルダーにありません"),
        Refusal::Locked => "パネルはロック中です。テンプレートを変更するには、ロックを\
                            解除してください"
            .into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => {
            format!("`{name}` を読み込めませんでした: {}", template_error(error))
        }
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "3 回続けて応答に時間がかかりすぎました。",
        WidgetError::OutOfMemory => "3 回続けてメモリを使いすぎました。",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "3 回続けて失敗しました。",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => format!("`{file}` は Plinth で使える形式ではありません。使えるのは PNG、JPG、WebP、GIF、SVG です。"),
        PictureProblem::Broken { file, reason } => {
            format!("`{file}` を読み取れません: {}。", not_supported(*reason))
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "アイコン",
                ImageUse::ButtonImage => "ボタンの画像",
                ImageUse::Background => "背景",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => format!("`{file}` のサイズは {measured} で、{what}の上限は {limit} です。"),
                false => format!("`{file}` は {measured} あり、{what}の上限は {limit} です。"),
            };
            format!("{why}アニメーション画像と SVG は縮小されません。")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!("`{file}` は大きすぎて開けません。上限は {} です。", weight(*max))
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!("`{file}` のサイズは {width} × {height} です。上限は {} メガピクセルです。", max / 1_000_000),
        PictureProblem::Unreadable { file, detail } => format!("`{file}` を読み取れませんでした: {detail}"),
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
        UnsupportedImage::Truncated => "ファイルが途中で切れています",
        UnsupportedImage::ZeroSize => "サイズが 0 です",
        UnsupportedImage::PngFirstChunk => "最初のチャンクが IHDR ではありません",
        UnsupportedImage::WebpFirstChunk => "最初のチャンクが VP8、VP8L、VP8X のどれでもありません",
        UnsupportedImage::RiffSize => "RIFF のサイズがファイルのサイズと一致しません",
        UnsupportedImage::NotAKeyFrame => "VP8 フレームがキーフレームではありません",
        UnsupportedImage::NoVp8lSignature => "VP8L の署名がありません",
        UnsupportedImage::NoFrameHeader => "サイズを示すフレームヘッダーがありません",
        UnsupportedImage::UnsupportedJpeg => "対応していない種類の JPEG です",
        UnsupportedImage::UnknownBlock => "不明なブロックがあります",
        UnsupportedImage::NoSvgNamespace => "SVG の名前空間がありません",
        UnsupportedImage::Undecodable => "中身が画像ではないか、壊れています",
    }
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("ファイル `{file}` はリンクか、開けないファイルです。"),
        ByHand::NotYaml => format!("ファイル `{file}` は、Plinth が読める YAML ではありません。"),
        ByHand::TooLarge => format!("ファイル `{file}` は 64 KB を超えられません。"),
        ByHand::UnknownVersion => format!("ファイル `{file}` に `version: 1` がありません。"),
        ByHand::WrongKind => format!("ファイル `{file}` の `looks` の書き方が正しくありません。"),
        ByHand::TooMuch => "このテンプレートの `widgets/` には、変更のために Plinth が読み込む量を超える内容があります。".to_string(),
        ByHand::Shortcuts => {
            format!("ファイル `{file}` は YAML の省略記法（& と *）を使っています。")
        }
    };
    format!("{why}変更するには、ファイルを直接編集してください。")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` は YAML の省略記法（& と *）を使っています。変更するには、ファイルを直接編集してください。"),
        EditError::Unreadable => format!("`{name}` の書き方では、ファイルを直接編集して変更するしかありません。"),
        EditError::Changed => format!("`{name}` のファイルは、開いたあとに変更されています。何も保存していません。"),
        EditError::WidgetChanged(file) => format!("ファイル `{file}` は、開いたあとに変更されています。何も保存していません。"),
        EditError::HalfSaved { file, why } => format!("ファイル `{file}` は保存しましたが、テンプレートは保存できませんでした。もう一度保存して、残りを書き込んでください。 ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "この変更を書き込むと、ファイルのほかの部分も変わってしまいます。何も保存していません。ファイルを直接編集してください。".into(),
        EditError::OriginalGone => "元に戻すための以前の内容が Plinth に残っていないため、一部が失われます。何も保存していません。変更を破棄してください。".into(),
        EditError::NoName(_) => "ボタンの名前が必要です。".into(),
        EditError::NoAction(_) => "ボタンの動作を選んでください。".into(),
        EditError::NoFolderName(_) => "フォルダーの名前が必要です。".into(),
        EditError::NoWayIn(which) => format!("フォルダー `{which}` を開くものがなくなります。"),
        EditError::NoWayOut(which) => format!("フォルダー `{which}` から戻る方法がなくなります。"),
        EditError::EmptyPage { name: which, .. } => format!("ページ `{which}` のボタンがなくなります。"),
        EditError::Template(error) => template_error(error),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("画像やウィジェットの色を入れるには、テンプレートをフォルダー `{folder}` にする必要があります。何も保存していません。"),
        EditError::System(why) => format!("何も保存していません: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "改行が含まれています",
        TitleProblem::Empty => "空です",
        TitleProblem::TooLong => "40 文字を超えています",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` はロック中のパネルに表示されています。削除するには、ロックを解除してください。")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("`{name}` を削除できませんでした。別のアプリが使用している可能性があります。そのアプリを閉じてから、もう一度お試しください。({why})")
        }
        LibraryError::Bin(why) => format!("`{name}` を削除できませんでした: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` は Plinth に付属するテンプレートのため、変更できません。複製して、そのコピーを変更してください。")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => {
            format!("このタイトルは使えません: {}。", bad_title(*problem))
        }
        LibraryError::TitleTaken(title) => {
            format!("`{title}` というタイトルのテンプレートがすでにあります。")
        }
        LibraryError::Read(error) => format!(
            "`{name}` をコピーできませんでした: {}",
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
        return format!("`{name}` を読み込めませんでした: {}", rule(error));
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` はこのディスプレイに収まりません。ボタンに\
             は幅 {needed} ピクセルが必要ですが、サイドバーの横に\
             は {available} ピクセルしかありません"
        ),
        FitArea::PageHeight => format!(
            "`{name}` はこのディスプレイに収まりません。ボタンに\
             は高さ {needed} ピクセルが必要ですが、パネルの高さは \
             {available} ピクセルです"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` はこのディスプレイに収まりません。サイドバーに\
             は高さ {needed} ピクセルが必要ですが、パネルの高さは \
             {available} ピクセルです"
        ),
        FitArea::SidebarWidth => format!(
            "`{name}` のサイドバーは幅が足りません。ボタンには幅 \
             {needed} ピクセルが必要ですが、{available} ピクセルしかありません"
        ),
    }
}

/// The place `at` of a template, a JSON pointer: empty for all of it. It ends with
/// the space that goes between a backtick and what follows.
fn place(at: &str) -> String {
    if at.is_empty() {
        "テンプレートのルート".into()
    } else {
        format!("`{at}` ")
    }
}

fn template_error(error: &TemplateError) -> String {
    match error {
        TemplateError::Read(problem) => read(problem),
        TemplateError::Yaml { at: None, .. } => "ファイルが正しい YAML ではありません".into(),
        TemplateError::Yaml {
            at: Some((line, column)),
            ..
        } => format!(
            "ファイルが正しい YAML ではありません。{line} 行 \
             {column} 列にエラーがあります"
        ),
        TemplateError::Repeated {
            path,
            key,
            at: None,
        } => {
            format!("{}でキー `{key}` が重複しています", place(path))
        }
        TemplateError::Repeated {
            path,
            key,
            at: Some((line, column)),
        } => format!(
            "{}でキー `{key}` が重複しています ({line} 行 \
             {column} 列から始まる部分)",
            place(path)
        ),
        TemplateError::Version(VersionProblem::NotQuoted) => {
            r#"`schema_version` は "1.0" のように引用符で囲んでください"#.into()
        }
        TemplateError::Version(VersionProblem::NotSupported { version }) => {
            format!("Plinth は形式 {version} に対応していません")
        }
        TemplateError::Shape { at, problem, .. } => shape(at, problem),
        TemplateError::Missing { field } => format!("`{field}` がありません"),
        TemplateError::Number { field } => {
            format!("数値フィールド `{field}` の値が正しくありません")
        }
        TemplateError::Keys(problem) => keys(problem),
        TemplateError::Image(problem) => image(problem),
        TemplateError::Icon(problem) => icon(problem),
        TemplateError::Theme(problem) => theme(problem),
        TemplateError::Invalid(invalid) => rule(invalid),
        TemplateError::InLanguage { language, error } => {
            format!("{} (言語 `{language}`)", template_error(error))
        }
        TemplateError::InStep { id, step, error } => {
            format!("`{id}` のステップ {step}: {}", template_error(error))
        }
        TemplateError::InState { state, error } => {
            format!("{} (状態 {state})", template_error(error))
        }
        TemplateError::InStyle { id, error } => {
            format!(
                "`{id}` のスタイルが正しくありません: {}",
                template_error(error)
            )
        }
        TemplateError::Unexpected(what) => what.clone(),
    }
}

fn read(problem: &ReadProblem) -> String {
    match problem {
        ReadProblem::System { path, detail } => {
            format!("`{path}` を読み取れませんでした: {detail}")
        }
        ReadProblem::Unreadable { reference, detail } => {
            format!("`{reference}` を読み取れませんでした: {detail}")
        }
        ReadProblem::NotAName { name } => {
            format!("`{name}` はテンプレートのファイル名として使えません")
        }
        ReadProblem::NotAFolder { name } => {
            format!("`{name}` は template.yaml のあるフォルダーではありません")
        }
        ReadProblem::NotAKey { key } => format!("`{key}` に当たるテンプレートはありません"),
    }
}

fn shape(at: &str, problem: &ShapeProblem) -> String {
    let list = |fields: &[String]| {
        let quoted: Vec<String> = fields.iter().map(|field| format!("`{field}`")).collect();
        quoted.join("、")
    };
    match problem {
        ShapeProblem::Missing { field } => format!("{}に `{field}` がありません", place(at)),
        ShapeProblem::NotAllowed { fields } => format!(
            "{}に不明なフィールドがあります: {}",
            place(at),
            list(fields)
        ),
        ShapeProblem::WrongType { expected } => {
            let what = place(at);
            let types: Vec<&str> = expected.iter().copied().map(shape_type).collect();
            match types[..] {
                [one] => format!("{what}の型が違います。正しい型: {one}"),
                _ => format!("{what}の型が違います。使える型: {}", types.join("、")),
            }
        }
        ShapeProblem::NotOneOf { value, options } => format!(
            "{}に {value} は使えません。使える値: {}",
            place(at),
            options.join("、")
        ),
        ShapeProblem::OutOfRange => {
            format!("{}の値が範囲外です", place(at))
        }
        ShapeProblem::BadPattern { value } => {
            format!("{}の値 {value} は形式が正しくありません", place(at))
        }
        ShapeProblem::Other(_) if at.is_empty() => "テンプレートの内容が正しくありません".into(),
        ShapeProblem::Other(_) => format!("{}の内容が正しくありません", place(at)),
    }
}

fn shape_type(of: ShapeType) -> &'static str {
    match of {
        ShapeType::Null => "null",
        ShapeType::Boolean => "真偽値",
        ShapeType::Integer => "整数",
        ShapeType::Number => "数値",
        ShapeType::Text => "文字列",
        ShapeType::List => "リスト",
        ShapeType::Map => "マップ",
    }
}

fn keys(problem: &KeyProblem) -> String {
    match problem {
        KeyProblem::UnknownName { name, text } => {
            format!("`{text}` の `{name}` というキーはありません")
        }
        KeyProblem::NotAModifier { name, text } => {
            format!("`{text}` の `{name}` は修飾キー (shift、ctrl、alt、win) ではありません")
        }
        KeyProblem::Twice { text, code } => {
            format!("`{text}` でキー {code} が重複しています")
        }
    }
}

fn image(problem: &ImageProblem) -> String {
    match problem {
        ImageProblem::SingleFile => "1 つのファイルだけのテンプレートでは画像を使えません。\
                                     template.yaml としてフォルダーに入れてください"
            .into(),
        ImageProblem::LeavesTheFolder { path } => {
            format!("`{path}` はテンプレートフォルダーの外にあります")
        }
        ImageProblem::Unreadable { path, detail } => {
            format!("`{path}` を読み取れませんでした: {detail}")
        }
        ImageProblem::NotARegularFile { path } => {
            format!("`{path}` は通常のファイルではありません")
        }
        ImageProblem::TooLarge { path, bytes, max } => {
            format!("`{path}` は大きすぎます。{bytes} バイトあり、上限は {max} バイトです")
        }
        ImageProblem::Grew { path, max } => format!("`{path}` は上限の {max} バイトを超えています"),
    }
}

fn icon(problem: &IconProblem) -> String {
    match problem {
        IconProblem::OutOfPlace { name } => {
            format!("`{name}` は Plinth のアイコンです。`icon` に指定してください")
        }
        IconProblem::NoFolder { name } => {
            format!("`{name}` にはフォルダーが必要です (例: `game:delapouite/backpack`)")
        }
        IconProblem::Malformed { name } => format!(
            "`{name}` はアイコン名として使えません。\
             `lucide:<名前>` または `game:<フォルダー>/<名前>` と書いてください"
        ),
        IconProblem::Unknown { name } => format!("Plinth に `{name}` というアイコンはありません"),
    }
}

fn theme(problem: &ThemeProblem) -> String {
    match problem {
        ThemeProblem::NoValue { token } => format!(
            "テーマが正しくありません: `{token}` に値がありません。\
             YAML では引用符のない # からコメントになるため、色は \
             \"#1e1e2e\" のように引用符で囲んでください"
        ),
        ThemeProblem::BaseNotAName => {
            "テーマが正しくありません: `base` にはテーマの名前を指定してください".into()
        }
        ThemeProblem::NotANameOrAMap => {
            "テーマが正しくありません: `theme` にはテーマの名前かマップを\
             指定してください"
                .into()
        }
        ThemeProblem::Invalid(invalid) => format!("テーマが正しくありません: {}", rule(invalid)),
        ThemeProblem::Tokens { .. } => problem.to_string(),
    }
}

/// Who breaks a rule, at the start of a sentence: a button by its id, or the
/// page or the folder it is. It ends with the space that goes between a backtick
/// and what follows, as `named` and `shown` do.
fn who(at: &Location) -> String {
    match at {
        Location::Component(id) => format!("`{}` ", id.as_str()),
        Location::Named(part) => named(part),
        Location::View(view) => shown(view),
        Location::Template => "ボタン".into(),
    }
}

fn named(part: &NamedPart) -> String {
    match part {
        NamedPart::Page { id, folder: None } => format!("ページ `{id}` "),
        NamedPart::Page {
            id,
            folder: Some(folder),
        } => format!("フォルダー `{folder}` のページ `{id}` "),
        NamedPart::Folder(id) => format!("フォルダー `{id}` "),
    }
}

/// A page as it is on screen.
fn shown(view: &ViewKey) -> String {
    match view.deck() {
        DeckId::Root => format!("ページ `{}` ", view.page()),
        DeckId::Folder(folder) => {
            format!("フォルダー `{folder}` のページ `{}` ", view.page())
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
        InvalidCode::UnknownAction(action) => format!("`{action}` というアクションはありません"),
        InvalidCode::EmptyTemplate => "テンプレートにページがありません".into(),
        InvalidCode::DuplicateComponentId(id) => format!("ID が `{id}` のボタンが複数あります"),
        InvalidCode::InvalidPageId { id, reason } => {
            format!("`{id}` はページ ID として使えません: {}", bad_id(*reason))
        }
        InvalidCode::DuplicatePageId(id) => format!("ID が `{id}` のページが複数あります"),
        InvalidCode::InvalidFolderId { id, reason } => {
            format!(
                "`{id}` はフォルダー ID として使えません: {}",
                bad_id(*reason)
            )
        }
        InvalidCode::DuplicateFolderId(id) => format!("ID が `{id}` のフォルダーが複数あります"),
        InvalidCode::InvalidTitle { reason } => {
            format!(
                "テンプレートのタイトルが正しくありません: {}",
                bad_title(*reason)
            )
        }
        InvalidCode::InvalidName { reason } => {
            let whose = match at {
                Location::Named(part) => named(part),
                Location::View(view) => shown(view),
                Location::Template | Location::Component(_) => "ページまたはフォルダー".into(),
            };
            format!("{whose}の名前が正しくありません: {}", bad_name(*reason))
        }
        InvalidCode::EmptyKeySequence => "キー操作が空です".into(),
        InvalidCode::MacroTooLong { len, max } => format!(
            "キー操作が長すぎます。ステップ数が {len} で、上限の \
             {max} を超えています"
        ),
        InvalidCode::InvalidChord { code } => {
            format!("1 つの組み合わせの中でキー {code} が重複しています")
        }
        InvalidCode::InvalidPageReference(id) => format!("ページ `{id}` はありません"),
        InvalidCode::InvalidFolderReference(id) => format!("フォルダー `{id}` はありません"),
        InvalidCode::FolderUnreachable(id) => {
            format!("フォルダー `{id}` は、どのページからもサイドバーからも開けません")
        }
        InvalidCode::FolderWithoutExit(view) => format!(
            "{}から戻る方法がありません。そのページかサイドバーに \
             `app.back`、`app.home`、`app.go_to_page` のいずれかを\
             置いてください",
            shown(view)
        ),
        InvalidCode::InvalidTokenPath(path) => {
            format!("`{path}` はトークン名として使えません")
        }
        InvalidCode::DuplicateToken(token) => {
            format!("トークン `{token}` が 2 回定義されています")
        }
        InvalidCode::UnknownToken(token) => format!("トークン `{token}` はありません"),
        InvalidCode::TokenKindMismatch { token, expected } => format!(
            "トークン `{token}` の値は{}にしてください",
            match expected {
                TokenKind::Color => r##"色 ("#1e1e2e" や、透明度付きの "#1e1e2e80" など)"##,
                TokenKind::Dimension => r#"整数のピクセル値 ("64px" など)"#,
                TokenKind::Duration => r#"整数のミリ秒値 ("200ms" など)"#,
                TokenKind::FontWeight => r#"1 から 1000 までの文字の太さか、"bold" などの名前"#,
                TokenKind::Number => "小数点以下 2 桁までの数値 (1.2 など)",
                TokenKind::FontFamily => "フォント名のリスト",
            }
        ),
        InvalidCode::TokenNotThemeable(token) => {
            format!("トークン `{token}` は固定で、テンプレートでは変更できません")
        }
        InvalidCode::TokenThemeOnly(token) => {
            format!(
                "トークン `{token}` を変更できるのはテーマだけです。\
                 テンプレートでは変更できません"
            )
        }
        InvalidCode::TokenMustBeOpaque { token, reason } => match reason {
            OpaqueReason::TextOrIcon => format!(
                "トークン `{token}` は文字かアイコンの色なので、\"#e6e8f0\" \
                 のように不透明にしてください"
            ),
            OpaqueReason::Surface => format!(
                "トークン `{token}` は下に何もない背景なので、\"#11121a\" \
                 のように不透明にしてください"
            ),
        },
        InvalidCode::InvalidAlias {
            token,
            target,
            reason,
        } => match reason {
            AliasProblem::Unknown => {
                format!(
                    "トークン `{token}` を `{target}` のエイリアスにはで\
                     きません。`{target}` というトークンはありません"
                )
            }
            AliasProblem::OfAlias => format!(
                "トークン `{token}` を `{target}` のエイリアスにはで\
                 きません。`{target}` もエイリアスです。値を持つトークンを\
                 指定してください"
            ),
            AliasProblem::OtherKind => format!(
                "トークン `{token}` を `{target}` のエイリアスにはで\
                 きません。値の種類が違います"
            ),
        },
        InvalidCode::UnknownTheme { name, known } => {
            format!("テーマ `{name}` はありません。使えるテーマ: {known}")
        }
        InvalidCode::TokenOutOfRange {
            token,
            value,
            min,
            max,
        } => {
            format!(
                "トークン `{token}` の値は {value} です。{min} から \
                 {max} までの値にしてください"
            )
        }
        InvalidCode::InvalidFontFamily(token) => format!(
            "トークン `{token}` にはフォント名を 1 つ以上含むリストが\
             必要です。名前に使えるのは英字、数字、スペース、ハイフンだけです"
        ),
        InvalidCode::CellsOverlap { a, b } => match at {
            Location::View(view) => format!(
                "{}のボタン `{a}` と `{b}` が同じセルを使っています",
                shown(view)
            ),
            Location::Template | Location::Component(_) | Location::Named(_) => {
                format!("ボタン `{a}` と `{b}` が同じセルを使っています")
            }
        },
        InvalidCode::ThemeDoesNotFit {
            area,
            needed,
            available,
        } => {
            let what = match area {
                FitArea::PageHeight => {
                    format!("ページのグリッドには高さ {needed} px が必要です")
                }
                FitArea::PageWidth => {
                    format!("ページのグリッドには幅 {needed} px が必要です")
                }
                FitArea::SidebarHeight => {
                    format!("サイドバーには高さ {needed} px が必要です")
                }
                FitArea::SidebarWidth => {
                    format!("サイドバーには幅 {needed} px が必要です")
                }
            };
            format!("テーマがパネルに収まりません。{what}が、{available} px しかありません")
        }
        InvalidCode::InvalidImagePath { path, reason } => format!(
            "`{path}` は画像のパスとして使えません: {}",
            match reason {
                PathProblem::Parent => "`..` は使えません",
                PathProblem::TooManyParts => "4 階層を超えています",
                PathProblem::BadPart => {
                    "各部分は英字か数字で始め、英字、数字、`.`、`_`、`-` \
                     だけを使って 64 文字以内にしてください"
                }
                PathProblem::Extension => {
                    "末尾は小文字の `.png`、`.webp`、`.jpg`、`.jpeg`、\
                     `.gif`、`.svg` のいずれかにしてください"
                }
                PathProblem::Reserved => "Windows がデバイス用に予約している名前が使われています",
            }
        ),
        InvalidCode::ImageTooLarge {
            path,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::ButtonImage => "ボタンの画像",
                ImageUse::Icon => "アイコン",
                ImageUse::Background => "背景",
            };
            let size = match measured {
                ImageMeasure::Pixels { width, height } => {
                    format!("{width}x{height} で、上限は {limit} です")
                }
                ImageMeasure::Bytes(bytes) => {
                    let max = match limit {
                        ImageMeasure::Bytes(max) => max.to_string(),
                        ImageMeasure::Pixels { .. } => limit.to_string(),
                    };
                    format!("{bytes} バイトあり、上限は {max} バイトです")
                }
            };
            format!("`{path}` は{what}には大きすぎます。{size}")
        }
        InvalidCode::ImageNotSupported { path, reason } => format!(
            "Plinth では `{path}` を使えません: {}",
            not_supported(*reason)
        ),
        InvalidCode::ImageFormatMismatch { path, kind } => {
            format!("`{path}` は {} ファイルではありません", kind.name())
        }
        InvalidCode::TemplateAssetsTooLarge { .. } => {
            "テンプレートの画像が 64 ファイルまたは 16 MiB を超えています".into()
        }
        InvalidCode::UnknownImage(index) => format!("画像 {index} はテンプレートにありません"),
        InvalidCode::StyleTokenNotAllowed { token } => format!(
            "ボタンではトークン `{token}` を変更できません。\
             `style` で使えるのは `color.button.background.rest`、\
             `color.button.text.rest`、`color.button.border`、\
             `color.button.background.pressed`、\
             `color.button.icon.rest`、`color.button.halo.rest`、\
             `color.button.shadow`、\
             `color.button.chip.background.rest` だけです"
        ),
        InvalidCode::NotAllowedInSidebar { field } => format!(
            "{}はサイドバーにありますが、サイドバーでは `{field}` を使えません",
            who(at)
        ),
        InvalidCode::LockCannotBeDisabled => format!(
            "{}はロックボタンなので、パネルのロック中に無効にすることはできません",
            who(at)
        ),
        InvalidCode::SequenceTooLong { len, max } => format!(
            "{}のステップ数が {len} で、上限の {max} を超えています",
            who(at)
        ),
        InvalidCode::StepOutOfRange { field, ms } => format!(
            "{}に `{field}: {ms}` があります。1 から {} までの値にしてください",
            who(at),
            plinth_domain::key::limits::MAX_STEP_MS.as_millis()
        ),
        InvalidCode::HoldNeedsOneChord { field } => format!(
            "{}は複数のキー操作を押し続けようとしています。\
             `{field}` に使えるのは、1 つのキーか 1 つの組み合わせだけです",
            who(at)
        ),
        InvalidCode::TwoRunningActions => format!(
            "{}に使えるのは `hold`、`loop`、`repeat` のうち 1 つだけです",
            who(at)
        ),
        InvalidCode::StopOnKeyWithoutHold => format!(
            "{}に `stop_on_key` がありますが、押し続けるキーがありません",
            who(at)
        ),
        InvalidCode::EveryTooShort { ms } => format!(
            "{}の繰り返し間隔は {ms} ミリ秒ですが、{} ミリ秒以上にしてください",
            who(at),
            plinth_domain::action::LoopAction::MIN_EVERY.as_millis()
        ),
        InvalidCode::NotAllowedInLoop { action } => {
            format!("{}の `loop` に `{action}` は使えません", who(at))
        }
        InvalidCode::RepeatWithGestures => format!(
            "{}は押している間繰り返すため、`long_press` と \
             `double_tap` は使えません",
            who(at)
        ),
        InvalidCode::SequenceEndsWithWait => format!(
            "{}のステップが待機で終わっています。最後の待機には効果がありません",
            who(at)
        ),
        InvalidCode::SequenceTooSlow { ms, max } => format!(
            "{}は {ms} ミリ秒かかり、1 回のタップの上限 {max} ミリ秒を超えています",
            who(at)
        ),
        InvalidCode::NotAllowedInSteps { action } => {
            format!("{}のステップに `{action}` は使えません", who(at))
        }
        InvalidCode::NotAllowedInGesture { gesture, action } => format!(
            "{}で `{}` を `{gesture}` に使うことはできません",
            who(at),
            app_name(action)
        ),
        InvalidCode::OnlyTap { gesture } => format!(
            "{}で使えるのはタップだけなので、`{gesture}` は使えません",
            who(at)
        ),
        InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min,
            max,
        } => format!(
            "`gestures` に `{field}: {ms}` があります。{min} から \
             {max} までの値にしてください"
        ),
        InvalidCode::BadLanguage { language } => format!(
            "{}の言語 `{language}` は正しくありません。`es`、\
             `es-ES`、`zh-Hans` のように書いてください",
            who(at)
        ),
        InvalidCode::MissingEnglish { what } => format!(
            "{}の言語別の{}に英語がありません。`en` を追加してください",
            who(at),
            by_language(*what)
        ),
        InvalidCode::TwoWaysToTranslate { what } => format!(
            "{}に `languages` と言語別の{}の両方があります。どちらか一方だけを\
             使ってください",
            who(at),
            by_language(*what)
        ),
        InvalidCode::BadClockFormat(format) => format!(
            "{}の時計の形式 `{format}` は正しくありません。使えるの\
             は HH、mm、ss、dd、MM、yyyy と、`:`、`/`、`-`、`.`、スペースです",
            who(at)
        ),
        InvalidCode::ParamNotForSource { param, source_name } => format!(
            "{}で `{param}` を指定していますが、`{source_name}` では使えません",
            who(at)
        ),
        InvalidCode::ShowWithRunningAction => format!(
            "{}では `show` を `hold`、`loop`、`repeat` と一緒に使えません",
            who(at)
        ),
        InvalidCode::ShowOnPanelAction => format!(
            "{}のタップはパネルの操作なので、`show` は使えません",
            who(at)
        ),
        InvalidCode::NothingToDoOrShow => format!("{}には動作も表示もありません", who(at)),
        InvalidCode::WidgetWithField { field } => format!("{}には `widget` があるので、`{field}` は使えません", who(at)),
        InvalidCode::WidgetParamNotUnderstood { param } => format!("{}がウィジェットに指定した `{param}` は、整数、`true`、`false`、選択肢のどれでもありません", who(at)),
        InvalidCode::GestureWithoutTap => format!(
            "{}に `long_press` か `double_tap` がありますが、タップがありません",
            who(at)
        ),
        InvalidCode::ToggleWithoutTap => format!(
            "{}は `self.toggle` を表示しますが、それを切り替えるタップがありません",
            who(at)
        ),
        InvalidCode::RefreshNotForSource => format!(
            "{}で `every_ms` を指定していますが、`self.toggle` は\
             タップで切り替わるため使えません",
            who(at)
        ),
        InvalidCode::LanguageAddsATap { language } => format!(
            "{}にはタップがありませんが、言語 `{language}` で追加されています",
            who(at)
        ),
        InvalidCode::StatesNotForSource { source_name } => format!(
            "{}に `states` がありますが、`{source_name}` はテキストを\
             表示するため使えません",
            who(at)
        ),
        InvalidCode::ConditionNotForSource {
            condition,
            source_name,
        } => format!(
            "{}の状態に `{condition}` がありますが、\
             `{source_name}` で使うのは `{}` です",
            who(at),
            other_condition(condition)
        ),
        InvalidCode::StateAddsATap => {
            format!(
                "{}にはタップがありませんが、状態で追加されています",
                who(at)
            )
        }
        InvalidCode::PanelActionInState => format!(
            "{}の状態のタップがパネルの操作になっています。状態で\
             はキーの送信だけができます",
            who(at)
        ),
        InvalidCode::TapInPanelToggle => format!(
            "{}の状態に独自のタップがありますが、このボタンのタップはいつも同じです",
            who(at)
        ),
        InvalidCode::InState { state, code } => format!("{} (状態 {state})", inner(code)),
        InvalidCode::InLanguage { language, code } => {
            format!("{} (言語 `{language}`)", inner(code))
        }
        InvalidCode::UnsupportedFormat(version) => {
            format!("Plinth は形式 {version} に対応していません")
        }
    }
}

fn by_language(what: ByLanguage) -> &'static str {
    match what {
        ByLanguage::Text => "テキスト",
        ByLanguage::Keys => "キー",
    }
}

fn bad_id(reason: IdProblem) -> &'static str {
    match reason {
        IdProblem::Empty => "空です",
        IdProblem::TooLong => "64 文字を超えています",
        IdProblem::BadStart => "先頭は小文字の英字にしてください",
        IdProblem::BadCharacter => "使えるのは小文字の英字、数字、`_` だけです",
        IdProblem::Root => "Plinth がテンプレートのルート用に予約しています",
        IdProblem::NoDeck => "`<フォルダー>/<ページ>` の形式にしてください",
    }
}

fn bad_name(reason: NameProblem) -> &'static str {
    match reason {
        NameProblem::LineBreak => "改行が含まれています",
        NameProblem::Empty => "空です",
        NameProblem::TooLong => "24 文字を超えています",
    }
}
