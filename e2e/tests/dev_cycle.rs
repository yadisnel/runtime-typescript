//! `rt dev` while a project changes (041): the next build answers soon and no request fails, and a build that fails
//! leaves the one before. The times need an idle machine.

#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, root};

/// The reloads under load.
const RELOADS: usize = 50;
/// How often a request is sent: 100 for each second.
const REQUEST_PERIOD: Duration = Duration::from_millis(10);
/// The largest time from a save to the answer of the new build.
const SAVE_TO_SERVED: Duration = Duration::from_millis(300);
/// The saves whose times are measured, after one that does not count.
const MEASURED: usize = 10;
const PATIENCE: Duration = Duration::from_secs(20);
const STEP: Duration = Duration::from_millis(5);

fn toolchain() -> &'static Toolchain {
    static TOOLCHAIN: OnceLock<Toolchain> = OnceLock::new();
    TOOLCHAIN.get_or_init(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))))
}

/// A project in development.
struct Project {
    folder: PathBuf,
    server: Server,
}

impl Project {
    /// A copy of the project at `from`, which `name` tells from those of other tests.
    fn start(from: &Path, name: &str) -> Self {
        Self::prepared(from, name, |_| {})
    }

    /// Does what [`Self::start`] does, with a copy that `prepares` has changed.
    fn prepared(from: &Path, name: &str, prepares: impl FnOnce(&Path)) -> Self {
        let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&place);
        let folder = place.join("project");
        copy_folder(from, &folder);
        prepares(&folder);
        let mut command = toolchain().rt();
        let cache = place.join("cache");
        let cache = cache.to_str().expect("a text");
        let server =
            Server::run(command.arg("dev").current_dir(&folder), &[("XDG_CACHE_HOME", cache), ("RT_CORES", "2")]);
        Self { folder, server }
    }

    fn save(&self, file: &str, text: &str) {
        fs::write(self.folder.join(file), text).expect("saved");
    }

    /// Waits until a new connection gets `body`, and gives the time that it took.
    fn wait_for(&self, body: &str) -> Duration {
        let start = Instant::now();
        loop {
            let found = Client::connect(self.server.address).get("/").body;
            if found == body {
                return start.elapsed();
            }
            assert!(start.elapsed() < PATIENCE, "it answers {found:?}, not {body:?}");
            thread::sleep(STEP);
        }
    }
}

/// How the message starts with the build that serves, and the one that tells a page to load again.
const READY: &str = r#"{"type":"ready","build":"#;
const RELOAD: &str = r#"{"type":"reload"}"#;

/// The WebSocket of a page with `rt dev`. The texts of the server have no mask, so they are read as they come.
struct Socket(TcpStream, String);

impl Socket {
    fn open(address: SocketAddr) -> Self {
        let mut stream = TcpStream::connect(address).expect("a connection");
        stream.set_read_timeout(Some(PATIENCE)).expect("a limit");
        let host = format!("localhost:{}", address.port());
        // The key is the example of RFC 6455, section 1.3.
        let head = format!(
            "GET /_rt/dev/ws HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nConnection: Upgrade\r\n\
             Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).expect("sent");
        let mut socket = Self(stream, String::new());
        socket.read_until("101 ");
        socket
    }

    /// Reads until `text` comes, and gives what came with it.
    fn wait_for(&mut self, text: &str) -> String {
        self.read_until(text);
        std::mem::take(&mut self.1)
    }

    fn read_until(&mut self, text: &str) {
        let mut buffer = [0; 1 << 14];
        while !self.1.contains(text) {
            let length = self.0.read(&mut buffer).expect("a message");
            assert!(length > 0, "the connection ended without {text}: {}", self.1);
            self.1.push_str(&String::from_utf8_lossy(&buffer[..length]));
        }
    }

    /// Reads as the client does until the page of the build `ready` has to reload: because `rt dev` says so, or because
    /// the process that answers after the connection ended is of another build.
    fn wait_for_reload(mut self, address: SocketAddr, ready: &str) {
        let start = Instant::now();
        let mut buffer = [0; 1 << 14];
        loop {
            assert!(start.elapsed() < PATIENCE, "the page of {ready} is not told to reload: {}", self.1);
            match self.0.read(&mut buffer) {
                Ok(length @ 1..) => self.1.push_str(&String::from_utf8_lossy(&buffer[..length])),
                _ => self = Self::open(address),
            }
            let is_of_another = self.1.contains(READY) && !self.1.contains(ready);
            if self.1.contains(RELOAD) || is_of_another {
                return;
            }
        }
    }
}

fn program() -> PathBuf {
    root().join("e2e/programs/dev")
}

/// Asks again and again until `ends`, on the same connection while the server keeps it or on a new one each time; how
/// many answers came. Each one is right, or the test fails.
fn load(address: SocketAddr, keeps: bool, ends: &AtomicBool) -> usize {
    let mut kept: Option<Client> = None;
    let mut answered = 0;
    while !ends.load(Ordering::Relaxed) {
        let mut client = kept.take().unwrap_or_else(|| Client::connect(address));
        let answer = client.get("/");
        assert_eq!(answer.status, 200, "{answer:?}");
        answered += 1;
        kept = (keeps && answer.header("connection") != Some("close")).then_some(client);
        thread::sleep(REQUEST_PERIOD * 2);
    }
    answered
}

/// Ends the load when it goes, also when the test fails: the threads that ask would go on for ever.
struct Ends<'a>(&'a AtomicBool);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

