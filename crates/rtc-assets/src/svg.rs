//! SVG images: their size, and the file without what only an editor reads.

/// The size of an image that says none, which is the one of CSS for a replaced element.
const DEFAULT: (u32, u32) = (300, 150);
/// The elements whose spaces are content.
const SPACED: [&str; 8] = ["text", "tspan", "textPath", "style", "script", "title", "desc", "foreignObject"];
/// The element for data about the image, which no browser shows.
const METADATA: &str = "metadata";
/// What starts a text without escapes.
const DATA: &str = "<![CDATA[";

/// An SVG that a program serves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Svg {
    /// The width in CSS pixels.
    pub width: u32,
    /// The height in CSS pixels.
    pub height: u32,
    /// The file.
    pub text: String,
}

/// Why a file is not an SVG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgError {
    /// It is not UTF-8.
    Encoding,
    /// It ends inside a tag, a comment or an element.
    Truncated,
    /// A tag closes an element that is not the open one, or its only outer element is not `<svg>`.
    Unbalanced,
    /// A tag has something that is not `name="value"`.
    Attribute,
    /// There is text before or after `<svg>`.
    Outside,
}

impl std::fmt::Display for SvgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Encoding => "the SVG is not in UTF-8",
            Self::Truncated => "the SVG ends before its last element does",
            Self::Unbalanced => "the elements of the SVG do not close in order",
            Self::Attribute => "a tag of the SVG has something that is not `name=\"value\"`",
            Self::Outside => "the SVG has text outside its `<svg>`",
        })
    }
}

impl std::error::Error for SvgError {}

/// Reads the SVG `file` and writes it without comments, `<metadata>` and the spaces between elements.
///
/// # Errors
///
/// What is wrong with the file.
pub fn svg(file: &[u8]) -> Result<Svg, SvgError> {
    let source = std::str::from_utf8(file).map_err(|_| SvgError::Encoding)?;
    let mut source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut writer = Writer::default();
    while !source.is_empty() {
        let (part, rest) = part(source)?;
        writer.add(part)?;
        source = rest;
    }
    if !writer.open.is_empty() {
        return Err(SvgError::Truncated);
    }
    let (width, height) = writer.size.ok_or(SvgError::Unbalanced)?;
    Ok(Svg { width, height, text: writer.text })
}

/// A piece of the file.
#[derive(Clone, Copy)]
enum Part<'a> {
    /// The text between two tags.
    Text(&'a str),
    /// What goes out as it is: a `CDATA` section, or a `DOCTYPE` with entities.
    Whole(&'a str),
    /// What goes away: a comment, a declaration.
    Nothing,
    /// `<name …>` or `<name …/>`, without its angles.
    Open(&'a str),
    /// `</name>`, only its name.
    Close(&'a str),
}

/// The first piece of `source`, and what comes after it.
fn part(source: &str) -> Result<(Part<'_>, &str), SvgError> {
    let until = |start: usize, end: &str| {
        let length = source[start..].find(end).ok_or(SvgError::Truncated)? + start + end.len();
        Ok(source.split_at(length))
    };
    if source.starts_with("<!--") {
        return until(4, "-->").map(|(_, rest)| (Part::Nothing, rest));
    }
    if source.starts_with(DATA) {
        return until(DATA.len(), "]]>").map(|(whole, rest)| (Part::Whole(whole), rest));
    }
    if source.starts_with("<?") {
        return until(2, "?>").map(|(_, rest)| (Part::Nothing, rest));
    }
    if source.starts_with("<!") {
        let has_entities = source.find('[').is_some_and(|at| source.find('>').is_none_or(|end| at < end));
        // Between its `]` and its `>` there may be spaces.
        let close = |at: usize| source[at + 1..].trim_ascii_start().starts_with('>');
        let list = source.match_indices(']').map(|(at, _)| at).find(|at| close(*at));
        let start = if has_entities { list.ok_or(SvgError::Truncated)? } else { 2 };
        let (whole, rest) = until(start, ">")?;
        return Ok((if has_entities { Part::Whole(whole) } else { Part::Nothing }, rest));
    }
    if let Some(name) = source.strip_prefix("</") {
        let end = name.find('>').ok_or(SvgError::Truncated)?;
        return Ok((Part::Close(name[..end].trim_end()), &name[end + 1..]));
    }
    if let Some(tag) = source.strip_prefix('<') {
        let end = tag_end(tag).ok_or(SvgError::Truncated)?;
        return Ok((Part::Open(&tag[..end]), &tag[end + 1..]));
    }
    let (text, rest) = source.split_at(source.find('<').unwrap_or(source.len()));
    Ok((Part::Text(text), rest))
}

/// Where the `>` of a tag is, which is not one inside a value.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    tag.char_indices().find_map(|(at, c)| {
        match (quote, c) {
            (None, '>') => return Some(at),
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if open == c => quote = None,
            _ => {}
        }
        None
    })
}

#[derive(Default)]
struct Writer<'a> {
    text: String,
    /// The elements that are open.
    open: Vec<&'a str>,
    /// How many of the open ones are `<metadata>` or inside it.
    left_out: usize,
    size: Option<(u32, u32)>,
}

