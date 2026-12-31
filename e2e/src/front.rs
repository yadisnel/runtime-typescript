//! What stands between a browser and a server: it passes on each request and each answer, has pages of its own in the same
//! origin and keeps what the pages tell it. The policy of each answer also asks the browser to tell what it refuses.

use std::io::{self, BufRead, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(90);
const STEP: Duration = Duration::from_millis(20);
/// Where a page sends what it tells, before the name of its list.
const TOLD: &str = "/told/";
/// What a page asks for before the name of a list and a path of the server, which it gets once the list has been told
/// something.
const HELD: &str = "/held/";
/// The list of what the browsers refuse.
pub const REPORTS: &str = "reports";
const POLICY: &str = "content-security-policy";

/// A file that the front has.
#[derive(Clone, Debug)]
pub struct Own {
    /// Its path.
    pub path: &'static str,
    /// Its type of content.
    pub kind: &'static str,
    /// Its policy; empty for one without it.
    pub policy: &'static str,
    /// What it has.
    pub body: Vec<u8>,
}

/// What each list has been told: its name and a text.
type Told = Arc<Mutex<Vec<(String, String)>>>;

/// It runs until the process ends.
#[derive(Debug)]
pub struct Front {
    /// Where it listens.
    pub address: SocketAddr,
    told: Told,
}

impl Front {
    /// Puts a front with the files `own` before the server at `server`.
    ///
    /// # Panics
    ///
    /// When the machine has no free port.
    #[must_use]
    pub fn before(server: SocketAddr, own: Vec<Own>) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let address = listener.local_addr().expect("the address of a listener");
        let (own, told) = (Arc::new(own), Told::default());
        let list = Arc::clone(&told);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let (own, told) = (Arc::clone(&own), Arc::clone(&list));
                // A browser may go away in the middle of an answer.
                thread::spawn(move || drop(converse(stream, server, &own, &told)));
            }
        });
        Self { address, told }
    }

    /// What the list `name` has been told.
    #[must_use]
    pub fn told(&self, name: &str) -> Vec<String> {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.iter().filter(|(list, _)| list == name).map(|(_, text)| text.clone()).collect()
    }

    /// Waits until something that the list `name` has been told is `right`, and gives all of it.
    ///
    /// # Panics
    ///
    /// When nothing is in 90 seconds.
    #[must_use]
    pub fn waited(&self, name: &str, right: impl Fn(&str) -> bool) -> Vec<String> {
        let start = Instant::now();
        loop {
            let told = self.told(name);
            if told.iter().any(|text| right(text)) {
                return told;
            }
            assert!(start.elapsed() < PATIENCE, "{name} has {told:?}");
            thread::sleep(STEP);
        }
    }
}

/// The lines of the head of a message, without the empty one that ends it.
fn head(from: &mut impl BufRead) -> io::Result<Vec<String>> {
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        from.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            return Ok(lines);
        }
        lines.push(line.to_owned());
    }
}

/// The value of the header `line`, when its name is `name`.
fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split_once(':').filter(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
}

/// Answers the only request of a connection.
fn converse(stream: TcpStream, server: SocketAddr, own: &[Own], told: &Told) -> io::Result<()> {
    let mut client = BufReader::new(stream);
    let lines = head(&mut client)?;
    let Some(path) = lines.first().and_then(|line| line.split(' ').nth(1)).map(str::to_owned) else {
        return Ok(());
    };
    let length = lines.iter().find_map(|line| value(line, "content-length")).and_then(|length| length.parse().ok());
    let mut body = vec![0; length.unwrap_or(0)];
    client.read_exact(&mut body)?;
    let (path, lines) = released(path, lines, told);
    let mut client = client.into_inner();
    if let Some(list) = path.strip_prefix(TOLD) {
        let text = String::from_utf8_lossy(&body).into_owned();
        told.lock().unwrap_or_else(PoisonError::into_inner).push((list.to_owned(), text));
        return client.write_all(b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n");
    }
    match own.iter().find(|file| file.path == path) {
        Some(file) => give(&mut client, file),
        None => pass(&mut client, server, &lines, &body),
    }
}

/// The request for `path` once nothing holds it: one under [`HELD`] waits for its list.
fn released(path: String, lines: Vec<String>, told: &Told) -> (String, Vec<String>) {
    let Some((list, rest)) = path.strip_prefix(HELD).and_then(|held| held.split_once('/')) else {
        return (path, lines);
    };
    let start = Instant::now();
    let is_told = || told.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|(own, _)| own == list);
    while !is_told() && start.elapsed() < PATIENCE {
        thread::sleep(STEP);
    }
    let own = format!("/{rest}");
    let lines = lines.iter().enumerate();
    let lines = lines.map(|(at, line)| if at == 0 { line.replacen(&path, &own, 1) } else { line.clone() }).collect();
    (own, lines)
}

fn give(client: &mut TcpStream, file: &Own) -> io::Result<()> {
    let policy = if file.policy.is_empty() { String::new() } else { watched(&format!("{POLICY}: {}", file.policy)) };
    let mut lines = vec!["HTTP/1.1 200 OK".to_owned(), format!("content-type: {}", file.kind), policy];
    lines.retain(|line| !line.is_empty());
    lines.push(format!("content-length: {}", file.body.len()));
    lines.push("connection: close".to_owned());
    client.write_all(written(&lines).as_bytes())?;
    client.write_all(&file.body)
}

/// Passes a request on to the server, and its answer to the client as it comes.
fn pass(client: &mut TcpStream, server: SocketAddr, lines: &[String], body: &[u8]) -> io::Result<()> {
    let mut lines: Vec<String> = lines.iter().filter(|line| value(line, "connection").is_none()).cloned().collect();
    lines.push("connection: close".to_owned());
    let mut server = TcpStream::connect(server)?;
    server.write_all(written(&lines).as_bytes())?;
    server.write_all(body)?;
    let mut answer = BufReader::new(server);
    loop {
        let lines: Vec<String> = head(&mut answer)?.iter().map(|line| watched(line)).collect();
        client.write_all(written(&lines).as_bytes())?;
        // The hints of a page have a head of their own before the one of the answer.
        if !lines.first().is_some_and(|line| line.starts_with("HTTP/1.1 1")) {
            break;
        }
    }
    io::copy(&mut answer, client).map(drop)
}

fn written(lines: &[String]) -> String {
    lines.join("\r\n") + "\r\n\r\n"
}

/// The header `line`, which also says where to tell what is refused when it is a policy.
fn watched(line: &str) -> String {
    match value(line, POLICY) {
        Some(_) => format!("{line}; report-uri {TOLD}{REPORTS}"),
        None => line.to_owned(),
    }
}
