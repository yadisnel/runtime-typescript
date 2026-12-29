//! A release of the toolchain (058 `contracts/api-distribution.md`): its archives, the manifest that lists them and the
//! signature of the manifest.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Component, Path};

use rt_compress::zstd;
use rt_crypto::curve25519::{Ed25519KeyPair, ed25519_verify};
use rt_hash::sha256;
use rt_json_core::{Value, go, parse};

use crate::archive::{Files, Links, hex, tar, untar};
use crate::version::Version;

/// The name of the manifest in a release, which is signed.
pub const MANIFEST: &str = "manifest.json";
/// The name of the signature of the manifest: its 64 bytes.
pub const SIGNATURE: &str = "manifest.json.sig";
/// The folder whose files can be run.
pub const PROGRAMS: &str = "bin/";
/// The most bytes of an archive.
pub const MAX_ARCHIVE: usize = 256 << 20;
/// The most bytes of a manifest.
pub const MAX_MANIFEST: usize = 8 << 20;
/// The most bytes of the files of an archive.
const MAX_FILES: usize = 2 << 30;

/// The keys that sign the releases: `<name> <public key> <first day> <last day>` in each line.
const KEYS: &str = include_str!("../release-keys.txt");

/// A public key and the days of the releases that it signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// Its name, which the manifest gives.
    pub name: String,
    /// The key.
    pub public: [u8; 32],
    /// The first day, `YYYY-MM-DD`.
    pub from: String,
    /// The last day.
    pub until: String,
}

/// A file of an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its path from the folder of the version.
    pub path: String,
    /// Its SHA-256, in hexadecimal.
    pub sum: String,
    /// Its bytes.
    pub size: u64,
}

/// An archive of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    /// The name of its file.
    pub name: String,
    /// Its SHA-256, in hexadecimal.
    pub sum: String,
    /// Its bytes.
    pub size: u64,
    /// What it has.
    pub files: Vec<Entry>,
}

/// What a release has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// The version of rt.
    pub version: String,
    /// The day of the release, `YYYY-MM-DD`.
    pub date: String,
    /// The name of the key that signs it.
    pub key: String,
    /// One archive for each host.
    pub archives: Vec<Archive>,
}

/// The name of the archive of a version for a host, `linux-x64` or `linux-arm64`.
#[must_use]
pub fn archive_name(version: &str, host: &str) -> String {
    format!("{}-{version}-{host}.tar.zst", rt_names::PRODUCT)
}

/// Whether a text is a day `YYYY-MM-DD`, so that the order of two is the order of their texts.
#[must_use]
pub fn is_day(text: &str) -> bool {
    let is_right = |(at, byte): (usize, u8)| if matches!(at, 4 | 7) { byte == b'-' } else { byte.is_ascii_digit() };
    text.len() == 10 && text.bytes().enumerate().all(is_right)
}

/// The bytes of a text in hexadecimal.
#[must_use]
pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; N];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * at..2 * at + 2], 16).ok()?;
    }
    Some(bytes)
}

impl Key {
    /// The key of a line.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [name, public, from, until] = words[..] else { return None };
        if !is_day(from) || !is_day(until) || from > until {
            return None;
        }
        Some(Self { name: name.to_owned(), public: unhex(public)?, from: from.to_owned(), until: until.to_owned() })
    }

    /// The line of the key.
    #[must_use]
    pub fn line(&self) -> String {
        format!("{} {} {} {}", self.name, hex(&self.public), self.from, self.until)
    }
}

/// The keys of a list, whose lines with `#` are comments.
///
/// # Errors
///
/// Which line is no key.
pub fn keys_of(list: &str) -> Result<Vec<Key>, String> {
    let lines = list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.map(|line| Key::parse(line).ok_or_else(|| format!("`{line}` is not a key of a release"))).collect()
}

/// The keys that this version of rt trusts.
///
/// # Errors
///
/// Which line of the list is no key.
pub fn keys() -> Result<Vec<Key>, String> {
    keys_of(KEYS)
}

/// The archive of the files of a toolchain and its entry in the manifest. The same files are always the same bytes.
///
/// # Errors
///
/// Which file cannot be in it.
pub fn pack(name: &str, files: &Files) -> Result<(Vec<u8>, Archive), String> {
    let tar = tar(files, |path| path.starts_with(PROGRAMS))?;
    let bytes = zstd::compress(&tar);
    if bytes.len() > MAX_ARCHIVE {
        return Err(format!("`{name}` has more than {} MiB", MAX_ARCHIVE >> 20));
    }
    let entry = |(path, content): (&String, &Vec<u8>)| Entry {
        path: path.clone(),
        sum: hex(&sha256(content)),
        size: content.len() as u64,
    };
    let sum = hex(&sha256(&bytes));
    let archive =
        Archive { name: name.to_owned(), sum, size: bytes.len() as u64, files: files.iter().map(entry).collect() };
    Ok((bytes, archive))
}

