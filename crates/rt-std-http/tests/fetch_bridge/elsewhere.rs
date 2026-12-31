//! The rewrites to another server, which is a thread of the test: what it gets, and what the client gets of its answers.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rt_http_proto::http2::{flag, kind as frames};
use rt_std_http::routing::Routing;
use rt_std_http::sender::Proxies;

use super::{
    BODY_LIMIT, REQUEST, START, Server, answer, connect, connect_http2, frame, free_port, get, next_frame,
    requests_of_one_connection, send, start_with,
};

/// The variables with the ports of the other server and of one where nobody listens.
const VARIABLE: &str = "RT_FETCH_BRIDGE_ELSEWHERE";
const CLOSED: &str = "RT_FETCH_BRIDGE_CLOSED";
/// The variable with the blocks of the proxies that the server trusts.
const TRUSTED: &str = "RT_FETCH_BRIDGE_TRUSTED";
/// The end of a body in chunks.
const LAST: &[u8] = b"0\r\n\r\n";

/// The rules of the server that this process is, when it has another one behind.
pub(super) fn routing() -> Routing {
    let Ok(port) = std::env::var(VARIABLE) else { return Routing::default() };
    let closed = std::env::var(CLOSED).unwrap_or_default();
    let rules = format!(
        "rewrite\u{1f}/else/:path*\u{1f}http://127.0.0.1:{port}/in/:path*?own=1\u{1e}\
         rewrite\u{1f}/closed\u{1f}http://127.0.0.1:{closed}/"
    );
    Routing::of(|key| (key == "routing.rules").then_some(&*rules))
}

/// The proxies that the server trusts: this machine, unless the test says others.
pub(super) fn proxies() -> Proxies {
    Proxies::read(&std::env::var(TRUSTED).unwrap_or_else(|_| "127.0.0.0/8".to_owned()))
}

/// What the other server got: the line, the headers and the body, or the end of a connection.
type Seen = Receiver<String>;

/// The size of the next chunk of a body, which is read too.
fn next_chunk(reader: &mut BufReader<TcpStream>) -> Option<Vec<u8>> {
    let mut line = String::new();
    reader.read_line(&mut line).ok().filter(|&length| length > 0)?;
    let mut bytes = vec![0; usize::from_str_radix(line.trim_end(), 16).ok()? + 2];
    reader.read_exact(&mut bytes).ok()?;
    bytes.truncate(bytes.len() - 2);
    Some(bytes)
}

/// Answers the requests of one connection as their paths say.
fn answer_all(stream: TcpStream, seen: &Sender<String>) -> Option<()> {
    let mut reader = BufReader::new(stream);
    loop {
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            reader.read_line(&mut head).ok().filter(|&length| length > 0)?;
        }
        let head = head.to_ascii_lowercase();
        let length = head.split("content-length: ").nth(1).and_then(|rest| rest.split("\r\n").next());
        let mut body = vec![0; length.map_or(0, |length| length.parse().expect("a length"))];
        seen.send(head.clone()).ok()?;
        if head.contains("/in/parts") {
            // Each part is known before the client sends the next one.
            while let Some(part) = next_chunk(&mut reader).filter(|part| !part.is_empty()) {
                seen.send(String::from_utf8(part).expect("a text")).ok()?;
            }
        }
        reader.read_exact(&mut body).ok()?;
        seen.send(String::from_utf8(body).expect("a text")).ok()?;
        answer_one(&head, &mut reader, seen)?;
    }
}

