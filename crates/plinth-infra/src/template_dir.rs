//! A folder of templates: the user's, `templates` in the [`DataDir`]
//! (`%APPDATA%\plinth\templates` on Windows), or the built-in one installed
//! next to the executable.
//!
//! Plinth writes in it only what the user asks for: a Stream Deck profile they
//! import and choose to put there, which never goes over a folder that is
//! there; a new template they make in Plinth settings, blank or from another,
//! and the copy of one they duplicate there, each in a folder of its own and
//! with a title of its own; a template whose title or
//! game they change there, where only that is another; and a template they
//! change there and save, where only what they changed is another. What somebody
//! else wrote in one meanwhile stays ([`TemplateDir::write_over`]). It takes out
//! of it only a template they delete there: to the Recycle Bin or, if it cannot
//! go there and they say so, for good. That one is first called `.x.deleting`,
//! a name no template has, and what could not be deleted of it is tried again
//! with the next one. A template
//! is a plain `.yaml` file of the folder (`x.yaml`) or a folder of its own
//! with a `template.yaml` inside (`x/`); only a folder can bring images.
//!
//! The images they put on a button or behind the panel and its pages go in the
//! `images` of its folder, those of a widget in the folder of that widget, and never over a file that is there.
//! What they change of the looks of a widget goes in its `widget.yaml`, which is written with the template, both or
//! neither. For the first one of either of a template that is a file
//! alone, with their yes, a folder is made with all of it, and the file goes
//! last. An image nothing has any more stays; a `widget.yaml` with nothing left in it goes, and its folder if it is empty.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use plinth_application::{ByHand, ImageProblem, ReadProblem, TemplateError};
use plinth_domain::{ImagePath, ImageUse, WidgetName};

use crate::data_dir::DataDir;
use crate::widget_yaml::{why_by_hand, MAX_WIDGET_FILE, WIDGET_FILE};

/// The file a template folder holds its YAML in.
pub const FOLDER_TEMPLATE_FILE: &str = "template.yaml";

/// The longest name a template folder may have.
const MAX_FOLDER_NAME: usize = 64;

/// The longest name Plinth gives a folder: with room for the number of
/// [`free_name`] and more.
const MAX_GIVEN_NAME: usize = 56;

/// How the name of a template that is being deleted for good ends. It starts
/// with a dot, so it is in no list.
const DELETING: &str = ".deleting";

/// `name` as the name of a template folder: only `A-Z a-z 0-9 . _ -` and
/// spaces, from its first letter or digit, at most [`MAX_GIVEN_NAME`]
/// characters, and with no dot or space at its end, which Windows takes away.
/// Empty when nothing is left.
pub fn folder_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .skip_while(|c| !c.is_ascii_alphanumeric())
        .take(MAX_GIVEN_NAME)
        .collect();
    let end = |c: char| matches!(c, '.' | ' ');
    let mut kept = kept.trim_end_matches(end);
    // Such a folder would share its name with a file.
    while let Some(rest) = kept.strip_suffix(".yaml") {
        kept = rest.trim_end_matches(end);
    }
    kept.to_string()
}

/// [`folder_name`], or `template` when nothing is left of it, as of one
/// without Latin letters.
pub fn given_name(name: &str) -> String {
    match folder_name(name) {
        name if name.is_empty() => "template".to_string(),
        name => name,
    }
}

/// `name`, that of a folder, with the number `n`: before its first dot, since
/// Windows takes `NUL.x 2` for `NUL`.
pub fn numbered(name: &str, n: u32) -> String {
    match name.split_once('.') {
        Some((stem, rest)) => format!("{} {n}.{rest}", stem.trim_end()),
        None => format!("{name} {n}"),
    }
}

/// Whether Windows keeps `name` for a device, with an extension or not: no
/// folder can have it.
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let port = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || port.is_some_and(|n| n.len() == 1 && n.starts_with(|c: char| c.is_ascii_digit()))
}

/// `base`, or the first of `base 2`, `base 3`… that is not in `folder`.
pub fn free_name(folder: &Path, base: &str) -> String {
    let with = |n: u32| format!("{base} {n}");
    first_free(base, with, |name| !is_there(&folder.join(name)))
}

/// `base`, or the first `with` a number, from 2, that `is_free`.
fn first_free(base: &str, with: impl Fn(u32) -> String, is_free: impl Fn(&str) -> bool) -> String {
    if is_free(base) {
        return base.to_string();
    }
    (2u32..)
        .map(with)
        .find(|name| is_free(name))
        .expect("a free name")
}

fn is_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Whether there is nothing at `path`. One that cannot be looked at may be there.
pub(crate) fn is_gone(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// The texts of a template: its own, and the `widget.yaml` of each widget it changes something of.
/// One that is there and cannot be read as a text is not here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Texts {
    pub template: String,
    pub widgets: BTreeMap<WidgetName, String>,
}

impl Texts {
    /// Those of a template that changes nothing of any widget.
    pub fn alone(template: impl Into<String>) -> Self {
        Self {
            template: template.into(),
            widgets: BTreeMap::new(),
        }
    }

    /// How many bytes they are.
    pub fn size(&self) -> usize {
        let widgets = self.widgets.values().map(String::len);
        self.template.len() + widgets.sum::<usize>()
    }
}

/// Why a template that is there was not written over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    /// It does not say what was read of it, or it is gone.
    Changed,
    /// The `widget.yaml` of this widget does not say what was read of it, or it is gone, or there is
    /// one where there was none.
    WidgetChanged(WidgetName),
    /// The `widget.yaml` of this widget says what is new, and the template what it said: it could not be
    /// written, for this, nor the first one put back.
    Half(WidgetName, TemplateError),
    Template(TemplateError),
}

impl From<TemplateError> for NotWritten {
    fn from(error: TemplateError) -> Self {
        Self::Template(error)
    }
}

const IN_THE_MEANTIME: &str = "it changed in the meantime";

/// A template as read from the folder: its YAML and where its images are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplatePackage {
    pub yaml: String,
    pub assets: TemplateAssets,
}

impl TemplatePackage {
    /// A template that is a single YAML file, without images.
    pub fn single_file(yaml: impl Into<String>) -> Self {
        Self {
            yaml: yaml.into(),
            assets: TemplateAssets::None,
        }
    }

    /// Its text and those of what it changes of its widgets.
    pub fn texts(&self) -> Texts {
        Texts {
            template: self.yaml.clone(),
            widgets: self.assets.widget_texts(),
        }
    }
}

/// Where a template's images are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateAssets {
    /// A single-file template: it cannot reference images.
    None,
    /// A template folder: its images are files below it.
    Folder(PathBuf),
    /// Those of `folder`, if there is one, with `new` over them: images that are not written yet. What
    /// it changes of its widgets is `widgets`, if they are given, and not what its files say.
    WithNew {
        folder: Option<PathBuf>,
        new: Arc<BTreeMap<ImagePath, Arc<[u8]>>>,
        widgets: Option<Arc<BTreeMap<WidgetName, String>>>,
    },
}

impl TemplateAssets {
    /// These with `new` over them; without any, the same.
    pub fn with_new(self, new: BTreeMap<ImagePath, Arc<[u8]>>) -> Self {
        if new.is_empty() {
            return self;
        }
        Self::WithNew {
            folder: self.folder().map(Path::to_path_buf),
            widgets: self.given_widgets().cloned(),
            new: Arc::new(new),
        }
    }

    /// These with `widgets` as what the template changes of its widgets, in the place of every text there
    /// is of it in its folder. A file that cannot be read as a text stays.
    pub fn with_widgets(self, widgets: BTreeMap<WidgetName, String>) -> Self {
        Self::WithNew {
            folder: self.folder().map(Path::to_path_buf),
            new: self.new_ones(),
            widgets: Some(Arc::new(widgets)),
        }
    }

    /// The images that are not written yet.
    pub fn new_ones(&self) -> Arc<BTreeMap<ImagePath, Arc<[u8]>>> {
        match self {
            Self::WithNew { new, .. } => Arc::clone(new),
            Self::None | Self::Folder(_) => Arc::default(),
        }
    }

    fn given_widgets(&self) -> Option<&Arc<BTreeMap<WidgetName, String>>> {
        match self {
            Self::WithNew { widgets, .. } => widgets.as_ref(),
            Self::None | Self::Folder(_) => None,
        }
    }

    /// The folder of the template, if it has one.
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::None => None,
            Self::Folder(folder) => Some(folder),
            Self::WithNew { folder, .. } => folder.as_deref(),
        }
    }

    /// The bytes of the image at `path`, if it is one that is not written yet.
    pub(crate) fn unwritten(&self, path: &ImagePath) -> Option<&Arc<[u8]>> {
        match self {
            Self::WithNew { new, .. } => new.get(path),
            Self::None | Self::Folder(_) => None,
        }
    }

    /// Reads the image at `path`, at most `max_bytes` long. Before opening
    /// it: no part of the path below the template's folder is a symbolic
    /// link (or a junction, on Windows), the canonical path stays inside the
    /// canonical folder, and it is a regular file no longer than
    /// `max_bytes`. The read itself stops past `max_bytes`, so a file that
    /// grows after the check is still refused. One that is not written yet has
    /// the same limit.
    pub fn read(&self, path: &ImagePath, max_bytes: u64) -> Result<Vec<u8>, TemplateError> {
        let shown = || path.as_str().to_string();
        if let Some(bytes) = self.unwritten(path) {
            let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            if size > max_bytes {
                return Err(TemplateError::Image(ImageProblem::TooLarge {
                    path: shown(),
                    bytes: size,
                    max: max_bytes,
                }));
            }
            return Ok(bytes.to_vec());
        }
        let Some(root) = self.folder() else {
            return Err(TemplateError::Image(ImageProblem::SingleFile));
        };
        let found = Found::in_folder(root, path.parts(), max_bytes);
        let bytes = found.and_then(|found| found.read(max_bytes));
        bytes.map_err(|e| e.of_an_image(path, max_bytes))
    }

    /// The image at `path` with what [`TemplateAssets::read`] checks before it opens
    /// it, and without opening it. One that is not written yet is not in the folder.
    pub(crate) fn find(&self, path: &ImagePath, max_bytes: u64) -> Result<Found, TemplateError> {
        let Some(folder) = self.folder() else {
            return Err(TemplateError::Image(ImageProblem::SingleFile));
        };
        let found = Found::in_folder(folder, path.parts(), max_bytes);
        found.map_err(|e| e.of_an_image(path, max_bytes))
    }

    /// Whether there is an image at `path` that can be one of `use_` by how large its file is: it is not
    /// opened.
    pub fn may_be_read(&self, path: &ImagePath, use_: ImageUse) -> bool {
        self.find(path, use_.limits().max_bytes).is_ok()
    }

    /// Whether the template has something where what it changes of the widget `name`
    /// is said, be it a file that can be read or not. Of a name Windows keeps for a
    /// device it has nothing: no folder is called so.
    pub fn has_widget_file(&self, name: &WidgetName) -> bool {
        let is_there = self.folder().is_some_and(|folder| {
            !is_reserved(name.as_str()) && !is_gone(&widget_path_in(folder, name))
        });
        match self.given_widgets() {
            Some(given) => {
                given.contains_key(name)
                    || is_there
                        && self
                            .folder()
                            .is_some_and(|all| widget_text(all, name).is_none())
            }
            None => is_there,
        }
    }

    /// The text of each file the template has of its widgets, of those that can be read as one: no link
    /// is followed. If they are more than [`MOST_OF_WIDGETS`] there is none: they stay as they are, and
    /// [`TemplateAssets::why_by_hand`] says it.
    pub fn widget_texts(&self) -> BTreeMap<WidgetName, String> {
        match (self.given_widgets(), self.folder()) {
            (Some(given), _) => (**given).clone(),
            (None, Some(folder)) => widget_texts_in(folder),
            (None, None) => BTreeMap::new(),
        }
    }

    /// Reads what the template changes of the widget `name`, at most `max_bytes`, with
    /// the checks of [`TemplateAssets::read`].
    pub(crate) fn read_widget_file(
        &self,
        name: &WidgetName,
        max_bytes: u64,
    ) -> Result<Vec<u8>, FileProblem> {
        if let Some(text) = self.given_widgets().and_then(|given| given.get(name)) {
            return Ok(text.clone().into_bytes());
        }
        let folder = self.folder().ok_or(FileProblem::NotARegularFile)?;
        Found::in_folder(folder, widget_file(name).into_iter(), max_bytes)?.read(max_bytes)
    }

    /// The widgets with a file in the folder of the template that is not one of [`TemplateAssets::widget_texts`],
    /// `texts` being those.
    pub fn unread_widgets(&self, texts: &BTreeMap<WidgetName, String>) -> BTreeSet<WidgetName> {
        let all = self.folder().map(widgets_with_a_file).unwrap_or_default();
        all.into_iter()
            .filter(|name| !texts.contains_key(name))
            .collect()
    }

    /// What the files of `unread`, those of [`TemplateAssets::unread_widgets`], take of what is read of all of
    /// them: each one has to be opened to know that it is no text.
    pub(crate) fn weight_of_unread(&self, unread: &BTreeSet<WidgetName>) -> u64 {
        let weight = |name: &WidgetName| {
            let found = Found::in_folder(
                self.folder()?,
                widget_file(name).into_iter(),
                MAX_WIDGET_FILE,
            );
            Some(weight_of(found.ok()?.bytes))
        };
        unread.iter().filter_map(weight).sum()
    }

    /// Why what the template changes of the widget `name` can only be changed by hand, if so.
    pub fn why_by_hand(&self, name: &WidgetName) -> Option<ByHand> {
        let is_too_much = |folder: &Path| widgets_in(folder).is_none();
        if self.given_widgets().is_none() && self.folder().is_some_and(is_too_much) {
            return Some(ByHand::TooMuch);
        }
        if !self.has_widget_file(name) {
            return None;
        }
        match self.read_widget_file(name, MAX_WIDGET_FILE) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => why_by_hand(&text),
                Err(_) => Some(ByHand::NotYaml),
            },
            Err(FileProblem::TooLarge { .. } | FileProblem::Grew) => Some(ByHand::TooLarge),
            Err(_) => Some(ByHand::NotRead),
        }
    }
}

