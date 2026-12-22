//! New RSA keys in the encodings of private and public keys.

use std::convert::Infallible;

use rt_crypto::rsa::{GenerateError, KeySize};
use rt_x509::pem::{encode, label};
use rt_x509::{PrivateKey, PublicKey};

/// Random bytes of the test, always the same (xorshift64*).
fn noise(mut seed: u64) -> impl FnMut(&mut [u8]) -> Result<(), Infallible> {
    move |bytes| {
        for byte in bytes {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            *byte = seed.wrapping_mul(0x2545_f491_4f6c_dd1d).to_be_bytes()[0];
        }
        Ok(())
    }
}

#[test]
fn a_new_key_signs_after_it_is_written_and_read() {
    let key = PrivateKey::generate_rsa(KeySize::Bits2048, noise(1)).expect("a key");
    let text = encode(label::PRIVATE_KEY, &key.to_pkcs8());
    let read = PrivateKey::from_pem(&text, None).expect("the same key");
    let public = PublicKey::from_spki(&key.public_key().to_spki()).expect("its public key");
    let signature = read.sign(b"message").expect("a signature");
    assert_eq!(public.verify(read.default_algorithm(), b"message", &signature), Ok(()));
}

#[test]
fn the_errors_of_the_source_reach_the_caller() {
    let failing = |_: &mut [u8]| Err("no bytes");
    assert_eq!(
        PrivateKey::generate_rsa(KeySize::Bits2048, failing).err(),
        Some(GenerateError::Random("no bytes"))
    );
}
