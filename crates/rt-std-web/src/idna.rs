//! Domain names in ASCII and in Unicode (UTS #46), as the URL Standard asks for: without the transitional processing,
//! with the checks of joiners and of bidirectional text, and without those of hyphens and of lengths.

use rt_cldr::idna::{Bidi, Joining, Status, bidi, is_mark, joining, status};
use rt_cldr::{Form, combining_class, is_normalized, normalize};

use crate::punycode;

/// What an encoded label begins with.
const PREFIX: &str = "xn--";
/// The most code points of a domain that needs any work, as the cost of a label goes with the square of its length. A
/// name of a network has 253 bytes at most.
const MOST: usize = 1000;
/// The combining class of a virama.
const VIRAMA: u8 = 9;
const ZERO_WIDTH_NON_JOINER: char = '\u{200c}';
const ZERO_WIDTH_JOINER: char = '\u{200d}';

/// The domain `domain` in ASCII and lower case. Nothing when it is not right.
#[must_use]
pub fn to_ascii(domain: &str) -> Option<String> {
    if domain.is_ascii() {
        let lower = domain.to_ascii_lowercase();
        if !lower.split('.').any(|label| label.starts_with(PREFIX)) {
            return Some(lower);
        }
    }
    let (labels, is_right) = process(domain);
    if !is_right {
        return None;
    }
    let encode = |label: &String| {
        if label.is_ascii() { Some(label.clone()) } else { Some(format!("{PREFIX}{}", punycode::encode(label)?)) }
    };
    Some(labels.iter().map(encode).collect::<Option<Vec<String>>>()?.join("."))
}

/// The domain `domain` in Unicode, and whether it is right. A label that does not decode stays as it is.
#[must_use]
pub fn to_unicode(domain: &str) -> (String, bool) {
    let (labels, is_right) = process(domain);
    (labels.join("."), is_right)
}

/// The labels of `domain`, mapped, normalized and decoded, and whether every one is right.
fn process(domain: &str) -> (Vec<String>, bool) {
    let mapped = domain.chars().map(u32::from).flat_map(|cp| {
        let (itself, to): (Option<u32>, &[u32]) = match status(cp) {
            Status::Mapped(to) => (None, to),
            Status::Ignored => (None, &[]),
            // The check of the labels finds the ones that are not allowed.
            Status::Valid | Status::Disallowed => (Some(cp), &[]),
        };
        itself.into_iter().chain(to.iter().copied())
    });
    let text: String = normalize(Form::Nfc, mapped).filter_map(char::from_u32).collect();
    if text.chars().nth(MOST).is_some() {
        return (vec![text], false);
    }
    let mut is_right = true;
    let mut labels = Vec::new();
    for label in text.split('.') {
        let Some(encoded) = label.strip_prefix(PREFIX) else {
            is_right &= is_valid(label);
            labels.push(label.to_owned());
            continue;
        };
        let decoded = punycode::decode(encoded);
        is_right &= decoded.as_deref().is_some_and(|decoded| !decoded.is_ascii() && is_valid(decoded));
        labels.push(decoded.unwrap_or_else(|| label.to_owned()));
    }
    let has_right_to_left = labels
        .iter()
        .flat_map(|label| label.chars())
        .any(|c| matches!(bidi(u32::from(c)), Bidi::Right | Bidi::ArabicLetter | Bidi::ArabicNumber));
    is_right &= !has_right_to_left || labels.iter().all(|label| is_bidi_valid(label));
    (labels, is_right)
}

/// The validity criteria of UTS #46 (section 4.1), without those of the bidirectional text.
fn is_valid(label: &str) -> bool {
    let cps = || label.chars().map(u32::from);
    is_normalized(Form::Nfc, cps())
        && !label.starts_with(PREFIX)
        && !label.contains('.')
        && !cps().next().is_some_and(is_mark)
        && cps().all(|cp| status(cp) == Status::Valid)
        && are_joiners_valid(label)
}

/// The rules for the joiners (RFC 5892, appendix A).
fn are_joiners_valid(label: &str) -> bool {
    let is_transparent = |c: &char| joining(u32::from(*c)) == Joining::Transparent;
    label.char_indices().filter(|(_, c)| matches!(*c, ZERO_WIDTH_JOINER | ZERO_WIDTH_NON_JOINER)).all(|(at, c)| {
        let before = &label[..at];
        if before.chars().next_back().is_some_and(|c| combining_class(u32::from(c)) == VIRAMA) {
            return true;
        }
        let left = before.chars().rev().find(|c| !is_transparent(c)).map(|c| joining(u32::from(c)));
        let right = label[at + c.len_utf8()..].chars().find(|c| !is_transparent(c)).map(|c| joining(u32::from(c)));
        c == ZERO_WIDTH_NON_JOINER
            && matches!(left, Some(Joining::Left | Joining::Dual))
            && matches!(right, Some(Joining::Right | Joining::Dual))
    })
}

/// The rule for a label of a domain with text from right to left (RFC 5893, section 2).
fn is_bidi_valid(label: &str) -> bool {
    let classes: Vec<Bidi> = label.chars().map(|c| bidi(u32::from(c))).collect();
    let has = |class: Bidi| classes.contains(&class);
    let last = classes.iter().rev().find(|class| **class != Bidi::Mark);
    match classes.first() {
        None => true,
        Some(Bidi::Left) => {
            matches!(last, Some(Bidi::Left | Bidi::EuropeanNumber))
                && classes
                    .iter()
                    .all(|class| matches!(class, Bidi::Left | Bidi::EuropeanNumber | Bidi::Neutral | Bidi::Mark))
        }
        Some(Bidi::Right | Bidi::ArabicLetter) => {
            matches!(last, Some(Bidi::Right | Bidi::ArabicLetter | Bidi::EuropeanNumber | Bidi::ArabicNumber))
                && !classes.iter().any(|class| matches!(class, Bidi::Left | Bidi::Other))
                && !(has(Bidi::EuropeanNumber) && has(Bidi::ArabicNumber))
        }
        Some(_) => false,
    }
}
