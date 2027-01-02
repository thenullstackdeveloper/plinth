//! What a template changes of a widget, from the card of a button: it is saved with the template, both
//! or none, and it is undone with it.

use plinth_application::EditLooks;
use plinth_infra::template_dir::{Texts, WriteStep};

use super::*;

const FILE: &str = "widgets/performance-meter/widget.yaml";
const GLASS_FILE: &str = "widgets/performance-meter/glass.svg";

/// As somebody writes it by hand, with what Plinth does not know and with the limits of the template.
const BY_HAND: &str = r##"# The colours of my panel.
version: 1
settings: { cpu_warn: 75 }   # before it is late
looks:
  radar:   # the left one
    signal: "#7dffa0"   # the green
    signal_alarm: '#FF7A5C'
    turn: 2s
    glow: "a thing of tomorrow"
  gauge: { fill: '#33ccff' }
"##;

fn name() -> WidgetName {
    WidgetName::new("performance-meter").unwrap()
}

fn colour(raw: &str) -> EditPart {
    EditPart::Colour(raw.into())
}

/// The looks of the widget in `draft`.
fn looks(draft: &mut EditTemplate) -> &mut EditLooks {
    draft.widget_looks.entry(name()).or_default()
}

fn put(draft: &mut EditTemplate, look: &str, part: &str, value: EditPart) {
    let parts = looks(draft).entry(word(look)).or_default();
    parts.insert(word(part), value);
}

fn paint(draft: &mut EditTemplate, look: &str, part: &str, raw: &str) {
    put(draft, look, part, colour(raw));
}

/// The part as the widget comes, as the page sends it.
fn back(draft: &mut EditTemplate, look: &str, part: &str) {
    let gone = looks(draft).get_mut(&word(look)).unwrap();
    gone.remove(&word(part)).expect("the template changes it");
}

/// All of that look as the widget comes.
fn all_back(draft: &mut EditTemplate, look: &str) {
    looks(draft).remove(&word(look)).expect("it changes it");
}

/// The file of the widget in the folder of the user called `folder`, if there is one.
fn widget_in(bench: &Bench, folder: &str) -> Option<String> {
    std::fs::read_to_string(bench.root.join("user").join(folder).join(FILE)).ok()
}

fn widget_of(bench: &Bench) -> Option<String> {
    widget_in(bench, "metered")
}

/// The page with the pictures it chose and what the user says of a folder: what it has open, saved and
/// opened again as it does.
struct Page<'a> {
    bench: &'a Bench,
    now: EditorDto,
}

impl<'a> Page<'a> {
    fn new(bench: &'a Bench) -> Self {
        let (now, _) = bench.open_shown();
        Self { bench, now }
    }

    fn moment(&self) -> (u64, EditTemplate) {
        (self.now.revision, self.now.template.clone().into())
    }

    fn save(
        &mut self,
        (base, draft): &(u64, EditTemplate),
        pictures: &BTreeMap<u64, Arc<NewPicture>>,
        folder: Option<&str>,
    ) -> Result<SavedDto, EditError> {
        let places = places_of(self.bench);
        let asked = Asked {
            draft,
            as_copy: false,
            folder,
            pictures,
        };
        let numbers = (self.now.revision, *base);
        let key = self.now.key.as_deref();
        let saved = save_in_turn(&places, &self.bench.all, key, numbers, asked)?;
        let saved = SavedDto::of(saved, &self.bench.folders, places.language);
        (self.now, _) = self.bench.open_shown();
        assert!(
            self.now.bases.contains(&saved.revision),
            "it goes on from it"
        );
        Ok(saved)
    }
}

/// `draft` once each new picture is the file `saved` says, as the page has it then.
fn settled(draft: &EditTemplate, saved: &SavedDto) -> EditTemplate {
    let mut draft = draft.clone();
    let looks = draft.buttons.iter_mut().map(|button| &mut button.look);
    let mut all: Vec<&mut Picture> = looks.filter_map(|look| look.image.as_mut()).collect();
    for parts in draft
        .widget_looks
        .values_mut()
        .flat_map(BTreeMap::values_mut)
    {
        for part in parts.values_mut() {
            if let EditPart::Image(picture) = part {
                all.push(picture);
            }
        }
    }
    for picture in all {
        if let Picture::New(id) = picture {
            *picture = Picture::File(saved.pictures[id].clone());
        }
    }
    draft
}

fn glass() -> EditPart {
    EditPart::Image(Picture::New(7))
}

// --- What the page is told ---

/// The parts of each look as the file says them, also before any button has the widget; and as they come
/// they go back.
#[test]
fn the_draft_has_what_the_template_changes() {
    let none: String = METERED
        .replace("- id: gauge\n", "- id: gauge\n        keys: \"g\"\n")
        .lines()
        .filter(|line| !line.contains("widget:"))
        .map(|line| format!("{line}\n"))
        .collect();
    for yaml in [METERED, &none] {
        let bench = metered("looks-sent", yaml, None);
        with_glass(
            &bench,
            &BY_HAND.replace("    turn: 2s\n", "    turn: 2.5s\n    glass: glass.svg\n"),
        );
        let (now, opened) = bench.open_shown();
        let sent = serde_json::to_value(&now.template).unwrap();
        let wanted = serde_json::json!({ "performance-meter": {
            "radar": {
                "signal": { "kind": "colour", "colour": "#7dffa0" },
                "signal_alarm": { "kind": "colour", "colour": "#ff7a5c" },
                "turn": { "kind": "time", "ms": 2500 },
                "glass": { "kind": "image", "image": { "kind": "file", "path": GLASS_FILE } },
            },
            "gauge": { "fill": { "kind": "colour", "colour": "#33ccff" } },
        } });
        assert_eq!(sent["widgetLooks"], wanted);
        assert!(now.images.contains_key(GLASS_FILE), "and its drawing");
        let back: EditTemplateDto = serde_json::from_value(sent).unwrap();
        let back = EditTemplate::from(back);
        assert_eq!(back.widget_looks, opened.template.widget_looks);
        assert_eq!(changes(&opened.template, &back), []);
    }
    // Without a file nothing is sent, and a draft that says nothing is the same.
    let bench = metered("looks-none", METERED, None);
    let sent = serde_json::to_value(bench.open_shown().0.template).unwrap();
    assert_eq!(sent.get("widgetLooks"), None);
}

/// Why it can only be changed by hand is in the card of the widget, each thing with its own words and in
/// the language of Plinth, and nothing is written over what nobody has read.
#[test]
fn what_cannot_be_read_is_not_written_over_and_says_why() {
    let too_large = format!("{BY_HAND}# {}\n", "x".repeat(64 * 1024));
    let cases: [(&str, &[u8]); 7] = [
        ("broken", b"version: 1\nlooks: { radar: {\n"),
        (
            "not a text",
            b"version: 1\nlooks: { radar: { signal: '\xff\xfe' } }\n",
        ),
        (
            "another version",
            b"version: 2\nlooks: { radar: { turn: 2s } }\n",
        ),
        ("no version", b"looks: { radar: { turn: 2s } }\n"),
        ("too large", too_large.as_bytes()),
        (
            "with * and &",
            b"version: 1\nlooks:\n  radar: { signal: &green '#7dffa0', mark: *green }\n",
        ),
        ("of another kind", b"version: 1\nlooks: 3\n"),
    ];
    let mut said = BTreeMap::new();
    for (what, text) in cases {
        let bench = metered("looks-by-hand", METERED, Some(""));
        let file = bench.root.join("user/metered").join(FILE);
        std::fs::write(&file, text).unwrap();
        let before = files_in(&bench.root);
        let mut messages = Vec::new();
        for language in [UiLanguage::English, UiLanguage::Spanish] {
            let all = OpenedTemplates::default();
            let dto = open_on(&bench.folders, &bench.panel, &all, language).unwrap();
            assert_eq!(dto.read_only, None, "{what}: the rest of it can be changed");
            let sent = serde_json::to_value(&dto.widgets[0]).unwrap();
            let why = sent["byHand"]["message"].as_str();
            messages.push(why.unwrap_or_else(|| panic!("{what}: {sent}")).to_string());
        }
        assert_ne!(messages[0], messages[1], "{what}");
        said.insert(what, messages.remove(0));

        let mut page = Page::new(&bench);
        let (base, draft) = page.moment();
        let mut painted = draft.clone();
        paint(&mut painted, "radar", "signal", "#ff2030");
        let refused = page.save(&(base, painted), &BTreeMap::new(), None);
        assert!(refused.is_err(), "{what}: {refused:?}");
        assert_eq!(files_in(&bench.root), before, "{what}");
        // What is of the template is saved, and that file stays.
        let mut named = draft;
        button(&mut named, "map").label = "Atlas".into();
        page.save(&(base, named), &BTreeMap::new(), None)
            .unwrap_or_else(|why| panic!("{what}: {why:?}"));
        assert_eq!(std::fs::read(&file).unwrap(), text, "{what}");
    }
    // With `&` and `*` it is read, and what it says is seen.
    let bench = metered("looks-shortcuts", METERED, None);
    with_glass(
        &bench,
        "version: 1\nlooks:\n  radar: { signal: &green '#7dffa0', mark: *green }\n",
    );
    let (_, mut draft) = Page::new(&bench).moment();
    assert_eq!(
        looks(&mut draft)[&word("radar")][&word("mark")],
        colour("#7dffa0")
    );
    // Each one says its own thing.
    for (one, other) in [
        ("broken", "another version"),
        ("broken", "too large"),
        ("another version", "too large"),
        ("with * and &", "broken"),
    ] {
        assert_ne!(said[one], said[other], "{one}, {other}");
    }
    // And one that is well says nothing, nor does a template without any.
    for text in [Some(COLOURS), None] {
        let bench = metered("looks-well", METERED, text);
        let sent = serde_json::to_value(&bench.open_shown().0.widgets[0]).unwrap();
        assert_eq!(sent.get("byHand"), None);
    }
}

