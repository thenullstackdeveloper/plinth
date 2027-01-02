//! A template and what it changes of its widgets, written at once: both files are the new ones, or the
//! folder is as it was. Each step of it fails here in its turn.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use super::*;

const WIDGET: &str = "widgets/performance-meter/widget.yaml";
const GLASS: &str = "widgets/performance-meter/glass.png";

const TEMPLATE_WAS: &str = "x: 1\n";
const TEMPLATE_NOW: &str = "x: 2\n";
const WIDGET_WAS: &str = "version: 1\nlooks: { radar: { turn: 2s } }\n";
const WIDGET_NOW: &str =
    "version: 1\nlooks: { radar: { turn: 2s, glass: \"glass.png\" } }   # mine\r\n";

fn meter() -> WidgetName {
    WidgetName::new("performance-meter").unwrap()
}

fn texts(template: &str, widget: Option<&str>) -> Texts {
    Texts {
        template: template.into(),
        widgets: widget
            .map(|text| (meter(), text.to_string()))
            .into_iter()
            .collect(),
    }
}

fn was(widget: Option<&str>) -> Texts {
    texts(TEMPLATE_WAS, widget)
}

fn now(widget: Option<&str>) -> Texts {
    texts(TEMPLATE_NOW, widget)
}

/// What is written of the widget, from what there is of it to what there has to be.
#[derive(Debug, Clone, Copy)]
struct Case {
    what: &'static str,
    /// What there is in the folder besides the template.
    files: &'static [(&'static str, &'static [u8])],
    from: Option<&'static str>,
    to: Option<&'static str>,
}

const CASES: [Case; 5] = [
    Case {
        what: "it is changed",
        files: &[(WIDGET, WIDGET_WAS.as_bytes()), ("images/old.png", b"old")],
        from: Some(WIDGET_WAS),
        to: Some(WIDGET_NOW),
    },
    Case {
        what: "it is made, with its folders",
        files: &[],
        from: None,
        to: Some(WIDGET_NOW),
    },
    Case {
        what: "it is made beside a picture of its own",
        files: &[("widgets/performance-meter/old.png", b"old")],
        from: None,
        to: Some(WIDGET_NOW),
    },
    Case {
        what: "it is taken away, with its folders",
        files: &[(WIDGET, WIDGET_WAS.as_bytes())],
        from: Some(WIDGET_WAS),
        to: None,
    },
    Case {
        what: "it is taken away, and its picture stays",
        files: &[
            (WIDGET, WIDGET_WAS.as_bytes()),
            ("widgets/performance-meter/old.png", b"old"),
        ],
        from: Some(WIDGET_WAS),
        to: None,
    },
];

impl Case {
    /// The pictures that are new: one of the widget, if it is written, and one of a button.
    fn pictures(&self) -> Pictures {
        let glass = self.to.map(|_| (GLASS, &b"glass"[..]));
        let all: Vec<_> = glass
            .into_iter()
            .chain([("images/a.png", &b"new a"[..])])
            .collect();
        pictures(&all)
    }

    fn bench(&self, test: &str) -> (PathBuf, TemplateDir) {
        let (root, _) = template_folder(&format!("both-{test}"), self.files);
        (root.clone(), TemplateDir::new(root))
    }

    fn write(&self, dir: &TemplateDir) -> Result<(), NotWritten> {
        dir.write_over("t/", &was(self.from), &now(self.to), &self.pictures())
    }

    /// Everything there has to be below `root`, where there was `before`, once it is written.
    fn wanted(
        &self,
        root: &Path,
        before: &BTreeMap<PathBuf, Option<Vec<u8>>>,
    ) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let folder = root.join("t");
        let mut all = before.clone();
        let mut put = |path: &str, bytes: &[u8]| {
            let path = folder.join(path);
            for above in path.ancestors().skip(1) {
                if above == folder {
                    break;
                }
                all.insert(above.to_path_buf(), None);
            }
            all.insert(path, Some(bytes.to_vec()));
        };
        put(FOLDER_TEMPLATE_FILE, TEMPLATE_NOW.as_bytes());
        for (path, bytes) in self.pictures() {
            put(path.as_str(), &bytes);
        }
        if let Some(to) = self.to {
            put(WIDGET, to.as_bytes());
        } else {
            all.remove(&folder.join(WIDGET));
            // A folder that is left with nothing goes.
            for empty in ["widgets/performance-meter", "widgets"] {
                let empty = folder.join(empty);
                let is_used = all
                    .keys()
                    .any(|path| *path != empty && path.starts_with(&empty));
                if !is_used {
                    all.remove(&empty);
                }
            }
        }
        all
    }
}

