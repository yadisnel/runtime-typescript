//! crates: rt-tls, rt-x509
//! What a server of TLS reads (032 FR-001): a real handshake with the changes of the input, or any bytes, gives the same
//! output whole or in small pieces, and no panic. The first byte chooses the version and whether the bytes are changes.

#[path = "../programs/tls_talk.rs"]
mod tls_talk;

use tls_talk::{Talk, changed, feed};

/// Reads the input as what the client says.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let talk = Talk::of(*first);
    let said = if first & 2 == 0 { changed(&talk.of_client, rest) } else { rest.to_vec() };
    let whole = feed(talk.server(), &said, said.len().max(1));
    assert_eq!(whole, feed(talk.server(), &said, 7));
}
