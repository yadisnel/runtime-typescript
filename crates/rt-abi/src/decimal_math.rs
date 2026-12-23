//! The arithmetic of `decimal` (022 FR-004). A sum, a difference, a product and a remainder are exact or fail; a
//! quotient, a conversion and a change of scale round as they are told.

use std::cmp::Ordering;

use crate::decimal::{Decimal, MAX_SCALE};
use crate::wide::Wide;

/// How many digits a coefficient has at most.
const DIGITS: u32 = MAX_SCALE;
/// The bits of the fraction of an `f64`.
const FRACTION_BITS: u32 = 52;
/// The exponent field of an `f64` whose last bit is worth 1.
const ONE_FIELD: u64 = 1075;
/// The first coefficient that is too large.
const END: u128 = 10_u128.pow(DIGITS);

/// What a value between two neighbours becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// The nearest, and of two as near the one whose last digit is even.
    HalfEven,
    /// The nearest, and of two as near the one away from zero.
    HalfUp,
    /// The nearest, and of two as near the one towards zero.
    HalfDown,
    /// The one away from zero.
    Up,
    /// The one towards zero.
    Down,
    /// The greater one.
    Ceil,
    /// The lesser one.
    Floor,
}

impl Rounding {
    /// The modes in the order of the numbers that compiled code has for them.
    pub const ALL: [Self; 7] =
        [Self::HalfEven, Self::HalfUp, Self::HalfDown, Self::Up, Self::Down, Self::Ceil, Self::Floor];

    /// Whether a coefficient grows by one when `rest`, compared with half a unit, is left out of it.
    fn grows(self, (negative, is_odd): (bool, bool), rest: Rest) -> bool {
        match (self, rest) {
            (_, Rest::Nothing) | (Self::Down, _) | (Self::HalfDown, Rest::Half) => false,
            (Self::Ceil, _) => !negative,
            (Self::Floor, _) => negative,
            (Self::HalfEven, Rest::Half) => is_odd,
            (Self::Up, _) | (Self::HalfUp, Rest::Half) => true,
            (Self::HalfEven | Self::HalfUp | Self::HalfDown, near) => near == Rest::Above,
        }
    }
}

/// What is left out of a coefficient, compared with half a unit of its last digit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    Nothing,
    Below,
    Half,
    Above,
}

impl Rest {
    /// The one of `rest`, below `unit`; `is_more` when there is something else below it.
    fn of(rest: u128, unit: u128, is_more: bool) -> Self {
        match (rest.cmp(&(unit - rest)), is_more) {
            (Ordering::Less, false) if rest == 0 => Self::Nothing,
            (Ordering::Less, _) => Self::Below,
            (Ordering::Equal, false) => Self::Half,
            _ => Self::Above,
        }
    }
}

/// Why an operation gives no `decimal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalError {
    /// The result needs more than 28 digits, or a scale that is not one of 0 to 28.
    Range,
    /// The divisor is 0.
    DivisionByZero,
    /// The number is a `NaN` or an infinity.
    NotFinite,
    /// The text is not a number.
    Syntax,
}

type Result<T> = std::result::Result<T, DecimalError>;

fn checked_scale(scale: i32) -> Result<u32> {
    u32::try_from(scale).ok().filter(|scale| *scale <= MAX_SCALE).ok_or(DecimalError::Range)
}

fn made(negative: bool, coefficient: u128, scale: u32) -> Result<Decimal> {
    Decimal::new(negative, coefficient, scale).ok_or(DecimalError::Range)
}

/// `coefficient × 10^−scale` with fewer zeros at the end when it does not fit with all of them.
fn fitted(negative: bool, mut coefficient: Wide, mut scale: u32) -> Result<Decimal> {
    loop {
        if let Some(small) = coefficient.small().filter(|small| *small < END && scale <= MAX_SCALE) {
            return made(negative, small, scale);
        }
        let (less, digit) = coefficient.divided_by_ten();
        if digit != 0 || scale == 0 {
            return Err(DecimalError::Range);
        }
        (coefficient, scale) = (less, scale - 1);
    }
}

