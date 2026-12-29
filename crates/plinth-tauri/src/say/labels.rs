//! The words Plinth draws itself, outside its pages: on the tray and on its
//! windows.

/// One of those words. What it needs to say comes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// The item of the tray that opens the settings window.
    Settings,
    /// The item of the tray that closes Plinth.
    Quit,
    /// The title of the settings window.
    PlinthSettings,
    /// The title of the window of a Stream Deck profile being imported.
    ImportProfile,
}
