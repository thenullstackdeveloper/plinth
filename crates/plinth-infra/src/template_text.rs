//! The text of a template, changed piece by piece: an edit only touches the
//! lines of what it changes, so the comments, the order and the way the rest
//! is written stay.
//!
//! The parser says where each value starts and ends, and an edit cuts there
//! and writes in its place. It is only a way of writing: whoever saves the
//! result reads it again and checks its value (`template_edit::edited`).

use std::ops::Range;

use plinth_application::{Change, EditError};
use plinth_domain::LanguageTag;
use saphyr_parser::{Event, Parser, ScalarStyle};
use serde_json::{Map, Value};

use crate::template_change::{at as value_at, left_over, plan, Edit, Seg};

/// The languages a template is shown in: the one of its texts and the one of
/// its keys, as the template takes them for the user.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditLanguages {
    pub texts: Option<LanguageTag>,
    pub keys: Option<LanguageTag>,
}

/// The text of a template that can be edited.
#[derive(Debug, Clone)]
pub struct TemplateText {
    text: String,
    value: Value,
}

impl TemplateText {
    /// Reads `yaml`; one with anchors or aliases is `EditError::Shortcuts`.
    pub fn parse(yaml: &str) -> Result<Self, EditError> {
        let value = crate::strict_yaml::from_str(yaml)?;
        tree(yaml)?;
        Ok(Self {
            text: yaml.to_string(),
            value,
        })
    }

    /// The text with `changes`, done one after another.
    pub fn apply(
        &self,
        changes: &[Change],
        languages: &EditLanguages,
    ) -> Result<String, EditError> {
        self.apply_both(changes, languages).map(|(text, _)| text)
    }

    /// The text with `changes`, and the value it has to have.
    pub(crate) fn apply_both(
        &self,
        changes: &[Change],
        languages: &EditLanguages,
    ) -> Result<(String, Value), EditError> {
        let mut text = self.text.clone();
        let mut value = self.value.clone();
        let mut do_all = |edits: Vec<Edit>, value: &mut Value| {
            for edit in edits {
                text = on_text(&edit, &text, value)?;
                edit.on_value(value).ok_or(EditError::NotWhatWasAsked)?;
            }
            Ok::<(), EditError>(())
        };
        for change in changes {
            do_all(plan(&value, change, languages)?, &mut value)?;
        }
        do_all(left_over(&value, changes), &mut value)?;
        Ok((text, value))
    }
}

/// `text`, which says `value`, with `edits` done one after another, and what it has to say then. One
/// with anchors or aliases is `EditError::Shortcuts`.
pub(crate) fn with_edits(
    text: &str,
    value: &Value,
    edits: &[Edit],
) -> Result<(String, Value), EditError> {
    let (mut text, mut value) = (text.to_string(), value.clone());
    for edit in edits {
        text = on_text(edit, &text, &value)?;
        edit.on_value(&mut value)
            .ok_or(EditError::NotWhatWasAsked)?;
    }
    Ok((text, value))
}

/// What `text` has after the last line of the value at `path`, a map in lines: where a field more of it
/// goes, which is after the comments that are further in than its fields, since they are of the last one; and
/// how far in those it has are. `None` if it is not one in lines, or has none.
pub(crate) fn room_in_lines(text: &str, path: &[Seg]) -> Option<(usize, usize, &'static str)> {
    let root = tree(text).ok()?;
    let map = root.at(path)?;
    let ((first, _), (_, last)) = (map.pairs().first()?, map.pairs().last()?);
    let lines = Lines(text, root.texts());
    let is_in_lines = !map.inline && lines.rest_is_free(last.end);
    if !is_in_lines {
        return None;
    }
    let column = lines.column(first.start);
    let (mut end, mut at) = (lines.end(last.end), lines.next(last.end));
    while at < text.len() {
        let line = &text[at..lines.end(at)];
        let written = line.trim_start();
        if !written.is_empty() {
            if !written.starts_with('#') || line.len() - written.len() <= column {
                break;
            }
            end = lines.end(at);
        }
        at = lines.next(at);
    }
    Some((end, column, lines.ending()))
}

/// Why `text` cannot be changed piece by piece, if so.
pub(crate) fn why_not_by_pieces(text: &str) -> Option<EditError> {
    tree(text).err()
}

/// Whether `text` has any comment, one that fills a line or one beside a value.
pub(crate) fn has_comments(text: &str) -> bool {
    let texts = tree(text).map_or_else(|_| Vec::new(), |root| root.texts());
    text.match_indices('#').any(|(at, _)| {
        let starts = at == 0 || text[..at].ends_with(char::is_whitespace);
        starts && !texts.iter().any(|text| text.contains(&at))
    })
}

