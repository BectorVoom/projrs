//! Sine, logarithm, and similar functions for f64.
//!
//! Backends have no such functions for f64, or some with unknown errors. These use
//! only `+ - * /`, `sqrt`, `fma`, and the bits. The polynomials are those of FreeBSD's
//! msun, which `libm` uses on the CPU as well (`docs/PROVENANCE.md` has its notice). In
//! 10,000,000 points for each function, no result was more than 5 units in the last place
//! from that of the CPU, apart from `pow` with 16.

mod exponential;
mod hyperbolic;
mod inverse_trigonometric;
mod trigonometric;

pub use exponential::{exp, exp_m1, ln, ln_1p, pow};
pub use hyperbolic::{asinh, atanh, cosh, sinh};
pub use inverse_trigonometric::{acos, asin, atan, atan2};
pub use trigonometric::{SinCos, cos, sin, sin_cos, tan};

use cubecl::prelude::*;

use crate::bits::abs;

/// Length of the vector `(x, y)`, without overflow in between.
#[cube]
pub fn hypot(x: f64, y: f64) -> f64 {
    let first = abs(x);
    let second = abs(y);
    let big = select(first < second, second, first);
    let small = select(first < second, first, second);
    let ratio = small / select(big == 0.0f64, 1.0f64, big);
    big * Sqrt::sqrt(fma(ratio, ratio, 1.0f64))
}
