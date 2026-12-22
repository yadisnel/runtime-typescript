//! Write DWARF's "Little Endian Base 128" (LEB128) variable length integer encoding.
//!
//! ```
//! use rt_dwarf::leb128;
//!
//! let mut bytes = Vec::new();
//! leb128::write::signed(&mut bytes, -12345).expect("a vector takes every byte");
//! leb128::write::unsigned(&mut bytes, 98765).expect("a vector takes every byte");
//! assert_eq!(bytes, [0xc7, 0x9f, 0x7f, 0xcd, 0x83, 0x06]);
//! ```

const CONTINUATION_BIT: u8 = 1 << 7;

#[inline]
fn low_bits_of_byte(byte: u8) -> u8 {
    byte & !CONTINUATION_BIT
}

#[inline]
fn low_bits_of_u64(val: u64) -> u8 {
    let byte = val & u64::from(u8::MAX);
    low_bits_of_byte(byte as u8)
}

/// A module for writing integers encoded as LEB128.
pub mod write {
    use super::{CONTINUATION_BIT, low_bits_of_u64};

    /// An encoded LEB128 value.
    ///
    /// May be signed or unsigned.
    #[derive(Debug, Clone, Copy)]
    pub struct Leb128 {
        bytes: [u8; 10],
        len: u8,
    }

    impl Leb128 {
        /// Return the bytes for the encoded value.
        pub fn bytes(&self) -> &[u8] {
            &self.bytes[..self.len as usize]
        }

        /// Return the length of the encoded bytes.
        pub(crate) fn len(&self) -> usize {
            self.len as usize
        }

        /// Generate the LEB128 encoding for the given unsigned number.
        pub fn unsigned(mut val: u64) -> Self {
            let mut bytes = [0; 10];
            let mut len = 0;
            loop {
                let mut byte = low_bits_of_u64(val);
                val >>= 7;
                if val != 0 {
                    // More bytes to come, so set the continuation bit.
                    byte |= CONTINUATION_BIT;
                }

                bytes[len] = byte;
                len += 1;

                if val == 0 {
                    return Leb128 {
                        bytes,
                        len: len as u8,
                    };
                }
            }
        }

        /// Generate the LEB128 encoding for the given signed number.
        pub fn signed(mut val: i64) -> Self {
            let mut bytes = [0; 10];
            let mut len = 0;
            loop {
                let mut byte = val as u8;
                // Keep the sign bit for testing
                val >>= 6;
                let done = val == 0 || val == -1;
                if done {
                    byte &= !CONTINUATION_BIT;
                } else {
                    // Remove the sign bit
                    val >>= 1;
                    // More bytes to come, so set the continuation bit.
                    byte |= CONTINUATION_BIT;
                }

                bytes[len] = byte;
                len += 1;

                if done {
                    return Leb128 {
                        bytes,
                        len: len as u8,
                    };
                }
            }
        }

        /// Write the bytes.
        ///
        /// Returns the written length.
        pub fn write<W: std::io::Write>(&self, w: &mut W) -> std::io::Result<usize> {
            w.write_all(self.bytes())?;
            Ok(self.len())
        }
    }

    /// Write the given unsigned number using the LEB128 encoding to the given
    /// `std::io::Write`able. Returns the number of bytes written to `w`, or an
    /// error if writing failed.
    pub fn unsigned<W>(w: &mut W, val: u64) -> Result<usize, std::io::Error>
    where
        W: std::io::Write,
    {
        Leb128::unsigned(val).write(w)
    }

    /// Return the size of the LEB128 encoding of the given unsigned number.
    pub fn uleb128_size(mut val: u64) -> usize {
        let mut size = 0;
        loop {
            val >>= 7;
            size += 1;
            if val == 0 {
                return size;
            }
        }
    }

    /// Write the given signed number using the LEB128 encoding to the given
    /// `std::io::Write`able. Returns the number of bytes written to `w`, or an
    /// error if writing failed.
    pub fn signed<W>(w: &mut W, val: i64) -> Result<usize, std::io::Error>
    where
        W: std::io::Write,
    {
        Leb128::signed(val).write(w)
    }

    /// Return the size of the LEB128 encoding of the given signed number.
    pub fn sleb128_size(mut val: i64) -> usize {
        let mut size = 0;
        loop {
            val >>= 6;
            let done = val == 0 || val == -1;
            val >>= 1;
            size += 1;
            if done {
                return size;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::write::*;

    #[test]
    fn sizes_match_the_bytes_written() {
        for shift in 0..64 {
            for val in [1u64 << shift, (1 << shift) - 1, u64::MAX >> shift] {
                assert_eq!(uleb128_size(val), Leb128::unsigned(val).len(), "{val}");
                for val in [val as i64, (val as i64).wrapping_neg()] {
                    assert_eq!(sleb128_size(val), Leb128::signed(val).len(), "{val}");
                }
            }
        }
    }

    #[test]
    fn examples_of_the_dwarf_standard() {
        let unsigned: [(u64, &[u8]); 5] = [
            (2, &[2]),
            (127, &[127]),
            (128, &[0x80, 1]),
            (130, &[0x82, 1]),
            (12857, &[0xb9, 0x64]),
        ];
        for (val, bytes) in unsigned {
            assert_eq!(Leb128::unsigned(val).bytes(), bytes);
        }
        let signed: [(i64, &[u8]); 6] = [
            (2, &[2]),
            (-2, &[0x7e]),
            (127, &[0xff, 0]),
            (-127, &[0x81, 0x7f]),
            (128, &[0x80, 1]),
            (-129, &[0xff, 0x7e]),
        ];
        for (val, bytes) in signed {
            assert_eq!(Leb128::signed(val).bytes(), bytes);
        }
    }
}