fn answer_one(head: &str, reader: &mut BufReader<TcpStream>, seen: &Sender<String>) -> Option<()> {
    let mut write = |bytes: &[u8]| reader.get_mut().write_all(bytes).ok();
    let path = head.split(' ').nth(1).expect("a target").split('?').next().expect("a path");
    match path {
        "/in/moved" => write(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/away\r\nContent-Length: 0\r\n\r\n"),
        "/in/silent" => {
            let is_over = reader.read(&mut [0]).is_ok_and(|length| length == 0);
            seen.send(format!("over {is_over}")).ok()
        }
        "/in/cut" => {
            write(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc")?;
            None
        }
        "/in/wrong" => {
            write(b"no HTTP\r\n\r\n")?;
            None
        }
        "/in/slow" => {
            write(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nfirst \r\n")?;
            // The time of a request is that of its answer, which has begun.
            std::thread::sleep(REQUEST + Duration::from_millis(300));
            write(b"6\r\nsecond\r\n")?;
            write(LAST)
        }
        "/in/endless" => {
            write(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n")?;
            let is_over = reader.read(&mut [0]).is_ok_and(|length| length == 0);
            seen.send(format!("over {is_over}")).ok()
        }
        _ => write(
            b"HTTP/1.1 201 Made\r\nContent-Length: 4\r\nConnection: X-Inner\r\nX-Inner: 1\r\nKeep-Alive: timeout=5\r\n\
              Trailer: x-sum\r\nUpgrade: other\r\nProxy-Authenticate: Basic\r\nTE: trailers\r\n\
              Set-Cookie: a=1\r\nSet-Cookie: b=2\r\n\r\ndone",
        ),
    }
}

/// Another server, on a thread for each connection.
fn listen() -> (u16, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (sender, seen) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let sender = sender.clone();
            std::thread::spawn(move || answer_all(stream, &sender));
        }
    });
    (port, seen)
}

fn next(seen: &Seen) -> String {
    seen.recv_timeout(START).expect("the other server gets something")
}

/// The line, the headers and the body in chunks of the next answer, with whether the body is whole.
fn streamed(connection: &mut BufReader<TcpStream>) -> (String, String, bool) {
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert!(connection.read_line(&mut head).expect("a line") > 0, "the head is cut: {head}");
    }
    let mut body = Vec::new();
    let is_whole = loop {
        match next_chunk(connection) {
            Some(chunk) if chunk.is_empty() => break true,
            Some(chunk) => body.extend(chunk),
            None => break false,
        }
    };
    (head.to_ascii_lowercase(), String::from_utf8(body).expect("a text"), is_whole)
}

fn what_each_side_gets(server: &Server, seen: &Seen) {
    let mut connection = connect(server);
    for _ in 0..2 {
        send(
            &mut connection,
            b"POST /else/a%2Fb/c@d?x=1 HTTP/1.1\r\nHost: a.test\r\nContent-Length: 2\r\nConnection: keep-alive, X-Hop\r\n\
              X-Hop: 1\r\nTE: trailers\r\nKeep-Alive: timeout=5\r\nTrailer: x-sum\r\nUpgrade: other\r\n\
              Proxy-Authorization: Basic YTpi\r\nProxy-Connection: close\r\nCookie: k=v\r\n\r\nhi",
        );
        let (head, body, is_whole) = streamed(&mut connection);
        assert!(head.starts_with("http/1.1 201 ") && body == "done" && is_whole, "{head}{body}");
        assert!(head.contains("set-cookie: a=1\r\n") && head.contains("set-cookie: b=2\r\n"), "{head}");
        assert!(head.contains("x-content-type-options: nosniff\r\n"), "{head}");
        assert!(head.contains("x-frame-options: sameorigin\r\n"), "{head}");
        assert!(!head.contains("content-security-policy"), "the usual one is of the pages of the program: {head}");
        for name in ["x-inner", "keep-alive", "connection", "trailer", "upgrade", "proxy-authenticate", "te"] {
            assert!(!head.contains(&format!("\r\n{name}: ")), "{name}: {head}");
        }
        let got = next(seen);
        assert!(got.starts_with("post /in/a%2fb/c%40d?own=1&x=1 http/1.1\r\nhost: 127.0.0.1:"), "{got}");
        for field in
            ["x-forwarded-for: 127.0.0.1", "x-forwarded-proto: http", "x-forwarded-host: a.test", "cookie: k=v"]
        {
            assert!(got.contains(&format!("\r\n{field}\r\n")), "{field}: {got}");
        }
        for name in ["x-hop", "te", "keep-alive", "connection", "trailer", "upgrade", "transfer-encoding"] {
            assert!(!got.contains(&format!("\r\n{name}: ")), "{name}: {got}");
        }
        assert!(!got.contains("\r\nproxy-"), "{got}");
        assert_eq!(next(seen), "hi");
    }
}