/// The file is a link: what it leads to is not of the template.
#[cfg(unix)]
#[test]
fn a_link_in_its_place_is_only_changed_by_hand() {
    let bench = metered("looks-link", METERED, Some(""));
    let file = bench.root.join("user/metered").join(FILE);
    std::fs::remove_file(&file).unwrap();
    let outside = bench.root.join("outside.yaml");
    std::fs::write(&outside, COLOURS).unwrap();
    std::os::unix::fs::symlink(&outside, &file).unwrap();
    let mut page = Page::new(&bench);
    assert!(page.now.widgets[0].by_hand.is_some());
    let painted = of(&page.moment(), |draft| {
        paint(draft, "radar", "signal", "#ff2030");
    });
    assert!(page.save(&painted, &BTreeMap::new(), None).is_err());
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), COLOURS);
    let kind = std::fs::symlink_metadata(&file).unwrap().file_type();
    assert!(kind.is_symlink());
}

// --- It is saved ---

/// A colour, a time and both: of the file of the widget only that changes, the template does not, and
/// the panel has it.
#[test]
fn a_part_is_saved_beside_the_template() {
    for end in ["\n", "\r\n"] {
        let (yaml, colours) = (METERED.replace('\n', end), BY_HAND.replace('\n', end));
        let bench = metered("looks-saved", &yaml, Some(&colours));
        let mut desk = Desk::new(&bench);
        let changed = of(&desk.moment(), |draft| {
            paint(draft, "radar", "signal", "#ff2030");
            put(draft, "radar", "turn", EditPart::Time(8000));
        });
        desk.save(&changed).unwrap();

        assert_eq!(desk.text(), yaml, "nothing of the template");
        let after = widget_of(&bench).unwrap();
        let old: Vec<&str> = colours.split("\"#7dffa0\"").collect();
        let (middle, tail) = old[1].split_once("2s").unwrap();
        let rest = after.strip_prefix(old[0]).expect("what is before it");
        let rest = rest.strip_suffix(tail).expect("what is after it");
        let (green, slow) = rest.split_once(middle).expect("what is between");
        assert!(
            green.contains("#ff2030") && !green.contains('\n'),
            "{green}"
        );
        assert!(slow.contains('8') && !slow.contains('\n'), "{slow}");

        // What is opened is what was asked: nothing is left to save.
        assert_eq!(changes(&desk.moment().1, &changed.1), []);
        let seen = on_the_panel(&bench);
        assert_eq!(seen["radar"].parts["signal"], "#ff2030");
        assert_eq!(seen["radar"].parts["turn"], "8000ms");
        assert_eq!(seen["gauge"].parts["fill"], "#33ccff", "the others stay");
    }
}

/// The first part makes the file, the last one takes it away with its folders, and the template goes on
/// with the same bytes.
#[test]
fn the_file_comes_with_the_first_part_and_goes_with_the_last() {
    let bench = metered("looks-first", METERED, None);
    let before = files_in(&bench.root);
    let mut desk = Desk::new(&bench);
    let painted = of(&desk.moment(), |draft| {
        paint(draft, "bar", "fill", "#ff2030");
    });
    desk.save(&painted).unwrap();
    assert_eq!(on_the_panel(&bench)["bar"].parts["fill"], "#ff2030");
    let after = files_in(&bench.root);
    assert_eq!(after.len(), before.len() + 1, "{:?}", after.keys());

    let bare = of(&desk.moment(), |draft| all_back(draft, "bar"));
    desk.save(&bare).unwrap();
    assert_eq!(files_in(&bench.root), before);
    assert!(!bench.root.join("user/metered/widgets").exists());
    assert_ne!(on_the_panel(&bench)["bar"].parts["fill"], "#ff2030");
}

/// The limits are of the template, and nothing here touches them: with every look as it comes, the file
/// stays with them alone.
#[test]
fn the_limits_of_the_template_are_never_touched() {
    let limits = "version: 1\nsettings: { cpu_warn: 75, cpu_alarm: 90 }   # mine\n";
    let bench = metered(
        "looks-limits",
        METERED,
        Some(&format!(
            "{limits}looks:\n  radar: {{ turn: 2s }}\n  gauge: {{ fill: \"#33ccff\" }}\n"
        )),
    );
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let bare = of(&first, |draft| {
        all_back(draft, "radar");
        all_back(draft, "gauge");
    });
    desk.save(&bare).unwrap();
    assert_eq!(widget_of(&bench).as_deref(), Some(limits));
    assert_eq!(on_the_panel(&bench)["radar"].numbers["warn"], 75);
    // Nor do they go when the template changes another thing, and the file comes back with the looks.
    desk.save(&first).unwrap();
    assert!(widget_of(&bench).unwrap().starts_with(limits));
    assert!(widget_of(&bench).unwrap().contains("turn: 2s"));
}

/// What it says that this Plinth does not take, or that is out of its range, is not in the way of the
/// rest, and stays.
#[test]
fn what_is_not_understood_stays_when_another_part_changes() {
    let odd = "version: 1\nlooks:\n  sonar: { ping: \"#112233\" }\n  radar: { turn: 99s, echo: \"#445566\", mark: red, signal: \"#7dffa0\" }\n";
    let bench = metered("looks-odd", METERED, Some(odd));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let painted = of(&first, |draft| paint(draft, "radar", "signal", "#ff2030"));
    desk.save(&painted).unwrap();
    let after = widget_of(&bench).unwrap();
    assert!(after.contains("#ff2030"), "{after}");
    assert_eq!(after.replace("#ff2030", "#7dffa0"), odd);
    desk.save(&first).unwrap();
    assert_eq!(widget_of(&bench).unwrap(), odd);
}

/// A draft that says what no part takes is told, and nothing is written as if it were done.
#[test]
fn a_part_that_would_be_lost_is_told() {
    let file = |path: &str| EditPart::Image(Picture::File(path.into()));
    let cases: [(&str, &str, &str, EditPart); 9] = [
        ("no colour", "radar", "signal", colour("red")),
        ("half a colour", "radar", "signal", colour("#fff")),
        ("too fast", "radar", "turn", EditPart::Time(0)),
        ("out of its range", "radar", "turn", EditPart::Time(20_001)),
        ("of another kind", "radar", "signal", EditPart::Time(4000)),
        ("no such part", "radar", "fill_warn", colour("#ff2030")),
        ("no such look", "sonar", "signal", colour("#ff2030")),
        (
            "an icon",
            "radar",
            "glass",
            EditPart::Image(Picture::Named("lucide:cpu".into())),
        ),
        ("of another folder", "radar", "glass", file("img/fire.svg")),
    ];
    let bench = metered("looks-lost", METERED, Some(COLOURS));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let before = files_in(&bench.root);
    for (what, look, part, value) in cases {
        let wrong = of(&first, |draft| put(draft, look, part, value));
        let refused = desk.save(&wrong);
        assert!(refused.is_err(), "{what}");
        assert_eq!(files_in(&bench.root), before, "{what}");
    }
    // And one the page sends with a word that is none.
    let mut sent = serde_json::to_value(EditTemplateDto::from(first.1.clone())).unwrap();
    sent["widgetLooks"]["performance-meter"]["radar"]["Not a word"] =
        serde_json::json!({ "kind": "colour", "colour": "#ff2030" });
    if let Ok(read) = serde_json::from_value::<EditTemplateDto>(sent) {
        let wrong = (first.0, EditTemplate::from(read));
        assert!(desk.save(&wrong).is_err());
        assert_eq!(files_in(&bench.root), before);
    }
}

// --- All of it or nothing ---

