//! crates: rt-http-proto
//! The requests of HTTP/1.1 (033 FR-003): any bytes give the same requests and the same refusal whole or one at a time,
//! and every answer of a connection can be read as one.

use rt_http_proto::http1::{Limits, ResponseReader};
use rt_http_proto::http2::Protocol;
use rt_http_proto::server::{Conn, Incoming, Response, Settings};
use rt_http_proto::server1::{Refused, RequestReader, SERVER_LIMITS};

const LIMITS: Limits = Limits { max_head: 512, max_body: 512, ..SERVER_LIMITS };

/// The requests of `pieces`, as texts, and why the reader refused the next one.
fn requests<'a>(pieces: impl Iterator<Item = &'a [u8]>) -> (Vec<String>, Option<Refused>) {
    let (mut reader, mut found) = (RequestReader::new(LIMITS), Vec::new());
    for piece in pieces {
        reader.push(piece);
        loop {
            match reader.next_request() {
                Ok(Some(incoming)) => found.push(format!("{incoming:?}")),
                Ok(None) => break,
                Err(refused) => return (found, Some(refused)),
            }
        }
    }
    (found, None)
}

/// Reads the input as the bytes of a client.
pub fn fuzz(data: &[u8]) {
    assert_eq!(requests(std::iter::once(data)), requests(data.chunks(1)));
    let settings = Settings { http1: LIMITS, ..Settings::default() };
    let mut connection = Conn::new(Some(Protocol::Http1), settings, 0);
    for incoming in connection.feed(data, 0) {
        let Incoming::Request { id, request } = incoming else { panic!("HTTP/1.1 cancels nothing") };
        assert!(request.body.len() <= LIMITS.max_body);
        // What a program echoes cannot break the answer.
        let headers = request.headers.clone();
        connection.respond(id, &Response { status: 200, headers, body: request.target.into_bytes() });
    }
    let output = connection.take_output();
    if output.starts_with(b"HTTP/1.1 100") || output.is_empty() {
        return;
    }
    let mut reader = ResponseReader::new(Limits::default());
    let first = reader.feed(&output).expect("an answer");
    assert!(first.is_some() || data.starts_with(b"HEAD "), "{output:?}");
}
