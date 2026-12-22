//! The tags of locales, `es-ES-u-nu-latn`, with the grammar of Unicode (UTS #35) that ECMA-402 asks for.

use std::collections::HashSet;
use std::ops::RangeInclusive;

fn is_alpha(part: &str, lengths: RangeInclusive<usize>) -> bool {
    lengths.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_alphanumeric(part: &str, lengths: RangeInclusive<usize>) -> bool {
    lengths.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn is_language(part: &str) -> bool {
    is_alpha(part, 2..=3) || is_alpha(part, 5..=8)
}

fn is_region(part: &str) -> bool {
    is_alpha(part, 2..=2) || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
}

fn is_variant(part: &str) -> bool {
    is_alphanumeric(part, 5..=8) || (is_alphanumeric(part, 4..=4) && part.as_bytes()[0].is_ascii_digit())
}

/// The key of a field of the extension `u`, `nu`.
fn is_key(part: &str) -> bool {
    is_alphanumeric(part, 2..=2) && part.as_bytes()[1].is_ascii_alphabetic()
}

/// The key of a field of the extension `t`, `m0`.
fn is_transform_key(part: &str) -> bool {
    part.len() == 2 && part.as_bytes()[0].is_ascii_alphabetic() && part.as_bytes()[1].is_ascii_digit()
}

/// The parts of a tag that are still to be read.
struct Parts<'t> {
    left: &'t [&'t str],
}

impl<'t> Parts<'t> {
    /// Takes the next part if it is of a kind.
    fn next_if(&mut self, is_kind: impl Fn(&str) -> bool) -> Option<&'t str> {
        let (part, left) = self.left.split_first().filter(|(part, _)| is_kind(part))?;
        self.left = left;
        Some(part)
    }

    /// Takes the next parts while they are of a kind, and says how many they were.
    fn count(&mut self, is_kind: impl Fn(&str) -> bool) -> usize {
        std::iter::from_fn(|| self.next_if(&is_kind)).count()
    }

    /// The script, the region and the variants after a language, no variant twice.
    fn rest_of_language(&mut self) -> bool {
        self.next_if(|part| is_alpha(part, 4..=4));
        self.next_if(is_region);
        let mut seen = HashSet::new();
        std::iter::from_fn(|| self.next_if(is_variant)).all(|variant| seen.insert(variant.to_ascii_lowercase()))
    }

    /// The extension of `singleton`, which has at least one part.
    fn extension(&mut self, singleton: u8) -> bool {
        let before = self.left.len();
        let is_value = |part: &str| is_alphanumeric(part, 3..=8);
        let is_sound = match singleton {
            b'u' => {
                self.count(is_value);
                while self.next_if(is_key).is_some() {
                    self.count(is_value);
                }
                true
            }
            b't' => {
                let mut is_sound = self.next_if(is_language).is_none() || self.rest_of_language();
                while self.next_if(is_transform_key).is_some() {
                    is_sound &= self.count(is_value) > 0;
                }
                is_sound
            }
            _ => {
                let shortest = if singleton == b'x' { 1 } else { 2 };
                self.count(|part| is_alphanumeric(part, shortest..=8)) > 0
            }
        };
        is_sound && self.left.len() < before
    }
}

/// Whether `tag` is one that ECMA-402 takes: any other throws `RangeError`.
///
/// ```
/// use rt_std_lang::locale::is_well_formed;
///
/// assert!(is_well_formed("sr-Latn-RS-u-nu-latn"));
/// assert!(!is_well_formed("es_ES"));
/// ```
#[must_use]
pub fn is_well_formed(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('-').collect();
    let mut parts = Parts { left: &parts };
    if parts.next_if(is_language).is_none() || !parts.rest_of_language() {
        return false;
    }
    let mut seen = HashSet::new();
    while let Some(singleton) = parts.next_if(|part| is_alphanumeric(part, 1..=1)) {
        let singleton = singleton.as_bytes()[0].to_ascii_lowercase();
        if !seen.insert(singleton) || !parts.extension(singleton) {
            return false;
        }
    }
    parts.left.is_empty()
}
