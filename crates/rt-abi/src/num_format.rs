//! Numbers written as ECMAScript writes them: `Number::toString`, `toString(radix)`, `toFixed`,
//! `toExponential` and `toPrecision`, and the conversions `ToInt32` and `ToUint32` of the bitwise operators.
//! The first three and the conversions come from `rt-jsnum`; `toExponential` and `toPrecision` are written
//! here from ECMA-262 §21.1.3.2 and §21.1.3.5, on the exact decimal digits of the double.

use std::fmt;

/// The error ECMAScript throws as a `RangeError` for an argument out of its range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeError(pub String);

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RangeError {}

/// The most decimal digits of a double past its first one: the smallest subnormal has 767 significant digits, so
/// this many keeps every one.
const EXACT_DIGITS: usize = 1100;
/// The largest count of digits `toFixed`, `toExponential` and `toPrecision` accept.
const MAX_DIGITS: u32 = 100;

/// `Number::toString(x)`.
#[must_use]
pub fn to_string(x: f64) -> String {
    rt_jsnum::number::to_string(x)
}

/// `x.toString(radix)`.
///
/// # Errors
///
/// A radix outside 2 to 36.
pub fn to_radix(x: f64, radix: u32) -> Result<String, RangeError> {
    if !(2..=36).contains(&radix) {
        return Err(RangeError(format!("toString() radix must be between 2 and 36, not {radix}")));
    }
    if radix == 10 || !x.is_finite() || x == 0.0 {
        return Ok(to_string(x));
    }
    Ok(whole_to_radix(x, radix).unwrap_or_else(|| double_to_radix(x, radix)))
}

/// `x.toString(radix)` of a whole number that the double holds with every digit, or `None` for another one.
fn whole_to_radix(x: f64, radix: u32) -> Option<String> {
    let (mut left, radix) = (rt_jsnum::number::whole(x.abs())?, u64::from(radix));
    // As many digits as bits, in base 2, and the sign.
    let mut digits = [0; 54];
    let mut start = digits.len();
    while left > 0 {
        start -= 1;
        digits[start] = DIGITS[usize::try_from(left % radix).ok()?];
        left /= radix;
    }
    if x < 0.0 {
        start -= 1;
        digits[start] = b'-';
    }
    std::str::from_utf8(&digits[start..]).ok().map(str::to_owned)
}

/// The digits of every radix.
const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// The next double above `x` (finite, at least zero).
fn next_up(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}

/// The binary exponent of `x` with its significand read as a 53-bit integer: `x = m × 2^e`.
fn binary_exponent(x: f64) -> i32 {
    // The exponent field takes 11 bits, so it fits in an `i32`.
    let biased = i32::try_from((x.to_bits() >> 52) & 0x7ff).unwrap_or(0);
    if biased == 0 { -1074 } else { biased - 1075 }
}

/// The whole part of `x`, a number from 0 to `radix - 1`, as a digit index.
fn floor_digit(x: f64, radix: u32) -> u32 {
    (0..radix).rev().find(|&d| f64::from(d) <= x).unwrap_or(0)
}

/// The fraction digits of `fraction`, the part of `value` after the point, and whether rounding carried into the
/// integer part.
fn fraction_part(value: f64, mut fraction: f64, radix: u32) -> (Vec<u8>, bool) {
    let radix_f = f64::from(radix);
    // Fraction digits only as far as the precision of the double.
    let mut delta = (0.5 * (next_up(value) - value)).max(next_up(0.0));
    let mut digits: Vec<u32> = Vec::new();
    if fraction < delta {
        return (Vec::new(), false);
    }
    loop {
        fraction *= radix_f;
        delta *= radix_f;
        let digit = floor_digit(fraction, radix);
        digits.push(digit);
        fraction -= f64::from(digit);
        if (fraction > 0.5 || (fraction >= 0.5 && digit % 2 == 1)) && fraction + delta > 1.0 {
            // Round up, carrying through the digits already written.
            while let Some(last) = digits.pop() {
                if last + 1 < radix {
                    digits.push(last + 1);
                    return (digits.iter().map(|d| DIGITS[*d as usize]).collect(), false);
                }
            }
            return (Vec::new(), true);
        }
        if fraction < delta {
            return (digits.iter().map(|d| DIGITS[*d as usize]).collect(), false);
        }
    }
}

