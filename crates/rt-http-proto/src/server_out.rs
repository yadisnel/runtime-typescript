//! The bytes that wait for the client, in pieces. A large body is a piece of its own that nobody copies, so many answers
//! that wait together do not need a block of memory as large as all of them.

use std::collections::VecDeque;

/// The most bytes of a piece made of several, which goes to the socket at once.
const JOINED: usize = 64 << 10;

/// Bytes in the order in which they go.
#[derive(Debug, Default)]
pub(super) struct Output {
    /// None of them is empty.
    pieces: VecDeque<Vec<u8>>,
    len: usize,
}

impl Output {
    /// How many bytes there are.
    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Adds `bytes`: to the last piece when both are small, or as another one.
    pub(super) fn push(&mut self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        self.len += bytes.len();
        match self.pieces.back_mut() {
            Some(last) if last.len() + bytes.len() <= JOINED => last.extend_from_slice(&bytes),
            _ => self.pieces.push_back(bytes),
        }
    }

    /// Adds what `other` has, and leaves it empty.
    pub(super) fn append(&mut self, other: &mut Output) {
        other.len = 0;
        for piece in other.pieces.drain(..) {
            self.push(piece);
        }
    }

    /// Takes the first piece; empty when there is none.
    pub(super) fn take(&mut self) -> Vec<u8> {
        let piece = self.pieces.pop_front().unwrap_or_default();
        self.len -= piece.len();
        piece
    }
}

#[cfg(test)]
#[path = "server_out_tests.rs"]
mod tests;
