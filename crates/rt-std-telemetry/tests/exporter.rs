//! The exporter against a collector of this program.

use std::time::Duration;

use rt_std_telemetry::exporter::{Exporter, Options};
use rt_std_telemetry::otlp::Encoding;
use rt_std_telemetry::spans::Span;

mod support;

use support::collector;

const LONG: Duration = Duration::from_secs(3600);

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
    let exporter = Exporter::<Span>::start(options(port)).expect("a thread");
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
    let exporter = Exporter::<Span>::start(options(port)).expect("a thread");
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
    let exporter = Exporter::<Span>::start(options(port)).expect("a thread");
    exporter.core().push(span("last"));
    drop(exporter);
    assert!(came.try_recv().expect("a request").1.contains("last"));
}

#[test]
fn the_interval_and_many_spans_send_them_without_a_flush() {
    let (port, came) = collector(&[]);
    let exporter =
        Exporter::<Span>::start(Options { interval: Duration::from_millis(5), ..options(port) }).expect("a thread");
    let core = exporter.core();
    core.push(span("soon"));
    assert!(came.recv_timeout(Duration::from_secs(5)).expect("a request").1.contains("soon"));
    exporter.set_options(options(port));
    for _ in 0..1024 {
        core.push(span("many"));
    }
    assert!(came.recv_timeout(Duration::from_secs(5)).expect("a request").1.contains("many"));
}
