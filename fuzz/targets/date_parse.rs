//! crates: rt-std-lang, rt-tz
//! `Date.parse` of 019 FR-010: any text gives a NaN or a whole number of milliseconds that a `Date` can have, in every
//! zone, and the first eight bytes read as an instant have offsets of less than a day.

use rt_std_lang::date::{offset, offset_of_local, parse, zone, zone_name};

const LIMIT: f64 = 8.64e15;
const DAY: i64 = 86_400_000;

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let place = data.first().map_or(0, |byte| usize::from(*byte));
    let name = rt_tz::names().nth(place * 2);
    let own = zone(name);
    let time = parse(&text, &own);
    assert!(time.is_nan() || (time.abs() <= LIMIT && time.fract() == 0.0), "{text}: {time}");
    if let Some(bytes) = data.get(..8) {
        let time = i64::from_le_bytes(bytes.try_into().unwrap_or([0; 8]));
        assert!(offset(&own, time).abs() < DAY, "{name:?} {time}");
        assert!(offset_of_local(&own, time).abs() < DAY, "{name:?} {time}");
        assert!(!zone_name(&own, time).is_empty(), "{name:?} {time}");
    }
}
