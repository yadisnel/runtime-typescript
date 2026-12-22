//! The bytes of the raw structures of a file, written and read field by field.

use crate::Endian;
use crate::constants::Wrap;
use crate::endian::{I16, I32, I64, U16, U32, U64};

/// A structure of an object file, which is the bytes of its fields in order, without padding.
///
/// Its fields are arrays of bytes and types over them, so its size in memory is its size in the file.
pub trait Pod: Copy {
    /// Passes the bytes to `write`, in one or several pieces.
    fn write_to(&self, write: &mut dyn FnMut(&[u8]));

    /// Reads a value from the start of `bytes` and leaves in `bytes` what follows it. `None` when `bytes` is too short;
    /// what `bytes` holds then is not specified.
    fn read_from(bytes: &mut &[u8]) -> Option<Self>;
}

impl<const N: usize> Pod for [u8; N] {
    fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
        write(self);
    }

    fn read_from(bytes: &mut &[u8]) -> Option<Self> {
        let (head, tail) = bytes.split_first_chunk()?;
        *bytes = tail;
        Some(*head)
    }
}

/// Implements [`Pod`] for a structure from the list of its fields.
macro_rules! pod {
    ($name:ident$(<$endian:ident>)? { $($field:tt),+ }) => {
        impl$(<$endian: Endian>)? crate::pod::Pod for $name$(<$endian>)? {
            fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
                // Names every field: a missing one does not compile.
                let $name { $($field: _),+ } = self;
                $(crate::pod::Pod::write_to(&self.$field, write);)+
            }

            fn read_from(bytes: &mut &[u8]) -> Option<Self> {
                Some($name { $($field: crate::pod::Pod::read_from(bytes)?),+ })
            }
        }
    };
}
pub(crate) use pod;

/// Implements [`Pod`] for the byte-sized constant types.
macro_rules! pod_byte {
    ($($name:ty),+) => {
        $(impl Pod for $name {
            fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
                write(&[self.into_inner()]);
            }

            fn read_from(bytes: &mut &[u8]) -> Option<Self> {
                <[u8; 1]>::read_from(bytes).map(|[byte]| Self::from_inner(byte))
            }
        })+
    };
}

pod_byte!(
    u8,
    crate::elf::FileClass,
    crate::elf::DataEncoding,
    crate::elf::FileVersion,
    crate::elf::OsAbi,
    crate::elf::SymbolInfo,
    crate::elf::SymbolOther
);

macro_rules! pod_endian {
    ($($name:ident),+) => {
        $(impl<E: Endian, T: Copy> Pod for $name<E, T> {
            fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
                write(self.as_bytes());
            }

            fn read_from(bytes: &mut &[u8]) -> Option<Self> {
                Pod::read_from(bytes).map(Self::from_raw)
            }
        })+
    };
}

pod_endian!(U16, U32, U64, I16, I32, I64);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::{Rela64, Sym64};
    use crate::{BigEndian, LittleEndian};

    fn bytes(value: &impl Pod) -> Vec<u8> {
        let mut out = Vec::new();
        value.write_to(&mut |piece| out.extend_from_slice(piece));
        out
    }

    #[test]
    fn fields_in_order_with_their_endianness() {
        let rela = Rela64 {
            r_offset: U64::new(LittleEndian, 0x10),
            r_info: U64::new(LittleEndian, 0x0000_0002_0000_0001),
            r_addend: I64::new(LittleEndian, -4),
        };
        let expected = [
            [0x10, 0, 0, 0, 0, 0, 0, 0],
            [1, 0, 0, 0, 2, 0, 0, 0],
            (-4i64).to_le_bytes(),
        ];
        assert_eq!(bytes(&rela), expected.concat());
        assert_eq!(
            bytes(&U32::<_, u32>::new(BigEndian, 0x0102_0304)),
            [1, 2, 3, 4]
        );
    }

    #[test]
    fn sizes_are_the_ones_of_the_format() {
        assert_eq!(bytes(&Sym64::<LittleEndian>::default()).len(), 24);
        assert_eq!(
            bytes(&Sym64::<LittleEndian>::default()).len(),
            size_of::<Sym64<LittleEndian>>()
        );
    }

    fn round_trip<T: Pod>() {
        let size = size_of::<T>();
        let source: Vec<u8> = (1..).take(size + 3).collect();
        let mut rest = &source[..];
        let value = T::read_from(&mut rest).expect("enough bytes");
        assert_eq!(rest, &source[size..]);
        assert_eq!(bytes(&value), &source[..size]);
        assert!(T::read_from(&mut &source[..size - 1]).is_none());
    }

    #[test]
    fn what_is_read_is_what_was_written() {
        use crate::archive;
        use crate::elf::*;
        round_trip::<FileHeader32<BigEndian>>();
        round_trip::<FileHeader64<LittleEndian>>();
        round_trip::<SectionHeader32<BigEndian>>();
        round_trip::<SectionHeader64<LittleEndian>>();
        round_trip::<CompressionHeader32<LittleEndian>>();
        round_trip::<CompressionHeader64<LittleEndian>>();
        round_trip::<Sym32<LittleEndian>>();
        round_trip::<Sym64<LittleEndian>>();
        round_trip::<Syminfo32<LittleEndian>>();
        round_trip::<Syminfo64<LittleEndian>>();
        round_trip::<Rel32<LittleEndian>>();
        round_trip::<Rel64<LittleEndian>>();
        round_trip::<Rela32<LittleEndian>>();
        round_trip::<Rela64<LittleEndian>>();
        round_trip::<Relr32<LittleEndian>>();
        round_trip::<Relr64<LittleEndian>>();
        round_trip::<ProgramHeader32<LittleEndian>>();
        round_trip::<ProgramHeader64<LittleEndian>>();
        round_trip::<Dyn32<LittleEndian>>();
        round_trip::<Dyn64<LittleEndian>>();
        round_trip::<Versym<LittleEndian>>();
        round_trip::<Verdef<LittleEndian>>();
        round_trip::<Verdaux<LittleEndian>>();
        round_trip::<Verneed<LittleEndian>>();
        round_trip::<Vernaux<LittleEndian>>();
        round_trip::<NoteHeader32<LittleEndian>>();
        round_trip::<NoteHeader64<LittleEndian>>();
        round_trip::<HashHeader<LittleEndian>>();
        round_trip::<GnuHashHeader<LittleEndian>>();
        round_trip::<archive::Header>();
        round_trip::<I16<LittleEndian>>();
    }
}
