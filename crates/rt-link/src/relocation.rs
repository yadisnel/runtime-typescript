//! What a relocation asks for, and how its value is written, for both machines.

use rt_object::elf::RelocationType;

use crate::aarch64::AArch64Instruction;
use crate::bits::BitExtraction as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Signed,
    Unsigned,
}

/// For additional information on ELF relocation types, see "ELF-64 Object File Format" -
/// <https://uclibc.org/docs/elf-64-gen.pdf>. For information on the TLS related relocations, see "ELF
/// Handling For Thread-Local Storage" - <https://www.uclibc.org/docs/tls.pdf>.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RelocationKind {
    /// The absolute address of a symbol or section.
    Absolute,

    /// The size of a symbol rather than its address.
    SymbolSize,

    /// The absolute address of a symbol or section. We are going to extract only the offset
    /// within a page, so dynamic relocation creation must be skipped.
    AbsoluteLowPart,

    /// The address of the symbol, relative to the place of the relocation.
    Relative,

    /// The address of the symbol's GOT entry.
    Got,

    /// The address of the symbol's PLT entry, relative to the place of relocation.
    PltRelative,

    /// The address of the symbol's GOT entry, relative to the place of the relocation.
    GotRelative,

    /// The address of a TLSGD structure, relative to the place of the relocation. A TLSGD
    /// (thread-local storage general dynamic) structure is a pair of values containing a module ID
    /// and the offset within that module's TLS storage.
    TlsGd,

    /// The address of the TLS module ID for the shared object that we're writing, relative to the
    /// place of the relocation. This is used when a TLS variable is defined and used within the
    /// same shared object.
    TlsLd,

    /// The offset of a thread-local within the TLS storage of DSO that defines that thread-local.
    DtpOff,

    /// The address of a GOT entry containing the offset of a TLS variable within the executable's
    /// TLS storage, relative to the place of the relocation.
    GotTpOff,

    /// The address of a GOT entry containing the offset of a TLS variable within the executable's
    /// TLS storage.
    GotTpOffGot,

    /// The offset of a TLS variable within the executable's TLS storage.
    TpOff,

    /// The address of a TLS descriptor structure, relative to the place of the relocation.
    TlsDesc,

    /// The address of a TLS descriptor structure.
    TlsDescGot,

    /// Call to the TLS descriptor trampoline. Used only as a placeholder for a linker relaxation
    /// opportunity.
    TlsDescCall,

    /// No relocation needs to be applied. Produced when we eliminate a relocation due to an
    /// optimisation.
    None,
}

#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub(crate) enum RelocationSize {
    ByteSize(u8),
    BitMasking {
        instruction: AArch64Instruction,
        start: u8,
        end: u8,
    },
}

impl RelocationSize {
    #[must_use]
    pub(crate) const fn bit_mask_aarch64(
        start: u8,
        end: u8,
        instruction: AArch64Instruction,
    ) -> RelocationSize {
        Self::BitMasking {
            instruction,
            start,
            end,
        }
    }
}

pub(crate) const SIZE_4KB: u64 = 1 << 12;
pub(crate) const PAGE_MASK_4KB: u64 = SIZE_4KB - 1;

// Allow range (half-open) of a computed value of a relocation
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub(crate) struct AllowedRange {
    pub(crate) min: i64,
    pub(crate) max: i64,
}

impl AllowedRange {
    #[must_use]
    pub(crate) const fn new(min: i64, max: i64) -> Self {
        Self { min, max }
    }

    #[must_use]
    pub(crate) const fn no_check() -> Self {
        Self::new(i64::MIN, i64::MAX)
    }

    #[must_use]
    /// Note: for the 64-bit size, we actually do signed checks regardless of the `sign` argument
    /// because the `min` and `max` are `i64` type
    pub(crate) const fn from_bit_size(n_bits: usize, sign: Sign) -> Self {
        match n_bits {
            0 | 64 => Self::no_check(),
            1..=62 => {
                let n_bits = n_bits as u32;
                match sign {
                    Sign::Unsigned => Self::new(0, 2i64.pow(n_bits)),
                    Sign::Signed => Self::new(-2i64.pow(n_bits - 1), 2i64.pow(n_bits - 1)),
                }
            }
            _ => panic!("Only sizes up to 62 bits and of 64 bits are supported"),
        }
    }

    #[must_use]
    /// Note: for the 8-byte size, we actually do signed checks regardless of the `sign` argument
    /// because the `min` and `max` are `i64` type
    pub(crate) const fn from_byte_size(n_bytes: usize, sign: Sign) -> Self {
        Self::from_bit_size(8 * n_bytes, sign)
    }

    #[must_use]
    /// Return true if the value is present in the allowed range.
    pub(crate) fn contains(self, value: i64) -> bool {
        // The end of the range without checks is the last value, which is allowed too.
        self.min <= value && (value < self.max || self.max == i64::MAX)
    }
}

#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub(crate) struct RelocationKindInfo {
    pub(crate) kind: RelocationKind,
    pub(crate) size: RelocationSize,
    /// The value is the distance between the 4 KiB pages of the target and of the place.
    pub(crate) page: bool,
    pub(crate) range: AllowedRange,
    pub(crate) alignment: u8,
}

