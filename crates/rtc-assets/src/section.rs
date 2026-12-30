//! Where each file goes, the pages that the build made and the bytes of `.rt_assets`, which
//! `rt_std_assets::embedded` reads.

use std::collections::BTreeMap;

use rt_std_assets::embedded::{ENTRY, HAS_BROTLI, HAS_GZIP, HEADER, MAGIC, ON_DISK, VERSION};
use rt_std_assets::pages::Page;

use crate::output::Output;

/// Which files the executable has (`build.embed` and `build.inline_max`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embed {
    /// Those of at most so many bytes.
    UpTo(usize),
    /// All of them.
    All,
    /// None of them.
    None,
}

impl Embed {
    /// Whether the executable has `output`.
    #[must_use]
    pub fn holds(self, output: &Output) -> bool {
        match self {
            Self::UpTo(most) => output.plain.len() <= most,
            Self::All => true,
            Self::None => false,
        }
    }
}

/// The assets go over the 4 GiB that a section can have (`build::assets-too-large`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge;

/// The bytes of `.rt_assets` with `outputs`, two of which with the same name are the same file.
///
/// # Errors
///
/// [`TooLarge`] when they do not fit.
pub fn section(outputs: &[Output], embed: Embed) -> Result<Vec<u8>, TooLarge> {
    written(outputs.iter().map(|output| Entry::of_output(output, embed)).collect())
}

/// The bytes of `.rt_pages` with `pages`, each one after its path. The last one of a path counts.
///
/// # Errors
///
/// [`TooLarge`] when they do not fit.
pub fn pages(pages: &BTreeMap<String, Page>) -> Result<Vec<u8>, TooLarge> {
    written(pages.iter().map(|(name, page)| Entry::of_page(name, page)).collect())
}

/// What the index has of a file.
struct Entry<'a> {
    name: &'a str,
    media_type: String,
    /// Its bytes, and those of its forms in gzip and in brotli.
    forms: [Option<&'a [u8]>; 3],
    /// Whether they are in the section.
    is_held: bool,
}

impl<'a> Entry<'a> {
    fn of_output(output: &'a Output, embed: Embed) -> Self {
        let Output { name, media_type, plain, gzip, brotli } = output;
        let forms = [Some(plain.as_slice()), gzip.as_deref(), brotli.as_deref()];
        Self { name, media_type: (*media_type).to_owned(), forms, is_held: embed.holds(output) }
    }

    fn of_page(name: &'a str, page: &'a Page) -> Self {
        let forms = [Some(&*page.plain), page.gzip.as_deref(), page.brotli.as_deref()];
        Self { name, media_type: page.info.written(), forms, is_held: true }
    }
}

fn written(mut entries: Vec<Entry<'_>>) -> Result<Vec<u8>, TooLarge> {
    entries.sort_by_key(|entry| entry.name);
    entries.dedup_by_key(|entry| entry.name);
    let mut writer = Writer { index: Vec::new(), content: Vec::new(), start: HEADER + entries.len() * ENTRY };
    for entry in &entries {
        writer.entry(entry)?;
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(number(entries.len())?);
    out.append(&mut writer.index);
    out.append(&mut writer.content);
    Ok(out)
}

/// The files that go to `dist/<app>.assets/`: each variant is a file of its own, with `.gz` or `.br` after the name.
#[must_use]
pub fn beside(outputs: &[Output], embed: Embed) -> Vec<(String, &[u8])> {
    let on_disk = outputs.iter().filter(|output| !embed.holds(output));
    on_disk
        .flat_map(|output| {
            let variant =
                |bytes: &'_ Option<Vec<u8>>, end: &str| bytes.is_some().then(|| format!("{}{end}", output.name));
            let plain = Some((output.name.clone(), output.plain.as_slice()));
            let gzip = variant(&output.gzip, ".gz").zip(output.gzip.as_deref());
            let brotli = variant(&output.brotli, ".br").zip(output.brotli.as_deref());
            [plain, gzip, brotli].into_iter().flatten()
        })
        .collect()
}

struct Writer {
    index: Vec<u8>,
    content: Vec<u8>,
    /// Where the content begins in the section.
    start: usize,
}

impl Writer {
    fn entry(&mut self, Entry { name, media_type, forms, is_held }: &Entry<'_>) -> Result<(), TooLarge> {
        self.held(name.as_bytes())?;
        self.held(media_type.as_bytes())?;
        for bytes in forms.map(Option::unwrap_or_default) {
            if *is_held {
                self.held(bytes)?;
            } else {
                self.index.extend(number(0)?);
                self.index.extend(number(bytes.len())?);
            }
        }
        let flag = |is_set: bool, flag: u32| if is_set { flag } else { 0 };
        let [_, gzip, brotli] = forms;
        let flags = flag(!is_held, ON_DISK) | flag(gzip.is_some(), HAS_GZIP) | flag(brotli.is_some(), HAS_BROTLI);
        self.index.extend(flags.to_le_bytes());
        Ok(())
    }

    /// Adds `bytes` to the content, and their range to the index.
    fn held(&mut self, bytes: &[u8]) -> Result<(), TooLarge> {
        let place = self.start + self.content.len();
        // The end has to fit too.
        number(place + bytes.len())?;
        self.index.extend(number(place)?);
        self.index.extend(number(bytes.len())?);
        self.content.extend(bytes);
        Ok(())
    }
}

fn number(value: usize) -> Result<[u8; 4], TooLarge> {
    u32::try_from(value).map(u32::to_le_bytes).map_err(|_| TooLarge)
}
