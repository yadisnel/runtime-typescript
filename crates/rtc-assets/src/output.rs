//! A file that the program serves (045 FR-007, FR-008): its name, which changes with its bytes, its type and its
//! compressed variants.

/// How many characters of the hash go in a name.
const HASH: usize = 8;
/// The level of the gzip variant, the greatest one.
const GZIP: u8 = 9;
/// The type of a file whose extension says nothing.
const UNKNOWN: &str = "application/octet-stream";

/// The types by extension, and whether the bytes of each one have something left to compress.
const TYPES: [(&str, &str, bool); 27] = [
    ("avif", "image/avif", false),
    ("css", "text/css; charset=utf-8", true),
    ("csv", "text/csv; charset=utf-8", true),
    ("gif", "image/gif", false),
    ("html", "text/html; charset=utf-8", true),
    ("ico", "image/x-icon", true),
    ("jpeg", "image/jpeg", false),
    ("jpg", "image/jpeg", false),
    ("js", "text/javascript; charset=utf-8", true),
    ("json", "application/json", true),
    ("map", "application/json", true),
    ("md", "text/markdown; charset=utf-8", true),
    ("mp3", "audio/mpeg", false),
    ("mp4", "video/mp4", false),
    ("otf", "font/otf", true),
    ("pdf", "application/pdf", false),
    ("png", "image/png", false),
    ("svg", "image/svg+xml", true),
    ("ttf", "font/ttf", true),
    ("txt", "text/plain; charset=utf-8", true),
    ("wasm", "application/wasm", true),
    ("webm", "video/webm", false),
    ("webmanifest", "application/manifest+json", true),
    ("webp", "image/webp", false),
    ("woff", "font/woff", false),
    ("woff2", "font/woff2", false),
    ("xml", "application/xml", true),
];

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
        let (media_type, _) = known(&name);
        Self { name, media_type, plain, gzip: None, brotli: None }
    }

    /// The file that is served as `name`, which already has a hash, with the bytes `plain`.
    #[must_use]
    pub fn named(name: String, plain: Vec<u8>) -> Self {
        let (media_type, is_compressed) = known(&name);
        let smaller = |made: Vec<u8>| (made.len() < plain.len()).then_some(made);
        let gzip = is_compressed.then(|| rt_deflate::gzip::compress(&plain, GZIP)).and_then(smaller);
        let brotli = is_compressed.then(|| rt_brotli::compress(&plain, rt_brotli::MAX_QUALITY)).and_then(smaller);
        Self { name, media_type, plain, gzip, brotli }
    }
}

/// The type of the file `name`, and whether its bytes have something left to compress.
fn known(name: &str) -> (&'static str, bool) {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()).unwrap_or_default();
    let known = TYPES.iter().find(|(name, ..)| *name == extension);
    known.map_or((UNKNOWN, false), |(_, kind, may_shrink)| (*kind, *may_shrink))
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
