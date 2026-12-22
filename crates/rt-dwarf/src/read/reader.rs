use super::{Error, Result};

/// The bytes of a section and the position of the next one to read.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reader<'data> {
    section: &'data [u8],
    position: usize,
    end: usize,
}

impl<'data> Reader<'data> {
    pub(super) fn new(section: &'data [u8]) -> Self {
        Reader {
            section,
            position: 0,
            end: section.len(),
        }
    }

    /// The offset in the section of the next byte.
    pub(super) fn offset(&self) -> usize {
        self.position
    }

    pub(super) fn is_empty(&self) -> bool {
        self.position == self.end
    }

    /// What is left to read.
    pub(super) fn rest(&self) -> &'data [u8] {
        self.section.get(self.position..self.end).unwrap_or(&[])
    }

    pub(super) fn skip(&mut self, len: usize) -> Result<()> {
        self.split(len).map(|_| ())
    }

    /// The next `len` bytes. This reader goes on after them.
    pub(super) fn split(&mut self, len: usize) -> Result<Self> {
        if len > self.end - self.position {
            return Err(Error::UnexpectedEof);
        }
        let head = Reader {
            end: self.position + len,
            ..*self
        };
        self.position = head.end;
        Ok(head)
    }

    pub(super) fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let value = self.rest().first_chunk().ok_or(Error::UnexpectedEof)?;
        self.position += N;
        Ok(*value)
    }

    pub(super) fn read_u8(&mut self) -> Result<u8> {
        self.array().map(u8::from_le_bytes)
    }

    pub(super) fn read_u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub(super) fn read_u64(&mut self) -> Result<u64> {
        self.array().map(u64::from_le_bytes)
    }

    /// The bytes before the next null byte, which is read too.
    pub(super) fn read_string(&mut self) -> Result<&'data [u8]> {
        let rest = self.rest();
        let end = rest.iter().position(|byte| *byte == 0);
        let string = end.and_then(|end| rest.get(..end));
        let string = string.ok_or(Error::UnexpectedEof)?;
        self.position += string.len() + 1;
        Ok(string)
    }

    pub(super) fn read_uleb128(&mut self) -> Result<u64> {
        let mut result = 0;
        let mut shift = 0;
        loop {
            let byte = self.read_u8()?;
            if shift == 63 && byte > 1 {
                return Err(Error::BadUnsignedLeb128);
            }
            result |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
        }
    }

    pub(super) fn read_sleb128(&mut self) -> Result<i64> {
        let mut result = 0;
        let mut shift = 0;
        loop {
            let byte = self.read_u8()?;
            if shift == 63 && byte != 0 && byte != 0x7f {
                return Err(Error::BadSignedLeb128);
            }
            result |= i64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                if shift < 64 && byte & 0x40 != 0 {
                    // Sign extend the result.
                    result |= !0 << shift;
                }
                return Ok(result);
            }
        }
    }

    /// The length of an entry, in 4 bytes or in 12 of the 64-bit format.
    pub(super) fn read_initial_length(&mut self) -> Result<usize> {
        const MAX_DWARF_32_UNIT_LENGTH: u32 = 0xffff_fff0;
        const DWARF_64_INITIAL_UNIT_LENGTH: u32 = 0xffff_ffff;
        let length = match self.read_u32()? {
            length if length < MAX_DWARF_32_UNIT_LENGTH => length.into(),
            DWARF_64_INITIAL_UNIT_LENGTH => self.read_u64()?,
            length => return Err(Error::UnknownReservedLength(length)),
        };
        usize::try_from(length).map_err(|_| Error::UnexpectedEof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::leb128::write::Leb128;

    #[test]
    fn leb128_round_trips() {
        for value in [0, 1, 63, 64, 127, 128, 98765, u64::MAX >> 1, u64::MAX] {
            let bytes = Leb128::unsigned(value);
            let mut reader = Reader::new(bytes.bytes());
            assert_eq!(reader.read_uleb128(), Ok(value));
            assert!(reader.is_empty());
        }
        for value in [0, 1, -1, 63, 64, -64, -65, -12345, i64::MIN, i64::MAX] {
            let bytes = Leb128::signed(value);
            let mut reader = Reader::new(bytes.bytes());
            assert_eq!(reader.read_sleb128(), Ok(value));
            assert!(reader.is_empty());
        }
    }

    #[test]
    fn leb128_that_does_not_fit_or_end() {
        let mut long = [0xff; 10];
        assert_eq!(
            Reader::new(&long).read_uleb128(),
            Err(Error::BadUnsignedLeb128)
        );
        assert_eq!(
            Reader::new(&long).read_sleb128(),
            Err(Error::BadSignedLeb128)
        );
        long[9] = 0x02;
        assert_eq!(
            Reader::new(&long).read_uleb128(),
            Err(Error::BadUnsignedLeb128)
        );
        assert_eq!(
            Reader::new(&long).read_sleb128(),
            Err(Error::BadSignedLeb128)
        );
        assert_eq!(
            Reader::new(&[0x80]).read_uleb128(),
            Err(Error::UnexpectedEof)
        );
        assert_eq!(
            Reader::new(&[0x80]).read_sleb128(),
            Err(Error::UnexpectedEof)
        );
    }

    #[test]
    fn initial_lengths() {
        let read = |bytes: &[u8]| Reader::new(bytes).read_initial_length();
        assert_eq!(read(&[5, 0, 0, 0]), Ok(5));
        let long = [0xff, 0xff, 0xff, 0xff, 7, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(read(&long), Ok(7));
        assert_eq!(read(&long[..11]), Err(Error::UnexpectedEof));
        let reserved = Error::UnknownReservedLength(0xffff_fff0);
        assert_eq!(read(&[0xf0, 0xff, 0xff, 0xff]), Err(reserved));
    }

    #[test]
    fn strings_and_parts() {
        let mut reader = Reader::new(b"zR\0abc");
        assert_eq!(reader.read_string(), Ok(&b"zR"[..]));
        assert_eq!(reader.read_string(), Err(Error::UnexpectedEof));
        let part = reader.split(2).expect("two bytes");
        assert_eq!((part.rest(), part.offset()), (&b"ab"[..], 3));
        assert_eq!((reader.rest(), reader.offset()), (&b"c"[..], 5));
        assert_eq!(reader.skip(2), Err(Error::UnexpectedEof));
        assert_eq!(reader.skip(1), Ok(()));
        assert!(reader.is_empty());
    }
}
