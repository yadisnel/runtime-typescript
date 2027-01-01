//! The archive of a package (`contracts/api-dependencies.md`, "package archive"): a tar file of regular files,
//! compressed with zstd. The same files are always the same bytes.

use std::collections::{BTreeMap, BTreeSet};

use rt_compress::zstd;
use rt_hash::{Sha256, sha256};

/// The files of a package, by their path with `/`.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The most bytes of an archive.
pub const MAX_ARCHIVE: usize = 20 << 20;
/// The most bytes of the files of a package.
pub const MAX_FILES: usize = 200 << 20;
/// The most bytes of the archive with the compiled code of a package.
pub const MAX_COMPILED: usize = 128 << 20;
/// The most bytes of that code.
const MAX_CODE: usize = 1 << 30;
/// The longest path, which is what the ustar format holds.
const MAX_PATH: usize = 255;

const BLOCK: usize = 512;
/// The fields of a header: where each starts and its length.
const NAME: (usize, usize) = (0, 100);
const MODE: (usize, usize) = (100, 8);
const OWNER: (usize, usize) = (108, 8);
const GROUP: (usize, usize) = (116, 8);
const SIZE: (usize, usize) = (124, 12);
const TIME: (usize, usize) = (136, 12);
const SUM: (usize, usize) = (148, 8);
const KIND: usize = 156;
const MAGIC: (usize, usize) = (257, 8);
const PREFIX: (usize, usize) = (345, 155);

/// How a checksum starts, before its 64 hexadecimal digits.
pub const CHECKSUM: &str = "sha256:";

/// Some bytes in hexadecimal.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let digit = |n: u8| char::from_digit(u32::from(n), 16).unwrap_or('0');
    bytes.iter().flat_map(|byte| [digit(byte >> 4), digit(byte & 15)]).collect()
}

/// The checksum of some bytes, as `rt.lock` writes it.
#[must_use]
pub fn checksum(bytes: &[u8]) -> String {
    format!("{CHECKSUM}{}", hex(&sha256(bytes)))
}

/// The checksum of a tree: for each file, the length of its path, the path, the length of its content and the content.
#[must_use]
pub fn tree_checksum(files: &Files) -> String {
    let mut sum = Sha256::new();
    for (path, content) in files {
        for part in [path.as_bytes(), content] {
            sum.update(&(part.len() as u64).to_le_bytes());
            sum.update(part);
        }
    }
    format!("{CHECKSUM}{}", hex(&sum.finalize()))
}

/// What is wrong with the path of a file, if anything.
fn wrong_path(path: &str) -> Option<&'static str> {
    if path.is_empty() || path.len() > MAX_PATH {
        return Some("has a path that is empty or longer than 255 bytes");
    }
    if path.starts_with('/') || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Some("has a path that leads out of the package");
    }
    if path.contains(['\\', ':']) || path.chars().any(char::is_control) {
        return Some("has a path with a character that not every system takes");
    }
    None
}

/// Checks that the files can be together in a folder of any system.
///
/// # Errors
///
/// What is wrong, to say after the name of the package.
pub fn check(files: &Files) -> Result<(), String> {
    check_paths(files)?;
    if files.values().map(Vec::len).sum::<usize>() > MAX_FILES {
        return Err("has more than 200 MiB of files".to_owned());
    }
    Ok(())
}

fn check_paths(files: &Files) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for path in files.keys() {
        if let Some(why) = wrong_path(path) {
            return Err(format!("{why}: `{}`", path.escape_debug()));
        }
        if !seen.insert(path.to_lowercase()) {
            return Err(format!("has two files whose names differ only in case: `{path}`"));
        }
    }
    let folders = files.keys().flat_map(|path| path.match_indices('/').map(|(at, _)| path[..at].to_lowercase()));
    if let Some(both) = folders.into_iter().find(|folder| seen.contains(folder)) {
        return Err(format!("has a file and a folder with the same name: `{both}`"));
    }
    Ok(())
}