/// The comments that fill a line of `text`, in its order.
pub(crate) fn comments_of(text: &str) -> Vec<&str> {
    let texts = tree(text).map_or_else(|_| Vec::new(), |root| root.texts());
    let lines = comment_lines(text, 0, &texts);
    lines.map(|(_, line)| line.trim()).collect()
}

/// The lines of `part`, which starts at `from` of its text, that are a comment,
/// each with where it starts. One inside a value, of `texts`, is not: a text in
/// several lines can have one that starts with `#`.
fn comment_lines<'a, 't>(
    part: &'a str,
    from: usize,
    texts: &'t [Range<usize>],
) -> impl Iterator<Item = (usize, &'a str)> + use<'a, 't> {
    part.split_inclusive('\n')
        .scan(from, |next, line| {
            let at = *next;
            *next += line.len();
            Some((at, line))
        })
        .filter(|(at, line)| {
            let sign = at + line.len() - line.trim_start().len();
            line.trim_start().starts_with('#') && !texts.iter().any(|text| text.contains(&sign))
        })
}

/// A value in the text, by where it starts and ends, in bytes.
#[derive(Debug)]
struct Node {
    start: usize,
    end: usize,
    /// Written between `{}` or `[]`, or a single value.
    inline: bool,
    kind: Kind,
}

#[derive(Debug)]
enum Kind {
    Scalar(String),
    List(Vec<Node>),
    Map(Vec<(Node, Node)>),
}

type Events<'a> = std::vec::IntoIter<(Event<'a>, usize, usize)>;

/// The value at the root of `text`.
fn tree(text: &str) -> Result<Node, EditError> {
    // The parser counts characters.
    let mut bytes: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    bytes.push(text.len());
    let read = events_of(text, &bytes).or_else(|| {
        let (body, bytes) = set_in(text);
        events_of(&body, &bytes).map(|events| {
            let owned = events
                .into_iter()
                .map(|(event, from, to)| (own(event), from, to));
            owned.collect()
        })
    });
    let mut events = read.ok_or(EditError::Unreadable)?.into_iter();
    let first = events.next().ok_or(EditError::Unreadable)?;
    node(first, &mut events, text)
}

/// What the parser finds in `body`, with where each thing starts and ends, in
/// the bytes `bytes` gives to each character; `None` if it does not take it.
fn events_of<'a>(body: &'a str, bytes: &[usize]) -> Option<Vec<(Event<'a>, usize, usize)>> {
    let byte = |index: usize| bytes[index.min(bytes.len() - 1)];
    let mut events = Vec::new();
    for read in Parser::new_from_str(body) {
        let (event, span) = read.ok()?;
        if !matches!(
            event,
            Event::Nothing
                | Event::StreamStart
                | Event::StreamEnd
                | Event::DocumentStart(_)
                | Event::DocumentEnd
        ) {
            events.push((event, byte(span.start.index()), byte(span.end.index())));
        }
    }
    Some(events)
}

fn own(event: Event<'_>) -> Event<'static> {
    match event {
        Event::Scalar(value, style, anchor, _) => {
            Event::Scalar(value.into_owned().into(), style, anchor, None)
        }
        Event::SequenceStart(anchor, _) => Event::SequenceStart(anchor, None),
        Event::MappingStart(anchor, _) => Event::MappingStart(anchor, None),
        Event::SequenceEnd => Event::SequenceEnd,
        Event::MappingEnd => Event::MappingEnd,
        Event::Alias(anchor) => Event::Alias(anchor),
        _ => Event::Nothing,
    }
}

/// How far in a line that goes on is set: more than any template has.
const FAR_IN: usize = 256;

/// `body` with the lines that go on inside brackets or quotes set further in,
/// and the byte of the text each of its characters is of. A bracket that closes under its key is what many people write and
/// what Plinth loads, but this parser wants all of it further in than the key.
///
/// ```yaml
/// keys: [
///   "m"
/// ]
/// ```
fn set_in(body: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(body.len());
    let mut bytes = Vec::with_capacity(body.len());
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    // A text in lines (`|`), by the column of what has it: it is as it is.
    let mut raw: Option<usize> = None;
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let is_raw = raw.is_some_and(|column| line.trim().is_empty() || indent > column);
        if !is_raw {
            if depth > 0 || quote.is_some() {
                out.extend(std::iter::repeat_n(' ', FAR_IN));
                bytes.extend(std::iter::repeat_n(at, FAR_IN));
            }
            raw = scan(line, &mut depth, &mut quote);
        }
        out.push_str(line);
        bytes.extend(line.char_indices().map(|(index, _)| at + index));
        at += line.len();
    }
    bytes.push(at);
    (out, bytes)
}

