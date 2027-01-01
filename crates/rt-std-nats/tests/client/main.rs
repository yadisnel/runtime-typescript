//! The client against servers of this program, without the engine: every operation waits for the system.

mod server;

use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_std_nats::consumer::{Puller, create, get, publish, put, replace};
use rt_std_nats::error::Error;
use rt_std_nats::kv::Bucket;
use rt_std_nats::servers::Server as Address;
use rt_std_nats::session::{Identity, Options, Session};
use rt_std_net::ClientOptions;

use server::{Server, serve};

const WAIT: Duration = Duration::from_secs(5);

/// Runs a future that never waits.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn options(ports: &[u16], reconnects: bool) -> Options {
    let servers = ports.iter().map(|port| Address { host: "127.0.0.1".to_owned(), port: *port, is_tls: false });
    Options {
        servers: servers.collect(),
        name: None,
        identity: Identity::None,
        tls: ClientOptions::default(),
        needs_tls: false,
        reconnects,
    }
}

fn session(server: &Server) -> Rc<Session> {
    run(Session::connect(options(&[server.port], false))).expect("a connection")
}

/// The word of an operation at a place.
fn word(line: &str, at: usize) -> &str {
    line.split(' ').nth(at).unwrap_or_default()
}

/// A reply to a request, which goes to the subscription of the replies: the first one.
fn reply(line: &str, content: &str) -> String {
    format!("MSG {} 1 {}\r\n{content}\r\n", word(line, 2), content.len())
}

#[test]
fn a_subscription_gives_its_messages_and_ends_with_the_client() {
    let server = serve(|line| {
        let is_subscription = line.starts_with("SUB");
        Some(if is_subscription { "MSG a.b 1 back 2\r\nhi\r\nMSG a.c 1 0\r\n\r\n" } else { "" }.to_owned())
    });
    let session = session(&server);
    let sid = session.subscribe("a.*", Some("workers"), None).expect("a subscription");
    let first = run(session.next(sid)).expect("a message").expect("a message");
    assert_eq!((first.subject.as_str(), first.reply.as_deref(), first.payload), ("a.b", Some("back"), b"hi".to_vec()));
    assert_eq!(run(session.next(sid)).expect("a message").expect("a message").subject, "a.c");
    assert_eq!(server.next(), "SUB a.* workers 1");
    session.close();
    assert_eq!(run(session.next(sid)), Ok(None));
    assert_eq!(session.publish("a", None, &[], b"late"), Err(Error::Closed));
}

#[test]
fn what_the_server_does_not_permit_is_an_error() {
    let server = serve(|line| {
        let error = |what: &str| format!("-ERR 'Permissions Violation for {what}'\r\n");
        Some(match word(line, 0) {
            "SUB" if word(line, 1) == "secret" => error("Subscription to \"secret\""),
            "PUB" if word(line, 1) == "ask" => error("Publish to \"ask\""),
            "PUB" => error("Publish to \"told\""),
            _ => String::new(),
        })
    });
    let session = session(&server);
    let sid = session.subscribe("secret", None, None).expect("a subscription");
    let refused = run(session.next(sid)).expect_err("no permission");
    assert_eq!(refused.code(), "ERR_NATS_SERVER");
    assert!(refused.to_string().contains("Subscription to \"secret\""), "{refused}");
    let asked = run(session.request("ask", &[], b"", WAIT)).expect_err("no permission");
    assert!(asked.to_string().contains("Publish to \"ask\""), "{asked}");
    session.publish("told", None, &[], b"1").expect("a message on its way");
    let told = run(session.flush()).expect_err("no permission");
    assert!(told.to_string().contains("Publish to \"told\""), "{told}");
    assert_eq!(run(session.flush()), Ok(()), "it is said once");
}

#[test]
fn messages_without_content_count_for_a_slow_subscriber() {
    const COUNT: usize = 1 << 20;
    let server =
        serve(|line| Some(if line.starts_with("SUB") { "MSG a 1 0\r\n\r\n".repeat(COUNT) } else { String::new() }));
    let session = session(&server);
    let sid = session.subscribe("a", None, None).expect("a subscription");
    // The reply comes after all the messages, and none is read until then.
    assert_eq!(run(session.flush()), Ok(()));
    let mut read = 0;
    let error = loop {
        match run(session.next(sid)) {
            Ok(Some(_)) => read += 1,
            Ok(None) => break None,
            Err(error) => break Some(error),
        }
        assert!(read < COUNT, "every message was kept");
    };
    assert_eq!(error, Some(Error::Slow));
}

#[test]
fn a_request_gets_its_reply_or_knows_that_nobody_hears_it() {
    let server = serve(|line| {
        Some(match line {
            line if line.starts_with("PUB sum") => reply(line, "3"),
            line if line.starts_with("PUB none") => {
                format!("HMSG {} 1 16 16\r\nNATS/1.0 503\r\n\r\n\r\n", word(line, 2))
            }
            _ => String::new(),
        })
    });
    let session = session(&server);
    let sum = run(session.request("sum", &[], b"1 2", WAIT)).expect("a reply");
    assert_eq!(sum.payload, b"3");
    assert_eq!(run(session.request("none", &[], b"", WAIT)).unwrap_err(), Error::NoResponders);
    assert_eq!(run(session.flush()), Ok(()));
}

