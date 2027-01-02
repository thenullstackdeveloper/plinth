//! What was done to a template, as the list of changes to write in its file.

use plinth_application::editing::{
    changes, seem_the_same, BackgroundOf, Cell, Change, EditAction, EditApart, EditButton,
    EditFace, EditFolder, EditGesture, EditPage, EditPart, EditTemplate, EditTheme, EditWidget,
    Look, OnPanel, Picture, Place, Seen,
};
use plinth_application::{ThemeVar, WidgetRead};
use plinth_domain::testing::{choice, word};
use plinth_domain::{AfterPress, ImagePath, LanguageTag, MemoryUnit, PartValue, Rgba8, WidgetName};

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
        reads: None,
        own_pace: false,
        widget: None,
        look: Look::default(),
        copy_of: None,
        keys_language: None,
        changes_every_language: false,
        apart: Vec::new(),
        on_panel: OnPanel::Shown,
    }
}

fn sized(place: Place, rows: u16, cols: u16) -> EditPage {
    EditPage {
        place,
        name: None,
        name_language: None,
        rows,
        cols,
        min_rows: 1,
        min_cols: 1,
        background: None,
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
            name_language: None,
            after_press: AfterPress::Close,
            parent: None,
        }],
        buttons: vec![
            button("map", page("main"), cell(0, 0), "m"),
            bag,
            button("run", page("more"), cell(0, 0), "w"),
            button("lock", Place::Sidebar, cell(0, 0), "l"),
        ],
        theme: EditTheme::default(),
        background: None,
        panel_background: None,
        long_press_ms: 500,
        double_tap_ms: 300,
        widget_looks: Default::default(),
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

// --- Pages ---

/// A page without buttons, as the settings make it: of the size of another one.
fn new_page(id: &str, folder: Option<&str>) -> EditPage {
    EditPage {
        min_rows: 0,
        min_cols: 0,
        ..sized(page_in(folder, id), 2, 5)
    }
}

fn page_in(folder: Option<&str>, id: &str) -> Place {
    Place::Page {
        folder: folder.map(str::to_string),
        page: id.into(),
    }
}

/// `first`, `second` and `third`, each with a button called as it is, and the
/// folder `tools` with its pages `one` and `two`.
fn five_pages() -> EditTemplate {
    let places = [
        page("first"),
        page("second"),
        page("third"),
        page_in(Some("tools"), "one"),
        page_in(Some("tools"), "two"),
    ];
    let buttons = ["a", "b", "c", "d", "e"];
    EditTemplate {
        pages: places
            .iter()
            .map(|place| sized(place.clone(), 1, 1))
            .collect(),
        buttons: buttons
            .iter()
            .zip(&places)
            .map(|(id, place)| button(id, place.clone(), cell(0, 0), "k"))
            .collect(),
        ..template()
    }
}

fn after(edit: impl FnOnce(&mut EditTemplate)) -> Vec<Change> {
    let from = five_pages();
    let mut to = from.clone();
    edit(&mut to);
    changes(&from, &to)
}

/// Takes the page `place` and what is on it away.
fn take_away(to: &mut EditTemplate, place: &Place) {
    to.pages.retain(|page| page.place != *place);
    to.buttons.retain(|button| button.place != *place);
}

fn order(folder: Option<&str>, pages: &[&str]) -> Change {
    Change::OrderPages {
        folder: folder.map(str::to_string),
        pages: pages.iter().map(|id| id.to_string()).collect(),
    }
}

#[test]
fn a_new_page_comes_before_its_buttons() {
    let new = new_page("page_1", None);
    let fishing = button("button_1", page("page_1"), cell(0, 0), "n");
    let twin = copied(&template(), 0, "button_2", page("page_1"), cell(0, 1));
    // One that is copied there, one that is taken there and a new one.
    let all = made_by(|to| {
        to.buttons.extend([fishing.clone(), twin.clone()]);
        to.buttons[1].place = page("page_1");
        to.buttons[1].cell = cell(1, 0);
        to.pages[0].cols = 1;
        to.pages.insert(2, new.clone());
    });
    assert_eq!(
        all,
        [
            Change::AddPage(new),
            copy("map", "button_2", page("page_1"), cell(0, 1)),
            Change::Cell {
                id: "bag".into(),
                place: page("page_1"),
                cell: cell(1, 0),
            },
            Change::Add(fishing),
        ]
    );
}

/// It writes its own already, whatever its buttons take.
#[test]
fn a_new_page_has_no_change_of_size() {
    for (rows, cols) in [(2, 5), (1, 1), (4, 9)] {
        let new = EditPage {
            rows,
            cols,
            ..new_page("page_1", None)
        };
        let fishing = button("button_1", page("page_1"), cell(0, 0), "n");
        let all = made_by(|to| {
            to.pages.insert(2, new.clone());
            to.buttons.push(fishing.clone());
        });
        assert_eq!(all, [Change::AddPage(new), Change::Add(fishing)]);
    }
}

/// Its name goes with it, and is no change apart.
#[test]
fn a_new_page_with_a_name_is_one_change() {
    let new = EditPage {
        name: Some("Fishing".into()),
        ..new_page("page_1", Some("tools"))
    };
    let all = after(|to| to.pages.push(new.clone()));
    assert_eq!(all, [Change::AddPage(new)]);
}

#[test]
fn the_buttons_of_a_page_that_goes_are_one_change() {
    let gone = page("main");
    assert_eq!(
        made_by(|to| take_away(to, &gone)),
        [Change::RemovePage {
            place: gone.clone()
        }]
    );
    // One that goes from a page that stays is told, and before.
    assert_eq!(
        after(|to| {
            take_away(to, &page("second"));
            to.buttons.retain(|button| button.id != "c");
        }),
        [
            Change::Remove { id: "c".into() },
            Change::RemovePage {
                place: page("second"),
            },
        ]
    );
}

/// The pages of the root and of a folder can be called the same.
#[test]
fn the_page_that_goes_is_the_one_of_its_place() {
    let from = {
        let mut from = five_pages();
        from.pages
            .push(sized(page_in(Some("tools"), "first"), 1, 1));
        let twin = page_in(Some("tools"), "first");
        from.buttons.push(button("f", twin, cell(0, 0), "k"));
        from
    };
    for place in [page("first"), page_in(Some("tools"), "first")] {
        let mut to = from.clone();
        take_away(&mut to, &place);
        assert_eq!(changes(&from, &to), [Change::RemovePage { place }]);
    }
}

