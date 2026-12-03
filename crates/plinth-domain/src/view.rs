//! Views: what is on screen, named by a key and never by an index.
//!
//! A page is named by a [`PageId`], declared or implicit (`#n`, its position
//! in its deck), a folder by a [`FolderId`], and what is on screen by a
//! [`ViewKey`]: a [`DeckId`] and a [`PageId`]. Each has two written forms:
//! `Display`, for people, which keeps the 1.0 wording (`page 0`), and the
//! transport form (`as_str`, `to_wire`, `FromStr`: `root/#1`), which only
//! DTOs and commands use. The transport form is plain text of its own, not
//! serialization.

use std::fmt;
use std::str::FromStr;

/// The longest name a page or a folder may declare, in bytes.
const MAX_NAME_LEN: usize = 64;

/// A view id a template or the transport may not use, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{raw}` is not a valid view id: {reason}")]
pub struct InvalidViewId {
    pub raw: String,
    pub reason: &'static str,
}

impl InvalidViewId {
    fn new(raw: &str, reason: &'static str) -> Self {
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
        return fail("it is empty");
    };
    if bytes.len() > MAX_NAME_LEN {
        return fail("it is longer than 64 characters");
    }
    if !first.is_ascii_lowercase() {
        return fail("it must start with a lower-case letter");
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        return fail("it may hold only lower-case letters, digits and _");
    }
    if name == "root" {
        return fail("it is `root`, which names the root deck");
    }
    Ok(())
}

/// The id of a page, unique within its deck. Declared (`[a-z][a-z0-9_]*`,
/// up to 64 characters, never `root`) or implicit (`#n`, the page's
/// position in its deck, from 0). Every 1.0 page is implicit.
/// `Display` is how a template writes it (`5`, `main`); `as_str` is the
/// transport form (`#5`, `main`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageId(String);

impl PageId {
    /// `#position`. Says nothing about whether the deck has that page.
    pub fn implicit(position: usize) -> Self {
        Self(format!("#{position}"))
    }

    /// A name a template declares; see the rules above.
    pub fn declared(name: &str) -> Result<Self, InvalidViewId> {
        check_name(name)?;
        Ok(Self(name.to_string()))
    }

    /// The transport form: `#3` or `main`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for PageId {
    type Err = InvalidViewId;

    /// `#` and canonical digits (`#0`, `#17`), or a declared name.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some(digits) = s.strip_prefix('#') else {
            return Self::declared(s);
        };
        let canonical = digits == "0"
            || (digits.starts_with(|c: char| ('1'..='9').contains(&c))
                && digits.bytes().all(|b| b.is_ascii_digit()));
        match digits.parse::<usize>() {
            Ok(position) if canonical => Ok(Self::implicit(position)),
            _ => Err(InvalidViewId::new(
                s,
                "a page number is `#` and digits, without leading zeros",
            )),
        }
    }
}

impl fmt::Display for PageId {
    /// Implicit: `3`; declared: `main`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.strip_prefix('#').unwrap_or(&self.0))
    }
}

/// The id of a folder: the rules of a declared page id.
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

    /// The transport form, `<deck>/<page>`: `root/#1`, `raid/#0`, `root/main`.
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
            .ok_or_else(|| InvalidViewId::new(s, "it must be `<deck>/<page>`"))?;
        Ok(Self::new(deck.parse()?, page.parse()?))
    }
}

/// For people, in the 1.0 wording: `page 0`, `page main`, `page 0 of
/// folder raid`. Never the transport form: that is `to_wire`.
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

    #[test]
    fn a_view_key_goes_through_the_wire_and_back() {
        let keys = [
            ViewKey::new(DeckId::Root, PageId::implicit(0)),
            ViewKey::new(DeckId::Root, PageId::implicit(17)),
            ViewKey::new(DeckId::Root, PageId::implicit(usize::MAX)),
            ViewKey::new(DeckId::Root, declared("main")),
            ViewKey::new(folder("raid"), PageId::implicit(0)),
            ViewKey::new(folder("raid"), declared("boss_2")),
        ];
        for key in keys {
            assert_eq!(key.to_wire().parse::<ViewKey>(), Ok(key.clone()), "{key:?}");
        }
        for wire in ["root/#0", "root/#17", "root/main", "raid/#0", "raid/boss_2"] {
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
            "root/#",
            "root/#01",
            "root/#+1",
            "root/# 1",
            "root/#-1",
            "root/#18446744073709551616",
            "root/#0/x",
            "Root/#0",
            "root/Main",
            "root/root",
            "root/1",
            "raid/_a",
            "ra-id/#0",
        ] {
            assert!(wire.parse::<ViewKey>().is_err(), "`{wire}` must be refused");
        }
        assert_eq!(
            "root/#01".parse::<ViewKey>(),
            Err(InvalidViewId {
                raw: "#01".into(),
                reason: "a page number is `#` and digits, without leading zeros",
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
            "it is longer than 64 characters"
        );
        assert_eq!(
            FolderId::new(&too_long).unwrap_err().reason,
            "it is longer than 64 characters"
        );
        let root = "it is `root`, which names the root deck";
        assert_eq!(PageId::declared("root").unwrap_err().reason, root);
        assert_eq!(FolderId::new("root").unwrap_err().reason, root);
        assert_eq!(PageId::declared("").unwrap_err().reason, "it is empty");
        assert_eq!(FolderId::new("").unwrap_err().reason, "it is empty");
        for name in ["é", "\u{FF41}"] {
            assert!(PageId::declared(name).is_err(), "page `{name}`");
            assert!(FolderId::new(name).is_err(), "folder `{name}`");
        }
    }

    #[test]
    fn a_view_key_reads_like_1_0() {
        assert_eq!(ViewKey::root(PageId::implicit(0)).to_string(), "page 0");
        assert_eq!(ViewKey::root(PageId::implicit(12)).to_string(), "page 12");
        assert_eq!(ViewKey::root(declared("main")).to_string(), "page main");
        assert_eq!(
            ViewKey::new(folder("raid"), PageId::implicit(0)).to_string(),
            "page 0 of folder raid"
        );
        assert_eq!(PageId::implicit(5).to_string(), "5");
        assert_eq!(PageId::implicit(5).as_str(), "#5");
        assert_eq!(
            "root/#01".parse::<ViewKey>().unwrap_err().to_string(),
            "`#01` is not a valid view id: a page number is `#` and digits, without leading zeros"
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
        for wire in ["a/#10", "root/a"] {
            assert!(wire.parse::<ViewKey>().is_ok(), "`{wire}` must be accepted");
        }
    }
}
