//! Where each file goes (045 FR-008) and the bytes of `.rt_assets`, which `rt_std_assets::embedded` reads.

use rt_std_assets::embedded::{ENTRY, HAS_BROTLI, HAS_GZIP, HEADER, MAGIC, ON_DISK, VERSION};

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
    let mut sorted: Vec<&Output> = outputs.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    sorted.dedup_by(|a, b| a.name == b.name);
    let mut writer = Writer { index: Vec::new(), content: Vec::new(), start: HEADER + sorted.len() * ENTRY };
    for output in &sorted {
        writer.entry(output, embed.holds(output))?;
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(number(sorted.len())?);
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
    fn entry(&mut self, output: &Output, is_held: bool) -> Result<(), TooLarge> {
        self.held(output.name.as_bytes())?;
        self.held(output.media_type.as_bytes())?;
        for bytes in [Some(&output.plain), output.gzip.as_ref(), output.brotli.as_ref()] {
            let bytes = bytes.map(Vec::as_slice).unwrap_or_default();
            if is_held {
                self.held(bytes)?;
            } else {
                self.index.extend(number(0)?);
                self.index.extend(number(bytes.len())?);
            }
        }
        let flag = |is_set: bool, flag: u32| if is_set { flag } else { 0 };
        let flags =
            flag(!is_held, ON_DISK) | flag(output.gzip.is_some(), HAS_GZIP) | flag(output.brotli.is_some(), HAS_BROTLI);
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
