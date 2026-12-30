//! What changes in the cache of a program, on all its cores and in the processes that share a server (066 FR-004, SC-003),
//! against the servers of `compose.yaml`.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const TRIALS: usize = 1000;
/// The connections that ask, which the kernel spreads over the cores.
const CONNECTIONS: usize = 64;
/// How many of them ask in each trial.
const ASKED: usize = 4;
/// What a change may take to get to another process.
const PATIENCE: Duration = Duration::from_secs(10);

/// A process of the program, with the connection that calls its actions.
struct Process {
    server: Server,
    client: Client,
    write: String,
    write_for: String,
    write_later: String,
    token: String,
}

impl Process {
    fn start(program: &Path, variables: &[(&str, &str)]) -> Self {
        let server = Server::start(program, variables);
        let mut client = Client::connect(server.address);
        let home = client.get("/").body;
        let lines: Vec<String> = home.lines().map(str::to_owned).collect();
        let [write, write_for, write_later, token] = lines.try_into().unwrap_or_else(|_| panic!("{home}"));
        Self { server, client, write, write_for, write_later, token }
    }

    /// Calls the action of `url` with `body`, a JSON text.
    fn call(&mut self, url: &str, body: &str) {
        let (length, token) = (body.len(), &self.token);
        let head = format!(
            "POST {url} HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}\r\ncontent-type: application/json\r\n\
             accept: application/json\r\norigin: http://localhost\r\ncookie: __Host-rt-csrf={token}\r\n\
             x-rt-csrf: {token}\r\n\r\n{body}"
        );
        self.client.send(head.as_bytes());
        let answer = self.client.answer();
        assert_eq!(answer.status, 200, "{answer:?}");
    }

    fn write(&mut self, text: &str) {
        self.call(&self.write.clone(), &format!("\"{text}\""));
    }

    fn write_later(&mut self, text: &str) {
        self.call(&self.write_later.clone(), &format!("\"{text}\""));
    }

    fn write_for(&mut self, path: &str, text: &str) {
        self.call(&self.write_for.clone(), &format!("{{\"path\":\"{path}\",\"text\":\"{text}\"}}"));
    }

    fn read(&mut self, name: &str) -> String {
        self.client.get(&format!("/value/{name}")).body
    }

    /// Asks for `name` until the answer is `text`.
    fn wait_for(&mut self, name: &str, text: &str) {
        let start = Instant::now();
        while self.read(name) != text {
            assert!(start.elapsed() < PATIENCE, "{name} is not {text}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The program with `settings`, and the file that it reads, with the text `first`.
fn made(name: &str, settings: &str) -> (PathBuf, PathBuf) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program_set("cached", &folder.join(name), settings);
    let source = folder.join(name).join("source.txt");
    fs::write(&source, "first").expect("the file of the program");
    (program, source)
}

// covers 066/FR-004, 066/SC-003
#[test]
fn after_an_action_every_core_gives_the_new_text() {
    let (program, source) = made("cached-cores", "");
    let source = source.to_str().expect("a path in UTF-8");
    let mut process = Process::start(&program, &[("RT_CORES", "16"), ("SOURCE", source)]);
    let address = process.server.address;
    // The kernel gives a connection to the core of the CPU where it arrives, so they are opened at once.
    let mut clients: Vec<Client> = thread::scope(|scope| {
        let opened: Vec<_> = (0..CONNECTIONS).map(|_| scope.spawn(|| Client::connect(address))).collect();
        opened.into_iter().map(|client| client.join().expect("a connection")).collect()
    });
    for client in &mut clients {
        assert_eq!(client.get("/value/a").body, "first");
    }

    for trial in 0..TRIALS {
        let text = format!("text {trial}");
        process.write(&text);
        for place in 0..ASKED {
            let client = &mut clients[(trial * ASKED + place) % CONNECTIONS];
            assert_eq!(client.get("/value/a").body, text, "trial {trial}");
        }
    }

    process.write_for("/value/a", "of a path");
    for client in &mut clients {
        assert_eq!(client.get("/value/a").body, "of a path");
    }
    process.write_for("/value/[name]", "of a route");
    for client in &mut clients {
        assert_eq!(client.get("/value/b").body, "of a route");
    }
    assert_eq!(process.server.stop().code, Some(0));
}

// covers 066/FR-004
#[test]
fn what_changes_in_a_process_changes_in_the_others() {
    for (backend, name, url) in [
        ("redis", "REDIS_URL", "redis://redis:6379"),
        ("redis", "REDIS_URL", "redis://valkey:6379"),
        ("nats", "NATS_URL", "nats://nats:4222"),
    ] {
        let (program, source) = made("cached-processes", &format!("\n[cache]\nbackend = \"{backend}\"\n"));
        let source = source.to_str().expect("a path in UTF-8");
        let variables = [("RT_CORES", "2"), ("SOURCE", source), (name, url)];
        let (mut one, mut other) = (Process::start(&program, &variables), Process::start(&program, &variables));
        assert_eq!([one.read("a"), other.read("a")], ["first", "first"], "{url}");

        one.write("by a tag");
        assert_eq!(one.read("a"), "by a tag", "{url}");
        other.wait_for("a", "by a tag");
        other.write_later("by the other");
        one.wait_for("a", "by the other");
        one.write_for("/value/a", "by a path");
        other.wait_for("a", "by a path");
        assert_eq!([one.server.stop().code, other.server.stop().code], [Some(0), Some(0)], "{url}");
    }
}
