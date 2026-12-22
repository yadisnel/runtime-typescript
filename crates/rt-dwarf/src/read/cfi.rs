use crate::constants::{self, DwEhPe};

use super::pointer::{Bases, parse_encoded_pointer, parse_encoded_value, parse_pointer_encoding};
use super::{Error, Pointer, Reader, Result};

/// `EhFrame` contains the frame unwinding information needed during exception handling found in the `.eh_frame` section.
#[derive(Debug, Clone, Copy)]
pub struct EhFrame<'data> {
    data: &'data [u8],
    address: u64,
}

impl<'data> EhFrame<'data> {
    /// The data of the section and its address, 0 in a relocatable file.
    pub fn new(data: &'data [u8], address: u64) -> Self {
        EhFrame { data, address }
    }

    /// Iterate over the `CommonInformationEntry`s and `FrameDescriptionEntry`s in this section.
    ///
    /// The iterator ends at an entry of length 0 and after an error.
    pub fn entries(&self) -> impl Iterator<Item = Result<CieOrFde<'data>>> + use<'data> {
        let section = *self;
        let mut input = Reader::new(self.data);
        std::iter::from_fn(move || {
            let entry = section.entry(&mut input);
            if !matches!(entry, Ok(Some(_))) {
                input = Reader::new(&[]);
            }
            entry.transpose()
        })
    }

    fn entry(&self, input: &mut Reader<'data>) -> Result<Option<CieOrFde<'data>>> {
        if input.is_empty() {
            return Ok(None);
        }
        let offset = input.offset();
        let length = input.read_initial_length()?;
        if length == 0 {
            return Ok(None);
        }
        let mut rest = input.split(length)?;
        let position = Position {
            offset,
            end: input.offset(),
        };
        let cie_offset_base = rest.offset();
        let id = rest.read_u32()?;
        if id == 0 {
            return self.cie(position, rest).map(CieOrFde::Cie).map(Some);
        }
        let cie_offset = usize::try_from(id)
            .ok()
            .and_then(|id| cie_offset_base.checked_sub(id))
            .ok_or(Error::OffsetOutOfBounds(offset))?;
        Ok(Some(CieOrFde::Fde(PartialFrameDescriptionEntry {
            position,
            cie_offset,
            rest,
            address: self.address,
        })))
    }

    /// Parse the CIE at the given offset.
    pub fn cie_from_offset(&self, offset: usize) -> Result<CommonInformationEntry<'data>> {
        let mut input = Reader::new(self.data);
        input.skip(offset)?;
        match self.entry(&mut input)? {
            Some(CieOrFde::Cie(cie)) => Ok(cie),
            Some(CieOrFde::Fde(_)) => Err(Error::NotCieId(offset)),
            None => Err(Error::NoEntryAtGivenOffset(offset)),
        }
    }

    fn cie(
        &self,
        position: Position,
        mut rest: Reader<'data>,
    ) -> Result<CommonInformationEntry<'data>> {
        let version = rest.read_u8()?;
        if !matches!(version, 1 | 3) {
            return Err(Error::UnknownVersion(version));
        }
        let augmentation_string = rest.read_string()?;
        let code_alignment_factor = rest.read_uleb128()?;
        let data_alignment_factor = rest.read_sleb128()?;
        let return_address_register = if version == 1 {
            rest.read_u8()?.into()
        } else {
            rest.read_uleb128()?
        };
        let augmentation = self.augmentation(augmentation_string, &mut rest)?;
        Ok(CommonInformationEntry {
            position,
            augmentation,
            code_alignment_factor,
            data_alignment_factor,
            return_address_register,
            initial_instructions: rest.rest(),
        })
    }

    /// The z-style augmentation of `.eh_frame`: a leading `z` says that the CIE and its FDEs have augmentation data after
    /// their length.
    fn augmentation(&self, string: &[u8], input: &mut Reader<'data>) -> Result<Augmentation> {
        let mut augmentation = Augmentation::default();
        let flags = match string {
            [] => return Ok(augmentation),
            [b'z', flags @ ..] => flags,
            _ => return Err(Error::UnknownAugmentation),
        };
        augmentation.has_data = true;
        let mut data = read_part(input)?;
        for flag in flags {
            match flag {
                b'L' => augmentation.lsda = Some(parse_pointer_encoding(&mut data)?),
                b'P' => {
                    let encoding = parse_pointer_encoding(&mut data)?;
                    let bases = Bases {
                        section: self.address,
                        ..Bases::default()
                    };
                    augmentation.personality = Some(Personality {
                        encoding,
                        offset: data.offset(),
                        pointer: parse_encoded_pointer(encoding, &bases, &mut data)?,
                    });
                }
                b'R' => augmentation.fde_address_encoding = parse_pointer_encoding(&mut data)?,
                b'S' => augmentation.is_signal_trampoline = true,
                // The code uses the B key of AArch64 to sign the return address, or tags the stack.
                b'B' | b'G' => {}
                _ => return Err(Error::UnknownAugmentation),
            }
        }
        Ok(augmentation)
    }
}

