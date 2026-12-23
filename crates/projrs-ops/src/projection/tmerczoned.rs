// Upstream: PROJ/src/projections/tmerczoned.cpp
use std::f64::consts::PI;

use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::{Projection, TransverseMercator, TransverseMercatorAlgorithm, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Moves points on the border of two zones to the eastern one.
const BORDER: f64 = 1e-12;
/// Distance between the origins of two zones, in metres.
const ZONE_OFFSET: f64 = 1_000_000.0;

/// Transverse Mercator zoned grid system (`tmerczoned`). The number of the zone is
/// in front of the easting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZonedTransverseMercator {
    zone: TransverseMercator,
    /// Width of a zone in radians.
    width: f64,
    /// Distance between two zones, relative to the semi-major axis.
    offset: f64,
}

impl ZonedTransverseMercator {
    /// Creates the projection. The width of a zone is in radians.
    ///
    /// # Errors
    /// Returns an error if the scale is not positive.
    pub fn new(ellipsoid: &Ellipsoid, scale: f64, width: f64) -> Result<Self, OperationError> {
        let algorithm = TransverseMercatorAlgorithm::default();
        Ok(Self {
            zone: TransverseMercator::new(ellipsoid, 0.0, scale, algorithm)?,
            width,
            offset: ZONE_OFFSET / ellipsoid.semi_major(),
        })
    }

    /// The integer part of a number of a zone, within the range of upstream's `int`. So
    /// an infinite easting stays infinite when the zone is taken off.
    fn whole(zone: f64) -> f64 {
        f64::from(zone as i32)
    }

    /// The central meridian of a zone.
    fn center(&self, zone: f64) -> f64 {
        (zone - 0.5) * self.width
    }
}

impl Projection for ZonedTransverseMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let longitude = if longitude < 0.0 {
            longitude + 2.0 * PI
        } else {
            longitude
        };
        let zone = Self::whole(longitude / self.width + BORDER) + 1.0;
        let (x, y) = self.zone.project(longitude - self.center(zone), latitude)?;
        Ok((x + zone * self.offset, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let zone = Self::whole(x / self.offset + 0.5);
        let (longitude, latitude) = self.zone.unproject(x - zone * self.offset, y)?;
        Ok((longitude + self.center(zone), latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let width = parameters.number("width").unwrap_or(0.0) * DEG_TO_RAD;
    let projection = ZonedTransverseMercator::new(&frame.ellipsoid, frame.scale, width)?;
    Ok(relative_setup(projection))
}
