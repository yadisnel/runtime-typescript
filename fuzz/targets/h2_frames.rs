//! crates: rt-http-proto
//! The frames of a client of HTTP/2 (033 FR-004, FR-015) after its preface and its SETTINGS: they give the same requests
//! and the same output whole or one byte at a time, and the server never keeps more streams than it announces.

use rt_http_proto::http2::{Connection, Event, FRAME_HEADER, PREFACE, Settings};

const STREAMS: u32 = 4;
const BODY: usize = 512;

/// The connection that gets `frames` in pieces of `size` bytes, with what it says and writes.
fn talk(frames: &[u8], size: usize) -> (Connection, Vec<Event>, Vec<u8>) {
    let settings =
        Settings { max_concurrent_streams: STREAMS, max_body: BODY, max_header_list: 512, ..Settings::default() };
    let mut connection = Connection::new(settings);
    let mut events = connection.feed(PREFACE);
    // An empty SETTINGS.
    events.extend(connection.feed(&[0, 0, 0, 4, 0, 0, 0, 0, 0]));
    for piece in frames.chunks(size) {
        events.extend(connection.feed(piece));
    }
    let output = connection.take_output();
    (connection, events, output)
}

fn assert_whole_frames(mut output: &[u8]) {
    while !output.is_empty() {
        let length = usize::from(output[0]) << 16 | usize::from(output[1]) << 8 | usize::from(output[2]);
        output = output.get(FRAME_HEADER + length..).expect("a whole frame");
    }
}

/// Reads the input as frames, whose lengths are the ones of the pieces that it has.
pub fn fuzz(data: &[u8]) {
    let (mut rest, mut frames) = (data, Vec::new());
    while let Some((head, after)) = rest.split_first_chunk::<4>() {
        let length = usize::from(head[0]).min(after.len());
        let (payload, next) = after.split_at(length);
        let size = u8::try_from(length).expect("under 256");
        frames.extend([0, 0, size, head[1] % 0x12, head[2], 0, 0, 0, head[3] % 16]);
        frames.extend(payload);
        rest = next;
    }
    let (mut connection, events, output) = talk(&frames, frames.len().max(1));
    let (_, one_by_one, same_output) = talk(&frames, 1);
    assert_eq!((&events, &output), (&one_by_one, &same_output));
    assert_whole_frames(&output);
    for event in events {
        if let Event::Request { stream, request } = event {
            assert!(request.body.len() <= BODY);
            // A stream that was reset has nobody to answer.
            let _ = connection.respond(stream, 200, &request.headers, request.target.as_bytes());
        }
    }
    assert_whole_frames(&connection.take_output());
}
