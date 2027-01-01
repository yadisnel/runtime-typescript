//! What a reader of Server-Sent Events keeps of a stream.

use rt_http_proto::sse::{Reader, TooLarge};

/// The most bytes of an id.
const MAX_ID: usize = 4096;

#[test]
fn an_id_has_a_most_length_because_each_event_after_it_repeats_it() {
    let most = "i".repeat(MAX_ID);
    let mut reader = Reader::default();
    let events = reader
        .feed(format!("id: {most}\ndata: 1\n\ndata: 2\n\n").as_bytes())
        .expect("within the limit");
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|event| event.id.as_ref() == Some(&most)));

    assert_eq!(Reader::default().feed(format!("id: {most}i\n").as_bytes()), Err(TooLarge));
    let without_a_name = format!("{most}i\n: {most}i\ndata: {most}i\n\n");
    assert_eq!(
        Reader::default().feed(without_a_name.as_bytes()).map(|events| events.len()),
        Ok(1),
        "only an id counts"
    );
}
