//! Why a template could not be read or does not load. Who reads it says what
//! went wrong and where, and its `Display` is the message in English, whole and
//! with nothing before it. No library is named here: what one of them says is
//! kept as a `detail`, in its own words.

use std::fmt;

use plinth_domain::TemplateInvalid;

/// A line and a column of a file, from 1.
pub type LineColumn = (usize, usize);

/// Why a template could not be read or does not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// Its file was not read.
    Read(ReadProblem),
    /// Its file is not YAML: what its reader says, with the place it gives.
    Yaml {
        at: Option<LineColumn>,
        detail: String,
    },
    /// The key `key` is twice in the mapping at `path` (`pages[0]`, or nothing
    /// for the root), which starts at `at` when its reader knows it.
    Repeated {
        path: String,
        key: String,
        at: Option<LineColumn>,
    },
    /// Its `schema_version` is not one Plinth reads.
    Version(VersionProblem),
    /// What is at `at`, a JSON pointer, has not the shape of the format. `said`
    /// is the sentence in English after it, of the checker or of Plinth.
    Shape {
        at: String,
        problem: ShapeProblem,
        said: String,
    },
    /// `field` is not there.
    Missing { field: String },
    /// `field` is not a number Plinth takes.
    Number { field: String },
    /// A step of `keys` that is not one.
    Keys(KeyProblem),
    /// An image file that was not read.
    Image(ImageProblem),
    /// The name of an icon of Plinth that is not one, or is out of place.
    Icon(IconProblem),
    /// Its `theme`, or the themes Plinth brings.
    Theme(ThemeProblem),
    /// What the domain refuses.
    Invalid(Box<TemplateInvalid>),
    /// `error`, in what a button, a page or a folder has in `language`.
    InLanguage {
        language: String,
        error: Box<TemplateError>,
    },
    /// `error`, in the step `step` of the button `id`, counting from 1.
    InStep {
        id: String,
        step: usize,
        error: Box<TemplateError>,
    },
    /// `error`, in the state `state` of the button it names, counting from 1.
    InState {
        state: usize,
        error: Box<TemplateError>,
    },
    /// `error`, in the `style` of the button `id`.
    InStyle {
        id: String,
        error: Box<TemplateError>,
    },
    /// What no template makes, since its shape is checked before: a value Plinth
    /// lists in one place and not in the other. Only who changes Plinth sees
    /// it, in English.
    Unexpected(String),
}

impl TemplateError {
    /// The same error, in what a part of the template has in `language`.
    pub fn in_language(self, language: impl fmt::Display) -> Self {
        Self::InLanguage {
            language: language.to_string(),
            error: Box::new(self),
        }
    }
}

impl From<TemplateInvalid> for TemplateError {
    fn from(invalid: TemplateInvalid) -> Self {
        Self::Invalid(Box::new(invalid))
    }
}

/// Why the file of a template was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadProblem {
    /// What the system says of `path`.
    System { path: String, detail: String },
    /// What the system says of the template `reference`.
    Unreadable { reference: String, detail: String },
    /// `name` is not a name a template file can have.
    NotAName { name: String },
    /// `name` is not a folder with a template in it.
    NotAFolder { name: String },
    /// `key` does not say which template it is.
    NotAKey { key: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionProblem {
    /// It is not text: `1.0` without quotes is a number.
    NotQuoted,
    NotSupported {
        version: String,
    },
}

/// What a part of a template has wrong in its shape. A value is as JSON writes
/// it, text with its quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeProblem {
    Missing {
        field: String,
    },
    NotAllowed {
        fields: Vec<String>,
    },
    WrongType {
        expected: Vec<ShapeType>,
    },
    NotOneOf {
        value: String,
        options: Vec<String>,
    },
    /// A number under the least or over the most there can be.
    OutOfRange,
    BadPattern {
        value: String,
    },
    /// Any other, with the words of the checker.
    Other(String),
}

/// A type of value of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeType {
    Null,
    Boolean,
    Integer,
    Number,
    Text,
    List,
    Map,
}

/// What is wrong with a step of `keys`, written `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyProblem {
    UnknownName {
        name: String,
        text: String,
    },
    NotAModifier {
        name: String,
        text: String,
    },
    /// The key `code` is twice in it.
    Twice {
        text: String,
        code: u16,
    },
}