#[test]
fn a_lost_connection_ends_the_client_or_goes_on_with_another_server() {
    let leaves = |line: &str| (!line.starts_with("SUB")).then(String::new);
    let alone = session(&serve(leaves));
    let sid = alone.subscribe("a", None, None).expect("a subscription");
    let error = run(alone.next(sid)).expect_err("the connection is lost");
    assert!(["ECONNRESET", "EPIPE"].contains(&error.code()), "{error}");

    let first = serve(leaves);
    let second = serve(|line| Some(if line.starts_with("SUB") { "MSG a 1 2\r\nhi\r\n" } else { "" }.to_owned()));
    let session = run(Session::connect(options(&[first.port, second.port], true))).expect("a connection");
    let sid = session.subscribe("a", None, None).expect("a subscription");
    assert_eq!(run(session.next(sid)).expect("a message").expect("a message").payload, b"hi");
    assert_eq!(second.next(), "SUB a 1");
}

#[test]
fn no_server_is_the_error_of_the_last_one() {
    let error = run(Session::connect(options(&[1], true))).err().expect("nobody listens");
    assert_eq!(error.code(), "ECONNREFUSED");
    let refuses = serve(|_| Some("-ERR 'Authorization Violation'\r\n".to_owned()));
    let error = run(Session::connect(options(&[refuses.port], true))).err().expect("the server refuses");
    assert_eq!(error.code(), "ERR_NATS_SERVER");
}

#[test]
fn a_fetch_gives_what_there_is() {
    let server = serve(|line| {
        let Some(inbox) = line.strip_prefix("PUB $JS.API.CONSUMER.MSG.NEXT.orders.mail ") else {
            return Some(String::new());
        };
        let inbox = word(inbox, 0);
        let message =
            |number: u8| format!("MSG orders.new 1 $JS.ACK.orders.mail.1.{number}.{number}.5.0 1\r\n{number}\r\n");
        let end = "NATS/1.0 404 No Messages\r\n\r\n";
        let end = format!("HMSG {inbox} 1 {0} {0}\r\n{end}\r\n", end.len());
        Some([message(1), message(2), end].concat())
    });
    let session = session(&server);
    let puller = Puller::fetch(&session, "orders", "mail", 10, Duration::from_secs(1)).expect("a fetch");
    let next = || run(puller.next()).expect("no error").map(|message| message.payload);
    assert_eq!([next(), next(), next()], [Some(b"1".to_vec()), Some(b"2".to_vec()), None]);
}

#[test]
fn a_bucket_keeps_values_and_a_stream_says_where_a_message_is() {
    let server = serve(|line| {
        Some(match line {
            line if line.starts_with("HPUB $KV.users.") => {
                let is_last = line.contains("Sequence: 7\r\n") || line.contains("Sequence: 9\r\n");
                reply(
                    line,
                    match (is_last, line.contains(".gone")) {
                        (true, false) => r#"{"stream":"KV_users","seq":8}"#,
                        (true, true) => r#"{"stream":"KV_users","seq":10}"#,
                        _ => r#"{"error":{"code":400,"err_code":10071,"description":"wrong last sequence: 9"}}"#,
                    },
                )
            }
            // Deleted: the headers are `KV-Operation: DEL`.
            line if line.contains("STREAM.MSG.GET.KV_users") && line.contains("gone") => reply(
                line,
                r#"{"message":{"subject":"$KV.users.gone","seq":9,"hdrs":"TkFUUy8xLjANCktWLU9wZXJhdGlvbjogREVMDQoNCg=="}}"#,
            ),
            line if line.contains("PUB $KV.users.ada") => reply(line, r#"{"stream":"KV_users","seq":7}"#),
            line if line.contains("STREAM.MSG.GET.KV_users") && line.contains("ada") => reply(
                line,
                r#"{"message":{"subject":"$KV.users.ada","seq":7,"data":"aGk=","time":"2026-01-01T00:00:00Z"}}"#,
            ),
            line if line.contains("STREAM.MSG.GET") => {
                reply(line, r#"{"error":{"code":404,"err_code":10037,"description":"no message found"}}"#)
            }
            _ => String::new(),
        })
    });
    let session = session(&server);
    let bucket = Bucket::new("users").expect("a name");
    assert_eq!(run(put(&session, &bucket, "ada", Some(b"hi"))), Ok(7));
    let entry = run(get(&session, &bucket, "ada")).expect("no error").expect("a value");
    assert_eq!((entry.value, entry.revision), (Some(b"hi".to_vec()), 7));
    assert_eq!(run(get(&session, &bucket, "bob")), Ok(None));
    assert_eq!(run(put(&session, &bucket, "a b", None)).unwrap_err().code(), "ERR_NATS_CONFIG");
    assert_eq!(run(replace(&session, &bucket, "ada", b"new", 7)), Ok(Some(8)));
    assert_eq!(run(replace(&session, &bucket, "ada", b"late", 6)), Ok(None));
    assert_eq!(run(create(&session, &bucket, "ada", b"new")), Ok(None));
    assert_eq!(run(create(&session, &bucket, "gone", b"back")), Ok(Some(10)));
    let stored = run(publish(&session, "$KV.users.ada", &[], b"x")).expect("a place");
    assert_eq!((stored.stream.as_str(), stored.sequence, stored.is_duplicate), ("KV_users", 7, false));
}
