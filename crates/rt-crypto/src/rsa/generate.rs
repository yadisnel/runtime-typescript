//! RSA keys from random primes (FIPS 186-5, section A.1.3), with the public exponent 65537.
//!
//! The candidates that are not prime take a time that depends on them, and none of them stays in the key. The time that
//! a prime takes depends on its length only.

use super::{RsaPrivateKey, to_limbs};
use crate::bigint::{self, MAX_LIMBS, Mont, add_assign, ct_is_zero, ct_lt, sub_assign};

/// The public exponent of a new key.
const EXPONENT: u64 = 65_537;
/// The rounds of Miller and Rabin: a composite number passes them with a probability under 4^-32.
const ROUNDS: usize = 32;
/// The candidates for a prime, for each bit of the modulus (FIPS 186-5, section A.1.3, steps 4.7 and 5.8). An honest
/// source needs about one for every three bits.
const CANDIDATES_PER_BIT: usize = 10;
/// The first bits in which the two primes differ.
const DIFFERENT_BITS: usize = 100;

/// The odd primes below 2000, which rule out most candidates.
const SMALL_PRIMES: [u64; 302] = {
    let mut primes = [0; 302];
    let (mut found, mut number) = (0, 3_u64);
    while found < primes.len() {
        let mut divisor = 3;
        while divisor * divisor <= number && !number.is_multiple_of(divisor) {
            divisor += 2;
        }
        if divisor * divisor > number {
            primes[found] = number;
            found += 1;
        }
        number += 2;
    }
    primes
};

/// The length of the modulus of a new key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySize {
    /// 2048 bits.
    Bits2048,
    /// 3072 bits.
    Bits3072,
    /// 4096 bits.
    Bits4096,
}

impl KeySize {
    /// The length in bits.
    #[must_use]
    pub fn bits(self) -> usize {
        match self {
            KeySize::Bits2048 => 2048,
            KeySize::Bits3072 => 3072,
            KeySize::Bits4096 => 4096,
        }
    }
}

/// Why there is no key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerateError<E> {
    /// The source of random bytes failed.
    Random(E),
    /// No candidate was prime, which only happens when the bytes are not random.
    NoPrime,
}

/// The values of `RSAPrivateKey` (RFC 8017, appendix A.1.2), big-endian. They are overwritten when dropped.
pub struct KeyParts {
    /// The modulus.
    pub n: Vec<u8>,
    /// The public exponent.
    pub e: Vec<u8>,
    /// The private exponent.
    pub d: Vec<u8>,
    /// The larger prime.
    pub p: Vec<u8>,
    /// The other prime.
    pub q: Vec<u8>,
    /// `d mod (p - 1)`.
    pub dp: Vec<u8>,
    /// `d mod (q - 1)`.
    pub dq: Vec<u8>,
    /// The inverse of `q` modulo `p`.
    pub qinv: Vec<u8>,
}

impl std::fmt::Debug for KeyParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeyParts({} bits)", 8 * self.n.len())
    }
}

impl Drop for KeyParts {
    fn drop(&mut self) {
        for part in
            [&mut self.d, &mut self.p, &mut self.q, &mut self.dp, &mut self.dq, &mut self.qinv]
        {
            part.fill(0);
            std::hint::black_box(part);
        }
    }
}

/// A secret number that is overwritten when dropped.
struct Number(Vec<u64>);

