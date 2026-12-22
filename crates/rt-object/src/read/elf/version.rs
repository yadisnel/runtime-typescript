use crate::LittleEndian as LE;
use crate::elf;
use crate::read::{Bytes, ReadError, Result, StringTable, SymbolIndex, Table};

/// A version definition or requirement.
///
/// This is derived from entries in the [`elf::SHT_GNU_VERDEF`] and [`elf::SHT_GNU_VERNEED`] sections.
#[derive(Debug, Default, Clone, Copy)]
pub struct Version<'data> {
    name: &'data [u8],
    hash: u32,
    // Used to keep track of valid indices in `VersionTable`.
    valid: bool,
    file: Option<&'data [u8]>,
}

impl<'data> Version<'data> {
    /// Return the version name.
    pub fn name(&self) -> &'data [u8] {
        self.name
    }

    /// Return hash of the version name.
    pub fn hash(&self) -> u32 {
        self.hash
    }

    /// Return the filename of the library containing this version.
    ///
    /// This is the `vn_file` field of the associated entry in [`elf::SHT_GNU_VERNEED`].
    /// or `None` if the version info was parsed from a [`elf::SHT_GNU_VERDEF`] section.
    pub fn file(&self) -> Option<&'data [u8]> {
        self.file
    }
}

/// A table of version definitions and requirements.
///
/// It allows looking up the version information for a given symbol index.
///
/// This is derived from entries in the [`elf::SHT_GNU_VERSYM`], [`elf::SHT_GNU_VERDEF`]
/// and [`elf::SHT_GNU_VERNEED`] sections.
#[derive(Debug, Default, Clone)]
pub struct VersionTable<'data> {
    symbols: Table<'data, elf::Versym<LE>>,
    versions: Vec<Version<'data>>,
}

impl<'data> VersionTable<'data> {
    /// Parse the version sections.
    pub fn parse(
        versyms: Table<'data, elf::Versym<LE>>,
        verdefs: VerdefIterator<'data>,
        verneeds: VerneedIterator<'data>,
        strings: StringTable<'data>,
    ) -> Result<Self> {
        let mut table = VersionTable {
            symbols: versyms,
            versions: Vec::new(),
        };
        for verdef in verdefs {
            let (verdef, mut verdauxs) = verdef?;
            // The name of the file itself.
            if verdef.vd_flags.get(LE).contains(elf::VER_FLG_BASE) {
                continue;
            }
            if let Some(verdaux) = verdauxs.next().transpose()? {
                let version = Version {
                    name: string(strings, verdaux.vda_name.get(LE))?,
                    hash: verdef.vd_hash.get(LE),
                    valid: true,
                    file: None,
                };
                table.insert(verdef.vd_ndx.get(LE), version);
            }
        }
        for verneed in verneeds {
            let (verneed, vernauxs) = verneed?;
            for vernaux in vernauxs {
                let vernaux = vernaux?;
                let version = Version {
                    name: string(strings, vernaux.vna_name.get(LE))?,
                    hash: vernaux.vna_hash.get(LE),
                    valid: true,
                    file: Some(string(strings, verneed.vn_file.get(LE))?),
                };
                // The hidden bit is ignored; no linker sets it.
                table.insert(vernaux.vna_other(LE).index(), version);
            }
        }
        Ok(table)
    }

    fn insert(&mut self, index: elf::VersionIndex, version: Version<'data>) {
        if index.is_special() {
            return;
        }
        let index = usize::from(index);
        if self.versions.len() <= index {
            self.versions.resize(index + 1, Version::default());
        }
        self.versions[index] = version;
    }

    /// Return true if the version table is empty.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    /// Return version index for a given symbol index.
    pub fn version_index(&self, index: SymbolIndex) -> elf::VersymIndex {
        match self.symbols.get(index.0) {
            Some(versym) => versym.0.get(LE),
            None => elf::VER_NDX_GLOBAL.into(),
        }
    }

    /// Return version information for a given symbol version index.
    ///
    /// Returns `Ok(None)` for local and global versions.
    /// Returns `Err(_)` if index is invalid.
    pub fn version(&self, index: elf::VersionIndex) -> Result<Option<&Version<'data>>> {
        if index.is_special() {
            return Ok(None);
        }
        self.versions
            .get(usize::from(index))
            .filter(|version| version.valid)
            .read_error("Invalid ELF symbol version index")
            .map(Some)
    }
}

fn string(strings: StringTable<'_>, offset: u32) -> Result<&[u8]> {
    strings.get(offset).read_error("Invalid ELF version string")
}

/// The part of `data` after `offset` bytes.
fn after<'data>(data: Bytes<'data>, offset: u32) -> Option<Bytes<'data>> {
    data.0.get(usize::try_from(offset).ok()?..).map(Bytes)
}

