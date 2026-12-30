//! RSASSA-PKCS1-v1_5, RSASSA-PSS and RSAES-OAEP against Wycheproof.

use rt_crypto::HashAlgorithm;
use rt_crypto::rsa::{Oaep, RsaError, RsaPrivateKey, RsaPublicKey};

use crate::common::{Case, check, hex, wycheproof};

const SHA1: &str = "SHA-1";
const SHA224: &str = "SHA-224";
const SHA256: &str = "SHA-256";
const SHA384: &str = "SHA-384";
const SHA512: &str = "SHA-512";

fn hash_of(name: &str) -> HashAlgorithm {
    match name {
        SHA1 => HashAlgorithm::Sha1,
        SHA224 => HashAlgorithm::Sha224,
        SHA256 => HashAlgorithm::Sha256,
        SHA384 => HashAlgorithm::Sha384,
        SHA512 => HashAlgorithm::Sha512,
        other => panic!("hash {other}"),
    }
}

fn public_of(c: &Case<'_>) -> Option<RsaPublicKey> {
    let pk = c.group_obj("publicKey");
    let get = |k: &str| hex(pk.get(k).and_then(|v| v.as_str()).expect(k));
    RsaPublicKey::new(&get("modulus"), &get("publicExponent")).ok()
}

#[test]
fn pkcs1v15_verification_matches_wycheproof() {
    let n = wycheproof("rsa_signature_2048_sha256_test.json", |c| {
        let hash = hash_of(c.group_str("sha"));
        let ok =
            public_of(c).is_some_and(|k| k.verify_pkcs1v15(hash, &c.hex("msg"), &c.hex("sig")));
        check(c, ok);
    });
    assert!(n > 200);
}

#[test]
fn pss_verification_matches_wycheproof() {
    let n = wycheproof("rsa_pss_2048_sha256_mgf1_32_test.json", |c| {
        let hash = hash_of(c.group_str("sha"));
        assert_eq!(hash_of(c.group_str("mgfSha")), hash);
        let salt = usize::try_from(c.group_int("sLen")).expect("a salt length");
        let ok =
            public_of(c).is_some_and(|k| k.verify_pss(hash, &c.hex("msg"), salt, &c.hex("sig")));
        check(c, ok);
    });
    assert!(n > 100);
}

#[test]
fn pkcs1v15_signatures_match_wycheproof_generation_vectors() {
    let n = wycheproof("rsa_pkcs1_2048_sig_gen_test.json", |c| {
        let hash = hash_of(c.group_str("sha"));
        let pk = c.group_obj("privateKey");
        let get = |k: &str| hex(pk.get(k).and_then(|v| v.as_str()).expect(k));
        let key =
            RsaPrivateKey::new(&get("modulus"), &get("publicExponent"), &get("privateExponent"))
                .expect("key");
        let sig = key.sign_pkcs1v15(hash, &c.hex("msg"));
        check(c, sig.as_deref() == Ok(&c.hex("sig")[..]));
        let public = key.public_key();
        assert_eq!(
            public.modulus(),
            get("modulus").into_iter().skip_while(|&b| b == 0).collect::<Vec<_>>()
        );
        assert_eq!(
            public.exponent(),
            get("publicExponent").into_iter().skip_while(|&b| b == 0).collect::<Vec<_>>()
        );
        let salt = [0x5a; 32];
        let pss = key.sign_pss(HashAlgorithm::Sha256, b"m", &salt).expect("pss");
        assert!(public.verify_pss(HashAlgorithm::Sha256, b"m", 32, &pss));
        assert!(!public.verify_pss(HashAlgorithm::Sha256, b"m", 31, &pss));
        assert!(!public.verify_pss(HashAlgorithm::Sha256, b"x", 32, &pss));
        assert_eq!(public.modulus_bits(), 2048);
        assert_eq!(public.modulus_len(), 256);
        assert!(format!("{key:?}").contains("2048"));
    });
    assert!(n >= 8);
}

