//! Decimal numbers with the rounding of ECMA-402: the digits that `Intl.NumberFormat` and `Intl.PluralRules` show of a
//! value (`FormatNumericToString`).

use std::cmp::Ordering;

/// The largest exponent that is read; a number beyond it is far from what an `f64` holds.
const EXPONENT_LIMIT: i32 = 1_000_000;

/// A decimal number: `0.d₁d₂d₃… × 10^point`, without zeros at either end of its digits. Zero has no digits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decimal {
    negative: bool,
    /// The digits, each from 0 to 9.
    digits: Vec<u8>,
    point: i32,
}

/// `roundingMode`: what a value between two that can be shown becomes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Toward positive infinity.
    Ceil,
    /// Toward negative infinity.
    Floor,
    /// Away from zero.
    Expand,
    /// Toward zero.
    Trunc,
    /// The nearest, and of two the one toward positive infinity.
    HalfCeil,
    /// The nearest, and of two the one toward negative infinity.
    HalfFloor,
    /// The nearest, and of two the one away from zero.
    #[default]
    HalfExpand,
    /// The nearest, and of two the one toward zero.
    HalfTrunc,
    /// The nearest, and of two the even one.
    HalfEven,
}

impl Mode {
    /// Whether the size of the value goes up, when `half` compares what is left with half a step.
    fn goes_up(self, half: Ordering, negative: bool, odd: bool) -> bool {
        let on_tie = match self {
            Mode::Ceil => return !negative,
            Mode::Floor => return negative,
            Mode::Expand => return true,
            Mode::Trunc => return false,
            Mode::HalfCeil => !negative,
            Mode::HalfFloor => negative,
            Mode::HalfExpand => true,
            Mode::HalfTrunc => false,
            Mode::HalfEven => odd,
        };
        half.is_gt() || (half.is_eq() && on_tie)
    }
}

/// Which digits are shown (`[[RoundingType]]`). Each pair is the least and the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    /// `minimumFractionDigits` and `maximumFractionDigits`.
    Fraction(u8, u8),
    /// `minimumSignificantDigits` and `maximumSignificantDigits`.
    Significant(u8, u8),
    /// Both, and the one that keeps more digits wins: `roundingPriority: "morePrecision"`.
    More {
        /// Those of [`Precision::Fraction`].
        fraction: (u8, u8),
        /// Those of [`Precision::Significant`].
        significant: (u8, u8),
    },
    /// Both, and the one that keeps fewer digits wins: `roundingPriority: "lessPrecision"`.
    Less {
        /// Those of [`Precision::Fraction`].
        fraction: (u8, u8),
        /// Those of [`Precision::Significant`].
        significant: (u8, u8),
    },
}

/// The options that say which digits a value is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigitOptions {
    /// How many digits.
    pub precision: Precision,
    /// `minimumIntegerDigits`.
    pub integer: u8,
    /// `roundingMode`.
    pub mode: Mode,
    /// `roundingIncrement`: the last digit goes in steps of this many.
    pub increment: u16,
    /// `trailingZeroDisplay: "stripIfInteger"`.
    pub strip_if_integer: bool,
}

impl Default for DigitOptions {
    fn default() -> DigitOptions {
        DigitOptions {
            precision: Precision::Fraction(0, 3),
            integer: 1,
            mode: Mode::HalfExpand,
            increment: 1,
            strip_if_integer: false,
        }
    }
}

/// The digits a value is shown with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Whether it has a minus sign; `-0` has it.
    pub negative: bool,
    /// The digits before the point, one at least.
    pub integer: String,
    /// The digits after the point.
    pub fraction: String,
}

impl Shown {
    /// Whether every digit is a zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.integer.bytes().chain(self.fraction.bytes()).all(|digit| digit == b'0')
    }

    /// Whether it is 1, whatever the zeros after the point.
    #[must_use]
    pub fn is_one(&self) -> bool {
        self.integer.trim_start_matches('0') == "1" && self.fraction.bytes().all(|digit| digit == b'0')
    }

    /// The digits of the number times `10^power`: `1.2` and 3 are `1200`, and `1.2` and -1 are `0.12`.
    #[must_use]
    pub fn times_power_of_ten(&self, power: i32) -> Shown {
        let size = usize::try_from(power.unsigned_abs()).unwrap_or(usize::MAX);
        let (integer, fraction) = if power < 0 {
            let padded = format!("{}{}", "0".repeat((size + 1).saturating_sub(self.integer.len())), self.integer);
            let (integer, moved) = padded.split_at(padded.len() - size);
            (integer.to_owned(), format!("{moved}{}", self.fraction))
        } else {
            let (moved, left) = self.fraction.split_at(size.min(self.fraction.len()));
            (format!("{}{moved}{}", self.integer, "0".repeat(size - moved.len())), left.to_owned())
        };
        Shown { negative: self.negative, integer, fraction }
    }
}

