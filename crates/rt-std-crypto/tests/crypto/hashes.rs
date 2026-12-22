//! Hashes and HMAC.

use rt_std_crypto::hash::{Algorithm, Hasher, MAX_BLAKE3_LEN, blake3, hash};
use rt_std_crypto::{Error, Secret, constant_time_equal, hmac};

use crate::common::{hex, wycheproof};

const ALL: [Algorithm; 4] = [Algorithm::Sha256, Algorithm::Sha384, Algorithm::Sha512, Algorithm::Blake3];

#[test]
fn the_hashes_of_abc_are_those_of_fips_180_and_of_blake3() {
    let expected = [
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
        "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
         2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
    ];
    for (algorithm, expected) in ALL.into_iter().zip(expected) {
        assert_eq!(hash(algorithm, b"abc"), hex(expected), "{algorithm:?}");
    }
}

#[test]
fn pieces_give_the_hash_of_the_whole() {
    let data: Vec<u8> = (0..5000_u32).map(|at| at.to_le_bytes()[0]).collect();
    for algorithm in ALL {
        let mut hasher = Hasher::new(algorithm);
        assert_eq!(hasher.digest(), hash(algorithm, b""));
        for (end, piece) in data.chunks(777).enumerate().map(|(at, piece)| (777 * at + piece.len(), piece)) {
            hasher.update(piece);
            assert_eq!(hasher.digest(), hash(algorithm, &data[..end]), "{algorithm:?} {end}");
        }
    }
}

#[test]
fn blake3_takes_a_key_and_any_length() {
    let whole = hash(Algorithm::Blake3, b"abc");
    let long = blake3(b"abc", None, 100).expect("a hash");
    assert_eq!((&long[..32], long.len()), (&whole[..], 100));
    let keyed = blake3(b"abc", Some(&[7; 32]), 32).expect("a hash");
    assert_eq!(keyed, {
        let mut hasher = rt_blake3::Hasher::new_keyed(&[7; 32]);
        hasher.update(b"abc");
        let mut out = vec![0; 32];
        hasher.finalize(&mut out);
        out
    });
    assert_ne!(keyed, whole);
    assert_eq!(blake3(b"", Some(&[7; 31]), 32).unwrap_err().code(), "ERR_CRYPTO_KEY");
    for length in [0, MAX_BLAKE3_LEN + 1] {
        assert_eq!(blake3(b"", None, length).unwrap_err().code(), "ERR_CRYPTO_INPUT");
    }
    assert_eq!(blake3(b"", None, MAX_BLAKE3_LEN).map(|out| out.len()), Ok(MAX_BLAKE3_LEN));
}

#[test]
fn hmac_matches_wycheproof() {
    use hmac::Algorithm::{Sha256, Sha384, Sha512};
    for (algorithm, file) in
        [(Sha256, "hmac_sha256_test.json"), (Sha384, "hmac_sha384_test.json"), (Sha512, "hmac_sha512_test.json")]
    {
        let count = wycheproof(file, |case| {
            let (key, data, tag) = (case.hex("key"), case.hex("msg"), case.hex("tag"));
            let whole = hmac::sign(algorithm, &key, &data);
            // Some groups cut the tag, which `verify` never takes.
            case.check(whole[..tag.len()] == tag);
            assert_eq!(hmac::verify(algorithm, &key, &data, &tag), whole == tag);
        });
        assert!(count > 100, "{file}: {count}");
    }
}

#[test]
fn equal_bytes_are_equal_and_secrets_are_wiped_and_not_shown() {
    assert!(constant_time_equal(b"", b"") && constant_time_equal(b"abc", b"abc"));
    assert!(!constant_time_equal(b"abc", b"abd") && !constant_time_equal(b"abc", b"abcd"));
    let mut secret = Secret::from(vec![7; 3]);
    assert_eq!(format!("{secret:?}"), "Secret(3 bytes)");
    assert!(secret == secret.clone() && secret != Secret::from(vec![8; 3]));
    secret.wipe();
    assert_eq!(*secret, [0; 3]);
}

#[test]
fn an_error_has_its_code_and_its_text() {
    let cases = [
        (Error::Auth, "ERR_CRYPTO_AUTH", "the data was changed, or it belongs to another key"),
        (Error::Key("a key"), "ERR_CRYPTO_KEY", "a key"),
        (Error::Input("an input"), "ERR_CRYPTO_INPUT", "an input"),
        (Error::Random, "ERR_CRYPTO_RANDOM", "the system gave no random bytes"),
    ];
    for (error, code, text) in cases {
        assert_eq!((error.code(), error.to_string().as_str()), (code, text));
    }
}
