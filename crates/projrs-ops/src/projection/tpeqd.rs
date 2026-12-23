// Upstream: PROJ/src/projections/tpeqd.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{atan2, cos, hypot, sin, tan};
use projrs_core::latitude::{clamped_acos, clamped_asin, clamped_sqrt};
use projrs_core::{TransformError, normalize_longitude};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Two Point Equidistant projection (`tpeqd`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoPointEquidistant {
    cos_1: f64,
    sin_1: f64,
    cos_2: f64,
    sin_2: f64,
    mixed_cos_sin: f64,
    mixed_sin_cos: f64,
    mixed_cos_cos_sin: f64,
    distance: f64,
    squared: f64,
    half_longitude_gap: f64,
    azimuth_term: f64,
    azimuth_base: f64,
    pole_longitude_shift: f64,
    center_longitude: f64,
    tan_half: f64,
    half_over_sin_half: f64,
    half_rate: f64,
}

impl TwoPointEquidistant {
    /// Creates the projection from two points.
    ///
    /// Longitudes and latitudes are in radians.
    ///
    /// # Errors
    /// Returns an error if the points coincide, or if both latitudes are
    /// poles of the same sign.
    pub fn new(
        first_latitude: f64,
        first_longitude: f64,
        second_latitude: f64,
        second_longitude: f64,
    ) -> Result<(Self, f64), OperationError> {
        if first_latitude == second_latitude && first_longitude == second_longitude {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "the two points must be distinct",
            });
        }
        let central = normalize_longitude(0.5 * (first_longitude + second_longitude));
        let mut gap = normalize_longitude(second_longitude - first_longitude);
        let cos_1 = cos(first_latitude);
        let cos_2 = cos(second_latitude);
        let sin_1 = sin(first_latitude);
        let sin_2 = sin(second_latitude);
        let mixed_cs = cos_1 * sin_2;
        let mixed_sc = sin_1 * cos_2;
        let mixed_ccs = cos_1 * cos_2 * sin(gap);
        let cos_gap = cos(gap);
        // Stable central angle between the points: special case of the
        // Vincenty formula on the sphere.
        let cs_minus_sc_cos = mixed_cs - mixed_sc * cos_gap;
        let across = cos_2 * sin(gap);
        let distance = atan2(
            (across * across + cs_minus_sc_cos * cs_minus_sc_cos).sqrt(),
            sin_1 * sin_2 + cos_1 * cos_2 * cos_gap,
        );
        if distance == 0.0 {
            // Both latitudes are poles of the same sign.
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "absolute values must be below 90 degrees",
            });
        }
        let half = 0.5 * distance;
        let azimuth_12 = atan2(across, cs_minus_sc_cos);
        let pole_latitude = clamped_asin(cos_1 * sin(azimuth_12)).map_err(|_| {
            OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "absolute values must be below 90 degrees",
            }
        })?;
        let cos_pole = cos(pole_latitude);
        let sin_pole = sin(pole_latitude);
        let pole_longitude = normalize_longitude(atan2(cos_1 * cos(azimuth_12), sin_1) - half);
        gap *= 0.5;
        let center = FRAC_PI_2 - atan2(sin(azimuth_12) * sin_1, cos(azimuth_12)) - gap;
        let tan_half = tan(half);
        Ok((
            Self {
                cos_1,
                sin_1,
                cos_2,
                sin_2,
                mixed_cos_sin: mixed_cs,
                mixed_sin_cos: mixed_sc,
                mixed_cos_cos_sin: mixed_ccs,
                distance,
                squared: distance * distance,
                half_longitude_gap: gap,
                azimuth_term: sin_pole,
                azimuth_base: cos_pole,
                pole_longitude_shift: pole_longitude,
                center_longitude: center,
                tan_half,
                half_over_sin_half: 0.5 / sin(half),
                half_rate: 0.5 / distance,
            },
            central,
        ))
    }
}

impl Projection for TwoPointEquidistant {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_phi = sin(latitude);
        let cos_phi = cos(latitude);
        let first = clamped_acos(
            self.sin_1 * sin_phi + self.cos_1 * cos_phi * cos(longitude + self.half_longitude_gap),
        )?;
        let second = clamped_acos(
            self.sin_2 * sin_phi + self.cos_2 * cos_phi * cos(longitude - self.half_longitude_gap),
        )?;
        let (first, second) = (first * first, second * second);
        let t = first - second;
        let x = self.half_rate * t;
        let t = self.squared - t;
        let mut y = self.half_rate * clamped_sqrt(4.0 * self.squared * second - t * t);
        if self.mixed_cos_cos_sin * sin_phi
            - cos_phi
                * (self.mixed_cos_sin * sin(longitude + self.half_longitude_gap)
                    - self.mixed_sin_cos * sin(longitude - self.half_longitude_gap))
            < 0.0
        {
            y = -y;
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let half = 0.5 * self.distance;
        let cos_1 = cos(hypot(y, x + half));
        let cos_2 = cos(hypot(y, x - half));
        let sum = cos_1 + cos_2;
        let diff = cos_1 - cos_2;
        let mut longitude = -atan2(diff, sum * self.tan_half);
        let mut latitude =
            clamped_acos(hypot(self.tan_half * sum, diff) * self.half_over_sin_half)?;
        if y < 0.0 {
            latitude = -latitude;
        }
        // Longitude and latitude are now relative to the base equator
        // through the two points.
        let sin_phi = sin(latitude);
        let cos_phi = cos(latitude);
        longitude -= self.pole_longitude_shift;
        let cos_lon = cos(longitude);
        latitude =
            clamped_asin(self.azimuth_term * sin_phi + self.azimuth_base * cos_phi * cos_lon)?;
        longitude = atan2(
            cos_phi * sin(longitude),
            self.azimuth_term * cos_phi * cos_lon - self.azimuth_base * sin_phi,
        ) + self.center_longitude;
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let first_latitude = parameters.angle("lat_1")?.unwrap_or(0.0);
    let first_longitude = parameters.angle("lon_1")?.unwrap_or(0.0);
    let second_latitude = parameters.angle("lat_2")?.unwrap_or(0.0);
    let second_longitude = parameters.angle("lon_2")?.unwrap_or(0.0);
    let (projection, central) = TwoPointEquidistant::new(
        first_latitude,
        first_longitude,
        second_latitude,
        second_longitude,
    )?;
    frame.central_meridian = central;
    spherical_setup(frame, projection)
}
