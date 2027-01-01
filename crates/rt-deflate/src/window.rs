//! The last bytes that a stream gave, which its repetitions copy, with room behind them for the next ones.

use crate::inflate::WINDOW;

/// The longest repetition.
const LONGEST: usize = 258;
/// A repetition is copied in blocks of this length, which the compiler turns into one load and one store.
const BLOCK: usize = 16;
/// What a window leaves free to write in it: a repetition, which may write up to a block past its end.
pub(crate) const ROOM: usize = LONGEST + BLOCK;
/// The most memory of a window. When it is full, its last [`WINDOW`] bytes go to the start.
const MOST: usize = 2 * WINDOW + ROOM;

/// The bytes before `at` are the stream's. Those behind it are zeros, or what a repetition wrote past its end.
#[derive(Clone, Debug, Default)]
pub(crate) struct Window {
    bytes: Vec<u8>,
    at: usize,
    /// Up to here, `bytes` is already in the output.
    given: usize,
}

impl Window {
    /// The bytes that a distance may reach.
    pub(crate) fn len(&self) -> usize {
        self.at
    }

    /// The memory of the window, and where the next byte goes.
    pub(crate) fn parts(&mut self) -> (&mut [u8], usize) {
        (&mut self.bytes, self.at)
    }

    /// Takes what was written in its memory up to `at`.
    pub(crate) fn advance(&mut self, at: usize) {
        self.at = at;
    }

    /// Gives to `out` the bytes that it does not have.
    pub(crate) fn give(&mut self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.bytes[self.given..self.at]);
        self.given = self.at;
    }

    /// Makes room for [`ROOM`] bytes, when there are some to write: a stream that gives none takes no
    /// memory, and a short one little.
    #[inline]
    fn make_room(&mut self, out: &mut Vec<u8>) {
        if self.at + ROOM > self.bytes.len() {
            self.grow(out);
        }
    }

    #[cold]
    fn grow(&mut self, out: &mut Vec<u8>) {
        if self.at > 2 * WINDOW {
            self.give(out);
            self.bytes.copy_within(self.at - WINDOW..self.at, 0);
            (self.at, self.given) = (WINDOW, WINDOW);
        }
        let length = (2 * self.bytes.len()).max(self.at + ROOM).min(MOST);
        self.bytes.resize(length, 0);
    }

    /// Adds a byte. What no longer fits goes to `out`.
    #[inline]
    pub(crate) fn push(&mut self, byte: u8, out: &mut Vec<u8>) {
        self.make_room(out);
        self.bytes[self.at] = byte;
        self.at += 1;
    }

    /// Adds the first bytes of `input`, as many as fit, and says how many.
    pub(crate) fn extend(&mut self, input: &[u8], out: &mut Vec<u8>) -> usize {
        self.make_room(out);
        let free = &mut self.bytes[self.at..];
        let count = input.len().min(free.len());
        free[..count].copy_from_slice(&input[..count]);
        self.at += count;
        count
    }

    /// Repeats the `length` bytes that are `distance` back.
    #[inline]
    pub(crate) fn repeat(&mut self, distance: usize, length: usize, out: &mut Vec<u8>) {
        self.make_room(out);
        repeat(&mut self.bytes, self.at, distance, length);
        self.at += length;
    }
}

/// Writes at `at` the `length` bytes that are `distance` before, in blocks: it may write up to one past the end.
#[inline]
pub(crate) fn repeat(bytes: &mut [u8], at: usize, mut distance: usize, length: usize) {
    let mut done = 0;
    if distance < BLOCK {
        // A short distance repeats itself. Byte by byte until it is as long as a block, and a multiple of it after.
        let far = distance * BLOCK.div_ceil(distance);
        let near = length.min(far - distance);
        while done < near {
            bytes[at + done] = bytes[at + done - distance];
            done += 1;
        }
        distance = far;
    }
    while done < length {
        let from = at + done - distance;
        bytes.copy_within(from..from + BLOCK, at + done);
        done += BLOCK;
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_repetition_is_the_same_as_byte_by_byte() {
        let start: Vec<u8> = (0..60).collect();
        for distance in 1..=start.len() {
            for length in 3..=LONGEST {
                let mut window = Window::default();
                let mut out = Vec::new();
                assert_eq!(window.extend(&start, &mut out), start.len());
                window.repeat(distance, length, &mut out);
                let mut plain = start.clone();
                (0..length).for_each(|_| plain.push(plain[plain.len() - distance]));
                window.give(&mut out);
                assert_eq!(out, plain, "{length} bytes from {distance}");
            }
        }
    }

    #[test]
    fn a_window_keeps_what_a_distance_reaches_and_no_more_memory_than_its_most() {
        let (mut window, mut out, mut plain) = (Window::default(), Vec::new(), Vec::new());
        assert_eq!(window.bytes.capacity(), 0, "nothing yet");
        for step in 0_u32..40_000 {
            let byte = step.wrapping_mul(0x9e37_79b9).to_le_bytes()[3];
            window.push(byte, &mut out);
            assert!(step > 0 || window.bytes.len() < 1024, "a short stream takes little");
            plain.push(byte);
            let distance = plain.len().min(WINDOW);
            assert!(window.len() >= distance);
            window.repeat(distance, 5, &mut out);
            (0..5).for_each(|_| plain.push(plain[plain.len() - distance]));
            assert!(window.bytes.len() <= MOST);
        }
        window.give(&mut out);
        assert_eq!(out, plain);
    }
}
