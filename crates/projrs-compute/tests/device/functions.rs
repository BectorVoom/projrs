//! The f64 functions of `projrs_kernels::transcendental` against `float_math`.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2};

use projrs_core::float_math as cpu;
use projrs_kernels::Function;

use crate::{devices, fractions};

/// Points per function. `PROJRS_TEST_POINTS` changes it.
fn point_count() -> usize {
    let text = std::env::var("PROJRS_TEST_POINTS");
    text.map_or(200_000, |text| text.parse().unwrap())
}

struct Case {
    function: Function,
    cpu: fn(f64, f64) -> f64,
    /// Ranges of the first argument.
    ranges: &'static [[f64; 2]],
    /// Range of the second argument.
    second: [f64; 2],
    /// Numbers around which points lie very close to each other.
    edges: &'static [f64],
    /// The largest error in units in the last place. Below `floor`, the error counts as
    /// if the value were `floor`.
    limit: f64,
    floor: f64,
}

const CASE: Case = Case {
    function: Function::Sin,
    cpu: |_, _| 0.0,
    ranges: &[],
    second: [0.0, 1.0],
    edges: &[],
    limit: 4.0,
    floor: 0.0,
};

/// The size of the last place of a number.
fn unit(value: f64) -> f64 {
    let size = value.abs().max(f64::MIN_POSITIVE);
    f64::from_bits(size.to_bits() + 1) - size
}

fn inputs(case: &Case) -> Vec<[f64; 2]> {
    let mut random = fractions(case.function as u64 + 1);
    let mut next = || random.next().unwrap();
    let [low, high] = case.second;
    let count = point_count();
    let mut pairs = Vec::with_capacity(count + 4_000);
    for index in 0..count {
        let [from, to] = case.ranges[index % case.ranges.len()];
        pairs.push([from + (to - from) * next(), low + (high - low) * next()]);
    }
    for edge in case.edges {
        for step in -200i64..=200 {
            let near = f64::from_bits(edge.to_bits().wrapping_add_signed(step));
            let [from, to] = case.ranges[0];
            if near >= from && near <= to {
                pairs.push([near, low + (high - low) * next()]);
            }
        }
    }
    pairs
}

