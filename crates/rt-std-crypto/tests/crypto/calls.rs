//! The operations by their number, as the TypeScript half asks for them.

use rt_std_crypto::Error;
use rt_std_crypto::call::{Arguments, Operation, hash_algorithm, run};
use rt_std_crypto::random::Pool;

use crate::common::hex;

const NATIVE: &str = include_str!("../../../../std/crypto/native.ts");
/// The program half of Web Crypto, the only one that asks for [`Operation::Subtle`].
const WEB: &str = include_str!("../../../../std/web/crypto_call.ts");

fn call(operation: Operation, parts: &[&[u8]], numbers: &[i64]) -> Result<Vec<u8>, Error> {
    run(operation, &Arguments { parts, numbers, memory_kib: 1 << 10 }, &mut Pool::new()).map(|bytes| bytes.to_vec())
}

/// The name of a variant as the constant of a program: `HmacSign` is `HMAC_SIGN`.
fn constant(operation: Operation) -> String {
    let mut name = String::new();
    for (at, letter) in format!("{operation:?}").char_indices() {
        if at > 0 && letter.is_ascii_uppercase() {
            name.push('_');
        }
        name.push(letter.to_ascii_uppercase());
    }
    name
}

#[test]
fn the_program_has_the_same_numbers() {
    for (number, operation) in Operation::ALL.into_iter().enumerate() {
        if operation == Operation::Subtle {
            assert!(WEB.contains(&format!("\nconst SUBTLE: i32 = {number};\n")));
            continue;
        }
        let line = format!("export const {}: i32 = {number};", constant(operation));
        assert!(NATIVE.lines().any(|written| written == line), "native.ts does not have `{line}`");
    }
    let written = NATIVE.lines().filter(|line| line.starts_with("export const ")).count();
    assert_eq!(written, Operation::ALL.len() - 1);
}

#[test]
fn a_hash_and_its_mac() {
    let empty = hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(call(Operation::Hash, &[b""], &[0]), Ok(empty));
    assert!(matches!(call(Operation::Hash, &[b""], &[4]), Err(Error::Input(_))));
    let mac = call(Operation::HmacSign, &[b"key", b"data"], &[2]).expect("a mac");
    assert_eq!(call(Operation::HmacVerify, &[b"key", b"data", &mac], &[2]), Ok(vec![1]));
    assert_eq!(call(Operation::HmacVerify, &[b"key", b"other", &mac], &[2]), Ok(vec![0]));
    let keyed = call(Operation::Blake3, &[b"data", &[7; 32]], &[16]).expect("a keyed hash");
    assert_eq!(keyed.len(), 16);
    assert_ne!(call(Operation::Blake3, &[b"data"], &[16]), Ok(keyed));
    assert!(matches!(call(Operation::Blake3, &[b"data"], &[-1]), Err(Error::Input(_))));
    assert_eq!((hash_algorithm(3).is_some(), hash_algorithm(4), hash_algorithm(-1)), (true, None, None));
}

#[test]
fn what_is_encrypted_opens_with_its_key_alone() {
    let (key, nonce) = ([1; 32], [2; 12]);
    let ciphertext = call(Operation::AeadEncrypt, &[&key, &nonce, b"text", b"with"], &[0]).expect("a ciphertext");
    let opened = |aad: &[u8]| call(Operation::AeadDecrypt, &[&key, &nonce, &ciphertext, aad], &[0]);
    assert_eq!((opened(b"with"), opened(b"other")), (Ok(b"text".to_vec()), Err(Error::Auth)));
    let token = call(Operation::AeadSeal, &[&key, b"text", b""], &[]).expect("a token");
    assert_eq!(call(Operation::AeadOpen, &[&key, &token, b""], &[]), Ok(b"text".to_vec()));
    assert_eq!(call(Operation::AeadOpen, &[&key, &[0xFF], b""], &[]), Err(Error::Auth));
}

#[test]
fn the_signatures_of_each_algorithm() {
    let secret = call(Operation::RandomBytes, &[], &[32]).expect("a secret key");
    let public = call(Operation::Ed25519Public, &[&secret], &[]).expect("a public key");
    let signature = call(Operation::Ed25519Sign, &[&secret, b"text"], &[]).expect("a signature");
    assert_eq!(call(Operation::Ed25519Verify, &[&public, b"text", &signature], &[]), Ok(vec![1]));
    let pems = [
        (call(Operation::GenerateEcdsa, &[], &[1]), Operation::EcdsaSign, Operation::EcdsaVerify),
        (call(Operation::GenerateRsa, &[], &[2048]), Operation::RsaSign, Operation::RsaVerify),
    ];
    for (pair, sign, verify) in pems {
        let pair = String::from_utf8(pair.expect("a pair")).expect("a text");
        let (private, public) = pair.split_at(pair.find("-----BEGIN PUBLIC KEY").expect("a public key"));
        let signature = call(sign, &[private.as_bytes(), b"text"], &[1]).expect("a signature");
        let verified = |message: &[u8]| call(verify, &[public.as_bytes(), message, &signature], &[1]);
        assert_eq!((verified(b"text"), verified(b"other")), (Ok(vec![1]), Ok(vec![0])));
    }
    assert!(matches!(call(Operation::GenerateRsa, &[], &[1024]), Err(Error::Input(_))));
}