#[test]
fn a_button_moved_out_of_a_page_that_goes_stays() {
    let gone = page("second");
    let all = after(|to| {
        to.buttons[1].place = page("first");
        to.buttons[1].cell = cell(0, 1);
        to.pages[0].cols = 2;
        take_away(to, &gone);
    });
    assert_eq!(
        all,
        [
            Change::Cell {
                id: "b".into(),
                place: page("first"),
                cell: cell(0, 1),
            },
            Change::RemovePage { place: gone },
        ]
    );
    // So does a copy of one that goes: it is made while it is there.
    let copied = copied(&five_pages(), 1, "button_1", page("first"), cell(0, 1));
    let gone = page("second");
    let all = after(|to| {
        to.buttons.push(copied);
        to.pages[0].cols = 2;
        take_away(to, &gone);
    });
    assert_eq!(
        all,
        [
            copy("b", "button_1", page("first"), cell(0, 1)),
            Change::RemovePage { place: gone },
        ]
    );
}

/// With a page goes a folder that is only opened from it, whose pages are not
/// told one by one.
#[test]
fn a_folder_that_goes_with_a_page_is_one_change() {
    let all = after(|to| {
        for page in [
            page("first"),
            page_in(Some("tools"), "one"),
            page_in(Some("tools"), "two"),
        ] {
            take_away(to, &page);
        }
        to.folders.clear();
    });
    assert_eq!(
        all,
        [
            Change::RemovePage {
                place: page("first"),
            },
            Change::RemoveFolder { id: "tools".into() },
        ]
    );
}

/// Only what is left counts: what goes or is added at the end changes no order.
#[test]
fn the_order_of_the_pages_is_a_change_of_its_deck() {
    let swapped = |to: &mut EditTemplate| to.pages.swap(0, 1);
    assert_eq!(after(swapped), [order(None, &["second", "first", "third"])]);
    let inside = |to: &mut EditTemplate| to.pages.swap(3, 4);
    assert_eq!(after(inside), [order(Some("tools"), &["two", "one"])]);

    // The one between them goes, and the others are as they were.
    assert_eq!(
        after(|to| take_away(to, &page("second"))),
        [Change::RemovePage {
            place: page("second"),
        }]
    );
    let new = new_page("page_1", None);
    assert_eq!(
        after(|to| to.pages.insert(3, new.clone())),
        [Change::AddPage(new.clone())]
    );
    // Not at the end, it does.
    assert_eq!(
        after(|to| to.pages.insert(1, new.clone())),
        [
            Change::AddPage(new),
            order(None, &["first", "page_1", "second", "third"]),
        ]
    );
}

#[test]
fn the_name_of_a_page_is_one_change() {
    let named = |text: Option<&str>, language: Option<&str>| Change::PageName {
        place: page("second"),
        text: text.map(str::to_string),
        language: language.and_then(|tag| LanguageTag::parse(tag).ok()),
    };
    let from = |name: Option<&str>, language: Option<&str>| {
        let mut from = five_pages();
        from.pages[1].name = name.map(str::to_string);
        from.pages[1].name_language = language.and_then(|tag| LanguageTag::parse(tag).ok());
        from
    };
    for (was, language, is) in [
        (None, None, Some("Second")),
        (Some("Second"), None, Some("Combat")),
        (Some("Segunda"), Some("es"), Some("Combate")),
        (Some("Second"), None, None),
        (Some("Segunda"), Some("es"), None),
    ] {
        let mut to = from(was, language);
        to.pages[1].name = is.map(str::to_string);
        assert_eq!(
            changes(&from(was, language), &to),
            [named(is, language)],
            "{was:?} in {language:?} is now {is:?}"
        );
    }
}

/// All at once, whatever the order of the draft: first what is made, then what
/// changes, and what goes once nothing is taken from it.
#[test]
fn what_is_done_to_the_pages_goes_in_its_order() {
    let new = new_page("page_1", None);
    let fishing = button("button_1", page("page_1"), cell(0, 0), "n");
    let all = after(|to| {
        to.pages[2].rows = 3;
        to.pages[2].name = Some("Third".into());
        to.pages.insert(0, new.clone());
        to.buttons.insert(0, fishing.clone());
        to.buttons[3].tap = Some(keys("h"));
        take_away(to, &page("first"));
        for id in ["one", "two"] {
            take_away(to, &page_in(Some("tools"), id));
        }
        to.folders.clear();
    });
    assert_eq!(
        all,
        [
            Change::AddPage(new),
            action("c", EditGesture::Tap, Some(keys("h"))),
            Change::Add(fishing),
            Change::RemovePage {
                place: page("first"),
            },
            Change::RemoveFolder { id: "tools".into() },
            order(None, &["page_1", "second", "third"]),
            Change::PageName {
                place: page("third"),
                text: Some("Third".into()),
                language: None,
            },
            Change::Grid {
                place: page("third"),
                rows: 3,
                cols: 1,
            },
        ]
    );
}

// --- Folders ---

/// A folder as the settings make it.
fn new_folder(name: Option<&str>, after_press: AfterPress) -> EditFolder {
    EditFolder {
        id: "folder_1".into(),
        name: name.map(str::to_string),
        name_language: None,
        after_press,
        parent: None,
    }
}

/// It, its page, its way out and what opens it are four changes, and the folder
/// is the first: the others are written in it.
#[test]
fn a_new_folder_comes_before_its_page() {
    let folder = new_folder(Some("Fishing"), AfterPress::Close);
    let inside = new_page("page_1", Some("folder_1"));
    let back = button("button_1", inside.place.clone(), cell(0, 0), "b");
    let open = button("button_2", page("first"), cell(0, 1), "o");
    let all = after(|to| {
        // Whatever their order in the draft.
        to.folders.insert(0, folder.clone());
        to.pages.insert(0, inside.clone());
        to.buttons.insert(0, back.clone());
        to.buttons.push(open.clone());
        to.pages[1].cols = 2;
    });
    assert_eq!(
        all,
        [
            Change::AddFolder(folder),
            Change::AddPage(inside),
            Change::Add(back),
            Change::Add(open),
        ]
    );
}

/// Neither its name nor what it does is a change apart.
#[test]
fn a_new_folder_is_one_change() {
    for name in [None, Some("Fishing")] {
        for does in [AfterPress::Close, AfterPress::Home, AfterPress::Stay] {
            let new = new_folder(name, does);
            let all = after(|to| to.folders.push(new.clone()));
            assert_eq!(all, [Change::AddFolder(new)]);
        }
    }
    // The one it is inside is read from the buttons, and is nothing to write.
    let all = after(|to| to.folders[0].parent = Some("another".into()));
    assert_eq!(all, []);
}

#[test]
fn the_name_of_a_folder_is_one_change() {
    let from = |name: Option<&str>, language: Option<&str>| {
        let mut from = five_pages();
        from.folders[0].name = name.map(str::to_string);
        from.folders[0].name_language = language.and_then(|tag| LanguageTag::parse(tag).ok());
        from
    };
    for (was, language) in [
        (None, None),
        (Some("Tools"), None),
        (Some("Herramientas"), Some("es")),
    ] {
        let mut to = from(was, language);
        to.folders[0].name = Some("Hammers".into());
        assert_eq!(
            changes(&from(was, language), &to),
            [Change::FolderName {
                id: "tools".into(),
                text: "Hammers".into(),
                language: language.and_then(|tag| LanguageTag::parse(tag).ok()),
            }],
            "{was:?} in {language:?}"
        );
    }
}

