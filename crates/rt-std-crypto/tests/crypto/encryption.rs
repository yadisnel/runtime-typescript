//! Encryption that detects changes, and X25519.

use rt_std_crypto::aead::{Algorithm, TAG_LEN, decrypt, encrypt, open, seal};
use rt_std_crypto::random::Pool;
use rt_std_crypto::{Error, x25519};

use crate::common::{Case, wycheproof};

const ALL: [Algorithm; 4] =
    [Algorithm::Aes128Gcm, Algorithm::Aes256Gcm, Algorithm::ChaCha20Poly1305, Algorithm::XChaCha20Poly1305];

fn matches(algorithm: Algorithm, case: &Case<'_>) {
    let (key, nonce, aad) = (case.hex("key"), case.hex("iv"), case.hex("aad"));
    let (plaintext, sealed) = (case.hex("msg"), [case.hex("ct"), case.hex("tag")].concat());
    let opened = decrypt(algorithm, &key, &nonce, &sealed, &aad);
    if matches!(opened, Err(Error::Input(_))) {
        // Of the nonces of other lengths, only the short ones of AES-GCM are valid in the file.
        let gcm = matches!(algorithm, Algorithm::Aes128Gcm | Algorithm::Aes256Gcm);
        assert!(if gcm { nonce.len() < 12 || nonce.len() > 128 } else { nonce.len() != algorithm.nonce_len() });
        return;
    }
    case.check(opened.as_ref() == Ok(&plaintext));
    if opened.is_ok() {
        assert_eq!(encrypt(algorithm, &key, &nonce, &plaintext, &aad), Ok(sealed));
    } else {
        assert_eq!(opened, Err(Error::Auth));
    }
}

#[test]
fn every_algorithm_matches_wycheproof() {
    let mut counts = [0; 2];
    wycheproof("aes_gcm_test.json", |case| match case.number("keySize") {
        128 => {
            counts[0] += 1;
            matches(Algorithm::Aes128Gcm, case);
        }
        256 => {
            counts[1] += 1;
            matches(Algorithm::Aes256Gcm, case);
        }
        _ => {}
    });
    assert!(counts.iter().all(|count| *count > 50), "{counts:?}");
    assert!(wycheproof("chacha20_poly1305_test.json", |case| matches(Algorithm::ChaCha20Poly1305, case)) > 200);
    assert!(wycheproof("xchacha20_poly1305_test.json", |case| matches(Algorithm::XChaCha20Poly1305, case)) > 200);
}

#[test]
fn keys_and_nonces_have_their_length() {
    for algorithm in ALL {
        let (key, nonce) = (vec![1; algorithm.key_len()], vec![2; algorithm.nonce_len()]);
        let sealed = encrypt(algorithm, &key, &nonce, b"text", b"").expect("a ciphertext");
        assert_eq!(sealed.len(), 4 + TAG_LEN);
        for length in [0, 15, 17, 31, 33] {
            let result = encrypt(algorithm, &vec![1; length], &nonce, b"text", b"");
            assert_eq!(result.unwrap_err().code(), "ERR_CRYPTO_KEY", "{algorithm:?} {length}");
        }
        for length in [0, 11, 129] {
            let result = decrypt(algorithm, &key, &vec![2; length], &sealed, b"");
            assert_eq!(result.unwrap_err().code(), "ERR_CRYPTO_INPUT", "{algorithm:?} {length}");
        }
        for cut in 0..TAG_LEN {
            assert_eq!(decrypt(algorithm, &key, &nonce, &sealed[..cut], b""), Err(Error::Auth));
        }
    }
}

#[test]
fn a_sealed_text_opens_with_its_key_and_its_data_only() {
    let mut random = Pool::new();
    let key = random.bytes(32).expect("a key");
    for length in [0, 1, 2, 3, 100] {
        let plaintext = random.bytes(length).expect("a text");
        let sealed = seal(&key, &plaintext, b"aad", &mut random).expect("a sealed text");
        assert!(sealed.starts_with("v1.") && sealed.len() == 3 + (4 * (24 + length + TAG_LEN)).div_ceil(3));
        assert_eq!(open(&key, &sealed, b"aad"), Ok(plaintext.clone()));
        assert_eq!(open(&key, &sealed, b""), Err(Error::Auth));
        assert_eq!(open(&[0; 32], &sealed, b"aad"), Err(Error::Auth));
        assert_ne!(seal(&key, &plaintext, b"aad", &mut random), Ok(sealed));
    }
    assert_eq!(seal(&key[1..], b"", b"", &mut random).unwrap_err().code(), "ERR_CRYPTO_KEY");
    assert_eq!(open(&key[1..], "v1.", b"").unwrap_err().code(), "ERR_CRYPTO_KEY");
}

#[test]
fn no_other_text_opens() {
    let mut random = Pool::new();
    let key = [9; 32];
    // Lengths whose last character has bits that say nothing, and one without them.
    for plaintext in [&b"a"[..], b"ab", b"abc"] {
        let sealed = seal(&key, plaintext, b"", &mut random).expect("a sealed text");
        for at in 0..sealed.len() {
            for other in ('\0'..='\u{ff}').filter(|other| !sealed[at..].starts_with(*other)) {
                let changed = format!("{}{other}{}", &sealed[..at], &sealed[at + 1..]);
                assert_eq!(open(&key, &changed, b""), Err(Error::Auth), "{at} {other:?}");
            }
            assert_eq!(open(&key, &sealed[..at], b""), Err(Error::Auth));
        }
        for end in ["=", "==", "A", "\n", " "] {
            assert_eq!(open(&key, &format!("{sealed}{end}"), b""), Err(Error::Auth), "{end:?}");
        }
    }
}

#[test]
fn x25519_matches_wycheproof() {
    let count = wycheproof("x25519_test.json", |case| {
        let shared = x25519::agree(&case.hex("private"), &case.hex("public"));
        match shared {
            Ok(shared) => assert_eq!(*shared, case.hex("shared")),
            Err(error) => {
                assert_eq!(error.code(), "ERR_CRYPTO_KEY");
                assert!(case.hex("shared").iter().all(|byte| *byte == 0), "only a shared secret of zeros is an error");
            }
        }
    });
    assert!(count > 500, "{count}");
}

#[test]
fn two_new_pairs_share_a_secret() {
    let mut random = Pool::new();
    let [one, other] = [(); 2].map(|()| x25519::generate(&mut random).expect("a pair"));
    assert_ne!(one.public, other.public);
    assert_eq!(x25519::agree(&one.secret, &other.public), x25519::agree(&other.secret, &one.public));
    for (secret, public) in [(&one.secret[1..], &other.public[..]), (&one.secret[..], &other.public[1..])] {
        assert_eq!(x25519::agree(secret, public).unwrap_err().code(), "ERR_CRYPTO_KEY");
    }
}
