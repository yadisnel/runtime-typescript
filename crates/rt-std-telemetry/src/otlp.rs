//! The body of an `ExportTraceServiceRequest` of OTLP 1.3, in protobuf and in JSON, and what the one of the reports has the
//! same.

use std::fmt::{self, Write as _};

use rt_json_core::go::{write_f64, write_string};

use crate::spans::{Attributes, Event, Span, Value};

/// The library that made the spans and the reports, as the collector shows it.
const SCOPE: &str = "rt:trace";
/// `STATUS_CODE_ERROR`.
const ERROR: u8 = 2;

/// How a body is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// `http/protobuf`.
    Protobuf,
    /// `http/json`.
    Json,
}

impl Encoding {
    /// The `Content-Type` of the body.
    #[must_use]
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Protobuf => "application/x-protobuf",
            Self::Json => "application/json",
        }
    }

    /// The request for some spans of the program that `resource` describes.
    #[must_use]
    pub fn write(self, resource: &Attributes, spans: &[Span]) -> Vec<u8> {
        match self {
            Self::Protobuf => protobuf(resource, spans),
            Self::Json => json(resource, spans).into_bytes(),
        }
    }
}

/// How many items of a request a collector that took it says that it rejected (OTLP 1.3, "Partial Success"). `name` is the
/// field that says it in JSON. An answer that is not of the protocol rejects none.
pub(crate) fn rejected(encoding: Encoding, name: &str, answer: &[u8]) -> u64 {
    let count = match encoding {
        Encoding::Protobuf => {
            let partial = field(answer, 1);
            partial.and_then(|partial| if let Found::Bytes(partial) = partial { field(partial, 1) } else { None })
        }
        .and_then(|count| if let Found::Number(count) = count { i64::try_from(count).ok() } else { None }),
        Encoding::Json => {
            let answer = rt_json_core::parse(answer).ok();
            let count = answer.as_ref().and_then(|answer| answer.get("partialSuccess")?.get(name));
            // An integer of 64 bits is a text in the JSON of protobuf.
            count.and_then(|count| count.as_i64().or_else(|| count.as_str()?.parse().ok()))
        }
    };
    count.and_then(|count| u64::try_from(count).ok()).unwrap_or_default()
}

/// What a field of a message of protobuf has.
enum Found<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

fn read_varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut number = 0;
    for shift in (0..u64::BITS).step_by(7) {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        number |= u64::from(first & 0x7f) << shift;
        if first & 0x80 == 0 {
            return Some(number);
        }
    }
    None
}

/// The first field `wanted` of `message`, when all that is before it is right.
fn field(mut message: &[u8], wanted: u64) -> Option<Found<'_>> {
    while !message.is_empty() {
        let tag = read_varint(&mut message)?;
        let length = match u32::try_from(tag & 7).ok()? {
            VARINT => {
                let number = read_varint(&mut message)?;
                if tag >> 3 == wanted {
                    return Some(Found::Number(number));
                }
                continue;
            }
            FIXED64 => 8,
            LENGTH => usize::try_from(read_varint(&mut message)?).ok()?,
            FIXED32 => 4,
            _ => return None,
        };
        let (own, rest) = message.split_at_checked(length)?;
        if tag >> 3 == wanted {
            return Some(Found::Bytes(own));
        }
        message = rest;
    }
    None
}

/// The fields of a message of protobuf. An empty text, a 0 and a `false` are the defaults, which are not written.
#[derive(Default)]
pub(crate) struct Fields(pub(crate) Vec<u8>);

/// The types of a field on the wire.
const VARINT: u32 = 0;
const FIXED64: u32 = 1;
const LENGTH: u32 = 2;
const FIXED32: u32 = 5;

impl Fields {
    fn varint(&mut self, mut number: u64) {
        while number >= 0x80 {
            self.0.push(number.to_le_bytes()[0] | 0x80);
            number >>= 7;
        }
        self.0.push(number.to_le_bytes()[0]);
    }

    fn tag(&mut self, field: u32, wire: u32) {
        self.varint(u64::from(field << 3 | wire));
    }

