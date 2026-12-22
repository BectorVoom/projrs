// Upstream: PROJ/src/projections/somerc.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::float_math::{atan, cos, exp, ln, sin, tan};
use projrs_core::latitude::clamped_asin;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the Newton iteration.
const ITERATION_TOLERANCE: f64 = 1e-10;
/// Most Newton iterations.
const MAX_ITERATIONS: usize = 6;

/// Swiss Oblique Mercator (`somerc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwissObliqueMercator {
    constant: f64,
    conformal_factor: f64,
    eccentricity: f64,
    half_eccentricity: f64,
    scaled_radius: f64,
    cos_origin: f64,
    sin_origin: f64,
    one_minus_es_reciprocal: f64,
}

impl SwissObliqueMercator {
    /// Creates the projection.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, scale: f64) -> Self {
        let e = ellipsoid.eccentricity();
        let es = ellipsoid.eccentricity_squared();
        let one_es = ellipsoid.one_minus_eccentricity_squared();
        let half_e = 0.5 * e;
        let cos_lat = cos(origin_latitude);
        let cos_square = cos_lat * cos_lat;
        let factor = (1.0 + es * cos_square * cos_square * (1.0 / one_es)).sqrt();
        let sin_lat = sin(origin_latitude);
        let sin_origin = sin_lat / factor;
        let conformal_origin = clamped_asin(sin_origin).unwrap_or(FRAC_PI_2.copysign(sin_origin));
        let scaled = e * sin_lat;
        let constant = ln(tan(FRAC_PI_4 + 0.5 * conformal_origin))
            - factor
                * (ln(tan(FRAC_PI_4 + 0.5 * origin_latitude))
                    - half_e * ln((1.0 + scaled) / (1.0 - scaled)));
        Self {
            constant,
            conformal_factor: factor,
            eccentricity: e,
            half_eccentricity: half_e,
            scaled_radius: scale * one_es.sqrt() / (1.0 - scaled * scaled),
            cos_origin: cos(conformal_origin),
            sin_origin,
            one_minus_es_reciprocal: 1.0 / one_es,
        }
    }
}

impl Projection for SwissObliqueMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let scaled = self.eccentricity * sin(latitude);
        let conformal = 2.0
            * atan(exp(self.conformal_factor
                * (ln(tan(FRAC_PI_4 + 0.5 * latitude))
                    - self.half_eccentricity
                        * ln((1.0 + scaled) / (1.0 - scaled)))
                + self.constant))
            - FRAC_PI_2;
        let rotated_longitude = self.conformal_factor * longitude;
        let cos_conformal = cos(conformal);
        let conformal_latitude = clamped_asin(
            self.cos_origin * sin(conformal)
                - self.sin_origin * cos_conformal * cos(rotated_longitude),
        )?;
        let rotated_latitude =
            clamped_asin(cos_conformal * sin(rotated_longitude) / cos(conformal_latitude))?;
        Ok((
            self.scaled_radius * rotated_latitude,
            self.scaled_radius * ln(tan(FRAC_PI_4 + 0.5 * conformal_latitude)),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let conformal_latitude = 2.0 * (atan(exp(y / self.scaled_radius)) - FRAC_PI_4);
        let rotated_latitude = x / self.scaled_radius;
        let cos_lat = cos(conformal_latitude);
        let conformal = clamped_asin(
            self.cos_origin * sin(conformal_latitude)
                + self.sin_origin * cos_lat * cos(rotated_latitude),
        )?;
        let geographic = clamped_asin(cos_lat * sin(rotated_latitude) / cos(conformal))?;
        let constant =
            (self.constant - ln(tan(FRAC_PI_4 + 0.5 * conformal))) / self.conformal_factor;
        let mut geographic_latitude = conformal;
        for _ in 0..MAX_ITERATIONS {
            let scaled = self.eccentricity * sin(geographic_latitude);
            let step = (constant + ln(tan(FRAC_PI_4 + 0.5 * geographic_latitude))
                - self.half_eccentricity * ln((1.0 + scaled) / (1.0 - scaled)))
                * (1.0 - scaled * scaled)
                * cos(geographic_latitude)
                * self.one_minus_es_reciprocal;
            geographic_latitude -= step;
            if step.abs() < ITERATION_TOLERANCE {
                return Ok((geographic / self.conformal_factor, geographic_latitude));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(SwissObliqueMercator::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
    )))
}
