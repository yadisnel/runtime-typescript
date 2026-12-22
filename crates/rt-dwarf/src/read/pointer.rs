use crate::constants::{self, DwEhPe};

use super::{Error, Reader, Result};

/// A decoded pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// This value is the decoded pointer value.
    Direct(u64),
    /// This value is *not* the pointer value, but points to the address of where the real pointer value lives. In other
    /// words, deref this pointer to get the real pointer value.
    Indirect(u64),
}

impl Pointer {
    /// Return the pointer value, whether it is direct or indirect.
    pub fn pointer(self) -> u64 {
        match self {
            Pointer::Direct(value) | Pointer::Indirect(value) => value,
        }
    }
}

/// The addresses that the relative pointers of a section need.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Bases {
    /// The address of the section that holds the pointer.
    pub(super) section: u64,
    /// The base of `DW_EH_PE_datarel`: the section itself in `.eh_frame_hdr`.
    pub(super) data: Option<u64>,
    /// The start of the function of the FDE.
    pub(super) function: Option<u64>,
}

pub(super) fn parse_pointer_encoding(input: &mut Reader<'_>) -> Result<DwEhPe> {
    let encoding = DwEhPe(input.read_u8()?);
    if encoding.is_valid_encoding() {
        Ok(encoding)
    } else {
        Err(Error::UnknownPointerEncoding(encoding))
    }
}

/// Reads a pointer whose encoding [`parse_pointer_encoding`] accepted.
pub(super) fn parse_encoded_pointer(
    encoding: DwEhPe,
    bases: &Bases,
    input: &mut Reader<'_>,
) -> Result<Pointer> {
    let base = match encoding.application() {
        constants::DW_EH_PE_absptr => Some(0),
        constants::DW_EH_PE_pcrel => Some(bases.section.wrapping_add(input.offset() as u64)),
        constants::DW_EH_PE_datarel => bases.data,
        constants::DW_EH_PE_funcrel => bases.function,
        // An aligned pointer, one relative to the text, which Linux does not use, or an omitted one.
        _ => return Err(Error::UnsupportedPointerEncoding(encoding)),
    };
    let base = base.ok_or(Error::UndefinedBase(encoding))?;
    let address = base.wrapping_add(parse_encoded_value(encoding, input)?);
    Ok(if encoding.is_indirect() {
        Pointer::Indirect(address)
    } else {
        Pointer::Direct(address)
    })
}

/// Reads the value in the format of the encoding. The signed ones are sign extended.
pub(super) fn parse_encoded_value(encoding: DwEhPe, input: &mut Reader<'_>) -> Result<u64> {
    match encoding.format() {
        constants::DW_EH_PE_absptr | constants::DW_EH_PE_udata8 | constants::DW_EH_PE_sdata8 => {
            input.read_u64()
        }
        constants::DW_EH_PE_uleb128 => input.read_uleb128(),
        constants::DW_EH_PE_udata2 => input.array().map(|value| u16::from_le_bytes(value).into()),
        constants::DW_EH_PE_udata4 => input.read_u32().map(u64::from),
        constants::DW_EH_PE_sleb128 => input.read_sleb128().map(i64::cast_unsigned),
        constants::DW_EH_PE_sdata2 => input
            .array()
            .map(|value| i64::from(i16::from_le_bytes(value)).cast_unsigned()),
        constants::DW_EH_PE_sdata4 => input
            .array()
            .map(|value| i64::from(i32::from_le_bytes(value)).cast_unsigned()),
        _ => Err(Error::UnsupportedPointerEncoding(encoding)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::*;

    const BASES: Bases = Bases {
        section: 0x100,
        data: Some(0x200),
        function: Some(0x300),
    };

    fn parse(encoding: DwEhPe, bases: &Bases, bytes: &[u8]) -> Result<Pointer> {
        let mut input = Reader::new(bytes);
        let encoding = parse_pointer_encoding(&mut Reader::new(&[encoding.0]))?;
        input.skip(1)?;
        let pointer = parse_encoded_pointer(encoding, bases, &mut input)?;
        assert!(input.is_empty(), "{encoding:?} leaves bytes");
        Ok(pointer)
    }

    #[test]
    fn formats() {
        let minus_two = 2u64.wrapping_neg();
        for (encoding, bytes, value) in [
            (
                DW_EH_PE_absptr,
                &[0, 1, 0, 0, 0, 0, 0, 0, 0x80][..],
                1 << 63 | 1,
            ),
            (DW_EH_PE_uleb128, &[0, 0x80, 0x01], 128),
            (DW_EH_PE_udata2, &[0, 0xfe, 0xff], 0xfffe),
            (DW_EH_PE_udata4, &[0, 0xfe, 0xff, 0xff, 0xff], 0xffff_fffe),
            (DW_EH_PE_udata8, &[0, 5, 0, 0, 0, 0, 0, 0, 0], 5),
            (DW_EH_PE_sleb128, &[0, 0x7e], minus_two),
            (DW_EH_PE_sdata2, &[0, 0xfe, 0xff], minus_two),
            (DW_EH_PE_sdata4, &[0, 0xfe, 0xff, 0xff, 0xff], minus_two),
            (DW_EH_PE_sdata8, &[0, 5, 0, 0, 0, 0, 0, 0, 0], 5),
        ] {
            assert_eq!(parse(encoding, &BASES, bytes), Ok(Pointer::Direct(value)));
            let short = &bytes[..bytes.len() - 1];
            assert_eq!(parse(encoding, &BASES, short), Err(Error::UnexpectedEof));
        }
    }

    #[test]
    fn applications() {
        let with = |application: DwEhPe| DwEhPe(application.0 | DW_EH_PE_sdata4.0);
        let bytes = [0, 0xff, 0xff, 0xff, 0xff];
        for (application, value) in [
            (DW_EH_PE_pcrel, 0x100),
            (DW_EH_PE_datarel, 0x1ff),
            (DW_EH_PE_funcrel, 0x2ff),
        ] {
            let pointer = parse(with(application), &BASES, &bytes);
            assert_eq!(pointer, Ok(Pointer::Direct(value)));
        }
        let indirect = DwEhPe(with(DW_EH_PE_pcrel).0 | DW_EH_PE_indirect.0);
        let pointer = parse(indirect, &BASES, &bytes).expect("a pointer");
        assert_eq!(
            (pointer, pointer.pointer()),
            (Pointer::Indirect(0x100), 0x100)
        );

        for application in [DW_EH_PE_datarel, DW_EH_PE_funcrel] {
            let encoding = with(application);
            let pointer = parse(encoding, &Bases::default(), &bytes);
            assert_eq!(pointer, Err(Error::UndefinedBase(encoding)));
        }
        for encoding in [
            with(DW_EH_PE_textrel),
            with(DW_EH_PE_aligned),
            DW_EH_PE_omit,
        ] {
            let pointer = parse(encoding, &BASES, &bytes);
            assert_eq!(pointer, Err(Error::UnsupportedPointerEncoding(encoding)));
        }
        for bad in [DwEhPe(0x05), DwEhPe(0x70)] {
            let pointer = parse(bad, &BASES, &bytes);
            assert_eq!(pointer, Err(Error::UnknownPointerEncoding(bad)));
        }
    }
}
