//! Numbers as ECMAScript writes and reads them (§6.1.6.1.20 Number::toString, §7.1.4.1.1
//! StringToNumber).

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;

/// The shortest decimal digits of `x` (finite, positive) and its exponent `n` such that
/// `x = 0.d1d2… × 10^n`.
#[must_use]
pub fn digits(x: f64) -> (String, i32) {
    // Rust's `{:e}` writes the shortest representation that reads back as `x`.
    let s = format!("{x:e}");
    let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    // `x` is positive, so a digit is not zero.
    let digits = digits.trim_end_matches('0');
    let n = exp.parse::<i32>().unwrap_or(0) + 1;
    (tie_to_even(x, digits, n), n)
}

/// Of two shortest candidates at the same distance from `x`, the one whose last digit is even (§6.1.6.1.20 step 5):
/// Rust's shortest formatting takes the upper one. `digits` with exponent `n` read back as `x`; when the exact value
/// of `x` lies halfway between them and a neighbour of the same length that also reads back as `x`, the even one of
/// the two is kept.
fn tie_to_even(x: f64, digits: &str, n: i32) -> String {
    let last = digits.as_bytes()[digits.len() - 1] - b'0';
    if digits.len() < 2 || last.is_multiple_of(2) {
        return digits.to_owned();
    }
    if !may_be_halfway(x, digits.len() as i32, n) {
        return digits.to_owned();
    }
    nearest_even(x, digits, n)
}

/// [`tie_to_even`] with every decimal digit of `x`.
fn nearest_even(x: f64, digits: &str, n: i32) -> String {
    // Every decimal digit of `x`: the smallest subnormal has 767 significant ones.
    let exact = format!("{x:.1100e}");
    let (mantissa, e) = exact.split_once('e').unwrap_or((&exact, "0"));
    if e.parse::<i32>().unwrap_or(0) + 1 != n {
        return digits.to_owned();
    }
    let all: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = digits.len();
    let (prefix, tail) = all.split_at(k);
    let half = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
    // `x` = the lower neighbour + half a unit: the candidates are `prefix` and `prefix + 1`.
    let lower = prefix.to_owned();
    let neighbour = if half && lower != digits { Some(lower) } else { None };
    match neighbour {
        Some(even) if reads_back(&even, n, x) => even,
        _ => digits.to_owned(),
    }
}

/// Whether `x`, of exponent `n`, may lie halfway between two numbers of `k` digits, which needs `k + 1` significant
/// digits in its exact value. Counting them is much cheaper than writing them, and nearly every number ends here.
fn may_be_halfway(x: f64, k: i32, n: i32) -> bool {
    /// The bits of the fraction of a `f64`, and the exponent of the last of them when the exponent field is 0 or 1.
    const FRACTION: u32 = f64::MANTISSA_DIGITS - 1;
    const LOWEST: i32 = f64::MIN_EXP - f64::MANTISSA_DIGITS as i32;
    let bits = x.to_bits();
    let field = (bits >> FRACTION) as i32;
    let fraction = bits & ((1 << FRACTION) - 1);
    let (mantissa, exponent) = match field {
        0 => (fraction, LOWEST),
        _ => (fraction | 1 << FRACTION, LOWEST + field - 1),
    };
    // `x` is an odd number by a power of two.
    let exponent = exponent + mantissa.trailing_zeros() as i32;
    if exponent < 0 {
        // As many decimals as the power, and the last one is a 5.
        return n - exponent == k + 1;
    }
    // Under 2^53 the digits of an integer are its exact value.
    x >= (1u64 << f64::MANTISSA_DIGITS) as f64
}

/// Whether the digits `d` with exponent `n` read back as `x`.
fn reads_back(d: &str, n: i32, x: f64) -> bool {
    format!("0.{d}e{n}").parse::<f64>() == Ok(x)
}

