//! What a save leaves beside the file of a widget when the computer goes off half way: nobody counts it, it
//! can be read by hand, and the next save takes it away. What the user has there stays.

use super::*;

const WIDGET: &str = "widgets/performance-meter/widget.yaml";

fn texts(n: u8, widget: Option<u8>) -> Texts {
    let name = WidgetName::new("performance-meter").unwrap();
    let text = |n: u8| format!("version: 1\nlooks: {{ radar: {{ turn: {n}s }} }}\n");
    Texts {
        template: format!("x: {n}\n"),
        widgets: widget.map(|n| (name, text(n))).into_iter().collect(),
    }
}

/// The names of the files left beside the one of the widget of the template `folder`.
fn left_in(folder: &Path) -> Vec<String> {
    let own = folder.join(WIDGET);
    let names = match own.parent().unwrap().exists() {
        true => names_in(own.parent().unwrap()),
        false => Vec::new(),
    };
    names
        .into_iter()
        .filter(|name| *name != "widget.yaml")
        .collect()
}

/// A folder whose template goes from `from` to `to` when the light goes, as `step` of `file` begins.
fn stopped(
    test: &str,
    (from, to): (&Texts, &Texts),
    step: WriteStep,
    file: &'static str,
) -> (PathBuf, PathBuf) {
    let widget = from.widgets.values().next();
    let files: Vec<_> = widget
        .map(|text| (WIDGET, text.as_bytes()))
        .into_iter()
        .collect();
    let (root, folder) = template_folder(&format!("left-{test}"), &files);
    let mut dir = TemplateDir::new(root.clone());
    dir.at_each_step(move |one, path| {
        assert!(one != step || !path.ends_with(file), "the light goes");
        Ok(())
    });
    let save = || dir.write_over("t/", from, to, &Pictures::new());
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(save)).is_err());
    (root, folder)
}

