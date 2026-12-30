//! What the heap holds by type and the objects that keep the most alive (053 FR-013).

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::ptr::NonNull;

use common::{Core, load, put};
use rt_gc::census::{Census, Retainer, TypeCount};
use rt_gc::object::{Elements, kind};
use rt_gc::type_info::AMBIGUOUS;
use rt_gc::{CollectKind, Heap, TypeInfo};

/// An object with two pointers, the second one behind a value that may be another thing.
const PAIR: u32 = 340;
const LEAF: u32 = 341;
const MOST: usize = 4;

fn leaf(bytes: usize) -> NonNull<u8> {
    TypeInfo::register(LEAF, 16, &[]);
    Heap::alloc(LEAF, bytes)
}

fn pair() -> NonNull<u8> {
    TypeInfo::register(PAIR, 32, &[8, 16 | AMBIGUOUS]);
    Heap::alloc(PAIR, 32)
}

fn count(type_id: u32, objects: u64, bytes: u64) -> TypeCount {
    TypeCount { type_id, objects, bytes }
}

fn retainer(type_id: u32, bytes: u64, retained: u64) -> Retainer {
    Retainer { type_id, bytes, retained }
}

#[test]
fn an_object_retains_what_only_it_reaches() {
    let _core = Core::start(64 << 20, common::verified());
    let (first, second) = (Heap::root(pair()), Heap::root(pair()));
    let (own, shared) = (leaf(64), leaf(128));
    put(first.object(), 8, own);
    put(first.object(), 16, shared);
    put(second.object(), 8, shared);
    leaf(256);
    let expected = Census {
        types: vec![count(LEAF, 2, 192), count(PAIR, 2, 64)],
        retainers: Some(vec![
            retainer(LEAF, 128, 128),
            retainer(PAIR, 32, 96),
            retainer(LEAF, 64, 64),
            retainer(PAIR, 32, 32),
        ]),
    };
    assert_eq!(Heap::census(MOST), expected);
    assert_eq!(Heap::census(MOST), expected, "counting changes nothing");
    assert_eq!(Heap::census(1).retainers.map(|all| all.len()), Some(1));
    assert_eq!(load::<NonNull<u8>>(first.object(), 8), own, "the collector moves nothing");
    drop(first);
    let after = Heap::census(MOST);
    assert_eq!(after.types, [count(LEAF, 1, 128), count(PAIR, 1, 32)]);
    assert_eq!(after.retainers, Some(vec![retainer(PAIR, 32, 160), retainer(LEAF, 128, 128)]));
}

#[test]
fn a_mark_under_way_ends_first() {
    let _core = Core::start(64 << 20, common::verified());
    let head = Heap::root(pair());
    let mut last = head.object();
    for _ in 0..20_000 {
        let next = pair();
        barrier::store(last, 8, next.as_ptr());
        last = next;
    }
    Heap::collect(CollectKind::Major);
    for _ in 0..200_000 {
        pair();
    }
    assert!(Heap::idle_work(std::time::Duration::ZERO), "a mark in slices");
    let census = Heap::census(1);
    assert_eq!(census.types, [count(PAIR, 20_001, 640_032)]);
    assert_eq!(census.retainers, Some(vec![retainer(PAIR, 32, 640_032)]));
}

#[test]
fn a_core_without_room_gives_its_types_only() {
    let _core = Core::start(4 << 20, common::verified());
    let slots = 60_000;
    let table = Heap::root(Heap::alloc(kind::ELEMENTS, size_of::<Elements>() + 8 * slots));
    put(table.object(), 8, kind::POINTER);
    put(table.object(), 12, 8_u32);
    for slot in 0..slots {
        put(table.object(), size_of::<Elements>() + 8 * slot, leaf(16));
    }
    let census = Heap::census(MOST);
    assert_eq!(census.retainers, None);
    assert!(census.types.contains(&count(LEAF, 60_000, 960_000)), "{:?}", census.types);
}