#[test]
fn what_a_folder_does_after_a_key_is_one_change() {
    let every = [AfterPress::Close, AfterPress::Home, AfterPress::Stay];
    for was in every {
        for is in every {
            let mut from = five_pages();
            from.folders[0].after_press = was;
            let mut to = from.clone();
            to.folders[0].after_press = is;
            let one = Change::FolderAfterPress {
                id: "tools".into(),
                after: is,
            };
            let wanted = if was == is { vec![] } else { vec![one] };
            assert_eq!(changes(&from, &to), wanted, "{was:?} is now {is:?}");
        }
    }
}

/// All at once: what is made, what changes, what goes, and what is left.
#[test]
fn what_is_done_to_the_folders_goes_in_its_order() {
    let mut from = five_pages();
    from.folders.push(EditFolder {
        id: "bags".into(),
        ..new_folder(None, AfterPress::Close)
    });
    let bags = page_in(Some("bags"), "one");
    from.pages.push(sized(bags.clone(), 1, 1));
    from.buttons
        .push(button("f", bags.clone(), cell(0, 0), "k"));
    let new = new_folder(Some("Fishing"), AfterPress::Stay);
    let inside = new_page("page_1", Some("folder_1"));
    let back = button("button_1", inside.place.clone(), cell(0, 0), "b");
    let mut to = from.clone();
    to.pages.swap(0, 1);
    to.pages[0].name = Some("Second".into());
    to.pages[2].rows = 3;
    take_away(&mut to, &bags);
    to.folders.retain(|folder| folder.id != "bags");
    to.folders[0].name = Some("Hammers".into());
    to.folders[0].after_press = AfterPress::Home;
    to.folders.push(new.clone());
    to.pages.push(inside.clone());
    to.buttons.push(back.clone());
    to.buttons[2].tap = Some(keys("h"));
    assert_eq!(
        changes(&from, &to),
        [
            Change::AddFolder(new),
            Change::AddPage(inside),
            action("c", EditGesture::Tap, Some(keys("h"))),
            Change::Add(back),
            Change::RemoveFolder { id: "bags".into() },
            order(None, &["second", "first", "third"]),
            Change::PageName {
                place: page("second"),
                text: Some("Second".into()),
                language: None,
            },
            Change::FolderName {
                id: "tools".into(),
                text: "Hammers".into(),
                language: None,
            },
            Change::FolderAfterPress {
                id: "tools".into(),
                after: AfterPress::Home,
            },
            Change::Grid {
                place: page("third"),
                rows: 3,
                cols: 1,
            },
        ]
    );
}

// --- The other languages of a button ---

fn apart(language: Option<&str>, shown: bool, action: EditAction) -> EditApart {
    EditApart {
        gesture: EditGesture::Tap,
        language: language.and_then(|tag| LanguageTag::parse(tag).ok()),
        shown,
        action,
    }
}

/// What a button does in another language changes there, and only there.
#[test]
fn what_a_button_does_in_another_language_is_a_change_of_it() {
    let mut from = template();
    from.buttons[0].apart = vec![
        apart(Some("es"), false, keys("b")),
        apart(Some("fr"), false, keys("c")),
    ];
    let mut to = from.clone();
    to.buttons[0].apart[1].action = keys("h");
    let id = from.buttons[0].id.clone();
    let in_french = Change::ActionIn {
        id: id.clone(),
        apart: to.buttons[0].apart[1].clone(),
    };
    assert_eq!(changes(&from, &to), std::slice::from_ref(&in_french));
    // With the one that is shown, each is one.
    to.buttons[0].tap = Some(keys("h"));
    assert_eq!(
        changes(&from, &to),
        [action(&id, EditGesture::Tap, Some(keys("h"))), in_french]
    );
    // What only the new one knows is no change of this one: it is in no draft made of it.
    let mut bare = from.clone();
    bare.buttons[0].apart.clear();
    assert_eq!(changes(&bare, &from), []);
}

/// A gesture that has lost its other languages and does the same as before was given it again:
/// one led to a page that is gone, and with it went all the gesture did. It is written whole,
/// or the file would go on with what it did in the others.
#[test]
fn what_is_put_back_without_its_other_languages_is_a_change() {
    let again = |was: EditAction| {
        let mut from = template();
        from.buttons[0].tap = Some(was.clone());
        from.buttons[0].long_press = Some(keys("l"));
        from.buttons[0].apart = vec![
            apart(Some("es"), false, keys("b")),
            apart(
                Some("fr"),
                false,
                EditAction::App("app.go_to_page:gone".into()),
            ),
        ];
        let mut to = from.clone();
        to.buttons[0].apart.clear();
        let id = from.buttons[0].id.clone();
        let whole = [
            action(&id, EditGesture::Tap, None),
            action(&id, EditGesture::Tap, Some(was.clone())),
        ];
        assert_eq!(changes(&from, &to), whole, "{was:?}");

        // With only some of them, the rest are where they were.
        to.buttons[0].apart = from.buttons[0].apart[..1].to_vec();
        assert_eq!(changes(&from, &to), [], "{was:?}");
        // One that does nothing any more is only taken away.
        to.buttons[0].apart.clear();
        to.buttons[0].tap = None;
        assert_eq!(changes(&from, &to), whole[..1], "{was:?}");
    };
    again(keys("m"));
    again(EditAction::App("app.home".into()));
    again(EditAction::Hold("w".into()));
}

/// What is shown to who has no keys in their language is that of another one:
/// changed the same in both, it is that one that changes, and theirs is not made.
#[test]
fn what_is_shown_from_another_language_is_changed_there() {
    let mut from = template();
    let was = from.buttons[0].tap.clone().unwrap();
    from.buttons[0].apart = vec![apart(Some("en"), true, was)];
    let mut to = from.clone();
    to.buttons[0].tap = Some(keys("h"));
    to.buttons[0].apart[0].action = keys("h");
    let id = from.buttons[0].id.clone();
    assert_eq!(
        changes(&from, &to),
        [Change::ActionIn {
            id: id.clone(),
            apart: to.buttons[0].apart[0].clone(),
        }]
    );
    // Chosen by them, it is theirs alone.
    to.buttons[0].apart = from.buttons[0].apart.clone();
    let theirs = action(&id, EditGesture::Tap, Some(keys("h")));
    assert_eq!(changes(&from, &to), [theirs]);
}