/// What was going to be saved fails at each step of it: the files are as they were and so is the panel,
/// it is told, and the same draft is saved the next time.
#[test]
fn a_save_that_fails_half_way_leaves_everything_as_it_was() {
    let cases: [(&str, Option<&str>); 2] = [("changed", Some(BY_HAND)), ("made", None)];
    for (what, colours) in cases {
        let bench_of = || metered("looks-fails", METERED, colours);
        let draft_of = |bench: &Bench| {
            of(&Page::new(bench).moment(), |draft| {
                paint(draft, "radar", "signal", "#ff2030");
                put(draft, "radar", "glass", glass());
                button(draft, "map").label = "Atlas".into();
            })
        };
        let steps = {
            let mut bench = bench_of();
            let asked = Arc::new(Mutex::new(Vec::new()));
            let all = Arc::clone(&asked);
            bench.folders.user.at_each_step(move |step, _| {
                all.lock().unwrap().push(step);
                Ok(())
            });
            let draft = draft_of(&bench);
            Page::new(&bench)
                .save(&draft, &chosen(7, fire()), None)
                .unwrap();
            let steps = asked.lock().unwrap();
            steps.clone()
        };
        assert!(steps.len() >= 7, "{what}: {steps:?}");
        for (at, step) in steps.iter().enumerate() {
            let what = format!("{what}: {at}, {step:?}");
            let mut bench = bench_of();
            let (draft, before) = (draft_of(&bench), bench.everything());
            let asked = std::sync::atomic::AtomicUsize::new(0);
            bench.folders.user.at_each_step(move |_, _| {
                match asked.fetch_add(1, Ordering::AcqRel) == at {
                    true => Err(std::io::Error::other("the disk is full")),
                    false => Ok(()),
                }
            });
            let mut page = Page::new(&bench);
            let why = page.save(&draft, &chosen(7, fire()), None).unwrap_err();
            assert!(bench.everything() == before, "{what}: {why:?}");
            let is_told = match &why {
                EditError::System(why) => why.contains("the disk is full"),
                EditError::Changed | EditError::WidgetChanged(_) => *step == WriteStep::LastLook,
                _ => false,
            };
            assert!(is_told, "{what}: {why:?}");
            // The one that fails is not there the next time.
            page.save(&draft, &chosen(7, fire()), None)
                .unwrap_or_else(|why| panic!("{what}: {why:?}"));
            assert_eq!(on_the_panel(&bench)["radar"].parts["signal"], "#ff2030");
        }
    }
}

/// The template cannot be written, nor the other put back: it is said which one is the new one, in every
/// language, and never that nothing was saved.
#[test]
fn a_save_that_is_left_half_way_says_what_there_is() {
    let mut bench = metered("looks-half", METERED, Some(BY_HAND));
    let draft = of(&Page::new(&bench).moment(), |draft| {
        paint(draft, "radar", "signal", "#ff2030");
        button(draft, "map").label = "Atlas".into();
    });
    bench.folders.user.at_each_step(|step, path| {
        let is_template = path.ends_with("template.yaml");
        match step == WriteStep::PutBack || (step == WriteStep::InPlace && is_template) {
            true => Err(std::io::Error::other("the disk is full")),
            false => Ok(()),
        }
    });
    let why = Page::new(&bench)
        .save(&draft, &BTreeMap::new(), None)
        .unwrap_err();
    let EditError::HalfSaved { file, why: system } = &why else {
        panic!("{why:?}");
    };
    assert_eq!(file, FILE);
    assert!(system.contains("the disk is full"), "{system}");
    assert!(widget_of(&bench).unwrap().contains("#ff2030"));
    assert_eq!(bench.folders.read(KEY).unwrap().yaml, METERED);
    told_apart(&why, &EditError::System(system.clone()));
}

/// What is said of `error` is in each language its own, says which file it is, and is not what is said
/// of `other`.
fn told_apart(error: &EditError, other: &EditError) {
    let mut all = std::collections::BTreeSet::new();
    for language in UiLanguage::ALL {
        let say = |error| {
            language
                .reason(&Failure::Edit {
                    name: "Mist",
                    error,
                })
                .message
        };
        let said = say(error);
        assert!(said.contains(&format!("`{FILE}`")), "{language:?}: {said}");
        assert_ne!(said, say(other), "{language:?}");
        assert!(all.insert(said.clone()), "{language:?}: {said}");
    }
}

// --- What somebody else does ---

/// Before it is saved and right before it is written: nothing goes over what they did in either of them,
/// and it is said which one it is. What is saved in a copy has it all the same.
#[test]
fn what_somebody_else_changes_of_the_widget_stays() {
    let theirs = BY_HAND.replace("2s", "9s   # theirs");
    for (what, left) in [("another one", Some(theirs.as_str())), ("it goes", None)] {
        for (at_last, with_template) in [(false, false), (false, true), (true, false), (true, true)]
        {
            let what =
                format!("{what}, at the last: {at_last}, with the template: {with_template}");
            let mut bench = metered("looks-outside", METERED, Some(BY_HAND));
            let mut page_draft = Page::new(&bench).moment();
            paint(&mut page_draft.1, "radar", "signal", "#ff2030");
            if with_template {
                button(&mut page_draft.1, "map").label = "Atlas".into();
            }
            let file = bench.root.join("user/metered").join(FILE);
            let mut wanted = files_in(&bench.root);
            match left {
                Some(theirs) => wanted.insert(file.clone(), theirs.as_bytes().to_vec()),
                None => wanted.remove(&file),
            };
            let (left, done) = (
                left.map(str::to_string),
                std::sync::atomic::AtomicBool::new(false),
            );
            let act = move || {
                if !done.swap(true, Ordering::AcqRel) {
                    match &left {
                        Some(theirs) => std::fs::write(&file, theirs).unwrap(),
                        None => std::fs::remove_file(&file).unwrap(),
                    }
                }
            };
            if at_last {
                bench.folders.user.at_each_step(move |step, _| {
                    if step == WriteStep::LastLook {
                        act();
                    }
                    Ok(())
                });
            } else {
                act();
            }
            let generation = |bench: &Bench| bench.panel.lock().unwrap().render().generation;
            let (now, before) = (bench.open_shown_as(&page_draft), generation(&bench));

            let why = bench.save(&now, &page_draft.1).unwrap_err();

            assert_eq!(why, EditError::WidgetChanged(FILE.into()), "{what}");
            assert_eq!(files_in(&bench.root), wanted, "{what}");
            assert_eq!(
                generation(&bench),
                before,
                "{what}: the panel has what it had"
            );
            told_apart(&why, &EditError::Changed);
            let sent = NotSavedDto::new(
                &why,
                UiLanguage::English.reason(&Failure::Edit {
                    name: "Mist",
                    error: &why,
                }),
            );
            assert!(sent.changed, "{what}: it is asked what to do with it");

            let copy = bench.save_as(&now, &page_draft.1, true).unwrap();
            let folder = copy.key.trim_end_matches('/');
            let copied = widget_in(&bench, folder).unwrap();
            assert!(
                copied.contains("#ff2030") && !copied.contains("theirs"),
                "{what}: {copied}"
            );
            assert_eq!(
                files_in(&bench.root.join("user/metered"))
                    .get(&bench.root.join("user/metered").join(FILE)),
                wanted.get(&bench.root.join("user/metered").join(FILE)),
                "{what}"
            );
        }
    }
}

/// A colour is changed, another program leaves the file so that it is no text, and the user picks a copy: it is
/// said that it changed, and the copy has the colours of the draft and all it was made of, to go on from
/// there. What they left in the original stays.
#[test]
fn a_copy_has_the_colours_though_the_file_cannot_be_read_any_more() {
    let too_large = vec![b'#'; 64 * 1024 + 1];
    for theirs in [
        &b"version: 1   # m\xeda\n"[..],
        b"\xff\xfev\x00",
        &too_large,
    ] {
        let bench = metered("looks-no-text", METERED, Some(BY_HAND));
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let changed = of(&first, |draft| paint(draft, "radar", "signal", "#ff2030"));
        let file = bench.root.join("user/metered").join(FILE);
        std::fs::write(&file, theirs).unwrap();
        assert_eq!(
            desk.save(&changed),
            Err(EditError::WidgetChanged(FILE.into()))
        );

        desk.save_as(&changed, true).unwrap();
        let copy = desk.now.key.clone().unwrap();
        let folder = copy.trim_end_matches('/');
        let painted = with(BY_HAND, "#7dffa0", "#ff2030");
        assert_eq!(widget_in(&bench, folder), Some(painted));
        assert_eq!(on_the_panel(&bench)["radar"].parts["signal"], "#ff2030");
        assert_eq!(changes(&desk.moment().1, &changed.1), []);
        assert_eq!(std::fs::read(&file).unwrap(), theirs, "theirs");
        desk.save(&first).unwrap();
        assert_eq!(widget_in(&bench, folder).as_deref(), Some(BY_HAND));
    }
}

/// With every look as the widget comes in the draft, the copy has no file of it: nor the one that nobody can
/// read now, which was not what it was made of.
#[test]
fn a_copy_without_colours_has_no_file_that_cannot_be_read() {
    let colours = "version: 1\nlooks: { radar: { turn: 2s } }\n";
    let bench = metered("looks-none-no-text", METERED, Some(colours));
    let mut desk = Desk::new(&bench);
    let bare = of(&desk.moment(), |draft| all_back(draft, "radar"));
    let file = bench.root.join("user/metered").join(FILE);
    std::fs::write(&file, b"\xff\xfe").unwrap();
    desk.save_as(&bare, true).unwrap();
    let copy = desk.now.key.clone().unwrap();
    let folder = bench.root.join("user").join(copy.trim_end_matches('/'));
    assert!(!folder.join("widgets").exists());
}

/// What there is of a file of a widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum There {
    Nothing,
    Read,
    /// Another one that is read too.
    Other,
    Unread,
}

