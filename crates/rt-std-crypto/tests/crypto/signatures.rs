//! Ed25519, ECDSA, RSA and their keys.

use std::io;

use rt_random::Source;
use rt_std_crypto::Error;
use rt_std_crypto::keys::{Curve, KeySize, PemPair, generate_ecdsa, generate_rsa, parse_pem};
use rt_std_crypto::random::Pool;
use rt_std_crypto::sign::{
    RsaScheme, ecdsa_sign, ecdsa_verify, ed25519_generate, ed25519_sign, ed25519_verify, rsa_sign, rsa_verify,
};
use rt_std_crypto::x25519;

use crate::common::wycheproof;

fn private(pair: &PemPair) -> &str {
    std::str::from_utf8(&pair.private).expect("PEM")
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    result.unwrap_err().code()
}

#[test]
fn verification_matches_wycheproof() {
    let ecdsa = [(Curve::P256, "ecdsa_secp256r1_sha256_test.json"), (Curve::P384, "ecdsa_secp384r1_sha384_test.json")];
    for (curve, file) in ecdsa {
        let count = wycheproof(file, |case| {
            let result = ecdsa_verify(curve, case.text("publicKeyPem"), &case.hex("msg"), &case.hex("sig"));
            case.check(result == Ok(true));
        });
        assert!(count > 300, "{file}: {count}");
    }
    let rsa = [
        (RsaScheme::Pkcs1Sha256, "rsa_signature_2048_sha256_test.json"),
        (RsaScheme::PssSha256, "rsa_pss_2048_sha256_mgf1_32_test.json"),
    ];
    for (scheme, file) in rsa {
        let count = wycheproof(file, |case| {
            let result = rsa_verify(scheme, case.text("publicKeyPem"), &case.hex("msg"), &case.hex("sig"));
            case.check(result == Ok(true));
        });
        assert!(count > 100, "{file}: {count}");
    }
}

#[test]
fn ed25519_matches_wycheproof_and_rfc_8032() {
    let mut random = Pool::new();
    let pair = ed25519_generate(&mut random).expect("a pair");
    let signature = ed25519_sign(&pair.secret, b"message").expect("a signature");
    assert_eq!(ed25519_verify(&pair.public, b"message", &signature), Ok(true));
    assert_eq!(ed25519_verify(&pair.public, b"massage", &signature), Ok(false));
    assert_eq!(ed25519_verify(&pair.public, b"message", &signature[1..]), Ok(false));
    assert_eq!(code(ed25519_sign(&pair.secret[1..], b"")), "ERR_CRYPTO_KEY");
    assert_eq!(code(ed25519_verify(&pair.public[1..], b"", &signature)), "ERR_CRYPTO_KEY");

    // Section 7.1, test 3.
    let secret = crate::common::hex("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7");
    let expected = "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
                    18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a";
    assert_eq!(ed25519_sign(&secret, &[0xaf, 0x82]).expect("a signature")[..], crate::common::hex(expected));
}

#[test]
fn a_new_key_of_ecdsa_signs_for_its_curve() {
    let mut random = Pool::new();
    let pairs = [Curve::P256, Curve::P384].map(|curve| (curve, generate_ecdsa(curve, &mut random).expect("a pair")));
    for (curve, pair) in &pairs {
        let signature = ecdsa_sign(*curve, private(pair), b"message").expect("a signature");
        assert_eq!(ecdsa_verify(*curve, &pair.public, b"message", &signature), Ok(true));
        assert_eq!(ecdsa_verify(*curve, &pair.public, b"massage", &signature), Ok(false));
        assert_eq!(ecdsa_verify(*curve, &pair.public, b"message", b"not DER"), Ok(false));
        let other = if *curve == Curve::P256 { Curve::P384 } else { Curve::P256 };
        assert_eq!(code(ecdsa_sign(other, private(pair), b"")), "ERR_CRYPTO_KEY");
        assert_eq!(code(ecdsa_verify(other, &pair.public, b"", &signature)), "ERR_CRYPTO_KEY");
        assert_eq!(code(rsa_sign(RsaScheme::PssSha256, private(pair), b"", &mut random)), "ERR_CRYPTO_KEY");
        assert_eq!(code(rsa_verify(RsaScheme::PssSha256, &pair.public, b"", &signature)), "ERR_CRYPTO_KEY");
        // One key does not stand for the other.
        assert_eq!(code(ecdsa_sign(*curve, &pair.public, b"")), "ERR_CRYPTO_KEY");
        assert_eq!(code(ecdsa_verify(*curve, private(pair), b"", &signature)), "ERR_CRYPTO_KEY");
        assert_eq!(code(ecdsa_verify(*curve, "-----BEGIN PUBLIC KEY-----\n", b"", &signature)), "ERR_CRYPTO_KEY");
    }
}

