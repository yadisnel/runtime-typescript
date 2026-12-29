//! crates: rt-http-proto
//! The responses of a server of HTTP/1.1 (034 FR-001): any bytes give the same response or the same kind of failure whole
//! or one byte at a time, and no limit is passed. The first byte says whether the request was `HEAD`.

use rt_http_proto::http1::{Limits, Response, ResponseReader};

const LIMITS: Limits = Limits { max_head: 512, max_body: 512, max_fields: 8 };

/// The response in pieces of `size` bytes, also when the server ends the connection after them, with what comes after it.
fn read(method: &str, data: &[u8], size: usize) -> Option<(Response, Vec<u8>)> {
    let mut reader = ResponseReader::for_method(method, LIMITS);
    let mut pieces = data.chunks(size);
    while let Some(piece) = pieces.next() {
        if let Some(response) = reader.feed(piece).ok()? {
            let mut after = reader.rest().to_vec();
            pieces.for_each(|piece| after.extend(piece));
            return Some((response, after));
        }
    }
    reader.finish().ok().map(|response| (response, Vec::new()))
}

/// Reads the input as the answer to a request.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let method = if first % 2 == 0 { "GET" } else { "HEAD" };
    let whole = read(method, rest, rest.len().max(1));
    assert_eq!(whole, read(method, rest, 1));
    if let Some((response, _)) = whole {
        assert!(response.body.len() <= LIMITS.max_body && response.headers.len() <= LIMITS.max_fields);
        assert!(method == "GET" || response.body.is_empty());
    }
}
