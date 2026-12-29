//! The operations of a program about the request that it answers (033 FR-001).

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked};
use rt_abi::request_entry::{Exchange, Left, Received, rt_request_taken};
use rt_abi::turns::Owner;
use rt_std_http::request::{MODULE, now, wait};

const LIMIT: i64 = 0;
const HOLD: i64 = 1;
const RELEASE: i64 = 2;
const LEFT: i64 = 3;
const WATCH: i64 = 4;
const CORES: i64 = 5;

fn asked(operation: i64, numbers: &[i64]) -> Asked {
    Asked { operation, numbers: numbers.to_vec(), ..Asked::default() }
}

fn exchange() -> (Exchange, i64) {
    let exchange = Exchange::new(Received::default(), Owner::request());
    exchange.offer();
    (exchange, rt_request_taken())
}

fn numbers(answer: Result<Answer, Answer>) -> Vec<i64> {
    answer.expect("an answer").numbers
}

fn is_ready(future: impl Future) -> bool {
    pin!(future).poll(&mut Context::from_waker(Waker::noop())).is_ready()
}

#[test]
fn a_program_gives_its_request_a_time_and_a_work() {
    let (exchange, id) = exchange();
    assert_eq!(numbers(now(asked(LIMIT, &[id, 1_500]))), []);
    assert_eq!(exchange.limit_ms(), Some(1_500));
    exchange.refuse(500);
    assert_eq!(numbers(now(asked(HOLD, &[id]))), []);
    assert!(!is_ready(exchange.over()));
    assert_eq!(numbers(now(asked(RELEASE, &[id]))), []);
    assert!(is_ready(exchange.over()));
}

#[test]
fn a_program_asks_why_nobody_waits() {
    for (left, number) in [(Left::Client, 1), (Left::Time, 2)] {
        let (exchange, id) = exchange();
        let mut context = Context::from_waker(Waker::noop());
        let mut watched = pin!(wait(asked(WATCH, &[id])));
        assert!(watched.as_mut().poll(&mut context).is_pending());
        assert_eq!(numbers(now(asked(LEFT, &[id]))), [0]);
        exchange.leave(left);
        let Poll::Ready(given) = watched.as_mut().poll(&mut context) else { panic!("it knows") };
        assert_eq!(numbers(given), [number]);
        assert_eq!(numbers(now(asked(LEFT, &[id]))), [number]);
    }
}

#[test]
fn what_is_of_no_request_changes_nothing() {
    assert_eq!(numbers(now(asked(LEFT, &[0]))), [0]);
    for operation in [LIMIT, HOLD, RELEASE] {
        assert_eq!(numbers(now(asked(operation, &[0]))), []);
    }
    let Poll::Ready(given) = pin!(wait(asked(WATCH, &[0]))).poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("there is nothing to wait for")
    };
    assert_eq!(numbers(given), [0]);
}

#[test]
fn a_program_of_no_server_has_one_core() {
    assert_eq!(numbers(now(asked(CORES, &[0]))), [1]);
}

#[test]
fn an_operation_out_of_its_place_fails() {
    for operation in [WATCH, CORES + 1, -1] {
        assert!(now(asked(operation, &[1])).is_err());
    }
    let given = pin!(wait(asked(HOLD, &[1]))).poll(&mut Context::from_waker(Waker::noop()));
    assert!(matches!(given, Poll::Ready(Err(_))));
    (MODULE.start)(asked(WATCH, &[0]));
    (MODULE.stop)();
}
