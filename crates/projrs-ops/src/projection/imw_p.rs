// Upstream: PROJ/src/projections/imw_p.cpp
use projrs_core::float_math::{cos, sin, tan};
use projrs_core::latitude::MeridianDistance;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the inverse walk.
const TOLERANCE: f64 = 1e-10;
/// Most inverse iterations.
const MAX_ITERATIONS: usize = 1000;
/// Tolerance of the setup checks.
const SETUP_EPSILON: f64 = 1e-10;

/// Which standard parallel is the equator.
/// Which standard parallel is the equator, in upstream's terms.
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZeroMode {
    NoneZero,
    FirstZero,
    SecondZero,
}

/// International Map of the World Polyconic (`imw_p`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImwPolyconic {
    meridian: MeridianDistance,
    intercept: f64,
    slope: f64,
    intercept_x: f64,
    slope_x: f64,
    radius_1: f64,
    radius_2: f64,
    sin_1: f64,
    sin_2: f64,
    base_2: f64,
    first: f64,
    second: f64,
    mode: ZeroMode,
    eccentricity_squared: f64,
}

impl ImwPolyconic {
    /// Creates the projection. Angles are in radians; either latitude may be
    /// missing.
    ///
    /// # Errors
    /// Returns an error if a latitude is missing or out of range.
    pub fn new(
        ellipsoid: &Ellipsoid,
        first_latitude: Option<f64>,
        second_latitude: Option<f64>,
        central_longitude: Option<f64>,
    ) -> Result<Self, OperationError> {
        let (Some(mut phi_1), Some(mut phi_2)) = (first_latitude, second_latitude) else {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: 0.0,
                requirement: "lat_1 and lat_2 must both be given",
            });
        };
        let delta = 0.5 * (phi_2 - phi_1);
        let sigma = 0.5 * (phi_2 + phi_1);
        // NaN fails the C++ comparisons, so it passes, as upstream.
        if delta.abs() < SETUP_EPSILON || sigma.abs() < SETUP_EPSILON {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: phi_1,
                requirement: "|lat_1 - lat_2| and |lat_1 + lat_2| must exceed 0",
            });
        }
        // The first latitude is the most southerly one.
        if phi_2 < phi_1 {
            (phi_1, phi_2) = (phi_2, phi_1);
        }
        let lam_1 = if let Some(lon_1) = central_longitude {
            lon_1
        } else {
            // Predefined zone width from the mean latitude.
            let mean = sigma.abs().to_degrees();
            let width: f64 = if mean <= 60.0 {
                2.0
            } else if mean <= 76.0 {
                4.0
            } else {
                8.0
            };
            width.to_radians()
        };
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let es = ellipsoid.eccentricity_squared();
        let zone = |phi: f64| {
            let sine = sin(phi);
            let radius = 1.0 / (tan(phi) * (1.0 - es * sine * sine).sqrt());
            let angle = lam_1 * sine;
            (
                radius * sin(angle),
                radius * (1.0 - cos(angle)),
                sine,
                radius,
            )
        };
        let (mut mode, mut x_1, mut y_1, mut sin_1) = (ZeroMode::NoneZero, lam_1, 0.0, 0.0);
        if phi_1 != 0.0 {
            let (x, y, sin, _) = zone(phi_1);
            (x_1, y_1, sin_1) = (x, y, sin);
        } else {
            mode = ZeroMode::FirstZero;
        }
        let (mut x_2, mut top_2) = (lam_1, 0.0);
        let mut sin_2 = 0.0;
        let mut radius_2 = 0.0;
        if phi_2 != 0.0 {
            let (x, y, sin, radius) = zone(phi_2);
            (x_2, top_2, sin_2, radius_2) = (x, y, sin, radius);
        } else {
            mode = ZeroMode::SecondZero;
        }
        let radius_1 = if phi_1 != 0.0 {
            let sin = sin(phi_1);
            1.0 / (tan(phi_1) * (1.0 - es * sin * sin).sqrt())
        } else {
            0.0
        };
        let m_1 = meridian.distance(phi_1, sin(phi_1), cos(phi_1));
        let m_2 = meridian.distance(phi_2, sin(phi_2), cos(phi_2));
        let along = m_2 - m_1;
        let across = x_2 - x_1;
        let y_2 = (along * along - across * across).sqrt() + y_1;
        let base_2 = y_2 - top_2;
        let per = 1.0 / along;
        Ok(Self {
            meridian,
            intercept: (m_2 * y_1 - m_1 * y_2) * per,
            slope: (y_2 - y_1) * per,
            intercept_x: (m_2 * x_1 - m_1 * x_2) * per,
            slope_x: (x_2 - x_1) * per,
            radius_1,
            radius_2,
            sin_1,
            sin_2,
            base_2,
            first: phi_1,
            second: phi_2,
            mode,
            eccentricity_squared: es,
        })
    }

    /// The point of a longitude and latitude, with the lower intercept.
    fn locate(&self, longitude: f64, latitude: f64, last_yc: f64) -> (f64, f64, f64) {
        if latitude == 0.0 {
            return (longitude, 0.0, last_yc);
        }
        let es = self.eccentricity_squared;
        let sin_phi = sin(latitude);
        let meridian = self.meridian.distance(latitude, sin_phi, cos(latitude));
        let xa = self.intercept_x + self.slope_x * meridian;
        let ya = self.intercept + self.slope * meridian;
        let radius = 1.0 / (tan(latitude) * (1.0 - es * sin_phi * sin_phi).sqrt());
        let mut curve = (radius * radius - xa * xa).sqrt();
        if latitude < 0.0 {
            curve = -curve;
        }
        curve += ya - radius;
        let (xb, yb) = if self.mode == ZeroMode::SecondZero {
            (longitude, self.base_2)
        } else {
            let angle = longitude * self.sin_2;
            (
                self.radius_2 * sin(angle),
                self.base_2 + self.radius_2 * (1.0 - cos(angle)),
            )
        };
        let (xc, yc) = if self.mode == ZeroMode::FirstZero {
            (longitude, 0.0)
        } else {
            let angle = longitude * self.sin_1;
            (
                self.radius_1 * sin(angle),
                self.radius_1 * (1.0 - cos(angle)),
            )
        };
        let slope = (xb - xc) / (yb - yc);
        let base = xc + slope * (curve + radius - yc);
        let mut x = slope * (radius * radius * (1.0 + slope * slope) - base * base).sqrt();
        if latitude > 0.0 {
            x = -x;
        }
        x = (base + x) / (1.0 + slope * slope);
        let mut y = (radius * radius - x * x).sqrt();
        if latitude > 0.0 {
            y = -y;
        }
        y += curve + radius;
        (x, y, yc)
    }
}