/// The bytes after their length.
fn read_part<'data>(input: &mut Reader<'data>) -> Result<Reader<'data>> {
    let length = usize::try_from(input.read_uleb128()?).map_err(|_| Error::UnexpectedEof)?;
    input.split(length)
}

/// Where an entry starts in its section and where it ends.
#[derive(Debug, Clone, Copy)]
struct Position {
    offset: usize,
    end: usize,
}

#[derive(Debug, Clone, Copy)]
struct Augmentation {
    has_data: bool,
    lsda: Option<DwEhPe>,
    personality: Option<Personality>,
    fde_address_encoding: DwEhPe,
    is_signal_trampoline: bool,
}

impl Default for Augmentation {
    fn default() -> Self {
        Augmentation {
            has_data: false,
            lsda: None,
            personality: None,
            fde_address_encoding: constants::DW_EH_PE_absptr,
            is_signal_trampoline: false,
        }
    }
}

/// The routine that handles the exceptions of the functions of a CIE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Personality {
    /// How the pointer is written.
    pub encoding: DwEhPe,
    /// Where the pointer is in the section, the place of its relocation in a relocatable file.
    pub offset: usize,
    /// The address of the routine.
    pub pointer: Pointer,
}

/// Either a `CommonInformationEntry` (CIE) or a `FrameDescriptionEntry` (FDE).
#[derive(Debug, Clone, Copy)]
pub enum CieOrFde<'data> {
    /// This CFI entry is a `CommonInformationEntry`.
    Cie(CommonInformationEntry<'data>),
    /// This CFI entry is a `FrameDescriptionEntry`, however fully parsing it requires parsing its CIE first, so it is left
    /// in a partially parsed state.
    Fde(PartialFrameDescriptionEntry<'data>),
}

/// A Common Information Entry holds information that is shared among many Frame Description Entries.
#[derive(Debug, Clone, Copy)]
pub struct CommonInformationEntry<'data> {
    position: Position,
    augmentation: Augmentation,
    code_alignment_factor: u64,
    data_alignment_factor: i64,
    return_address_register: u64,
    initial_instructions: &'data [u8],
}

impl<'data> CommonInformationEntry<'data> {
    /// Get the offset of this entry from the start of its containing section.
    pub fn offset(&self) -> usize {
        self.position.offset
    }

    /// The offset of the end of this entry.
    pub fn end(&self) -> usize {
        self.position.end
    }

    /// The bytes of this CIE's initial instructions.
    pub fn instructions(&self) -> &'data [u8] {
        self.initial_instructions
    }

    /// Return the encoding of the LSDA address for this CIE's FDEs.
    pub fn lsda_encoding(&self) -> Option<DwEhPe> {
        self.augmentation.lsda
    }

    /// Return the personality routine handler for this CIE's FDEs.
    pub fn personality(&self) -> Option<Personality> {
        self.augmentation.personality
    }

    /// Return the encoding of the addresses for this CIE's FDEs.
    pub fn fde_address_encoding(&self) -> DwEhPe {
        self.augmentation.fde_address_encoding
    }

    /// True if this CIE's FDEs are trampolines for signal handlers.
    pub fn is_signal_trampoline(&self) -> bool {
        self.augmentation.is_signal_trampoline
    }

    /// A constant that is factored out of all advance location instructions.
    pub fn code_alignment_factor(&self) -> u64 {
        self.code_alignment_factor
    }

    /// A constant that is factored out of certain offset instructions.
    pub fn data_alignment_factor(&self) -> i64 {
        self.data_alignment_factor
    }

    /// The column of the rule table that holds the return address of the function.
    pub fn return_address_register(&self) -> u64 {
        self.return_address_register
    }
}

