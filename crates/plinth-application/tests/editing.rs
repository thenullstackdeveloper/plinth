//! What was done to a template, as the list of changes to write in its file.

use plinth_application::editing::{
    changes, Cell, Change, EditAction, EditButton, EditFace, EditFolder, EditGesture, EditPage,
    EditTemplate, Look, OnPanel, Picture, Place,
};
use plinth_domain::LanguageTag;

fn page(id: &str) -> Place {
    Place::Page {
        folder: None,
        page: id.into(),
    }
}

fn cell(row: u16, col: u16) -> Cell {
    Cell {
        row,
        col,
        row_span: 1,
        col_span: 1,
    }
}

fn keys(key: &str) -> EditAction {
    EditAction::Keys(vec![key.into()])
}

fn button(id: &str, place: Place, cell: Cell, key: &str) -> EditButton {
    EditButton {
        id: id.into(),
        place,
        cell,
        label: id.to_uppercase(),
        label_language: None,
        tap: Some(keys(key)),
        long_press: None,
        double_tap: None,
        faces: Vec::new(),
        shows: false,
        look: Look::default(),
        copy_of: None,
        keys_language: None,
        changes_every_language: false,
        on_panel: OnPanel::Shown,
    }
}

fn sized(place: Place, rows: u16, cols: u16) -> EditPage {
    EditPage {
        place,
        name: None,
        rows,
        cols,
        min_rows: 1,
        min_cols: 1,
    }
}

/// `map` and `bag` on `main`, `run` on `more`, and `lock` in the sidebar, with
/// each page as large as its buttons need.
fn template() -> EditTemplate {
    let mut bag = button("bag", page("main"), cell(0, 1), "b");
    bag.long_press = Some(keys("shift+b"));
    EditTemplate {
        pages: vec![
            sized(page("main"), 1, 2),
            sized(page("more"), 1, 1),
            sized(Place::Sidebar, 1, 1),
        ],
        folders: vec![EditFolder {
            id: "tools".into(),
            name: Some("Tools".into()),
            parent: None,
        }],
        buttons: vec![
            button("map", page("main"), cell(0, 0), "m"),
            bag,
            button("run", page("more"), cell(0, 0), "w"),
            button("lock", Place::Sidebar, cell(0, 0), "l"),
        ],
        long_press_ms: 500,
        double_tap_ms: 300,
    }
}

/// The changes `edit` makes to [`template`].
fn made_by(edit: impl FnOnce(&mut EditTemplate)) -> Vec<Change> {
    let from = template();
    let mut to = from.clone();
    edit(&mut to);
    changes(&from, &to)
}

fn action(id: &str, gesture: EditGesture, action: Option<EditAction>) -> Change {
    Change::Action {
        id: id.into(),
        face: None,
        gesture,
        action,
    }
}

#[test]
fn changes_of_nothing_is_nothing() {
    assert_eq!(made_by(|_| {}), []);
    // Nor is another order of the buttons, or what the file does not say. The icon was one of those while
    // it was a place among the images; now it is what the file writes, and a change of its own.
    let shown = made_by(|to| {
        to.buttons.reverse();
        to.buttons[0].on_panel = OnPanel::LeadsNowhere;
        to.buttons[0].copy_of = Some("bag".into());
    });
    assert_eq!(shown, []);
}

