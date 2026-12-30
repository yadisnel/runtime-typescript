//! A server that takes what a program sends to a collector or to a tracker, and answers that it has it.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);
/// The time without spans after which no more are expected.
const QUIET: Duration = Duration::from_millis(500);

/// The server, which ends with its test.
#[derive(Debug)]
pub struct Collector {
    /// Where it listens.
    pub address: SocketAddr,
    came: Receiver<(String, String)>,
}

impl Collector {
    /// Starts one at a free port.
    ///
    /// # Panics
    ///
    /// Panics when no port is free.
    #[must_use]
    pub fn start() -> Self {
        Self::at(SocketAddr::from(([127, 0, 0, 1], 0)))
    }

    /// Starts one at `address`.
    ///
    /// # Panics
    ///
    /// Panics when it is taken.
    #[must_use]
    pub fn at(address: SocketAddr) -> Self {
        let listener = TcpListener::bind(address).expect("a listener");
        let address = listener.local_addr().expect("an address");
        let (sender, came) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let sender = sender.clone();
                std::thread::spawn(move || take(stream, &sender));
            }
        });
        Self { address, came }
    }

    /// The head and the body of the next request, or nothing when none comes in `patience`.
    #[must_use]
    pub fn next(&self, patience: Duration) -> Option<(String, String)> {
        self.came.recv_timeout(patience).ok()
    }

    /// The spans that come until there are `count` of them and no other one follows.
    ///
    /// # Panics
    ///
    /// When another number of them comes, or something else than traces.
    #[must_use]
    pub fn spans(&self, count: usize) -> Vec<Span> {
        let (mut found, end) = (Vec::new(), Instant::now() + PATIENCE);
        while Instant::now() < end {
            match self.next(QUIET) {
                Some((head, body)) => {
                    assert!(head.starts_with("POST /v1/traces HTTP/1.1\r\n"), "{head}");
                    found.extend(spans_of(&body));
                }
                None if found.len() >= count => break,
                None => {}
            }
        }
        assert_eq!(found.len(), count, "{found:#?}");
        found
    }
}

/// Gives the head and the body of each request that comes in `stream`, and answers it.
fn take(stream: TcpStream, came: &Sender<(String, String)>) {
    let mut stream = BufReader::new(stream);
    loop {
        let (mut head, mut length) = (String::new(), 0);
        while !head.ends_with("\r\n\r\n") {
            let mut line = String::new();
            if !stream.read_line(&mut line).is_ok_and(|read| read > 0) {
                return;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().expect("a length");
            }
            head.push_str(&line);
        }
        let mut body = vec![0; length];
        if stream.read_exact(&mut body).is_err() {
            return;
        }
        if came.send((head, String::from_utf8(body).expect("a text"))).is_err() {
            return;
        }
        if stream.get_mut().write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n").is_err() {
            return;
        }
    }
}

/// A span as OTLP has it in JSON.
#[derive(Debug)]
pub struct Span {
    /// The trace that it is part of.
    pub trace: String,
    /// Its own identifier.
    pub id: String,
    /// The identifier of its parent, or nothing.
    pub parent: String,
    /// What it is called.
    pub name: String,
    /// Its JSON, and what follows it.
    pub text: String,
}

/// The text of the field `name` of the span that begins `text`, before its events and its attributes.
fn field(text: &str, name: &str) -> String {
    let start = format!("\"{name}\":\"");
    let head = text.split("\"attributes\":").next().unwrap_or(text);
    head.split_once(&start)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(value, _)| value.to_owned())
        .unwrap_or_default()
}

fn spans_of(body: &str) -> Vec<Span> {
    body.split("{\"traceId\":")
        .skip(1)
        .map(|rest| {
            let text = format!("{{\"traceId\":{rest}");
            Span {
                trace: field(&text, "traceId"),
                id: field(&text, "spanId"),
                parent: field(&text, "parentSpanId"),
                name: field(&text, "name"),
                text,
            }
        })
        .collect()
}

/// The only span with that name.
///
/// # Panics
///
/// When there is none, or there are two.
#[must_use]
pub fn one<'a>(spans: &'a [Span], name: &str) -> &'a Span {
    let mut named = spans.iter().filter(|span| span.name == name);
    let span = named.next().unwrap_or_else(|| panic!("no {name}: {spans:#?}"));
    assert!(named.next().is_none(), "two of {name}: {spans:#?}");
    span
}
