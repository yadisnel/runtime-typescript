//! Weak cells (011 FR-011): a cell does not keep its key alive, and its value lives while the key does.

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::ptr::NonNull;
use std::time::Duration;

use barrier::store;
use common::{Core, load, put};
use rt_gc::core_ctx::{self, CoreContext};
use rt_gc::header::Header;
use rt_gc::object::kind;
use rt_gc::weak::WeakCell;
use rt_gc::{Arena, CollectKind, GcParams, Heap, OutOfMemory, RootHandle, TypeInfo};

/// An object with a pointer at 8 and a number at 16.
const PAIR: u32 = 320;
const LINK: usize = 8;
const NUMBER: usize = 16;
const KEY: usize = std::mem::offset_of!(WeakCell, key);
const VALUE: usize = std::mem::offset_of!(WeakCell, value);
/// The bytes that a pair and a cell take in the heap.
const PAIR_BYTES: usize = 32;
const CELL_BYTES: usize = 32;
const NONE: *mut u8 = std::ptr::null_mut();

fn pair(number: u64) -> RootHandle {
    TypeInfo::register(PAIR, 24, &[8]);
    let object = Heap::alloc(PAIR, 24);
    put(object, NUMBER, number);
    Heap::root(object)
}

fn weak(key: NonNull<u8>, notice: *mut u8) -> Result<RootHandle, OutOfMemory> {
    // SAFETY: the tests give live objects.
    unsafe { Heap::weak_cell(key, NONE, notice) }.map(Heap::root)
}

fn cell(key: &RootHandle, value: Option<&RootHandle>) -> RootHandle {
    let cell = weak(key.object(), NONE).expect("room");
    if let Some(value) = value {
        store(cell.object(), VALUE, value.object().as_ptr());
    }
    cell
}

fn key(cell: &RootHandle) -> *mut u8 {
    load(cell.object(), KEY)
}

fn value(cell: &RootHandle) -> *mut u8 {
    load(cell.object(), VALUE)
}

fn live() -> usize {
    Heap::stats().live_bytes
}

#[test]
fn a_cell_loses_its_key_and_its_value_when_the_key_dies() {
    for kind in [CollectKind::Minor, CollectKind::Major] {
        let _core = Core::start(64 << 20, common::verified());
        let (one, two, held) = (pair(1), pair(2), pair(3));
        let (kept, lost) = (cell(&one, Some(&held)), cell(&two, Some(&two)));
        let value_of_one = held.object();
        drop((two, held));
        Heap::collect(kind);
        assert_eq!((key(&kept), value(&kept)), (one.object().as_ptr(), value_of_one.as_ptr()));
        assert_eq!((key(&lost), value(&lost)), (NONE, NONE), "a value that is its key does not keep it");
        assert_eq!(load::<u64>(value_of_one, NUMBER), 3);
        assert_eq!(live(), 2 * PAIR_BYTES + 2 * CELL_BYTES);
    }
}

#[test]
fn a_value_dies_with_its_cell() {
    let _core = Core::start(64 << 20, common::verified());
    let one = pair(1);
    drop(cell(&one, Some(&pair(2))));
    Heap::collect(CollectKind::Major);
    assert_eq!(live(), PAIR_BYTES);
}

/// Each value is the key of the next cell, in the two orders that the mark can read them.
#[test]
fn a_chain_of_cells_lives_from_its_first_key() {
    const LENGTH: u64 = 200;
    for is_reversed in [false, true] {
        let _core = Core::start(64 << 20, common::verified());
        let mut objects: Vec<RootHandle> = (0..=LENGTH).map(pair).collect();
        let mut order: Vec<u64> = (0..LENGTH).collect();
        if is_reversed {
            order.reverse();
        }
        let object = |at: u64| &objects[usize::try_from(at).expect("an index")];
        let links: Vec<(u64, RootHandle)> =
            order.into_iter().map(|at| (at, cell(object(at), Some(object(at + 1))))).collect();
        drop(objects.split_off(1));
        Heap::collect(CollectKind::Major);
        for (at, link) in &links {
            let next = NonNull::new(value(link)).expect("alive");
            assert_eq!(load::<u64>(next, NUMBER), at + 1);
        }
        objects.clear();
        Heap::collect(CollectKind::Major);
        assert!(links.iter().all(|(_, link)| key(link).is_null()));
        assert_eq!(live(), links.len() * CELL_BYTES);
    }
}

/// The value of each cell is the key of the other: neither keeps the other alive, in any order of the cells.
#[test]
fn two_keys_that_are_the_value_of_each_other_die_together() {
    for is_reversed in [false, true] {
        for kind in [CollectKind::Minor, CollectKind::Major] {
            let _core = Core::start(64 << 20, common::verified());
            let (one, two) = (pair(1), pair(2));
            let cells = if is_reversed {
                [cell(&two, Some(&one)), cell(&one, Some(&two))]
            } else {
                [cell(&one, Some(&two)), cell(&two, Some(&one))]
            };
            drop(two);
            Heap::collect(kind);
            assert!(cells.iter().all(|cell| !key(cell).is_null() && !value(cell).is_null()), "one key keeps both");
            drop(one);
            Heap::collect(CollectKind::Major);
            assert!(cells.iter().all(|cell| key(cell).is_null() && value(cell).is_null()));
            assert_eq!(live(), 2 * CELL_BYTES);
        }
    }
}