// covers 041/FR-001, 041/FR-004, 041/SC-002
#[test]
fn no_request_fails_while_the_project_changes() {
    let project = Project::start(&program(), "dev-load");
    project.wait_for("0");
    let ends = AtomicBool::new(false);
    thread::scope(|scope| {
        // Two that ask 50 times for each second.
        let (address, ends) = (project.server.address, &ends);
        let loads = [true, false].map(|keeps| scope.spawn(move || load(address, keeps, ends)));
        let end = Ends(ends);
        for reload in 1..=RELOADS {
            project.save("src/answer.ts", &format!("export const answer = \"{reload}\";\n"));
            project.wait_for(&reload.to_string());
        }
        drop(end);
        for load in loads {
            assert!(load.join().expect("each request is answered") > RELOADS);
        }
    });
}

// covers 041/FR-005
#[test]
fn a_build_that_fails_leaves_the_one_before() {
    let project = Project::start(&program(), "dev-failure");
    project.wait_for("0");
    let mut page = Socket::open(project.server.address);
    let first = page.wait_for(READY);
    let ready = first[first.find(READY).expect("a build")..].split_inclusive('}').next().expect("a message");
    project.save("src/answer.ts", "export const answer: string = 1;\n");
    let error = page.wait_for("type::not-assignable");
    assert!(error.contains(r#""type":"error""#), "{error}");
    assert_eq!(Client::connect(project.server.address).get("/").body, "0");
    project.save("src/answer.ts", "export const answer = \"1\";\n");
    page.wait_for_reload(project.server.address, ready);
    project.wait_for("1");
}

// covers 041/FR-001, 041/FR-010
#[test]
fn only_a_program_of_rt_dev_has_the_client() {
    let project = Project::start(&program(), "dev-client");
    let mut client = Client::connect(project.server.address);
    let page = client.get("/page").body;
    assert!(page.starts_with("<body>page<script src=\"/_rt/dev/client.js?build="), "{page}");
    let streamed = client.get("/streamed").body;
    assert!(streamed.starts_with("<body>streamed</body><script src=\"/_rt/dev/client.js?build="), "{streamed}");
    assert!(client.get("/_rt/dev/client.js").body.contains("/_rt/dev/ws"));
    client.send(b"GET /_rt/dev/client.js HTTP/1.1\r\nhost: other.example\r\n\r\n");
    assert_eq!(client.answer().status, 403);

    // Without `rt dev` the same program answers those paths itself.
    for (name, options) in [("dev-alone", &[][..]), ("dev-release", &["--release"])] {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let server = Server::start(&toolchain().program_with("dev", &folder, options), &[]);
        let mut client = Client::connect(server.address);
        let bodies = ["/page", "/streamed", "/_rt/dev/client.js"].map(|path| client.get(path).body);
        assert_eq!(bodies, ["<body>page</body>", "<body>streamed</body>", "0"], "{name}");
    }
}

// covers 041/FR-004
#[test]
fn the_program_ends_with_rt_dev() {
    let project = Project::start(&program(), "dev-end");
    project.wait_for("0");
    let address = project.server.address;
    drop(project);
    let start = Instant::now();
    while TcpStream::connect(address).is_ok() {
        assert!(start.elapsed() < PATIENCE, "the program goes on without `rt dev`");
        thread::sleep(STEP);
    }
}

// covers 041/FR-003, 041/SC-001
#[test]
fn a_save_in_a_large_project_is_soon_served() {
    let from = root().join("examples/modules-200");
    let project = Project::prepared(&from, "dev-large", |folder| {
        // The page of the first address gives its place to a route that says the answer.
        let route =
            "import { answer } from \"../answer\";\n\nexport const GET = (): Response => new Response(answer);\n";
        fs::remove_file(folder.join("src/routes/index.tsx")).expect("the first page");
        fs::write(folder.join("src/routes/index.ts"), route).expect("saved");
        fs::write(folder.join("src/answer.ts"), "export const answer = \"0\";\n").expect("saved");
    });
    project.wait_for("0");
    let save = |number: usize| {
        project.save("src/answer.ts", &format!("export const answer = \"{number}\";\n"));
        project.wait_for(&number.to_string())
    };
    save(1);
    let mut times: Vec<Duration> = (2..2 + MEASURED).map(save).collect();
    times.sort();
    assert!(times[MEASURED / 2] < SAVE_TO_SERVED, "{times:?}");
}
