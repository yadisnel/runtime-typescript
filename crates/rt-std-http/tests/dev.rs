//! What a development build answers on its own for `rt dev` (041 `contracts/api-rt-dev.md`).

use std::net::IpAddr;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_http::dev::{Answer, BUILD_VARIABLE, CLIENT_PATH, Dev, HOST_VARIABLE, SOCKET_PATH, SOCKET_VARIABLE};

const HERE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

fn dev() -> Dev {
    Dev { socket: "/tmp/dev.sock".to_owned(), build: 7, is_open: false }
}

fn fields(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

fn get(target: &str, headers: &[(&str, &str)]) -> Request {
    Request { headers: fields(headers), ..Request::new("GET", target) }
}

const HANDSHAKE: [(&str, &str); 6] = [
    ("Host", "localhost:3000"),
    ("Origin", "http://localhost:3000"),
    ("Upgrade", "websocket"),
    ("Connection", "keep-alive, Upgrade"),
    ("Sec-WebSocket-Version", "13"),
    ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
];

/// The handshake with `value` in the field `name`, or without it.
fn handshake(name: &str, value: Option<&str>) -> Request {
    let changed = HANDSHAKE
        .iter()
        .filter_map(|&(own, given)| if own == name { value.map(|value| (own, value)) } else { Some((own, given)) });
    get(SOCKET_PATH, &changed.collect::<Vec<_>>())
}

fn status(answer: Option<Answer>) -> u16 {
    match answer {
        Some(Answer::Whole(answer)) => answer.status,
        Some(Answer::Socket(_)) => 101,
        None => 0,
    }
}

#[test]
fn the_variables_say_who_started_the_program() {
    let with = |host: &'static str| {
        move |name: &str| {
            let values = [(SOCKET_VARIABLE, "/tmp/dev.sock"), (BUILD_VARIABLE, "7"), (HOST_VARIABLE, host)];
            values.iter().find(|(own, _)| *own == name).map(|(_, value)| (*value).to_owned())
        }
    };
    assert_eq!(Dev::of(with("")), Some(dev()));
    assert_eq!(Dev::of(with("0.0.0.0")), Some(Dev { is_open: true, ..dev() }));
    assert_eq!(Dev::of(|_| None), None);
    assert_eq!(Dev::of(|_| Some("x".to_owned())), None);
}

#[test]
fn the_other_paths_are_of_the_program() {
    for target in ["/", "/_rt/dev", "/_rt/dev/ws2", "/_rt/dev/client.js/x", "/?/_rt/dev/ws"] {
        assert_eq!(dev().answer(&get(target, &[]), HERE), None, "{target}");
    }
}

#[test]
fn the_client_is_a_script_that_nobody_keeps() {
    let request = get(&format!("{CLIENT_PATH}?build=7"), &[("Host", "localhost:3000")]);
    let Some(Answer::Whole(answer)) = dev().answer(&request, HERE) else { panic!("a script") };
    assert_eq!(answer.status, 200);
    assert_eq!(
        answer.headers,
        fields(&[("Content-Type", "text/javascript; charset=utf-8"), ("Cache-Control", "no-store")])
    );
    assert!(String::from_utf8(answer.body).expect("a text").contains(SOCKET_PATH));
}

#[test]
fn other_machines_get_nothing_unless_a_host_was_asked_for() {
    let other: IpAddr = "192.0.2.1".parse().expect("an address");
    let mapped: IpAddr = "::ffff:127.0.0.1".parse().expect("an address");
    let request = handshake("", None);
    assert_eq!(status(dev().answer(&request, HERE)), 101);
    assert_eq!(status(dev().answer(&request, mapped)), 101);
    assert_eq!(status(dev().answer(&request, other)), 403);
    assert_eq!(status(dev().answer(&get(CLIENT_PATH, &[]), other)), 403);
    assert_eq!(status(Dev { is_open: true, ..dev() }.answer(&request, other)), 101);
}

#[test]
fn a_process_that_leaves_sends_a_browser_to_the_next_one() {
    let mode = ("Sec-Fetch-Mode", "navigate");
    let page = ("Accept", "text/html,application/xhtml+xml");
    for request in [get("/a?b=1", &[mode]), get("/a?b=1", &[page]), get("/_rt/dev/client.js", &[mode])] {
        let Some(Answer::Whole(answer)) = Dev::moved(&request) else { panic!("{request:?} is not sent") };
        assert_eq!((answer.status, answer.body.len()), (307, 0));
        assert_eq!(answer.headers, fields(&[("Location", &request.target), ("Cache-Control", "no-store")]));
    }
    // Another client, a WebSocket, a target that is another site and a request with a body.
    let post = Request { headers: fields(&[mode]), ..Request::new("POST", "/a") };
    let others = [get("/a", &[("Accept", "*/*")]), handshake("Accept", None), get("//evil.example/", &[mode]), post];
    for request in others {
        assert_eq!(Dev::moved(&request), None, "{request:?}");
    }
    let socket =
        Request { headers: [fields(&[mode]), fields(&HANDSHAKE)].concat(), ..Request::new("GET", SOCKET_PATH) };
    assert_eq!(Dev::moved(&socket), None);
}

