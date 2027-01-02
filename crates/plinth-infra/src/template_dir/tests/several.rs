//! A template that changes more than one of its widgets, and what is left of a write that could not be
//! whole.

use super::*;

const CLOCK: &str = "widgets/my-clock/widget.yaml";
const METER: &str = "widgets/performance-meter/widget.yaml";

fn named(name: &str) -> WidgetName {
    WidgetName::new(name).unwrap()
}

/// The texts of the template and of both widgets, each with `n` in it.
fn all(n: u8) -> Texts {
    let text = |what: &str| format!("version: 1   # {what} {n}\n");
    Texts {
        template: format!("x: {n}\n"),
        widgets: BTreeMap::from([
            (named("my-clock"), text("clock")),
            (named("performance-meter"), text("meter")),
        ]),
    }
}

/// The folder with what `all(1)` says, whose writes fail at each of `fails`.
fn bench(
    test: &str,
    fails: &'static [(WriteStep, &'static str)],
) -> (PathBuf, PathBuf, TemplateDir) {
    let texts = all(1).widgets;
    let text = |name: &str| texts[&named(name)].as_bytes();
    let files = [
        (CLOCK, text("my-clock")),
        (METER, text("performance-meter")),
    ];
    let (root, folder) = template_folder(&format!("several-{test}"), &files);
    let mut dir = TemplateDir::new(root.clone());
    dir.at_each_step(move |step, file| {
        match fails
            .iter()
            .any(|(one, name)| *one == step && file.ends_with(name))
        {
            true => Err(std::io::Error::other("the disk is full")),
            false => Ok(()),
        }
    });
    (root, folder, dir)
}

/// One that does not change is not written, and the others are, each by itself.
#[test]
fn each_widget_has_its_own_file() {
    let (root, _, dir) = bench("each", &[]);
    assert_eq!(dir.read("t/").unwrap().texts(), all(1));
    dir.write_over("t/", &all(1), &all(2), &Pictures::new())
        .unwrap();
    assert_eq!(dir.read("t/").unwrap().texts(), all(2));
    let mut one = all(2);
    one.widgets.remove(&named("my-clock"));
    dir.write_over("t/", &all(2), &one, &Pictures::new())
        .unwrap();
    assert_eq!(dir.read("t/").unwrap().texts(), one);
    assert_eq!(names_in(&root.join("t/widgets")), ["performance-meter"]);
    let _ = std::fs::remove_dir_all(root);
}

