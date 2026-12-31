//! Messages (RFC 5322) with their alternatives and their files (RFC 2045 and RFC 2046).

use std::fmt;

use rt_std_encoding::base64;
use rt_x509::time::civil_from_days;

use crate::address::Address;
use crate::header;

/// The longest line of an encoded text (RFC 2045, sections 6.7 and 6.8).
const LINE: usize = 76;
/// The longest name of a file, in bytes.
const LONGEST_FILE: usize = 255;
const DAY: i64 = 86_400;
const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The headers that the builder writes, in small letters. Those that start with `content-` are its own too.
const OWN: [&str; 11] = [
    "bcc",
    "cc",
    "date",
    "dkim-signature",
    "from",
    "message-id",
    "mime-version",
    "reply-to",
    "sender",
    "subject",
    "to",
];

/// Why there is no message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Nobody gets it.
    NoRecipient,
    /// A header with a control character, or with the name of one that the builder writes.
    Header(String),
    /// A file with a wrong name, type or identifier.
    Attachment(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoRecipient => f.write_str("the message has no recipient"),
            Error::Header(name) => write!(f, "the header {name:?} has a wrong name or value"),
            Error::Attachment(name) => write!(f, "the file {name:?} has a wrong name, type or identifier"),
        }
    }
}

impl std::error::Error for Error {}

/// A file of a message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attachment {
    /// Its name.
    pub filename: String,
    /// Its bytes.
    pub content: Vec<u8>,
    /// Its type, or `None` for `application/octet-stream`.
    pub content_type: Option<String>,
    /// The name that the HTML gives it after `cid:`, for a picture inside the text.
    pub cid: Option<String>,
}

/// A message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Who sends it.
    pub from: Address,
    /// Who gets it.
    pub to: Vec<Address>,
    /// Who gets a copy.
    pub cc: Vec<Address>,
    /// Who gets a copy without the others knowing.
    pub bcc: Vec<Address>,
    /// Who gets this one, when they are not all those of `to`, `cc` and `bcc`. The headers do not say it.
    pub recipients: Option<Vec<Address>>,
    /// Who gets the replies.
    pub reply_to: Option<Address>,
    /// The subject.
    pub subject: String,
    /// The text.
    pub text: Option<String>,
    /// The text in HTML.
    pub html: Option<String>,
    /// The files.
    pub attachments: Vec<Attachment>,
    /// More headers.
    pub headers: Vec<(String, String)>,
}

/// A message for a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The value of `Message-ID`, with its angles.
    pub id: String,
    /// The address of the sender.
    pub from: String,
    /// The addresses of all the recipients, each one once.
    pub recipients: Vec<String>,
    /// The headers and the content: lines of ASCII that end with `\r\n`.
    pub text: String,
}

/// A part of a message: its headers from `Content-Type` on, and its content.
struct Part {
    headers: String,
    body: String,
}

impl Message {
    /// Builds the message. `now` is in seconds since 1970 and `unique` is a random text of letters and digits.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn build(&self, now: i64, unique: &str) -> Result<Built, Error> {
        let recipients = self.envelope();
        if recipients.is_empty() {
            return Err(Error::NoRecipient);
        }
        let id = format!("<{unique}@{}>", self.from.domain());
        let mut out = String::new();
        let from = std::slice::from_ref(&self.from);
        for (name, list) in [("From", from), ("To", &self.to), ("Cc", &self.cc), ("Reply-To", self.reply_to.as_slice())]
        {
            if !list.is_empty() {
                write_header(name, header::addresses(list), &mut out)?;
            }
        }
        write_header("Subject", header::text(&self.subject), &mut out)?;
        header::write("Date", [date(now).as_str()], &mut out);
        header::write("Message-ID", [id.as_str()], &mut out);
        for (name, value) in &self.headers {
            let lower = name.to_ascii_lowercase();
            if !header::is_name(name) || OWN.contains(&lower.as_str()) || lower.starts_with("content-") {
                return Err(Error::Header(name.clone()));
            }
            write_header(name, header::text(value), &mut out)?;
        }
        out.push_str("MIME-Version: 1.0\r\n");
        let content = self.content(unique)?;
        let text = out + &content.headers + "\r\n" + &content.body;
        Ok(Built { id, from: self.from.email().to_owned(), recipients, text })
    }

    /// The addresses of those who get the message, each one once.
    fn envelope(&self) -> Vec<String> {
        let everybody = || [&self.to, &self.cc, &self.bcc].into_iter().flatten().collect();
        let wanted: Vec<&Address> = self.recipients.as_ref().map_or_else(everybody, |chosen| chosen.iter().collect());
        let mut found: Vec<&Address> = Vec::new();
        for address in wanted {
            if !found.iter().any(|known| known.is_same(address)) {
                found.push(address);
            }
        }
        found.into_iter().map(|address| address.email().to_owned()).collect()
    }

    /// The texts, with the pictures of the HTML around them and the other files around all.
    fn content(&self, unique: &str) -> Result<Part, Error> {
        let texts = [(&self.text, "plain"), (&self.html, "html")];
        let mut texts: Vec<Part> =
            texts.iter().filter_map(|(text, kind)| text.as_ref().map(|text| write_text(text, kind))).collect();
        if texts.is_empty() {
            texts.push(write_text("", "plain"));
        }
        let is_inline = |file: &&Attachment| file.cid.is_some() && self.html.is_some();
        let files = |wanted: bool| -> Result<Vec<Part>, Error> {
            self.attachments.iter().filter(|file| is_inline(file) == wanted).map(write_file).collect()
        };
        let mut part = multipart("alternative", texts, unique);
        for (kind, files) in [("related", files(true)?), ("mixed", files(false)?)] {
            part = multipart(kind, std::iter::once(part).chain(files).collect(), unique);
        }
        Ok(part)
    }
}

