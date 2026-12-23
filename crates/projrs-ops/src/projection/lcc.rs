// Upstream: PROJ/src/projections/lcc.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::device_program::ProjectionKind;
use projrs_core::float_math::{atan, atan2, cos, hypot, ln, pow, sin, tan};
use projrs_core::latitude::{exp_neg_isometric, latitude_from_exp_neg_isometric, parallel_radius};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup, validate_origin_latitude, validate_scale};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Angles closer than this are treated as equal, in radians.
const ANGLE_TOLERANCE: f64 = 1e-10;

/// Lambert Conformal Conic projection (`lcc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LambertConformalConic {
    scale: f64,
    eccentricity: f64,
    cone_constant: f64,
    origin_radius: f64,
    radius_factor: f64,
}

impl LambertConformalConic {
    /// Creates the projection with one standard parallel, which is also the
    /// latitude of origin.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn with_one_parallel(
        ellipsoid: &Ellipsoid,
        parallel: f64,
        scale: f64,
    ) -> Result<Self, OperationError> {
        Self::with_two_parallels(ellipsoid, parallel, parallel, parallel, scale)
    }

    /// Creates the projection with two standard parallels. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn with_two_parallels(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        parallel_1: f64,
        parallel_2: f64,
        scale: f64,
    ) -> Result<Self, OperationError> {
        let scale = validate_scale(scale)?;
        let origin_latitude = validate_origin_latitude(origin_latitude)?;
        if (parallel_1 + parallel_2).abs() < ANGLE_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: parallel_1,
                requirement: "must not be opposite to lat_2",
            });
        }
        validate_parallel("lat_1", parallel_1)?;
        validate_parallel("lat_2", parallel_2)?;

        let e = ellipsoid.eccentricity();
        let es = ellipsoid.eccentricity_squared();
        let is_secant = (parallel_1 - parallel_2).abs() >= ANGLE_TOLERANCE;
        let origin_is_pole = is_pole(origin_latitude);
        let (sin_1, cos_1) = (sin(parallel_1), cos(parallel_1));
        let mut cone_constant = sin_1;

        let (radius_factor, origin_radius) = if ellipsoid.is_sphere() {
            let half_tan = |latitude: f64| tan(FRAC_PI_4 + 0.5 * latitude);
            if is_secant {
                cone_constant =
                    ln(cos_1 / cos(parallel_2)) / ln(half_tan(parallel_2) / half_tan(parallel_1));
            }
            if cone_constant == 0.0 {
                return Err(OperationError::InvalidParameter {
                    parameter: "lat_1",
                    value: parallel_1,
                    requirement: "must not be opposite to lat_2",
                });
            }
            let factor = cos_1 * pow(half_tan(parallel_1), cone_constant) / cone_constant;
            let origin_radius = if origin_is_pole {
                0.0
            } else {
                factor * pow(half_tan(origin_latitude), -cone_constant)
            };
            (factor, origin_radius)
        } else {
            let m_1 = parallel_radius(sin_1, cos_1, es);
            let t_1 = exp_neg_isometric(parallel_1, sin_1, e);
            if is_secant {
                let sin_2 = sin(parallel_2);
                let numerator = ln(m_1 / parallel_radius(sin_2, cos(parallel_2), es));
                let denominator = ln(t_1 / exp_neg_isometric(parallel_2, sin_2, e));
                if numerator == 0.0 || denominator == 0.0 {
                    return Err(OperationError::UnsupportedEccentricity {
                        eccentricity_squared: es,
                    });
                }
                cone_constant = numerator / denominator;
            }
            let factor = m_1 * pow(t_1, -cone_constant) / cone_constant;
            let origin_scale = if origin_is_pole {
                0.0
            } else {
                let t_0 = exp_neg_isometric(origin_latitude, sin(origin_latitude), e);
                pow(t_0, cone_constant)
            };
            (factor, factor * origin_scale)
        };
        Ok(Self {
            scale,
            eccentricity: e,
            cone_constant,
            origin_radius,
            radius_factor,
        })
    }
}

impl Projection for LambertConformalConic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let n = self.cone_constant;
        let radius = if is_pole(latitude) {
            if latitude * n <= 0.0 {
                return Err(TransformError::OutsideDomain);
            }
            0.0
        } else if self.eccentricity == 0.0 {
            self.radius_factor * pow(tan(FRAC_PI_4 + 0.5 * latitude), -n)
        } else {
            let t = exp_neg_isometric(latitude, sin(latitude), self.eccentricity);
            self.radius_factor * pow(t, n)
        };
        let angle = longitude * n;
        Ok((
            self.scale * (radius * sin(angle)),
            self.scale * (self.origin_radius - radius * cos(angle)),
        ))
    }

    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        let sign = if self.cone_constant < 0.0 { -1.0 } else { 1.0 };
        Some(if self.eccentricity == 0.0 {
            (
                ProjectionKind::LambertConformalSphere,
                vec![
                    self.scale,
                    self.cone_constant,
                    self.origin_radius,
                    self.radius_factor,
                    sign,
                ],
            )
        } else {
            (
                ProjectionKind::LambertConformal,
                vec![
                    self.scale,
                    self.eccentricity,
                    self.cone_constant,
                    self.origin_radius,
                    self.radius_factor,
                    sign,
                ],
            )
        })
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let n = self.cone_constant;
        let mut x = x / self.scale;
        let mut y = self.origin_radius - y / self.scale;
        let mut radius = hypot(x, y);
        if radius == 0.0 {
            return Ok((0.0, FRAC_PI_2.copysign(n)));
        }
        if n < 0.0 {
            radius = -radius;
            x = -x;
            y = -y;
        }
        let latitude = if self.eccentricity == 0.0 {
            2.0 * atan(pow(self.radius_factor / radius, 1.0 / n)) - FRAC_PI_2
        } else {
            let t = pow(radius / self.radius_factor, 1.0 / n);
            latitude_from_exp_neg_isometric(t, self.eccentricity)?
        };
        Ok((atan2(x, y) / n, latitude))
    }
}

fn is_pole(latitude: f64) -> bool {
    (latitude.abs() - FRAC_PI_2).abs() < ANGLE_TOLERANCE
}

fn validate_parallel(parameter: &'static str, value: f64) -> Result<(), OperationError> {
    if cos(value).abs() >= ANGLE_TOLERANCE && value.abs() < FRAC_PI_2 {
        Ok(())
    } else {
        Err(OperationError::InvalidParameter {
            parameter,
            value,
            requirement: "must be between -90° and 90°",
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let parallel_1 = parameters.angle("lat_1")?.unwrap_or(0.0);
    let parallel_2 = parameters.angle("lat_2")?;
    if parallel_2.is_none() && !parameters.has("lat_0") {
        frame.origin_latitude = parallel_1;
    }
    let projection = LambertConformalConic::with_two_parallels(
        &frame.ellipsoid,
        frame.origin_latitude,
        parallel_1,
        parallel_2.unwrap_or(parallel_1),
        frame.scale,
    )?;
    Ok(relative_setup(projection))
}
