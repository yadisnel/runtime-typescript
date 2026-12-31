//! Servers whose connections a test answers by itself, for the programs that are clients.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use super::toolchain::done;

const PATIENCE: Duration = Duration::from_secs(20);
/// The seconds that a program may take. One that waits for ever fails its test.
const LIMIT: &str = "60";

/// A server that ends with its test.
#[derive(Debug)]
pub struct Peer {
    /// Where it listens.
    pub address: SocketAddr,
    connections: Arc<AtomicUsize>,
}

/// A connection with the head of its first request.
#[derive(Debug)]
pub struct Asked {
    /// The connection, with nothing read after the head.
    pub stream: TcpStream,
    /// The first line of the request.
    pub line: String,
    /// The fields of the request, with their names in lower case.
    pub fields: Vec<(String, String)>,
}

impl Peer {
    /// Listens at `address` and gives each connection to `answer` in a thread, which closes it at its end.
    ///
    /// # Panics
    ///
    /// When the address is taken.
    #[must_use]
    pub fn start(address: SocketAddr, answer: impl Fn(Asked) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind(address).expect("a listener");
        let address = listener.local_addr().expect("an address");
        let (connections, answer) = (Arc::new(AtomicUsize::new(0)), Arc::new(answer));
        let count = Arc::clone(&connections);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                count.fetch_add(1, Ordering::Relaxed);
                let answer = Arc::clone(&answer);
                thread::spawn(move || {
                    if let Some(asked) = Asked::read(stream) {
                        answer(asked);
                    }
                });
            }
        });
        Self { address, connections }
    }

    /// How many connections it has taken.
    #[must_use]
    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::Relaxed)
    }
}

impl Asked {
    /// Reads the head byte by byte, so that nothing after it is lost; nothing when the client leaves before its end.
    fn read(mut stream: TcpStream) -> Option<Self> {
        stream.set_read_timeout(Some(PATIENCE)).ok()?;
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).ok()?;
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).ok()?;
        let mut lines = head.lines();
        let line = lines.next()?.to_owned();
        let named =
            |line: &str| line.split_once(':').map(|(name, value)| (name.to_ascii_lowercase(), value.trim().into()));
        Some(Self { stream, line, fields: lines.filter_map(named).collect() })
    }

    /// The path of the request with its query.
    #[must_use]
    pub fn path(&self) -> &str {
        self.line.split(' ').nth(1).unwrap_or_default()
    }

    /// The value of the field `name`, written in lower case.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
    }

    /// Answers with `status`, as `200 OK`, the lines `fields` and a text, and ends the connection.
    pub fn reply(mut self, status: &str, fields: &str, body: &str) {
        let length = body.len();
        let answer =
            format!("HTTP/1.1 {status}\r\n{fields}Connection: close\r\nContent-Length: {length}\r\n\r\n{body}");
        // A client that has left takes nothing.
        let _ = self.stream.write_all(answer.as_bytes());
    }

    /// Waits until the client closes the connection.
    ///
    /// # Panics
    ///
    /// When it goes on.
    pub fn wait_for_end(&mut self) {
        let mut block = [0; 4096];
        loop {
            match self.stream.read(&mut block) {
                Ok(0) => return,
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => return,
                Err(error) => panic!("the client goes on: {error}"),
            }
        }
    }
}

/// The command that runs a program that ends by itself on one core, with no other environment than `variables`.
#[must_use]
pub fn command(executable: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command.arg(LIMIT).arg(executable).env_clear().env("RT_CORES", "1").envs(variables.iter().copied());
    command
}

/// What such a program prints.
///
/// # Panics
///
/// When it fails or takes too long.
#[must_use]
pub fn printed(executable: &Path, variables: &[(&str, &str)]) -> String {
    String::from_utf8(done(&mut command(executable, variables)).stdout).expect("a text")
}