/// Follows `line` through the brackets it opens and closes, `depth`, and the
/// quotes. Gives the column of what has a text in lines, if one starts here.
fn scan(line: &str, depth: &mut usize, quote: &mut Option<char>) -> Option<usize> {
    let mut chars = line.char_indices().peekable();
    // Whether a value can start here: only then are quotes and brackets signs.
    let mut starts = true;
    let mut last = ' ';
    // Where the field of this line starts, after the dashes of its item.
    let mut column = None;
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map_or(' ', |(_, next)| *next);
        if let Some(open) = *quote {
            if open == '"' && c == '\\' || open == '\'' && c == open && next == open {
                chars.next();
            } else if c == open {
                (*quote, starts) = (None, false);
            }
            last = c;
            continue;
        }
        if c == '#' && last.is_whitespace() {
            return None;
        }
        let is_dash = c == '-' && starts && next.is_whitespace();
        if !c.is_whitespace() && !is_dash {
            column.get_or_insert(at);
        }
        match c {
            _ if c.is_whitespace() || is_dash => {}
            '"' | '\'' if starts => *quote = Some(c),
            '[' | '{' if starts || *depth > 0 => (*depth, starts) = (*depth + 1, true),
            ']' | '}' if *depth > 0 => (*depth, starts) = (*depth - 1, false),
            ',' if *depth > 0 => starts = true,
            ':' if *depth > 0 || next.is_whitespace() => starts = true,
            '|' | '>' if starts && *depth == 0 => return column,
            _ => starts = false,
        }
        last = c;
    }
    None
}

fn node<'a>(
    (event, start, end): (Event<'a>, usize, usize),
    events: &mut Events<'a>,
    text: &str,
) -> Result<Node, EditError> {
    let next = |events: &mut Events<'a>| events.next().ok_or(EditError::Unreadable);
    let inline = matches!(text.as_bytes().get(start), Some(b'{' | b'['));
    // The end the parser gives a list or a map of lines is where the next
    // thing starts: theirs is the one of their last child.
    let (kind, end) = match event {
        Event::Scalar(value, style, 0, _) => {
            return Ok(Node {
                start,
                end: start + scalar_length(&text[start..end], style),
                inline: true,
                kind: Kind::Scalar(value.to_string()),
            });
        }
        Event::SequenceStart(0, _) => {
            let mut items: Vec<Node> = Vec::new();
            let closed = loop {
                match next(events)? {
                    (Event::SequenceEnd, _, end) => break end,
                    item => items.push(node(item, events, text)?),
                }
            };
            let last = items.last().map_or(start, |item| item.end);
            (Kind::List(items), end_of(text, inline, last, closed))
        }
        Event::MappingStart(0, _) => {
            let mut pairs: Vec<(Node, Node)> = Vec::new();
            let closed = loop {
                match next(events)? {
                    (Event::MappingEnd, _, end) => break end,
                    key => {
                        let key = node(key, events, text)?;
                        let mut value = node(next(events)?, events, text)?;
                        if value.start == value.end {
                            // Nothing is written after the colon.
                            let colon = text[key.end..].find(':').unwrap_or(0);
                            value.end = key.end + colon + 1;
                            value.start = value.end;
                        }
                        pairs.push((key, value));
                    }
                }
            };
            let last = pairs.last().map_or(start, |(_, value)| value.end);
            (Kind::Map(pairs), end_of(text, inline, last, closed))
        }
        _ => return Err(EditError::Shortcuts),
    };
    Ok(Node {
        start,
        end,
        inline,
        kind,
    })
}

/// Where a list or a map ends, its last child ending in `last`: with it, or in
/// its bracket, which comes after spaces, a comma and comments. The end the parser
/// gives, `closed`, may be before it, with a comma after its last child, or after a
/// comment that follows it.
fn end_of(text: &str, inline: bool, last: usize, closed: usize) -> usize {
    if !inline {
        return last;
    }
    let mut in_comment = false;
    let from = last + usize::from(text[last..].starts_with(['{', '[']));
    for (at, c) in text[from..].char_indices() {
        match c {
            '\n' => in_comment = false,
            '#' => in_comment = true,
            '}' | ']' if !in_comment => return from + at + 1,
            _ => {}
        }
    }
    closed
}

