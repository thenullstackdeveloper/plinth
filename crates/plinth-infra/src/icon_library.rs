//! The icons Plinth brings, inside the binary: every SVG of
//! `assets/icons/lucide/`, embedded as it is by the crate's `build.rs`. A
//! template names one in an `icon` (`lucide:swords`) and the loader takes it
//! from here, in the app, in the tests and for the fallback alike: nothing
//! is installed beside the program and nothing is read from disk.

use plinth_domain::{IconSet, NamedIcon};

mod table {
    include!(concat!(env!("OUT_DIR"), "/icon_table.rs"));
}

/// The SVG of `icon`, as it is in the collection, or `None` when Plinth does
/// not have it.
pub fn svg(icon: &NamedIcon) -> Option<&'static [u8]> {
    let (table, key) = match (icon.set, &icon.folder) {
        (IconSet::Lucide, None) => (table::LUCIDE, icon.name.as_str()),
        // game-icons.net comes with the next collection.
        (IconSet::Lucide, Some(_)) | (IconSet::Game, _) => return None,
    };
    table
        .binary_search_by(|(name, _)| (*name).cmp(key))
        .ok()
        .map(|index| table[index].1)
}

/// How many icons Plinth brings of `set`.
pub fn count(set: IconSet) -> usize {
    match set {
        IconSet::Lucide => table::LUCIDE.len(),
        IconSet::Game => 0,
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
        assert_eq!(svg(&icon("game:delapouite/backpack")), None);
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
}
