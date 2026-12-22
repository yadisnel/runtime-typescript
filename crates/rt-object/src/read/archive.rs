//! Support for archive files in the GNU format, the one of the tools for Linux.

use crate::archive::{Header, MAGIC, TERMINATOR, THIN_MAGIC};
use crate::endian::{BigEndian as BE, U32, U64};
use crate::read::{Bytes, Error, ReadError, Result, Table};

/// The offsets of the members that define the symbols of an archive.
#[derive(Debug, Clone, Copy)]
enum Offsets<'data> {
    /// The member "/".
    Gnu(Table<'data, U32<BE>>),
    /// The member "/SYM64/".
    Gnu64(Table<'data, U64<BE>>),
}

/// A partially parsed archive file.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveFile<'data> {
    data: &'data [u8],
    /// Where the first member that is not special starts.
    members: usize,
    symbols: Option<(Offsets<'data>, Bytes<'data>)>,
    names: &'data [u8],
}

impl<'data> ArchiveFile<'data> {
    /// Parse the archive header and special members.
    pub fn parse(data: &'data [u8]) -> Result<Self> {
        let magic = data.first_chunk::<8>().read_error("Invalid archive size")?;
        if *magic == THIN_MAGIC {
            return Err(Error("Unsupported thin archive"));
        }
        if *magic != MAGIC {
            return Err(Error("Unsupported archive identifier"));
        }

        let mut file = ArchiveFile {
            data,
            members: MAGIC.len(),
            symbols: None,
            names: &[],
        };
        // The first members may be special:
        // - "/" or "/SYM64/": symbol table (optional)
        // - "//": names table (optional)
        let mut offset = file.members;
        while let Some(member) = file.parse_member(&mut offset)? {
            match member.name {
                b"/" if file.symbols.is_none() => {
                    file.symbols =
                        Some(symbols(member.data).read_error("Invalid archive symbol table")?);
                }
                b"/SYM64/" => {
                    file.symbols =
                        Some(symbols64(member.data).read_error("Invalid archive symbol table")?);
                }
                b"//" => file.names = member.data,
                _ => break,
            }
            file.members = offset;
        }
        Ok(file)
    }

    /// Parse the member at `offset` and leave in `offset` where the next one starts.
    fn parse_member(&self, offset: &mut usize) -> Result<Option<ArchiveMember<'data>>> {
        let start = *offset;
        if start >= self.data.len() {
            return Ok(None);
        }
        let mut data = Bytes(self.data);
        let header: Header = data
            .skip(start)
            .and_then(|()| data.read())
            .read_error("Invalid archive member header")?;
        if header.terminator != TERMINATOR {
            return Err(Error("Invalid archive terminator"));
        }
        let size = parse_digits(&header.size).read_error("Invalid archive member size")?;
        let contents = data
            .read_bytes(size)
            .read_error("Archive member size is too large")?;
        // Entries are padded to an even number of bytes.
        *offset = start + size_of::<Header>() + size.next_multiple_of(2);

        let raw = self
            .data
            .get(start..start + header.name.len())
            .unwrap_or_default();
        Ok(Some(ArchiveMember {
            name: self.member_name(raw)?,
            offset: ArchiveOffset(start as u64),
            data: contents,
        }))
    }

    fn member_name(&self, name: &'data [u8]) -> Result<&'data [u8]> {
        match name {
            [b'/', digits @ ..] if digits.first().is_some_and(u8::is_ascii_digit) => {
                parse_extended_name(digits, self.names)
                    .read_error("Invalid archive extended name offset")
            }
            [b'/', ..] => Ok(until(name, b' ').unwrap_or(name)),
            // Name is terminated by slash or space. Slash allows embedding spaces in the name, so only look for space if
            // there is no slash.
            _ => Ok(until(name, b'/')
                .or_else(|| until(name, b' '))
                .unwrap_or(name)),
        }
    }

    /// Iterate over the members of the archive.
    ///
    /// This does not return special members. The iterator ends after an error.
    pub fn members(&self) -> impl Iterator<Item = Result<ArchiveMember<'data>>> + use<'data> {
        let file = *self;
        let mut offset = file.members;
        std::iter::from_fn(move || {
            let member = file.parse_member(&mut offset);
            if member.is_err() {
                offset = file.data.len();
            }
            member.transpose()
        })
    }

    /// Return the member at the given offset.
    pub fn member(&self, member: ArchiveOffset) -> Result<ArchiveMember<'data>> {
        usize::try_from(member.0)
            .ok()
            .filter(|offset| *offset >= self.members)
            .and_then(|mut offset| self.parse_member(&mut offset).transpose())
            .read_error("Invalid archive member offset")?
    }

    /// Iterate over the symbols in the archive, `None` when it has no symbol table.
    pub fn symbols(
        &self,
    ) -> Option<impl Iterator<Item = Result<ArchiveSymbol<'data>>> + use<'data>> {
        let (offsets, mut names) = self.symbols?;
        let count = match offsets {
            Offsets::Gnu(table) => table.len(),
            Offsets::Gnu64(table) => table.len(),
        };
        Some((0..count).map(move |index| {
            let offset = match offsets {
                Offsets::Gnu(table) => table.get(index).map(|offset| offset.get(BE).into()),
                Offsets::Gnu64(table) => table.get(index).map(|offset| offset.get(BE)),
            };
            let name = names.read_string();
            offset
                .zip(name)
                .map(|(offset, name)| ArchiveSymbol {
                    name,
                    offset: ArchiveOffset(offset),
                })
                .read_error("Missing archive symbol name")
        }))
    }
}

