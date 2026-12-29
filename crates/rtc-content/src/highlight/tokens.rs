//! The reader of the texts with a `TextMate` grammar, line by line as `vscode-textmate` does.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use super::pattern::{Found, Pattern, Place};
use super::rules::{Captures, Name, RuleId, Rules};

/// The scopes of a place, each one inside the one before.
#[derive(Debug)]
pub(super) struct Scopes {
    pub name: Rc<str>,
    pub outer: Option<Rc<Self>>,
}

type Path = Option<Rc<Scopes>>;

/// `path` with the scopes of a name, which may have several with a space between two.
fn push(path: &Path, name: Option<&str>) -> Path {
    let names = name.into_iter().flat_map(str::split_whitespace);
    names.fold(path.clone(), |outer, name| Some(Rc::new(Scopes { name: Rc::from(name), outer })))
}

/// A rule that is open.
#[derive(Clone, Debug)]
struct Open {
    rule: RuleId,
    /// Where it started in this line.
    entered: Option<usize>,
    /// Where the match before it ended in this line.
    anchor: Option<usize>,
    /// The expression of its end, with the text of the groups that it says.
    end: Rc<str>,
    /// The scopes of its start and its end, and those of what it has inside.
    names: Path,
    content: Path,
}

/// A part of a line with its scopes.
#[derive(Clone, Debug)]
pub(super) struct Token {
    pub range: Range<usize>,
    pub scopes: Path,
}

/// What an expression found the last time in the line.
struct Last {
    from: usize,
    found: Option<Found>,
}

type Key = (Rc<str>, Place);

/// The reader of a text.
pub(super) struct Reader<'g> {
    rules: Rules<'g>,
    patterns: HashMap<Key, Rc<Result<Pattern, String>>>,
    starts: HashMap<RuleId, Rc<[RuleId]>>,
    stack: Vec<Open>,
    is_first: bool,
}

/// The line that is read.
struct Line<'t> {
    text: &'t str,
    is_ascii: bool,
    is_first: bool,
    tokens: Vec<Token>,
    /// Where the last token ends.
    end: usize,
    found: HashMap<Key, Last>,
}

impl Line<'_> {
    fn add(&mut self, scopes: &Path, end: usize) {
        if end > self.end {
            self.tokens.push(Token { range: self.end..end, scopes: scopes.clone() });
            self.end = end;
        }
    }
}

/// What matches first in a place.
struct Next {
    /// The rule that starts, or nothing when the open one ends.
    rule: Option<RuleId>,
    found: Found,
}

fn whole(found: &Found) -> Range<usize> {
    found.first().cloned().flatten().unwrap_or(0..0)
}

impl<'g> Reader<'g> {
    /// The reader of a text whose grammar has the scope `scope`.
    pub fn new(rules: Rules<'g>, scope: &str) -> Self {
        let names = push(&None, Some(scope));
        let root = Open { rule: 0, entered: None, anchor: None, end: Rc::default(), content: names.clone(), names };
        Self { rules, patterns: HashMap::new(), starts: HashMap::new(), stack: vec![root], is_first: true }
    }

    /// Goes back to the start, for another text.
    pub fn restart(&mut self) {
        self.stack.drain(1..);
        self.is_first = true;
    }

    /// The tokens of the next line, which has its end.
    pub fn line(&mut self, text: &str) -> Vec<Token> {
        for open in &mut self.stack {
            (open.entered, open.anchor) = (None, None);
        }
        let is_ascii = text.is_ascii();
        let (is_first, found) = (std::mem::take(&mut self.is_first), HashMap::new());
        let mut line = Line { text, is_ascii, is_first, tokens: Vec::new(), end: 0, found };
        let (at, anchor) = self.check_lines(&mut line);
        self.read(&mut line, at, anchor, 1);
        line.tokens
    }

    /// Closes the rules that this line does not go on with; where the rest of the line starts, and the anchor.
    fn check_lines(&mut self, line: &mut Line<'_>) -> (usize, Option<usize>) {
        let (mut at, mut anchor) = (0, None);
        for depth in 1..self.stack.len() {
            let open = self.stack[depth].clone();
            let last = self.rules.get(open.rule).and_then(|rule| rule.last.clone());
            let Some(last) = last.filter(|last| last.is_while) else { continue };
            let Some(found) = self.find(line, &open.end, at, anchor == Some(at)) else {
                self.stack.truncate(depth);
                break;
            };
            line.add(&open.content, whole(&found).start);
            self.capture(line, &open.content, &last.captures, &found);
            line.add(&open.content, whole(&found).end);
            anchor = Some(whole(&found).end);
            at = whole(&found).end;
        }
        (at, anchor)
    }

