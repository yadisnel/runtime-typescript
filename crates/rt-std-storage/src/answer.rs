//! What a server of S3 answers.

use std::fmt;

use rt_std_net::NetError;
use rt_x509::time::days_from_civil;

use crate::xml::{Element, parse};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const METADATA: &str = "x-amz-meta-";

/// The errors of a connection that will be the same the next time.
const LASTING: [&str; 5] =
    ["ERR_TLS_CERT", "ERR_TLS_CONFIG", "ERR_TLS_HANDSHAKE", "ERR_DESTINATION_BLOCKED", "ENOTFOUND"];

/// An error of the server, or of the way to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal {
    /// The status of the answer, or 0 when there was none.
    pub status: u16,
    /// The name of the error, such as `NoSuchKey`, or nothing.
    pub code: String,
    /// The text for a person.
    pub message: String,
}

impl Refusal {
    /// Reads the answer to a request that failed. A server on the way can send a page in place of the XML of S3, and the
    /// answer to a `HEAD` has no body.
    #[must_use]
    pub fn read(status: u16, body: &[u8]) -> Self {
        let error =
            std::str::from_utf8(body).ok().and_then(parse).filter(|root| root.name == "Error").unwrap_or_default();
        Self { status, code: error.value("Code").to_owned(), message: error.value("Message").to_owned() }
    }

    /// A request that had no answer.
    #[must_use]
    pub fn lost(error: &NetError) -> Self {
        Self { status: 0, code: error.code.to_owned(), message: error.message.clone() }
    }

    /// Whether the same request can work later.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        if self.status == 0 {
            return !LASTING.contains(&self.code.as_str());
        }
        // The 200 is that of an upload that failed after its answer started.
        let is_named = matches!(
            self.code.as_str(),
            "InternalError" | "SlowDown" | "ServiceUnavailable" | "RequestTimeout" | "OperationAborted" | "Throttling"
        );
        is_named || matches!(self.status, 408 | 429 | 500 | 502 | 503 | 504)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.status == 0 {
            return write!(f, "the storage did not answer: {}", self.message);
        }
        write!(f, "the storage answered {}", self.status)?;
        for text in [&self.code, &self.message] {
            if !text.is_empty() {
                write!(f, ": {text}")?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for Refusal {}

/// What is known of an object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    /// Its key.
    pub key: String,
    /// Its bytes: those of the whole object, also when only a part of it came.
    pub size: u64,
    /// Its tag, without quotes.
    pub etag: String,
    /// When it changed, in seconds since 1970.
    pub last_modified: Option<i64>,
    /// Its type. A list does not have it.
    pub content_type: Option<String>,
    /// For how long others may keep it. A list does not have it.
    pub cache_control: Option<String>,
    /// The data of the program. A list does not have it.
    pub metadata: Vec<(String, String)>,
}

/// A page of a list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The objects.
    pub objects: Vec<Info>,
    /// What the keys have before the delimiter, when there is one.
    pub prefixes: Vec<String>,
    /// The token of the next page.
    pub next: Option<String>,
}

pub(crate) fn unquote(etag: &str) -> String {
    etag.trim_matches('"').to_owned()
}

impl Info {
    /// Reads the headers of an object, with their names in any letters.
    #[must_use]
    pub fn read<'a>(key: &str, headers: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut info = Self { key: key.to_owned(), ..Self::default() };
        let mut whole = None;
        for (name, value) in headers {
            let name = name.to_ascii_lowercase();
            match name.as_str() {
                "content-length" => info.size = value.parse().unwrap_or(0),
                "content-range" => whole = value.rsplit_once('/').and_then(|(_, size)| size.parse().ok()),
                "etag" => info.etag = unquote(value),
                "last-modified" => info.last_modified = http_date(value),
                "content-type" => info.content_type = Some(value.to_owned()),
                "cache-control" => info.cache_control = Some(value.to_owned()),
                _ => info.metadata.extend(name.strip_prefix(METADATA).map(|name| (name.to_owned(), value.to_owned()))),
            }
        }
        info.size = whole.unwrap_or(info.size);
        info
    }
}

/// The document of an answer whose status is good. One can have an error inside: S3 answers 200 before a long work ends.
fn document(body: &[u8], name: &str) -> Result<Element, Refusal> {
    match std::str::from_utf8(body).ok().and_then(parse) {
        Some(root) if root.name == name => Ok(root),
        Some(root) if root.name == "Error" => Err(Refusal::read(200, body)),
        _ => Err(Refusal { status: 200, code: String::new(), message: "an answer that is not of S3".to_owned() }),
    }
}

