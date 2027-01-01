//! The server side of a `WebSocket`: what the program asks for, against a client of the crate.

use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked};
use rt_abi::request_entry::{Exchange, Received, Reply, end, rt_request_taken};
use rt_abi::turns::Owner;
use rt_std_http::accepted::{Accepted, Options, PING_MS};
use rt_std_http::client::socket::{End, Message};
use rt_std_http::request::{now, wait};
use rt_std_http::ws::{Conn, Event, MAX_MESSAGE, SendError, Settings, Side, close};

const UPGRADE: i64 = 25;
const OPEN: i64 = 26;
const NEXT: i64 = 27;
const SEND: i64 = 28;
const CLOSE: i64 = 29;
const PING: i64 = 30;
const BUFFERED: i64 = 31;
const FINISH: i64 = 32;

const HANDSHAKE: [&str; 10] = [
    "upgrade",
    "websocket",
    "connection",
    "Upgrade",
    "sec-websocket-version",
    "13",
    "sec-websocket-key",
    "dGhlIHNhbXBsZSBub25jZQ==",
    "sec-websocket-protocol",
    "chat, other",
];

fn client() -> Conn {
    Conn::new(Settings { side: Side::Client(|| [1, 2, 3, 4]), compress: None, max_message: MAX_MESSAGE })
}

fn accepted(max_buffered: usize, idle_ms: Option<u64>) -> Accepted {
    let settings = Settings { side: Side::Server, compress: None, max_message: 100 };
    Accepted::new(0, settings, Options { max_buffered, idle_ms })
}

fn next(accepted: &Accepted) -> Poll<Result<Message, End>> {
    pin!(accepted.next()).poll(&mut Context::from_waker(Waker::noop()))
}

/// What the client reads of what waits for it, as if the socket had taken it.
fn read(accepted: &Accepted, client: &mut Conn) -> Vec<Event> {
    let output = accepted.take_output();
    accepted.written();
    client.feed(&output)
}

fn over(code: u16, reason: &str) -> Poll<Result<Message, End>> {
    Poll::Ready(Err(End { code, reason: reason.to_owned() }))
}

#[test]
fn the_messages_go_both_ways_and_come_before_the_end() {
    let (accepted, mut client) = (accepted(1_000, None), client());
    assert!(next(&accepted).is_pending());
    accepted.send(&Message::Text("hi".to_owned()));
    accepted.send(&Message::Binary(vec![0, 255]));
    assert_eq!(accepted.buffered(), 8);
    assert_eq!(read(&accepted, &mut client), [Event::Text("hi".to_owned()), Event::Binary(vec![0, 255])]);
    assert_eq!(accepted.buffered(), 0);
    client.send_text("a").expect("open");
    client.send_binary(b"b").expect("open");
    client.close(Some(3_000), "bye").expect("a right end");
    accepted.receive(&client.take_output(), 5);
    assert_eq!(next(&accepted), Poll::Ready(Ok(Message::Text("a".to_owned()))));
    assert_eq!(next(&accepted), Poll::Ready(Ok(Message::Binary(b"b".to_vec()))));
    assert_eq!(next(&accepted), over(3_000, "bye"));
    assert!(accepted.is_over());
    // Nobody gets it, and it is no error.
    accepted.send(&Message::Text("late".to_owned()));
    assert_eq!(accepted.ping(b""), Ok(()));
}

#[test]
fn a_client_that_takes_nothing_ends_the_web_socket() {
    let (accepted, mut client) = (accepted(100, None), client());
    accepted.send(&Message::Binary(vec![1; 60]));
    let first = accepted.take_output();
    accepted.send(&Message::Binary(vec![2; 60]));
    accepted.send(&Message::Binary(vec![3; 60]));
    accepted.written();
    assert_eq!(client.feed(&first), [Event::Binary(vec![1; 60])]);
    let code = close::TOO_BIG;
    let reason = "the client does not take its messages".to_owned();
    assert_eq!(read(&accepted, &mut client), [Event::Binary(vec![2; 60]), Event::Close { code, reason }]);
}