/// The digits of `integer`, a whole number, in `radix`; those below the precision of the double are zeros.
fn integer_part(mut integer: f64, radix: u32) -> Vec<u8> {
    let radix_f = f64::from(radix);
    let mut digits: Vec<u8> = Vec::new();
    while binary_exponent(integer / radix_f) > 0 {
        integer /= radix_f;
        digits.push(b'0');
    }
    loop {
        let remainder = integer % radix_f;
        digits.push(DIGITS[floor_digit(remainder, radix) as usize]);
        integer = (integer - remainder) / radix_f;
        if integer <= 0.0 {
            break;
        }
    }
    digits.reverse();
    digits
}

/// `x.toString(radix)` for a finite `x` other than zero and a radix other than 10, as the reference engine writes it
/// (V8's `DoubleToRadixCString`, `src/numbers/conversions.cc`): the fraction digits stop once they tell `x` apart from
/// its neighbours, a half rounds to even, and the integer digits past the precision of the double are zeros.
fn double_to_radix(value: f64, radix: u32) -> String {
    let negative = value < 0.0;
    let value = value.abs();
    let integer = value.floor();
    let (fraction, carry) = fraction_part(value, value - integer, radix);
    let integer = integer_part(if carry { integer + 1.0 } else { integer }, radix);
    let mut out = String::with_capacity(integer.len() + fraction.len() + 2);
    if negative {
        out.push('-');
    }
    out.push_str(std::str::from_utf8(&integer).unwrap_or_default());
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(std::str::from_utf8(&fraction).unwrap_or_default());
    }
    out
}

/// `x.toFixed(digits)`.
///
/// # Errors
///
/// More than 100 digits.
pub fn to_fixed(x: f64, digits: u32) -> Result<String, RangeError> {
    check_digits("toFixed", digits, 0)?;
    Ok(rt_jsnum::number::to_fixed(x, digits as usize))
}

/// The exact decimal value of a signed integer type (`i8` to `i64` widen to it), as rt prints them.
#[must_use]
pub fn integer_to_string(v: i64) -> String {
    v.to_string()
}

/// The exact decimal value of an unsigned integer type (`u8` to `u64` widen to it), as rt prints them.
#[must_use]
pub fn unsigned_to_string(v: u64) -> String {
    v.to_string()
}

/// `ToInt32(x)`.
#[must_use]
pub fn to_int32(x: f64) -> i32 {
    rt_jsnum::number::to_int32(x)
}

/// `ToUint32(x)`.
#[must_use]
pub fn to_uint32(x: f64) -> u32 {
    rt_jsnum::number::to_uint32(x)
}

/// Checks the count of digits given to `method` against `min..=100`.
fn check_digits(method: &str, digits: u32, min: u32) -> Result<(), RangeError> {
    if (min..=MAX_DIGITS).contains(&digits) {
        Ok(())
    } else {
        Err(RangeError(format!("{method}() digits must be between {min} and {MAX_DIGITS}")))
    }
}

