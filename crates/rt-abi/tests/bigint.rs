//! `bigint` values in their words and limbs, against the 5,500 results of the reference engine that
//! `rt-jsnum` carries and against 128-bit arithmetic around the edge between inline values and limbs.

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::ptr::NonNull;

use rt_abi::bigint::{
    self, BigIntError, BinaryOp, INLINE_MAX, INLINE_MIN, LIMBS_OFFSET, Limbs, MAX_BITS, UnaryOp, as_inline, inline,
};
use rt_jsnum::bigint::BigInt;

/// Memory for limbs, freed when the test ends.
#[derive(Default)]
struct Pool(RefCell<Vec<(NonNull<u8>, Layout)>>);

impl Pool {
    fn take(&self, size: usize) -> Option<NonNull<u8>> {
        let layout = Layout::from_size_align(size, 16).expect("a small size");
        // SAFETY: the size is never 0: an object has at least its start.
        let memory = NonNull::new(unsafe { alloc_zeroed(layout) })?;
        self.0.borrow_mut().push((memory, layout));
        Some(memory)
    }

    fn word(&self, text: &str) -> u64 {
        let value = BigInt::parse(text).expect("a BigInt");
        // SAFETY: `take` gives memory of its own.
        unsafe { bigint::write(&value, |size| self.take(size)) }.expect("in range")
    }

    fn binary(&self, op: BinaryOp, a: u64, b: u64) -> Result<u64, BigIntError> {
        // SAFETY: the operands are words of this pool, and `take` gives memory of its own.
        unsafe { bigint::binary(op, a, b, |size| self.take(size)) }
    }

    fn unary(&self, op: UnaryOp, a: u64) -> Result<u64, BigIntError> {
        // SAFETY: as in `binary`.
        unsafe { bigint::unary(op, a, |size| self.take(size)) }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        for (memory, layout) in self.0.borrow().iter() {
            // SAFETY: allocated in `take` with this layout, and no word is read after the pool ends.
            unsafe { dealloc(memory.as_ptr(), *layout) };
        }
    }
}

/// The digits of a word of a live pool.
fn text(word: u64) -> String {
    // SAFETY: the callers pass words of a pool that is alive.
    unsafe { bigint::to_string(word, 10) }.expect("radix 10")
}

fn order(a: u64, b: u64) -> Ordering {
    // SAFETY: as in `text`.
    unsafe { bigint::compare(a, b) }
}

/// The result of a line of the reference engine's table, written as the table writes it.
fn compute(pool: &Pool, op: &str, a: &str, b: &str) -> Option<String> {
    let bits = || b.parse::<u64>().expect("a width");
    let binary = |op| pool.binary(op, pool.word(a), pool.word(b));
    let unary = |op| pool.unary(op, pool.word(a));
    let result = match op {
        "add" => binary(BinaryOp::Add),
        "sub" => binary(BinaryOp::Sub),
        "mul" => binary(BinaryOp::Mul),
        "div" => binary(BinaryOp::Div),
        "rem" => binary(BinaryOp::Rem),
        "pow" => binary(BinaryOp::Pow),
        "and" => binary(BinaryOp::And),
        "or" => binary(BinaryOp::Or),
        "xor" => binary(BinaryOp::Xor),
        "shl" => binary(BinaryOp::Shl),
        "shr" => binary(BinaryOp::Shr),
        "not" => unary(UnaryOp::Not),
        "asIntN" => unary(UnaryOp::AsIntN(bits())),
        "asUintN" => unary(UnaryOp::AsUintN(bits())),
        "cmp" => return Some((order(pool.word(a), pool.word(b)) as i8).to_string()),
        "toString" => {
            let radix = b.parse().expect("a radix");
            // SAFETY: the word is of the live pool.
            return unsafe { bigint::to_string(pool.word(a), radix) }.ok();
        }
        // Conversions and parsing are tested in `rt-jsnum`; they do not touch the representation.
        _ => return None,
    };
    Some(result.map_or_else(|_| "RangeError".to_owned(), text))
}

#[test]
fn every_operation_matches_the_reference_engine() {
    let mut cases = 0;
    // Miri runs one case of every 61, a prime, so that every operation has its turn.
    let step = if cfg!(miri) { 61 } else { 1 };
    for line in include_str!("../../rt-jsnum/tests/data/bigint.tsv").lines().step_by(step) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, a, b, expected] = cells.as_slice() else { panic!("a malformed line: {line}") };
        if let Some(got) = compute(&Pool::default(), op, a, b) {
            assert_eq!(got, *expected, "{op}({a}, {b})");
            cases += 1;
        }
    }
    assert!(cases * step > 4000, "{cases} cases");
}

