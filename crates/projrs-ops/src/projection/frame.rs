// Upstream: PROJ/src/fwd.cpp
// Upstream: PROJ/src/inv.cpp
// Upstream: PROJ/src/adjlon.cpp
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use projrs_core::{Coord, IoUnits, Operation, TransformError};

/// How far a latitude may exceed 90° through rounding, in radians.
const LATITUDE_TOLERANCE: f64 = 1e-12;

/// Largest accepted longitude, in radians.
const MAX_LONGITUDE: f64 = 10.0;

/// The mathematical part of a map projection.
///
/// Longitudes are relative to the central meridian, and plane coordinates are
/// relative to the semi-major axis, without false easting or northing.
pub trait Projection: Send + Sync + std::fmt::Debug {
    /// Projects longitude and latitude to `(x, y)`.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError>;

    /// Converts `(x, y)` back to longitude and latitude.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError>;
}

/// Position and size of a projected coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectionFrame {
    /// Semi-major axis in metres.
    pub semi_major: f64,
    /// Central meridian in radians.
    pub central_meridian: f64,
    /// False easting in metres.
    pub false_easting: f64,
    /// False northing in metres.
    pub false_northing: f64,
}

impl ProjectionFrame {
    /// Creates a frame centred on the prime meridian, without false origin.
    #[must_use]
    pub const fn new(semi_major: f64) -> Self {
        Self {
            semi_major,
            central_meridian: 0.0,
            false_easting: 0.0,
            false_northing: 0.0,
        }
    }
}

/// A projection placed in a projected coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapProjection<P> {
    projection: P,
    frame: ProjectionFrame,
}

impl<P: Projection> MapProjection<P> {
    /// Combines a projection with its frame.
    #[must_use]
    pub const fn new(projection: P, frame: ProjectionFrame) -> Self {
        Self { projection, frame }
    }
}

impl<P: Projection> Operation for MapProjection<P> {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        if coord.has_nan() {
            return Ok(Coord::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN));
        }
        if coord.z == f64::INFINITY {
            return Err(TransformError::InvalidCoordinate);
        }
        let latitude = validate_latitude(coord.y)?;
        let mut longitude = coord.x;
        if longitude.abs() > PI {
            if longitude.abs() > MAX_LONGITUDE {
                return Err(TransformError::InvalidCoordinate);
            }
            longitude = normalize_longitude(longitude);
        }
        let longitude = normalize_longitude(longitude - self.frame.central_meridian);

        let (x, y) = self.projection.project(longitude, latitude)?;
        if x == f64::INFINITY {
            return Err(TransformError::OutsideDomain);
        }
        Ok(Coord {
            x: x * self.frame.semi_major + self.frame.false_easting,
            y: y * self.frame.semi_major + self.frame.false_northing,
            ..coord
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        if coord.has_nan() {
            return Ok(Coord::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN));
        }
        if [coord.x, coord.y, coord.z].contains(&f64::INFINITY) {
            return Err(TransformError::OutsideDomain);
        }
        // Multiply by the reciprocal, as upstream does, to keep its rounding.
        let per_metre = 1.0 / self.frame.semi_major;
        let x = (coord.x - self.frame.false_easting) * per_metre;
        let y = (coord.y - self.frame.false_northing) * per_metre;

        let (longitude, latitude) = self.projection.unproject(x, y)?;
        if longitude == f64::INFINITY {
            return Err(TransformError::OutsideDomain);
        }
        Ok(Coord {
            x: normalize_longitude(longitude + self.frame.central_meridian),
            y: latitude,
            ..coord
        })
    }

    fn has_inverse(&self) -> bool {
        true
    }

    fn input_units(&self) -> IoUnits {
        IoUnits::Radians
    }

    fn output_units(&self) -> IoUnits {
        IoUnits::Projected
    }
}

fn validate_latitude(latitude: f64) -> Result<f64, TransformError> {
    if latitude.abs() <= FRAC_PI_2 {
        Ok(latitude)
    } else if latitude.abs() - FRAC_PI_2 > LATITUDE_TOLERANCE {
        Err(TransformError::InvalidCoordinate)
    } else {
        Ok(FRAC_PI_2.copysign(latitude))
    }
}

/// Moves a longitude into `[-π, π]` (`adjlon`).
fn normalize_longitude(longitude: f64) -> f64 {
    // The margin avoids sign changes at the antimeridian.
    if longitude.abs() < PI + 1e-12 {
        return longitude;
    }
    let shifted = longitude + PI;
    shifted - TAU * (shifted / TAU).floor() - PI
}