/// Whether a path stays in the folder it is written from.
fn is_inside(path: &str) -> bool {
    !path.is_empty() && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

impl Archive {
    /// The files of the archive, after comparing it and each one of them with what the manifest says.
    ///
    /// # Errors
    ///
    /// What does not match.
    pub fn unpack(&self, bytes: &[u8]) -> Result<Files, String> {
        let wrong = |why: &str| format!("`{}` {why}", self.name);
        if hex(&sha256(bytes)) != self.sum {
            return Err(wrong("is not the file of the manifest: its SHA-256 is another one"));
        }
        let tar = zstd::decompress(bytes, MAX_FILES).map_err(|error| wrong(&format!("cannot be read: {error}")))?;
        let files = untar(&tar, Links::Refused).map_err(|why| wrong(&why))?;
        let listed: BTreeSet<(&str, &str)> =
            self.files.iter().map(|entry| (entry.path.as_str(), entry.sum.as_str())).collect();
        let sums: Vec<(&String, String)> = files.iter().map(|(path, content)| (path, hex(&sha256(content)))).collect();
        let other =
            sums.iter().find(|(path, sum)| !is_inside(path) || !listed.contains(&(path.as_str(), sum.as_str())));
        if let Some((path, _)) = other {
            return Err(wrong(&format!("has a file that the manifest does not list: `{path}`")));
        }
        if files.len() == listed.len() { Ok(files) } else { Err(wrong("lacks files of the manifest")) }
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::new();
    go::write_string(text, &mut out);
    out
}

/// The text of a field.
fn text_of(value: &Value, name: &str) -> Result<String, String> {
    let text = value.get(name).and_then(Value::as_str).map(str::to_owned);
    text.ok_or_else(|| format!("the manifest has no text in `{name}`"))
}

/// The number of a field.
fn size_of(value: &Value) -> Result<u64, String> {
    value.get("size").and_then(Value::as_u64).ok_or_else(|| "the manifest has no number in `size`".to_owned())
}

/// The list of a field.
fn list_of<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], String> {
    value.get(name).and_then(Value::as_array).ok_or_else(|| format!("the manifest has no list in `{name}`"))
}

fn entry_of(value: &Value) -> Result<Entry, String> {
    Ok(Entry { path: text_of(value, "path")?, sum: text_of(value, "sha256")?, size: size_of(value)? })
}

fn archive_of(value: &Value) -> Result<Archive, String> {
    let files = list_of(value, "files")?.iter().map(entry_of).collect::<Result<_, _>>()?;
    Ok(Archive { name: text_of(value, "name")?, sum: text_of(value, "sha256")?, size: size_of(value)?, files })
}

impl Manifest {
    /// The text of the manifest. Each archive and each file are in one line, which `install.sh` reads without a parser.
    #[must_use]
    pub fn text(&self) -> String {
        let [version, date, key] = [&self.version, &self.date, &self.key].map(|text| quoted(text));
        let mut out =
            format!("{{\n  \"version\": {version},\n  \"date\": {date},\n  \"key\": {key},\n  \"archives\": [");
        for (at, archive) in self.archives.iter().enumerate() {
            let (comma, name) = (if at == 0 { "" } else { "," }, quoted(&archive.name));
            let (sum, size) = (quoted(&archive.sum), archive.size);
            let _ = write!(out, "{comma}\n    {{\"name\": {name}, \"sha256\": {sum}, \"size\": {size}, \"files\": [");
            for (at, file) in archive.files.iter().enumerate() {
                let (comma, path) = (if at == 0 { "" } else { "," }, quoted(&file.path));
                let (sum, size) = (quoted(&file.sum), file.size);
                let _ = write!(out, "{comma}\n      {{\"path\": {path}, \"sha256\": {sum}, \"size\": {size}}}");
            }
            out.push_str("\n    ]}");
        }
        out.push_str("\n  ]\n}\n");
        out
    }

    /// The manifest of a text, whose signature nobody has checked.
    ///
    /// # Errors
    ///
    /// What is missing or wrong in it.
    pub fn parse(text: &[u8]) -> Result<Self, String> {
        let value = parse(text).map_err(|error| format!("the manifest is not JSON: {error}"))?;
        let archives = list_of(&value, "archives")?.iter().map(archive_of).collect::<Result<_, _>>()?;
        let [version, date, key] = ["version", "date", "key"].map(|name| text_of(&value, name));
        let manifest = Self { version: version?, date: date?, key: key?, archives };
        if Version::parse(&manifest.version).is_none() {
            return Err(format!("the manifest has a wrong version: `{}`", manifest.version.escape_debug()));
        }
        if is_day(&manifest.date) { Ok(manifest) } else { Err("the manifest has a wrong date".to_owned()) }
    }

    /// The manifest of a release, after checking that one of `keys` signed it while it could.
    ///
    /// # Errors
    ///
    /// Why the release is not to be trusted.
    pub fn verified(text: &[u8], signature: &[u8], keys: &[Key]) -> Result<Self, String> {
        // The name of the key is the only thing read before the signature is right.
        let manifest = Self::parse(text)?;
        let Some(key) = keys.iter().find(|key| key.name == manifest.key) else {
            return Err(format!("no key of this rt is `{}`, the one of the manifest", manifest.key.escape_debug()));
        };
        if !ed25519_verify(&key.public, text, signature) {
            return Err("the signature of the manifest is wrong".to_owned());
        }
        if manifest.date < key.from || manifest.date > key.until {
            return Err(format!("the key `{}` does not sign releases of {}", key.name, manifest.date));
        }
        Ok(manifest)
    }

    /// The text of the manifest and its signature with the key of a seed, which has to be that of `key`.
    ///
    /// # Errors
    ///
    /// When the seed is of another key, or the key does not sign releases of that day.
    pub fn signed(self, seed: &[u8; 32], key: &Key) -> Result<(String, [u8; 64]), String> {
        let pair = Ed25519KeyPair::from_seed(seed);
        let text = Self { key: key.name.clone(), ..self }.text();
        let signature = pair.sign(text.as_bytes());
        Self::verified(text.as_bytes(), &signature, std::slice::from_ref(key))?;
        Ok((text, signature))
    }

    /// The archive of a host.
    #[must_use]
    pub fn archive(&self, host: &str) -> Option<&Archive> {
        let name = archive_name(&self.version, host);
        self.archives.iter().find(|archive| archive.name == name)
    }
}
