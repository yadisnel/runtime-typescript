//! The operations of a program about the request that it answers.

use std::any::Any;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked, Buffer};
use rt_abi::request_entry::{Exchange, Left, Received, rt_request_taken};
use rt_abi::turns::Owner;
use rt_std_http::limits::BodyLimits;
use rt_std_http::request::{MODULE, now, wait};
use rt_std_http::upload::{Takes, Upload};

const LIMIT: i64 = 0;
const HOLD: i64 = 1;
const RELEASE: i64 = 2;
const LEFT: i64 = 3;
const WATCH: i64 = 4;
const CORES: i64 = 5;
const BODY: i64 = 15;
const ALLOW: i64 = 16;
const DECODE: i64 = 17;
const SIZES: i64 = 18;
const HINT: i64 = 33;
const PART: i64 = 34;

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
fn a_program_tells_the_links_of_its_page() {
    let (exchange, id) = exchange();
    let links = vec!["</a.css>; rel=preload; as=style".to_owned()];
    let asked = Asked { texts: links.clone(), ..asked(HINT, &[id]) };
    assert_eq!(numbers(now(asked)), []);
    assert_eq!(exchange.take_hints(), links);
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
fn a_program_decodes_up_to_the_limits_of_its_server() {
    let gzip = |bytes: &[u8]| rt_deflate::gzip::compress(bytes, 6);
    let decode = |body: Vec<u8>, limit: i64| {
        let texts = vec!["gzip".to_owned()];
        now(Asked { operation: DECODE, numbers: vec![0, limit], texts, bytes: vec![body], ..Asked::default() })
    };
    assert_eq!(numbers(now(asked(SIZES, &[0]))), [1 << 20, 100, 10, 1 << 20]);
    assert_eq!(decode(gzip(b"hello"), 5).expect("an answer").texts, ["hello"]);
    assert_eq!(numbers(decode(gzip(b"hello"), 4)), [4, 413]);
    assert_eq!(numbers(decode(b"hello".to_vec(), 5)), [4, 400]);
    // Below zero it is the limit of the server.
    assert_eq!(numbers(decode(gzip(b"hello"), -1)), [1, 5]);
    BodyLimits { body: 4, parts: 3, files: 2, part: u64::MAX }.enter();
    assert_eq!(numbers(decode(gzip(b"hello"), -1)), [4, 413]);
    assert_eq!(numbers(now(asked(SIZES, &[0]))), [4, 3, 2, i64::MAX]);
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
fn a_program_gets_the_body_of_its_request_as_it_came() {
    for (body, kind) in [(&b""[..], 0), ("a\u{f1}o".as_bytes(), 1), (b"\xff\0", 2)] {
        let exchange = Exchange::new(Received { body: body.to_vec(), ..Received::default() }, Owner::request());
        exchange.offer();
        let id = rt_request_taken();
        let mut given = now(asked(BODY, &[id])).expect("an answer");
        assert_eq!(given.numbers, [kind, i64::try_from(body.len()).expect("a length")]);
        let bytes = match (given.texts.pop(), given.bytes.pop()) {
            (Some(text), None) => text.into_bytes(),
            (None, Some(Buffer::Outside(bytes))) => bytes,
            (None, None) => Vec::new(),
            other => panic!("one body: {other:?}"),
        };
        assert_eq!(bytes, body);
        assert_eq!(numbers(now(asked(BODY, &[id]))), [0, 0], "it is given once");
    }
}

#[test]
fn a_body_past_its_limit_waits_for_the_program() {
    for (arrived, kind, length) in [(Ok(b"abc".to_vec()), 1, 3), (Err(413), 4, 413)] {
        let exchange = Exchange::new(Received { is_large: true, ..Received::default() }, Owner::request());
        exchange.offer();
        let (id, upload) = (rt_request_taken(), Rc::new(Upload::default()));
        exchange.keep(Rc::clone(&upload) as Rc<dyn Any>);
        assert_eq!(numbers(now(asked(BODY, &[id]))), [3, 0]);
        let mut context = Context::from_waker(Waker::noop());
        let mut taken = pin!(wait(asked(ALLOW, &[id, 9])));
        assert!(taken.as_mut().poll(&mut context).is_pending());
        assert_eq!(upload.poll_allowed(&context), Poll::Ready(Takes::Whole(9)));
        upload.give(arrived);
        let Poll::Ready(given) = taken.as_mut().poll(&mut context) else { panic!("it has come") };
        assert_eq!(numbers(given), [kind, length]);
    }
    let Poll::Ready(given) = pin!(wait(asked(ALLOW, &[0, 9]))).poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("there is nothing to wait for")
    };
    assert_eq!(numbers(given), [4, 400]);
}

#[test]
fn the_parts_of_a_body_past_its_limit_come_to_the_program() {
    let exchange = Exchange::new(Received { is_large: true, ..Received::default() }, Owner::request());
    exchange.offer();
    let (id, upload) = (rt_request_taken(), Rc::new(Upload::default()));
    exchange.keep(Rc::clone(&upload) as Rc<dyn Any>);
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(wait(asked(PART, &[id, 9])));
    assert!(first.as_mut().poll(&mut context).is_pending());
    assert_eq!(upload.poll_allowed(&context), Poll::Ready(Takes::Parts(9)));
    upload.give_part(b"abc".to_vec());
    let Poll::Ready(given) = first.as_mut().poll(&mut context) else { panic!("it has come") };
    let given = given.expect("an answer");
    assert!(matches!(&given.bytes[..], [Buffer::Outside(bytes)] if bytes == b"abc"), "{given:?}");
    let mut next = |numbers_of_part: [i64; 2]| {
        let Poll::Ready(given) = pin!(wait(asked(PART, &[id, 9]))).poll(&mut context) else { panic!("it has come") };
        assert_eq!(numbers(given), numbers_of_part);
    };
    upload.give(Ok(b"de".to_vec()));
    next([2, 2]);
    next([2, 0]);
    let Poll::Ready(given) = pin!(wait(asked(PART, &[0, 9]))).poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("there is nothing to wait for")
    };
    assert_eq!(numbers(given), [4, 400]);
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
