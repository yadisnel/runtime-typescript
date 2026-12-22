//! The bytes of the raw structures of a file, written field by field.

use crate::Endian;
use crate::constants::Wrap;
use crate::endian::{I16, I32, I64, U16, U32, U64};

/// A structure of an object file, which is the bytes of its fields in order, without padding.
pub trait Pod {
    /// Passes the bytes to `write`, in one or several pieces.
    fn write_to(&self, write: &mut dyn FnMut(&[u8]));
}

impl<const N: usize> Pod for [u8; N] {
    fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
        write(self);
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
        $(impl<E: Endian, T> Pod for $name<E, T> {
            fn write_to(&self, write: &mut dyn FnMut(&[u8])) {
                write(self.as_bytes());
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
}
