//! The client router in a browser: what stays on a navigation, where the page is scrolled to, the pages that intercept
//! another one and the transitions.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::browser::{Browser, shown};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

#[test]
fn a_person_goes_from_a_page_to_another_one() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("navigation");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("navigation", &place);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let url = format!("http://localhost:{}/", server.address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    let seen = shown(server.address, |seen| seen.ends_with("end"));
    let lines: Vec<&str> = seen.lines().collect();
    assert_eq!(
        lines,
        [
            "before the click /teams/red",
            "asked 1, /teams/red, Team red, Team red",
            "titles 1, description false",
            "the same menu true, the same island true",
            "1/teams/red red - 0 | 0/teams/red red - 0",
            "waits true, the same team true",
            "late 7, waits false, task 7 of red",
            "1/teams/red/tasks/7 red 7 0 | 1/teams/red/tasks/7 red 7 0 | 0/teams/red/tasks/7 red 7 0",
            "1/teams/red red - 2 a+b | 1/teams/red red - 2 a+b | tasks false",
            "another team true, 1/teams/blue blue - 0 | 0/teams/blue blue - 0",
            "Missing /lost",
            "top 0",
            "back 900",
            "forward 500",
            "hash #end true",
            "kept 700",
            "replaced true",
            "/photo/1, Photo in the feed, photo 1, typed, true, 1, count 1",
            "/photo/2, Photo in the feed, photo 2, typed, true, 1, count 1",
            "0/photo/2 - 2 0 | 1/photo/2 - 2 0",
            "/photo/2, Photo in the feed, photo 2, typed, true, 1, count 2, 1",
            "/feed, Feed, none, typed, true, 1, count 2",
            "/photo/1, Photo in the feed, photo 1, typed, true, 1, count 2",
            "/feed, Feed, none, typed, true, 1, count 2",
            "whole /photo/1, true",
            "loaded photo 2, true, Photo",
            "the entry of a whole page is whole true",
            "a link of another layout too",
            "transitions 1 1 1 0",
            "a page asked for before its click is seen in less than 50 ms",
            "after 100 the same true, 1 1",
            "errors ",
            "end",
        ]
    );
}
