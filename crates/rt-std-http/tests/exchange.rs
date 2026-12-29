//! The client of `rt:http` against servers of this program (034 FR-002, FR-003, FR-006, FR-009, SC-001), without the engine:
//! every operation waits for the system, and the servers are threads.

#[path = "exchange/authority.rs"]
mod authority;
#[path = "exchange/servers.rs"]
mod servers;

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_std_http::client::events::Events;
use rt_std_http::client::policy::Policy;
use rt_std_http::client::proxy::{Proxies, Proxy};
use rt_std_http::client::{Body, Client, Head, Options, Request, Stats};
use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::{ClientOptions, NetError, configure};
use servers::{Authority, scripted, secure};

const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

/// Runs a future that never waits.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn options() -> Options {
    Options { policy: Policy { allow_private: true, ..Policy::default() }, ..Options::default() }
}

fn request(method: &str, port: u16, body: &str) -> Request {
    Request {
        method: method.to_owned(),
        is_tls: false,
        host: "127.0.0.1".to_owned(),
        port,
        path: "/a?b=c".to_owned(),
        headers: vec![("X-One".to_owned(), "1".to_owned())],
        body: body.as_bytes().to_vec(),
        redirected_from: None,
    }
}

/// Sends a request and reads the whole answer.
fn ask(client: &Client, request: &Request) -> Result<(Head, String), NetError> {
    let (head, body) = run(client.send(request, None))?;
    Ok((head, read(body)?))
}

fn read(mut body: Body) -> Result<String, NetError> {
    let mut whole = Vec::new();
    loop {
        let part = run(body.next())?;
        if part.is_empty() {
            return Ok(String::from_utf8(whole).expect("a text"));
        }
        whole.extend(part);
    }
}

fn stats(open: usize, idle: usize, requests: u64, reused: u64) -> Stats {
    Stats { open, idle, requests, reused }
}

