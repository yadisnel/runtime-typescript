//! The entry points of `Math` that no machine instruction computes (FR-011, 019 FR-006), over `rt-libm`.

use std::cell::Cell;
use std::hash::{BuildHasher, RandomState};

use crate::entry::{EntryPoint, named};

/// The least number that rounds past the largest one of 16 bits, 65504.
const PAST_F16: f64 = 65_520.0;
/// The exponent of the least normal number of 16 bits, and the bits of its fraction.
const LEAST_EXPONENT_F16: i32 = -14;
const FRACTION_BITS_F16: i32 = 10;
/// The low half of a word, and what it shifts for the word to keep 53 bits.
const LOW_HALF: u64 = 0xffff_ffff;
const UNUSED_BITS: u32 = 11;
/// The values of the last bit of each half: 2⁻³² and 2⁻⁵³.
const HIGH_UNIT: f64 = 1.0 / 4_294_967_296.0;
const UNIT: f64 = f64::EPSILON / 2.0;

thread_local! {
    /// The state of the generator of this core, all zeros before its first number.
    static STATE: Cell<[u64; 2]> = const { Cell::new([0; 2]) };
}

/// The arc cosine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_acos(x: f64) -> f64 {
    rt_libm::acos(x)
}

/// The inverse hyperbolic cosine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_acosh(x: f64) -> f64 {
    rt_libm::acosh(x)
}

/// The arc sine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_asin(x: f64) -> f64 {
    rt_libm::asin(x)
}

/// The inverse hyperbolic sine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_asinh(x: f64) -> f64 {
    rt_libm::asinh(x)
}

/// The arc tangent.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_atan(x: f64) -> f64 {
    rt_libm::atan(x)
}

/// The angle of the point `(x, y)`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_atan2(y: f64, x: f64) -> f64 {
    rt_libm::atan2(y, x)
}

/// The inverse hyperbolic tangent.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_atanh(x: f64) -> f64 {
    rt_libm::atanh(x)
}

/// The cube root.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_cbrt(x: f64) -> f64 {
    rt_libm::cbrt(x)
}

/// The cosine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_cos(x: f64) -> f64 {
    rt_libm::cos(x)
}

/// The hyperbolic cosine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_cosh(x: f64) -> f64 {
    rt_libm::cosh(x)
}

/// `e` to the power of the argument.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_exp(x: f64) -> f64 {
    rt_libm::exp(x)
}

/// `e` to the power of the argument, minus 1.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_expm1(x: f64) -> f64 {
    rt_libm::expm1(x)
}

/// The nearest number of 16 bits, a tie going to the even one.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_f16round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if x.abs() >= PAST_F16 {
        return f64::INFINITY.copysign(x);
    }
    // The distance between two numbers of 16 bits near `x`: a power of two, which divides exactly.
    let exponent = i32::try_from((x.abs().to_bits() >> 52) & 0x7ff).unwrap_or(0) - 1023;
    let step = 2.0_f64.powi(exponent.max(LEAST_EXPONENT_F16) - FRACTION_BITS_F16);
    (x / step).round_ties_even() * step
}

/// The square root of `x * x + y * y`, without overflow.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_hypot(x: f64, y: f64) -> f64 {
    rt_libm::hypot(x, y)
}

/// The natural logarithm.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_log(x: f64) -> f64 {
    rt_libm::log(x)
}

/// The logarithm in base 10.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_log10(x: f64) -> f64 {
    rt_libm::log10(x)
}

/// The natural logarithm of 1 plus the argument.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_log1p(x: f64) -> f64 {
    rt_libm::log1p(x)
}

/// The logarithm in base 2.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_log2(x: f64) -> f64 {
    rt_libm::log2(x)
}

/// The sine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_sin(x: f64) -> f64 {
    rt_libm::sin(x)
}

/// The hyperbolic sine.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_sinh(x: f64) -> f64 {
    rt_libm::sinh(x)
}

/// The tangent.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_tan(x: f64) -> f64 {
    rt_libm::tan(x)
}

/// The hyperbolic tangent.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_tanh(x: f64) -> f64 {
    rt_libm::tanh(x)
}

/// How many zeros the `ToUint32` of `x` starts with.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_clz32(x: f64) -> i32 {
    rt_jsnum::number::to_uint32(x).leading_zeros().cast_signed()
}

/// A number from 0 up to 1 of the generator of this core, `xorshift128+`, whose seed is of the operating system.
#[unsafe(no_mangle)]
pub extern "C" fn rt_math_random() -> f64 {
    let state = STATE.get();
    let [mut a, b] = if state == [0; 2] { seed() } else { state };
    a ^= a << 23;
    a ^= a >> 17;
    a ^= b;
    a ^= b >> 26;
    STATE.set([b, a]);
    let word = a.wrapping_add(b);
    // The high half, and the bits of the low one that a number has room for.
    let [high, low] = [word >> 32, (word & LOW_HALF) >> UNUSED_BITS].map(|half| u32::try_from(half).unwrap_or(0));
    f64::from(high) * HIGH_UNIT + f64::from(low) * UNIT
}

/// Two words of the operating system, not both zero.
fn seed() -> [u64; 2] {
    let words = [0_u64, 1].map(|which| RandomState::new().hash_one(which));
    if words == [0; 2] { [1, 0] } else { words }
}

/// The functions of this module.
pub(crate) fn math_entry_points() -> [EntryPoint; 24] {
    named![
        rt_math_acos,
        rt_math_acosh,
        rt_math_asin,
        rt_math_asinh,
        rt_math_atan,
        rt_math_atan2,
        rt_math_atanh,
        rt_math_cbrt,
        rt_math_clz32,
        rt_math_cos,
        rt_math_cosh,
        rt_math_exp,
        rt_math_expm1,
        rt_math_f16round,
        rt_math_hypot,
        rt_math_log,
        rt_math_log10,
        rt_math_log1p,
        rt_math_log2,
        rt_math_random,
        rt_math_sin,
        rt_math_sinh,
        rt_math_tan,
        rt_math_tanh
    ]
}
