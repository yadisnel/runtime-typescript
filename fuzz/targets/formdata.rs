//! crates: rt-std-web
//! What `formData()` reads of a body (021 FR-008). The first line is the `Content-Type` and the rest the body. Every part
//! is inside the body and in its order, and a form of names and values is the same once it is written.

use rt_std_web::multipart::{Limits, boundary, parse};
use rt_std_web::url::{form_pairs, form_text};

const WHOLE: Limits = Limits { parts: usize::MAX, files: usize::MAX, part_bytes: usize::MAX };

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let end = data.iter().position(|byte| *byte == b'\n').unwrap_or(data.len());
    let body = data.get(end + 1..).unwrap_or_default();
    let kind = String::from_utf8_lossy(&data[..end]);
    if let Some(boundary) = boundary(&kind)
        && let Ok(parts) = parse(body, &boundary, WHOLE)
    {
        let mut at = body.as_ptr().addr();
        for part in parts {
            assert!(at <= part.body.as_ptr().addr(), "{kind:?}");
            at = part.body.as_ptr().addr() + part.body.len();
        }
        assert!(at <= body.as_ptr().addr() + body.len());
    }
    let pairs = form_pairs(&String::from_utf8_lossy(body));
    let written = form_text(pairs.iter().map(|(name, value)| (name.as_str(), value.as_str())));
    assert_eq!(form_pairs(&written), pairs);
}
