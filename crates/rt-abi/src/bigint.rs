//! `bigint` values: one 64-bit word. A value of up to 62 bits is stored in the word, tagged with a low bit of
//! 1; a larger one is the address of a [`Limbs`] object, whose low bits are 0. Every value has one representation:
//! what fits in the word is in the word, and the limbs have no high zero limb. The arithmetic on large values is
//! `rt-jsnum`'s.

use std::cmp::Ordering;
use std::fmt;
use std::ptr::NonNull;

use rt_gc::header::Header;
use rt_jsnum::bigint::BigInt;
use rt_jsnum::number::is_space;

pub use rt_jsnum::bigint::MAX_BITS;

/// The largest inline value, 2^61 − 1; the smallest is −2^61.
pub const INLINE_MAX: i64 = (1 << 61) - 1;
/// The smallest inline value.
pub const INLINE_MIN: i64 = -(1 << 61);
/// The offset of the limbs in their object.
pub const LIMBS_OFFSET: usize = size_of::<Limbs>();

/// The start of the object of a large `bigint`; the 64-bit limbs of the magnitude follow, least significant first.
#[derive(Debug)]
#[repr(C)]
pub struct Limbs {
    /// The header, of kind [`BIGINT`](rt_gc::object::kind::BIGINT).
    pub header: Header,
    /// 1 below zero, 0 above.
    pub negative: u32,
    /// How many limbs follow.
    pub count: u32,
}

/// Why an operation has no result: a `RangeError`, except [`BigIntError::NotDigits`], which is a `SyntaxError`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BigIntError {
    /// A division or remainder by `0n`.
    DivisionByZero,
    /// A result of more than [`MAX_BITS`] bits.
    TooLarge,
    /// `**` with an exponent below zero.
    NegativeExponent,
    /// `toString` with a radix outside 2 to 36.
    Radix(u32),
    /// `asIntN` or `asUintN` with a count of bits that is no index.
    Width,
    /// `BigInt` of a number that is no integer.
    NotInteger(f64),
    /// `BigInt` of a text that is no integer.
    NotDigits,
    /// No memory for the limbs of the result.
    OutOfMemory,
}

impl BigIntError {
    /// The error's `code`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::DivisionByZero => "ERR_DIV_ZERO",
            Self::TooLarge | Self::NegativeExponent | Self::Width => "ERR_BIGINT_RANGE",
            Self::NotInteger(_) => "ERR_NOT_INTEGER",
            Self::NotDigits => "ERR_BIGINT_SYNTAX",
            Self::Radix(_) => "ERR_RADIX",
            Self::OutOfMemory => "ERR_OUT_OF_MEMORY",
        }
    }
}

impl fmt::Display for BigIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivisionByZero => f.write_str("Division by zero"),
            Self::TooLarge => write!(f, "A bigint has at most {MAX_BITS} bits"),
            Self::NegativeExponent => f.write_str("The exponent of a bigint must not be negative"),
            Self::Radix(radix) => write!(f, "toString() radix must be between 2 and 36, not {radix}"),
            Self::Width => f.write_str("The bits of asIntN() and asUintN() must be between 0 and 2^53 - 1"),
            Self::NotInteger(number) => {
                write!(f, "The number {} is not an integer", rt_jsnum::number::to_string(*number))
            }
            Self::NotDigits => f.write_str("The text is not an integer"),
            Self::OutOfMemory => f.write_str("No memory for a bigint"),
        }
    }
}

impl std::error::Error for BigIntError {}

/// The largest index, 2^53 − 1.
const MAX_INDEX: u64 = (1 << 53) - 1;

/// The operators of two operands, numbered as generated code passes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BinaryOp {
    /// `a + b`.
    Add = 0,
    /// `a - b`.
    Sub = 1,
    /// `a * b`.
    Mul = 2,
    /// `a / b`, truncated toward zero.
    Div = 3,
    /// `a % b`, with the sign of `a`.
    Rem = 4,
    /// `a ** b`.
    Pow = 5,
    /// `a & b`.
    And = 6,
    /// `a | b`.
    Or = 7,
    /// `a ^ b`.
    Xor = 8,
    /// `a << b`.
    Shl = 9,
    /// `a >> b`.
    Shr = 10,
}

