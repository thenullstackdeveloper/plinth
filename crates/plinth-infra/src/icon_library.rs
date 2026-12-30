//! The icons Plinth brings, inside the binary: every SVG of
//! `assets/icons/lucide/` and of each folder of `assets/icons/game-icons/`,
//! embedded as it is by the crate's `build.rs`. A template names one in an
//! `icon` (`lucide:swords`, `game:delapouite/backpack`) and the loader takes
//! it from here, in the app, in the tests and for the fallback alike:
//! nothing is installed beside the program and nothing is read from disk.

use std::sync::OnceLock;

use plinth_domain::{IconSet, NamedIcon};

mod table {
    include!(concat!(env!("OUT_DIR"), "/icon_table.rs"));
}

/// The black square game-icons.net draws behind each white shape. Served
/// without it, the shape is all a mask keeps.
const GAME_SQUARE: &[u8] = br#"<path d="M0 0h512v512H0z"/>"#;

/// The SVG of `icon`, or `None` when Plinth does not have it: a Lucide icon
/// as it is in the collection, a game-icons.net one without its square.
pub fn svg(icon: &NamedIcon) -> Option<&'static [u8]> {
    match (icon.set, &icon.folder) {
        (IconSet::Lucide, None) => {
            find(table::LUCIDE, &icon.name).map(|index| table::LUCIDE[index].1)
        }
        (IconSet::Game, Some(folder)) => {
            find(table::GAME, &format!("{folder}/{}", icon.name)).map(game_served)
        }
        (IconSet::Lucide, Some(_)) | (IconSet::Game, None) => None,
    }
}

/// Some of the icons that were looked for, and how many there are in all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub total: usize,
    pub names: Vec<String>,
}

/// The icons whose name has `query`, at most `most` of them from the number
/// `from`: first those that start with it, and those of Lucide before the
/// others. Neither the collection nor the author is the name, and spaces,
/// hyphens and capital letters make no difference.
pub fn search(query: &str, from: usize, most: usize) -> Found {
    let query = query.to_lowercase();
    let words: Vec<&str> = query
        .split(|c: char| c == '-' || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    let query = words.join("-");
    let names = [
        (IconSet::Lucide, table::LUCIDE),
        (IconSet::Game, table::GAME),
    ]
    .into_iter()
    .flat_map(|(set, icons)| icons.iter().map(move |(name, _)| (set, *name)));
    let (mut found, mut inside) = (Vec::new(), Vec::new());
    for (set, name) in names {
        let bare = name.rsplit('/').next().unwrap_or(name);
        if bare.starts_with(&query) {
            found.push((set, name));
        } else if bare.contains(&query) {
            inside.push((set, name));
        }
    }
    found.append(&mut inside);
    Found {
        total: found.len(),
        names: found
            .into_iter()
            .skip(from)
            .take(most)
            .map(|(set, name)| format!("{}:{name}", set.prefix()))
            .collect(),
    }
}

/// How many icons Plinth brings of `set`.
pub fn count(set: IconSet) -> usize {
    match set {
        IconSet::Lucide => table::LUCIDE.len(),
        IconSet::Game => table::GAME.len(),
    }
}

/// Where `key` is in `table`, sorted by name.
fn find(table: &[(&str, &[u8])], key: &str) -> Option<usize> {
    table.binary_search_by(|(name, _)| (*name).cmp(key)).ok()
}

/// The game-icons.net icon at `index` without its square, made the first
/// time it is asked for and kept for the life of the program.
fn game_served(index: usize) -> &'static [u8] {
    static SERVED: OnceLock<Vec<OnceLock<Box<[u8]>>>> = OnceLock::new();
    let served = SERVED.get_or_init(|| table::GAME.iter().map(|_| OnceLock::new()).collect());
    served[index].get_or_init(|| without_square(table::GAME[index].1))
}

