//! A query over TCP (RFC 1035, section 4.2.2), for the few answers that do not fit in a datagram.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Sends `query` to `server` over a new connection and returns the message that it answers. It blocks for `wait` at most.
///
/// # Errors
///
/// The error of the system, or [`io::ErrorKind::TimedOut`] or [`io::ErrorKind::WouldBlock`] after `wait`.
pub fn ask_by_tcp(server: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
    let end = Instant::now() + wait;
    let mut stream = TcpStream::connect_timeout(&server, wait)?;
    stream.set_write_timeout(Some(wait))?;
    let length = u16::try_from(query.len()).map_err(io::Error::other)?;
    stream.write_all(&[&length.to_be_bytes(), query].concat())?;
    let mut length = [0; 2];
    read(&mut stream, &mut length, end)?;
    let mut message = vec![0; u16::from_be_bytes(length).into()];
    read(&mut stream, &mut message, end)?;
    Ok(message)
}

/// Fills `buffer` before `end`, however slowly the bytes come.
fn read(stream: &mut TcpStream, mut buffer: &mut [u8], end: Instant) -> io::Result<()> {
    while !buffer.is_empty() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(buffer) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => buffer = &mut buffer[count..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
