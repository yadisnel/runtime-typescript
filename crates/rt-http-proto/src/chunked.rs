//! The chunked transfer coding (RFC 9112, section 7.1).

use crate::fields::{is_text, parse_line};
use crate::http1::{CRLF, HttpError, Limits, malformed};
use crate::input::Input;

/// Where a chunked body is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Size,
    Data(usize),
    DataEnd,
    Trailers,
}

/// Reads one chunked body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chunked {
    place: Place,
    /// Bytes of the extensions of all the chunks, or of the trailers once the body ended.
    aside: usize,
}

/// The size a chunk line gives and the bytes of its extension.
fn parse_size(line: &[u8]) -> Result<(usize, usize), HttpError> {
    let digits = line.iter().take_while(|b| b.is_ascii_hexdigit()).count();
    let (size, extension) = line.split_at(digits);
    let blanks = extension.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    let ends = extension.get(blanks).is_none_or(|b| *b == b';');
    if size.is_empty() || !ends || !extension.iter().copied().all(is_text) {
        return Err(malformed("chunk size"));
    }
    let size = size.iter().try_fold(0usize, |n, d| {
        let digit = char::from(*d).to_digit(16)?;
        n.checked_mul(16)?.checked_add(usize::try_from(digit).ok()?)
    });
    Ok((size.unwrap_or(usize::MAX), extension.len()))
}

fn check_trailer(line: &[u8]) -> Result<(), HttpError> {
    let line = std::str::from_utf8(line).map_err(|_| malformed("trailer"))?;
    parse_line(line).map(|_| ()).map_err(malformed)
}

impl Chunked {
    /// Takes the chunks of `input` into `body`; whether the body ended. The trailers are checked and
    /// dropped.
    pub(crate) fn read(
        &mut self,
        input: &mut Input,
        body: &mut Vec<u8>,
        limits: Limits,
    ) -> Result<bool, HttpError> {
        loop {
            if let Place::Data(n) = self.place {
                let data = input.take(n);
                body.extend_from_slice(data);
                if data.len() < n {
                    self.place = Place::Data(n - data.len());
                    return Ok(false);
                }
                self.place = Place::DataEnd;
            }
            let end = input.until(CRLF);
            // The limit goes first, so that the answer does not depend on how the bytes come.
            if end.unwrap_or(input.rest().len()) > limits.max_head {
                return Err(HttpError::TooLarge("chunk line"));
            }
            let Some(end) = end else {
                return Ok(false);
            };
            let line = &input.take(end)[..end - CRLF.len()];
            match self.place {
                Place::DataEnd if line.is_empty() => self.place = Place::Size,
                Place::DataEnd => return Err(malformed("chunk end")),
                Place::Trailers if line.is_empty() => return Ok(true),
                Place::Trailers => {
                    self.set_aside(line.len(), "trailers", limits)?;
                    check_trailer(line)?;
                }
                Place::Size | Place::Data(_) => self.size(line, body.len(), limits)?,
            }
        }
    }

    /// Reads the line of a chunk after `len` bytes of the body.
    fn size(&mut self, line: &[u8], len: usize, limits: Limits) -> Result<(), HttpError> {
        let (n, extension) = parse_size(line)?;
        if len.saturating_add(n) > limits.max_body {
            // Who takes more goes on from here.
            self.place = Place::Data(n);
            return Err(HttpError::TooLarge("body"));
        }
        self.set_aside(extension, "chunk extensions", limits)?;
        self.place = Place::Data(n);
        if n == 0 {
            *self = Chunked { place: Place::Trailers, aside: 0 };
        }
        Ok(())
    }

    /// How many bytes of the chunk that is arriving are left.
    pub(crate) fn left(&self) -> usize {
        if let Place::Data(n) = self.place { n } else { 0 }
    }

    fn set_aside(
        &mut self,
        bytes: usize,
        what: &'static str,
        limits: Limits,
    ) -> Result<(), HttpError> {
        self.aside = self.aside.saturating_add(bytes);
        if self.aside > limits.max_head { Err(HttpError::TooLarge(what)) } else { Ok(()) }
    }
}
