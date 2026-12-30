//! The steps of the life of the process as the program waits for them (054 FR-002, FR-005).

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{
    self, rt_call_end, rt_call_failed, rt_call_new, rt_call_now, rt_call_number, rt_call_put_number, rt_call_put_text,
    rt_call_start,
};
use rt_abi::entry::{rt_promise_new, rt_string_from_utf8};
use rt_abi::lifecycle::{Migrations, Step, begin, configure, ended, rt_lifecycle_module};
use rt_gc::TypeInfo;

use crate::common::Core;

const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 312;
const WAIT: i64 = 0;
const DONE: i64 = 1;

fn start_steps() -> Core {
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

fn call(operation: i64, step: i64) -> i64 {
    // SAFETY: the address of the module.
    let id = unsafe { rt_call_new(rt_lifecycle_module(), operation) };
    rt_call_put_number(id, step);
    id
}

fn started(operation: i64, step: i64) -> i64 {
    let id = call(operation, step);
    // SAFETY: a promise without a value; nothing collects before the call keeps it.
    unsafe { rt_call_start(rt_promise_new(VOID_PROMISE, HEAP), id) };
    id
}

fn done(step: i64, errors: &[&str]) {
    let id = call(DONE, step);
    for error in errors {
        // SAFETY: a live string, which the call copies.
        unsafe { rt_call_put_text(id, rt_string_from_utf8(error.as_ptr(), error.len(), HEAP)) };
    }
    rt_call_now(id);
    assert_eq!(rt_call_failed(id), 0);
    rt_call_end(id);
}

fn poll(step: Step) -> Poll<Vec<String>> {
    pin!(ended(step)).poll(&mut Context::from_waker(Waker::noop()))
}

#[test]
fn the_hooks_of_a_step_run_when_it_comes() {
    let _core = start_steps();
    assert!(!begin(Step::Start, 0), "nobody waits");
    assert_eq!(poll(Step::Start), Poll::Ready(vec![]));
    let (first, reload) = (started(WAIT, 0), started(WAIT, 2));
    assert!(calls::is_idle(), "a program that waits for a step may end");
    assert!(begin(Step::Start, 3));
    assert_eq!((rt_call_failed(first), rt_call_number(first, 0)), (0, 3));
    assert_eq!(poll(Step::Start), Poll::Pending);
    assert!(!begin(Step::Start, 3), "it came already");
    rt_call_end(reload);
}

#[test]
fn the_errors_of_the_hooks_are_given_once() {
    let _core = start_steps();
    for round in ["a", "b"] {
        let id = started(WAIT, 2);
        assert!(begin(Step::Reload, 0));
        rt_call_end(id);
        assert_eq!(poll(Step::Reload), Poll::Pending);
        done(2, &[round, "c"]);
        assert_eq!(poll(Step::Reload), Poll::Ready(vec![round.to_owned(), "c".to_owned()]));
        assert_eq!(poll(Step::Reload), Poll::Ready(vec![]));
    }
    assert!(!begin(Step::Stop, 0));
}

#[test]
fn a_server_is_configured_before_it_starts() {
    let _core = start_steps();
    let (first, start) = (started(WAIT, 3), started(WAIT, 0));
    assert!(configure(1, Migrations::IfAny));
    assert_eq!((rt_call_number(first, 0), rt_call_number(first, 1)), (1, 2));
    assert_eq!(poll(Step::Start), Poll::Ready(vec![]));
    done(3, &["wrong"]);
    assert_eq!(poll(Step::Configure), Poll::Ready(vec!["wrong".to_owned()]));
    rt_call_end(first);
    rt_call_end(start);
}

#[test]
fn what_is_not_a_step_fails() {
    let _core = start_steps();
    for (operation, step) in [(WAIT, 4), (WAIT, -1), (DONE, 0)] {
        let id = started(operation, step);
        assert_eq!(rt_call_failed(id), 1, "{operation} {step}");
        rt_call_end(id);
    }
    for (operation, step) in [(DONE, 4), (WAIT, 0)] {
        let id = call(operation, step);
        rt_call_now(id);
        assert_eq!(rt_call_failed(id), 1, "{operation} {step}");
        rt_call_end(id);
    }
}
