//! The bytes of a string of 004: UTF-8 where a lone surrogate is its three bytes.

/// The bytes of a lone surrogate.
const SURROGATE_BYTES: usize = 3;

/// The code points of `text`, the lone surrogates included.
pub fn code_points(text: &[u8]) -> impl Iterator<Item = u32> + Clone + '_ {
    places(text).map(|(_, point)| point)
}

/// The code points of `text`, each with the place of its first byte.
pub fn places(text: &[u8]) -> impl Iterator<Item = (usize, u32)> + Clone + '_ {
    let mut left = text;
    std::iter::from_fn(move || {
        let (&first, _) = left.split_first()?;
        let (length, lead) = match first {
            0..0x80 => (1, first),
            0x80..0xE0 => (2, first & 0x1F),
            0xE0..0xF0 => (SURROGATE_BYTES, first & 0xF),
            _ => (4, first & 7),
        };
        let at = text.len() - left.len();
        let (point, rest) = left.split_at(length);
        left = rest;
        Some((at, point[1..].iter().fold(u32::from(lead), |point, byte| point << 6 | u32::from(byte & 0x3F))))
    })
}

/// The UTF-16 units of `text`.
pub(crate) fn units(text: &[u8]) -> impl Iterator<Item = u16> + Clone + '_ {
    code_points(text).flat_map(|point| {
        let [_, plane, high, low] = point.to_be_bytes();
        let unit = u16::from_be_bytes([high, low]);
        // Past U+FFFF there are two halves; under it there is no first one.
        let lead = plane.checked_sub(1).map(|plane| 0xD800 | u16::from(plane) << 6 | unit >> 10);
        let last = if lead.is_some() { 0xDC00 | unit & 0x3FF } else { unit };
        lead.into_iter().chain([last])
    })
}

/// The bytes of a text of these code points, in which a lone surrogate is one.
pub fn from_points(points: impl IntoIterator<Item = u32>, capacity: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(capacity);
    for point in points {
        if let Some(c) = char::from_u32(point) {
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            let [.., high, low] = point.to_be_bytes();
            out.extend([0xE0 | high >> 4, 0x80 | (high & 0xF) << 2 | low >> 6, 0x80 | low & 0x3F]);
        }
    }
    out
}

/// The bytes of a text of these units: a pair becomes its code point.
pub(crate) fn from_units(units: impl IntoIterator<Item = u16>, capacity: usize) -> Vec<u8> {
    let points = char::decode_utf16(units);
    from_points(points.map(|point| point.map_or_else(|lone| lone.unpaired_surrogate().into(), u32::from)), capacity)
}
