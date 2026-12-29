//! The lines that a person writes for a prompt.

use std::io::{self, BufRead};

/// The next line of `input` with its end, or an empty text at the end of the input. Bytes that are no UTF-8 are U+FFFD.
///
/// # Errors
///
/// The one of the read.
pub fn line(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = Vec::new();
    input.read_until(b'\n', &mut line)?;
    Ok(String::from_utf8_lossy(&line).into_owned())
}
