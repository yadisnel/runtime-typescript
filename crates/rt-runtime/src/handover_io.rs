//! The handover over a Unix socket (002 FR-013). [`handover_listen`] serves this process's listening descriptors to a
//! successor at a path; [`handover_take`] connects to a predecessor's path, receives its descriptors with their names
//! and addresses, keeps them for [`listen`](crate::listen) and answers. When the successor answers `ok`, this process
//! stops accepting on every core.

use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use rt_engine::engine::net::fd_passing::{MAX_FDS, recv_fds, send_fds};

use crate::handover::{Entry, Reply, decode_body, decode_reply, encode_body, encode_reply};
use crate::inherit;

/// The largest body a handover message carries: a line of a name and an address per descriptor.
const MAX_BODY: usize = MAX_FDS * 256;

/// Takes the listeners of the predecessor that serves a handover at `path`: receives the descriptors, keeps them for
/// `listen`, and answers `ok`; returns their names and addresses. A message the runtime cannot use is answered with
/// `error <reason>`, and the predecessor keeps serving.
///
/// # Errors
///
/// The error of connecting, receiving or answering, or a malformed message.
pub fn handover_take(path: &Path) -> io::Result<Vec<Entry>> {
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
    stream.write_all(&encode_reply(&Reply::Ok))?;
    Ok(entries)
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

/// Binds the handover socket at `path`. A socket file nobody answers on (a predecessor that died) is removed and bound
/// again; a socket another process serves is an error.
fn bind(path: &Path) -> io::Result<UnixListener> {
    match UnixListener::bind(path) {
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
    }
}

/// Sends the registered listeners over one connection and reads the answer; the entries sent when it is `ok`.
fn serve_one(mut stream: UnixStream) -> io::Result<Option<Vec<Entry>>> {
    let registered = inherit::registered()?;
    let entries: Vec<Entry> = registered.iter().map(|(entry, _)| entry.clone()).collect();
    let fds: Vec<_> = registered.iter().map(|(_, fd)| fd.as_fd()).collect();
    send_fds(&stream, &encode_body(&entries), &fds)?;
    let mut reply = Vec::new();
    Read::by_ref(&mut stream).take(MAX_REPLY as u64).read_to_end(&mut reply)?;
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
    let listener = bind(path)?;
    let owned_path = path.to_path_buf();
    let thread_path = owned_path.clone();
    let thread = std::thread::Builder::new().name("rt-handover".into()).spawn(move || {
        for stream in listener.incoming() {
            if let Some(entries) = serve_one(stream?)? {
                std::fs::remove_file(&thread_path)?;
                crate::listen::stop_accepting_everywhere();
                return Ok(entries);
            }
        }
        Err(io::Error::other("the handover socket stopped accepting"))
    })?;
    Ok(HandoverServer { path: owned_path, thread })
}
