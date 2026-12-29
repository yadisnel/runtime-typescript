//! The trace of a request, in a server that does as an OpenTelemetry collector (053 FR-004, FR-005, FR-008, SC-003).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::collector::Collector;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);
/// The time without spans after which no more are expected.
const QUIET: Duration = Duration::from_millis(500);
const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
const PARENT: &str = "b7ad6b7169203331";

#[derive(Debug)]
struct Span {
    trace: String,
    id: String,
    parent: String,
    name: String,
    text: String,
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

/// The spans that come until there are `count` of them and no other one follows.
fn spans(collector: &Collector, count: usize) -> Vec<Span> {
    let (mut found, end) = (Vec::new(), Instant::now() + PATIENCE);
    while Instant::now() < end {
        match collector.next(QUIET) {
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

fn one<'a>(spans: &'a [Span], name: &str) -> &'a Span {
    let mut named = spans.iter().filter(|span| span.name == name);
    let span = named.next().unwrap_or_else(|| panic!("no {name}: {spans:#?}"));
    assert!(named.next().is_none(), "two of {name}: {spans:#?}");
    span
}

fn start(name: &str, settings: &str, collector: &Collector) -> Server {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program_set("traced", &folder.join(name), settings);
    let endpoint = format!("http://{}", collector.address);
    Server::start(&program, &[("RT_CORES", "1"), ("OTEL_EXPORTER_OTLP_ENDPOINT", &endpoint)])
}

// covers 053/FR-004, 053/FR-005, 053/FR-008, 053/SC-003
#[test]
fn a_request_is_one_trace_with_its_queries_and_its_calls() {
    let collector = Collector::start();
    let server = start("traces", "", &collector);
    let host = server.address;
    let mut client = Client::connect(host);
    client.send(
        format!("GET /items/7?token=hidden HTTP/1.1\r\nhost: {host}\r\ntraceparent: 00-{TRACE}-{PARENT}-01\r\n\r\n")
            .as_bytes(),
    );
    let all = spans(&collector, 5);
    assert!(all.iter().all(|span| span.trace == TRACE), "{all:#?}");
    let request = one(&all, "GET /items/:id");
    assert_eq!(request.parent, PARENT);
    for name in ["CREATE", "INSERT", "GET"] {
        assert_eq!(one(&all, name).parent, request.id, "{name}");
    }
    assert_eq!(one(&all, "GET /stock/:id").parent, one(&all, "GET").id);
    assert!(request.text.contains(r#""http.route","value":{"stringValue":"/items/:id"}"#), "{}", request.text);
    assert!(all.iter().all(|span| !span.text.contains("hidden")), "{all:#?}");
    assert_eq!(server.stop().code, Some(0));
}

// covers 053/FR-004, 053/FR-008
#[test]
fn a_request_that_fails_has_its_error_in_its_span() {
    let collector = Collector::start();
    let server = start("failed-traces", "", &collector);
    let mut client = Client::connect(server.address);
    client.send(b"GET /stock/0 HTTP/1.1\r\nhost: a\r\n\r\n");
    let all = spans(&collector, 1);
    let request = one(&all, "GET /stock/:id");
    assert_eq!(request.parent, "");
    for part in [r#""exception.message","value":{"stringValue":"There is no stock"}"#, "503"] {
        assert!(request.text.contains(part), "no {part}: {}", request.text);
    }
    assert_eq!(server.stop().code, Some(0));
}

// covers 053/FR-008
#[test]
fn a_program_may_leave_out_the_spans_of_its_requests() {
    let collector = Collector::start();
    let server = start("no-traces", "\n[observability]\ntraces = false\n", &collector);
    let mut client = Client::connect(server.address);
    client.send(b"GET /stock/1 HTTP/1.1\r\nhost: a\r\n\r\n");
    let _ = client.answer();
    assert!(collector.next(QUIET * 4).is_none());
    assert_eq!(server.stop().code, Some(0));
}
