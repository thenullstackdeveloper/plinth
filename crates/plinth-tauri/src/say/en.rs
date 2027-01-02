//! English.

use plinth_application::{ByHand, EditError, PictureProblem, TemplateError, WidgetError};
use plinth_domain::{FitArea, ImageMeasure, ImageUse, InvalidCode, TemplateInvalid, TitleProblem};
use plinth_infra::launchers::LAUNCHERS_FILE;
use plinth_infra::streamdeck::{NoteReason, ProfileError};

use super::{is_only_a_code, Catalogue, Failure, Label, UiLanguage};
use crate::import::{ImportError, ImportProblem, NotWritten};
use crate::library::LibraryError;
use crate::templates::Refusal;

pub struct English;

impl Catalogue for English {
    fn label(&self, label: &Label<'_>) -> String {
        match *label {
            Label::Templates => "Templates".into(),
            Label::BuiltIn => "Built-in".into(),
            Label::MyTemplates => "My templates".into(),
            Label::NoTemplates => "(none)".into(),
            Label::LockedLine => "Panel locked: unlock it to change template".into(),
            Label::ImportItem => "Import Stream Deck profile…".into(),
            Label::ReloadTemplates => "Reload templates".into(),
            Label::OpenTemplatesFolder => "Open templates folder".into(),
            Label::Settings => "Settings…".into(),
            Label::Quit => "Quit".into(),
            Label::PlinthSettings => "Plinth settings".into(),
            Label::ImportProfile => "Import Stream Deck profile".into(),
            Label::ProfileFiles => "Stream Deck profile".into(),
            Label::ChooseTemplateFolder => "Choose where to put the template".into(),
            Label::SaveReport => "Save the import report".into(),
            Label::ChooseProgram => "Choose a program".into(),
            Label::ProgramFiles => "Program".into(),
            Label::ChoosePicture => "Choose a picture".into(),
            Label::PictureFiles => "Pictures".into(),
            Label::Invalid { name } => format!("{name} (invalid)"),
            Label::Display { number } => format!("Display {number}"),
            Label::BlankHome => "Home".into(),
            Label::BlankBack => "Back".into(),
            Label::BlankLock => "Lock".into(),
            Label::BlankMouse => "Mouse".into(),
        }
    }

    // What the errors say by themselves is English.
    fn template_error(&self, error: &TemplateError) -> String {
        error.to_string()
    }

    fn rule(&self, invalid: &TemplateInvalid) -> String {
        invalid.to_string()
    }

    fn note(&self, reason: &NoteReason) -> String {
        reason.to_string()
    }

    fn profile_error(&self, file: &str, error: &ProfileError) -> String {
        format!("`{file}` {error}")
    }

    fn failure(&self, failure: &Failure<'_>) -> String {
        match *failure {
            Failure::Launch(error) => error.to_string(),
            Failure::Press(error) => format!("Windows did not accept the key: {error}"),
            Failure::AlreadyThere { name } => format!("`{name}` is already in the list"),
            Failure::NotAProgram { file } => format!("`{file}` is not a program"),
            Failure::ExplorerRefused => "Windows Explorer cannot have a template".into(),
            Failure::Store(error) => error.to_string(),
            Failure::LaunchersIgnored(error) => format!(
                "{error}. No launcher is shown until it is mended and you pick Reload templates \
                 in the tray."
            ),
            Failure::Template(refusal) => {
                template(refusal.shown(UiLanguage::English), &refusal.why)
            }
            Failure::PageOnADevice {
                name,
                across,
                needed,
                available,
            } => {
                let side = if across { "width" } else { "height" };
                format!(
                    "`{name}` does not fit this display: its buttons need {needed} pixels of {side}, \
                     and they have {available}"
                )
            }
            Failure::Picture(problem) => picture(problem),
            Failure::PluginStopped(why) => plugin_stopped(why).into(),
            Failure::Edit { name, error } => edit(name, error),
            Failure::Library { name, error } => library(name, error),
            Failure::Import(error) => self.import(error),
            Failure::NotWritten(why) => not_written(why),
            Failure::DialogBroke(why) => format!("the dialog could not be opened: {why}"),
            Failure::NoImport => "No profile is being imported.".into(),
            Failure::NothingToImport { file } => {
                format!("There is nothing to import from `{file}`.")
            }
            Failure::Technical(why) => why.into(),
        }
    }
}

