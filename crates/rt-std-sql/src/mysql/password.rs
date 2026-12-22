//! What the client sends in place of the password: a digest that is good for one connection.

use rt_crypto::HashAlgorithm;

/// The plugin of MySQL 8.
pub const CACHING_SHA2: &str = "caching_sha2_password";
/// The plugin of before, which MariaDB has.
pub const NATIVE: &str = "mysql_native_password";
/// The length of the random text of the server.
pub const NONCE: usize = 20;

/// The proof for a plugin, or `None` for one that this client does not have. An empty password has an empty proof.
#[must_use]
pub fn proof(plugin: &str, password: &str, nonce: &[u8]) -> Option<Vec<u8>> {
    let (hash, is_nonce_first) = match plugin {
        CACHING_SHA2 => (HashAlgorithm::Sha256, false),
        NATIVE => (HashAlgorithm::Sha1, true),
        _ => return None,
    };
    if password.is_empty() {
        return Some(Vec::new());
    }
    let once = hash.hash(password.as_bytes());
    let twice = hash.hash(once.as_ref());
    let parts: [&[u8]; 2] = if is_nonce_first { [nonce, twice.as_ref()] } else { [twice.as_ref(), nonce] };
    let mask = hash.hash_parts(&parts);
    // The digest of `caching_sha2_password` is of the digest of the digest, and that of the old one of the digest.
    Some(once.as_ref().iter().zip(mask.as_ref()).map(|(byte, mask)| byte ^ mask).collect())
}