    /// A message or an alternative of a `oneof`, which are written though they are empty.
    pub(crate) fn always(&mut self, field: u32, bytes: &[u8]) {
        self.tag(field, LENGTH);
        self.varint(bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }

    pub(crate) fn bytes(&mut self, field: u32, bytes: &[u8]) {
        if !bytes.is_empty() {
            self.always(field, bytes);
        }
    }

    pub(crate) fn message(&mut self, field: u32, write: impl FnOnce(&mut Self)) {
        let mut inner = Self::default();
        write(&mut inner);
        self.always(field, &inner.0);
    }

    pub(crate) fn number(&mut self, field: u32, number: u64) {
        self.tag(field, VARINT);
        self.varint(number);
    }

    pub(crate) fn fixed(&mut self, field: u32, bits: u64) {
        self.tag(field, FIXED64);
        self.0.extend_from_slice(&bits.to_le_bytes());
    }

    pub(crate) fn attributes(&mut self, field: u32, attributes: &Attributes) {
        for (key, value) in attributes {
            self.message(field, |pair| {
                pair.bytes(1, key.as_bytes());
                pair.message(2, |any| match value {
                    Value::Text(text) => any.always(1, text.as_bytes()),
                    Value::Boolean(is_true) => any.number(2, u64::from(*is_true)),
                    Value::Integer(number) => any.number(3, number.cast_unsigned()),
                    Value::Float(number) => any.fixed(4, number.to_bits()),
                });
            });
        }
    }

    fn event(&mut self, event: &Event) {
        self.fixed(1, event.time);
        self.bytes(2, event.name.as_bytes());
        self.attributes(3, &event.attributes);
    }

    fn span(&mut self, span: &Span) {
        self.bytes(1, &span.trace_id);
        self.bytes(2, &span.span_id);
        self.bytes(3, span.state.as_bytes());
        self.bytes(4, span.parent_id.as_ref().map_or(&[], |id| id.as_slice()));
        self.bytes(5, span.name.as_bytes());
        self.number(6, span.kind.into());
        self.fixed(7, span.start);
        self.fixed(8, span.end);
        self.attributes(9, &span.attributes);
        for event in &span.events {
            self.message(11, |fields| fields.event(event));
        }
        if let Some(failure) = &span.failure {
            self.message(15, |status| {
                status.bytes(2, failure.as_bytes());
                status.number(3, ERROR.into());
            });
        }
    }
}

fn protobuf(resource: &Attributes, spans: &[Span]) -> Vec<u8> {
    protobuf_of(resource, spans, Fields::span)
}

/// The request for `items`, each of which `write` writes. That of the spans and that of the lines of a log have the same
/// numbers.
pub(crate) fn protobuf_of<T>(resource: &Attributes, items: &[T], write: impl Fn(&mut Fields, &T)) -> Vec<u8> {
    let mut request = Fields::default();
    request.message(1, |of_resource| {
        of_resource.message(1, |fields| fields.attributes(1, resource));
        of_resource.message(2, |of_scope| {
            of_scope.message(1, |scope| scope.bytes(1, SCOPE.as_bytes()));
            for item in items {
                of_scope.message(2, |fields| write(fields, item));
            }
        });
    });
    request.0
}

/// Writes the items of a list in brackets.
pub(crate) fn list<T>(out: &mut String, items: &[T], write: impl Fn(&mut String, &T)) {
    out.push('[');
    for (at, item) in items.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write(out, item);
    }
    out.push(']');
}

/// Adds a formatted text.
pub(crate) fn put(out: &mut String, text: fmt::Arguments<'_>) {
    // A write into a string does not fail.
    let _ = out.write_fmt(text);
}

/// A number that JSON does not have is a text, as the mapping of protobuf says.
fn json_float(out: &mut String, number: f64) {
    if number.is_finite() {
        write_f64(number, out);
    } else if number.is_nan() {
        out.push_str("\"NaN\"");
    } else {
        out.push_str(if number > 0.0 { "\"Infinity\"" } else { "\"-Infinity\"" });
    }
}

pub(crate) fn json_attributes(out: &mut String, attributes: &Attributes) {
    list(out, attributes, |out, (key, value)| {
        out.push_str("{\"key\":");
        write_string(key, out);
        out.push_str(",\"value\":{");
        match value {
            Value::Text(text) => {
                out.push_str("\"stringValue\":");
                write_string(text, out);
            }
            Value::Integer(number) => put(out, format_args!("\"intValue\":\"{number}\"")),
            Value::Float(number) => {
                out.push_str("\"doubleValue\":");
                json_float(out, *number);
            }
            Value::Boolean(is_true) => put(out, format_args!("\"boolValue\":{is_true}")),
        }
        out.push_str("}}");
    });
}

