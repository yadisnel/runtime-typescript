//! What a client gets of a body that the server has stored: all of it, a part, or nothing because it has it
//! already (RFC 9110, sections 13 and 14).

use crate::date;

const OK: u16 = 200;
const PARTIAL_CONTENT: u16 = 206;
const NOT_MODIFIED: u16 = 304;
const PRECONDITION_FAILED: u16 = 412;
const RANGE_NOT_SATISFIABLE: u16 = 416;
const UNIT: &str = "bytes";

/// A body that is stored.
#[derive(Clone, Copy, Debug)]
pub struct Stored<'a> {
    /// Its bytes.
    pub length: u64,
    /// Its `ETag`, with its quotes, and with `W/` when other bytes may have the same.
    pub tag: &'a str,
    /// When it changed, in seconds from 1970.
    pub modified: Option<i64>,
}

/// What a client gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// Every byte.
    Whole,
    /// So many bytes from the first.
    Part(u64, u64),
    /// Nothing: it has the same.
    Same,
    /// Nothing: it asked for a body that is no longer this one.
    Changed,
    /// Nothing: the body does not have the bytes that it asked for.
    Outside,
}

impl Selection {
    /// The status of the answer.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::Whole => OK,
            Self::Part(..) => PARTIAL_CONTENT,
            Self::Same => NOT_MODIFIED,
            Self::Changed => PRECONDITION_FAILED,
            Self::Outside => RANGE_NOT_SATISFIABLE,
        }
    }

    /// The value of `Content-Range`, of a body with `length` bytes.
    #[must_use]
    pub fn content_range(self, length: u64) -> Option<String> {
        match self {
            Self::Part(first, count) => Some(format!("{UNIT} {first}-{}/{length}", first + count - 1)),
            Self::Outside => Some(format!("{UNIT} */{length}")),
            _ => None,
        }
    }
}

/// What a request with `method` and `headers` gets of `stored`, at the time `now`. The conditions go in the order of RFC
/// 9110, section 13.2.2.
#[must_use]
pub fn selection(method: &str, headers: &[(String, String)], stored: Stored<'_>, now: i64) -> Selection {
    let reads = matches!(method, "GET" | "HEAD");
    let date = |name| one(headers, name).and_then(|text| date::read(text, now)).zip(stored.modified);
    if has(headers, "if-match") {
        if !tags(headers, "if-match").any(|tag| tag == "*" || is_same(tag, stored.tag)) {
            return Selection::Changed;
        }
    } else if date("if-unmodified-since").is_some_and(|(limit, modified)| modified > limit) {
        return Selection::Changed;
    }
    if has(headers, "if-none-match") {
        if tags(headers, "if-none-match").any(|tag| tag == "*" || opaque(tag) == opaque(stored.tag)) {
            return if reads { Selection::Same } else { Selection::Changed };
        }
    } else if reads && date("if-modified-since").is_some_and(|(limit, modified)| modified <= limit) {
        return Selection::Same;
    }
    if method != "GET" || has(headers, "if-range") && !is_current(headers, stored, now) {
        return Selection::Whole;
    }
    one(headers, "range").map_or(Selection::Whole, |range| part(range, stored.length))
}

/// Whether the client has a part of these same bytes, by its `If-Range`.
fn is_current(headers: &[(String, String)], stored: Stored<'_>, now: i64) -> bool {
    one(headers, "if-range").is_some_and(|known| {
        // A body may change twice in a second, so the date of the last one says nothing.
        let is_date = date::read(known, now).is_some_and(|time| Some(time) == stored.modified && time < now);
        is_same(known, stored.tag) || is_date
    })
}

/// The part that `range` asks for. A server may give the whole body for what it does not read, and here it does so for
/// several parts at once.
fn part(range: &str, length: u64) -> Selection {
    let asked = range.split_once('=').filter(|(unit, _)| unit.trim().eq_ignore_ascii_case(UNIT));
    let Some((first, last)) = asked.and_then(|(_, asked)| asked.trim().split_once('-')) else {
        return Selection::Whole;
    };
    match (number(first), number(last)) {
        (Some(first), Some(last)) if first <= last => between(first, last, length),
        (Some(first), None) if last.is_empty() => between(first, u64::MAX, length),
        (None, Some(0)) if first.is_empty() => Selection::Outside,
        (None, Some(count)) if first.is_empty() && length > 0 => {
            let count = count.min(length);
            Selection::Part(length - count, count)
        }
        _ => Selection::Whole,
    }
}

/// The bytes from `first` to `last`, or to the end of the body.
fn between(first: u64, last: u64, length: u64) -> Selection {
    if first >= length {
        return Selection::Outside;
    }
    Selection::Part(first, last.min(length - 1) - first + 1)
}

/// A number of a range. One that does not fit is more than any length.
fn number(text: &str) -> Option<u64> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().unwrap_or(u64::MAX))
}

/// Whether two tags are of the same bytes, which a weak one does not say.
fn is_same(one: &str, other: &str) -> bool {
    one == other && one.starts_with('"')
}

fn opaque(tag: &str) -> &str {
    tag.strip_prefix("W/").unwrap_or(tag)
}

fn fields<'h>(headers: &'h [(String, String)], name: &'h str) -> impl Iterator<Item = &'h str> {
    headers.iter().filter(move |(field, _)| field.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
}

fn has(headers: &[(String, String)], name: &str) -> bool {
    fields(headers, name).next().is_some()
}

/// The value of a field that may come only once.
fn one<'h>(headers: &'h [(String, String)], name: &'h str) -> Option<&'h str> {
    let mut all = fields(headers, name);
    all.next().filter(|_| all.next().is_none())
}

/// The tags of the fields `name`. A comma may be part of one, and what is empty is none.
fn tags<'h>(headers: &'h [(String, String)], name: &'h str) -> impl Iterator<Item = &'h str> {
    fields(headers, name)
        .flat_map(|value| {
            let mut is_inside = false;
            value.split(move |c| {
                is_inside ^= c == '"';
                c == ',' && !is_inside
            })
        })
        .map(str::trim)
        .filter(|tag| !opaque(tag).is_empty())
}
