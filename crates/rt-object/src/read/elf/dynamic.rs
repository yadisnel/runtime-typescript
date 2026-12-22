use crate::LittleEndian as LE;
use crate::elf;
use crate::read::{ReadError, Result, StringTable, Table};

use super::{SectionHeader, SectionTable};

/// A table of dynamic entries.
///
/// Also includes the string table used for the string entries.
#[derive(Debug, Default, Clone, Copy)]
pub struct DynamicTable<'data> {
    dynamics: Table<'data, elf::Dyn64<LE>>,
    strings: StringTable<'data>,
}

impl<'data> DynamicTable<'data> {
    /// Parse the given dynamic table section.
    pub(super) fn parse(
        data: &'data [u8],
        sections: &SectionTable<'data>,
        section: &SectionHeader,
    ) -> Result<Self> {
        Ok(DynamicTable {
            dynamics: section.data_as_table(data)?,
            strings: sections.strings(data, section.link())?,
        })
    }

    /// Iterate over the dynamic table entries.
    ///
    /// Excludes the terminating null entry, and any following entries.
    pub fn iter(&self) -> impl Iterator<Item = Dynamic> + use<'data> {
        self.dynamics
            .iter()
            .map(|entry| Dynamic {
                tag: entry.d_tag.get(LE),
                val: entry.d_val.get(LE),
            })
            .take_while(|entry| entry.tag != elf::DT_NULL)
    }

    /// Return the string value for the given dynamic entry.
    ///
    /// Does not check for an appropriate tag.
    pub fn string(&self, entry: Dynamic) -> Result<&'data [u8]> {
        u32::try_from(entry.val)
            .ok()
            .and_then(|offset| self.strings.get(offset))
            .read_error("Invalid ELF dyn string")
    }
}

/// A parsed dynamic entry in an ELF file.
#[derive(Debug, Clone, Copy)]
pub struct Dynamic {
    /// The entry tag.
    ///
    /// One of the `DT_*` constants.
    pub tag: elf::DynamicTag,

    /// The entry value.
    ///
    /// This may be an address, a string table offset, or some other value.
    pub val: u64,
}
