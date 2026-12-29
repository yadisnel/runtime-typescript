//! The calls of the program without the engine (032 FR-002, FR-005, FR-006), as the programs of the compiler make them.

#[path = "calls/mod.rs"]
mod checks;

use std::pin::pin;
use std::sync::mpsc::channel;
use std::task::{Context, Poll, Waker};

/// Runs a future that never waits.
fn run(future: impl Future<Output = ()>) {
    let ended = pin!(future).poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(ended, Poll::Ready(()), "nothing waits without the engine");
}

#[test]
fn connections_over_tcp_carry_bytes_both_ways() {
    run(checks::check_tcp());
}

#[test]
fn connections_in_the_unix_domain_are_like_those_of_tcp() {
    let folder = std::env::temp_dir().join(format!("rt-net-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("a new folder");
    run(checks::check_unix(&folder));
    std::fs::remove_dir(&folder).expect("an empty folder");
}

#[test]
fn datagrams_arrive_whole_with_their_origin() {
    run(checks::check_udp());
}

#[test]
fn names_of_the_machine_need_no_server() {
    run(checks::check_names());
}

#[test]
fn connections_with_tls_agree_on_the_version_the_protocol_and_the_certificates() {
    let parties = checks::secured::Parties::new();
    let (port, given) = channel();
    std::thread::scope(|scope| {
        scope.spawn(|| run(checks::secured::serve_side(&parties, port)));
        run(checks::secured::ask_side(&parties, given.recv().expect("a port")));
    });
}

#[test]
fn options_of_tls_that_say_nothing_are_refused() {
    run(checks::secured::check_options(&checks::secured::Parties::new()));
}
