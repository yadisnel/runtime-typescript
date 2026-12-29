//! crates: rt-http-proto
//! The stream of events of a server (035 FR-001): any bytes give the same events whole or one byte at a time, and an event
//! that is written again gives itself.

use rt_http_proto::sse::{Event, Reader};

const MOST: usize = 1024;

/// The events until the first one that is too large, the last identifier and the last time.
fn read(data: &[u8], size: usize) -> (Vec<Event>, Option<String>, Option<u64>) {
    let mut reader = Reader::new(MOST);
    let mut events = Vec::new();
    for piece in data.chunks(size) {
        let Ok(more) = reader.feed(piece) else { return (Vec::new(), None, None) };
        events.extend(more);
    }
    (events, reader.last_id, reader.retry)
}

/// Reads the input as a stream.
pub fn fuzz(data: &[u8]) {
    let whole = read(data, data.len().max(1));
    assert_eq!(whole, read(data, 1));
    for event in whole.0 {
        let (again, _, _) = read(&event.encode(), MOST);
        assert_eq!(again.len(), 1, "{event:?}");
        assert_eq!((&again[0].data, &again[0].event), (&event.data, &event.event));
    }
}
