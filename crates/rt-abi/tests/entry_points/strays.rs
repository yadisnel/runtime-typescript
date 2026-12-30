//! The errors of the promises that nobody awaits, for a program that asks for them (053 FR-009).

use std::ptr::NonNull;

use rt_abi::calls::{
    self, Answer, Asked, AtEnd, Ended, Module, rt_call_end, rt_call_failed, rt_call_new, rt_call_start, rt_call_text,
};
use rt_abi::entry::rt_promise_new;
use rt_abi::request_entry::{Exchange, Received, set_route};
use rt_abi::stray::{MOST, listen, tell};
use rt_abi::string_object::bytes;
use rt_abi::turns::Owner;
use rt_gc::TypeInfo;

use crate::common::Core;

const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 313;

static MODULE: Module = Module { start: |asked| listen(asked.id), now, stop: || {}, at_end: AtEnd::stops };

fn now(_: Asked) -> Ended {
    Err(Answer::default())
}

fn start() -> Core {
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

/// Asks for the next error.
fn ask() -> i64 {
    // SAFETY: the address of the module, and a promise without a value, which the call keeps.
    unsafe {
        let id = rt_call_new(MODULE.address(), 0);
        rt_call_start(rt_promise_new(VOID_PROMISE, HEAP), id);
        id
    }
}

/// The texts of the answer of the call `id`, which it ends; empty while it waits.
fn told(id: i64) -> [String; 6] {
    assert_eq!(rt_call_failed(id), 0);
    let texts = [0, 1, 2, 3, 4, 5].map(|place| {
        // SAFETY: the text is live until the next call.
        let text = unsafe { bytes(NonNull::new(rt_call_text(id, place, HEAP)).expect("a string")) };
        String::from_utf8(text.to_vec()).expect("a text")
    });
    rt_call_end(id);
    texts
}

#[test]
fn an_error_comes_with_its_request() {
    let _core = start();
    let owner = Owner::request();
    let received = Received {
        method: "PUT".to_owned(),
        url: "http://a/users/1".to_owned(),
        address: "192.0.2.1".to_owned(),
        headers: vec![("traceparent".to_owned(), "00-5b8efff798038103d269b633813fc60c-eee19b7ec3c1b174-01".to_owned())],
        ..Received::default()
    };
    let exchange = Exchange::new(received, owner);
    exchange.offer();
    set_route(rt_abi::request_entry::rt_request_taken(), "/users/:id".to_owned());
    tell(owner, "Error: before");
    let id = ask();
    assert!(calls::is_idle(), "a program that waits for an error may end");
    tell(owner, "Error: no");
    let facts = ["PUT", "http://a/users/1", "192.0.2.1", "/users/:id", "5b8efff798038103d269b633813fc60c"];
    let [stack, request @ ..] = told(id);
    assert_eq!((stack.as_str(), request), ("Error: no", facts.map(str::to_owned)), "nobody asked for the first one");
    drop(exchange);
    tell(owner, "Error: late");
    assert_eq!(told(ask()), ["Error: late", "", "", "", "", ""], "its request is forgotten");
}

#[test]
fn the_errors_wait_for_the_program_up_to_a_limit() {
    let _core = start();
    let first = ask();
    for number in 0..MOST + 5 {
        tell(Owner::CORE, &number.to_string());
    }
    assert_eq!(told(first)[0], "0");
    for number in 1..=MOST {
        assert_eq!(told(ask())[0], number.to_string());
    }
    let last = ask();
    tell(Owner::CORE, "after");
    assert_eq!(told(last)[0], "after", "those that found the queue full are lost");
}