impl<'a> Writer<'a> {
    fn add(&mut self, part: Part<'a>) -> Result<(), SvgError> {
        match part {
            Part::Nothing => {}
            Part::Whole(text) if self.open.is_empty() && text.starts_with(DATA) => return Err(SvgError::Outside),
            Part::Whole(text) => self.push(&[text]),
            Part::Text(text) if self.open.is_empty() && !text.trim().is_empty() => return Err(SvgError::Outside),
            Part::Text(text) if self.open.iter().any(|name| SPACED.contains(name)) => self.push(&[text]),
            Part::Text(text) => self.push(&[text.trim()]),
            Part::Open(tag) => self.start(tag)?,
            Part::Close(name) => {
                if self.open.pop() != Some(name) {
                    return Err(SvgError::Unbalanced);
                }
                self.push(&["</", name, ">"]);
                self.left_out = self.left_out.saturating_sub(1);
            }
        }
        Ok(())
    }

    fn start(&mut self, tag: &'a str) -> Result<(), SvgError> {
        let (tag, is_empty) = tag.strip_suffix('/').map_or((tag, false), |tag| (tag, true));
        let name = tag.split(|c: char| c.is_ascii_whitespace()).next().unwrap_or_default();
        let attributes = attributes(&tag[name.len()..]).filter(|_| is_name(name)).ok_or(SvgError::Attribute)?;
        if self.open.is_empty() {
            if self.size.is_some() || name.rsplit(':').next() != Some("svg") {
                return Err(SvgError::Unbalanced);
            }
            self.size = Some(size(&attributes));
        }
        let is_left_out = self.left_out > 0 || name == METADATA;
        if is_left_out && !is_empty {
            self.left_out += 1;
        }
        if !is_empty {
            self.open.push(name);
        }
        if is_left_out {
            return Ok(());
        }
        self.push(&["<", name]);
        for (key, value) in attributes {
            self.push(&[" ", key, "=", value]);
        }
        self.push(&[if is_empty { "/>" } else { ">" }]);
        Ok(())
    }

    fn push(&mut self, texts: &[&str]) {
        if self.left_out == 0 {
            self.text.extend(texts.iter().copied());
        }
    }
}

/// Whether `text` is a name of XML.
fn is_name(text: &str) -> bool {
    let starts = |c: char| c.is_alphabetic() || matches!(c, '_' | ':');
    text.starts_with(starts) && text.chars().all(|c| starts(c) || c.is_numeric() || matches!(c, '-' | '.' | '\u{b7}'))
}

/// The names of the attributes of a tag, and their values with their quotes; nothing when it has something else.
fn attributes(mut text: &str) -> Option<Vec<(&str, &str)>> {
    let mut out = Vec::new();
    while !text.trim_ascii().is_empty() {
        let (name, rest) = text.strip_prefix(|c: char| c.is_ascii_whitespace())?.split_once('=')?;
        let rest = rest.trim_ascii_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, after) = rest.split_at(rest[1..].find(quote)? + 2);
        let name = name.trim_ascii();
        if !is_name(name) || value.contains('<') {
            return None;
        }
        out.push((name, value));
        text = after;
    }
    Some(out)
}

/// The size of an image with these attributes in its `<svg>`. What it lacks comes from the shape of its `viewBox`.
fn size(attributes: &[(&str, &str)]) -> (u32, u32) {
    let value = |name: &str| {
        let (_, quoted) = attributes.iter().find(|(key, _)| *key == name)?;
        Some(quoted[1..quoted.len() - 1].trim())
    };
    let side = |name: &str| value(name).and_then(pixels);
    let shape = value("viewBox").and_then(|text| {
        let numbers: Vec<f64> =
            text.split([' ', ',', '\n', '\t', '\r']).filter(|part| !part.is_empty()).flat_map(str::parse).collect();
        let &[_, _, width, height] = numbers.as_slice() else { return None };
        (width.is_normal() && height.is_normal() && width > 0.0 && height > 0.0).then_some((width, height))
    });
    let (width, height) = match (side("width"), side("height"), shape) {
        (Some(width), Some(height), _) => (width, height),
        (Some(width), None, Some(shape)) => (width, width * shape.1 / shape.0),
        (None, Some(height), Some(shape)) => (height * shape.0 / shape.1, height),
        (None, None, Some(shape)) => shape,
        (width, height, None) => (width.unwrap_or(f64::from(DEFAULT.0)), height.unwrap_or(f64::from(DEFAULT.1))),
    };
    (whole(width), whole(height))
}

/// A length in CSS pixels, or nothing when it depends on the page, as `50%` and `2em` do.
fn pixels(length: &str) -> Option<f64> {
    const UNITS: [(&str, f64); 7] = [
        ("px", 1.0),
        ("pt", 96.0 / 72.0),
        ("pc", 16.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("", 1.0),
    ];
    let (number, factor) = UNITS.iter().find_map(|(unit, factor)| Some((length.strip_suffix(unit)?, factor)))?;
    number.trim_end().parse::<f64>().ok().filter(|value| value.is_finite() && *value > 0.0).map(|value| value * factor)
}

/// The nearest integer from 1, as `width` and `height` of an `<img>` are.
fn whole(value: f64) -> u32 {
    format!("{:.0}", value.clamp(1.0, f64::from(u16::MAX))).parse().unwrap_or(1)
}
