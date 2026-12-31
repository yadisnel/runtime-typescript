//! The errors that nobody catches, as an error tracker takes them: the envelopes of Sentry, and the lines of a log
//! of OTLP. A report has no cookie, no header and no body, and only the beginning of the address of the client.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use rt_json_core::go::write_string;

use crate::exporter::Item;
use crate::otlp::{self, Fields, hex, json_attributes, json_of, list, protobuf_of, put};
use crate::spans::{Attributes, Value};

/// What the stack of an error has before each frame, before the error that caused it, and for a frame after an `await`.
const FRAME: &str = "\n    at ";
const CAUSED_BY: &str = "\nCaused by: ";
const ASYNC: &str = "async ";
/// What the files of the library begin with.
const LIBRARY: &str = "rt:";
/// `SEVERITY_NUMBER_ERROR`.
const ERROR: u8 = 17;
/// The bits of an address of IPv4 and of IPv6 that a report has.
const NETWORKS: (u32, u32) = (24, 48);
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const NANOS_PER_MILLI: u64 = 1_000_000;
/// The attributes of the program that say its release and where it runs.
const NAME: &str = "service.name";
const VERSION: &str = "service.version";
const ENVIRONMENT: &str = "deployment.environment.name";

/// How a report is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// An envelope of Sentry with one event.
    Sentry,
    /// An `ExportLogsServiceRequest`.
    Otlp(otlp::Encoding),
}

/// An error that nobody caught.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Its identifier, which does not change when the report goes again.
    pub id: [u8; 16],
    /// Nanoseconds since the epoch.
    pub time: u64,
    /// The stack, which begins with the name and the message, with those of its causes.
    pub stack: String,
    /// What was running: `endpoint`, `middleware`, `page`, `function` or, in the browser, `island`.
    pub kind: String,
    /// The island of an error of the browser; empty when it is of none.
    pub island: String,
    /// The method of the request; empty when the error is of none.
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The pattern of the route.
    pub route: String,
    /// The trace of the request.
    pub trace_id: Option<[u8; 16]>,
    /// The beginning of the address of the client, as [`network`] gives it.
    pub client: Option<IpAddr>,
}

impl Item for Report {
    type Encoding = Format;
    const THREAD: &'static str = "rt-reports";
    const NAME: &'static str = "reports of errors";
    const MOST: usize = 1_000;
    /// An envelope has one event.
    const BATCH: usize = 1;

    fn body(format: &Format, program: &Attributes, reports: &[Self]) -> (&'static str, Vec<u8>) {
        match format {
            Format::Sentry => {
                let envelopes: String = reports.iter().map(|report| envelope(program, report)).collect();
                ("application/x-sentry-envelope", envelopes.into_bytes())
            }
            Format::Otlp(encoding) => {
                let body = match encoding {
                    otlp::Encoding::Protobuf => protobuf_of(program, reports, log_fields),
                    otlp::Encoding::Json => {
                        json_of(program, ["resourceLogs", "scopeLogs", "logRecords"], reports, json_log).into_bytes()
                    }
                };
                (encoding.content_type(), body)
            }
        }
    }

    fn rejected(format: &Format, answer: &[u8]) -> u64 {
        match format {
            Format::Sentry => 0,
            Format::Otlp(encoding) => otlp::rejected(*encoding, "rejectedLogRecords", answer),
        }
    }
}

/// The address `text` with only its first 24 bits, or 48 when it is of IPv6.
#[must_use]
pub fn network(text: &str) -> Option<IpAddr> {
    let (of_v4, of_v6) = NETWORKS;
    Some(match text.parse::<IpAddr>().ok()?.to_canonical() {
        IpAddr::V4(address) => Ipv4Addr::from_bits(address.to_bits() & (u32::MAX << (Ipv4Addr::BITS - of_v4))).into(),
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << (Ipv6Addr::BITS - of_v6))).into(),
    })
}

