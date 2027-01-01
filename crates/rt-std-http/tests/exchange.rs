//! The client of `rt:http` against servers of this program, without the engine:
//! every operation waits for the system, and the servers are threads.

#[path = "exchange/authority.rs"]
mod authority;
#[path = "exchange/servers.rs"]
mod servers;

use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use rt_std_http::client::events::Events;
use rt_std_http::client::policy::Policy;
use rt_std_http::client::proxy::{Proxies, Proxy};
use rt_std_http::client::upload::{Side, Upload};
use rt_std_http::client::{Body, Client, Content, Head, Options, Request, Stats};
use rt_std_net::dns::config::{Config, Hosts};
use rt_std_net::link::patiently;
use rt_std_net::{ClientOptions, NetError, configure};
use servers::{Authority, CUT, LAST, early, scripted, secure, unasked};

/// The longest wait for something that has to happen.
const LONG: Duration = Duration::from_secs(20);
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
        body: Content::Whole(body.as_bytes().to_vec().into()),
        redirected_from: None,
    }
}

/// What two operations give that wait for each other.
fn both<A, B>(one: impl Future<Output = A>, other: impl Future<Output = B>) -> (A, B) {
    let (mut one, mut other) = (pin!(patiently(one)), pin!(patiently(other)));
    let (mut first, mut second) = (None, None);
    let mut context = Context::from_waker(Waker::noop());
    let limit = Instant::now() + LONG;
    while Instant::now() < limit {
        if first.is_none()
            && let Poll::Ready(given) = one.as_mut().poll(&mut context)
        {
            first = Some(given);
        }
        if second.is_none()
            && let Poll::Ready(given) = other.as_mut().poll(&mut context)
        {
            second = Some(given);
        }
        if first.is_some() && second.is_some() {
            break;
        }
    }
    (first.expect("the first one ends"), second.expect("the other one ends"))
}

/// A body in parts, and its request.
fn upload(request: Request) -> (Rc<Upload>, Request) {
    let upload = Rc::new(Upload::default());
    let body = Content::Parts(Rc::clone(&upload));
    (upload, Request { body, ..request })
}

