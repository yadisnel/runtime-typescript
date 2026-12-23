//! The buffer of an [`Incoming`] in the hands of the engine, which exists on Linux only (024 FR-003).

#![cfg(target_os = "linux")]

use rt_gc::{CollectKind, Heap};
use rt_std_bytes::Incoming;

const LIMIT: usize = 16 << 20;
const ROOM: usize = 256 << 10;

fn start() {
    Heap::init_core(0, LIMIT);
    rt_abi::start_core();
}

fn live_after_a_collection() -> usize {
    Heap::collect(CollectKind::Major);
    Heap::stats().live_bytes
}

#[test]
fn the_engine_reads_into_the_array_of_the_bytes() {
    start();
    let mut incoming = Incoming::with_room(ROOM).expect("room");
    let buffer = incoming.lend();
    let address = buffer.get().addr();
    assert_eq!(buffer.size(), ROOM);
    drop(buffer);
    assert_eq!(incoming.room().as_ptr().addr(), address);
}

#[test]
fn the_engine_keeps_the_buffer_it_is_reading_to() {
    start();
    let before = live_after_a_collection();
    let mut incoming = Incoming::with_room(ROOM).expect("room");
    let mut buffer = incoming.lend();
    let part = buffer.share();
    // The task that waited for the read ended.
    drop(incoming);
    drop(buffer);
    assert!(live_after_a_collection() >= before + ROOM);
    assert_eq!(part.as_slice().len(), ROOM);
    drop(part);
    assert_eq!(live_after_a_collection(), before);
}

#[test]
#[should_panic(expected = "the engine still has the buffer")]
fn the_bytes_are_of_nobody_else() {
    start();
    let mut incoming = Incoming::with_room(16).expect("room");
    let _buffer = incoming.lend();
    let _ = incoming.received(1);
}