/// The folder of a template where that of each widget is.
pub(crate) const WIDGETS: &str = "widgets";

/// The path of the file of the widget `name` from the folder of its template.
pub fn widget_path(name: &WidgetName) -> String {
    widget_file(name).join("/")
}

fn widget_path_in(folder: &Path, name: &WidgetName) -> PathBuf {
    let mut file = folder.to_path_buf();
    file.extend(widget_file(name));
    file
}

/// What the file of the widget `name` says in `folder`, that of a template, if it is a text that is read.
fn widget_text(folder: &Path, name: &WidgetName) -> Option<String> {
    let parts = widget_file(name).into_iter();
    let found = Found::in_folder(folder, parts, MAX_WIDGET_FILE).ok()?;
    String::from_utf8(found.read(MAX_WIDGET_FILE).ok()?).ok()
}

/// The widgets with something in the place of their file in `folder`, that of a template, whatever it is.
fn widgets_with_a_file(folder: &Path) -> BTreeSet<WidgetName> {
    let all = folder.join(WIDGETS);
    if !std::fs::symlink_metadata(&all).is_ok_and(|meta| meta.is_dir()) {
        return BTreeSet::new();
    }
    let entries = std::fs::read_dir(all).into_iter().flatten().flatten();
    // Written in capitals it is the same folder on many disks, and on the others it is none of a widget.
    let names = entries.filter_map(|entry| {
        let name = entry.file_name().to_str()?.to_ascii_lowercase();
        WidgetName::new(&name)
    });
    names
        .filter(|name| !is_reserved(name.as_str()) && !is_gone(&widget_path_in(folder, name)))
        .collect()
}

/// Those whose file may be a text, or `None` if they are more, by their sizes, than [`MOST_OF_WIDGETS`]: none
/// of them has been opened then.
fn widgets_in(folder: &Path) -> Option<BTreeSet<WidgetName>> {
    let mut left = MOST_OF_WIDGETS;
    let mut all = BTreeSet::new();
    for name in widgets_with_a_file(folder) {
        let parts = widget_file(&name).into_iter();
        let Ok(found) = Found::in_folder(folder, parts, MAX_WIDGET_FILE) else {
            continue;
        };
        left = left.checked_sub(weight_of(found.bytes))?;
        all.insert(name);
    }
    Some(all)
}

/// See [`TemplateAssets::widget_texts`].
fn widget_texts_in(folder: &Path) -> BTreeMap<WidgetName, String> {
    let names = widgets_in(folder).unwrap_or_default().into_iter();
    names
        .filter_map(|name| Some((name.clone(), widget_text(folder, &name)?)))
        .collect()
}

/// The most that is read of the files of the widgets of a template to change it, all together: what the 16 a
/// template can use have at the most. Somebody may have put thousands there.
pub(crate) const MOST_OF_WIDGETS: u64 = 16 * MAX_WIDGET_FILE;

/// What a file of `bytes` takes of [`MOST_OF_WIDGETS`]: a small one has to be opened too.
fn weight_of(bytes: u64) -> u64 {
    bytes.max(1024)
}

/// Whether `widgets`, once they are written, would be read again, `unread` being what the files that are no
/// text take.
pub(crate) fn would_be_read(widgets: &BTreeMap<WidgetName, String>, unread: u64) -> bool {
    let weights = widgets
        .values()
        .map(|text| weight_of(u64::try_from(text.len()).unwrap_or(u64::MAX)));
    weights.fold(unread, u64::saturating_add) <= MOST_OF_WIDGETS
}

/// The path of what a template changes of the widget `name`, by its parts.
fn widget_file(name: &WidgetName) -> [&str; 3] {
    [WIDGETS, name.as_str(), WIDGET_FILE]
}

/// Why a file of a template is not read.
#[derive(Debug)]
pub(crate) enum FileProblem {
    /// There is a link on the way to it, or it is somewhere else.
    LeavesTheFolder,
    System(std::io::Error),
    NotARegularFile,
    TooLarge {
        bytes: u64,
    },
    /// It was small enough when it was looked at, and no longer.
    Grew,
}

impl FileProblem {
    /// It, of the image at `path`, of which at most `max` bytes are read.
    fn of_an_image(self, path: &ImagePath, max: u64) -> TemplateError {
        let path = path.as_str().to_string();
        TemplateError::Image(match self {
            Self::LeavesTheFolder => ImageProblem::LeavesTheFolder { path },
            Self::System(e) => ImageProblem::Unreadable {
                path,
                detail: e.to_string(),
            },
            Self::NotARegularFile => ImageProblem::NotARegularFile { path },
            Self::TooLarge { bytes } => ImageProblem::TooLarge { path, bytes, max },
            Self::Grew => ImageProblem::Grew { path, max },
        })
    }
}

/// A file of the folder of a template that can be opened: see
/// [`TemplateAssets::read`].
#[derive(Debug)]
pub(crate) struct Found {
    /// Its canonical path.
    pub(crate) path: PathBuf,
    pub(crate) bytes: u64,
}

impl Found {
    /// The one `parts` lead to below `root`, if it is no longer than `max_bytes`.
    fn in_folder<'a>(
        root: &Path,
        parts: impl Iterator<Item = &'a str>,
        max_bytes: u64,
    ) -> Result<Self, FileProblem> {
        let mut full = root.to_path_buf();
        for part in parts {
            full.push(part);
            let meta = std::fs::symlink_metadata(&full).map_err(FileProblem::System)?;
            if meta.file_type().is_symlink() {
                return Err(FileProblem::LeavesTheFolder);
            }
        }
        let canonical_root = root.canonicalize().map_err(FileProblem::System)?;
        let path = full.canonicalize().map_err(FileProblem::System)?;
        if !path.starts_with(&canonical_root) {
            return Err(FileProblem::LeavesTheFolder);
        }
        let meta = std::fs::metadata(&path).map_err(FileProblem::System)?;
        if !meta.is_file() {
            return Err(FileProblem::NotARegularFile);
        }
        let bytes = meta.len();
        if bytes > max_bytes {
            return Err(FileProblem::TooLarge { bytes });
        }
        Ok(Self { path, bytes })
    }

    /// Its bytes, at most `max_bytes` of them.
    fn read(self, max_bytes: u64) -> Result<Vec<u8>, FileProblem> {
        let file = std::fs::File::open(&self.path).map_err(FileProblem::System)?;
        read_capped(file, max_bytes).map_err(|error| match error {
            CappedError::System(e) => FileProblem::System(e),
            CappedError::TooLong { .. } => FileProblem::Grew,
        })
    }
}

/// Why [`read_capped`] did not read.
#[derive(Debug, thiserror::Error)]
pub enum CappedError {
    #[error("could not be read: {0}")]
    System(std::io::Error),
    #[error("is larger than {max} bytes")]
    TooLong { max: u64 },
}

/// Reads `reader` to its end, but never more than `max_bytes`: one byte past
/// the limit is an error, whatever the file said its size was.
pub fn read_capped(reader: impl Read, max_bytes: u64) -> Result<Vec<u8>, CappedError> {
    let mut bytes = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(CappedError::System)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(CappedError::TooLong { max: max_bytes });
    }
    Ok(bytes)
}

/// What a test does with a path.
#[cfg(any(test, feature = "testing"))]
type ActOnPath = Box<dyn Fn(&Path) + Send + Sync>;

/// What is done to a file to write over a template, one thing after another.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WriteStep {
    /// What is new of it is written apart.
    Apart,
    /// A part of an image is on the disk: what it is, apart, or the empty file that keeps its place, and
    /// then both.
    Placed,
    /// It is looked at for the last time.
    LastLook,
    /// What is new takes its place.
    InPlace,
    /// What there was takes its place again, or it goes if there was none: what came after failed.
    PutBack,
}

/// What a test does at each of them, with the file it is for; an error is that of the system.
#[cfg(any(test, feature = "testing"))]
type AtStep = Box<dyn Fn(WriteStep, &Path) -> std::io::Result<()> + Send + Sync>;

pub struct TemplateDir {
    root: PathBuf,
    /// What a test does right before the last look of a write.
    #[cfg(any(test, feature = "testing"))]
    before_last_look: Option<Box<dyn Fn() + Send + Sync>>,
    /// What a test does right before what is new is written apart, with its path.
    #[cfg(any(test, feature = "testing"))]
    before_apart: Option<ActOnPath>,
    /// What a test does at each step of a write.
    #[cfg(any(test, feature = "testing"))]
    at_step: Option<AtStep>,
}

