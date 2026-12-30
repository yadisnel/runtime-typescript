//! The bodies of the requests that come in a coding of HTTP (033 FR-016), whose bytes never pass a limit.

use rt_brotli::BrotliError;
use rt_compress::{Error, zstd};
use rt_deflate::InflateError;
use rt_deflate::gzip::{GzipDecoder, GzipError};

/// The status of the answer to a body that is not of its coding.
const BAD_REQUEST: u16 = 400;
/// That of one with more bytes than the program takes.
const CONTENT_TOO_LARGE: u16 = 413;

/// The bytes of `body`, which is in the coding `name`: up to `limit` of them.
///
/// # Errors
///
/// The status of the answer to a body that has more, or that is not of its coding.
pub fn decoded(name: &str, body: &[u8], limit: usize) -> Result<Vec<u8>, u16> {
    let most = u64::try_from(limit).unwrap_or(u64::MAX);
    let status = |is_longer| if is_longer { CONTENT_TOO_LARGE } else { BAD_REQUEST };
    match name {
        "br" => rt_brotli::decompress(body, most).map_err(|error| status(error == BrotliError::TooLarge)),
        "gzip" => gunzip(body, most).map_err(|error| status(error == GzipError::Inflate(InflateError::TooLarge))),
        "zstd" => zstd::decompress(body, limit).map_err(|error| status(error == Error::TooLarge)),
        _ => Err(BAD_REQUEST),
    }
}

fn gunzip(body: &[u8], limit: u64) -> Result<Vec<u8>, GzipError> {
    let (mut decoder, mut out) = (GzipDecoder::with_limit(limit), Vec::new());
    decoder.feed(body, &mut out)?;
    if decoder.at_member_boundary() { Ok(out) } else { Err(GzipError::Truncated) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compress::{After, begin, feed};

    const CODINGS: [&str; 3] = ["br", "gzip", "zstd"];

    fn encoded(name: &str, bytes: &[u8]) -> Vec<u8> {
        feed(begin(name, 6).expect("a coding"), bytes, After::End)
    }

    #[test]
    fn a_body_has_up_to_its_limit() {
        let plain = b"some text ".repeat(100_000);
        for name in CODINGS {
            let body = encoded(name, &plain);
            assert!(body.len() < plain.len() / 50, "{name}");
            assert_eq!(decoded(name, &body, plain.len()).as_deref(), Ok(plain.as_slice()), "{name}");
            assert_eq!(decoded(name, &body, plain.len() - 1), Err(413), "{name}");
            assert_eq!(decoded(name, &encoded(name, b""), 0), Ok(Vec::new()), "{name}");
        }
    }

    #[test]
    fn gzip_has_members_whose_limit_is_the_same_one() {
        let body = [encoded("gzip", b"one "), encoded("gzip", b"two")].concat();
        assert_eq!(decoded("gzip", &body, 7).as_deref(), Ok(b"one two".as_slice()));
        assert_eq!(decoded("gzip", &body, 6), Err(413));
    }

    #[test]
    fn what_is_not_of_its_coding_is_a_bad_request() {
        for name in CODINGS {
            let body = encoded(name, &b"some text ".repeat(9));
            assert_eq!(decoded(name, &body[..body.len() - 1], 1_000), Err(400), "{name}");
            assert_eq!(decoded(name, b"\x91 no coding", 1_000), Err(400), "{name}");
        }
        assert_eq!(decoded("deflate", b"", 1_000), Err(400));
    }
}
