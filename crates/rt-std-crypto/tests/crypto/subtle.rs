//! What `crypto.subtle` asks for, against Wycheproof, the RFCs and itself.

use rt_crypto::ec::{NamedCurve, ecdsa_sig_from_der};
use rt_std_crypto::Error;
use rt_std_crypto::random::Pool;
use rt_std_crypto::subtle::{Operation, run};

use crate::common::{Case, hex, wycheproof};

const NATIVE: &str = include_str!("../../../../std/web/crypto_call.ts");

// The numbers of the algorithms, as `std/web/` writes them.
const RSA: i64 = 0;
const P256: i64 = 1;
const P384: i64 = 2;
const ED25519: i64 = 3;
const X25519: i64 = 4;
const SHA1: i64 = 0;
const SHA256: i64 = 1;
const SHA384: i64 = 2;
const SHA512: i64 = 3;
const PKCS1: i64 = 0;
const PSS: i64 = 1;
const CBC: i64 = 0;
const CTR: i64 = 1;
const GCM: i64 = 2;
const WRAP: i64 = 3;
const RAW: i64 = 0;
const SPKI: i64 = 1;
const PKCS8: i64 = 2;

fn call(operation: Operation, parts: &[&[u8]], numbers: &[i64]) -> Result<Vec<u8>, Error> {
    let number = Operation::ALL.iter().position(|known| *known == operation).expect("a number");
    let numbers = [&[i64::try_from(number).expect("a number")], numbers].concat();
    run(parts, &numbers, &mut Pool::new()).map(|bytes| bytes.to_vec())
}

fn fields(answer: &[u8]) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    let mut rest = answer;
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let (field, after) = after.split_at(usize::try_from(u32::from_le_bytes(*length)).expect("a length"));
        all.push(field.to_vec());
        rest = after;
    }
    all
}

/// A new private key of `kind` and its public one.
fn pair(kind: i64) -> (Vec<u8>, Vec<u8>) {
    let made = fields(&call(Operation::Generate, &[], &[kind, 2048]).expect("a pair"));
    let [private, public] = <[Vec<u8>; 2]>::try_from(made).expect("two keys");
    (private, public)
}

fn is_input<T>(result: &Result<T, Error>) -> bool {
    matches!(result, Err(Error::Input(_)))
}

fn is_key<T>(result: &Result<T, Error>) -> bool {
    matches!(result, Err(Error::Key(_)))
}

#[test]
fn the_program_has_the_same_numbers() {
    for (number, operation) in Operation::ALL.into_iter().enumerate() {
        let mut name = String::new();
        for (at, letter) in format!("{operation:?}").char_indices() {
            if at > 0 && letter.is_ascii_uppercase() {
                name.push('_');
            }
            name.push(letter.to_ascii_uppercase());
        }
        let line = format!("export const {name} = {number};");
        assert!(NATIVE.lines().any(|written| written == line), "crypto_call.ts does not have `{line}`");
    }
    assert!(is_input(&run(&[], &[17], &mut Pool::new())) && is_input(&run(&[], &[], &mut Pool::new())));
}

#[test]
fn the_ciphers_match_wycheproof() {
    let decrypts = |case: &Case<'_>, parts: &[&[u8]], numbers: &[i64]| {
        let plain = call(Operation::AesDecrypt, parts, numbers);
        case.check(plain.as_ref() == Ok(&case.hex("msg")));
        if case.text("result") == "valid" {
            let sealed = call(Operation::AesEncrypt, &[parts[0], parts[1], &case.hex("msg"), parts[3]], numbers);
            assert_eq!(sealed.as_deref(), Ok(parts[2]), "case {}", case.number("tcId"));
        }
    };
    let count = wycheproof("aes_gcm_test.json", |case| {
        let sealed = [case.hex("ct"), case.hex("tag")].concat();
        decrypts(case, &[&case.hex("key"), &case.hex("iv"), &sealed, &case.hex("aad")], &[GCM, 128]);
    });
    assert!(count > 200, "{count}");
    let count = wycheproof("aes_cbc_pkcs5_test.json", |case| {
        decrypts(case, &[&case.hex("key"), &case.hex("iv"), &case.hex("ct"), b""], &[CBC, 0]);
    });
    assert!(count > 100, "{count}");
    let count = wycheproof("aes_wrap_test.json", |case| {
        decrypts(case, &[&case.hex("key"), b"", &case.hex("ct"), b""], &[WRAP, 0]);
    });
    assert!(count > 100, "{count}");
}

