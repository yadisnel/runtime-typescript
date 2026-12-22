//! Base64 and base32 one group at a time: 3 bytes in 4 characters of 6 bits, or 5 bytes in 8 characters of 5 bits.

/// What a table of values has for a character without a value. Every mark has the highest bit.
pub const BAD: u8 = 0xff;
/// The padding.
pub const PAD: u8 = 0xfe;
/// A character that a tolerant decoder skips.
pub const SKIP: u8 = 0xfd;

/// The shape of a group.
#[derive(Clone, Copy)]
pub struct Shape {
    /// The bits of a character.
    pub width: usize,
    /// The bytes of a group.
    pub bytes: usize,
    /// The characters of a group.
    pub chars: usize,
}

/// The value of each character of `alphabet`, and marks for the others.
pub const fn values(alphabet: &[u8]) -> [u8; 256] {
    let mut table = [BAD; 256];
    let mut value = 0;
    let mut next = alphabet;
    while let [c, rest @ ..] = next {
        table[*c as usize] = value;
        value += 1;
        next = rest;
    }
    table
}

/// Writes `data` in `alphabet`. `blocks` writes the first groups and returns how many.
pub fn encode(
    data: &[u8],
    shape: Shape,
    alphabet: &[u8],
    pad: bool,
    blocks: impl Fn(&[u8], &mut [u8]) -> usize,
) -> Vec<u8> {
    let Shape { width, bytes, chars } = shape;
    let padded = data.len().div_ceil(bytes) * chars;
    let mut out = vec![b'='; padded];
    let done = blocks(data, &mut out);
    let groups = data[done * bytes..].chunks(bytes).zip(out[done * chars..].chunks_exact_mut(chars));
    for (group, text) in groups {
        let bits = group.iter().fold(0u64, |bits, &b| bits << 8 | u64::from(b)) << (8 * (bytes - group.len()));
        let used = (group.len() * 8).div_ceil(width);
        for (i, c) in text[..used].iter_mut().enumerate() {
            let value = bits >> (width * (chars - 1 - i)) & ((1 << width) - 1);
            *c = alphabet[usize::from(value.to_le_bytes()[0])];
        }
    }
    if !pad {
        out.truncate(data.len() / bytes * chars + (data.len() % bytes * 8).div_ceil(width));
    }
    out
}

/// What a decoder accepts.
#[derive(Clone, Copy)]
pub struct Rules {
    /// The value or the mark of each character.
    pub values: &'static [u8; 256],
    /// Whether the characters marked with [`SKIP`] are skipped.
    pub skips: bool,
    /// Whether a last group that is not whole needs its padding.
    pub padded: bool,
    /// Whether the bits left over in the last character must be zero.
    pub canonical: bool,
}

/// Reads `text`. `blocks` reads the first groups and returns how many, up to a character without a value.
///
/// # Errors
///
/// The place of the first character that does not belong, or the length of a text that ends too early.
pub fn decode(
    text: &[u8],
    shape: Shape,
    rules: Rules,
    blocks: impl Fn(&[u8], &mut [u8]) -> usize,
) -> Result<Vec<u8>, usize> {
    let mut out = vec![0; text.len().div_ceil(shape.chars) * shape.bytes];
    let mut len = 0;
    let mut reader = Reader { text, at: 0, last: 0, shape, rules };
    loop {
        let done = blocks(&text[reader.at..], &mut out[len..]);
        reader.at += done * shape.chars;
        len += done * shape.bytes;
        let (bits, count) = reader.group()?;
        let bytes = count * shape.width / 8;
        let whole = (bits << (64 - count * shape.width).min(63)).to_be_bytes();
        out[len..len + bytes].copy_from_slice(&whole[..bytes]);
        len += bytes;
        if count < shape.chars {
            out.truncate(len);
            return Ok(out);
        }
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    /// The place of the last character with a value.
    last: usize,
    shape: Shape,
    rules: Rules,
}

impl Reader<'_> {
    /// The mark or value of the next character that is not skipped.
    fn peek(&mut self) -> Option<u8> {
        loop {
            let value = self.rules.values[usize::from(*self.text.get(self.at)?)];
            if value != SKIP || !self.rules.skips {
                return Some(value);
            }
            self.at += 1;
        }
    }

    /// The bits of a group and how many characters it has. Only the last group has less than the whole, maybe none.
    fn group(&mut self) -> Result<(u64, usize), usize> {
        let (mut bits, mut count) = (0, 0);
        while count < self.shape.chars {
            match self.peek() {
                None => {
                    let whole = count == 0 || !self.rules.padded;
                    return if whole { self.last_group(bits, count) } else { Err(self.at) };
                }
                Some(PAD) if count > 0 => {
                    let group = self.last_group(bits, count)?;
                    return self.padding(self.shape.chars - count).map(|()| group);
                }
                Some(value) if value < PAD.min(SKIP) => {
                    bits = bits << self.shape.width | u64::from(value);
                    count += 1;
                    self.last = self.at;
                    self.at += 1;
                }
                Some(_) => return Err(self.at),
            }
        }
        Ok((bits, count))
    }

    /// Checks the characters of a group that is not whole.
    fn last_group(&self, bits: u64, count: usize) -> Result<(u64, usize), usize> {
        let left = count * self.shape.width % 8;
        if left >= self.shape.width {
            // The last character has no bit of a byte.
            return Err(self.at);
        }
        if self.rules.canonical && bits & ((1 << left) - 1) != 0 {
            return Err(self.last);
        }
        Ok((bits, count))
    }

    /// Reads `count` characters of padding and the end of the text.
    fn padding(&mut self, count: usize) -> Result<(), usize> {
        for _ in 0..count {
            if self.peek() != Some(PAD) {
                return Err(self.at);
            }
            self.at += 1;
        }
        if self.peek().is_none() { Ok(()) } else { Err(self.at) }
    }
}
