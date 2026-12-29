//! Views: what is on screen, named by a key and never by an index.
//!
//! A page is named by the [`PageId`] its template declares, a folder by a
//! [`FolderId`], and what is on screen by a [`ViewKey`]: a [`DeckId`] and a
//! [`PageId`]. Each has two written forms: `Display`, for people (`page
//! main`), and the transport form (`as_str`, `to_wire`, `FromStr`:
//! `root/main`), which only DTOs and commands use. The transport form is
//! plain text of its own, not serialization.

use std::fmt;
use std::str::FromStr;

/// The longest name a page or a folder may declare, in bytes.
const MAX_NAME_LEN: usize = 64;

/// Why an id is not one a page or a folder may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdProblem {
    /// It has no characters.
    Empty,
    /// It has more than 64 characters.
    TooLong,
    /// It does not start with a lower-case letter.
    BadStart,
    /// It has something other than lower-case letters, digits and `_`.
    BadCharacter,
    /// It is `root`, the name of the root deck.
    Root,
    /// It is of a view and not written `<deck>/<page>`: only the transport has it.
    NoDeck,
}

impl fmt::Display for IdProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 64 characters",
            Self::BadStart => "it must start with a lower-case letter",
            Self::BadCharacter => "it may hold only lower-case letters, digits and _",
            Self::Root => "it is `root`, which names the root deck",
            Self::NoDeck => "it must be `<deck>/<page>`",
        })
    }
}

/// A view id a template or the transport may not use, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{raw}` is not a valid view id: {reason}")]
pub struct InvalidViewId {
    pub raw: String,
    pub reason: IdProblem,
}

impl InvalidViewId {
    fn new(raw: &str, reason: IdProblem) -> Self {
        Self {
            raw: raw.to_string(),
            reason,
        }
    }
}

/// A declared name: `[a-z][a-z0-9_]*`, up to 64 characters, never `root`.
/// The rules are checked in that order and stop at the first that fails.
fn check_name(name: &str) -> Result<(), InvalidViewId> {
    let fail = |reason| Err(InvalidViewId::new(name, reason));
    let bytes = name.as_bytes();
    let Some(first) = bytes.first() else {
        return fail(IdProblem::Empty);
    };
    if bytes.len() > MAX_NAME_LEN {
        return fail(IdProblem::TooLong);
    }
    if !first.is_ascii_lowercase() {
        return fail(IdProblem::BadStart);
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        return fail(IdProblem::BadCharacter);
    }
    if name == "root" {
        return fail(IdProblem::Root);
    }
    Ok(())
}

/// The id of a page, unique within its deck: the name its template
/// declares (`[a-z][a-z0-9_]*`, up to 64 characters, never `root`).
/// `Display` and `as_str` both give it as written: `main`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageId(String);

impl PageId {
    /// A name a template declares; see the rules above.
    pub fn declared(name: &str) -> Result<Self, InvalidViewId> {
        check_name(name)?;
        Ok(Self(name.to_string()))
    }

    /// The transport form: the id as declared, `main`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for PageId {
    type Err = InvalidViewId;

    /// A declared name, and nothing else.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::declared(s)
    }
}

