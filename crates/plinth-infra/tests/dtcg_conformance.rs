//! The design-token reader against the official DTCG 2025.10 test suite and
//! schemas, copied into `tests/dtcg/` from `design-tokens/community-group` at a
//! fixed commit (its `README.md` says which, and under what licence).
//!
//! The reader is a strict profile of the format (see the module doc of
//! `design_tokens`), so the suite is read this way:
//! - every negative fixture is rejected;
//! - every positive fixture in [`PROFILE_ACCEPTS`] loads;
//! - every other positive fixture is outside the profile and is rejected with
//!   an error of the reader, never a panic.
//!
//! The catalog's own token files are also checked against the official
//! schema. Every schema is registered under its `$id`, so validation never
//! reaches the network: the validator fails on any reference it does not hold.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use jsonschema::{Registry, Validator};
use plinth_infra::design_tokens::load_catalog;
use serde_json::Value;

/// The positive fixtures the profile accepts, by their `id` in the format
/// manifest. Reviewed by hand against the profile: every other positive
/// writes something the profile leaves out on purpose.
const PROFILE_ACCEPTS: [&str; 1] = ["group-empty-group"];

/// The copied files.
fn dtcg() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/dtcg")
}

/// The root of the repository.
fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let src =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&src).unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()))
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not a string in {value}"))
}

/// One fixture of the format suite.
struct Case {
    id: String,
    positive: bool,
    path: PathBuf,
}

/// The format manifest, found through the root manifest of the suite.
fn format_manifest() -> (PathBuf, Value) {
    let suite = dtcg().join("test-suite/tests/2025.10");
    let root = read_json(&suite.join("manifest.json"));
    let entry = root["manifests"]
        .as_array()
        .expect("the root manifest lists its manifests")
        .iter()
        .find(|m| m["id"] == "format")
        .expect("the root manifest has a `format` manifest");
    let path = suite.join(text(entry, "file"));
    let manifest = read_json(&path);
    let dir = path
        .parent()
        .expect("a manifest is in a folder")
        .to_path_buf();
    (dir, manifest)
}

/// Every fixture the format manifest lists.
fn format_cases() -> Vec<Case> {
    let (dir, manifest) = format_manifest();
    manifest["tests"]
        .as_array()
        .expect("the format manifest lists its tests")
        .iter()
        .map(|test| {
            let positive = match text(test, "type") {
                "PositiveEvaluationTest" => true,
                "NegativeEvaluationTest" => false,
                other => panic!("unknown test type `{other}`"),
            };
            Case {
                id: text(test, "id").to_string(),
                positive,
                path: dir.join(text(test, "input")),
            }
        })
        .collect()
}

/// What the reader did with a file.
enum Outcome {
    Loaded,
    Rejected(String),
    Panicked,
}

fn read_with_the_profile(src: &str) -> Outcome {
    match panic::catch_unwind(AssertUnwindSafe(|| load_catalog(src))) {
        Ok(Ok(_)) => Outcome::Loaded,
        Ok(Err(e)) => Outcome::Rejected(e.to_string()),
        Err(_) => Outcome::Panicked,
    }
}

#[test]
fn the_profile_passes_the_official_suite() {
    let cases = format_cases();
    let positives = cases.iter().filter(|c| c.positive).count();
    assert!(
        positives > 0 && positives < cases.len(),
        "the suite has positive and negative fixtures"
    );
    for id in PROFILE_ACCEPTS {
        assert!(
            cases.iter().any(|c| c.positive && c.id == id),
            "`{id}` in PROFILE_ACCEPTS is not a positive fixture of the suite"
        );
    }

    let mut wrong = Vec::new();
    for case in &cases {
        let src = fs::read_to_string(&case.path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", case.path.display()));
        let accepted = PROFILE_ACCEPTS.contains(&case.id.as_str());
        match (read_with_the_profile(&src), case.positive, accepted) {
            (Outcome::Panicked, _, _) => wrong.push(format!("{}: the reader panicked", case.id)),
            (Outcome::Loaded, false, _) => {
                wrong.push(format!("{}: a negative fixture loaded", case.id));
            }
            (Outcome::Rejected(e), true, true) => {
                wrong.push(format!(
                    "{}: in PROFILE_ACCEPTS, but rejected: {e}",
                    case.id
                ));
            }
            (Outcome::Loaded, true, false) => wrong.push(format!(
                "{}: loaded, but it is not in PROFILE_ACCEPTS; review it and add it",
                case.id
            )),
            (Outcome::Loaded, true, true) | (Outcome::Rejected(_), _, _) => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The official schemas, each registered under its `$id`.
fn official_registry() -> Registry<'static> {
    let mut schemas = Vec::new();
    let mut pending = vec![dtcg().join("schemas/src/2025.10")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("the schemas folder is readable") {
            let path = entry.expect("a readable entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                let schema = read_json(&path);
                let id = text(&schema, "$id").to_string();
                schemas.push((id, schema));
            }
        }
    }
    assert!(!schemas.is_empty(), "the official schemas are there");
    Registry::new()
        .extend(schemas)
        .and_then(|builder| builder.prepare())
        .expect("the official schemas register")
}

/// The validator of the format schema the suite's manifest names.
fn format_validator(registry: &Registry<'static>) -> (String, Validator) {
    let (_, manifest) = format_manifest();
    let id = text(&manifest, "schemaId").to_string();
    let validator = jsonschema::options()
        .with_registry(registry)
        .build(&serde_json::json!({ "$ref": id }))
        .expect("the format schema compiles from the registry alone");
    (id, validator)
}

/// `design/tokens.json` and every `design/themes/*.tokens.json`.
fn token_files() -> Vec<PathBuf> {
    let design = repo().join("design");
    let mut files = vec![design.join("tokens.json")];
    let mut themes: Vec<PathBuf> = fs::read_dir(design.join("themes"))
        .expect("design/themes is readable")
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.to_string_lossy().ends_with(".tokens.json"))
        .collect();
    themes.sort();
    assert!(!themes.is_empty(), "there is at least one theme");
    files.extend(themes);
    files
}

#[test]
fn token_files_validate_against_the_official_schema() {
    let registry = official_registry();
    let (id, validator) = format_validator(&registry);

    // The validator can say no: a token of a type DTCG does not have.
    let planted = serde_json::json!({
        "color": { "panel": { "$type": "colour", "$value": "#000000" } }
    });
    assert!(
        !validator.is_valid(&planted),
        "the schema rejects a `colour` token"
    );

    for path in token_files() {
        let file = read_json(&path);
        let shown = path
            .strip_prefix(repo())
            .unwrap_or(&path)
            .display()
            .to_string();
        assert_eq!(
            file["$schema"].as_str(),
            Some(id.as_str()),
            "{shown} names the official schema in `$schema`"
        );
        let errors: Vec<String> = validator
            .iter_errors(&file)
            .map(|e| format!("{}: {e}", e.instance_path()))
            .collect();
        assert!(
            errors.is_empty(),
            "{shown} does not satisfy the official schema:\n{}",
            errors.join("\n")
        );
    }
}