#[test]
fn the_other_algorithms_match_wycheproof() {
    let macs = [(SHA1, "hmac_sha1"), (SHA256, "hmac_sha256"), (SHA384, "hmac_sha384"), (SHA512, "hmac_sha512")];
    for (hash, file) in macs {
        wycheproof(&format!("{file}_test.json"), |case| {
            let mac = call(Operation::HmacSign, &[&case.hex("key"), &case.hex("msg")], &[hash]).expect("a mac");
            // Some groups of the file cut the tag.
            case.check(mac[..case.number("tagSize") / 8] == case.hex("tag")[..]);
        });
    }
    for (hash, file) in [(SHA256, "hkdf_sha256"), (SHA384, "hkdf_sha384"), (SHA512, "hkdf_sha512")] {
        wycheproof(&format!("{file}_test.json"), |case| {
            let numbers = [hash, i64::try_from(case.number("size")).expect("a size")];
            let made = call(Operation::Hkdf, &[&case.hex("ikm"), &case.hex("salt"), &case.hex("info")], &numbers);
            case.check(made == Ok(case.hex("okm")));
        });
    }
    let slow = [(SHA1, "pbkdf2_hmacsha1"), (SHA256, "pbkdf2_hmacsha256"), (SHA512, "pbkdf2_hmacsha512")];
    for (hash, file) in slow {
        wycheproof(&format!("{file}_test.json"), |case| {
            if case.number("iterationCount") <= 4096 {
                let of = |name| i64::try_from(case.number(name)).expect("a number");
                let numbers = [hash, of("iterationCount"), of("dkLen")];
                let made = call(Operation::Pbkdf2, &[&case.hex("password"), &case.hex("salt")], &numbers);
                case.check(made == Ok(case.hex("dk")));
            }
        });
    }
}

#[test]
fn the_signatures_match_wycheproof() {
    let public = |case: &Case<'_>, kind| {
        call(Operation::Import, &[&case.hex("publicKeyDer")], &[SPKI, kind]).expect("a public key")
    };
    let verified = |parts: &[&[u8]], numbers: &[i64]| call(Operation::Verify, parts, numbers) == Ok(vec![1]);
    let curves = [
        (P256, NamedCurve::P256, SHA256, "ecdsa_secp256r1_sha256_test.json"),
        (P384, NamedCurve::P384, SHA384, "ecdsa_secp384r1_sha384_test.json"),
    ];
    for (kind, curve, hash, file) in curves {
        wycheproof(file, |case| {
            let raw = ecdsa_sig_from_der(curve, &case.hex("sig"));
            let is_right =
                raw.is_some_and(|raw| verified(&[&public(case, kind), &case.hex("msg"), raw.as_ref()], &[kind, hash]));
            case.check(is_right);
        });
    }
    wycheproof("ed25519_test.json", |case| {
        case.check(verified(&[&public(case, ED25519), &case.hex("msg"), &case.hex("sig")], &[ED25519]));
    });
    for (numbers, file) in [
        ([RSA, SHA256, PKCS1, 0], "rsa_signature_2048_sha256_test.json"),
        ([RSA, SHA256, PSS, 32], "rsa_pss_2048_sha256_mgf1_32_test.json"),
    ] {
        wycheproof(file, |case| {
            case.check(verified(&[&public(case, RSA), &case.hex("msg"), &case.hex("sig")], &numbers));
        });
    }
}

#[test]
fn the_shared_secrets_and_the_messages_of_rsa_match_wycheproof() {
    for (kind, length, file) in
        [(P256, 32, "ecdh_secp256r1_ecpoint_test.json"), (P384, 48, "ecdh_secp384r1_ecpoint_test.json")]
    {
        wycheproof(file, |case| {
            let mut private = vec![0; length];
            let written = case.hex("private");
            let written = &written[written.len().saturating_sub(length)..];
            private[length - written.len()..].copy_from_slice(written);
            let secret = call(Operation::Import, &[&case.hex("public")], &[RAW, kind])
                .and_then(|public| call(Operation::Agree, &[&private, &public], &[kind]));
            case.check(secret == Ok(case.hex("shared")));
        });
    }
    wycheproof("x25519_test.json", |case| {
        let secret = call(Operation::Agree, &[&case.hex("private"), &case.hex("public")], &[X25519]);
        case.check(secret == Ok(case.hex("shared")));
    });
    wycheproof("rsa_oaep_2048_sha256_mgf1sha256_test.json", |case| {
        let key = call(Operation::Import, &[&case.hex("privateKeyPkcs8")], &[PKCS8, RSA]).expect("a private key");
        let message = call(Operation::RsaDecrypt, &[&key, &case.hex("ct"), &case.hex("label")], &[SHA256]);
        case.check(message == Ok(case.hex("msg")));
    });
}