#[test]
fn a_client_that_reads_no_answer_to_its_pings_ends_the_web_socket() {
    let (accepted, mut client) = (accepted(100, None), client());
    for _ in 0..3 {
        client.ping(&[1; 60]).expect("open");
    }
    accepted.receive(&client.take_output(), 0);
    let output = accepted.take_output();
    let events = client.feed(&output);
    assert!(matches!(events.last(), Some(Event::Close { code: close::TOO_BIG, .. })), "{events:?}");
}

#[test]
fn a_message_over_the_limit_ends_the_web_socket() {
    let (accepted, mut client) = (accepted(1_000, None), client());
    client.send_binary(&[1; 101]).expect("open");
    accepted.receive(&client.take_output(), 0);
    assert_eq!(next(&accepted), over(close::TOO_BIG, "a message over the limit"));
    assert!(accepted.is_over());
}

#[test]
fn the_connection_reads_no_more_than_the_program() {
    let (accepted, mut client) = (accepted(1_000, None), client());
    for _ in 0..64 {
        client.send_text("x").expect("open");
    }
    accepted.receive(&client.take_output(), 0);
    assert!(!accepted.has_room());
    // Nobody reads what the client answers, so the time does not count.
    assert_eq!(accepted.tick(10 * PING_MS), 11 * PING_MS);
    assert!(next(&accepted).is_ready());
    assert!(accepted.has_room());
}

#[test]
fn a_client_that_answers_no_ping_has_gone() {
    let (accepted, mut client) = (accepted(1_000, None), client());
    assert_eq!(accepted.tick(0), PING_MS);
    assert_eq!(accepted.tick(PING_MS), 2 * PING_MS);
    assert_eq!(read(&accepted, &mut client), [Event::Ping(Vec::new())]);
    accepted.receive(&client.take_output(), PING_MS + 1);
    assert_eq!(accepted.tick(PING_MS + 1), 2 * PING_MS + 1);
    assert_eq!(accepted.tick(2 * PING_MS + 1), 3 * PING_MS + 1);
    assert!(!accepted.is_over());
    accepted.tick(3 * PING_MS + 1);
    assert!(accepted.is_over());
    assert_eq!(next(&accepted), over(close::ABNORMAL, ""));
}

#[test]
fn an_idle_client_is_told_so() {
    let (accepted, mut client) = (accepted(1_000, Some(500)), client());
    assert_eq!(accepted.tick(0), 500);
    client.send_text("a").expect("open");
    accepted.receive(&client.take_output(), 100);
    assert_eq!(accepted.tick(500), 600);
    accepted.tick(600);
    let events = read(&accepted, &mut client);
    assert!(matches!(events[..], [Event::Close { code: close::NORMAL, .. }]), "{events:?}");
}

#[test]
fn a_server_that_ends_waits_for_the_end_of_its_client() {
    let (accepted, mut client) = (accepted(1_000, None), client());
    accepted.tick(0);
    accepted.go_away();
    accepted.go_away();
    assert_eq!(accepted.tick(1), u64::MAX, "the client has not read the end");
    let events = read(&accepted, &mut client);
    assert_eq!(events, [Event::Close { code: close::GOING_AWAY, reason: "the server is ending".to_owned() }]);
    assert_eq!(accepted.tick(2), 5_002);
    assert!(!accepted.is_over());
    accepted.tick(5_002);
    assert_eq!(next(&accepted), over(close::ABNORMAL, ""));
}

#[test]
fn a_wrong_end_changes_nothing() {
    let accepted = accepted(1_000, None);
    assert_eq!(accepted.close(Some(1_005), ""), Err(SendError::Code));
    assert_eq!(accepted.close(Some(3_000), &"x".repeat(124)), Err(SendError::TooLong));
    assert_eq!(accepted.ping(&[0; 126]), Err(SendError::TooLong));
    assert_eq!(accepted.buffered(), 0);
}