/// A partially parsed `FrameDescriptionEntry`.
///
/// Fully parsing this FDE requires first parsing its CIE.
#[derive(Debug, Clone, Copy)]
pub struct PartialFrameDescriptionEntry<'data> {
    position: Position,
    cie_offset: usize,
    rest: Reader<'data>,
    /// The address of the section.
    address: u64,
}

impl<'data> PartialFrameDescriptionEntry<'data> {
    /// Get the offset of this entry from the start of its containing section.
    pub fn offset(&self) -> usize {
        self.position.offset
    }

    /// The offset of the end of this entry.
    pub fn end(&self) -> usize {
        self.position.end
    }

    /// Get the offset of this FDE's CIE.
    pub fn cie_offset(&self) -> usize {
        self.cie_offset
    }

    /// The offset of the field with the offset of the CIE.
    pub fn cie_pointer_offset(&self) -> usize {
        self.rest.offset() - size_of::<u32>()
    }

    /// The offset of the address of the function, the place of its relocation in a relocatable file.
    pub fn initial_address_offset(&self) -> usize {
        self.rest.offset()
    }

    /// Fully parse this FDE, whose CIE is `cie`.
    pub fn parse(
        &self,
        cie: &CommonInformationEntry<'data>,
    ) -> Result<FrameDescriptionEntry<'data>> {
        let mut rest = self.rest;
        let encoding = cie.fde_address_encoding();
        let mut bases = Bases {
            section: self.address,
            ..Bases::default()
        };
        // Ignore indirection.
        let initial_address = parse_encoded_pointer(encoding, &bases, &mut rest)?.pointer();
        let address_range = parse_encoded_value(encoding, &mut rest)?;
        bases.function = Some(initial_address);

        let mut lsda = None;
        if cie.augmentation.has_data {
            let mut data = read_part(&mut rest)?;
            if let Some(encoding) = cie.augmentation.lsda {
                lsda = Some(parse_encoded_pointer(encoding, &bases, &mut data)?);
            }
        }
        Ok(FrameDescriptionEntry {
            offset: self.position.offset,
            initial_address,
            address_range,
            lsda,
            instructions: rest.rest(),
        })
    }
}

/// A `FrameDescriptionEntry` is a set of CFA instructions for an address range.
#[derive(Debug, Clone, Copy)]
pub struct FrameDescriptionEntry<'data> {
    offset: usize,
    initial_address: u64,
    address_range: u64,
    lsda: Option<Pointer>,
    instructions: &'data [u8],
}

impl<'data> FrameDescriptionEntry<'data> {
    /// Get the offset of this entry from the start of its containing section.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// The bytes of this FDE's instructions, without the ones of its CIE.
    pub fn instructions(&self) -> &'data [u8] {
        self.instructions
    }

    /// The first address for which this entry has unwind information for.
    pub fn initial_address(&self) -> u64 {
        self.initial_address
    }

    /// The number of bytes of instructions that this entry has unwind information for.
    pub fn address_range(&self) -> u64 {
        self.address_range
    }

    /// Return `true` if the given address is within this FDE, `false` otherwise.
    pub fn contains(&self, address: u64) -> bool {
        address.wrapping_sub(self.initial_address) < self.address_range
    }

    /// The address of this FDE's language-specific data area (LSDA), if it has any.
    pub fn lsda(&self) -> Option<Pointer> {
        self.lsda
    }
}

/// `EhFrameHdr` contains the information about the `.eh_frame_hdr` section.
///
/// A pointer to the start of the `.eh_frame` data, and a binary search table of pointers to the `.eh_frame` records that
/// are found in this section.
#[derive(Debug, Clone, Copy)]
pub struct EhFrameHdr<'data> {
    eh_frame_ptr: Pointer,
    table_encoding: DwEhPe,
    count: u64,
    table: Reader<'data>,
    bases: Bases,
}

impl<'data> EhFrameHdr<'data> {
    /// Parses the section, which is at `address`.
    pub fn parse(data: &'data [u8], address: u64) -> Result<Self> {
        let mut input = Reader::new(data);
        let version = input.read_u8()?;
        if version != 1 {
            return Err(Error::UnknownVersion(version));
        }
        let eh_frame_ptr_encoding = parse_pointer_encoding(&mut input)?;
        let count_encoding = parse_pointer_encoding(&mut input)?;
        let table_encoding = parse_pointer_encoding(&mut input)?;
        let bases = Bases {
            section: address,
            data: Some(address),
            function: None,
        };
        // An omitted pointer is an error: it is what the section is for.
        let eh_frame_ptr = parse_encoded_pointer(eh_frame_ptr_encoding, &bases, &mut input)?;
        let count = if count_encoding.is_absent() || table_encoding.is_absent() {
            0
        } else if count_encoding == count_encoding.format() {
            parse_encoded_value(count_encoding, &mut input)?
        } else {
            return Err(Error::UnsupportedPointerEncoding(count_encoding));
        };
        Ok(EhFrameHdr {
            eh_frame_ptr,
            table_encoding,
            count,
            table: input,
            bases,
        })
    }

