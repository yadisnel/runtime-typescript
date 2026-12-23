//! The decoders of `Uint8Array` (019), which write into bytes that exist and say how far they went: the algorithms
//! `FromBase64` and `FromHex` of ECMAScript.

use crate::arch::Platform;
use crate::base64::tables;
use crate::groups::{PAD, SKIP};
use crate::hex;

const GROUP_BYTES: usize = 3;
const GROUP_CHARS: usize = 4;

/// What to do with a last group that has less than 4 characters: the `lastChunkHandling` of ECMAScript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastChunk {
    /// Takes it with its padding or without it, whatever its bits left over are.
    Loose,
    /// Needs its padding, and zeros in the bits left over.
    Strict,
    /// Leaves it unread when it is not whole.
    StopBeforePartial,
}

impl LastChunk {
    /// All of them, in the order of the numbers they have in the runtime.
    pub const ALL: [Self; 3] = [Self::Loose, Self::Strict, Self::StopBeforePartial];
}

/// How far a decoder went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// The characters read, up to the end of the last group that was written.
    pub read: usize,
    /// The bytes written.
    pub written: usize,
    /// Whether what follows is not in the format.
    pub malformed: bool,
}

/// Writes in `out` the bytes of a base64 text, until `out` is full.
#[must_use]
pub fn base64(text: &[u8], out: &mut [u8], url: bool, last: LastChunk) -> Progress {
    base64_with(text, out, (url, last), Platform::detect())
}

fn base64_with(text: &[u8], out: &mut [u8], (url, last): (bool, LastChunk), platform: Platform) -> Progress {
    let (alphabet, values) = tables(url);
    let mut done = Progress::default();
    while done.written < out.len() {
        let groups = platform.decode64(&text[done.read..], &mut out[done.written..], alphabet, values);
        done.read += groups * GROUP_CHARS;
        done.written += groups * GROUP_BYTES;
        let mut group = Group { text, at: done.read, bits: 0, count: 0, values };
        match group.next(out.len() - done.written) {
            Step::Whole => {
                let bytes = group.bits.to_be_bytes();
                out[done.written..done.written + GROUP_BYTES].copy_from_slice(&bytes[1..]);
                done.written += GROUP_BYTES;
                done.read = group.at;
            }
            Step::Full => return done,
            Step::Bad => return Progress { malformed: true, ..done },
            Step::End(padding) => return group.end(done, (out, padding, last)),
        }
    }
    done
}

/// What a group of characters was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// 4 characters.
    Whole,
    /// More bytes than there is room for.
    Full,
    /// A character that does not belong.
    Bad,
    /// The last one, with less than 4 characters.
    End(Padding),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Padding {
    None,
    /// One `=` where two go.
    Half,
    Whole,
}

struct Group<'a> {
    text: &'a [u8],
    at: usize,
    bits: u32,
    count: usize,
    values: &'static [u8; 256],
}

impl Group<'_> {
    /// The mark or value of the next character that is not white space.
    fn peek(&mut self) -> Option<u8> {
        while let Some(c) = self.text.get(self.at) {
            let value = self.values[usize::from(*c)];
            if value != SKIP {
                return Some(value);
            }
            self.at += 1;
        }
        None
    }

    /// Reads a group for which there is room for `room` bytes.
    fn next(&mut self, room: usize) -> Step {
        while self.count < GROUP_CHARS {
            let Some(value) = self.peek() else { return Step::End(Padding::None) };
            if value == PAD {
                return self.padding();
            }
            if value >= SKIP {
                return Step::Bad;
            }
            // With `count` characters, one more gives `count` bytes.
            if self.count > 1 && room < self.count {
                return Step::Full;
            }
            self.bits = self.bits << 6 | u32::from(value);
            self.count += 1;
            self.at += 1;
        }
        Step::Whole
    }

    /// Reads the padding of a group and the end of the text.
    fn padding(&mut self) -> Step {
        if self.count < 2 {
            return Step::Bad;
        }
        self.at += 1;
        let next = self.peek();
        if self.count == 2 {
            match next {
                None => return Step::End(Padding::Half),
                Some(PAD) => self.at += 1,
                Some(_) => return Step::Bad,
            }
        }
        if self.peek().is_none() { Step::End(Padding::Whole) } else { Step::Bad }
    }

    /// Writes the bytes of the last group after `done`.
    fn end(&self, done: Progress, (out, padding, last): (&mut [u8], Padding, LastChunk)) -> Progress {
        let end = Progress { read: self.text.len(), ..done };
        if self.count == 0 {
            return end;
        }
        if padding != Padding::Whole && last == LastChunk::StopBeforePartial {
            return done;
        }
        let spare = self.count * 6 % 8;
        let is_bad = match padding {
            Padding::Half => true,
            Padding::None => self.count == 1 || last == LastChunk::Strict,
            Padding::Whole => last == LastChunk::Strict && self.bits & ((1 << spare) - 1) != 0,
        };
        if is_bad {
            return Progress { malformed: true, ..done };
        }
        let written = self.count - 1;
        let bytes = (self.bits >> spare << (8 * (GROUP_BYTES - written))).to_be_bytes();
        out[done.written..done.written + written].copy_from_slice(&bytes[1..=written]);
        Progress { written: done.written + written, ..end }
    }
}

/// Writes in `out` the bytes of a hexadecimal text, until `out` is full.
#[must_use]
pub fn hex(text: &[u8], out: &mut [u8]) -> Progress {
    if text.len() % 2 == 1 {
        return Progress { malformed: true, ..Progress::default() };
    }
    let written = out.len().min(text.len() / 2);
    match hex::decode_to(&text[..2 * written], &mut out[..written], Platform::detect()) {
        Ok(()) => Progress { read: 2 * written, written, malformed: false },
        Err(at) => Progress { read: at / 2 * 2, written: at / 2, malformed: true },
    }
}