/// How long a single value is at the start of `text`, which the parser may end
/// after the comment that follows it.
fn scalar_length(text: &str, style: ScalarStyle) -> usize {
    let closed = |quote: char| {
        let mut chars = text.char_indices().skip(1).peekable();
        while let Some((at, c)) = chars.next() {
            let next_is_quote = chars.peek().is_some_and(|(_, next)| *next == '\'');
            if (quote == '"' && c == '\\') || (quote == '\'' && c == '\'' && next_is_quote) {
                chars.next();
            } else if c == quote {
                return at + 1;
            }
        }
        text.trim_end().len()
    };
    match style {
        ScalarStyle::DoubleQuoted if text.starts_with('"') => closed('"'),
        ScalarStyle::SingleQuoted if text.starts_with('\'') => closed('\''),
        ScalarStyle::Plain => {
            let comment = text
                .match_indices('#')
                .find(|(at, _)| *at == 0 || text[..*at].ends_with(char::is_whitespace));
            text[..comment.map_or(text.len(), |(at, _)| at)]
                .trim_end()
                .len()
        }
        _ => text.trim_end().len(),
    }
}

impl Node {
    fn pairs(&self) -> &[(Node, Node)] {
        match &self.kind {
            Kind::Map(pairs) => pairs,
            _ => &[],
        }
    }

    fn items(&self) -> &[Node] {
        match &self.kind {
            Kind::List(items) => items,
            _ => &[],
        }
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        self.pairs()
            .iter()
            .position(|(name, _)| matches!(&name.kind, Kind::Scalar(name) if name == key))
    }

    fn at(&self, path: &[Seg]) -> Option<&Node> {
        path.iter().try_fold(self, |node, seg| match seg {
            Seg::Key(key) => Some(&node.pairs()[node.index_of(key)?].1),
            Seg::Item(index) => node.items().get(*index),
        })
    }

    /// Calls `each` with every single value in it, keys too, as they are written.
    fn each_value(&self, each: &mut impl FnMut(&Node)) {
        match &self.kind {
            Kind::Scalar(_) => each(self),
            Kind::List(items) => items.iter().for_each(|item| item.each_value(each)),
            Kind::Map(pairs) => pairs.iter().for_each(|(key, value)| {
                key.each_value(each);
                value.each_value(each);
            }),
        }
    }

    /// Where each single value in it is.
    fn texts(&self) -> Vec<Range<usize>> {
        let mut all = Vec::new();
        self.each_value(&mut |value| all.push(value.start..value.end));
        all
    }

    /// Whether everything down to `path` is written in lines.
    fn in_lines(&self, path: &[Seg]) -> bool {
        (0..=path.len()).all(|depth| self.at(&path[..depth]).is_some_and(|node| !node.inline))
    }

    /// Where each of its fields or items starts and ends.
    fn spans(&self) -> Vec<(usize, usize)> {
        match &self.kind {
            Kind::Scalar(_) => Vec::new(),
            Kind::List(items) => items.iter().map(|item| (item.start, item.end)).collect(),
            Kind::Map(pairs) => pairs.iter().map(|(key, v)| (key.start, v.end)).collect(),
        }
    }
}

/// Whether the list at `path` has, or can have, each item in lines of its own.
fn takes_lines(root: &Node, path: &[Seg]) -> bool {
    let above = &path[..path.len().saturating_sub(1)];
    root.at(path).is_some_and(|list| !list.inline)
        || (root.at(path).is_some_and(|list| list.items().is_empty()) && root.in_lines(above))
}

/// A piece of the text and what goes in its place.
type Cut = (usize, usize, String);

/// The text while it is edited, and where each single value of it is.
struct Lines<'a>(&'a str, Vec<Range<usize>>);

