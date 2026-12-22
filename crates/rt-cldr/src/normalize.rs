//! The four normalization forms (UAX #15) of a sequence of code points, lone surrogates included.

use std::collections::VecDeque;

use crate::properties::place;
use crate::tables::{COMPOSED, DECOMPOSED, NORMS, NORMS_OF_BLOCKS, NORMS_OF_INDEX};

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const S_COUNT: u32 = L_COUNT * V_COUNT * T_COUNT;

/// What normalization knows of a code point: its combining class, whether it may not be in NFC and in NFKC (0 it always
/// is, 1 it may combine with what is before, 2 it never is), and where its decompositions start and how long they are,
/// the canonical one and the one of compatibility.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Norm(pub u8, pub u8, pub u8, pub u16, pub u8, pub u16, pub u8);

/// A normalization form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Canonical decomposition and composition.
    Nfc,
    /// Canonical decomposition.
    Nfd,
    /// Decomposition of compatibility and composition.
    Nfkc,
    /// Decomposition of compatibility.
    Nfkd,
}

impl Form {
    fn composes(self) -> bool {
        matches!(self, Form::Nfc | Form::Nfkc)
    }

    fn is_compatible(self) -> bool {
        matches!(self, Form::Nfkc | Form::Nfkd)
    }
}

fn norm(cp: u32) -> Norm {
    NORMS[usize::from(NORMS_OF_BLOCKS[place(&NORMS_OF_INDEX, cp)])]
}

/// The canonical combining class of a code point.
#[must_use]
pub fn combining_class(cp: u32) -> u8 {
    norm(cp).0
}

/// Gives `take` the full decomposition of `cp`.
pub(crate) fn decompose(cp: u32, compatible: bool, mut take: impl FnMut(u32)) {
    if let Some(s) = cp.checked_sub(S_BASE).filter(|s| *s < S_COUNT) {
        take(L_BASE + s / (V_COUNT * T_COUNT));
        take(V_BASE + s % (V_COUNT * T_COUNT) / T_COUNT);
        if !s.is_multiple_of(T_COUNT) {
            take(T_BASE + s % T_COUNT);
        }
        return;
    }
    let n = norm(cp);
    let (at, len) = if compatible { (n.5, n.6) } else { (n.3, n.4) };
    if len == 0 {
        take(cp);
    }
    DECOMPOSED[usize::from(at)..usize::from(at) + usize::from(len)].iter().for_each(|cp| take(*cp));
}

/// What two code points compose, if they do.
fn compose(first: u32, second: u32) -> Option<u32> {
    if let (Some(l), Some(v)) = (first.checked_sub(L_BASE), second.checked_sub(V_BASE))
        && l < L_COUNT
        && v < V_COUNT
    {
        return Some(S_BASE + (l * V_COUNT + v) * T_COUNT);
    }
    if let (Some(s), Some(t)) = (first.checked_sub(S_BASE), second.checked_sub(T_BASE))
        && s < S_COUNT
        && s.is_multiple_of(T_COUNT)
        && (1..T_COUNT).contains(&t)
    {
        return Some(first + t);
    }
    let found = COMPOSED.binary_search_by_key(&(first, second), |(a, b, _)| (*a, *b)).ok()?;
    Some(COMPOSED[found].2)
}

/// The code points of `I` in a normalization form.
#[derive(Clone, Debug)]
pub struct Normalized<I> {
    text: I,
    form: Form,
    /// The decomposition of what was read and does not fit in `segment`.
    read: VecDeque<u32>,
    /// A code point of class 0, unless the text starts with marks, and the marks after it with their classes.
    segment: Vec<(u8, u32)>,
    ready: VecDeque<u32>,
}

/// `text` in the normalization form `form`.
pub fn normalize<I: Iterator<Item = u32>>(form: Form, text: I) -> Normalized<I> {
    Normalized { text, form, read: VecDeque::new(), segment: Vec::new(), ready: VecDeque::new() }
}

impl<I: Iterator<Item = u32>> Normalized<I> {
    fn read(&mut self) -> Option<u32> {
        if self.read.is_empty() {
            decompose(self.text.next()?, self.form.is_compatible(), |cp| self.read.push_back(cp));
        }
        self.read.pop_front()
    }

    /// Orders the marks of the segment and composes what composes.
    fn close(&mut self) {
        self.segment.sort_by_key(|(class, _)| *class);
        if !self.form.composes() || self.segment.first().is_none_or(|(class, _)| *class != 0) {
            return;
        }
        let (mut starter, mut last) = (self.segment[0].1, 0);
        let mut kept = 1;
        for n in 1..self.segment.len() {
            let (class, mark) = self.segment[n];
            // A mark is blocked by one of its class, or higher, that stayed before it.
            if last < class
                && let Some(both) = compose(starter, mark)
            {
                starter = both;
                continue;
            }
            last = class;
            self.segment[kept] = (class, mark);
            kept += 1;
        }
        self.segment[0].1 = starter;
        self.segment.truncate(kept);
    }

    fn give(&mut self) {
        self.ready.extend(self.segment.drain(..).map(|(_, cp)| cp));
    }
}

impl<I: Iterator<Item = u32>> Iterator for Normalized<I> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        while self.ready.is_empty() {
            let Some(cp) = self.read() else {
                self.close();
                self.give();
                break;
            };
            let class = combining_class(cp);
            if class == 0 && !self.segment.is_empty() {
                self.close();
                if self.form.composes()
                    && let [(0, starter)] = self.segment[..]
                    && let Some(both) = compose(starter, cp)
                {
                    self.segment[0].1 = both;
                    continue;
                }
                self.give();
            }
            self.segment.push((class, cp));
        }
        self.ready.pop_front()
    }
}

/// Whether `text` is in the normalization form `form`.
pub fn is_normalized(form: Form, text: impl Iterator<Item = u32> + Clone) -> bool {
    let (mut last, mut doubts) = (0, false);
    for cp in text.clone() {
        let n = norm(cp);
        if n.0 != 0 && n.0 < last {
            return false;
        }
        last = n.0;
        let changes = match form {
            Form::Nfc => n.1,
            Form::Nfkc => n.2,
            _ if (S_BASE..S_BASE + S_COUNT).contains(&cp) => 2,
            Form::Nfd => n.4.min(1) * 2,
            Form::Nfkd => n.6.min(1) * 2,
        };
        if changes == 2 {
            return false;
        }
        doubts |= changes == 1;
    }
    !doubts || normalize(form, text.clone()).eq(text)
}