impl There {
    fn bytes(self) -> Option<&'static [u8]> {
        match self {
            Self::Nothing => None,
            Self::Read => Some(BY_HAND.as_bytes()),
            Self::Other => Some(b"version: 1\nlooks: { radar: { turn: 9s } }   # theirs\n"),
            Self::Unread => Some(b"version: 1   # m\xeda\n"),
        }
    }

    fn put(self, file: &Path) {
        let _ = std::fs::remove_file(file);
        if let Some(bytes) = self.bytes() {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
    }
}

/// What the draft does with the widget of Plinth; it always changes a name too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Paints,
    Nothing,
    TakesBack,
}

/// Every way the file of a widget was when the template was opened, every one somebody has left it in since,
/// and whatever the draft does with it, for the widget of Plinth and for one it does not know. Either the copy
/// is the draft, with what it can be undone to, or it is said that it is not made and the draft is there. The
/// original is always as they left it.
#[test]
fn a_copy_is_the_draft_whatever_somebody_did_to_the_file() {
    use There::{Nothing, Other, Read, Unread};
    const CLOCK: &str = "widgets/my-clock/widget.yaml";
    let (mut made, mut told) = (0, 0);
    for file in [FILE, CLOCK] {
        for opened in [Nothing, Read, Unread] {
            for since in [Nothing, Read, Other, Unread] {
                for does in [Does::Paints, Does::Nothing, Does::TakesBack] {
                    if does == Does::TakesBack && (file, opened) != (FILE, Read) {
                        continue;
                    }
                    let what = format!("{file}: {opened:?}, then {since:?}; the draft: {does:?}");
                    let bench = metered("looks-table", METERED, None);
                    let original = bench.root.join("user/metered");
                    opened.put(&original.join(file));
                    let mut desk = Desk::new(&bench);
                    let first = desk.moment();
                    let changed = of(&first, |draft| {
                        button(draft, "map").label = "Atlas".into();
                        match does {
                            Does::Paints => paint(draft, "radar", "signal", "#ff2030"),
                            Does::Nothing => {}
                            Does::TakesBack => draft.widget_looks.clear(),
                        }
                    });
                    since.put(&original.join(file));
                    let before = files_in(&bench.root);

                    let saved = desk.save_as(&changed, true);

                    let is_by_hand = file == FILE && opened == Unread && does == Does::Paints;
                    let is_mended = opened == Unread && matches!(since, Read | Other);
                    if is_by_hand || is_mended {
                        told += 1;
                        let why = saved.expect_err(&what);
                        let is_it = match &why {
                            EditError::WidgetByHand { .. } => is_by_hand,
                            EditError::WidgetChanged(path) => path == file,
                            _ => false,
                        };
                        assert!(is_it, "{what}: {why:?}");
                        assert!(files_in(&bench.root) == before, "{what}: nothing is made");
                        assert_eq!(bench.shown().as_deref(), Some(KEY), "{what}");
                        continue;
                    }
                    made += 1;
                    saved.unwrap_or_else(|why| panic!("{what}: {why:?}"));
                    let copy = desk.now.key.clone().unwrap();
                    let copy = bench.root.join("user").join(copy.trim_end_matches('/'));
                    let there = |path: &str| std::fs::read(copy.join(path)).ok();
                    // What was not read is as it is: it is of nobody's draft.
                    let was = match opened {
                        Unread => since.bytes(),
                        _ => opened.bytes(),
                    };
                    let was = was.map(<[u8]>::to_vec);
                    if file == CLOCK || does == Does::Nothing {
                        assert_eq!(there(file), was, "{what}");
                    }
                    let meter = there(FILE).filter(|_| opened != Unread || file == CLOCK);
                    let meter = meter.map(|bytes| String::from_utf8(bytes).unwrap());
                    match does {
                        Does::Paints => {
                            let text = meter.unwrap_or_default();
                            assert_eq!(said_signal(&text).as_deref(), Some("#ff2030"), "{what}");
                            assert!(!text.contains("theirs"), "{what}: {text}");
                        }
                        Does::TakesBack => {
                            let text = meter.unwrap_or_default();
                            assert!(
                                !text.contains("#7dffa0") && !text.contains("theirs"),
                                "{what}"
                            );
                            assert!(text.contains("cpu_warn: 75"), "{what}: {text}");
                        }
                        Does::Nothing => {}
                    }
                    assert_eq!(changes(&desk.moment().1, &changed.1), [], "{what}");
                    let after = files_in(&copy);

                    // It is undone and done again there.
                    desk.save(&first)
                        .unwrap_or_else(|why| panic!("{what}: {why:?}"));
                    assert_eq!(there(file), was, "{what}: undone");
                    assert!(!desk.text().contains("Atlas"), "{what}: undone");
                    desk.save(&changed)
                        .unwrap_or_else(|why| panic!("{what}: {why:?}"));
                    assert_eq!(files_in(&copy), after, "{what}: done again");
                    // And the original is as they left it.
                    for (path, bytes) in before {
                        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{what}: {path:?}");
                    }
                    assert_eq!(original.join(file).exists(), since != Nothing, "{what}");
                }
            }
        }
    }
    assert_eq!((made, told), (42, 10), "every case is looked at");
}

/// What could not be read is still known after a save and after a new title: the copy made then has it.
#[test]
fn a_copy_after_a_save_or_a_title_has_what_cannot_be_read() {
    for titled in [false, true] {
        let bench = metered("looks-still-unread", METERED, None);
        let file = bench.root.join("user/metered").join(FILE);
        There::Unread.put(&file);
        let (now, _) = bench.open_shown();
        let first: (u64, EditTemplate) = (now.revision, now.template.clone().into());
        let named = |name: &str| {
            of(&first, |draft| {
                button(draft, "map").label = name.into();
            })
        };
        let save = |as_copy: bool, revision: u64, moment: &(u64, EditTemplate)| {
            let asked = Asked {
                draft: &moment.1,
                as_copy,
                folder: None,
                pictures: &BTreeMap::new(),
            };
            let numbers = (revision, moment.0);
            save_in_turn(&places_of(&bench), &bench.all, Some(KEY), numbers, asked).unwrap()
        };
        // Nobody opens it again in between: what is known is what is kept.
        let revision = match titled {
            true => {
                rename(&bench, KEY, "Fog", "Demo");
                first.0
            }
            false => save(false, first.0, &named("Atlas")).number,
        };
        let copy = save(true, revision, &named("Chart")).key;
        let copied = bench.root.join("user").join(copy.trim_end_matches('/'));
        let there = std::fs::read(copied.join(FILE)).ok();
        assert_eq!(there.as_deref(), There::Unread.bytes(), "titled: {titled}");
    }
}

/// The signal of the radar that `text`, the file of a widget, says.
fn said_signal(text: &str) -> Option<String> {
    let at = text.find("signal: ")? + "signal: ".len();
    let rest = &text[at..];
    let from = rest.find('#')?;
    Some(rest[from..from + 7].to_string())
}

/// It was not there when the template was opened, and only a name was changed: what somebody else has made
/// since is not of the draft, and the copy has none.
#[test]
fn a_copy_has_no_file_somebody_made_meanwhile() {
    let bench = metered("looks-appears", METERED, None);
    let mut page_draft = Page::new(&bench).moment();
    button(&mut page_draft.1, "map").label = "Atlas".into();
    let file = bench.root.join("user/metered").join(FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, BY_HAND).unwrap();
    let now = bench.open_shown_as(&page_draft);
    let why = bench.save(&now, &page_draft.1).unwrap_err();
    assert_eq!(why, EditError::WidgetChanged(FILE.into()));
    let saved = bench.save_as(&now, &page_draft.1, true).unwrap();
    let copy = saved.key.trim_end_matches('/');
    assert_eq!(widget_in(&bench, copy), None);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), BY_HAND);
}

/// A copy that cannot have them is not made: it is told, the panel goes on with the one it had, and the draft
/// is there to be saved once it is mended.
#[test]
fn a_copy_that_cannot_have_the_colours_leaves_the_draft() {
    let bench = metered("looks-copy-fails", METERED, Some(BY_HAND));
    let mut desk = Desk::new(&bench);
    let changed = of(&desk.moment(), |draft| {
        paint(draft, "radar", "signal", "#ff2030");
    });
    let file = bench.root.join("user/metered").join(FILE);
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(file.join("more")).unwrap();
    let before = names_in_user(&bench);
    let why = desk.save_as(&changed, true).unwrap_err();
    assert!(matches!(why, EditError::System(_)), "{why:?}");
    assert_eq!(names_in_user(&bench), before);
    assert_eq!(bench.shown().as_deref(), Some(KEY));

    std::fs::remove_dir_all(&file).unwrap();
    desk.save_as(&changed, true).unwrap();
    let copy = desk.now.key.clone().unwrap();
    let colours = widget_in(&bench, copy.trim_end_matches('/')).unwrap();
    assert_eq!(colours, with(BY_HAND, "#7dffa0", "#ff2030"));
}

impl Bench {
    /// What was opened for the text `moment` is made of.
    fn open_shown_as(&self, moment: &(u64, EditTemplate)) -> Arc<Opened> {
        self.all.get(Some(KEY), moment.0, moment.0).unwrap()
    }
}

