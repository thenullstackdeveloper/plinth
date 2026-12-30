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
//! change there and save, where only what they changed is another. It takes out
//! of it only a template they delete there: to the Recycle Bin or, if it cannot
//! go there and they say so, for good. That one is first called `.x.deleting`,
//! a name no template has, and what could not be deleted of it is tried again
//! with the next one. A template
//! is a plain `.yaml` file of the folder (`x.yaml`) or a folder of its own
//! with a `template.yaml` inside (`x/`); only a folder can bring images.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};

use plinth_application::{ImageProblem, ReadProblem, TemplateError};
use plinth_domain::ImagePath;

use crate::data_dir::DataDir;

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
}

/// Where a template's images are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateAssets {
    /// A single-file template: it cannot reference images.
    None,
    /// A template folder: its images are files below it.
    Folder(PathBuf),
}

impl TemplateAssets {
    /// Reads the image at `path`, at most `max_bytes` long. Before opening
    /// it: no part of the path below the template's folder is a symbolic
    /// link (or a junction, on Windows), the canonical path stays inside the
    /// canonical folder, and it is a regular file no longer than
    /// `max_bytes`. The read itself stops past `max_bytes`, so a file that
    /// grows after the check is still refused.
    pub fn read(&self, path: &ImagePath, max_bytes: u64) -> Result<Vec<u8>, TemplateError> {
        let TemplateAssets::Folder(root) = self else {
            return Err(TemplateError::Image(ImageProblem::SingleFile));
        };
        let shown = || path.as_str().to_string();
        let leaves = || TemplateError::Image(ImageProblem::LeavesTheFolder { path: shown() });
        let unreadable = |e: std::io::Error| {
            TemplateError::Image(ImageProblem::Unreadable {
                path: shown(),
                detail: e.to_string(),
            })
        };

        let mut full = root.clone();
        for part in path.parts() {
            full.push(part);
            let meta = std::fs::symlink_metadata(&full).map_err(unreadable)?;
            if meta.file_type().is_symlink() {
                return Err(leaves());
            }
        }
        let canonical_root = root.canonicalize().map_err(unreadable)?;
        let canonical = full.canonicalize().map_err(unreadable)?;
        if !canonical.starts_with(&canonical_root) {
            return Err(leaves());
        }
        let meta = std::fs::metadata(&canonical).map_err(unreadable)?;
        if !meta.is_file() {
            return Err(TemplateError::Image(ImageProblem::NotARegularFile {
                path: shown(),
            }));
        }
        if meta.len() > max_bytes {
            return Err(TemplateError::Image(ImageProblem::TooLarge {
                path: shown(),
                bytes: meta.len(),
                max: max_bytes,
            }));
        }
        let file = std::fs::File::open(&canonical).map_err(unreadable)?;
        read_capped(file, max_bytes).map_err(|error| match error {
            CappedError::System(e) => unreadable(e),
            CappedError::TooLong { max } => {
                TemplateError::Image(ImageProblem::Grew { path: shown(), max })
            }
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

pub struct TemplateDir {
    root: PathBuf,
}

impl TemplateDir {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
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

    /// Writes `yaml` as the template `name`, by the name `list` gives it, which
    /// has to be there. It is written apart and then takes its place, so a
    /// write that stops half way leaves the one there was.
    pub fn write(&self, name: &str, yaml: &str) -> Result<(), TemplateError> {
        // Reading it first refuses what is not a template.
        self.read(name)?;
        let file = match name.strip_suffix('/') {
            Some(folder) => self.root.join(folder).join(FOLDER_TEMPLATE_FILE),
            None => self.root.join(name),
        };
        let meta = std::fs::symlink_metadata(&file).map_err(|e| io_err(&file, e))?;
        // A link would give its place to a file, and what it leads to would stay.
        if !meta.is_file() {
            return Err(not_a_template(name));
        }
        // Whoever marked it so does not want it changed, and a file that takes
        // its place would not ask.
        if meta.permissions().readonly() {
            let why = std::io::Error::other("it is read-only");
            return Err(io_err(&file, why));
        }
        let apart = file.with_extension("yaml.new");
        std::fs::write(&apart, yaml)
            .and_then(|()| std::fs::rename(&apart, &file))
            .map_err(|e| {
                let _ = std::fs::remove_file(&apart);
                io_err(&file, e)
            })
    }

    /// Where the template `name` is, by the name `list` gives it: its file or
    /// its folder. A link, and what is not a template, is refused.
    pub fn path_of(&self, name: &str) -> Result<PathBuf, TemplateError> {
        let folder = name.strip_suffix('/');
        let path = match folder {
            Some(folder) if is_folder_name(folder) => self.root.join(folder),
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
        !is_reserved(name)
            && !is_there(&self.root.join(name))
            && !is_there(&self.root.join(format!("{name}.yaml")))
    }

    /// The name a new template folder called `base` would have here: `base`
    /// as [`given_name`] leaves it, or the first of `base 2`, `base 3`… that
    /// is free ([`TemplateDir::is_free`]).
    pub fn free_name(&self, base: &str) -> String {
        let base = given_name(base);
        first_free(&base, |n| numbered(&base, n), |name| self.is_free(name))
    }

    /// Puts here a new template folder named after `base`
    /// ([`TemplateDir::free_name`]), with `yaml` as its template and the files
    /// of `package`, and gives the name `list` gives it. It is made apart and
    /// then takes its name, so one that stops half way is no template.
    pub fn copy_from(
        &self,
        package: &TemplatePackage,
        yaml: &str,
        base: &str,
    ) -> Result<String, TemplateError> {
        self.ensure_exists()?;
        let name = self.free_name(base);
        let target = self.root.join(&name);
        let apart = self.root.join(format!(".{name}.copying"));
        // One a Plinth that ended half way left.
        let _ = std::fs::remove_dir_all(&apart);
        let made = std::fs::create_dir_all(&apart)
            .and_then(|()| match &package.assets {
                TemplateAssets::Folder(from) => copy_files(from, &apart),
                TemplateAssets::None => Ok(()),
            })
            .and_then(|()| std::fs::write(apart.join(FOLDER_TEMPLATE_FILE), yaml))
            .and_then(|()| std::fs::rename(&apart, &target));
        match made {
            Ok(()) => Ok(format!("{name}/")),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&apart);
                Err(io_err(&target, e))
            }
        }
    }

    fn file_path_of(&self, name: &str) -> Result<PathBuf, TemplateError> {
        if !is_template_name(name) {
            return Err(not_a_template(name));
        }
        Ok(self.root.join(name))
    }
}

/// Copies the files of the folder `from`, and of those in it, to `to`. No link
/// is followed: a template cannot use one.
fn copy_files(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_files(&entry.path(), &target)?;
        } else if kind.is_file() {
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

        let name = dir.copy_from(&package, "x: 2\r\n", "v-rising").unwrap();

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
        let name = dir.copy_from(&package, "x: 2\n", "desktop").unwrap();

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
        let copy = |yaml: &str| dir.copy_from(&package, yaml, "v-rising").unwrap();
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
        let copy = || dir.copy_from(&package, "x: 2\n", "v-rising");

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
            let name = dir.copy_from(&package, "x: 2\n", base).unwrap();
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
        assert_eq!(dir.copy_from(&package, "c: 2\n", "c").unwrap(), "c/");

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
                dir.copy_from(&package, "a: 1\n", "霧の谷"),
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
}
