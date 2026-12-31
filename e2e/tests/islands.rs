//! The islands of a page in a browser: they keep the nodes of the server, follow what a person does, and load their
//! code when their strategy says.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::browser::{Browser, shown};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

#[test]
fn the_islands_of_a_page_work_in_a_browser() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("islands");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("islands", &place);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let url = format!("http://localhost:{}/", server.address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    let seen = shown(server.address, |seen| seen.ends_with("end"));
    let lines: Vec<&str> = seen.lines().collect();
    assert_eq!(
        lines,
        [
            "same nodes true",
            "Likes: 1few5ab",
            "Likes: 2many5n1ab",
            "the same row true",
            "Likes: 3many5n2n1ab",
            "islands 5",
            "waiting false false",
            "ready when idle true false",
            "fields false typed true two l false true",
            "fields true typed true two l false true",
            "the island has typed on two l blue",
            "end",
        ]
    );
}

#[test]
fn the_islands_of_the_parts_that_come_later_work_too() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("islands-streamed");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("islands", &place);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let url = format!("http://localhost:{}/streamed", server.address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    assert_eq!(shown(server.address, |seen| !seen.is_empty()), "streamed 2");
}
