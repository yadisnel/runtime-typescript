//! Integers of any number of bits written one after the other, the most significant bit first, with the interface of
//! `bitstream-io`.

use std::io::{Result, Write};

pub struct BitWriter<W: Write> {
    into: W,
    /// The bits that make no byte yet, at the right.
    held: u8,
    count: u32,
}

/// An integer to write.
pub trait Bits: Copy {
    /// Its two's complement, with the sign in the bits above.
    fn wide(self) -> u64;
}

macro_rules! bits {
    ($($of:ty),*) => {
        $(impl Bits for $of {
            #[inline]
            #[allow(clippy::cast_lossless, clippy::unnecessary_cast)]
            fn wide(self) -> u64 {
                self as i128 as u64
            }
        })*
    };
}
bits!(i8, u8, i16, u16, i32, u32, u64);

impl<W: Write> BitWriter<W> {
    pub fn new(into: W) -> Self {
        Self { into, held: 0, count: 0 }
    }

    pub fn write_bit(&mut self, bit: bool) -> Result<()> {
        self.held = (self.held << 1) | u8::from(bit);
        self.count += 1;
        if self.count == 8 {
            self.into.write_all(&[self.held])?;
            (self.held, self.count) = (0, 0);
        }
        Ok(())
    }

    /// The low `count` bits of `value`, which has no others.
    pub fn write_var<T: Bits>(&mut self, count: u32, value: T) -> Result<()> {
        let wide = value.wide();
        debug_assert!(count >= 64 || wide >> count == 0, "{wide} has more than {count} bits");
        self.low(count, wide)
    }

    pub fn write<const COUNT: u32, T: Bits>(&mut self, value: T) -> Result<()> {
        self.write_var(COUNT, value)
    }

    /// A number with sign in `count` bits.
    pub fn write_signed_var<T: Bits>(&mut self, count: u32, value: T) -> Result<()> {
        self.low(count, value.wide())
    }

    pub fn write_signed<const COUNT: u32, T: Bits>(&mut self, value: T) -> Result<()> {
        self.write_signed_var(COUNT, value)
    }

    fn low(&mut self, count: u32, wide: u64) -> Result<()> {
        (0..count).rev().try_for_each(|at| self.write_bit((wide >> at) & 1 == 1))
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        if self.count == 0 {
            return self.into.write_all(bytes);
        }
        bytes.iter().try_for_each(|byte| self.write_var(8, *byte))
    }

    /// Fills the last byte with zeros.
    pub fn byte_align(&mut self) -> Result<()> {
        while self.count != 0 {
            self.write_bit(false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::BitWriter;

    #[test]
    fn the_bits_go_from_the_most_significant() {
        let mut out = Vec::new();
        let mut bits = BitWriter::new(&mut out);
        bits.write_bit(true).expect("a vector");
        bits.write::<3, u8>(0b010).expect("a vector");
        bits.write_signed::<4, i8>(-2).expect("a vector");
        bits.write_bytes(&[7]).expect("a vector");
        bits.write_var(12, 0xabc_u16).expect("a vector");
        bits.write_bytes(&[0xff]).expect("a vector");
        bits.byte_align().expect("a vector");
        bits.byte_align().expect("a vector");
        assert_eq!(out, [0b1010_1110, 7, 0xab, 0xcf, 0xf0]);
    }
}
