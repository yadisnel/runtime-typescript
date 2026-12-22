//! Keys from other keys and from passwords.

use rt_std_crypto::kdf::{Hash, Params, argon2id, hkdf, pbkdf2};

use crate::common::{hex, wycheproof};

#[test]
fn hkdf_matches_wycheproof() {
    for (hash, file) in [(Hash::Sha256, "hkdf_sha256_test.json"), (Hash::Sha512, "hkdf_sha512_test.json")] {
        let count = wycheproof(file, |case| {
            let key = hkdf(hash, &case.hex("ikm"), &case.hex("salt"), &case.hex("info"), case.number("size"));
            case.check(key.is_ok_and(|key| *key == case.hex("okm")));
        });
        assert!(count > 50, "{file}: {count}");
    }
}

#[test]
fn hkdf_gives_from_one_byte_to_255_hashes() {
    for (hash, longest) in [(Hash::Sha256, 255 * 32), (Hash::Sha512, 255 * 64)] {
        assert!(hkdf(hash, b"key", b"", b"", longest).is_ok());
        for length in [0, longest + 1, usize::MAX] {
            assert_eq!(hkdf(hash, b"key", b"", b"", length).unwrap_err().code(), "ERR_CRYPTO_INPUT");
        }
    }
}

#[test]
fn pbkdf2_matches_wycheproof() {
    for (hash, file) in [(Hash::Sha256, "pbkdf2_hmacsha256_test.json"), (Hash::Sha512, "pbkdf2_hmacsha512_test.json")] {
        let count = wycheproof(file, |case| {
            let iterations = u32::try_from(case.number("iterationCount")).expect("a count");
            let key = pbkdf2(hash, &case.hex("password"), &case.hex("salt"), iterations, case.number("dkLen"));
            case.check(key.is_ok_and(|key| *key == case.hex("dk")));
        });
        assert!(count > 50, "{file}: {count}");
    }
}

#[test]
fn argon2id_gives_the_vector_of_its_reference() {
    // `echo -n password | argon2 somesalt -id -t 2 -k 65536 -p 1`, of `phc-winner-argon2`.
    let params = Params { memory_kib: 1 << 16, iterations: 2, parallelism: 1 };
    let key = argon2id(b"password", b"somesalt", params, 32, 1 << 16).expect("a key");
    assert_eq!(*key, hex("09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7"));
}

#[test]
fn a_parameter_out_of_range_is_an_error_of_input() {
    let good = Params { memory_kib: 64, iterations: 1, parallelism: 1 };
    let argon = |salt: &[u8], params, length, limit| argon2id(b"password", salt, params, length, limit);
    assert!(argon(b"somesalt", good, 4, 64).is_ok());
    let errors = [
        argon(b"7 bytes", good, 32, 64),
        argon(b"somesalt", good, 32, 63),
        argon(b"somesalt", good, 0, 64),
        argon(b"somesalt", good, 3, 64),
        argon(b"somesalt", good, (1 << 20) + 1, 64),
        argon(b"somesalt", Params { memory_kib: 7, ..good }, 32, 64),
        argon(b"somesalt", Params { iterations: 0, ..good }, 32, 64),
        argon(b"somesalt", Params { parallelism: 0, ..good }, 32, 64),
        pbkdf2(Hash::Sha256, b"password", b"salt", 0, 32),
        pbkdf2(Hash::Sha256, b"password", b"salt", 1, 0),
        pbkdf2(Hash::Sha512, b"password", b"salt", 1, (1 << 20) + 1),
    ];
    let mut texts: Vec<String> = Vec::new();
    for error in errors {
        let error = error.unwrap_err();
        assert_eq!(error.code(), "ERR_CRYPTO_INPUT");
        texts.push(error.to_string());
    }
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 8, "each cause has its text: {texts:?}");
}
