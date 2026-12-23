// Upstream: PROJ/src/projections/nzmg.cpp
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::complex_polynomial::{Complex, evaluate, evaluate_with_derivative};
use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const CONVERGENCE: f64 = 1e-10;
const MAX_ITERATIONS: usize = 20;
/// Between units of 100,000 seconds and radians.
const SEC5_TO_RAD: f64 = 0.484_813_681_109_536;
const RAD_TO_SEC5: f64 = 2.062_648_062_470_963_6;
/// Semi-major axis of the International ellipsoid.
const SEMI_MAJOR: f64 = 6378388.0;
const ORIGIN_LATITUDE: f64 = DEG_TO_RAD * -41.0;

const SERIES: [Complex; 6] = [
    (0.7557853228, 0.0),
    (0.249204646, 0.003371507),
    (-0.001541739, 0.041058560),
    (-0.10162907, 0.01727609),
    (-0.26623489, -0.36249218),
    (-0.6870983, -1.1651967),
];
const LATITUDE_TO_PSI: [f64; 10] = [
    0.6399175073,
    -0.1358797613,
    0.063294409,
    -0.02526853,
    0.0117879,
    -0.0055161,
    0.0026906,
    -0.001333,
    0.00067,
    -0.00034,
];
const PSI_TO_LATITUDE: [f64; 9] = [
    1.5627014243,
    0.5185406398,
    -0.03333098,
    -0.1052906,
    -0.0368594,
    0.007317,
    0.01220,
    0.00394,
    -0.0013,
];

/// New Zealand Map Grid (`nzmg`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewZealandMapGrid;

/// The value of a polynomial whose first coefficient is the constant term.
fn polynomial(x: f64, coefficients: &[f64]) -> f64 {
    let mut terms = coefficients.iter().rev();
    let highest = terms.next().copied().unwrap_or(0.0);
    terms.fold(highest, |sum, term| term + x * sum)
}

impl Projection for NewZealandMapGrid {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = (latitude - ORIGIN_LATITUDE) * RAD_TO_SEC5;
        let psi = polynomial(phi, &LATITUDE_TO_PSI) * phi;
        let (y, x) = evaluate((psi, longitude), &SERIES);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut p = (y, x);
        for _ in 0..MAX_ITERATIONS {
            let (mut f, slope) = evaluate_with_derivative(p, &SERIES);
            f.0 -= y;
            f.1 -= x;
            let den = slope.0 * slope.0 + slope.1 * slope.1;
            let step = (
                -(f.0 * slope.0 + f.1 * slope.1) / den,
                -(f.1 * slope.0 - f.0 * slope.1) / den,
            );
            p.0 += step.0;
            p.1 += step.1;
            if step.0.abs() + step.1.abs() <= CONVERGENCE {
                let phi = polynomial(p.0, &PSI_TO_LATITUDE);
                return Ok((p.1, ORIGIN_LATITUDE + p.0 * phi * SEC5_TO_RAD));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let es = frame.ellipsoid.eccentricity_squared();
    frame.ellipsoid = Ellipsoid::from_eccentricity_squared(SEMI_MAJOR, es)?;
    frame.central_meridian = DEG_TO_RAD * 173.0;
    frame.origin_latitude = ORIGIN_LATITUDE;
    frame.false_easting = 2510000.0;
    frame.false_northing = 6023150.0;
    Ok(relative_setup(NewZealandMapGrid))
}