impl BinaryOp {
    /// Every operator, in the order of its number.
    pub const ALL: [Self; 11] = [
        Self::Add,
        Self::Sub,
        Self::Mul,
        Self::Div,
        Self::Rem,
        Self::Pow,
        Self::And,
        Self::Or,
        Self::Xor,
        Self::Shl,
        Self::Shr,
    ];
}

/// The operators of one operand and the conversions between widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `-a`.
    Neg,
    /// `~a`.
    Not,
    /// `BigInt.asIntN(bits, a)`.
    AsIntN(u64),
    /// `BigInt.asUintN(bits, a)`.
    AsUintN(u64),
}

/// The word of `v`, or `None` when it takes more than 62 bits.
#[must_use]
pub const fn inline(v: i64) -> Option<u64> {
    if v < INLINE_MIN || v > INLINE_MAX { None } else { Some((v << 2 | 1).cast_unsigned()) }
}

/// The value in an inline word, or `None` for the address of limbs.
#[must_use]
pub const fn as_inline(word: u64) -> Option<i64> {
    if word & 1 == 1 { Some(word.cast_signed() >> 2) } else { None }
}

/// Reads a value.
///
/// # Safety
///
/// `word` is an inline value or the address of a live [`Limbs`] object with its limbs.
#[must_use]
pub unsafe fn read(word: u64) -> BigInt {
    if let Some(v) = as_inline(word) {
        return BigInt::from_i64(v);
    }
    // SAFETY: the caller's contract; the value is not inline.
    let (negative, limbs) = unsafe { large(word) };
    BigInt::from_limbs(negative, limbs.iter().flat_map(|&limb| halves(limb)).collect())
}

/// Whether a value that is not inline is negative, and its limbs. Equal values have the same.
///
/// # Safety
///
/// `word` is the address of a live [`Limbs`] object with its limbs, which stays while the caller reads them.
pub(crate) unsafe fn large<'a>(word: u64) -> (bool, &'a [u64]) {
    let object = std::ptr::with_exposed_provenance::<Limbs>(address(word));
    // SAFETY: the caller passes a live object, whose `count` limbs follow its start.
    unsafe {
        let count = (*object).count as usize;
        ((*object).negative != 0, std::slice::from_raw_parts(object.add(1).cast::<u64>(), count))
    }
}

/// The low and the high half of a limb.
fn halves(limb: u64) -> [u32; 2] {
    let bytes = limb.to_le_bytes();
    let half = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    [half(0), half(4)]
}

/// A word that is an address, as one: the targets have 64-bit addresses.
fn address(word: u64) -> usize {
    usize::from_ne_bytes(word.to_ne_bytes())
}