#[test]
fn a_web_socket_starts_with_the_answer_of_its_key() {
    let answer = dev().answer(&handshake("", None), HERE);
    let expected = fields(&[
        ("Upgrade", "websocket"),
        ("Connection", "Upgrade"),
        ("Sec-WebSocket-Accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
    ]);
    assert_eq!(answer, Some(Answer::Socket(expected)));
}

#[test]
fn a_wrong_handshake_and_another_site_are_refused() {
    let cases = [
        ("Upgrade", None, 426),
        ("Sec-WebSocket-Version", Some("8"), 426),
        ("Sec-WebSocket-Key", Some("x"), 400),
        ("Origin", Some("http://evil.example"), 403),
        ("Origin", Some("null"), 403),
        ("Origin", None, 403),
        ("Host", None, 403),
        ("Host", Some("localhost:3001"), 403),
        ("Origin", Some("https://LOCALHOST:3000"), 101),
    ];
    for (name, value, expected) in cases {
        assert_eq!(status(dev().answer(&handshake(name, value), HERE)), expected, "{name}: {value:?}");
    }
}

fn page(body: &str, headers: &[(&str, &str)]) -> Response {
    Response { status: 200, headers: fields(headers), body: body.as_bytes().to_vec() }
}

fn with_client(body: &str, headers: &[(&str, &str)]) -> String {
    String::from_utf8(dev().with_client(page(body, headers)).body).expect("a text")
}

const HTML: (&str, &str) = ("content-type", "Text/HTML; charset=utf-8");

#[test]
fn a_page_has_the_client_before_the_end_of_its_body() {
    let script = "<script src=\"/_rt/dev/client.js?build=7\"></script>";
    let cases = [
        ("<body>a</body></html>", format!("<body>a{script}</body></html>")),
        ("<!-- </body> --><p>é</BODY>", format!("<!-- </body> --><p>é{script}</BODY>")),
        ("<p>a", format!("<p>a{script}")),
    ];
    for (body, expected) in cases {
        assert_eq!(with_client(body, &[HTML]), expected);
    }
}

#[test]
fn what_is_no_page_goes_as_it_is() {
    let cases: [&[(&str, &str)]; 3] =
        [&[], &[("Content-Type", "application/json")], &[HTML, ("Content-Encoding", "gzip")]];
    for headers in cases {
        assert_eq!(with_client("</body>", headers), "</body>");
    }
    assert_eq!(with_client("", &[HTML]), "");
}

#[test]
fn the_script_has_the_nonce_of_the_policy() {
    let policy = |policy: &'static str| with_client("", &[HTML, ("Content-Security-Policy", policy)]);
    assert_eq!(policy("script-src 'nonce-aB+/='"), "", "an empty page has no script");
    let policy = |policy: &'static str| with_client("a", &[HTML, ("Content-Security-Policy", policy)]);
    assert!(policy("script-src 'nonce-aB+/=' 'self'").starts_with("a<script nonce=\"aB+/=\" src="));
    for other in ["script-src 'self'", "script-src 'nonce-'", "script-src 'nonce-a\"b'", "script-src 'nonce-a"] {
        assert!(policy(other).starts_with("a<script src="), "{other}");
    }
}

#[test]
fn a_page_that_changes_loses_what_told_its_old_bytes() {
    let given = [HTML, ("Content-Length", "1"), ("ETag", "\"x\""), ("Vary", "Accept")];
    let changed = dev().with_client(page("a", &given));
    assert_eq!(changed.headers, fields(&[HTML, ("Vary", "Accept")]));
    assert_eq!(changed.status, 200);
}

#[test]
fn a_page_in_chunks_gets_the_element_of_the_client() {
    let mut headers = fields(&[HTML, ("Content-Length", "1"), ("Content-Security-Policy", "script-src 'nonce-a'")]);
    let script = dev().script(&mut headers).expect("a page");
    assert_eq!(script, b"<script nonce=\"a\" src=\"/_rt/dev/client.js?build=7\"></script>");
    assert_eq!(headers, fields(&[HTML, ("Content-Security-Policy", "script-src 'nonce-a'")]));
    let mut text = fields(&[("Content-Type", "text/plain"), ("Content-Length", "1")]);
    assert_eq!(dev().script(&mut text), None);
    assert_eq!(text, fields(&[("Content-Type", "text/plain"), ("Content-Length", "1")]));
}

#[test]
fn only_a_name_of_this_machine_leads_to_the_client() {
    let with = |dev: &Dev, host: &str| status(dev.answer(&get(CLIENT_PATH, &[("Host", host)]), HERE));
    for host in
        ["localhost", "LocalHost:3000", "app.localhost:80", "127.0.0.1:3000", "127.8.8.8", "[::1]:3000", "[::1]"]
    {
        assert_eq!(with(&dev(), host), 200, "{host}");
    }
    for host in ["", "evil.example:3000", "localhost.evil.example", "192.0.2.1", "[2001:db8::1]:3000", "[::1", "::1"] {
        assert_eq!(with(&dev(), host), 403, "{host}");
        assert_eq!(with(&Dev { is_open: true, ..dev() }, host), 200, "{host}");
    }
}
