//! The bodies of `multipart/form-data` (021 FR-008, 033 FR-016; RFC 7578 and RFC 2046, section 5.1): their parts, which
//! are slices of the body, under the limits of the server.

/// The longest boundary (RFC 2046, section 5.1.1).
const MAX_BOUNDARY: usize = 70;
/// The bytes that the headers of a part may take.
const MAX_HEAD: usize = 8 << 10;
const NEW_LINE: &[u8] = b"\r\n";
const DASHES: &[u8] = b"--";

/// What a body may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The parts, files included.
    pub parts: usize,
    /// The parts with the name of a file.
    pub files: usize,
    /// The bytes of a part.
    pub part_bytes: usize,
}

/// Why a body was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// It does not have the form of a `multipart/form-data`: a 400.
    Malformed,
    /// It has more than [`Limits`] lets: a 413.
    TooLarge,
}

/// A field of the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part<'b> {
    /// The name of the field.
    pub name: String,
    /// The name of the file, when it is one.
    pub filename: Option<String>,
    /// The type that the part says that it has.
    pub content_type: Option<String>,
    /// The value.
    pub body: &'b [u8],
}

/// The boundary of a `Content-Type`; nothing for one that is not of a form with parts.
#[must_use]
pub fn boundary(content_type: &str) -> Option<String> {
    let (kind, parameters) = content_type.split_once(';')?;
    if !kind.trim().eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    let found = read_parameters(parameters.as_bytes())?.into_iter().find(|(name, _)| name == "boundary")?.1;
    let is_right = (1..=MAX_BOUNDARY).contains(&found.len())
        && found.iter().all(|&byte| byte.is_ascii_alphanumeric() || b"'()+_,-./:=? ".contains(&byte))
        && !found.ends_with(b" ");
    is_right.then(|| text(&found))
}

/// The parts of `body`, in order.
///
/// # Errors
///
/// [`Problem`] for the first thing that is wrong.
pub fn parse<'b>(body: &'b [u8], boundary: &str, limits: Limits) -> Result<Vec<Part<'b>>, Problem> {
    let delimiter = [NEW_LINE, DASHES, boundary.as_bytes()].concat();
    // The first boundary has no line before it.
    let mut rest = body.strip_prefix(&delimiter[NEW_LINE.len()..]).ok_or(Problem::Malformed)?;
    let (mut parts, mut files) = (Vec::new(), 0);
    loop {
        if let Some(after) = rest.strip_prefix(DASHES) {
            let is_end = after.is_empty() || after == NEW_LINE;
            return if is_end { Ok(parts) } else { Err(Problem::Malformed) };
        }
        let blank = rest.iter().take_while(|byte| b" \t".contains(byte)).count();
        rest = rest[blank..].strip_prefix(NEW_LINE).ok_or(Problem::Malformed)?;
        if parts.len() == limits.parts {
            return Err(Problem::TooLarge);
        }
        let (mut part, after) = head(rest)?;
        files += usize::from(part.filename.is_some());
        let end = find(after, &delimiter).ok_or(Problem::Malformed)?;
        if files > limits.files || end > limits.part_bytes {
            return Err(Problem::TooLarge);
        }
        part.body = &after[..end];
        rest = &after[end + delimiter.len()..];
        parts.push(part);
    }
}

/// A part with the headers that `text` starts with, and what is after them.
fn head(mut text: &[u8]) -> Result<(Part<'_>, &[u8]), Problem> {
    let (mut names, mut content_type, mut left) = (None, None, MAX_HEAD);
    loop {
        let end = find(&text[..text.len().min(left)], NEW_LINE).ok_or(Problem::Malformed)?;
        let line = &text[..end];
        text = &text[end + NEW_LINE.len()..];
        left -= end + NEW_LINE.len();
        if line.is_empty() {
            let (name, filename) = names.ok_or(Problem::Malformed)?;
            return Ok((Part { name, filename, content_type, body: &[] }, text));
        }
        let colon = line.iter().position(|&byte| byte == b':').ok_or(Problem::Malformed)?;
        let (header, value) = (&line[..colon], line[colon + 1..].trim_ascii());
        if header.eq_ignore_ascii_case(b"content-disposition") {
            names = Some(disposition(value).ok_or(Problem::Malformed)?);
        } else if header.eq_ignore_ascii_case(b"content-type") {
            content_type = Some(self::text(value));
        }
    }
}

/// The names of the field and of the file in `form-data; name="…"; filename="…"`.
fn disposition(value: &[u8]) -> Option<(String, Option<String>)> {
    let end = value.iter().position(|&byte| byte == b';')?;
    if !value[..end].trim_ascii().eq_ignore_ascii_case(b"form-data") {
        return None;
    }
    let (mut name, mut filename) = (None, None);
    for (key, value) in read_parameters(&value[end + 1..])? {
        match key.as_str() {
            "name" => name = Some(unescaped(&value)),
            "filename" => filename = Some(unescaped(&value)),
            _ => {}
        }
    }
    Some((name?, filename))
}

/// The parameters of a header, `name=value` or `name="value"`, with `;` between them.
fn read_parameters(mut text: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    loop {
        text = text.trim_ascii_start();
        if text.is_empty() {
            return Some(out);
        }
        let equals = text.iter().position(|&byte| byte == b'=')?;
        let name = self::text(text[..equals].trim_ascii()).to_ascii_lowercase();
        text = text[equals + 1..].trim_ascii_start();
        let value;
        (value, text) = if let Some(quoted) = text.strip_prefix(b"\"") {
            read_quoted(quoted)?
        } else {
            let end = text.iter().position(|&byte| byte == b';').unwrap_or(text.len());
            (text[..end].trim_ascii().to_vec(), &text[end..])
        };
        out.push((name, value));
        text = text.trim_ascii_start();
        if !text.is_empty() {
            text = text.strip_prefix(b";")?;
        }
    }
}

/// The value up to its closing quote, and what is after it. A backslash is only an escape before a quote: some clients
/// send the paths of Windows as they are.
fn read_quoted(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let mut value = Vec::new();
    let mut at = 0;
    loop {
        match text.get(at)? {
            b'"' => return Some((value, &text[at + 1..])),
            b'\\' if text.get(at + 1) == Some(&b'"') => {
                value.push(b'"');
                at += 2;
            }
            &byte => {
                value.push(byte);
                at += 1;
            }
        }
    }
}

/// A name with the three signs that a browser writes with `%` (HTML, "multipart/form-data encoding algorithm").
fn unescaped(value: &[u8]) -> String {
    text(value).replace("%0A", "\n").replace("%0D", "\r").replace("%22", "\"")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Where `wanted`, which starts with a carriage return, is in `text`.
fn find(text: &[u8], wanted: &[u8]) -> Option<usize> {
    let mut from = 0;
    loop {
        from += text[from..].iter().position(|&byte| byte == b'\r')?;
        if text[from..].starts_with(wanted) {
            return Some(from);
        }
        from += 1;
    }
}
