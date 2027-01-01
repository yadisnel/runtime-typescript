//! crates: rt-std-http
//! The frames of a WebSocket: both sides give the same events and the same answers whole or one byte at a
//! time, no message passes the limit, nothing comes after the end, and what one side sends the other reads. The first
//! byte chooses the side, whether the messages are compressed and the window of what each side sends.

use rt_std_http::ws::{Conn, Event, Settings, Side};

const MOST: usize = 1024;

fn read(settings: Settings, data: &[u8], size: usize) -> (Vec<Event>, Vec<u8>) {
    let mut connection = Conn::new(settings);
    let events = data.chunks(size).flat_map(|piece| connection.feed(piece)).collect();
    (events, connection.take_output())
}

/// Reads the input as frames, and sends it as a message.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let client = Side::Client(|| [1, 2, 3, 4]);
    let (side, other) = if first & 1 == 0 { (Side::Server, client) } else { (client, Side::Server) };
    let settings = Settings { side, compress: (first & 2 != 0).then_some(8 + (first >> 2) % 8), max_message: MOST };
    let whole = read(settings, rest, rest.len().max(1));
    assert_eq!(whole, read(settings, rest, 1));
    let events = whole.0;
    for (at, event) in events.iter().enumerate() {
        match event {
            Event::Text(text) => assert!(text.len() <= MOST),
            Event::Binary(data) => assert!(data.len() <= MOST),
            Event::Ping(data) | Event::Pong(data) => assert!(data.len() <= 125),
            Event::Close { .. } => assert_eq!(at + 1, events.len()),
        }
    }
    let mut sender = Conn::new(Settings { side: other, ..settings });
    sender.send_binary(rest).expect("an open connection");
    let (events, _) = read(Settings { max_message: rest.len(), ..settings }, &sender.take_output(), 7);
    assert_eq!(events, [Event::Binary(rest.to_vec())]);
}