#[test]
fn a_connection_serves_one_request_after_another() {
    let server = scripted(vec![vec![OK, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n"]]);
    let client = Client::new(options());
    let (head, body) = ask(&client, &request("GET", server.port, "")).expect("an answer");
    assert_eq!((head.status, head.reason.as_str(), body.as_str()), (200, "OK", "ok"));
    assert_eq!(client.stats(), stats(1, 1, 1, 0));
    assert_eq!(ask(&client, &request("POST", server.port, "hi")).expect("an answer").1, "abc");
    assert_eq!(client.stats(), stats(1, 1, 2, 1));
    client.close();
    assert_eq!(client.stats(), stats(0, 0, 2, 1));
    let host = format!("Host: 127.0.0.1:{}\r\nX-One: 1\r\n", server.port);
    let first = format!("GET /a?b=c HTTP/1.1\r\n{host}\r\n");
    let second = format!("POST /a?b=c HTTP/1.1\r\n{host}Content-Length: 2\r\n\r\nhi");
    assert_eq!(server.seen(), [first, second]);
}

#[test]
fn an_answer_that_ends_with_its_connection_leaves_none() {
    let answers =
        ["HTTP/1.1 200 OK\r\n\r\nuntil the end", "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\nok"];
    let server = scripted(answers.iter().map(|answer| vec![*answer]).collect());
    let client = Client::new(options());
    for expected in ["until the end", "ok"] {
        assert_eq!(ask(&client, &request("GET", server.port, "")).expect("an answer").1, expected);
        assert_eq!(client.stats().open, 0);
    }
}

#[test]
fn a_body_that_nobody_reads_closes_its_connection() {
    let server = scripted(vec![vec!["HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\npart"], vec![OK]]);
    let client = Client::new(options());
    let (head, body) = run(client.send(&request("GET", server.port, ""), None)).expect("an answer");
    assert_eq!((head.status, client.stats().open), (200, 1));
    drop(body);
    assert_eq!(client.stats().open, 0);
    assert_eq!(ask(&client, &request("GET", server.port, "")).expect("an answer").1, "ok");
}

#[test]
fn a_request_goes_again_when_its_old_connection_had_ended() {
    for (method, goes_again) in [("GET", true), ("PUT", true), ("POST", false)] {
        // The first connection serves one request and closes without a word.
        let server = scripted(vec![vec![OK], vec![OK]]);
        let client = Client::new(options());
        ask(&client, &request("GET", server.port, "")).expect("an answer");
        server.wait_for_end(1);
        let second = ask(&client, &request(method, server.port, ""));
        assert_eq!(second.is_ok(), goes_again, "{method}: {second:?}");
    }
    // A new connection that ends says so at once.
    let server = scripted(vec![vec![], vec![OK]]);
    let error = ask(&Client::new(options()), &request("GET", server.port, "")).expect_err("no answer");
    assert!(["ERR_HTTP_PROTOCOL", "ECONNRESET", "EPIPE"].contains(&error.code), "{error}");
}

#[test]
fn an_answer_that_breaks_the_protocol_is_an_error() {
    for answer in [
        "hello\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort",
    ] {
        let server = scripted(vec![vec![answer]]);
        let client = Client::new(options());
        let error = ask(&client, &request("GET", server.port, "")).expect_err("a broken answer");
        assert_eq!((error.code, client.stats().open), ("ERR_HTTP_PROTOCOL", 0), "{answer}");
    }
}

#[test]
fn the_events_of_a_stream_come_one_by_one_until_its_end() {
    let stream = "HTTP/1.1 200 OK\r\n\r\nretry: 5\nid: 7\ndata: a\ndata: b\n\nevent: x\ndata: c\n\ndata: lost";
    let server = scripted(vec![vec![stream]]);
    let client = Client::new(options());
    let (_, body) = run(client.send(&request("GET", server.port, ""), None)).expect("an answer");
    let mut events = Events::new(body);
    let mut next = || run(events.next()).expect("a stream").map(|event| (event.id, event.event, event.data));
    let id = Some("7".to_owned());
    assert_eq!(next(), Some((id.clone(), None, "a\nb".to_owned())));
    assert_eq!(next(), Some((id, Some("x".to_owned()), "c".to_owned())));
    assert_eq!(next(), None);
    assert_eq!(events.retry(), Some(5));
}

#[test]
fn the_policy_refuses_this_machine_unless_it_is_opened() {
    let client = Client::new(Options::default());
    let by_name = Request { host: "localhost".to_owned(), ..request("GET", 9, "") };
    for refused in [request("GET", 9, ""), by_name] {
        let error = ask(&client, &refused).expect_err("a private address");
        assert_eq!(error.code, "ERR_DESTINATION_BLOCKED", "{error}");
    }
    assert_eq!(client.stats().open, 0);
}

/// Makes `rebound.test` have these addresses from now on.
fn rebind(addresses: &[&str]) {
    let lines: Vec<String> = addresses.iter().map(|address| format!("{address} rebound.test")).collect();
    configure(Config::parse("", |_| None), Hosts::parse(&lines.join("\n")));
}

/// The server of the test is right for the policy, and no other address that is not public.
#[test]
fn a_name_that_changes_its_address_after_a_request_reaches_nothing_private() {
    let server = scripted(vec![vec![OK], vec![OK]]);
    let allow = vec!["127.0.0.1/32".parse().expect("a block")];
    let client =
        || Client::new(Options { policy: Policy { allow: allow.clone(), ..Policy::default() }, ..Options::default() });
    let asked = Request { host: "rebound.test".to_owned(), ..request("GET", server.port, "") };
    rebind(&["127.0.0.1"]);
    assert_eq!(ask(&client(), &asked).expect("an answer").1, "ok");
    for private in ["127.0.0.2", "10.0.0.1", "169.254.169.254", "::1", "::ffff:10.0.0.1", "fd00:ec2::254"] {
        rebind(&[private]);
        let error = ask(&client(), &asked).expect_err("a private address");
        assert_eq!(error.code, "ERR_DESTINATION_BLOCKED", "{private}: {error}");
    }
    // Each address is checked, and only those that are right are tried.
    rebind(&["10.0.0.1", "127.0.0.1", "169.254.169.254"]);
    assert_eq!(ask(&client(), &asked).expect("an answer").1, "ok");
}

/// Options with a proxy at a port of this machine and the policy closed, which is not for the proxy.
fn through(port: u16) -> Options {
    let proxy = Proxy::parse(&format!("http://me:secret@127.0.0.1:{port}")).expect("a proxy");
    Options { proxies: Proxies::only(proxy), ..Options::default() }
}

#[test]
fn a_proxy_gets_the_whole_url() {
    let server = scripted(vec![vec![OK]]);
    let to = Request { host: "a.test".to_owned(), ..request("GET", 80, "") };
    assert_eq!(ask(&Client::new(through(server.port)), &to).expect("an answer").1, "ok");
    let seen = "GET http://a.test/a?b=c HTTP/1.1\r\nHost: a.test\r\nProxy-Authorization: Basic bWU6c2VjcmV0\r\nX-One: 1\r\n\r\n";
    assert_eq!(server.seen(), [seen]);
}

#[test]
fn a_proxy_that_opens_no_tunnel_is_an_error() {
    let server = scripted(vec![vec!["HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n"]]);
    let to = Request { host: "a.test".to_owned(), is_tls: true, ..request("GET", 443, "") };
    let error = ask(&Client::new(through(server.port)), &to).expect_err("no tunnel");
    assert_eq!((error.code, error.message.contains("407")), ("ERR_HTTP_PROXY", true), "{error}");
    let seen = "CONNECT a.test:443 HTTP/1.1\r\nHost: a.test:443\r\nProxy-Authorization: Basic bWU6c2VjcmV0\r\n\r\n";
    assert_eq!(server.seen(), [seen]);
}

fn tls_options(authority: &Authority, http2: bool) -> Options {
    Options { http2, tls: ClientOptions { ca: authority.pem(), ..ClientOptions::default() }, ..options() }
}

fn tls_request(method: &str, port: u16, body: &str) -> Request {
    Request { is_tls: true, ..request(method, port, body) }
}

#[test]
fn https_uses_one_connection_of_http2_or_several_of_http1() {
    let authority = Authority::new();
    for http2 in [true, false] {
        let server = secure(&authority);
        let client = Client::new(tls_options(&authority, http2));
        for body in ["", "hello", &"x".repeat(200_000)] {
            let (head, answer) = ask(&client, &tls_request("POST", server.port, body)).expect("an answer");
            let version = if http2 { "2" } else { "1" };
            assert_eq!(
                head.headers.iter().find(|(name, _)| name == "x-http").map(|(_, value)| value.as_str()),
                Some(version)
            );
            assert_eq!(answer, format!("POST /a?b=c {body}"));
        }
        assert_eq!(client.stats(), stats(1, 1, 3, 2), "HTTP/2 {http2}");
        // Two answers at once share the connection of HTTP/2.
        let long = "y".repeat(200_000);
        let send = || run(client.send(&tls_request("POST", server.port, &long), None)).expect("an answer").1;
        let (first, second) = (send(), send());
        assert_eq!(client.stats().open, if http2 { 1 } else { 2 });
        for body in [second, first] {
            assert_eq!(read(body).expect("a body"), format!("POST /a?b=c {long}"));
        }
        client.close();
    }
}

#[test]
fn a_server_without_a_known_authority_is_refused() {
    let authority = Authority::new();
    let server = secure(&authority);
    let error = ask(&Client::new(options()), &tls_request("GET", server.port, "")).expect_err("an unknown authority");
    assert_eq!(error.code, "ERR_TLS_CERT", "{error}");
}