impl English {
    fn import(&self, ImportError { file, why }: &ImportError) -> String {
        match why {
            ImportProblem::Unreadable(why) => format!("`{file}` could not be read: {why}"),
            ImportProblem::Profile(error) => self.profile_error(file, error),
            ImportProblem::NotPrepared(why) => format!("`{file}` could not be prepared: {why}"),
            ImportProblem::DoesNotLoad(error) => {
                format!("`{file}` does not make a template that loads: {error}")
            }
        }
    }
}

fn not_written(why: &NotWritten) -> String {
    match why {
        NotWritten::Template(why) => format!("The template could not be written: {why}"),
        NotWritten::Report(why) => format!("The report could not be written: {why}"),
        NotWritten::ReportOfATemplate => {
            "This profile makes a template: its report goes next to it.".into()
        }
        NotWritten::NoLaunchersFolder => format!(
            "There is no folder for {LAUNCHERS_FILE}, so the template's launchers were not added."
        ),
        NotWritten::LaunchersKept(error) => {
            format!("{error}, so the template's launchers were not added to it.")
        }
        NotWritten::Launchers(why) => format!(
            "{LAUNCHERS_FILE} could not be written ({why}), so the template's launchers were \
             not added."
        ),
    }
}

fn template(name: &str, why: &Refusal) -> String {
    match why {
        Refusal::Gone => format!("`{name}` is no longer in its folder"),
        Refusal::Locked => "The panel is locked: unlock it to change its template".into(),
        Refusal::DoesNotFit(error) => does_not_fit(name, error),
        Refusal::DidNotLoad(error) => format!("`{name}` did not load: {}", error),
    }
}

/// Why a plugin was turned off by itself.
fn plugin_stopped(why: &WidgetError) -> &'static str {
    match why {
        WidgetError::OutOfTime => "It took too long to answer three times in a row.",
        WidgetError::OutOfMemory => "It asked for too much memory three times in a row.",
        WidgetError::BadAnswer(_)
        | WidgetError::Crashed(_)
        | WidgetError::Off
        | WidgetError::Unknown => "It failed three times in a row.",
    }
}