    /// Returns the address of the binary's `.eh_frame` section.
    pub fn eh_frame_ptr(&self) -> Pointer {
        self.eh_frame_ptr
    }

    /// The entries of the binary search table: the first address of a function and the address of its FDE.
    ///
    /// The iterator ends after an error.
    pub fn table(&self) -> impl Iterator<Item = Result<(Pointer, Pointer)>> + use<'data> {
        let header = *self;
        let mut table = self.table;
        let mut remain = self.count;
        std::iter::from_fn(move || {
            remain = remain.checked_sub(1)?;
            let mut pointer =
                || parse_encoded_pointer(header.table_encoding, &header.bases, &mut table);
            let entry = pointer().and_then(|function| Ok((function, pointer()?)));
            if entry.is_err() {
                remain = 0;
            }
            Some(entry)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::*;

    const PCREL4: u8 = DW_EH_PE_pcrel.0 | DW_EH_PE_sdata4.0;

    /// An entry with its length, padded with `DW_CFA_nop` to 4 bytes.
    fn entry(id: u32, contents: &[u8]) -> Vec<u8> {
        let mut body = [&id.to_le_bytes(), contents].concat();
        body.resize(body.len().next_multiple_of(4), DW_CFA_nop.0);
        let length = u32::try_from(body.len()).expect("a short entry");
        [&length.to_le_bytes(), &body[..]].concat()
    }

    fn cie(augmentation: &[u8], data: &[u8]) -> Vec<u8> {
        let start = [&[1], augmentation, &[0, 1, 0x78, 16]].concat();
        entry(0, &[&start, data, &[DW_CFA_def_cfa.0, 7, 8]].concat())
    }

    fn parse_cie(section: &[u8]) -> Result<CommonInformationEntry<'_>> {
        EhFrame::new(section, 0x1000).cie_from_offset(0)
    }

    #[test]
    fn a_cie_with_every_augmentation() {
        // z, P: absolute pointer in 4 bytes, L, R, S and the two of AArch64.
        let data = [7, DW_EH_PE_udata4.0, 0x34, 0x12, 0, 0, PCREL4, PCREL4];
        let section = cie(b"zPLRSBG", &data);
        let cie = parse_cie(&section).expect("a CIE");
        assert_eq!((cie.offset(), cie.end()), (0, section.len()));
        assert_eq!(cie.code_alignment_factor(), 1);
        assert_eq!(cie.data_alignment_factor(), -8);
        assert_eq!(cie.return_address_register(), 16);
        assert_eq!(cie.lsda_encoding(), Some(DwEhPe(PCREL4)));
        assert_eq!(cie.fde_address_encoding(), DwEhPe(PCREL4));
        assert!(cie.is_signal_trampoline());
        assert_eq!(cie.instructions()[..3], [DW_CFA_def_cfa.0, 7, 8]);
        let personality = cie.personality().expect("a personality");
        assert_eq!(personality.encoding, DW_EH_PE_udata4);
        assert_eq!(personality.pointer, Pointer::Direct(0x1234));
        assert_eq!(section[personality.offset..][..4], [0x34, 0x12, 0, 0]);
    }

    #[test]
    fn a_cie_without_augmentation_and_with_version_3() {
        let section = entry(0, &[3, 0, 1, 0x78, 0x80, 0x01]);
        let cie = parse_cie(&section).expect("a CIE");
        assert_eq!(cie.return_address_register(), 128);
        assert_eq!(cie.fde_address_encoding(), DW_EH_PE_absptr);
        assert_eq!((cie.personality(), cie.lsda_encoding()), (None, None));
        assert!(!cie.is_signal_trampoline());

        let fde = [
            &0x4000u64.to_le_bytes()[..],
            &0x20u64.to_le_bytes(),
            &[DW_CFA_nop.0; 4],
        ]
        .concat();
        let pointer = u32::try_from(section.len() + 4).expect("a short section");
        let section = [&section[..], &entry(pointer, &fde)].concat();
        let frames = EhFrame::new(&section, 0);
        let entries: Vec<_> = frames.entries().map(|e| e.expect("an entry")).collect();
        let [CieOrFde::Cie(cie), CieOrFde::Fde(fde)] = &entries[..] else {
            panic!("a CIE and an FDE, not {entries:?}");
        };
        let fde = fde.parse(cie).expect("an FDE");
        assert_eq!((fde.initial_address(), fde.address_range()), (0x4000, 0x20));
        assert_eq!((fde.lsda(), fde.instructions()), (None, &[0; 4][..]));
    }

    #[test]
    fn errors_of_a_cie() {
        let error = |section: &[u8]| parse_cie(section).expect_err("an error");
        assert_eq!(error(&entry(0, &[2, 0])), Error::UnknownVersion(2));
        for string in [&b"R"[..], b"eh", b"zX"] {
            assert_eq!(error(&cie(string, &[0])), Error::UnknownAugmentation);
        }
        assert_eq!(error(&cie(b"zR", &[0])), Error::UnexpectedEof);
        assert_eq!(error(&cie(b"zR", &[0x7f])), Error::UnexpectedEof);
        assert_eq!(
            error(&cie(b"zR", &[1, 5])),
            Error::UnknownPointerEncoding(DwEhPe(5))
        );
        assert_eq!(error(&[]), Error::NoEntryAtGivenOffset(0));
        assert_eq!(error(&[0; 4]), Error::NoEntryAtGivenOffset(0));
        assert_eq!(error(&entry(4, &[0; 16])), Error::NotCieId(0));
        let section = cie(b"zR", &[1, PCREL4]);
        for len in 1..section.len() {
            assert_eq!(error(&section[..len]), Error::UnexpectedEof);
        }
        assert!(EhFrame::new(&section, 0).cie_from_offset(99).is_err());
        assert_eq!(
            Error::UnexpectedEof.to_string(),
            "invalid call frame information: UnexpectedEof"
        );
    }

    /// A CIE and an FDE of a function at 0x2000 with an LSDA at 0x3000. The section is at 0x1000.
    fn section() -> Vec<u8> {
        let mut section = cie(b"zLR", &[2, PCREL4, PCREL4]);
        let start = section.len();
        let relative = |address: usize, offset: usize| {
            let value = i32::try_from(address - (0x1000 + start + offset)).expect("near");
            value.to_le_bytes()
        };
        let fde = [
            &relative(0x2000, 8)[..],
            &0x40u32.to_le_bytes(),
            &[4],
            &relative(0x3000, 17),
            &[DW_CFA_advance_loc.0 | 1],
        ]
        .concat();
        section.extend(entry(u32::try_from(start + 4).expect("short"), &fde));
        section
    }

    #[test]
    fn an_fde_and_the_end_of_the_section() {
        let mut section = section();
        let end = section.len();
        // What follows an entry of length 0 is not read.
        section.extend([0, 0, 0, 0, 1, 2, 3]);
        let frames = EhFrame::new(&section, 0x1000);
        let entries: Vec<_> = frames.entries().map(|e| e.expect("an entry")).collect();
        let [CieOrFde::Cie(_), CieOrFde::Fde(partial)] = &entries[..] else {
            panic!("a CIE and an FDE, not {entries:?}");
        };
        assert_eq!((partial.cie_offset(), partial.end()), (0, end));
        assert_eq!(partial.cie_pointer_offset(), partial.offset() + 4);
        assert_eq!(partial.initial_address_offset(), partial.offset() + 8);
        let cie = frames.cie_from_offset(partial.cie_offset()).expect("a CIE");
        let fde = partial.parse(&cie).expect("an FDE");
        assert_eq!(fde.offset(), partial.offset());
        assert_eq!((fde.initial_address(), fde.address_range()), (0x2000, 0x40));
        assert_eq!(fde.lsda(), Some(Pointer::Direct(0x3000)));
        assert_eq!(fde.instructions()[0], DW_CFA_advance_loc.0 | 1);
        for (address, inside) in [
            (0x1fff, false),
            (0x2000, true),
            (0x203f, true),
            (0x2040, false),
        ] {
            assert_eq!(fde.contains(address), inside);
        }
    }

    #[test]
    fn errors_of_an_fde() {
        let section = entry(5, &[0; 16]);
        let mut entries = EhFrame::new(&section, 0).entries();
        let error = entries.next().expect("an entry").expect_err("an error");
        assert_eq!(error, Error::OffsetOutOfBounds(0));
        assert!(entries.next().is_none());

        let section = [cie(b"zR", &[1, PCREL4]), entry(24, &[0; 4])].concat();
        let frames = EhFrame::new(&section, 0);
        let cie = frames.cie_from_offset(0).expect("a CIE");
        let Some(Ok(CieOrFde::Fde(fde))) = frames.entries().nth(1) else {
            panic!("no FDE");
        };
        assert_eq!(fde.parse(&cie).expect_err("an error"), Error::UnexpectedEof);
    }

    const DATAREL4: u8 = DW_EH_PE_datarel.0 | DW_EH_PE_sdata4.0;

    /// The header in a section at 0x5000.
    fn header_at(data: &[u8]) -> Result<EhFrameHdr<'_>> {
        EhFrameHdr::parse(data, 0x5000)
    }

