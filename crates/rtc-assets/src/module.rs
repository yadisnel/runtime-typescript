//! The module that an import of an asset gives (045 `contracts/api-assets.md`), as TypeScript: the checker and the code
//! generator treat it as one more module of the program.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::font::Face;
use crate::image::{Format, Picture};

/// What an asset is, by the end of its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An image.
    Image,
    /// A style sheet whose classes have names of its own: `*.module.css`.
    Classes,
    /// A style sheet of the whole page.
    Sheet,
    /// A font.
    Font,
    /// Any other file.
    File,
}

const IMAGES: [&str; 7] = [".png", ".jpg", ".jpeg", ".webp", ".avif", ".gif", ".svg"];
const FONTS: [&str; 4] = [".woff2", ".woff", ".ttf", ".otf"];

/// What the asset `path` is.
#[must_use]
pub fn kind(path: &str) -> Kind {
    let path = path.to_ascii_lowercase();
    let ends = |list: &[&str]| list.iter().any(|end| path.ends_with(end));
    if ends(&IMAGES) {
        Kind::Image
    } else if ends(&FONTS) {
        Kind::Font
    } else if ends(&[".module.css"]) {
        Kind::Classes
    } else if ends(&[".css"]) {
        Kind::Sheet
    } else {
        Kind::File
    }
}

/// An image as its module says it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageFacts {
    /// The address of the file of the project.
    pub url: String,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The placeholder, as a `data:` address.
    pub blur: Option<String>,
    /// The type of the file.
    pub media_type: String,
    /// The smaller files: the type, the width and the address of each one.
    pub sources: Vec<(&'static str, u32, String)>,
}

impl ImageFacts {
    /// Those of `picture`. `address` gives the address of a name.
    pub fn of(picture: &Picture<'_>, address: impl Fn(&str) -> String) -> Self {
        let source = |format: Format| match format {
            Format::Avif => "image/avif",
            Format::Webp => "image/webp",
        };
        let sources = picture.variants.iter();
        Self {
            url: address(&picture.original.name),
            width: picture.width,
            height: picture.height,
            blur: picture.blur.clone(),
            media_type: picture.original.media_type.to_owned(),
            sources: sources.map(|one| (source(one.format), one.width, address(&one.name))).collect(),
        }
    }

    /// The module of the image.
    #[must_use]
    pub fn module(&self) -> String {
        let source = |(kind, width, url): &(&str, u32, String)| {
            format!("\n    {{ type: {}, width: {width}, url: {} }},", quoted(kind), quoted(url))
        };
        let sources: String = self.sources.iter().map(source).collect();
        let end = if sources.is_empty() { "" } else { "\n  " };
        format!(
            "interface Source {{\n  readonly type: string;\n  readonly width: i32;\n  readonly url: string;\n}}\n\n\
             interface Image {{\n  readonly url: string;\n  readonly width: i32;\n  readonly height: i32;\n  \
             readonly blur: string | null;\n  readonly type: string;\n  readonly sources: readonly Source[];\n}}\n\n\
             const image: Image = {{\n  url: {},\n  width: {},\n  height: {},\n  blur: {},\n  type: {},\n  \
             sources: [{sources}{end}],\n}};\n\nexport default image;\n",
            quoted(&self.url),
            self.width,
            self.height,
            self.blur.as_deref().map_or_else(|| "null".to_owned(), quoted),
            quoted(&self.media_type),
        )
    }
}

/// The module of a CSS module: the name in the pages of each class, by the one that the sheet has.
#[must_use]
pub fn classes(names: &BTreeMap<String, String>) -> String {
    let one = |(name, own): (&String, &String)| format!("\n  {}: {},", quoted(name), quoted(own));
    let names: String = names.iter().map(one).collect();
    let end = if names.is_empty() { "" } else { "\n" };
    format!("const styles = {{{names}{end}}};\n\nexport default styles;\n")
}

/// The module of a style sheet of the whole page, which gives nothing.
pub const SHEET: &str = "export {};\n";

/// The module of the font `face` that is served at `url`; `name` is its family when it does not say it.
#[must_use]
pub fn font(face: &Face, name: &str, url: &str) -> String {
    let family = quoted(face.family.as_deref().unwrap_or(name));
    let (url, weight, style) = (quoted(url), quoted(&face.weight), quoted(face.style));
    format!(
        "const font = {{\n  family: {family},\n  url: {url},\n  weight: {weight},\n  style: {style},\n}};\n\n\
         export default font;\n"
    )
}

/// The module of any other file, of the type `media_type`, that is served at `url`.
#[must_use]
pub fn file(url: &str, media_type: &str) -> String {
    let (url, media_type) = (quoted(url), quoted(media_type));
    format!("const file = {{ url: {url}, type: {media_type} }};\n\nexport default file;\n")
}

/// `text` as a string of TypeScript.
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            // The two ends of line that only JavaScript knows are escaped too.
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
