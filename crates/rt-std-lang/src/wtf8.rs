//! The bytes of a string of 004: UTF-8 where a lone surrogate is its three bytes. The strings of `rt-abi` read and write
//! them with these functions too.

/// The first surrogate.
pub const LEADS: u32 = 0xD800;
/// The first surrogate that is the second half of a pair.
pub const TRAILS: u32 = 0xDC00;
/// The first code point past the surrogates.
pub const AFTER_SURROGATES: u32 = 0xE000;
/// The first code point that takes two units of UTF-16.
pub const SUPPLEMENTARY: u32 = 0x1_0000;

/// The code point at `at`, which starts one, and its width in bytes.
#[inline]
#[must_use]
pub fn decode(bytes: &[u8], at: usize) -> (u32, usize) {
    let tail = |i: usize| u32::from(bytes[at + i] & 0x3F);
    let lead = u32::from(bytes[at]);
    match bytes[at] {
        0x00..=0x7F => (lead, 1),
        0xC0..=0xDF => (((lead & 0x1F) << 6) | tail(1), 2),
        0xE0..=0xEF => (((lead & 0x0F) << 12) | (tail(1) << 6) | tail(2), 3),
        _ => (((lead & 0x07) << 18) | (tail(1) << 12) | (tail(2) << 6) | tail(3), 4),
    }
}

/// Appends the bytes of a code point, a lone surrogate included.
#[inline]
pub fn encode(out: &mut Vec<u8>, code_point: u32) {
    let byte = |v: u32| v.to_le_bytes()[0];
    let tail = |shift: u32| byte(0x80 | ((code_point >> shift) & 0x3F));
    match code_point {
        0..0x80 => out.push(byte(code_point)),
        0x80..0x800 => out.extend([byte(0xC0 | (code_point >> 6)), tail(0)]),
        0x800..SUPPLEMENTARY => out.extend([byte(0xE0 | (code_point >> 12)), tail(6), tail(0)]),
        _ => out.extend([byte(0xF0 | (code_point >> 18)), tail(12), tail(6), tail(0)]),
    }
}

/// The units of UTF-16 of a code point; the second one is 0 when it takes one.
#[inline]
#[must_use]
pub fn utf16_of(code_point: u32) -> [u16; 2] {
    let unit = |v: u32| {
        let [a, b, _, _] = v.to_le_bytes();
        u16::from_le_bytes([a, b])
    };
    if code_point >= SUPPLEMENTARY {
        let v = code_point - SUPPLEMENTARY;
        [unit(LEADS + (v >> 10)), unit(TRAILS + (v & 0x3FF))]
    } else {
        [unit(code_point), 0]
    }
}

/// The code points of `text`, the lone surrogates included.
pub fn code_points(text: &[u8]) -> impl Iterator<Item = u32> + Clone + '_ {
    places(text).map(|(_, point)| point)
}

/// The code points of `text`, each with the place of its first byte.
pub fn places(text: &[u8]) -> impl Iterator<Item = (usize, u32)> + Clone + '_ {
    let mut next = 0;
    std::iter::from_fn(move || {
        let at = next;
        if at >= text.len() {
            return None;
        }
        let (point, width) = decode(text, at);
        next += width;
        Some((at, point))
    })
}

/// The units of UTF-16 of `text`.
pub(crate) fn units(text: &[u8]) -> impl Iterator<Item = u16> + Clone + '_ {
    units_from(text, 0)
}

/// The units of UTF-16 of `text` from the code point at `at`.
pub fn units_from(text: &[u8], mut at: usize) -> impl Iterator<Item = u16> + Clone + '_ {
    let mut pending = None;
    std::iter::from_fn(move || {
        if let Some(unit) = pending.take() {
            return Some(unit);
        }
        if at >= text.len() {
            return None;
        }
        let (code_point, width) = decode(text, at);
        at += width;
        let [first, second] = utf16_of(code_point);
        if code_point >= SUPPLEMENTARY {
            pending = Some(second);
        }
        Some(first)
    })
}

/// The bytes of a text of these code points, in which a lone surrogate is one.
pub fn from_points(points: impl IntoIterator<Item = u32>, capacity: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(capacity);
    for point in points {
        encode(&mut out, point);
    }
    out
}

/// The bytes of a text of these units: a pair becomes its code point.
pub fn from_units(units: impl IntoIterator<Item = u16>, capacity: usize) -> Vec<u8> {
    let points = char::decode_utf16(units);
    from_points(points.map(|point| point.map_or_else(|lone| lone.unpaired_surrogate().into(), u32::from)), capacity)
}
