//! Integers of every length around those where the product and the change of base begin to go by halves, checked by what one
//! operation undoes of another, and the time that the longest ones take.

use std::time::{Duration, Instant};

use rt_jsnum::bigint::{BigInt, MAX_BITS};

/// Limbs without a pattern, with some that are 0 and some that are full.
fn limbs(count: usize, seed: u32) -> Vec<u32> {
    let mut state = u64::from(seed) | 1;
    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            match state >> 61 {
                0 => 0,
                1 => u32::MAX,
                _ => (state >> 29) as u32,
            }
        })
        .collect()
}

fn number(count: usize, seed: u32) -> BigInt {
    BigInt::from_limbs(seed % 2 == 1, limbs(count, seed))
}

const LENGTHS: [usize; 17] = [0, 1, 2, 31, 32, 33, 34, 63, 64, 65, 66, 97, 127, 128, 129, 300, 515];

/// The product with a pass for each limb.
fn product(a: &BigInt, b: &BigInt) -> BigInt {
    let mut out = BigInt::default();
    for (at, &limb) in a.limbs().iter().enumerate() {
        let mut row = vec![0; at];
        let mut carry = 0;
        for &other in b.limbs() {
            let value = u64::from(limb) * u64::from(other) + carry;
            row.push(value as u32);
            carry = value >> 32;
        }
        row.push(carry as u32);
        out = out.add(&BigInt::from_limbs(false, row));
    }
    out
}

#[test]
fn a_product_by_halves_is_the_one_by_limbs() {
    for (seed, a) in (1..).zip(LENGTHS) {
        for b in LENGTHS {
            let (a, b) = (number(a, seed), number(b, seed + 90));
            let found = a.mul(&b);
            assert_eq!(found.limbs(), product(&a, &b).limbs(), "{seed}");
            if let Some((quotient, rest)) = found.div_rem(&b) {
                assert_eq!((quotient, rest), (a, BigInt::default()), "{seed}");
            }
        }
    }
}

#[test]
fn full_limbs_carry_to_the_end() {
    for count in LENGTHS {
        // (2^n - 1)^2 is 2^2n - 2^(n + 1) + 1.
        let full = BigInt::from_limbs(false, vec![u32::MAX; count]);
        let one = BigInt::from_i64(1);
        let power = |limbs: usize| BigInt::from_limbs(false, [vec![0; limbs], vec![1]].concat());
        let expected = power(2 * count).sub(&power(count)).sub(&power(count)).add(&one);
        assert_eq!(full.mul(&full), expected, "{count}");
    }
}

/// The digits with a division of the whole number for each one.
fn digits(value: &BigInt, radix: u32) -> String {
    let (unit, mut left, mut out) = (BigInt::from_i64(i64::from(radix)), value.abs(), Vec::new());
    while let Some((quotient, rest)) = left.div_rem(&unit).filter(|_| !left.is_zero()) {
        out.push(
            char::from_digit(rest.limbs().first().copied().unwrap_or(0), radix).expect("a digit"),
        );
        left = quotient;
    }
    out.iter().rev().collect()
}

#[test]
fn a_long_integer_is_written_and_read_in_every_radix() {
    for (seed, count) in (1..).zip(LENGTHS).skip(1) {
        let value = BigInt::from_limbs(false, [limbs(count - 1, seed), vec![seed]].concat());
        for radix in 2..=36 {
            let text = value.to_string_radix(radix);
            if count < 70 {
                assert_eq!(text, digits(&value, radix), "{count} {radix}");
            }
            assert!(!text.starts_with('0'), "{count} {radix}");
            assert_eq!(BigInt::parse_radix(&text, radix), Some(value.clone()), "{count} {radix}");
        }
    }
}

#[test]
fn the_zeros_inside_of_a_text_are_kept() {
    for zeros in [8, 9, 280, 288, 289, 297, 575, 576, 577, 1200] {
        let text = format!("1{}", "0".repeat(zeros));
        let value = BigInt::parse(&text).expect("an integer");
        assert_eq!(value.to_string_radix(10), text);
        assert_eq!(Some(value.clone()), BigInt::from_i64(10).pow(zeros as u64));
        assert_eq!(value.sub(&BigInt::from_i64(1)).to_string_radix(10), "9".repeat(zeros));
        assert_eq!(BigInt::parse(&format!("{}{text}", "0".repeat(900))), Some(value));
    }
}

#[test]
fn the_longest_integers_do_not_hold_a_core() {
    let text = "9".repeat((MAX_BITS as f64 * 2f64.log10()) as usize);
    let start = Instant::now();
    let value = BigInt::parse(&text).expect("an integer");
    assert!(value.bit_len() > MAX_BITS - 8 && value.bit_len() <= MAX_BITS, "{}", value.bit_len());
    assert_eq!(value.to_string_radix(10), text);
    // A pass for each place takes 30 times more.
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}