/// What a client says of who asks counts only when the project trusts it.
fn who_asks(server: &Server, seen: &Seen, expected: [&str; 3]) {
    let mut connection = connect(server);
    send(
        &mut connection,
        b"GET /else/a HTTP/1.1\r\nHost: a.test\r\nX-Forwarded-For: 192.0.2.1\r\nX-Forwarded-Proto: https\r\n\
          X-Forwarded-Host: b.test\r\nX-Forwarded-Port: 1\r\n\r\n",
    );
    assert_eq!(streamed(&mut connection).1, "done");
    let got = next(seen);
    let said: Vec<&str> = got.split("\r\n").filter(|line| line.starts_with("x-forwarded-")).collect();
    let names = ["x-forwarded-for", "x-forwarded-proto", "x-forwarded-host"];
    let wanted: Vec<String> = names.iter().zip(expected).map(|(name, value)| format!("{name}: {value}")).collect();
    assert_eq!(said, wanted, "{got}");
    assert!(got.contains("\r\nhost: 127.0.0.1:"), "{got}");
    assert_eq!(next(seen), "");
}

/// A path that would leave the one of the destination goes nowhere.
fn a_path_that_leaves_its_place(server: &Server) {
    let status = |target: &str| {
        let mut connection = connect(server);
        send(&mut connection, format!("GET {target} HTTP/1.1\r\nHost: a\r\n\r\n").as_bytes());
        answer(&mut connection).0
    };
    for target in ["/else/a/..%2fx", "/else/a%5c..%5cx", "/else/..;a/x"] {
        assert_eq!(status(target), "HTTP/1.1 400 Bad Request", "{target}");
    }
    // The rules see `/x`, which is of the program.
    for target in ["/else/../x", "/else/%2e%2E/x"] {
        assert_eq!(status(target), status("/x"), "{target}");
    }
}

fn the_parts_of_a_body(server: &Server, seen: &Seen) {
    let mut connection = connect(server);
    let head = "POST /else/parts HTTP/1.1\r\nHost: a\r\nExpect: 100-continue\r\nTransfer-Encoding: chunked\r\n\r\n";
    send(&mut connection, head.as_bytes());
    let mut line = String::new();
    connection.read_line(&mut line).expect("a line");
    assert_eq!(line, "HTTP/1.1 100 Continue\r\n");
    connection.read_line(&mut line).expect("a line");
    send(&mut connection, b"3\r\nabc\r\n");
    let got = next(seen);
    assert!(got.contains("transfer-encoding: chunked\r\n") && !got.contains("expect"), "{got}");
    assert_eq!(next(seen), "abc", "it comes before the end of the body");
    send(&mut connection, b"2\r\nde\r\n");
    assert_eq!(next(seen), "de");
    send(&mut connection, LAST);
    assert_eq!(streamed(&mut connection).1, "done");
    assert_eq!(next(seen), "", "there is no more of it");
}

fn a_body_past_the_limit(server: &Server) {
    let mut connection = connect(server);
    let length = BODY_LIMIT + 1;
    send(&mut connection, format!("POST /else/a HTTP/1.1\r\nHost: a\r\nContent-Length: {length}\r\n\r\n").as_bytes());
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 413 Content Too Large");
}