#[test]
fn each_difference_is_one_change() {
    assert_eq!(
        made_by(|to| to.buttons[0].tap = Some(keys("h"))),
        [action("map", EditGesture::Tap, Some(keys("h")))]
    );
    assert_eq!(
        made_by(|to| to.buttons[1].long_press = None),
        [action("bag", EditGesture::LongPress, None)]
    );
    assert_eq!(
        made_by(|to| to.buttons[2].double_tap = Some(EditAction::Hold("shift".into()))),
        [action(
            "run",
            EditGesture::DoubleTap,
            Some(EditAction::Hold("shift".into()))
        )]
    );

    let named = |language: Option<LanguageTag>| Change::Label {
        id: "map".into(),
        face: None,
        text: Some("Mapa".into()),
        language,
    };
    assert_eq!(
        made_by(|to| to.buttons[0].label = "Mapa".into()),
        [named(None)]
    );
    let spanish = LanguageTag::parse("es").ok();
    let mut from = template();
    from.buttons[0].label_language.clone_from(&spanish);
    let mut to = from.clone();
    to.buttons[0].label = "Mapa".into();
    assert_eq!(changes(&from, &to), [named(spanish)]);

    // To another cell, and to the same one of another page.
    let moved = |id: &str, place: Place, cell: Cell| Change::Cell {
        id: id.into(),
        place,
        cell,
    };
    assert_eq!(
        made_by(|to| {
            to.buttons[0].cell = cell(0, 2);
            to.pages[0].cols = 3;
        }),
        [moved("map", page("main"), cell(0, 2))]
    );
    assert_eq!(
        made_by(|to| to.buttons[0].place = page("more")),
        [moved("map", page("more"), cell(0, 0))]
    );
    let wide = Cell {
        row_span: 2,
        ..cell(0, 0)
    };
    assert_eq!(
        made_by(|to| {
            to.buttons[0].cell = wide;
            to.pages[0].rows = 2;
        }),
        [moved("map", page("main"), wide)]
    );

    let new = button("new", page("more"), cell(0, 1), "n");
    assert_eq!(
        made_by(|to| {
            to.buttons.push(new.clone());
            to.pages[1].cols = 2;
        }),
        [Change::Add(new.clone())]
    );
    assert_eq!(
        made_by(|to| {
            to.buttons.remove(2);
        }),
        [Change::Remove { id: "run".into() }]
    );
    let grid = |id: &str, rows, cols| Change::Grid {
        place: page(id),
        rows,
        cols,
    };
    assert_eq!(made_by(|to| to.pages[0].rows = 3), [grid("main", 3, 2)]);
    // A page that stays larger than its buttons now need has to say so.
    assert_eq!(
        made_by(|to| {
            to.buttons.remove(1);
        }),
        [Change::Remove { id: "bag".into() }, grid("main", 1, 2),]
    );
}

#[test]
fn a_page_as_large_as_it_already_says_is_not_a_change() {
    let mut from = template();
    from.pages[0] = EditPage {
        min_rows: 2,
        min_cols: 5,
        ..sized(page("main"), 2, 5)
    };
    assert_eq!(changes(&from, &from), []);
    let mut to = from.clone();
    to.pages[0].cols = 6;
    assert_eq!(
        changes(&from, &to),
        [Change::Grid {
            place: page("main"),
            rows: 2,
            cols: 6,
        }]
    );
}

#[test]
fn removing_goes_first() {
    let new = button("new", page("main"), cell(0, 1), "n");
    let all = made_by(|to| {
        // Written the other way round, so the order is not the one of here.
        to.pages[1].rows = 4;
        to.buttons.insert(0, new.clone());
        to.buttons[1].cell = cell(0, 3);
        to.pages[0].cols = 4;
        to.buttons[1].label = "Mapa".into();
        to.buttons[3].tap = Some(keys("h"));
        // `new` takes the cell of `bag`.
        to.buttons.remove(2);
    });
    assert_eq!(
        all,
        [
            Change::Remove { id: "bag".into() },
            Change::Label {
                id: "map".into(),
                face: None,
                text: Some("Mapa".into()),
                language: None,
            },
            action("run", EditGesture::Tap, Some(keys("h"))),
            Change::Cell {
                id: "map".into(),
                place: page("main"),
                cell: cell(0, 3),
            },
            Change::Add(new),
            Change::Grid {
                place: page("more"),
                rows: 4,
                cols: 1,
            },
        ]
    );
}

#[test]
fn a_button_with_another_id_is_another_button() {
    let all = made_by(|to| to.buttons[2].id = "sprint".into());
    let mut sprint = template().buttons.remove(2);
    sprint.id = "sprint".into();
    assert_eq!(
        all,
        [Change::Remove { id: "run".into() }, Change::Add(sprint)]
    );
}

fn named(name: &str) -> Option<Picture> {
    Some(Picture::Named(name.into()))
}

/// A copy of the button `n` of `to`, as the window makes it.
fn copied(to: &EditTemplate, n: usize, id: &str, place: Place, cell: Cell) -> EditButton {
    let first = &to.buttons[n];
    EditButton {
        id: id.into(),
        place,
        cell,
        copy_of: first.copy_of.clone().or_else(|| Some(first.id.clone())),
        ..first.clone()
    }
}

fn copy(from: &str, id: &str, place: Place, cell: Cell) -> Change {
    Change::Copy {
        from: from.into(),
        id: id.into(),
        place,
        cell,
    }
}