#[test]
fn a_new_key_goes_through_every_format() {
    for kind in [RSA, P256, P384, ED25519, X25519] {
        let (private, public) = pair(kind);
        for (material, format, is_private) in [(&private, PKCS8, 1), (&public, SPKI, 0)] {
            let written = call(Operation::Export, &[material], &[format, kind]).expect("a format");
            assert_eq!(call(Operation::Import, &[&written], &[format, kind]).as_ref(), Ok(material), "{kind}");
            assert!(is_key(&call(Operation::Import, &[&written[1..]], &[format, kind])));
            for other in [RSA, P256, P384, ED25519, X25519].into_iter().filter(|other| *other != kind) {
                assert!(is_key(&call(Operation::Import, &[&written], &[format, other])), "{kind} {other}");
            }
            let numbers = fields(&call(Operation::ExportFields, &[material], &[kind, is_private]).expect("numbers"));
            let parts: Vec<&[u8]> = numbers.iter().map(Vec::as_slice).collect();
            assert_eq!(call(Operation::ImportFields, &parts, &[kind, is_private]).as_ref(), Ok(material), "{kind}");
            assert!(is_key(&call(Operation::ImportFields, &parts[..1], &[kind, 1])));
        }
        if kind != RSA {
            let raw = call(Operation::Export, &[&public], &[RAW, kind]).expect("the bytes");
            assert_eq!(call(Operation::Import, &[&raw], &[RAW, kind]).as_ref(), Ok(&public));
            assert!(is_key(&call(Operation::Import, &[&raw[1..]], &[RAW, kind])));
        }
    }
}

#[test]
fn the_numbers_of_a_key_are_one_key() {
    for kind in [P256, X25519] {
        let ((private, _), (_, other)) = (pair(kind), pair(kind));
        let numbers = fields(&call(Operation::ExportFields, &[&other], &[kind, 0]).expect("numbers"));
        let parts: Vec<&[u8]> = numbers.iter().map(Vec::as_slice).chain([&private[..]]).collect();
        assert!(is_key(&call(Operation::ImportFields, &parts, &[kind, 1])), "{kind}");
    }
    let (_, public) = pair(RSA);
    let numbers = fields(&call(Operation::ExportFields, &[&public], &[RSA, 0]).expect("numbers"));
    let padded = [&[0], &numbers[0][..]].concat();
    assert!(is_key(&call(Operation::ImportFields, &[&padded, &numbers[1]], &[RSA, 0])));
    assert!(is_key(&call(Operation::ImportFields, &[&numbers[0], b""], &[RSA, 0])));
}

#[test]
fn each_kind_of_key_signs() {
    let signers = [
        ([RSA, SHA1, PKCS1, 0], 256),
        ([RSA, SHA512, PSS, 64], 256),
        ([RSA, SHA256, PSS, 0], 256),
        ([P256, SHA512, 0, 0], 64),
        ([P384, SHA1, 0, 0], 96),
        ([ED25519, 0, 0, 0], 64),
    ];
    for (numbers, length) in signers {
        let (private, public) = pair(numbers[0]);
        let signature = call(Operation::Sign, &[&private, b"text"], &numbers).expect("a signature");
        assert_eq!(signature.len(), length);
        let verified = |message: &[u8]| call(Operation::Verify, &[&public, message, &signature], &numbers);
        assert_eq!((verified(b"text"), verified(b"other")), (Ok(vec![1]), Ok(vec![0])), "{numbers:?}");
    }
    let (private, public) = pair(RSA);
    assert!(is_input(&call(Operation::Sign, &[&private, b""], &[RSA, SHA256, PSS, 230])));
    assert!(is_input(&call(Operation::Sign, &[&private, b""], &[RSA, SHA256, PSS, -1])));
    assert_eq!(call(Operation::Verify, &[&public, b"", &[1; 256]], &[RSA, SHA256, PSS, -1]), Ok(vec![0]));
    assert!(is_input(&call(Operation::Sign, &[&[1; 32], b""], &[X25519])));
    assert!(is_input(&call(Operation::Verify, &[&[1; 32], b"", b""], &[X25519])));
    assert!(is_key(&call(Operation::Sign, &[&[0; 32], b""], &[P256, SHA256])));
    assert!(is_key(&call(Operation::Sign, &[&[0; 31], b""], &[ED25519])));
    let mac = call(Operation::HmacSign, &[b"key", b"text"], &[SHA384]).expect("a mac");
    assert_eq!(call(Operation::HmacVerify, &[b"key", b"text", &mac], &[SHA384]), Ok(vec![1]));
    assert_eq!(call(Operation::HmacVerify, &[b"key", b"text", &mac[1..]], &[SHA384]), Ok(vec![0]));
}

