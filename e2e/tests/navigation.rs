//! The client router in both browsers: what stays on a navigation, where the page is scrolled to, the pages that intercept
//! another one and the transitions. Without scripts, a link opens the whole page.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::browser::{Browser, Engine, shown};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// What `src/told.ts` of the program tells.
const SEEN: [&str; 36] = [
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
    "Missing /lost template",
    "top 0",
    "back 900",
    "forward 500",
    "hash #end true",
    "kept 700",
    "replaced true",
    "a hash that is no text #100%, Team red",
    "without a storage /teams/red 300",
    "asked for another site 0",
    "/photo/1, Photo in the feed, photo 1, typed, true, 1, count 1",
    "/photo/2, Photo in the feed, photo 2, typed, true, 1, count 1",
    "0/photo/2 - 2 0 | 1/photo/2 - 2 0",
    "/photo/2, Photo in the feed, photo 2, typed, true, 1, count 2, 1, true",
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
];

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(&folder("toolchain")));

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("navigation").join(name)
}

/// The program built in a folder of its own.
fn program(name: &str) -> PathBuf {
    let place = folder(name);
    let _ = fs::remove_dir_all(&place);
    TOOLCHAIN.program("navigation", &place)
}

#[test]
fn a_person_goes_from_a_page_to_another_one() {
    let program = program("walked");
    for engine in Engine::ALL {
        // The program counts its answers and keeps what the page tells.
        let server = Server::start(&program, &[("RT_CORES", "1")]);
        let url = format!("http://localhost:{}/", server.address.port());
        let _browser = Browser::with(engine, &url, &folder("walked").join(format!("{engine:?}")));
        let seen = shown(server.address, |seen| seen.ends_with("end"));
        assert_eq!(seen.lines().collect::<Vec<_>>(), SEEN, "{engine:?}");
    }
}

#[test]
fn a_link_opens_its_page_in_a_browser_without_scripts() {
    let program = program("plain");
    let project = program.ancestors().nth(2).expect("the folder of the project");
    let output = TOOLCHAIN.rt().args(["test", "tests/plain.test.ts"]).current_dir(project).output().expect("rt runs");
    let out = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned()).concat();
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("4 passed, 0 failed"), "{out}");
}