/// `value` without the zeros at the end of its fraction.
#[must_use]
pub fn trimmed(value: Decimal) -> Decimal {
    let (mut coefficient, mut scale) = (value.coefficient(), value.scale());
    while scale > 0 && coefficient.is_multiple_of(10) {
        (coefficient, scale) = (coefficient / 10, scale - 1);
    }
    Decimal::new(value.is_negative(), coefficient, scale).unwrap_or(value)
}

/// `coefficient × 10^digits`; none when it has more than 38 digits.
fn scaled(coefficient: u128, digits: u32) -> Option<u128> {
    if coefficient == 0 { Some(0) } else { 10_u128.checked_pow(digits)?.checked_mul(coefficient) }
}

/// `a + b`.
///
/// # Errors
///
/// [`DecimalError::Range`].
pub fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    let scale = a.scale().max(b.scale());
    let [left, right] = [a, b].map(|value| Wide::product(value.coefficient(), 10_u128.pow(scale - value.scale())));
    if a.is_negative() == b.is_negative() {
        return fitted(a.is_negative(), left.plus(right), scale);
    }
    let (negative, more, less) = match left.cmp(&right) {
        Ordering::Greater => (a.is_negative(), left, right),
        _ => (b.is_negative(), right, left),
    };
    fitted(negative, more.minus(less), scale)
}

/// `-value`.
#[must_use]
pub fn negated(value: Decimal) -> Decimal {
    Decimal::new(!value.is_negative(), value.coefficient(), value.scale()).unwrap_or(value)
}

/// `a × b`.
///
/// # Errors
///
/// [`DecimalError::Range`].
pub fn multiply(a: Decimal, b: Decimal) -> Result<Decimal> {
    let product = Wide::product(a.coefficient(), b.coefficient());
    fitted(a.is_negative() != b.is_negative(), product, a.scale() + b.scale())
}

/// `a / b` with `scale` digits after the point. Without a scale it has as many as fit, up to 28, and no zeros at their
/// end.
///
/// # Errors
///
/// [`DecimalError::DivisionByZero`] and [`DecimalError::Range`].
pub fn divide(a: Decimal, b: Decimal, scale: Option<i32>, mode: Rounding) -> Result<Decimal> {
    let wanted = scale.map(checked_scale).transpose()?;
    let divisor = b.coefficient();
    if divisor == 0 {
        return Err(DecimalError::DivisionByZero);
    }
    let negative = a.is_negative() != b.is_negative();
    let (mut quotient, mut rest) = (a.coefficient() / divisor, a.coefficient() % divisor);
    // The quotient has `at` digits after the point.
    let mut at = a.scale().cast_signed() - b.scale().cast_signed();
    let end = wanted.unwrap_or(MAX_SCALE).cast_signed();
    let most_at_once = (u128::MAX / divisor).ilog10();
    while at < end {
        let room = DIGITS - quotient.checked_ilog10().map_or(0, |digits| digits + 1);
        let digits = (end - at).cast_unsigned().min(most_at_once).min(room);
        if digits == 0 {
            break;
        }
        let power = 10_u128.pow(digits);
        rest *= power;
        quotient = quotient * power + rest / divisor;
        rest %= divisor;
        at += digits.cast_signed();
    }
    if at < 0 || (wanted.is_some() && at < end) {
        return Err(DecimalError::Range);
    }
    let (quotient, left) = if at > end {
        without_digits(quotient, (at - end).cast_unsigned(), rest != 0)
    } else {
        (quotient, Rest::of(rest, divisor, false))
    };
    let quotient = quotient + u128::from(mode.grows((negative, quotient % 2 == 1), left));
    let value = fitted(negative, Wide::from(quotient), at.min(end).cast_unsigned())?;
    if wanted.is_some_and(|scale| scale != value.scale()) {
        return Err(DecimalError::Range);
    }
    Ok(if wanted.is_none() { trimmed(value) } else { value })
}

/// `coefficient` without its last `digits`, and what they are.
fn without_digits(coefficient: u128, digits: u32, is_more: bool) -> (u128, Rest) {
    let unit = 10_u128.pow(digits);
    (coefficient / unit, Rest::of(coefficient % unit, unit, is_more))
}