fn icon(id: &str, face: Option<usize>, icon: Option<Picture>) -> Change {
    Change::Icon {
        id: id.into(),
        face,
        icon,
    }
}

/// A button of two states, each with its icon.
fn with_states() -> EditTemplate {
    let mut from = template();
    let bag = &mut from.buttons[1];
    bag.shows = true;
    bag.faces = ["on", "off"]
        .map(|value| EditFace {
            value: value.into(),
            label: None,
            label_language: None,
            tap: None,
            look: Look {
                icon: named(&format!("lucide:{value}")),
                ..Look::default()
            },
        })
        .to_vec();
    from
}

#[test]
fn an_icon_is_one_change() {
    let mut from = with_states();
    from.buttons[0].look.icon = named("lucide:map");
    for new in [
        None,
        named("lucide:swords"),
        Some(Picture::File("img/a.png".into())),
        Some(Picture::New(7)),
    ] {
        let mut to = from.clone();
        to.buttons[0].look.icon.clone_from(&new);
        assert_eq!(changes(&from, &to), [icon("map", None, new.clone())]);
        // Of the second state, and only of it.
        let mut to = from.clone();
        to.buttons[1].faces[1].look.icon.clone_from(&new);
        assert_eq!(changes(&from, &to), [icon("bag", Some(1), new)]);
    }
}

#[test]
fn a_copy_goes_before_what_is_taken_away() {
    let mut from = template();
    from.pages[0].cols = 4;
    from.pages[0].min_cols = 4;
    let mut to = from.clone();
    let one = copied(&to, 0, "one", page("main"), cell(0, 2));
    to.buttons.push(one);
    // The copy of a copy is one more of the first.
    let last = to.buttons.len() - 1;
    let two = copied(&to, last, "two", Place::Sidebar, cell(1, 0));
    to.buttons.push(two);
    let new = button("new", page("main"), cell(0, 3), "n");
    to.buttons.insert(0, new.clone());
    // The first one goes, and another takes its cell.
    to.buttons.retain(|button| button.id != "map");
    to.buttons[1].cell = cell(0, 0);
    to.pages[1].rows = 3;
    let all = changes(&from, &to);
    assert_eq!(
        all.iter()
            .filter(|change| !matches!(change, Change::Grid { .. }))
            .collect::<Vec<_>>(),
        [
            &copy("map", "one", page("main"), cell(0, 2)),
            &copy("map", "two", Place::Sidebar, cell(1, 0)),
            &Change::Remove { id: "map".into() },
            &Change::Cell {
                id: "bag".into(),
                place: page("main"),
                cell: cell(0, 0),
            },
            &Change::Add(new),
        ]
    );
    let size = Change::Grid {
        place: page("more"),
        rows: 3,
        cols: 1,
    };
    assert!(all[5..].contains(&size), "{all:?}");
}

#[test]
fn what_a_copy_changes_is_a_change_of_the_copy() {
    let from = with_states();
    let made = |edit: &dyn Fn(&mut EditTemplate)| {
        let mut to = from.clone();
        let one = copied(&to, 1, "one", page("main"), cell(0, 2));
        to.buttons.push(one);
        to.pages[0].cols = 3;
        edit(&mut to);
        let all = changes(&from, &to);
        assert_eq!(
            all.first(),
            Some(&copy("bag", "one", page("main"), cell(0, 2)))
        );
        all[1..].to_vec()
    };
    // Alone it is all there is to say: its cell goes with it.
    assert_eq!(made(&|_| {}), []);
    assert_eq!(
        made(&|to| to.buttons[4].tap = Some(keys("h"))),
        [action("one", EditGesture::Tap, Some(keys("h")))]
    );
    assert_eq!(
        made(&|to| to.buttons[4].long_press = None),
        [action("one", EditGesture::LongPress, None)]
    );
    assert_eq!(
        made(&|to| to.buttons[4].label = "Sack".into()),
        [Change::Label {
            id: "one".into(),
            face: None,
            text: Some("Sack".into()),
            language: None,
        }]
    );
    assert_eq!(
        made(&|to| to.buttons[4].look.icon = named("lucide:swords")),
        [icon("one", None, named("lucide:swords"))]
    );
    assert_eq!(
        made(&|to| to.buttons[4].faces[0].look.icon = None),
        [icon("one", Some(0), None)]
    );
    // What the first one changes after it was copied is not of the copy, which is made of what the text
    // has: the copy says that it keeps the key of before by not saying anything.
    assert_eq!(
        made(&|to| to.buttons[1].tap = Some(keys("j"))),
        [action("bag", EditGesture::Tap, Some(keys("j")))]
    );
}