/// The second widget fails, or the template once both are in their place: each one is put back, and
/// nothing of what was written is left.
#[test]
fn all_those_before_are_put_back() {
    for fails in [
        &[(WriteStep::InPlace, METER)][..],
        &[(WriteStep::InPlace, FOLDER_TEMPLATE_FILE)][..],
    ] {
        let (root, _, dir) = bench("back", fails);
        let before = whole(&root);
        let why = dir.write_over("t/", &all(1), &all(2), &pictures(&NEW));
        assert!(matches!(why, Err(NotWritten::Template(_))), "{why:?}");
        assert_eq!(whole(&root), before, "{fails:?}");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Of two, only one cannot be put back: it is that one which is told, the other is as it was, and of what
/// was new only what that one may name is left.
#[test]
fn only_the_one_that_is_left_is_told() {
    const OWN: &str = "widgets/my-clock/face.png";
    let fails = &[
        (WriteStep::InPlace, FOLDER_TEMPLATE_FILE),
        (WriteStep::PutBack, CLOCK),
    ];
    let (root, folder, dir) = bench("half", fails);
    let mut wanted = whole(&root);
    let new = [
        (OWN, &b"face"[..]),
        ("widgets/performance-meter/glass.png", b"glass"),
        ("images/a.png", b"new a"),
    ];
    let why = dir.write_over("t/", &all(1), &all(2), &pictures(&new));
    let Err(NotWritten::Half(widget, _)) = why else {
        panic!("{why:?}");
    };
    assert_eq!(widget, named("my-clock"));
    let clock = all(2).widgets[&named("my-clock")].clone();
    wanted.insert(folder.join(CLOCK), Some(clock.into()));
    wanted.insert(folder.join(OWN), Some(b"face".to_vec()));
    assert_eq!(whole(&root), wanted);
    let _ = std::fs::remove_dir_all(root);
}

/// One that was going away and cannot come back leaves no folder with nothing in it.
#[test]
fn one_that_is_gone_by_half_leaves_no_empty_folder() {
    let fails = &[
        (WriteStep::InPlace, FOLDER_TEMPLATE_FILE),
        (WriteStep::PutBack, CLOCK),
    ];
    let (root, folder, dir) = bench("half-gone", fails);
    let mut texts = all(2);
    texts.widgets.remove(&named("my-clock"));
    let why = dir.write_over("t/", &all(1), &texts, &Pictures::new());
    assert!(matches!(why, Err(NotWritten::Half(..))), "{why:?}");
    assert_eq!(names_in(&folder.join("widgets")), ["performance-meter"]);
    assert_eq!(names_in(&folder), ["template.yaml", "widgets"]);
    let meter = std::fs::read_to_string(folder.join(METER)).unwrap();
    assert_eq!(meter, all(1).widgets[&named("performance-meter")]);
    let _ = std::fs::remove_dir_all(root);
}

/// Somebody gives the template a file of a widget since it was read, and only the template was going to
/// change: it is another one now, and it is not written over.
#[test]
fn a_file_of_a_widget_more_is_a_change() {
    let (root, folder, dir) = bench("more", &[]);
    let (mut from, mut to) = (all(1), all(1));
    to.template = all(2).template;
    for texts in [&mut from, &mut to] {
        texts.widgets.remove(&named("my-clock"));
    }
    let before = whole(&root);
    let why = dir.write_over("t/", &from, &to, &Pictures::new());
    assert_eq!(why, Err(NotWritten::WidgetChanged(named("my-clock"))));
    assert_eq!(whole(&root), before);
    // One nobody can read was there, and is nobody's change.
    std::fs::write(folder.join(CLOCK), b"\xff\xfe").unwrap();
    dir.write_over("t/", &from, &to, &Pictures::new()).unwrap();
    assert_eq!(std::fs::read(folder.join(CLOCK)).unwrap(), b"\xff\xfe");
    let _ = std::fs::remove_dir_all(root);
}

/// Of a draft, what is given goes before what its files say, and without one there is none; what nobody
/// can read is still there.
#[test]
fn what_is_given_is_read_and_not_the_files() {
    let (root, folder, dir) = bench("given", &[]);
    let assets = dir.read("t/").unwrap().assets;
    let clock = BTreeMap::from([(named("my-clock"), "version: 1\n".to_string())]);
    let given = assets.clone().with_widgets(clock.clone());
    assert_eq!(given.widget_texts(), clock);
    let read = given.read_widget_file(&named("my-clock"), 1 << 16).unwrap();
    assert_eq!(read, b"version: 1\n");
    assert!(given.has_widget_file(&named("my-clock")));
    assert!(!given.has_widget_file(&named("performance-meter")));
    std::fs::write(folder.join(METER), b"\xff\xfe").unwrap();
    assert!(given.has_widget_file(&named("performance-meter")));
    // And its new images are still its own.
    let with = given.with_new(pictures(&NEW));
    assert_eq!(with.widget_texts(), clock);
    let _ = std::fs::remove_dir_all(root);
}

/// Neither can be put back: what each of them names is there.
#[test]
fn what_is_left_has_its_pictures() {
    let fails = &[
        (WriteStep::InPlace, FOLDER_TEMPLATE_FILE),
        (WriteStep::PutBack, CLOCK),
        (WriteStep::PutBack, METER),
    ];
    let (root, folder, dir) = bench("half-both", fails);
    let new = [
        ("widgets/my-clock/face.png", &b"face"[..]),
        ("widgets/performance-meter/glass.png", b"glass"),
        ("images/a.png", b"new a"),
    ];
    let why = dir.write_over("t/", &all(1), &all(2), &pictures(&new));
    assert!(matches!(why, Err(NotWritten::Half(..))), "{why:?}");
    let left = dir.read("t/").unwrap().texts();
    let wanted = Texts {
        template: all(1).template,
        ..all(2)
    };
    assert_eq!(left, wanted);
    for (path, bytes) in &new[..2] {
        assert_eq!(std::fs::read(folder.join(path)).unwrap(), *bytes, "{path}");
    }
    assert!(!folder.join("images").exists());
    let _ = std::fs::remove_dir_all(root);
}

/// The one that has to be put back cannot be looked at: nobody knows that it is another one, so it is not
/// said that nothing was saved.
#[cfg(unix)]
#[test]
fn one_that_cannot_be_looked_at_is_left_by_half() {
    use std::os::unix::fs::PermissionsExt;
    let (root, folder, mut dir) = bench("half-closed", &[]);
    let clock = folder.join(CLOCK);
    dir.at_each_step({
        let clock = clock.clone();
        move |step, file| {
            if step == WriteStep::InPlace && file.ends_with(FOLDER_TEMPLATE_FILE) {
                std::fs::set_permissions(&clock, std::fs::Permissions::from_mode(0o000)).unwrap();
                return Err(std::io::Error::other("the disk is full"));
            }
            Ok(())
        }
    });
    let why = dir.write_over("t/", &all(1), &all(2), &Pictures::new());
    std::fs::set_permissions(&clock, std::fs::Permissions::from_mode(0o644)).unwrap();
    let Err(NotWritten::Half(widget, _)) = why else {
        panic!("{why:?}");
    };
    assert_eq!(widget, named("my-clock"));
    let _ = std::fs::remove_dir_all(root);
}
