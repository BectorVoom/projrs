use cubecl::prelude::*;

use crate::transcendental as math;

/// One of the functions in [`transcendental`](crate::transcendental).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Function {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Asinh,
    Atanh,
    Exp,
    ExpM1,
    Ln,
    Ln1p,
    Atan2,
    Hypot,
    Pow,
}

#[cube]
fn call(#[comptime] function: Function, x: f64, y: f64) -> f64 {
    match function {
        Function::Sin => math::sin(x),
        Function::Cos => math::cos(x),
        Function::Tan => math::tan(x),
        Function::Asin => math::asin(x),
        Function::Acos => math::acos(x),
        Function::Atan => math::atan(x),
        Function::Sinh => math::sinh(x),
        Function::Cosh => math::cosh(x),
        Function::Asinh => math::asinh(x),
        Function::Atanh => math::atanh(x),
        Function::Exp => math::exp(x),
        Function::ExpM1 => math::exp_m1(x),
        Function::Ln => math::ln(x),
        Function::Ln1p => math::ln_1p(x),
        Function::Atan2 => math::atan2(x, y),
        Function::Hypot => math::hypot(x, y),
        Function::Pow => math::pow(x, y),
    }
}

/// Replaces the first number of each pair with the value of the function. This is for
/// tests of the functions alone.
#[cube(launch)]
pub fn run_function(pairs: &mut [f64], #[comptime] function: Function) {
    let first = ABSOLUTE_POS * 2;
    if first + 1 < pairs.len() {
        pairs[first] = call(function, pairs[first], pairs[first + 1]);
    }
}
