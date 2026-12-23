// Upstream: PROJ/src/projections/oea.cpp
use projrs_core::TransformError;
use projrs_core::float_math::{cos, hypot, sin};
use projrs_core::latitude::{atan2_or_zero, clamped_acos, clamped_asin};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Oblated Equal Area projection (`oea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OblatedEqualArea {
    theta: f64,
    shape_m: f64,
    shape_n: f64,
    two_over_m: f64,
    two_over_n: f64,
    over_m: f64,
    over_n: f64,
    half_m: f64,
    half_n: f64,
    sin_origin: f64,
    cos_origin: f64,
}

impl OblatedEqualArea {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if `m` or `n` is not positive.
    pub fn new(
        origin_latitude: f64,
        shape_m: f64,
        shape_n: f64,
        theta: f64,
    ) -> Result<Self, OperationError> {
        // NaN fails the C++ comparison, so it passes, as upstream.
        if shape_n <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "n",
                value: shape_n,
                requirement: "must exceed 0",
            });
        }
        if shape_m <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "m",
                value: shape_m,
                requirement: "must exceed 0",
            });
        }
        Ok(Self {
            theta,
            shape_m,
            shape_n,
            two_over_m: 2.0 / shape_m,
            two_over_n: 2.0 / shape_n,
            over_m: 1.0 / shape_m,
            over_n: 1.0 / shape_n,
            half_m: 0.5 * shape_m,
            half_n: 0.5 * shape_n,
            sin_origin: sin(origin_latitude),
            cos_origin: cos(origin_latitude),
        })
    }
}

impl Projection for OblatedEqualArea {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cos_phi = cos(latitude);
        let sin_phi = sin(latitude);
        let cos_lam = cos(longitude);
        let azimuth = atan2_or_zero(
            cos_phi * sin(longitude),
            self.cos_origin * sin_phi - self.sin_origin * cos_phi * cos_lam,
        ) + self.theta;
        let sine =
            sin(0.5
                * clamped_acos(self.sin_origin * sin_phi + self.cos_origin * cos_phi * cos_lam)?);
        let angle_m = clamped_asin(sine * sin(azimuth))?;
        let angle_n =
            clamped_asin(sine * cos(azimuth) * cos(angle_m) / cos(angle_m * self.two_over_m))?;
        let y = self.shape_n * sin(angle_n * self.two_over_n);
        let x = self.shape_m * sin(angle_m * self.two_over_m) * cos(angle_n)
            / cos(angle_n * self.two_over_n);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let angle_n = self.half_n * clamped_asin(y * self.over_n)?;
        let angle_m = self.half_m
            * clamped_asin(x * self.over_m * cos(angle_n * self.two_over_n) / cos(angle_n))?;
        let xp = 2.0 * sin(angle_m);
        let yp = 2.0 * sin(angle_n) * cos(angle_m * self.two_over_m) / cos(angle_m);
        let azimuth = atan2_or_zero(xp, yp) - self.theta;
        let cos_azimuth = cos(azimuth);
        let z = 2.0 * clamped_asin(0.5 * hypot(xp, yp))?;
        let sin_z = sin(z);
        let cos_z = cos(z);
        let latitude =
            clamped_asin(self.sin_origin * cos_z + self.cos_origin * sin_z * cos_azimuth)?;
        let longitude = atan2_or_zero(
            sin_z * sin(azimuth),
            self.cos_origin * cos_z - self.sin_origin * sin_z * cos_azimuth,
        );
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(
        frame,
        OblatedEqualArea::new(
            frame.origin_latitude,
            parameters.number("m").unwrap_or(0.0),
            parameters.number("n").unwrap_or(0.0),
            parameters.angle("theta")?.unwrap_or(0.0),
        )?,
    )
}