/// Wherever it stops, and whether the file of the widget was changed, made or taken away.
#[test]
fn what_a_cut_leaves_goes_with_the_next_save() {
    for (what, was, now) in [
        ("changed", Some(1), Some(2)),
        ("made", None, Some(2)),
        ("gone", Some(1), None),
    ] {
        for (step, file) in [
            (WriteStep::Apart, FOLDER_TEMPLATE_FILE),
            (WriteStep::LastLook, WIDGET),
            (WriteStep::InPlace, WIDGET),
            (WriteStep::InPlace, FOLDER_TEMPLATE_FILE),
        ] {
            let what = format!("{what}, {step:?} of {file}");
            let (root, folder) = stopped("next", (&texts(1, was), &texts(2, now)), step, file);
            let dir = TemplateDir::new(root.clone());
            let is_in_place = (step, file) == (WriteStep::InPlace, FOLDER_TEMPLATE_FILE);
            // One that was made and is in its place leaves nothing of the widget.
            assert_eq!(
                left_in(&folder).is_empty(),
                is_in_place && was.is_none(),
                "{what}"
            );

            // It is a template like any other, with what it says.
            assert_eq!(dir.list().unwrap(), ["t/"], "{what}");
            let there = dir.read("t/").unwrap();
            let widget = if is_in_place { now } else { was };
            assert_eq!(there.texts(), texts(1, widget), "{what}");
            // What it had and was not put back can still be read.
            if is_in_place && was.is_some() {
                let kept = left_in(&folder);
                let kept = folder.join(WIDGET).with_file_name(&kept[0]);
                let old = texts(1, was).widgets.into_values().next().unwrap();
                assert_eq!(std::fs::read_to_string(kept).unwrap(), old, "{what}");
            }
            // A copy has none of it.
            let copy = dir.copy_from(&there, &there.texts(), "copy").unwrap();
            assert_eq!(left_in(&root.join(copy)), [""; 0], "{what}");

            dir.write_over("t/", &there.texts(), &texts(3, Some(3)), &Pictures::new())
                .unwrap();
            assert_eq!(left_in(&folder), [""; 0], "{what}");
            assert_eq!(dir.read("t/").unwrap().texts(), texts(3, Some(3)), "{what}");
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

/// A save of something else takes it away too, and the folder that was made for it; one that is not done
/// takes nothing.
#[test]
fn only_a_save_that_is_done_takes_it_away() {
    let (from, to) = (texts(1, None), texts(2, Some(2)));
    let (root, folder) = stopped("done", (&from, &to), WriteStep::InPlace, WIDGET);
    let mut dir = TemplateDir::new(root.clone());
    let left = left_in(&folder);
    assert_eq!(left.len(), 1);
    dir.at_each_step(|step, _| match step {
        WriteStep::InPlace => Err(std::io::Error::other("the disk is full")),
        _ => Ok(()),
    });
    let named = texts(4, None);
    assert!(dir
        .write_over("t/", &from, &named, &Pictures::new())
        .is_err());
    assert_eq!(left_in(&folder), left);
    TemplateDir::new(root.clone())
        .write_over("t/", &from, &named, &Pictures::new())
        .unwrap();
    assert!(!folder.join("widgets").exists());
    let _ = std::fs::remove_dir_all(root);
}

/// Copies of the user, by whatever name they give them, are theirs.
#[test]
fn the_copies_of_the_user_stay() {
    let (from, to) = (texts(1, Some(1)), texts(2, Some(2)));
    let (root, folder) = stopped("mine", (&from, &to), WriteStep::InPlace, WIDGET);
    let mine = [
        "widget.yaml.new",
        "widget.yaml.old",
        "widget.yaml.bak",
        ".mine",
    ];
    for name in mine {
        std::fs::write(folder.join(WIDGET).with_file_name(name), name).unwrap();
    }
    let dir = TemplateDir::new(root.clone());
    dir.write_over("t/", &from, &to, &Pictures::new()).unwrap();
    for name in mine {
        let text = std::fs::read_to_string(folder.join(WIDGET).with_file_name(name));
        assert_eq!(text.unwrap(), name);
    }
    assert_eq!(left_in(&folder).len(), mine.len());
    let _ = std::fs::remove_dir_all(root);
}

/// The light goes while a picture of a widget is being written, before or after it has its place: neither it
/// nor the empty file that keeps the place goes with a copy, and the next save takes them away. An empty
/// file of the user is theirs.
#[test]
fn what_a_cut_leaves_of_a_picture_goes_too() {
    const MINE: &str = "widgets/performance-meter/mine.png";
    const GLASS: &str = "widgets/performance-meter/glass.png";
    for (moment, has_place) in [(0, false), (1, true)] {
        let (root, folder) = template_folder("left-picture", &[(MINE, b"")]);
        let before = files(&folder);
        let mut dir = TemplateDir::new(root.clone());
        let seen = std::sync::atomic::AtomicUsize::new(0);
        dir.at_each_step(move |step, _| {
            let is_it = step == WriteStep::Placed
                && seen.fetch_add(1, std::sync::atomic::Ordering::AcqRel) == moment;
            assert!(!is_it, "the light goes");
            Ok(())
        });
        let new = pictures(&[(GLASS, b"glass")]);
        let save = || dir.write_over("t/", &texts(1, None), &texts(2, None), &new);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(save)).is_err());
        assert_eq!(folder.join(GLASS).exists(), has_place);
        assert_eq!(
            files(&folder).len(),
            before.len() + 1 + usize::from(has_place)
        );

        let dir = TemplateDir::new(root.clone());
        let package = dir.read("t/").unwrap();
        let copy = dir.copy_from(&package, &package.texts(), "copy").unwrap();
        let copied = files(&root.join(copy));
        assert_eq!(copied.len(), before.len(), "{:?}", copied.keys());

        dir.write_over("t/", &texts(1, None), &texts(3, None), &Pictures::new())
            .unwrap();
        let left: Vec<_> = files(&folder).into_keys().collect();
        assert_eq!(left, before.into_keys().collect::<Vec<_>>(), "{has_place}");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The one of before is not in the way of the same picture, which is written whole, and a picture that is
/// there with that name is not written over though there is something of a cut beside it.
#[test]
fn a_picture_is_written_after_a_cut() {
    const GLASS: &str = "widgets/performance-meter/glass.png";
    let (root, folder) = template_folder("left-again", &[]);
    let own = folder.join("widgets/performance-meter");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join(".glass.png.plinth-new"), b"half of i").unwrap();
    let dir = TemplateDir::new(root.clone());
    let new = pictures(&[(GLASS, b"glass")]);
    dir.write_over("t/", &texts(1, None), &texts(2, Some(2)), &new)
        .unwrap();
    assert_eq!(std::fs::read(folder.join(GLASS)).unwrap(), b"glass");
    assert_eq!(names_in(&own), ["glass.png", "widget.yaml"]);

    std::fs::write(own.join(".glass.png.plinth-new"), b"half of i").unwrap();
    let other = pictures(&[(GLASS, b"other")]);
    assert!(dir
        .write_over("t/", &texts(2, Some(2)), &texts(3, Some(2)), &other)
        .is_err());
    assert_eq!(std::fs::read(folder.join(GLASS)).unwrap(), b"glass");
    dir.write_over(
        "t/",
        &texts(2, Some(2)),
        &texts(3, Some(2)),
        &Pictures::new(),
    )
    .unwrap();
    assert_eq!(names_in(&own), ["glass.png", "widget.yaml"]);
    assert_eq!(std::fs::read(folder.join(GLASS)).unwrap(), b"glass");
    let _ = std::fs::remove_dir_all(root);
}