/// The decimal digits of `x` (finite, above zero) rounded to `count` digits, a tie going up, and the exponent of the
/// first digit: `x ≈ d.ddd × 10^e`.
fn rounded_digits(x: f64, count: usize) -> (Vec<u8>, i32) {
    let exact = format!("{x:.EXACT_DIGITS$e}");
    let (mantissa, exponent) = exact.split_once('e').unwrap_or((&exact, "0"));
    let mut exponent: i32 = exponent.parse().unwrap_or(0);
    let all: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    let mut digits = all[..count].to_vec();
    // ECMAScript takes the larger of two equally near results, so a tail of exactly one half rounds up.
    if all.get(count).is_some_and(|d| *d >= 5) {
        let mut i = count;
        loop {
            if i == 0 {
                digits.insert(0, 1);
                digits.pop();
                exponent += 1;
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    (digits, exponent)
}

/// The shortest digits that read back as `x` (finite, above zero) and the exponent of the first one.
fn shortest_digits(x: f64) -> (Vec<u8>, i32) {
    let text = format!("{x:e}");
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    (digits, exponent.parse().unwrap_or(0))
}

/// `d.ddd` from the digits.
fn with_point(digits: &[u8]) -> String {
    let text: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    if text.len() > 1 { format!("{}.{}", &text[..1], &text[1..]) } else { text }
}

/// The exponent part `e+n` or `e-n`.
fn exponent_part(e: i32) -> String {
    format!("e{}{}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// `x.toExponential(digits)`: `digits` after the point, or as few as tell `x` apart when `None`.
///
/// # Errors
///
/// More than 100 digits.
pub fn to_exponential(x: f64, digits: Option<u32>) -> Result<String, RangeError> {
    if !x.is_finite() {
        return Ok(to_string(x));
    }
    if let Some(d) = digits {
        check_digits("toExponential", d, 0)?;
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let x = x.abs();
    if x == 0.0 {
        let zeros = "0".repeat(digits.unwrap_or(0) as usize);
        let mantissa = if zeros.is_empty() { "0".to_owned() } else { format!("0.{zeros}") };
        return Ok(format!("{sign}{mantissa}e+0"));
    }
    let (d, e) = match digits {
        None => shortest_digits(x),
        Some(n) => rounded_digits(x, n as usize + 1),
    };
    Ok(format!("{sign}{}{}", with_point(&d), exponent_part(e)))
}

/// `x.toPrecision(precision)`: `precision` significant digits, or `Number::toString` when `None`.
///
/// # Errors
///
/// A precision outside 1 to 100.
pub fn to_precision(x: f64, precision: Option<u32>) -> Result<String, RangeError> {
    let Some(p) = precision else {
        return Ok(to_string(x));
    };
    if !x.is_finite() {
        return Ok(to_string(x));
    }
    check_digits("toPrecision", p, 1)?;
    let sign = if x < 0.0 { "-" } else { "" };
    let x = x.abs();
    let p = p as usize;
    let (d, e) = if x == 0.0 { (vec![0; p], 0) } else { rounded_digits(x, p) };
    let text: String = d.iter().map(|d| char::from(b'0' + d)).collect();
    let p_i32 = i32::try_from(p).unwrap_or(i32::MAX);
    let body = if e < -6 || e >= p_i32 {
        format!("{}{}", with_point(&d), exponent_part(e))
    } else if e == p_i32 - 1 {
        text
    } else if e >= 0 {
        let whole = usize::try_from(e).unwrap_or(0) + 1;
        format!("{}.{}", &text[..whole], &text[whole..])
    } else {
        format!("0.{}{text}", "0".repeat(usize::try_from(-e - 1).unwrap_or(0)))
    };
    Ok(format!("{sign}{body}"))
}

#[cfg(test)]
mod tests {
    use super::{double_to_radix, whole_to_radix};

    /// The numbers of a sequence with 1 to 53 bits, the last one that is exact included.
    fn wholes() -> impl Iterator<Item = f64> {
        let bits = (11..64).map(|shift| (0x9e37_79b9_7f4a_7c15_u64.rotate_left(shift) | 1) >> shift | 1);
        bits.chain([(1 << 53) - 1]).map(|whole| whole.to_string().parse().unwrap())
    }

    #[test]
    fn a_whole_number_has_the_same_digits_by_either_way() {
        for radix in 2..=36 {
            for x in wholes().flat_map(|whole| [whole, -whole]) {
                assert_eq!(whole_to_radix(x, radix), Some(double_to_radix(x, radix)), "{x} in base {radix}");
            }
        }
    }

    #[test]
    fn a_fraction_and_a_number_past_the_precision_are_no_whole_numbers() {
        for x in [0.5, -1.25, 9_007_199_254_740_992.0, -9_007_199_254_740_992.0, 1e300] {
            assert_eq!(whole_to_radix(x, 16), None, "{x}");
        }
    }
}