/// A gesture that lost its other languages, as one that led to a page that goes, and is given
/// something of the same kind is written whole: in its place, the others would be left there.
#[test]
fn what_lost_its_other_languages_is_written_whole() {
    let mut from = template();
    from.buttons[0].apart = vec![apart(Some("es"), false, keys("b"))];
    let id = from.buttons[0].id.clone();
    let mut to = from.clone();
    to.buttons[0].apart.clear();
    to.buttons[0].tap = Some(keys("h"));
    assert_eq!(
        changes(&from, &to),
        [
            action(&id, EditGesture::Tap, None),
            action(&id, EditGesture::Tap, Some(keys("h"))),
        ]
    );
    // Another kind takes them away in its place.
    let hold = || Some(EditAction::Hold("h".into()));
    to.buttons[0].tap = hold();
    assert_eq!(changes(&from, &to), [action(&id, EditGesture::Tap, hold())]);
    // And one that has them still is only changed.
    to.buttons[0].apart = from.buttons[0].apart.clone();
    to.buttons[0].tap = Some(keys("h"));
    assert_eq!(
        changes(&from, &to),
        [action(&id, EditGesture::Tap, Some(keys("h")))]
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

// --- The theme ---

fn themed(base: Option<&str>, own: usize) -> EditTheme {
    EditTheme {
        base: base.map(str::to_string),
        own,
    }
}

fn theme(base: Option<&str>, keep_own: bool) -> Change {
    Change::Theme {
        base: base.map(str::to_string),
        keep_own,
    }
}

/// What changes from a template on the theme `was` to the same one on `is`.
fn between(was: &EditTheme, is: &EditTheme) -> Vec<Change> {
    let on = |theme: &EditTheme| EditTemplate {
        theme: theme.clone(),
        ..template()
    };
    changes(&on(was), &on(is))
}

#[test]
fn the_theme_is_one_change() {
    for (was, is, wanted) in [
        (
            themed(None, 0),
            themed(Some("neon"), 0),
            theme(Some("neon"), false),
        ),
        (
            themed(Some("arte"), 0),
            themed(Some("neon"), 0),
            theme(Some("neon"), false),
        ),
        // Its own values stay, or all of them go, with the theme it had or on another one.
        (
            themed(Some("arte"), 18),
            themed(Some("neon"), 18),
            theme(Some("neon"), true),
        ),
        (
            themed(None, 18),
            themed(Some("neon"), 18),
            theme(Some("neon"), true),
        ),
        (
            themed(Some("arte"), 18),
            themed(Some("arte"), 0),
            theme(Some("arte"), false),
        ),
        (
            themed(Some("arte"), 18),
            themed(Some("neon"), 0),
            theme(Some("neon"), false),
        ),
        (
            themed(None, 18),
            themed(Some("default"), 0),
            theme(Some("default"), false),
        ),
    ] {
        assert_eq!(between(&was, &is), [wanted], "from {was:?} to {is:?}");
    }
}

/// To write no theme and to write `default` are the same: who writes one of them goes on writing it.
#[test]
fn no_theme_is_the_default_one() {
    let every = [None, Some("default"), Some("neon")];
    for own in [0, 3] {
        for base in every {
            let same = themed(base, own);
            assert_eq!(between(&same, &same), [], "{same:?}");
        }
        for (was, is) in [(None, Some("default")), (Some("default"), None)] {
            assert_eq!(between(&themed(was, own), &themed(is, own)), [], "{own}");
        }
    }
}

#[test]
fn the_theme_goes_after_the_folders_and_before_the_sizes() {
    let all = after(|to| {
        to.theme = themed(Some("neon"), 0);
        to.pages[0].cols = 4;
        to.folders[0].after_press = AfterPress::Stay;
        to.buttons[1].tap = Some(keys("x"));
    });
    assert_eq!(
        all,
        [
            action("b", EditGesture::Tap, Some(keys("x"))),
            Change::FolderAfterPress {
                id: "tools".into(),
                after: AfterPress::Stay,
            },
            theme(Some("neon"), false),
            Change::Grid {
                place: page("first"),
                rows: 1,
                cols: 4,
            },
        ]
    );
}

// --- What the lock and the mouse button have while they are on ---

fn app(action: &str) -> Option<EditAction> {
    Some(EditAction::App(action.into()))
}

/// [`template`] with `lock`, that locks, in the sidebar, and `run`, that keeps the mouse off, on a page.
/// Neither writes how it is while it is on.
fn with_toggles() -> EditTemplate {
    let mut from = template();
    from.buttons[2].tap = app("app.toggle_mouse_guard");
    from.buttons[3].tap = app("app.toggle_lock");
    from
}

/// A state with nothing of its own, as the window makes it.
fn bare(value: &str) -> EditFace {
    EditFace {
        value: value.into(),
        label: None,
        label_language: None,
        tap: None,
        look: Look::default(),
    }
}

fn put_on(button: &mut EditButton, faces: Vec<EditFace>) {
    button.shows = !faces.is_empty();
    button.faces = faces;
}

fn states(id: &str, on: bool) -> Change {
    Change::States { id: id.into(), on }
}

fn file(path: &str) -> Option<Picture> {
    Some(Picture::File(path.into()))
}

#[test]
fn on_is_written_when_something_is_put() {
    let from = with_toggles();
    for (at, id) in [(3, "lock"), (2, "run")] {
        let made = |edit: &dyn Fn(&mut EditButton)| {
            let mut to = from.clone();
            edit(&mut to.buttons[at]);
            changes(&from, &to)
        };
        // The state goes first, and then each thing of it as in any other.
        let pictured = |button: &mut EditButton| {
            let mut on = bare("on");
            on.look.image = file("images/on.webp");
            put_on(button, vec![on]);
        };
        assert_eq!(
            made(&pictured),
            [states(id, true), image(id, Some(0), file("images/on.webp"))]
        );
        let all = made(&|button| {
            let mut on = bare("on");
            on.label = Some("Locked".into());
            on.look.icon = named("lucide:lock");
            on.look.tone = Some("warning".into());
            on.look.style = [("color.button.border".to_string(), "#ffb040".to_string())].into();
            put_on(button, vec![on]);
        });
        assert_eq!(all[0], states(id, true), "{all:?}");
        assert_eq!(all.len(), 5, "{all:?}");
        for one in &all[1..] {
            let of_it = match one {
                Change::Label { id, face, .. }
                | Change::Icon { id, face, .. }
                | Change::Tone { id, face, .. }
                | Change::Colour { id, face, .. } => (id.as_str(), *face),
                other => panic!("{other:?}"),
            };
            assert_eq!(of_it, (id, Some(0)), "{one:?}");
        }
        // An empty name is one of its own.
        assert_eq!(
            made(&|button| {
                let mut on = bare("on");
                on.label = Some(String::new());
                put_on(button, vec![on]);
            }),
            [
                states(id, true),
                Change::Label {
                    id: id.into(),
                    face: Some(0),
                    text: Some(String::new()),
                    language: None,
                }
            ]
        );
        // What the button does changes before, and what it has of its own is still a change of it.
        let all = made(&|button| {
            pictured(button);
            button.tap = app(["app.toggle_lock", "app.toggle_mouse_guard"][at - 2]);
            button.look.tone = Some("info".into());
        });
        let place = |one: &Change| all.iter().position(|change| change == one).unwrap();
        let tap = app(["app.toggle_lock", "app.toggle_mouse_guard"][at - 2]);
        let tap = place(&action(id, EditGesture::Tap, tap));
        let on = place(&states(id, true));
        assert!(tap < on, "{all:?}");
        assert!(
            on < place(&image(id, Some(0), file("images/on.webp"))),
            "{all:?}"
        );
        assert_eq!(all.len(), 4, "{all:?}");
    }

    // One that has it already does not write it again.
    let mut had = from.clone();
    put_on(&mut had.buttons[3], vec![bare("on")]);
    let mut to = had.clone();
    to.buttons[3].faces[0].look.icon = named("lucide:lock");
    assert_eq!(
        changes(&had, &to),
        [icon("lock", Some(0), named("lucide:lock"))]
    );
    // One written by hand that shows itself in no state has none to put it in: that is written too.
    let mut shows = from.clone();
    shows.buttons[3].shows = true;
    let mut to = shows.clone();
    let mut on = bare("on");
    on.look.icon = named("lucide:lock");
    put_on(&mut to.buttons[3], vec![on]);
    assert_eq!(
        changes(&shows, &to),
        [
            states("lock", true),
            icon("lock", Some(0), named("lucide:lock"))
        ]
    );
}

#[test]
fn on_of_a_copy_is_of_the_copy() {
    let from = with_toggles();
    let mut to = from.clone();
    let mut one = copied(&to, 3, "one", Place::Sidebar, cell(1, 0));
    let mut on = bare("on");
    on.look.image = file("images/on.webp");
    put_on(&mut one, vec![on.clone()]);
    to.buttons.push(one);
    to.pages[2].rows = 2;
    assert_eq!(
        changes(&from, &to),
        [
            copy("lock", "one", Place::Sidebar, cell(1, 0)),
            states("one", true),
            image("one", Some(0), file("images/on.webp")),
        ]
    );

    // Copied with it, it is there; and it can go from the copy alone.
    let mut had = from.clone();
    put_on(&mut had.buttons[3], vec![on]);
    let mut to = had.clone();
    let one = copied(&to, 3, "one", Place::Sidebar, cell(1, 0));
    to.buttons.push(one);
    to.pages[2].rows = 2;
    let copy = copy("lock", "one", Place::Sidebar, cell(1, 0));
    assert_eq!(changes(&had, &to), std::slice::from_ref(&copy));
    put_on(&mut to.buttons[4], vec![]);
    assert_eq!(changes(&had, &to), [copy, states("one", false)]);

    // A new one takes it along: nothing else is said of it.
    let mut to = from.clone();
    let mut new = button("new", Place::Sidebar, cell(1, 0), "x");
    new.tap = app("app.toggle_lock");
    put_on(&mut new, vec![bare("on")]);
    to.buttons.push(new.clone());
    to.pages[2].rows = 2;
    assert_eq!(changes(&from, &to), [Change::Add(new)]);
}

#[test]
fn on_goes_with_its_last_thing() {
    let full = |value: &str| {
        let mut one = bare(value);
        one.label = Some("Locked".into());
        one.look.icon = named("lucide:lock");
        one.look.image = file("images/on.webp");
        one.look.tone = Some("warning".into());
        one
    };
    for faces in [vec![full("on")], vec![full("on"), full("off")]] {
        let mut from = with_toggles();
        put_on(&mut from.buttons[3], faces.clone());
        let mut to = from.clone();
        put_on(&mut to.buttons[3], vec![]);
        // All of it goes at once: there is nothing to compare its states with.
        assert_eq!(changes(&from, &to), [states("lock", false)]);
        // While it has something, only what changes.
        let mut to = from.clone();
        to.buttons[3].faces[0].look.image = None;
        assert_eq!(changes(&from, &to), [image("lock", Some(0), None)]);
    }
}

#[test]
fn a_lock_that_is_no_lock_any_more_loses_it() {
    let mut from = with_toggles();
    let mut on = bare("on");
    on.look.tone = Some("warning".into());
    put_on(&mut from.buttons[3], vec![on.clone()]);
    for tap in [Some(keys("k")), app("app.quit"), app("app.next_page")] {
        let mut to = from.clone();
        to.buttons[3].tap.clone_from(&tap);
        put_on(&mut to.buttons[3], vec![]);
        assert_eq!(
            changes(&from, &to),
            [action("lock", EditGesture::Tap, tap), states("lock", false)]
        );
    }
    // From one to the other it stays, and nothing is said of it.
    let mut to = from.clone();
    to.buttons[3].tap = app("app.toggle_mouse_guard");
    assert_eq!(
        changes(&from, &to),
        [action(
            "lock",
            EditGesture::Tap,
            app("app.toggle_mouse_guard")
        )]
    );
    // And one that was none has it at once.
    let mut to = from.clone();
    to.buttons[0].tap = app("app.toggle_lock");
    put_on(&mut to.buttons[0], vec![on]);
    assert_eq!(
        changes(&from, &to),
        [
            action("map", EditGesture::Tap, app("app.toggle_lock")),
            states("map", true),
            Change::Tone {
                id: "map".into(),
                face: Some(0),
                tone: Some("warning".into()),
            },
        ]
    );
}

// --- The backgrounds ---

fn picture(path: &str) -> Option<Picture> {
    Some(Picture::File(path.into()))
}

fn background(of: BackgroundOf, image: Option<Picture>) -> Change {
    Change::Background { of, image }
}

/// Where the picture of `of` is in `template`.
fn behind<'a>(template: &'a mut EditTemplate, of: &BackgroundOf) -> &'a mut Option<Picture> {
    match of {
        BackgroundOf::Panel => &mut template.panel_background,
        BackgroundOf::EveryPage => &mut template.background,
        BackgroundOf::Page(place) => {
            let mut pages = template.pages.iter_mut();
            let page = pages.find(|page| page.place == *place).unwrap();
            &mut page.background
        }
    }
}