/// Sends a request with a body that goes in `parts`, and reads the whole answer.
fn ask_in_parts(client: &Client, request: Request, parts: &[&[u8]]) -> Result<(Head, String), NetError> {
    let (upload, request) = upload(request);
    let feeds = async {
        for part in parts {
            if !upload.send(part.to_vec()).await? {
                return Ok(());
            }
        }
        upload.finish().await
    };
    let (answer, given) = both(client.send(&request, None), feeds);
    given?;
    let (head, body) = answer?;
    Ok((head, read(body)?))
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
fn a_body_in_parts_goes_in_chunks_or_with_its_length() {
    let server = scripted(vec![vec![OK, OK, OK]]);
    let client = Client::new(options());
    let post = || request("POST", server.port, "");
    let mut sized = post();
    sized.headers.push(("Content-Length".to_owned(), "3".to_owned()));
    for request in [post(), sized] {
        assert_eq!(ask_in_parts(&client, request, &[b"ab", b"", b"c"]).expect("an answer").1, "ok");
    }
    assert_eq!(ask_in_parts(&client, post(), &[]).expect("an answer").1, "ok");
    assert_eq!(client.stats(), stats(1, 1, 3, 2), "the connection serves the next one");
    let bodies: Vec<String> =
        server.seen().iter().map(|text| text.split_once("X-One: 1\r\n").expect("a field").1.to_owned()).collect();
    let chunked = "Transfer-Encoding: chunked\r\n\r\n";
    let expected = [
        format!("{chunked}2\r\nab\r\n1\r\nc\r\n0\r\n\r\n"),
        "Content-Length: 3\r\n\r\nabc".to_owned(),
        format!("{chunked}0\r\n\r\n"),
    ];
    assert_eq!(bodies, expected);
}

#[test]
fn a_long_body_goes_whole_with_its_length() {
    // The connection stays open for the last request, which does not go.
    let server = scripted(vec![vec![OK, OK, OK]]);
    let client = Client::new(options());
    // It is not a whole number of the pieces that the client writes.
    let long = "abcdefg".repeat(100_000);
    let mut sized = request("POST", server.port, &long);
    sized.headers.push(("content-length".to_owned(), long.len().to_string()));
    for request in [&request("POST", server.port, &long), &sized] {
        assert_eq!(ask(&client, request).expect("an answer").1, "ok");
    }
    for seen in server.seen() {
        let (head, body) = seen.split_once("\r\n\r\n").expect("a head");
        assert_eq!(head.to_ascii_lowercase().matches("content-length: 700000").count(), 1, "{head}");
        assert!(body == long, "the body has {} bytes", body.len());
    }
    assert_eq!(client.stats(), stats(1, 1, 2, 1));
    sized.headers.pop();
    sized.headers.push(("Content-Length".to_owned(), "3".to_owned()));
    assert_eq!(ask(&client, &sized).expect_err("another length").code, "ERR_HTTP_PROTOCOL");
}

#[test]
fn a_body_in_parts_has_the_length_that_its_request_says() {
    for parts in [&[&b"ab"[..]][..], &[b"ab", b"cd"]] {
        let server = early("");
        let client = Client::new(options());
        let (upload, mut request) = upload(request("POST", server.port, ""));
        request.headers.push(("Content-Length".to_owned(), "3".to_owned()));
        let feeds = async {
            let _side = Side::of(&upload);
            for part in parts {
                upload.send(part.to_vec()).await?;
            }
            upload.finish().await
        };
        let mut sends = Box::pin(patiently(client.send(&request, None)));
        let mut context = Context::from_waker(Waker::noop());
        assert!(sends.as_mut().poll(&mut context).is_pending());
        assert_eq!(run(feeds).expect_err("another length").code, "ERR_HTTP_PROTOCOL");
        drop(sends);
        server.wait_for_end(1);
        assert_eq!(client.stats().open, 0);
    }
}

#[test]
fn an_answer_before_the_end_of_the_body_stops_it() {
    let server = early("HTTP/1.1 413 No\r\nContent-Length: 2\r\n\r\nno");
    let client = Client::new(options());
    let (upload, request) = upload(request("POST", server.port, ""));
    let (answer, taken) = both(client.send(&request, None), upload.send(b"part".to_vec()));
    let (head, body) = answer.expect("an answer");
    // The answer may be here before the part goes, and then nobody takes it.
    assert!(taken.is_ok(), "{taken:?}");
    assert_eq!(head.status, 413);
    assert_eq!(read(body), Ok("no".to_owned()));
    assert_eq!(client.stats().open, 0, "the server may still wait for the body");
    assert_eq!(run(upload.send(b"more".to_vec())), Ok(false));
    server.wait_for_end(1);
}

#[test]
fn a_program_that_leaves_ends_the_request() {
    let server = early("");
    let client = Client::new(options());
    let (upload, request) = upload(request("POST", server.port, ""));
    let side = Side::of(&upload);
    let mut sends = Box::pin(patiently(client.send(&request, None)));
    let mut context = Context::from_waker(Waker::noop());
    assert!(sends.as_mut().poll(&mut context).is_pending());
    assert_eq!(run(upload.send(b"part".to_vec())), Ok(true));
    drop((sends, side));
    server.wait_for_end(1);
    assert_eq!(run(upload.send(b"more".to_vec())), Ok(false));
}

#[test]
fn a_body_in_parts_goes_again_only_when_no_server_had_any_of_it() {
    let server = scripted(vec![vec![OK, ""], vec![OK]]);
    let client = Client::new(options());
    ask(&client, &request("GET", server.port, "")).expect("an answer");
    let (upload, put) = upload(request("PUT", server.port, ""));
    let mut sends = Box::pin(patiently(client.send(&put, None)));
    let mut context = Context::from_waker(Waker::noop());
    // The old connection ends after the head, and the new one waits for the body.
    let start = Instant::now();
    while client.stats().requests < 3 {
        assert!(start.elapsed() < LONG, "the request did not go again");
        assert!(sends.as_mut().poll(&mut context).is_pending());
    }
    let feeds = async {
        upload.send(b"ab".to_vec()).await?;
        upload.finish().await
    };
    let (answer, given) = both(sends, feeds);
    assert_eq!((answer.expect("an answer").0.status, given), (200, Ok(())));
    assert!(server.seen()[2].ends_with("2\r\nab\r\n0\r\n\r\n"));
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
        // The first connection takes a second request and closes without a word.
        let server = scripted(vec![vec![OK, ""], vec![OK]]);
        let client = Client::new(options());
        ask(&client, &request("GET", server.port, "")).expect("an answer");
        let second = ask(&client, &request(method, server.port, ""));
        assert_eq!(second.is_ok(), goes_again, "{method}: {second:?}");
    }
    // A new connection that ends says so at once.
    let server = scripted(vec![vec![], vec![OK]]);
    let error = ask(&Client::new(options()), &request("GET", server.port, "")).expect_err("no answer");
    assert!(["ERR_HTTP_PROTOCOL", "ECONNRESET", "EPIPE"].contains(&error.code), "{error}");
}

