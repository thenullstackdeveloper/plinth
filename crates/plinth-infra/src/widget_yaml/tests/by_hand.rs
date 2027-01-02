//! The file of a widget that is not written, and why; and the one somebody wrote something in for people,
//! which is never taken away.

use plinth_application::{ByHand, EditError};

use super::*;

#[test]
fn each_file_says_why_it_is_only_changed_by_hand() {
    for (text, why) in [
        ("", None),
        ("version: 1\n", None),
        ("\u{feff}version: 1\r\nlooks: { radar: }\r\n", None),
        ("version: 1\nlooks: {\n", Some(ByHand::NotYaml)),
        ("- version: 1\n", Some(ByHand::NotYaml)),
        ("version: 2\n", Some(ByHand::UnknownVersion)),
        ("# nothing yet\n", Some(ByHand::UnknownVersion)),
        ("version: 1\nlooks: 3\n", Some(ByHand::WrongKind)),
        ("version: 1\nlooks: { radar: 3 }\n", Some(ByHand::WrongKind)),
        (
            "version: 1\nlooks: { radar: &a { turn: 2s }, bar: *a }\n",
            Some(ByHand::Shortcuts),
        ),
    ] {
        assert_eq!(why_by_hand(text), why, "{text}");
    }
}

/// One that would be too large says so, and not that it is written in an odd way.
#[test]
fn one_with_no_more_room_says_it() {
    let most = usize::try_from(MAX_WIDGET_FILE).unwrap();
    let text = "version: 1\n";
    let text = format!("{text}# {}\n", "x".repeat(most - text.len() - 3));
    let after = with_part(&text, &word("radar"), &word("turn"), Some(&millis(2000)));
    let Err(EditError::WidgetByHand { why, .. }) = after else {
        panic!("{after:?}");
    };
    assert_eq!(why, ByHand::TooLarge);
}

/// With a comment in any place of it the file stays when its last part goes, also if the comment was
/// beside what goes.
#[test]
fn one_with_a_comment_is_not_taken_away() {
    for text in [
        "version: 1\nlooks: { radar: { turn: 2s } }   # slow\n",
        "version: 1\nlooks:\n  radar:   # the left one\n    turn: 2s\n",
        "version: 1\nlooks: { radar: { turn: 2s } }\n# The end.",
    ] {
        let after = with_part(text, &word("radar"), &word("turn"), None).unwrap();
        assert!(after.starts_with("version: 1\n"), "{text}\n{after}");
        let (said, notes) = read_widget(&after);
        assert_eq!((said, notes), (WidgetLooks::default(), vec![]), "{after}");
    }
    // A sign in a text is no comment.
    let text = "version: 1\nlooks: { radar: { signal: '#ff2030' } }\n";
    assert_eq!(
        with_part(text, &word("radar"), &word("signal"), None),
        Ok(String::new())
    );
}