/// Every place a background has in [`five_pages`], as many as are told apart.
fn backgrounds() -> [BackgroundOf; 4] {
    [
        BackgroundOf::Panel,
        BackgroundOf::EveryPage,
        BackgroundOf::Page(page("second")),
        BackgroundOf::Page(page_in(Some("tools"), "two")),
    ]
}

/// In every place: put where there was none, changed for another one, and taken away; a new one that is not a
/// file yet too. What is in the other places is no change.
#[test]
fn each_background_is_one_change_of_its_place() {
    let news = [picture("a.png"), Some(Picture::New(7)), None];
    for of in backgrounds() {
        for was in [picture("a.png"), picture("b.png"), None] {
            for is in &news {
                let mut from = five_pages();
                for other in backgrounds() {
                    *behind(&mut from, &other) = picture("other.png");
                }
                behind(&mut from, &of).clone_from(&was);
                let mut to = from.clone();
                behind(&mut to, &of).clone_from(is);
                let wanted = match was == *is {
                    true => Vec::new(),
                    false => vec![background(of.clone(), is.clone())],
                };
                assert_eq!(changes(&from, &to), wanted, "{of:?} from {was:?}");
            }
        }
    }
}

/// From one place to the other there are two: what it leaves and where it goes.
#[test]
fn a_background_that_moves_leaves_its_place() {
    let places = [BackgroundOf::Panel, BackgroundOf::EveryPage];
    for (at, of) in places.iter().enumerate() {
        let other = &places[1 - at];
        let mut from = five_pages();
        *behind(&mut from, of) = picture("a.png");
        let mut to = from.clone();
        *behind(&mut to, other) = behind(&mut to, of).take();
        let all = changes(&from, &to);
        assert_eq!(all.len(), 2, "{all:?}");
        for wanted in [
            background(of.clone(), None),
            background(other.clone(), picture("a.png")),
        ] {
            assert!(all.contains(&wanted), "{wanted:?} is not in {all:?}");
        }
    }
}