/// Read again it is another one: the page has what they wrote, and cannot go back to what was before.
#[test]
fn a_widget_changed_outside_leaves_nothing_to_go_back_to() {
    let bench = metered("looks-again", METERED, Some(BY_HAND));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    desk.save(&of(&first, |draft| {
        paint(draft, "radar", "signal", "#ff2030")
    }))
    .unwrap();
    let theirs = BY_HAND.replace("#7dffa0", "#0000ff");
    std::fs::write(bench.root.join("user/metered").join(FILE), &theirs).unwrap();
    desk.now = bench.open_shown().0;
    assert_eq!(desk.now.bases, [desk.now.revision]);
    let (_, mut draft) = desk.moment();
    assert_eq!(
        looks(&mut draft)[&word("radar")][&word("signal")],
        colour("#0000ff")
    );
    assert_eq!(desk.save(&first), Err(EditError::OriginalGone));
    assert_eq!(widget_of(&bench), Some(theirs));
}

// --- Undone ---

/// Both come back at once, as many times as it is asked: where the file was changed, where it was made
/// and where it was taken away.
#[test]
fn undoing_after_a_save_brings_both_back() {
    type Case<'a> = (&'a str, Option<&'a str>, &'a dyn Fn(&mut EditTemplate));
    let bare = "version: 1\nlooks:\n  radar: { turn: 2s }\n";
    let cases: [Case<'_>; 4] = [
        ("changed", Some(BY_HAND), &|draft| {
            paint(draft, "radar", "signal", "#ff2030");
            back(draft, "radar", "turn");
        }),
        ("made", None, &|draft| {
            paint(draft, "bar", "fill", "#ff2030")
        }),
        ("taken away", Some(bare), &|draft| all_back(draft, "radar")),
        ("only the widget", Some(BY_HAND), &|draft| {
            all_back(draft, "gauge");
        }),
    ];
    for (what, colours, change) in cases {
        let bench = metered("looks-undo", METERED, colours);
        let mut desk = Desk::new(&bench);
        let first = desk.moment();
        let before = files_in(&bench.root);
        let changed = of(&first, |draft| {
            change(draft);
            if what != "only the widget" {
                button(draft, "map").label = "Atlas".into();
                draft.buttons.retain(|button| button.id != "gauge");
            }
        });
        desk.save(&changed)
            .unwrap_or_else(|why| panic!("{what}: {why:?}"));
        let after = files_in(&bench.root);
        assert_ne!(after, before, "{what}");
        for _ in 0..3 {
            desk.save(&first)
                .unwrap_or_else(|why| panic!("{what}: {why:?}"));
            assert_eq!(files_in(&bench.root), before, "{what}");
            let has_folder = bench.root.join("user/metered/widgets").exists();
            assert_eq!(has_folder, colours.is_some(), "{what}");
            desk.save(&changed)
                .unwrap_or_else(|why| panic!("{what}: {why:?}"));
            assert_eq!(files_in(&bench.root), after, "{what}");
        }
        desk.save(&first).unwrap();
        let seen = on_the_panel(&bench);
        assert_eq!(
            seen,
            on_the_panel(&metered("looks-undone", METERED, colours)),
            "{what}"
        );
    }
}

/// Step by step, with other things saved between: each text of before comes with what its widgets had.
#[test]
fn each_moment_comes_back_with_its_colours() {
    let bench = metered("looks-moments", METERED, Some(BY_HAND));
    let mut desk = Desk::new(&bench);
    let mut moments = vec![desk.moment()];
    let mut all = vec![files_in(&bench.root)];
    let steps: [&dyn Fn(&mut EditTemplate); 4] = [
        &|draft| paint(draft, "radar", "signal", "#ff2030"),
        &|draft| button(draft, "map").tap = key("n"),
        &|draft| {
            all_back(draft, "gauge");
            button(draft, "bar").label = "Load".into();
        },
        &|draft| paint(draft, "bar", "fill", "#102030"),
    ];
    for step in steps {
        desk.save(&of(&desk.moment(), step)).unwrap();
        moments.push(desk.moment());
        all.push(files_in(&bench.root));
    }
    for at in (0..moments.len()).rev().chain([2, 0, 3]) {
        desk.save(&moments[at]).unwrap();
        assert_eq!(files_in(&bench.root), all[at], "{at}");
    }
}

/// One that is back is changed from what it had then, and not from what there is now.
#[test]
fn what_is_changed_once_it_is_back_is_all_that_changes() {
    let bench = metered("looks-changed-back", METERED, Some(BY_HAND));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    desk.save(&of(&first, |draft| {
        back(draft, "radar", "signal");
        back(draft, "radar", "turn");
    }))
    .unwrap();
    // The signal goes from it again, and the rest of it is as it was.
    desk.save(&of(&first, |draft| back(draft, "radar", "signal")))
        .unwrap();
    let after = widget_of(&bench).unwrap();
    assert!(
        !after.contains("#7dffa0") && after.contains("turn: 2s"),
        "{after}"
    );
    assert!(after.contains("# before it is late"), "{after}");
}

/// How much is kept to go back to counts both: the files of the widgets are as large as the templates.
#[test]
fn what_is_kept_to_undo_counts_the_widgets_too() {
    let bench = metered("looks-kept", METERED, None);
    let (_, opened) = bench.open_shown();
    let all = OpenedTemplates::default();
    let with = |n: usize| {
        let text = format!("# {n} {}", "x".repeat(KEPT_BEFORE / 4));
        let revision = Revision::of(Texts {
            template: METERED.into(),
            widgets: BTreeMap::from([(name(), text)]),
        });
        Opened {
            base: revision.clone(),
            revision,
            ..(*opened).clone()
        }
    };
    let mut number = all.read(with(0));
    for n in 1..6 {
        number = all.saved(number, with(n), None);
    }
    // Three fit, and the one there is now.
    assert_eq!(all.bases(number).len(), 4);
}

// --- One that becomes a folder ---