/// Why a picture the user chose is not put on a button or behind it.
fn picture(problem: &PictureProblem) -> String {
    match problem {
        PictureProblem::NotAPicture { file } => {
            format!("`{file}` is in no format Plinth can use: PNG, JPG, WebP, GIF or SVG.")
        }
        PictureProblem::Broken { file, reason } => {
            format!("`{file}` cannot be read: {}.", reason)
        }
        PictureProblem::TooLarge {
            file,
            use_,
            measured,
            limit,
        } => {
            let what = match use_ {
                ImageUse::Icon => "an icon",
                ImageUse::ButtonImage => "an image of a button",
                ImageUse::Background => "a background",
            };
            let is_size = matches!(measured, ImageMeasure::Pixels { .. });
            let (measured, limit) = (measure(measured), measure(limit));
            let why = match is_size {
                true => {
                    format!("`{file}` measures {measured}, and the most for {what} is {limit}.")
                }
                false => format!("`{file}` takes {measured}, and the most for {what} is {limit}."),
            };
            format!("{why} What moves and SVGs are not made smaller.")
        }
        PictureProblem::TooHeavy { file, max } => {
            format!(
                "`{file}` is too large to be opened: the most is {}.",
                weight(*max)
            )
        }
        PictureProblem::TooManyPixels {
            file,
            width,
            height,
            max,
        } => format!(
            "`{file}` measures {width} × {height}: the most is {} megapixels.",
            max / 1_000_000
        ),
        PictureProblem::Unreadable { file, detail } => {
            format!("`{file}` could not be read: {detail}")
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
    super::weight(bytes, '.', ["KB", "MB"])
}

/// Why what the template changes of a widget, in `file`, can only be changed by hand.
fn by_hand(file: &str, why: ByHand) -> String {
    let why = match why {
        ByHand::NotRead => format!("The file `{file}` is a link or cannot be opened."),
        ByHand::NotYaml => format!("The file `{file}` is not YAML Plinth can read."),
        ByHand::TooLarge => format!("The file `{file}` cannot be over 64 KB."),
        ByHand::UnknownVersion => format!("The file `{file}` does not say `version: 1`."),
        ByHand::WrongKind => {
            format!("The `looks` of the file `{file}` are not written as they have to be.")
        }
        ByHand::TooMuch => {
            "This template has more in `widgets/` than Plinth reads to change it.".to_string()
        }
        ByHand::Shortcuts => format!("The file `{file}` uses YAML shortcuts, the signs & and *."),
    };
    format!("{why} It can only be changed by hand.")
}

/// Why what was changed of a template is not saved, or it cannot be opened.
fn edit(name: &str, error: &EditError) -> String {
    match error {
        EditError::Shortcuts => format!("`{name}` uses YAML shortcuts, the signs & and *. It can only be edited by hand, in its file."),
        EditError::Unreadable => format!("The way `{name}` is written can only be changed by hand, in its file."),
        EditError::Changed => format!("The file of `{name}` changed since you opened it, so nothing was saved."),
        EditError::WidgetChanged(file) => format!("The file `{file}` changed since you opened it, so nothing was saved."),
        EditError::HalfSaved { file, why } => format!("The file `{file}` was saved and the template was not. Save again to write what is missing. ({why})"),
        EditError::WidgetByHand { file, why } => by_hand(file, *why),
        EditError::NotWhatWasAsked => "This change cannot be written without touching something else in the file. Nothing was saved: make it by hand.".into(),
        EditError::OriginalGone => "Plinth no longer has what this goes back to, so something would be missing. Nothing was saved: discard the changes.".into(),
        EditError::NoName(_) => "The button needs a name.".into(),
        EditError::NoAction(_) => "Choose what the button does.".into(),
        EditError::NoFolderName(_) => "The folder needs a name.".into(),
        EditError::NoWayIn(which) => format!("Nothing would open the folder `{which}`."),
        EditError::NoWayOut(which) => format!("There would be no way back from the folder `{which}`."),
        EditError::EmptyPage { name: which, .. } => format!("The page `{which}` would have no buttons."),
        EditError::Template(error) => error.to_string(),
        EditError::DoesNotFit(error) => does_not_fit(name, error),
        EditError::NeedsFolder(folder) => format!("To have pictures or colours of a widget the template has to be a folder, `{folder}`. Nothing was saved."),
        EditError::System(why) => format!("Nothing was saved: {why}"),
    }
}

fn bad_title(problem: TitleProblem) -> &'static str {
    match problem {
        TitleProblem::LineBreak => "has a line break",
        TitleProblem::Empty => "is empty",
        TitleProblem::TooLong => "is longer than 40 characters",
    }
}

fn library(name: &str, error: &LibraryError) -> String {
    match error {
        LibraryError::NotListed => template(name, &Refusal::Gone),
        LibraryError::Locked => {
            format!("`{name}` is on the panel, which is locked: unlock it to delete it.")
        }
        LibraryError::Bin(why) if is_only_a_code(why) => {
            format!("`{name}` could not be deleted. Another program may have it open: close it and try again. ({why})")
        }
        LibraryError::Bin(why) => format!("`{name}` could not be deleted: {why}"),
        LibraryError::Builtin => {
            format!("`{name}` comes with Plinth, so it does not change: duplicate it and change the copy.")
        }
        LibraryError::Edit(error) => edit(name, error),
        LibraryError::BadTitle(problem) => format!("The title {}.", bad_title(*problem)),
        LibraryError::TitleTaken(title) => {
            format!("Another of your templates is already called `{title}`.")
        }
        LibraryError::Read(error) => format!("`{name}` could not be copied: {}", error),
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
        return format!("`{name}` did not load: {error}");
    };
    match area {
        FitArea::PageWidth => format!(
            "`{name}` does not fit this display: its buttons need {needed} pixels of width, \
             and there are {available} next to the sidebar"
        ),
        FitArea::PageHeight => format!(
            "`{name}` does not fit this display: its buttons need {needed} pixels of height, \
             and the panel has {available}"
        ),
        FitArea::SidebarHeight => format!(
            "`{name}` does not fit this display: its sidebar needs {needed} pixels of height, \
             and the panel has {available}"
        ),
        FitArea::SidebarWidth => format!(
            "The sidebar of `{name}` is too narrow: its buttons need {needed} pixels of width, \
             and there are {available}"
        ),
    }
}
