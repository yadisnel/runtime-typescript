//! The entry points of weak cells (019 FR-005).

use std::ptr::{NonNull, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt_abi::entry::rt_alloc_heap;
use rt_abi::microtasks;
use rt_abi::weak_entry::{notify, rt_weak_deref, rt_weak_new, rt_weak_value};
use rt_gc::header::Header;
use rt_gc::{Arena, CollectKind, GcParams, Heap, RootHandle, TaskKind, TypeInfo};

use crate::common::Core;
use crate::frames::caught;

const PLAIN: u32 = 700;
const SIZE: u32 = 24;

/// An object of the tests: a word that is no pointer, a number or the code of a function, and a pointer.
#[repr(C)]
struct Plain {
    header: Header,
    word: usize,
    pointer: *mut u8,
}

/// What the functions that the cells tell added up.
static TOLD: AtomicUsize = AtomicUsize::new(0);

extern "C-unwind" fn add(environment: *mut u8) {
    // SAFETY: the tests give an object of `made`.
    let number = unsafe { NonNull::new(environment).expect("an object").cast::<Plain>().as_ref() }.word;
    TOLD.fetch_add(number, Ordering::SeqCst);
}

/// An object of the heap with this word and this pointer.
fn made(word: usize, pointer: *mut u8) -> RootHandle {
    TypeInfo::register(PLAIN, SIZE, &[16]);
    // SAFETY: a new object of that size, whose first stores need no barrier.
    unsafe {
        let object = NonNull::new(rt_alloc_heap(PLAIN, SIZE)).expect("an object");
        let plain = object.cast::<Plain>().as_mut();
        (plain.word, plain.pointer) = (word, pointer);
        Heap::root(object)
    }
}

/// A cell that tells no one.
fn cell(target: *mut u8, value: &RootHandle) -> RootHandle {
    // SAFETY: the tests give live objects.
    let cell = unsafe { rt_weak_new(target, value.object().as_ptr(), null_mut()) };
    Heap::root(NonNull::new(cell).expect("a cell"))
}

fn value(cell: &RootHandle) -> *mut u8 {
    // SAFETY: a live cell.
    unsafe { rt_weak_value(cell.object().as_ptr()) }
}

#[test]
fn a_cell_has_its_value_until_its_target_dies() {
    let _core = Core::start();
    let (target, held) = (made(1, null_mut()), made(2, null_mut()));
    let (cell, at) = (cell(target.object().as_ptr(), &held), held.object().as_ptr());
    drop(held);
    Heap::collect(CollectKind::Major);
    assert_eq!(value(&cell), at);
    drop(target);
    Heap::collect(CollectKind::Major);
    assert!(value(&cell).is_null());
    // SAFETY: a live cell.
    assert!(unsafe { rt_weak_deref(cell.object().as_ptr()) }.is_null());
}

#[test]
fn a_target_that_was_read_stays_until_the_task_ends() {
    let _core = Core::start();
    let target = made(1, null_mut());
    let cell = cell(target.object().as_ptr(), &target);
    // SAFETY: a live cell.
    assert_eq!(unsafe { rt_weak_deref(cell.object().as_ptr()) }, target.object().as_ptr());
    drop(target);
    Heap::collect(CollectKind::Major);
    assert!(!value(&cell).is_null());
    Heap::end_job();
    Heap::collect(CollectKind::Major);
    assert!(value(&cell).is_null());
}

#[test]
fn a_function_without_an_environment_never_dies() {
    let _core = Core::start();
    let cell = cell(null_mut(), &made(1, null_mut()));
    Heap::collect(CollectKind::Major);
    assert!(!value(&cell).is_null());
}

#[test]
fn the_function_of_a_notice_runs_once_for_the_targets_that_died() {
    let _core = Core::start();
    let notice = made(add as *const () as usize, made(5, null_mut()).object().as_ptr());
    let held = made(0, null_mut());
    let new = |target: *mut u8| {
        // SAFETY: live objects, and a notice with a function and its environment.
        let cell = unsafe { rt_weak_new(target, held.object().as_ptr(), notice.object().as_ptr()) };
        Heap::root(NonNull::new(cell).expect("a cell"))
    };
    let last = made(3, null_mut());
    let _cells = [made(1, null_mut()), made(2, null_mut())].map(|target| new(target.object().as_ptr()));
    let _later = new(last.object().as_ptr());
    assert_eq!(notify(), 0);
    Heap::collect(CollectKind::Major);
    assert_eq!(TOLD.load(Ordering::SeqCst), 0, "not inside the collection");
    assert_eq!((notify(), microtasks::run(), TOLD.load(Ordering::SeqCst)), (1, 1, 5));
    assert_eq!(notify(), 0);
    drop(last);
    Heap::collect(CollectKind::Major);
    assert_eq!((notify(), microtasks::run(), TOLD.load(Ordering::SeqCst)), (1, 1, 10));
}

#[test]
fn a_full_heap_throws_when_a_cell_has_no_room() {
    let _core = Core::with(2 << 20, GcParams::default());
    // Outside a request the process ends.
    let mut request = std::pin::pin!(Arena::run(TaskKind::Request, async {
        let held = made(0, null_mut());
        let mut cells = Vec::new();
        let error = caught(|| {
            loop {
                cells.push(cell(held.object().as_ptr(), &held));
            }
        });
        assert!(error.is_some());
        assert!(cells.len() > 1000);
    }));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(request.as_mut().poll(&mut context).is_ready());
}
