//! The keys of the users of NATS: Ed25519 in base32, and the files of credentials.

use rt_crypto::curve25519::Ed25519KeyPair;
use rt_std_encoding::base32::{Alphabet, decode, encode};

/// The first five bits of a seed, `S`, and those of a user, `U`.
const SEED: u8 = 18 << 3;
const USER: u8 = 20 << 3;
/// The two bytes of the kind, the 32 of the seed and the two of the sum.
const SEED_LEN: usize = 36;

/// CRC-16/XMODEM.
fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, byte| {
        (0..8).fold(
            crc ^ (u16::from(*byte) << 8),
            |crc, _| {
                if crc & 0x8000 == 0 { crc << 1 } else { (crc << 1) ^ 0x1021 }
            },
        )
    })
}

/// The key of a user.
pub struct UserKey {
    pair: Ed25519KeyPair,
    public: String,
}

impl UserKey {
    /// The key of a seed, which starts with `SU`, or `None` when it is not one.
    #[must_use]
    pub fn from_seed(seed: &str) -> Option<Self> {
        let mut bytes: [u8; SEED_LEN] = decode(seed.trim().as_bytes(), Alphabet::Rfc4648).ok()?.try_into().ok()?;
        let (content, sum) = bytes.split_last_chunk::<2>()?;
        let ([first, second], seed) = content.split_first_chunk::<2>()?;
        let is_user = first & 0xf8 == SEED && ((first & 7) << 5 | second >> 3) == USER;
        let is_whole = crc16(content).to_le_bytes() == *sum;
        let seed: [u8; 32] = seed.try_into().ok()?;
        let pair = (is_user && is_whole).then(|| Ed25519KeyPair::from_seed(&seed));
        bytes.fill(0);
        // The compiler takes the zeros as read, so it cannot leave them out.
        std::hint::black_box(&bytes);
        let pair = pair?;
        let mut public = [&[USER], &pair.public_key()[..]].concat();
        public.extend(crc16(&public).to_le_bytes());
        let public = encode(&public, Alphabet::Rfc4648, false).into_iter().map(char::from).collect();
        Some(Self { pair, public })
    }

    /// The public key, which starts with `U`.
    #[must_use]
    pub fn public(&self) -> &str {
        &self.public
    }

    /// The signature of the text of a server, in base64url.
    #[must_use]
    pub fn sign(&self, nonce: &str) -> String {
        let signature = self.pair.sign(nonce.as_bytes());
        rt_std_encoding::base64::encode(&signature, true, false).into_iter().map(char::from).collect()
    }
}

/// The JWT and the seed in the text of a `.creds` file, or `None` when one is missing.
#[must_use]
pub fn credentials(text: &str) -> Option<(&str, &str)> {
    Some((section(text, "NATS USER JWT")?, section(text, "USER NKEY SEED")?))
}

/// The line after `-----BEGIN <name>-----`.
fn section<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| line.trim_matches('-') == format!("BEGIN {name}"))?;
    lines.find(|line| !line.is_empty()).filter(|line| !line.starts_with('-'))
}
