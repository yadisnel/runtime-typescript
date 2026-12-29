#[rustfmt::skip]
mod tables;

pub use crate::unicode_ident::tables::UNICODE_VERSION;
use crate::unicode_ident::tables::{
    ASCII_CONTINUE, ASCII_START, CHUNK, LEAF, LEAF_CONTINUE, LEAF_START, TRIE_CONTINUE, TRIE_START,
    ZERO_CONTINUE, ZERO_START,
};

/// Whether the character has the Unicode property XID\_Start.
#[expect(unsafe_code)]
pub fn is_xid_start(ch: char) -> bool {
    if ch.is_ascii() {
        return ASCII_START & (1 << ch as u128) != 0;
    }
    let chunk = *TRIE_START
        .0
        .get(ch as usize / 8 / CHUNK)
        .unwrap_or(&TRIE_START.0[ZERO_START]);
    let offset = LEAF_START + chunk as usize * CHUNK / 2 + ch as usize / 8 % CHUNK;
    // SAFETY: the tables have a chunk of `LEAF` for each number in `TRIE_START`, and `offset` is in it.
    unsafe { LEAF.0.get_unchecked(offset) }.wrapping_shr(ch as u32 % 8) & 1 != 0
}

/// Whether the character has the Unicode property XID\_Continue.
#[expect(unsafe_code)]
pub fn is_xid_continue(ch: char) -> bool {
    if ch.is_ascii() {
        return ASCII_CONTINUE & (1 << ch as u128) != 0;
    }
    let chunk = *TRIE_CONTINUE
        .0
        .get(ch as usize / 8 / CHUNK)
        .unwrap_or(&TRIE_CONTINUE.0[ZERO_CONTINUE]);
    let offset = LEAF_CONTINUE + chunk as usize * CHUNK / 2 + ch as usize / 8 % CHUNK;
    // SAFETY: the tables have a chunk of `LEAF` for each number in `TRIE_CONTINUE`, and `offset` is in it.
    unsafe { LEAF.0.get_unchecked(offset) }.wrapping_shr(ch as u32 % 8) & 1 != 0
}
