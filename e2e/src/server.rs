//! A server that `rt` built, running as a process of its own.

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long a server may take to listen or to stop.
const PATIENCE: Duration = Duration::from_secs(10);
const STEP: Duration = Duration::from_millis(10);

/// A server that runs until it is stopped or dropped.
#[derive(Debug)]
pub struct Server {
    process: Child,
    /// Reads what it writes for the errors while it runs, so that a full pipe never stops it.
    errors: Option<JoinHandle<String>>,
    /// Where it listens.
    pub address: SocketAddr,
}

/// How a server ended.
#[derive(Debug)]
pub struct Ended {
    /// Its exit code; none when a signal ended it.
    pub code: Option<i32>,
    /// What it wrote for the errors.
    pub errors: String,
}

/// A port that nothing listens on.
///
/// # Panics
///
/// When the machine has none.
#[must_use]
pub fn free_port() -> u16 {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    taken.local_addr().expect("the address of a listener").port()
}

/// Whether the process at `address` says that its hooks have not ended. What is no answer of HTTP, as that of a server
/// that only speaks TLS, says nothing of that.
fn is_starting(address: SocketAddr) -> bool {
    let mut answer = [0; b"HTTP/1.1 503".len()];
    let mut ask = || {
        let mut stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.write_all(b"GET /_rt/health HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")?;
        stream.read_exact(&mut answer)
    };
    ask().is_ok() && answer == *b"HTTP/1.1 503"
}

impl Server {
    /// Starts `executable` with `variables` on a free port, and waits until it is ready.
    ///
    /// # Panics
    ///
    /// When it does not start or is never ready.
    #[must_use]
    pub fn start(executable: &Path, variables: &[(&str, &str)]) -> Self {
        Self::run(&mut Command::new(executable), variables)
    }

    /// Starts `command`, which becomes a server, as [`Self::start`] does.
    ///
    /// # Panics
    ///
    /// When it does not start or does not listen.
    #[must_use]
    pub fn run(command: &mut Command, variables: &[(&str, &str)]) -> Self {
        Self::run_on(command, variables, SocketAddr::from((Ipv4Addr::LOCALHOST, free_port())))
    }

    /// Does what [`Self::run`] does at `address`, where another server may listen.
    ///
    /// # Panics
    ///
    /// When it does not start or nothing is ready.
    #[must_use]
    pub fn run_on(command: &mut Command, variables: &[(&str, &str)], address: SocketAddr) -> Self {
        let server = Self::listening(command, variables, address);
        let start = Instant::now();
        while is_starting(address) {
            assert!(start.elapsed() < PATIENCE, "it is never ready");
            thread::sleep(STEP);
        }
        server
    }

    /// Starts `command` and waits only until something listens at `address`: until its hooks end, the process answers 503.
    ///
    /// # Panics
    ///
    /// When it does not start or nothing listens.
    #[must_use]
    pub fn listening(command: &mut Command, variables: &[(&str, &str)], address: SocketAddr) -> Self {
        let port = address.port();
        command.env_clear().env("PORT", port.to_string()).envs(variables.iter().copied());
        let process = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
        let mut process = process.unwrap_or_else(|error| panic!("{command:?}: {error}"));
        let errors = process.stderr.take().map(|mut errors| {
            thread::spawn(move || {
                let mut text = String::new();
                errors.read_to_string(&mut text).expect("the errors are a text");
                text
            })
        });
        let mut server = Self { process, errors, address };
        let start = Instant::now();
        while TcpStream::connect(server.address).is_err() {
            let ended = server.process.try_wait().expect("the state of the server");
            assert!(ended.is_none() && start.elapsed() < PATIENCE, "it does not listen: {ended:?} {}", server.errors());
            thread::sleep(STEP);
        }
        server
    }

    /// The number of its process.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.process.id()
    }

    /// Sends a signal by its name, such as `TERM`.
    ///
    /// # Panics
    ///
    /// When the process is not there.
    pub fn signal(&self, name: &str) {
        super::toolchain::done(Command::new("kill").args([&format!("-{name}"), &self.id().to_string()]));
    }

    /// Asks the server to stop, as an orchestrator does, and gives how it ended.
    ///
    /// # Panics
    ///
    /// When it goes on.
    #[must_use]
    pub fn stop(self) -> Ended {
        self.signal("TERM");
        self.ended()
    }

    /// Waits until the server ends.
    ///
    /// # Panics
    ///
    /// When it goes on.
    #[must_use]
    pub fn ended(mut self) -> Ended {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.process.try_wait().expect("the state of the server") {
                break status;
            }
            assert!(start.elapsed() < PATIENCE, "the server goes on");
            thread::sleep(STEP);
        };
        Ended { code: status.code(), errors: self.errors() }
    }

    /// What a server that ended wrote for the errors.
    fn errors(&mut self) -> String {
        let _ = self.process.kill();
        self.errors.take().map_or_else(String::new, |errors| errors.join().expect("the errors are a text"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        // A process that it started may keep the pipe open.
        thread::sleep(STEP);
        if thread::panicking() && self.errors.as_ref().is_some_and(JoinHandle::is_finished) {
            eprintln!("the server wrote:\n{}", self.errors());
        }
    }
}
