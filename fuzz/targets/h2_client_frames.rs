//! crates: rt-http-proto
//! The frames of a server of HTTP/2 (034 FR-001) to a client with three requests: they give the same events and the same
//! output whole or one byte at a time, a request ends once, and its server sends no more than the client lets it.

use std::collections::{BTreeMap, BTreeSet};

use rt_http_proto::http2_client::{Client, Event, Settings};

const WINDOW: u32 = 300;
/// The bytes before the payload of a frame.
const FRAME_HEADER: usize = 9;

/// A client that has sent its requests gets `frames` in pieces of `size` bytes.
fn talk(frames: &[u8], size: usize) -> (Vec<Event>, Vec<u8>) {
    let mut client = Client::new(Settings { window: WINDOW, max_header_list: 512, max_fields: 8 });
    // An empty SETTINGS.
    let mut events = client.feed(&[0, 0, 0, 4, 0, 0, 0, 0, 0]);
    for (method, end) in [("GET", true), ("HEAD", true), ("POST", false)] {
        let stream = client.request((method, "https", "a.example", "/"), &[], end).expect("room for a request");
        client.send(stream, b"some bytes", true);
    }
    for piece in frames.chunks(size) {
        events.extend(client.feed(piece));
    }
    (events, client.take_output())
}

fn assert_whole_frames(output: &[u8]) {
    // The preface of the client is not a frame.
    let mut output = output.strip_prefix(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n").expect("the preface");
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
        frames.extend([0, 0, size, head[1] % 0x12, head[2], 0, 0, 0, head[3] % 8]);
        frames.extend(payload);
        rest = next;
    }
    let (events, output) = talk(&frames, frames.len().max(1));
    assert_eq!((&events, &output), (&talk(&frames, 1).0, &talk(&frames, 1).1));
    assert_whole_frames(&output);
    let (mut received, mut ended) = (BTreeMap::<u32, usize>::new(), BTreeSet::new());
    for event in &events {
        match event {
            Event::Head { stream, .. } => assert!(!ended.contains(stream)),
            Event::Data { stream, data } => {
                let count = received.entry(*stream).or_default();
                *count += data.len();
                assert!(!ended.contains(stream) && *count <= WINDOW as usize);
            }
            Event::End { stream } | Event::Reset { stream, .. } => assert!(ended.insert(*stream)),
            Event::GoAway { .. } | Event::Failed { .. } => {}
        }
    }
}
