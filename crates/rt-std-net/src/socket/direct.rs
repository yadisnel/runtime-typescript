//! The sockets of the system, which block: for the programs that run without the engine, as those of the tests of the
//! compiler. What the engine does while others work is here a future that has ended.

use std::cell::Cell;
use std::future::{Ready, poll_fn, ready};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use super::{Listening, Place};

/// How many bytes a read asks for.
const BLOCK: usize = 64 * 1024;
/// How long a read of a patient operation keeps the thread.
const SHORT: Duration = Duration::from_millis(20);

thread_local! {
    static IS_PATIENT: Cell<bool> = const { Cell::new(false) };
}

/// Does `operation` without keeping the thread while the other side says nothing or nobody connects: it waits, and
/// whoever polls it does so again.
pub async fn patiently<T>(operation: impl Future<Output = T>) -> T {
    with_patience(true, operation).await
}

/// Does `operation` keeping the thread, also inside of a patient one: nobody will poll it again.
pub(crate) async fn at_once<T>(operation: impl Future<Output = T>) -> T {
    with_patience(false, operation).await
}

async fn with_patience<T>(is_patient: bool, operation: impl Future<Output = T>) -> T {
    let mut operation = pin!(operation);
    poll_fn(|context| {
        let before = IS_PATIENT.replace(is_patient);
        let polled = operation.as_mut().poll(context);
        IS_PATIENT.set(before);
        polled
    })
    .await
}

/// What `attempt` gives, which in a patient operation is made again while it would block.
async fn retried<T>(attempt: impl Fn(bool) -> io::Result<T>) -> io::Result<T> {
    poll_fn(|_| {
        let is_patient = IS_PATIENT.get();
        match attempt(is_patient) {
            Err(error) if is_patient && error.kind() == io::ErrorKind::WouldBlock => Poll::Pending,
            ended => Poll::Ready(ended),
        }
    })
    .await
}

pub(crate) enum Stream {
    Tcp(TcpStream),
    Unix(UnixStream),
}

/// The name of a socket of the Unix domain; empty for one without it.
fn unix_place(address: &std::os::unix::net::SocketAddr) -> Place {
    Place::Unix(address.as_pathname().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default())
}

impl Stream {
    pub(crate) fn connect(to: SocketAddr, from: Option<SocketAddr>, wait: Option<Duration>) -> io::Result<Self> {
        // The standard library chooses the address of this side.
        if from.is_some() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        match wait {
            // The system takes no time of zero.
            Some(Duration::ZERO) => Err(io::ErrorKind::TimedOut.into()),
            Some(wait) => TcpStream::connect_timeout(&to, wait),
            None => TcpStream::connect(to),
        }
        .map(Self::Tcp)
    }

    pub(crate) fn connect_unix(path: &Path) -> io::Result<Self> {
        UnixStream::connect(path).map(Self::Unix)
    }

    pub(crate) async fn read(&self) -> io::Result<Vec<u8>> {
        retried(|is_patient| self.read_block(is_patient.then_some(SHORT))).await
    }

    fn read_block(&self, wait: Option<Duration>) -> io::Result<Vec<u8>> {
        if wait.is_some() {
            // Some systems refuse it when the other side has ended, and then no read waits.
            let _ = match self {
                Self::Tcp(stream) => stream.set_read_timeout(wait),
                Self::Unix(stream) => stream.set_read_timeout(wait),
            };
        }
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

    pub(crate) async fn accept(&self) -> io::Result<Stream> {
        retried(|is_patient| self.accept_one(is_patient)).await
    }

    /// Some systems give the new connection the mode of the socket that takes it.
    fn accept_one(&self, is_patient: bool) -> io::Result<Stream> {
        match self {
            Self::Tcp(listener) => {
                listener.set_nonblocking(is_patient)?;
                let (stream, _) = listener.accept()?;
                stream.set_nonblocking(false).map(|()| Stream::Tcp(stream))
            }
            Self::Unix(listener, _) => {
                listener.set_nonblocking(is_patient)?;
                let (stream, _) = listener.accept()?;
                stream.set_nonblocking(false).map(|()| Stream::Unix(stream))
            }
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

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::pin::Pin;
    use std::task::{Context, Waker};
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_patient_operation_waits_for_the_other_side_without_keeping_the_thread() {
        let mut context = Context::from_waker(Waker::noop());
        let path = std::env::temp_dir().join(format!("rt-patient-{}", std::process::id()));
        let here = std::net::Ipv4Addr::LOCALHOST;
        let tcp = TcpListener::bind((here, 0)).expect("a listener");
        let address = tcp.local_addr().expect("its address");
        let listeners = [Listener::Tcp(tcp), Listener::listen_unix(&path).expect("a listener")];
        let connects = [|to, _: &Path| Stream::connect(to, None, None), |_, path: &Path| Stream::connect_unix(path)];
        for (listener, connect) in listeners.iter().zip(connects) {
            let mut taken = pin!(patiently(listener.accept()));
            assert!(taken.as_mut().poll(&mut context).is_pending());
            let client = connect(address, &path).expect("a connection");
            let server = soon(taken.as_mut()).expect("a client");

            let mut read = pin!(patiently(server.read()));
            assert!(read.as_mut().poll(&mut context).is_pending());
            assert!(pin!(client.write(b"one")).poll(&mut context).is_ready());
            assert_eq!(soon(read.as_mut()).expect("what it wrote"), b"one");
            listener.close();
        }
        // Outside of one, the socket keeps the thread, and a wait that ends is an error.
        assert_eq!(retried_once(ErrorKind::WouldBlock), Poll::Ready(ErrorKind::WouldBlock));
    }

    /// What `wait` gives when it is asked again until the system has done its part, which may be a moment later.
    fn soon<W: Future>(mut wait: Pin<&mut W>) -> W::Output {
        let mut context = Context::from_waker(Waker::noop());
        let limit = Instant::now() + Duration::from_secs(10);
        while Instant::now() < limit {
            if let Poll::Ready(given) = wait.as_mut().poll(&mut context) {
                return given;
            }
            std::thread::yield_now();
        }
        panic!("nothing comes")
    }

    fn retried_once(kind: ErrorKind) -> Poll<ErrorKind> {
        let attempt = |_: bool| Err::<(), _>(kind.into());
        let mut context = Context::from_waker(Waker::noop());
        pin!(retried(attempt))
            .poll(&mut context)
            .map(|ended| ended.map_or_else(|error| error.kind(), |()| ErrorKind::Other))
    }
}
