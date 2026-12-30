//! What a browser shows of `rt dev` (041 FR-005): the errors of a build over the page, and the page again after a build
//! that ends well. The program has a page that tells what it shows.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, root};

const PATIENCE: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(20);

struct Browser(Child);

impl Browser {
    /// Opens `url` with a profile of its own in `folder`.
    fn open(url: &str, folder: &Path) -> Self {
        let profile = format!("--user-data-dir={}", folder.display());
        let mut command = Command::new("chromium");
        // The tests run as root in a container, where the sandbox of Chromium does not start.
        command.args(["--headless=new", "--no-sandbox", "--no-first-run", "--disable-gpu", "--disable-dev-shm-usage"]);
        command.args([&profile, url]).stdout(Stdio::null()).stderr(Stdio::null());
        Self(command.spawn().expect("the browser runs"))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits until the page shows something that is `right`, and gives it.
fn shown(address: SocketAddr, right: impl Fn(&str) -> bool) -> String {
    let start = Instant::now();
    loop {
        let seen = Client::connect(address).get("/seen").body;
        if right(&seen) {
            return seen;
        }
        assert!(start.elapsed() < PATIENCE, "the page shows {seen:?}");
        thread::sleep(STEP);
    }
}

// covers 041/FR-005
#[test]
fn the_page_shows_the_errors_of_a_build_until_they_are_fixed() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-overlay");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let save = |text: &str| fs::write(folder.join("src/answer.ts"), text).expect("saved");
    let first = fs::read_to_string(folder.join("src/answer.ts")).expect("a module");

    let _browser = Browser::open(&format!("http://localhost:{}/watched", address.port()), &place.join("profile"));
    shown(address, |seen| seen == "1 nothing");
    save("export const answer: string = 1;\n");
    let error = shown(address, |seen| seen.contains("type::not-assignable"));
    assert!(error.starts_with("1 The build has an error") && error.contains("src/answer.ts:1:14"), "{error}");
    // The program is the one that serves, so the page stays and nothing is over it.
    save(&first);
    shown(address, |seen| seen == "1 nothing");
    save("export const answer = \"1\";\n");
    shown(address, |seen| seen == "2 nothing");
}

/// The addresses of the style sheets that `rt dev` has written for the project in `folder`.
fn sheets(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder.join(".rt/cache/dev/dev.assets")).expect("the files of the program");
    let sheets =
        files.map(|file| file.expect("a file").path()).filter(|path| path.extension().is_some_and(|end| end == "css"));
    sheets.map(|path| format!("/_a/{}", path.file_name().expect("a name").to_string_lossy())).collect()
}

// covers 041/FR-007
// covers 041/FR-008
#[test]
fn a_style_sheet_changes_without_loading_the_page_again() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-styles");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let save = |file: &str, text: &str| fs::write(folder.join("src").join(file), text).expect("saved");

    let first = sheets(&folder);
    assert_eq!(first.len(), 1, "{first:?}");
    let url = format!("http://localhost:{}/styled?sheet={}", address.port(), first[0]);
    let _browser = Browser::open(&url, &place.join("profile"));
    shown(address, |seen| seen == "1 rgb(1, 2, 3) 1");
    save("styled.css", "body { color: rgb(4 5 6) }\n");
    shown(address, |seen| seen == "1 rgb(4, 5, 6) 1");
    // The process before may still serve its own.
    assert_eq!(sheets(&folder).len(), 2);
    save("styled.css", "body { color: }\n");
    save("styled.css", "body { color: rgb(7 8 9) }\n");
    shown(address, |seen| seen == "1 rgb(7, 8, 9) 1");
    save("answer.ts", "export const answer = \"1\";\n");
    shown(address, |seen| seen.starts_with("2 "));
}
