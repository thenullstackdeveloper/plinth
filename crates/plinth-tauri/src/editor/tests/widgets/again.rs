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
/// with that, what is of the template is saved, and no file of the widgets is another one. The same when the
/// widget has no file there.
#[test]
fn a_template_with_too_much_of_its_widgets_is_changed_by_hand() {
    for own_file in [Some(COLOURS), None] {
        let bench = metered("again-many", METERED, own_file);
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
}

/// The last colour there is room for is not saved if what is read would end with it: it could not be undone.
/// One that is no text has to be opened as well, and takes its room.
#[test]
fn a_colour_does_not_take_a_template_past_what_is_read() {
    let (read, unread) = (&b"version: 1\n"[..], &b"version: 1   # m\xeda\n"[..]);
    for (last, titled) in [(read, false), (unread, false), (unread, true)] {
        let bench = metered("again-full", METERED, Some(COLOURS));
        let widgets = bench.root.join("user/metered/widgets");
        for n in 0..1023 {
            let own = widgets.join(format!("a-{n}"));
            let text = if n == 1022 { last } else { b"version: 1\n" };
            std::fs::create_dir_all(&own).unwrap();
            std::fs::write(own.join("widget.yaml"), text).unwrap();
        }
        let file = bench.root.join("user/metered").join(FILE);
        let full = format!("{COLOURS}# {}\n", "x".repeat(1024 - COLOURS.len() - 3));
        std::fs::write(&file, &full).unwrap();
        let (now, _) = bench.open_shown();
        assert!(now.widgets[0].by_hand.is_none(), "it is read whole");
        let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
        let painted = of(&first, |draft| put(draft, "bar", "fill", red()));
        if titled {
            rename(&bench, KEY, "Fog", "Demo");
        }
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
}

/// Somebody fills the folder past what is read of it, with a draft open that gives its first colour to the
/// widget: it is told when it is saved over, where it could not be undone, and a copy has the colour and none
/// of theirs.
#[test]
fn what_goes_past_what_is_read_meanwhile_is_not_of_the_draft() {
    let bench = metered("again-past", METERED, None);
    let original = bench.root.join("user/metered");
    let (now, opened) = bench.open_shown();
    let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
    let painted = of(&first, |draft| put(draft, "radar", "signal", red()));
    for n in 0..1100 {
        let own = original.join(format!("widgets/b-{n}"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("widget.yaml"), "version: 1\n").unwrap();
    }

    let why = save(&bench, &now, &painted).unwrap_err();
    assert!(matches!(&why, EditError::WidgetChanged(_)), "{why:?}");
    assert!(!original.join(FILE).exists());

    let saved = bench.save_as(&opened, &painted.1, true).unwrap();
    let copy = bench
        .root
        .join("user")
        .join(saved.key.trim_end_matches('/'));
    let widgets = std::fs::read_dir(copy.join("widgets")).unwrap();
    assert_eq!(widgets.count(), 1, "none of theirs");
    let text = std::fs::read_to_string(copy.join(FILE)).unwrap();
    assert!(text.contains("signal"), "{text}");
    assert!(!original.join(FILE).exists());
}

/// The steps that leave a save by half: the template cannot be written, nor the widget put back.
fn by_half(step: WriteStep, path: &Path) -> std::io::Result<()> {
    let is_template = path.ends_with("template.yaml");
    match step == WriteStep::PutBack || (step == WriteStep::InPlace && is_template) {
        true => Err(std::io::Error::other("the disk is full")),
        false => Ok(()),
    }
}

/// A new title after a save by half: the draft goes on with the colours it has, those of before or the new
/// ones, and it can be saved and undone.
#[test]
fn a_title_after_a_half_leaves_the_draft() {
    for keeps_it in [false, true] {
        let mut bench = metered("again-half-title", METERED, Some(COLOURS));
        let (now, _) = bench.open_shown();
        let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
        let changed = of(&first, |draft| {
            put(draft, "radar", "signal", red());
            button(draft, "map").label = "Atlas".into();
        });
        bench.folders.user.at_each_step(by_half);
        let why = save(&bench, &now, &changed).unwrap_err();
        let told = NotSavedDto::new(
            &why,
            UiLanguage::English.reason(&Failure::Technical("full")),
        );
        assert!(told.half_saved && !told.changed);
        let told = serde_json::to_value(&told).unwrap();
        assert_eq!(told["halfSaved"], true);
        bench.folders.user.at_each_step(|_, _| Ok(()));

        rename(&bench, KEY, "Fog", "Demo");
        let other = match keeps_it {
            true => changed.clone(),
            false => of(&first, |draft| button(draft, "map").label = "Chart".into()),
        };
        save(&bench, &now, &other).unwrap();
        let text = bench.folders.read(KEY).unwrap().yaml;
        assert_eq!(said(&text)["metadata"]["name"], "Fog");
        assert!(
            text.contains(if keeps_it { "Atlas" } else { "Chart" }),
            "{text}"
        );
        let file = bench.root.join("user/metered").join(FILE);
        let widget = std::fs::read_to_string(&file).unwrap();
        assert_eq!(widget.contains("#ff2030"), keeps_it, "{widget}");

        let (now, _) = bench.open_shown();
        save(&bench, &now, &first).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), COLOURS);
    }
}

/// The panel of a device with the template has the colour as it is saved, and one with another does not.
#[test]
fn a_colour_reaches_the_other_panels_with_the_template() {
    let mut bench = metered("again-devices", METERED, Some(COLOURS));
    std::fs::write(bench.root.join("user/mine.yaml"), TEMPLATE).unwrap();
    bench.devices = Paired::new(&bench.folders, &[has(KEY), has("mine.yaml")]);
    for n in [1, 2] {
        let device = bench.devices.device(n);
        device.lock().set_widgets(plinths_own());
    }
    let signal = |n: u8| {
        let device = bench.devices.device(n);
        let buttons = device.lock().render().view.page.components;
        let radar = buttons.into_iter().find(|one| one.id == "radar")?;
        Some(radar.widget?.parts["signal"].clone())
    };
    assert_eq!(signal(1).as_deref(), Some("#7dffa0"));
    let mut desk = Desk::new(&bench);
    let painted = of(&desk.moment(), |draft| {
        put(draft, "radar", "signal", red());
    });
    desk.save(&painted).unwrap();
    assert_eq!(signal(1).as_deref(), Some("#ff2030"));
    assert_eq!(signal(2), None);
    assert_eq!(bench.devices.told(), [(1, Changed::Template)]);
}

/// That a colour of the template is over a picture is said, whosever the picture is: of its look, of the
/// button or behind its page. With none of its colours there is nothing to measure.
#[test]
fn a_colour_over_any_picture_is_said() {
    let bench = metered("again-over", METERED, None);
    let desk = Desk::new(&bench);
    let (_, draft) = desk.moment();
    let image = || Some(Picture::File("img/fire.svg".into()));
    let over = |change: &dyn Fn(&mut EditTemplate)| -> bool {
        let mut draft = draft.clone();
        change(&mut draft);
        let looks = asked_of_the_panel(&bench, &desk, &draft);
        looks.widget_colours["radar"].over_image
    };
    let painted = |draft: &mut EditTemplate| put(draft, "radar", "signal", red());
    assert!(!over(&painted));
    assert!(!over(&|draft| button(draft, "radar").look.image = image()));
    let glass = || EditPart::Image(Picture::New(7));
    for (what, behind) in [
        (
            "its glass",
            &(|draft: &mut EditTemplate| put(draft, "radar", "glass", glass()))
                as &dyn Fn(&mut EditTemplate),
        ),
        ("its image", &|draft| {
            button(draft, "radar").look.image = image()
        }),
    ] {
        assert!(
            over(&|draft| {
                painted(draft);
                behind(draft);
            }),
            "{what}"
        );
    }
    // Behind a page it is seen through a key that lets it.
    let through = |draft: &mut EditTemplate| {
        painted(draft);
        let style = &mut button(draft, "radar").look.style;
        style.insert("color.button.background.rest".into(), "#20304080".into());
    };
    assert!(!over(&through));
    for (what, behind) in [
        (
            "the page",
            &(|draft: &mut EditTemplate| draft.pages[0].background = image())
                as &dyn Fn(&mut EditTemplate),
        ),
        ("every page", &|draft| draft.background = image()),
        ("the panel", &|draft| draft.panel_background = image()),
    ] {
        assert!(
            over(&|draft| {
                through(draft);
                behind(draft);
            }),
            "{what}"
        );
    }
}

/// Each reason a file is only changed by hand is said in its own words, in each language its own.
#[test]
fn each_reason_to_change_it_by_hand_is_said_in_every_language() {
    const ALL: [ByHand; 7] = [
        ByHand::NotRead,
        ByHand::NotYaml,
        ByHand::TooLarge,
        ByHand::UnknownVersion,
        ByHand::WrongKind,
        ByHand::Shortcuts,
        ByHand::TooMuch,
    ];
    let mut all = std::collections::BTreeSet::new();
    for language in UiLanguage::ALL {
        for why in ALL {
            let file = FILE.to_string();
            let error = EditError::WidgetByHand { file, why };
            let name = "Mist";
            let said = language
                .reason(&Failure::Edit {
                    name,
                    error: &error,
                })
                .message;
            let names_it = said.contains(&format!("`{FILE}`"));
            assert_eq!(names_it, why != ByHand::TooMuch, "{language:?}: {said}");
            assert!(said.contains("widgets/"), "{language:?}: {said}");
            assert!(all.insert(said.clone()), "{language:?}, {why:?}: {said}");
        }
    }
}
