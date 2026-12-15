//! Embeds the icons Plinth brings: every SVG of `assets/icons/lucide/`, as it
//! is, in a table sorted by name that `icon_library` serves. The table is
//! written to `OUT_DIR`; each file goes in with `include_bytes!`, so the
//! icons are part of the binary and nothing is read at run time.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The icons, relative to this crate.
const ICONS: &str = "../../assets/icons";

fn main() {
    println!("cargo:rerun-if-changed={ICONS}");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let lucide = svg_stems(&manifest.join(ICONS).join("lucide"));

    let mut out = String::from(
        "/// The Lucide icons, by name, sorted.\npub static LUCIDE: &[(&str, &[u8])] = &[\n",
    );
    for stem in &lucide {
        writeln!(
            out,
            "    ({stem:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{ICONS}/lucide/{stem}.svg\"))),"
        )
        .expect("write to a String");
    }
    out.push_str("];\n");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out_dir.join("icon_table.rs"), out).expect("write the icon table");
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
        assert!(
            !stem.is_empty()
                && stem
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "`{stem}.svg` is not a name an icon can have"
        );
    }
    stems.sort();
    stems
}
