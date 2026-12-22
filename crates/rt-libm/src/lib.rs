//! The functions of `Math` that are not exact, over `f64`: `libm` in Rust, without the unsafe reads of its arrays and
//! without what it does only to raise the exceptions of IEEE 754, which no program of rt can see.

#![forbid(unsafe_code)]

mod acos;
mod acosh;
mod asin;
mod asinh;
mod atan;
mod atan2;
mod atanh;
mod cbrt;
mod cos;
mod cosh;
mod exp;
mod expm1;
mod expo2;
mod hypot;
mod k_cos;
mod k_expo2;
mod k_sin;
mod k_tan;
mod log;
mod log10;
mod log1p;
mod log2;
mod pow;
mod rem_pio2;
mod rem_pio2_large;
mod scalbn;
mod sin;
mod sinh;
mod tan;
mod tanh;
mod words;

pub use acos::acos;
pub use acosh::acosh;
pub use asin::asin;
pub use asinh::asinh;
pub use atan::atan;
pub use atan2::atan2;
pub use atanh::atanh;
pub use cbrt::cbrt;
pub use cos::cos;
pub use cosh::cosh;
pub use exp::exp;
pub use expm1::expm1;
pub use hypot::hypot;
pub use log::log;
pub use log1p::log1p;
pub use log2::log2;
pub use log10::log10;
pub use pow::pow;
pub use sin::sin;
pub use sinh::sinh;
pub use tan::tan;
pub use tanh::tanh;

use expo2::expo2;
use k_cos::k_cos;
use k_expo2::k_expo2;
use k_sin::k_sin;
use k_tan::k_tan;
use rem_pio2::rem_pio2;
use rem_pio2_large::rem_pio2_large;
use scalbn::scalbn;
use words::{combine_words, get_high_word, get_low_word, with_set_high_word, with_set_low_word};

fn fabs(x: f64) -> f64 {
    x.abs()
}

fn floor(x: f64) -> f64 {
    x.floor()
}

fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
