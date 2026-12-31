//! The handover over a Unix socket. [`handover_listen`] serves this process's listening descriptors to a
//! successor at a path; [`handover_take`] connects to a predecessor's path, receives its descriptors with their names
//! and addresses, keeps them for [`listen`](crate::listen) and answers, at once or when it is ready
//! ([`handover_receive`]). When the successor answers `ok`, this process stops accepting on every core.

use std::fs::Permissions;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use rt_engine::engine::net::fd_passing::{MAX_FDS, recv_fds, send_fds};

use crate::handover::{Entry, Reply, decode_body, decode_reply, encode_body, encode_reply};
use crate::inherit;

/// The largest body a handover message carries: a line of a name and an address per descriptor.
const MAX_BODY: usize = MAX_FDS * 256;
/// How long the cores of a process that leaves may take to stop accepting: one that is in a long turn does it after it.
const LEAVING: Duration = Duration::from_secs(1);
/// The permissions of the socket file.
const OWNER_ONLY: u32 = 0o600;
/// The wait after an error, so that one that stays does not keep a CPU busy.
const AFTER_ERROR: Duration = Duration::from_millis(100);

/// The listeners of a predecessor, which waits for the answer: it goes on serving if this value is dropped or the process
/// ends.
#[derive(Debug)]
pub struct Taken {
    /// The names and addresses of the listeners.
    pub entries: Vec<Entry>,
    stream: UnixStream,
}

impl Taken {
    /// Answers `ok` and waits until the predecessor has left its path and no core of it accepts connections.
    ///
    /// # Errors
    ///
    /// The error of the socket, when the predecessor ended before or does not leave.
    pub fn confirm(mut self) -> io::Result<Vec<Entry>> {
        self.stream.set_read_timeout(Some(LEAVING * 2))?;
        self.stream.write_all(&encode_reply(&Reply::Ok))?;
        self.stream.shutdown(Shutdown::Write)?;
        io::copy(&mut self.stream, &mut io::sink())?;
        Ok(self.entries)
    }
}

/// Receives the listeners of the predecessor that serves a handover at `path` and keeps them for `listen`. The
/// predecessor accepts connections until [`Taken::confirm`]. A message the runtime cannot use is answered with
/// `error <reason>`, and the predecessor keeps serving.
///
/// # Errors
///
/// The error of connecting or receiving, or a malformed message.
pub fn handover_receive(path: &Path) -> io::Result<Taken> {
    let mut stream = UnixStream::connect(path)?;
    let (body, fds) = recv_fds(&stream, MAX_BODY, MAX_FDS)?;
    let entries = match decode_body(&body) {
        Ok(entries) if entries.len() == fds.len() => entries,
        Ok(entries) => {
            let reason = format!("{} names for {} descriptors", entries.len(), fds.len());
            stream.write_all(&encode_reply(&Reply::Error(reason.clone())))?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, reason));
        }
        Err(e) => {
            stream.write_all(&encode_reply(&Reply::Error(e.to_string())))?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, e));
        }
    };
    inherit::offer(entries.iter().cloned().zip(fds).collect());
    Ok(Taken { entries, stream })
}

/// Takes the listeners of the predecessor that serves a handover at `path` and answers at once, for a program that
/// accepts connections as soon as it has them; returns their names and addresses.
///
/// # Errors
///
/// Those of [`handover_receive`] and [`Taken::confirm`].
pub fn handover_take(path: &Path) -> io::Result<Vec<Entry>> {
    handover_receive(path)?.confirm()
}

/// The largest reply: `error ` and a reason.
const MAX_REPLY: usize = 1024;

/// A handover being served at a path, on a thread of its own.
#[derive(Debug)]
pub struct HandoverServer {
    path: PathBuf,
    thread: JoinHandle<io::Result<Vec<Entry>>>,
}

impl HandoverServer {
    /// The path of the socket.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Waits until a successor took the listeners, and returns what it took.
    ///
    /// # Errors
    ///
    /// The error that ended the serving thread.
    pub fn wait(self) -> io::Result<Vec<Entry>> {
        self.thread.join().unwrap_or_else(|_| Err(io::Error::other("the handover thread panicked")))
    }
}

/// Binds the handover socket at `path`, for the user of the process and nobody else: who connects gets the listeners. A
/// socket file nobody answers on (a predecessor that died) is removed and bound again; a socket another process serves is
/// an error.
fn bind(path: &Path) -> io::Result<UnixListener> {
    let listener = match UnixListener::bind(path) {
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            if UnixStream::connect(path).is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("another process serves a handover at {}", path.display()),
                ));
            }
            std::fs::remove_file(path)?;
            UnixListener::bind(path)
        }
        other => other,
    }?;
    std::fs::set_permissions(path, Permissions::from_mode(OWNER_ONLY))?;
    Ok(listener)
}

/// Sends the registered listeners over one connection and reads the answer; the entries sent when it is `ok`. A successor
/// that ends without an answer did not get to serve.
fn serve_one(mut stream: &UnixStream) -> io::Result<Option<Vec<Entry>>> {
    let registered = inherit::registered()?;
    let entries: Vec<Entry> = registered.iter().map(|(entry, _)| entry.clone()).collect();
    let fds: Vec<_> = registered.iter().map(|(_, fd)| fd.as_fd()).collect();
    send_fds(stream, &encode_body(&entries), &fds)?;
    let mut reply = Vec::new();
    Read::by_ref(&mut stream).take(MAX_REPLY as u64).read_to_end(&mut reply)?;
    if reply.is_empty() {
        return Ok(None);
    }
    match decode_reply(&reply).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))? {
        Reply::Ok => Ok(Some(entries)),
        Reply::Error(_) => Ok(None),
    }
}

/// Serves this process's listeners to a successor at `path`, on a thread of its own: each connection gets every
/// registered listening descriptor; a successor that answers `ok` ends the serving, removes the socket file, and this
/// process stops accepting on every core. One that answers `error` leaves this process serving.
///
/// # Errors
///
/// The error of binding the socket, or another process already serving at `path`.
pub fn handover_listen(path: &Path) -> io::Result<HandoverServer> {
    handover_listen_and(path, || {})
}

/// Does what [`handover_listen`] does, and calls `leaves` before the cores stop accepting, which the successor waits
/// for.
pub(crate) fn handover_listen_and(path: &Path, leaves: impl FnOnce() + Send + 'static) -> io::Result<HandoverServer> {
    let listener = bind(path)?;
    let owned_path = path.to_path_buf();
    let thread_path = owned_path.clone();
    let thread = std::thread::Builder::new().name("rt-handover".into()).spawn(move || {
        loop {
            // The next successor may find what this one did not, such as a free descriptor.
            let served = listener.accept().and_then(|(stream, _)| serve_one(&stream));
            match served {
                Ok(Some(entries)) => {
                    std::fs::remove_file(&thread_path)?;
                    leaves();
                    crate::listen::stop_accepting_everywhere(LEAVING);
                    return Ok(entries);
                }
                Ok(None) => {}
                // Another successor may come.
                Err(error) => {
                    eprintln!("warning: a process did not take the listeners: {error}");
                    std::thread::sleep(AFTER_ERROR);
                }
            }
        }
    })?;
    Ok(HandoverServer { path: owned_path, thread })
}
