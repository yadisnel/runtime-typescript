//! The reports of the errors against a tracker of this program.

use std::time::Duration;

use rt_std_telemetry::exporter::{Exporter, Options};
use rt_std_telemetry::otlp::Encoding;
use rt_std_telemetry::report::{Format, Report, network};
use rt_std_telemetry::spans::Value;

mod support;

use support::collector;

fn options(port: u16, path: &str, encoding: Format) -> Options<Format> {
    Options {
        is_tls: false,
        host: "127.0.0.1".to_owned(),
        port,
        path: path.to_owned(),
        headers: vec![("x-sentry-auth".to_owned(), "Sentry sentry_version=7, sentry_key=abc".to_owned())],
        encoding,
        resource: vec![("service.name".to_owned(), Value::Text("shop".to_owned()))],
        interval: Duration::from_secs(3600),
    }
}

fn report(id: u8, message: &str) -> Report {
    Report {
        id: [id; 16],
        time: 1_700_000_000_000_000_000,
        stack: format!("TypeError: {message}\n    at price (src/shop.ts:12:3)"),
        kind: "endpoint".to_owned(),
        island: String::new(),
        method: "GET".to_owned(),
        path: "/items/7".to_owned(),
        route: "/items/:id".to_owned(),
        trace_id: None,
        client: network("203.0.113.77"),
    }
}

#[test]
fn each_error_is_an_envelope_of_its_own() {
    let (port, came) = collector(&[]);
    let exporter = Exporter::<Report>::start(options(port, "/api/7/envelope/", Format::Sentry)).expect("a thread");
    let core = exporter.core();
    core.push(report(1, "first"));
    core.push(report(2, "second"));
    exporter.flush();
    let requests: Vec<(String, String)> = came.try_iter().collect();
    assert_eq!(requests.len(), 2);
    for ((head, body), (id, message)) in requests.iter().zip([("01", "first"), ("02", "second")]) {
        assert!(head.starts_with("post /api/7/envelope/ http/1.1\r\n"), "{head}");
        assert!(head.contains("content-type: application/x-sentry-envelope\r\n"), "{head}");
        assert!(head.contains("x-sentry-auth: sentry sentry_version=7, sentry_key=abc\r\n"), "{head}");
        let lines: Vec<&str> = body.lines().collect();
        let [envelope, item, event] = lines[..] else { panic!("an envelope has three lines: {body}") };
        assert_eq!(envelope, format!(r#"{{"event_id":"{}"}}"#, id.repeat(16)));
        assert!(item.contains(&format!(r#""length":{},"#, event.len())), "{item}");
        assert!(event.contains(&format!(r#""value":"{message}""#)), "{event}");
    }
}

#[test]
fn a_report_has_no_address_of_a_person() {
    let (port, came) = collector(&[]);
    let (sentry, otlp) = (Format::Sentry, Format::Otlp(Encoding::Json));
    let exporter = Exporter::<Report>::start(options(port, "/", sentry)).expect("a thread");
    let core = exporter.core();
    for format in [sentry, otlp] {
        exporter.set_options(options(port, "/", format));
        core.push(report(1, "no"));
        exporter.flush();
        let (_, body) = came.try_recv().expect("a request");
        assert!(body.contains("203.0.113.0") && !body.contains("203.0.113.77"), "{body}");
    }
}

#[test]
fn the_end_of_the_program_does_not_wait_for_each_report_of_a_tracker_that_is_gone() {
    let (port, came) = collector(&["503 Busy\r\n"]);
    let exporter = Exporter::<Report>::start(options(port, "/", Format::Sentry)).expect("a thread");
    let core = exporter.core();
    for id in 0..9 {
        core.push(report(id, "late"));
    }
    drop(exporter);
    assert_eq!(came.try_iter().count(), 1);
}

#[test]
fn a_tracker_that_is_busy_gets_the_same_report_again() {
    let (port, came) = collector(&["429 Too Many Requests\r\nretry-after: 0\r\n", "200 OK\r\n", "403 Forbidden\r\n"]);
    let exporter = Exporter::<Report>::start(options(port, "/", Format::Sentry)).expect("a thread");
    let core = exporter.core();
    core.push(report(1, "again"));
    exporter.flush();
    let bodies: Vec<String> = came.try_iter().map(|(_, body)| body).collect();
    assert_eq!((bodies.len(), exporter.dropped()), (2, 0));
    assert_eq!(bodies[0], bodies[1]);
    core.push(report(2, "refused"));
    exporter.flush();
    assert_eq!((came.try_iter().count(), exporter.dropped()), (1, 1));
}