/// What is left of `a` after its division by `b` rounded towards zero, with the sign of `a`.
///
/// # Errors
///
/// [`DecimalError::DivisionByZero`].
pub fn remainder(a: Decimal, b: Decimal) -> Result<Decimal> {
    if b.coefficient() == 0 {
        return Err(DecimalError::DivisionByZero);
    }
    let (left, right) = (a.coefficient(), b.coefficient());
    let Some(missing) = b.scale().checked_sub(a.scale()) else {
        // A divisor that does not fit with the scale of `a` is greater than it.
        let divisor = scaled(right, a.scale() - b.scale()).unwrap_or(u128::MAX);
        return made(a.is_negative(), left % divisor, a.scale());
    };
    let rest = (0..missing).fold(left % right, |rest, _| rest * 10 % right);
    made(a.is_negative(), rest, b.scale())
}

/// The order of `a` and `b` by their values: 1.0 is equal to 1.00.
#[must_use]
pub fn compare(a: Decimal, b: Decimal) -> Ordering {
    if a.is_negative() != b.is_negative() {
        return b.is_negative().cmp(&a.is_negative());
    }
    let scale = a.scale().max(b.scale());
    // What has more than 38 digits is greater than any coefficient that is not changed.
    let [left, right] = [a, b].map(|value| scaled(value.coefficient(), scale - value.scale()).unwrap_or(u128::MAX));
    if a.is_negative() { right.cmp(&left) } else { left.cmp(&right) }
}

/// `value` rounded to `scale` digits after the point; itself when it has no more.
///
/// # Errors
///
/// [`DecimalError::Range`].
pub fn round(value: Decimal, scale: i32, mode: Rounding) -> Result<Decimal> {
    let scale = checked_scale(scale)?;
    let Some(digits) = value.scale().checked_sub(scale) else { return Ok(value) };
    let (kept, rest) = without_digits(value.coefficient(), digits, false);
    let grows = mode.grows((value.is_negative(), kept % 2 == 1), rest);
    made(value.is_negative(), kept + u128::from(grows), scale)
}

/// `value` with `scale` digits after the point.
///
/// # Errors
///
/// [`DecimalError::Range`] when it needs more, or more than 28 in all.
pub fn with_scale(value: Decimal, scale: i32) -> Result<Decimal> {
    let scale = checked_scale(scale)?;
    let Some(missing) = scale.checked_sub(value.scale()) else {
        let (kept, rest) = without_digits(value.coefficient(), value.scale() - scale, false);
        return if rest == Rest::Nothing { made(value.is_negative(), kept, scale) } else { Err(DecimalError::Range) };
    };
    let coefficient = scaled(value.coefficient(), missing).ok_or(DecimalError::Range)?;
    made(value.is_negative(), coefficient, scale)
}

/// The `decimal` with `scale` digits after the point nearest to `number`, whose exact value counts.
///
/// # Errors
///
/// [`DecimalError::NotFinite`] and [`DecimalError::Range`].
pub fn from_number(number: f64, scale: i32, mode: Rounding) -> Result<Decimal> {
    if !number.is_finite() {
        return Err(DecimalError::NotFinite);
    }
    let scale = checked_scale(scale)?;
    let negative = number < 0.0;
    let count = |times: u64| u32::try_from(times).unwrap_or(u32::MAX);
    let bits = number.abs().to_bits();
    let (field, fraction) = (bits >> FRACTION_BITS, u128::from(bits & ((1 << FRACTION_BITS) - 1)));
    // `number` is `whole × 2^−halvings`, or `whole × 2^doublings`.
    let whole = if field == 0 { fraction } else { fraction | 1 << FRACTION_BITS };
    let units = Wide::product(whole, 10_u128.pow(scale));
    let (coefficient, rest) = if let Some(halvings) = ONE_FIELD.checked_sub(field.max(1)) {
        let (kept, half, is_more) = units.halved(count(halvings));
        let rest = match (half, is_more) {
            (false, false) => Rest::Nothing,
            (false, true) => Rest::Below,
            (true, false) => Rest::Half,
            (true, true) => Rest::Above,
        };
        (kept.small(), rest)
    } else {
        let doublings = count(field - ONE_FIELD);
        let small = units.small().filter(|units| units.leading_zeros() > doublings);
        (small.map(|units| units << doublings), Rest::Nothing)
    };
    let coefficient = coefficient.filter(|coefficient| *coefficient < END).ok_or(DecimalError::Range)?;
    let grows = mode.grows((negative, coefficient % 2 == 1), rest);
    made(negative, coefficient + u128::from(grows), scale)
}

