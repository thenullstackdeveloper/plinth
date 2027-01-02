//! A template of somebody with more in its widgets than what is read to change it: nothing of it is held, it is
//! told, and every file goes on as it is.

use super::*;

const FILE: &str = "widget.yaml";

fn meter() -> WidgetName {
    WidgetName::new("performance-meter").unwrap()
}

/// A template with `count` widgets before `performance-meter`, and that one, each with a file of `bytes`.
fn with_many(test: &str, count: usize, bytes: usize) -> (PathBuf, PathBuf) {
    let (root, folder) = template_folder(&format!("many-{test}"), &[]);
    let names = (0..count).map(|n| format!("a-{n}"));
    for name in names.chain(["performance-meter".to_string()]) {
        let own = folder.join(WIDGETS).join(name);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join(FILE), format!("version: 1\n{}", "#".repeat(bytes))).unwrap();
    }
    (root, folder)
}

/// As many as a template can use, as large as each can be, are read; past that none is held, whether they
/// are few and large or many and small.
#[test]
fn what_is_read_has_an_end() {
    for (test, count, bytes, fits) in [
        ("large", 14, 65_000, true),
        ("larger", 40, 65_000, false),
        ("small", 300, 1, true),
        ("many", 1500, 1, false),
    ] {
        let (root, _) = with_many(test, count, bytes);
        let package = TemplateDir::new(root.clone()).read("t/").unwrap();
        let held = package.texts();
        assert_eq!(
            held.widgets.len(),
            if fits { count + 1 } else { 0 },
            "{test}"
        );
        assert!(held.size() <= 1024 * 1024, "{test}: {}", held.size());
        // Also of a widget without a file: nobody would know what there is beside it.
        for name in [meter(), WidgetName::new("my-clock").unwrap()] {
            let why = package.assets.why_by_hand(&name);
            assert_eq!(why, (!fits).then_some(ByHand::TooMuch), "{test}");
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The template is changed, and copied, with each file as it is.
#[test]
fn past_the_end_every_file_stays() {
    let (root, folder) = with_many("stays", 40, 65_000);
    let dir = TemplateDir::new(root.clone());
    let widgets = files(&folder.join(WIDGETS));
    let from = dir.read("t/").unwrap().texts();
    let to = Texts::alone("x: 2\n");
    dir.write_over("t/", &from, &to, &Pictures::new()).unwrap();
    assert!(files(&folder.join(WIDGETS)) == widgets);
    let package = dir.read("t/").unwrap();
    assert_eq!(package.yaml, "x: 2\n");
    let copy = dir.copy_from(&package, &package.texts(), "copy").unwrap();
    let copied = files(&root.join(copy).join(WIDGETS));
    assert!(copied.values().eq(widgets.values()));
    let _ = std::fs::remove_dir_all(root);
}

/// It goes past the end, or comes back from it, since it was read: it changed, and nothing is written. A copy
/// of what was read has it.
#[test]
fn to_go_past_the_end_is_a_change() {
    let (root, folder) = with_many("past", 2, 1);
    let dir = TemplateDir::new(root.clone());
    let read = dir.read("t/").unwrap();
    let few = read.texts();
    for n in 0..1100 {
        let own = folder.join(WIDGETS).join(format!("b-{n}"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join(FILE), "version: 1\n").unwrap();
    }
    let none = dir.read("t/").unwrap().texts();
    let mut to = few.clone();
    to.widgets.insert(meter(), "version: 1   # ours\n".into());
    let before = files(&root);
    let why = dir.write_over("t/", &few, &to, &Pictures::new());
    assert!(matches!(why, Err(NotWritten::WidgetChanged(_))), "{why:?}");
    assert!(files(&root) == before);
    let copy = dir.copy_read(&read, &to, &BTreeSet::new(), "copy").unwrap();
    let own = root.join(copy).join(WIDGETS).join("performance-meter");
    let text = std::fs::read_to_string(own.join(FILE)).unwrap();
    assert_eq!(text, "version: 1   # ours\n");

    for n in 0..1100 {
        std::fs::remove_dir_all(folder.join(WIDGETS).join(format!("b-{n}"))).unwrap();
    }
    let why = dir.write_over("t/", &none, &Texts::alone("x: 2\n"), &Pictures::new());
    assert!(matches!(why, Err(NotWritten::WidgetChanged(_))), "{why:?}");
    let _ = std::fs::remove_dir_all(root);
}