/// A value rounded, how many digits it shows after the point, and the power of ten of the last digit that was kept.
struct Rounded {
    value: Decimal,
    fraction: usize,
    magnitude: i32,
}

impl Decimal {
    /// The number that a finite `f64` is written as, the shortest that is read back as the same one. `None` for NaN and
    /// the infinities.
    #[must_use]
    pub fn from_f64(value: f64) -> Option<Decimal> {
        value.is_finite().then(|| Decimal::parse(&format!("{value:e}")).unwrap_or_default())
    }

    /// The number of a decimal literal such as `-12.50e3`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Decimal> {
        let (negative, rest) = match text.as_bytes().first()? {
            b'-' => (true, &text[1..]),
            b'+' => (false, &text[1..]),
            _ => (false, text),
        };
        let (mantissa, exponent) = match rest.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, parse_exponent(exponent)?),
            None => (rest, 0),
        };
        let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits: Vec<u8> = integer.bytes().chain(fraction.bytes()).map(|byte| byte.wrapping_sub(b'0')).collect();
        if digits.is_empty() || digits.iter().any(|digit| *digit > 9) {
            return None;
        }
        let point = i32::try_from(integer.len()).ok()?;
        Some(Decimal { negative, digits, point: point + exponent }.trimmed())
    }

    /// Whether it is zero, with either sign.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// Whether it has a minus sign; `-0` has it.
    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// The power of ten of its first digit: 3 of `1234`, and 0 of zero.
    #[must_use]
    pub fn magnitude(&self) -> i32 {
        if self.is_zero() { 0 } else { self.point - 1 }
    }

    /// The number times `10^power`.
    #[must_use]
    pub fn scaled(&self, power: i32) -> Decimal {
        let point = if self.is_zero() { 0 } else { self.point + power };
        Decimal { point, ..self.clone() }
    }

    fn trimmed(mut self) -> Decimal {
        let first = self.digits.iter().position(|digit| *digit != 0).unwrap_or(self.digits.len());
        let last = self.digits.iter().rposition(|digit| *digit != 0).map_or(first, |at| at + 1);
        self.point = if first == last { 0 } else { self.point - i32::try_from(first).unwrap_or(EXPONENT_LIMIT) };
        self.digits = self.digits[first..last].to_vec();
        self
    }

    /// The digit of `10^power`.
    fn digit(&self, power: i32) -> u8 {
        usize::try_from(self.point - 1 - power).ok().and_then(|at| self.digits.get(at)).copied().unwrap_or(0)
    }

    /// The nearest multiple of `increment × 10^power` that `mode` chooses.
    #[must_use]
    pub fn rounded(&self, power: i32, increment: u16, mode: Mode) -> Decimal {
        let step = u32::from(increment.max(1));
        let (mut quotient, mut left) = (Vec::new(), 0_u32);
        // The digits from the first down to that of `power`, divided by the step.
        for at in (power..self.point).rev() {
            left = left * 10 + u32::from(self.digit(at));
            quotient.push(u8::try_from(left / step).unwrap_or(9));
            left %= step;
        }
        let half = self.compared_with_half(power, left, step);
        let exact = left == 0 && !self.has_digits_below(power);
        let odd = quotient.last().is_some_and(|digit| digit % 2 == 1);
        if !exact && mode.goes_up(half, self.negative, odd) {
            add_one(&mut quotient);
        }
        let digits = multiplied(&quotient, step);
        let point = i32::try_from(digits.len()).unwrap_or(EXPONENT_LIMIT) + power;
        Decimal { negative: self.negative, digits, point }.trimmed()
    }

    fn has_digits_below(&self, power: i32) -> bool {
        !self.is_zero() && self.point - i32::try_from(self.digits.len()).unwrap_or(EXPONENT_LIMIT) < power
    }

    /// `left` and the digits below `power`, compared with half of `step`.
    fn compared_with_half(&self, power: i32, left: u32, step: u32) -> Ordering {
        let below = self.has_digits_below(power);
        match (2 * left).cmp(&step) {
            Ordering::Equal if below => Ordering::Greater,
            // Half of an odd step falls in the middle of the next digit.
            Ordering::Less if 2 * left + 1 == step => match self.digit(power - 1).cmp(&5) {
                Ordering::Equal if self.has_digits_below(power - 1) => Ordering::Greater,
                next => next,
            },
            other => other,
        }
    }

    /// The digits that `options` show of the number.
    #[must_use]
    pub fn shown(&self, options: &DigitOptions) -> Shown {
        let Rounded { value, mut fraction, .. } = self.with_precision(options);
        let is_integer = value.is_zero() || !value.has_digits_below(0);
        if options.strip_if_integer && is_integer {
            fraction = 0;
        }
        let whole = value.point.max(i32::from(options.integer.max(1)));
        let digits = |from: i32, to: i32| (to..from).rev().map(|at| char::from(b'0' + value.digit(at))).collect();
        let last = -i32::try_from(fraction).unwrap_or(EXPONENT_LIMIT);
        Shown { negative: value.negative, integer: digits(whole, 0), fraction: digits(0, last) }
    }

    fn with_precision(&self, options: &DigitOptions) -> Rounded {
        let by_fraction = |(least, most)| self.with_fraction(least, most, options);
        let by_significant = |(least, most)| self.with_significant(least, most, options.mode);
        match options.precision {
            Precision::Fraction(least, most) => by_fraction((least, most)),
            Precision::Significant(least, most) => by_significant((least, most)),
            Precision::More { fraction, significant } => {
                let (fixed, precise) = (by_fraction(fraction), by_significant(significant));
                if precise.magnitude <= fixed.magnitude { precise } else { fixed }
            }
            Precision::Less { fraction, significant } => {
                let (fixed, precise) = (by_fraction(fraction), by_significant(significant));
                if precise.magnitude <= fixed.magnitude { fixed } else { precise }
            }
        }
    }

    /// `ToRawFixed`.
    fn with_fraction(&self, least: u8, most: u8, options: &DigitOptions) -> Rounded {
        let magnitude = -i32::from(most);
        let value = self.rounded(magnitude, options.increment, options.mode);
        let fraction = value.fraction_digits().max(usize::from(least));
        Rounded { value, fraction, magnitude }
    }

    /// `ToRawPrecision`.
    fn with_significant(&self, least: u8, most: u8, mode: Mode) -> Rounded {
        let value = self.rounded(self.magnitude() - i32::from(most) + 1, 1, mode);
        // Rounding may have made it one digit longer: 9.99 is 10.
        let magnitude = value.magnitude() - i32::from(most) + 1;
        let shown = usize::try_from(i32::from(least) - 1 - value.magnitude()).unwrap_or(0);
        Rounded { fraction: value.fraction_digits().max(shown), value, magnitude }
    }

    /// How many digits it has after the point.
    fn fraction_digits(&self) -> usize {
        let last = i32::try_from(self.digits.len()).unwrap_or(EXPONENT_LIMIT) - self.point;
        usize::try_from(last).unwrap_or(0)
    }
}

fn parse_exponent(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let size = digits.parse::<i32>().map_or(EXPONENT_LIMIT, |size| size.min(EXPONENT_LIMIT));
    Some(if text.starts_with('-') { -size } else { size })
}

fn add_one(digits: &mut Vec<u8>) {
    for digit in digits.iter_mut().rev() {
        if *digit < 9 {
            *digit += 1;
            return;
        }
        *digit = 0;
    }
    digits.insert(0, 1);
}

fn multiplied(digits: &[u8], by: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(digits.len() + 4);
    let mut carry = 0;
    for digit in digits.iter().rev() {
        carry += u32::from(*digit) * by;
        out.push(u8::try_from(carry % 10).unwrap_or(0));
        carry /= 10;
    }
    while carry > 0 {
        out.push(u8::try_from(carry % 10).unwrap_or(0));
        carry /= 10;
    }
    out.reverse();
    out
}