fn symbols(data: &[u8]) -> Option<(Offsets<'_>, Bytes<'_>)> {
    let mut data = Bytes(data);
    let count = data.read::<U32<BE>>()?.get(BE);
    let offsets = data.read_table(count.try_into().ok()?)?;
    Some((Offsets::Gnu(offsets), data))
}

fn symbols64(data: &[u8]) -> Option<(Offsets<'_>, Bytes<'_>)> {
    let mut data = Bytes(data);
    let count = data.read::<U64<BE>>()?.get(BE);
    let offsets = data.read_table(count.try_into().ok()?)?;
    Some((Offsets::Gnu64(offsets), data))
}

/// A partially parsed archive member.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveMember<'data> {
    name: &'data [u8],
    offset: ArchiveOffset,
    data: &'data [u8],
}

impl<'data> ArchiveMember<'data> {
    /// Return the parsed file name.
    ///
    /// This may be an extended file name.
    pub fn name(&self) -> &'data [u8] {
        self.name
    }

    /// Return the offset of the member, the one the symbol table gives.
    pub fn offset(&self) -> ArchiveOffset {
        self.offset
    }

    /// Return the file data.
    pub fn data(&self) -> &'data [u8] {
        self.data
    }
}

/// An offset of a member in an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArchiveOffset(pub u64);

/// A symbol in the archive symbol table.
///
/// This is used to find the member containing the symbol.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveSymbol<'data> {
    name: &'data [u8],
    offset: ArchiveOffset,
}

impl<'data> ArchiveSymbol<'data> {
    /// Return the symbol name.
    pub fn name(&self) -> &'data [u8] {
        self.name
    }

    /// Return the offset of the header for the member containing the symbol.
    pub fn offset(&self) -> ArchiveOffset {
        self.offset
    }
}

/// The bytes before the first `end`, `None` when there is none.
fn until(bytes: &[u8], end: u8) -> Option<&[u8]> {
    let len = bytes.iter().position(|byte| *byte == end)?;
    bytes.get(..len)
}

/// A decimal number followed by spaces.
fn parse_digits(digits: &[u8]) -> Option<usize> {
    std::str::from_utf8(until(digits, b' ').unwrap_or(digits))
        .ok()?
        .parse()
        .ok()
}

