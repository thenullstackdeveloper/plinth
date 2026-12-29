//! No text for people is written loose in this crate: they are all in
//! `src/say/`, where every language has them. This reads the source of the
//! rest and looks for literals written like a text.
//!
//! What goes to the log is in English and is not one of them: `eprintln!`, and
//! `expect`, whose text only a panic says.

use std::path::{Path, PathBuf};

/// Texts that are still to be moved to `src/say/`: the file, and the literal.
const TO_TRANSLATE: &[(&str, &str)] = &[
    ("applications.rs", "`{file}` is not a program"),
    ("applications.rs", "Windows Explorer cannot have a template"),
    ("applications.rs", "`{}` is already in the list"),
    ("commands.rs", "Display {}"),
    ("commands.rs", "`{name}` does not fit this display: {}"),
    ("commands.rs", "the panel window is gone"),
    ("commands.rs", "unknown key size `{key_size}`"),
    ("commands.rs", "unknown language `{tag}`"),
    ("commands.rs", "The language could not be saved: {why}"),
    ("commands.rs", "unknown layout `{layout}`"),
    ("commands.rs", "unknown motion `{motion}`"),
    ("commands.rs", "unknown sidebar side `{side}`"),
    ("commands.rs", "`{}` is no longer in its folder"),
    (
        "commands.rs",
        "The panel is locked: unlock it to change its template",
    ),
    ("commands.rs", "`{}` did not load: {}"),
    ("commands.rs", "No profile is being imported."),
    ("import.rs", "Choose a program"),
    ("import.rs", "Program"),
    ("import.rs", "the dialog could not be opened: {e}"),
    ("import.rs", "Import Stream Deck profile"),
    ("import.rs", "Stream Deck profile"),
    ("import.rs", "Choose where to put the template"),
    ("import.rs", "Save the import report"),
    ("import.rs", "could not be prepared: {e}"),
    ("import.rs", "does not make a template that loads: {why}"),
    ("import.rs", "Theme"),
    (
        "import.rs",
        "Low contrast: `{}` on `{}` is {:.1}:1, and it needs {}:1.",
    ),
    (
        "import.rs",
        "This profile makes a template: its report goes next to it.",
    ),
    ("import.rs", "The report could not be written: {e}"),
    ("import.rs", "could not be read: {e}"),
    ("import.rs", "`{path}` is not a path inside the template"),
    ("import.rs", "The template could not be written: {e}"),
    (
        "import.rs",
        "There is no folder for {}, so the template's launchers were not added.",
    ),
    (
        "import.rs",
        "{}, so the template's launchers were not added to it.",
    ),
    (
        "import.rs",
        "{name} could not be written ({e}), so the template's launchers were not added.",
    ),
    (
        "import.rs",
        "There is nothing to import from `{file_name}`.",
    ),
    ("import.rs", "No profile is being imported."),
    ("panel.rs", "Windows did not accept the key: {why}"),
    ("panel.rs", "the embedded template"),
    ("templates.rs", "`{key}` is not a template key"),
    ("templates.rs", "`{label}` does not fit this display: {why}"),
    ("tray.rs", "Panel locked: unlock it to change template"),
    ("tray.rs", "Built-in"),
    ("tray.rs", "My templates"),
    ("tray.rs", "Import Stream Deck profile…"),
    ("tray.rs", "Reload templates"),
    ("tray.rs", "Open templates folder"),
    ("tray.rs", "Templates"),
    (
        "tray.rs",
        "{}. No launcher is shown until it is mended and you pick Reload templates in the tray.",
    ),
    ("visibility.rs", "the panel window is gone"),
];

