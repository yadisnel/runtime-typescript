//! The commands of a connection and their replies.

use rt_std_redis::pipeline::{Event, Login, Lost, Pipeline, Subscription};
use rt_std_redis::resp3::{Error, Value};

use crate::text;

fn next(pipeline: &mut Pipeline<u32>) -> Option<Event<u32>> {
    pipeline.next_event().expect("an event")
}

#[test]
fn the_commands_of_a_tick_go_together_and_the_replies_come_in_order() {
    let mut pipeline = Pipeline::default();
    assert!(pipeline.add(&[b"GET", b"a"], 1));
    assert!(!pipeline.add(&[b"GET", b"b"], 2));
    assert_eq!(pipeline.take_output(), b"*2\r\n$3\r\nGET\r\n$1\r\na\r\n*2\r\n$3\r\nGET\r\n$1\r\nb\r\n");
    assert_eq!(pipeline.take_output(), b"");
    assert!(pipeline.add(&[b"PING"], 3), "the next tick");
    pipeline.feed(b"$1\r\nA\r\n>2\r\n+invalidate\r\n_\r\n-ERR");
    assert_eq!(next(&mut pipeline), Some(Event::Reply(1, text("A"))));
    assert_eq!(next(&mut pipeline), Some(Event::Push(vec![text("invalidate"), Value::Null])));
    assert_eq!(next(&mut pipeline), None);
    assert_eq!(pipeline.waiting(), 2);
    pipeline.feed(b" no\r\n");
    assert!(matches!(next(&mut pipeline), Some(Event::Reply(2, Value::Error(error))) if error.message == "ERR no"));
}

#[test]
fn a_reply_before_its_command_leaves_is_an_error() {
    let mut pipeline = Pipeline::default();
    pipeline.add(&[b"PING"], 1);
    pipeline.feed(b"+PONG\r\n");
    assert_eq!(pipeline.next_event(), Err(Error::Unasked));
    let mut pipeline: Pipeline<u32> = Pipeline::default();
    pipeline.feed(b"?\r\n");
    assert_eq!(pipeline.next_event(), Err(Error::Malformed));
}

#[test]
fn a_subscription_ends_with_the_confirmation_of_its_last_channel() {
    let mut pipeline = Pipeline::default();
    assert_eq!(pipeline.subscribe(Subscription::Subscribe, &[b"a", b"b"], 1), Ok(true));
    pipeline.add(&[b"PING"], 2);
    let confirm = |kind: &str| format!(">3\r\n${}\r\n{kind}\r\n+x\r\n:1\r\n", kind.len());
    // Before the command leaves, a confirmation is of nobody.
    pipeline.feed(confirm("subscribe").as_bytes());
    assert!(matches!(next(&mut pipeline), Some(Event::Push(_))));
    assert_eq!(pipeline.take_output(), b"*3\r\n$9\r\nsubscribe\r\n$1\r\na\r\n$1\r\nb\r\n*1\r\n$4\r\nPING\r\n");
    pipeline.feed(confirm("subscribe").as_bytes());
    pipeline.feed(b">3\r\n+message\r\n+a\r\n+hi\r\n");
    pipeline.feed(confirm("unsubscribe").as_bytes());
    pipeline.feed(confirm("subscribe").as_bytes());
    pipeline.feed(b"+PONG\r\n");
    assert_eq!(next(&mut pipeline), Some(Event::Push(vec![text("message"), text("a"), text("hi")])));
    assert!(matches!(next(&mut pipeline), Some(Event::Push(items)) if items[0] == text("unsubscribe")));
    assert_eq!(next(&mut pipeline), Some(Event::Reply(1, Value::Null)));
    assert_eq!(next(&mut pipeline), Some(Event::Reply(2, text("PONG"))));
    for (how, name) in [
        (Subscription::PatternSubscribe, "psubscribe"),
        (Subscription::Unsubscribe, "unsubscribe"),
        (Subscription::PatternUnsubscribe, "punsubscribe"),
    ] {
        assert_eq!(pipeline.subscribe(how, &[b"x"], 3), Ok(true));
        pipeline.take_output();
        pipeline.feed(confirm(name).as_bytes());
        assert_eq!(next(&mut pipeline), Some(Event::Reply(3, Value::Null)), "{name}");
    }
    assert_eq!(pipeline.subscribe(Subscription::Subscribe, &[], 4), Err(4));
}

#[test]
fn a_subscription_that_the_server_refuses_has_its_error() {
    let mut pipeline = Pipeline::default();
    pipeline.subscribe(Subscription::Subscribe, &[b"a"], 1).expect("a command");
    pipeline.take_output();
    pipeline.feed(b"-NOPERM no\r\n>0\r\n>1\r\n:1\r\n");
    assert!(matches!(next(&mut pipeline), Some(Event::Reply(1, Value::Error(error))) if error.code == "NOPERM"));
    assert_eq!(next(&mut pipeline), Some(Event::Push(vec![])));
    assert_eq!(next(&mut pipeline), Some(Event::Push(vec![Value::Integer(1)])));
}

#[test]
fn a_lost_connection_tells_the_commands_that_did_not_leave() {
    let mut pipeline = Pipeline::default();
    for reply in 1..=2 {
        pipeline.add(&[b"PING"], reply);
    }
    pipeline.take_output();
    pipeline.add(&[b"PING"], 3);
    pipeline.feed(b"+PONG\r\n");
    next(&mut pipeline);
    assert_eq!(pipeline.lost(), Lost { sent: vec![2], unsent: vec![3] });
}

#[test]
fn a_connection_starts_with_the_version_the_password_and_the_database() {
    let first = |login: Login<'_>| {
        let mut pipeline = Pipeline::default();
        login.add_to(&mut pipeline, || 0);
        let words = String::from_utf8(pipeline.take_output()).expect("text");
        let words = words.split("\r\n").filter(|word| !word.starts_with(['$', '*']) && !word.is_empty());
        (words.collect::<Vec<_>>().join(" "), pipeline.waiting())
    };
    assert_eq!(first(Login::default()), ("HELLO 3".into(), 1));
    let login = Login { username: None, password: Some("p"), database: 0 };
    assert_eq!(first(login), ("HELLO 3 AUTH default p".into(), 1));
    let login = Login { username: Some("me"), database: 7, ..login };
    assert_eq!(first(login), ("HELLO 3 AUTH me p SELECT 7".into(), 2));
    // The server says whether that user needs a password.
    let login = Login { username: Some("me"), ..Login::default() };
    assert_eq!(first(login), ("HELLO 3 AUTH me".into(), 1));
}
