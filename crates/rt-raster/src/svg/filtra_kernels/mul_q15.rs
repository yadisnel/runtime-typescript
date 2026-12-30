use crate::svg::lanes::{Loops, Simd, i16x16};

// The product of signed Q15 numbers, rounded to nearest. `-32768 * -32768` overflows, with a
// result that depends on the level, so callers must avoid it.
pub(crate) trait MulQ15: Simd {
    fn mul_q15(self, a: i16x16<Self>, b: i16x16<Self>) -> i16x16<Self>;
}

impl MulQ15 for Loops {
    #[inline(always)]
    fn mul_q15(self, a: i16x16<Self>, b: i16x16<Self>) -> i16x16<Self> {
        let product = std::array::from_fn(|i| ((i32::from(a[i]) * i32::from(b[i]) + (1 << 14)) >> 15) as i16);
        i16x16::simd_from(self, product)
    }
}
