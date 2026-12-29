//! Every change of offset between 1970 and 2037, as the reference program `zdump` gives it (028 SC-001).

use std::fmt::Write as _;

use rt_tz::Zone;

/// What `zdump` says: the name, the number of changes, the first offset and the hash of the changes of each zone.
const EXPECTED: &str = include_str!("data/zdump.txt");
/// 2038-01-01T00:00:00Z.
const END: i64 = 2_145_916_800;

/// The FNV-1a hash of a text.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

/// The row of a zone.
fn row(name: &str) -> String {
    let zone = Zone::named(name).expect("a zone");
    let first = zone.at(0).offset;
    let (mut offset, mut at) = (first, 0);
    let (mut count, mut changes) = (0, String::new());
    while let Some(change) = zone.span(at).end.filter(|change| *change < END) {
        let next = zone.at(change).offset;
        if next != offset {
            write!(changes, "{change} {next};").expect("a string");
            count += 1;
        }
        (offset, at) = (next, change);
    }
    format!("{name} {count} {first} {:016x}", hash(&changes))
}

#[test]
fn every_change_of_offset_is_the_one_that_zdump_gives() {
    let expected: Vec<&str> = EXPECTED.lines().filter(|line| !line.starts_with('#')).collect();
    let rows: Vec<String> = rt_tz::names().map(row).collect();
    assert_eq!(rows.len(), expected.len());
    let wrong: Vec<_> =
        rows.iter().zip(&expected).filter(|(row, expected)| row != *expected).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