/// Why an image file of a template was not read. `path` is as the template
/// writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageProblem {
    /// The template is a single file, which brings none.
    SingleFile,
    LeavesTheFolder {
        path: String,
    },
    Unreadable {
        path: String,
        detail: String,
    },
    NotARegularFile {
        path: String,
    },
    TooLarge {
        path: String,
        bytes: u64,
        max: u64,
    },
    /// It went over `max` while it was read.
    Grew {
        path: String,
        max: u64,
    },
}

/// What is wrong with `name`, written like an icon of Plinth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconProblem {
    /// It is not in an `icon`.
    OutOfPlace {
        name: String,
    },
    NoFolder {
        name: String,
    },
    Malformed {
        name: String,
    },
    Unknown {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeProblem {
    /// `token` has no value: a colour without quotes is a comment.
    NoValue { token: String },
    /// Its `base` is not text.
    BaseNotAName,
    /// It is neither a name nor a map.
    NotANameOrAMap,
    /// What the domain refuses of it.
    Invalid(Box<TemplateInvalid>),
    /// The files of tokens Plinth brings, of `theme` or of all, at the token or
    /// the group `at`. Only who changes them sees it.
    Tokens {
        theme: Option<String>,
        at: Option<String>,
        detail: String,
    },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(problem) => problem.fmt(f),
            Self::Yaml { detail, .. } => write!(f, "invalid YAML: {detail}"),
            Self::Repeated { path, key, at } => {
                f.write_str("invalid YAML: ")?;
                if !path.is_empty() {
                    write!(f, "{path}: ")?;
                }
                write!(f, "duplicate key `{key}`")?;
                match at {
                    Some((line, column)) => write!(f, " at line {line} column {column}"),
                    None => Ok(()),
                }
            }
            Self::Version(VersionProblem::NotQuoted) => {
                f.write_str(r#"`schema_version` must be quoted, like "1.0""#)
            }
            Self::Version(VersionProblem::NotSupported { version }) => {
                write!(f, "format {version} is not supported")
            }
            Self::Shape { at, said, .. } => write!(
                f,
                "the template does not satisfy the schema at `{at}`: {said}"
            ),
            Self::Missing { field } => write!(f, "missing `{field}`"),
            Self::Number { field } => write!(f, "invalid numeric field `{field}`"),
            Self::Keys(problem) => problem.fmt(f),
            Self::Image(problem) => problem.fmt(f),
            Self::Icon(problem) => problem.fmt(f),
            Self::Theme(problem) => problem.fmt(f),
            Self::Invalid(invalid) => invalid.fmt(f),
            Self::InLanguage { language, error } => write!(f, "{error} (language `{language}`)"),
            Self::InStep { id, step, error } => write!(f, "`{id}` step {step}: {error}"),
            Self::InState { state, error } => write!(f, "{error} (state {state})"),
            Self::InStyle { id, error } => write!(f, "invalid style on `{id}`: {error}"),
            Self::Unexpected(what) => f.write_str(what),
        }
    }
}

impl fmt::Display for ReadProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System { path, detail } => write!(f, "`{path}`: {detail}"),
            Self::Unreadable { reference, detail } => {
                write!(f, "could not read `{reference}`: {detail}")
            }
            Self::NotAName { name } => write!(f, "`{name}` is not a template file name"),
            Self::NotAFolder { name } => {
                write!(f, "`{name}` is not a folder with a template.yaml file")
            }
            Self::NotAKey { key } => write!(f, "`{key}` is not a template key"),
        }
    }
}

impl fmt::Display for KeyProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownName { name, text } => write!(f, "unknown key name `{name}` in `{text}`"),
            Self::NotAModifier { name, text } => write!(
                f,
                "`{name}` in `{text}` is not a modifier (shift, ctrl, alt, win)"
            ),
            Self::Twice { text, code } => {
                write!(f, "`{text}`: key {code} appears twice in a chord")
            }
        }
    }
}

impl fmt::Display for ImageProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SingleFile => f.write_str(
                "a single-file template cannot reference images; \
                 put it in a folder with template.yaml",
            ),
            Self::LeavesTheFolder { path } => write!(f, "`{path}` leaves the template folder"),
            Self::Unreadable { path, detail } => write!(f, "`{path}` could not be read: {detail}"),
            Self::NotARegularFile { path } => write!(f, "`{path}` is not a regular file"),
            Self::TooLarge { path, bytes, max } => {
                write!(f, "`{path}` is too large: {bytes} bytes > {max} bytes")
            }
            Self::Grew { path, max } => write!(f, "`{path}` is larger than {max} bytes"),
        }
    }
}

