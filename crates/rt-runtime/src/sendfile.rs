//! Sending a file range on a connection (002 FR-015): the engine sends with `sendfile(2)`, at most 2 GiB per call and
//! waiting for the socket when it is full, or on `io_uring` through a pipe of the core with `IORING_OP_SPLICE`.

use std::fs::File;
use std::io;

use crate::TcpStream;

/// Sends `len` bytes of `file` from `offset` on `socket`, after the bytes already written to it, and returns the bytes
/// sent: fewer than `len` when the file ends first.
///
/// # Errors
///
/// The error of the socket or of the file, such as a peer that closed the connection.
pub async fn sendfile(socket: &mut TcpStream, file: &File, offset: u64, len: u64) -> io::Result<u64> {
    socket.send_file(file, offset, len).await
}
