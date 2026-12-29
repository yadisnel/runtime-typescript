//! The decoders of the Encoding Standard (021 FR-006), with what a stream keeps between two of its chunks.

mod indexes;
mod japanese;
mod labels;
mod multi_byte;
mod unicode;

pub use labels::Encoding;

use japanese::Mode;

/// The bytes of a [`State`].
pub const STATE_BYTES: usize = 8;
/// The bytes of a character that may wait for the rest: three of one of gb18030.
const MAX_TAIL: usize = 3;
const BYTE_ORDER_MARK: char = '\u{feff}';

/// The bytes are not of the encoding, and the decoder was asked to stop then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// What a decoder keeps from one chunk to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The first bytes of a character whose rest has not come.
    tail: [u8; MAX_TAIL],
    tail_len: u8,
    /// Whether there was a character, after which a byte order mark is one more.
    has_begun: bool,
    mode: Mode,
    /// ISO-2022-JP: whether the last thing read was an escape sequence.
    is_after_escape: bool,
}

/// How a decoder is asked to work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Stops at the first bytes that are not of the encoding, in place of writing U+FFFD.
    pub fatal: bool,
    /// Gives the byte order mark as a character.
    pub keeps_mark: bool,
    /// More chunks come after this one.
    pub is_partial: bool,
}

/// What the first bytes of the rest are.
enum Step {
    /// A character, with how many bytes it takes.
    One(char, usize),
    /// Two characters of Big5 that have one pointer.
    Two([char; 2], usize),
    /// An escape sequence.
    Nothing(usize),
    /// Bytes that are not of the encoding.
    Invalid(usize),
    /// The start of a character whose rest is not there.
    Incomplete,
}

impl State {
    /// The state that `bytes` keeps.
    #[must_use]
    pub fn from_bytes(bytes: [u8; STATE_BYTES]) -> Self {
        let [a, b, c, tail_len, has_begun, mode, is_after_escape, _] = bytes;
        Self {
            tail: [a, b, c],
            tail_len: tail_len.min(3),
            has_begun: has_begun != 0,
            mode: Mode::of(mode),
            is_after_escape: is_after_escape != 0,
        }
    }

    /// The state as the program keeps it.
    #[must_use]
    pub fn to_bytes(self) -> [u8; STATE_BYTES] {
        let [a, b, c] = self.tail;
        let (has_begun, is_after_escape) = (u8::from(self.has_begun), u8::from(self.is_after_escape));
        [a, b, c, self.tail_len, has_begun, self.mode as u8, is_after_escape, 0]
    }
}

/// The text of `input`, the next chunk of what `state` has read. After the last chunk, or an error, `state` is new.
///
/// # Errors
///
/// [`Malformed`] when `options` asks to stop at the first bytes that are not of `encoding`.
pub fn decode(encoding: Encoding, state: &mut State, input: &[u8], options: Options) -> Result<String, Malformed> {
    let mut kept = std::mem::take(state);
    let tail = &kept.tail[..usize::from(kept.tail_len)];
    let joined;
    let input = if tail.is_empty() {
        input
    } else {
        joined = [tail, input].concat();
        &joined
    };
    let mut out = String::with_capacity(input.len());
    let taken = run(encoding, &mut kept, input, options, &mut out)?;
    if !out.is_empty() && !kept.has_begun {
        kept.has_begun = true;
        if !options.keeps_mark && encoding.has_mark() && out.starts_with(BYTE_ORDER_MARK) {
            out.remove(0);
        }
    }
    if options.is_partial {
        let rest = &input[taken..];
        kept.tail = [0; MAX_TAIL];
        kept.tail[..rest.len()].copy_from_slice(rest);
        kept.tail_len = u8::try_from(rest.len()).unwrap_or_default();
        *state = kept;
    }
    Ok(out)
}

/// Decodes `input` into `out` and gives how many bytes it took: all but a character that is not whole, if more come.
fn run(
    encoding: Encoding,
    state: &mut State,
    input: &[u8],
    options: Options,
    out: &mut String,
) -> Result<usize, Malformed> {
    let mut at = 0;
    while at < input.len() {
        at += plain(encoding, &input[at..], out);
        let rest = &input[at..];
        if rest.is_empty() {
            break;
        }
        at += match step(encoding, state, rest) {
            Step::One(found, taken) => {
                out.push(found);
                taken
            }
            Step::Two(found, taken) => {
                out.extend(found);
                taken
            }
            Step::Nothing(taken) => taken,
            Step::Incomplete if options.is_partial => break,
            Step::Invalid(_) | Step::Incomplete if options.fatal => return Err(Malformed),
            Step::Invalid(taken) => {
                out.push(char::REPLACEMENT_CHARACTER);
                taken
            }
            Step::Incomplete => {
                out.push(char::REPLACEMENT_CHARACTER);
                // The bytes after an escape that does not end are read again.
                if encoding == Encoding::Iso2022Jp && rest[0] == japanese::ESCAPE { 1 } else { rest.len() }
            }
        };
    }
    Ok(at)
}

/// Writes at once the start of `rest` that needs no table, and gives its length.
fn plain(encoding: Encoding, rest: &[u8], out: &mut String) -> usize {
    let len = match encoding {
        Encoding::Utf8 => rest.utf8_chunks().next().map_or(0, |chunk| chunk.valid().len()),
        Encoding::Utf16Be | Encoding::Utf16Le | Encoding::Iso2022Jp => 0,
        _ => rest.iter().position(|byte| !byte.is_ascii()).unwrap_or(rest.len()),
    };
    out.push_str(str::from_utf8(&rest[..len]).unwrap_or_default());
    len
}

/// What `rest`, which has at least a byte, starts with.
fn step(encoding: Encoding, state: &mut State, rest: &[u8]) -> Step {
    match encoding {
        Encoding::Utf8 => unicode::utf8(rest),
        Encoding::Utf16Be => unicode::utf16(rest, u16::from_be_bytes),
        Encoding::Utf16Le => unicode::utf16(rest, u16::from_le_bytes),
        Encoding::UserDefined => unicode::user_defined(rest[0]),
        Encoding::Gbk | Encoding::Gb18030 => multi_byte::gb18030(rest),
        Encoding::Big5 => multi_byte::big5(rest),
        Encoding::EucKr => multi_byte::euc_kr(rest),
        Encoding::EucJp => japanese::euc_jp(rest),
        Encoding::ShiftJis => japanese::shift_jis(rest),
        Encoding::Iso2022Jp => japanese::iso_2022_jp(&mut state.mode, &mut state.is_after_escape, rest),
        _ => indexes::single_byte(encoding, rest[0]).map_or(Step::Invalid(1), |found| Step::One(found, 1)),
    }
}

impl Encoding {
    /// Whether a text in this encoding may start with a byte order mark that is no part of it.
    const fn has_mark(self) -> bool {
        matches!(self, Self::Utf8 | Self::Utf16Be | Self::Utf16Le)
    }
}
