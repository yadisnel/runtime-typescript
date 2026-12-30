//! A file that the program serves: its name, which changes with its bytes, its type and its
//! compressed variants.

use rt_std_assets::media::media_type;

/// How many characters of the hash go in a name.
const HASH: usize = 8;
/// The level of the gzip variant, the greatest one.
const GZIP: u8 = 9;

/// A file that the program serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The name after `/_a/`: `<name>.<hash>.<ext>`.
    pub name: String,
    /// The value of its `Content-Type`.
    pub media_type: &'static str,
    /// Its bytes.
    pub plain: Vec<u8>,
    /// Its bytes in gzip, when they are fewer.
    pub gzip: Option<Vec<u8>>,
    /// Its bytes in brotli, when they are fewer.
    pub brotli: Option<Vec<u8>>,
}

impl Output {
    /// The file `file`, a name without folders, with the bytes `plain`.
    #[must_use]
    pub fn new(file: &str, plain: Vec<u8>) -> Self {
        Self::named(hashed(file, &plain), plain)
    }

    /// The file `file` with the bytes `plain`, and no smaller forms.
    #[must_use]
    pub fn whole(file: &str, plain: Vec<u8>) -> Self {
        let name = hashed(file, &plain);
        let (media_type, _) = media_type(&name);
        Self { name, media_type, plain, gzip: None, brotli: None }
    }

    /// The file that is served as `name`, which already has a hash, with the bytes `plain`.
    #[must_use]
    pub fn named(name: String, plain: Vec<u8>) -> Self {
        let (media_type, is_compressed) = media_type(&name);
        let smaller = |made: Vec<u8>| (made.len() < plain.len()).then_some(made);
        let gzip = is_compressed.then(|| rt_deflate::gzip::compress(&plain, GZIP)).and_then(smaller);
        let brotli = is_compressed.then(|| rt_brotli::compress(&plain, rt_brotli::MAX_QUALITY)).and_then(smaller);
        Self { name, media_type, plain, gzip, brotli }
    }
}

/// The name of `file` with the hash of `bytes` before its extension. What a URL would write in another way is `-`.
#[must_use]
pub fn hashed(file: &str, bytes: &[u8]) -> String {
    let (stem, extension) = match file.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (file, None),
    };
    let plain = |text: &str| -> String {
        text.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' }).collect()
    };
    let digits =
        rt_blake3::hash(bytes)[..HASH / 2].iter().fold(String::new(), |text, byte| format!("{text}{byte:02x}"));
    let end = extension.map(|extension| format!(".{}", plain(extension))).unwrap_or_default();
    format!("{}.{digits}{end}", plain(stem))
}

/// The name that [`hashed`] made `served` from, which is the same one when the bytes change.
#[must_use]
pub fn unhashed(served: &str) -> String {
    let is_hash = |part: &str| part.len() == HASH && part.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let mut parts: Vec<&str> = served.split('.').collect();
    // It is the last part, or the one before the extension.
    let place = (1..parts.len()).rev().take(2).find(|at| is_hash(parts[*at]));
    if let Some(place) = place {
        parts.remove(place);
    }
    parts.join(".")
}
