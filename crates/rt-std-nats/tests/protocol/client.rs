//! A client and the bytes of its connection.

use rt_json_core::{Value, parse};
use rt_std_nats::client::{Client, Event, Login};
use rt_std_nats::proto::{Error, Info, Message};

const INFO: &str = "INFO {\"max_payload\":100,\"nonce\":\"abc\"}\r\n";

fn output(client: &mut Client<u32>) -> String {
    String::from_utf8(client.take_output()).expect("text")
}

fn next(client: &mut Client<u32>) -> Option<Event<u32>> {
    client.next_event().expect("an event")
}

/// Connects and gives what the client wrote.
fn connect(client: &mut Client<u32>, login: Login<'_>) -> String {
    client.feed(INFO.as_bytes());
    assert!(matches!(next(client), Some(Event::Hello(_))));
    client.login(login, None, false).expect("a login");
    let written = output(client);
    client.feed(b"PONG\r\n");
    assert_eq!(next(client), Some(Event::Ready));
    written
}

fn ready() -> Client<u32> {
    let mut client = Client::new("id");
    connect(&mut client, Login::None);
    client
}

fn text(message: &Message) -> &str {
    std::str::from_utf8(&message.payload).expect("text")
}

fn options(login: Login<'_>) -> Value {
    let written = connect(&mut Client::new("id"), login);
    let line = written.strip_prefix("CONNECT ").and_then(|rest| rest.strip_suffix("\r\nPING\r\n")).expect("two lines");
    parse(line.as_bytes()).expect("JSON")
}

#[test]
fn each_login_has_its_options() {
    let none = options(Login::None);
    let flags = ["verbose", "pedantic", "tls_required", "headers", "no_responders"]
        .map(|name| none.get(name).and_then(Value::as_bool));
    assert_eq!(flags, [Some(false), Some(false), Some(false), Some(true), Some(true)]);
    assert_eq!(
        (none.get("lang").and_then(Value::as_str), none.get("protocol").and_then(Value::as_u64)),
        (Some("rt"), Some(1))
    );
    assert!(none.get("name").is_none());
    let seed = "SUAEL6GG2L2HIF7DUGZJGMRUFKXELGGYFMHF76UO2AYBG3K4YLWR3FKC2Q";
    let file = format!("-----BEGIN NATS USER JWT-----\njwt\n-----BEGIN USER NKEY SEED-----\n{seed}\n");
    let signature = rt_std_nats::nkey::UserKey::from_seed(seed).expect("a key").sign("abc");
    for (login, expected) in [
        (Login::None, [None; 6]),
        (Login::Token("t"), [Some("t"), None, None, None, None, None]),
        (Login::User("u", "p"), [None, Some("u"), Some("p"), None, None, None]),
        (
            Login::Key(seed),
            [
                None,
                None,
                None,
                Some("UD6OU4D3CIOGIDZVL4ANXU3NWXOW5DCDE2YPZDBHPBXCVKHSODUA4FKI"),
                None,
                Some(&*signature),
            ],
        ),
        (Login::Credentials(&file), [None, None, None, None, Some("jwt"), Some(&*signature)]),
    ] {
        let options = options(login);
        let found =
            ["auth_token", "user", "pass", "nkey", "jwt", "sig"].map(|name| options.get(name).and_then(Value::as_str));
        assert_eq!(found, expected);
    }
    for login in [Login::Key("x"), Login::Credentials("x"), Login::Credentials(&file.replace(seed, "x"))] {
        let mut client = Client::<u32>::new("id");
        client.feed(INFO.as_bytes());
        next(&mut client);
        assert!(matches!(client.login(login, None, false), Err(Error::Server(_))));
        assert_eq!(output(&mut client), "");
    }
}