impl fmt::Display for PageId {
    /// The id as declared: `main`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id of a folder: the rules of a page id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FolderId(String);

impl FolderId {
    pub fn new(name: &str) -> Result<Self, InvalidViewId> {
        check_name(name)?;
        Ok(Self(name.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for FolderId {
    type Err = InvalidViewId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl fmt::Display for FolderId {
    /// The name as it is: `raid`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The longest display name a page or a folder may have, in characters.
pub const MAX_DISPLAY_NAME_CHARS: usize = 24;

/// Why a text is not a name a page or a folder may show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// It has more than one line.
    LineBreak,
    /// It has nothing, or only spaces.
    Empty,
    /// It has more than [`MAX_DISPLAY_NAME_CHARS`].
    TooLong,
}

impl fmt::Display for NameProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LineBreak => "it holds a line break",
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 24 characters",
        })
    }
}

/// A display name a template may not use, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{raw}` is not a valid name: {reason}")]
pub struct NameError {
    pub raw: String,
    pub reason: NameProblem,
}

/// The name a page or a folder shows to people, apart from its id: 1 to
/// 24 characters, on one line. It is kept as written, spaces included.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DisplayName(String);

impl DisplayName {
    /// A name as a template writes it. The rules are checked in this
    /// order and stop at the first that fails: no line break, not empty
    /// or only spaces, at most 24 characters (not bytes).
    pub fn new(raw: &str) -> Result<Self, NameError> {
        let fail = |reason| {
            Err(NameError {
                raw: raw.to_string(),
                reason,
            })
        };
        if raw.contains(['\n', '\r']) {
            return fail(NameProblem::LineBreak);
        }
        if raw.trim().is_empty() {
            return fail(NameProblem::Empty);
        }
        if raw.chars().count() > MAX_DISPLAY_NAME_CHARS {
            return fail(NameProblem::TooLong);
        }
        Ok(Self(raw.to_string()))
    }

    /// The name as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A deck: the root (`pages:`) or a folder. An ordered, non-empty list of pages.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DeckId {
    Root,
    Folder(FolderId),
}

impl DeckId {
    /// The transport form: `root` or the folder's name.
    pub fn as_str(&self) -> &str {
        match self {
            DeckId::Root => "root",
            DeckId::Folder(folder) => folder.as_str(),
        }
    }
}

impl FromStr for DeckId {
    type Err = InvalidViewId;

    /// `root` is the root deck; anything else is a folder's name.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "root" {
            return Ok(DeckId::Root);
        }
        FolderId::new(s).map(DeckId::Folder)
    }
}

/// What is on screen: a page of a deck.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ViewKey {
    /// Boxed so that a `ViewKey` in `Location` keeps `TemplateInvalid`, which
    /// every check of a template returns, as small as before.
    parts: Box<ViewParts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ViewParts {
    deck: DeckId,
    page: PageId,
}

impl ViewKey {
    pub fn new(deck: DeckId, page: PageId) -> Self {
        Self {
            parts: Box::new(ViewParts { deck, page }),
        }
    }

    /// A page of the root deck.
    pub fn root(page: PageId) -> Self {
        Self::new(DeckId::Root, page)
    }

    pub fn deck(&self) -> &DeckId {
        &self.parts.deck
    }

    pub fn page(&self) -> &PageId {
        &self.parts.page
    }

    /// The transport form, `<deck>/<page>`: `root/main`, `raid/boss`.
    /// Only DTOs and commands use it.
    pub fn to_wire(&self) -> String {
        format!("{}/{}", self.deck().as_str(), self.page().as_str())
    }
}

impl FromStr for ViewKey {
    type Err = InvalidViewId;

    /// `<deck>/<page>`, split at the first `/`: no deck or page holds one.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (deck, page) = s
            .split_once('/')
            .ok_or_else(|| InvalidViewId::new(s, IdProblem::NoDeck))?;
        Ok(Self::new(deck.parse()?, page.parse()?))
    }
}