fn json_event(out: &mut String, event: &Event) {
    put(out, format_args!("{{\"timeUnixNano\":\"{}\",\"name\":", event.time));
    write_string(&event.name, out);
    out.push_str(",\"attributes\":");
    json_attributes(out, &event.attributes);
    out.push('}');
}

/// The identifiers of spans are of hexadecimal digits, and not of base64 as other bytes in the JSON of protobuf.
pub(crate) fn hex(id: &[u8]) -> String {
    id.iter().fold(String::new(), |mut out, byte| {
        put(&mut out, format_args!("{byte:02x}"));
        out
    })
}

fn json_span(out: &mut String, span: &Span) {
    put(out, format_args!("{{\"traceId\":\"{}\",\"spanId\":\"{}\"", hex(&span.trace_id), hex(&span.span_id)));
    if let Some(parent) = &span.parent_id {
        put(out, format_args!(",\"parentSpanId\":\"{}\"", hex(parent)));
    }
    if !span.state.is_empty() {
        out.push_str(",\"traceState\":");
        write_string(&span.state, out);
    }
    out.push_str(",\"name\":");
    write_string(&span.name, out);
    let (kind, start, end) = (span.kind, span.start, span.end);
    put(out, format_args!(",\"kind\":{kind},\"startTimeUnixNano\":\"{start}\",\"endTimeUnixNano\":\"{end}\""));
    out.push_str(",\"attributes\":");
    json_attributes(out, &span.attributes);
    out.push_str(",\"events\":");
    list(out, &span.events, json_event);
    if let Some(failure) = &span.failure {
        put(out, format_args!(",\"status\":{{\"code\":{ERROR},\"message\":"));
        write_string(failure, out);
        out.push('}');
    }
    out.push('}');
}

fn json(resource: &Attributes, spans: &[Span]) -> String {
    json_of(resource, ["resourceSpans", "scopeSpans", "spans"], spans, json_span)
}