impl Projection for ImwPolyconic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (x, y, _) = self.locate(longitude, latitude, 0.0);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut latitude = self.second;
        let mut longitude = x / cos(latitude);
        // At the equator, `locate` keeps the value of the last round, as upstream does.
        let mut yc = 0.0;
        let mut iterations = 0;
        loop {
            let (near_x, near_y, new_yc) = self.locate(longitude, latitude, yc);
            yc = new_yc;
            let denom = near_y - yc;
            if denom != 0.0 || (near_y - y).abs() > TOLERANCE {
                if denom == 0.0 {
                    return Err(TransformError::OutsideDomain);
                }
                latitude = ((latitude - self.first) * (y - yc) / denom) + self.first;
            }
            if near_x != 0.0 && (near_x - x).abs() > TOLERANCE {
                longitude = longitude * x / near_x;
            }
            iterations += 1;
            if !(iterations < MAX_ITERATIONS
                && ((near_x - x).abs() > TOLERANCE || (near_y - y).abs() > TOLERANCE))
            {
                break;
            }
        }
        if iterations == MAX_ITERATIONS {
            return Err(TransformError::OutsideDomain);
        }
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(ImwPolyconic::new(
        &frame.ellipsoid,
        parameters.angle("lat_1")?,
        parameters.angle("lat_2")?,
        parameters.angle("lon_1")?,
    )?))
}