/// For people: `page main`, `page boss of folder raid`. Never the
/// transport form: that is `to_wire`.
impl fmt::Display for ViewKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let page = self.page();
        match self.deck() {
            DeckId::Root => write!(f, "page {page}"),
            DeckId::Folder(folder) => write!(f, "page {page} of folder {folder}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> DeckId {
        DeckId::Folder(FolderId::new(name).unwrap())
    }

    fn declared(name: &str) -> PageId {
        PageId::declared(name).unwrap()
    }

    fn name_reason(raw: &str) -> NameProblem {
        match DisplayName::new(raw) {
            Ok(name) => panic!("{:?} should be refused", name.as_str()),
            Err(error) => error.reason,
        }
    }

    #[test]
    fn a_display_name_takes_up_to_24_characters() {
        let longest = "Á".repeat(24);
        assert_eq!(longest.len(), 48);
        assert_eq!(DisplayName::new(&longest).unwrap().as_str(), longest);
        assert_eq!(name_reason(&"Á".repeat(25)), NameProblem::TooLong);
    }

    #[test]
    fn a_display_name_cannot_be_empty() {
        assert_eq!(name_reason(""), NameProblem::Empty);
        assert_eq!(name_reason("   "), NameProblem::Empty);
    }

    #[test]
    fn a_display_name_cannot_break_lines() {
        for raw in ["Raid\nMarks", "Raid\rMarks", "\n"] {
            assert_eq!(name_reason(raw), NameProblem::LineBreak, "{raw:?}");
        }
    }

    #[test]
    fn a_display_name_keeps_its_spaces() {
        assert_eq!(DisplayName::new(" Raid ").unwrap().as_str(), " Raid ");
    }

    #[test]
    fn a_view_key_goes_through_the_wire_and_back() {
        let longest = format!("a{}", "b".repeat(63));
        let keys = [
            ViewKey::new(DeckId::Root, declared("p0")),
            ViewKey::new(DeckId::Root, declared("p17")),
            ViewKey::new(DeckId::Root, declared(&longest)),
            ViewKey::new(DeckId::Root, declared("main")),
            ViewKey::new(folder("raid"), declared("p0")),
            ViewKey::new(folder("raid"), declared("boss_2")),
        ];
        for key in keys {
            assert_eq!(key.to_wire().parse::<ViewKey>(), Ok(key.clone()), "{key:?}");
        }
        for wire in ["root/p0", "root/p17", "root/main", "raid/p0", "raid/boss_2"] {
            let key: ViewKey = wire.parse().unwrap();
            assert_eq!(key.to_wire(), wire);
        }
    }

    #[test]
    fn the_wire_refuses_what_it_does_not_write() {
        for wire in [
            "",
            "root",
            "#0",
            "/#0",
            "root/",
            "a/#",
            "a/#01",
            "a/#+1",
            "a/# 1",
            "a/#-1",
            "a/#18446744073709551616",
            "a/#0/x",
            "Root/#0",
            "root/Main",
            "root/root",
            "root/1",
            "raid/_a",
            "ra-id/#0",
            "a/#0",
        ] {
            assert!(wire.parse::<ViewKey>().is_err(), "`{wire}` must be refused");
        }
        assert_eq!(
            "a/#01".parse::<ViewKey>(),
            Err(InvalidViewId {
                raw: "#01".into(),
                reason: IdProblem::BadStart,
            })
        );
    }

    #[test]
    fn declared_ids_take_lower_case_letters_digits_and_underscore() {
        for c in 0u8..=127 {
            let alone = (c as char).to_string();
            let after = format!("a{}", c as char);
            let first = c.is_ascii_lowercase();
            let rest = c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_';
            assert_eq!(PageId::declared(&alone).is_ok(), first, "page `{alone}`");
            assert_eq!(FolderId::new(&alone).is_ok(), first, "folder `{alone}`");
            assert_eq!(PageId::declared(&after).is_ok(), rest, "page `{after}`");
            assert_eq!(FolderId::new(&after).is_ok(), rest, "folder `{after}`");
        }
        let longest = format!("a{}", "b".repeat(63));
        let too_long = format!("a{}", "b".repeat(64));
        assert!(PageId::declared(&longest).is_ok());
        assert!(FolderId::new(&longest).is_ok());
        assert_eq!(
            PageId::declared(&too_long).unwrap_err().reason,
            IdProblem::TooLong
        );
        assert_eq!(
            FolderId::new(&too_long).unwrap_err().reason,
            IdProblem::TooLong
        );
        let root = IdProblem::Root;
        assert_eq!(PageId::declared("root").unwrap_err().reason, root);
        assert_eq!(FolderId::new("root").unwrap_err().reason, root);
        assert_eq!(PageId::declared("").unwrap_err().reason, IdProblem::Empty);
        assert_eq!(FolderId::new("").unwrap_err().reason, IdProblem::Empty);
        for name in ["é", "\u{FF41}"] {
            assert!(PageId::declared(name).is_err(), "page `{name}`");
            assert!(FolderId::new(name).is_err(), "folder `{name}`");
        }
    }

    #[test]
    fn a_view_key_reads_as_its_page_id() {
        assert_eq!(ViewKey::root(declared("p0")).to_string(), "page p0");
        assert_eq!(ViewKey::root(declared("p12")).to_string(), "page p12");
        assert_eq!(ViewKey::root(declared("main")).to_string(), "page main");
        assert_eq!(
            ViewKey::new(folder("raid"), declared("p0")).to_string(),
            "page p0 of folder raid"
        );
        assert_eq!(declared("p5").to_string(), "p5");
        assert_eq!(declared("p5").as_str(), "p5");
        assert_eq!(
            "a/#01".parse::<ViewKey>().unwrap_err().to_string(),
            "`#01` is not a valid view id: it must start with a lower-case letter"
        );
    }

    #[test]
    fn every_short_wire_string_is_read_back_as_written() {
        const ALPHABET: [char; 9] = ['r', 'o', 't', 'a', '0', '1', '#', '/', '_'];
        let mut seen = 0usize;
        let mut accepted = 0usize;
        let mut wire = String::new();
        for len in 0..=6u32 {
            for mut n in 0..ALPHABET.len().pow(len) {
                wire.clear();
                for _ in 0..len {
                    wire.push(ALPHABET[n % ALPHABET.len()]);
                    n /= ALPHABET.len();
                }
                seen += 1;
                if let Ok(key) = wire.parse::<ViewKey>() {
                    accepted += 1;
                    assert_eq!(key.to_wire(), wire, "`{wire}` must come back as written");
                }
            }
        }
        assert_eq!(seen, 597_871);
        assert!(accepted >= 20_000, "only {accepted} strings were accepted");
        for wire in ["a/b_1", "root/a"] {
            assert!(wire.parse::<ViewKey>().is_ok(), "`{wire}` must be accepted");
        }
    }

    #[test]
    fn what_is_wrong_with_an_id_is_told_apart() {
        let of = |raw: &str| {
            let page = PageId::declared(raw).unwrap_err();
            assert_eq!(FolderId::new(raw), Err(page.clone()), "`{raw}`");
            page.reason
        };
        let too_long = "a".repeat(65);
        for (raw, reason, said) in [
            ("", IdProblem::Empty, "it is empty"),
            (
                too_long.as_str(),
                IdProblem::TooLong,
                "it is longer than 64 characters",
            ),
            (
                "Main",
                IdProblem::BadStart,
                "it must start with a lower-case letter",
            ),
            (
                "ma-in",
                IdProblem::BadCharacter,
                "it may hold only lower-case letters, digits and _",
            ),
            (
                "root",
                IdProblem::Root,
                "it is `root`, which names the root deck",
            ),
        ] {
            assert_eq!(of(raw), reason, "`{raw}`");
            assert_eq!(reason.to_string(), said);
        }
        // Only the transport writes a view with its deck.
        let no_deck = "main".parse::<ViewKey>().unwrap_err();
        assert_eq!(no_deck.reason, IdProblem::NoDeck);
        assert_eq!(
            no_deck.to_string(),
            "`main` is not a valid view id: it must be `<deck>/<page>`"
        );
    }

    #[test]
    fn what_is_wrong_with_a_name_is_said_in_english() {
        for (reason, said) in [
            (NameProblem::LineBreak, "it holds a line break"),
            (NameProblem::Empty, "it is empty"),
            (NameProblem::TooLong, "it is longer than 24 characters"),
        ] {
            assert_eq!(reason.to_string(), said);
        }
    }
}