    /// The first match of an expression from a place; one that is wrong finds nothing.
    fn find(&mut self, line: &mut Line<'_>, source: &Rc<str>, from: usize, is_anchor: bool) -> Option<Found> {
        // The start of the text is that of its first line, until something matches.
        let is_first = line.is_first && from == 0;
        let place = Place { is_ascii: line.is_ascii, is_first, is_anchor: false };
        let key = (source.clone(), place);
        let known = line.found.get(&key);
        let is_known = known.is_some_and(|last| {
            last.from <= from && last.found.as_ref().is_none_or(|found| whole(found).start >= from)
        });
        let pattern = self.pattern(&key);
        let Ok(ready) = &*pattern else { return None };
        if is_anchor && ready.has_anchor {
            let key = (source.clone(), Place { is_anchor: true, ..place });
            let here = self.pattern(&key).as_ref().as_ref().ok().and_then(|pattern| pattern.find(line.text, from));
            // The anchor is in no other place, so what matches after this one is without it.
            let next = line.text[from..].chars().next().map(|c| from + c.len_utf8());
            let here = here.filter(|found| whole(found).start == from);
            return here.or_else(|| ready.find(line.text, next?));
        }
        if is_known {
            return line.found.get(&key)?.found.clone();
        }
        let found = ready.find(line.text, from);
        line.found.insert(key, Last { from, found: found.clone() });
        found
    }

    fn pattern(&mut self, key: &Key) -> Rc<Result<Pattern, String>> {
        if let Some(pattern) = self.patterns.get(key) {
            return pattern.clone();
        }
        let pattern = Rc::new(Pattern::new(&key.0, key.1));
        self.patterns.insert(key.clone(), pattern.clone());
        pattern
    }

    /// The first thing that matches from a place inside the last open rule.
    fn next(&mut self, line: &mut Line<'_>, at: usize, anchor: Option<usize>) -> Option<Next> {
        let open = self.stack.last()?.clone();
        let last = self.rules.get(open.rule)?.last.clone().filter(|last| !last.is_while);
        let rules = &self.rules;
        let starts = self.starts.entry(open.rule).or_insert_with(|| rules.starts(open.rule).into()).clone();
        let is_anchor = anchor == Some(at);
        let is_late = last.as_ref().is_some_and(|last| last.is_late);
        let end = last.map(|_| (None, open.end.clone()));
        let (first, after) = if is_late { (None, end) } else { (end, None) };
        let mut best: Option<Next> = None;
        let sources: Vec<(Option<RuleId>, Rc<str>)> =
            starts.iter().filter_map(|id| Some((Some(*id), self.rules.get(*id)?.source.clone()?))).collect();
        for (rule, source) in first.into_iter().chain(sources).chain(after) {
            let Some(found) = self.find(line, &source, at, is_anchor) else { continue };
            let start = whole(&found).start;
            if best.as_ref().is_none_or(|best| start < whole(&best.found).start) {
                best = Some(Next { rule, found });
            }
            if start == at {
                break;
            }
        }
        best
    }

    /// Reads a line from a place, without closing the rules before the one numbered `floor`.
    fn read(&mut self, line: &mut Line<'_>, start: usize, start_anchor: Option<usize>, floor: usize) {
        let (mut at, mut anchor) = (start, start_anchor);
        while at <= line.text.len()
            && let Some(next) = self.next(line, at, anchor)
        {
            let place = whole(&next.found);
            let goes_on = match next.rule {
                None => self.close(line, &next.found, at, &mut anchor, floor),
                Some(rule) => self.start(line, rule, &next.found, at, &mut anchor, floor),
            };
            if !goes_on {
                break;
            }
            if place.end > at {
                at = place.end;
                line.is_first = false;
            }
        }
        if let Some(open) = self.stack.last() {
            line.add(&open.content.clone(), line.text.len());
        }
    }

    /// Ends the last open rule; whether the line goes on.
    fn close(
        &mut self,
        line: &mut Line<'_>,
        found: &Found,
        at: usize,
        anchor: &mut Option<usize>,
        floor: usize,
    ) -> bool {
        let Some(open) = self.stack.last().cloned() else { return false };
        let place = whole(found);
        line.add(&open.content, place.start);
        if let Some(captures) = self.rules.get(open.rule).and_then(|rule| Some(rule.last.as_ref()?.captures.clone())) {
            self.capture(line, &open.names, &captures, found);
        }
        line.add(&open.names, place.end);
        *anchor = open.anchor;
        // A rule that starts and ends in the same place with nothing would do it for ever.
        if place.end == at && open.entered == Some(at) {
            return false;
        }
        if self.stack.len() > floor {
            self.stack.pop();
        }
        true
    }