#[test]
fn the_keys_from_other_keys() {
    let other = [9; 32];
    let public = call(Operation::X25519Public, &[&other], &[]).expect("a public key");
    let shared = call(Operation::X25519Agree, &[&[3; 32], &public], &[]).expect("a secret");
    let own = call(Operation::X25519Public, &[&[3; 32]], &[]).expect("a public key");
    assert_eq!(call(Operation::X25519Agree, &[&other, &own], &[]), Ok(shared));
    assert_eq!(call(Operation::Hkdf, &[b"key", b"salt", b"info"], &[0, 42]).map(|key| key.len()), Ok(42));
    assert_eq!(call(Operation::Pbkdf2, &[b"key", b"salt"], &[1, 2, 20]).map(|key| key.len()), Ok(20));
    assert!(matches!(call(Operation::Pbkdf2, &[b"key", b"salt"], &[1, -2, 20]), Err(Error::Input(_))));
    assert_eq!(call(Operation::Argon2id, &[b"key", b"saltsalt"], &[64, 1, 2, 24]).map(|key| key.len()), Ok(24));
    assert!(matches!(call(Operation::Argon2id, &[b"key", b"saltsalt"], &[2048, 1, 1, 24]), Err(Error::Input(_))));
}

#[test]
fn the_random_values() {
    let number = call(Operation::RandomInt, &[], &[-5, -4]).expect("a number");
    assert_eq!(number, (-5_i64).to_le_bytes());
    assert_eq!(call(Operation::RandomToken, &[], &[3]).map(|token| token.len()), Ok(4));
    for version in [4, 7] {
        let uuid = call(Operation::RandomUuid, &[], &[version]).expect("a UUID");
        assert_eq!((uuid.len(), i64::from(uuid[14] - b'0')), (36, version));
    }
    assert!(matches!(call(Operation::RandomBytes, &[], &[-1]), Err(Error::Input(_))));
}

#[test]
fn every_core_has_the_key_of_the_process() {
    let key = || std::thread::spawn(|| call(Operation::ProcessKey, &[], &[])).join().expect("a thread");
    let first = key().expect("a key");
    assert_eq!(first.len(), 32);
    assert_ne!(first, [0; 32]);
    assert_eq!(key(), Ok(first));
    assert!(Operation::ProcessKey.gives_secret());
}

#[test]
fn the_blocks_of_a_pem() {
    let text = b"note\n-----BEGIN A-----\nAQI=\n-----END A-----\n-----BEGIN B C-----\nAw==\n-----END B C-----\n";
    let blocks = call(Operation::ParsePem, &[text], &[]).expect("blocks");
    assert_eq!(blocks, b"\x01\0\0\0A\x02\0\0\0\x01\x02\x03\0\0\0B C\x01\0\0\0\x03");
    for bad in [&b"-----BEGIN A-----\n"[..], b"-----BEGIN A-----\n-----END A-----\n"] {
        assert_eq!(call(Operation::ParsePem, &[bad], &[]), Err(Error::Key("malformed PEM")));
    }
}

#[test]
fn every_operation_of_a_key_says_so() {
    let silent = Operation::ALL.into_iter().filter(|operation| operation.secret_part().is_none());
    let silent: Vec<String> = silent.map(constant).collect();
    let expected = "HASH ED25519_VERIFY ECDSA_VERIFY RSA_VERIFY RANDOM_BYTES RANDOM_INT RANDOM_TOKEN RANDOM_UUID \
                    GENERATE_ECDSA GENERATE_RSA PROCESS_KEY";
    assert_eq!(silent.join(" "), expected);
    let secret = Operation::ALL.into_iter().filter(|operation| operation.gives_secret()).count();
    assert_eq!(secret, 12);
}

/// What `rt:auth` asks for: the first code of RFC 4226, a hash of `rust-bcrypt` and the vector of RFC 7914.
#[test]
fn the_operations_of_authentication() {
    let mac = call(Operation::HmacSha1, &[b"12345678901234567890", &[0; 8]], &[]);
    assert_eq!(mac, Ok(hex("cc93cf18508d94934c64b65d8ba7667fb7cde4b0")));
    let salt = [0x14, 0x4b, 0x3d, 0x69, 0x1a, 0x7b, 0x4e, 0xcf, 0x39, 0xcf, 0x73, 0x5c, 0x7f, 0xa7, 0xa7, 0x9c];
    let hash = call(Operation::Bcrypt, &[b"", &salt], &[6]);
    assert_eq!(hash, Ok(hex("557e94f34bf286e8719a26be94ac1e16d95ef9f819dee0")));
    assert!(matches!(call(Operation::Bcrypt, &[b"", &salt], &[3]), Err(Error::Input(_))));
    assert!(matches!(call(Operation::Bcrypt, &[b"", b"salt"], &[6]), Err(Error::Input(_))));
    let key = call(Operation::Scrypt, &[b"", b""], &[4, 1, 1, 64]);
    let expected = "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442\
                    fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906";
    assert_eq!(key, Ok(hex(expected)));
    // 1 MiB is what the test gives; then a cost that scrypt does not take, and no length.
    for numbers in [[14, 8, 1, 64], [300, 8, 1, 64], [4, 1, 1, 0]] {
        assert!(matches!(call(Operation::Scrypt, &[b"", b""], &numbers), Err(Error::Input(_))), "{numbers:?}");
    }
}