/// Where a path is cut to fit the two fields of the header that hold it.
fn cut(path: &str) -> Option<(&str, &str)> {
    if path.len() <= NAME.1 {
        return Some(("", path));
    }
    let fits = |(at, _): &(usize, &str)| *at <= PREFIX.1 && path.len() - at - 1 <= NAME.1;
    path.match_indices('/').find(fits).map(|(at, _)| (&path[..at], &path[at + 1..]))
}

fn put(header: &mut [u8; BLOCK], (at, len): (usize, usize), bytes: &[u8]) {
    let len = len.min(bytes.len());
    header[at..at + len].copy_from_slice(&bytes[..len]);
}

/// The header of a file.
fn header(path: &str, size: usize, is_program: bool) -> Option<[u8; BLOCK]> {
    let (prefix, name) = cut(path)?;
    let mut header = [0; BLOCK];
    put(&mut header, NAME, name.as_bytes());
    put(&mut header, MODE, if is_program { b"0000755\0" } else { b"0000644\0" });
    put(&mut header, OWNER, b"0000000\0");
    put(&mut header, GROUP, b"0000000\0");
    put(&mut header, SIZE, format!("{size:011o}\0").as_bytes());
    put(&mut header, TIME, b"00000000000\0");
    put(&mut header, SUM, b"        ");
    header[KIND] = b'0';
    put(&mut header, MAGIC, b"ustar\x0000");
    put(&mut header, PREFIX, prefix.as_bytes());
    let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    put(&mut header, SUM, format!("{sum:06o}\0 ").as_bytes());
    Some(header)
}

/// The bytes that a content of `len` bytes needs to end a block.
const fn padding(len: usize) -> usize {
    (BLOCK - len % BLOCK) % BLOCK
}

/// The archive of some files.
///
/// # Errors
///
/// What is wrong with them, to say after the name of the package.
pub fn pack(files: &Files) -> Result<Vec<u8>, String> {
    check(files)?;
    let archive = zstd::compress(&tar(files, |_| false)?);
    if archive.len() > MAX_ARCHIVE { Err("has an archive of more than 20 MiB".to_owned()) } else { Ok(archive) }
}

/// The tar file of some files, with their owner, their time and their permissions always the same: those for which
/// `is_program` says so can be run.
///
/// # Errors
///
/// What is wrong with their paths, to say after the name of what has them.
pub fn tar(files: &Files, is_program: impl Fn(&str) -> bool) -> Result<Vec<u8>, String> {
    check_paths(files)?;
    let mut tar = Vec::new();
    for (path, content) in files {
        let header = header(path, content.len(), is_program(path))
            .ok_or_else(|| format!("has a path whose last part is longer than an archive holds: `{path}`"))?;
        tar.extend_from_slice(&header);
        tar.extend_from_slice(content);
        tar.resize(tar.len() + padding(content.len()), 0);
    }
    tar.resize(tar.len() + 2 * BLOCK, 0);
    Ok(tar)
}

/// The files of an archive.
///
/// # Errors
///
/// What is wrong with it, to say after the name of the package.
pub fn unpack(archive: &[u8]) -> Result<Files, String> {
    if archive.len() > MAX_ARCHIVE {
        return Err("has an archive of more than 20 MiB".to_owned());
    }
    // The headers and the padding go next to the files.
    let tar = zstd::decompress(archive, 2 * MAX_FILES).map_err(|error| format!("has a wrong archive: {error}"))?;
    let files = untar(&tar, Links::Refused)?;
    check(&files)?;
    Ok(files)
}

/// The files of the archive with the compiled code of a package.
///
/// # Errors
///
/// What is wrong with it, to say after the name of the package.
pub fn unpack_compiled(archive: &[u8]) -> Result<Files, String> {
    let tar = zstd::decompress(archive, MAX_CODE).map_err(|error| format!("has a wrong archive: {error}"))?;
    let files = untar(&tar, Links::Refused)?;
    check_paths(&files)?;
    Ok(files)
}

