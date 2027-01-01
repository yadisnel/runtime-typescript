//! The service worker of a site in a browser: without a server it shows the pages of the build, and the page without a
//! network in the place of the others.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::browser::{Browser, shown};
use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CORES: [(&str, &str); 1] = [("RT_CORES", "1")];
/// How long a connection may be open without a request.
const PATIENCE: Duration = Duration::from_millis(500);
/// How long the browser may take to ask for the last page.
const LIMIT: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(10);

/// Closes every connection to `address` without an answer, until one of them asks for `last`.
fn refuse_until(address: SocketAddr, last: &str) {
    let listener = TcpListener::bind(address).expect("the port of the server that stopped");
    listener.set_nonblocking(true).expect("a listener that never waits");
    let (start, mut asked) = (Instant::now(), Vec::new());
    loop {
        assert!(start.elapsed() < LIMIT, "nobody asks for {last}, but for {asked:#?}");
        let Ok((stream, _)) = listener.accept() else {
            thread::sleep(STEP);
            continue;
        };
        stream.set_nonblocking(false).expect("a connection that waits");
        stream.set_read_timeout(Some(PATIENCE)).expect("a time");
        let mut line = String::new();
        // A browser opens connections that it may not use.
        let is_asked = BufReader::new(stream).read_line(&mut line).is_ok();
        if is_asked && line.starts_with(&format!("GET {last} ")) {
            return;
        }
        asked.push(line);
    }
}

#[test]
fn a_browser_shows_the_pages_that_it_keeps_when_there_is_no_server() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("installed");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("installed", &place);
    let server = Server::start(&program, &CORES);
    let address = server.address;

    let worker = Client::connect(address).get("/sw.js");
    let (kind, rules) = (worker.header("content-type"), worker.header("cache-control"));
    assert_eq!((worker.status, kind, rules), (200, Some("text/javascript; charset=utf-8"), Some("no-cache")));
    let pages = "pages: [\"/\", \"/about\", \"/offline\"], offline: \"/offline\"";
    assert!(worker.body.contains(pages), "{}", worker.body);

    let url = format!("http://localhost:{}/", address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    assert_eq!(shown(address, |seen| !seen.is_empty()), "ready");
    assert_eq!(server.stop().code, Some(0));
    refuse_until(address, "/about");
    let _again = Server::run_on(&mut Command::new(&program), &CORES, address);
    assert_eq!(shown(address, |seen| !seen.is_empty()), "No network, About the shop");
}
