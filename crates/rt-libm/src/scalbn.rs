/// 2^1023, 2^-1022 and 2^53.
const LARGEST: f64 = f64::from_bits(0x7fe0000000000000);
const SMALLEST: f64 = f64::from_bits(0x0010000000000000);
const SUBNORMAL: f64 = f64::from_bits(0x4340000000000000);

/// Scale the exponent: `x * 2^n`, without a second rounding when `2^n` is not a `f64`.
pub(crate) fn scalbn(mut x: f64, mut n: i32) -> f64 {
    if n > 1023 {
        x *= LARGEST;
        n -= 1023;
        if n > 1023 {
            x *= LARGEST;
            n = (n - 1023).min(1023);
        }
    } else if n < -1022 {
        // The prescaling keeps `x` out of the subnormals, which avoids double rounding.
        x *= SMALLEST * SUBNORMAL;
        n += 1022 - 53;
        if n < -1022 {
            x *= SMALLEST * SUBNORMAL;
            n = (n + 1022 - 53).max(-1022);
        }
    }
    x * f64::from_bits(((0x3ff + n) as u64) << 52)
}

#[cfg(test)]
mod tests {
    use super::scalbn;

    #[test]
    fn zeros_infinities_and_nan_stay() {
        for n in [-5000, -10, 0, 10, 5000] {
            for x in [0.0, -0.0, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(scalbn(x, n).to_bits(), x.to_bits());
            }
            assert!(scalbn(f64::NAN, n).is_nan());
        }
        assert_eq!((scalbn(f64::MIN, 0), scalbn(f64::MAX, 0)), (f64::MIN, f64::MAX));
    }

    #[test]
    fn exponents_out_of_range_scale_in_steps() {
        let least = f64::from_bits(1);
        assert_eq!(scalbn(least, 2097), 2f64.powi(1023));
        assert_eq!(scalbn(least, 1074), 1.0);
        assert_eq!(scalbn(least, 5000), f64::INFINITY);
        assert_eq!(scalbn(2f64.powi(1023), -2097), least);
        // 2^-1030 is 2^44 times the least number.
        assert_eq!(scalbn(1.0, -1030), f64::from_bits(1 << 44));
        assert_eq!(scalbn(1.0, -5000), 0.0);
    }
}