/// `svg` without the first [`GAME_SQUARE`] in it.
fn without_square(svg: &[u8]) -> Box<[u8]> {
    match svg
        .windows(GAME_SQUARE.len())
        .position(|window| window == GAME_SQUARE)
    {
        Some(at) => [&svg[..at], &svg[at + GAME_SQUARE.len()..]].concat().into(),
        None => svg.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::{Path, PathBuf};

    fn icon(raw: &str) -> NamedIcon {
        NamedIcon::parse(raw)
            .unwrap_or_else(|| panic!("`{raw}` is not a name"))
            .unwrap_or_else(|e| panic!("`{raw}`: {e:?}"))
    }

    fn lucide_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/lucide")
    }

    fn game_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/game-icons")
    }

    /// How every file of game-icons.net starts and ends: a white shape on a
    /// black square, `<path d="M0 0h512v512H0z"/>`, filling the canvas.
    const GAME_HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">"#;
    const GAME_SQUARE: &str = r#"<path d="M0 0h512v512H0z"/>"#;
    const GAME_SHAPE: &str = r##"<path fill="#fff" d=""##;
    const GAME_TAIL: &str = r##""/></svg>"##;

    /// Every icon that is found, however it is asked for.
    fn all_of(query: &str) -> Vec<String> {
        let found = search(query, 0, usize::MAX);
        assert_eq!(found.total, found.names.len(), "{query}");
        found.names
    }

    /// The name of an icon without its collection or its author.
    fn bare(name: &str) -> &str {
        name.rsplit(['/', ':']).next().unwrap()
    }

    #[test]
    fn search_finds_by_any_part_of_the_name() {
        let swords = all_of("sword");
        for name in ["lucide:sword", "lucide:swords", "game:lorc/crossed-swords"] {
            assert!(swords.iter().any(|one| one == name), "no {name}");
        }
        assert!(swords.iter().all(|name| bare(name).contains("sword")));
        // Written in another way, it is the same.
        let up = all_of("arrow-up");
        assert!(up.len() > 10, "{up:?}");
        for query in ["arrow up", "Arrow Up", "ARROW-UP", "  arrow-up "] {
            assert_eq!(all_of(query), up, "`{query}`");
        }
        // Neither the collection nor the author is the name.
        for query in ["lorc", "delapouite", "lucide:", "game:"] {
            let found = all_of(query);
            assert!(
                found.iter().all(|name| bare(name).contains(query)),
                "`{query}`: {found:?}"
            );
        }
    }

    #[test]
    fn the_ones_that_start_so_go_first() {
        for query in ["sword", "arrow up", "fire"] {
            let start = query.replace(' ', "-");
            let found = all_of(query);
            let first = found
                .iter()
                .take_while(|name| bare(name).starts_with(&start))
                .count();
            assert!(first > 0 && first < found.len(), "`{query}`: {found:?}");
            assert!(
                !found[first..]
                    .iter()
                    .any(|name| bare(name).starts_with(&start)),
                "`{query}`: {found:?}"
            );
        }
    }

    #[test]
    fn nothing_found_is_empty() {
        let nothing = Found {
            total: 0,
            names: Vec::new(),
        };
        for query in ["espada", "sword sword", "%", "é"] {
            assert_eq!(search(query, 0, 96), nothing, "`{query}`");
        }
        // Past the last one there are none, and how many there are is said all the same.
        let past = search("sword", 100_000, 96);
        assert_eq!(past.names, Vec::<String>::new());
        assert_eq!(past.total, all_of("sword").len());
    }

    #[test]
    fn the_batches_have_every_icon_once() {
        let total = count(IconSet::Lucide) + count(IconSet::Game);
        let mut names = Vec::new();
        while names.len() < total {
            let batch = search("", names.len(), 96);
            assert_eq!(batch.total, total);
            assert_eq!(batch.names.len(), (total - names.len()).min(96));
            names.extend(batch.names);
        }
        // Those of Lucide, and then the others.
        let (lucide, game) = names.split_at(count(IconSet::Lucide));
        assert!(lucide.iter().all(|name| name.starts_with("lucide:")));
        assert!(game.iter().all(|name| name.starts_with("game:")));
        assert!(names.iter().all(|name| svg(&icon(name)).is_some()));
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
        // A search in batches is the search.
        let whole = all_of("arrow");
        let batches: Vec<String> = (0..whole.len())
            .step_by(10)
            .flat_map(|from| search("arrow", from, 10).names)
            .collect();
        assert_eq!(batches, whole);
    }

    #[test]
    fn lucide_is_whole() {
        assert_eq!(count(IconSet::Lucide), 2151);
    }

    #[test]
    fn an_icon_is_the_file_as_it_is() {
        let file = std::fs::read(lucide_dir().join("swords.svg")).unwrap();
        assert!(svg(&icon("lucide:swords")) == Some(&file[..]));
    }

    #[test]
    fn an_icon_plinth_does_not_have_is_none() {
        assert_eq!(svg(&icon("lucide:nope")), None);
        assert_eq!(svg(&icon("lucide:swords-2")), None);
    }

    #[test]
    fn every_file_of_the_folder_is_an_icon() {
        let mut served = 0;
        for entry in std::fs::read_dir(lucide_dir()).unwrap() {
            let path = entry.unwrap().path();
            let Some(stem) = path
                .extension()
                .is_some_and(|e| e == "svg")
                .then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
            else {
                continue;
            };
            let bytes = std::fs::read(&path).unwrap();
            assert!(
                svg(&icon(&format!("lucide:{stem}"))) == Some(&bytes[..]),
                "{stem}"
            );
            served += 1;
        }
        assert_eq!(served, count(IconSet::Lucide));
    }

    #[test]
    fn game_icons_are_whole() {
        assert_eq!(count(IconSet::Game), 4180);
    }

    #[test]
    fn a_game_icon_is_its_file_without_the_square() {
        let file = std::fs::read_to_string(game_dir().join("delapouite/backpack.svg")).unwrap();
        assert!(file.contains(GAME_SQUARE));
        let served = svg(&icon("game:delapouite/backpack")).expect("Plinth has it");
        assert_eq!(
            std::str::from_utf8(served).unwrap(),
            file.replacen(GAME_SQUARE, "", 1)
        );
    }

    #[test]
    fn a_game_icon_plinth_does_not_have_is_none() {
        // `badges/` stays out: as a mask each badge would be a full disc.
        assert_eq!(svg(&icon("game:badges/anvil")), None);
        assert_eq!(svg(&icon("game:nadie/backpack")), None);
        assert_eq!(svg(&icon("game:lorc/backpack")), None);
        assert_eq!(svg(&icon("game:delapouite/nope")), None);
    }

    /// Every file of every folder of `game-icons/` is a white shape on the
    /// square, and Plinth serves it without the square, as an SVG it draws.
    #[test]
    fn every_game_icon_is_served_without_its_square() {
        let mut served = 0;
        let mut folders = 0;
        for folder in std::fs::read_dir(game_dir()).unwrap() {
            let folder = folder.unwrap().path();
            if !folder.is_dir() {
                continue;
            }
            folders += 1;
            let folder_name = folder.file_name().unwrap().to_string_lossy().into_owned();
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
                assert!(
                    path.extension().is_some_and(|e| e == "svg"),
                    "{folder_name}/{stem}"
                );
                let name = format!("game:{folder_name}/{stem}");
                let file = std::fs::read_to_string(&path).unwrap();
                // Exactly the square, then one white path, and nothing else;
                // 292 of the files end with a line break.
                let (body, end) = match file.strip_suffix('\n') {
                    Some(body) => (body, "\n"),
                    None => (file.as_str(), ""),
                };
                let d = body
                    .strip_prefix(&format!("{GAME_HEAD}{GAME_SQUARE}{GAME_SHAPE}"))
                    .and_then(|rest| rest.strip_suffix(GAME_TAIL))
                    .unwrap_or_else(|| panic!("{name} is not a white shape on the square"));
                assert!(
                    !d.is_empty() && !d.contains(['"', '<', '>']),
                    "{name} has more than one path"
                );
                let bytes = svg(&icon(&name)).unwrap_or_else(|| panic!("{name} is missing"));
                assert_eq!(
                    std::str::from_utf8(bytes).unwrap(),
                    format!("{GAME_HEAD}{GAME_SHAPE}{d}{GAME_TAIL}{end}"),
                    "{name}"
                );
                let facts = crate::image_check::describe(bytes)
                    .unwrap_or_else(|e| panic!("{name} is not an image: {e}"));
                assert_eq!(facts.kind, plinth_domain::ImageKind::Svg, "{name}");
                served += 1;
            }
        }
        assert_eq!(folders, 36);
        assert_eq!(served, count(IconSet::Game));
    }
}