/// Literals that nobody reads on a screen: the file, the literal and why.
const NOT_FOR_PEOPLE: &[(&str, &str, &str)] = &[
    (
        "data_uri.rs",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        "the signs of base64",
    ),
    ("import.rs", "streamDeckProfile", "the extension of a file"),
    (
        "import.rs",
        "schema_version: \"1\"",
        "a template, to measure the room for its buttons",
    ),
    (
        "lib.rs",
        "could not determine the config directory",
        "only the log says it",
    ),
    (
        "test_mode.rs",
        "{DIR_VARIABLE} is not set",
        "only a test build says it",
    ),
    ("tray.rs", "Plinth (test)", "only a test build is called so"),
    ("tray.rs", "Plinth", "a name"),
    ("window.rs", "Plinth", "a name"),
];

/// A piece of Rust that counts here.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A word: a name or a keyword.
    Word(String),
    /// Any other sign.
    Sign(char),
    /// A literal, as it is once read.
    Text(String),
}

/// The words, the signs and the literals of `source`, without its comments.
fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = at(i);
        if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && at(i) != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            loop {
                match (at(i), at(i + 1)) {
                    ('/', '*') => (depth, i) = (depth + 1, i + 2),
                    ('*', '/') => (depth, i) = (depth - 1, i + 2),
                    _ => i += 1,
                }
                if depth == 0 || i >= chars.len() {
                    break;
                }
            }
        } else if c == '"' {
            let (text, end) = quoted(&chars, i + 1);
            found.push(Token::Text(text));
            i = end;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while at(i).is_alphanumeric() || at(i) == '_' {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let hashes = chars[i..].iter().take_while(|&&c| c == '#').count();
            if word.ends_with('r') && word.len() <= 2 && at(i + hashes) == '"' {
                let start = i + hashes + 1;
                let ends = |i: usize| at(i) == '"' && (1..=hashes).all(|n| at(i + n) == '#');
                let end = (start..chars.len()).find(|&i| ends(i)).expect("it ends");
                found.push(Token::Text(chars[start..end].iter().collect()));
                i = end + hashes + 1;
            } else {
                found.push(Token::Word(word));
            }
        } else if c == '\'' && at(i + 1) == '\\' {
            // A sign written with an escape: `'\n'`, `'\u{2026}'`, `'\''`.
            i += 3;
            while at(i) != '\'' {
                i += 1;
            }
            i += 1;
        } else if c == '\'' && at(i + 2) == '\'' {
            i += 3;
        } else {
            if !c.is_whitespace() {
                found.push(Token::Sign(c));
            }
            i += 1;
        }
    }
    found
}

/// The literal of `chars` that starts at `i`, after its quote, and where it ends.
fn quoted(chars: &[char], mut i: usize) -> (String, usize) {
    let mut text = String::new();
    while chars[i] != '"' {
        if chars[i] != '\\' {
            text.push(chars[i]);
            i += 1;
        } else if chars[i + 1] == '\n' {
            // The line goes on where the next one starts to say something.
            i += 1;
            while chars[i].is_whitespace() {
                i += 1;
            }
        } else {
            text.push(if chars[i + 1] == 'n' {
                '\n'
            } else {
                chars[i + 1]
            });
            i += 2;
        }
    }
    (text, i + 1)
}

/// Where what opens at `open` closes, or the end: `tokens[open]` is `(`, `[` or `{`.
fn closing(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::Sign('(' | '[' | '{') => depth += 1,
            Token::Sign(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i;
        }
    }
    tokens.len()
}

/// Whether `text` is written like a text for people: a word that starts with a
/// capital letter, or two words.
fn is_like_a_text(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let lower = |c: char| c.is_ascii_lowercase();
    chars
        .windows(2)
        .any(|two| two[0].is_ascii_uppercase() && lower(two[1]))
        || chars
            .windows(3)
            .any(|three| lower(three[0]) && three[1] == ' ' && lower(three[2]))
}