#[test]
fn the_backgrounds_go_after_the_theme_and_before_the_sizes() {
    let all = after(|to| {
        for of in backgrounds() {
            *behind(to, &of) = picture("a.png");
        }
        to.theme = themed(Some("neon"), 0);
        to.pages[0].cols = 4;
        to.folders[0].after_press = AfterPress::Stay;
    });
    let kinds: Vec<&str> = all
        .iter()
        .map(|change| match change {
            Change::FolderAfterPress { .. } => "folder",
            Change::Theme { .. } => "theme",
            Change::Background { .. } => "background",
            Change::Grid { .. } => "size",
            _ => "another",
        })
        .collect();
    let four = ["background"; 4];
    assert_eq!(kinds, [&["folder", "theme"][..], &four, &["size"]].concat());
}

/// That of a page that goes, alone or with its folder, goes with it.
#[test]
fn the_background_of_what_goes_is_no_change() {
    let mut from = five_pages();
    for of in backgrounds() {
        *behind(&mut from, &of) = picture("a.png");
    }
    let mut to = from.clone();
    take_away(&mut to, &page("second"));
    assert_eq!(
        changes(&from, &to),
        [Change::RemovePage {
            place: page("second")
        }]
    );
    let mut to = from.clone();
    for id in ["one", "two"] {
        take_away(&mut to, &page_in(Some("tools"), id));
    }
    to.folders.clear();
    assert_eq!(
        changes(&from, &to),
        [Change::RemoveFolder { id: "tools".into() }]
    );
}

/// A look with an image, and the colours it is painted with, by the end of their names.
#[derive(Clone)]
struct Painted {
    look: Look,
    label: &'static str,
    colours: [(&'static str, &'static str); 8],
}

impl Painted {
    fn colour(&mut self, name: &str, value: &'static str) {
        let mut all = self.colours.iter_mut();
        all.find(|(one, _)| *one == name).unwrap().1 = value;
    }

    fn vars(&self) -> Vec<ThemeVar> {
        let all = self.colours.iter();
        all.map(|(name, value)| ThemeVar {
            name: format!("--plinth-color-button-{name}"),
            value: value.to_string(),
        })
        .collect()
    }
}

fn is_same(off: &Painted, on: &Painted) -> bool {
    let (vars_off, vars_on) = (off.vars(), on.vars());
    seem_the_same(
        &Seen {
            look: &off.look,
            label: off.label,
            vars: &vars_off,
        },
        &Seen {
            look: &on.look,
            label: on.label,
            vars: &vars_on,
        },
    )
}

#[test]
fn two_states_with_an_image_that_look_the_same() {
    let painted = |hide_label: bool, icon: Option<Picture>| Painted {
        look: Look {
            image: file("images/lock.webp"),
            icon,
            hide_label,
            ..Look::default()
        },
        label: "Lock",
        colours: [
            ("background-rest", "#101010"),
            ("text-rest", "#e0e0e0"),
            ("border", "#404040"),
            ("background-pressed", "#202020"),
            ("icon-rest", "#d0d0d0"),
            ("halo-rest", "#00000000"),
            ("shadow", "#00000000"),
            ("chip-background-rest", "#00000000"),
        ],
    };
    let of_plinth = || named("lucide:lock");
    let of_a_file = || file("images/sign.png");
    // How it is drawn, and which of what may change is seen on it.
    let drawn: [(&str, Painted, &[&str]); 6] = [
        (
            "its name, over a strip",
            painted(false, None),
            &["name", "second text", "text", "background"],
        ),
        (
            "its name and an icon of Plinth",
            painted(false, of_plinth()),
            &["name", "second text", "text", "icon colour", "disc"],
        ),
        (
            "its name and an icon of a file",
            painted(false, of_a_file()),
            &["name", "second text", "text", "disc"],
        ),
        ("only its image", painted(true, None), &[]),
        (
            "an icon of Plinth",
            painted(true, of_plinth()),
            &["icon colour", "disc"],
        ),
        ("an icon of a file", painted(true, of_a_file()), &["disc"]),
    ];
    type Edit = fn(&mut Painted);
    let edits: [(&str, Edit); 13] = [
        ("image", |on| on.look.image = file("images/other.webp")),
        ("a new image", |on| on.look.image = Some(Picture::New(7))),
        ("icon", |on| on.look.icon = named("lucide:key")),
        ("border", |on| on.colour("border", "#ffffff")),
        ("halo", |on| on.colour("halo-rest", "#ffffff80")),
        ("shadow", |on| on.colour("shadow", "#ffffff80")),
        ("name", |on| on.label = "Locked"),
        ("second text", |on| on.look.sublabel = Some("On".into())),
        ("text", |on| on.colour("text-rest", "#ffffff")),
        ("background", |on| on.colour("background-rest", "#ffffff")),
        ("icon colour", |on| on.colour("icon-rest", "#ffffff")),
        ("disc", |on| on.colour("chip-background-rest", "#ffffff")),
        // Nobody sees them: what is on does not change as it is touched, and a tone is its colours.
        ("nothing that is seen", |on| {
            on.colour("background-pressed", "#ffffff");
            on.look.tone = Some("warning".into());
        }),
    ];
    const ALWAYS: [&str; 6] = ["image", "a new image", "icon", "border", "halo", "shadow"];
    for (how, off, seen) in &drawn {
        assert!(is_same(off, off), "{how}");
        for (what, edit) in edits {
            let mut on = off.clone();
            edit(&mut on);
            let is_told_apart = ALWAYS.contains(&what) || seen.contains(&what);
            assert_eq!(is_same(off, &on), !is_told_apart, "{how}: another {what}");
            assert_eq!(is_same(&on, off), !is_told_apart, "{how}: another {what}");
        }
        // Without an image nothing is said, not even of two that are the same.
        let mut bare = off.clone();
        bare.look.image = None;
        assert!(!is_same(&bare, &bare), "{how}");
        assert!(!is_same(off, &bare), "{how}");
        assert!(!is_same(&bare, off), "{how}");
    }
}