impl Listing {
    /// Reads a page.
    ///
    /// # Errors
    ///
    /// The error that came in place of it.
    pub fn read(body: &[u8]) -> Result<Self, Refusal> {
        let root = document(body, "ListBucketResult")?;
        // Without this word the server did not follow `encoding-type`, and the keys are as they are.
        let is_encoded = root.value("EncodingType") == "url";
        let key = |text: &str| if is_encoded { decode(text) } else { text.to_owned() };
        let object = |element: &Element| Info {
            key: key(element.value("Key")),
            size: element.value("Size").parse().unwrap_or(0),
            etag: unquote(element.value("ETag")),
            last_modified: iso_date(element.value("LastModified")),
            ..Info::default()
        };
        let next = root.value("NextContinuationToken");
        let has_more = root.value("IsTruncated") == "true";
        if has_more && next.is_empty() {
            // Whoever reads the list would take these keys for all of them.
            let message = "a page of a list that does not say where the next one starts".to_owned();
            return Err(Refusal { status: 200, code: String::new(), message });
        }
        Ok(Self {
            objects: root.all("Contents").map(object).collect(),
            prefixes: root.all("CommonPrefixes").map(|element| key(element.value("Prefix"))).collect(),
            next: has_more.then(|| next.to_owned()),
        })
    }
}

/// The keys that were not deleted, with the error of each one.
///
/// # Errors
///
/// The error of the whole request.
pub fn read_deleted(body: &[u8]) -> Result<Vec<(String, Refusal)>, Refusal> {
    let root = document(body, "DeleteResult")?;
    let refusal = |error: &Element| Refusal {
        status: 200,
        code: error.value("Code").to_owned(),
        message: error.value("Message").to_owned(),
    };
    Ok(root.all("Error").map(|error| (error.value("Key").to_owned(), refusal(error))).collect())
}

/// The identifier of an upload that started.
///
/// # Errors
///
/// The error that came in place of it.
pub fn read_upload(body: &[u8]) -> Result<String, Refusal> {
    match document(body, "InitiateMultipartUploadResult")?.value("UploadId") {
        "" => Err(Refusal { status: 200, code: String::new(), message: "an upload without an identifier".to_owned() }),
        id => Ok(id.to_owned()),
    }
}

/// The tag of the object after an upload in parts.
///
/// # Errors
///
/// The error that came in place of it.
pub fn read_completed(body: &[u8]) -> Result<String, Refusal> {
    Ok(unquote(document(body, "CompleteMultipartUploadResult")?.value("ETag")))
}

/// The tag of a copy.
///
/// # Errors
///
/// The error that came in place of it.
pub fn read_copied(body: &[u8]) -> Result<String, Refusal> {
    Ok(unquote(document(body, "CopyObjectResult")?.value("ETag")))
}

/// A key of a list: `%` with two digits for a byte, and `+` for a space.
fn decode(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let digit = |at: usize| after.get(at).and_then(|byte| char::from(*byte).to_digit(16));
        let coded = if byte == b'%' { digit(0).zip(digit(1)) } else { None };
        rest = after;
        if let Some((high, low)) = coded {
            out.push(u8::try_from(high * 16 + low).unwrap_or(0));
            rest = &after[2..];
        } else {
            out.push(if byte == b'+' { b' ' } else { byte });
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The seconds of a date and a time in UTC.
fn seconds(year: &str, month: usize, day: &str, time: &str) -> Option<i64> {
    let number = |text: &str, most: i64| {
        let value: i64 = text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())??;
        (value <= most).then_some(value)
    };
    let mut parts = time.split(':');
    let (hour, minute, second) = (parts.next()?, parts.next()?, parts.next()?);
    let days = days_from_civil(number(year, 9999)?, i64::try_from(month).ok()?, number(day, 31)?);
    Some(days * 86_400 + number(hour, 23)? * 3600 + number(minute, 59)? * 60 + number(second, 60)?)
}

/// `Wed, 12 Oct 2009 17:50:00 GMT`.
fn http_date(text: &str) -> Option<i64> {
    let mut words = text.split_once(", ")?.1.split(' ');
    let (day, month, year, time) = (words.next()?, words.next()?, words.next()?, words.next()?);
    seconds(year, MONTHS.iter().position(|known| *known == month)? + 1, day, time)
}

/// `2009-10-12T17:50:30.000Z`.
pub(crate) fn iso_date(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let month = month.parse().ok().filter(|month| (1..=12).contains(month))?;
    seconds(year, month, day, time.split('.').next()?)
}