/// The data of the entry after the one at the start of `data`, empty after the last one.
fn following<'data>(data: Bytes<'data>, next: u32) -> Option<Bytes<'data>> {
    if next == 0 {
        return Some(Bytes(&[]));
    }
    after(data, next)
}

/// An iterator for the entries in an ELF [`elf::SHT_GNU_VERDEF`] section. It ends after an error.
#[derive(Debug, Clone)]
pub struct VerdefIterator<'data> {
    data: Bytes<'data>,
}

impl<'data> VerdefIterator<'data> {
    /// The entries in the data of a section.
    pub fn new(data: &'data [u8]) -> Self {
        VerdefIterator { data: Bytes(data) }
    }

    fn parse(
        data: Bytes<'data>,
    ) -> Option<(elf::Verdef<LE>, VerdauxIterator<'data>, Bytes<'data>)> {
        let verdef: elf::Verdef<LE> = data.read_at(0)?;
        let verdaux = VerdauxIterator {
            data: after(data, verdef.vd_aux.get(LE))?,
            count: verdef.vd_cnt.get(LE),
        };
        Some((verdef, verdaux, following(data, verdef.vd_next.get(LE))?))
    }
}

impl<'data> Iterator for VerdefIterator<'data> {
    type Item = Result<(elf::Verdef<LE>, VerdauxIterator<'data>)>;

    fn next(&mut self) -> Option<Self::Item> {
        let data = std::mem::take(&mut self.data);
        if data.is_empty() {
            return None;
        }
        let entry = Self::parse(data).map(|(verdef, verdaux, next)| {
            self.data = next;
            (verdef, verdaux)
        });
        Some(entry.read_error("Invalid ELF verdef"))
    }
}

/// An iterator for the auxiliary records for an entry in an ELF [`elf::SHT_GNU_VERDEF`] section. It ends after an error.
#[derive(Debug, Clone)]
pub struct VerdauxIterator<'data> {
    data: Bytes<'data>,
    count: u16,
}

impl Iterator for VerdauxIterator<'_> {
    type Item = Result<elf::Verdaux<LE>>;

    fn next(&mut self) -> Option<Self::Item> {
        self.count = self.count.checked_sub(1)?;
        let entry = self.data.read_at::<elf::Verdaux<LE>>(0);
        let next = entry.and_then(|entry| after(self.data, entry.vda_next.get(LE)));
        self.count = if next.is_some() { self.count } else { 0 };
        self.data = next.unwrap_or_default();
        Some(next.and(entry).read_error("Invalid ELF verdaux"))
    }
}

/// An iterator for the entries in an ELF [`elf::SHT_GNU_VERNEED`] section. It ends after an error.
#[derive(Debug, Clone)]
pub struct VerneedIterator<'data> {
    data: Bytes<'data>,
}

impl<'data> VerneedIterator<'data> {
    /// The entries in the data of a section.
    pub fn new(data: &'data [u8]) -> Self {
        VerneedIterator { data: Bytes(data) }
    }

    fn parse(
        data: Bytes<'data>,
    ) -> Option<(elf::Verneed<LE>, VernauxIterator<'data>, Bytes<'data>)> {
        let verneed: elf::Verneed<LE> = data.read_at(0)?;
        let vernaux = VernauxIterator {
            data: after(data, verneed.vn_aux.get(LE))?,
            count: verneed.vn_cnt.get(LE),
        };
        Some((verneed, vernaux, following(data, verneed.vn_next.get(LE))?))
    }
}

impl<'data> Iterator for VerneedIterator<'data> {
    type Item = Result<(elf::Verneed<LE>, VernauxIterator<'data>)>;

    fn next(&mut self) -> Option<Self::Item> {
        let data = std::mem::take(&mut self.data);
        if data.is_empty() {
            return None;
        }
        let entry = Self::parse(data).map(|(verneed, vernaux, next)| {
            self.data = next;
            (verneed, vernaux)
        });
        Some(entry.read_error("Invalid ELF verneed"))
    }
}

/// An iterator for the auxiliary records for an entry in an ELF [`elf::SHT_GNU_VERNEED`] section. It ends after an error.
#[derive(Debug, Clone)]
pub struct VernauxIterator<'data> {
    data: Bytes<'data>,
    count: u16,
}

impl Iterator for VernauxIterator<'_> {
    type Item = Result<elf::Vernaux<LE>>;

    fn next(&mut self) -> Option<Self::Item> {
        self.count = self.count.checked_sub(1)?;
        let entry = self.data.read_at::<elf::Vernaux<LE>>(0);
        let next = entry.and_then(|entry| after(self.data, entry.vna_next.get(LE)));
        self.count = if next.is_some() { self.count } else { 0 };
        self.data = next.unwrap_or_default();
        Some(next.and(entry).read_error("Invalid ELF vernaux"))
    }
}