/// An error of a stack: the one that came, or one of its causes.
#[derive(Debug, PartialEq, Eq)]
struct Thrown<'a> {
    name: &'a str,
    message: &'a str,
    frames: Vec<Frame<'a>>,
}

/// A line of a stack, `at price (src/shop.ts:12:3)`.
#[derive(Debug, PartialEq, Eq)]
struct Frame<'a> {
    function: &'a str,
    file: &'a str,
    line: u32,
    column: u32,
}

/// The errors of a stack, the one that came first.
fn thrown(stack: &str) -> Vec<Thrown<'_>> {
    let errors = stack.split(CAUSED_BY).map(|part| {
        let mut lines = part.split(FRAME);
        let title = lines.next().unwrap_or_default();
        let (name, message) = title.split_once(": ").unwrap_or((title, ""));
        Thrown { name, message, frames: lines.filter_map(frame).collect() }
    });
    errors.collect()
}

fn frame(line: &str) -> Option<Frame<'_>> {
    let (function, place) = line.strip_suffix(')')?.rsplit_once(" (")?;
    let (place, column) = place.rsplit_once(':')?;
    let (file, line) = place.rsplit_once(':')?;
    let function = function.strip_prefix(ASYNC).unwrap_or(function);
    Some(Frame { function, file, line: line.parse().ok()?, column: column.parse().ok()? })
}

/// Writes `"key":"value"`, after a comma.
fn field(out: &mut String, key: &str, value: &str) {
    put(out, format_args!(",\"{key}\":"));
    write_string(value, out);
}

/// The text of the attribute `name` of the program.
fn attribute<'a>(program: &'a Attributes, name: &str) -> Option<&'a str> {
    program.iter().find_map(|(key, value)| match value {
        Value::Text(text) if key == name && !text.is_empty() => Some(text.as_str()),
        _ => None,
    })
}

fn json_frame(out: &mut String, frame: &Frame<'_>) {
    let Frame { function, file, line, column } = frame;
    put(out, format_args!("{{\"lineno\":{line},\"colno\":{column},\"in_app\":{}", !file.starts_with(LIBRARY)));
    field(out, "function", function);
    field(out, "filename", file);
    out.push('}');
}

fn json_thrown(out: &mut String, error: &Thrown<'_>) {
    out.push_str("{\"mechanism\":{\"type\":\"rt\",\"handled\":false}");
    field(out, "type", error.name);
    field(out, "value", error.message);
    if !error.frames.is_empty() {
        // The one that threw goes last.
        let frames: Vec<&Frame<'_>> = error.frames.iter().rev().collect();
        out.push_str(",\"stacktrace\":{\"frames\":");
        list(out, &frames, |out, frame| json_frame(out, frame));
        out.push('}');
    }
    out.push('}');
}

/// The fields of an event that say which program it is of.
fn json_program(out: &mut String, program: &Attributes) {
    if let Some(name) = attribute(program, NAME) {
        let version = attribute(program, VERSION);
        field(out, "release", &version.map_or_else(|| name.to_owned(), |version| format!("{name}@{version}")));
    }
    if let Some(environment) = attribute(program, ENVIRONMENT) {
        field(out, "environment", environment);
    }
}

/// The fields of an event that say which request it is of.
fn json_request(out: &mut String, report: &Report) {
    if !report.method.is_empty() {
        let place = if report.route.is_empty() { &report.path } else { &report.route };
        field(out, "transaction", &format!("{} {place}", report.method));
        out.push_str(",\"request\":{\"method\":");
        write_string(&report.method, out);
        field(out, "url", &report.path);
        out.push('}');
    }
    if let Some(trace) = &report.trace_id {
        // The span of the request is not known, and Sentry takes no trace without one.
        let (trace, span) = (hex(trace), hex(&report.id[..8]));
        put(out, format_args!(",\"contexts\":{{\"trace\":{{\"trace_id\":\"{trace}\",\"span_id\":\"{span}\"}}}}"));
    }
    if let Some(client) = report.client {
        put(out, format_args!(",\"user\":{{\"ip_address\":\"{client}\"}}"));
    }
}

