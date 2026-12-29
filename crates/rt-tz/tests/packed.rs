//! The database with only some zones, against the whole one.

use rt_tz::{Database, Zone, names, pack, version};

fn open(names: &[&str]) -> Database {
    let bytes = pack(names).expect("known zones");
    Database::open(bytes.leak()).expect("a database")
}

/// An instant every seven months from 1880 to 2100, and the ends of the range.
fn instants() -> impl Iterator<Item = i64> {
    const MONTH: i64 = 2_629_746;
    let months = (-90 * 12..130 * 12).step_by(7);
    months.map(|month| month * MONTH).chain([i64::MIN / 4, i64::MAX / 4])
}

#[test]
fn every_zone_gives_the_same_as_the_whole_database() {
    let all: Vec<&str> = names().collect();
    let database = open(&all);
    assert_eq!(database.names().collect::<Vec<_>>(), all);
    assert_eq!(database.version(), version());
    for name in all {
        let (whole, packed) = (Zone::named(name).expect(name), database.named(name).expect(name));
        assert_eq!(packed.name(), name);
        for at in instants() {
            let span = whole.span(at);
            assert_eq!(packed.span(at), span, "{name} at {at}");
            assert_eq!(packed.at(at), whole.at(at), "{name} at {at}");
            assert_eq!(packed.utc_of(at), whole.utc_of(at), "{name} at {at}");
            for edge in span.start.into_iter().chain(span.end) {
                assert_eq!(packed.at(edge - 1), whole.at(edge - 1), "{name} before {edge}");
                assert_eq!(packed.at(edge), whole.at(edge), "{name} at {edge}");
            }
        }
    }
}

#[test]
fn only_the_named_zones_are_kept() {
    let database = open(&["UTC", "Europe/Madrid", "UTC", "Etc/UTC"]);
    assert_eq!(database.names().collect::<Vec<_>>(), ["Etc/UTC", "Europe/Madrid", "UTC"]);
    assert!(database.named("Europe/Paris").is_none());
    let zones = database.zones().expect("whole bytes");
    assert_eq!(
        zones.iter().map(Zone::name).collect::<Vec<_>>(),
        ["Etc/UTC", "Europe/Madrid", "UTC"]
    );
    assert_eq!(zones[1].at(1_800_000_000).offset, 3600);
    let bytes = pack(&["Europe/Madrid", "UTC"]).expect("known zones").leak();
    let cut = &bytes[..bytes.len() - 1];
    assert!(Database::open(cut).expect("the start of a database").zones().is_none());
    let size = |names: &[&str]| pack(names).expect("known zones").len();
    assert_eq!(
        size(&["UTC", "Etc/UTC"]) - size(&["UTC"]),
        1 + "Etc/UTC".len() + 4,
        "the same data is there once"
    );
    assert!(size(&["Europe/Madrid"]) < 2048);
    assert_eq!(open(&[]).names().count(), 0);
}

#[test]
fn an_unknown_zone_is_named() {
    assert_eq!(pack(&["UTC", "Europe/madrid"]), Err("Europe/madrid"));
}

#[test]
fn damaged_bytes_never_panic() {
    let good = pack(&["Europe/Madrid", "UTC"]).expect("known zones");
    let check = |bytes: Vec<u8>| {
        let Some(database) = Database::open(bytes.leak()) else { return false };
        let zones = ["Europe/Madrid", "UTC"].map(|name| database.named(name));
        for zone in zones.iter().flatten() {
            for at in [i64::MIN / 4, 0, 1_700_000_000, i64::MAX / 4] {
                let _ = zone.at(at);
            }
        }
        zones.iter().all(Option::is_some)
    };
    assert!(check(good.clone()));
    for len in 0..good.len() {
        assert!(!check(good[..len].to_vec()), "cut at {len}");
    }
    for at in 0..good.len() {
        for byte in [0, 1, 0x7f, 0xff] {
            let mut bytes = good.clone();
            bytes[at] = byte;
            check(bytes);
        }
    }
}

/// A database written by hand, whose zone `Z` has no rule and a transition at the epoch for each of `indices`.
fn by_hand(types: u8, indices: &[u8]) -> Option<Zone> {
    let mut bytes = b"rt-tz\x01\x01v\x01\x00\x01Z".to_vec();
    let place = u32::try_from(bytes.len() + 4).expect("a small number");
    bytes.extend(place.to_le_bytes());
    bytes.extend([u8::try_from(indices.len()).expect("a small number"), 0, types, 0]);
    for hour in 0..i32::from(types) {
        bytes.extend((3600 * hour).to_le_bytes());
        bytes.extend(b"\x00\x01A");
    }
    bytes.extend(indices.iter().flat_map(|_| 0i64.to_le_bytes()));
    bytes.extend(indices);
    Database::open(bytes.leak())?.named("Z")
}

#[test]
fn a_zone_has_the_types_of_its_transitions() {
    let zone = by_hand(2, &[1]).expect("a zone");
    assert_eq!([zone.at(-1).offset, zone.at(0).offset], [0, 3600]);
    assert!(by_hand(1, &[]).is_some());
    assert!(by_hand(2, &[2]).is_none(), "a type that is not there");
    assert!(by_hand(0, &[]).is_none(), "no type before the first transition");
}
