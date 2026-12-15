//! Embeds the icons Plinth brings: every SVG of `assets/icons/lucide/` and of
//! each folder of `assets/icons/game-icons/`, as it is, in two tables sorted
//! by name that `icon_library` serves. The tables are written to `OUT_DIR`;
//! each file goes in with `include_bytes!`, so the icons are part of the
//! binary and nothing is read at run time.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The icons, relative to this crate.
const ICONS: &str = "../../assets/icons";

fn main() {
    println!("cargo:rerun-if-changed={ICONS}");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let lucide = svg_stems(&manifest.join(ICONS).join("lucide"));
    // game-icons.net: `<folder>/<name>`, sorted as the whole name.
    let game_dir = manifest.join(ICONS).join("game-icons");
    let mut game: Vec<String> = folders(&game_dir)
        .iter()
        .flat_map(|folder| {
            svg_stems(&game_dir.join(folder))
                .into_iter()
                .map(move |stem| format!("{folder}/{stem}"))
        })
        .collect();
    game.sort();

    let mut out = String::new();
    table(
        &mut out,
        "LUCIDE",
        "The Lucide icons, by name, sorted.",
        "lucide",
        &lucide,
    );
    table(
        &mut out,
        "GAME",
        "The game-icons.net icons, by `<folder>/<name>`, sorted.",
        "game-icons",
        &game,
    );

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out_dir.join("icon_table.rs"), out).expect("write the icon table");
}

/// Writes to `out` the table `name` of the files `<dir>/<stem>.svg` of
/// `ICONS`, one `include_bytes!` each.
fn table(out: &mut String, name: &str, doc: &str, dir: &str, stems: &[String]) {
    writeln!(out, "/// {doc}\npub static {name}: &[(&str, &[u8])] = &[")
        .expect("write to a String");
    for stem in stems {
        writeln!(
            out,
            "    ({stem:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{ICONS}/{dir}/{stem}.svg\"))),"
        )
        .expect("write to a String");
    }
    out.push_str("];\n");
}

/// The names of the folders of `dir`, sorted; a name outside `[a-z0-9-]+`
/// stops the build, as for an icon.
fn folders(dir: &Path) -> Vec<String> {
    let mut folders: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry"))
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| {
            entry
                .file_name()
                .into_string()
                .unwrap_or_else(|name| panic!("{name:?} is not a name a folder can have"))
        })
        .collect();
    for folder in &folders {
        assert!(
            is_name(folder),
            "`{folder}` is not a name a folder can have"
        );
    }
    folders.sort();
    folders
}

/// Whether `name` is in `[a-z0-9-]+`, as a template writes it.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The names, without `.svg`, of the SVG files of `dir`, sorted. A name
/// outside `[a-z0-9-]+` stops the build: no template could write it.
fn svg_stems(dir: &Path) -> Vec<String> {
    let mut stems: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry").file_name())
        .filter_map(|name| {
            name.to_str()
                .and_then(|name| name.strip_suffix(".svg"))
                .map(str::to_string)
        })
        .collect();
    for stem in &stems {
        assert!(is_name(stem), "`{stem}.svg` is not a name an icon can have");
    }
    stems.sort();
    stems
}