/// The request for `items`, each of which `write` writes, with the names of the three lists that are one in another.
pub(crate) fn json_of<T>(
    resource: &Attributes,
    [of_resources, of_scopes, own]: [&str; 3],
    items: &[T],
    write: impl Fn(&mut String, &T),
) -> String {
    let mut out = format!("{{\"{of_resources}\":[{{\"resource\":{{\"attributes\":");
    json_attributes(&mut out, resource);
    put(&mut out, format_args!("}},\"{of_scopes}\":[{{\"scope\":{{\"name\":\"{SCOPE}\"}},\"{own}\":"));
    list(&mut out, items, write);
    out.push_str("}]}]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spans::{id, tests::span};

    fn whole() -> Span {
        let attributes = vec![
            ("text".to_owned(), Value::Text("a\"b".to_owned())),
            ("integer".to_owned(), Value::Integer(-1)),
            ("float".to_owned(), Value::Float(0.5)),
            ("flag".to_owned(), Value::Boolean(false)),
        ];
        let event = Event { time: 3, name: "exception".to_owned(), attributes: Vec::new() };
        Span {
            parent_id: id("eee19b7ec3c1b173"),
            state: "a=1".to_owned(),
            attributes,
            events: vec![event],
            failure: Some("no".to_owned()),
            ..span("one")
        }
    }

    #[test]
    fn json_is_that_of_the_specification() {
        let resource = vec![("service.name".to_owned(), Value::Text("my.service".to_owned()))];
        let expected = concat!(
            r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"my.service"}}]},"#,
            r#""scopeSpans":[{"scope":{"name":"rt:trace"},"spans":[{"traceId":"5b8efff798038103d269b633813fc60c","#,
            r#""spanId":"eee19b7ec3c1b174","parentSpanId":"eee19b7ec3c1b173","traceState":"a=1","name":"one","kind":2,"#,
            r#""startTimeUnixNano":"1","endTimeUnixNano":"2","attributes":["#,
            r#"{"key":"text","value":{"stringValue":"a\"b"}},{"key":"integer","value":{"intValue":"-1"}},"#,
            r#"{"key":"float","value":{"doubleValue":0.5}},{"key":"flag","value":{"boolValue":false}}],"#,
            r#""events":[{"timeUnixNano":"3","name":"exception","attributes":[]}],"#,
            r#""status":{"code":2,"message":"no"}}]}]}]}"#,
        );
        assert_eq!(String::from_utf8(Encoding::Json.write(&resource, &[whole()])).as_deref(), Ok(expected));
    }

    #[test]
    fn an_answer_says_what_the_collector_rejected() {
        let of = |encoding, answer: &[u8]| rejected(encoding, "rejectedSpans", answer);
        let json = |answer: &str| of(Encoding::Json, answer.as_bytes());
        assert_eq!(json(r#"{"partialSuccess":{"rejectedSpans":"7","errorMessage":"no"}}"#), 7);
        assert_eq!(json(r#"{"partialSuccess":{"rejectedSpans":7}}"#), 7);
        assert_eq!(["", "{}", r#"{"partialSuccess":{"rejectedSpans":"-1"}}"#].map(json), [0; 3]);
        let protobuf = |answer: &[u8]| of(Encoding::Protobuf, answer);
        // An unknown field of each type goes before the one that counts.
        let unknown = b"\x18\x96\x01\x21\0\0\0\0\0\0\0\0\x2d\0\0\0\0";
        assert_eq!(protobuf(&[unknown.as_slice(), b"\x0a\x07\x12\x02no\x08\xac\x02"].concat()), 300);
        for wrong in [b"".as_slice(), b"\x0a\x02\x08", b"\x0a\x01\x08", b"\x08\x01", b"\x0b", &[0xff; 12]] {
            assert_eq!(protobuf(wrong), 0, "{wrong:?}");
        }
        let negative = [b"\x0a\x0b\x08".as_slice(), &[0xff; 9], &[1]].concat();
        assert_eq!(protobuf(&negative), 0);
    }

    #[test]
    fn json_has_the_numbers_that_are_not_finite() {
        let mut out = String::new();
        for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            json_float(&mut out, number);
        }
        assert_eq!(out, r#""NaN""Infinity""-Infinity""#);
    }

    /// The bytes are written by hand from the numbers and the types of the fields in `trace.proto` and `common.proto` of
    /// `opentelemetry-proto` 1.3.2.
    #[test]
    fn protobuf_has_each_field_in_its_place() {
        let mut span = whole();
        span.attributes.truncate(2);
        let of_text = [b"\x0a\x04text\x12\x05\x0a\x03a\"b".as_slice()].concat();
        let of_integer = [b"\x0a\x07integer\x12\x0b\x18".as_slice(), &[0xff; 9], &[1]].concat();
        let event = b"\x09\x03\0\0\0\0\0\0\0\x12\x09exception";
        let fields = [
            b"\x0a\x10\x5b\x8e\xff\xf7\x98\x03\x81\x03\xd2\x69\xb6\x33\x81\x3f\xc6\x0c".as_slice(),
            b"\x12\x08\xee\xe1\x9b\x7e\xc3\xc1\xb1\x74\x1a\x03a=1\x22\x08\xee\xe1\x9b\x7e\xc3\xc1\xb1\x73",
            b"\x2a\x03one\x30\x02\x39\x01\0\0\0\0\0\0\0\x41\x02\0\0\0\0\0\0\0",
            &[&[0x4a, 13], of_text.as_slice(), &[0x4a, 22], &of_integer].concat(),
            &[&[0x5a, 20], event.as_slice()].concat(),
            b"\x7a\x06\x12\x02no\x18\x02",
        ]
        .concat();
        let mut written = Fields::default();
        written.span(&span);
        assert_eq!(written.0, fields);
    }

    #[test]
    fn protobuf_nests_the_spans_in_their_scope_and_their_program() {
        let span_bytes = {
            let mut fields = Fields::default();
            fields.span(&span("a"));
            fields.0
        };
        let length = u8::try_from(span_bytes.len()).expect("a short span");
        let scope = [b"\x0a\x0a\x0a\x08rt:trace\x12".as_slice(), &[length], &span_bytes].concat();
        let inner = [b"\x0a\0\x12".as_slice(), &[length + 14], &scope].concat();
        assert_eq!(protobuf(&Vec::new(), &[span("a")]), [&[0x0a, length + 18], inner.as_slice()].concat());
    }

    #[test]
    fn a_long_message_has_a_length_of_several_bytes() {
        let mut fields = Fields::default();
        fields.bytes(1, &[0; 300]);
        assert_eq!((&fields.0[..3], fields.0.len()), ([0x0a, 0xac, 0x02].as_slice(), 303));
    }
}
