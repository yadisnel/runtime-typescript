//! One buffer (FR-002).

use std::thread;

use rt_std_log::ring::{Batch, Consumer, ring};

fn texts(consumer: &mut Consumer) -> Vec<String> {
    let mut batch = Batch::default();
    consumer.drain(&mut batch);
    let starts = std::iter::once(0).chain(batch.ends.iter().copied());
    let entries = starts.zip(&batch.ends).map(|(start, end)| &batch.bytes[start..*end]);
    entries.map(|entry| String::from_utf8(entry.to_vec()).expect("a text")).collect()
}

#[test]
fn entries_come_out_as_they_went_in() {
    let (mut core, mut flusher) = ring(256);
    assert!(flusher.is_empty());
    for entry in ["", "a", "1234567", "12345678", "123456789", "últim"] {
        assert!(core.push(entry.as_bytes()));
    }
    assert!(!flusher.is_empty());
    assert_eq!(texts(&mut flusher), ["", "a", "1234567", "12345678", "123456789", "últim"]);
    assert!(flusher.is_empty());
    assert_eq!(texts(&mut flusher), Vec::<String>::new());
}

#[test]
fn a_full_buffer_drops_the_new_entry_and_counts_it() {
    // Four words: an entry of eight bytes takes two.
    let (mut core, mut flusher) = ring(32);
    assert!(core.push(b"12345678"));
    assert!(core.push(b"abcdefgh"));
    assert!(!core.push(b""));
    assert!(!core.push(b"x"));
    assert_eq!(flusher.dropped(), 2);
    assert_eq!(texts(&mut flusher), ["12345678", "abcdefgh"]);
    assert!(core.push(b"123456789012345678901234"));
    assert!(!core.push(b""));
    assert_eq!(texts(&mut flusher), ["123456789012345678901234"]);
    assert!(!core.push(&[b'x'; 25]), "larger than the buffer");
    assert_eq!(flusher.dropped(), 4);
}

#[test]
fn two_threads_share_a_buffer() {
    const COUNT: usize = 50_000;
    let (mut core, mut flusher) = ring(1 << 10);
    let writer = thread::spawn(move || {
        for number in 0..COUNT {
            let entry = format!("{number}:{}", "x".repeat(number % 40));
            while !core.push(entry.as_bytes()) {
                thread::yield_now();
            }
        }
    });
    let mut next = 0;
    while next < COUNT {
        for entry in texts(&mut flusher) {
            assert_eq!(entry, format!("{next}:{}", "x".repeat(next % 40)));
            next += 1;
        }
    }
    writer.join().expect("the writer ends");
    assert!(flusher.is_empty());
}
