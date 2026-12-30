//! The spans of a program in the OpenTelemetry Collector (053 SC-003), which sends to the test what it has understood.

#![cfg(target_os = "linux")]

use std::net::SocketAddr;
use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::collector::{Collector, one};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// Where `otel.yaml` sends the spans.
const PORT: u16 = 4319;
const COLLECTOR: &str = "http://otel-collector:4318";
const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";
const PARENT: &str = "b7ad6b7169203331";

// covers 053/FR-004, 053/FR-005, 053/FR-008, 053/SC-003
#[test]
fn the_collector_has_each_span_with_its_parent() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("traced", &folder.join("collected"));
    let collector = Collector::at(SocketAddr::from(([0, 0, 0, 0], PORT)));
    for protocol in ["http/protobuf", "http/json"] {
        let variables = [
            ("RT_CORES", "1"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", COLLECTOR),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", protocol),
            ("OTEL_SERVICE_NAME", "shop"),
        ];
        let server = Server::start(&program, &variables);
        let host = server.address;
        let request = format!("GET /items/7 HTTP/1.1\r\nhost: {host}\r\ntraceparent: 00-{TRACE}-{PARENT}-01\r\n\r\n");
        Client::connect(host).send(request.as_bytes());
        let all = collector.spans(5);
        assert!(all.iter().all(|span| span.trace == TRACE), "{protocol}: {all:#?}");
        let request = one(&all, "GET /items/:id");
        assert_eq!(request.parent, PARENT, "{protocol}");
        for name in ["CREATE", "INSERT", "GET"] {
            assert_eq!(one(&all, name).parent, request.id, "{protocol}: {name}");
        }
        assert_eq!(one(&all, "GET /stock/:id").parent, one(&all, "GET").id, "{protocol}");
        let route = r#""http.route","value":{"stringValue":"/items/:id"}"#;
        assert!(request.text.contains(route), "{protocol}: {}", request.text);
        assert_eq!(server.stop().code, Some(0), "{protocol}");
    }
}
