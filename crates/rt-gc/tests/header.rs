//! The bits of the object header (010 FR-001): 32 of type id, 8 of flags, 8 of region and 16 of the collector.

use rt_gc::header::{Flags, Header, Region};

#[test]
fn the_fields_are_where_the_contract_says() {
    let header = Header::new(0xDEAD_BEEF, Region::Arena).with(Flags::PINNED);
    assert_eq!(header.bits(), 0x0000_0104_DEAD_BEEF);
    assert_eq!(header.type_id(), 0xDEAD_BEEF);
    assert_eq!(header.region(), Region::Arena);
    assert_eq!(header.collector_bits(), 0);
    assert_eq!((size_of::<Header>(), align_of::<Header>()), (8, 8));
}

#[test]
fn every_flag_is_set_and_cleared_alone() {
    let all = [Flags::MARK, Flags::OLD, Flags::PINNED, Flags::IMMORTAL, Flags::FROZEN, Flags::SECRET, Flags::LOCKED];
    assert_eq!(all.map(Flags::bits), [1, 2, 4, 8, 16, 32, 64]);
    let full = all.iter().fold(Header::new(7, Region::Heap), |h, f| h.with(*f));
    for flag in all {
        assert!(full.has(flag) && !full.without(flag).has(flag));
        let others = all.iter().filter(|f| **f != flag);
        assert!(others.clone().all(|f| full.without(flag).has(*f)));
        assert!(!Header::new(7, Region::Heap).has(flag));
    }
    assert!(Header::new(7, Region::Heap).with(Flags::OLD).has(Flags::MARK | Flags::OLD), "any of the given flags");
}

#[test]
fn the_header_of_an_object_in_a_frame_is_not_one_of_a_constant() {
    let header = Header::in_frame(7);
    assert_eq!((header.type_id(), header.region()), (7, Region::Stack));
    assert!(header.has(Flags::IMMORTAL) && !header.has(Flags::FROZEN));
    assert_eq!(header.with(Flags::FROZEN).region(), Region::Stack);
}

#[test]
fn immortal_headers_are_read_only_and_const() {
    const LITERAL: Header = Header::immortal(1);
    assert_eq!(LITERAL.region(), Region::ReadOnly);
    assert!(LITERAL.has(Flags::IMMORTAL));
    assert_eq!(LITERAL.bits(), 0x0000_0208_0000_0001);
}

#[test]
fn the_collector_owns_the_upper_16_bits() {
    let header = Header::new(u32::MAX, Region::ReadOnly).with_collector_bits(0xA55A);
    assert_eq!(header.collector_bits(), 0xA55A);
    assert_eq!((header.type_id(), header.region()), (u32::MAX, Region::ReadOnly));
    assert_eq!(header.with_collector_bits(0).bits(), Header::new(u32::MAX, Region::ReadOnly).bits());
    assert_eq!(format!("{header:?}"), "Header(type 4294967295, ReadOnly, flags 0x0, collector 0xa55a)");
}
