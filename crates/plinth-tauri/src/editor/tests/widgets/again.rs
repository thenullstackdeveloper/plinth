//! What a template changes of a widget, when its save was left by half and when it is gone back to.

use plinth_application::ByHand;
use plinth_infra::template_dir::WriteStep;

use super::*;

const FILE: &str = "widgets/performance-meter/widget.yaml";
const GLASS_FILE: &str = "widgets/performance-meter/glass.svg";

fn put(draft: &mut EditTemplate, look: &str, part: &str, value: EditPart) {
    let name = WidgetName::new("performance-meter").unwrap();
    let looks = draft.widget_looks.entry(name).or_default();
    let parts = looks.entry(word(look)).or_default();
    parts.insert(word(part), value);
}

fn red() -> EditPart {
    EditPart::Colour("#ff2030".into())
}

/// Saves `moment` as the page does, in its turn.
fn save(bench: &Bench, now: &EditorDto, moment: &(u64, EditTemplate)) -> Result<(), EditError> {
    let places = places_of(bench);
    let pictures = BTreeMap::new();
    let asked = Asked {
        draft: &moment.1,
        as_copy: false,
        folder: None,
        pictures: &pictures,
    };
    let numbers = (now.revision, moment.0);
    save_in_turn(&places, &bench.all, now.key.as_deref(), numbers, asked).map(|_| ())
}

/// As it tells the user to do: saved again, what was missing is written, without asking whether somebody
/// else changed the file. And then it is undone whole.
#[test]
fn what_was_left_by_half_is_saved_again_and_undone() {
    for colours in [Some(COLOURS), None] {
        let mut bench = metered("again-half", METERED, colours);
        let before = files_in(&bench.root);
        let (now, _) = bench.open_shown();
        let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
        let changed = of(&first, |draft| {
            put(draft, "radar", "signal", red());
            button(draft, "map").label = "Atlas".into();
        });
        bench.folders.user.at_each_step(|step, path| {
            let is_template = path.ends_with("template.yaml");
            match step == WriteStep::PutBack || (step == WriteStep::InPlace && is_template) {
                true => Err(std::io::Error::other("the disk is full")),
                false => Ok(()),
            }
        });
        let why = save(&bench, &now, &changed).unwrap_err();
        assert!(matches!(why, EditError::HalfSaved { .. }), "{why:?}");
        let half = files_in(&bench.root);
        let more = half.keys().filter(|path| !before.contains_key(*path));
        let file = bench.root.join("user/metered").join(FILE);
        assert!(more.into_iter().all(|path| *path == file), "nothing else");

        bench.folders.user.at_each_step(|_, _| Ok(()));
        save(&bench, &now, &changed).unwrap();
        let text = bench.folders.read(KEY).unwrap().yaml;
        assert!(text.contains("Atlas"), "{text}");
        let file = bench.root.join("user/metered").join(FILE);
        let widget = std::fs::read_to_string(&file).unwrap();
        assert!(widget.contains("#ff2030"), "{widget}");

        let (now, _) = bench.open_shown();
        save(&bench, &now, &first).unwrap();
        assert_eq!(files_in(&bench.root), before);
    }
}

/// Left by half and changed then by somebody else, it is theirs: saved again it is told.
#[test]
fn what_somebody_changes_after_a_half_is_not_written_over() {
    let mut bench = metered("again-theirs", METERED, Some(COLOURS));
    let (now, _) = bench.open_shown();
    let changed = of(&(now.revision, now.template.clone().into()), |draft| {
        put(draft, "radar", "signal", red());
        button(draft, "map").label = "Atlas".into();
    });
    bench.folders.user.at_each_step(|step, path| {
        let is_template = path.ends_with("template.yaml");
        match step == WriteStep::PutBack || (step == WriteStep::InPlace && is_template) {
            true => Err(std::io::Error::other("the disk is full")),
            false => Ok(()),
        }
    });
    save(&bench, &now, &changed).unwrap_err();
    bench.folders.user.at_each_step(|_, _| Ok(()));
    let theirs = "version: 1   # theirs\n";
    let file = bench.root.join("user/metered").join(FILE);
    std::fs::write(&file, theirs).unwrap();
    let why = save(&bench, &now, &changed);
    assert_eq!(why, Err(EditError::WidgetChanged(FILE.into())));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs);
}

/// What is asked of a file that is only changed by hand is refused with why, and not as if somebody had
/// changed it meanwhile.
#[test]
fn a_save_over_what_nobody_could_read_says_why() {
    for (text, why) in [
        (&b"version: 1\n\xff"[..], ByHand::NotYaml),
        (b"version: 2\n", ByHand::UnknownVersion),
        (
            b"version: 1\nlooks: { radar: &a { turn: 2s }, bar: *a }\n",
            ByHand::Shortcuts,
        ),
    ] {
        let bench = metered("again-by-hand", METERED, Some(""));
        std::fs::write(bench.root.join("user/metered").join(FILE), text).unwrap();
        let (now, _) = bench.open_shown();
        let changed = of(&(now.revision, now.template.clone().into()), |draft| {
            put(draft, "gauge", "fill", red());
        });
        let file = FILE.to_string();
        let wanted = EditError::WidgetByHand { file, why };
        assert_eq!(save(&bench, &now, &changed), Err(wanted));
    }
}