// --- Widgets ---

fn meter(look: &str, measure: &str) -> EditWidget {
    EditWidget {
        name: WidgetName::new("performance-meter").unwrap(),
        look: Some(word(look)),
        params: [(word("measure"), choice(measure))].into(),
        hide_value: false,
    }
}

/// [`template`] with `map` as a text of the CPU with all a button can have, and `bag` as a widget.
fn with_meters() -> EditTemplate {
    let mut from = template();
    let map = &mut from.buttons[0];
    map.label = "CPU {value}%".into();
    map.shows = true;
    map.reads = Some((WidgetRead::Cpu, MemoryUnit::Percent));
    map.double_tap = Some(keys("n"));
    map.look = Look {
        icon: named("lucide:cpu"),
        image: Some(Picture::File("images/fire.png".into())),
        tone: Some("warning".into()),
        sublabel: Some("{value}%".into()),
        ..Look::default()
    };
    map.faces = vec![EditFace {
        value: "above 80".into(),
        label: Some("HOT {value}%".into()),
        label_language: None,
        tap: Some(keys("h")),
        look: Look {
            image: Some(Picture::File("images/red.png".into())),
            tone: Some("danger".into()),
            ..Look::default()
        },
    }];
    let bag = &mut from.buttons[1];
    bag.label = "CPU".into();
    bag.shows = true;
    bag.widget = Some(meter("radar", "cpu"));
    from
}

/// `button`, which shows a text, as the window makes a widget of it.
fn converted(button: &EditButton) -> EditButton {
    EditButton {
        label: "CPU".into(),
        reads: None,
        own_pace: false,
        widget: Some(meter("radar", "cpu")),
        faces: Vec::new(),
        look: Look {
            icon: None,
            sublabel: None,
            ..button.look.clone()
        },
        ..button.clone()
    }
}

/// The changes from [`with_meters`] to what `edit` makes of it, but for how large the page is by then,
/// which is of other tests.
fn of_meters(edit: impl FnOnce(&mut EditTemplate)) -> Vec<Change> {
    changes_of(with_meters(), edit)
}

/// The changes from `from` to what `edit` makes of it, without those of the size of a page.
fn changes_of(from: EditTemplate, edit: impl FnOnce(&mut EditTemplate)) -> Vec<Change> {
    let mut to = from.clone();
    edit(&mut to);
    let mut all = changes(&from, &to);
    all.retain(|change| !matches!(change, Change::Grid { .. }));
    all
}

/// The button `id` is called `text`, as what is the same in every language.
fn called(id: &str, text: &str) -> Change {
    Change::Label {
        id: id.into(),
        face: None,
        text: Some(text.into()),
        language: None,
    }
}

fn to_widget(id: &str) -> Change {
    Change::ToWidget {
        id: id.into(),
        widget: meter("radar", "cpu"),
    }
}

/// All that goes with it goes in that change, so nothing is asked of what is no longer there.
#[test]
fn a_text_that_becomes_a_widget_is_one_change() {
    assert_eq!(
        of_meters(|to| to.buttons[0] = converted(&to.buttons[0])),
        [to_widget("map")]
    );
}

/// What is done to it after that, and before it is saved, is a change more, after it or not.
#[test]
fn what_is_changed_of_what_was_a_text_is_a_change_more() {
    let mut all = of_meters(|to| {
        let mut map = converted(&to.buttons[0]);
        map.tap = Some(keys("t"));
        map.look.tone = None;
        map.look.image = None;
        map.cell = cell(3, 3);
        to.buttons[0] = map;
    });
    let at = all.iter().position(|change| *change == to_widget("map"));
    all.remove(at.expect("it is a widget"));
    let id = || "map".to_string();
    let wanted = [
        action("map", EditGesture::Tap, Some(keys("t"))),
        image("map", None, None),
        Change::Tone {
            id: id(),
            face: None,
            tone: None,
        },
        Change::Cell {
            id: id(),
            place: page("main"),
            cell: cell(3, 3),
        },
    ];
    for change in &wanted {
        assert!(all.contains(change), "{change:?} is not in {all:?}");
    }
    assert_eq!(all.len(), wanted.len(), "{all:?}");
}

#[test]
fn what_changes_of_a_widget_is_one_change() {
    let hidden = EditWidget {
        hide_value: true,
        ..meter("radar", "cpu")
    };
    for (widget, name) in [
        (meter("gauge", "cpu"), "CPU"),
        (meter("radar", "memory"), "RAM"),
        (meter("bar", "memory"), "Mine"),
        (hidden, "CPU"),
    ] {
        let all = of_meters(|to| {
            to.buttons[1].widget = Some(widget.clone());
            to.buttons[1].label = name.into();
        });
        let id = "bag".to_string();
        let mut wanted = vec![Change::Widget { id, widget }];
        // The other names are those the change leaves by itself.
        if name == "Mine" {
            wanted.push(called("bag", name));
        }
        assert_eq!(all, wanted, "{name}");
    }
}

/// The name that was there before is written again when the measure would take it away.
#[test]
fn the_name_kept_with_another_measure_is_said() {
    let from = with_meters();
    let mut to = from.clone();
    to.buttons[1].widget = Some(meter("radar", "memory"));
    let all = changes(&from, &to);
    let named = Change::Label {
        id: "bag".into(),
        face: None,
        text: Some("CPU".into()),
        language: None,
    };
    let at = |one: &dyn Fn(&Change) -> bool| all.iter().position(one);
    let widget = at(&|change| matches!(change, Change::Widget { .. }));
    let name = at(&|change| *change == named);
    assert!(widget.is_some() && name > widget, "{all:?}");
}

#[test]
fn a_copy_of_a_text_becomes_a_widget_after_it_is_copied() {
    let all = of_meters(|to| {
        let copy = copied(to, 0, "button_1", page("main"), cell(2, 0));
        to.buttons.push(converted(&copy));
    });
    assert_eq!(
        all,
        [
            copy("map", "button_1", page("main"), cell(2, 0)),
            to_widget("button_1"),
        ]
    );
}