/// The literals of `source` written like a text, outside its tests and what
/// only goes to the log.
fn loose_texts(source: &str) -> Vec<String> {
    let tokens = tokens(source);
    let word = |i: usize, what: &str| matches!(tokens.get(i), Some(Token::Word(w)) if w == what);
    let sign = |i: usize, what: char| tokens.get(i) == Some(&Token::Sign(what));
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if sign(i, '#') && sign(i + 1, '[') {
            let end = closing(&tokens, i + 1);
            let only_for_tests = word(i + 2, "cfg") && word(i + 4, "test") && sign(i + 5, ')');
            i = end + 1;
            if only_for_tests {
                // What it is over: up to the end of its braces, or of its line.
                while i < tokens.len() && !sign(i, '{') && !sign(i, ';') {
                    i += 1;
                }
                i = if sign(i, '{') { closing(&tokens, i) } else { i } + 1;
            }
        } else if word(i, "eprintln") && sign(i + 1, '!') {
            i = closing(&tokens, i + 2) + 1;
        } else if word(i, "expect") && sign(i + 1, '(') {
            i = closing(&tokens, i + 1) + 1;
        } else {
            match &tokens[i] {
                Token::Text(text) if is_like_a_text(text) => found.push(text.clone()),
                _ => {}
            }
            i += 1;
        }
    }
    found
}

/// Every file of Rust under `folder`.
fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("the folder can be read") {
        let path = entry.expect("its entries can be read").path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// Every loose text of `src/` outside `say/`, with its file, by its path in
/// `src/`. One of several lines is known by the first.
fn loose_texts_of_the_crate() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for path in sources(&src) {
        let file = path.strip_prefix(&src).expect("it is in src");
        // `packaging.rs` is all tests: `lib.rs` has it with `#[cfg(test)]`.
        if file.starts_with("say") || file == Path::new("packaging.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("the file can be read");
        let file = file.to_string_lossy().replace('\\', "/");
        for text in loose_texts(&source) {
            let first_line = text.lines().next().unwrap_or_default();
            found.push((file.clone(), first_line.to_string()));
        }
    }
    found
}

#[test]
fn every_text_for_people_is_in_say() {
    let loose: Vec<(String, String)> = loose_texts_of_the_crate()
        .into_iter()
        .filter(|(file, text)| {
            let known = |listed: &(&str, &str)| (listed.0, listed.1) == (file, text);
            !TO_TRANSLATE.iter().any(known)
                && !NOT_FOR_PEOPLE.iter().any(|&(f, t, _)| known(&(f, t)))
        })
        .collect();
    assert!(loose.is_empty(), "texts outside src/say/: {loose:#?}");
}

#[test]
fn nothing_is_listed_that_is_no_longer_there() {
    let loose = loose_texts_of_the_crate();
    let listed = TO_TRANSLATE
        .iter()
        .copied()
        .chain(NOT_FOR_PEOPLE.iter().map(|&(file, text, _)| (file, text)));
    let gone: Vec<(&str, &str)> = listed
        .filter(|&(file, text)| {
            !loose
                .iter()
                .any(|(f, t)| (f.as_str(), t.as_str()) == (file, text))
        })
        .collect();
    assert!(gone.is_empty(), "take them off the list: {gone:#?}");
}

#[test]
fn a_loose_text_is_found_wherever_it_is_written() {
    let source = r##"
        //! A Comment with "Quotes in it".
        /* Another "One here" /* and inside */ */
        const A: &str = "Quit";
        fn f<'a>(x: &'a str) -> char {
            eprintln!("plinth: could not {}", g("Never Said"));
            let y = g().expect("It is there");
            let z = r#"He said "Yes now""#;
            let q = '"'; let e = '\''; let n = '\u{22}';
            format!("not here {x}");
            "two \
             words";
            ("app.quit", "quit", "WM_CLOSE", "a-b")
        }
        #[cfg(test)]
        mod tests { const T: &str = "Only a test"; fn t() { "One More"; } }
        #[cfg(feature = "Some Feature")]
        const B: &str = "Last one";
    "##;
    assert_eq!(
        loose_texts(source),
        [
            "Quit",
            "He said \"Yes now\"",
            "not here {x}",
            "two words",
            "Last one"
        ]
    );
}
