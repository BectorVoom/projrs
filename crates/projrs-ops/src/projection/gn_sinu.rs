// Upstream: PROJ/src/projections/gn_sinu.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::{MeridianDistance, clamped_asin};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Slack at the poles in the ellipsoidal inverse.
const POLE_TOLERANCE: f64 = 1e-10;
/// Most forward iterations.
const MAX_ITERATIONS: usize = 8;
/// Convergence of the forward iteration.
const TOLERANCE: f64 = 1e-7;
/// `n` of Eckert VI, `1 + π/2`.
const ECKERT_6_N: f64 = 2.570_796_326_794_896_6;
/// `n` of the McBryde-Thomas projection, `1 + π/4`.
const MBTFPS_N: f64 = 1.785_398_163_397_448_3;

/// General sinusoidal series (`gn_sinu`): Sanson-Flamsteed (`sinu`), Eckert VI
/// (`eck6`), and McBryde-Thomas flat-polar sinusoidal (`mbtfps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeneralSinusoidal(Variant);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Variant {
    /// Only `sinu` has formulas for the ellipsoid.
    Ellipsoid {
        meridian: MeridianDistance,
        eccentricity_squared: f64,
    },
    Sphere {
        m: f64,
        n: f64,
        c_x: f64,
        c_y: f64,
    },
}

impl GeneralSinusoidal {
    /// The series on a sphere, for `n > 0` and `m >= 0`.
    #[must_use]
    pub fn new(m: f64, n: f64) -> Self {
        let c_y = ((m + 1.0) / n).sqrt();
        let c_x = c_y / (m + 1.0);
        Self(Variant::Sphere { m, n, c_x, c_y })
    }

    /// The sinusoidal projection, on a sphere or an ellipsoid.
    #[must_use]
    pub fn sinusoidal(ellipsoid: &Ellipsoid) -> Self {
        if ellipsoid.is_sphere() {
            Self::new(0.0, 1.0)
        } else {
            Self(Variant::Ellipsoid {
                meridian: MeridianDistance::new(ellipsoid.third_flattening()),
                eccentricity_squared: ellipsoid.eccentricity_squared(),
            })
        }
    }

    /// The Eckert VI projection.
    #[must_use]
    pub fn eckert_6() -> Self {
        Self::new(1.0, ECKERT_6_N)
    }

    /// The McBryde-Thomas flat-polar sinusoidal projection.
    #[must_use]
    pub fn mcbryde_thomas() -> Self {
        Self::new(0.5, MBTFPS_N)
    }
}

impl Projection for GeneralSinusoidal {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        match &self.0 {
            Variant::Ellipsoid {
                meridian,
                eccentricity_squared,
            } => {
                let s = sin(latitude);
                let c = cos(latitude);
                let y = meridian.distance(latitude, s, c);
                let x = longitude * c / (1.0 - eccentricity_squared * s * s).sqrt();
                Ok((x, y))
            }
            &Variant::Sphere { m, n, c_x, c_y } => {
                let mut phi = latitude;
                if m == 0.0 {
                    if n != 1.0 {
                        phi = clamped_asin(n * sin(phi))?;
                    }
                } else {
                    let k = n * sin(phi);
                    let mut converged = false;
                    for _ in 0..MAX_ITERATIONS {
                        let v = (m * phi + sin(phi) - k) / (m + cos(phi));
                        phi -= v;
                        if v.abs() < TOLERANCE {
                            converged = true;
                            break;
                        }
                    }
                    if !converged {
                        return Err(TransformError::OutsideDomain);
                    }
                }
                Ok((c_x * longitude * (m + cos(phi)), c_y * phi))
            }
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match &self.0 {
            Variant::Ellipsoid {
                meridian,
                eccentricity_squared,
            } => {
                let phi = meridian.latitude(y);
                let s = phi.abs();
                if s < FRAC_PI_2 {
                    let s = sin(phi);
                    let lam = x * (1.0 - eccentricity_squared * s * s).sqrt() / cos(phi);
                    Ok((lam, phi))
                } else if (s - POLE_TOLERANCE) < FRAC_PI_2 {
                    Ok((0.0, phi))
                } else {
                    Err(TransformError::OutsideDomain)
                }
            }
            &Variant::Sphere { m, n, c_x, c_y } => {
                let y = y / c_y;
                let phi = if m != 0.0 {
                    clamped_asin((m * y + sin(y)) / n)?
                } else if n != 1.0 {
                    clamped_asin(sin(y) / n)?
                } else {
                    y
                };
                Ok((x / (c_x * (m + cos(y))), phi))
            }
        }
    }
}

fn spherical_setup(
    frame: &mut Frame,
    projection: GeneralSinusoidal,
) -> Result<Setup, OperationError> {
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    Ok(relative_setup(projection))
}

pub(super) fn create_sinu(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(GeneralSinusoidal::sinusoidal(
        &frame.ellipsoid,
    )))
}

pub(super) fn create_eck6(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, GeneralSinusoidal::eckert_6())
}

pub(super) fn create_mbtfps(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, GeneralSinusoidal::mcbryde_thomas())
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let n = parameters.number("n");
    let m = parameters.number("m");
    let n = n.ok_or(OperationError::MissingParameter { parameter: "n" })?;
    let m = m.ok_or(OperationError::MissingParameter { parameter: "m" })?;
    if n <= 0.0 {
        return Err(OperationError::InvalidParameter {
            parameter: "n",
            value: n,
            requirement: "must be positive",
        });
    }
    if m < 0.0 {
        return Err(OperationError::InvalidParameter {
            parameter: "m",
            value: m,
            requirement: "must not be negative",
        });
    }
    spherical_setup(frame, GeneralSinusoidal::new(m, n))
}
