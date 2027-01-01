//! What changes in the cache of a program, on all its cores and in the processes that share a server,
//! against the servers of `compose.yaml`.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::{Answer, Client};
use rt_e2e::collector::Collector;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, done};

const TRIALS: usize = 1000;
/// The results that are more than a core may keep.
const RESULTS: usize = 100;
/// The connections that ask, which the kernel spreads over the cores.
const CONNECTIONS: usize = 64;
/// How many of them ask in each trial.
const ASKED: usize = 4;
/// What a change may take to get to another process.
const PATIENCE: Duration = Duration::from_secs(10);

/// The server of NATS, which one test uses at a time: the processes of two of them are of the same program, and a change
/// in one test would get to the caches of the other.
static NATS: Mutex<()> = Mutex::new(());

fn nats_alone() -> MutexGuard<'static, ()> {
    NATS.lock().unwrap_or_else(PoisonError::into_inner)
}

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

/// The answer to a request for `path`, with some more headers.
fn shown(client: &mut Client, path: &str, headers: &str) -> Answer {
    client.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n{headers}\r\n").as_bytes());
    let answer = client.answer();
    assert_eq!(answer.status, 200, "{path}: {answer:?}");
    answer
}

/// Several connections to `address`, which the kernel spreads over the cores.
fn opened(address: SocketAddr) -> Vec<Client> {
    thread::scope(|scope| {
        let opened: Vec<_> = (0..CONNECTIONS).map(|_| scope.spawn(|| Client::connect(address))).collect();
        opened.into_iter().map(|client| client.join().expect("a connection")).collect()
    })
}

