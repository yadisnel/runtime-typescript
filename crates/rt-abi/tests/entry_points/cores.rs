//! What comes from the other cores (010, `api-rt-abi-cores.md`).

use std::cell::Cell;

use crate::common::Core;
use rt_abi::promise::{Promise, PromiseState, new_promise};
use rt_abi::smp_entry::{lost, rt_core_next, rt_core_wait, started};
use rt_gc::header::Region;
use rt_gc::{Heap, TypeInfo};

/// `promise <void>`.
const PROMISE: u32 = 264;
const NOTHING: i32 = -1;
const STARTED: i32 = -3;

#[test]
fn a_core_knows_when_its_modules_are_initialized() {
    let _core = Core::start();
    assert_eq!(rt_core_next(), NOTHING);
    started(|| panic!("nothing waits"));
    assert_eq!(rt_core_next(), STARTED);
    assert_eq!(rt_core_next(), NOTHING, "it is told once");
}

#[test]
fn what_waits_for_the_other_cores_goes_on_when_the_modules_are_initialized() {
    let _core = Core::start();
    TypeInfo::register(PROMISE, 32, &[16, 24]);
    let promise = Heap::root(new_promise(PROMISE, Region::Heap).expect("memory"));
    // SAFETY: a pending promise without a value, which the root keeps.
    unsafe { rt_core_wait(promise.object().as_ptr()) };
    let has_run = Cell::new(false);
    lost(3, || has_run.set(true));
    assert!(has_run.get());
    // SAFETY: a promise of the heap, which the root keeps.
    assert_eq!(unsafe { promise.object().cast::<Promise>().as_ref() }.state, PromiseState::Fulfilled);
    started(|| panic!("nothing waits any more"));
    assert_eq!([rt_core_next(), rt_core_next(), rt_core_next()], [3, STARTED, NOTHING], "in the order they came");
}
