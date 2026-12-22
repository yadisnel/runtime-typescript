//! The server over HTTP, on loopback only.

use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_mcp::http::{answer, serve};

use crate::support::{Project, at, json, modern, text};

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

fn post(body: &str, headers: &[(&str, &str)]) -> Request {
    let request = Request { body: body.as_bytes().to_vec(), ..Request::new("POST", "/mcp") };
    let request = request.header("Host", "127.0.0.1:7777").header("Content-Type", "application/json");
    headers.iter().fold(request, |request, (name, value)| request.header(name, value))
}

fn asked(request: &Request) -> Response {
    answer(&Project::new(&[]).server(), request)
}

fn header<'r>(response: &'r Response, name: &str) -> Option<&'r str> {
    response.headers.iter().find(|(given, _)| given == name).map(|(_, value)| value.as_str())
}

#[test]
fn a_request_has_its_answer_in_one_body() {
    let response = asked(&post(PING, &[]));
    assert_eq!((response.status, header(&response, "Content-Type")), (200, Some("application/json")));
    assert_eq!(
        json(&String::from_utf8(response.body).expect("UTF-8")),
        json(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#)
    );
    let response = asked(&post(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, &[]));
    assert_eq!((response.status, response.body.len()), (202, 0));
}

#[test]
fn a_page_of_the_web_cannot_call_it() {
    for origin in ["https://example.com", "null", "http://127.0.0.1.example.com", "http://localhost.example.com:80"] {
        assert_eq!(asked(&post(PING, &[("Origin", origin)])).status, 403, "{origin}");
    }
    for origin in ["http://localhost:3000", "http://127.0.0.1", "http://[::1]:80"] {
        assert_eq!(asked(&post(PING, &[("Origin", origin)])).status, 200, "{origin}");
    }
    let rebound = Request { body: PING.into(), ..Request::new("POST", "/mcp") };
    let rebound = rebound.header("Content-Type", "application/json");
    assert_eq!(asked(&rebound.clone().header("Host", "example.com")).status, 403);
    assert_eq!(asked(&rebound).status, 403, "a request without `Host`");
}

#[test]
fn what_is_not_a_message_to_the_server_is_refused() {
    let request = |method: &str, target: &str| Request::new(method, target).header("Host", "localhost:7777");
    for method in ["GET", "DELETE"] {
        let response = asked(&request(method, "/mcp"));
        assert_eq!((response.status, header(&response, "Allow")), (405, Some("POST")), "{method}");
    }
    assert_eq!(asked(&request("POST", "/other")).status, 404);
    let plain = request("POST", "/mcp").header("Content-Type", "text/plain");
    assert_eq!(asked(&plain).status, 415);
    assert_eq!(asked(&post("{", &[])).status, 400);
    assert_eq!(asked(&post(PING, &[("MCP-Protocol-Version", "2020-01-01")])).status, 400);
    assert_eq!(asked(&post(PING, &[("MCP-Protocol-Version", "2025-06-18")])).status, 200);
}

#[test]
fn the_headers_say_what_the_body_says() {
    let call = modern("2026-07-28", &[("uri", "rt://config".into())]);
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{call}}}"#);
    let all = [("MCP-Protocol-Version", "2026-07-28"), ("Mcp-Method", "resources/read"), ("Mcp-Name", "rt://config")];
    assert_eq!(asked(&post(&body, &all)).status, 200);
    let coded = [all[0], all[1], ("Mcp-Name", "=?base64?cnQ6Ly9jb25maWc=?=")];
    assert_eq!(asked(&post(&body, &coded)).status, 200);
    let wrong = [
        vec![all[0], all[1]],
        vec![all[0], all[2]],
        vec![all[1], all[2]],
        vec![all[0], ("Mcp-Method", "tools/list"), all[2]],
        vec![all[0], all[1], ("Mcp-Name", "rt://routes")],
        vec![("MCP-Protocol-Version", "2025-11-25"), all[1], all[2]],
    ];
    for headers in wrong {
        let response = asked(&post(&body, &headers));
        let said = json(&String::from_utf8(response.body).expect("UTF-8"));
        assert_eq!((response.status, at(&said, "error/code").as_i64()), (400, Some(-32020)), "{headers:?}");
    }
}

#[test]
fn an_error_of_the_protocol_has_its_status() {
    let ask = |version: &str, method: &str| {
        let params = modern(version, &[]);
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
        asked(&post(&body, &[("MCP-Protocol-Version", version), ("Mcp-Method", method)])).status
    };
    assert_eq!(ask("2026-07-28", "tools/list"), 200);
    assert_eq!(ask("2026-07-28", "tools/other"), 404);
    assert_eq!(ask("2099-01-01", "tools/list"), 400);
    let bare = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    assert_eq!(asked(&post(bare, &[("MCP-Protocol-Version", "2026-07-28")])).status, 400, "the body has no revision");
}

#[test]
fn it_serves_several_connections_at_once() {
    let project = Project::new(&[]);
    let server = project.server();
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    std::thread::spawn(move || serve(&listener, &server));
    let mut idle = TcpStream::connect(address).expect("a connection");
    idle.write_all(b"POST /mcp HTTP/1.1\r\n").expect("half a request");
    let mut stream = TcpStream::connect(address).expect("a connection");
    let head = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n";
    let one = format!("{head}Content-Length: {}\r\n\r\n{PING}", PING.len());
    let last = format!("{head}Connection: close\r\nContent-Length: {}\r\n\r\n{PING}", PING.len());
    stream.write_all(format!("{one}{last}").as_bytes()).expect("two requests");
    let mut out = String::new();
    stream.read_to_string(&mut out).expect("the answers");
    assert_eq!(out.matches("HTTP/1.1 200").count(), 2, "{out}");
    let body = out.rsplit("\r\n\r\n").next().expect("a body");
    assert_eq!(text(&json(body), "jsonrpc"), "2.0");
}