impl Drop for Number {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

/// Makes a key with the bytes that `random` writes in its argument.
///
/// # Errors
///
/// The error of `random`, or [`GenerateError::NoPrime`] when its bytes are not random.
pub fn generate<E>(
    size: KeySize,
    mut random: impl FnMut(&mut [u8]) -> Result<(), E>,
) -> Result<KeyParts, GenerateError<E>> {
    let first = prime(size, None, &mut random)?;
    let second = prime(size, Some(&first), &mut random)?;
    let larger_first = ct_lt(&first.0, &second.0) == 0;
    let (p, q) = if larger_first { (first, second) } else { (second, first) };
    let d = private_exponent(&p, &q);
    let n = product(&p.0, &q.0);
    let bytes = |a: &[u64]| {
        let mut out = vec![0; 8 * a.len()];
        bigint::to_be_bytes(a, &mut out);
        out
    };
    let mut parts = KeyParts {
        n: bytes(&n),
        e: EXPONENT.to_be_bytes()[5..].to_vec(),
        d: bytes(&d.0),
        p: bytes(&p.0),
        q: bytes(&q.0),
        dp: Vec::new(),
        dq: Vec::new(),
        qinv: Vec::new(),
    };
    let key = RsaPrivateKey::with_primes(&parts.n, &parts.e, &parts.d, &parts.p, &parts.q);
    let Some(crt) = key.as_ref().ok().and_then(|key| key.crt.as_ref()) else {
        return Err(GenerateError::NoPrime);
    };
    let mut qinv = Number(vec![0; crt.qinv.len()]);
    crt.p.mont_to_plain(&crt.qinv, &mut qinv.0);
    (parts.dp, parts.dq, parts.qinv) = (bytes(&crt.dp), bytes(&crt.dq), bytes(&qinv.0));
    Ok(parts)
}

/// A random prime of half the modulus, whose product with another one has all the bits of the modulus.
fn prime<E>(
    size: KeySize,
    other: Option<&Number>,
    random: &mut impl FnMut(&mut [u8]) -> Result<(), E>,
) -> Result<Number, GenerateError<E>> {
    let limbs = size.bits() / 2 / 64;
    let mut candidate = Number(vec![0; limbs]);
    for _ in 0..CANDIDATES_PER_BIT * size.bits() {
        fill(&mut candidate.0, random).map_err(GenerateError::Random)?;
        candidate.0[0] |= 1;
        candidate.0[limbs - 1] |= 0b11 << 62;
        let far = other.is_none_or(|other| are_far(&candidate.0, &other.0));
        // The exponent has an inverse when it does not divide the prime less one.
        let fits = far && remainder(&candidate.0, EXPONENT) != 1;
        if fits && passes(&candidate.0, random).map_err(GenerateError::Random)? {
            return Ok(candidate);
        }
    }
    Err(GenerateError::NoPrime)
}

fn fill<E>(
    number: &mut [u64],
    random: &mut impl FnMut(&mut [u8]) -> Result<(), E>,
) -> Result<(), E> {
    for limb in number {
        let mut bytes = [0; 8];
        random(&mut bytes)?;
        *limb = u64::from_le_bytes(bytes);
    }
    Ok(())
}

/// Whether two numbers of the same length differ in more than what their last bits say.
fn are_far(a: &[u64], b: &[u64]) -> bool {
    let (larger, smaller) = if ct_lt(a, b) == 0 { (a, b) } else { (b, a) };
    let mut difference = Number(larger.to_vec());
    sub_assign(&mut difference.0, smaller);
    let zeros = difference.0.iter().rev().take_while(|&&limb| limb == 0).count();
    let first =
        difference.0.iter().rev().nth(zeros).map_or(0, |limb| limb.leading_zeros() as usize);
    64 * zeros + first < DIFFERENT_BITS
}

/// `a mod divisor`, with a divisor below 2^32.
fn remainder(a: &[u64], divisor: u64) -> u64 {
    a.iter().rev().fold(0, |rest, limb| {
        let high = ((rest << 32) | (limb >> 32)) % divisor;
        ((high << 32) | (limb & 0xffff_ffff)) % divisor
    })
}

/// Whether the big-endian `number` is prime. `random` gives the bases of the test of Miller and Rabin, and a composite
/// number passes with a probability under 4^-32.
///
/// # Errors
///
/// Those of `random`.
///
/// # Panics
///
/// When `number` has more than 8192 bits.
pub fn is_prime<E>(
    number: &[u8],
    mut random: impl FnMut(&mut [u8]) -> Result<(), E>,
) -> Result<bool, E> {
    let number = to_limbs(number);
    assert!(number.len() <= MAX_LIMBS, "a number of at most 8192 bits");
    if number[0] & 1 == 0 || number == [1] {
        return Ok(number == [2]);
    }
    passes(&number, &mut random)
}

/// The test of an odd number above one: the small primes and then [`ROUNDS`] of Miller and Rabin (FIPS 186-5, B.3.1).
fn passes<E>(
    number: &[u64],
    random: &mut impl FnMut(&mut [u8]) -> Result<(), E>,
) -> Result<bool, E> {
    if SMALL_PRIMES.iter().any(|&prime| remainder(number, prime) == 0) {
        return Ok(number.len() == 1 && SMALL_PRIMES.contains(&number[0]));
    }
    let mut mont = Mont::new(number);
    let mut less = Number(number.to_vec());
    sub_assign(&mut less.0, &[1]);
    let twos = trailing_zeros(&less.0);
    let mut odd = Number(less.0.clone());
    shift_right(&mut odd.0, twos);
    let mut one = vec![0; number.len()];
    mont.one(&mut one);
    let mut minus_one = Number(number.to_vec());
    sub_assign(&mut minus_one.0, &one);
    let mut result = Ok(true);
    for _ in 0..ROUNDS {
        let mut wide = vec![0; number.len()];
        if let Err(error) = fill(&mut wide, random) {
            result = Err(error);
            break;
        }
        let (mut base, mut power) = (vec![0; number.len()], Number(vec![0; number.len()]));
        bigint::reduce(&wide, number, &mut base);
        // A base of 0 says nothing, and 1 and -1 pass always: with a number of 11 bits or more they are rare.
        if ct_is_zero(&base) != 0 {
            continue;
        }
        mont.pow(&base, &odd.0, &mut power.0);
        if !reaches_minus_one(&mont, power, &one, &minus_one.0, twos) {
            result = Ok(false);
            break;
        }
    }
    mont.wipe();
    result
}

/// Whether `power` is 1, or gives -1 when it is squared fewer than `twos` times.
fn reaches_minus_one(
    mont: &Mont,
    mut power: Number,
    one: &[u64],
    minus_one: &[u64],
    twos: usize,
) -> bool {
    if power.0 == one {
        return true;
    }
    for _ in 1..twos {
        if power.0 == minus_one {
            return true;
        }
        let mut square = Number(vec![0; one.len()]);
        mont.mul(&power.0, &power.0, &mut square.0);
        power = square;
    }
    power.0 == minus_one
}

/// The zeros at the end of a number that is not zero.
fn trailing_zeros(a: &[u64]) -> usize {
    let limbs = a.iter().take_while(|&&limb| limb == 0).count();
    64 * limbs + a[limbs].trailing_zeros() as usize
}

fn shift_right(a: &mut [u64], bits: usize) {
    let (limbs, bits) = (bits / 64, bits % 64);
    for at in 0..a.len() {
        let limb = |at: usize| a.get(at).copied().unwrap_or(0);
        let (low, high) = (limb(at + limbs), limb(at + limbs + 1));
        a[at] = if bits == 0 { low } else { (low >> bits) | (high << (64 - bits)) };
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the low 64 bits of a sum are the limb, the high 64 bits the carry"
)]
fn product(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = vec![0; a.len() + b.len()];
    for (at, &x) in a.iter().enumerate() {
        let mut carry = 0;
        for (limb, &y) in out[at..].iter_mut().zip(b) {
            let sum = u128::from(x) * u128::from(y) + u128::from(*limb) + carry;
            *limb = sum as u64;
            carry = sum >> 64;
        }
        out[at + b.len()] = carry as u64;
    }
    out
}

/// The inverse of the exponent modulo `(p - 1)(q - 1)`: `(k·(p - 1)(q - 1) + 1) / e`, with the `k` below `e` that makes
/// the division exact. It is above `2^(bits - 19)`, more than the least that FIPS 186-5 asks for.
fn private_exponent(p: &Number, q: &Number) -> Number {
    let less_one = |prime: &Number| {
        let mut less = Number(prime.0.clone());
        sub_assign(&mut less.0, &[1]);
        less
    };
    let totient = Number(product(&less_one(p).0, &less_one(q).0));
    // The exponent is prime, so the inverse of a remainder is its power e - 2.
    let rest = remainder(&totient.0, EXPONENT);
    let inverse = (0..EXPONENT - 2).fold(1, |power, _| power * rest % EXPONENT);
    let mut number = Number(product(&totient.0, &[EXPONENT - inverse]));
    add_assign(&mut number.0, &[1]);
    let mut carried = 0;
    for limb in number.0.iter_mut().rev() {
        let high = (carried << 32) | (*limb >> 32);
        let low = ((high % EXPONENT) << 32) | (*limb & 0xffff_ffff);
        *limb = ((high / EXPONENT) << 32) | (low / EXPONENT);
        carried = low % EXPONENT;
    }
    debug_assert_eq!(carried, 0, "an exact division");
    // The quotient is below the totient, so its last limb is zero.
    let len = totient.0.len();
    Number(number.0[..len].to_vec())
}
