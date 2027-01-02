//! The radars of Night Shift in the buttons: with the colours and the glasses the template gives them, and
//! changed in the copy of the user that is made of it.

use super::*;

const METERS: &str = "widgets/performance-meter";

/// The colours its `widget.yaml` has.
const COLOURS_OF_ITS_RADARS: [(&str, &str); 6] = [
    ("signal", "#7dffa0"),
    ("signal_alarm", "#ff7a5c"),
    ("mark", "#ff5a3c"),
    ("key_alarm", "#5e1409"),
    ("text_alarm", "#fff1dc"),
    ("border_alarm", "#ff9a7a"),
];

fn night_shift(test: &str) -> Bench {
    let bench = desktop_on_panel(test);
    bench.panel.lock().unwrap().set_widgets(plinths_own());
    bench
}

fn green() -> String {
    format!("{METERS}/green.webp")
}

/// The card, the small panel and the glass behind each key, as the page is sent them.
#[test]
fn its_radars_are_in_the_buttons_as_on_the_panel() {
    let bench = night_shift("night-shift-seen");
    let desk = Desk::new(&bench);
    let draft = desk.moment().1;
    let name = WidgetName::new("performance-meter").unwrap();
    let parts = &draft.widget_looks[&name][&word("radar")];
    for (part, raw) in COLOURS_OF_ITS_RADARS {
        assert_eq!(parts[&word(part)], EditPart::Colour(raw.into()), "{part}");
    }
    for (part, file) in [("glass", "green.webp"), ("glass_alarm", "red.webp")] {
        let file = Picture::File(format!("{METERS}/{file}"));
        assert_eq!(parts[&word(part)], EditPart::Image(file), "{part}");
    }
    assert_eq!(parts.len(), 8, "the speed is as it comes");

    let looks = asked_of_the_panel(&bench, &desk, &draft);
    let ids: Vec<&String> = looks.widgets.keys().collect();
    assert_eq!(ids, ["cpu", "memory"]);
    for id in ids {
        for (part, raw) in &COLOURS_OF_ITS_RADARS[..3] {
            assert_eq!(looks.widgets[id].parts[*part], *raw, "{id}: {part}");
        }
        for (part, raw) in COLOURS_OF_ITS_RADARS {
            let told = &looks.widget_colours[id].colours[part];
            assert_eq!(told, raw, "{id}: {part}");
        }
        let glass = looks.widget_keys[id].image.as_deref();
        assert_eq!(glass, Some(&*green()), "{id}");
    }
    // The page has that picture to paint it.
    assert!(desk.now.images.contains_key(&green()));
}

/// A colour and a glass of its radars are saved in a copy of it, where nothing else is another, and are on
/// the panel; that of Plinth stays as it was.
#[test]
fn its_radars_are_changed_in_the_copy() {
    let bench = night_shift("night-shift-changed");
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates/desktop");
    let original = files_in(&bundled);
    let (_, opened) = bench.open_shown();
    let mut draft = opened.template.clone();
    let name = WidgetName::new("performance-meter").unwrap();
    let parts = draft.widget_looks.get_mut(&name).unwrap();
    let radar = parts.get_mut(&word("radar")).unwrap();
    radar.insert(word("signal"), EditPart::Colour("#40c0ff".into()));
    radar.insert(word("glass"), EditPart::Image(Picture::New(7)));
    let saved = bench.save_pictured(&opened, &draft, &chosen(7, tape()), None);
    assert_eq!(saved.unwrap().key, "Night Shift 2/");

    assert!(files_in(&bundled) == original, "that of Plinth changed");
    let copy = bench.root.join("user/Night Shift 2");
    let mut now = files_in(&copy);
    let new = now.remove(&copy.join(METERS).join("tape.webp"));
    assert_eq!(new.as_deref(), Some(&*tape().bytes));
    let widget = |root: &Path| std::fs::read_to_string(root.join(METERS).join("widget.yaml"));
    let wanted = with(&widget(&bundled).unwrap(), "#7dffa0", "#40c0ff");
    let wanted = with(&wanted, "glass: \"green.webp\"", "glass: \"tape.webp\"");
    assert_eq!(widget(&copy).unwrap(), wanted);
    for (path, bytes) in &now {
        let path = path.strip_prefix(&copy).unwrap();
        // The title of a copy has its number.
        if path.ends_with("widget.yaml") || path.ends_with("template.yaml") {
            continue;
        }
        assert!(original.get(&bundled.join(path)) == Some(bytes), "{path:?}");
    }
    assert_eq!(now.len(), original.len());

    let shown = on_the_panel(&bench);
    for id in ["cpu", "memory"] {
        assert_eq!(shown[id].parts["signal"], "#40c0ff", "{id}");
        assert_eq!(shown[id].parts["mark"], "#ff5a3c", "{id}");
    }
    let panel = bench.panel.lock().unwrap();
    let images = panel.loaded_template().images();
    assert!(images.iter().any(|one| *one.bytes == *tape().bytes));
}