impl fmt::Display for IconProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfPlace { name } => {
                write!(f, "`{name}` is an icon of Plinth: it goes in `icon`")
            }
            Self::NoFolder { name } => write!(
                f,
                "`{name}` needs its folder, as in `game:delapouite/backpack`"
            ),
            Self::Malformed { name } => write!(
                f,
                "`{name}` is not an icon name: it is `lucide:<name>` or `game:<folder>/<name>`"
            ),
            Self::Unknown { name } => write!(f, "`{name}` is not an icon Plinth has"),
        }
    }
}

impl fmt::Display for ThemeProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoValue { token } => write!(
                f,
                "invalid theme: `{token}` has no value; a colour must be quoted, like \
                 \"#1e1e2e\", because an unquoted # starts a YAML comment"
            ),
            Self::BaseNotAName => f.write_str("invalid theme: `base` must be the name of a theme"),
            Self::NotANameOrAMap => {
                f.write_str("invalid theme: `theme` must be a theme's name or a map")
            }
            Self::Invalid(invalid) => write!(f, "invalid theme: {invalid}"),
            Self::Tokens { theme, at, detail } => {
                f.write_str("invalid design tokens")?;
                if let Some(theme) = theme {
                    write!(f, " in theme `{theme}`")?;
                }
                if let Some(at) = at {
                    write!(f, " at `{at}`")?;
                }
                write!(f, ": {detail}")
            }
        }
    }
}

impl std::error::Error for TemplateError {}

#[cfg(test)]
mod tests {
    use plinth_domain::InvalidCode;

    use super::*;

    fn unknown_key() -> TemplateError {
        TemplateError::Keys(KeyProblem::UnknownName {
            name: "nokey".into(),
            text: "nokey".into(),
        })
    }

    fn unknown_token() -> TemplateError {
        TemplateError::Invalid(Box::new(
            InvalidCode::UnknownToken("color.button.nope".into()).into(),
        ))
    }

    fn in_language(error: TemplateError) -> TemplateError {
        TemplateError::InLanguage {
            language: "es".into(),
            error: Box::new(error),
        }
    }

    fn in_step(error: TemplateError) -> TemplateError {
        TemplateError::InStep {
            id: "map".into(),
            step: 2,
            error: Box::new(error),
        }
    }

    fn in_state(error: TemplateError) -> TemplateError {
        TemplateError::InState {
            state: 1,
            error: Box::new(error),
        }
    }

    fn in_style(error: TemplateError) -> TemplateError {
        TemplateError::InStyle {
            id: "map".into(),
            error: Box::new(error),
        }
    }

    #[test]
    fn an_error_inside_another_is_said_with_where_it_is() {
        for (error, said) in [
            (
                in_language(unknown_key()),
                "unknown key name `nokey` in `nokey` (language `es`)",
            ),
            (
                in_step(unknown_key()),
                "`map` step 2: unknown key name `nokey` in `nokey`",
            ),
            (
                in_style(unknown_token()),
                "invalid style on `map`: unknown theme token `color.button.nope`",
            ),
            (
                in_state(in_step(unknown_key())),
                "`map` step 2: unknown key name `nokey` in `nokey` (state 1)",
            ),
            // One inside another, each with its own words in its own place.
            (
                in_language(in_step(unknown_key())),
                "`map` step 2: unknown key name `nokey` in `nokey` (language `es`)",
            ),
            (
                in_step(in_language(unknown_key())),
                "`map` step 2: unknown key name `nokey` in `nokey` (language `es`)",
            ),
            (
                in_language(in_style(unknown_token())),
                "invalid style on `map`: unknown theme token `color.button.nope` (language `es`)",
            ),
        ] {
            assert_eq!(error.to_string(), said, "{error:?}");
        }
    }

    /// No test can make a file grow between its check and its reading.
    #[test]
    fn an_image_that_grows_while_it_is_read_is_said_to_be_larger() {
        let error = TemplateError::Image(ImageProblem::Grew {
            path: "images/x.png".into(),
            max: 1024,
        });
        assert_eq!(
            error.to_string(),
            "`images/x.png` is larger than 1024 bytes"
        );
    }

    /// Who shows it says already that it is of a template.
    #[test]
    fn an_error_starts_with_its_reason() {
        let error = crate::AppError::from(unknown_key());
        assert_eq!(error.to_string(), "unknown key name `nokey` in `nokey`");
    }
}
