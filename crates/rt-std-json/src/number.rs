//! The numbers of a text, read into each numeric type without rounding (026 FR-004).

/// Why a number does not fit in the type asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberError {
    /// It has a fractional part and the type is an integer.
    NotInteger,
    /// It is outside the range of the type.
    OutOfRange,
}

/// A number as the text writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number<'a> {
    text: &'a str,
}

impl<'a> Number<'a> {
    /// The number at the start of `bytes`, or `None` when JSON does not write a number that way. What follows it is for
    /// the caller to check.
    pub(crate) fn read(bytes: &'a [u8]) -> Option<Self> {
        let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
        let mut at = usize::from(bytes.first() == Some(&b'-'));
        let whole = digits(at);
        if whole == 0 || (whole > 1 && bytes[at] == b'0') {
            return None;
        }
        at += whole;
        if bytes.get(at) == Some(&b'.') {
            let fraction = digits(at + 1);
            if fraction == 0 {
                return None;
            }
            at += 1 + fraction;
        }
        if let Some(b'e' | b'E') = bytes.get(at) {
            at += 1 + usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
            let exponent = digits(at);
            if exponent == 0 {
                return None;
            }
            at += exponent;
        }
        std::str::from_utf8(&bytes[..at]).ok().map(|text| Self { text })
    }

    /// The number as it is written.
    pub fn text(self) -> &'a str {
        self.text
    }

    /// The nearest `f64`, which is infinite for a number over the largest one, as `JSON.parse` gives.
    pub fn to_f64(self) -> f64 {
        // `f64` reads every number that JSON writes.
        self.text.parse().unwrap_or(f64::NAN)
    }

    /// The nearest `f64`.
    ///
    /// # Errors
    ///
    /// [`NumberError::OutOfRange`] when the number is over the largest one.
    pub fn as_f64(self) -> Result<f64, NumberError> {
        Some(self.to_f64()).filter(|x| x.is_finite()).ok_or(NumberError::OutOfRange)
    }

    /// The exact value, between `min` and `max`. `1.0` and `10e-1` are the integer 1.
    ///
    /// # Errors
    ///
    /// [`NumberError::NotInteger`] and [`NumberError::OutOfRange`].
    pub fn as_integer(self, min: i128, max: i128) -> Result<i128, NumberError> {
        let (negative, digits) = self.text.strip_prefix('-').map_or((false, self.text), |d| (true, d));
        let magnitude = digits.parse::<i128>().or_else(|_| scaled(digits))?;
        let value = if negative { -magnitude } else { magnitude };
        if (min..=max).contains(&value) { Ok(value) } else { Err(NumberError::OutOfRange) }
    }
}

/// The value of an unsigned number that `i128` does not read: it has a fraction, an exponent or too many digits.
fn scaled(digits: &str) -> Result<i128, NumberError> {
    let (mantissa, exponent) = digits.split_once(['e', 'E']).unwrap_or((digits, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all: Vec<u8> = whole.bytes().chain(fraction.bytes()).skip_while(|&b| b == b'0').collect();
    let zeros = all.iter().rev().take_while(|&&b| b == b'0').count();
    let significant = &all[..all.len() - zeros];
    if significant.is_empty() {
        return Ok(0);
    }
    // An exponent that does not fit is larger than the number of digits of any text.
    let exponent = exponent.parse::<i64>().unwrap_or(if exponent.starts_with('-') { i64::MIN } else { i64::MAX });
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    // The power of ten that multiplies the significant digits.
    let power = exponent.saturating_sub(count(fraction.len())).saturating_add(count(zeros));
    if power < 0 {
        return Err(NumberError::NotInteger);
    }
    let digit = |value: i128, &d: &u8| value.checked_mul(10)?.checked_add(i128::from(d - b'0'));
    let value = significant.iter().try_fold(0, digit);
    let scale = u32::try_from(power).ok().and_then(|power| 10i128.checked_pow(power));
    value.zip(scale).and_then(|(value, scale)| value.checked_mul(scale)).ok_or(NumberError::OutOfRange)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Number<'_> {
        let n = Number::read(text.as_bytes()).expect(text);
        assert_eq!(n.text(), text);
        n
    }

    fn integer(text: &str) -> Result<i128, NumberError> {
        number(text).as_integer(i64::MIN.into(), i64::MAX.into())
    }

    #[test]
    fn integers_are_exact() {
        for (text, value) in [
            ("0", 0),
            ("-0", 0),
            ("0.000", 0),
            ("0e999999999999999999999", 0),
            ("-0.0E-5", 0),
            ("9223372036854775807", i64::MAX),
            ("-9223372036854775808", i64::MIN),
            ("9223372036854775.807e3", i64::MAX),
            ("922337203685477580700e-2", i64::MAX),
            ("1.0", 1),
            ("10e-1", 1),
            ("1e3", 1000),
            ("0.00120E+4", 12),
            ("-12.50e1", -125),
        ] {
            assert_eq!(integer(text), Ok(value.into()), "{text}");
        }
        let zeros = format!("1{}e-5000", "0".repeat(5000));
        assert_eq!(integer(&zeros), Ok(1));
    }

    #[test]
    fn what_is_not_an_integer_of_the_range_is_an_error() {
        let long = "9".repeat(60);
        let large = ["9223372036854775808", "-9223372036854775809", "1e19", "1e99999999999999999999", "1e40", "12e38"];
        for text in large.into_iter().chain([long.as_str(), &format!("{long}.0")]) {
            assert_eq!(integer(text), Err(NumberError::OutOfRange), "{text}");
        }
        for text in ["0.5", "1.0000000000000000000000000001", "1e-1", "15e-1", "1e-99999999999999999999"] {
            assert_eq!(integer(text), Err(NumberError::NotInteger), "{text}");
        }
        assert_eq!(number("256").as_integer(0, 255), Err(NumberError::OutOfRange));
        assert_eq!(number("-1").as_integer(0, 255), Err(NumberError::OutOfRange));
        assert_eq!(number("18446744073709551615").as_integer(0, u64::MAX.into()), Ok(u64::MAX.into()));
    }

    #[test]
    fn floats_are_the_nearest_ones() {
        assert_eq!(number("0.1").as_f64(), Ok(0.1));
        assert_eq!(number("5e-324").as_f64(), Ok(5e-324));
        assert_eq!(number("1e-400").as_f64(), Ok(0.0));
        assert!(number("-0").to_f64().is_sign_negative());
        assert_eq!(number("1.7976931348623157e308").as_f64(), Ok(f64::MAX));
        assert_eq!(number("-1e999").as_f64(), Err(NumberError::OutOfRange));
        assert!(number("-1e999").to_f64() < f64::MIN);
    }

    #[test]
    fn only_the_numbers_of_json_are_read() {
        for text in ["", "-", "+1", "01", "-01", ".5", "1.", "1.e1", "1e", "1e+", "-a", "Infinity", "NaN"] {
            assert_eq!(Number::read(text.as_bytes()), None, "{text}");
        }
        for (text, read) in [("1,", "1"), ("0x1", "0"), ("1.5.2", "1.5"), ("1e5e5", "1e5"), ("-0]", "-0")] {
            assert_eq!(Number::read(text.as_bytes()).map(Number::text), Some(read));
        }
    }
}
