//! What a socket and a file give goes to a `Bytes` with no copy, and its memory is free when nothing has it (024 FR-003).

#![expect(unsafe_code, reason = "the tests look at the memory of an array")]

use std::fs::File;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ptr::NonNull;

use rt_abi::bytes::bytes_of;
use rt_abi::entry::rt_object_is_frozen;
use rt_gc::{Arena, CollectKind, Heap};
use rt_std_bytes::Incoming;

const LIMIT: usize = 16 << 20;
/// The room of a buffer, above what a cell of a shared run holds.
const ROOM: usize = 256 << 10;

fn start() {
    Heap::init_core(0, LIMIT);
    rt_abi::start_core();
}

/// Runs `body` on a core with a heap.
fn on_a_core(body: impl FnOnce()) {
    start();
    body();
    rt_abi::stop_core();
    Heap::drop_core();
}

/// The bytes that `from` gives, and the address they were read to.
fn received(from: &mut impl Read) -> (NonNull<u8>, usize) {
    let mut incoming = Incoming::with_room(ROOM).expect("room");
    let room = incoming.room();
    assert_eq!(room.len(), ROOM);
    let address = room.as_ptr().addr();
    let count = from.read(room).expect("bytes");
    (incoming.received(count), address)
}

/// Checks that the array has `text` where it was read to, and that nothing may write it.
fn check((array, address): (NonNull<u8>, usize), text: &[u8]) {
    // SAFETY: a live array that this function uses alone.
    let bytes = unsafe { bytes_of(array) };
    assert_eq!((&*bytes, bytes.as_ptr().addr()), (text, address));
    // SAFETY: a live object.
    assert_eq!(unsafe { rt_object_is_frozen(array.as_ptr()) }, 1);
}

fn live_after_a_collection() -> usize {
    Heap::collect(CollectKind::Major);
    Heap::stats().live_bytes
}

#[test]
fn what_a_socket_gives_is_not_copied() {
    on_a_core(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let mut client = TcpStream::connect(listener.local_addr().expect("an address")).expect("a connection");
        client.write_all(b"GET / HTTP/1.1").expect("a request");
        let (mut server, _) = listener.accept().expect("a client");
        check(received(&mut server), b"GET / HTTP/1.1");
    });
}

#[test]
fn what_a_file_gives_is_not_copied() {
    on_a_core(|| {
        let mut file = File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).expect("a file");
        check(received(&mut file), include_bytes!("../Cargo.toml"));
        // At its end it gives no bytes.
        check(received(&mut file), b"");
    });
}

#[test]
fn the_collector_frees_the_buffer_that_nothing_has() {
    on_a_core(|| {
        let before = live_after_a_collection();
        let kept = Heap::root(received(&mut &b"some bytes"[..]).0);
        assert!(live_after_a_collection() >= before + ROOM);
        // SAFETY: the handle keeps the array.
        assert_eq!(unsafe { bytes_of(kept.object()) }, b"some bytes");
        drop(kept);
        assert_eq!(live_after_a_collection(), before);
    });
}

#[test]
fn an_arena_keeps_the_buffer_until_it_ends() {
    on_a_core(|| {
        let before = live_after_a_collection();
        let arena = Arena::enter();
        // As a `Bytes` of a request: an object of the arena that has the array.
        let holder = Arena::alloc(rt_gc::object::kind::RAW, 24);
        let array = received(&mut &b"some bytes"[..]).0;
        // SAFETY: an object with room for a pointer after its header.
        unsafe { holder.cast::<*mut u8>().add(1).write(array.as_ptr()) };
        assert!(live_after_a_collection() >= before + ROOM);
        drop(arena);
        assert_eq!(live_after_a_collection(), before);
    });
}

#[test]
#[should_panic(expected = "more bytes than the buffer has room for")]
fn a_read_gives_no_more_than_the_room() {
    start();
    let _ = Incoming::with_room(16).expect("room").received(17);
}

#[test]
fn a_core_without_room_says_so() {
    on_a_core(|| {
        for bytes in [LIMIT * 2, usize::MAX] {
            assert!(Incoming::with_room(bytes).is_err());
        }
    });
}
