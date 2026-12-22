//! The bytes of a connection that no message has taken yet.

/// Bytes that arrive in pieces and leave from the front. What was searched for an end of line is not
/// searched again, and taking a message does not move the ones behind it, so the time a reader spends
/// grows with the bytes and not with their pieces.
#[derive(Debug, Default)]
pub(crate) struct Input {
    buf: Vec<u8>,
    /// Where the bytes not taken begin.
    at: usize,
    /// How far [`Input::until`] looked without finding its end; at least `at`.
    seen: usize,
}

impl Input {
    /// Adds `bytes` at the end.
    pub(crate) fn feed(&mut self, bytes: &[u8]) {
        self.buf.drain(..self.at);
        self.seen -= self.at;
        self.at = 0;
        self.buf.extend_from_slice(bytes);
    }

    /// The bytes not taken.
    pub(crate) fn rest(&self) -> &[u8] {
        &self.buf[self.at..]
    }

    /// How many bytes there are up to the first `end` and with it. Until it arrives, every call must
    /// look for the same `end`.
    pub(crate) fn until(&mut self, end: &[u8]) -> Option<usize> {
        let from = self.seen.saturating_sub(end.len() - 1).max(self.at);
        let found = self.buf[from..].windows(end.len()).position(|w| w == end);
        if found.is_none() {
            self.seen = self.buf.len();
        }
        found.map(|p| from + p + end.len() - self.at)
    }

    /// Takes the first `n` bytes, or all when there are fewer.
    pub(crate) fn take(&mut self, n: usize) -> &[u8] {
        let from = self.at;
        self.at = from.saturating_add(n).min(self.buf.len());
        self.seen = self.at;
        &self.buf[from..self.at]
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn an_end_split_between_pieces_is_found() {
        let mut input = Input::default();
        for piece in [&b"ab\r"[..], b"\n\r", b"\nrest"] {
            assert_eq!(input.until(b"\r\n\r\n"), None);
            input.feed(piece);
        }
        assert_eq!(input.until(b"\r\n\r\n"), Some(6));
        assert_eq!(input.take(6), b"ab\r\n\r\n");
        assert_eq!(input.until(b"st"), Some(4));
        assert_eq!(input.rest(), b"rest");
        input.feed(b"!");
        assert_eq!(input.take(99), b"rest!");
        assert_eq!(input.rest(), b"");
    }
}