/// The event of `report`, whose platform is that of the stacks of JavaScript in a server.
fn event(program: &Attributes, report: &Report) -> String {
    let (seconds, millis) = (report.time / NANOS_PER_SECOND, report.time % NANOS_PER_SECOND / NANOS_PER_MILLI);
    let mut out = format!(
        "{{\"event_id\":\"{}\",\"timestamp\":{seconds}.{millis:03},\"platform\":\"node\",\"level\":\"error\"",
        hex(&report.id)
    );
    json_program(&mut out, program);
    json_request(&mut out, report);
    out.push_str(",\"tags\":{\"kind\":");
    write_string(&report.kind, &mut out);
    if !report.island.is_empty() {
        field(&mut out, "island", &report.island);
    }
    // The first one is the last cause.
    let errors: Vec<Thrown<'_>> = thrown(&report.stack).into_iter().rev().collect();
    out.push_str("},\"exception\":{\"values\":");
    list(&mut out, &errors, json_thrown);
    out.push_str("}}");
    out
}

fn envelope(program: &Attributes, report: &Report) -> String {
    let event = event(program, report);
    let (id, length) = (hex(&report.id), event.len());
    format!(
        "{{\"event_id\":\"{id}\"}}\n{{\"type\":\"event\",\"length\":{length},\"content_type\":\"application/json\"}}\n{event}\n"
    )
}

/// What a line of OTLP says of `report`, with the names of the semantic conventions, and its text.
fn described(report: &Report) -> (Attributes, String) {
    let errors = thrown(&report.stack);
    let (name, message) = errors.first().map_or(("", ""), |error| (error.name, error.message));
    let client = report.client.map(|client| client.to_string()).unwrap_or_default();
    let facts = [
        ("exception.type", name),
        ("exception.message", message),
        ("exception.stacktrace", report.stack.as_str()),
        ("http.request.method", report.method.as_str()),
        ("url.path", report.path.as_str()),
        ("http.route", report.route.as_str()),
        ("client.address", client.as_str()),
        ("rt.handler.kind", report.kind.as_str()),
        ("rt.island", report.island.as_str()),
    ];
    let known = facts.into_iter().filter(|(_, value)| !value.is_empty());
    let attributes = known.map(|(key, value)| (key.to_owned(), Value::Text(value.to_owned()))).collect();
    (attributes, if message.is_empty() { name.to_owned() } else { format!("{name}: {message}") })
}

/// Writes a `LogRecord` in protobuf.
fn log_fields(fields: &mut Fields, report: &Report) {
    let (attributes, body) = described(report);
    fields.fixed(1, report.time);
    fields.number(2, ERROR.into());
    fields.bytes(3, b"ERROR");
    fields.message(5, |value| value.always(1, body.as_bytes()));
    fields.attributes(6, &attributes);
    if let Some(trace) = &report.trace_id {
        fields.bytes(9, trace);
    }
    fields.fixed(11, report.time);
}