/// A glass the file does not say any more is seen as soon as the draft goes back to it, while it is there.
#[test]
fn a_glass_that_is_gone_back_to_is_seen_before_it_is_saved() {
    let bench = metered("again-glass", METERED, None);
    with_glass(
        &bench,
        "version: 1\nlooks: { radar: { glass: glass.svg } }\n",
    );
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let bare = of(&first, |draft| draft.widget_looks.clear());
    desk.save(&bare).unwrap();
    let image = |desk: &Desk<'_>| {
        let looks = asked_of_the_panel(&bench, desk, &first.1);
        let key = looks.widget_keys.get("radar");
        key.and_then(|key| key.image.clone())
    };
    assert_eq!(image(&desk).as_deref(), Some(GLASS_FILE));
    std::fs::remove_file(bench.root.join("user/metered").join(GLASS_FILE)).unwrap();
    assert_eq!(image(&desk), None, "the panel would not have it");
}

/// A widget without a name goes on without one when a part of its look is another: of the template not a
/// byte changes, and it is undone.
#[test]
fn a_part_gives_no_name_to_a_widget_without_one() {
    for named in ["", "languages: { es: { label: \"Mía\" } }, "] {
        let labelled = with(METERED, "label: \"CPU\", widget", &format!("{named}widget"));
        let bench = metered("again-nameless", &labelled, None);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        desk.save(&of(&first, |draft| {
            put(draft, "radar", "signal", red());
        }))
        .unwrap();
        assert_eq!(desk.text(), labelled);
        desk.save(&of(&desk.moment(), |draft| {
            put(draft, "radar", "mark", red());
            button(draft, "map").label = "Atlas".into();
        }))
        .unwrap();
        assert_eq!(desk.text(), with(&labelled, "\"Map\"", "\"Atlas\""));
        desk.save(&first).unwrap();
        assert_eq!(desk.text(), labelled);
    }
}

/// A template of somebody with more in its widgets than what is read: its card says why, a colour is refused
/// with that, what is of the template is saved, and no file of the widgets is another one.
#[test]
fn a_template_with_too_much_of_its_widgets_is_changed_by_hand() {
    let bench = metered("again-many", METERED, Some(COLOURS));
    let widgets = bench.root.join("user/metered/widgets");
    for n in 0..40 {
        let own = widgets.join(format!("a-{n}"));
        std::fs::create_dir_all(&own).unwrap();
        let text = format!("version: 1\n{}", "#".repeat(65_000));
        std::fs::write(own.join("widget.yaml"), text).unwrap();
    }
    let before = files_in(&widgets);
    let (now, opened) = bench.open_shown();
    assert!(now.widgets[0].by_hand.is_some());
    assert!(opened.revision.texts().size() < 64 * 1024);
    let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
    let painted = of(&first, |draft| put(draft, "bar", "fill", red()));
    let wanted = EditError::WidgetByHand {
        file: FILE.into(),
        why: ByHand::TooMuch,
    };
    assert_eq!(save(&bench, &now, &painted), Err(wanted));
    let named = of(&first, |draft| {
        button(draft, "map").label = "Atlas".into();
    });
    save(&bench, &now, &named).unwrap();
    assert!(files_in(&widgets) == before);
    let copy = duplicate_on(&bench.folders, KEY, UiLanguage::English).unwrap();
    let copied = bench.root.join("user").join(copy).join("widgets");
    assert!(files_in(&copied).values().eq(before.values()));
}

/// The last colour there is room for is not saved if what is read would end with it: it could not be undone.
#[test]
fn a_colour_does_not_take_a_template_past_what_is_read() {
    let bench = metered("again-full", METERED, Some(COLOURS));
    let widgets = bench.root.join("user/metered/widgets");
    for n in 0..1023 {
        let own = widgets.join(format!("a-{n}"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("widget.yaml"), "version: 1\n").unwrap();
    }
    let file = bench.root.join("user/metered").join(FILE);
    let full = format!("{COLOURS}# {}\n", "x".repeat(1024 - COLOURS.len() - 3));
    std::fs::write(&file, &full).unwrap();
    let (now, _) = bench.open_shown();
    assert!(now.widgets[0].by_hand.is_none(), "it is read whole");
    let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
    let painted = of(&first, |draft| put(draft, "bar", "fill", red()));
    let why = save(&bench, &now, &painted).unwrap_err();
    assert!(
        matches!(
            &why,
            EditError::WidgetByHand {
                why: ByHand::TooMuch,
                ..
            }
        ),
        "{why:?}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), full);
}