/// Writes a value: inline when it fits, else in an object that `alloc` makes for the bytes it is asked for, with its
/// header written and the rest zero.
///
/// # Errors
///
/// [`BigIntError::TooLarge`] past [`MAX_BITS`]; [`BigIntError::OutOfMemory`] when `alloc` gives nothing.
///
/// # Safety
///
/// `alloc` gives memory of the asked size, 8-aligned, that nothing else uses.
pub unsafe fn write(value: &BigInt, alloc: impl FnOnce(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError> {
    if value.bit_len() <= 62 {
        // 62 bits of magnitude fit in an `i64`; −2^61 is the only one of them that takes 62 bits and is inline.
        if let Some(word) = inline(value.as_i64_wrapping()) {
            return Ok(word);
        }
    }
    if value.bit_len() > MAX_BITS {
        return Err(BigIntError::TooLarge);
    }
    let limbs = value.limbs();
    let count = limbs.len().div_ceil(2);
    let object = alloc(LIMBS_OFFSET + count * 8).ok_or(BigIntError::OutOfMemory)?.cast::<Limbs>();
    // SAFETY: `alloc` gave writable memory for the start and `count` limbs, which nothing else uses.
    unsafe {
        (*object.as_ptr()).negative = u32::from(value.is_neg());
        // At most MAX_BITS / 64 limbs.
        (*object.as_ptr()).count = u32::try_from(count).unwrap_or(u32::MAX);
        let first = object.add(1).cast::<u64>();
        for (i, pair) in limbs.chunks(2).enumerate() {
            let high = pair.get(1).copied().unwrap_or(0);
            first.add(i).write(u64::from(pair[0]) | u64::from(high) << 32);
        }
    }
    Ok(object.expose_provenance().get() as u64)
}

/// The result of `op` on inline operands when it is computed without limbs.
fn binary_inline(op: BinaryOp, a: i64, b: i64) -> Option<i64> {
    match op {
        // Two values of 62 bits: neither the sum nor the difference leaves 64 bits.
        BinaryOp::Add => Some(a + b),
        BinaryOp::Sub => Some(a - b),
        BinaryOp::Mul => a.checked_mul(b),
        BinaryOp::Div => a.checked_div(b),
        BinaryOp::Rem => a.checked_rem(b),
        BinaryOp::And => Some(a & b),
        BinaryOp::Or => Some(a | b),
        BinaryOp::Xor => Some(a ^ b),
        BinaryOp::Shr if (0..64).contains(&b) => Some(a >> b),
        BinaryOp::Pow | BinaryOp::Shl | BinaryOp::Shr => None,
    }
}

/// The result of `op` on values of any size.
fn binary_large(op: BinaryOp, a: &BigInt, b: &BigInt) -> Result<BigInt, BigIntError> {
    let divided = || a.div_rem(b).ok_or(BigIntError::DivisionByZero);
    match op {
        BinaryOp::Add => Ok(a.add(b)),
        BinaryOp::Sub => Ok(a.sub(b)),
        // A product has at least one bit less than its operands together.
        BinaryOp::Mul if a.bit_len() + b.bit_len() > MAX_BITS + 1 && !a.is_zero() && !b.is_zero() => {
            Err(BigIntError::TooLarge)
        }
        BinaryOp::Mul => Ok(a.mul(b)),
        BinaryOp::Div => divided().map(|(quotient, _)| quotient),
        BinaryOp::Rem => divided().map(|(_, remainder)| remainder),
        BinaryOp::Pow if b.is_neg() => Err(BigIntError::NegativeExponent),
        BinaryOp::Pow => power(a, b),
        BinaryOp::And => Ok(a.and(b)),
        BinaryOp::Or => Ok(a.or(b)),
        BinaryOp::Xor => Ok(a.xor(b)),
        BinaryOp::Shl => a.shift_left(b).ok_or(BigIntError::TooLarge),
        BinaryOp::Shr => a.shift_left(&b.neg()).ok_or(BigIntError::TooLarge),
    }
}

/// `a ** b` with `b` at least zero. An exponent over 64 bits leaves only the powers of 0, 1 and −1.
fn power(a: &BigInt, b: &BigInt) -> Result<BigInt, BigIntError> {
    if a.bit_len() <= 1 {
        let odd = b.limbs().first().is_some_and(|low| low & 1 == 1);
        let one = BigInt::from_i64(1);
        return Ok(if b.is_zero() || (a.is_neg() && !odd) { one } else { a.clone() });
    }
    if b.bit_len() > 63 {
        return Err(BigIntError::TooLarge);
    }
    a.pow(b.as_i64_wrapping().unsigned_abs()).ok_or(BigIntError::TooLarge)
}

/// `a op b`.
///
/// # Errors
///
/// The [`BigIntError`] the operator throws.
///
/// # Safety
///
/// `a` and `b` are values as [`read`] takes them, and `alloc` allocates as [`write()`] asks. `alloc` may move the
/// collector forward only if the caller keeps `a` and `b` alive.
pub unsafe fn binary(
    op: BinaryOp,
    a: u64,
    b: u64,
    alloc: impl FnOnce(usize) -> Option<NonNull<u8>>,
) -> Result<u64, BigIntError> {
    let fast = as_inline(a).zip(as_inline(b)).and_then(|(a, b)| binary_inline(op, a, b));
    if let Some(word) = fast.and_then(inline) {
        return Ok(word);
    }
    // SAFETY: the caller's contract on `a`, `b` and `alloc`.
    unsafe { write(&binary_large(op, &read(a), &read(b))?, alloc) }
}

/// `op a`.
///
/// # Errors
///
/// The [`BigIntError`] the operation throws.
///
/// # Safety
///
/// As for [`binary`].
pub unsafe fn unary(op: UnaryOp, a: u64, alloc: impl FnOnce(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError> {
    // SAFETY: the caller's contract on `a`.
    let value = unsafe { read(a) };
    let result = match op {
        UnaryOp::Neg => value.neg(),
        UnaryOp::Not => value.not(),
        UnaryOp::AsIntN(bits) | UnaryOp::AsUintN(bits) if bits > MAX_INDEX => return Err(BigIntError::Width),
        // Two's complement in more bits than the value has leaves it as it is, except a negative one read unsigned,
        // whose result has `bits` bits.
        UnaryOp::AsIntN(bits) if bits > value.bit_len() => value,
        UnaryOp::AsIntN(bits) => value.as_int_n(bits),
        UnaryOp::AsUintN(bits) if value.is_neg() && bits > MAX_BITS => return Err(BigIntError::TooLarge),
        UnaryOp::AsUintN(bits) => value.as_uint_n(bits),
    };
    // SAFETY: the caller's contract on `alloc`.
    unsafe { write(&result, alloc) }
}

/// The order of two values.
///
/// # Safety
///
/// As for [`read`].
#[must_use]
pub unsafe fn compare(a: u64, b: u64) -> Ordering {
    match (as_inline(a), as_inline(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        // SAFETY: the caller's contract.
        _ => unsafe { read(a).cmp(&read(b)) },
    }
}

/// The order of a value and a number, by their mathematical values; `None` when the number is a `NaN`.
///
/// # Safety
///
/// As for [`read`].
#[must_use]
pub unsafe fn compare_number(a: u64, number: f64) -> Option<Ordering> {
    // SAFETY: the caller's contract.
    unsafe { read(a) }.cmp_f64(number)
}

/// `Number(a)`: the nearest number, and of two as near the even one.
///
/// # Safety
///
/// As for [`read`].
#[must_use]
pub unsafe fn to_number(a: u64) -> f64 {
    // SAFETY: the caller's contract.
    unsafe { read(a) }.to_f64()
}

/// `BigInt(number)`.
///
/// # Errors
///
/// [`BigIntError::NotInteger`] for a number with decimals, a `NaN` and the infinities.
///
/// # Safety
///
/// `alloc` allocates as [`write()`] asks.
pub unsafe fn from_number(number: f64, alloc: impl FnOnce(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError> {
    let value = BigInt::from_f64(number).ok_or(BigIntError::NotInteger(number))?;
    // SAFETY: the caller's contract on `alloc`.
    unsafe { write(&value, alloc) }
}

/// `BigInt(text)`.
///
/// # Errors
///
/// [`BigIntError::NotDigits`] for a text that is no integer, and [`BigIntError::TooLarge`].
///
/// # Safety
///
/// `alloc` allocates as [`write()`] asks.
pub unsafe fn from_text(text: &str, alloc: impl FnOnce(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError> {
    if is_too_long(text) {
        return Err(BigIntError::TooLarge);
    }
    let value = BigInt::parse(text).ok_or(BigIntError::NotDigits)?;
    // SAFETY: the caller's contract on `alloc`.
    unsafe { write(&value, alloc) }
}

/// The order of a value and the integer that `text` is; `None` when it is none.
///
/// # Safety
///
/// As for [`read`].
#[must_use]
pub unsafe fn compare_text(a: u64, text: &str) -> Option<Ordering> {
    if is_too_long(text) {
        // No value reaches it.
        return Some(if text.trim_start_matches(is_space).starts_with('-') {
            Ordering::Greater
        } else {
            Ordering::Less
        });
    }
    // SAFETY: the caller's contract.
    BigInt::parse(text).map(|number| unsafe { read(a) }.cmp(&number))
}

/// Whether `text` is an integer of more than [`MAX_BITS`] bits by its count of digits alone: reading them to find out
/// takes the square of their count.
fn is_too_long(text: &str) -> bool {
    let text = text.trim_matches(is_space);
    // The radix, and the bits that each digit adds at least.
    let (digits, radix, bits) = match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => (&text[2..], 16, 4),
        [b'0', b'o' | b'O', ..] => (&text[2..], 8, 3),
        [b'0', b'b' | b'B', ..] => (&text[2..], 2, 1),
        _ => (text.strip_prefix(['-', '+']).unwrap_or(text), 10, 3),
    };
    let digits = digits.trim_start_matches('0');
    digits.len() as u64 > MAX_BITS / bits + 1 && digits.chars().all(|digit| digit.is_digit(radix))
}

/// `a.toString(radix)`.
///
/// # Errors
///
/// [`BigIntError::Radix`] for a radix outside 2 to 36.
///
/// # Safety
///
/// As for [`read`].
pub unsafe fn to_string(a: u64, radix: u32) -> Result<String, BigIntError> {
    if !(2..=36).contains(&radix) {
        return Err(BigIntError::Radix(radix));
    }
    // SAFETY: the caller's contract.
    Ok(unsafe { read(a) }.to_string_radix(radix))
}
