//! Primality (Wycheproof) and new RSA keys.

use std::convert::Infallible;

use rt_crypto::HashAlgorithm;
use rt_crypto::rsa::{GenerateError, KeyParts, KeySize, RsaPrivateKey, generate, is_prime};

use crate::common::{check, hex, wycheproof};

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
fn primality_matches_wycheproof() {
    let mut random = noise(1);
    let mut negative = 0;
    let n = wycheproof("primality_test.json", |c| {
        let value = c.hex("value");
        // The values have a sign, which `is_prime` does not take: 0xfe595731 is prime and the number of the file is not.
        if value[0] >= 0x80 {
            negative += 1;
            return;
        }
        let Ok(prime) = is_prime(&value, &mut random);
        check(c, prime);
    });
    assert_eq!((n, negative), (317, 14));
}

#[test]
fn small_numbers_are_prime_when_no_smaller_one_divides_them() {
    let mut random = noise(2);
    for number in 0..5000_u32 {
        let expected = number > 1 && (2..number).all(|divisor| !number.is_multiple_of(divisor));
        assert_eq!(is_prime(&number.to_be_bytes(), &mut random), Ok(expected), "{number}");
    }
    // 2^64 + 13 and 2^89 - 1 are prime, 2^67 - 1 is 193707721 by 761838257287.
    assert_eq!(is_prime(&((1_u128 << 64) + 13).to_be_bytes(), &mut random), Ok(true));
    assert_eq!(is_prime(&((1_u128 << 89) - 1).to_be_bytes(), &mut random), Ok(true));
    assert_eq!(is_prime(&((1_u128 << 67) - 1).to_be_bytes(), &mut random), Ok(false));
}

fn sign_and_verify(parts: &KeyParts) {
    let hash = HashAlgorithm::Sha256;
    assert!(parts.n[0] >= 0x80, "a modulus with all its bits");
    // The exponent of the whole modulus and those of the primes give the same signature.
    let whole = RsaPrivateKey::new(&parts.n, &parts.e, &parts.d).expect("a key");
    let halves = RsaPrivateKey::with_primes(&parts.n, &parts.e, &parts.d, &parts.p, &parts.q)
        .expect("its primes");
    let signature = whole.sign_pkcs1v15(hash, b"message").expect("a signature");
    assert_eq!(halves.sign_pkcs1v15(hash, b"message").as_ref(), Ok(&signature));
    assert!(whole.public_key().verify_pkcs1v15(hash, b"message", &signature));
}

#[test]
fn new_keys_of_every_length_sign() {
    for (seed, size) in [(3, KeySize::Bits2048), (4, KeySize::Bits3072), (5, KeySize::Bits4096)] {
        let Ok(parts) = generate(size, noise(seed)) else { panic!("a key of {size:?}") };
        assert_eq!(
            (parts.n.len() * 8, parts.p.len() * 16, parts.q.len() * 16),
            (size.bits(), size.bits(), size.bits())
        );
        assert!(parts.n[0] >= 0x80 && parts.p > parts.q);
        assert_eq!(parts.e, [1, 0, 1]);
        assert_eq!(format!("{parts:?}"), format!("KeyParts({} bits)", size.bits()));
        for prime in [&parts.p, &parts.q] {
            assert_eq!(is_prime(prime, noise(6)), Ok(true));
        }
        sign_and_verify(&parts);
    }
}

#[test]
fn many_keys_sign() {
    for seed in 10..30 {
        sign_and_verify(&generate(KeySize::Bits2048, noise(seed)).expect("a key"));
    }
}

#[test]
fn a_prime_whose_exponent_has_no_inverse_is_left_out() {
    // A prime that is 1 modulo 65537.
    let useless = hex(
        "c105ac0488d6dd5eca7a4fb89a1213c346c764cc778b7615eca2c24625b66d05f5ce68d3b84f45096eecfc7db6e9ec0f\
         3485d92e463b012de594ca66764d596a3ab5f1954eade223a28a09d0b9339fdd8a520c169d521300338229424843a63a\
         464533506f318a6c15566b533bbc1153e490b58b2c5ca883f6110c358044a3bd",
    );
    assert_eq!(is_prime(&useless, noise(7)), Ok(true));
    let (mut limbs, mut rest) = (useless.rchunks_exact(8), noise(8));
    let source = |bytes: &mut [u8]| match limbs.next() {
        Some(limb) => {
            bytes.copy_from_slice(limb);
            bytes.reverse();
            Ok(())
        }
        None => rest(bytes),
    };
    let parts = generate(KeySize::Bits2048, source).expect("a key");
    assert!(parts.p != useless && parts.q != useless);
    sign_and_verify(&parts);
}

#[test]
fn a_source_that_fails_or_repeats_gives_no_key() {
    let failing = |_: &mut [u8]| Err("no bytes");
    assert_eq!(generate(KeySize::Bits2048, failing).err(), Some(GenerateError::Random("no bytes")));
    let constant = |bytes: &mut [u8]| -> Result<(), Infallible> {
        bytes.fill(0);
        Ok(())
    };
    assert_eq!(generate(KeySize::Bits2048, constant).err(), Some(GenerateError::NoPrime));
    assert_eq!(is_prime(&((1_u128 << 89) - 1).to_be_bytes(), failing), Err("no bytes"));

    // The first prime comes over and over again: the second one has to be far from it.
    let prime = generate(KeySize::Bits2048, noise(3)).expect("a key").p.clone();
    let limbs: Vec<[u8; 8]> =
        prime.rchunks_exact(8).map(|limb| std::array::from_fn(|at| limb[7 - at])).collect();
    let mut at = 0;
    let repeated = |bytes: &mut [u8]| -> Result<(), Infallible> {
        bytes.copy_from_slice(&limbs[at % limbs.len()]);
        at += 1;
        Ok(())
    };
    assert_eq!(generate(KeySize::Bits2048, repeated).err(), Some(GenerateError::NoPrime));
}