impl TemplateDir {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            #[cfg(any(test, feature = "testing"))]
            before_last_look: None,
            #[cfg(any(test, feature = "testing"))]
            before_apart: None,
            #[cfg(any(test, feature = "testing"))]
            at_step: None,
        }
    }

    /// Does `act` each time a template that is there is written over: with what is
    /// new already on the disk, apart, and right before its file is looked at for
    /// the last time, to take its place. What `act` writes in it was written by
    /// somebody else in the meantime.
    #[cfg(any(test, feature = "testing"))]
    pub fn before_last_look(&mut self, act: impl Fn() + Send + Sync + 'static) {
        self.before_last_look = Some(Box::new(act));
    }

    /// Does `act` each time a template that is there is written over, once it is
    /// known where what is new goes apart and right before it is written there.
    #[cfg(any(test, feature = "testing"))]
    pub fn before_apart(&mut self, act: impl Fn(&Path) + Send + Sync + 'static) {
        self.before_apart = Some(Box::new(act));
    }

    /// Does `act` right before each step of a write over a template that is there, with the file the
    /// step is for, by the name it has in the end: the images that are new, each `widget.yaml` and the
    /// template. An error of `act` is what the system says of that step, which is not done.
    #[cfg(any(test, feature = "testing"))]
    pub fn at_each_step(
        &mut self,
        act: impl Fn(WriteStep, &Path) -> std::io::Result<()> + Send + Sync + 'static,
    ) {
        self.at_step = Some(Box::new(act));
    }

    /// The user's templates in `data`.
    pub fn user_in(data: &DataDir) -> Self {
        Self::new(data.path().join("templates"))
    }

    /// The folder itself.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Creates the folder, and its parents, if it does not exist yet. An
    /// existing folder and what is in it are left alone.
    pub fn ensure_exists(&self) -> Result<(), TemplateError> {
        std::fs::create_dir_all(&self.root).map_err(|e| io_err(&self.root, e))
    }

    /// The templates in the folder, sorted: `x.yaml` for a file, `x/` for a
    /// folder. A folder counts only if it is a real directory (not a link)
    /// with a regular `template.yaml` file (not a link) inside. A missing
    /// folder has none.
    pub fn list(&self) -> Result<Vec<String>, TemplateError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let entries = std::fs::read_dir(&self.root).map_err(|e| io_err(&self.root, e))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| io_err(&self.root, e))?;
            // `DirEntry::file_type` does not follow links.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if kind.is_file() && is_template_name(&name) {
                names.push(name);
            } else if kind.is_dir() && is_folder_name(&name) && holds_a_template(&entry.path()) {
                names.push(format!("{name}/"));
            }
        }
        names.sort();
        Ok(names)
    }

    /// Reads one template by the name `list` gives it. Anything that is not
    /// a plain `.yaml` file name or a template folder name is refused.
    pub fn read(&self, name: &str) -> Result<TemplatePackage, TemplateError> {
        if let Some(folder) = name.strip_suffix('/') {
            if !is_folder_name(folder) {
                return Err(not_a_template(name));
            }
            let dir = self.root.join(folder);
            let is_dir = std::fs::symlink_metadata(&dir)
                .map(|m| m.file_type().is_dir())
                .map_err(|e| io_err(&dir, e))?;
            if !is_dir || !holds_a_template(&dir) {
                return Err(TemplateError::Read(ReadProblem::NotAFolder {
                    name: name.to_string(),
                }));
            }
            let file = dir.join(FOLDER_TEMPLATE_FILE);
            let yaml = std::fs::read_to_string(&file).map_err(|e| io_err(&file, e))?;
            return Ok(TemplatePackage {
                yaml,
                assets: TemplateAssets::Folder(dir),
            });
        }
        let path = self.file_path_of(name)?;
        let yaml = std::fs::read_to_string(&path).map_err(|e| io_err(&path, e))?;
        Ok(TemplatePackage::single_file(yaml))
    }

    /// [`TemplateDir::write_with`] without images.
    pub fn write(&self, name: &str, yaml: &str) -> Result<(), TemplateError> {
        self.write_with(name, yaml, &BTreeMap::new())
    }

    /// [`TemplateDir::write_over`] whatever the template says now.
    pub fn write_with(
        &self,
        name: &str,
        yaml: &str,
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
    ) -> Result<(), TemplateError> {
        // Reading it first refuses what is not a template.
        let as_read = self.read(name)?.texts();
        let texts = Texts {
            template: yaml.to_string(),
            widgets: as_read.widgets.clone(),
        };
        self.write_over(name, &as_read, &texts, new)
            .map_err(|error| match error {
                NotWritten::Changed | NotWritten::WidgetChanged(_) => {
                    let why = std::io::Error::other(IN_THE_MEANTIME);
                    io_err(&self.yaml_of(name), why)
                }
                NotWritten::Template(error) | NotWritten::Half(_, error) => error,
            })
    }

    /// Writes `texts` as the template `name`, by the name `list` gives it, over
    /// `as_read`, with the images `new`. All of it is written apart, the images
    /// too, and then takes its place, so a write that stops half way leaves the
    /// one there was. The last thing before that is to look at its files again:
    /// what somebody else wrote by then stays, also in one that was not going to
    /// change. If it is not written nothing of it is left, and nothing else is
    /// taken away. No image goes over a file that is there.
    ///
    /// The `widget.yaml` of each widget goes first, and then the template. If one cannot take its place those
    /// before it are put back; if that cannot be either, [`NotWritten::Half`] says what is left. A widget
    /// that is not in `texts` has no file, nor a folder if nothing else is in it.
    pub fn write_over(
        &self,
        name: &str,
        as_read: &Texts,
        texts: &Texts,
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
    ) -> Result<(), NotWritten> {
        let package = match self.read(name) {
            Ok(package) if package.yaml == as_read.template => package,
            // Gone, or renamed, is another way to change.
            Ok(_) | Err(TemplateError::Read(_)) => return Err(NotWritten::Changed),
            Err(error) => return Err(error.into()),
        };
        let (was, there) = (&as_read.widgets, package.assets.widget_texts());
        let mut names = was.keys().chain(there.keys());
        if let Some(widget) = names.find(|widget| was.get(widget) != there.get(widget)) {
            return Err(NotWritten::WidgetChanged(widget.clone()));
        }
        let folder = package.assets.folder();
        if folder.is_none() && !(new.is_empty() && texts.widgets.is_empty()) {
            return Err(TemplateError::Image(ImageProblem::SingleFile).into());
        }
        let mut files = self.files_of(name, folder, as_read, texts);
        let mut made = Made::default();
        let written = self
            .write_apart(&mut files, name, folder, new, &mut made)
            .and_then(|()| self.last_look(&files, name))
            .and_then(|()| self.put_in_place(&mut files));
        for left in files
            .iter_mut()
            .flat_map(|one| [&mut one.apart, &mut one.kept])
        {
            if let Some(left) = left.take() {
                let _ = std::fs::remove_file(left);
            }
        }
        if let (Ok(()), Some(folder)) = (&written, folder) {
            clear_apart(folder);
        }
        for file in files.iter().filter(|file| file.now.is_none()) {
            if written.is_ok() || file.is_left {
                file.take_empty_folders_away();
            }
        }
        if written.is_err() {
            // What a widget that is the new one names has to be there.
            let of_left = files.iter().filter(|file| file.is_left);
            let folders: Vec<&Path> = of_left.filter_map(|file| file.path.parent()).collect();
            made.files
                .retain(|image| !folders.iter().any(|folder| image.starts_with(folder)));
            made.take_away();
        }
        written
    }

    /// The files of `texts`, those of the widgets first and then the template `name`, with what each one
    /// said in `as_read`.
    fn files_of<'a>(
        &self,
        name: &str,
        folder: Option<&Path>,
        as_read: &'a Texts,
        texts: &'a Texts,
    ) -> Vec<OneFile<'a>> {
        let (was, now) = (&as_read.widgets, &texts.widgets);
        let names: BTreeSet<_> = was.keys().chain(now.keys()).collect();
        let widgets = folder.into_iter().flat_map(|folder| {
            let names = names.iter();
            names.map(move |widget| {
                let text = |all: &'a BTreeMap<WidgetName, String>| all.get(*widget);
                OneFile {
                    path: widget_path_in(folder, widget),
                    widget: Some((*widget, folder.to_path_buf())),
                    was: text(was).map(String::as_str),
                    now: text(now).map(String::as_str),
                    apart: None,
                    kept: None,
                    is_left: false,
                }
            })
        });
        let template = OneFile {
            path: self.yaml_of(name),
            widget: None,
            was: Some(&as_read.template),
            now: Some(&texts.template),
            apart: None,
            kept: None,
            is_left: false,
        };
        widgets.chain([template]).collect()
    }

    /// Writes the images `new` and, apart, what each of `files` will say, and what one said that may have
    /// to be put back.
    fn write_apart(
        &self,
        files: &mut [OneFile<'_>],
        name: &str,
        folder: Option<&Path>,
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
        made: &mut Made,
    ) -> Result<(), NotWritten> {
        // One that cannot be written over is no reason to begin.
        for file in files.iter().filter(|file| file.changes()) {
            file.may_be_changed(name)?;
        }
        for (folder, (path, bytes)) in folder
            .iter()
            .flat_map(|all| new.iter().map(move |one| (all, one)))
        {
            #[cfg(any(test, feature = "testing"))]
            self.ask(WriteStep::Apart, &folder.join(path.as_str()))?;
            let placed = |file: &Path| -> std::io::Result<()> {
                #[cfg(any(test, feature = "testing"))]
                self.step(WriteStep::Placed, file)?;
                let _ = file;
                Ok(())
            };
            made.write_image(folder, path, bytes, placed)?;
        }
        let last = files.iter().rposition(OneFile::changes);
        for (at, file) in files.iter_mut().enumerate() {
            if !file.changes() {
                continue;
            }
            if let Some(now) = file.now {
                if let Some((widget, folder)) = &file.widget {
                    made.is_folder(&folder.join(WIDGETS))?;
                    made.is_folder(&folder.join(WIDGETS).join(widget.as_str()))?;
                }
                let apart = file.free_beside(NEW);
                self.write_one_apart(&file.path, &apart, now)?;
                file.apart = Some(apart);
            }
            if let Some(was) = file.was.filter(|_| Some(at) != last) {
                let kept = file.free_beside(OLD);
                self.write_one_apart(&file.path, &kept, was)?;
                file.kept = Some(kept);
            }
        }
        Ok(())
    }

    /// Writes `text`, of `file`, in `apart`, where there is nothing. If it fails, what is there is of
    /// whoever made it meanwhile.
    fn write_one_apart(&self, file: &Path, apart: &Path, text: &str) -> Result<(), TemplateError> {
        #[cfg(any(test, feature = "testing"))]
        self.ask(WriteStep::Apart, file)?;
        #[cfg(any(test, feature = "testing"))]
        if let Some(act) = &self.before_apart {
            act(apart);
        }
        write_new(apart, text.as_bytes()).map_err(|e| io_err(file, e))
    }

    /// Whether every one of `files`, of the template `name`, can still give its place to what was made of
    /// what was read of it. Nothing comes between this and that.
    fn last_look(&self, files: &[OneFile<'_>], name: &str) -> Result<(), NotWritten> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(act) = &self.before_last_look {
            act();
        }
        for file in files {
            #[cfg(any(test, feature = "testing"))]
            self.ask(WriteStep::LastLook, &file.path)?;
            if !file.says(file.was).unwrap_or(false) {
                return Err(file.changed());
            }
            if file.changes() && file.was.is_some() {
                may_change(&file.path, name)?;
            }
        }
        Ok(())
    }

    /// Puts each of `files` that changes in its place, in their order. If one cannot be, those before it
    /// are put back.
    fn put_in_place(&self, files: &mut [OneFile<'_>]) -> Result<(), NotWritten> {
        for at in 0..files.len() {
            if !files[at].changes() {
                continue;
            }
            if let Err(error) = self.replace(&mut files[at]) {
                let error = io_err(&files[at].path, error);
                return Err(self.put_back(&mut files[..at], error));
            }
        }
        Ok(())
    }

    /// Puts what `file` says now in its place, or takes the file away.
    fn replace(&self, file: &mut OneFile<'_>) -> std::io::Result<()> {
        #[cfg(any(test, feature = "testing"))]
        self.step(WriteStep::InPlace, &file.path)?;
        match &file.apart {
            Some(apart) => std::fs::rename(apart, &file.path)?,
            None => std::fs::remove_file(&file.path)?,
        }
        file.apart = None;
        Ok(())
    }

    /// Puts each of `files` that was in its place back as it was, since one after them could not be
    /// written, for `error`; and what there is to tell. What somebody else wrote meanwhile in one stays.
    fn put_back(&self, files: &mut [OneFile<'_>], error: TemplateError) -> NotWritten {
        let mut told = NotWritten::Template(error.clone());
        for file in files.iter_mut().rev().filter(|file| file.changes()) {
            let Some((widget, _)) = file.widget.clone() else {
                continue;
            };
            match self.restore(file) {
                Ok(true) => {}
                Ok(false) if matches!(told, NotWritten::Half(..)) => {}
                Ok(false) => told = NotWritten::WidgetChanged(widget.clone()),
                Err(_) => {
                    file.is_left = true;
                    told = NotWritten::Half(widget.clone(), error.clone())
                }
            }
        }
        told
    }

    /// Puts back what `file` said, or takes it away if there was none; `false` if it is not as it was left,
    /// and then it stays.
    fn restore(&self, file: &mut OneFile<'_>) -> std::io::Result<bool> {
        #[cfg(any(test, feature = "testing"))]
        self.step(WriteStep::PutBack, &file.path)?;
        if !file.says(file.now)? {
            return Ok(false);
        }
        match &file.kept {
            Some(kept) => std::fs::rename(kept, &file.path)?,
            None => std::fs::remove_file(&file.path)?,
        }
        file.kept = None;
        Ok(true)
    }

    /// What a test does before `step` of `file`, if anything.
    #[cfg(any(test, feature = "testing"))]
    fn step(&self, step: WriteStep, file: &Path) -> std::io::Result<()> {
        self.at_step.as_ref().map_or(Ok(()), |act| act(step, file))
    }

    /// [`TemplateDir::step`], with its error as that of a template.
    #[cfg(any(test, feature = "testing"))]
    fn ask(&self, step: WriteStep, file: &Path) -> Result<(), TemplateError> {
        self.step(step, file).map_err(|e| io_err(file, e))
    }

    /// The file the template `name` is written in.
    fn yaml_of(&self, name: &str) -> PathBuf {
        match name.strip_suffix('/') {
            Some(folder) => self.root.join(folder).join(FOLDER_TEMPLATE_FILE),
            None => self.root.join(name),
        }
    }

    /// The name of the folder the template `file` would be: `x` for `x.yaml`, as
    /// [`given_name`] leaves it, or the first of `x 2`, `x 3`… that is free. Its
    /// own file does not count: it goes once the folder is there.
    pub fn folder_for(&self, file: &str) -> String {
        let base = given_name(file.strip_suffix(".yaml").unwrap_or(file));
        first_free(
            &base,
            |n| numbered(&base, n),
            |name| self.is_free_but_for(name, file),
        )
    }

    /// Makes the template `file` a folder ([`TemplateDir::folder_for`]), with
    /// `texts` and the images `new`, and gives the name `list` gives it. It is
    /// made apart and then takes its name. `file` stays.
    pub fn into_folder(
        &self,
        file: &str,
        texts: &Texts,
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
    ) -> Result<String, TemplateError> {
        // One that would not be taken away later is no reason to begin.
        may_change(&self.file_path_of(file)?, file)?;
        let (name, unread) = (self.folder_for(file), BTreeSet::new());
        self.make_folder(&name, (texts, &unread), new, |_| Ok(()))
            .map_err(|error| self.not_made(&name, error))
    }

    /// Takes the template `file` away, only if it still says `as_read`.
    pub fn remove_file(&self, file: &str, as_read: &str) -> Result<(), TemplateError> {
        let path = self.file_path_of(file)?;
        may_change(&path, file)?;
        let there = std::fs::read_to_string(&path).map_err(|e| io_err(&path, e))?;
        if there != as_read {
            let why = std::io::Error::other(IN_THE_MEANTIME);
            return Err(io_err(&path, why));
        }
        std::fs::remove_file(&path).map_err(|e| io_err(&path, e))
    }

    /// Whether nothing is called as the template `file` any more.
    pub fn is_gone(&self, file: &str) -> bool {
        is_gone(&self.root.join(file))
    }

    /// Where the template `name` is, by the name `list` gives it: its file or
    /// its folder. A link, and what is not a template, is refused, and so is a
    /// folder with a dot or a space at its end: Windows takes them away, and it
    /// would be that of another one.
    pub fn path_of(&self, name: &str) -> Result<PathBuf, TemplateError> {
        let folder = name.strip_suffix('/');
        let path = match folder {
            Some(folder) if is_folder_name(folder) && !folder.ends_with(['.', ' ']) => {
                self.root.join(folder)
            }
            Some(_) => return Err(not_a_template(name)),
            None => self.file_path_of(name)?,
        };
        // It does not follow links.
        let meta = std::fs::symlink_metadata(&path).map_err(|e| io_err(&path, e))?;
        let is_template = match folder {
            Some(_) => meta.is_dir() && holds_a_template(&path),
            None => meta.is_file(),
        };
        if is_template {
            Ok(path)
        } else {
            Err(not_a_template(name))
        }
    }

    /// Deletes the template `name` for good, with all in its folder. It takes
    /// another name first, so one that something has open stays whole. From
    /// then on it is deleted, whatever is left of it
    /// ([`TemplateDir::clear_deleted`]).
    pub fn remove(&self, name: &str) -> Result<(), TemplateError> {
        let path = self.path_of(name)?;
        let name = name.trim_end_matches('/');
        let named = |n: &str| self.root.join(format!(".{n}{DELETING}"));
        // One of before that could not be deleted may have the name still.
        let free = first_free(name, |n| numbered(name, n), |n| !is_there(&named(n)));
        std::fs::rename(&path, named(&free)).map_err(|e| io_err(&path, e))?;
        self.clear_deleted();
        Ok(())
    }

    /// Deletes what is left of the templates that were deleted for good, those
    /// something had open or a Plinth that ended half way. No link is followed.
    /// What cannot be deleted now stays for the next time: it is no template.
    pub fn clear_deleted(&self) {
        let entries = std::fs::read_dir(&self.root);
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name();
            let is_left = name
                .to_str()
                .is_some_and(|name| name.starts_with('.') && name.ends_with(DELETING));
            // `DirEntry::file_type` does not follow links, and Plinth leaves none.
            let Some(kind) = entry.file_type().ok().filter(|_| is_left) else {
                continue;
            };
            let _ = if kind.is_dir() {
                std::fs::remove_dir_all(entry.path())
            } else if kind.is_file() {
                std::fs::remove_file(entry.path())
            } else {
                Ok(())
            };
        }
    }

    /// Whether a new template folder can be called `name`: no folder nor file
    /// has it, and Windows does not keep it for itself.
    pub fn is_free(&self, name: &str) -> bool {
        self.is_free_but_for(name, "")
    }

    /// [`TemplateDir::is_free`], when the file `own` is in the way of nobody.
    fn is_free_but_for(&self, name: &str, own: &str) -> bool {
        let file = format!("{name}.yaml");
        !is_reserved(name)
            && !is_there(&self.root.join(name))
            && (file == own || !is_there(&self.root.join(file)))
    }

    /// The name a new template folder called `base` would have here: `base`
    /// as [`given_name`] leaves it, or the first of `base 2`, `base 3`… that
    /// is free ([`TemplateDir::is_free`]).
    pub fn free_name(&self, base: &str) -> String {
        let base = given_name(base);
        first_free(&base, |n| numbered(&base, n), |name| self.is_free(name))
    }

    /// Puts here a new template folder named after `base`
    /// ([`TemplateDir::free_name`]), with `texts` as its template and as what it
    /// changes of its widgets, and the files of `package`, and gives the name
    /// `list` gives it. A widget that is not in `texts` has no file there, unless
    /// that of `package` cannot be read as a text: that one goes as it is. It is
    /// made apart and then takes its name, so one that stops half way is no template.
    /// If something of `texts` cannot be in it, there is no copy.
    pub fn copy_from(
        &self,
        package: &TemplatePackage,
        texts: &Texts,
        base: &str,
    ) -> Result<String, TemplateError> {
        let read = package.assets.folder().map(widget_texts_in);
        let unread = package.assets.unread_widgets(&read.unwrap_or_default());
        self.copy_read(package, texts, &unread, base)
            .map_err(|error| self.not_made(base, error))
    }

    /// Why the folder `name` was not made.
    fn not_made(&self, name: &str, error: NotWritten) -> TemplateError {
        match error {
            NotWritten::Template(error) | NotWritten::Half(_, error) => error,
            NotWritten::Changed | NotWritten::WidgetChanged(_) => {
                let why = std::io::Error::other(IN_THE_MEANTIME);
                io_err(&self.root.join(name), why)
            }
        }
    }

    /// [`TemplateDir::copy_from`], when it was read before: `unread` are the widgets whose file could not be
    /// read then, which goes as it is. Of any other the copy has what `texts` says, or nothing, whatever
    /// somebody has done since. One of `unread` that can be read now is told, and there is no copy: nobody
    /// has seen it, and it would be neither what was opened nor what `texts` says.
    pub fn copy_read(
        &self,
        package: &TemplatePackage,
        texts: &Texts,
        unread: &BTreeSet<WidgetName>,
        base: &str,
    ) -> Result<String, NotWritten> {
        self.ensure_exists()?;
        let new = package.assets.new_ones();
        self.make_folder(&self.free_name(base), (texts, unread), &new, |apart| {
            let from = package.assets.folder();
            from.map_or(Ok(()), |from| copy_files(from, apart))
        })
    }

    /// Makes the template folder `name`, which is free, with what `fill` puts in
    /// it, the images `new` and `texts`, `unread` being the widgets whose file stays as it is copied: apart, and then it takes its name, so
    /// one that stops half way is no template and leaves nothing.
    fn make_folder(
        &self,
        name: &str,
        (texts, unread): (&Texts, &BTreeSet<WidgetName>),
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
        fill: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<String, NotWritten> {
        let target = self.root.join(name);
        let apart = self.root.join(format!(".{name}.copying"));
        // One a Plinth that ended half way left.
        let _ = std::fs::remove_dir_all(&apart);
        let made = std::fs::create_dir(&apart)
            .and_then(|()| fill(&apart))
            .map_err(|e| io_err(&target, e))
            .and_then(|()| Made::default().write_all(&apart, new))
            .map_err(NotWritten::from)
            .and_then(|()| write_widgets(&apart, &texts.widgets, unread))
            .and_then(|()| {
                let file = apart.join(FOLDER_TEMPLATE_FILE);
                // The one of what is copied.
                let _ = std::fs::remove_file(&file);
                write_new(&file, texts.template.as_bytes())
                    .and_then(|()| std::fs::rename(&apart, &target))
                    .map_err(|e| io_err(&target, e).into())
            });
        if made.is_err() {
            let _ = std::fs::remove_dir_all(&apart);
        }
        made.map(|()| format!("{name}/"))
    }

    fn file_path_of(&self, name: &str) -> Result<PathBuf, TemplateError> {
        if !is_template_name(name) {
            return Err(not_a_template(name));
        }
        Ok(self.root.join(name))
    }
}

/// How the files that are written beside that of a widget, while it is saved, are called: this, and what
/// each one is. Nobody else calls one so.
const APART: &str = ".widget.yaml.plinth-";
const NEW: &str = "new";
const OLD: &str = "old";

/// Takes away what a save that ended half way, as when the computer goes off, left beside the files of the
/// widgets in `folder`, that of a template, and the folder that was made for it. One that is done has
/// written over all it was for. What cannot be deleted now stays for the next time.
fn clear_apart(folder: &Path) {
    // `DirEntry::file_type` does not follow links.
    let of_kind =
        |folder: &Path, is_it: fn(&std::fs::FileType) -> bool| -> Vec<std::fs::DirEntry> {
            let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
            let all = entries.filter(|entry| entry.file_type().is_ok_and(|kind| is_it(&kind)));
            all.collect()
        };
    let all = folder.join(WIDGETS);
    if !std::fs::symlink_metadata(&all).is_ok_and(|meta| meta.is_dir()) {
        return;
    }
    for own in of_kind(&all, std::fs::FileType::is_dir) {
        let files = of_kind(&own.path(), std::fs::FileType::is_file);
        let names: Vec<_> = files.iter().map(std::fs::DirEntry::file_name).collect();
        // The empty ones go before what says that they are of Plinth.
        let mut left: Vec<_> = files.iter().filter(|file| is_left(file, &names)).collect();
        left.sort_by_key(|file| is_apart(&file.file_name()));
        let gone = left
            .into_iter()
            .filter(|file| std::fs::remove_file(file.path()).is_ok());
        if gone.count() > 0 {
            let _ = std::fs::remove_dir(own.path());
            let _ = std::fs::remove_dir(&all);
        }
    }
}

/// Where an image of a widget, `file`, is written first.
fn apart_of_image(file: &Path) -> PathBuf {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    file.with_file_name(format!(".{name}{APART_IMAGE}"))
}

/// How the files end where an image of a widget is written first: after a dot and its name.
const APART_IMAGE: &str = ".plinth-new";

/// Whether `name` is of a file that only a save writes, and takes away.
fn is_apart(name: &OsStr) -> bool {
    let is_image = |name: &str| name.starts_with('.') && name.ends_with(APART_IMAGE);
    name.to_str()
        .is_some_and(|name| name.starts_with(APART) || is_image(name))
}

/// Whether `file`, in a folder with `names`, is what a save left half way: one of those that only it
/// writes, or the empty one that keeps the place of an image that is still beside it.
fn is_left(file: &std::fs::DirEntry, names: &[std::ffi::OsString]) -> bool {
    let name = file.file_name();
    let apart = apart_of_image(Path::new(&name));
    is_apart(&name)
        || names.iter().any(|one| *one == *apart.as_os_str())
            && file.metadata().is_ok_and(|meta| meta.len() == 0)
}

/// A file of a template that is written over: what it said, as it was read, and what it has to say; without
/// either, it is not there.
struct OneFile<'a> {
    path: PathBuf,
    /// The widget it is of, and the folder of the template; `None` for the template itself.
    widget: Option<(&'a WidgetName, PathBuf)>,
    was: Option<&'a str>,
    now: Option<&'a str>,
    /// Where what it has to say is, until it takes its place.
    apart: Option<PathBuf>,
    /// Where what it said is, in case it has to be put back.
    kept: Option<PathBuf>,
    /// Whether it is the new one and could not be put back.
    is_left: bool,
}

impl OneFile<'_> {
    /// Where what it has to say, or what it said, is written first: a file that is not there. That of a
    /// widget is called as `end` says, which is only of Plinth, so that what a cut leaves can be told from
    /// what is of the user; that of the template is called as it is and `.new`.
    fn free_beside(&self, end: &str) -> PathBuf {
        let name = match &self.widget {
            Some(_) => format!("{APART}{end}"),
            None => {
                let own = self.path.file_name().unwrap_or_default();
                format!("{}.new", own.to_string_lossy())
            }
        };
        let folder = self.path.parent().unwrap_or(Path::new(""));
        self.path.with_file_name(free_name(folder, &name))
    }

    fn changes(&self) -> bool {
        self.was != self.now
    }

    /// Whether it says `text` on the disk now, or is not there with `None`. Of a widget no link is
    /// followed to look.
    fn says(&self, text: Option<&str>) -> std::io::Result<bool> {
        let Some(text) = text else {
            return Ok(is_gone(&self.path));
        };
        let Some((widget, folder)) = &self.widget else {
            return std::fs::read_to_string(&self.path).map(|there| there == text);
        };
        let parts = widget_file(widget).into_iter();
        let found = Found::in_folder(folder, parts, MAX_WIDGET_FILE);
        match found.and_then(|found| found.read(MAX_WIDGET_FILE)) {
            Ok(there) => Ok(there == text.as_bytes()),
            Err(FileProblem::System(e)) if e.kind() == ErrorKind::NotFound => Ok(false),
            // What it says now is not known.
            Err(FileProblem::System(e)) => Err(e),
            Err(_) => Ok(false),
        }
    }

    /// Before anything is written, of the template `name`: a file that is there and can be changed, or
    /// nothing in its place.
    fn may_be_changed(&self, name: &str) -> Result<(), NotWritten> {
        match self.was {
            Some(_) => Ok(may_change(&self.path, name)?),
            None if is_gone(&self.path) => Ok(()),
            None => Err(self.changed()),
        }
    }

    /// That it is not as it was read.
    fn changed(&self) -> NotWritten {
        match &self.widget {
            Some((widget, _)) => NotWritten::WidgetChanged((*widget).clone()),
            None => NotWritten::Changed,
        }
    }

    /// Takes the folder of its widget away, and that of all of them, if nothing is left in them.
    fn take_empty_folders_away(&self) {
        let Some((_, folder)) = self.widget.as_ref().filter(|_| is_gone(&self.path)) else {
            return;
        };
        if let Some(own) = self.path.parent() {
            let _ = std::fs::remove_dir(own);
        }
        let _ = std::fs::remove_dir(folder.join(WIDGETS));
    }
}

/// Leaves `widgets` as the files of the widgets in `folder`, that of a template that is being made: each one
/// goes over whatever there is in its place, which here is a copy, and any other goes, but for those of
/// `unread`. What is read there has to be `widgets` and nothing else: if it is not, one of `unread` is another
/// one now, and it is told.
fn write_widgets(
    folder: &Path,
    widgets: &BTreeMap<WidgetName, String>,
    unread: &BTreeSet<WidgetName>,
) -> Result<(), NotWritten> {
    let is_there = |name: &WidgetName| {
        let text = widgets.get(name);
        text.is_some() && widget_text(folder, name).as_ref() == text
    };
    let there = widgets_with_a_file(folder);
    for name in there.iter().filter(|name| !is_there(name)) {
        let is_given = widgets.contains_key(name);
        if !is_given && unread.contains(name) {
            continue;
        }
        let file = widget_path_in(folder, name);
        std::fs::remove_file(&file).map_err(|e| io_err(&file, e))?;
        if !is_given {
            let _ = std::fs::remove_dir(folder.join(WIDGETS).join(name.as_str()));
            let _ = std::fs::remove_dir(folder.join(WIDGETS));
        }
    }
    let mut made = Made::default();
    for (name, text) in widgets.iter().filter(|(name, _)| !is_there(name)) {
        let file = widget_path_in(folder, name);
        made.is_folder(&folder.join(WIDGETS))?;
        made.is_folder(&folder.join(WIDGETS).join(name.as_str()))?;
        write_new(&file, text.as_bytes()).map_err(|e| io_err(&file, e))?;
    }
    let read = widget_texts_in(folder);
    let mut names = widgets.keys().chain(read.keys());
    match names.find(|name| widgets.get(*name) != read.get(*name)) {
        Some(name) => Err(NotWritten::WidgetChanged(name.clone())),
        None => Ok(()),
    }
}

/// Whether the file of the template `name` can be written or taken away.
fn may_change(file: &Path, name: &str) -> Result<(), TemplateError> {
    let meta = std::fs::symlink_metadata(file).map_err(|e| io_err(file, e))?;
    // A link would give its place to a file, and what it leads to would stay.
    if !meta.is_file() {
        return Err(not_a_template(name));
    }
    // Whoever marked it so does not want it changed, and a file that takes
    // its place would not ask.
    if meta.permissions().readonly() {
        let why = std::io::Error::other("it is read-only");
        return Err(io_err(file, why));
    }
    Ok(())
}

/// Writes `bytes` in a file that is not there, and waits until the disk has
/// them: what comes next may take away the only other copy.
fn write_new(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut new = std::fs::File::create_new(file)?;
    new.write_all(bytes)
        .and_then(|()| new.sync_all())
        .inspect_err(|_| {
            let _ = std::fs::remove_file(file);
        })
}

/// The images that were written, and the folders made for them, to take them
/// away if what comes after fails: they, and nothing that was there.
#[derive(Default)]
struct Made {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Made {
    /// Writes the images `new` below `root`. No link is followed: a template
    /// cannot use what is behind one.
    fn write_all(
        &mut self,
        root: &Path,
        new: &BTreeMap<ImagePath, Arc<[u8]>>,
    ) -> Result<(), TemplateError> {
        for (path, bytes) in new {
            self.write_image(root, path, bytes, |_| Ok(()))?;
        }
        Ok(())
    }

    fn write_image(
        &mut self,
        root: &Path,
        path: &ImagePath,
        bytes: &[u8],
        placed: impl Fn(&Path) -> std::io::Result<()>,
    ) -> Result<(), TemplateError> {
        let mut file = root.to_path_buf();
        for part in path.parts() {
            self.is_folder(&file)?;
            file.push(part);
        }
        let is_of_widget = path.parts().next() == Some(WIDGETS);
        let written = match is_of_widget {
            true => self.write_of_widget(&file, bytes, placed),
            false => self.write(&file, bytes, placed),
        };
        written.map_err(|e| io_err(&file, e))
    }

    /// As [`Made::write`], for an image of a widget: what it is goes first, with a name that is only of
    /// Plinth, so whenever it stops what is left can be told from what is of the user ([`clear_apart`]).
    fn write_of_widget(
        &mut self,
        file: &Path,
        bytes: &[u8],
        placed: impl Fn(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let apart = apart_of_image(file);
        // One a Plinth that ended half way left.
        let _ = std::fs::remove_file(&apart);
        write_new(&apart, bytes)?;
        let written = placed(file).and_then(|()| {
            std::fs::File::create_new(file)?;
            self.files.push(file.to_path_buf());
            placed(file)?;
            std::fs::rename(&apart, file)
        });
        written.inspect_err(|_| {
            let _ = std::fs::remove_file(&apart);
        })
    }

    /// `folder` as a real one, made if it is not there.
    fn is_folder(&mut self, folder: &Path) -> Result<(), TemplateError> {
        match std::fs::symlink_metadata(folder) {
            Ok(meta) if meta.file_type().is_dir() => Ok(()),
            Ok(_) => {
                let why = std::io::Error::other("it is not a folder");
                Err(io_err(folder, why))
            }
            Err(_) => {
                std::fs::create_dir(folder).map_err(|e| io_err(folder, e))?;
                self.folders.push(folder.to_path_buf());
                Ok(())
            }
        }
    }

    /// Writes an image apart, and it takes its place whole. The place is taken
    /// first with an empty file, which fails if there is one: to take the name of
    /// another file would be to write over it.
    fn write(
        &mut self,
        file: &Path,
        bytes: &[u8],
        placed: impl Fn(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        std::fs::File::create_new(file)?;
        self.files.push(file.to_path_buf());
        placed(file)?;
        // No image of a template is called so.
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let apart = file.with_file_name(format!(".{name}.new"));
        // One a Plinth that ended half way left.
        let _ = std::fs::remove_file(&apart);
        write_new(&apart, bytes)?;
        let written = placed(file).and_then(|()| std::fs::rename(&apart, file));
        written.inspect_err(|_| {
            let _ = std::fs::remove_file(&apart);
        })
    }

    fn take_away(self) {
        for file in self.files {
            let _ = std::fs::remove_file(file);
        }
        // The inner ones were made last. One with something else in it stays.
        for folder in self.folders.iter().rev() {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

/// Copies the files of the folder `from`, and of those in it, to `to`, but for what
/// a save left half way ([`clear_apart`]). No link is followed: a template cannot use one.
fn copy_files(from: &Path, to: &Path) -> std::io::Result<()> {
    let entries = std::fs::read_dir(from)?.collect::<std::io::Result<Vec<_>>>()?;
    let names: Vec<_> = entries.iter().map(std::fs::DirEntry::file_name).collect();
    for entry in entries {
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_files(&entry.path(), &target)?;
        } else if kind.is_file() && !is_left(&entry, &names) {
            // Its bytes and not its permissions: those of Plinth are only read.
            std::fs::write(&target, std::fs::read(entry.path())?)?;
        }
    }
    Ok(())
}

fn not_a_template(name: &str) -> TemplateError {
    TemplateError::Read(ReadProblem::NotAName {
        name: name.to_string(),
    })
}

/// A plain `.yaml` file name: no directory part, no drive (`C:x.yaml` would
/// replace the folder on Windows), no `..`.
fn is_template_name(name: &str) -> bool {
    name.ends_with(".yaml")
        && !name.contains([':', '/', '\\'])
        && !name.contains("..")
        && Path::new(name).file_name() == Some(OsStr::new(name))
}

/// A template folder name: `^[A-Za-z0-9][A-Za-z0-9._ -]{0,63}$`, not ending
/// in `.yaml`, so a folder `x` and a file `x.yaml` never share a name.
fn is_folder_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.len() <= MAX_FOLDER_NAME
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ' ' | '-'))
        && !name.ends_with(".yaml")
}

/// Whether `dir` holds a regular `template.yaml` file, not a link.
fn holds_a_template(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(FOLDER_TEMPLATE_FILE))
        .map(|m| m.file_type().is_file())
        .unwrap_or(false)
}

fn io_err(path: &Path, e: std::io::Error) -> TemplateError {
    TemplateError::Read(ReadProblem::System {
        path: path.display().to_string(),
        detail: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The template and what it changes of its widgets, at once.
    mod both;

    /// More than one widget, and what is left when it cannot be all.
    mod several;

    /// What a save leaves when the computer goes off half way.
    mod left;

    /// A template with more of its widgets than what is read.
    mod many;

    /// A fresh path under the system temp dir, unique to the test.
    fn temp_root(test: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("plinth-template-dir-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// A folder of its own with `a.yaml` and `b.yaml` in it.
    fn two_templates(test: &str) -> (PathBuf, TemplateDir) {
        let root = temp_root(test);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("b.yaml"), "b: 1\n").unwrap();
        std::fs::write(root.join("a.yaml"), "a: 1\n").unwrap();
        (root.clone(), TemplateDir::new(root))
    }

    #[test]
    fn ensure_exists_creates_the_folder_and_keeps_an_existing_one() {
        let base = temp_root("ensure-exists");
        let root = base.join("t").join("plinth").join("templates");
        let dir = TemplateDir::new(root.clone());
        dir.ensure_exists().unwrap();
        assert!(root.is_dir());
        assert_eq!(dir.root(), root.as_path());
        std::fs::write(root.join("kept.yaml"), "kept: 1\n").unwrap();
        dir.ensure_exists().unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("kept.yaml")).unwrap(),
            "kept: 1\n"
        );
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn list_ignores_non_yaml_files() {
        let root = temp_root("list-non-yaml");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("notes.txt"), "x").unwrap();
        std::fs::write(root.join("wow.yaml"), "x").unwrap();
        std::fs::create_dir_all(root.join("folder.yaml")).unwrap();
        let dir = TemplateDir::new(root.clone());
        assert_eq!(dir.list().unwrap(), vec!["wow.yaml"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn list_of_a_missing_dir_is_empty() {
        let dir = TemplateDir::new(temp_root("list-missing"));
        assert!(dir.list().unwrap().is_empty());
    }

    #[test]
    fn read_returns_the_file() {
        let (root, dir) = two_templates("read");
        assert_eq!(
            dir.read("b.yaml").unwrap(),
            TemplatePackage::single_file("b: 1\n")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn read_rejects_paths() {
        let (root, dir) = two_templates("read-paths");
        for name in [
            "../x.yaml",
            "a/b.yaml",
            "a\\b.yaml",
            "C:x.yaml",
            "x.txt",
            "..",
            "",
        ] {
            let err = dir.read(name).unwrap_err();
            // Refused for its name, not because no such file exists.
            assert!(
                err.to_string().contains("is not a template file name"),
                "`{name}`: {}",
                err
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    // --- Template folders and their images ---

    use crate::image_check::test_images::png;
    use plinth_domain::ImagePath;

    fn image(raw: &str) -> ImagePath {
        ImagePath::parse(raw).unwrap()
    }

    /// `root/t/` as a template folder with `files` (path below it, bytes).
    fn template_folder(test: &str, files: &[(&str, &[u8])]) -> (PathBuf, PathBuf) {
        let root = temp_root(test);
        let folder = root.join("t");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FOLDER_TEMPLATE_FILE), "x: 1\n").unwrap();
        for (path, bytes) in files {
            let file = folder.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        (root, folder)
    }

    #[test]
    fn lists_yaml_files_and_template_folders_by_name() {
        let root = temp_root("list-folders");
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::write(root.join("a.yaml"), "a: 1\n").unwrap();
        std::fs::write(root.join("b").join(FOLDER_TEMPLATE_FILE), "b: 1\n").unwrap();
        // A folder without template.yaml is not a template.
        std::fs::create_dir_all(root.join("c")).unwrap();
        std::fs::write(root.join("c").join("other.yaml"), "c: 1\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("b"), root.join("d")).unwrap();
        let dir = TemplateDir::new(root.clone());

        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b/"]);
        let package = dir.read("b/").unwrap();
        assert_eq!(package.yaml, "b: 1\n");
        let TemplateAssets::Folder(folder) = &package.assets else {
            panic!("a folder template keeps its folder");
        };
        assert!(folder.ends_with("b"), "{}", folder.display());
        assert_eq!(dir.read("a.yaml").unwrap().assets, TemplateAssets::None);
        for name in ["c/", "d/"] {
            assert!(dir.read(name).is_err(), "`{name}` must not read");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn folder_names_follow_the_rule() {
        let root = temp_root("folder-names");
        let names = ["ok name-1.v2_x", "x.yaml", ".hidden", "-dash", "semi;colon"];
        for name in names {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join(FOLDER_TEMPLATE_FILE), "x: 1\n").unwrap();
        }
        let long = "a".repeat(65);
        std::fs::create_dir_all(root.join(&long)).unwrap();
        std::fs::write(root.join(&long).join(FOLDER_TEMPLATE_FILE), "x: 1\n").unwrap();
        let dir = TemplateDir::new(root.clone());

        assert_eq!(dir.list().unwrap(), vec!["ok name-1.v2_x/"]);
        for name in [
            "x.yaml/",
            ".hidden/",
            "-dash/",
            "semi;colon/",
            "../t/",
            "a/b/",
            "/",
        ] {
            let err = dir.read(name).unwrap_err();
            assert!(
                err.to_string().contains("is not a template file name"),
                "`{name}`: {}",
                err
            );
        }
        assert!(dir.read(&format!("{long}/")).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_an_image_through_a_symlink_out_of_the_folder() {
        let (root, folder) = template_folder("symlink", &[]);
        let outside = root.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("x.png"), png(1, 1)).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("img")).unwrap();
        std::os::unix::fs::symlink(outside.join("x.png"), folder.join("y.png")).unwrap();
        // A link is refused even when it points inside the folder.
        std::fs::write(folder.join("real.png"), png(1, 1)).unwrap();
        std::os::unix::fs::symlink(folder.join("real.png"), folder.join("alias.png")).unwrap();
        let assets = TemplateAssets::Folder(folder);

        assert!(assets.read(&image("real.png"), 1024).is_ok());
        for (raw, expected) in [
            ("img/x.png", "`img/x.png` leaves the template folder"),
            ("y.png", "`y.png` leaves the template folder"),
            ("alias.png", "`alias.png` leaves the template folder"),
        ] {
            assert_eq!(
                assets.read(&image(raw), 1024).unwrap_err().to_string(),
                expected
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_an_image_through_a_junction_out_of_the_folder() {
        let (root, folder) = template_folder("junction", &[]);
        let outside = root.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("x.png"), png(1, 1)).unwrap();
        // `mklink /J` makes a junction without any privilege.
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(folder.join("img"))
            .arg(&outside)
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J failed");
        let assets = TemplateAssets::Folder(folder);

        assert_eq!(
            assets.read(&image("img/x.png"), 1024),
            Err(TemplateError::Image(ImageProblem::LeavesTheFolder {
                path: "img/x.png".into(),
            }))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_a_directory_named_like_an_image() {
        let (root, folder) = template_folder("directory", &[]);
        std::fs::create_dir_all(folder.join("x.png")).unwrap();
        let assets = TemplateAssets::Folder(folder);

        assert_eq!(
            assets.read(&image("x.png"), 1024).unwrap_err().to_string(),
            "`x.png` is not a regular file"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_a_file_over_its_limit_before_reading() {
        let (root, folder) = template_folder("over-limit", &[("x.png", &[7u8; 11])]);
        let assets = TemplateAssets::Folder(folder);

        assert_eq!(
            assets.read(&image("x.png"), 10).unwrap_err().to_string(),
            "`x.png` is too large: 11 bytes > 10 bytes"
        );
        assert_eq!(assets.read(&image("x.png"), 11).unwrap(), vec![7u8; 11]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reading_stops_past_the_limit() {
        let ten = [1u8; 10];
        assert_eq!(read_capped(&ten[..], 10).unwrap(), ten.to_vec());
        assert_eq!(
            read_capped(&[1u8; 11][..], 10).unwrap_err().to_string(),
            "is larger than 10 bytes"
        );
        // An endless reader stops one byte past the limit.
        let endless = std::io::repeat(0);
        assert!(read_capped(endless, 1024).is_err());
    }

    /// What there is in `folder`, by name.
    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn write_replaces_the_file_whole() {
        let (root, dir) = two_templates("write");
        // A longer text and then a shorter one: nothing of the one before stays.
        for yaml in ["a: 1\r\nmore: \"é\"\r\n", "a\n"] {
            dir.write("a.yaml", yaml).unwrap();
            assert_eq!(std::fs::read(root.join("a.yaml")).unwrap(), yaml.as_bytes());
        }
        assert_eq!(dir.read("b.yaml").unwrap().yaml, "b: 1\n");
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"]);
        let _ = std::fs::remove_dir_all(root);

        // In a template folder, its file: the images stay.
        let (root, folder) = template_folder("write-folder", &[("x.png", &[7u8; 3])]);
        let dir = TemplateDir::new(root.clone());
        dir.write("t/", "x: 2\n").unwrap();
        assert_eq!(dir.read("t/").unwrap().yaml, "x: 2\n");
        assert_eq!(std::fs::read(folder.join("x.png")).unwrap(), [7u8; 3]);
        assert_eq!(names_in(&folder), vec![FOLDER_TEMPLATE_FILE, "x.png"]);
        assert_eq!(names_in(&root), vec!["t"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_write_leaves_the_old_one() {
        let (root, dir) = two_templates("failed-write");
        let file = root.join("a.yaml");

        // The folder takes no new file, though the old one could be written over.
        #[cfg(unix)]
        let failed = {
            use std::os::unix::fs::PermissionsExt;
            let allow = |mode| {
                std::fs::set_permissions(&root, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            allow(0o555);
            let failed = dir.write("a.yaml", "a: 2\n");
            allow(0o755);
            failed
        };
        // Another program has the file open for itself alone.
        #[cfg(windows)]
        let failed = {
            use std::os::windows::fs::OpenOptionsExt;
            let _held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&file)
                .unwrap();
            dir.write("a.yaml", "a: 2\n")
        };

        assert!(
            matches!(failed, Err(TemplateError::Read(ReadProblem::System { .. }))),
            "{failed:?}"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a: 1\n");
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"]);

        // What cannot be put in its place is not left beside it either.
        std::fs::create_dir_all(root.join("c.yaml").join("kept")).unwrap();
        assert!(dir.write("c.yaml", "c: 1\n").is_err());
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml", "c.yaml"]);
        assert_eq!(names_in(&root.join("c.yaml")), vec!["kept"]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What is new is written apart in a file that is not there: one of the user's
    /// called so stays, also when nothing is written in the end.
    #[test]
    fn what_is_written_apart_goes_over_no_file() {
        let (root, dir) = two_templates("apart");
        for (name, theirs) in [("a.yaml.new", "mine\n"), ("a 2.yaml.new", "mine too\n")] {
            std::fs::write(root.join(name), theirs).unwrap();
            let before = names_in(&root);
            dir.write("a.yaml", "a: 2\n").unwrap();
            assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 2\n");
            let changed = dir.write_over(
                "a.yaml",
                &Texts::alone("a: 1\n"),
                &Texts::alone("a: 3\n"),
                &BTreeMap::new(),
            );
            assert_eq!(changed, Err(NotWritten::Changed));
            assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(), theirs);
            assert_eq!(names_in(&root), before);
        }
        let _ = std::fs::remove_dir_all(root);

        let (root, folder) = template_folder("apart-folder", &[("template.yaml.new", b"mine")]);
        let mut dir = TemplateDir::new(root.clone());
        dir.write("t/", "x: 2\n").unwrap();
        let file = folder.join(FOLDER_TEMPLATE_FILE);
        dir.before_last_look(move || std::fs::write(&file, "theirs: 1\n").unwrap());
        assert_eq!(
            dir.write_over(
                "t/",
                &Texts::alone("x: 2\n"),
                &Texts::alone("x: 3\n"),
                &BTreeMap::new()
            ),
            Err(NotWritten::Changed)
        );
        assert_eq!(
            std::fs::read(folder.join("template.yaml.new")).unwrap(),
            b"mine"
        );
        assert_eq!(
            names_in(&folder),
            vec![FOLDER_TEMPLATE_FILE, "template.yaml.new"]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// Whoever takes that name right before Plinth writes it keeps their file: only
    /// what Plinth wrote is taken away.
    #[test]
    fn a_file_somebody_makes_where_it_is_written_apart_stays() {
        let (root, mut dir) = two_templates("apart-taken");
        dir.before_apart(|apart| std::fs::write(apart, "theirs\n").unwrap());
        let failed = dir.write_over(
            "a.yaml",
            &Texts::alone("a: 1\n"),
            &Texts::alone("a: 2\n"),
            &BTreeMap::new(),
        );
        assert!(
            matches!(failed, Err(NotWritten::Template(TemplateError::Read(_)))),
            "{failed:?}"
        );
        let theirs = std::fs::read_to_string(root.join("a.yaml.new"));
        assert_eq!(theirs.unwrap(), "theirs\n");
        assert_eq!(
            std::fs::read_to_string(root.join("a.yaml")).unwrap(),
            "a: 1\n"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn write_rejects_paths() {
        let base = temp_root("write-paths");
        let root = base.join("templates");
        std::fs::create_dir_all(&root).unwrap();
        let dir = TemplateDir::new(root.clone());
        for name in ["../x.yaml", "a/b.yaml", "C:x.yaml", "x.txt", "../t/", ""] {
            let err = dir.write(name, "x: 1\n").unwrap_err();
            assert!(
                err.to_string().contains("is not a template file name"),
                "`{name}`: {err}"
            );
        }
        assert_eq!(names_in(&base), vec!["templates"]);
        assert!(names_in(&root).is_empty());
        let _ = std::fs::remove_dir_all(base);
    }

    // --- A template copied to the folder ---

    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>"#;

    /// The user's folder of the test, and the template folder `t/` of another one
    /// with `files`.
    fn to_copy(test: &str, files: &[(&str, &[u8])]) -> (PathBuf, TemplateDir, TemplatePackage) {
        let (root, _) = template_folder(test, files);
        let package = TemplateDir::new(root.clone()).read("t/").unwrap();
        let user = root.join("user");
        std::fs::create_dir_all(&user).unwrap();
        (root, TemplateDir::new(user), package)
    }

    #[test]
    fn the_copy_brings_its_images() {
        let icon = png(2, 3);
        let files: [(&str, &[u8]); 3] = [
            ("a.png", &icon),
            ("img/b.svg", SVG),
            ("img/deep/c.png", &icon),
        ];
        let (root, dir, package) = to_copy("copy-images", &files);

        let name = dir
            .copy_from(&package, &Texts::alone("x: 2\r\n"), "v-rising")
            .unwrap();

        assert_eq!(name, "v-rising/");
        assert_eq!(dir.list().unwrap(), vec!["v-rising/"]);
        let copy = dir.read(&name).unwrap();
        assert_eq!(copy.yaml, "x: 2\r\n");
        assert_eq!(
            copy.assets,
            TemplateAssets::Folder(dir.root().join("v-rising"))
        );
        for (path, bytes) in files {
            assert_eq!(
                copy.assets.read(&image(path), 1 << 20).unwrap(),
                bytes,
                "{path}"
            );
        }
        let folder = dir.root().join("v-rising");
        assert_eq!(
            names_in(&folder),
            vec!["a.png", "img", FOLDER_TEMPLATE_FILE]
        );
        // Nothing it was made with is left beside it.
        assert_eq!(names_in(dir.root()), vec!["v-rising"]);

        // The one it comes from is as it was.
        let original = TemplateDir::new(root.clone()).read("t/").unwrap();
        assert_eq!(original, package);
        assert_eq!(
            names_in(&root.join("t")),
            vec!["a.png", "img", FOLDER_TEMPLATE_FILE]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_template_of_a_single_file_is_copied_to_a_folder() {
        let root = temp_root("copy-file");
        // The folder of the templates is made if it is not there.
        let dir = TemplateDir::new(root.join("templates"));

        let package = TemplatePackage::single_file("x: 1\n");
        let name = dir
            .copy_from(&package, &Texts::alone("x: 2\n"), "desktop")
            .unwrap();

        assert_eq!(name, "desktop/");
        assert_eq!(dir.list().unwrap(), vec!["desktop/"]);
        assert_eq!(dir.read("desktop/").unwrap().yaml, "x: 2\n");
        assert_eq!(
            names_in(&dir.root().join("desktop")),
            vec![FOLDER_TEMPLATE_FILE]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_copy_takes_the_first_free_name() {
        let (root, dir, package) = to_copy("copy-names", &[]);
        assert_eq!(dir.free_name("v-rising"), "v-rising");
        let copy = |yaml: &str| {
            dir.copy_from(&package, &Texts::alone(yaml), "v-rising")
                .unwrap()
        };
        assert_eq!(copy("x: 1\n"), "v-rising/");

        // A file takes the name too, and so does a folder that is no template.
        std::fs::write(dir.root().join("v-rising 2.yaml"), "file: 1\n").unwrap();
        std::fs::create_dir_all(dir.root().join("v-rising 3/kept")).unwrap();
        assert_eq!(dir.free_name("v-rising"), "v-rising 4");
        assert_eq!(copy("x: 4\n"), "v-rising 4/");
        assert_eq!(copy("x: 5\n"), "v-rising 5/");

        // None of those that were there was written over.
        for (name, yaml) in [
            ("v-rising/", "x: 1\n"),
            ("v-rising 2.yaml", "file: 1\n"),
            ("v-rising 4/", "x: 4\n"),
            ("v-rising 5/", "x: 5\n"),
        ] {
            assert_eq!(dir.read(name).unwrap().yaml, yaml, "{name}");
        }
        assert_eq!(names_in(&dir.root().join("v-rising 3")), vec!["kept"]);
        assert_eq!(names_in(dir.root()).len(), 5);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_half_made_copy_is_not_listed() {
        let icon = png(1, 1);
        let (root, dir, package) = to_copy("half-copy", &[("a.png", &icon), ("z.png", &icon)]);
        let held = root.join("t").join("z.png");
        let copy = || dir.copy_from(&package, &Texts::alone("x: 2\n"), "v-rising");

        // One of its images cannot be read.
        #[cfg(unix)]
        let failed = {
            use std::os::unix::fs::PermissionsExt;
            let allow = |mode| {
                std::fs::set_permissions(&held, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            allow(0o000);
            let failed = copy();
            allow(0o644);
            failed
        };
        #[cfg(windows)]
        let failed = {
            use std::os::windows::fs::OpenOptionsExt;
            let _held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&held)
                .unwrap();
            copy()
        };

        assert!(failed.is_err(), "{failed:?}");
        assert!(dir.list().unwrap().is_empty());
        assert!(names_in(dir.root()).is_empty(), "nothing is left of it");

        // Its name is still free, and the next one is whole.
        assert_eq!(copy().unwrap(), "v-rising/");
        assert_eq!(
            names_in(&dir.root().join("v-rising")),
            vec!["a.png", FOLDER_TEMPLATE_FILE, "z.png"]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_long_or_odd_name_is_listed() {
        let (root, dir, package) = to_copy("odd-names", &[]);
        let copy = |base: &str| {
            let name = dir
                .copy_from(&package, &Texts::alone("x: 2\n"), base)
                .unwrap();
            assert!(
                dir.list().unwrap().contains(&name),
                "`{base}` gave `{name}`, which is not in the list"
            );
            assert_eq!(dir.read(&name).unwrap().yaml, "x: 2\n", "`{base}`");
            name
        };

        // Cut so that there is room for the number.
        let long = "a".repeat(80);
        assert_eq!(copy(&long), format!("{}/", "a".repeat(56)));
        assert_eq!(copy(&long), format!("{} 2/", "a".repeat(56)));

        assert_eq!(copy("  ~My: Deck/2!"), "My Deck2/");
        assert_eq!(copy("--_x.y"), "x.y/");
        assert_eq!(dir.free_name("  ~My: Deck/2!"), "My Deck2 2");
        // Nothing left of it, the ending of a file, a dot at the end, and a cut
        // that ends in a space, which Windows would drop.
        let spaced = format!("{} b", "c".repeat(55));
        for base in ["¡¿?", "", "old.yaml", "deck.", spaced.as_str()] {
            copy(base);
        }
        assert_eq!(names_in(dir.root()).len(), 9);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_given_name_is_one_windows_keeps() {
        // Windows takes the dots and the spaces at the end of a name away.
        let long = format!("{} tail", "a".repeat(55));
        for (name, given) in [
            ("v-rising", "v-rising"),
            ("Raid. ", "Raid"),
            (long.as_str(), &long[..55]),
            ("ñ «Níebla» 2", "Nebla 2"),
            ("mine.yaml", "mine"),
            ("mine. .yaml", "mine"),
            ("¿?", ""),
        ] {
            assert_eq!(folder_name(name), given, "{name}");
        }
    }

    #[test]
    fn what_a_copy_left_half_way_is_taken_away() {
        let (root, dir) = two_templates("copy-left");
        let left = root.join(".c.copying");
        std::fs::create_dir(&left).unwrap();
        std::fs::write(left.join(FOLDER_TEMPLATE_FILE), "old: 1\n").unwrap();
        std::fs::write(left.join("old.png"), [1]).unwrap();
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml"]);

        let package = TemplatePackage::single_file("c: 1\n");
        assert_eq!(
            dir.copy_from(&package, &Texts::alone("c: 2\n"), "c")
                .unwrap(),
            "c/"
        );

        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml", "c"]);
        assert_eq!(names_in(&root.join("c")), vec![FOLDER_TEMPLATE_FILE]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn write_does_not_take_the_place_of_a_link() {
        let (root, dir) = two_templates("write-link");
        std::os::unix::fs::symlink(root.join("a.yaml"), root.join("link.yaml")).unwrap();
        let before = dir.read("a.yaml").unwrap().yaml;

        assert_eq!(
            dir.write("link.yaml", "x: 1\n"),
            Err(not_a_template("link.yaml"))
        );

        assert_eq!(dir.read("a.yaml").unwrap().yaml, before);
        let link = std::fs::symlink_metadata(root.join("link.yaml")).unwrap();
        assert!(link.file_type().is_symlink());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn write_leaves_a_read_only_file() {
        let (root, dir) = two_templates("write-read-only");
        let file = root.join("a.yaml");
        let before = dir.read("a.yaml").unwrap().yaml;
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();

        let error = dir.write("a.yaml", "x: 1\n").unwrap_err().to_string();

        assert!(error.contains("read-only"), "{error}");
        assert_eq!(dir.read("a.yaml").unwrap().yaml, before);
        std::fs::set_permissions(&file, writable).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_reserved_name_gets_a_number_before_its_dot() {
        for (name, n, expected) in [
            ("con", 2, "con 2"),
            ("NUL.x", 2, "NUL 2.x"),
            ("NUL.x.y", 3, "NUL 3.x.y"),
            ("com1", 2, "com1 2"),
            ("raid", 10, "raid 10"),
        ] {
            assert_eq!(numbered(name, n), expected);
        }

        let root = temp_root("reserved");
        std::fs::create_dir_all(root.join("raid")).unwrap();
        std::fs::write(root.join("mist.yaml"), "a: 1\n").unwrap();
        let dir = TemplateDir::new(root.clone());
        let digits = 0..10;
        let ports = digits.flat_map(|n| [format!("COM{n}"), format!("LPT{n}")]);
        let reserved = ["CON", "PRN", "AUX", "NUL"].map(str::to_string);
        for name in reserved.into_iter().chain(ports) {
            let with_an_extension = format!("{name}.x");
            for name in [name.to_lowercase(), name, with_an_extension] {
                assert!(!dir.is_free(&name), "{name}");
                assert!(dir.is_free(&numbered(&name, 2)), "{name} with a number");
                // The folder it gets is one Windows can make.
                assert_eq!(dir.free_name(&name), numbered(&name, 2), "{name}");
            }
        }
        // They only look like them.
        for name in ["CONS", "COM", "COM10", "LPT", "NULL.x", "x.NUL", "raid 2"] {
            assert!(dir.is_free(name), "{name}");
        }
        // Taken by a folder, with a template or not, and by a file.
        assert!(!dir.is_free("raid"));
        assert!(!dir.is_free("mist"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_name_without_latin_letters_gets_a_folder() {
        let root = temp_root("not-latin");
        let dir = TemplateDir::new(root.clone());
        let package = TemplatePackage::single_file("a: 1\n");
        for expected in ["template/", "template 2/", "template 3/"] {
            assert_eq!(
                dir.copy_from(&package, &Texts::alone("a: 1\n"), "霧の谷"),
                Ok(expected.into())
            );
        }
        assert_eq!(
            dir.list().unwrap(),
            ["template 2/", "template 3/", "template/"]
        );
        // What it has of them is kept.
        assert_eq!(dir.free_name("Туман Mist"), "Mist");
        let _ = std::fs::remove_dir_all(root);
    }

    // --- A template that is deleted ---

    /// `t/`, with a picture in it and another in a folder of its own, beside
    /// `a.yaml` and `b.yaml`: the folder of the test, the templates and `t`.
    fn to_delete(test: &str) -> (PathBuf, TemplateDir, PathBuf) {
        let base = temp_root(test);
        let root = base.join("templates");
        let folder = root.join("t");
        std::fs::create_dir_all(folder.join("img")).unwrap();
        for (path, bytes) in [
            ("a.yaml", b"a: 1\n" as &[u8]),
            ("b.yaml", b"b: 1\n"),
            ("t/template.yaml", b"t: 1\n"),
            ("t/mist.svg", SVG),
            ("t/img/wolf.svg", SVG),
        ] {
            std::fs::write(root.join(path), bytes).unwrap();
        }
        (base, TemplateDir::new(root), folder)
    }

    /// `t/` is as [`to_delete`] made it, and so are the others.
    fn assert_whole(dir: &TemplateDir, folder: &Path) {
        assert_eq!(names_in(folder), vec!["img", "mist.svg", "template.yaml"]);
        assert_eq!(dir.read("t/").unwrap().yaml, "t: 1\n");
        for picture in ["mist.svg", "img/wolf.svg"] {
            assert_eq!(std::fs::read(folder.join(picture)).unwrap(), SVG);
        }
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml", "t/"]);
        assert_eq!(names_in(dir.root()), vec!["a.yaml", "b.yaml", "t"]);
    }

    #[test]
    fn where_a_template_is() {
        let (base, dir, folder) = to_delete("path-of");
        assert_eq!(dir.path_of("t/"), Ok(folder.clone()));
        assert_eq!(dir.path_of("a.yaml"), Ok(dir.root().join("a.yaml")));

        std::fs::create_dir(dir.root().join("empty")).unwrap();
        std::fs::write(dir.root().join("notes.txt"), "mine").unwrap();
        // The folder of the templates itself and what is out of it, never.
        for name in [
            "",
            "/",
            ".",
            "./",
            "..",
            "../",
            "../templates/",
            "t",
            "t/img/",
            "t/mist.svg",
            "a",
            "a/",
            "gone.yaml",
            "gone/",
            "empty/",
            "notes.txt",
            "C:a.yaml",
        ] {
            assert!(dir.path_of(name).is_err(), "{name:?}");
            assert!(dir.remove(name).is_err(), "{name:?}");
        }
        assert_eq!(
            names_in(dir.root()),
            vec!["a.yaml", "b.yaml", "empty", "notes.txt", "t"]
        );
        std::fs::remove_dir(dir.root().join("empty")).unwrap();
        std::fs::remove_file(dir.root().join("notes.txt")).unwrap();
        assert_whole(&dir, &folder);
        let _ = std::fs::remove_dir_all(base);
    }

    /// Windows takes them away from the end of a name: `t./` would be `t/`, which is
    /// another one. Made by another system, or by a program that does not go through
    /// it, there can be one.
    #[test]
    fn a_name_that_windows_would_shorten_is_not_a_place() {
        let (base, dir, folder) = to_delete("path-of-end");
        #[cfg(not(windows))]
        for name in ["t.", "t ", "t. .", "t..."] {
            std::fs::create_dir(dir.root().join(name)).unwrap();
            let file = dir.root().join(name).join(FOLDER_TEMPLATE_FILE);
            std::fs::write(file, "t: 2\n").unwrap();
        }
        let before = names_in(dir.root());
        for name in ["t./", "t /", "t. ./", "t.../"] {
            let refused = Err(not_a_template(name));
            assert_eq!(dir.path_of(name), refused, "{name:?}");
            assert_eq!(dir.remove(name), refused.map(drop), "{name:?}");
        }
        assert_eq!(names_in(dir.root()), before);
        // In the middle they are of the name.
        for name in ["t. x", "t.x", "t x"] {
            std::fs::create_dir(dir.root().join(name)).unwrap();
            let file = dir.root().join(name).join(FOLDER_TEMPLATE_FILE);
            std::fs::write(file, "t: 3\n").unwrap();
            let there = Ok(dir.root().join(name));
            assert_eq!(dir.path_of(&format!("{name}/")), there);
        }
        assert_eq!(dir.path_of("t/"), Ok(folder));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn what_is_removed_is_gone_with_all_it_had() {
        let (base, dir, _) = to_delete("remove");
        // One a Plinth that ended half way left is in the way of nobody.
        for left in [".t.deleting", ".a.deleting", ".a.yaml.deleting"] {
            let left = dir.root().join(left);
            std::fs::create_dir(&left).unwrap();
            std::fs::write(left.join("old.svg"), SVG).unwrap();
        }
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml", "t/"]);

        assert_eq!(dir.remove("t/"), Ok(()));
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml"]);
        assert!(!is_there(&dir.root().join(".t.deleting")));
        assert_eq!(dir.remove("a.yaml"), Ok(()));
        assert_eq!(dir.list().unwrap(), vec!["b.yaml"]);
        assert_eq!(dir.read("b.yaml").unwrap().yaml, "b: 1\n");
        // Again, there is none.
        assert!(dir.remove("t/").is_err());
        assert!(dir.remove("a.yaml").is_err());
        assert_eq!(names_in(&base), vec!["templates"]);
        let _ = std::fs::remove_dir_all(base);
    }

    /// A link to the folder `to`, of the kind anybody can make.
    #[cfg(any(unix, windows))]
    fn link_folder(to: &Path, link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, link).unwrap();
        #[cfg(windows)]
        {
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .args([link, to])
                .status()
                .unwrap();
            assert!(made.success(), "mklink /J failed");
        }
    }

    #[test]
    fn a_link_is_not_followed() {
        let (base, dir, folder) = to_delete("remove-link");
        let outside = base.join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join(FOLDER_TEMPLATE_FILE), "o: 1\n").unwrap();
        std::fs::write(outside.join("wolf.svg"), SVG).unwrap();
        let is_outside_whole = || {
            assert_eq!(names_in(&outside), vec![FOLDER_TEMPLATE_FILE, "wolf.svg"]);
            assert_eq!(std::fs::read(outside.join("wolf.svg")).unwrap(), SVG);
        };

        // One that is a link is no template: neither it nor where it leads goes.
        let link = dir.root().join("link");
        link_folder(&outside, &link);
        assert!(dir.path_of("link/").is_err());
        assert!(dir.remove("link/").is_err());
        assert!(is_there(&link));
        is_outside_whole();
        #[cfg(unix)]
        {
            let file = dir.root().join("link.yaml");
            std::os::unix::fs::symlink(dir.root().join("a.yaml"), &file).unwrap();
            assert!(dir.path_of("link.yaml").is_err());
            assert!(dir.remove("link.yaml").is_err());
            assert!(is_there(&file));
            assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 1\n");
        }

        // One in a template goes with it, and what it leads to stays.
        link_folder(&outside, &folder.join("linked"));
        assert_eq!(dir.path_of("t/"), Ok(folder.clone()));
        assert_eq!(dir.remove("t/"), Ok(()));
        assert!(!is_there(&folder));
        assert!(!is_there(&dir.root().join(".t.deleting")));
        is_outside_whole();
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn one_that_cannot_be_moved_stays_whole() {
        let (base, dir, folder) = to_delete("remove-held");

        // The folder of the templates does not let a name in it change, though
        // what is inside `t` could go.
        #[cfg(unix)]
        let failed = {
            use std::os::unix::fs::PermissionsExt;
            let allow = |mode| {
                let mode = std::fs::Permissions::from_mode(mode);
                std::fs::set_permissions(dir.root(), mode).unwrap();
            };
            allow(0o555);
            let failed = [dir.remove("t/"), dir.remove("a.yaml")];
            allow(0o755);
            failed
        };
        // Another program has one of its pictures open, and the other template.
        #[cfg(windows)]
        let failed = {
            use std::os::windows::fs::OpenOptionsExt;
            let hold = |path: PathBuf| {
                let mut open = std::fs::OpenOptions::new();
                open.read(true).share_mode(0).open(path).unwrap()
            };
            let _held = [folder.join("img/wolf.svg"), dir.root().join("a.yaml")].map(hold);
            [dir.remove("t/"), dir.remove("a.yaml")]
        };

        for failed in failed {
            assert!(
                matches!(failed, Err(TemplateError::Read(ReadProblem::System { .. }))),
                "{failed:?}"
            );
        }
        assert_whole(&dir, &folder);
        assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 1\n");
        // Let go, it can be deleted.
        assert_eq!(dir.remove("t/"), Ok(()));
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml"]);
        let _ = std::fs::remove_dir_all(base);
    }

    /// Whoever is told it failed has it whole: once some of it is gone, it is
    /// deleted, even if something of it could not be.
    #[cfg(unix)]
    #[test]
    fn one_told_as_left_is_whole() {
        use std::os::unix::fs::PermissionsExt;
        let (base, dir, folder) = to_delete("remove-half");
        let allow = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // It can take another name, but what is in `img` cannot go.
        allow(&folder.join("img"), 0o555);
        let removed = dir.remove("t/");
        for at in [&folder, &dir.root().join(".t.deleting")] {
            if is_there(&at.join("img")) {
                allow(&at.join("img"), 0o755);
            }
        }
        match removed {
            Ok(()) => assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml"]),
            Err(_) => assert_whole(&dir, &folder),
        }
        let _ = std::fs::remove_dir_all(base);
    }

    /// What could not be deleted is in the way of nobody, and goes the next time.
    #[cfg(unix)]
    #[test]
    fn what_was_left_goes_the_next_time() {
        use std::os::unix::fs::PermissionsExt;
        let (base, dir, folder) = to_delete("remove-left");
        let allow = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(&folder.join("img"), 0o555);
        assert_eq!(dir.remove("t/"), Ok(()));
        let left = dir.root().join(".t.deleting");
        assert!(is_there(&left.join("img/wolf.svg")));
        assert_eq!(dir.list().unwrap(), vec!["a.yaml", "b.yaml"]);
        for name in [".t.deleting/", ".t.deleting", "t/"] {
            assert!(dir.read(name).is_err() && dir.path_of(name).is_err());
        }

        // Another one called as it was is deleted all the same.
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join(FOLDER_TEMPLATE_FILE), "t: 2\n").unwrap();
        assert_eq!(dir.remove("t/"), Ok(()));
        assert_eq!(
            names_in(dir.root()),
            vec![".t.deleting", "a.yaml", "b.yaml"]
        );

        allow(&left.join("img"), 0o755);
        // What only looks like it is of the user, and so is what a link leads to.
        let outside = base.join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("wolf.svg"), SVG).unwrap();
        link_folder(&outside, &dir.root().join(".link.deleting"));
        std::fs::write(dir.root().join("my.deleting"), "mine").unwrap();
        std::fs::write(dir.root().join(".deleting.txt"), "mine").unwrap();
        dir.clear_deleted();
        assert_eq!(
            names_in(dir.root()),
            vec![
                ".deleting.txt",
                ".link.deleting",
                "a.yaml",
                "b.yaml",
                "my.deleting"
            ]
        );
        assert_eq!(names_in(&outside), vec!["wolf.svg"]);
        let _ = std::fs::remove_dir_all(base);
    }

    // --- With images that are new ---

    type Pictures = BTreeMap<ImagePath, Arc<[u8]>>;

    fn pictures(all: &[(&str, &[u8])]) -> Pictures {
        all.iter()
            .map(|(path, bytes)| (image(path), Arc::from(*bytes)))
            .collect()
    }

    /// Every file and every folder below `folder`, by its path, with what it has.
    fn whole(folder: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut all = BTreeMap::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            if kind.is_dir() {
                all.extend(whole(&path));
                all.insert(path, None);
            } else if kind.is_file() {
                all.insert(path.clone(), Some(std::fs::read(&path).unwrap()));
            }
        }
        all
    }

    /// Its files, without the folders: one that is left empty is no loss.
    fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let all = whole(folder).into_iter();
        all.filter_map(|(path, bytes)| Some((path, bytes?)))
            .collect()
    }

    /// Two that are new, one after the other.
    const NEW: [(&str, &[u8]); 2] = [("images/a.png", b"new a"), ("images/b.svg", SVG)];

    #[test]
    fn the_new_ones_are_read_over_those_of_the_folder() {
        let (root, folder) = template_folder("over", &[("x.png", b"old x"), ("y.png", b"old y")]);
        let folder = TemplateAssets::Folder(folder);
        let both = folder
            .clone()
            .with_new(pictures(&[("x.png", b"new x"), ("images/a.png", b"new a")]));
        for (path, bytes) in [
            ("x.png", &b"new x"[..]),
            ("images/a.png", b"new a"),
            ("y.png", b"old y"),
        ] {
            assert_eq!(both.read(&image(path), 5).unwrap(), bytes, "{path}");
            // The most that is read is the same for all of them.
            let why = both.read(&image(path), 4).unwrap_err();
            let too_large = ImageProblem::TooLarge {
                path: path.into(),
                bytes: 5,
                max: 4,
            };
            assert_eq!(why, TemplateError::Image(too_large), "{path}");
        }
        assert!(both.read(&image("z.png"), 5).is_err());
        // None of it is written.
        assert_eq!(names_in(&root.join("t")).len(), 3);
        // Without any they are the same as they were.
        assert_eq!(folder.clone().with_new(Pictures::new()), folder);
        let none = TemplateAssets::None;
        assert_eq!(none.clone().with_new(Pictures::new()), none);
        // A template of a single file can be judged with them before it is a folder.
        let alone = none.with_new(pictures(&NEW));
        assert_eq!(alone.read(&image("images/a.png"), 5).unwrap(), b"new a");
        assert!(alone.read(&image("x.png"), 5).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_new_ones_are_written_with_the_yaml() {
        let (root, folder) = template_folder("write-new", &[("images/old.png", b"old")]);
        let dir = TemplateDir::new(root.clone());
        let mut wanted = files(&folder);
        dir.write_with("t/", "x: 2\n", &pictures(&NEW)).unwrap();
        wanted.insert(folder.join(FOLDER_TEMPLATE_FILE), b"x: 2\n".to_vec());
        for (path, bytes) in NEW {
            wanted.insert(folder.join(path), bytes.to_vec());
        }
        // Nothing of what they were made with is left.
        assert_eq!(files(&folder), wanted);
        // Without any it is a write like the others, of a file alone too.
        dir.write_with("t/", "x: 3\n", &Pictures::new()).unwrap();
        assert_eq!(dir.read("t/").unwrap().yaml, "x: 3\n");
        std::fs::write(root.join("a.yaml"), "a: 1\n").unwrap();
        dir.write_with("a.yaml", "a: 2\n", &Pictures::new())
            .unwrap();
        assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 2\n");
        // But that one has no place for images.
        let before = whole(&root);
        assert!(dir.write_with("a.yaml", "a: 3\n", &pictures(&NEW)).is_err());
        assert_eq!(whole(&root), before);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_yaml_that_cannot_be_written_takes_its_pictures_away() {
        let (root, folder) = template_folder("yaml-fails", &[("images/old.png", b"old")]);
        let dir = TemplateDir::new(root.clone());
        let before = files(&root);
        let file = folder.join(FOLDER_TEMPLATE_FILE);
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();

        let why = dir.write_with("t/", "x: 2\n", &pictures(&NEW));

        std::fs::set_permissions(&file, writable).unwrap();
        assert!(why.is_err());
        // Only they: the one that was there stays, with the text there was.
        assert_eq!(files(&root), before);
        // And nothing is in the way of the next one.
        dir.write_with("t/", "x: 2\n", &pictures(&NEW)).unwrap();
        assert_eq!(files(&root).len(), 4);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Between looking for a name and writing it, somebody else may take it.
    #[test]
    fn a_new_one_never_goes_over_a_file_that_is_there() {
        for taken in ["images/a.png", "images/b.svg"] {
            let (root, _) = template_folder("taken", &[(taken, b"of the user")]);
            let dir = TemplateDir::new(root.clone());
            let before = files(&root);
            let why = dir.write_with("t/", "x: 2\n", &pictures(&NEW));
            assert!(why.is_err(), "{taken}");
            assert_eq!(files(&root), before, "{taken}");
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// Two images of which only the first one can be written, in any system: it
    /// would have to be a folder for the second.
    const HALF: [(&str, &[u8]); 2] = [("images/a.png", b"new a"), ("images/a.png/b.png", b"b")];

    #[test]
    fn pictures_that_fail_half_way_leave_nothing() {
        let (root, _) = template_folder("half-pictures", &[("images/old.png", b"old")]);
        let dir = TemplateDir::new(root.clone());
        let before = files(&root);
        assert!(dir.write_with("t/", "x: 2\n", &pictures(&HALF)).is_err());
        assert_eq!(files(&root), before);
        let _ = std::fs::remove_dir_all(root);

        // What is called `images` is no folder.
        let (root, _) = template_folder("half-no-folder", &[]);
        std::fs::write(root.join("t/images"), "of the user").unwrap();
        let dir = TemplateDir::new(root.clone());
        let before = files(&root);
        assert!(dir.write_with("t/", "x: 2\n", &pictures(&NEW)).is_err());
        assert_eq!(files(&root), before);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_of_pictures_that_is_a_link_is_refused() {
        let (root, folder) = template_folder("linked-images", &[]);
        let outside = root.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("kept.png"), b"kept").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, folder.join("images")).unwrap();
        #[cfg(windows)]
        {
            // `mklink /J` makes a junction without any privilege.
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(folder.join("images"))
                .arg(&outside)
                .status()
                .unwrap();
            assert!(status.success(), "mklink /J failed");
        }
        let dir = TemplateDir::new(root.clone());

        assert!(dir.write_with("t/", "x: 2\n", &pictures(&NEW)).is_err());

        assert_eq!(names_in(&outside), vec!["kept.png"]);
        assert_eq!(dir.read("t/").unwrap().yaml, "x: 1\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_copy_brings_the_new_ones_too() {
        let (root, dir, package) = to_copy("copy-new", &[("img/b.svg", SVG)]);
        for (base, assets) in [
            ("folder", package.assets.clone()),
            ("alone", TemplateAssets::None),
        ] {
            let has_b = assets != TemplateAssets::None;
            let package = TemplatePackage {
                yaml: package.yaml.clone(),
                assets: assets.with_new(pictures(&NEW)),
            };
            let name = dir
                .copy_from(&package, &Texts::alone("x: 2\n"), base)
                .unwrap();
            let copy = dir.read(&name).unwrap().assets;
            for (path, bytes) in NEW {
                assert_eq!(copy.read(&image(path), 1 << 20).unwrap(), bytes, "{base}");
            }
            let old = copy.read(&image("img/b.svg"), 1 << 20);
            assert_eq!(old.is_ok(), has_b, "{base}");
        }
        assert!(
            !root.join("t/images").exists(),
            "the first one is as it was"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    // --- From a file alone to a folder ---

    #[test]
    fn the_folder_has_the_name_of_the_file() {
        let (root, dir) = two_templates("into-folder");
        assert_eq!(dir.folder_for("a.yaml"), "a");
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"], "nothing is made");

        let name = dir
            .into_folder("a.yaml", &Texts::alone("a: 2\n"), &pictures(&NEW))
            .unwrap();

        assert_eq!(name, "a/");
        let made = dir.read("a/").unwrap();
        assert_eq!(made.yaml, "a: 2\n");
        for (path, bytes) in NEW {
            assert_eq!(made.assets.read(&image(path), 1 << 20).unwrap(), bytes);
        }
        assert_eq!(
            names_in(&root.join("a")),
            vec!["images", FOLDER_TEMPLATE_FILE]
        );
        assert_eq!(names_in(&root.join("a/images")), vec!["a.png", "b.svg"]);
        // The file goes last, and not here.
        assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 1\n");
        assert_eq!(names_in(&root), vec!["a", "a.yaml", "b.yaml"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_name_with_accents_is_told_as_it_ends_up() {
        let root = temp_root("folder-accents");
        std::fs::create_dir_all(&root).unwrap();
        let dir = TemplateDir::new(root.clone());
        for (file, folder) in [
            ("Níebla ñ.yaml", "Nebla"),
            ("v-rising 2.yaml", "v-rising 2"),
            ("日本.yaml", "template"),
            ("boss .yaml", "boss"),
        ] {
            std::fs::write(root.join(file), "x: 1\n").unwrap();
            assert_eq!(dir.folder_for(file), folder, "{file}");
            let name = dir
                .into_folder(file, &Texts::alone("x: 2\n"), &pictures(&NEW))
                .unwrap();
            assert_eq!(name, format!("{folder}/"), "{file}");
            assert!(dir.list().unwrap().contains(&name), "{file}");
        }
        // One that ends up with the name of another file is not that one.
        std::fs::write(root.join("raid.yaml"), "x: 1\n").unwrap();
        std::fs::write(root.join("ñraid.yaml"), "x: 1\n").unwrap();
        assert_eq!(dir.folder_for("ñraid.yaml"), "raid 2");
        assert_eq!(dir.folder_for("raid.yaml"), "raid");
        let _ = std::fs::remove_dir_all(root);
    }

    /// Windows cannot make a folder with a name it keeps, and `NUL.x 2` is still
    /// one of them.
    #[test]
    fn a_file_with_a_reserved_name_gets_a_folder_windows_can_make() {
        let root = temp_root("folder-reserved");
        let dir = TemplateDir::new(root.clone());
        for (file, folder) in [
            ("ñcon.yaml", "con 2"),
            ("ñNUL.x.yaml", "NUL 2.x"),
            ("raid.x.yaml", "raid.x"),
        ] {
            assert_eq!(dir.folder_for(file), folder, "{file}");
        }
        std::fs::create_dir_all(root.join("raid.x")).unwrap();
        assert_eq!(dir.folder_for("raid.x.yaml"), "raid 2.x");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_with_that_name_is_not_touched() {
        let (root, dir) = two_templates("folder-taken");
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("a/notes.txt"), "of the user").unwrap();
        assert_eq!(dir.folder_for("a.yaml"), "a 2");
        // Nor is another template of that name, whatever it is.
        std::fs::write(root.join("a 2.yaml"), "x: 1\n").unwrap();
        assert_eq!(dir.folder_for("a.yaml"), "a 3");
        let before = files(&root);

        let name = dir
            .into_folder("a.yaml", &Texts::alone("a: 2\n"), &pictures(&NEW))
            .unwrap();

        assert_eq!(name, "a 3/");
        let mut after = files(&root);
        after.retain(|path, _| !path.starts_with(root.join("a 3")));
        assert_eq!(after, before);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_made_half_way_leaves_nothing() {
        let (root, dir) = two_templates("half-folder");
        // One a Plinth that ended half way left.
        std::fs::create_dir_all(root.join(".a.copying/images")).unwrap();
        std::fs::write(root.join(".a.copying/images/left.png"), b"left").unwrap();

        assert!(dir
            .into_folder("a.yaml", &Texts::alone("a: 2\n"), &pictures(&HALF))
            .is_err());

        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"]);
        assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 1\n");
        // The next one is whole, and has nothing of those.
        std::fs::create_dir_all(root.join(".a.copying/images")).unwrap();
        std::fs::write(root.join(".a.copying/images/left.png"), b"left").unwrap();
        assert_eq!(
            dir.into_folder("a.yaml", &Texts::alone("a: 2\n"), &pictures(&NEW)),
            Ok("a/".to_string())
        );
        assert_eq!(names_in(&root), vec!["a", "a.yaml", "b.yaml"]);
        assert_eq!(names_in(&root.join("a/images")), vec!["a.png", "b.svg"]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// It would not be taken away at the end, so nothing is begun.
    #[test]
    fn a_file_only_to_be_read_does_not_become_a_folder() {
        let (root, dir) = two_templates("folder-locked");
        let file = root.join("a.yaml");
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();
        let made = dir.into_folder("a.yaml", &Texts::alone("a: 2\n"), &pictures(&NEW));
        let gone = dir.remove_file("a.yaml", "a: 1\n");
        std::fs::set_permissions(&file, writable).unwrap();
        assert!(made.is_err());
        assert!(gone.is_err());
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"]);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What is written apart does not go through a link somebody left there.
    #[cfg(unix)]
    #[test]
    fn no_link_is_followed_to_write_an_image() {
        let (root, folder) = template_folder("linked-apart", &[("images/old.png", b"old")]);
        let outside = root.join("outside.txt");
        std::fs::write(&outside, "of the user").unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("images/.a.png.new")).unwrap();
        // One that leads nowhere is there too.
        let nowhere = folder.join("images/b.svg");
        std::os::unix::fs::symlink(root.join("nowhere"), &nowhere).unwrap();
        let dir = TemplateDir::new(root.clone());

        assert!(dir.write_with("t/", "x: 2\n", &pictures(&NEW)).is_err());
        assert!(!folder.join("images/a.png").exists());
        assert!(!root.join("nowhere").exists());
        std::fs::remove_file(&nowhere).unwrap();
        dir.write_with("t/", "x: 2\n", &pictures(&NEW)).unwrap();

        assert_eq!(std::fs::read(&outside).unwrap(), b"of the user");
        assert_eq!(
            names_in(&folder.join("images")),
            vec!["a.png", "b.svg", "old.png"]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn one_changed_outside_is_not_taken_away() {
        let (root, dir) = two_templates("remove-changed");
        assert!(dir.remove_file("a.yaml", "a: 0\n").is_err());
        assert_eq!(dir.read("a.yaml").unwrap().yaml, "a: 1\n");
        // Not even by the end of a line.
        assert!(dir.remove_file("a.yaml", "a: 1\r\n").is_err());
        assert_eq!(names_in(&root), vec!["a.yaml", "b.yaml"]);

        dir.remove_file("a.yaml", "a: 1\n").unwrap();
        assert_eq!(names_in(&root), vec!["b.yaml"], "only that one");
        assert!(dir.remove_file("a.yaml", "a: 1\n").is_err(), "it is gone");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_a_template_of_a_file_is_taken_away() {
        let base = temp_root("remove-paths");
        let root = base.join("templates");
        std::fs::create_dir_all(root.join("t")).unwrap();
        for file in ["out.yaml", "templates/x.txt", "templates/t/template.yaml"] {
            std::fs::write(base.join(file), "x: 1\n").unwrap();
        }
        let dir = TemplateDir::new(root.clone());
        let before = whole(&base);
        for name in ["../out.yaml", "x.txt", "t/", "t/template.yaml", "t", ""] {
            assert!(dir.remove_file(name, "x: 1\n").is_err(), "`{name}`");
        }
        assert_eq!(whole(&base), before);
        // A link would go, and what it leads to is what says so.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("out.yaml"), root.join("link.yaml")).unwrap();
            assert!(dir.remove_file("link.yaml", "x: 1\n").is_err());
            assert!(std::fs::symlink_metadata(root.join("link.yaml")).is_ok());
        }
        let _ = std::fs::remove_dir_all(base);
    }
}
