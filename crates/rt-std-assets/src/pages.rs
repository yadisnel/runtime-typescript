//! The pages that the build makes: the section `.rt_pages`, which has the form of `.rt_assets`, and
//! what a page says of itself. A page has no nonce, for every client gets the same one: its policy has the hashes of its
//! scripts and of its styles.

use std::borrow::Cow;

use rt_brotli::Compressor;
use rt_crypto::digest::HashAlgorithm;
use rt_deflate::gzip::{self, GzipEncoder};
use rt_encoding_core::{base64, hex};

use crate::embedded::{Asset, Assets, Content};

/// The bytes of the hash that go in the tag of a page.
const TAG: usize = 8;
/// The lines of [`Info`] before its headers.
const LINES: usize = 3;

/// The level of the gzip form, the greatest one.
const GZIP: u8 = 9;
/// The window of the brotli form of a shell, as a power of two. The encoder that goes on with it has the same one.
const WINDOW_BITS: u8 = 22;
/// What a page with a shell says of its holes, among its headers. `std/ui/still_page.ts` has the same name.
const HOLES: &str = ":holes";

/// What a page says of itself besides its content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    /// The tag of its content, without quotes.
    pub tag: String,
    /// The sources of its scripts in the policy, such as `'sha256-…'`.
    pub scripts: Vec<String>,
    /// Those of its styles.
    pub styles: Vec<String>,
    /// The headers of its answer. No name and no value has a line break.
    pub headers: Vec<(String, String)>,
}

impl Info {
    /// The text that the section has in the place of the type of an asset.
    #[must_use]
    pub fn written(&self) -> String {
        let headers = self.headers.iter().flat_map(|(name, value)| [name.clone(), value.clone()]);
        let lines = [self.tag.clone(), self.scripts.join(" "), self.styles.join(" ")];
        lines.into_iter().chain(headers).collect::<Vec<String>>().join("\n")
    }

    /// What `written` gave as `text`.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let lines: Vec<&str> = text.split('\n').collect();
        let sources = |at: usize| lines.get(at).map(|line| line.split_whitespace().map(str::to_owned).collect());
        let headers = lines.get(LINES..).unwrap_or_default().as_chunks::<2>().0;
        Self {
            tag: lines[0].to_owned(),
            scripts: sources(1).unwrap_or_default(),
            styles: sources(2).unwrap_or_default(),
            headers: headers.iter().map(|[name, value]| ((*name).to_owned(), (*value).to_owned())).collect(),
        }
    }
}

/// A page with its forms. Those of a shell end where the client can read all of it, and more goes after them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// What it says of itself.
    pub info: Info,
    /// Its HTML.
    pub plain: Cow<'static, [u8]>,
    /// The same in gzip, when it is shorter.
    pub gzip: Option<Cow<'static, [u8]>>,
    /// The same in brotli, when it is shorter.
    pub brotli: Option<Cow<'static, [u8]>>,
}

impl Page {
    /// The page of `path` in `section`, the section `.rt_pages` of the executable.
    #[must_use]
    pub fn find(section: &'static [u8], path: &str) -> Option<Self> {
        let Asset { media_type, plain, gzip, brotli, .. } = Assets::of(section)?.find(path)?;
        let held = |content: Content<'static>| match content {
            Content::Held(bytes) => Some(Cow::Borrowed(bytes)),
            Content::OnDisk(_) => None,
        };
        Some(Self {
            info: Info::read(media_type),
            plain: held(plain)?,
            gzip: gzip.and_then(held),
            brotli: brotli.and_then(held),
        })
    }

    /// The page `html` that says `info` of itself, with its forms. `quality` is that of brotli.
    #[must_use]
    pub fn formed((info, html): (Info, String), quality: u8) -> Self {
        let plain = html.into_bytes();
        let smaller = |made: Vec<u8>| (made.len() < plain.len()).then_some(Cow::Owned(made));
        let is_shell = info.headers.iter().any(|(name, _)| name == HOLES);
        let (gzip, brotli) = if is_shell {
            (gzip_start(&plain), brotli_start(&plain, quality))
        } else {
            (gzip::compress(&plain, GZIP), rt_brotli::compress(&plain, quality))
        };
        let (gzip, brotli) = (smaller(gzip), smaller(brotli));
        Self { info, plain: Cow::Owned(plain), gzip, brotli }
    }

    /// The page as an asset, whose form [`crate::serve::form`] chooses.
    #[must_use]
    pub fn asset(&self) -> Asset<'_> {
        Asset {
            name: "",
            media_type: "",
            plain: Content::Held(&self.plain),
            gzip: self.gzip.as_deref().map(Content::Held),
            brotli: self.brotli.as_deref().map(Content::Held),
        }
    }
}