/// It is only read: what changes is never it, and it goes along with a button that has it.
#[test]
fn the_second_text_is_kept() {
    let mut from = template();
    from.buttons[0].look.sublabel = Some("Of the world".into());
    let mut to = from.clone();
    to.buttons[0].look.icon = named("lucide:map");
    assert_eq!(
        changes(&from, &to),
        [icon("map", None, named("lucide:map"))]
    );

    let mut to = from.clone();
    let one = copied(&to, 0, "one", page("main"), cell(0, 2));
    to.buttons.push(one);
    to.pages[0].cols = 3;
    assert_eq!(
        changes(&from, &to),
        [copy("map", "one", page("main"), cell(0, 2))]
    );

    // One that is no copy of a button there has it to be written.
    let mut new = button("new", page("main"), cell(0, 2), "n");
    new.look.sublabel = Some("Of the world".into());
    let mut to = from.clone();
    to.buttons.push(new.clone());
    to.pages[0].cols = 3;
    assert_eq!(changes(&from, &to), [Change::Add(new)]);
}

// --- The tone, the colours and the name that is not seen ---

#[test]
fn what_is_changed_of_a_look_is_a_change_for_each_thing() {
    let mut from = with_states();
    let token = |token: &str| format!("color.button.{token}");
    from.buttons[0].look.tone = Some("info".into());
    from.buttons[0].look.style = [
        (token("border"), "#ffffff".to_string()),
        (token("shadow"), "#00000080".to_string()),
    ]
    .into();
    let made = |edit: &dyn Fn(&mut EditTemplate)| {
        let mut to = from.clone();
        edit(&mut to);
        changes(&from, &to)
    };
    let colour = |id: &str, face, name: &str, colour: Option<&str>| Change::Colour {
        id: id.into(),
        face,
        token: token(name),
        colour: colour.map(str::to_string),
    };
    let tone = |id: &str, face, tone: Option<&str>| Change::Tone {
        id: id.into(),
        face,
        tone: tone.map(str::to_string),
    };
    let hide = |id: &str, hidden| Change::HideLabel {
        id: id.into(),
        hidden,
    };

    assert_eq!(
        made(&|to| to.buttons[0].look.hide_label = true),
        [hide("map", true)]
    );
    assert_eq!(
        made(&|to| to.buttons[0].look.tone = None),
        [tone("map", None, None)]
    );
    assert_eq!(
        made(&|to| to.buttons[1].faces[0].look.tone = Some("danger".into())),
        [tone("bag", Some(0), Some("danger"))]
    );
    // Only the colours that change: one more, another one and one less.
    let more = made(&|to| {
        let style = &mut to.buttons[0].look.style;
        style.insert(token("text.rest"), "#112233".into());
        style.insert(token("border"), "#ffffff80".into());
        style.remove(&token("shadow"));
    });
    assert_eq!(more.len(), 3, "{more:?}");
    for one in [
        colour("map", None, "text.rest", Some("#112233")),
        colour("map", None, "border", Some("#ffffff80")),
        colour("map", None, "shadow", None),
    ] {
        assert!(more.contains(&one), "{one:?} is not in {more:?}");
    }
    assert_eq!(
        made(&|to| {
            let style = &mut to.buttons[1].faces[1].look.style;
            style.insert(token("border"), "#112233".into());
        }),
        [colour("bag", Some(1), "border", Some("#112233"))]
    );
    // And back, each is the other way round.
    let mut to = from.clone();
    to.buttons[0].look.hide_label = true;
    assert_eq!(changes(&to, &from), [hide("map", false)]);

    // In a copy they are changes of the copy.
    let copied = made(&|to| {
        let mut one = copied(to, 0, "one", page("main"), cell(0, 2));
        one.look.tone = None;
        one.look.hide_label = true;
        to.buttons.push(one);
        to.pages[0].cols = 3;
    });
    assert_eq!(copied[0], copy("map", "one", page("main"), cell(0, 2)));
    assert_eq!(copied.len(), 3, "{copied:?}");
    assert!(copied.contains(&tone("one", None, None)), "{copied:?}");
    assert!(copied.contains(&hide("one", true)), "{copied:?}");
}

// --- An image of the user ---

