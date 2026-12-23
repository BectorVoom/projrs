// Upstream: PROJ/src/projections/nsper.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{asin, atan2, cos, hypot, sin};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the pole checks and the center check.
const EPSILON: f64 = 1e-10;
/// Largest valid height, relative to the radius.
const MAX_HEIGHT: f64 = 1e10;

/// Orientation of the Near-sided perspective projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    NorthPole,
    SouthPole,
    Equatorial,
    Oblique,
}

/// Near-sided perspective projection (`nsper`, `tpers`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearSidedPerspective {
    sin_origin: f64,
    cos_origin: f64,
    origin_latitude: f64,
    sum: f64,
    per_sum: f64,
    normalized: f64,
    factor: f64,
    per_height: f64,
    cos_tilt: f64,
    sin_tilt: f64,
    cos_azimuth: f64,
    sin_azimuth: f64,
    mode: Mode,
    tilt: bool,
}

impl NearSidedPerspective {
    /// Creates the projection. Angles are in radians, the height relative to
    /// the semi-major axis.
    ///
    /// # Errors
    /// Returns an error if the height is out of range.
    pub fn new(
        origin_latitude: f64,
        height: f64,
        tilt: Option<(f64, f64)>,
    ) -> Result<Self, OperationError> {
        let (mode, sin_origin, cos_origin) = if (origin_latitude.abs() - FRAC_PI_2).abs() < EPSILON
        {
            if origin_latitude < 0.0 {
                (Mode::SouthPole, 0.0, 0.0)
            } else {
                (Mode::NorthPole, 0.0, 0.0)
            }
        } else if origin_latitude.abs() < EPSILON {
            (Mode::Equatorial, 0.0, 0.0)
        } else {
            (Mode::Oblique, sin(origin_latitude), cos(origin_latitude))
        };
        // NaN fails both comparisons, so it passes, as upstream.
        if height <= 0.0 || height > MAX_HEIGHT {
            return Err(OperationError::InvalidParameter {
                parameter: "h",
                value: height,
                requirement: "must exceed 0 and not exceed 1e10",
            });
        }
        let sum = 1.0 + height;
        let per_height = 1.0 / height;
        Ok(Self {
            sin_origin,
            cos_origin,
            origin_latitude,
            sum,
            per_sum: 1.0 / sum,
            normalized: height,
            factor: (sum + 1.0) * per_height,
            per_height,
            cos_tilt: tilt.map_or(1.0, |(tilt, _)| cos(tilt)),
            sin_tilt: tilt.map_or(0.0, |(tilt, _)| sin(tilt)),
            cos_azimuth: tilt.map_or(1.0, |(_, azimuth)| cos(azimuth)),
            sin_azimuth: tilt.map_or(0.0, |(_, azimuth)| sin(azimuth)),
            mode,
            tilt: tilt.is_some(),
        })
    }
}

impl Projection for NearSidedPerspective {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_phi = sin(latitude);
        let cos_phi = cos(latitude);
        let cos_lam = cos(longitude);
        let depth = match self.mode {
            Mode::Oblique => self.sin_origin * sin_phi + self.cos_origin * cos_phi * cos_lam,
            Mode::Equatorial => cos_phi * cos_lam,
            Mode::SouthPole => -sin_phi,
            Mode::NorthPole => sin_phi,
        };
        // NaN fails the comparison, so it continues, as upstream.
        if depth < self.per_sum {
            return Err(TransformError::OutsideDomain);
        }
        let mut scale = self.normalized / (self.sum - depth);
        let mut x = scale * cos_phi * sin(longitude);
        match self.mode {
            Mode::Oblique => {
                scale *= self.cos_origin * sin_phi - self.sin_origin * cos_phi * cos_lam;
            }
            Mode::Equatorial => {
                scale *= sin_phi;
            }
            Mode::NorthPole => {
                scale *= cos_phi * -cos_lam;
            }
            Mode::SouthPole => {
                scale *= cos_phi * cos_lam;
            }
        }
        let mut y = scale;
        if self.tilt {
            let rotated = y * self.cos_azimuth + x * self.sin_azimuth;
            let base = 1.0 / (rotated * self.sin_tilt * self.per_height + self.cos_tilt);
            x = (x * self.cos_azimuth - y * self.sin_azimuth) * self.cos_tilt * base;
            y = rotated * base;
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (mut x, mut y) = (x, y);
        if self.tilt {
            let scaled = 1.0 / (self.normalized - y * self.sin_tilt);
            let across = self.normalized * x * scaled;
            let along = self.normalized * y * self.cos_tilt * scaled;
            x = across * self.cos_azimuth + along * self.sin_azimuth;
            y = along * self.cos_azimuth - across * self.sin_azimuth;
        }
        let radius = hypot(x, y);
        if radius.abs() <= EPSILON {
            return Ok((0.0, self.origin_latitude));
        }
        let mut sine = 1.0 - radius * radius * self.factor;
        // NaN fails the comparison, so it continues, as upstream.
        if sine < 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        sine = (self.sum - sine.sqrt()) / (self.normalized / radius + radius / self.normalized);
        let cos_z = (1.0 - sine * sine).sqrt();
        let longitude;
        let latitude = match self.mode {
            Mode::Oblique => {
                let latitude = asin(cos_z * self.sin_origin + y * sine * self.cos_origin / radius);
                y = (cos_z - self.sin_origin * sin(latitude)) * radius;
                x *= sine * self.cos_origin;
                longitude = atan2(x, y);
                latitude
            }
            Mode::Equatorial => {
                let latitude = asin(y * sine / radius);
                y = cos_z * radius;
                x *= sine;
                longitude = atan2(x, y);
                latitude
            }
            Mode::NorthPole => {
                let latitude = asin(cos_z);
                y = -y;
                longitude = atan2(x, y);
                latitude
            }
            Mode::SouthPole => {
                let latitude = -asin(cos_z);
                longitude = atan2(x, y);
                latitude
            }
        };
        Ok((longitude, latitude))
    }
}

pub(super) fn create_nsper(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    let height = parameters.number("h").unwrap_or(0.0) / frame.ellipsoid.semi_major();
    Ok(relative_setup(NearSidedPerspective::new(
        frame.origin_latitude,
        height,
        None,
    )?))
}

pub(super) fn create_tpers(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    let tilt = parameters.angle("tilt")?.unwrap_or(0.0);
    let azimuth = parameters.angle("azi")?.unwrap_or(0.0);
    // Upstream normalizes the height by the radius with `P->a`, which is the
    // sphere just set above.
    let height = parameters.number("h").unwrap_or(0.0) / frame.ellipsoid.semi_major();
    Ok(relative_setup(NearSidedPerspective::new(
        frame.origin_latitude,
        height,
        Some((tilt, azimuth)),
    )?))
}