#[test]
fn no_request_goes_to_a_server_that_has_left() {
    let server = scripted(vec![vec![OK], vec![OK]]);
    let client = Client::new(options());
    ask(&client, &request("GET", server.port, "")).expect("an answer");
    server.wait_for_end(1);
    assert_eq!(ask(&client, &request("POST", server.port, "a")).expect("an answer").1, "ok");
    assert_eq!(client.stats(), stats(1, 1, 2, 0));

    let authority = Authority::new();
    let server = secure(&authority);
    let client = Client::new(tls_options(&authority, true));
    let last = Request { path: LAST.to_owned(), ..tls_request("GET", server.port, "") };
    ask(&client, &last).expect("an answer");
    server.wait_for_end(1);
    let (_, body) = ask(&client, &tls_request("POST", server.port, "a")).expect("an answer");
    assert_eq!((body.as_str(), client.stats()), ("POST /a?b=c a", stats(1, 1, 2, 0)));
}

#[test]
fn the_program_may_say_the_host() {
    let host = || ("host".to_owned(), "other.test".to_owned());
    let server = scripted(vec![vec![OK]]);
    let mut asked = request("GET", server.port, "");
    asked.headers.push(host());
    ask(&Client::new(options()), &asked).expect("an answer");
    assert_eq!(server.seen(), ["GET /a?b=c HTTP/1.1\r\nHost: other.test\r\nX-One: 1\r\n\r\n"]);
    let authority = Authority::new();
    for http2 in [true, false] {
        let server = secure(&authority);
        let mut asked = tls_request("GET", server.port, "");
        asked.headers.push(host());
        let (head, _) = ask(&Client::new(tls_options(&authority, http2)), &asked).expect("an answer");
        assert!(head.headers.contains(&("x-host".to_owned(), "other.test".to_owned())), "HTTP/2 {http2}: {head:?}");
    }
}

#[test]
fn an_answer_that_nobody_asked_for_is_of_no_request() {
    let late = "HTTP/1.1 408 Request Timeout\r\nContent-Length: 0\r\n\r\n";
    for method in ["GET", "POST"] {
        let server = unasked(OK, late);
        let client = Client::new(options());
        ask(&client, &request("GET", server.port, "")).expect("an answer");
        server.wait_for_end(1);
        let (head, body) = ask(&client, &request(method, server.port, "")).expect("an answer");
        assert_eq!((head.status, body.as_str()), (200, "ok"), "{method}");
        assert_eq!(client.stats(), stats(1, 1, 2, 0));
    }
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
fn an_answer_of_http2_that_is_reset_is_not_whole() {
    let authority = Authority::new();
    let server = secure(&authority);
    let client = Client::new(tls_options(&authority, true));
    let cut = Request { path: CUT.to_owned(), ..tls_request("GET", server.port, "") };
    assert_eq!(ask(&client, &cut).expect_err("half of a body").code, "ERR_HTTP_PROTOCOL");
}

#[test]
fn a_server_without_a_known_authority_is_refused() {
    let authority = Authority::new();
    let server = secure(&authority);
    let error = ask(&Client::new(options()), &tls_request("GET", server.port, "")).expect_err("an unknown authority");
    assert_eq!(error.code, "ERR_TLS_CERT", "{error}");
}

#[test]
fn a_body_in_parts_waits_for_the_window_of_http2() {
    let authority = Authority::new();
    let server = secure(&authority);
    let client = Client::new(tls_options(&authority, true));
    // More than the window that the server opens at first, and in parts that are larger than a frame.
    let part = vec![b'x'; 40_000];
    let parts: Vec<&[u8]> = (0..10).map(|_| &*part).collect();
    let (head, body) = ask_in_parts(&client, tls_request("POST", server.port, ""), &parts).expect("an answer");
    assert_eq!((head.status, body), (200, format!("POST /a?b=c {}", "x".repeat(400_000))));
    let mut sized = tls_request("POST", server.port, "ab");
    sized.headers.push(("content-length".to_owned(), "2".to_owned()));
    assert_eq!(ask(&client, &sized).expect("an answer").1, "POST /a?b=c ab");
    sized.headers.push(("content-length".to_owned(), "3".to_owned()));
    assert_eq!(ask(&client, &sized).expect_err("two lengths").code, "ERR_HTTP_PROTOCOL");
    let (upload, stopped) = upload(tls_request("POST", server.port, ""));
    let side = Side::of(&upload);
    let mut sends = Box::pin(patiently(client.send(&stopped, None)));
    assert!(sends.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());
    assert_eq!(run(upload.send(part.clone())), Ok(true));
    drop((sends, side));
    // The connection goes on without the request.
    assert_eq!(ask(&client, &tls_request("GET", server.port, "")).expect("an answer").1, "GET /a?b=c ");
    assert_eq!(client.stats().open, 1);
}