    /// Starts a rule, or reads one that only matches; whether the line goes on.
    fn start(
        &mut self,
        line: &mut Line<'_>,
        id: RuleId,
        found: &Found,
        at: usize,
        anchor: &mut Option<usize>,
        floor: usize,
    ) -> bool {
        let (Some(open), Some(rule)) = (self.stack.last().cloned(), self.rules.get(id).cloned()) else { return false };
        let place = whole(found);
        line.add(&open.content, place.start);
        let names = push(&open.content, named(&rule.name, line.text, found).as_deref());
        self.capture(line, &names, &rule.captures, found);
        line.add(&names, place.end);
        let is_empty = place.end == at;
        let Some(last) = rule.last else {
            if is_empty && self.stack.len() > floor {
                self.stack.pop();
            }
            return !is_empty;
        };
        if is_empty && open.rule == id && open.entered == Some(at) {
            return false;
        }
        let content = push(&names, named(&rule.content, line.text, found).as_deref());
        let end = with_groups(&last.source, line.text, found);
        self.stack.push(Open { rule: id, entered: Some(at), anchor: *anchor, end, names, content });
        *anchor = Some(place.end);
        true
    }

    /// Adds the tokens of the groups of a match.
    fn capture(&mut self, line: &mut Line<'_>, scopes: &Path, captures: &Captures, found: &Found) {
        let end = whole(found).end;
        let mut open: Vec<(Path, usize)> = Vec::new();
        for (capture, place) in captures.iter().zip(found) {
            let (Some(capture), Some(place)) = (capture, place) else { continue };
            if place.is_empty() {
                continue;
            }
            // One that a lookahead matched after the end.
            if place.start > end {
                break;
            }
            while let Some((path, end)) = open.pop_if(|(_, end)| *end <= place.start) {
                line.add(&path, end);
            }
            let around = open.last().map_or(scopes, |(path, _)| path).clone();
            line.add(&around, place.start);
            let path = push(
                if capture.rule.is_some() { scopes } else { &around },
                named(&capture.name, line.text, found).as_deref(),
            );
            match capture.rule {
                Some(rule) => self.read_group(line, rule, place, path),
                None if capture.name.is_some() => open.push((path, place.end)),
                None => {}
            }
        }
        while let Some((path, end)) = open.pop() {
            line.add(&path, end);
        }
    }

    /// Reads the text of a group with the rules of its own.
    fn read_group(&mut self, line: &mut Line<'_>, rule: RuleId, place: &Range<usize>, names: Path) {
        let mut inside = Line {
            text: &line.text[..place.end],
            is_ascii: line.is_ascii,
            is_first: line.is_first && place.start == 0,
            tokens: std::mem::take(&mut line.tokens),
            end: line.end,
            found: HashMap::new(),
        };
        let depth = self.stack.len();
        let content = push(&names, self.rules.get(rule).and_then(|rule| rule.content.as_deref()));
        let entered = Some(place.start);
        self.stack.push(Open { rule, entered, anchor: None, end: Rc::from("(?!)"), names, content });
        self.read(&mut inside, place.start, None, depth + 1);
        self.stack.truncate(depth);
        (line.tokens, line.end) = (inside.tokens, inside.end);
    }
}

/// The text of a group.
fn group<'t>(text: &'t str, found: &Found, number: usize) -> &'t str {
    found.get(number).cloned().flatten().map_or("", |place| &text[place])
}

/// A scope with the groups that it says: `$1`, or `${1:/downcase}`.
fn named(name: &Name, text: &str, found: &Found) -> Option<Rc<str>> {
    let name = name.as_ref()?;
    let Some((start, mut rest)) = name.split_once('$') else { return Some(name.clone()) };
    let mut out = start.to_owned();
    loop {
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let (number, change, length) = match rest.strip_prefix('{').and_then(|inside| inside.split_once('}')) {
            Some((inside, _)) => {
                let (number, change) = inside.split_once(":/").unwrap_or((inside, ""));
                (number, change, inside.len() + 2)
            }
            None => (&rest[..digits(rest)], "", digits(rest)),
        };
        if let Ok(number) = number.parse() {
            // A dot at the start of the text would end the scope.
            let said = group(text, found, number).trim_start_matches('.');
            match change {
                "downcase" => out.push_str(&said.to_lowercase()),
                "upcase" => out.push_str(&said.to_uppercase()),
                _ => out.push_str(said),
            }
        } else {
            out.push('$');
            out.push_str(&rest[..length]);
        }
        let Some((before, next)) = rest[length..].split_once('$') else {
            out.push_str(&rest[length..]);
            return Some(out.into());
        };
        out.push_str(before);
        rest = next;
    }
}

/// The expression of an end with the text of the groups of its start in place of `\1`.
fn with_groups(source: &Rc<str>, text: &str, found: &Found) -> Rc<str> {
    let mut out = String::new();
    let mut has_groups = false;
    let mut rest = &**source;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if let Ok(number) = after[..digits].parse() {
            has_groups = true;
            for c in group(text, found, number).chars() {
                if c.is_ascii_punctuation() || c == ' ' {
                    out.push('\\');
                }
                out.push(c);
            }
            rest = &after[digits..];
        } else {
            let escaped = after.chars().next().map_or(0, char::len_utf8);
            out.push_str(&rest[at..=at + escaped]);
            rest = &after[escaped..];
        }
    }
    if !has_groups {
        return source.clone();
    }
    out.push_str(rest);
    out.into()
}
