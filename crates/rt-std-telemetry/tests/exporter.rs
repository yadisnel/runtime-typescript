//! The exporter against a collector of this program.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rt_std_telemetry::exporter::{Exporter, Options};
use rt_std_telemetry::otlp::Encoding;
use rt_std_telemetry::spans::Span;

const LONG: Duration = Duration::from_secs(3600);

/// Reads a request as its lines and its body.
fn request(stream: &mut BufReader<TcpStream>) -> Option<(String, String)> {
    let (mut head, mut length) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        let line = line.to_ascii_lowercase();
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
        head.push_str(&line);
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    Some((head, String::from_utf8_lossy(&body).into_owned()))
}

fn talk(stream: TcpStream, answers: &mut impl Iterator<Item = &'static str>, says: &Sender<(String, String)>) {
    let mut stream = BufReader::new(stream);
    while let Some(came) = request(&mut stream) {
        let answer = answers.next().unwrap_or("200 OK\r\n");
        // The test ends before the collector.
        let _ = says.send(came);
        if write!(stream.get_mut(), "HTTP/1.1 {answer}content-length: 0\r\n\r\n").is_err() {
            return;
        }
    }
}

/// A collector that gives `answers` and then 200, with its port and what comes to it.
fn collector(answers: &'static [&'static str]) -> (u16, Receiver<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, came) = channel();
    std::thread::spawn(move || {
        let mut answers = answers.iter().copied();
        while let Ok((stream, _)) = listener.accept() {
            talk(stream, &mut answers, &says);
        }
    });
    (port, came)
}

fn options(port: u16) -> Options {
    Options {
        is_tls: false,
        host: "127.0.0.1".to_owned(),
        port,
        path: "/v1/traces".to_owned(),
        headers: vec![("x-key".to_owned(), "one".to_owned())],
        encoding: Encoding::Json,
        resource: Vec::new(),
        interval: LONG,
    }
}

fn span(name: &str) -> Span {
    Span {
        trace_id: [1; 16],
        span_id: [2; 8],
        parent_id: None,
        state: String::new(),
        name: name.to_owned(),
        kind: 1,
        start: 1,
        end: 2,
        attributes: Vec::new(),
        events: Vec::new(),
        failure: None,
    }
}

#[test]
fn a_flush_sends_the_spans_of_every_core() {
    let (port, came) = collector(&[]);
    let exporter = Exporter::start(options(port)).expect("a thread");
    let (one, other) = (exporter.core(), exporter.core());
    one.push(span("first"));
    other.push(span("second"));
    exporter.flush();
    let (head, body) = came.try_recv().expect("a request");
    assert!(head.starts_with("post /v1/traces http/1.1\r\n"), "{head}");
    assert!(head.contains("content-type: application/json\r\n") && head.contains("x-key: one\r\n"), "{head}");
    assert!(body.contains("first") && body.contains("second"), "{body}");
    exporter.flush();
    assert!(came.try_recv().is_err(), "there was nothing to send");
    assert_eq!(exporter.dropped(), 0);
}

#[test]
fn a_busy_collector_gets_them_again_and_one_that_refuses_does_not() {
    let (port, came) = collector(&["503 Busy\r\nretry-after: 0\r\n", "200 OK\r\n", "400 Bad\r\n"]);
    let exporter = Exporter::start(options(port)).expect("a thread");
    let core = exporter.core();
    core.push(span("again"));
    exporter.flush();
    assert_eq!((came.try_iter().count(), exporter.dropped()), (2, 0));
    core.push(span("refused"));
    exporter.flush();
    assert_eq!((came.try_iter().count(), exporter.dropped()), (1, 1));
}

#[test]
fn the_end_of_the_program_sends_what_there_is() {
    let (port, came) = collector(&[]);
    let exporter = Exporter::start(options(port)).expect("a thread");
    exporter.core().push(span("last"));
    drop(exporter);
    assert!(came.try_recv().expect("a request").1.contains("last"));
}

#[test]
fn the_interval_and_many_spans_send_them_without_a_flush() {
    let (port, came) = collector(&[]);
    let exporter = Exporter::start(Options { interval: Duration::from_millis(5), ..options(port) }).expect("a thread");
    let core = exporter.core();
    core.push(span("soon"));
    assert!(came.recv_timeout(Duration::from_secs(5)).expect("a request").1.contains("soon"));
    exporter.set_options(options(port));
    for _ in 0..1024 {
        core.push(span("many"));
    }
    assert!(came.recv_timeout(Duration::from_secs(5)).expect("a request").1.contains("many"));
}