fn full() -> std::io::Error {
    std::io::Error::other("the disk is full")
}

/// Every step of a write, as it is done.
type Steps = Arc<Mutex<Vec<(WriteStep, PathBuf)>>>;

/// Keeps the steps of each write of `dir`, and fails those `fails` says, by their place and by what
/// they are.
fn watch(
    dir: &mut TemplateDir,
    fails: impl Fn(usize, WriteStep, &Path) -> bool + Send + Sync + 'static,
) -> Steps {
    let steps = Steps::default();
    let kept = Arc::clone(&steps);
    dir.at_each_step(move |step, file| {
        let mut all = kept.lock().unwrap();
        all.push((step, file.to_path_buf()));
        match fails(all.len() - 1, step, file) {
            true => Err(full()),
            false => Ok(()),
        }
    });
    steps
}

fn is(path: &Path, name: &str) -> bool {
    path.ends_with(name)
}

// --- All of it or nothing ---

/// What is new goes apart, both files are looked at, and then they take their places: that of the
/// widget first. What a test makes fail is each of these, so none of them goes without being asked.
#[test]
fn the_widget_goes_before_the_template_and_both_after_they_are_looked_at() {
    for case in CASES {
        let (root, mut dir) = case.bench("order");
        let before = whole(&root);
        let steps = watch(&mut dir, |_, _, _| false);
        case.write(&dir).unwrap();
        assert_eq!(whole(&root), case.wanted(&root, &before), "{}", case.what);

        let steps = steps.lock().unwrap().clone();
        let at = |step: WriteStep, name: &str| {
            let found = steps
                .iter()
                .position(|(one, path)| *one == step && is(path, name));
            found.unwrap_or_else(|| panic!("{}: no {step:?} of {name} in {steps:?}", case.what))
        };
        let widget = [WriteStep::LastLook, WriteStep::InPlace].map(|step| at(step, WIDGET));
        let template =
            [WriteStep::LastLook, WriteStep::InPlace].map(|step| at(step, FOLDER_TEMPLATE_FILE));
        assert!(widget[1] < template[1], "{}: {steps:?}", case.what);
        assert!(
            widget[0].max(template[0]) < widget[1],
            "{}: {steps:?}",
            case.what
        );
        let first_look = widget[0].min(template[0]);
        let mut apart = vec![FOLDER_TEMPLATE_FILE, "images/a.png"];
        if case.to.is_some() {
            apart.extend([WIDGET, GLASS]);
        }
        for name in apart {
            assert!(
                at(WriteStep::Apart, name) < first_look,
                "{}: {name}, {steps:?}",
                case.what
            );
        }
        assert!(
            steps.iter().all(|(step, _)| *step != WriteStep::PutBack),
            "{}",
            case.what
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Whichever fails, and whether the file of the widget was there or not: the folder is as it was, to
/// the last byte, with no file and no folder more. Once it is mended, it is written.
#[test]
fn both_are_written_or_none() {
    for case in CASES {
        let steps = {
            let (root, mut dir) = case.bench("count");
            let steps = watch(&mut dir, |_, _, _| false);
            case.write(&dir).unwrap();
            let _ = std::fs::remove_dir_all(root);
            let steps = steps.lock().unwrap();
            steps.clone()
        };
        assert!(steps.len() >= 6, "{}: {steps:?}", case.what);
        for (at, (step, path)) in steps.iter().enumerate() {
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let what = format!("{}: {step:?} of {file} fails", case.what);
            let (root, mut dir) = case.bench("fails");
            let before = whole(&root);
            watch(&mut dir, move |n, _, _| n == at);

            let why = case.write(&dir).expect_err(&what);

            assert_eq!(whole(&root), before, "{what}");
            // What the system said of writing it, or that it could not be looked at.
            match &why {
                NotWritten::Template(error) => {
                    assert!(error.to_string().contains("the disk is full"), "{what}");
                }
                NotWritten::Changed | NotWritten::WidgetChanged(_) => {
                    assert_eq!(*step, WriteStep::LastLook, "{what}: {why:?}");
                }
                NotWritten::Half(..) => panic!("{what}: nothing is half written"),
            }
            watch(&mut dir, |_, _, _| false);
            case.write(&dir).expect(&what);
            assert_eq!(whole(&root), case.wanted(&root, &before), "{what}");
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

/// The second one fails once the first is in its place: that one goes back to what it was, or away if
/// there was none.
#[test]
fn the_first_is_put_back_when_the_second_fails() {
    for case in CASES {
        let (root, mut dir) = case.bench("back");
        let before = whole(&root);
        let steps = watch(&mut dir, |_, step, path| {
            step == WriteStep::InPlace && is(path, FOLDER_TEMPLATE_FILE)
        });
        let why = case.write(&dir).unwrap_err();
        assert!(
            matches!(why, NotWritten::Template(_)),
            "{}: {why:?}",
            case.what
        );
        let steps = steps.lock().unwrap();
        let last = steps.last().unwrap();
        assert!(
            last.0 == WriteStep::PutBack && is(&last.1, WIDGET),
            "{}: {steps:?}",
            case.what
        );
        assert_eq!(whole(&root), before, "{}", case.what);
        let _ = std::fs::remove_dir_all(root);
    }
}

/// And when that one cannot be put back either, it is told what is left: the widget as it is now,
/// whole and with its picture, and the template as it was. Nobody is told that nothing was written.
#[test]
fn what_is_left_half_written_is_told() {
    for case in CASES {
        let (root, mut dir) = case.bench("half");
        let folder = root.join("t");
        watch(&mut dir, |_, step, path| {
            step == WriteStep::PutBack
                || (step == WriteStep::InPlace && is(path, FOLDER_TEMPLATE_FILE))
        });
        let why = case.write(&dir).unwrap_err();
        let NotWritten::Half(name, error) = &why else {
            panic!("{}: {why:?}", case.what);
        };
        assert_eq!(*name, meter(), "{}", case.what);
        assert!(
            error.to_string().contains("the disk is full"),
            "{}",
            case.what
        );

        let template = std::fs::read_to_string(folder.join(FOLDER_TEMPLATE_FILE)).unwrap();
        assert_eq!(template, TEMPLATE_WAS, "{}", case.what);
        let widget = std::fs::read_to_string(folder.join(WIDGET)).ok();
        assert_eq!(widget.as_deref(), case.to, "{}", case.what);
        if case.to.is_some() {
            let glass = std::fs::read(folder.join(GLASS));
            assert_eq!(
                glass.unwrap(),
                b"glass",
                "{}: what it names is there",
                case.what
            );
        }
        // It is a template all the same, and it can be written from there.
        let pictures = Pictures::new();
        let mut dir = TemplateDir::new(root.clone());
        watch(&mut dir, |_, _, _| false);
        assert_eq!(dir.list().unwrap(), ["t/"], "{}", case.what);
        dir.write_over("t/", &was(case.to), &now(case.to), &pictures)
            .unwrap();
        assert_eq!(dir.read("t/").unwrap().yaml, TEMPLATE_NOW, "{}", case.what);
        let _ = std::fs::remove_dir_all(root);
    }
}

/// As when the light goes between one and the other: there is a template, each file of it is whole, and
/// it is written again over what was left.
#[test]
fn one_that_stops_half_way_is_read_and_written_again() {
    for stops_at in [WIDGET, FOLDER_TEMPLATE_FILE] {
        let case = CASES[0];
        let (root, mut dir) = case.bench("stops");
        dir.at_each_step(move |step, path| {
            assert!(
                step != WriteStep::InPlace || !is(path, stops_at),
                "the light goes"
            );
            Ok(())
        });
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case.write(&dir)));
        assert!(stopped.is_err(), "{stops_at}");

        let dir = TemplateDir::new(root.clone());
        assert_eq!(dir.list().unwrap(), ["t/"], "{stops_at}");
        assert_eq!(dir.read("t/").unwrap().yaml, TEMPLATE_WAS, "{stops_at}");
        let widget = std::fs::read_to_string(root.join("t").join(WIDGET)).unwrap();
        let wanted = if stops_at == WIDGET {
            WIDGET_WAS
        } else {
            WIDGET_NOW
        };
        assert_eq!(widget, wanted, "{stops_at}");
        dir.write_over(
            "t/",
            &was(Some(&widget)),
            &now(Some(WIDGET_NOW)),
            &Pictures::new(),
        )
        .unwrap();
        let widget = std::fs::read_to_string(root.join("t").join(WIDGET)).unwrap();
        assert_eq!(
            (dir.read("t/").unwrap().yaml.as_str(), widget.as_str()),
            (TEMPLATE_NOW, WIDGET_NOW)
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Only the one that changes is written: of the other not even its date is another one.
#[test]
fn the_one_that_does_not_change_is_not_written() {
    for (texts, untouched) in [
        (
            texts(TEMPLATE_WAS, Some(WIDGET_NOW)),
            "t/template.yaml".to_string(),
        ),
        (now(Some(WIDGET_WAS)), format!("t/{WIDGET}")),
    ] {
        let (root, mut dir) = CASES[0].bench("one");
        let file = root.join(&untouched);
        let long_ago =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let times = std::fs::FileTimes::new().set_modified(long_ago);
        let open = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
        open.set_times(times).unwrap();
        drop(open);
        let steps = watch(&mut dir, |_, _, _| false);

        dir.write_over("t/", &was(Some(WIDGET_WAS)), &texts, &Pictures::new())
            .unwrap();

        let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(modified, long_ago, "{untouched}");
        let steps = steps.lock().unwrap();
        assert!(
            steps
                .iter()
                .all(|(step, path)| *step == WriteStep::LastLook || *path != file),
            "{untouched}: {steps:?}"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Really held by another program, which lets it be read: the second one cannot take its place.
#[cfg(windows)]
#[test]
fn a_template_another_program_holds_leaves_both_as_they_were() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    for case in CASES {
        let (root, dir) = case.bench("held");
        let before = whole(&root);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .open(root.join("t").join(FOLDER_TEMPLATE_FILE))
            .unwrap();
        let why = case.write(&dir).unwrap_err();
        drop(held);
        assert!(
            matches!(why, NotWritten::Template(_)),
            "{}: {why:?}",
            case.what
        );
        assert_eq!(whole(&root), before, "{}", case.what);
        case.write(&dir).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }
}

// --- What somebody else does ---

/// What somebody else leaves in the template and in the file of the widget: `None` is that it goes.
type Theirs = (Option<Option<&'static str>>, Option<Option<&'static str>>);

const THEIR_TEMPLATE: &str = "x: 9   # theirs\n";
const THEIR_WIDGET: &str = "version: 1\nlooks: { radar: { turn: 9s } }   # theirs\n";

fn leave(folder: &Path, (template, widget): Theirs) {
    for (path, theirs) in [(FOLDER_TEMPLATE_FILE, template), (WIDGET, widget)] {
        let path = folder.join(path);
        match theirs {
            None => {}
            Some(None) => std::fs::remove_file(path).unwrap(),
            Some(Some(text)) => {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }
    }
}

/// One of them, the other, both, or one that goes: before it is written and right before the first one
/// takes its place. Nothing goes over what they did, even if it is in the file that was not going to
/// change, and it is told which one it is.
#[test]
fn a_widget_file_changed_outside_is_not_written_over() {
    let (edited_t, edited_w) = (Some(Some(THEIR_TEMPLATE)), Some(Some(THEIR_WIDGET)));
    let all: [(&str, Theirs); 6] = [
        ("the template", (edited_t, None)),
        ("the widget", (None, edited_w)),
        ("both", (edited_t, edited_w)),
        ("the template goes", (Some(None), None)),
        ("the widget goes", (None, Some(None))),
        ("both go", (Some(None), Some(None))),
    ];
    let ours = [
        ("both", now(Some(WIDGET_NOW))),
        ("only the template", now(Some(WIDGET_WAS))),
        ("only the widget", texts(TEMPLATE_WAS, Some(WIDGET_NOW))),
        ("the widget is taken away", now(None)),
    ];
    for (theirs, left) in all {
        for (what, ours) in &ours {
            for at_last in [false, true] {
                let what = format!("{theirs}, and {what} of ours, at the last: {at_last}");
                let case = CASES[0];
                let (root, mut dir) = case.bench("outside");
                let folder = root.join("t");
                let (done, first) = (AtomicBool::new(false), folder.clone());
                let wanted = {
                    leave(&folder, left);
                    let wanted = whole(&root);
                    if at_last {
                        // As it was, until then.
                        leave(&folder, (Some(Some(TEMPLATE_WAS)), Some(Some(WIDGET_WAS))));
                        dir.at_each_step(move |step, _| {
                            if step == WriteStep::LastLook && !done.swap(true, Ordering::AcqRel) {
                                leave(&first, left);
                            }
                            Ok(())
                        });
                    }
                    wanted
                };

                let why = dir
                    .write_over("t/", &was(Some(WIDGET_WAS)), ours, &case.pictures())
                    .expect_err(&what);

                assert_eq!(whole(&root), wanted, "{what}");
                let told = match left {
                    (Some(_), None) => vec![NotWritten::Changed],
                    (None, Some(_)) => vec![NotWritten::WidgetChanged(meter())],
                    // Either of them is true.
                    _ => vec![NotWritten::Changed, NotWritten::WidgetChanged(meter())],
                };
                assert!(told.contains(&why), "{what}: {why:?}");
                let _ = std::fs::remove_dir_all(root);
            }
        }
    }
}

/// Where there was none somebody else has made one: it is theirs, whether it was going to be made or not
/// to be touched.
#[test]
fn a_widget_file_somebody_makes_meanwhile_stays() {
    for at_last in [false, true] {
        let case = CASES[1];
        let (root, mut dir) = case.bench("made");
        let folder = root.join("t");
        let theirs: Theirs = (None, Some(Some(THEIR_WIDGET)));
        if at_last {
            let done = AtomicBool::new(false);
            let folder = folder.clone();
            dir.at_each_step(move |step, _| {
                if step == WriteStep::LastLook && !done.swap(true, Ordering::AcqRel) {
                    leave(&folder, theirs);
                }
                Ok(())
            });
        } else {
            leave(&folder, theirs);
        }
        let why = case.write(&dir).unwrap_err();
        assert_eq!(why, NotWritten::WidgetChanged(meter()), "{at_last}");
        let left = files(&root);
        let wanted = BTreeMap::from([
            (folder.join(FOLDER_TEMPLATE_FILE), TEMPLATE_WAS.into()),
            (folder.join(WIDGET), THEIR_WIDGET.into()),
        ]);
        assert_eq!(left, wanted, "{at_last}");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Between one file and the other somebody writes the first: to put back what there was would be to
/// write over them.
#[test]
fn what_somebody_writes_before_it_is_put_back_stays() {
    for case in [CASES[0], CASES[1]] {
        let (root, mut dir) = case.bench("between");
        let file = root.join("t").join(WIDGET);
        let theirs = file.clone();
        dir.at_each_step(move |step, path| {
            if step == WriteStep::InPlace && is(path, FOLDER_TEMPLATE_FILE) {
                std::fs::write(&theirs, THEIR_WIDGET).unwrap();
                return Err(full());
            }
            Ok(())
        });
        assert!(case.write(&dir).is_err(), "{}", case.what);
        let left = std::fs::read_to_string(&file).unwrap();
        assert_eq!(left, THEIR_WIDGET, "{}", case.what);
        let template = std::fs::read_to_string(root.join("t/template.yaml")).unwrap();
        assert_eq!(template, TEMPLATE_WAS, "{}", case.what);
        let _ = std::fs::remove_dir_all(root);
    }
}

/// What is written apart is not written over a file of the user with that name, of either of them.
#[test]
fn what_is_written_apart_of_the_widget_goes_over_no_file() {
    let theirs = "widgets/performance-meter/widget.yaml.new";
    let (root, _) = template_folder(
        "both-apart",
        &[(WIDGET, WIDGET_WAS.as_bytes()), (theirs, b"mine")],
    );
    let dir = TemplateDir::new(root.clone());
    dir.write_over(
        "t/",
        &was(Some(WIDGET_WAS)),
        &now(Some(WIDGET_NOW)),
        &Pictures::new(),
    )
    .unwrap();
    let left = files(&root);
    let wanted = BTreeMap::from([
        (root.join("t/template.yaml"), TEMPLATE_NOW.into()),
        (root.join("t").join(WIDGET), WIDGET_NOW.into()),
        (root.join("t").join(theirs), b"mine".to_vec()),
    ]);
    assert_eq!(left, wanted);
    let _ = std::fs::remove_dir_all(root);
}

/// One marked so that nobody changes it is not changed, nor is the template without it.
#[test]
fn a_widget_file_only_to_be_read_leaves_both() {
    for to in [Some(WIDGET_NOW), None] {
        let (root, dir) = CASES[0].bench("read-only");
        let file = root.join("t").join(WIDGET);
        let writable = std::fs::metadata(&file).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&file, locked).unwrap();
        let before = whole(&root);
        let why = dir.write_over("t/", &was(Some(WIDGET_WAS)), &now(to), &Pictures::new());
        let after = whole(&root);
        std::fs::set_permissions(&file, writable).unwrap();
        assert!(matches!(why, Err(NotWritten::Template(_))), "{why:?}");
        assert_eq!(after, before);
        let _ = std::fs::remove_dir_all(root);
    }
}

/// No link is followed to write it, nor does one give its place to a file: of the file itself, of its
/// folder or of the one of all the widgets.
#[cfg(unix)]
#[test]
fn a_link_on_the_way_to_the_widget_is_not_followed() {
    for link in ["widgets", "widgets/performance-meter", WIDGET] {
        let (root, folder) = template_folder("both-link", &[]);
        let outside = root.join("outside");
        std::fs::create_dir_all(outside.join("performance-meter")).unwrap();
        std::fs::write(outside.join("performance-meter/widget.yaml"), WIDGET_WAS).unwrap();
        let to = match link {
            "widgets" => outside.clone(),
            "widgets/performance-meter" => outside.join("performance-meter"),
            _ => outside.join("performance-meter/widget.yaml"),
        };
        std::fs::create_dir_all(folder.join(link).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&to, folder.join(link)).unwrap();
        let dir = TemplateDir::new(root.clone());
        let before = files(&root);
        for from in [Some(WIDGET_WAS), None] {
            for to in [Some(WIDGET_NOW), None] {
                let why = dir.write_over("t/", &was(from), &now(to), &Pictures::new());
                // With nothing of it read nor to be written, the link is nobody's business.
                assert_eq!(
                    why.is_err(),
                    from.is_some() || to.is_some(),
                    "{link}: {why:?}"
                );
                if why.is_ok() {
                    std::fs::write(folder.join(FOLDER_TEMPLATE_FILE), TEMPLATE_WAS).unwrap();
                }
                assert_eq!(files(&root), before, "{link}");
                let kind = std::fs::symlink_metadata(folder.join(link)).unwrap();
                assert!(kind.file_type().is_symlink(), "{link}");
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A template of a single file has no place for it: it has to be a folder first.
#[test]
fn a_file_alone_takes_nothing_of_a_widget() {
    let (root, dir) = two_templates("both-alone");
    let before = whole(&root);
    let from = Texts::alone("a: 1\n");
    let why = dir.write_over(
        "a.yaml",
        &from,
        &texts("a: 2\n", Some(WIDGET_NOW)),
        &Pictures::new(),
    );
    assert!(why.is_err());
    assert_eq!(whole(&root), before);
    let _ = std::fs::remove_dir_all(root);
}

// --- A folder that is made ---

#[test]
fn a_file_becomes_a_folder_with_what_it_changes_of_its_widgets() {
    let (root, dir) = two_templates("both-folder");
    let case = CASES[1];
    let name = dir
        .into_folder(
            "a.yaml",
            &texts("a: 2\n", Some(WIDGET_NOW)),
            &case.pictures(),
        )
        .unwrap();
    assert_eq!(name, "a/");
    let folder = root.join("a");
    let wanted = BTreeMap::from([
        (folder.join(FOLDER_TEMPLATE_FILE), b"a: 2\n".to_vec()),
        (folder.join(WIDGET), WIDGET_NOW.into()),
        (folder.join(GLASS), b"glass".to_vec()),
        (folder.join("images/a.png"), b"new a".to_vec()),
    ]);
    assert_eq!(files(&folder), wanted);
    assert_eq!(names_in(&root), ["a", "a.yaml", "b.yaml"], "its file stays");
    let _ = std::fs::remove_dir_all(root);
}

/// What the copy says of a widget is what it is given; that of a widget nobody gives it, because it
/// cannot be read, is copied as it is; and the original stays.
#[test]
fn a_copy_has_what_it_is_given_of_each_widget() {
    let clock = WidgetName::new("my-clock").unwrap();
    let files_of_it: [(&str, &[u8]); 5] = [
        (WIDGET, WIDGET_WAS.as_bytes()),
        ("widgets/performance-meter/old.png", b"old"),
        (
            "widgets/my-clock/widget.yaml",
            b"version: 7\nhours: 24   # theirs\n",
        ),
        ("widgets/odd/widget.yaml", b"\xff\xfe not a text"),
        ("images/old.png", b"old"),
    ];
    for to in [Some(WIDGET_NOW), Some(WIDGET_WAS), None] {
        let (from_root, from) = template_folder("both-copied", &files_of_it);
        let to_root = temp_root("both-copy");
        let original = whole(&from_root);
        let package = TemplateDir::new(from_root.clone()).read("t/").unwrap();
        let dir = TemplateDir::new(to_root.clone());
        let mut given = now(to);
        let theirs = "version: 7\nhours: 24   # theirs\n";
        given.widgets.insert(clock.clone(), theirs.into());

        let name = dir.copy_from(&package, &given, "t").unwrap();

        assert_eq!(whole(&from_root), original, "{to:?}");
        let copy = to_root.join(name.trim_end_matches('/'));
        let mut wanted = BTreeMap::new();
        for (path, bytes) in files(&from) {
            wanted.insert(copy.join(path.strip_prefix(&from).unwrap()), bytes);
        }
        wanted.insert(copy.join(FOLDER_TEMPLATE_FILE), TEMPLATE_NOW.into());
        match to {
            Some(text) => wanted.insert(copy.join(WIDGET), text.into()),
            None => wanted.remove(&copy.join(WIDGET)),
        };
        assert_eq!(files(&copy), wanted, "{to:?}");
        let _ = std::fs::remove_dir_all(from_root);
        let _ = std::fs::remove_dir_all(to_root);
    }
}

/// Since it was read somebody left the file of the original so that nobody can read it: what the copy is
/// given is in it all the same, and the original stays as they left it.
#[test]
fn a_copy_has_what_it_is_given_over_a_file_that_is_no_text_any_more() {
    let too_large = vec![b'#'; 64 * 1024 + 1];
    for theirs in [
        &b"version: 1   # m\xeda\n"[..],
        b"\xff\xfev\x00",
        &too_large,
    ] {
        let (from_root, from) = template_folder("both-no-text", &[(WIDGET, WIDGET_WAS.as_bytes())]);
        let package = TemplateDir::new(from_root.clone()).read("t/").unwrap();
        std::fs::write(from.join(WIDGET), theirs).unwrap();
        let to_root = temp_root("both-no-text-copy");
        let dir = TemplateDir::new(to_root.clone());
        let name = dir
            .copy_from(&package, &now(Some(WIDGET_NOW)), "t")
            .unwrap();
        assert_eq!(dir.read(&name).unwrap().texts(), now(Some(WIDGET_NOW)));
        assert_eq!(std::fs::read(from.join(WIDGET)).unwrap(), theirs);
        let _ = std::fs::remove_dir_all(from_root);
        let _ = std::fs::remove_dir_all(to_root);
    }
}

/// What cannot be written in the copy is told, and there is no copy.
#[test]
fn a_copy_that_cannot_have_what_it_is_given_is_none() {
    let (from_root, from) = template_folder("both-no-room", &[]);
    std::fs::create_dir_all(from.join(WIDGET).join("more")).unwrap();
    let package = TemplateDir::new(from_root.clone()).read("t/").unwrap();
    let to_root = temp_root("both-no-room-copy");
    let dir = TemplateDir::new(to_root.clone());
    assert!(dir
        .copy_from(&package, &now(Some(WIDGET_NOW)), "t")
        .is_err());
    assert_eq!(names_in(&to_root), [""; 0]);
    let _ = std::fs::remove_dir_all(from_root);
    let _ = std::fs::remove_dir_all(to_root);
}

/// However many widgets go before it by their names, the file of each one is read, written and copied.
#[test]
fn a_widget_after_many_others_is_as_any_other() {
    let (root, folder) = template_folder("both-many", &[(WIDGET, WIDGET_WAS.as_bytes())]);
    for n in 0..300 {
        let own = folder.join(format!("widgets/a-{n}"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("widget.yaml"), "version: 1\n").unwrap();
    }
    let dir = TemplateDir::new(root.clone());
    let from = dir.read("t/").unwrap().texts();
    assert_eq!(from.widgets.len(), 301);
    let mut to = from.clone();
    to.widgets.insert(meter(), WIDGET_NOW.into());
    dir.write_over("t/", &from, &to, &Pictures::new()).unwrap();
    let package = dir.read("t/").unwrap();
    assert_eq!(package.texts(), to);
    let copy = dir.copy_from(&package, &from, "copy").unwrap();
    assert_eq!(dir.read(&copy).unwrap().texts(), from);
    let _ = std::fs::remove_dir_all(root);
}

/// One half made is none: nothing of it is left, and the next one can be made.
#[test]
fn a_folder_with_a_widget_made_half_way_leaves_nothing() {
    let (root, dir) = two_templates("both-half-made");
    let before = whole(&root);
    // Its picture would have to be a file and a folder.
    let wrong = pictures(&[
        (GLASS, b"glass"),
        ("widgets/performance-meter/glass.png/x.png", b"x"),
    ]);
    let given = texts("a: 2\n", Some(WIDGET_NOW));
    assert!(dir.into_folder("a.yaml", &given, &wrong).is_err());
    assert_eq!(whole(&root), before);
    dir.into_folder("a.yaml", &given, &CASES[1].pictures())
        .unwrap();
    assert!(root.join("a").join(WIDGET).is_file());
    let _ = std::fs::remove_dir_all(root);
}

// --- What makes it fail is only here ---

/// What is left of `source` without what has the attribute of the tests: an item, a field or a
/// statement, up to the line that closes it as far in as the attribute is.
fn released(source: &str) -> String {
    const OF_TESTS: &str = "#[cfg(any(test, feature = \"testing\"))]";
    let mut left = String::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if line.trim() != OF_TESTS {
            if !line.trim_start().starts_with("//") {
                left += line;
                left.push('\n');
            }
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        for line in lines.by_ref() {
            let is_as_far = line.len() - line.trim_start().len() == indent;
            let is_over = line.ends_with([';', ',', '}']) && !line.trim_start().starts_with("//");
            if is_as_far && is_over {
                break;
            }
        }
    }
    left
}

/// The Plinth that is published has nothing that can make a write fail: not in the code, nor because
/// somebody asks for it.
#[test]
fn what_makes_a_write_fail_is_in_no_release() {
    let source = include_str!("../../template_dir.rs");
    let (source, _) = source.split_once("#[cfg(test)]\nmod tests {").unwrap();
    assert!(source.contains("fn at_each_step"));
    let left = released(source);
    for name in [
        "WriteStep",
        "AtStep",
        "at_each_step",
        "at_step",
        "before_last_look",
        "before_apart",
    ] {
        assert!(!left.contains(name), "`{name}` is in a release");
    }
    assert!(left.contains("fn write_over"), "the rest is there");

    let infra = include_str!("../../../Cargo.toml");
    assert!(!infra.contains("default = "), "nothing of it is by default");
    for manifest in [infra, include_str!("../../../../plinth-tauri/Cargo.toml")] {
        let (_, dependencies) = manifest.split_once("\n[dependencies]").unwrap();
        let end = dependencies.find("\n[dev-dependencies]").unwrap();
        let dependencies = &dependencies[..end];
        assert!(!dependencies.contains("testing"), "{dependencies}");
    }
}

/// The steps are asked of a write without a widget too, as of any other: what fails there leaves the
/// folder as it was.
#[test]
fn a_template_alone_is_written_by_the_same_steps() {
    let count = {
        let (root, mut dir) = two_templates("steps-count");
        let asked = Arc::new(AtomicUsize::new(0));
        let all = Arc::clone(&asked);
        dir.at_each_step(move |_, _| {
            all.fetch_add(1, Ordering::AcqRel);
            Ok(())
        });
        let (from, to) = (Texts::alone("a: 1\n"), Texts::alone("a: 2\n"));
        dir.write_over("a.yaml", &from, &to, &Pictures::new())
            .unwrap();
        let _ = std::fs::remove_dir_all(root);
        asked.load(Ordering::Acquire)
    };
    assert_eq!(count, 3, "apart, the last look and in its place");
    for at in 0..count {
        let (root, mut dir) = two_templates("steps-alone");
        let before = whole(&root);
        watch(&mut dir, move |n, _, _| n == at);
        let (from, to) = (Texts::alone("a: 1\n"), Texts::alone("a: 2\n"));
        let why = dir.write_over("a.yaml", &from, &to, &Pictures::new());
        assert!(why.is_err(), "{at}");
        assert_eq!(whole(&root), before, "{at}");
        let _ = std::fs::remove_dir_all(root);
    }
}
