//! The state of a crate that several cores would share: `static mut`, and a `static` with a lock. Also how
//! many times its code says `unsafe`.

/// The types whose value in a `static` makes a core wait for another one.
const LOCKS: [&str; 3] = ["Mutex", "RwLock", "Condvar"];

/// Something shared, with the line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    /// The name of the `static`.
    pub name: String,
    /// The line, from 1.
    pub line: usize,
    /// `static mut`, or the lock.
    pub what: &'static str,
}

/// A word or a sign of a file of Rust, with its line.
fn tokens(source: &str) -> Vec<(&str, usize)> {
    let (mut out, mut at, mut line) = (Vec::new(), 0, 1);
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let length = skipped(rest).unwrap_or_else(|| {
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            let word = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            let length = if word == 0 { c.len_utf8() } else { word };
            if !c.is_whitespace() {
                out.push((&rest[..length], line));
            }
            length
        });
        line += rest[..length].matches('\n').count();
        at += length;
    }
    out
}

/// How long the comment, the string or the character that starts here is.
fn skipped(rest: &str) -> Option<usize> {
    if rest.starts_with("//") {
        return Some(rest.find('\n').unwrap_or(rest.len()));
    }
    if rest.starts_with("/*") {
        return Some(block(rest));
    }
    let raw = rest.strip_prefix("br").or_else(|| rest.strip_prefix('r'));
    if let Some(raw) = raw {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        if raw[hashes..].starts_with('"') {
            let end = format!("\"{}", "#".repeat(hashes));
            let start = rest.len() - raw.len() + hashes + 1;
            return Some(rest[start..].find(&end).map_or(rest.len(), |at| start + at + end.len()));
        }
    }
    if rest.starts_with('"') {
        return Some(quoted(rest, '"'));
    }
    // A lifetime has no quote after its name.
    let mut chars = rest.strip_prefix('\'')?.chars();
    let is_character = chars.next()? == '\\' || chars.next() == Some('\'');
    is_character.then(|| quoted(rest, '\''))
}

fn quoted(rest: &str, quote: char) -> usize {
    let mut is_escaped = false;
    for (at, c) in rest.char_indices().skip(1) {
        match c {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            c if c == quote => return at + 1,
            _ => {}
        }
    }
    rest.len()
}

/// The length of a comment that may have others inside.
fn block(rest: &str) -> usize {
    let (mut depth, mut at) = (0_usize, 0);
    while at < rest.len() {
        let here = &rest.as_bytes()[at..];
        match here {
            [b'/', b'*', ..] => (depth, at) = (depth + 1, at + 2),
            [b'*', b'/', ..] => (depth, at) = (depth - 1, at + 2),
            _ => at += 1,
        }
        if depth == 0 {
            break;
        }
    }
    at
}

/// How many times the code of a file of Rust says `unsafe`.
#[must_use]
pub fn unsafes(source: &str) -> usize {
    tokens(source).iter().filter(|(word, _)| *word == "unsafe").count()
}

/// What the cores would share of a file of Rust.
#[must_use]
pub fn shared(source: &str) -> Vec<Shared> {
    let tokens = tokens(source);
    let mut out = Vec::new();
    for (at, (word, line)) in tokens.iter().enumerate() {
        // `'static` is a lifetime: a quote comes before it.
        if *word != "static" || at.checked_sub(1).is_some_and(|before| tokens[before].0 == "'") {
            continue;
        }
        let rest = &tokens[at + 1..];
        // `static ref` is of the macro `lazy_static!`.
        let rest = rest.strip_prefix(&[("ref", *line)]).unwrap_or(rest);
        let words = |rest: &[(&str, usize)]| rest.first().map_or("", |(word, _)| *word).to_owned();
        if words(rest) == "mut" {
            out.push(Shared { name: words(&rest[1..]), line: *line, what: "static mut" });
            continue;
        }
        let mut ty = rest.iter().skip(1).take_while(|(word, _)| !matches!(*word, "=" | ";" | "{"));
        let lock = ty.find_map(|(word, _)| LOCKS.into_iter().find(|lock| lock == word));
        out.extend(lock.map(|what| Shared { name: words(rest), line: *line, what }));
    }
    out
}
