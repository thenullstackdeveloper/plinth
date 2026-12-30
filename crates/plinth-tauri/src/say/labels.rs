//! The words Plinth draws itself, outside its pages: on the tray, on its
//! windows and on the system's dialogs.

/// One of those words. What it needs to say comes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label<'a> {
    /// The submenu of the tray with the templates.
    Templates,
    /// Over the templates that come with Plinth.
    BuiltIn,
    /// Over those of the user.
    MyTemplates,
    /// In place of those of the user, when there are none.
    NoTemplates,
    /// A template that does not load.
    Invalid { name: &'a str },
    /// Over the templates of a locked panel, which cannot be picked.
    LockedLine,
    /// The item that imports a Stream Deck profile.
    ImportItem,
    /// The item that reads the templates again.
    ReloadTemplates,
    /// The item that opens the folder of the user's templates.
    OpenTemplatesFolder,
    /// The item of the tray that opens the settings window.
    Settings,
    /// The item of the tray that closes Plinth.
    Quit,
    /// The title of the settings window.
    PlinthSettings,
    /// The title of the window of a Stream Deck profile being imported, and
    /// of the dialog that asks for its file.
    ImportProfile,
    /// The kind of file that dialog lists.
    ProfileFiles,
    /// The title of the dialog that asks where a template goes.
    ChooseTemplateFolder,
    /// The title of the dialog that asks where the report of an import goes.
    SaveReport,
    /// The title of the dialog that asks for a program.
    ChooseProgram,
    /// The kind of file that dialog lists.
    ProgramFiles,
    /// The title of the dialog that asks for a picture for a button.
    ChoosePicture,
    /// The kinds of file that dialog lists.
    PictureFiles,
    /// A display with no name, by its place in the list, from 1.
    Display { number: usize },
    /// The name of the page of a blank template.
    BlankHome,
    /// The button of its sidebar that leaves a folder. The one that closes
    /// Plinth is called as [`Label::Quit`].
    BlankBack,
    /// The one that locks the panel.
    BlankLock,
    /// The one that lets the mouse in.
    BlankMouse,
}
