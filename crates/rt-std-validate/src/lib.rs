//! The formats of `rt:validate` (048): whether a text is an email address, a URL, a UUID or a date with its time. Nothing
//! here allocates.

#![forbid(unsafe_code)]

mod domain;
mod email;
mod time;
mod url;
mod uuid;

pub use email::is_email;
pub use time::is_date_time;
pub use url::is_url;
pub use uuid::is_uuid;

/// Whether `text` is of the format `name`, by the name that JSON Schema gives it; `url` is its `uri` with the scheme
/// `http` or `https`. None is of a format of another name.
///
/// ```
/// assert!(rt_std_validate::is_format(b"a@b.org", b"email"));
/// assert!(!rt_std_validate::is_format(b"a@b.org", b"uuid"));
/// ```
#[must_use]
pub fn is_format(text: &[u8], name: &[u8]) -> bool {
    match name {
        b"email" => is_email(text),
        b"url" => is_url(text),
        b"uuid" => is_uuid(text),
        b"date-time" => is_date_time(text),
        _ => false,
    }
}
