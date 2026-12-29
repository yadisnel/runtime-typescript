//! A transport over the sockets of the system, which block.

use std::future::ready;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::dns::message::answers;
use crate::dns::{Transport, ask_by_tcp};

/// The longest answer to a query that asks for no more than the first format of the DNS has.
const LONGEST: usize = 512;

/// The sockets of the system.
#[derive(Clone, Copy, Debug, Default)]
pub struct Direct;

/// Sends `query` to `server` and returns its answer. It blocks for `wait` at most, whatever else arrives.
///
/// # Errors
///
/// The error of the system, or [`io::ErrorKind::TimedOut`] after `wait`.
pub fn ask_by_udp(server: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
    let end = Instant::now() + wait;
    let any = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let socket = UdpSocket::bind(SocketAddr::new(any, 0))?;
    socket.connect(server)?;
    socket.send(query)?;
    let mut buffer = [0; LONGEST];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        socket.set_read_timeout(Some(left))?;
        match socket.recv(&mut buffer) {
            Ok(length) if answers(&buffer[..length], query) => return Ok(buffer[..length].to_vec()),
            Ok(_) => {}
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {}
            Err(e) => return Err(e),
        }
    }
}

impl Transport for Direct {
    fn udp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>> {
        ready(ask_by_udp(server, query, wait))
    }

    fn tcp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>> {
        ready(ask_by_tcp(server, query, wait))
    }
}
