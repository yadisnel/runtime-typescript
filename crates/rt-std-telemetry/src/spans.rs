//! The spans that ended, and the buffer where each core leaves them (FR-005).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

/// The value of an attribute.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A text.
    Text(String),
    /// An integer of 64 bits.
    Integer(i64),
    /// Another number.
    Float(f64),
    /// A boolean.
    Boolean(bool),
}

/// The attributes of a span, of an event or of the program.
pub type Attributes = Vec<(String, Value)>;

/// Something that happened in a span.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Nanoseconds since the epoch, as every time here.
    pub time: u64,
    /// What happened.
    pub name: String,
    /// What is known of it.
    pub attributes: Attributes,
}

/// A span that ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    /// The trace that it is a part of.
    pub trace_id: [u8; 16],
    /// Its own identifier.
    pub span_id: [u8; 8],
    /// The span that this one is a part of.
    pub parent_id: Option<[u8; 8]>,
    /// The `tracestate` of its trace.
    pub state: String,
    /// What it did.
    pub name: String,
    /// The number of its kind in OTLP: 1 for `internal` and then `server`, `client`, `producer` and `consumer`.
    pub kind: u8,
    /// When it started.
    pub start: u64,
    /// When it ended.
    pub end: u64,
    /// What is known of it.
    pub attributes: Attributes,
    /// What happened in it, in order.
    pub events: Vec<Event>,
    /// The message of the error that ended it.
    pub failure: Option<String>,
}

/// The most spans that wait in a core.
pub const MOST: usize = 2048;

/// The spans of a core, or its reports. Only the thread that exports them takes the lock besides the core, for as long as
/// moving the list takes.
#[derive(Debug)]
pub struct Buffer<T> {
    items: Mutex<Vec<T>>,
    most: usize,
    dropped: AtomicU64,
}

impl<T> Buffer<T> {
    /// A buffer for `most` items.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self { items: Mutex::new(Vec::new()), most, dropped: AtomicU64::new(0) }
    }

    /// Leaves an item for the thread, and gives how many wait. A full buffer drops the item and counts it.
    pub fn push(&self, item: T) -> usize {
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        if items.len() < self.most {
            items.push(item);
        } else {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        items.len()
    }

    /// Takes the items that wait.
    pub fn take(&self) -> Vec<T> {
        std::mem::take(&mut *self.items.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// How many items found the buffer full.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// The bytes of an identifier of hexadecimal digits.
#[must_use]
pub fn id<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * N || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut id = [0; N];
    for (byte, pair) in id.iter_mut().zip(digits.as_chunks::<2>().0) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn span(name: &str) -> Span {
        Span {
            trace_id: id("5b8efff798038103d269b633813fc60c").expect("an identifier"),
            span_id: id("eee19b7ec3c1b174").expect("an identifier"),
            parent_id: None,
            state: String::new(),
            name: name.to_owned(),
            kind: 2,
            start: 1,
            end: 2,
            attributes: Vec::new(),
            events: Vec::new(),
            failure: None,
        }
    }

    #[test]
    fn a_full_buffer_drops_the_new_spans_and_counts_them() {
        let buffer = Buffer::new(MOST);
        for _ in 0..MOST + 3 {
            buffer.push(span("a"));
        }
        assert_eq!((buffer.take().len(), buffer.dropped()), (MOST, 3));
        assert_eq!((buffer.push(span("b")), buffer.dropped()), (1, 3));
    }

    #[test]
    fn an_identifier_has_all_its_digits() {
        assert_eq!(id::<2>("0aFf"), Some([10, 255]));
        assert_eq!([id::<2>("0aF"), id::<2>("0aFf0"), id::<2>("+aFf"), id::<2>("é0a")], [None; 4]);
    }
}