fn asked(operation: i64, numbers: &[i64], texts: &[&str], bytes: &[u8]) -> Asked {
    let texts = texts.iter().map(ToString::to_string).collect();
    Asked { operation, numbers: numbers.to_vec(), texts, bytes: vec![bytes.to_vec()], ..Asked::default() }
}

fn upgrade(id: i64, method: &str, changed: Option<(&str, &str)>) -> Answer {
    let mut headers = HANDSHAKE;
    if let Some((name, value)) = changed {
        let at = headers.iter().position(|text| *text == name).expect("a header");
        headers[at + 1] = value;
    }
    let texts = [&[method, "chat"][..], &headers].concat();
    now(asked(UPGRADE, &[id, 100, 1_000, -1, 0, 1], &texts, b"")).expect("an answer")
}

#[test]
fn a_handshake_says_what_goes_to_the_client() {
    let answer = upgrade(0, "GET", None);
    assert_eq!(answer.numbers, [101, -1], "no server knows the request");
    let accept = ["Sec-WebSocket-Accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=", "Sec-WebSocket-Protocol", "chat"];
    assert_eq!(answer.texts, [&["chat", "Upgrade", "websocket", "Connection", "Upgrade"][..], &accept].concat());
    let cases = [
        ("GET", Some(("upgrade", "h2c")), 426, &["Upgrade", "websocket"][..]),
        ("POST", None, 426, &["Upgrade", "websocket"]),
        ("GET", Some(("sec-websocket-version", "8")), 426, &["Upgrade", "websocket", "Sec-WebSocket-Version", "13"]),
        ("GET", Some(("sec-websocket-key", "x")), 400, &[]),
    ];
    for (method, changed, status, headers) in cases {
        let answer = upgrade(0, method, changed);
        assert_eq!(answer.numbers, [status, -1]);
        assert_eq!(answer.texts[1..], *headers);
    }
}

#[test]
fn the_operations_reach_the_web_socket_of_a_request() {
    let exchange = Exchange::new(Received::default(), Owner::request());
    exchange.offer();
    let id = rt_request_taken();
    let place = upgrade(id, "GET", None).numbers[1];
    let accepted: Rc<Accepted> = exchange.kept(usize::try_from(place).expect("a place")).expect("it is there");
    let run = |operation, numbers: &[i64], texts: &[&str], bytes: &[u8]| {
        now(asked(operation, &[&[id, place], numbers].concat(), texts, bytes))
    };
    let is_over = || pin!(exchange.over()).poll(&mut Context::from_waker(Waker::noop())).is_ready();
    run(OPEN, &[], &[], b"").expect("it opens");
    end(id, Ok(Reply::default()));
    assert!(!is_over());
    run(SEND, &[1], &["hé"], b"").expect("it goes");
    run(SEND, &[0], &[], b"\xff").expect("it goes");
    assert_eq!(run(BUFFERED, &[], &[], b"").expect("a number").numbers, [8]);
    assert!(run(PING, &[], &[], &[0; 126]).is_err());
    let failure = run(CLOSE, &[1_005], &[""], b"").expect_err("a wrong code");
    assert_eq!(failure.texts.len(), 1);

    let mut client = client();
    client.send_text("a").expect("open");
    client.send_binary(b"bc").expect("open");
    accepted.receive(&client.take_output(), 0);
    let next = || {
        let asked = asked(NEXT, &[id, place], &[], b"");
        match pin!(wait(asked)).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(ended) => ended.expect("an answer"),
            Poll::Pending => panic!("nothing comes"),
        }
    };
    let text = next();
    assert_eq!((&text.numbers[..], &text.texts[..]), (&[0][..], &["a".to_owned()][..]));
    assert_eq!(next().numbers, [1, 2]);
    accepted.lose();
    assert_eq!(next().numbers, [2, 1_006]);
    run(FINISH, &[], &[], b"").expect("it ends");
    assert!(is_over());
    drop(exchange);
    assert_eq!(next().numbers, [2, 1_006], "the server has forgotten the request");
    assert!(now(asked(i64::MAX, &[id], &[], b"")).is_err(), "there is no such operation");
}
