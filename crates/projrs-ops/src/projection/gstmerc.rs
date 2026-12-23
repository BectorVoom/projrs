// Upstream: PROJ/src/projections/gstmerc.cpp
use projrs_core::float_math::{asin, atan, cos, cosh, exp, ln, pow, sin, sinh};
use projrs_core::latitude::{exp_neg_isometric, latitude_from_exp_neg_isometric};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Gauss-Schreiber Transverse Mercator (`gstmerc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaussSchreiberTransverseMercator {
    per_axis: f64,
    axis: f64,
    n1: f64,
    constant: f64,
    n2: f64,
    origin_shift: f64,
    eccentricity: f64,
}

impl GaussSchreiberTransverseMercator {
    /// Creates the projection. Angles are in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, scale: f64) -> Self {
        let a = ellipsoid.semi_major();
        let es = ellipsoid.eccentricity_squared();
        let e = ellipsoid.eccentricity();
        let sin_origin = sin(origin_latitude);
        let n1 = (1.0 + es * pow(cos(origin_latitude), 4.0) / (1.0 - es)).sqrt();
        let center = asin(sin_origin / n1);
        let constant = ln(exp_neg_isometric(-center, -sin_origin / n1, 0.0))
            - n1 * ln(exp_neg_isometric(-origin_latitude, -sin_origin, e));
        let n2 = scale * a * (1.0 - es).sqrt() / (1.0 - es * sin_origin * sin_origin);
        Self {
            per_axis: 1.0 / a,
            axis: a,
            n1,
            constant,
            n2,
            origin_shift: -n2 * center,
            eccentricity: e,
        }
    }
}

impl Projection for GaussSchreiberTransverseMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let along = self.n1 * longitude;
        let scaled = self.constant
            + self.n1
                * ln(exp_neg_isometric(
                    -latitude,
                    -sin(latitude),
                    self.eccentricity,
                ));
        let sin_scaled = sin(along) / cosh(scaled);
        let shifted = ln(exp_neg_isometric(-asin(sin_scaled), -sin_scaled, 0.0));
        let x = (0.0 + self.n2 * shifted) * self.per_axis;
        let y = (self.origin_shift + self.n2 * atan(sinh(scaled) / cos(along))) * self.per_axis;
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let a = self.axis;
        let along =
            atan(sinh((x * a - 0.0) / self.n2) / cos((y * a - self.origin_shift) / self.n2));
        let sin_across = sin((y * a - self.origin_shift) / self.n2) / cosh((x * a - 0.0) / self.n2);
        let scaled = ln(exp_neg_isometric(-asin(sin_across), -sin_across, 0.0));
        let longitude = along / self.n1;
        let latitude = -latitude_from_exp_neg_isometric(
            exp((scaled - self.constant) / self.n1),
            self.eccentricity,
        )?;
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let _ = parameters;
    Ok(relative_setup(GaussSchreiberTransverseMercator::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
    )))
}
