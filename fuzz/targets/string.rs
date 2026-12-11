//! crates: rt-abi
//! The string representation of 004 (FR-011 to FR-014) against its model: the input, read as UTF-16 units and split
//! in two at its first byte, goes through `from_utf16`, `concat`, `code_unit_at`, `compare` and `to_utf8`, and each
//! result must be what the plain units give.

use rt_abi::string::JsString;

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let Some((&split, rest)) = data.split_first() else { return };
    let units: Vec<u16> = rest.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
    let (a, b) = units.split_at(usize::from(split).min(units.len()));
    let (Ok(x), Ok(y)) = (JsString::from_utf16(a), JsString::from_utf16(b)) else { return };
    assert_eq!(x.compare(&y), a.cmp(b));
    let Ok(xy) = x.concat(&y) else { return };
    let read: Vec<u16> = (0..xy.len()).filter_map(|i| xy.code_unit_at(i)).collect();
    assert_eq!(read, units);
    let utf8: String = char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('\u{FFFD}')).collect();
    assert_eq!(xy.to_utf8(), utf8);
    assert_eq!(xy.utf16_units().count(), units.len());
}
