// Upstream: PROJ/src/projections/ocea.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{asin, atan, atan2, cos, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Oblique Cylindrical Equal Area projection (`ocea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObliqueCylindricalEqualArea {
    scale: f64,
    per_scale: f64,
    sin_pole: f64,
    cos_pole: f64,
}

impl ObliqueCylindricalEqualArea {
    /// Creates the projection from a pole. Angles are in radians.
    fn from_pole(pole_longitude: f64, pole_latitude: f64, scale: f64) -> (Self, f64) {
        let central = pole_longitude + FRAC_PI_2;
        (
            Self {
                scale,
                per_scale: 1.0 / scale,
                sin_pole: sin(pole_latitude),
                cos_pole: cos(pole_latitude),
            },
            central,
        )
    }

    /// Creates the projection from a point and an azimuth (`alpha`, `lonc`).
    /// Angles are in radians.
    pub fn from_azimuth(
        origin_latitude: f64,
        center_longitude: f64,
        alpha: f64,
        scale: f64,
    ) -> (Self, f64) {
        // Upstream adds pi so that the azimuth runs clockwise from the north,
        // as in `omerc`.
        let alpha = PI + alpha;
        // Equation 9-8, with `atan2` as Snyder suggests for 9-1.
        let pole_longitude =
            atan2(-cos(alpha), -sin(origin_latitude) * sin(alpha)) + center_longitude;
        // Equation 9-7.
        let pole_latitude = asin(cos(origin_latitude) * sin(alpha));
        Self::from_pole(pole_longitude, pole_latitude, scale)
    }

    /// Creates the projection from two points. Angles are in radians.
    pub fn from_two_points(
        first_latitude: f64,
        first_longitude: f64,
        second_latitude: f64,
        second_longitude: f64,
        scale: f64,
    ) -> (Self, f64) {
        // Equation 9-1.
        let mut pole_longitude = atan2(
            cos(first_latitude) * sin(second_latitude) * cos(first_longitude)
                - sin(first_latitude) * cos(second_latitude) * cos(second_longitude),
            sin(first_latitude) * cos(second_latitude) * sin(second_longitude)
                - cos(first_latitude) * sin(second_latitude) * sin(first_longitude),
        );
        // Upstream unwraps the pole for `lon_1` at -90 degrees.
        if first_longitude == -FRAC_PI_2 {
            pole_longitude = -pole_longitude;
        }
        // Equation 9-2.
        let cos_gap = cos(pole_longitude - first_longitude);
        let tan_first = tan(first_latitude);
        let pole_latitude = if tan_first == 0.0 {
            // Avoids a division by zero; the result matches the `atan` below.
            if cos_gap >= 0.0 {
                -FRAC_PI_2
            } else {
                FRAC_PI_2
            }
        } else {
            atan(-cos_gap / tan_first)
        };
        Self::from_pole(pole_longitude, pole_latitude, scale)
    }
}

impl Projection for ObliqueCylindricalEqualArea {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let y = sin(longitude);
        let along = cos(longitude);
        let mut x = atan((tan(latitude) * self.cos_pole + self.sin_pole * y) / along);
        if along < 0.0 {
            x += PI;
        }
        x *= self.scale;
        let y =
            self.per_scale * (self.sin_pole * sin(latitude) - self.cos_pole * cos(latitude) * y);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let across = y / self.per_scale;
        let along = x / self.scale;
        let t = (1.0 - across * across).sqrt();
        let sine = sin(along);
        let latitude = asin(across * self.sin_pole + t * self.cos_pole * sine);
        let longitude = atan2(
            t * self.sin_pole * sine - across * self.cos_pole,
            t * cos(along),
        );
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let scale = frame.scale;
    let (projection, central) = if parameters.has("alpha") {
        let alpha = parameters.angle("alpha")?.unwrap_or(0.0);
        let center = parameters.angle("lonc")?.unwrap_or(0.0);
        ObliqueCylindricalEqualArea::from_azimuth(frame.origin_latitude, center, alpha, scale)
    } else {
        let first_latitude = parameters.angle("lat_1")?.unwrap_or(0.0);
        let second_latitude = parameters.angle("lat_2")?.unwrap_or(0.0);
        let first_longitude = parameters.angle("lon_1")?.unwrap_or(0.0);
        let second_longitude = parameters.angle("lon_2")?.unwrap_or(0.0);
        ObliqueCylindricalEqualArea::from_two_points(
            first_latitude,
            first_longitude,
            second_latitude,
            second_longitude,
            scale,
        )
    };
    frame.central_meridian = central;
    spherical_setup(frame, projection)
}
