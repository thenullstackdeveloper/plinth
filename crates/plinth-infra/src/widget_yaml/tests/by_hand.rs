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

/// The comments under the last part of a look, and under the last limit, are of what is above them: a look
/// that is added goes after them. One that is not as far in is of the file.
#[test]
fn a_comment_stays_with_what_it_is_under() {
    for (text, added) in [
        (
            "version: 1\nlooks:\n  radar:\n    turn: 4s\n    # mark: '#ff0000'\n\n    # slow\n# The end.\n",
            "# The end.\n",
        ),
        (
            "version: 1\nlooks:\n  radar:\n    turn: 4s   # slow\n    # the end of it\n",
            "",
        ),
        (
            "version: 1\nlooks:\n  radar: { turn: 4s }\n    # deep\n  # of all of them\nsettings: { cpu_warn: 75 }\n",
            "  # of all of them\nsettings: { cpu_warn: 75 }\n",
        ),
        (
            "version: 1\nlooks:\n  radar:\n    turn: 4s\n    # no end",
            "",
        ),
        (
            "version: 1\nsettings:\n  cpu_warn: 75\n  # cpu_alarm: 90\n# The end.\n",
            "# The end.\n",
        ),
    ] {
        for end in ["\n", "\r\n"] {
            let (text, added) = (text.replace('\n', end), added.replace('\n', end));
            let red = colour(0xff, 0x20, 0x30, 255);
            let after = with_part(&text, &word("bar"), &word("fill"), Some(&red)).unwrap();
            let above = text.strip_suffix(&added).unwrap();
            let above = above.strip_suffix(end).unwrap_or(above);
            let rest = after.strip_prefix(above).unwrap_or_else(|| panic!("{after}"));
            let look = rest.strip_suffix(&added).unwrap_or_else(|| panic!("{after}"));
            assert!(look.contains("bar") && !look.contains('#') || look.contains("#ff2030"), "{after}");
            let (read, notes) = read_widget(&after);
            assert_eq!(notes, [], "{after}");
            assert_eq!(read.looks[&word("bar")][&word("fill")], red, "{after}");
            assert_eq!(comments_of(&after), comments_of(&text), "{after}");
            // And it goes as it came; the last line has its end then.
            let whole = match text.ends_with('\n') {
                true => text.clone(),
                false => format!("{text}{end}"),
            };
            let without = with_part(&after, &word("bar"), &word("fill"), None);
            assert_eq!(without, Ok(whole), "{after}");
        }
    }
}
