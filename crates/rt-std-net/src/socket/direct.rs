//! The sockets of the system, which block: for the programs that run without the engine, as those of the tests of the
//! compiler. What the engine does while others work is here a future that has ended.

use std::future::{Ready, ready};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Listening, Place};

/// How many bytes a read asks for.
const BLOCK: usize = 64 * 1024;

pub(crate) enum Stream {
    Tcp(TcpStream),
    Unix(UnixStream),
}

/// The name of a socket of the Unix domain; empty for one without it.
fn unix_place(address: &std::os::unix::net::SocketAddr) -> Place {
    Place::Unix(address.as_pathname().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default())
}

impl Stream {
    pub(crate) fn connect(to: SocketAddr, from: Option<IpAddr>, wait: Option<Duration>) -> io::Result<Self> {
        // The standard library chooses the address of this side.
        if from.is_some() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        match wait {
            Some(wait) => TcpStream::connect_timeout(&to, wait),
            None => TcpStream::connect(to),
        }
        .map(Self::Tcp)
    }

    pub(crate) fn connect_unix(path: &Path) -> io::Result<Self> {
        UnixStream::connect(path).map(Self::Unix)
    }

    pub(crate) fn read(&self) -> Ready<io::Result<Vec<u8>>> {
        ready(self.read_block())
    }

    fn read_block(&self) -> io::Result<Vec<u8>> {
        let mut data = vec![0; BLOCK];
        let count = match self {
            Self::Tcp(stream) => (&*stream).read(&mut data),
            Self::Unix(stream) => (&*stream).read(&mut data),
        }?;
        data.truncate(count);
        Ok(data)
    }

    pub(crate) fn write(&self, data: &[u8]) -> Ready<io::Result<()>> {
        ready(match self {
            Self::Tcp(stream) => (&*stream).write_all(data),
            Self::Unix(stream) => (&*stream).write_all(data),
        })
    }

    pub(crate) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        match self {
            Self::Tcp(stream) => stream.shutdown(how),
            Self::Unix(stream) => stream.shutdown(how),
        }
    }

    /// Ends the two directions; the system keeps the socket until the connection has no owner.
    pub(crate) fn close(&self) -> Ready<io::Result<()>> {
        // The other side may have ended them before.
        let _ = self.shutdown(Shutdown::Both);
        ready(Ok(()))
    }

    pub(crate) fn set_nodelay(&self, on: bool) -> io::Result<()> {
        match self {
            Self::Tcp(stream) => stream.set_nodelay(on),
            Self::Unix(_) => Ok(()),
        }
    }

    pub(crate) fn places(&self) -> io::Result<(Place, Place)> {
        Ok(match self {
            Self::Tcp(stream) => (Place::Ip(stream.local_addr()?), Place::Ip(stream.peer_addr()?)),
            Self::Unix(stream) => (unix_place(&stream.local_addr()?), unix_place(&stream.peer_addr()?)),
        })
    }
}

/// What the standard library, which does not turn it on, does for a connection that asks the other side whether it lives.
pub(crate) fn set_keep_alive(idle: Option<Duration>) -> io::Result<()> {
    if idle.is_some() { Err(io::ErrorKind::Unsupported.into()) } else { Ok(()) }
}

pub(crate) enum Listener {
    Tcp(TcpListener),
    Unix(UnixListener, PathBuf),
}

impl Listener {
    /// The standard library chooses how many connections wait, and there is one core.
    pub(crate) fn listen(address: SocketAddr, _: Listening) -> io::Result<Self> {
        TcpListener::bind(address).map(Self::Tcp)
    }

    pub(crate) fn listen_unix(path: &Path) -> io::Result<Self> {
        UnixListener::bind(path).map(|listener| Self::Unix(listener, path.to_owned()))
    }

    pub(crate) fn accept(&self) -> io::Result<Stream> {
        match self {
            Self::Tcp(listener) => listener.accept().map(|(stream, _)| Stream::Tcp(stream)),
            Self::Unix(listener, _) => listener.accept().map(|(stream, _)| Stream::Unix(stream)),
        }
    }

    pub(crate) fn place(&self) -> io::Result<Place> {
        Ok(match self {
            Self::Tcp(listener) => Place::Ip(listener.local_addr()?),
            Self::Unix(_, path) => Place::Unix(path.to_string_lossy().into_owned()),
        })
    }

    pub(crate) fn close(&self) {
        if let Self::Unix(_, path) = self {
            // Somebody may have removed it before.
            let _ = std::fs::remove_file(path);
        }
    }
}