/// `Number::toString(x)` in base 10.
pub fn to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if let Some(text) = short(x) {
        return text.to_string();
    }
    if x < 0.0 {
        return format!("-{}", to_string(-x));
    }
    of_digits(x)
}

/// The integer that `x`, which is not negative, is, when no other one is the same `f64`.
#[must_use]
pub fn whole(x: f64) -> Option<u64> {
    /// Every integer under it is a `f64`.
    const INTEGERS: f64 = (1u64 << f64::MANTISSA_DIGITS) as f64;
    (x < INTEGERS && x.trunc() == x).then_some(x as u64)
}

/// The text of a number, without memory of its own.
#[derive(Clone, Copy, Debug)]
pub struct Short {
    bytes: [u8; Self::MOST],
    start: usize,
}

impl Short {
    /// The digits of the greatest `u64`, a sign and a point, and room for the zeros before the decimals.
    const MOST: usize = 24;

    const fn new() -> Self {
        Self { bytes: [0; Self::MOST], start: Self::MOST }
    }

    const fn put(&mut self, byte: u8) {
        self.start -= 1;
        self.bytes[self.start] = byte;
    }

    /// Writes the last digits of `left` before the others, at least `places` of them, and gives the rest.
    const fn put_digits(&mut self, mut left: u64, places: u32) -> u64 {
        let mut written = 0;
        while written < places {
            self.put(b'0' + (left % 10) as u8);
            left /= 10;
            written += 1;
        }
        left
    }

    /// The text of an integer, with its sign.
    #[must_use]
    pub const fn integer(is_negative: bool, value: u64) -> Self {
        Self::decimal(is_negative, value, 0)
    }

    /// The text of `value` with its last `places` digits after the point.
    const fn decimal(is_negative: bool, value: u64, places: u32) -> Self {
        let mut text = Self::new();
        let mut left = value;
        if places > 0 {
            left = text.put_digits(left, places);
            text.put(b'.');
        }
        left = text.put_digits(left, 1);
        while left > 0 {
            left = text.put_digits(left, 1);
        }
        if is_negative {
            text.put(b'-');
        }
        text
    }

    /// The text, which is ASCII.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[self.start..]
    }
}

impl std::fmt::Display for Short {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(std::str::from_utf8(self.bytes()).unwrap_or_default())
    }
}

/// `Number::toString(x)` in base 10 for the integers and for the numbers with few decimals, which are nearly all that a
/// program writes, without looking for their shortest digits.
#[must_use]
pub fn short(x: f64) -> Option<Short> {
    /// Two numbers of 15 digits or fewer are never the same `f64`, so one that reads back as `x` is the shortest.
    const FIFTEEN_DIGITS: f64 = 1e15;
    const POWERS: [f64; 4] = [1e1, 1e2, 1e3, 1e4];
    let (is_negative, x) = (x < 0.0, x.abs());
    if let Some(whole) = whole(x) {
        return Some(Short::integer(is_negative, whole));
    }
    for (power, places) in POWERS.into_iter().zip(1..) {
        // The product may be rounded. The quotient is the `f64` that the decimal is read as.
        let scaled = (x * power).round();
        if scaled >= FIFTEEN_DIGITS {
            return None;
        }
        if scaled / power == x {
            return Some(Short::decimal(is_negative, scaled as u64, places));
        }
    }
    None
}

/// `Number::toString(x)` in base 10 of a finite number over 0, from its shortest digits.
fn of_digits(x: f64) -> String {
    let (d, n) = digits(x);
    let k = d.len() as i32;
    if k <= n && n <= 21 {
        return format!("{d}{}", "0".repeat((n - k) as usize));
    }
    if 0 < n && n <= 21 {
        return format!("{}.{}", &d[..n as usize], &d[n as usize..]);
    }
    if -6 < n && n <= 0 {
        return format!("0.{}{d}", "0".repeat((-n) as usize));
    }
    let e = n - 1;
    let sign = if e < 0 { '-' } else { '+' };
    if k == 1 {
        return format!("{d}e{sign}{}", e.abs());
    }
    format!("{}.{}e{sign}{}", &d[..1], &d[1..], e.abs())
}