fn image(id: &str, face: Option<usize>, image: Option<Picture>) -> Change {
    Change::Image {
        id: id.into(),
        face,
        image,
    }
}

#[test]
fn an_image_is_one_change() {
    let mut from = with_states();
    from.buttons[0].look.image = Some(Picture::File("images/old.png".into()));
    for new in [
        None,
        Some(Picture::File("images/a.png".into())),
        Some(Picture::New(7)),
    ] {
        let mut to = from.clone();
        to.buttons[0].look.image.clone_from(&new);
        assert_eq!(changes(&from, &to), [image("map", None, new)]);
    }
    // Of the second state, and only of it.
    let mut to = from.clone();
    to.buttons[1].faces[1].look.image = Some(Picture::New(7));
    let new = Some(Picture::New(7));
    assert_eq!(changes(&from, &to), [image("bag", Some(1), new)]);
    // With an icon as well, each is a change of its own.
    let mut to = from.clone();
    to.buttons[0].look.icon = Some(Picture::New(8));
    to.buttons[0].look.image = Some(Picture::New(7));
    let all = changes(&from, &to);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all.contains(&icon("map", None, Some(Picture::New(8)))));
    assert!(all.contains(&image("map", None, Some(Picture::New(7)))));
    assert_eq!(changes(&from, &from.clone()), []);
    // One of its own in a copy is a change of the copy.
    let mut to = from.clone();
    let mut one = copied(&to, 0, "one", page("main"), cell(0, 2));
    one.look.image = Some(Picture::New(7));
    to.buttons.push(one);
    to.pages[0].cols = 3;
    assert_eq!(
        changes(&from, &to),
        [
            copy("map", "one", page("main"), cell(0, 2)),
            image("one", None, Some(Picture::New(7))),
        ]
    );
}

// --- What a state sends and is called ---

#[test]
fn what_is_changed_of_a_state_is_a_change_of_that_state() {
    let mut from = with_states();
    let spanish = LanguageTag::parse("es").ok();
    let off = &mut from.buttons[1].faces[1];
    off.label = Some("Cerrada".into());
    off.label_language.clone_from(&spanish);
    off.tap = Some(keys("c"));
    let sends = |id: &str, face: usize, action: Option<EditAction>| Change::Action {
        id: id.into(),
        face: Some(face),
        gesture: EditGesture::Tap,
        action,
    };
    let called = |face: usize, text: Option<&str>, language: Option<LanguageTag>| Change::Label {
        id: "bag".into(),
        face: Some(face),
        text: text.map(str::to_string),
        language,
    };
    let made = |edit: &dyn Fn(&mut EditTemplate)| {
        let mut to = from.clone();
        edit(&mut to);
        changes(&from, &to)
    };

    assert_eq!(made(&|_| {}), []);
    assert_eq!(
        made(&|to| to.buttons[1].faces[0].tap = Some(keys("o"))),
        [sends("bag", 0, Some(keys("o")))]
    );
    assert_eq!(
        made(&|to| to.buttons[1].faces[1].tap = None),
        [sends("bag", 1, None)]
    );
    assert_eq!(
        made(&|to| to.buttons[1].faces[0].label = Some("Open".into())),
        [called(0, Some("Open"), None)]
    );
    assert_eq!(
        made(&|to| to.buttons[1].faces[1].label = Some("Atada".into())),
        [called(1, Some("Atada"), spanish)]
    );
    // It goes in every language: there is none to say.
    let back = made(&|to| to.buttons[1].faces[1].label = None);
    assert!(
        matches!(&back[..], [Change::Label { id, face: Some(1), text: None, .. }] if id == "bag"),
        "{back:?}"
    );
    // What the button does is not of its states, though they follow it.
    assert_eq!(
        made(&|to| to.buttons[1].tap = Some(keys("j"))),
        [action("bag", EditGesture::Tap, Some(keys("j")))]
    );

    // Each thing apart, and in a copy they are changes of the copy.
    let all = made(&|to| {
        let mut one = copied(to, 1, "one", page("main"), cell(0, 2));
        one.faces[0].tap = Some(keys("o"));
        one.faces[1].tap = None;
        to.buttons.push(one);
        to.pages[0].cols = 3;
    });
    assert_eq!(all[0], copy("bag", "one", page("main"), cell(0, 2)));
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all.contains(&sends("one", 0, Some(keys("o")))), "{all:?}");
    assert!(all.contains(&sends("one", 1, None)), "{all:?}");
}
