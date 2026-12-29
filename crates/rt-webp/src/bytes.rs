//! Integers of a stream, with the least significant byte first.

use std::io::{self, Read, Write};

/// What reads integers.
pub(crate) trait ReadBytes: Read {
    fn read_u8(&mut self) -> io::Result<u8> {
        let mut bytes = [0; 1];
        self.read_exact(&mut bytes)?;
        Ok(bytes[0])
    }

    fn read_u16(&mut self) -> io::Result<u16> {
        let mut bytes = [0; 2];
        self.read_exact(&mut bytes)?;
        Ok(u16::from_le_bytes(bytes))
    }

    fn read_u24(&mut self) -> io::Result<u32> {
        let mut bytes = [0; 4];
        self.read_exact(&mut bytes[..3])?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn read_u32(&mut self) -> io::Result<u32> {
        let mut bytes = [0; 4];
        self.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }
}

impl<R: Read + ?Sized> ReadBytes for R {}

/// What writes integers.
pub(crate) trait WriteBytes: Write {
    fn write_u16(&mut self, value: u16) -> io::Result<()> {
        self.write_all(&value.to_le_bytes())
    }

    /// Writes the low 24 bits of `value`.
    fn write_u24(&mut self, value: u32) -> io::Result<()> {
        self.write_all(&value.to_le_bytes()[..3])
    }
}

impl<W: Write + ?Sized> WriteBytes for W {}