/// What happens with the links of a tar file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Links {
    /// They are an error, as in the archive of a package.
    Refused,
    /// They are left out, as those of a repository.
    Skipped,
}

/// A field with a text that ends at the first zero.
fn text(header: &[u8], (at, len): (usize, usize)) -> Result<&str, String> {
    let field = &header[at..at + len];
    let end = field.iter().position(|byte| *byte == 0).unwrap_or(len);
    std::str::from_utf8(&field[..end]).map_err(|_| "has a wrong archive: a name that is not UTF-8".to_owned())
}

/// A field with a number in base 8.
fn octal(header: &[u8], field: (usize, usize)) -> Option<usize> {
    let text = text(header, field).ok()?.trim();
    if text.is_empty() { Some(0) } else { usize::from_str_radix(text, 8).ok() }
}

/// Whether the sum of a header is the one it says.
fn is_right(header: &[u8]) -> bool {
    let place = SUM.0..SUM.0 + SUM.1;
    let byte = |(at, byte): (usize, &u8)| if place.contains(&at) { u32::from(b' ') } else { u32::from(*byte) };
    let sum: u32 = header.iter().enumerate().map(byte).sum();
    octal(header, SUM).is_some_and(|given| given == sum as usize)
}

/// The first record of an extended header, `<length> <key>=<value>\n`, without its length, and what follows it.
fn record(records: &[u8]) -> Option<(&[u8], &[u8])> {
    let space = records.iter().position(|byte| *byte == b' ')?;
    let len: usize = std::str::from_utf8(&records[..space]).ok()?.parse().ok()?;
    Some((records.get(space + 1..len)?.strip_suffix(b"\n")?, &records[len..]))
}

/// The path that the extended header of the next file gives, if it does.
fn extended(mut records: &[u8]) -> Result<Option<String>, String> {
    let wrong = || "has a wrong archive: an extended header is not one".to_owned();
    let mut path = None;
    while !records.is_empty() {
        let (record, rest) = record(records).ok_or_else(wrong)?;
        // The values of the other keys may be any bytes.
        if let Some(value) = record.strip_prefix(b"path=") {
            path = Some(std::str::from_utf8(value).map_err(|_| wrong())?.to_owned());
        }
        records = rest;
    }
    Ok(path)
}

/// The regular files of a tar file.
///
/// # Errors
///
/// What is wrong with it, to say after the name of the package.
pub fn untar(tar: &[u8], links: Links) -> Result<Files, String> {
    let wrong = |why: &str| format!("has a wrong archive: {why}");
    let (mut files, mut rest, mut long) = (Files::new(), tar, None);
    loop {
        let Some((header, after)) = rest.split_at_checked(BLOCK) else { return Err(wrong("it ends too soon")) };
        if header.iter().all(|byte| *byte == 0) {
            return Ok(files);
        }
        if !is_right(header) {
            return Err(wrong("the sum of a header does not match"));
        }
        let size = octal(header, SIZE).ok_or_else(|| wrong("a size is not a number"))?;
        let content = after.get(..size).ok_or_else(|| wrong("it ends too soon"))?;
        rest = after.get(size + padding(size)..).ok_or_else(|| wrong("it ends too soon"))?;
        let (prefix, name) = (text(header, PREFIX)?, text(header, NAME)?);
        let short = if prefix.is_empty() { name.to_owned() } else { format!("{prefix}/{name}") };
        match header[KIND] {
            b'x' => long = extended(content)?,
            // What it says of every file.
            b'g' => {}
            // The files name their folders. A long name before a folder is its own.
            b'5' => long = None,
            0 | b'0' => {
                let path = long.take().unwrap_or(short);
                if files.insert(path.clone(), content.to_vec()).is_some() {
                    return Err(format!("has the file `{path}` twice"));
                }
            }
            b'1' | b'2' if links == Links::Skipped => long = None,
            _ => return Err(format!("has something that is not a file: `{}`", long.take().unwrap_or(short))),
        }
    }
}
