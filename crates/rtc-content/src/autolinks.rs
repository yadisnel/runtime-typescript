//! The addresses and the mails that a text has without `<` and `>`, by the rules of GitHub.

use crate::characters::{address, is_mark, is_space};
use crate::{Event, Tag};

const SCHEMES: [&str; 3] = ["https://", "http://", "ftp://"];
const WWW: &str = "www.";
/// What may go before an address without a scheme, besides a space.
const BEFORE: [char; 4] = ['*', '_', '~', '('];
/// The protocols that may go before a mail.
const MAIL: &str = "mailto:";
const CHAT: &str = "xmpp:";
/// A domain with more parts than these may have a `_` at its end.
const MAX_PARTS: usize = 10;

/// The events with their bare addresses as links.
pub(crate) fn linked(events: Vec<Event>) -> Vec<Event> {
    let mut depth = 0_usize;
    let mut out = Vec::with_capacity(events.len());
    for event in events {
        match &event {
            Event::Start(Tag::Link { .. }) => depth += 1,
            Event::End(Tag::Link { .. }) => depth -= 1,
            Event::Text(text) if depth == 0 => {
                split(text, &mut out);
                continue;
            }
            _ => {}
        }
        out.push(event);
    }
    out
}

/// Says `text` with its links.
fn split(text: &str, out: &mut Vec<Event>) {
    let mut said = 0;
    let mut before = None;
    for (at, c) in text.char_indices() {
        let found = if at < said { None } else { link(text, said, at, c, before) };
        before = Some(c);
        let Some((start, end, prefix)) = found else { continue };
        let shown = &text[start..end];
        let tag = Tag::Link { href: address(&format!("{prefix}{shown}")), title: None };
        if start > said {
            out.push(Event::Text(text[said..start].to_owned()));
        }
        out.extend([Event::Start(tag.clone()), Event::Text(shown.to_owned()), Event::End(tag)]);
        said = end;
    }
    if said < text.len() {
        out.push(Event::Text(text[said..].to_owned()));
    }
}

/// The link that the character at `at` is the sign of: its bytes and what goes before them in the address.
fn link(text: &str, said: usize, at: usize, c: char, before: Option<char>) -> Option<(usize, usize, &'static str)> {
    let rest = &text[at..];
    match c {
        '@' => mail(text, said, at),
        'w' if rest.starts_with(WWW) && before.is_none_or(|c| is_space(c) || BEFORE.contains(&c)) => {
            Some((at, at + length(rest, 0)?, "http://"))
        }
        'h' | 'f' if before.is_none_or(|c| !c.is_ascii_alphabetic()) => {
            let scheme = SCHEMES.iter().find(|scheme| rest.starts_with(**scheme))?;
            Some((at, at + length(rest, scheme.len())?, ""))
        }
        _ => None,
    }
}

/// The bytes of the address that `text` starts with, whose domain starts at a byte.
fn length(text: &str, domain: usize) -> Option<usize> {
    let is_of_domain = |c: char| matches!(c, '-' | '_' | '.') || !(is_space(c) || is_mark(c));
    let rest = &text[domain..];
    let host = &rest[..rest.find(|c| !is_of_domain(c)).unwrap_or(rest.len())];
    let parts: Vec<&str> = host.split('.').collect();
    let has_sign = parts.iter().rev().take(2).any(|part| part.contains('_'));
    if host.is_empty() || host.starts_with(is_mark) || (has_sign && parts.len() <= MAX_PARTS + 1) {
        return None;
    }
    let end = text.find(|c| is_space(c) || c == '<').unwrap_or(text.len());
    Some(trimmed(&text[..end])).filter(|end| *end > domain)
}

/// The bytes of an address without the signs at its end that are of the text around it.
fn trimmed(link: &str) -> usize {
    let count = |sign: char| link.matches(sign).count();
    let (open, mut close) = (count('('), count(')'));
    let mut end = link.len();
    while let Some(last) = link[..end].chars().next_back() {
        match last {
            ')' if close > open => close -= 1,
            '?' | '!' | '.' | ',' | ':' | '*' | '_' | '~' | '\'' | '"' => {}
            ';' => {
                let name = link[..end - 1].trim_end_matches(|c: char| c.is_ascii_alphabetic());
                if name.len() < end - 1 && name.ends_with('&') {
                    end = name.len();
                }
            }
            _ => return end,
        }
        end -= 1;
    }
    end
}

/// The mail whose `@` is at a byte.
fn mail(text: &str, said: usize, at: usize) -> Option<(usize, usize, &'static str)> {
    let is_of_name = |c: char| c.is_ascii_alphanumeric() || ".+-_".contains(c);
    let before = &text[said..at];
    let name = said + before.trim_end_matches(is_of_name).len();
    let protocol = [MAIL, CHAT].into_iter().find(|protocol| {
        let word = text[said..name].strip_suffix(protocol);
        word.is_some_and(|word| !word.ends_with(|c: char| c.is_ascii_alphanumeric()))
    });
    let rest = &text[at + 1..];
    let is_of_domain = |c: char| is_of_name(c) && c != '+';
    let domain = &rest[..rest.find(|c| !is_of_domain(c)).unwrap_or(rest.len())];
    let shown = domain.trim_end_matches('.');
    let is_wrong = shown.ends_with(['-', '_']) || rest[domain.len()..].starts_with(['@', '+']);
    if name == at || is_wrong || !shown.contains('.') || shown.split('.').any(str::is_empty) {
        return None;
    }
    let end = at + 1 + shown.len();
    if protocol != Some(CHAT) {
        return Some(protocol.map_or((name, end, MAIL), |protocol| (name - protocol.len(), end, "")));
    }
    // A chat may have the name of one of its places after a `/`.
    let place = text[end..].strip_prefix('/').map(|place| {
        let is_of_place = |c: char| c.is_ascii_alphanumeric() || "@.".contains(c);
        trimmed(&place[..place.find(|c| !is_of_place(c)).unwrap_or(place.len())])
    });
    Some((name - CHAT.len(), end + place.filter(|length| *length > 0).map_or(0, |length| length + 1), ""))
}
