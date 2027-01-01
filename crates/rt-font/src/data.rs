//! The numbers of a font, with their highest byte first. Nothing is read past the end of a table.

/// How much of a table may still be read. The parts of a table are where its offsets say, and many offsets may lead to
/// the same bytes: without an end, a small file asks for work that never finishes.
pub(crate) struct Work(usize);

impl Work {
    /// 256 MiB, as the tables of a WOFF2: the largest fonts, with every character of Chinese, have some 30.
    pub const MOST: usize = 256 << 20;
    /// What a part costs besides its bytes.
    const PART: usize = 16;

    pub const fn new() -> Self {
        Self(Self::MOST)
    }

    /// Counts a part of `length` bytes; nothing once there is no more.
    pub fn take(&mut self, length: usize) -> Option<()> {
        self.0 = self.0.checked_sub(length.checked_add(Self::PART)?)?;
        Some(())
    }
}

/// Bytes that are read by their place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Data<'a>(pub &'a [u8]);

impl<'a> Data<'a> {
    pub fn bytes(self, at: usize, length: usize) -> Option<&'a [u8]> {
        self.0.get(at..at.checked_add(length)?)
    }

    /// The bytes from `at` to the end.
    pub fn from(self, at: usize) -> Option<Data<'a>> {
        self.0.get(at..).map(Data)
    }

    pub fn u8(self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(self, at: usize) -> Option<u16> {
        self.0.get(at..)?.first_chunk().map(|bytes| u16::from_be_bytes(*bytes))
    }

    pub fn i16(self, at: usize) -> Option<i16> {
        self.0.get(at..)?.first_chunk().map(|bytes| i16::from_be_bytes(*bytes))
    }

    pub fn u24(self, at: usize) -> Option<u32> {
        self.0.get(at..)?.first_chunk().map(|[a, b, c]| u32::from_be_bytes([0, *a, *b, *c]))
    }

    pub fn u32(self, at: usize) -> Option<u32> {
        self.0.get(at..)?.first_chunk().map(|bytes| u32::from_be_bytes(*bytes))
    }

    /// The number at `at` as an index.
    pub fn index(self, at: usize) -> Option<usize> {
        self.u16(at).map(usize::from)
    }

    /// The same with 32 bits.
    pub fn long(self, at: usize) -> Option<usize> {
        self.u32(at).and_then(|value| usize::try_from(value).ok())
    }

    /// `count` numbers of 16 bits from `at` on.
    pub fn list(self, at: usize, count: usize) -> Option<Vec<u16>> {
        let bytes = self.bytes(at, count.checked_mul(2)?)?;
        Some(bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect())
    }

    /// The table that the offset of 16 bits at `at` leads to; nothing for an offset of 0.
    pub fn follow(self, at: usize) -> Option<Data<'a>> {
        let offset = self.index(at)?;
        if offset == 0 { None } else { self.from(offset) }
    }
}

pub(crate) fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

pub(crate) fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// A length as the 32 bits of a font. No table passes them: its bytes came from a font.
pub(crate) fn long(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// Writes `value` over the two bytes at `at`, which `out` has.
pub(crate) fn set16(out: &mut [u8], at: usize, value: u16) {
    if let Some(bytes) = out.get_mut(at..at + 2) {
        bytes.copy_from_slice(&value.to_be_bytes());
    }
}

/// Fills `out` with zeros up to a multiple of `size`.
pub(crate) fn pad(out: &mut Vec<u8>, size: usize) {
    out.resize(out.len().next_multiple_of(size), 0);
}
