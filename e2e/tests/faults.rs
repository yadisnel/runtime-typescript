//! The failures of a process (054 FR-009): each one has its exit code, and its line in the log says the core. A panic of
//! the runtime, which no program can cause, is in `crates/rt-runtime/tests/panic.rs`.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("faults", &folder.join("faults"))
    })
}

// covers 054/FR-009, 054/SC-003
#[test]
fn a_core_without_memory_outside_a_request_ends_the_process() {
    let server = Server::start(program(), &[("RT_CORES", "2")]);
    assert_eq!(Client::connect(server.address).get("/").status, 200);
    server.signal("HUP");
    let ended = server.ended();
    assert_eq!(ended.code, Some(137), "{}", ended.errors);
    assert!(ended.errors.contains("rt: core ") && ended.errors.contains("ERR_OUT_OF_MEMORY"), "{}", ended.errors);
}

// covers 011/FR-012
#[test]
fn a_request_that_takes_all_the_memory_fails_alone() {
    let server = Server::start(program(), &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    for _ in 0..3 {
        assert_eq!(client.get("/fills").status, 503);
        assert_eq!(client.get("/").status, 200);
    }
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    let line = "/fills failed: RangeError: The core has no memory";
    assert_eq!(ended.errors.matches(line).count(), 3, "{}", ended.errors);
}

// covers 054/SC-003
#[test]
fn a_long_computation_does_not_end_the_process() {
    let server = Server::start(program(), &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    // A turn that yields does not stall its core, so the request ends well either way.
    assert_eq!(client.get("/stalls").status, 200);
    assert_eq!(client.get("/").status, 200);
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}
