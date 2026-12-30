//! The line of the log of each request (033 FR-010), which the server writes to its standard output.

use std::io::{BufRead as _, BufReader};
use std::process::ChildStdout;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rt_abi::request_entry::{Logged, set_logged, set_route};

use super::{START, Server, answer, answer_bytes, connect, film, say, send};

const WARN: u8 = 3;
const PATTERN: &str = "/routed/:x";
const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
/// The body that the program writes in chunks.
const CHUNKS: &str = "first second";
/// The digits of the id of a trace.
const TRACE_DIGITS: usize = 32;

/// What a server has written.
#[derive(Clone, Default)]
pub(super) struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    /// Keeps the lines of `output` until its end.
    pub(super) fn of(output: ChildStdout) -> Self {
        let lines = Self::default();
        let own = lines.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                own.0.lock().unwrap_or_else(PoisonError::into_inner).push(line);
            }
        });
        lines
    }

    fn count(&self, part: &str) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|line| line.contains(part)).count()
    }

    /// The first line with `part`, once the server has written it.
    fn find(&self, part: &str) -> String {
        let start = Instant::now();
        loop {
            let lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(line) = lines.iter().find(|line| line.contains(part)) {
                return line.clone();
            }
            assert!(start.elapsed() < START, "no line has {part}: {lines:?}");
            drop(lines);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The requests whose program says something of their line; whether `path` is one of them.
pub(super) fn fetch(id: i64, path: &str) -> bool {
    match path {
        "/routed/1" => set_route(id, PATTERN.to_owned()),
        "/silent" => set_logged(id, Logged::Never),
        "/loud" => set_logged(id, Logged::At(WARN)),
        _ => return false,
    }
    say(id, b"said");
    true
}

/// Asks for `target` in a connection of its own, and gives the body.
fn ask(server: &Server, target: &str, more: &str) -> Vec<u8> {
    let mut connection = connect(server);
    send(&mut connection, format!("GET {target} HTTP/1.1\r\nHost: a\r\n{more}\r\n").as_bytes());
    answer_bytes(&mut connection).2
}

/// Before the other tests, for the first line of a path is the one that is looked at.
pub(super) fn a_line_of_each_request(server: &Server) {
    let lines = &server.2;
    let body = ask(server, "/whole?code=1", &format!("traceparent: 00-{TRACE}-00f067aa0ba902b7-01\r\n"));
    let line = lines.find(r#""path":"/whole""#);
    let trace = format!(r#""trace_id":"{TRACE}","method":"GET","path":"/whole","status":201,"duration_ms":"#);
    assert!(line.contains(&trace) && line.ends_with(&format!(r#","bytes":{}}}"#, body.len())), "{line}");
    assert!(line.contains(r#""level":"info","msg":"request","module":"rt:http","core":"#), "{line}");
    ask(server, "/routed/1", "");
    let line = lines.find(PATTERN);
    assert!(line.contains(r#""method":"GET","route":"/routed/:x","status":200,"#) && !line.contains("path"), "{line}");
    ask(server, "/silent", "");
    ask(server, "/loud", "");
    assert!(lines.find("/loud").contains(r#""level":"warn""#));
    assert_eq!(lines.count("/silent"), 0);
}

/// The bytes are those of the body, wherever it comes from.
pub(super) fn the_bytes_of_each_body(server: &Server) {
    let lines = &server.2;
    let length = film().len();
    for (path, bytes) in [("/film", length), ("/_a/a.11111111.png", "small".len()), ("/_a/b.22222222.png", length)] {
        ask(server, path, "");
        let line = lines.find(&format!(r#""method":"GET","path":"{path}","status":200,"#));
        assert!(line.ends_with(&format!(r#","bytes":{bytes}}}"#)), "{line}");
    }
    let mut connection = connect(server);
    send(&mut connection, b"HEAD /film HTTP/1.1\r\nHost: a\r\n\r\nGET /chunks HTTP/1.1\r\nHost: a\r\n\r\n");
    for (part, bytes) in [(r#""method":"HEAD","path":"/film""#, 0), (r#""path":"/chunks""#, CHUNKS.len())] {
        let line = lines.find(part);
        assert!(line.ends_with(&format!(r#","bytes":{bytes}}}"#)), "{line}");
    }
}

/// After the other tests, whose requests ended in every way.
pub(super) fn the_ends_of_the_requests(server: &Server) {
    let lines = &server.2;
    for (method, path, status) in [
        ("TRACE", "/", 501),
        ("GET", "/fail", 500),
        ("GET", "/late", 504),
        ("GET", "/quick", 504),
        ("GET", "/left", 499),
        ("GET", "/endless", 200),
    ] {
        let line = lines.find(&format!(r#""method":"{method}","path":"{path}","status":{status},"#));
        let trace = line.split(r#""trace_id":""#).nth(1).and_then(|rest| rest.split('"').next());
        assert_eq!(trace.map(str::len), Some(TRACE_DIGITS), "{line}");
    }
    let mut connection = connect(server);
    send(&mut connection, b"GET /last HTTP/1.1\r\nHost: a\r\n\r\nGET /end HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!([answer(&mut connection).0, answer(&mut connection).0], ["HTTP/1.1 201 Made"; 2]);
    lines.find(r#""path":"/end""#);
    assert_eq!(lines.count(r#""path":"/last""#), 1, "a request has one line");
}
