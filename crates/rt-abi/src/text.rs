//! The text of the string methods that ECMAScript defines on UTF-16 units, over WTF-8 bytes: the search by units, the
//! white space and the patterns of a replacement.

use rt_jsnum::number::is_space;
use rt_std_lang::wtf8::units_from;

use crate::string::measure;

/// The sides of a string `trim` works on.
pub(crate) const TRIM_START: u32 = 1;
/// See [`TRIM_START`].
pub(crate) const TRIM_END: u32 = 1 << 1;

/// The number of UTF-16 units of WTF-8 `bytes`.
pub(crate) fn units(bytes: &[u8]) -> usize {
    measure(bytes).0 as usize
}

/// Where `needle`, which is not empty, starts in `haystack`, the matches that overlap included (Knuth, Morris and
/// Pratt). Only a text with lone surrogates is searched by units: elsewhere the bytes match where the units do.
pub(crate) fn unit_matches(haystack: &[u8], needle: &[u8]) -> impl Iterator<Item = usize> {
    let needle: Vec<u16> = units_from(needle, 0).collect();
    let haystack: Vec<u16> = units_from(haystack, 0).collect();
    // For each prefix of the needle, the length of its longest proper prefix that is also its end.
    let mut borders = vec![0; needle.len() + 1];
    let mut matched = 0;
    for at in 1..needle.len() {
        matched = extend(&needle, &borders, matched, needle[at]);
        borders[at + 1] = matched;
    }
    let mut matched = 0;
    (0..haystack.len()).filter_map(move |at| {
        if matched == needle.len() {
            matched = borders[matched];
        }
        matched = extend(&needle, &borders, matched, haystack[at]);
        (matched == needle.len()).then(|| at + 1 - needle.len())
    })
}

/// The units of `needle` that match when `unit` comes after `matched` of them.
fn extend(needle: &[u16], borders: &[usize], mut matched: usize, unit: u16) -> usize {
    while matched > 0 && needle[matched] != unit {
        matched = borders[matched];
    }
    if needle[matched] == unit { matched + 1 } else { matched }
}

/// `bytes` without the white space and the line terminators at the sides of `sides`. No lone surrogate is one, so the
/// UTF-8 before the first one is all there is to read from the start.
pub(crate) fn trim(mut bytes: &[u8], sides: u32) -> &[u8] {
    // Most strings start and end with a visible ASCII character, and nothing has to be read to know that.
    let is_kept = |side: u32, byte: Option<&u8>| sides & side == 0 || byte.is_none_or(u8::is_ascii_graphic);
    if is_kept(TRIM_START, bytes.first()) && is_kept(TRIM_END, bytes.last()) {
        return bytes;
    }
    if sides & TRIM_START != 0 {
        let start = bytes.utf8_chunks().next().map_or("", |chunk| chunk.valid());
        bytes = &bytes[start.len() - start.trim_start_matches(is_space).len()..];
    }
    if sides & TRIM_END != 0 {
        while let Some(start) = bytes.iter().rposition(|byte| byte & 0xC0 != 0x80) {
            let last = std::str::from_utf8(&bytes[start..]).ok();
            if !last.is_some_and(|last| last.chars().all(is_space)) {
                break;
            }
            bytes = &bytes[..start];
        }
    }
    bytes
}

/// A part of the replacement of a match (`GetSubstitution` of ECMA-262 for a pattern that is a string).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part<'a> {
    /// These bytes.
    Text(&'a [u8]),
    /// `$&`: the match.
    Match,
    /// `` $` ``: what comes before the match.
    Before,
    /// `$'`: what comes after it.
    After,
}

/// The parts of a replacement.
pub(crate) fn parts(replacement: &[u8]) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(found) = replacement[at..].iter().position(|byte| *byte == b'$') {
        at += found;
        let part = match replacement.get(at + 1) {
            Some(b'$') => Part::Text(b"$"),
            Some(b'&') => Part::Match,
            Some(b'`') => Part::Before,
            Some(b'\'') => Part::After,
            _ => {
                at += 1;
                continue;
            }
        };
        parts.extend([Part::Text(&replacement[from..at]), part]);
        at += 2;
        from = at;
    }
    parts.push(Part::Text(&replacement[from..]));
    parts
}

/// Fills `out` with `text`, which is not empty, again and again; the last one may be cut.
pub(crate) fn fill(out: &mut [u8], text: &[u8]) {
    let mut done = text.len().min(out.len());
    out[..done].copy_from_slice(&text[..done]);
    while done < out.len() {
        let more = done.min(out.len() - done);
        out.copy_within(..more, done);
        done += more;
    }
}