fn write_header(name: &str, words: Option<Vec<String>>, out: &mut String) -> Result<(), Error> {
    let words = words.ok_or_else(|| Error::Header(name.to_owned()))?;
    header::write(name, words.iter().map(String::as_str), out);
    Ok(())
}

/// The parts in one, or the only one.
fn multipart(kind: &str, mut parts: Vec<Part>, unique: &str) -> Part {
    if parts.len() == 1 {
        return parts.remove(0);
    }
    // `=_` is in no text of base64 nor of quoted-printable, and a text with it is never as it is.
    let boundary = format!("=_{kind}_{unique}");
    let mut headers = String::new();
    header::write(
        "Content-Type",
        [format!("multipart/{kind};").as_str(), &format!("boundary=\"{boundary}\"")],
        &mut headers,
    );
    let mut body = String::new();
    for part in parts {
        for piece in ["--", &boundary, "\r\n", &part.headers, "\r\n", &part.body, "\r\n"] {
            body.push_str(piece);
        }
    }
    for piece in ["--", &boundary, "--\r\n"] {
        body.push_str(piece);
    }
    Part { headers, body }
}

fn write_text(text: &str, kind: &str) -> Part {
    let mut lines: String = text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
    if !lines.is_empty() && !lines.ends_with("\r\n") {
        lines.push_str("\r\n");
    }
    let fits = |c: char| matches!(c, ' '..='~' | '\t' | '\r' | '\n');
    let is_line = |line: &str| line.len() <= LINE && !line.ends_with([' ', '\t']);
    let (encoding, body) = if lines.chars().all(fits) && !lines.contains("=_") && lines.split("\r\n").all(is_line) {
        ("7bit", lines)
    } else {
        let quoted = quoted_printable(&lines);
        let whole = base64_lines(lines.as_bytes());
        if quoted.len() > whole.len() { ("base64", whole) } else { ("quoted-printable", quoted) }
    };
    let headers = format!("Content-Type: text/{kind}; charset=utf-8\r\nContent-Transfer-Encoding: {encoding}\r\n");
    Part { headers, body }
}

fn write_file(file: &Attachment) -> Result<Part, Error> {
    let error = || Error::Attachment(file.filename.clone());
    let content_type = file.content_type.as_deref().unwrap_or("application/octet-stream");
    let is_name =
        !file.filename.is_empty() && file.filename.len() <= LONGEST_FILE && !file.filename.contains(char::is_control);
    if !is_name || !is_type(content_type) {
        return Err(error());
    }
    let mut headers = String::new();
    header::write("Content-Type", content_type.split(' '), &mut headers);
    header::write("Content-Transfer-Encoding", ["base64"], &mut headers);
    let kind = if file.cid.is_some() { "inline" } else { "attachment" };
    header::write(
        "Content-Disposition",
        header::disposition(kind, &file.filename).iter().map(String::as_str),
        &mut headers,
    );
    if let Some(cid) = &file.cid {
        if cid.is_empty()
            || cid.len() > LONGEST_FILE
            || !cid.bytes().all(|byte| byte.is_ascii_graphic() && !b"<>".contains(&byte))
        {
            return Err(error());
        }
        header::write("Content-ID", [format!("<{cid}>").as_str()], &mut headers);
    }
    Ok(Part { headers, body: base64_lines(&file.content) })
}

/// Whether `text` is a type and a subtype, with parameters or without them.
fn is_type(text: &str) -> bool {
    let (name, parameters) = text.split_once(';').unwrap_or((text, ""));
    let is_token = |token: &str| {
        !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&byte))
    };
    let is_printable = parameters.len() <= LONGEST_FILE && parameters.bytes().all(|byte| matches!(byte, b' '..=b'~'));
    is_printable && name.trim_end().split_once('/').is_some_and(|(kind, more)| is_token(kind) && is_token(more))
}

fn base64_lines(bytes: &[u8]) -> String {
    let text: String = base64::encode(bytes, false, true).into_iter().map(char::from).collect();
    let mut out = String::with_capacity(text.len() + text.len() / LINE * 2 + 2);
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let (line, after) = rest.split_at(rest.len().min(LINE));
        out.push_str(line);
        out.push_str("\r\n");
        rest = after;
    }
    out
}

/// The text of `lines`, which end with `\r\n`, in quoted-printable (RFC 2045, section 6.7).
fn quoted_printable(lines: &str) -> String {
    let mut out = String::with_capacity(lines.len() + lines.len() / 4);
    for line in lines.split_inclusive("\r\n") {
        let line = line.trim_end_matches("\r\n").as_bytes();
        let mut length = 0;
        for (at, byte) in line.iter().enumerate() {
            let is_last = at + 1 == line.len();
            let is_plain = matches!(byte, b'!'..=b'<' | b'>'..=b'~') || (matches!(byte, b' ' | b'\t') && !is_last);
            let piece = if is_plain { char::from(*byte).to_string() } else { format!("={byte:02X}") };
            // The last place of a line that goes on is for its `=`.
            if length + piece.len() > LINE - usize::from(!is_last) {
                out.push_str("=\r\n");
                length = 0;
            }
            length += piece.len();
            out.push_str(&piece);
        }
        out.push_str("\r\n");
    }
    out
}

/// A time as RFC 5322 writes it.
fn date(now: i64) -> String {
    let days = now.div_euclid(DAY);
    let seconds = now.rem_euclid(DAY);
    let weekday = usize::try_from(days.rem_euclid(7)).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    let month = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{}, {day} {month} {year:04} {hour:02}:{minute:02}:{second:02} +0000", DAYS[weekday])
}
