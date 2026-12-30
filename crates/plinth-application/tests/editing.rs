//! What was done to a template, as the list of changes to write in its file.

use plinth_application::editing::{
    changes, Cell, Change, EditAction, EditButton, EditFolder, EditGesture, EditPage, EditTemplate,
    OnPanel, Place,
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
        has_look: false,
        keys_language: None,
        changes_every_language: false,
        on_panel: OnPanel::Shown,
        icon: None,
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
        gesture,
        action,
    }
}

#[test]
fn changes_of_nothing_is_nothing() {
    assert_eq!(made_by(|_| {}), []);
    // Nor is another order of the buttons, or what the file does not say.
    let shown = made_by(|to| {
        to.buttons.reverse();
        to.buttons[0].on_panel = OnPanel::LeadsNowhere;
        to.buttons[0].icon = Some(3);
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
        text: "Mapa".into(),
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
                text: "Mapa".into(),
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