/// Asks every connection for `path` until its answer has `text`.
fn all_have(clients: &mut [Client], path: &str, text: &str) {
    let start = Instant::now();
    for client in clients {
        while !shown(client, path, "").body.contains(text) {
            assert!(start.elapsed() < PATIENCE, "{path} has no {text}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// What a page says to the caches in front of the server, by its pieces.
fn cache_headers(client: &mut Client) {
    let page = shown(client, "/stock", "");
    let of = |name| page.header(name);
    assert_eq!(of("cache-control"), Some("public, max-age=0, s-maxage=3600, stale-while-revalidate=82800"), "{page:?}");
    assert_eq!([of("surrogate-key"), of("cache-tag")], [Some("source"); 2], "{page:?}");
}

/// Who edits sees in both processes what the file has now, and nobody else does.
fn drafts(clients: &mut [Vec<Client>; 2], source: &Path, published: &str) {
    assert_eq!(clients[0][0].get("/draft").status, 401, "who does not know the secret");
    let on = shown(&mut clients[0][0], "/draft?secret=a%20secret%20of%20the%20editor", "");
    let cookie = on.header("set-cookie").and_then(|cookie| cookie.split(';').next()).expect("a cookie");
    assert!(cookie.starts_with("__Host-rt-draft="), "{cookie}");
    fs::write(source, "a draft").expect("the file of the program");
    for client in clients.iter_mut().flatten() {
        for path in ["/value/a", "/stock", "/cart"] {
            let draft = shown(client, path, &format!("cookie: {cookie}\r\n")).body;
            assert!(draft.contains("a draft"), "{path}: {draft}");
            let usual = shown(client, path, "").body;
            assert!(usual.contains(published), "{path}: {usual}");
        }
    }
}

/// More results than a core may keep: the old ones go out, and each answer is right.
fn limits(process: &mut Process) {
    for at in (0..RESULTS).chain(0..RESULTS) {
        assert!(process.client.get(&format!("/long/{at}")).body.starts_with(&format!("{at} ")), "{at}");
    }
    let metrics = process.client.get("/_rt/metrics").body;
    let count = metrics.lines().find_map(|line| line.strip_prefix("rt_cache_evictions_total "));
    assert!(count.expect("the metric").parse::<f64>().expect("a number") > 0.0, "{metrics}");
}

#[test]
fn the_pages_and_the_pieces_change_on_every_core_of_two_processes() {
    let _alone = nats_alone();
    let cdn = Collector::start();
    let settings = format!(
        "\n[http.client]\nallow = [\"127.0.0.0/8\"]\n[cache]\nbackend = \"nats\"\nmax_bytes = \"256KiB\"\n\
         cdn_purge = \"http://{}/purge\"\n",
        cdn.address
    );
    let (program, source) = made("cached-pages", &settings);
    let path = source.to_str().expect("a path in UTF-8");
    let secret = "a secret that only this test has";
    let variables = [("RT_CORES", "4"), ("SOURCE", path), ("NATS_URL", "nats://nats:4222"), ("RT_SECRET", secret)];
    let mut processes = [Process::start(&program, &variables), Process::start(&program, &variables)];
    let mut clients = processes.each_ref().map(|process| opened(process.server.address));

    // What the build made has no file to read. The first request of each core gets it, and has the page made again.
    for own in &mut clients {
        for (place, client) in own.iter_mut().enumerate() {
            let is_right = |body: &str| body.contains("built") || place > 0 && body.contains("first");
            let page = shown(client, "/stock", "");
            assert!(is_right(&page.body), "{place}: {page:?}");
            assert_eq!(shown(client, "/brief", "").body, "first");
            let visits = [(); 2].map(|()| shown(client, "/cart", "").body);
            assert!(is_right(&visits[0]) && visits[0].contains("visit ") && visits[0] != visits[1], "{visits:?}");
        }
    }
    for (text, writer) in [("by the first", 0), ("by the second", 1)] {
        processes[writer].write(text);
        for client in &mut clients[writer] {
            assert!(shown(client, "/stock", "").body.contains(text), "{text}");
        }
        for path in ["/stock", "/cart", "/value/a"] {
            for own in &mut clients {
                all_have(own, path, text);
            }
        }
        cache_headers(&mut clients[1 - writer][0]);
        let (head, body) = cdn.next(PATIENCE).expect("the change of a tag");
        assert!(head.starts_with("POST /purge ") && body == r#"{"tags":["source"]}"#, "{head}{body}");
    }
    drafts(&mut clients, &source, "by the second");
    // Without a tag, it is the time of the profile that brings the new one.
    for own in &mut clients {
        all_have(own, "/brief", "a draft");
    }
    processes.iter_mut().for_each(limits);
    // Each process tells of the changes that are its own.
    assert_eq!(cdn.next(Duration::from_millis(500)), None);
    for process in processes {
        assert_eq!(process.server.stop().code, Some(0));
    }
}

#[test]
fn after_an_action_every_core_gives_the_new_text() {
    let (program, source) = made("cached-cores", "");
    let source = source.to_str().expect("a path in UTF-8");
    let mut process = Process::start(&program, &[("RT_CORES", "16"), ("SOURCE", source)]);
    let address = process.server.address;
    // The kernel gives a connection to the core of the CPU where it arrives, so they are opened at once.
    let mut clients = opened(address);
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

#[test]
fn what_changes_in_a_process_changes_in_the_others() {
    for (backend, name, url) in [
        ("redis", "REDIS_URL", "redis://redis:6379"),
        ("redis", "REDIS_URL", "redis://valkey:6379"),
        ("nats", "NATS_URL", "nats://nats:4222"),
    ] {
        let (program, source) = made("cached-processes", &format!("\n[cache]\nbackend = \"{backend}\"\n"));
        let source = source.to_str().expect("a path in UTF-8");
        let _alone = (backend == "nats").then(nats_alone);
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

        fs::write(source, "by a script").expect("the file of the program");
        let project = Path::new(source).parent().expect("the folder of the program");
        let mut script = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))).rt();
        done(script.args(["run", "scripts/refresh.ts"]).current_dir(project).envs(variables));
        one.wait_for("a", "by a script");
        other.wait_for("a", "by a script");
        assert_eq!([one.server.stop().code, other.server.stop().code], [Some(0), Some(0)], "{url}");
    }
}