/// The value of a text: a sign, digits with a point among them or not, and an exponent.
///
/// # Errors
///
/// [`DecimalError::Syntax`] and [`DecimalError::Range`].
pub fn parse(text: &[u8]) -> Result<Decimal> {
    let (negative, text) = match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    };
    let end = text.iter().position(|byte| byte.eq_ignore_ascii_case(&b'e'));
    let (digits, exponent) = end.map_or((text, None), |end| (&text[..end], Some(&text[end + 1..])));
    let exponent = exponent.map_or(Ok(0), exponent_of)?;
    let point = digits.iter().position(|byte| *byte == b'.');
    let (whole, fraction) = point.map_or((digits, &[][..]), |at| (&digits[..at], &digits[at + 1..]));
    if whole.len() + fraction.len() == 0 || !whole.iter().chain(fraction).all(u8::is_ascii_digit) {
        return Err(DecimalError::Syntax);
    }
    // The zeros at the end wait: they count only before another digit, or when they fit.
    let (mut coefficient, mut zeros) = (0_u128, 0_i64);
    for digit in whole.iter().chain(fraction).map(|byte| u128::from(byte - b'0')) {
        if digit == 0 {
            zeros += 1;
            continue;
        }
        coefficient = longer(coefficient, zeros + 1)? + digit;
        zeros = 0;
    }
    let scale = i64::try_from(fraction.len()).unwrap_or(i64::MAX).saturating_sub(exponent);
    if coefficient == 0 {
        return made(false, 0, u32::try_from(scale.clamp(0, i64::from(MAX_SCALE))).unwrap_or_default());
    }
    let scale = scale - zeros;
    // As many of the zeros as the text has and fit; those below the point are part of the scale.
    let room = i64::from(DIGITS - 1 - coefficient.ilog10());
    let wanted = zeros.min(room).min(i64::from(MAX_SCALE).saturating_sub(scale)).max(0);
    let kept = wanted.max(scale.saturating_neg());
    let scale = u32::try_from(scale.saturating_add(kept)).map_err(|_| DecimalError::Range)?;
    made(negative, longer(coefficient, kept)?, scale)
}

/// `coefficient` with `zeros` more digits.
fn longer(coefficient: u128, zeros: i64) -> Result<u128> {
    let zeros = u32::try_from(zeros).unwrap_or(u32::MAX);
    scaled(coefficient, zeros).filter(|coefficient| *coefficient < END).ok_or(DecimalError::Range)
}

/// The exponent that a text is, or one that no value admits when it is longer.
fn exponent_of(text: &[u8]) -> Result<i64> {
    let (negative, digits) = match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(DecimalError::Syntax);
    }
    let size = digits.iter().fold(0_i64, |size, byte| (size * 10 + i64::from(byte - b'0')).min(1 << 40));
    Ok(if negative { -size } else { size })
}

/// The digits of `value`, with a point before the last `scale` and no exponent.
#[must_use]
pub fn to_text(value: Decimal) -> String {
    let sign = if value.is_negative() { "-" } else { "" };
    let (coefficient, scale) = (value.coefficient(), value.scale() as usize);
    if scale == 0 {
        return format!("{sign}{coefficient}");
    }
    let digits = format!("{coefficient:0width$}", width = scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    format!("{sign}{whole}.{fraction}")
}

/// The number nearest to `value`.
#[must_use]
pub fn to_number(value: Decimal) -> f64 {
    to_text(value).parse().unwrap_or(f64::NAN)
}

/// `value` rounded to an integer, as an `i64`.
///
/// # Errors
///
/// [`DecimalError::Range`] when an `i64` does not hold it.
pub fn to_long(value: Decimal, mode: Rounding) -> Result<i64> {
    let whole = round(value, 0, mode)?;
    let size = i128::try_from(whole.coefficient()).map_err(|_| DecimalError::Range)?;
    i64::try_from(if whole.is_negative() { -size } else { size }).map_err(|_| DecimalError::Range)
}