/// Digits are a decimal offset into the extended name table.
/// Name is terminated by "/\n".
fn parse_extended_name<'data>(digits: &[u8], names: &'data [u8]) -> Option<&'data [u8]> {
    let mut names = Bytes(names);
    names.skip(parse_digits(digits)?)?;
    until(names.0, b'\n')?.strip_suffix(b"/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header of 60 bytes and the data, padded.
    fn member(name: &str, data: &[u8]) -> Vec<u8> {
        let size = data.len();
        let mut out = format!("{name:<48}{size:<10}`\n").into_bytes();
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(2), b'\n');
        out
    }

    fn archive(members: &[Vec<u8>]) -> Vec<u8> {
        [MAGIC.to_vec(), members.concat()].concat()
    }

    fn error(data: &[u8]) -> &'static str {
        ArchiveFile::parse(data).expect_err("an error").0
    }

    #[test]
    fn gnu_names() {
        let data = b"\
            !<arch>\n\
            //                                              18        `\n\
            0123456789abcdef/\n\
            s p a c e/      0           0     0     644     4         `\n\
            0000\
            0123456789abcde/0           0     0     644     3         `\n\
            odd\n\
            /0              0           0     0     644     4         `\n\
            even";
        let archive = ArchiveFile::parse(data).unwrap();
        assert!(archive.symbols().is_none());
        let members: Vec<_> = archive.members().map(Result::unwrap).collect();
        let found: Vec<_> = members.iter().map(|m| (m.name(), m.data())).collect();
        assert_eq!(
            found,
            [
                (&b"s p a c e"[..], &b"0000"[..]),
                (&b"0123456789abcde"[..], &b"odd"[..]),
                (&b"0123456789abcdef"[..], &b"even"[..]),
            ]
        );
        for member in members {
            assert_eq!(
                archive.member(member.offset()).unwrap().name(),
                member.name()
            );
        }
    }

    #[test]
    fn names_without_a_slash_and_an_empty_archive() {
        let data = archive(&[member("space", b"1"), member("0123456789abcdef", b"2")]);
        let file = ArchiveFile::parse(&data).unwrap();
        let names: Vec<_> = file.members().map(|m| m.unwrap().name()).collect();
        assert_eq!(names, [&b"space"[..], b"0123456789abcdef"]);
        assert_eq!(ArchiveFile::parse(&MAGIC).unwrap().members().count(), 0);
    }

    #[test]
    fn symbols_of_both_sizes() {
        let mut small = vec![0, 0, 0, 2, 0, 0, 0, 90, 0, 0, 1, 0];
        small.extend_from_slice(b"one\0two\0");
        let mut large = vec![0, 0, 0, 0, 0, 0, 0, 2];
        large.extend_from_slice(&90u64.to_be_bytes());
        large.extend_from_slice(&256u64.to_be_bytes());
        large.extend_from_slice(b"one\0two\0");
        for table in [member("/", &small), member("/SYM64/", &large)] {
            let data = archive(&[table]);
            let file = ArchiveFile::parse(&data).unwrap();
            let found: Vec<_> = file
                .symbols()
                .expect("a symbol table")
                .map(Result::unwrap)
                .map(|symbol| (symbol.name(), symbol.offset().0))
                .collect();
            assert_eq!(found, [(&b"one"[..], 90), (&b"two"[..], 256)]);
        }
        let data = archive(&[member("/", &[0, 0, 0, 1, 0, 0, 0, 90, b'x'])]);
        let file = ArchiveFile::parse(&data).unwrap();
        let symbol = file.symbols().expect("a symbol table").next();
        assert_eq!(
            symbol.unwrap().unwrap_err().0,
            "Missing archive symbol name"
        );
    }

    #[test]
    fn damaged_archives() {
        assert_eq!(error(b"!<ar"), "Invalid archive size");
        assert_eq!(error(b"!<thin>\n"), "Unsupported thin archive");
        assert_eq!(error(b"!<bigaf>"), "Unsupported archive identifier");
        assert_eq!(error(b"!<arch>\nshort"), "Invalid archive member header");
        let mut data = archive(&[member("a/", b"1234")]);
        data.pop();
        assert_eq!(error(&data), "Archive member size is too large");
        data[66] = b'x';
        assert_eq!(error(&data), "Invalid archive terminator");
        let data = archive(&[member("a/", b"")]);
        let data = String::from_utf8(data)
            .unwrap()
            .replace("0         `", "-1        `");
        assert_eq!(error(data.as_bytes()), "Invalid archive member size");
        let table = "Invalid archive symbol table";
        assert_eq!(error(&archive(&[member("/", &[0, 0, 0, 1])])), table);
        assert_eq!(error(&archive(&[member("/SYM64/", &[0; 4])])), table);
        // The name of a member after the first.
        let names = "Invalid archive extended name offset";
        for (list, name) in [(&b"name\n"[..], "/0"), (b"name", "/0"), (b"name/\n", "/9")] {
            let data = archive(&[member("//", list), member("a/", b""), member(name, b"")]);
            let file = ArchiveFile::parse(&data).unwrap();
            let members: Vec<_> = file.members().collect();
            assert_eq!(members.len(), 2);
            assert_eq!(members[1].unwrap_err().0, names);
        }
    }

    #[test]
    fn offsets_that_are_not_of_a_member() {
        let data = archive(&[member("//", b"name/\n"), member("a/", b"")]);
        let file = ArchiveFile::parse(&data).unwrap();
        for offset in [0, 8, data.len() as u64, u64::MAX] {
            let error = file.member(ArchiveOffset(offset)).unwrap_err();
            assert_eq!(error.0, "Invalid archive member offset");
        }
    }
}