    fn header(encodings: [u8; 3], words: &[u32]) -> Vec<u8> {
        let words = words.iter().flat_map(|word| word.to_le_bytes());
        [1].into_iter().chain(encodings).chain(words).collect()
    }

    #[test]
    fn what_the_writer_writes() {
        use crate::write::{Address, EhFrame as Section, EndianVec, FrameTable};
        use crate::{Encoding, Format, LittleEndian, X86_64, write};
        let encoding = Encoding {
            format: Format::Dwarf32,
            version: 1,
            address_size: 8,
        };
        let mut table = FrameTable::default();
        let cie = write::CommonInformationEntry::new(encoding, 1, -8, X86_64::RA);
        let cie = table.add_cie(cie);
        for start in [0x100, 0x200] {
            let fde = write::FrameDescriptionEntry::new(Address::Constant(start), 0x80);
            table.add_fde(cie, fde);
        }
        let mut section = Section::from(EndianVec::new(LittleEndian));
        table.write_eh_frame(&mut section).expect("a valid table");
        let data = section.0.into_vec();

        let frames = EhFrame::new(&data, 0);
        let found: Vec<_> = frames
            .entries()
            .filter_map(|entry| match entry.expect("an entry") {
                CieOrFde::Cie(_) => None,
                CieOrFde::Fde(fde) => Some(fde),
            })
            .map(|fde| {
                let cie = frames.cie_from_offset(fde.cie_offset()).expect("a CIE");
                assert_eq!(cie.data_alignment_factor(), -8);
                let fde = fde.parse(&cie).expect("an FDE");
                (fde.initial_address(), fde.address_range())
            })
            .collect();
        assert_eq!(found, [(0x100, 0x80), (0x200, 0x80)]);
    }

