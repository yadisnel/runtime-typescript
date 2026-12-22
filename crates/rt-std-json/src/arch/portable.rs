//! The classification of a block byte by byte: what the other code has to give.

#![cfg(any(test, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]

use crate::scan::{BLOCK, Masks};

pub fn classify(block: &[u8; BLOCK]) -> Masks {
    let mask = |class: fn(u8) -> bool| block.iter().rev().fold(0, |bits, &b| bits << 1 | u64::from(class(b)));
    Masks {
        quote: mask(|b| b == b'"'),
        backslash: mask(|b| b == b'\\'),
        operator: mask(|b| matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',')),
        space: mask(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r')),
        control: mask(|b| b < 0x20),
    }
}

/// The place of the first byte that needs attention in a string ([`super::plain`]), or the length of the array.
pub fn first_special(bytes: &[u8; super::LANES]) -> usize {
    bytes.iter().position(|b| matches!(b, 0..=0x1f | b'"' | b'\\' | 0xed)).unwrap_or(bytes.len())
}