impl RelocationKindInfo {
    fn verify(&self, value: i64) -> Result<(), String> {
        if !(value as u64).is_multiple_of(u64::from(self.alignment)) {
            return Err(format!(
                "the value {value} is not a multiple of {}",
                self.alignment
            ));
        }
        if !self.range.contains(value) {
            return Err(format!(
                "the value {value} is not in [{}, {})",
                self.range.min, self.range.max
            ));
        }
        Ok(())
    }

    pub(crate) fn write_to_buffer(self, value: u64, output: &mut [u8]) -> Result<(), String> {
        self.verify(value as i64)?;
        let size = match self.size {
            RelocationSize::ByteSize(size) => usize::from(size),
            RelocationSize::BitMasking { .. } => size_of::<u32>(),
        };
        let Some(output) = output.get_mut(..size) else {
            return Err("the place is outside its section".into());
        };
        match self.size {
            RelocationSize::ByteSize(_) => output.copy_from_slice(&value.to_le_bytes()[..size]),
            RelocationSize::BitMasking {
                instruction,
                start,
                end,
            } => {
                let extracted = value.extract_bit_range(u32::from(start)..u32::from(end));
                instruction.write_to_value(extracted, (value as i64).is_negative(), output);
            }
        }
        Ok(())
    }
}

/// How a relocation is written once the linker knows its symbol: the new relocation and the change to its instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Relaxation<K> {
    pub(crate) kind: K,
    pub(crate) rel_info: RelocationKindInfo,
}

/// What a relocation needs to know about its symbol to choose a relaxation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Target {
    /// It is in a shared library, so its address is only known when the program starts.
    pub(crate) interposable: bool,
    /// It is a number that does not move with the executable, such as the 0 of a weak symbol without definition.
    pub(crate) absolute: bool,
}

/// A relocation and the code around it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'a> {
    pub(crate) r_type: RelocationType,
    pub(crate) section: &'a [u8],
    pub(crate) offset: usize,
    pub(crate) addend: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_range_from_byte_size() {
        assert_eq!(
            AllowedRange::from_byte_size(0, Sign::Signed),
            AllowedRange::no_check(),
        );
        assert_eq!(
            AllowedRange::from_byte_size(0, Sign::Unsigned),
            AllowedRange::no_check(),
        );
        assert_eq!(
            AllowedRange::from_byte_size(1, Sign::Signed),
            AllowedRange::new(-128, 128)
        );
        assert_eq!(
            AllowedRange::from_byte_size(1, Sign::Unsigned),
            AllowedRange::new(0, 256)
        );
        assert_eq!(
            AllowedRange::from_byte_size(4, Sign::Signed),
            AllowedRange::new(i64::from(i32::MIN), i64::from(i32::MAX) + 1)
        );
        assert_eq!(
            AllowedRange::from_byte_size(4, Sign::Unsigned),
            AllowedRange::new(i64::from(u32::MIN), i64::from(u32::MAX) + 1)
        );
        assert_eq!(
            AllowedRange::from_byte_size(8, Sign::Signed),
            AllowedRange::no_check()
        );
        // 8-byte unsigned is also no check because the range cannot be represented in i64
        assert_eq!(
            AllowedRange::from_byte_size(8, Sign::Unsigned),
            AllowedRange::no_check()
        );

        assert_eq!(
            AllowedRange::from_bit_size(1, Sign::Signed),
            AllowedRange::new(-1, 1),
        );
        assert_eq!(
            AllowedRange::from_bit_size(10, Sign::Signed),
            AllowedRange::new(-512, 512),
        );
        assert_eq!(
            AllowedRange::from_bit_size(10, Sign::Unsigned),
            AllowedRange::new(0, 1024),
        );

        let range = AllowedRange::new(-4096, 4095);
        assert!(range.contains(-4096));
        assert!(range.contains(4094));
        assert!(!range.contains(4095));
        assert!(AllowedRange::no_check().contains(i64::MAX));
    }

    #[test]
    #[should_panic = "Only sizes up to 62 bits"]
    fn a_size_without_a_range() {
        let _ = AllowedRange::from_bit_size(63, Sign::Unsigned);
    }

    fn info(size: RelocationSize) -> RelocationKindInfo {
        RelocationKindInfo {
            kind: RelocationKind::Absolute,
            size,
            page: false,
            range: AllowedRange::new(-8, 0x1000),
            alignment: 4,
        }
    }

    #[test]
    fn values_that_do_not_fit() {
        let word = info(RelocationSize::ByteSize(4));
        let mut out = [0; 6];
        assert_eq!(word.write_to_buffer(8, &mut out), Ok(()));
        assert_eq!(out, [8, 0, 0, 0, 0, 0]);
        let error = |info: RelocationKindInfo, value, out: &mut [u8]| {
            info.write_to_buffer(value, out).unwrap_err()
        };
        assert_eq!(
            error(word, 6, &mut out),
            "the value 6 is not a multiple of 4"
        );
        assert_eq!(
            error(word, 0x1000, &mut out),
            "the value 4096 is not in [-8, 4096)"
        );
        let short = "the place is outside its section";
        assert_eq!(error(word, 8, &mut out[..3]), short);
        let add = RelocationSize::bit_mask_aarch64(0, 12, AArch64Instruction::Add);
        assert_eq!(error(info(add), 8, &mut out[..3]), short);
    }
}