    #[test]
    fn eh_frame_hdr() {
        let udata4 = DW_EH_PE_udata4.0;
        let words = [0xfc, 2, 0x10, 0x20, 0x30, 0x40];
        let data = header([PCREL4, udata4, DATAREL4], &words);
        let parsed = header_at(&data).expect("a header");
        assert_eq!(parsed.eh_frame_ptr(), Pointer::Direct(0x5100));
        let table: Result<Vec<_>> = parsed.table().collect();
        let pointer = |offset: u64| Pointer::Direct(0x5000 + offset);
        assert_eq!(
            table.expect("a table"),
            [
                (pointer(0x10), pointer(0x20)),
                (pointer(0x30), pointer(0x40))
            ]
        );
        // The iterator ends at the error of a table cut short.
        let short = header_at(&data[..20]).expect("a header");
        assert_eq!(short.table().count(), 2);
        assert_eq!(short.table().last(), Some(Err(Error::UnexpectedEof)));

        let omit = DW_EH_PE_omit.0;
        for encodings in [[PCREL4, omit, DATAREL4], [PCREL4, udata4, omit]] {
            let data = header(encodings, &words);
            assert_eq!(header_at(&data).expect("a header").table().count(), 0);
        }
        let error = |encodings| header_at(&header(encodings, &words)).expect_err("an error");
        let unsupported = |encoding| Error::UnsupportedPointerEncoding(DwEhPe(encoding));
        assert_eq!(error([omit, udata4, DATAREL4]), unsupported(omit));
        assert_eq!(error([PCREL4, PCREL4, DATAREL4]), unsupported(PCREL4));
        assert_eq!(
            header_at(&[2]).expect_err("an error"),
            Error::UnknownVersion(2)
        );
    }
}
