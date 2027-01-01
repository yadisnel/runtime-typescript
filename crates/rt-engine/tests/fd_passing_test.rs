//! Sending and receiving descriptors over a Unix socket with `SCM_RIGHTS` (the handover of listeners):
//! the descriptors arrive open, distinct and on the same files, with the body; more than the limit is refused; a
//! receiver with room for fewer descriptors than were sent gets an error and keeps none.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::io::{Read, Seek, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::net::UnixStream;

use rt_engine::engine::net::fd_passing::{MAX_FDS, may_take, peer_user, recv_fds, send_fds};

fn temp_file(tag: &str) -> std::fs::File {
    let path = std::env::temp_dir().join(format!("rt-fd-passing-{tag}-{}", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("file");
    std::fs::remove_file(&path).expect("unlink");
    file
}

#[test]
fn descriptors_arrive_with_the_body() {
    let (a, b) = UnixStream::pair().expect("pair");
    let files: Vec<std::fs::File> = (0..3).map(|i| temp_file(&i.to_string())).collect();
    let fds: Vec<_> = files.iter().map(AsFd::as_fd).collect();
    send_fds(&a, b"one\ttwo\n", &fds).expect("send");
    let (body, received) = recv_fds(&b, 64, MAX_FDS).expect("receive");
    assert_eq!(body, b"one\ttwo\n");
    assert_eq!(received.len(), 3);
    for (sent, got) in files.iter().zip(&received) {
        assert_ne!(sent.as_raw_fd(), got.as_raw_fd());
        // The received descriptor refers to the same open file.
        let mut writer = std::fs::File::from(got.try_clone().expect("dup"));
        writer.write_all(b"x").expect("write");
        let mut reader = sent.try_clone().expect("dup");
        reader.rewind().expect("rewind");
        let mut text = String::new();
        reader.read_to_string(&mut text).expect("read");
        assert_eq!(text, "x");
    }
}

#[test]
fn a_body_without_descriptors() {
    let (a, b) = UnixStream::pair().expect("pair");
    send_fds(&a, b"ok\n", &[]).expect("send");
    let (body, received) = recv_fds(&b, 16, MAX_FDS).expect("receive");
    assert_eq!((body.as_slice(), received.len()), (&b"ok\n"[..], 0));
}

#[test]
fn limits_are_kept() {
    let (a, b) = UnixStream::pair().expect("pair");
    let file = temp_file("many");
    let many = vec![file.as_fd(); MAX_FDS + 1];
    assert!(send_fds(&a, b"x", &many).is_err());
    assert!(send_fds(&a, b"", &[file.as_fd()]).is_err(), "a message needs a body");
    // Two sent, room for one: the message is refused and no descriptor is kept.
    send_fds(&a, b"two", &[file.as_fd(), file.as_fd()]).expect("send");
    assert!(recv_fds(&b, 16, 1).is_err());
    // A closed peer gives an empty body.
    drop(a);
    let (body, received) = recv_fds(&b, 16, MAX_FDS).expect("end");
    assert!(body.is_empty() && received.is_empty());
}

#[test]
fn only_the_same_user_and_root_may_take_descriptors() {
    let (a, _b) = UnixStream::pair().expect("pair");
    let own = temp_file("owner").metadata().expect("its owner").uid();
    assert_eq!(peer_user(&a).expect("the peer"), own);
    assert!(may_take(own) && may_take(0));
    assert!(!may_take(own + 1));
    assert!(peer_user(&temp_file("no-socket")).is_err());
}
