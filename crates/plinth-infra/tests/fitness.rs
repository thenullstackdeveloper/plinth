//! `scripts/fitness.sh` refuses what it has to: run over a core of a few lines.
//! On Windows it runs over the real one, in CI.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether the script takes a core whose `crate_name` says `line`.
fn takes(crate_name: &str, line: &str) -> bool {
    let root = std::env::temp_dir().join(format!("plinth-fitness-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for name in ["plinth-domain", "plinth-application", "plinth-infra"] {
        let src = root.join("crates").join(name).join("src");
        std::fs::create_dir_all(&src).unwrap();
        let code = if name == crate_name { line } else { "" };
        std::fs::write(src.join("lib.rs"), format!("//! A crate.\n{code}\n")).unwrap();
    }
    let script: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fitness.sh");
    let ran = Command::new("bash")
        .arg(script.canonicalize().unwrap())
        .current_dir(&root)
        .output()
        .expect("bash runs");
    let _ = std::fs::remove_dir_all(&root);
    ran.status.success()
}

/// Its cage is of `plinth-infra`: the core knows a widget by what it answers.
#[test]
fn the_core_does_not_name_the_interpreter_of_the_widgets() {
    assert!(takes("plinth-domain", "use std::time::Duration;"));
    for line in [
        "use wasmi::Engine;",
        "    use wasmi::{Engine, Module};",
        "fn a(engine: &wasmi::Engine) {}",
    ] {
        for core in ["plinth-domain", "plinth-application"] {
            assert!(!takes(core, line), "{core}: {line}");
        }
        assert!(takes("plinth-infra", line), "{line}");
    }
}