#[test]
fn a_counter_goes_round_in_its_bits() {
    let (key, last, zeros) = ([7; 16], [0xff; 16], [0; 40]);
    let stream = |counter: &[u8], bits| call(Operation::AesEncrypt, &[&key, counter, &zeros], &[CTR, bits]);
    let short = stream(&last, 2).expect("a stream");
    let mut start = last;
    start[15] = 0xfc;
    assert_eq!(short[16..], stream(&start, 2).expect("a stream")[..24]);
    assert_eq!(stream(&last, 128).expect("a stream")[16..], stream(&[0; 16], 128).expect("a stream")[..24]);
    assert_eq!(call(Operation::AesDecrypt, &[&key, &last, &short], &[CTR, 2]), Ok(zeros.to_vec()));
    assert!([1, 0, 129, -1].into_iter().all(|bits| is_input(&stream(&last, bits))));
    assert!(is_input(&stream(&last[1..], 64)));
}

#[test]
fn a_short_tag_of_gcm_is_checked() {
    let (key, vector) = ([7; 32], [1; 12]);
    let whole = call(Operation::AesEncrypt, &[&key, &vector, b"text", b"with"], &[GCM, 128]).expect("a ciphertext");
    for bits in [32, 64, 96, 104, 112, 120] {
        let seal = |aad: &[u8]| call(Operation::AesEncrypt, &[&key, &vector, b"text", aad], &[GCM, bits]);
        let mut sealed = seal(b"with").expect("a ciphertext");
        assert_eq!(sealed, whole[..sealed.len()]);
        let opened =
            |sealed: &[u8], aad: &[u8]| call(Operation::AesDecrypt, &[&key, &vector, sealed, aad], &[GCM, bits]);
        assert_eq!(opened(&sealed, b"with"), Ok(b"text".to_vec()));
        assert_eq!(opened(&sealed, b"else"), Err(Error::Auth));
        assert_eq!(opened(&sealed[..3], b"with"), Err(Error::Auth));
        sealed[0] ^= 1;
        assert_eq!(opened(&sealed, b"with"), Err(Error::Auth));
    }
    assert!(is_input(&call(Operation::AesEncrypt, &[&key, &vector, b""], &[GCM, 100])));
    assert!(is_input(&call(Operation::AesEncrypt, &[&key, b"", b""], &[GCM, 128])));
    assert!(is_key(&call(Operation::AesEncrypt, &[&key[1..], &vector, b""], &[GCM, 128])));
    assert!(is_input(&call(Operation::AesEncrypt, &[&key, b"", b"short"], &[WRAP, 0])));
    assert!(is_input(&call(Operation::AesEncrypt, &[&key, b"short", b""], &[CBC, 0])));
}

#[test]
fn a_message_for_a_key_of_rsa() {
    let (private, public) = pair(RSA);
    for hash in [SHA1, SHA256, SHA384, SHA512] {
        let sealed = call(Operation::RsaEncrypt, &[&public, b"text", b"label"], &[hash]).expect("a ciphertext");
        let opened = |label: &[u8]| call(Operation::RsaDecrypt, &[&private, &sealed, label], &[hash]);
        assert_eq!((opened(b"label"), opened(b"")), (Ok(b"text".to_vec()), Err(Error::Auth)));
    }
    assert!(is_input(&call(Operation::RsaEncrypt, &[&public, &[1; 191]], &[SHA256])));
    assert!(is_key(&call(Operation::RsaEncrypt, &[&private, b""], &[SHA256])));
    assert!(is_key(&call(Operation::RsaDecrypt, &[&public, b""], &[SHA256])));
}

#[test]
fn what_a_derivation_and_a_new_key_refuse() {
    assert!(is_input(&call(Operation::Hkdf, &[b"key"], &[SHA256, 32 * 255 + 1])));
    assert!(is_input(&call(Operation::Hkdf, &[b"key"], &[SHA256, -1])));
    assert!(is_input(&call(Operation::Pbkdf2, &[b"key", b"salt"], &[SHA256, 0, 32])));
    assert!(is_input(&call(Operation::Pbkdf2, &[b"key", b"salt"], &[SHA256, 1, 1 << 40])));
    assert!(is_input(&call(Operation::Agree, &[&[1; 32], &[1; 32]], &[ED25519])));
    assert!(is_input(&call(Operation::Agree, &[&[1; 32], &[0; 32]], &[X25519])));
    assert!(is_input(&call(Operation::Generate, &[], &[RSA, 1024])));
    assert!(is_input(&call(Operation::Generate, &[], &[5])));
    // Test 6 of RFC 5869, with SHA-1 and neither salt nor context.
    let secret = hex("0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b");
    let expected = "0ac1af7002b3d761d1e55298da9d0506b9ae52057220a306e07b6b87e8df21d0ea00033de03984d34918";
    assert_eq!(call(Operation::Hkdf, &[&secret], &[SHA1, 42]), Ok(hex(expected)));
    assert_eq!(call(Operation::Digest, &[b"abc"], &[SHA1]), Ok(hex("a9993e364706816aba3e25717850c26c9cd0d89d")));
}
