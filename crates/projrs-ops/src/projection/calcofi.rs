// Upstream: PROJ/src/projections/calcofi.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::float_math::{atan, cos, exp, ln, sin, tan};
use projrs_core::latitude::{exp_neg_isometric, latitude_from_exp_neg_isometric};
use projrs_core::{Ellipsoid, TransformError};

use super::{PlaneKernel, Projection};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Setup, Units};

/// Tolerance of the pole check.
const EPSILON: f64 = 1e-10;
/// Degrees per CalCOFI line.
const DEGREES_PER_LINE: f64 = 5.0;
/// Degrees per CalCOFI station.
const DEGREES_PER_STATION: f64 = 15.0;
/// Radians per CalCOFI line.
const LINE_TO_RADIANS: f64 = 0.003490658503988659;
/// Radians per CalCOFI station.
const STATION_TO_RADIANS: f64 = 0.0011635528346628863;
/// Line of the reference point O.
const ORIGIN_LINE: f64 = 80.0;
/// Station of the reference point O.
const ORIGIN_STATION: f64 = 60.0;
/// Longitude of the reference point O, in radians.
const ORIGIN_LONGITUDE: f64 = -2.11446638879113;
/// Latitude of the reference point O, in radians.
const ORIGIN_LATITUDE: f64 = 0.5960299395560635;
/// Rotation angle of 30 degrees, in radians: the same `f64` as `pi / 6`.
const ROTATION: f64 = 0.5235987755982988;

/// California Cooperative Oceanic Fisheries Investigations grid (`calcofi`).
///
/// The output is line and station numbers, not metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalCofi {
    eccentricity: f64,
}

impl CalCofi {
    /// Creates the projection.
    pub fn new(ellipsoid: &Ellipsoid) -> Self {
        Self {
            eccentricity: ellipsoid.eccentricity(),
        }
    }

    /// Mercator transform of a latitude.
    fn mercator(&self, latitude: f64) -> f64 {
        if self.eccentricity == 0.0 {
            ln(tan(FRAC_PI_4 + 0.5 * latitude))
        } else {
            -ln(exp_neg_isometric(
                latitude,
                sin(latitude),
                self.eccentricity,
            ))
        }
    }

    /// Latitude from a Mercator value.
    fn invert_mercator(&self, value: f64) -> Result<f64, TransformError> {
        if self.eccentricity == 0.0 {
            Ok(FRAC_PI_2 - 2.0 * atan(exp(-value)))
        } else {
            latitude_from_exp_neg_isometric(exp(-value), self.eccentricity)
        }
    }
}

impl Projection for CalCofi {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if (latitude.abs() - FRAC_PI_2).abs() <= EPSILON {
            return Err(TransformError::OutsideDomain);
        }
        let mercator = self.mercator(latitude);
        let origin = self.mercator(ORIGIN_LATITUDE);
        let l1 = (mercator - origin) * tan(ROTATION);
        let l2 = -longitude - l1 + ORIGIN_LONGITUDE;
        let rotated = l2 * cos(ROTATION) * sin(ROTATION) + mercator;
        let rotated_latitude = self.invert_mercator(rotated)?;
        let x = ORIGIN_LINE
            - (rotated_latitude - ORIGIN_LATITUDE).to_degrees() * DEGREES_PER_LINE / cos(ROTATION);
        let y = ORIGIN_STATION
            + (rotated_latitude - latitude).to_degrees() * DEGREES_PER_STATION / sin(ROTATION);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let rotated_latitude =
            ORIGIN_LATITUDE - LINE_TO_RADIANS * (x - ORIGIN_LINE) * cos(ROTATION);
        let latitude = rotated_latitude - STATION_TO_RADIANS * (y - ORIGIN_STATION) * sin(ROTATION);
        let origin = self.mercator(ORIGIN_LATITUDE);
        let rotated = self.mercator(rotated_latitude);
        let current = self.mercator(latitude);
        let l1 = (current - origin) * tan(ROTATION);
        let l2 = (rotated - current) / (cos(ROTATION) * sin(ROTATION));
        let longitude = ORIGIN_LONGITUDE - (l1 + l2);
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let _ = parameters;
    // Upstream fixes the ellipsoid scale to 1 and ignores `lon_0`; the
    // output is line and station numbers, not metres.
    frame.central_meridian = 0.0;
    frame.false_easting = 0.0;
    frame.false_northing = 0.0;
    frame.keeps_longitude_range = true;
    Ok(Setup::new(
        PlaneKernel(CalCofi::new(&frame.ellipsoid)),
        Units::Radians,
        Units::Projected,
    ))
}
