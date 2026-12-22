// Upstream: PROJ/src/transformations/horner.cpp

//! Polynomials in two variables, evaluated by Horner's scheme. Based on code by
//! K. Poder and K. Engsager.

use projrs_core::number_format::leading_integer;
use projrs_core::sexagesimal::leading_number;
use projrs_core::{Coord, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

const MAX_DEGREE: i32 = 10_000;

/// Steps of the iteration for a missing inverse polynomial.
const MAX_ITERATIONS: usize = 32;

/// Coefficients of one direction.
#[derive(Clone, Debug, PartialEq)]
pub struct RealPolynomial {
    /// Point that is subtracted before the evaluation.
    pub origin: [f64; 2],
    /// Coefficients for the first output, as in `fwd_u`.
    pub u: Vec<f64>,
    /// Coefficients for the second output, as in `fwd_v`.
    pub v: Vec<f64>,
}

/// Coefficients of one direction of a complex polynomial.
#[derive(Clone, Debug, PartialEq)]
pub struct ComplexPolynomial {
    /// Point that is subtracted before the evaluation.
    pub origin: [f64; 2],
    /// Pairs of real and imaginary parts, as in `fwd_c`.
    pub coefficients: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
enum Coefficients {
    Real {
        forward: RealPolynomial,
        inverse: Option<RealPolynomial>,
    },
    Complex {
        forward: ComplexPolynomial,
        inverse: Option<ComplexPolynomial>,
        /// Signs of the two inputs, for westings and southings.
        signs: [f64; 2],
    },
}

/// A polynomial transformation of `x` and `y` (`horner`).
///
/// Without coefficients for the inverse, it is solved by iteration.
#[derive(Clone, Debug, PartialEq)]
pub struct Horner {
    order: usize,
    coefficients: Coefficients,
    /// Largest distance from the origin of a polynomial.
    range: f64,
    /// Where the iteration stops.
    tolerance: f64,
}

/// Number of coefficients of a real polynomial of one output.
const fn real_count(order: usize) -> usize {
    (order + 1) * (order + 2) / 2
}

/// Number of coefficients of a complex polynomial.
const fn complex_count(order: usize) -> usize {
    2 * order + 2
}

impl Horner {
    /// Creates a polynomial of degree `order` with real coefficients.
    ///
    /// `range` limits the distance from the origin, and `tolerance` ends the
    /// iteration of the inverse.
    ///
    /// # Errors
    /// Returns an error if a list does not have the length of the degree.
    pub fn real(
        order: usize,
        forward: RealPolynomial,
        inverse: Option<RealPolynomial>,
        range: f64,
        tolerance: f64,
    ) -> Result<Self, OperationError> {
        let count = real_count(order);
        let fits = |p: &RealPolynomial| p.u.len() == count && p.v.len() == count;
        if !fits(&forward) || !inverse.as_ref().is_none_or(fits) {
            return Err(OperationError::MissingParameter { parameter: "deg" });
        }
        Ok(Self {
            order,
            coefficients: Coefficients::Real { forward, inverse },
            range,
            tolerance,
        })
    }

    /// Creates a polynomial of degree `order` with complex coefficients.
    /// `westings` and `southings` change the sign of an input.
    ///
    /// # Errors
    /// Returns an error if a list does not have the length of the degree.
    pub fn complex(
        order: usize,
        forward: ComplexPolynomial,
        inverse: Option<ComplexPolynomial>,
        [westings, southings]: [bool; 2],
        range: f64,
        tolerance: f64,
    ) -> Result<Self, OperationError> {
        let count = complex_count(order);
        let fits = |p: &ComplexPolynomial| p.coefficients.len() == count;
        if !fits(&forward) || !inverse.as_ref().is_none_or(fits) {
            return Err(OperationError::MissingParameter { parameter: "deg" });
        }
        let sign = |is_negative| if is_negative { -1.0 } else { 1.0 };
        Ok(Self {
            order,
            coefficients: Coefficients::Complex {
                forward,
                inverse,
                signs: [sign(westings), sign(southings)],
            },
            range,
            tolerance,
        })
    }

    fn check_range(&self, e: f64, n: f64) -> Result<(), TransformError> {
        if n.abs() > self.range || e.abs() > self.range {
            Err(TransformError::OutsideDomain)
        } else {
            Ok(())
        }
    }

    /// Evaluates one of the given polynomials.
    fn evaluate_real(
        &self,
        polynomial: &RealPolynomial,
        coord: Coord,
    ) -> Result<Coord, TransformError> {
        let [u0, v0] = polynomial.origin;
        let (e, n) = (coord.x - u0, coord.y - v0);
        self.check_range(e, n)?;
        let [x, y] = double_horner(self.order, &polynomial.u, &polynomial.v, [e, n], 0);
        Ok(Coord { x, y, ..coord })
    }

    fn evaluate_complex(
        &self,
        polynomial: &ComplexPolynomial,
        [sign_e, sign_n]: [f64; 2],
        coord: Coord,
    ) -> Result<Coord, TransformError> {
        let [u0, v0] = polynomial.origin;
        let (e, n) = (sign_e * (coord.x - u0), sign_n * (coord.y - v0));
        self.check_range(e, n)?;
        let [x, y] = complex_horner(&polynomial.coefficients, [e, n], 0);
        Ok(Coord { x, y, ..coord })
    }

    /// Solves the forward polynomial for its input.
    fn solve_real(&self, forward: &RealPolynomial, coord: Coord) -> Result<Coord, TransformError> {
        let (e, n) = (coord.x, coord.y);
        self.check_range(e, n)?;
        let de = e - coefficient(&forward.u, 0);
        let dn = n - coefficient(&forward.v, 0);
        let (mut x0, mut y0) = (0.0, 0.0);
        for _ in 0..MAX_ITERATIONS {
            // The terms of degree 1 and higher, without one power of x or y.
            let [mb, mc] = double_horner(self.order, &forward.u, &forward.v, [x0, y0], 1);
            let ma = single_horner(self.order, &forward.u, x0);
            let md = single_horner(self.order, &forward.v, y0);
            let inverse_determinant = 1.0 / (ma * md - mb * mc);
            let x = inverse_determinant * (md * de - mb * dn);
            let y = inverse_determinant * (ma * dn - mc * de);
            let is_done = (x - x0).abs() < self.tolerance && (y - y0).abs() < self.tolerance;
            (x0, y0) = (x, y);
            if is_done {
                let [u0, v0] = forward.origin;
                return Ok(Coord {
                    x: x0 + u0,
                    y: y0 + v0,
                    ..coord
                });
            }
        }
        Err(TransformError::PolynomialNotConverged)
    }

    fn solve_complex(
        &self,
        forward: &ComplexPolynomial,
        [sign_e, sign_n]: [f64; 2],
        coord: Coord,
    ) -> Result<Coord, TransformError> {
        let (e, n) = (coord.x, coord.y);
        self.check_range(e, n)?;
        let coefficients = &forward.coefficients;
        // The real part is the northing, the imaginary part the easting.
        let difference = [
            n - coefficient(coefficients, 0),
            e - coefficient(coefficients, 1),
        ];
        let [mut real, mut imaginary] = [0.0_f64, 0.0_f64];
        for _ in 0..MAX_ITERATIONS {
            let [u, v] = complex_horner(coefficients, [imaginary, real], 1);
            let [next_real, next_imaginary] = divide(difference, [v, u]);
            let is_done = (next_real - real).abs() < self.tolerance
                && (next_imaginary - imaginary).abs() < self.tolerance;
            (real, imaginary) = (next_real, next_imaginary);
            if is_done {
                let [u0, v0] = forward.origin;
                return Ok(Coord {
                    x: sign_e * imaginary + u0,
                    y: sign_n * real + v0,
                    ..coord
                });
            }
        }
        Err(TransformError::PolynomialNotConverged)
    }
}

/// The quotient of two complex numbers, by Smith's method as compilers do it.
fn divide([a, b]: [f64; 2], [c, d]: [f64; 2]) -> [f64; 2] {
    if c.abs() < d.abs() {
        let ratio = c / d;
        let denominator = (c * ratio) + d;
        [
            ((a * ratio) + b) / denominator,
            ((b * ratio) - a) / denominator,
        ]
    } else {
        let ratio = d / c;
        let denominator = (d * ratio) + c;
        [
            ((b * ratio) + a) / denominator,
            (b - (a * ratio)) / denominator,
        ]
    }
}

/// The constructors check the lengths, so the index is always valid.
fn coefficient(list: &[f64], index: usize) -> f64 {
    list.get(index).copied().unwrap_or(f64::NAN)
}

/// Sums from the small terms of high order to the low ones, leaving out the
/// orders below `offset`.
fn double_horner(
    order: usize,
    cx: &[f64],
    cy: &[f64],
    [e, n]: [f64; 2],
    offset: usize,
) -> [f64; 2] {
    let size = real_count(order);
    let mut cx = cx.iter().take(size).rev().copied();
    let mut cy = cy.iter().take(size).rev().copied();
    let next = |list: &mut dyn Iterator<Item = f64>| list.next().unwrap_or(f64::NAN);
    let mut north = next(&mut cy);
    let mut east = next(&mut cx);
    for r in (offset + 1..=order).rev() {
        let mut u = next(&mut cy);
        let mut v = next(&mut cx);
        for _ in r..=order {
            u = n * u + next(&mut cy);
            v = e * v + next(&mut cx);
        }
        north = e * north + u;
        east = n * east + v;
    }
    [east, north]
}

/// The first `order + 1` coefficients, down to the one of degree 1.
fn single_horner(order: usize, list: &[f64], x: f64) -> f64 {
    let mut u = coefficient(list, order);
    for index in (1..order).rev() {
        u = x * u + coefficient(list, index);
    }
    u
}

/// The coefficients are pairs of real part (north) and imaginary part (east).
fn complex_horner(list: &[f64], [e, n]: [f64; 2], offset: usize) -> [f64; 2] {
    let start = (offset * 2).min(list.len().saturating_sub(2));
    let mut pairs = list.get(start..).unwrap_or_default().rchunks_exact(2);
    let pair = |pair: &[f64]| match pair {
        [north, east] => [*north, *east],
        _ => [f64::NAN; 2],
    };
    let [mut north, mut east] = pair(pairs.next().unwrap_or_default());
    for next in pairs {
        let [next_north, next_east] = pair(next);
        let w = n * east + e * north + next_east;
        north = n * north - e * east + next_north;
        east = w;
    }
    [east, north]
}

impl Kernel for Horner {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        match &self.coefficients {
            Coefficients::Real { forward, .. } => self.evaluate_real(forward, coord),
            Coefficients::Complex { forward, signs, .. } => {
                self.evaluate_complex(forward, *signs, coord)
            }
        }
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        match &self.coefficients {
            Coefficients::Real { forward, inverse } => match inverse {
                Some(inverse) => self.evaluate_real(inverse, coord),
                None => self.solve_real(forward, coord),
            },
            Coefficients::Complex {
                forward,
                inverse,
                signs,
            } => match inverse {
                Some(inverse) => self.evaluate_complex(inverse, *signs, coord),
                None => self.solve_complex(forward, *signs, coord),
            },
        }
    }
}

/// Reads `count` numbers separated by commas. More numbers are ignored.
fn numbers(
    parameters: &Parameters,
    key: &'static str,
    count: usize,
) -> Result<Vec<f64>, OperationError> {
    let missing = OperationError::MissingParameter { parameter: key };
    let Some(mut text) = parameters.text(key) else {
        return Err(missing);
    };
    let mut values = Vec::new();
    for index in 0..count {
        if index > 0 {
            let Some(rest) = text.strip_prefix(',') else {
                return Err(missing);
            };
            text = rest;
        }
        let (value, length) = leading_number(text);
        values.push(value);
        text = text.get(length..).unwrap_or_default();
    }
    Ok(values)
}

fn pair(parameters: &Parameters, key: &'static str) -> Result<[f64; 2], OperationError> {
    match numbers(parameters, key, 2)?.as_slice() {
        [first, second] => Ok([*first, *second]),
        _ => Err(OperationError::MissingParameter { parameter: key }),
    }
}

fn read_real(
    parameters: &Parameters,
    order: usize,
    keys: [&'static str; 3],
) -> Result<RealPolynomial, OperationError> {
    let [u, v, origin] = keys;
    let count = real_count(order);
    Ok(RealPolynomial {
        u: numbers(parameters, u, count)?,
        v: numbers(parameters, v, count)?,
        origin: pair(parameters, origin)?,
    })
}

fn read_complex(
    parameters: &Parameters,
    order: usize,
    keys: [&'static str; 2],
) -> Result<ComplexPolynomial, OperationError> {
    let [coefficients, origin] = keys;
    Ok(ComplexPolynomial {
        coefficients: numbers(parameters, coefficients, complex_count(order))?,
        origin: pair(parameters, origin)?,
    })
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let Some(text) = parameters.text("deg") else {
        return Err(OperationError::MissingParameter { parameter: "deg" });
    };
    // As `atoi`: the integer at the start, or 0.
    let degree = leading_integer(text).unwrap_or(0);
    let order = usize::try_from(degree)
        .ok()
        .filter(|_| degree <= MAX_DEGREE)
        .ok_or(OperationError::InvalidParameter {
            parameter: "deg",
            value: degree.into(),
            requirement: "must be between 0 and 10000",
        })?;
    // A value without a number is 0.
    let limit = |key, default| {
        parameters
            .text(key)
            .map_or(default, |text| leading_number(text).0)
    };
    let range = limit("range", 500_000.0);
    let tolerance = limit("inv_tolerance", 0.001);
    let has = |key| parameters.has(key);
    let kernel = if has("fwd_c") || has("inv_c") {
        let forward = read_complex(parameters, order, ["fwd_c", "fwd_origin"])?;
        let inverse = if has("inv_c") || has("inv_origin") {
            Some(read_complex(parameters, order, ["inv_c", "inv_origin"])?)
        } else {
            None
        };
        let signs = [has("uneg"), has("vneg")];
        Horner::complex(order, forward, inverse, signs, range, tolerance)?
    } else {
        let forward = read_real(parameters, order, ["fwd_u", "fwd_v", "fwd_origin"])?;
        let inverse = if has("inv_u") || has("inv_v") || has("inv_origin") {
            let keys = ["inv_u", "inv_v", "inv_origin"];
            Some(read_real(parameters, order, keys)?)
        } else {
            None
        };
        Horner::real(order, forward, inverse, range, tolerance)?
    };
    Ok(Setup::new(kernel, Units::Any, Units::Any))
}
