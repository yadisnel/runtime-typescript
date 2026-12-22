//! A transport over the sockets of the system.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use rt_std_net::dns::message::answers;
use rt_std_net::dns::{Transport, ask_by_tcp};

fn ask_by_udp(to: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    socket.connect(to)?;
    socket.set_read_timeout(Some(wait))?;
    socket.send(query)?;
    let mut buffer = [0; 512];
    loop {
        let length = socket.recv(&mut buffer)?;
        if answers(&buffer[..length], query) {
            return Ok(buffer[..length].to_vec());
        }
    }
}

/// The sockets of the system, which block, and a clock that the test moves.
#[derive(Default)]
pub struct Blocking(pub std::cell::Cell<Duration>);

impl Transport for &Blocking {
    fn udp(&self, to: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>> {
        std::future::ready(ask_by_udp(to, query, wait))
    }

    fn tcp(&self, to: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>> {
        std::future::ready(ask_by_tcp(to, query, wait))
    }

    fn now(&self) -> Instant {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *START.get_or_init(Instant::now) + self.0.get()
    }
}

/// Runs a future that never waits.
pub fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a future that waits"),
    }
}