/// A template of the user that is a file alone, with a radar, on the panel.
fn alone_with_a_radar(test: &str) -> (Bench, String) {
    let bench = alone(test, &[association("game.exe", "The game", "mine.yaml")]);
    let radar = "      - { id: radar, position: { row: 0, col: 2 }, label: \"CPU\", widget: { name: performance-meter } }\n";
    let yaml = with(
        &titled(TEMPLATE, r#""Mist""#),
        "      - { id: map,",
        &format!("{radar}      - {{ id: map,"),
    );
    std::fs::write(bench.root.join("user/mine.yaml"), &yaml).unwrap();
    let package = read(&bench.folders, Some("mine.yaml")).unwrap();
    let mut panel = bench.panel.lock().unwrap();
    panel.set_widgets(plinths_own());
    panel.put_edited(&package).unwrap();
    drop(panel);
    (bench, yaml)
}

/// A colour asks too, and a colour with a picture asks the same once: with a no it is all as it was, and
/// with a yes there is a folder with both, for the applications too. From then on nothing is asked.
#[test]
fn a_single_file_asks_before_the_folder() {
    type Change<'a> = &'a dyn Fn(&mut EditTemplate);
    let with_a_picture: Change<'_> = &|draft| {
        paint(draft, "radar", "signal", "#ff2030");
        put(draft, "radar", "glass", glass());
        button(draft, "map").look.image = Some(Picture::New(8));
    };
    let cases: [(&str, Change<'_>, &[&str]); 3] = [
        (
            "a colour",
            &|draft| paint(draft, "radar", "signal", "#ff2030"),
            &[],
        ),
        (
            "a time",
            &|draft| put(draft, "radar", "turn", EditPart::Time(2000)),
            &[],
        ),
        (
            "with pictures",
            with_a_picture,
            &["widgets/performance-meter/fire.svg", "images/water.svg"],
        ),
    ];
    for (what, change, pictures) in cases {
        let (bench, yaml) = alone_with_a_radar("looks-asks");
        let mut page = Page::new(&bench);
        let changed = of(&page.moment(), change);
        let before = bench.everything();
        let mut chosen = chosen(7, fire());
        chosen.insert(8, Arc::new(picture("water.svg", "water")));

        let why = page.save(&changed, &chosen, None).err();
        assert_eq!(why, Some(EditError::NeedsFolder("mine".into())), "{what}");
        assert!(
            bench.everything() == before,
            "{what}: with a no it is as it was"
        );

        let saved = page.save(&changed, &chosen, Some("mine")).unwrap();
        assert_eq!(saved.key, "mine/", "{what}");
        assert_eq!(bench.mine(), ["mine/"], "{what}: the file is gone");
        let folder = bench.root.join("user/mine");
        let mut wanted: Vec<_> = ["template.yaml", FILE]
            .iter()
            .chain(pictures)
            .map(|path| folder.join(path))
            .collect();
        wanted.sort();
        let there = files_in(&folder);
        assert_eq!(there.keys().cloned().collect::<Vec<_>>(), wanted, "{what}");
        assert_eq!(bench.shown().as_deref(), Some("mine/"), "{what}");
        assert_eq!(bench.store.load().unwrap()[0].template, "mine/", "{what}");
        if what == "a colour" {
            assert_eq!(bench.folders.read("mine/").unwrap().yaml, yaml);
            assert_eq!(on_the_panel(&bench)["radar"].parts["signal"], "#ff2030");
        }
        // Once: what comes after goes in it.
        let more = of(&page.moment(), |draft| {
            paint(draft, "radar", "mark", "#00ff00")
        });
        assert_eq!(
            page.save(&more, &chosen, None).unwrap().key,
            "mine/",
            "{what}"
        );
    }
    // Nor is anything asked for what changes nothing.
    let (bench, yaml) = alone_with_a_radar("looks-asks-nothing");
    let mut page = Page::new(&bench);
    let same = of(&page.moment(), |draft| {
        looks(draft).entry(word("radar")).or_default();
    });
    assert_eq!(
        page.save(&same, &BTreeMap::new(), None).unwrap().key,
        "mine.yaml"
    );
    assert_eq!(bench.file(), yaml);
}

/// What was done before it was a folder is undone in it: there is no file of the widget then, and done
/// again there is.
#[test]
fn undoing_to_before_it_was_a_folder_brings_both_back() {
    let (bench, yaml) = alone_with_a_radar("looks-undo-folder");
    let mut page = Page::new(&bench);
    let first = page.moment();
    let changed = of(&first, |draft| {
        paint(draft, "radar", "signal", "#ff2030");
        button(draft, "map").label = "Atlas".into();
    });
    page.save(&changed, &BTreeMap::new(), Some("mine")).unwrap();
    let text = || bench.folders.read("mine/").unwrap().yaml;
    let (after, colours) = (text(), widget_in(&bench, "mine"));
    assert!(colours.is_some() && after != yaml);
    for _ in 0..2 {
        page.save(&first, &BTreeMap::new(), None).unwrap();
        assert_eq!((text(), widget_in(&bench, "mine")), (yaml.clone(), None));
        page.save(&changed, &BTreeMap::new(), None).unwrap();
        assert_eq!(
            (text(), widget_in(&bench, "mine")),
            (after.clone(), colours.clone())
        );
    }
}

/// What is asked says that it is for the colours too, and not only for the pictures.
#[test]
fn why_it_has_to_be_a_folder_speaks_of_colours() {
    let error = EditError::NeedsFolder("Mist".into());
    for (language, pictures, colours) in [
        (UiLanguage::English, "pictures", "colour"),
        (UiLanguage::Spanish, "imágenes", "color"),
        (UiLanguage::French, "images", "couleur"),
        (UiLanguage::German, "Bild", "Farb"),
        (UiLanguage::BrazilianPortuguese, "imagens", "cor"),
        (UiLanguage::Polish, "obraz", "kolor"),
    ] {
        let said = language
            .reason(&Failure::Edit {
                name: "Mist",
                error: &error,
            })
            .message;
        for word in [pictures, colours] {
            let is_there = said.to_lowercase().contains(&word.to_lowercase());
            assert!(is_there, "{language:?}, `{word}`: {said}");
        }
    }
}

// --- Copies, titles and the rest of what is done to a template ---

/// One of Plinth is never written: what was changed is in its copy, with the rest of its folder, and it
/// is undone there. What cannot be read goes as it is.
#[test]
fn a_builtin_is_copied_with_its_widgets() {
    let mut bench = Bench::showing("looks-builtin", None, None, &[]);
    let root = bench.root.join("builtin/metered");
    let own = metered("looks-original", METERED, Some(BY_HAND));
    with_glass(&own, BY_HAND);
    for (path, bytes) in files_in(&own.root.join("user/metered")) {
        let to = root.join(path.strip_prefix(own.root.join("user/metered")).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, bytes).unwrap();
    }
    let clock = root.join("widgets/my-clock/widget.yaml");
    std::fs::create_dir_all(clock.parent().unwrap()).unwrap();
    std::fs::write(&clock, b"version: 7\n\xff").unwrap();
    let key = "builtin:metered/";
    let mut panel = Panel::new(
        &read(&bench.folders, Some(key)).unwrap(),
        StaticKeybindProvider::none(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        PANEL_SIZE,
    )
    .expect("the template loads")
    .named(Some(key.into()));
    panel.set_widgets(plinths_own());
    bench.panel = Arc::new(Mutex::new(panel));
    let original = files_in(&root);

    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let changed = of(&first, |draft| paint(draft, "radar", "signal", "#ff2030"));
    desk.save(&changed).unwrap();

    assert_eq!(files_in(&root), original, "that of Plinth stays");
    let copy = desk.now.key.clone().unwrap();
    let folder = copy.trim_end_matches('/').to_string();
    let colours = widget_in(&bench, &folder).unwrap();
    assert_eq!(colours, with(BY_HAND, "#7dffa0", "#ff2030"));
    let copied = bench.root.join("user").join(&folder);
    for path in [GLASS_FILE, "widgets/my-clock/widget.yaml", "img/fire.svg"] {
        let bytes = std::fs::read(copied.join(path)).unwrap();
        assert_eq!(bytes, original[&root.join(path)], "{path}");
    }
    // Undone it is as it was, in the copy; and with nothing of the looks there is no file of them.
    desk.save(&first).unwrap();
    assert_eq!(widget_in(&bench, &folder).as_deref(), Some(BY_HAND));
    desk.save(&changed).unwrap();
    assert_eq!(widget_in(&bench, &folder), Some(colours));
    assert_eq!(files_in(&root), original);
}

/// All of them as they come, saved in a copy: nothing of what the original changes comes back with the
/// folder that is copied.
#[test]
fn a_copy_of_one_without_its_colours_has_none() {
    let colours = "version: 1\nlooks: { radar: { turn: 2s } }\n";
    let bench = metered("looks-copy", METERED, Some(colours));
    let (_, opened) = bench.open_shown();
    let mut draft = opened.template.clone();
    all_back(&mut draft, "radar");
    let saved = bench.save_as(&opened, &draft, true).unwrap();
    let folder = saved.key.trim_end_matches('/');
    assert_eq!(widget_in(&bench, folder), None);
    assert!(!bench
        .root
        .join("user")
        .join(folder)
        .join("widgets")
        .exists());
    assert_eq!(
        widget_of(&bench).as_deref(),
        Some(colours),
        "the original stays"
    );
}

/// A new title is only of the template; a draft that was open goes on, and what it goes back to has both.
#[test]
fn a_title_leaves_the_widgets_and_what_can_be_undone() {
    let yaml = METERED;
    let bench = metered("looks-title", yaml, Some(BY_HAND));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let changed = of(&first, |draft| paint(draft, "radar", "signal", "#ff2030"));
    desk.save(&changed).unwrap();
    let colours = widget_of(&bench);
    let open = of(&desk.moment(), |draft| {
        paint(draft, "bar", "fill", "#102030")
    });

    rename(&bench, KEY, "Fog", "Demo");

    assert_eq!(widget_of(&bench), colours, "only the template is written");
    desk.save(&open).unwrap();
    assert_eq!(said(&desk.text())["metadata"]["name"], "Fog");
    assert!(widget_of(&bench).unwrap().contains("#102030"));
    desk.save(&first).unwrap();
    assert_eq!(said(&desk.text())["metadata"]["name"], "Fog");
    assert_eq!(widget_of(&bench).as_deref(), Some(BY_HAND));
}

/// What is done to a whole template takes what it changes of its widgets with it, as it is written.
#[test]
fn a_template_is_duplicated_made_from_another_and_deleted_with_its_widgets() {
    let bench = metered("looks-library", METERED, None);
    with_glass(&bench, BY_HAND);
    let broken = bench.root.join("user/metered/widgets/my-clock/widget.yaml");
    std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
    std::fs::write(&broken, b"version: 7\n\xff").unwrap();
    let original = files_in(&bench.root.join("user/metered"));
    let language = UiLanguage::English;
    let copy = duplicate_on(&bench.folders, KEY, language).unwrap();
    let (made, _) = create_on(&bench.folders, "Fog", "", Some(KEY), language).unwrap();
    for one in [&copy, &made] {
        let folder = bench.root.join("user").join(one.trim_end_matches('/'));
        for (path, bytes) in &original {
            let path = path.strip_prefix(bench.root.join("user/metered")).unwrap();
            if path != Path::new("template.yaml") {
                assert_eq!(
                    &std::fs::read(folder.join(path)).unwrap(),
                    bytes,
                    "{one}: {path:?}"
                );
            }
        }
        assert_eq!(files_in(&folder).len(), original.len(), "{one}");
    }
    assert_eq!(files_in(&bench.root.join("user/metered")), original);
    bench.folders.user.remove(&copy).unwrap();
    assert!(!bench
        .root
        .join("user")
        .join(copy.trim_end_matches('/'))
        .exists());
    assert_eq!(files_in(&bench.root.join("user/metered")), original);
}

// --- Its pictures ---

/// It goes in the folder of its widget, and not with those of the buttons; the panel has it.
#[test]
fn a_new_glass_goes_in_the_folder_of_its_widget() {
    for colours in [None, Some(BY_HAND)] {
        let bench = metered("looks-glass", METERED, colours);
        let mut page = Page::new(&bench);
        let first = page.moment();
        let before = files_in(&bench.root);
        let changed = of(&first, |draft| {
            put(draft, "radar", "glass", glass());
            put(draft, "radar", "glass_alarm", glass());
            put(draft, "gauge", "glass_warn", glass());
            put(draft, "bar", "glass_warn", glass());
        });
        let saved = page.save(&changed, &chosen(7, fire()), None).unwrap();
        let file = "widgets/performance-meter/fire.svg";
        assert_eq!(saved.pictures, BTreeMap::from([(7, file.to_string())]));
        let folder = bench.root.join("user/metered");
        assert_eq!(std::fs::read(folder.join(file)).unwrap(), *fire().bytes);
        assert!(!folder.join("images").exists());
        let text = widget_of(&bench).unwrap();
        assert!(!text.contains("widgets/"), "from its own folder: {text}");
        assert_eq!(changes(&page.moment().1, &settled(&changed.1, &saved)), []);
        assert!(page.now.images.contains_key(file));
        let panel = bench.panel.lock().unwrap();
        let mut shown = panel.loaded_template().images().iter();
        assert!(shown.any(|asset| *asset.bytes == *fire().bytes));
        drop(panel);
        // One that is not used any more stays, as those of the buttons do.
        page.save(&first, &BTreeMap::new(), None).unwrap();
        let mut left = files_in(&bench.root);
        assert!(left.remove(&folder.join(file)).is_some());
        assert_eq!(left, before);
    }
}

/// The same bytes that are there already are that file; another one with its name has another name, and
/// nothing goes over it.
#[test]
fn a_glass_that_is_there_already_is_not_written_twice() {
    for (there, wanted) in [
        (fire().bytes.to_vec(), "widgets/performance-meter/fire.svg"),
        (
            b"of the user".to_vec(),
            "widgets/performance-meter/fire-2.svg",
        ),
    ] {
        let bench = metered("looks-same", METERED, Some(BY_HAND));
        let file = bench
            .root
            .join("user/metered/widgets/performance-meter/fire.svg");
        std::fs::write(&file, &there).unwrap();
        let count = files_in(&bench.root).len();
        let mut page = Page::new(&bench);
        let changed = of(&page.moment(), |draft| {
            put(draft, "radar", "glass", glass())
        });
        let saved = page.save(&changed, &chosen(7, fire()), None).unwrap();
        assert_eq!(saved.pictures[&7], wanted);
        assert_eq!(std::fs::read(&file).unwrap(), there);
        let more = usize::from(wanted.ends_with("fire-2.svg"));
        assert_eq!(files_in(&bench.root).len(), count + more);
    }
}

/// The same picture behind a button and behind a widget: each one has it where it can be written, and the
/// page, which has one file for each of them, goes on with both.
#[test]
fn a_picture_of_a_button_and_of_a_widget_is_seen_in_both() {
    let bench = metered("looks-both", METERED, None);
    let mut page = Page::new(&bench);
    let changed = of(&page.moment(), |draft| {
        put(draft, "radar", "glass", glass());
        button(draft, "map").look.image = Some(Picture::New(7));
    });
    let saved = page.save(&changed, &chosen(7, fire()), None).unwrap();
    assert_eq!(changes(&page.moment().1, &settled(&changed.1, &saved)), []);
    let (_, mut now) = page.moment();
    for picture in [
        button(&mut now, "map").look.image.clone(),
        match &looks(&mut now)[&word("radar")][&word("glass")] {
            EditPart::Image(picture) => Some(picture.clone()),
            other => panic!("{other:?}"),
        },
    ] {
        let Some(Picture::File(path)) = picture else {
            panic!("{picture:?}");
        };
        let bytes = std::fs::read(bench.root.join("user/metered").join(&path)).unwrap();
        assert_eq!(bytes, *fire().bytes, "{path}");
    }
}

/// C43: that of the warning is saved, goes back alone to what the widget comes with, and is there again
/// once that is undone. The radar has none.
#[test]
fn the_glass_of_the_warning_is_saved_and_goes_back() {
    for look in ["gauge", "bar"] {
        let bench = metered("looks-warning", METERED, Some(BY_HAND));
        let mut page = Page::new(&bench);
        let changed = of(&page.moment(), |draft| {
            put(draft, look, "glass_warn", glass());
            put(draft, look, "fill_warn", colour("#ffcc00"));
        });
        page.save(&changed, &chosen(7, fire()), None).unwrap();
        let text = widget_of(&bench).unwrap();
        assert!(text.contains("glass_warn: \"fire.svg\""), "{text}");
        let with = page.moment();
        let changed = of(&with, |draft| back(draft, look, "glass_warn"));
        page.save(&changed, &BTreeMap::new(), None).unwrap();
        let without = widget_of(&bench).unwrap();
        assert!(!without.contains("glass_warn"), "{without}");
        assert!(without.contains("fill_warn"), "the other stays: {without}");
        page.save(&with, &BTreeMap::new(), None).unwrap();
        assert_eq!(widget_of(&bench).unwrap(), text);

        let wrong = of(&page.moment(), |draft| {
            put(draft, "radar", "glass_warn", glass())
        });
        let refused = page.save(&wrong, &chosen(7, fire()), None);
        assert!(refused.is_err(), "the radar has none: {refused:?}");
        assert_eq!(widget_of(&bench).unwrap(), text);
    }
}

/// It counts with those the template has already, in files and in bytes: one that would be left out when
/// it is loaded is told, and not saved as if it were seen.
#[test]
fn a_glass_there_is_no_room_for_is_told() {
    for (look, part) in [("radar", "glass"), ("gauge", "glass_warn")] {
        no_room_for(look, part);
    }
}

fn no_room_for(look: &str, part: &str) {
    const MIB: usize = 1024 * 1024;
    let radar = |yaml: String| {
        with(
            &yaml,
            "keys: \"a\", label: \"B0\"",
            "label: \"B0\", widget: { name: performance-meter }",
        )
    };
    for (test, there, bytes, new, fits) in [
        ("looks-63", 63, 0, 0, true),
        ("looks-64", 64, 0, 0, false),
        ("looks-15-mib", 15, MIB, MIB, true),
        ("looks-16-mib", 16, MIB, 0, false),
    ] {
        let bench = full_as(test, there, bytes, radar);
        bench.panel.lock().unwrap().set_widgets(plinths_own());
        let mut one = fire();
        one.bytes = weighing("new", new).into();
        let pictures = chosen(7, one);
        let mut page = Page::new(&bench);
        let changed = of(&page.moment(), |draft| put(draft, look, part, glass()));
        let before = bench.everything();
        let saved = page.save(&changed, &pictures, None);
        if fits {
            assert!(saved.is_ok(), "{test}, {part}: {saved:?}");
            let changes = bench.panel.lock().unwrap().loaded_template().images().len();
            assert_eq!(changes, there + 1, "{test}: the panel has it");
            continue;
        }
        let why = saved.unwrap_err();
        let EditError::Template(TemplateError::Invalid(invalid)) = &why else {
            panic!("{test}: {why:?}");
        };
        assert!(
            matches!(&invalid.code, InvalidCode::TemplateAssetsTooLarge { files, .. } if *files == there + 1),
            "{test}: {why:?}"
        );
        assert!(bench.everything() == before, "{test}");
        // In the place of the picture of a button there is room.
        let other = of(&changed, |draft| button(draft, "b5").look.image = None);
        let saved = page.save(&other, &pictures, None);
        assert!(saved.is_ok(), "{test}, {part}: {saved:?}");
    }
}

// --- How they are seen ---

/// What is chosen is in the small panel before it is saved, in every button with that look, and then the
/// panel has the same.
#[test]
fn the_small_panel_has_the_parts_of_the_draft() {
    let more = "      - { id: second, position: { row: 1, col: 3 }, label: \"RAM\", widget: { name: performance-meter, look: radar, params: { measure: memory } } }\n      - { id: map,";
    let yaml = with(METERED, "      - { id: map,", more);
    let bench = metered("looks-small", &yaml, Some(COLOURS));
    let mut desk = Desk::new(&bench);
    let first = desk.moment();
    let before = in_small(&bench, &desk, &first.1);
    let changed = of(&first, |draft| {
        paint(draft, "radar", "signal", "#ff2030");
        put(draft, "radar", "turn", EditPart::Time(8000));
        back(draft, "gauge", "fill");
        paint(draft, "bar", "fill", "#102030");
    });
    let small = in_small(&bench, &desk, &changed.1);
    for id in ["radar", "second"] {
        assert_eq!(small[id].parts["signal"], "#ff2030", "{id}");
        assert_eq!(small[id].parts["turn"], "8000ms", "{id}");
        assert_eq!(small[id].parts["signal_alarm"], "#ff7a5c", "{id}");
    }
    let bare = metered("looks-small-bare", &yaml, None);
    assert_eq!(small["gauge"], on_the_panel(&bare)["gauge"]);
    assert_eq!(small["bar"].parts["fill"], "#102030");
    assert_eq!(
        in_small(&bench, &desk, &first.1),
        before,
        "it is of each draft"
    );

    desk.save(&changed).unwrap();
    assert_eq!(small, on_the_panel(&bench));
    // And what it goes back to is seen as it was.
    assert_eq!(in_small(&bench, &desk, &first.1), before);
}

/// A new glass is in its keys by the name the page has for it, and goes from them with the draft.
#[test]
fn a_new_glass_is_seen_before_it_is_saved() {
    let bench = metered("looks-small-glass", METERED, None);
    let desk = Desk::new(&bench);
    let changed = of(&desk.moment(), |draft| {
        put(draft, "radar", "glass", glass());
        put(draft, "bar", "glass", EditPart::Image(Picture::New(8)));
        put(draft, "bar", "glass_warn", EditPart::Image(Picture::New(9)));
    });
    bench.pictures_of(&desk, &changed.1, |looks| {
        assert_eq!(looks.widget_keys["radar"].image.as_deref(), Some("new:7"));
        assert_eq!(looks.widget_keys["bar"].image.as_deref(), Some("new:8"));
        assert!(!looks.widget_keys.contains_key("gauge"));
    });
    // C43: in the warning, its own.
    let warning = plinth_application::OnePlugin {
        settings: BTreeMap::from([(word("cpu_warn"), ParamValue::Number(40))]),
        ..Default::default()
    };
    choose(&bench, warning);
    bench.pictures_of(&desk, &changed.1, |looks| {
        assert_eq!(looks.widget_keys["radar"].image.as_deref(), Some("new:7"));
        assert_eq!(looks.widget_keys["bar"].image.as_deref(), Some("new:9"));
    });
    choose(&bench, plinth_application::OnePlugin::default());
    bench.pictures_of(&desk, &desk.moment().1, |looks| {
        assert_eq!(looks.widget_keys, BTreeMap::new());
    });
}

impl Bench {
    /// How `draft` looks, as the page is answered.
    fn pictures_of(&self, desk: &Desk<'_>, draft: &EditTemplate, see: impl FnOnce(LooksDto)) {
        see(asked_of_the_panel(self, desk, draft));
    }
}

/// What the card has of each colour is how it is painted in the level it is of: that of the drawing, moved
/// if it has to be to be seen, and that of the key once it is past a limit. In each theme.
#[test]
fn the_card_has_each_colour_as_it_is_painted() {
    /// The level in which a part is painted, and whether it is of the key.
    fn level_of(part: &str) -> (&str, Option<&str>) {
        let (name, level) = match part.rsplit_once('_') {
            Some((name, level @ ("warn" | "alarm"))) => (name, level),
            _ if part == "mark" => (part, "warn"),
            _ => (part, "ok"),
        };
        let token = match name {
            "key" => Some("background-rest"),
            "text" => Some("text-rest"),
            "border" => Some("border"),
            _ => None,
        };
        (level, token)
    }
    let limits = [
        ("ok", ""),
        ("warn", "settings: { cpu_warn: 30, memory_warn: 30 }\n"),
        (
            "alarm",
            "settings: { cpu_warn: 30, cpu_alarm: 40, memory_warn: 30, memory_alarm: 40 }\n",
        ),
    ];
    for theme in ["default", "neon", "mosaico", "continuo", "arte", "cristal"] {
        let yaml = with(METERED, "grid:", &format!("theme: {theme}\ngrid:"));
        let mut compared = 0;
        for (level, limits) in limits {
            let colours =
                format!("version: 1\n{limits}looks: {{ gauge: {{ fill: \"#33ccff\" }} }}\n");
            let bench = metered("looks-painted", &yaml, Some(&colours));
            let desk = Desk::new(&bench);
            let looks = asked_of_the_panel(&bench, &desk, &desk.moment().1);
            let ids: Vec<&String> = looks.widget_colours.keys().collect();
            assert_eq!(ids, ["bar", "gauge", "radar"], "{theme}: only the widgets");
            assert_eq!(looks.widget_colours["gauge"].colours["fill"], "#33ccff");
            for (id, its) in &looks.widget_colours {
                let drawn = &looks.widgets[id];
                assert_eq!(drawn.level, level, "{theme}, {id}");
                let look = drawn.look.split('/').nth(1).unwrap();
                let mut cards = desk.now.widgets[0].looks.iter();
                let parts = &cards.find(|one| one.id == look).unwrap().parts;
                let of_colour = parts.iter().filter(|part| part.kind == "colour");
                let mut wanted: Vec<&str> = of_colour.map(|part| part.id.as_str()).collect();
                wanted.sort_unstable();
                let told: Vec<&str> = its.colours.keys().map(String::as_str).collect();
                assert_eq!(
                    told, wanted,
                    "{theme}, {id}: each colour it has, and no other"
                );
                for (part, colour) in &its.colours {
                    let what = format!("{theme}, {id}.{part}");
                    assert!(colour.starts_with('#'), "{what}: {colour}");
                    let painted = match level_of(part) {
                        (of, None) if of == level => &drawn.parts[part],
                        (of, Some(token)) if of == level => {
                            let name = format!("--plinth-color-button-{token}");
                            &looks.widget_keys[id].vars[&name]
                        }
                        _ => continue,
                    };
                    assert_eq!(colour, painted, "{what}");
                    compared += 1;
                }
            }
        }
        // Nine of the radar and nine of each of the others, without their pictures and its turn.
        assert_eq!(compared, 6 + 9 + 9, "{theme}");
    }
}

/// A colour the widget comes with is never told as one that is not seen, if it could be moved; one that
/// is written is used as it is, and it is told once and by its worst.
#[test]
fn a_colour_that_is_not_told_from_its_key_is_said() {
    let bench = metered("looks-badly", METERED, None);
    let desk = Desk::new(&bench);
    let (_, draft) = desk.moment();
    let failures = |draft: &EditTemplate, id: &str| -> Vec<(String, bool, f64)> {
        let looks = asked_of_the_panel(&bench, &desk, draft);
        let all = looks.widget_colours[id].failures.clone().into_iter();
        all.map(|one| (one.part, one.ratio < one.required, one.required))
            .collect()
    };
    for id in ["radar", "gauge", "bar"] {
        assert_eq!(failures(&draft, id), [], "{id}: as it comes");
    }
    let background = asked_of_the_panel(&bench, &desk, &draft)
        .buttons
        .into_iter()
        .find(|one| one.button == "radar")
        .unwrap();
    let background = background.vars["--plinth-color-button-background-rest"].clone();
    let mut badly = draft.clone();
    paint(&mut badly, "radar", "signal", &background);
    assert_eq!(failures(&badly, "radar"), [("signal".into(), true, 3.0)]);
    assert_eq!(failures(&badly, "gauge"), [], "only where that look is");
    let looks = asked_of_the_panel(&bench, &desk, &badly);
    assert_eq!(
        looks.widget_colours["radar"].colours["signal"], background,
        "as it is written"
    );
    assert_eq!(looks.widgets["radar"].parts["signal"], background);

    // The letters of a key past its limit, on that key.
    let mut letters = draft.clone();
    paint(&mut letters, "bar", "key_alarm", "#801010");
    paint(&mut letters, "bar", "text_alarm", "#801818");
    let said = failures(&letters, "bar");
    assert!(said.contains(&("text_alarm".into(), true, 4.5)), "{said:?}");

    // Over a picture nobody can measure it.
    put(&mut badly, "radar", "glass", glass());
    assert_eq!(failures(&badly, "radar"), []);
}

// --- The fake backend ---

/// What the three commands say of each draft the page makes of the looks: the fake backend of `ui/e2e` is
/// checked against it.
#[test]
fn what_the_page_asks_of_a_look_is_answered() {
    let bench = metered("looks-asked", METERED, Some(COLOURS));
    let desk = Desk::new(&bench);
    let opened = bench.open_shown_as(&desk.moment());
    let cases: [Case<'_>; 8] = [
        ("as it is", &|_| {}),
        ("another signal", &|draft| {
            paint(draft, "radar", "signal", "#ff2030")
        }),
        ("one that lets things through", &|draft| {
            paint(draft, "radar", "signal", "#ff203080")
        }),
        ("another turn", &|draft| {
            put(draft, "radar", "turn", EditPart::Time(12_500))
        }),
        ("the first part of a look", &|draft| {
            paint(draft, "bar", "fill", "#102030")
        }),
        ("one back", &|draft| back(draft, "radar", "signal")),
        ("all of a look back", &|draft| all_back(draft, "radar")),
        ("a new glass", &|draft| {
            put(draft, "radar", "glass", glass())
        }),
    ];
    let situation = Situation::of(&*bench.panel.lock().unwrap());
    let asked: Vec<serde_json::Value> = cases
        .iter()
        .map(|(name, change)| {
            let mut draft = opened.template.clone();
            change(&mut draft);
            let sent = serde_json::to_value(EditTemplateDto::from(draft)).unwrap();
            let read: EditTemplateDto = serde_json::from_value(sent.clone()).unwrap();
            let draft = EditTemplate::from(read);
            let checked = super::check_with(&opened, &draft, &situation, &chosen(7, fire()));
            let problem = checked.as_ref().err();
            let problem = problem.map(|why| problem_of(why, "metered", UiLanguage::English));
            let looks = asked_of_the_panel(&bench, &desk, &draft);
            let after = checked
                .ok()
                .map(|checked| EditTemplateDto::from(checked.template));
            serde_json::json!({
                "name": name,
                "draft": sent,
                "widgets": looks.widgets,
                "widgetKeys": looks.widget_keys,
                "widgetColours": looks.widget_colours,
                "problem": problem,
                "after": after,
            })
        })
        .collect();
    assert!(
        asked.iter().all(|one| one["problem"].is_null()),
        "{asked:#?}"
    );
    let answered = serde_json::json!({ "opened": desk.now.template, "asked": asked });
    shared_with_the_page("editor-widget-looks.json", &answered);
}
