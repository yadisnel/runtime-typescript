//! The files that a program answers with: `ctx.file` opens one, which stays with its request, and the answer
//! names it with a header that no program can write.

use std::fs::{self, File};
use std::io::Read as _;
use std::os::unix::fs::FileExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_http_proto::server::Response;
use rt_std_fs::Error;

use crate::assets::FileBody;
use crate::date;
use crate::stored::{Selection, Stored, selection};

/// The header of the program that says the place of its body among what the request keeps.
const MARK: &str = ":body";
const OK: u16 = 200;
const NOT_MODIFIED: u16 = 304;
const INTERNAL_SERVER_ERROR: u16 = 500;
/// The headers that speak of the bytes of the file, besides those of `Content-*`.
const OF_THE_FILE: [&str; 4] = ["cache-control", "etag", "expires", "last-modified"];
/// `EISDIR` and `EINVAL`.
const IS_A_FOLDER: i32 = 21;
const INVALID: i32 = 22;
const NANOS_PER_SECOND: i128 = 1_000_000_000;
/// The bytes that a program reads at once.
const CHUNK: usize = 64 << 10;
/// The seconds after a change in which another one may leave the same date.
const RECENT: i64 = 2;

/// A file that is open for an answer.
#[derive(Debug)]
pub struct Opened {
    file: Arc<File>,
    /// Its bytes.
    pub length: u64,
    /// When it changed, in seconds from 1970.
    pub modified: i64,
    /// Its `ETag`.
    pub tag: String,
}

fn nanos(time: SystemTime) -> i128 {
    let of = |span: Duration| i128::try_from(span.as_nanos()).unwrap_or(i128::MAX);
    time.duration_since(UNIX_EPOCH).map_or_else(|before| -of(before.duration()), of)
}

/// The seconds from 1970 to `time`.
fn seconds(time: SystemTime) -> i64 {
    i64::try_from(nanos(time).div_euclid(NANOS_PER_SECOND)).unwrap_or(0)
}

/// Opens the file at `path`. It blocks.
///
/// # Errors
///
/// The error of the system; that of a folder when it is one, and that of a wrong argument for a pipe or a device.
pub fn open(path: &str) -> Result<Opened, Error> {
    let name = Path::new(path);
    // A pipe would wait for who writes in it, so nothing opens one.
    let kind = fs::metadata(name).map_err(Error::of("stat", name))?;
    if !kind.is_file() {
        return Err(Error::system(if kind.is_dir() { IS_A_FOLDER } else { INVALID }, "open", name));
    }
    let file = File::open(name).map_err(Error::of("open", name))?;
    let found = file.metadata().map_err(Error::of("fstat", name))?;
    let changed = found.modified().map_err(Error::of("fstat", name))?;
    let (length, modified) = (found.len(), seconds(changed));
    // Other bytes may still come with this same date, and a weak tag says so: nobody joins two parts by it.
    let weak = if seconds(SystemTime::now()) - modified < RECENT { "W/" } else { "" };
    let tag = format!("{weak}\"{:x}-{length:x}\"", nanos(changed));
    Ok(Opened { file: Arc::new(file), length, modified, tag })
}

impl Opened {
    /// What reads the bytes from `first` on, a chunk at most and none at the end, in a thread that may block.
    pub fn chunk(&self, first: u64) -> impl FnOnce() -> Result<Vec<u8>, Error> + Send + 'static {
        let file = Arc::clone(&self.file);
        move || {
            let mut bytes = vec![0; CHUNK];
            let count = file.read_at(&mut bytes, first).map_err(Error::of("pread", Path::new("")))?;
            bytes.truncate(count);
            Ok(bytes)
        }
    }

    /// Every byte. It blocks.
    ///
    /// # Errors
    ///
    /// The error of the system.
    pub fn all(&self) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        (&*self.file).read_to_end(&mut bytes).map_err(Error::of("read", Path::new("")))?;
        Ok(bytes)
    }
}

/// Takes from `response` the header that names a body, and gives the place that it says.
pub fn marked(response: &mut Response) -> Option<usize> {
    let at = response.headers.iter().position(|(name, _)| name == MARK)?;
    let (_, place) = response.headers.remove(at);
    // One that is no number is of no body.
    Some(place.parse().unwrap_or(usize::MAX))
}

/// What the client gets of `opened` in `response`, whose request had `method` and `headers`: the bytes of its body, or
/// nothing. An answer with another status than 200 has the whole file.
pub fn select(
    response: &mut Response,
    opened: Option<&Opened>,
    (method, headers): (&str, &[(String, String)]),
) -> Option<FileBody> {
    let Some(opened) = opened else {
        *response = Response::problem(INTERNAL_SERVER_ERROR);
        return None;
    };
    let body = |first, length| Some(FileBody { file: Arc::clone(&opened.file), first, length });
    if response.status != OK {
        return body(0, opened.length);
    }
    let now = seconds(SystemTime::now());
    // The program may have written another tag or another date.
    let own = |wanted: &str| response.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(wanted));
    let modified = own("last-modified").and_then(|(_, text)| date::read(text, now));
    let stored = Stored { length: opened.length, tag: own("etag").map_or("", |(_, tag)| tag), modified };
    let selection = selection(method, headers, stored, now);
    let range = selection.content_range(opened.length).map(|range| ("content-range".to_owned(), range));
    response.status = selection.status();
    let part = match selection {
        Selection::Whole => body(0, opened.length),
        Selection::Part(first, count) => body(first, count),
        Selection::Same | Selection::Changed | Selection::Outside => {
            without_body(response);
            None
        }
    };
    response.headers.push(("accept-ranges".to_owned(), "bytes".to_owned()));
    response.headers.extend(range);
    part
}

/// Leaves in `response` what is not of its body, and puts a problem in its place unless the client has the file already.
fn without_body(response: &mut Response) {
    let is_problem = response.status != NOT_MODIFIED;
    response.headers.retain(|(name, _)| {
        let name = name.to_ascii_lowercase();
        let is_of_body = name.starts_with("content-") && !name.starts_with("content-security-policy");
        // A cache would keep the problem for as long as the file.
        !(is_of_body || is_problem && OF_THE_FILE.contains(&&*name))
    });
    if is_problem {
        let Response { headers, body, .. } = Response::problem(response.status);
        response.headers.extend(headers);
        response.body = body;
    }
}