fn json_log(out: &mut String, report: &Report) {
    let (attributes, body) = described(report);
    let time = report.time;
    put(out, format_args!("{{\"timeUnixNano\":\"{time}\",\"observedTimeUnixNano\":\"{time}\""));
    put(out, format_args!(",\"severityNumber\":{ERROR},\"severityText\":\"ERROR\",\"body\":{{\"stringValue\":"));
    write_string(&body, out);
    out.push_str("},\"attributes\":");
    json_attributes(out, &attributes);
    if let Some(trace) = &report.trace_id {
        put(out, format_args!(",\"traceId\":\"{}\"", hex(trace)));
    }
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spans::id;

    const STACK: &str = "TypeError: no \"price\": 0\n    at price (src/shop.ts:12:3)\n    \
                         at async map (rt:lang/array.ts:4:5)\n    at <native>\nCaused by: RangeError";
    const JSON: Format = Format::Otlp(otlp::Encoding::Json);

    fn report() -> Report {
        Report {
            id: id("fc6d8c0c43fc4630ad850ee518f1b9d0").expect("an identifier"),
            time: 1_700_000_000_012_345_678,
            stack: STACK.to_owned(),
            kind: "endpoint".to_owned(),
            island: String::new(),
            method: "GET".to_owned(),
            path: "/items/7".to_owned(),
            route: "/items/:id".to_owned(),
            trace_id: id("5b8efff798038103d269b633813fc60c"),
            client: network("192.0.2.77"),
        }
    }

    /// The error of a promise of no request.
    fn stray() -> Report {
        let none = String::new;
        Report { method: none(), path: none(), route: none(), trace_id: None, client: None, ..report() }
    }

    fn program() -> Attributes {
        let text = |key: &str, value: &str| (key.to_owned(), Value::Text(value.to_owned()));
        vec![text(NAME, "shop"), text(VERSION, "1.2.0"), text(ENVIRONMENT, "production")]
    }

    fn text(format: Format, program: &Attributes, report: Report) -> String {
        String::from_utf8(Report::body(&format, program, &[report]).1).expect("a text")
    }

    #[test]
    fn an_envelope_has_the_event_with_its_length() {
        let event = concat!(
            r#"{"event_id":"fc6d8c0c43fc4630ad850ee518f1b9d0","timestamp":1700000000.012,"platform":"node","#,
            r#""level":"error","release":"shop@1.2.0","environment":"production","transaction":"GET /items/:id","#,
            r#""request":{"method":"GET","url":"/items/7"},"#,
            r#""contexts":{"trace":{"trace_id":"5b8efff798038103d269b633813fc60c","span_id":"fc6d8c0c43fc4630"}},"#,
            r#""user":{"ip_address":"192.0.2.0"},"tags":{"kind":"endpoint"},"exception":{"values":["#,
            r#"{"mechanism":{"type":"rt","handled":false},"type":"RangeError","value":""},"#,
            r#"{"mechanism":{"type":"rt","handled":false},"type":"TypeError","value":"no \"price\": 0","#,
            r#""stacktrace":{"frames":["#,
            r#"{"lineno":4,"colno":5,"in_app":false,"function":"map","filename":"rt:lang/array.ts"},"#,
            r#"{"lineno":12,"colno":3,"in_app":true,"function":"price","filename":"src/shop.ts"}]}}]}}"#,
        );
        let head = format!(r#"{{"type":"event","length":{},"content_type":"application/json"}}"#, event.len());
        let expected = format!("{{\"event_id\":\"fc6d8c0c43fc4630ad850ee518f1b9d0\"}}\n{head}\n{event}\n");
        assert_eq!(text(Format::Sentry, &program(), report()), expected);
    }

    #[test]
    fn an_error_of_no_request_says_nothing_of_one() {
        let sentry = text(Format::Sentry, &Vec::new(), stray());
        for absent in ["release", "environment", "transaction", "request", "contexts", "user"] {
            assert!(!sentry.contains(absent), "{absent}: {sentry}");
        }
        let line = text(JSON, &Vec::new(), stray());
        assert!(!line.contains("traceId") && !line.contains("http.") && !line.contains("client."), "{line}");
    }

    #[test]
    fn a_request_without_a_route_is_named_by_its_path() {
        let name_only = program()[..1].to_vec();
        let sentry = text(Format::Sentry, &name_only, Report { route: String::new(), ..report() });
        assert!(sentry.contains(r#""release":"shop","transaction":"GET /items/7""#), "{sentry}");
    }

    #[test]
    fn an_error_of_the_browser_says_its_island() {
        let own = || Report { kind: "island".to_owned(), island: "cart".to_owned(), ..report() };
        let sentry = text(Format::Sentry, &Vec::new(), own());
        assert!(sentry.contains(r#""tags":{"kind":"island","island":"cart"},"#), "{sentry}");
        let line = text(JSON, &Vec::new(), own());
        assert!(line.contains(r#"{"key":"rt.island","value":{"stringValue":"cart"}}"#), "{line}");
    }

    #[test]
    fn a_line_of_a_log_has_the_names_of_the_conventions() {
        let expected = concat!(
            r#"{"resourceLogs":[{"resource":{"attributes":[]},"scopeLogs":[{"scope":{"name":"rt:trace"},"logRecords":["#,
            r#"{"timeUnixNano":"1700000000012345678","observedTimeUnixNano":"1700000000012345678","severityNumber":17,"#,
            r#""severityText":"ERROR","body":{"stringValue":"RangeError"},"attributes":["#,
            r#"{"key":"exception.type","value":{"stringValue":"RangeError"}},"#,
            r#"{"key":"exception.stacktrace","value":{"stringValue":"RangeError"}},"#,
            r#"{"key":"http.request.method","value":{"stringValue":"GET"}},"#,
            r#"{"key":"url.path","value":{"stringValue":"/items/7"}},"#,
            r#"{"key":"http.route","value":{"stringValue":"/items/:id"}},"#,
            r#"{"key":"client.address","value":{"stringValue":"192.0.2.0"}},"#,
            r#"{"key":"rt.handler.kind","value":{"stringValue":"endpoint"}}],"#,
            r#""traceId":"5b8efff798038103d269b633813fc60c"}]}]}]}"#,
        );
        let short = Report { stack: "RangeError".to_owned(), ..report() };
        assert_eq!(text(JSON, &Vec::new(), short), expected);
        assert!(text(JSON, &Vec::new(), report()).contains(r#""TypeError: no \"price\": 0"}"#));
    }

    /// The bytes are written by hand from the numbers and the types of the fields in `logs.proto` of `opentelemetry-proto`
    /// 1.3.2.
    #[test]
    fn a_line_of_a_log_in_protobuf_has_each_field_in_its_place() {
        let mut fields = Fields::default();
        let (stack, kind) = ("E".to_owned(), String::new());
        log_fields(&mut fields, &Report { time: 1, stack, kind, trace_id: report().trace_id, ..stray() });
        let attribute = |key: &str| {
            let length = |more: usize| u8::try_from(key.len() + more).expect("a short text");
            [[0x32, length(7), 0x0a, length(0)].as_slice(), key.as_bytes(), b"\x12\x03\x0a\x01E"].concat()
        };
        let expected = [
            b"\x09\x01\0\0\0\0\0\0\0\x10\x11\x1a\x05ERROR\x2a\x03\x0a\x01E".as_slice(),
            &attribute("exception.type"),
            &attribute("exception.stacktrace"),
            b"\x4a\x10\x5b\x8e\xff\xf7\x98\x03\x81\x03\xd2\x69\xb6\x33\x81\x3f\xc6\x0c",
            b"\x59\x01\0\0\0\0\0\0\0",
        ]
        .concat();
        assert_eq!(fields.0, expected);
        let (content_type, body) = Report::body(&Format::Otlp(otlp::Encoding::Protobuf), &Vec::new(), &[report()]);
        assert_eq!((content_type, body[0]), ("application/x-protobuf", 0x0a));
    }

    #[test]
    fn an_address_loses_what_says_who_it_is() {
        let shown = |text| network(text).map(|address| address.to_string());
        assert_eq!(shown("203.0.113.255").as_deref(), Some("203.0.113.0"));
        assert_eq!(shown("::ffff:203.0.113.9").as_deref(), Some("203.0.113.0"));
        assert_eq!(shown("2001:db8:1:2:3:4:5:6").as_deref(), Some("2001:db8:1::"));
        assert_eq!(shown(""), None);
    }

    #[test]
    fn a_line_that_is_no_frame_is_left_out() {
        for line in ["<native>", "f (a.ts)", "f (a.ts:1)", "f (a.ts:x:1)", "f (a.ts:1:x)", "f a.ts:1:2"] {
            assert_eq!(frame(line), None, "{line}");
        }
        assert_eq!(frame("new A (b) (c.ts:1:2)").map(|frame| frame.function), Some("new A (b)"));
    }
}