impl Lines<'_> {
    fn start(&self, at: usize) -> usize {
        self.0[..at].rfind('\n').map_or(0, |line| line + 1)
    }

    /// Where the line of `at` ends, before what ends it.
    fn end(&self, at: usize) -> usize {
        let end = self.0[at..].find('\n').map_or(self.0.len(), |n| at + n);
        match self.0[at..end].ends_with('\r') {
            true => end - 1,
            false => end,
        }
    }

    /// Where the line after the one of `at` starts.
    fn next(&self, at: usize) -> usize {
        self.0[at..].find('\n').map_or(self.0.len(), |n| at + n + 1)
    }

    /// What ends its lines.
    fn ending(&self) -> &'static str {
        match self.0.find('\n') {
            Some(at) if self.0[..at].ends_with('\r') => "\r\n",
            _ => "\n",
        }
    }

    fn column(&self, at: usize) -> usize {
        let line = &self.0[self.start(at)..at];
        line.chars().count()
    }

    /// The dash of the item that starts at `start`.
    fn dash(&self, start: usize) -> Option<usize> {
        let mut from = self.start(start);
        let mut before = &self.0[from..start];
        // It can be alone in a line above.
        while !before.trim_start().starts_with('-') {
            if from == 0 {
                return None;
            }
            let end = from - 1;
            from = self.start(end);
            before = &self.0[from..end];
            let written = before.trim_start();
            if !(written.trim_end().is_empty()
                || written.starts_with('#')
                || written.starts_with('-'))
            {
                return None;
            }
        }
        // `- - x`: the nearest one.
        let line = &self.0[from..start.min(self.end(from))];
        let marks = line.len() - line.trim_start_matches([' ', '-']).len();
        line[..marks].rfind('-').map(|at| from + at)
    }

    /// The comments that fill a line between `from` and `to`.
    fn comments(&self, from: usize, to: usize) -> Vec<&str> {
        self.comment_lines(from, to).map(str::trim).collect()
    }

    /// Writes the comments that fill a line between `from` and `to` after what
    /// takes its place, as far in as it starts.
    fn comments_after(&self, from: usize, to: usize) -> Option<Cut> {
        let line = &self.0[self.start(from)..from];
        let is_first = line.trim_start_matches([' ', '-']).is_empty();
        let spaces = line.len() - line.trim_start_matches(' ').len();
        let indent = " ".repeat(if is_first { self.column(from) } else { spaces });
        let comments: String = self
            .comments(from, to)
            .iter()
            .map(|comment| format!("{}{indent}{comment}", self.ending()))
            .collect();
        (!comments.is_empty()).then(|| (self.end(to), self.end(to), comments))
    }

    /// The comment in the line of a name that ends at `name`, with the spaces before
    /// it, when its value starts at `value`, in a line below.
    fn comment_beside(&self, name: usize, value: usize) -> Option<&str> {
        let end = self.end(name);
        if value <= end {
            return None;
        }
        let colon = name + self.0[name..end].find(':')? + 1;
        let beside = self.0[colon..end].trim_end();
        beside.trim_start().starts_with('#').then_some(beside)
    }

    /// Their lines, whole.
    fn comment_lines(&self, from: usize, to: usize) -> impl Iterator<Item = &str> {
        comment_lines(&self.0[from..to], from, &self.1)
            .filter(move |(at, _)| *at > from)
            .map(|(_, line)| line)
    }

    /// Takes away the lines from `from` to `to`, but not the comments that
    /// fill one.
    fn cut(&self, from: usize, to: usize) -> Cut {
        (from, to, self.comment_lines(from, to).collect())
    }

    /// Every comment of `node` and the one after it, each in a line.
    fn all_comments(&self, node: &Node) -> String {
        let mut ends = vec![node.start];
        node.each_value(&mut |value| ends.extend([value.start, value.end]));
        ends.push(self.end(node.end));
        let indent = " ".repeat(self.column(node.start));
        ends.chunks(2)
            .filter(|gap| gap.len() == 2 && gap[0] < gap[1])
            .flat_map(|gap| self.0[gap[0]..gap[1]].lines())
            .filter_map(|line| Some(line[line.find('#')?..].trim_end()))
            .map(|comment| format!("{indent}{comment}{}", self.ending()))
            .collect()
    }

    /// Whether only spaces and a comment are left in the line from `at`.
    fn rest_is_free(&self, at: usize) -> bool {
        let rest = self.0[at..self.end(at)].trim();
        rest.is_empty() || rest.starts_with('#')
    }

    /// The comma after `at`, with nothing but spaces before it.
    fn comma(&self, at: usize) -> Option<usize> {
        let rest = &self.0[at..];
        let comma = rest.len() - rest.trim_start().len();
        rest[comma..].starts_with(',').then_some(at + comma)
    }

    fn starts_line(&self, at: usize) -> bool {
        self.0[self.start(at)..at].trim().is_empty()
    }
}

/// The text after `edit`, `value` being what the text says before it.
fn on_text(edit: &Edit, text: &str, value: &Value) -> Result<String, EditError> {
    let root = tree(text)?;
    let lines = Lines(text, root.texts());
    let cuts = match edit {
        Edit::Set(path, new) => set(&root, &lines, path, new),
        Edit::Rename(path, key, new) => rename(&root, &lines, path, key, new),
        Edit::Remove(path) => remove(&root, &lines, path),
        Edit::Insert(path, index, new) => {
            let item = Item::Value(new);
            insert(&root, &lines, path, *index, &item)
        }
        Edit::Move(from, to) => {
            let count = root.at(to).map_or(0, |list| list.items().len());
            let item = value_at(value, from).zip(root.at(from));
            item.and_then(|(value, node)| {
                let mut cuts = remove(&root, &lines, from)?;
                // The comments in it go with it, but between brackets there is
                // no room for them: they stay where it was.
                let in_lines = root.at(&from[..from.len() - 1])?;
                cuts[0].2 = match takes_lines(&root, to) || in_lines.inline {
                    true => String::new(),
                    false => lines.all_comments(node),
                };
                let item = Item::Written { node, value };
                cuts.extend(insert(&root, &lines, to, count, &item)?);
                Some(cuts)
            })
        }
    };
    let mut cuts = cuts.ok_or(EditError::NotWhatWasAsked)?;
    // From the end, so that no place moves before its turn.
    cuts.sort_by_key(|(from, to, _)| std::cmp::Reverse((*from, *to)));
    let mut text = text.to_string();
    for (from, to, new) in cuts {
        text.replace_range(from..to, &new);
    }
    Ok(text)
}

