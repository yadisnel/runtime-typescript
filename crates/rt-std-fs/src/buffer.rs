//! The memory of the reads and the writes of an open file. Direct I/O wants it to start at a multiple of the block of the
//! disk, and a program cannot choose where its own bytes are.

use std::io::{ErrorKind, Read, Result};

/// The largest block of the disks, which is a multiple of the others.
const BLOCK: usize = 4096;
/// The bytes of each read of a whole file.
const CHUNK: usize = 1 << 20;

/// Bytes that start where the system needs them.
pub(crate) struct Buffer {
    bytes: Vec<u8>,
    start: usize,
}

impl Buffer {
    /// Zeros, at the start of a block when `is_aligned`.
    pub(crate) fn new(length: usize, is_aligned: bool) -> Self {
        if !is_aligned {
            return Self::from(vec![0; length]);
        }
        let bytes = vec![0; length + BLOCK];
        let start = bytes.as_ptr().align_offset(BLOCK);
        let mut buffer = Self { bytes, start };
        buffer.bytes.truncate(start + length);
        buffer
    }

    /// A copy of `data` at the start of a block.
    pub(crate) fn aligned_copy(data: &[u8]) -> Self {
        let mut buffer = Self::new(data.len(), true);
        buffer.as_mut_slice().copy_from_slice(data);
        buffer
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.bytes[self.start..]
    }

    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.bytes[self.start..]
    }

    /// The first `length` bytes.
    pub(crate) fn into_vec(mut self, length: usize) -> Vec<u8> {
        self.bytes.truncate(self.start + length);
        self.bytes.drain(..self.start);
        self.bytes
    }
}

impl From<Vec<u8>> for Buffer {
    fn from(bytes: Vec<u8>) -> Self {
        Self { bytes, start: 0 }
    }
}

/// The bytes from the cursor to the end of a file with direct I/O.
pub(crate) fn read_direct(mut file: impl Read) -> Result<Vec<u8>> {
    let mut all = Vec::new();
    let mut part = Buffer::new(CHUNK, true);
    loop {
        match file.read(part.as_mut_slice()) {
            Ok(count) => {
                all.extend_from_slice(&part.as_slice()[..count]);
                // Only the end of the file gives a part of a block, and the next read could not start inside it.
                if count % BLOCK != 0 || count == 0 {
                    return Ok(all);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aligned_buffer_starts_at_a_block() {
        for length in [0, 1, BLOCK, 3 * BLOCK + 1] {
            let mut buffer = Buffer::new(length, true);
            assert_eq!(buffer.as_slice().as_ptr().align_offset(BLOCK), 0);
            assert_eq!(buffer.as_slice().len(), length);
            buffer.as_mut_slice().fill(7);
            assert_eq!(buffer.into_vec(length / 2), vec![7; length / 2]);
        }
        assert_eq!(Buffer::aligned_copy(b"abc").as_slice(), b"abc");
        assert_eq!(Buffer::new(3, false).into_vec(2), [0, 0]);
    }

    /// Gives the parts one by one, with an interruption before each.
    struct Parts(Vec<usize>, bool);

    impl Read for Parts {
        fn read(&mut self, into: &mut [u8]) -> Result<usize> {
            self.1 = !self.1;
            if self.1 {
                return Err(ErrorKind::Interrupted.into());
            }
            let count = self.0.remove(0);
            into[..count].fill(1);
            Ok(count)
        }
    }

    #[test]
    fn a_direct_read_ends_at_the_end_or_at_a_part_of_a_block() {
        for (parts, expected) in [(vec![CHUNK, 5], CHUNK + 5), (vec![BLOCK, BLOCK, 0], 2 * BLOCK), (vec![0], 0)] {
            assert_eq!(read_direct(Parts(parts, false)).expect("the bytes").len(), expected);
        }
    }
}
