//! Where the generator reads its files: the pinned ZIP archives, member by member and without extracting them.

use std::collections::BTreeMap;
use std::path::Path;

/// A set of text files by name.
pub trait Source {
    /// The names of the files, sorted.
    fn names(&self) -> Vec<&str>;

    /// The text of the file `name`.
    ///
    /// # Errors
    ///
    /// When there is no such file or it does not read.
    fn read(&self, name: &str) -> Result<String, String>;
}

impl Source for BTreeMap<String, String> {
    fn names(&self) -> Vec<&str> {
        self.keys().map(String::as_str).collect()
    }

    fn read(&self, name: &str) -> Result<String, String> {
        self.get(name).cloned().ok_or_else(|| format!("no file {name}"))
    }
}

/// The signature of the record that ends an archive, and its length without the comment.
const END: (&[u8], usize) = (b"PK\x05\x06", 22);
/// The signature of the records of the directory.
const ENTRY: &[u8] = b"PK\x01\x02";
/// The length of the header before the data of a member, without its name and extra field.
const LOCAL_HEADER: usize = 30;

/// Where a member is in the archive.
#[derive(Debug, Clone, Copy)]
struct Member {
    method: u16,
    compressed: usize,
    size: usize,
    header: usize,
}

/// A ZIP archive in memory, without ZIP64 nor encryption.
#[derive(Debug, Clone)]
pub struct Archive {
    bytes: Vec<u8>,
    members: BTreeMap<String, Member>,
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)).ok()
}

fn directory(b: &[u8]) -> Option<BTreeMap<String, Member>> {
    let end =
        b.windows(END.0.len()).rposition(|w| w == END.0).filter(|end| end + END.1 <= b.len())?;
    let (count, mut at) = (u16_at(b, end + 10)?, u32_at(b, end + 16)?);
    let mut members = BTreeMap::new();
    for _ in 0..count {
        let entry = b.get(at..).filter(|e| e.starts_with(ENTRY))?;
        let (name, extra, comment) = (u16_at(entry, 28)?, u16_at(entry, 30)?, u16_at(entry, 32)?);
        let member = Member {
            method: u16::try_from(u16_at(entry, 10)?).ok()?,
            compressed: u32_at(entry, 20)?,
            size: u32_at(entry, 24)?,
            header: u32_at(entry, 42)?,
        };
        members.insert(String::from_utf8(entry.get(46..46 + name)?.to_vec()).ok()?, member);
        at += 46 + name + extra + comment;
    }
    Some(members)
}

impl Archive {
    /// The archive in `bytes`.
    ///
    /// # Errors
    ///
    /// When its directory does not read.
    pub fn new(bytes: Vec<u8>) -> Result<Archive, String> {
        let members = directory(&bytes).ok_or("not a ZIP archive")?;
        Ok(Archive { bytes, members })
    }

    /// The archive in the file `path`.
    ///
    /// # Errors
    ///
    /// When the file does not read or is not an archive.
    pub fn open(path: &Path) -> Result<Archive, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        Archive::new(std::fs::read(path).map_err(|e| at(e.to_string()))?).map_err(at)
    }

    fn data(&self, member: Member) -> Option<Vec<u8>> {
        let start = member.header
            + LOCAL_HEADER
            + u16_at(&self.bytes, member.header + 26)?
            + u16_at(&self.bytes, member.header + 28)?;
        let data = self.bytes.get(start..start + member.compressed)?;
        let data = match member.method {
            0 => data.to_vec(),
            8 => rt_deflate::inflate(data).ok()?,
            _ => return None,
        };
        (data.len() == member.size).then_some(data)
    }
}

impl Source for Archive {
    fn names(&self) -> Vec<&str> {
        self.members.keys().map(String::as_str).collect()
    }

    fn read(&self, name: &str) -> Result<String, String> {
        let member = self.members.get(name).ok_or_else(|| format!("no file {name}"))?;
        let data =
            self.data(*member).ok_or_else(|| format!("{name}: the archive does not read"))?;
        let text = String::from_utf8(data).map_err(|_| format!("{name}: not UTF-8"))?;
        Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
    }
}