fn set(root: &Node, lines: &Lines<'_>, path: &[Seg], new: &Value) -> Option<Vec<Cut>> {
    let (last, parent) = path.split_last()?;
    match (root.at(path), last) {
        (Some(node), Seg::Key(key)) if !node.inline || is_list_of_lines(key, new) => {
            rename(root, lines, path, key, new)
        }
        (Some(node), _) => {
            let text = match node.start == node.end {
                true => format!(" {}", inline(new)),
                false => inline(new),
            };
            let mut cuts = vec![(node.start, node.end, text)];
            cuts.extend(lines.comments_after(node.start, node.end));
            Some(cuts)
        }
        (None, Seg::Key(key)) => add_field(root, lines, parent, key, new),
        (None, Seg::Item(_)) => None,
    }
}

/// Writes the field at `path` again, as `key`: the comment beside its name stays
/// in its line, and those that fill a line in it go after it.
fn rename(
    root: &Node,
    lines: &Lines<'_>,
    path: &[Seg],
    key: &str,
    new: &Value,
) -> Option<Vec<Cut>> {
    let (Seg::Key(old), parent) = path.split_last()? else {
        return None;
    };
    let map = root.at(parent)?;
    let (name, value) = &map.pairs()[map.index_of(old)?];
    let indent = (!map.inline).then(|| lines.column(name.start));
    let mut text = field(key, new, indent, lines.ending());
    let mut end_of_it = value.end;
    if let Some(beside) = lines.comment_beside(name.end, value.start) {
        let end = text.find(lines.ending()).unwrap_or(text.len());
        text.insert_str(end, beside);
        // There is room for one: that of its last line is of what goes.
        if lines.rest_is_free(value.end) {
            end_of_it = lines.end(value.end);
        }
    }
    let mut cuts = vec![(name.start, end_of_it, text)];
    cuts.extend(lines.comments_after(name.start, value.end));
    Some(cuts)
}

fn add_field(
    root: &Node,
    lines: &Lines<'_>,
    parent: &[Seg],
    key: &str,
    new: &Value,
) -> Option<Vec<Cut>> {
    let map = root.at(parent)?;
    let Some((_, last)) = map.pairs().last() else {
        let empty = matches!(map.kind, Kind::Map(_));
        let text = format!("{{ {} }}", field(key, new, None, ""));
        return empty.then(|| vec![(map.start, map.end, text)]);
    };
    if map.inline {
        let text = format!(", {}", field(key, new, None, ""));
        return Some(vec![(last.end, last.end, text)]);
    }
    let indent = lines.column(map.pairs()[0].0.start);
    let (ending, end) = (lines.ending(), lines.end(last.end));
    let text = field(key, new, Some(indent), ending);
    let text = format!("{ending}{}{text}", " ".repeat(indent));
    Some(vec![(end, end, text)])
}

fn remove(root: &Node, lines: &Lines<'_>, path: &[Seg]) -> Option<Vec<Cut>> {
    let (last, parent) = path.split_last()?;
    let holder = root.at(parent)?;
    let index = match last {
        Seg::Key(key) => holder.index_of(key)?,
        Seg::Item(index) => *index,
    };
    let spans = holder.spans();
    let &(start, end) = spans.get(index)?;
    if holder.inline {
        return Some(remove_inline(lines, &spans, index));
    }
    if matches!(last, Seg::Item(_)) {
        let whole = (lines.start(lines.dash(start)?), lines.next(end));
        let mut cuts = vec![lines.cut(whole.0, whole.1)];
        if spans.len() == 1 {
            // A list with nothing in it has to say that it is one.
            let (Seg::Key(key), above) = parent.split_last()? else {
                return None;
            };
            let map = root.at(above)?;
            let (name, _) = &map.pairs()[map.index_of(key)?];
            let colon = name.end + lines.0[name.end..].find(':')? + 1;
            cuts.push((colon, colon, " []".to_string()));
        }
        return Some(cuts);
    }
    // The first field of an item shares its line with the dash.
    if let Some(&(next, _)) = spans.get(index + 1).filter(|_| !lines.starts_line(start)) {
        if lines.comments(start, next).is_empty() {
            return Some(vec![(start, next, String::new())]);
        }
        let kept: String = lines
            .comment_lines(start, end)
            .map(|line| format!("{}{}", lines.ending(), line.trim_end()))
            .collect();
        return Some(vec![(start, lines.end(end), kept)]);
    }
    if !lines.starts_line(start) {
        return None;
    }
    Some(vec![lines.cut(lines.start(start), lines.next(end))])
}