#[test]
fn nothing_comes_between_the_first_words_and_tls() {
    let mut client = Client::<u32>::new("id");
    client.feed(format!("{INFO}INFO {{}}\r\n").as_bytes());
    next(&mut client);
    assert_eq!(client.login(Login::None, None, true), Err(Error::Malformed));
    let mut client = Client::<u32>::new("id");
    client.feed(INFO.as_bytes());
    assert!(matches!(next(&mut client), Some(Event::Hello(Info { max_payload: 100, .. }))));
    client.login(Login::None, Some("shop"), true).expect("a login");
    let written = output(&mut client);
    assert!(written.contains(r#""tls_required":true"#) && written.contains(r#""name":"shop""#), "{written}");
}

#[test]
fn messages_go_to_their_subscription_until_its_limit() {
    let mut client = ready();
    assert_eq!(client.subscribe("a.*", None, None), Ok(1));
    assert_eq!(client.subscribe("b", Some("workers"), Some(2)), Ok(2));
    assert_eq!(output(&mut client), "SUB a.* 1\r\nSUB b workers 2\r\nUNSUB 2 2\r\n");
    client.feed(b"MSG b 2 1\r\nx\r\nMSG a.c 1 1\r\ny\r\nMSG b 2 1\r\nz\r\nMSG b 2 1\r\nw\r\nMSG b 7 1\r\nw\r\n");
    let events: Vec<_> = std::iter::from_fn(|| next(&mut client)).collect();
    let events: Vec<(u64, &str, bool)> =
        events
            .iter()
            .map(|event| {
                if let Event::Message(sid, message, is_last) = event {
                    (*sid, text(message), *is_last)
                } else {
                    panic!()
                }
            })
            .collect();
    assert_eq!(events, [(2, "x", false), (1, "y", false), (2, "z", true)]);
    client.unsubscribe(1);
    client.unsubscribe(2);
    assert_eq!(output(&mut client), "UNSUB 1\r\n");
    client.feed(b"MSG a.c 1 1\r\ny\r\n");
    assert_eq!(next(&mut client), None);
    for (subject, queue, most) in
        [("a b", None, None), ("a", Some("b c"), None), ("a", Some("*"), None), ("a", None, Some(0))]
    {
        assert_eq!(client.subscribe(subject, queue, most), Err(Error::Subject));
    }
}

#[test]
fn a_reply_goes_to_its_request() {
    let mut client = ready();
    for who in 1..=3 {
        assert_eq!(client.request("svc", &[], b"q", who), Ok(u64::from(who)));
    }
    assert!(
        output(&mut client).starts_with("SUB _INBOX.id.* 1\r\nPUB svc _INBOX.id.1 1\r\nq\r\nPUB svc _INBOX.id.2 1\r\n")
    );
    assert_eq!(client.cancel(3), Some(3));
    client.feed(
        b"MSG _INBOX.id.3 1 1\r\nc\r\nMSG _INBOX.id.2 1 1\r\nb\r\nHMSG _INBOX.id.1 1 16 16\r\nNATS/1.0 503\r\n\r\n\r\n",
    );
    client.feed(b"MSG _INBOX.id.2 1 1\r\nb\r\nMSG _INBOX.id.x 1 1\r\nb\r\n");
    assert!(matches!(next(&mut client), Some(Event::Reply(2, Some(message))) if text(&message) == "b"));
    assert_eq!(next(&mut client), Some(Event::Reply(1, None)));
    assert_eq!(next(&mut client), None);
    assert_eq!(client.request("a b", &[], b"", 4), Err((Error::Subject, 4)));
    assert_eq!(client.request("a", &[], &[0; 101], 4), Err((Error::Payload(100), 4)));
}

#[test]
fn the_next_connection_has_the_subscriptions_and_what_waited() {
    let mut client = Client::new("id");
    client.publish("early", None, &[], b"1").expect("it waits");
    client.subscribe("a", None, Some(3)).expect("a subscription");
    assert_eq!(output(&mut client), "", "nothing goes before the login");
    let written = connect(&mut client, Login::None);
    assert!(written.ends_with("}\r\nSUB a 1\r\nUNSUB 1 3\r\nPING\r\n"), "{written}");
    assert_eq!(output(&mut client), "PUB early 1\r\n1\r\n");
    client.feed(b"MSG a 1 0\r\n\r\nMSG a 1 5\r\nhal");
    next(&mut client);
    client.flush(8).expect("a connection");
    assert!(client.is_alive());
    client.request("svc", &[], b"", 9).expect("a request");
    assert_eq!(client.disconnected(), [8]);
    assert_eq!((output(&mut client).as_str(), client.flush(1), client.drain(1)), ("", Err(1), Err(1)));
    assert!(client.is_alive(), "nobody asks without a connection");
    client.publish("late", None, &[], b"2").expect("it waits");
    client.unsubscribe(7);
    let written = connect(&mut client, Login::None);
    assert!(written.ends_with("}\r\nSUB a 1\r\nUNSUB 1 2\r\nSUB _INBOX.id.* 2\r\nPING\r\n"), "{written}");
    assert_eq!(output(&mut client), "PUB late 1\r\n2\r\n");
    client.feed(b"MSG _INBOX.id.1 2 0\r\n\r\n");
    assert!(matches!(next(&mut client), Some(Event::Reply(9, Some(_)))), "the request goes on");
}

#[test]
fn what_waits_for_a_connection_has_a_limit() {
    let mut client = Client::<u32>::new("id");
    let payload = vec![0; 4 * 1024 * 1024 - 100];
    assert_eq!(client.publish("a", None, &[], &payload), Ok(()));
    assert_eq!(client.publish("a", None, &[], &payload), Ok(()));
    assert_eq!(client.publish("a", None, &[], &payload), Err(Error::Full));
    assert_eq!(client.publish("a", None, &[], b"small"), Ok(()));
    connect(&mut client, Login::None);
    assert!(output(&mut client).ends_with("PUB a 5\r\nsmall\r\n"));
}

#[test]
fn a_drained_client_gets_the_messages_on_their_way() {
    let mut client = ready();
    client.subscribe("a", None, None).expect("a subscription");
    client.request("svc", &[], b"", 1).expect("a request");
    output(&mut client);
    assert_eq!(client.drain(5), Ok(()));
    assert_eq!(output(&mut client), "UNSUB 1\r\nPING\r\n");
    client.feed(b"MSG a 1 0\r\n\r\nPONG\r\nMSG _INBOX.id.1 2 0\r\n\r\n");
    assert!(matches!(next(&mut client), Some(Event::Message(1, _, false))));
    assert_eq!(next(&mut client), Some(Event::Flushed(5)));
    assert!(matches!(next(&mut client), Some(Event::Reply(1, Some(_)))));
    client.unsubscribe(1);
    assert_eq!(output(&mut client), "", "the server knows already");
    client.subscribe("b", None, None).expect("a subscription");
    client.drain(6).expect("a connection");
    client.disconnected();
    assert!(!connect(&mut client, Login::None).contains("SUB b"));
}

#[test]
fn the_server_and_the_client_ask_whether_the_other_is_there() {
    let mut client = ready();
    client.feed(b"PING\r\n+OK\r\n");
    assert_eq!((next(&mut client), output(&mut client).as_str()), (None, "PONG\r\n"));
    assert!(client.is_alive() && client.is_alive());
    assert!(!client.is_alive(), "two without an answer");
    client.feed(b"PONG\r\n");
    assert_eq!(next(&mut client), None);
    assert!(client.is_alive());
    client.feed(b"PONG\r\nPONG\r\nPONG\r\n");
    assert_eq!(client.next_event(), Err(Error::Malformed), "nobody asked for the last one");
}

/// The subscriptions and the requests that an error of the server ends.
fn refused(client: &mut Client<u32>, text: &str) -> (Vec<u64>, Vec<u32>) {
    client.feed(format!("-ERR '{text}'\r\n").as_bytes());
    let Some(Event::Refused(refused)) = next(client) else { panic!("{text}") };
    assert_eq!(refused.reason, text);
    (refused.subscriptions, refused.requests)
}

#[test]
fn what_the_server_does_not_permit_ends() {
    let mut client = ready();
    client.subscribe("a.*", None, None).expect("a subscription");
    client.subscribe("a.*", Some("q"), None).expect("a subscription");
    client.subscribe("b", None, None).expect("a subscription");
    client.request("sum", &[], b"", 7).expect("a request");
    client.request("other", &[], b"", 8).expect("a request");
    let subscription = "Permissions Violation for Subscription to";
    assert_eq!(refused(&mut client, &format!("{subscription} \"a.*\" using queue \"q\"")), (vec![2], vec![]));
    assert_eq!(refused(&mut client, &format!("{subscription} \"a.*\"")), (vec![1], vec![]));
    assert_eq!(refused(&mut client, "Permissions Violation for Publish to \"sum\""), (vec![], vec![7]));
    // Without the subscription of the replies no request has one.
    let (subscriptions, requests) = refused(&mut client, &format!("{subscription} \"_INBOX.id.*\""));
    assert_eq!((subscriptions.len(), requests), (1, vec![8]));
    client.disconnected();
    let again = connect(&mut client, Login::None);
    assert!(again.contains("SUB b ") && !again.contains("a.*"), "{again}");
}

#[test]
fn an_error_closes_the_connection_or_not() {
    let mut client = ready();
    for text in ["Permissions Violation for Publish to \"a\"", "Invalid Subject"] {
        assert_eq!(refused(&mut client, text), (vec![], vec![]));
    }
    client.feed(b"INFO {\"ldm\":true}\r\n-ERR 'Stale Connection'\r\n");
    assert!(matches!(next(&mut client), Some(Event::Info(Info { is_leaving: true, .. }))));
    assert_eq!(client.next_event(), Err(Error::Server("Stale Connection".into())));
}
