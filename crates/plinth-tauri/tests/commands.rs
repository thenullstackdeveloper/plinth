//! What the pages ask of Rust is there to be asked: a command that is written and not
//! registered only fails when somebody presses what needs it.

use std::collections::BTreeSet;
use std::path::Path;

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
}

/// The word at the start of `text`.
fn word(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric() && c != '_');
    &text[..end.unwrap_or(text.len())]
}

/// The commands `src/lib.rs` registers, as `plugins::list_plugins`.
fn registered() -> BTreeSet<String> {
    let source = read("src/lib.rs");
    let (_, rest) = source
        .split_once("generate_handler![")
        .expect("it is there");
    let (all, _) = rest.split_once(']').expect("it ends");
    all.split(',').map(|one| one.trim().to_string()).collect()
}

/// Every command of the crate, by its file.
fn written() -> BTreeSet<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let module = path.file_stem().unwrap().to_str().unwrap().to_string();
        let source = std::fs::read_to_string(&path).unwrap();
        for after in source.split("#[tauri::command]\n").skip(1) {
            let (_, name) = after.split_once("fn ").expect("a function follows");
            found.insert(format!("{module}::{}", word(name)));
        }
    }
    found
}

/// What `text` asks for with `invoke` and `read`.
fn asked(text: &str) -> BTreeSet<&str> {
    let calls = ["invoke", "read"].into_iter().flat_map(|call| {
        let after = text.split(call).skip(1);
        after.filter_map(|after| {
            // `invoke<Type>("name"` or `invoke("name"`.
            let (_, name) = after.split_once("(\"")?;
            let between = &after[..after.len() - name.len() - 2];
            let is_call = between.is_empty() || between.starts_with('<') && between.ends_with('>');
            is_call.then(|| word(name))
        })
    });
    calls.collect()
}

#[test]
fn every_command_is_registered() {
    let written = written();
    assert!(written.contains("plugins::set_plugin_setting"));
    assert_eq!(registered(), written);
}

#[test]
fn what_the_pages_ask_for_is_a_command() {
    let api = read("../../ui/src/adapters/panelApi.ts");
    let asked = asked(&api);
    for plugins in ["list_plugins", "set_plugin_on", "set_plugin_setting"] {
        assert!(asked.contains(plugins), "{plugins}");
    }
    let registered = registered();
    let names: BTreeSet<&str> = registered
        .iter()
        .filter_map(|one| Some(one.split_once("::")?.1))
        .collect();
    let lost: Vec<_> = asked.difference(&names).collect();
    assert!(lost.is_empty(), "nobody answers {lost:?}");
}