fn check(cases: &[Case]) {
    let mut problems = Vec::new();
    for device in devices() {
        for case in cases {
            let pairs = inputs(case);
            let values = device.evaluate(case.function, &pairs).unwrap();
            let mut worst = (0.0, [0.0; 2], 0.0, 0.0);
            for ([x, y], value) in pairs.iter().zip(&values) {
                let expected = (case.cpu)(*x, *y);
                let error = (value - expected).abs() / unit(expected.abs().max(case.floor));
                if error > worst.0 || error.is_nan() {
                    worst = (error, [*x, *y], *value, expected);
                }
            }
            println!("{:?} {:?}: {worst:?}", device.info().index, case.function);
            if worst.0.is_nan() || worst.0 > case.limit {
                problems.push(format!(
                    "{:?} {:?}: {worst:?}",
                    device.info(),
                    case.function
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn trigonometric_functions() {
    const RANGES: &[[f64; 2]] = &[[-1e5, 1e5], [-10.0, 10.0], [-1.0, 1.0], [-1e-3, 1e-3]];
    const EDGES: &[f64] = &[
        FRAC_PI_4,
        3.0 * FRAC_PI_4,
        FRAC_PI_2,
        2.0 * FRAC_PI_2,
        63_661.0 * FRAC_PI_2,
        1e-300,
    ];
    let case = |function, cpu, limit| Case {
        function,
        cpu,
        ranges: RANGES,
        edges: EDGES,
        limit,
        ..CASE
    };
    check(&[
        case(Function::Sin, |x, _| cpu::sin(x), 4.0),
        case(Function::Cos, |x, _| cpu::cos(x), 4.0),
        case(Function::Tan, |x, _| cpu::tan(x), 6.0),
    ]);
}

#[test]
fn inverse_trigonometric_functions() {
    const INNER: &[[f64; 2]] = &[[-1.0, 1.0], [0.4999, 0.5001], [0.999, 1.0], [-1e-6, 1e-6]];
    const EDGES: &[f64] = &[0.5, 1.0, 0.4375, 0.6875, 1.1875, 2.4375];
    check(&[
        Case {
            function: Function::Asin,
            cpu: |x, _| cpu::asin(x),
            ranges: INNER,
            edges: EDGES,
            ..CASE
        },
        Case {
            function: Function::Acos,
            cpu: |x, _| cpu::acos(x),
            ranges: INNER,
            edges: EDGES,
            ..CASE
        },
        Case {
            function: Function::Atan,
            cpu: |x, _| cpu::atan(x),
            ranges: &[[-1e18, 1e18], [-3.0, 3.0], [-100.0, 100.0], [-1e-6, 1e-6]],
            edges: EDGES,
            ..CASE
        },
        Case {
            function: Function::Atan2,
            cpu: cpu::atan2,
            ranges: &[[-1e7, 1e7], [-1.0, 1.0], [-1e-9, 1e-9]],
            second: [-1e7, 1e7],
            edges: &[0.0],
            ..CASE
        },
    ]);
}

#[test]
fn exponential_functions() {
    check(&[
        Case {
            function: Function::Exp,
            cpu: |x, _| cpu::exp(x),
            ranges: &[[-707.0, 709.0], [-2.0, 2.0], [-1e-6, 1e-6]],
            edges: &[LN_2, 0.5 * LN_2, 1.5 * LN_2],
            ..CASE
        },
        Case {
            function: Function::Ln,
            cpu: |x, _| cpu::ln(x),
            ranges: &[[1e-300, 1e300], [1e-9, 2.0], [0.9, 1.1], [0.999, 1.001]],
            edges: &[
                1.0,
                2.0,
                std::f64::consts::FRAC_1_SQRT_2,
                std::f64::consts::SQRT_2,
            ],
            ..CASE
        },
        Case {
            function: Function::Pow,
            cpu: cpu::pow,
            ranges: &[[1e-6, 1e3], [0.01, 2.0]],
            second: [-2.0, 2.0],
            limit: 40.0,
            ..CASE
        },
    ]);
}

#[test]
fn hyperbolic_functions() {
    check(&[
        Case {
            function: Function::Sinh,
            cpu: |x, _| cpu::sinh(x),
            ranges: &[[-700.0, 700.0], [-3.0, 3.0], [-0.4, 0.4], [-1e-9, 1e-9]],
            edges: &[0.34, 40.0],
            ..CASE
        },
        Case {
            function: Function::Cosh,
            cpu: |x, _| cpu::cosh(x),
            ranges: &[[-700.0, 700.0], [-3.0, 3.0]],
            ..CASE
        },
        Case {
            function: Function::Asinh,
            cpu: |x, _| cpu::asinh(x),
            ranges: &[[-1e10, 1e10], [-100.0, 100.0], [-1.0, 1.0], [-1e-9, 1e-9]],
            edges: &[1e8, 1.0],
            ..CASE
        },
        Case {
            function: Function::Atanh,
            cpu: |x, _| cpu::atanh(x),
            ranges: &[[-1.0, 1.0], [-0.09, 0.09], [-1e-9, 1e-9]],
            edges: &[0.99],
            ..CASE
        },
        Case {
            function: Function::Hypot,
            cpu: cpu::hypot,
            ranges: &[[-1e7, 1e7], [-1.0, 1.0]],
            second: [-10.0, 10.0],
            ..CASE
        },
    ]);
}

/// Where a function has no value for the CPU, it must not have one here.
#[test]
fn special_values() {
    let (nan, inf) = (f64::NAN, f64::INFINITY);
    let cases: &[(Function, [f64; 2], f64)] = &[
        (Function::Sin, [nan, 0.0], nan),
        (Function::Sin, [inf, 0.0], nan),
        // The CPU has a value, and takes over.
        (Function::Sin, [1e6, 0.0], nan),
        (Function::Cos, [-inf, 0.0], nan),
        (Function::Asin, [1.000_000_1, 0.0], nan),
        (Function::Acos, [-1.000_000_1, 0.0], nan),
        (Function::Atan, [inf, 0.0], FRAC_PI_2),
        (Function::Atan, [-inf, 0.0], -FRAC_PI_2),
        (Function::Atan, [nan, 0.0], nan),
        (Function::Exp, [-inf, 0.0], 0.0),
        (Function::Exp, [inf, 0.0], inf),
        (Function::Exp, [710.0, 0.0], inf),
        (Function::Exp, [nan, 0.0], nan),
        (Function::Ln, [0.0, 0.0], -inf),
        (Function::Ln, [-1.0, 0.0], nan),
        (Function::Ln, [inf, 0.0], inf),
        (Function::Ln, [nan, 0.0], nan),
        (Function::Atanh, [1.0, 0.0], inf),
        (Function::Atanh, [-1.0, 0.0], -inf),
        (Function::Atanh, [1.1, 0.0], nan),
        (Function::Sinh, [-inf, 0.0], -inf),
        (Function::Asinh, [inf, 0.0], inf),
        (Function::Atan2, [0.0, 0.0], 0.0),
        (Function::Atan2, [0.0, -1.0], std::f64::consts::PI),
        (Function::Atan2, [-0.0, -1.0], -std::f64::consts::PI),
        (Function::Atan2, [1.0, 0.0], FRAC_PI_2),
        (Function::Atan2, [inf, 1.0], nan),
        (Function::Hypot, [0.0, 0.0], 0.0),
        (Function::Hypot, [3e200, 4e200], 5e200),
        (Function::Pow, [0.0, 2.0], 0.0),
        (Function::Pow, [0.0, -2.0], inf),
    ];
    let mut problems = Vec::new();
    for device in devices() {
        for (function, input, expected) in cases {
            let value = device.evaluate(*function, &[*input]).unwrap()[0];
            let is_same = value.is_nan() && expected.is_nan()
                || value == *expected
                || (value - expected).abs() <= 4.0 * unit(*expected) && expected.is_finite();
            if !is_same {
                problems.push(format!(
                    "{} {function:?}{input:?} = {value}, not {expected}",
                    device.info().index
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// An odd function keeps the sign of 0. `atan2` turns a lost sign into half a turn.
#[test]
fn odd_functions_keep_the_sign_of_zero() {
    let functions = [
        Function::Sin,
        Function::Tan,
        Function::Asin,
        Function::Atan,
        Function::Sinh,
        Function::Asinh,
        Function::Atanh,
        Function::ExpM1,
        Function::Ln1p,
    ];
    let mut problems = Vec::new();
    for device in devices() {
        for function in functions {
            for zero in [0.0f64, -0.0] {
                let value = device.evaluate(function, &[[zero, 1.0]]).unwrap()[0];
                if value.to_bits() != zero.to_bits() {
                    problems.push(format!(
                        "{} {function:?}({zero:?}) = {value:?}",
                        device.info().index
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