/// `x.toFixed(digits)`: the nearest number with `digits` decimals, and the larger one of two
/// at the same distance (ECMA-262 §21.1.3.3: `(0.5).toFixed(0)` is `1`, `(2.5).toFixed(0)`
/// is `3`; Rust's formatting rounds those to even).
pub fn to_fixed(x: f64, digits: usize) -> String {
    // Every decimal digit of a double: the smallest one has 1074.
    const EXACT: usize = 1100;
    if !x.is_finite() || x.abs() >= 1e21 {
        return to_string(x);
    }
    let exact = format!("{:.*}", digits + EXACT, x.abs());
    let (keep, rest) = exact.split_at(exact.len() - EXACT);
    let mut out: Vec<u8> = keep.trim_end_matches('.').bytes().collect();
    if rest.as_bytes()[0] >= b'5' {
        increment(&mut out);
    }
    let s = String::from_utf8(out).unwrap_or_default();
    if x < 0.0 { format!("-{s}") } else { s }
}

/// Adds one in the last place of the decimal digits `d` (a `.` may be among them).
fn increment(d: &mut Vec<u8>) {
    for i in (0..d.len()).rev() {
        match d[i] {
            b'.' => {}
            b'9' => d[i] = b'0',
            c => {
                d[i] = c + 1;
                return;
            }
        }
    }
    d.insert(0, b'1');
}

/// Whether `c` is white space or a line terminator of ECMAScript: Unicode's white space without U+0085, and U+FEFF.
pub fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// The number that `digits` write in `radix`, a power of two, rounded once: to the nearest double, and to the even one
/// of two at the same distance. None when they are not digits of it.
pub fn power_of_two_digits(digits: &str, radix: u32) -> Option<f64> {
    /// A number from here on has more bits than a double, and room for one more digit.
    const ENOUGH: u64 = 1 << 58;
    let bits = radix.trailing_zeros();
    let (mut high, mut dropped, mut has_rest) = (0u64, 0i32, false);
    for c in digits.chars() {
        let digit = c.to_digit(radix)?;
        if high < ENOUGH {
            high = high << bits | u64::from(digit);
        } else {
            dropped = dropped.saturating_add(i32::try_from(bits).ok()?);
            has_rest |= digit != 0;
        }
    }
    let rounded = (high | u64::from(has_rest)) as f64;
    (!digits.is_empty()).then(|| if dropped == 0 { rounded } else { rounded * 2f64.powi(dropped) })
}

/// `ToNumber` of a string.
pub fn parse(s: &str) -> f64 {
    let t = s.trim_matches(is_space);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return power_of_two_digits(rest, radix).unwrap_or(f64::NAN);
        }
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let ok = t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
    if !ok || t.ends_with(['e', 'E']) {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseFloat`: the longest prefix that is a decimal literal.
pub fn parse_float(s: &str) -> f64 {
    let t = s.trim_start_matches(is_space);
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let start_digits = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i == start_digits || (i == start_digits + 1 && b[start_digits] == b'.') {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let d = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > d {
            i = j;
        }
    }
    t[..i].parse::<f64>().unwrap_or(f64::NAN)
}

/// `ToInt32`.
pub fn to_int32(x: f64) -> i32 {
    to_uint32(x) as i32
}

/// `ToUint32`.
pub fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4_294_967_296.0);
    m as u32
}

/// `base ** exponent`. ECMAScript differs from the C library for a base of 1 or −1: an exponent that is a NaN or an
/// infinity gives a NaN.
pub fn power(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() || (exponent.is_infinite() && base.abs() == 1.0) {
        return f64::NAN;
    }
    rt_libm::pow(base, exponent)
}
