// Upstream: PROJ/src/projections/imoll.cpp
use projrs_core::{DEG_TO_RAD, TransformError};

use super::zone::{EPSILON, Zone, within};
use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;
const D20: f64 = 20.0 * DEG_TO_RAD;
const D30: f64 = 30.0 * DEG_TO_RAD;
const D40: f64 = 40.0 * DEG_TO_RAD;
const D60: f64 = 60.0 * DEG_TO_RAD;
const D80: f64 = 80.0 * DEG_TO_RAD;
const D100: f64 = 100.0 * DEG_TO_RAD;
const D140: f64 = 140.0 * DEG_TO_RAD;
const D160: f64 = 160.0 * DEG_TO_RAD;
const D180: f64 = 180.0 * DEG_TO_RAD;

/// Interrupted Mollweide projection (`imoll`), on a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterruptedMollweide {
    zones: [Zone; 6],
    /// Eastings of the seams between the zones.
    boundaries: [f64; 4],
}

impl InterruptedMollweide {
    /// Creates the projection.
    ///
    /// # Errors
    /// Returns an error if the offsets between the zones cannot be calculated.
    pub fn new() -> Result<Self, TransformError> {
        let zone = |lon: f64| Zone::mollweide(lon, 0.0, lon);
        let [z1, z2, z3, z4, z5, z6] = [
            zone(-D100),
            zone(D30),
            zone(-D160),
            zone(-D60),
            zone(D20),
            zone(D140),
        ];
        // Move each zone so that it meets its neighbour.
        let z3 = z3.matched(&z1, -D160, 0.0 - EPSILON, 0.0 + EPSILON)?;
        let z2 = z2.matched(&z1, -D40, 0.0 + EPSILON, 0.0 + EPSILON)?;
        let z4 = z4.matched(&z1, -D100, 0.0 - EPSILON, 0.0 + EPSILON)?;
        let z5 = z5.matched(&z2, -D20, 0.0 - EPSILON, 0.0 + EPSILON)?;
        let z6 = z6.matched(&z2, D80, 0.0 - EPSILON, 0.0 + EPSILON)?;
        let mut projection = Self {
            zones: [z1, z2, z3, z4, z5, z6],
            boundaries: [0.0; 4],
        };
        projection.boundaries = [
            projection.seam(-D40, 0.0 + EPSILON)?,
            projection.seam(-D100, 0.0 - EPSILON)?,
            projection.seam(-D20, 0.0 - EPSILON)?,
            projection.seam(D80, 0.0 - EPSILON)?,
        ];
        Ok(projection)
    }

    /// The easting of the seam at a point, from both sides.
    fn seam(&self, lam: f64, phi: f64) -> Result<f64, TransformError> {
        let (west, _) = self.project(lam - EPSILON, phi)?;
        let (east, _) = self.project(lam + EPSILON, phi)?;
        Ok((west + east) / 2.0)
    }
}

impl Projection for InterruptedMollweide {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let index = if latitude >= 0.0 {
            if longitude <= -D40 { 0 } else { 1 }
        } else if longitude <= -D100 {
            2
        } else if longitude <= -D20 {
            3
        } else if longitude <= D80 {
            4
        } else {
            5
        };
        let zone = self.zones.get(index);
        zone.ok_or(TransformError::OutsideDomain)?
            .project(longitude, latitude)
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        // Latitude 90° is at y = √2.
        let y90 = 2.0_f64.sqrt();
        if y > y90 + EPSILON || y < -y90 + EPSILON {
            return Err(TransformError::OutsideDomain);
        }
        let [b12, b34, b45, b56] = self.boundaries;
        let index = if y >= 0.0 {
            if x <= b12 { 0 } else { 1 }
        } else if x <= b34 {
            2
        } else if x <= b45 {
            3
        } else if x <= b56 {
            4
        } else {
            5
        };
        let zone = self.zones.get(index).ok_or(TransformError::OutsideDomain)?;
        let (lam, phi) = zone.unproject(x, y)?;
        let is_north = phi >= 0.0 - EPSILON;
        let is_south = phi <= 0.0 + EPSILON;
        let is_projectable = match index + 1 {
            1 => within(lam, -D180, -D40) && is_north,
            2 => within(lam, -D40, D180) && is_north,
            3 => within(lam, -D180, -D100) && is_south,
            4 => within(lam, -D100, -D20) && is_south,
            5 => within(lam, -D20, D80) && is_south,
            6 => within(lam, D80, D180) && is_south,
            _ => false,
        };
        if is_projectable {
            Ok((lam, phi))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let projection =
        InterruptedMollweide::new().map_err(|_| OperationError::InvalidDefinition {
            problem: "cannot join the zones",
        })?;
    spherical_setup(frame, projection)
}
