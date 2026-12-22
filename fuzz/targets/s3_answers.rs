//! crates: rt-std-storage
//! The answers of a storage server (051 FR-002): any bytes give an answer or an error without a panic. The first byte
//! chooses the kind of answer.

use rt_std_storage::answer::{Info, Listing, Refusal, read_completed, read_copied, read_deleted, read_upload};

/// Reads the input as an answer.
pub fn fuzz(data: &[u8]) {
    let [kind, body @ ..] = data else { return };
    let error = match kind % 7 {
        0 => match Listing::read(body) {
            // Each key takes its element, so an answer never grows.
            Ok(listing) => {
                assert!(listing.objects.len() + listing.prefixes.len() <= body.len() / 11);
                return;
            }
            Err(error) => error,
        },
        1 => Refusal::read(u16::from(*kind), body),
        2 => read_upload(body).err().unwrap_or_default(),
        3 => read_completed(body).err().unwrap_or_default(),
        4 => read_copied(body).err().unwrap_or_default(),
        5 => read_deleted(body).err().unwrap_or_default(),
        _ => {
            let text = String::from_utf8_lossy(body);
            let info = Info::read("a", text.lines().filter_map(|line| line.split_once(':')));
            assert!(info.metadata.len() <= body.len());
            return;
        }
    };
    assert!(!error.to_string().is_empty());
}
