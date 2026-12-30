//! The requests that the server gives to the program (010 T044).

use std::pin::pin;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use crate::common::Core;
use rt_abi::entry::{rt_string_from_utf8, rt_string_split};
use rt_abi::request_entry::{
    Exchange, Failure, Left, Logged, Note, Received, Reply, end_of, hint, hold, left, left_now, release,
    rt_request_answer, rt_request_fail, rt_request_has_body, rt_request_headers, rt_request_part, rt_request_taken,
    set_limit, set_logged, set_route, take_body,
};
use rt_abi::string_object::bytes;
use rt_abi::turns::Owner;

const HEAP: u8 = 0;
const METHOD: i64 = 0;
const URL: i64 = 1;
const ADDRESS: i64 = 3;
/// The number of no part.
const OTHER: i64 = 2;
const NONCE: i64 = 4;
const TRACE: i64 = 5;

/// Counts how many times it is woken.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn string(text: &[u8]) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(NonNull::new(string).expect("a string")) }.to_vec()).expect("a text")
}

fn part(id: i64, part: i64) -> String {
    // SAFETY: any number is a request, which may have ended.
    text(unsafe { rt_request_part(id, part, HEAP) })
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

fn exchange(url: &str, body: &[u8]) -> (Exchange, i64) {
    exchange_of(Owner::request(), url, body)
}

fn exchange_of(owner: Owner, url: &str, body: &[u8]) -> (Exchange, i64) {
    let headers = pairs(&[("host", "a")]);
    let address = "192.0.2.1".to_owned();
    let received = Received {
        method: "PUT".to_owned(),
        url: url.to_owned(),
        address,
        headers,
        body: body.to_vec(),
        is_large: false,
    };
    let exchange = Exchange::new(received, owner);
    exchange.offer();
    (exchange, rt_request_taken())
}

/// An array of the strings that `texts` has between bars.
fn list(texts: &[u8]) -> *mut u8 {
    // SAFETY: live strings.
    unsafe { rt_string_split(string(texts), string(b"|"), i64::MAX, HEAP) }
}

fn answer(id: i64, body: &str) {
    // SAFETY: live strings and an array of strings.
    unsafe {
        rt_request_answer(id, 201, string(b"Made"), list(b"x-a|1|x-b|2"), string(body.as_bytes()));
    }
}

/// The reply that is there now.
fn reply(exchange: &Exchange, waker: &Waker) -> Poll<Result<Reply, Failure>> {
    pin!(exchange.reply()).poll(&mut Context::from_waker(waker))
}

#[test]
fn the_program_reads_the_request_it_was_given() {
    let _core = Core::start();
    let (_first, a) = exchange("http://a/1", b"");
    let (_second, b) = exchange("http://a/2", b"\xffhi");
    assert_eq!([a, b].map(|id| part(id, URL)), ["http://a/1", "http://a/2"]);
    assert_eq!(part(a, METHOD), "PUT");
    assert_eq!(part(a, ADDRESS), "192.0.2.1");
    assert_eq!([a, b].map(|id| rt_request_has_body(id)), [0, 1]);
    // SAFETY: a live array of strings.
    let joined = unsafe { rt_abi::entry::rt_string_join(rt_request_headers(a, HEAP), string(b"|"), HEAP) };
    assert_eq!(text(joined), "host|a");
    assert_eq!(part(b, OTHER), "");
    assert_eq!(take_body(b), b"\xffhi");
    assert_eq!((take_body(b), rt_request_has_body(b)), (Vec::new(), 0), "the body is given once");
    let large = Exchange::new(Received { is_large: true, ..Received::default() }, Owner::request());
    large.offer();
    assert_eq!(rt_request_has_body(rt_request_taken()), 1, "it is on its way");
}

#[test]
fn a_request_has_a_nonce_when_the_program_asks_for_it() {
    let _core = Core::start();
    let (first, a) = exchange("http://a/1", b"");
    let (second, b) = exchange("http://a/2", b"");
    let nonce = part(a, NONCE);
    assert_eq!(nonce.len(), 22, "16 bytes in base64: {nonce}");
    assert_eq!(part(a, NONCE), nonce, "it is of the request");
    assert_ne!(part(b, NONCE), nonce);
    assert_eq!(first.nonce(), Some(nonce));
    drop(second);
    assert_eq!(part(b, NONCE), "", "the request has ended");
    assert_eq!(exchange("http://a/3", b"").0.nonce(), None);
}

#[test]
fn a_request_belongs_to_the_trace_of_its_header_or_to_a_new_one() {
    const TOLD: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
    let _core = Core::start();
    let headers = pairs(&[("traceparent", &format!("00-{TOLD}-00f067aa0ba902b7-01"))]);
    let first = Exchange::new(Received { headers, ..Received::default() }, Owner::request());
    first.offer();
    assert_eq!((part(rt_request_taken(), TRACE), first.trace()), (TOLD.to_owned(), TOLD.to_owned()));
    let (second, b) = exchange("http://a/2", b"");
    let own = part(b, TRACE);
    assert!(own.len() == TOLD.len() && own != TOLD, "{own}");
    assert_eq!((second.trace(), part(b, TRACE)), (own.clone(), own), "it is of the request");
    drop(second);
    assert_eq!(part(b, TRACE), "", "the request has ended");
}

#[test]
fn the_program_says_the_route_of_a_request_and_whether_it_has_a_line() {
    let _core = Core::start();
    let (exchange, id) = exchange("http://a/1", b"");
    assert_eq!(exchange.note(), Note { route: None, logged: Logged::Usual });
    set_route(id, "/:n".to_owned());
    set_logged(id, Logged::At(3));
    assert_eq!(exchange.note(), Note { route: Some("/:n".to_owned()), logged: Logged::At(3) });
    set_logged(id, Logged::Never);
    assert_eq!(exchange.note().logged, Logged::Never);
}

#[test]
fn the_server_takes_the_links_of_a_page_once() {
    let _core = Core::start();
    let (exchange, id) = exchange("http://a/1", b"");
    hint(id, vec!["</a>".to_owned()]);
    hint(id, vec!["</b>".to_owned()]);
    hint(id + 1, vec!["</c>".to_owned()]);
    assert_eq!(exchange.take_hints(), ["</a>", "</b>"]);
    assert_eq!(exchange.take_hints(), Vec::<String>::new());
}

#[test]
fn the_reply_wakes_the_server() {
    let _core = Core::start();
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let (exchange, id) = exchange("http://a/", b"");
    assert_eq!(reply(&exchange, &waker), Poll::Pending);
    answer(id, "é");
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    // SAFETY: a live string.
    unsafe { rt_request_fail(id, 500, string(b""), list(b""), string(b"late")) };
    let headers = pairs(&[("x-a", "1"), ("x-b", "2")]);
    let made = Reply { status: 201, reason: "Made".to_owned(), headers, body: "é".as_bytes().to_vec() };
    assert_eq!(reply(&exchange, &waker), Poll::Ready(Ok(made)), "the first one is the reply");
}

#[test]
fn a_failure_has_what_the_client_and_the_log_read() {
    let _core = Core::start();
    let (exchange, id) = exchange("http://a/", b"");
    // SAFETY: a live string.
    unsafe { rt_request_fail(id, 409, string(b"taken"), list(b"x-a|1"), string(b"Error: taken")) };
    let headers = vec![("x-a".to_owned(), "1".to_owned())];
    let failure = Failure { status: 409, detail: "taken".to_owned(), headers, stack: "Error: taken".to_owned() };
    assert_eq!(reply(&exchange, Waker::noop()), Poll::Ready(Err(failure)));
}

#[test]
fn a_late_answer_is_of_no_other_request() {
    let _core = Core::start();
    let (gone, late) = exchange("http://a/1", b"x");
    drop(gone);
    let (next, id) = exchange("http://a/2", b"");
    assert_ne!(late, id);
    answer(late, "of the first");
    assert_eq!(reply(&next, Waker::noop()), Poll::Pending);
    assert_eq!((rt_request_has_body(late), part(late, URL).as_str()), (0, ""));
}

// covers 005/FR-015
#[test]
fn an_error_that_nothing_waits_for_ends_the_request_of_its_code() {
    let _core = Core::start();
    let (first, second) = (Owner::request(), Owner::request());
    let (one, _) = exchange_of(first, "http://a/1", b"");
    let (two, id) = exchange_of(second, "http://a/2", b"");
    let failure = || Failure::of_program("Error: no".to_owned());
    assert!(!end_of(Owner::CORE, failure()) && !end_of(Owner::request(), failure()));
    assert!(end_of(first, failure()));
    assert_eq!(reply(&one, Waker::noop()), Poll::Ready(Err(failure())));
    assert_eq!(reply(&two, Waker::noop()), Poll::Pending);
    answer(id, "");
    assert!(!end_of(second, failure()), "it has its reply");
    assert!(matches!(reply(&two, Waker::noop()), Poll::Ready(Ok(_))));
    assert!(!end_of(second, failure()), "the server has taken its reply");
}

/// Whether `future` has ended, asked once.
fn has_ended(future: std::pin::Pin<&mut impl Future>, waker: &Waker) -> bool {
    future.poll(&mut Context::from_waker(waker)).is_ready()
}

#[test]
fn a_request_goes_on_until_its_work_ends() {
    let _core = Core::start();
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let (exchange, id) = exchange("http://a/", b"");
    let mut over = pin!(exchange.over());
    hold(id);
    hold(id);
    assert!(!has_ended(over.as_mut(), &waker));
    answer(id, "");
    assert!(reply(&exchange, Waker::noop()).is_ready(), "the reply does not wait for the work");
    release(id);
    assert!(!has_ended(over.as_mut(), &waker), "there is another work");
    release(id);
    assert!(has_ended(over.as_mut(), &waker));
    assert_eq!(count.0.load(Ordering::Relaxed), 2, "the reply and the last work: the first one woke nobody new");
    release(id);
    hold(id + 1);
}

#[test]
fn the_program_gives_a_request_its_time() {
    let _core = Core::start();
    let count = Arc::new(Count::default());
    let waker = Waker::from(Arc::clone(&count));
    let (exchange, id) = exchange("http://a/", b"");
    assert_eq!(exchange.limit_ms(), None);
    assert!(reply(&exchange, &waker).is_pending());
    set_limit(id, 40);
    assert_eq!(count.0.load(Ordering::Relaxed), 1, "who waits looks at the time again");
    assert_eq!(exchange.limit_ms(), Some(40));
    set_limit(id + 1, 50);
    assert_eq!(exchange.limit_ms(), Some(40));
}

#[test]
fn the_program_knows_why_nobody_waits() {
    let _core = Core::start();
    let (exchange, id) = exchange("http://a/", b"");
    let mut told = pin!(exchange.told());
    {
        let (mut first, mut second) = (pin!(left(id)), Box::pin(left(id)));
        assert!(!has_ended(first.as_mut(), Waker::noop()) && !has_ended(second.as_mut(), Waker::noop()));
        assert_eq!(left_now(id), None);
        drop(second);
        let count = Arc::new(Count::default());
        assert!(reply(&exchange, &Waker::from(Arc::clone(&count))).is_pending());
        exchange.leave(Left::Time);
        assert!(reply(&exchange, &Waker::from(Arc::clone(&count))).is_pending());
        exchange.leave(Left::Client);
        assert_eq!(count.0.load(Ordering::Relaxed), 1, "the second reason changes nothing");
        assert!(!has_ended(told.as_mut(), Waker::noop()), "one does not know it yet");
        assert_eq!(first.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(Some(Left::Time)));
    }
    assert!(has_ended(told.as_mut(), Waker::noop()));
    assert_eq!(left_now(id), Some(Left::Time), "the first reason counts");
    let mut late = pin!(left(id));
    assert!(has_ended(late.as_mut(), Waker::noop()), "who asks later has it at once");
}

#[test]
fn nobody_waits_for_the_request_that_the_server_forgot() {
    let _core = Core::start();
    let (exchange, id) = exchange("http://a/", b"");
    let mut watch = pin!(left(id));
    assert!(!has_ended(watch.as_mut(), Waker::noop()));
    drop(exchange);
    assert_eq!(watch.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(None));
    assert_eq!(left_now(id), None);
}

#[test]
fn the_server_refuses_a_request() {
    let _core = Core::start();
    let (exchange, _) = exchange("http://a/", b"");
    exchange.refuse(503);
    let failure = Failure { status: 503, ..Failure::of_program(String::new()) };
    assert_eq!(reply(&exchange, Waker::noop()), Poll::Ready(Err(failure)));
}
