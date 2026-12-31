//! The texts that are already what their URL writes, which are most of those that a program reads. Saying so takes one look at
//! each byte, and the parser is not needed.

/// The parts of a URL that a byte may be in as it is, as bits.
type Places = u8;

const HOST: Places = 1;
const PATH: Places = 2;
const QUERY: Places = 4;
const FRAGMENT: Places = 8;

const PLACES: [Places; 256] = {
    let mut places = [0; 256];
    let mut byte = 0x21;
    while byte < 0x7f {
        places[byte] = places_of(byte.to_le_bytes()[0]);
        byte += 1;
    }
    places
};

/// The sets of `encode.rs`, for a scheme that is special, with the backslash that the parser takes for a slash.
const fn places_of(byte: u8) -> Places {
    let host = if matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_') { HOST } else { 0 };
    let is_encoded = matches!(byte, b'"' | b'#' | b'<' | b'>' | b'?' | b'^' | b'`' | b'{' | b'}' | b'\\');
    let path = if is_encoded { 0 } else { PATH };
    let query = if matches!(byte, b'"' | b'#' | b'<' | b'>' | b'\'') { 0 } else { QUERY };
    let fragment = if matches!(byte, b'"' | b'<' | b'>' | b'`') { 0 } else { FRAGMENT };
    host | path | query | fragment
}

/// The first bytes of `text` that may be in `place`, and the others.
fn split(text: &str, place: Places) -> (&str, &str) {
    let end = text.bytes().position(|byte| PLACES[usize::from(byte)] & place == 0);
    text.split_at(end.unwrap_or(text.len()))
}

/// Whether the host is a domain. The last label of one starts with a letter here, so it is no number of an address. Only the
/// parser knows whether a label in Punycode is right.
fn is_domain(host: &str) -> bool {
    host.rsplit('.').next().is_some_and(|label| label.starts_with(|c: char| c.is_ascii_alphabetic()))
        && !host.split('.').any(|label| label.starts_with("xn--"))
}

/// Whether `digits` are a port as a URL writes it, other than the one of its scheme.
fn is_port(digits: &str, default: u16) -> bool {
    !digits.starts_with('0') && digits.parse().is_ok_and(|port: u16| port != default)
}

/// Whether [`super::Url::parse`] gives a URL that writes `text` itself. It may say no of one that does: a scheme besides
/// those of the web, an address, a user or a part of the path that starts with a point or with `%`.
#[must_use]
pub fn is_written(text: &str) -> bool {
    let schemes: [(&str, u16); 4] = [("https://", 443), ("http://", 80), ("wss://", 443), ("ws://", 80)];
    let Some((rest, default)) = schemes.iter().find_map(|(start, port)| Some((text.strip_prefix(start)?, *port)))
    else {
        return false;
    };
    let (host, mut rest) = split(rest, HOST);
    if let Some(after) = rest.strip_prefix(':') {
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if !is_port(&after[..digits], default) {
            return false;
        }
        rest = &after[digits..];
    }
    let (path, mut rest) = split(rest, PATH);
    let has_dots =
        || path.as_bytes().array_windows().any(|[slash, first]| *slash == b'/' && matches!(first, b'.' | b'%'));
    if !is_domain(host) || !path.starts_with('/') || has_dots() {
        return false;
    }
    for (mark, place) in [('?', QUERY), ('#', FRAGMENT)] {
        if let Some(after) = rest.strip_prefix(mark) {
            (_, rest) = split(after, place);
        }
    }
    rest.is_empty()
}
