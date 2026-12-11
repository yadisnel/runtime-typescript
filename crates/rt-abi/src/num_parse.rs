//! Numbers read as ECMAScript reads them (004 FR-010): `StringToNumber` (`Number(s)` and unary `+`), `parseFloat` and
//! `parseInt`, from `rt-jsnum` (D-058).

/// `ToNumber` of a string: `Number(s)` and `+s`.
#[must_use]
pub fn to_number(s: &str) -> f64 {
    rt_jsnum::number::parse(s)
}

/// `parseFloat(s)`.
#[must_use]
pub fn parse_float(s: &str) -> f64 {
    rt_jsnum::number::parse_float(s)
}

/// `parseInt(s, radix)`, with `radix` 0 when the call gives none (ECMA-262 §19.2.5). The value of the digits is exact
/// and rounded once for the radixes 10 and the powers of two, as the standard requires; for the other radixes the
/// standard allows an approximation, and this one is the reference engine's (V8's `NumberParseIntHelper`): parts of up
/// to 32 bits folded into a double with a fused multiply-add.
#[must_use]
pub fn parse_int(s: &str, radix: i32) -> f64 {
    let mut t = s.trim_start_matches(rt_jsnum::number::is_space);
    let negative = t.starts_with('-');
    if negative || t.starts_with('+') {
        t = &t[1..];
    }
    let mut radix = radix;
    let mut strip_prefix = true;
    if radix == 0 {
        radix = 10;
    } else if !(2..=36).contains(&radix) {
        return f64::NAN;
    } else if radix != 16 {
        strip_prefix = false;
    }
    if strip_prefix && let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        t = rest;
        radix = 16;
    }
    // The radix is from 2 to 36 here.
    let radix = radix.unsigned_abs();
    let end = t.find(|c: char| c.to_digit(radix).is_none()).unwrap_or(t.len());
    let digits = &t[..end];
    if digits.is_empty() {
        return f64::NAN;
    }
    let value = match radix {
        10 => digits.parse::<f64>().unwrap_or(f64::INFINITY),
        2 | 4 | 8 | 16 | 32 => rt_jsnum::bigint::BigInt::parse_radix(digits, radix).map_or(f64::NAN, |b| b.to_f64()),
        _ => approximate(digits, radix),
    };
    if negative { -value } else { value }
}

/// The value of `digits` in `radix` as the reference engine approximates it: the longest parts whose multiplier stays
/// within 32 bits, each folded in as `value × multiplier + part`.
fn approximate(digits: &str, radix: u32) -> f64 {
    const MAXIMUM_MULTIPLIER: u32 = u32::MAX / 36;
    let mut value = 0.0_f64;
    let mut rest = digits.chars().peekable();
    while rest.peek().is_some() {
        let (mut part, mut multiplier) = (0_u32, 1_u32);
        while let Some(d) = rest.peek().and_then(|c| c.to_digit(radix)) {
            let next = multiplier * radix;
            if next > MAXIMUM_MULTIPLIER {
                break;
            }
            part = part * radix + d;
            multiplier = next;
            rest.next();
        }
        // One rounding, as the reference engine computes `value * multiplier + part` on arm64 (a fused
        // multiply-add): the result is the same on every target.
        value = value.mul_add(f64::from(multiplier), f64::from(part));
        if value.is_infinite() {
            break;
        }
    }
    value
}
