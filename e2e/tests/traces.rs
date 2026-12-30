//! The trace of a request, in a server that does as an OpenTelemetry collector (053 FR-004, FR-005, FR-008, SC-003).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::Duration;

use rt_e2e::client::Client;
use rt_e2e::collector::{Collector, one};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The time without spans after which no more are expected.
const QUIET: Duration = Duration::from_secs(2);
const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
const PARENT: &str = "b7ad6b7169203331";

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
    let all = collector.spans(5);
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
    let all = collector.spans(1);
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
    assert!(collector.next(QUIET).is_none());
    assert_eq!(server.stop().code, Some(0));
}
