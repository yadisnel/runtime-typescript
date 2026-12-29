//! AES in its four modes, and RSA-OAEP.

use rt_crypto::aes::Aes;
use rt_crypto::modes::{self, AesGcm};
use rt_crypto::rsa::Oaep;

use super::{Given, keys};
use crate::random::Pool;
use crate::{Error, Secret};

/// The length of a block of AES, and of a whole tag of GCM.
const BLOCK_LEN: usize = 16;

/// How AES goes over the data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Cbc,
    Ctr,
    Gcm,
    /// The wrapping of keys of RFC 3394, which has no vector.
    Wrap,
}

const MODES: [Mode; 4] = [Mode::Cbc, Mode::Ctr, Mode::Gcm, Mode::Wrap];

const LENGTH: Error = Error::Input("a vector or a counter of AES has 16 bytes");
const WRAPPED: Error = Error::Input("AES-KW takes a whole number of blocks of 8 bytes, two at least");

fn cipher(given: &Given<'_>) -> Result<Aes, Error> {
    Aes::new(given.part(0)).map_err(|_| Error::Key("a key of AES has 16, 24 or 32 bytes"))
}

fn block<'a>(given: &Given<'a>) -> Result<&'a [u8; BLOCK_LEN], Error> {
    given.part(1).try_into().map_err(|_| LENGTH)
}

/// The data after the key stream of the counter, whose bits are the second number.
fn counted(aes: &Aes, given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let bits = u32::try_from(given.number(1)).ok().filter(|bits| (1..=128).contains(bits));
    let bits = bits.ok_or(Error::Input("a counter of AES-CTR has from 1 to 128 bits"))?;
    let data = given.part(2);
    if bits < usize::BITS && data.len().div_ceil(BLOCK_LEN) > 1 << bits {
        return Err(Error::Input("the counter of AES-CTR is too short for the data"));
    }
    let mut out = data.to_vec();
    modes::ctr_xor_bits(aes, block(given)?, bits, &mut out);
    Ok(out)
}

/// The length of the tag of GCM, whose bits are the second number.
fn tag_len(given: &Given<'_>) -> Result<usize, Error> {
    match given.number(1) {
        bits @ (32 | 64 | 96 | 104 | 112 | 120 | 128) => Ok(bits / 8),
        _ => Err(Error::Input("a length that no tag of AES-GCM has")),
    }
}

/// The vector of GCM, which has some byte.
fn vector<'a>(given: &Given<'a>) -> Result<&'a [u8], Error> {
    Some(given.part(1)).filter(|vector| !vector.is_empty()).ok_or(Error::Input("an empty vector of AES-GCM"))
}

pub(super) fn encrypt(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let aes = cipher(given)?;
    let data = given.part(2);
    match given.choice(0, &MODES)? {
        Mode::Cbc => Ok(modes::cbc_encrypt(&aes, block(given)?, data)),
        Mode::Ctr => counted(&aes, given),
        Mode::Gcm => {
            let sealed = AesGcm::new(aes).seal(vector(given)?, given.part(3), data);
            Ok(sealed[..data.len() + tag_len(given)?].to_vec())
        }
        Mode::Wrap => modes::wrap_key(&aes, data).map_err(|_| WRAPPED),
    }
}

pub(super) fn decrypt(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let aes = cipher(given)?;
    let data = given.part(2);
    match given.choice(0, &MODES)? {
        Mode::Cbc => modes::cbc_decrypt(&aes, block(given)?, data).map_err(|_| Error::Auth),
        Mode::Ctr => counted(&aes, given),
        Mode::Gcm => open(&AesGcm::new(aes), given, data),
        Mode::Wrap => modes::unwrap_key(&aes, data).map_err(|_| Error::Auth),
    }
}

/// The plaintext of GCM. A short tag is compared with the start of the whole one.
fn open(gcm: &AesGcm, given: &Given<'_>, sealed: &[u8]) -> Result<Vec<u8>, Error> {
    let length = sealed.len().checked_sub(tag_len(given)?).ok_or(Error::Auth)?;
    let (data, tag) = sealed.split_at(length);
    let (vector, aad) = (vector(given)?, given.part(3));
    if tag.len() == BLOCK_LEN {
        return gcm.open(vector, aad, sealed).map_err(|_| Error::Auth);
    }
    // GCM is its own inverse without the tag: the first pass gives the plaintext and the second one its tag.
    let whole = Secret::from(gcm.seal(vector, aad, data));
    let plain = Secret::from(whole[..length].to_vec());
    let sealed = gcm.seal(vector, aad, &plain);
    let is_right = rt_crypto::ct::ct_eq(&sealed[length..length + tag.len()], tag);
    if is_right { Ok(plain.to_vec()) } else { Err(Error::Auth) }
}

pub(super) fn rsa_encrypt(given: &Given<'_>, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let hash = given.hash(0)?;
    let key = keys::rsa_public(given.part(0))?;
    let seed = Secret::from(random.bytes(hash.output_len())?);
    let long = Error::Input("the message is too long for the key");
    key.encrypt_oaep(&Oaep::new(hash, given.part(2)), &seed, given.part(1)).map_err(|_| long)
}

pub(super) fn rsa_decrypt(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let key = keys::rsa_private(given.part(0))?;
    key.decrypt_oaep(&Oaep::new(given.hash(0)?, given.part(2)), given.part(1)).map_err(|_| Error::Auth)
}