#[test]
fn an_old_cell_keeps_a_young_value() {
    let _core = Core::start(64 << 20, common::verified());
    let one = pair(1);
    let cell = cell(&one, None);
    Heap::collect(CollectKind::Minor);
    let young = pair(2).object();
    store(cell.object(), VALUE, young.as_ptr());
    Heap::collect(CollectKind::Minor);
    assert_eq!((value(&cell), load::<u64>(young, NUMBER)), (young.as_ptr(), 2));
    assert_eq!(live(), 2 * PAIR_BYTES + CELL_BYTES);
}

/// The mark reads the cells, and then the program changes what one of them holds.
#[test]
fn a_mark_in_slices_sees_what_the_program_stores_in_a_cell() {
    let params = GcParams { min_threshold: 8000, ..common::verified() };
    let _core = Core::start(64 << 20, params);
    let (one, two) = (pair(1), pair(2));
    let (first, second) = (cell(&one, None), cell(&two, None));
    drop(two);
    let _rest: Vec<RootHandle> = (0..200).map(pair).collect();
    while !core_ctx::with(CoreContext::is_marking) {
        Heap::idle_work(Duration::ZERO);
    }
    Heap::idle_work(Duration::ZERO);
    let late = pair(3).object();
    store(first.object(), VALUE, late.as_ptr());
    while Heap::idle_work(Duration::from_secs(1)) {}
    assert_eq!((value(&first), load::<u64>(late, NUMBER)), (late.as_ptr(), 3));
    assert_eq!(key(&second), NONE);
}

#[test]
fn a_cell_is_empty_before_a_finalizer_sees_its_key() {
    fn check(object: NonNull<u8>) {
        assert_eq!(load::<u64>(object, NUMBER), 7);
        let cell = NonNull::new(load::<*mut u8>(object, LINK)).expect("its cell");
        assert_eq!(load::<*mut u8>(cell, KEY), NONE);
    }
    let _core = Core::start(64 << 20, common::verified());
    let one = pair(7);
    let cell = cell(&one, Some(&one));
    store(one.object(), LINK, cell.object().as_ptr());
    Heap::register_finalizer(one.object(), check);
    drop(one);
    Heap::collect(CollectKind::Major);
    assert_eq!((key(&cell), Heap::run_finalizers()), (NONE, 0), "it ran with the collection");
}

/// The cells are only reached from objects that wait for their finalizers.
#[test]
fn a_cell_that_a_finalizer_brings_back_is_settled_too() {
    let _core = Core::start(64 << 20, common::verified());
    let (one, two) = (pair(1), pair(2));
    let holders = [&one, &two].map(|key| {
        let holder = pair(0);
        store(holder.object(), LINK, cell(key, Some(&pair(9))).object().as_ptr());
        Heap::register_finalizer(holder.object(), |_| {});
        holder.object()
    });
    drop(two);
    Heap::collect(CollectKind::Major);
    let keys = holders.map(|holder| load::<*mut u8>(NonNull::new(load(holder, LINK)).expect("a cell"), KEY));
    assert_eq!(keys, [one.object().as_ptr(), NONE]);
}

#[test]
fn a_notice_comes_once_for_the_keys_that_died() {
    let _core = Core::start(64 << 20, common::verified());
    let notice = pair(5);
    let object = notice.object();
    let cells: Vec<RootHandle> =
        (0..3).map(|number| weak(pair(number).object(), object.as_ptr()).expect("room")).collect();
    drop(notice);
    assert!(Heap::take_notices().is_empty());
    Heap::collect(CollectKind::Major);
    // It is a root while nobody took it, though the empty cells do not point to it.
    drop(cells);
    Heap::collect(CollectKind::Major);
    let notices = Heap::take_notices();
    assert_eq!(notices.iter().map(RootHandle::object).collect::<Vec<_>>(), [object]);
    assert_eq!(load::<u64>(object, NUMBER), 5);
    assert!(Heap::take_notices().is_empty());
}

#[test]
fn what_a_job_read_stays_until_it_ends() {
    let _core = Core::start(64 << 20, common::verified());
    let one = pair(1);
    let cell = cell(&one, None);
    Heap::keep_for_job(one.object());
    drop(one);
    Heap::collect(CollectKind::Major);
    assert!(!key(&cell).is_null());
    Heap::end_job();
    Heap::collect(CollectKind::Major);
    assert!(key(&cell).is_null());
}

#[test]
fn a_constant_is_a_key_that_never_dies() {
    #[repr(align(16))]
    struct Constant([u64; 2]);
    let _core = Core::start(64 << 20, common::verified());
    let constant = Constant([Header::immortal(kind::RAW).bits(), 0]);
    let at = NonNull::from(&constant.0).cast::<u8>();
    Heap::keep_for_job(at);
    let cell = weak(at, NONE).expect("room");
    store(cell.object(), VALUE, pair(4).object().as_ptr());
    Heap::collect(CollectKind::Major);
    assert_eq!(key(&cell), at.as_ptr());
    assert_eq!(load::<u64>(NonNull::new(value(&cell)).expect("alive"), NUMBER), 4);
}

#[test]
fn an_object_of_an_arena_is_no_key() {
    let _core = Core::start(64 << 20, common::verified());
    let _arena = Arena::enter();
    let inside = Arena::alloc(kind::RAW, 16);
    assert!(std::panic::catch_unwind(|| weak(inside, NONE).is_ok()).is_err());
}

#[test]
fn a_full_heap_has_no_room_for_a_cell() {
    let _core = Core::start(2 << 20, GcParams::default());
    let key = pair(1);
    let mut held = Vec::new();
    let error = loop {
        match weak(key.object(), NONE) {
            Ok(cell) => held.push(cell),
            Err(error) => break error,
        }
    };
    assert_eq!(error, OutOfMemory { size: CELL_BYTES });
    assert!(held.len() > 1000);
}