/// The start of a gzip member, with all of `plain`.
fn gzip_start(plain: &[u8]) -> Vec<u8> {
    let (mut encoder, mut out) = (GzipEncoder::new(GZIP), Vec::new());
    encoder.feed(plain, &mut out);
    encoder.flush(&mut out);
    out
}

/// The start of a brotli stream, with all of `plain`.
fn brotli_start(plain: &[u8], quality: u8) -> Vec<u8> {
    let (mut encoder, mut out) = (Compressor::new(quality, WINDOW_BITS), Vec::new());
    encoder.feed(plain, &mut out);
    encoder.flush(&mut out);
    out
}

/// The page `html` with the headers `headers`, before its forms. The renderer has put the nonce `mark` on the scripts and
/// the styles that are its own, and nobody else knows it: only those go in the policy.
#[must_use]
pub fn signed(html: &str, mark: &str, headers: Vec<(String, String)>) -> (Info, String) {
    let attribute = format!(" nonce=\"{mark}\"");
    let mut info = Info { headers, ..Info::default() };
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(&attribute) {
        out.push_str(&rest[..at]);
        // What is left of the tag, whose start is in `out`.
        rest = &rest[at + attribute.len()..];
        let start = out.rfind('<').unwrap_or(out.len());
        let end = end_of_tag(rest);
        out.push_str(&rest[..end]);
        rest = &rest[end..];
        let tag = &out[start..];
        let is_script = tag.starts_with("<script");
        if !is_script && !tag.starts_with("<style") {
            continue;
        }
        let length = rest.find(if is_script { "</script" } else { "</style" }).unwrap_or(rest.len());
        let source = match source_of(tag) {
            Some(address) if is_script => address,
            _ => format!("'sha256-{}'", base64(HashAlgorithm::Sha256.hash(&rest.as_bytes()[..length]).as_ref())),
        };
        let sources = if is_script { &mut info.scripts } else { &mut info.styles };
        if !sources.contains(&source) {
            sources.push(source);
        }
        out.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    out.push_str(rest);
    info.tag = hex(&rt_blake3::hash(out.as_bytes())[..TAG]);
    (info, out)
}

/// Where the tag whose attributes `rest` goes on with ends, after its `>`.
fn end_of_tag(rest: &str) -> usize {
    let mut is_quoted = false;
    let end = rest.bytes().position(|byte| {
        is_quoted ^= byte == b'"';
        byte == b'>' && !is_quoted
    });
    end.map_or(rest.len(), |end| end + 1)
}

/// The source of the policy for the address of the script `tag`; nothing for one with its code inside. A source has no
/// query, and its commas and semicolons are encoded (CSP, section 2.3.1).
fn source_of(tag: &str) -> Option<String> {
    let (_, rest) = tag.split_once(" src=\"")?;
    let address = rest.split(['"', '?', '#']).next().unwrap_or_default();
    // One of the site itself is in the policy already.
    let is_outside = address.starts_with("https://") || address.starts_with("http://");
    Some(if is_outside { address.replace(',', "%2C").replace(';', "%3B") } else { "'self'".to_owned() })
}