#[test]
fn values_of_62_bits_are_inline() {
    assert_eq!((INLINE_MAX, INLINE_MIN), (2_i64.pow(61) - 1, -(2_i64.pow(61))));
    assert_eq!([0, 1, -1].map(inline), [Some(1), Some(5), Some(u64::MAX - 2)]);
    for v in [0, 1, -1, INLINE_MAX, INLINE_MIN] {
        assert_eq!(inline(v).and_then(as_inline), Some(v));
    }
    assert_eq!([INLINE_MAX + 1, INLINE_MIN - 1, i64::MIN].map(inline), [None; 3]);
    assert_eq!([0, 8, 1 << 20].map(as_inline), [None; 3], "null, undefined and addresses are not inline");
}

#[test]
fn larger_values_are_limbs_in_an_object() {
    let pool = Pool::default();
    let word = pool.word("-36893488147419103233"); // -(2^65 + 1)
    assert!(as_inline(word).is_none() && word.is_multiple_of(8));
    let (memory, layout) = pool.0.borrow()[0];
    assert_eq!((memory.addr().get() as u64, layout.size()), (word, LIMBS_OFFSET + 16));
    let limbs = memory.cast::<Limbs>();
    // SAFETY: `write` filled the start and two limbs.
    unsafe {
        assert_eq!(((*limbs.as_ptr()).negative, (*limbs.as_ptr()).count), (1, 2));
        assert_eq!(limbs.add(1).cast::<[u64; 2]>().read(), [1, 2]);
    }
}

#[test]
fn every_value_has_one_representation() {
    let pool = Pool::default();
    let edge = i128::from(INLINE_MAX);
    let around = if cfg!(miri) { 1 } else { 3 };
    let near: Vec<i128> =
        (-around..=around).flat_map(|d| [edge + d, -edge + d, 2 * edge + d, 4 * edge + d, d]).collect();
    for &a in &near {
        for &b in &near {
            let (x, y) = (pool.word(&a.to_string()), pool.word(&b.to_string()));
            for (op, expected) in [(BinaryOp::Add, a + b), (BinaryOp::Sub, a - b), (BinaryOp::Mul, a * b)] {
                let got = pool.binary(op, x, y).expect("in range");
                assert_eq!(text(got), expected.to_string(), "{a} {op:?} {b}");
                let fits = i64::try_from(expected).ok().and_then(inline);
                assert_eq!(as_inline(got).is_some(), fits.is_some(), "{a} {op:?} {b}");
            }
            assert_eq!(order(x, y), a.cmp(&b));
        }
        assert_eq!(text(pool.unary(UnaryOp::Neg, pool.word(&a.to_string())).expect("in range")), (-a).to_string());
    }
}

#[test]
fn results_out_of_range_are_errors() {
    let pool = Pool::default();
    let (zero, one, minus_one, two) = (pool.word("0"), pool.word("1"), pool.word("-1"), pool.word("2"));
    let huge = pool.word("100000000000000000000");
    let most = pool.word(&(MAX_BITS - 1).to_string());
    let wide = pool.binary(BinaryOp::Shl, one, most).expect("2^20 bits");
    let too_large = Err(BigIntError::TooLarge);
    for (op, a, b, expected) in [
        (BinaryOp::Div, one, zero, Err(BigIntError::DivisionByZero)),
        (BinaryOp::Rem, huge, zero, Err(BigIntError::DivisionByZero)),
        (BinaryOp::Pow, two, minus_one, Err(BigIntError::NegativeExponent)),
        (BinaryOp::Pow, two, huge, too_large),
        (BinaryOp::Pow, two, pool.word("9999999"), too_large),
        (BinaryOp::Shl, one, huge, too_large),
        (BinaryOp::Shr, one, pool.word("-9999999"), too_large),
        (BinaryOp::Mul, wide, wide, too_large),
        (BinaryOp::Add, wide, wide, too_large),
        (BinaryOp::Mul, wide, zero, Ok(zero)),
        (BinaryOp::Mul, zero, wide, Ok(zero)),
        (BinaryOp::Pow, one, huge, Ok(one)),
        (BinaryOp::Pow, zero, zero, Ok(one)),
        (BinaryOp::Pow, zero, huge, Ok(zero)),
        (BinaryOp::Pow, minus_one, huge, Ok(one)),
        (BinaryOp::Pow, minus_one, pool.word("100000000000000000001"), Ok(minus_one)),
        (BinaryOp::Shr, two, pool.word("64"), Ok(zero)),
    ] {
        assert_eq!(pool.binary(op, a, b), expected, "{op:?}");
    }
    assert_eq!(pool.unary(UnaryOp::AsUintN(MAX_BITS + 1), minus_one), too_large);
    let widest = (1 << 53) - 1;
    assert_eq!(pool.unary(UnaryOp::AsUintN(widest), one), Ok(one));
    assert_eq!(pool.unary(UnaryOp::AsIntN(widest), minus_one), Ok(minus_one));
    assert_eq!(pool.unary(UnaryOp::AsUintN(widest + 1), one), Err(BigIntError::Width));
    assert_eq!(pool.unary(UnaryOp::AsIntN(u64::MAX), one), Err(BigIntError::Width));
    // SAFETY: an inline word, and an `alloc` that gives nothing.
    unsafe {
        assert_eq!(bigint::to_string(one, 1), Err(BigIntError::Radix(1)));
        assert_eq!(bigint::to_string(one, 37), Err(BigIntError::Radix(37)));
        assert_eq!(bigint::binary(BinaryOp::Shl, one, pool.word("80"), |_| None), Err(BigIntError::OutOfMemory));
    }
}