#[test]
fn malformed_keys_and_inputs_are_rejected() {
    let mut n = vec![0xffu8; 128];
    assert_eq!(RsaPublicKey::new(&n, &[1, 0, 1]).err(), None);
    assert_eq!(RsaPublicKey::new(&n[..100], &[1, 0, 1]).err(), Some(RsaError));
    assert_eq!(RsaPublicKey::new(&n, &[2]).err(), Some(RsaError));
    assert_eq!(RsaPublicKey::new(&n, &[1]).err(), Some(RsaError));
    n[127] = 0xfe;
    assert_eq!(RsaPublicKey::new(&n, &[1, 0, 1]).err(), Some(RsaError));
    n[127] = 0xff;
    assert_eq!(RsaPrivateKey::new(&n, &[3], &[0xff; 129]).err(), Some(RsaError));
    let k = RsaPublicKey::new(&n, &[3]).expect("key");
    assert!(!k.verify_pkcs1v15(HashAlgorithm::Sha256, b"m", &[0; 127]));
    assert!(!k.verify_pkcs1v15(HashAlgorithm::Sha256, b"m", &[0xff; 128]));
    assert!(!k.verify_pkcs1v15_digest(HashAlgorithm::Sha256, &[0; 31], &[1; 128]));
    assert!(!k.verify_pss_digest(HashAlgorithm::Sha512, &[0; 64], 64, &[1; 128]));
}

/// Decrypts each case, and encrypts its message again for the same key.
fn check_oaep(c: &Case<'_>) {
    let private = c.group_obj("privateKey");
    let get = |k: &str| hex(private.get(k).and_then(|v| v.as_str()).expect(k));
    let key = RsaPrivateKey::new(&get("modulus"), &get("publicExponent"), &get("privateExponent"))
        .expect("key");
    let label = c.hex("label");
    let (hash, mask) = (hash_of(c.group_str("sha")), hash_of(c.group_str("mgfSha")));
    let oaep = Oaep { hash, mask, label: &label };
    let message = c.hex("msg");
    let opened = key.decrypt_oaep(&oaep, &c.hex("ct"));
    check(c, opened.as_ref() == Ok(&message));
    if opened.is_ok() {
        let seed = vec![0x5a; hash.output_len()];
        let sealed = key.public_key().encrypt_oaep(&oaep, &seed, &message).expect("a ciphertext");
        assert_eq!(key.decrypt_oaep(&oaep, &sealed), Ok(message));
        let other = Oaep { label: b"another label", ..oaep };
        assert_eq!(key.decrypt_oaep(&other, &sealed), Err(RsaError));
    }
}

#[test]
fn oaep_decryption_matches_wycheproof() {
    assert_eq!(wycheproof("rsa_oaep_2048_sha256_mgf1sha256_test.json", check_oaep), 37);
    assert_eq!(wycheproof("rsa_oaep_misc_test.json", check_oaep), 395);
}

#[test]
fn oaep_rejects_what_does_not_fit() {
    let mut n = 0;
    wycheproof("rsa_oaep_2048_sha256_mgf1sha256_test.json", |c| {
        let private = c.group_obj("privateKey");
        let get = |k: &str| hex(private.get(k).and_then(|v| v.as_str()).expect(k));
        let public = RsaPublicKey::new(&get("modulus"), &get("publicExponent")).expect("key");
        let oaep = Oaep::new(HashAlgorithm::Sha256, b"");
        let longest = 256 - 2 * 32 - 2;
        assert!(public.encrypt_oaep(&oaep, &[1; 32], &vec![2; longest]).is_ok());
        assert_eq!(public.encrypt_oaep(&oaep, &[1; 32], &vec![2; longest + 1]), Err(RsaError));
        assert_eq!(public.encrypt_oaep(&oaep, &[1; 31], b""), Err(RsaError));
        n += 1;
    });
    assert_eq!(n, 37);
}