#[test]
fn a_new_widget_is_added_and_one_that_is_moved_is_not_changed() {
    let new = EditButton {
        label: "CPU".into(),
        tap: None,
        shows: true,
        widget: Some(meter("radar", "cpu")),
        ..button("button_1", page("main"), cell(2, 0), "m")
    };
    let all = of_meters(|to| {
        to.buttons.push(new.clone());
        to.buttons[1].cell = cell(4, 0);
    });
    let moved = Change::Cell {
        id: "bag".into(),
        place: page("main"),
        cell: cell(4, 0),
    };
    assert_eq!(all, [moved, Change::Add(new)]);
}

/// A widget may have no name, or one only in languages that are not seen here: nothing is said of
/// it, whatever changes, or it would be written with an empty one.
#[test]
fn a_widget_without_a_name_is_not_given_one() {
    let mut from = with_meters();
    from.buttons[1].label = String::new();
    let in_gigabytes = {
        let mut meter = meter("radar", "memory");
        meter.params.insert(word("unit"), choice("gb"));
        meter
    };
    for widget in [
        meter("radar", "memory"),
        in_gigabytes,
        meter("gauge", "cpu"),
    ] {
        let all = changes_of(from.clone(), |to| {
            to.buttons[1].widget = Some(widget.clone());
        });
        let id = "bag".to_string();
        assert_eq!(all, [Change::Widget { id, widget }]);
    }
    // One that the user writes is said.
    let all = changes_of(from, |to| {
        to.buttons[1].widget = Some(meter("radar", "memory"));
        to.buttons[1].label = "Load".into();
    });
    assert_eq!(all[1..], [called("bag", "Load")]);
}

/// With or without an empty name of its own, which here is not known, a text has one once it is a
/// widget.
#[test]
fn a_text_without_a_name_that_is_a_widget_is_given_one() {
    let mut from = with_meters();
    from.buttons[0].label = String::new();
    let all = changes_of(from, |to| to.buttons[0] = converted(&to.buttons[0]));
    assert_eq!(all, [to_widget("map"), called("map", "CPU")]);
}

// --- What the template changes of a widget ---

fn in_widget(path: &str) -> EditPart {
    EditPart::Image(Picture::File(format!("widgets/performance-meter/{path}")))
}

/// [`with_meters`], whose template changes a radar and a bar.
fn with_colours() -> EditTemplate {
    let mut from = with_meters();
    let radar = [
        (word("glass"), in_widget("glass.png")),
        (word("signal"), EditPart::Colour("#7dffa0".into())),
        (word("turn"), EditPart::Time(2000)),
    ];
    let bar = [(word("fill"), EditPart::Colour("#33ccff80".into()))];
    let looks = [(word("bar"), bar.into()), (word("radar"), radar.into())];
    let name = WidgetName::new("performance-meter").unwrap();
    from.widget_looks = [(name, looks.into())].into();
    from
}

fn part(look: &str, part: &str, value: Option<PartValue>) -> Change {
    Change::WidgetPart {
        widget: WidgetName::new("performance-meter").unwrap(),
        look: word(look),
        part: word(part),
        value,
    }
}

fn colour(r: u8, g: u8, b: u8, a: u8) -> Option<PartValue> {
    Some(PartValue::Colour(Rgba8 { r, g, b, a }))
}

/// Each part that is another one, and no other: the picture from the folder of its widget, as its file
/// writes it.
#[test]
fn a_part_of_a_look_is_one_change() {
    let from = with_colours();
    assert_eq!(changes(&from, &from.clone()), []);

    let mut to = from.clone();
    let looks = to.widget_looks.values_mut().next().unwrap();
    let radar = looks.get_mut(&word("radar")).unwrap();
    radar.insert(word("signal"), EditPart::Colour("#ff2030".into()));
    radar.insert(word("glass"), in_widget("new/red.webp"));
    radar.insert(word("signal_alarm"), EditPart::Colour("#01020304".into()));
    radar.insert(word("turn"), EditPart::Time(2500));
    let gauge = [(word("fill"), EditPart::Colour("#000000".into()))];
    looks.insert(word("gauge"), gauge.into());
    let red = ImagePath::parse("new/red.webp").unwrap();
    let slow = std::time::Duration::from_millis(2500);
    let wanted = [
        part("gauge", "fill", colour(0, 0, 0, 255)),
        part("radar", "glass", Some(PartValue::Image(red))),
        part("radar", "signal", colour(0xff, 0x20, 0x30, 255)),
        part("radar", "signal_alarm", colour(1, 2, 3, 4)),
        part("radar", "turn", Some(PartValue::Time(slow))),
    ];
    assert_eq!(changes(&from, &to), wanted);
}

/// To go back to what the widget comes with is a change too: of one part, of a look and of all.
#[test]
fn a_part_that_goes_is_one_change() {
    let gone = |edit: &dyn Fn(&mut EditTemplate)| {
        let from = with_colours();
        let mut to = from.clone();
        edit(&mut to);
        changes(&from, &to)
    };
    let radar = [
        part("radar", "glass", None),
        part("radar", "signal", None),
        part("radar", "turn", None),
    ];
    let one = gone(&|to| {
        let looks = to.widget_looks.values_mut().next().unwrap();
        looks
            .get_mut(&word("radar"))
            .unwrap()
            .remove(&word("signal"));
    });
    assert_eq!(one, [part("radar", "signal", None)]);
    // Empty or not there, it is the same.
    let emptied = gone(&|to| {
        let looks = to.widget_looks.values_mut().next().unwrap();
        looks.get_mut(&word("radar")).unwrap().clear();
    });
    assert_eq!(emptied, radar);
    let taken = gone(&|to| {
        let looks = to.widget_looks.values_mut().next().unwrap();
        looks.remove(&word("radar"));
    });
    assert_eq!(taken, radar);
    let all = gone(&|to| to.widget_looks.clear());
    let [first, rest @ ..] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!((first, rest), (&part("bar", "fill", None), &radar[..]));
}

/// With something of the buttons too, each thing is its own change, and a button that only has another
/// look changes nothing of what the looks are.
#[test]
fn a_button_and_a_look_are_changed_apart() {
    let from = with_colours();
    let mut to = from.clone();
    to.buttons[1].widget = Some(meter("bar", "cpu"));
    let looks = to.widget_looks.values_mut().next().unwrap();
    let bar = looks.get_mut(&word("bar")).unwrap();
    bar.insert(word("fill"), EditPart::Colour("#ffffff".into()));
    let all = changes(&from, &to);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(matches!(&all[0], Change::Widget { id, .. } if id == "bag"));
    assert_eq!(all[1], part("bar", "fill", colour(255, 255, 255, 255)));
}
