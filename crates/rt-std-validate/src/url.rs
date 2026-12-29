//! The absolute URLs of the WHATWG URL standard with the scheme `http` or `https`: what its parser takes without a base,
//! written with `//` and without the white space, the controls and the `\` that it forgives.

use core::net::Ipv6Addr;

use crate::domain::is_domain;

/// Whether `text` is an absolute URL with the scheme `http` or `https`.
#[must_use]
pub fn is_url(text: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(text) else { return false };
    let Some((scheme, rest)) = text.split_once("://") else { return false };
    let is_known = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    if !is_known || rest.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if authority.contains('\\') || path.contains('\\') {
        return false;
    }
    // Only the last `@` ends the user and the password.
    is_host(authority.rsplit_once('@').map_or(authority, |(_, host)| host))
}

/// Whether `text` is a host, with a port or without one.
fn is_host(text: &str) -> bool {
    if let Some(inside) = text.strip_prefix('[') {
        let Some((address, after)) = inside.split_once(']') else { return false };
        return address.parse::<Ipv6Addr>().is_ok() && after.strip_prefix(':').map_or(after.is_empty(), is_port);
    }
    let (name, port) = text.split_once(':').unwrap_or((text, ""));
    is_port(port) && is_domain(name)
}

/// An empty port is the one of the scheme.
fn is_port(text: &str) -> bool {
    let is_digits = text.bytes().all(|byte| byte.is_ascii_digit());
    is_digits && (text.is_empty() || text.trim_start_matches('0').is_empty() || is_small(text))
}

fn is_small(digits: &str) -> bool {
    digits.trim_start_matches('0').parse::<u16>().is_ok()
}