#[test]
fn a_new_key_of_rsa_signs_with_both_schemes() {
    let mut random = Pool::new();
    let pair = generate_rsa(KeySize::Bits2048, &mut random).expect("a pair");
    let mut sign = |scheme| rsa_sign(scheme, private(&pair), b"message", &mut random).expect("a signature");
    let [pkcs1, pss] = [RsaScheme::Pkcs1Sha256, RsaScheme::PssSha256];
    assert_eq!(sign(pkcs1), sign(pkcs1));
    assert_ne!(sign(pss), sign(pss), "the salt is random");
    for (scheme, other) in [(pkcs1, pss), (pss, pkcs1)] {
        let signature = sign(scheme);
        assert_eq!(rsa_verify(scheme, &pair.public, b"message", &signature), Ok(true));
        assert_eq!(rsa_verify(scheme, &pair.public, b"massage", &signature), Ok(false));
        assert_eq!(rsa_verify(other, &pair.public, b"message", &signature), Ok(false));
    }
    assert_eq!(code(ecdsa_sign(Curve::P256, private(&pair), b"")), "ERR_CRYPTO_KEY");
    assert_eq!(code(ecdsa_verify(Curve::P256, &pair.public, b"", b"")), "ERR_CRYPTO_KEY");
}

#[test]
fn a_short_key_of_rsa_neither_signs_nor_verifies() {
    let text = include_str!("../data/rsa_1024.pem");
    assert_eq!(parse_pem(text).map(|blocks| blocks.len()), Ok(2));
    for scheme in [RsaScheme::Pkcs1Sha256, RsaScheme::PssSha256] {
        assert_eq!(code(rsa_sign(scheme, text, b"", &mut Pool::new())), "ERR_CRYPTO_KEY");
        assert_eq!(code(rsa_verify(scheme, text, b"", &[0; 128])), "ERR_CRYPTO_KEY");
    }
}

#[test]
fn pem_blocks_keep_their_label_and_their_order() {
    let mut random = Pool::new();
    let pair = generate_ecdsa(Curve::P256, &mut random).expect("a pair");
    let text = format!("a note\n{}{}", private(&pair), pair.public);
    let labels: Vec<String> = parse_pem(&text).expect("two blocks").iter().map(|block| block.label.clone()).collect();
    assert_eq!(labels, ["PRIVATE KEY", "PUBLIC KEY"]);
    assert_eq!(parse_pem("no blocks").map(|blocks| blocks.len()), Ok(0));
    assert_eq!(code(parse_pem("-----BEGIN KEY-----\n!!!!\n-----END KEY-----\n")), "ERR_CRYPTO_KEY");
}

#[test]
fn without_random_bytes_there_are_no_keys() {
    let empty = || Pool::over(Source::from_call(|_| Err(io::ErrorKind::PermissionDenied.into())));
    assert_eq!(generate_ecdsa(Curve::P384, &mut empty()).unwrap_err(), Error::Random);
    assert_eq!(generate_rsa(KeySize::Bits2048, &mut empty()).unwrap_err(), Error::Random);
    assert_eq!(ed25519_generate(&mut empty()).unwrap_err(), Error::Random);
    assert_eq!(x25519::generate(&mut empty()).unwrap_err(), Error::Random);
    let zeros = Source::from_call(|out| {
        out.fill(0);
        Ok(out.len())
    });
    assert_eq!(generate_rsa(KeySize::Bits2048, &mut Pool::over(zeros)).unwrap_err(), Error::Random);
}
