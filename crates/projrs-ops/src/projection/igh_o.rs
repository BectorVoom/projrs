// Upstream: PROJ/src/projections/igh_o.cpp
use projrs_core::{DEG_TO_RAD, TransformError};

use super::zone::{EPSILON, Zone, within};
use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Latitude between the sinusoidal and the Mollweide zones, 40°44'11.8".
const PHI_BOUNDARY: f64 = (40.0 + 44.0 / 60.0 + 11.8 / 3600.0) * DEG_TO_RAD;
const D10: f64 = 10.0 * DEG_TO_RAD;
const D20: f64 = 20.0 * DEG_TO_RAD;
const D40: f64 = 40.0 * DEG_TO_RAD;
const D50: f64 = 50.0 * DEG_TO_RAD;
const D60: f64 = 60.0 * DEG_TO_RAD;
const D90: f64 = 90.0 * DEG_TO_RAD;
const D100: f64 = 100.0 * DEG_TO_RAD;
const D110: f64 = 110.0 * DEG_TO_RAD;
const D130: f64 = 130.0 * DEG_TO_RAD;
const D140: f64 = 140.0 * DEG_TO_RAD;
const D150: f64 = 150.0 * DEG_TO_RAD;
const D160: f64 = 160.0 * DEG_TO_RAD;
const D180: f64 = 180.0 * DEG_TO_RAD;

/// Interrupted Goode homolosine projection, oceanic view (`igh_o`), on a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterruptedGoodeHomolosineOcean {
    zones: [Zone; 12],
    dy0: f64,
}

impl InterruptedGoodeHomolosineOcean {
    /// Creates the projection.
    ///
    /// # Errors
    /// Returns an error if the offsets between the zones cannot be calculated.
    pub fn new() -> Result<Self, TransformError> {
        let sinusoidal = |lon: f64| Zone::sinusoidal(lon, 0.0, lon);
        let z4 = sinusoidal(-D140);
        let z1 = Zone::mollweide(-D140, 0.0, -D140);
        // y0 + y of zone 1 equals y of zone 4 at the boundary latitude.
        let (_, y1) = z1.piece_project(0.0, PHI_BOUNDARY)?;
        let (_, y4) = z4.piece_project(0.0, PHI_BOUNDARY)?;
        let dy0 = y4 - y1;
        let zones = [
            Zone::mollweide(-D140, dy0, -D140),
            Zone::mollweide(-D10, dy0, -D10),
            Zone::mollweide(D130, dy0, D130),
            z4,
            sinusoidal(-D10),
            sinusoidal(D130),
            sinusoidal(-D110),
            sinusoidal(D20),
            sinusoidal(D150),
            Zone::mollweide(-D110, -dy0, -D110),
            Zone::mollweide(D20, -dy0, D20),
            Zone::mollweide(D150, -dy0, D150),
        ];
        Ok(Self { zones, dy0 })
    }

    /// The zone of a geographic point, or of a plane point, counted from 0.
    fn zone_of(&self, x: f64, y: f64) -> usize {
        if y >= 0.0 {
            let first = if y >= PHI_BOUNDARY { 0 } else { 3 };
            let offset = if x <= -D90 {
                0
            } else if x >= D60 {
                2
            } else {
                1
            };
            first + offset
        } else {
            let first = if y >= -PHI_BOUNDARY { 6 } else { 9 };
            let offset = if x <= -D60 {
                0
            } else if x >= D90 {
                2
            } else {
                1
            };
            first + offset
        }
    }
}

impl Projection for InterruptedGoodeHomolosineOcean {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let zone = self.zones.get(self.zone_of(longitude, latitude));
        zone.ok_or(TransformError::OutsideDomain)?
            .project(longitude, latitude)
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        // Latitude 90° is at y = dy0 + √2.
        let y90 = self.dy0 + 2.0_f64.sqrt();
        if y > y90 + EPSILON || y < -y90 + EPSILON {
            return Err(TransformError::OutsideDomain);
        }
        let index = self.zone_of(x, y);
        let zone = self.zones.get(index).ok_or(TransformError::OutsideDomain)?;
        let (lam, phi) = zone.unproject(x, y)?;
        let is_projectable = match index + 1 {
            1 => within(lam, -D180, -D90) || (within(lam, D160, D180) && within(phi, D50, D90)),
            2 | 5 => within(lam, -D90, D60),
            3 => within(lam, D60, D180) || (within(lam, -D180, -D160) && within(phi, D50, D90)),
            4 => within(lam, -D180, -D90),
            6 => within(lam, D60, D180),
            7 | 10 => within(lam, -D180, -D60),
            8 => within(lam, -D60, D90),
            9 | 12 => within(lam, D90, D180),
            11 => within(lam, -D60, D90) || (within(lam, D90, D100) && within(phi, -D90, -D40)),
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
        InterruptedGoodeHomolosineOcean::new().map_err(|_| OperationError::InvalidDefinition {
            problem: "cannot join the zones",
        })?;
    spherical_setup(frame, projection)
}