fn remove_inline(lines: &Lines<'_>, spans: &[(usize, usize)], index: usize) -> Vec<Cut> {
    let (start, end) = spans[index];
    // Its comments stay in lines of their own.
    let cut = |from: usize, to: usize| {
        let mut kept: String = lines
            .comment_lines(from, to)
            .map(|line| format!("{}{}", lines.ending(), line.trim_end()))
            .collect();
        if !kept.is_empty() {
            kept += lines.ending();
            kept += &" ".repeat(lines.column(start));
        }
        (from, to, kept)
    };
    let before = index.checked_sub(1).and_then(|i| lines.comma(spans[i].1));
    if let Some(comma) = lines.comma(end) {
        let after = comma + 1;
        // Alone in its lines, they go whole.
        if lines.starts_line(start) && lines.rest_is_free(after) {
            return vec![lines.cut(lines.start(start), lines.next(after))];
        }
        // The last of its line leaves the comma of the one before at the end of it, and no space.
        if let Some(before) = before.filter(|_| lines.rest_is_free(after)) {
            return vec![cut(before, end)];
        }
        let spaces = lines.0[after..].len() - lines.0[after..].trim_start_matches(' ').len();
        return vec![cut(start, after + spaces)];
    }
    let mut cuts = Vec::new();
    if lines.starts_line(start) && lines.rest_is_free(end) {
        cuts.push(lines.cut(lines.start(start), lines.next(end)));
        cuts.extend(before.map(|comma| cut(comma, comma + 1)));
    } else {
        match before {
            Some(comma) if lines.0[comma + 1..start].trim().is_empty() => {
                cuts.push(cut(comma, end));
            }
            _ => cuts.push(cut(start, end)),
        }
    }
    cuts
}

/// What goes in a list: a new value, or one that is written somewhere else.
enum Item<'a> {
    Value(&'a Value),
    Written { node: &'a Node, value: &'a Value },
}

impl Item<'_> {
    fn inline(&self, lines: &Lines<'_>) -> String {
        match self {
            Self::Written { node, .. } if node.inline => lines.0[node.start..node.end].to_string(),
            Self::Written { value, .. } | Self::Value(value) => inline(value),
        }
    }

    /// It in lines of its own, starting in `column`, with the comment at its end.
    fn in_lines(&self, lines: &Lines<'_>, column: usize) -> String {
        let node = match self {
            Self::Written { node, .. } => node,
            Self::Value(value) => return item_in_lines(value, column, lines.ending()),
        };
        let was = lines.column(node.start);
        // What follows it in its line is a comment, or it is in a list
        // between brackets.
        let end = match lines.rest_is_free(node.end) {
            true => lines.end(node.end),
            false => node.end,
        };
        let mut written = lines.0[node.start..end].split('\n');
        let mut text = written.next().unwrap_or_default().to_string();
        for line in written {
            let spaces = line.len() - line.trim_start_matches(' ').len();
            let indent = match line.trim().is_empty() {
                true => 0,
                false => (spaces + column).saturating_sub(was),
            };
            text += &format!("\n{}{}", " ".repeat(indent), &line[spaces..]);
        }
        text
    }
}