fn servers_that_fail(server: &Server, seen: &Seen) {
    for target in ["/closed", "/else/wrong"] {
        let mut connection = connect(server);
        send(&mut connection, format!("GET {target} HTTP/1.1\r\nHost: a\r\n\r\n").as_bytes());
        let (status, headers, _) = answer(&mut connection);
        assert_eq!(status, "HTTP/1.1 502 Bad Gateway", "{target}");
        // It is an answer of this server.
        assert!(headers.iter().any(|header| header.starts_with("content-security-policy: ")), "{headers:?}");
    }
    assert!(next(seen).starts_with("get /in/wrong"));
    assert_eq!(next(seen), "");
    let mut connection = connect(server);
    let begin = Instant::now();
    send(&mut connection, b"GET /else/silent HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 504 Gateway Timeout");
    assert!(begin.elapsed() >= REQUEST, "{:?}", begin.elapsed());
    assert!(next(seen).starts_with("get /in/silent"));
    assert_eq!([next(seen), next(seen)], ["", "over true"], "nobody waits for it");
    // The answer has begun, so the client sees that it is cut.
    let mut connection = connect(server);
    send(&mut connection, b"GET /else/cut HTTP/1.1\r\nHost: a\r\n\r\n");
    let (_, body, is_whole) = streamed(&mut connection);
    assert_eq!((body.as_str(), is_whole), ("abc", false));
    assert!(next(seen).starts_with("get /in/cut"));
    assert_eq!(next(seen), "");
}

fn answers_that_go_on(server: &Server, seen: &Seen) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /else/moved HTTP/1.1\r\nHost: a\r\n\r\n");
    let (head, ..) = streamed(&mut connection);
    assert!(head.starts_with("http/1.1 302 ") && head.contains("location: http://127.0.0.1:1/away\r\n"), "{head}");
    assert!(next(seen).starts_with("get /in/moved"));
    assert_eq!(next(seen), "");
    send(&mut connection, b"GET /else/slow HTTP/1.1\r\nHost: a\r\n\r\n");
    let (_, body, is_whole) = streamed(&mut connection);
    assert_eq!((body.as_str(), is_whole), ("first second", true));
    assert!(next(seen).starts_with("get /in/slow"));
    assert_eq!(next(seen), "");
    // The other server knows that the client has left.
    send(&mut connection, b"GET /else/endless HTTP/1.1\r\nHost: a\r\n\r\n");
    assert!(next(seen).starts_with("get /in/endless"));
    assert_eq!(next(seen), "");
    let mut line = String::new();
    while line != "abc\r\n" {
        line.clear();
        assert!(connection.read_line(&mut line).expect("a line") > 0);
    }
    drop(connection);
    assert_eq!(next(seen), "over true");
}

fn a_client_of_http2(server: &Server, seen: &Seen) {
    let (mut connection, mut encoder) = connect_http2(server, 65_535);
    let request = get(&mut encoder, 1, "/else/a");
    send(&mut connection, &request);
    let mut body = Vec::new();
    loop {
        let (kind, flags, stream, payload) = next_frame(&mut connection);
        if kind == frames::DATA && stream == 1 {
            body.extend(payload);
            if flags & flag::END_STREAM != 0 {
                break;
            }
        }
    }
    assert_eq!(body, b"done");
    let got = next(seen);
    assert!(got.starts_with("get /in/a?own=1 http/1.1\r\n") && got.contains("\r\nx-forwarded-host: a\r\n"), "{got}");
    assert_eq!(next(seen), "");
    send(&mut connection, &frame(frames::PING, 0, 0, &[0; 8]));
    assert!(std::iter::repeat_with(|| next_frame(&mut connection)).any(|found| found.0 == frames::PING));
}

pub(super) fn a_server_with_another_behind() {
    let (port, seen) = listen();
    let variables = [(VARIABLE, port.to_string()), (CLOSED, free_port().to_string())];
    let server = start_with(&variables);
    requests_of_one_connection(&server);
    what_each_side_gets(&server, &seen);
    who_asks(&server, &seen, ["192.0.2.1", "https", "b.test"]);
    a_path_that_leaves_its_place(&server);
    the_parts_of_a_body(&server, &seen);
    a_body_past_the_limit(&server);
    servers_that_fail(&server, &seen);
    answers_that_go_on(&server, &seen);
    a_client_of_http2(&server, &seen);
    let [other, closed] = variables;
    let server = start_with(&[other, closed, (TRUSTED, "10.0.0.0/8".to_owned())]);
    who_asks(&server, &seen, ["127.0.0.1", "http", "a.test"]);
    assert!(seen.try_recv().is_err(), "the other server got nothing else");
}
