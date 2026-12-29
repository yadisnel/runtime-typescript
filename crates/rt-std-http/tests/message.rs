//! Requests and answers between the protocol and the program (014 FR-001).

use std::net::{IpAddr, Ipv4Addr};

use rt_abi::request_entry::{Failure, Reply};
use rt_http_proto::http1::Request;
use rt_std_http::message::{problem, received, response};
use rt_std_http::sender::Client;

const ADDRESS: &str = "127.0.0.1:3000";

/// Who sends the requests.
const fn client() -> Client {
    Client::direct(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)))
}

fn url(target: &str, host: &str) -> Result<String, u16> {
    received(Request::new("GET", target).header("Host", host), &client(), ADDRESS).map(|received| received.url)
}

#[test]
fn the_url_has_the_host_and_the_target() {
    for (target, host, expected) in [
        ("/", "a.test", "http://a.test/"),
        ("/a/../b?c=1", "A.test:80", "http://a.test/b?c=1"),
        ("//x", "a.test:8080", "http://a.test:8080//x"),
        ("*", "a.test", "http://a.test/*"),
        ("/a", "", "http://127.0.0.1:3000/a"),
        ("http://b.test/x", "a.test", "http://b.test/x"),
    ] {
        assert_eq!(url(target, host), Ok(expected.to_owned()), "{target} at {host}");
    }
    let without = received(Request::new("GET", "/"), &client(), ADDRESS).map(|received| received.url);
    assert_eq!(without, Ok("http://127.0.0.1:3000/".to_owned()));
}

#[test]
fn a_proxy_says_the_scheme_and_the_host_of_the_url() {
    let behind = Client { scheme: Some("https"), host: Some("shop.test".to_owned()), ..client() };
    let found = received(Request::new("GET", "/a").header("Host", "10.0.0.2:3000"), &behind, ADDRESS);
    let found = found.map(|received| (received.url, received.address));
    assert_eq!(found, Ok(("https://shop.test/a".to_owned(), "192.0.2.1".to_owned())));
}

#[test]
fn a_request_without_a_right_url_is_a_bad_one() {
    for (target, host) in [("/", "a b"), ("/", "[::"), ("ftp://b.test/", "a"), ("http://u:p@b.test/", "a"), ("x", "a")]
    {
        assert_eq!(url(target, host), Err(400), "{target} at {host}");
    }
}

#[test]
fn some_methods_are_for_no_program() {
    for method in ["CONNECT", "TRACE", "TRACK"] {
        let request = Request::new(method, "/").header("Host", "a");
        assert_eq!(received(request, &client(), ADDRESS).err(), Some(501), "{method}");
    }
}

#[test]
fn a_compressed_body_is_for_no_program() {
    let status = |encoding: &str, body: &[u8]| {
        let request = Request::new("POST", "/").header("Host", "a").header("Content-Encoding", encoding);
        received(request.body(body.to_vec()), &client(), ADDRESS).err()
    };
    for encoding in ["gzip", "br", "Identity, zstd", "other"] {
        assert_eq!(status(encoding, b"x"), Some(415), "{encoding}");
    }
    assert_eq!([status("gzip", b""), status("identity", b"x"), status("", b"x")], [None; 3]);
}

#[test]
fn a_header_has_a_character_for_each_byte() {
    let request = Request::new("POST", "/").header("X-Name", "é").body(b"hi".to_vec());
    let received = received(request, &client(), ADDRESS).expect("a right request");
    assert_eq!(received.headers, [("X-Name".to_owned(), "Ã©".to_owned())]);
    assert_eq!((received.method.as_str(), received.body.as_slice()), ("POST", b"hi".as_slice()));
}

#[test]
fn an_answer_gives_back_the_bytes_of_its_headers() {
    let headers = [("a", "Ã©"), ("b", "é"), ("c", "x")].map(|(name, value)| (name.to_owned(), value.to_owned()));
    let reply = Reply { status: 201, reason: "Made".to_owned(), headers: headers.to_vec(), body: b"x".to_vec() };
    let (response, reason) = response(reply);
    let values: Vec<&str> = response.headers.iter().map(|(_, value)| value.as_str()).collect();
    assert_eq!(values, ["é", "é", "x"]);
    assert_eq!((response.status, reason.as_str(), response.body.as_slice()), (201, "Made", b"x".as_slice()));
}

fn failure(status: u16, detail: &str) -> Failure {
    Failure { status, detail: detail.to_owned(), headers: Vec::new(), stack: String::new() }
}

#[test]
fn an_error_is_a_problem_document() {
    let text = |failure| String::from_utf8(problem(failure).body).expect("a text");
    let internal = text(Failure::of_program("Error: secret".to_owned()));
    assert_eq!(internal, r#"{"type":"about:blank","title":"Internal Server Error","status":500}"#);
    let told = text(failure(404, "no \"a\"\n"));
    assert_eq!(told, r#"{"type":"about:blank","title":"Not Found","status":404,"detail":"no \"a\"\n"}"#);
}

#[test]
fn an_error_has_the_headers_of_the_program_and_the_type_of_the_document() {
    let headers = [("Retry-After", "5"), ("content-type", "text/html")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
    let answer = problem(Failure { headers, ..failure(429, "") });
    let given: Vec<(&str, &str)> = answer.headers.iter().map(|(name, value)| (&**name, &**value)).collect();
    assert_eq!(given, [("Content-Type", "application/problem+json"), ("Retry-After", "5")]);
    assert_eq!(answer.status, 429);
}