fn insert(
    root: &Node,
    lines: &Lines<'_>,
    path: &[Seg],
    index: usize,
    item: &Item<'_>,
) -> Option<Vec<Cut>> {
    let list = root.at(path)?;
    let items = list.items();
    let ending = lines.ending();
    let put = |at: usize, text: String| Some(vec![(at, at, text)]);
    if items.is_empty() {
        let (key, above) = path.split_last()?;
        if root.in_lines(above) && matches!(key, Seg::Key(_)) {
            // `[]` gives its place to a list in lines.
            let map = root.at(above)?;
            let column = lines.column(map.pairs().first()?.0.start) + 2;
            let end = lines.end(list.end);
            let text = item.in_lines(lines, column + 2);
            let text = format!("{ending}{}- {text}", " ".repeat(column));
            let from = lines.0[..list.start].trim_end_matches(' ').len();
            return Some(vec![(from, list.end, String::new()), (end, end, text)]);
        }
        let text = format!("[{}]", item.inline(lines));
        return Some(vec![(list.start, list.end, text)]);
    }
    if list.inline {
        let text = item.inline(lines);
        let Some(before) = index.checked_sub(1) else {
            return put(items[0].start, format!("{text}, "));
        };
        let last = items.get(before)?;
        let gap = match before > 0 && lines.starts_line(last.start) {
            true => format!("{ending}{}", " ".repeat(lines.column(last.start))),
            false => " ".to_string(),
        };
        return put(last.end, format!(",{gap}{text}"));
    }
    let dash = lines.dash(items[0].start)?;
    let column = lines.column(dash);
    let text = format!(
        "{}- {}",
        " ".repeat(column),
        item.in_lines(lines, column + 2)
    );
    match index.checked_sub(1) {
        None => put(lines.start(dash), format!("{text}{ending}")),
        Some(before) => put(lines.end(items.get(before)?.end), format!("{ending}{text}")),
    }
}

/// Whether `key` goes in lines of its own where it can: a list of steps, of
/// buttons, of pages or of folders.
fn is_list_of_lines(key: &str, value: &Value) -> bool {
    matches!(key, "steps" | "components" | "pages" | "folders")
        && value.as_array().is_some_and(|items| !items.is_empty())
}

/// A new item of a list in lines, which starts in `column`: a page or a folder
/// with each field in its line, and anything else in one.
fn item_in_lines(value: &Value, column: usize, ending: &str) -> String {
    let parts = value
        .as_object()
        .filter(|map| map.contains_key("components") || map.contains_key("pages"));
    let Some(map) = parts else {
        return inline(value);
    };
    let fields: Vec<String> = in_order(map)
        .into_iter()
        .map(|(key, value)| field(key, value, Some(column), ending))
        .collect();
    fields.join(&format!("{ending}{}", " ".repeat(column)))
}

/// A field, in lines from the column `indent` or all in one.
fn field(key: &str, value: &Value, indent: Option<usize>, ending: &str) -> String {
    let items = value.as_array().filter(|_| is_list_of_lines(key, value));
    match (items, indent) {
        (Some(items), Some(indent)) => {
            let dash = format!("{ending}{}- ", " ".repeat(indent + 2));
            let items: String = items
                .iter()
                .map(|item| format!("{dash}{}", item_in_lines(item, indent + 4, ending)))
                .collect();
            format!("{key}:{items}")
        }
        _ => format!("{key}: {}", inline(value)),
    }
}

/// The order the fields Plinth writes go in.
const ORDER: [&str; 25] = [
    "id",
    "name",
    "grid",
    "position",
    "row",
    "col",
    "row_span",
    "col_span",
    "rows",
    "cols",
    "keys",
    "hold_ms",
    "wait_ms",
    "action",
    "steps",
    "hold",
    "loop",
    "repeat",
    "every_ms",
    "long_press",
    "double_tap",
    "label",
    "languages",
    "after_press",
    "pages",
];

/// The fields of `map` in that order.
fn in_order(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut fields: Vec<_> = map.iter().collect();
    fields.sort_by_key(|(key, _)| {
        let place = ORDER.iter().position(|known| known == key);
        place.unwrap_or(ORDER.len())
    });
    fields
}

/// `value` in one line. A text goes between double quotes, as JSON writes it,
/// which YAML reads the same.
fn inline(value: &Value) -> String {
    match value {
        Value::Object(map) if map.is_empty() => "{}".to_string(),
        Value::Object(map) => {
            let fields: Vec<String> = in_order(map)
                .into_iter()
                .map(|(key, value)| format!("{key}: {}", inline(value)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every template of the repository, as the parser takes it and with its
    /// lines set further in: each thing is in the same place.
    #[test]
    fn setting_the_lines_in_moves_nothing() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../plinth-tauri");
        let mut folders = vec![std::path::PathBuf::from(root)];
        let mut compared = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().map(Result::unwrap) {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "yaml") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let mut bytes: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
                    bytes.push(text.len());
                    let Some(direct) = events_of(&text, &bytes) else {
                        continue;
                    };
                    let (moved, bytes) = set_in(&text);
                    let moved = events_of(&moved, &bytes).expect("it is taken too");
                    let bare = |events: Vec<(Event<'_>, usize, usize)>| -> Vec<_> {
                        let each = events.into_iter();
                        each.map(|(event, from, to)| (own(event), from, to))
                            .collect()
                    };
                    assert_eq!(bare(direct), bare(moved), "{}", path.display());
                    compared += 1;
                }
            }
        }
        assert!(compared > 50, "{compared}");
    }
}