#[test]
fn each_error_has_its_code_and_message() {
    let messages = [
        (BigIntError::DivisionByZero, "ERR_DIV_ZERO", "Division by zero"),
        (BigIntError::TooLarge, "ERR_BIGINT_RANGE", "A bigint has at most 1048576 bits"),
        (BigIntError::NegativeExponent, "ERR_BIGINT_RANGE", "The exponent of a bigint must not be negative"),
        (BigIntError::Radix(1), "ERR_RADIX", "toString() radix must be between 2 and 36, not 1"),
        (BigIntError::OutOfMemory, "ERR_OUT_OF_MEMORY", "No memory for a bigint"),
    ];
    for (error, code, message) in messages {
        assert_eq!((error.code(), error.to_string().as_str()), (code, message));
    }
    assert_eq!(BinaryOp::ALL.map(|op| op as u32), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
}

#[test]
fn a_text_that_is_no_bigint_is_refused_before_its_digits_are_read() {
    const DIGITS: usize = 100_000;
    // SAFETY: nothing is allocated for a text that is refused.
    let read = |text: &str| unsafe { bigint::from_text(text, |_| None) };
    let start = std::time::Instant::now();
    assert_eq!(read(&format!("{}x", "9".repeat(DIGITS))), Err(BigIntError::NotDigits));
    assert_eq!(read(&format!("0x{}g", "f".repeat(DIGITS))), Err(BigIntError::NotDigits));
    assert_eq!(read(&format!("0b{}", "1".repeat(20 * DIGITS))), Err(BigIntError::TooLarge));
    assert!(start.elapsed().as_secs() < 1, "{:?}", start.elapsed());
}

#[test]
fn a_long_text_has_the_white_space_of_javascript_at_its_sides() {
    // Enough digits to take a minute if they were read.
    let digits = "9".repeat(5_000_000);
    // SAFETY: nothing is allocated for a text that is refused.
    let read = |text: &str| unsafe { bigint::from_text(text, |_| None) };
    let start = std::time::Instant::now();
    assert_eq!(read(&format!("\u{feff}{digits}\u{feff}")), Err(BigIntError::TooLarge));
    assert_eq!(read(&format!("\u{85}{digits}")), Err(BigIntError::NotDigits));
    // SAFETY: an inline value.
    let compare = |text: &str| unsafe { bigint::compare_text(inline(1).expect("a small value"), text) };
    assert_eq!(compare(&format!("\u{feff}{digits}")), Some(Ordering::Less));
    assert_eq!(compare(&format!("\u{feff}-{digits}")), Some(Ordering::Greater));
    assert_eq!(compare(&format!("\u{85}{digits}")), None);
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
}

#[test]
fn a_bigint_is_written_and_read_in_every_radix() {
    let value = BigInt::parse("0x123456789abcdef00000000000000000fedcba9876543210").expect("a BigInt");
    for radix in 2..=36 {
        let text = value.to_string_radix(radix);
        assert!(!text.starts_with(['0', '-']), "{radix}: {text}");
        assert_eq!(BigInt::parse_radix(&text, radix), Some(value.clone()), "{radix}");
        let padded = format!("{}{text}", "0".repeat(40));
        assert_eq!(BigInt::parse_radix(&padded, radix), Some(value.clone()), "{radix}");
        assert_eq!(value.neg().to_string_radix(radix), format!("-{text}"), "{radix}");
    }
}
