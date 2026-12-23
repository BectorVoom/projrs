// Upstream: PROJ/src/projections/igh.cpp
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
const D30: f64 = 30.0 * DEG_TO_RAD;
const D40: f64 = 40.0 * DEG_TO_RAD;
const D50: f64 = 50.0 * DEG_TO_RAD;
const D60: f64 = 60.0 * DEG_TO_RAD;
const D80: f64 = 80.0 * DEG_TO_RAD;
const D90: f64 = 90.0 * DEG_TO_RAD;
const D100: f64 = 100.0 * DEG_TO_RAD;
const D140: f64 = 140.0 * DEG_TO_RAD;
const D160: f64 = 160.0 * DEG_TO_RAD;
const D180: f64 = 180.0 * DEG_TO_RAD;

/// Interrupted Goode homolosine projection (`igh`), on a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterruptedGoodeHomolosine {
    zones: [Zone; 12],
    dy0: f64,
}

impl InterruptedGoodeHomolosine {
    /// Creates the projection.
    ///
    /// # Errors
    /// Returns an error if the offsets between the zones cannot be calculated.
    pub fn new() -> Result<Self, TransformError> {
        let sinusoidal = |lon: f64| Zone::sinusoidal(lon, 0.0, lon);
        let z3 = sinusoidal(-D100);
        let z1 = Zone::mollweide(-D100, 0.0, -D100);
        // y0 + y of zone 1 equals y of zone 3 at the boundary latitude.
        let (_, y1) = z1.piece_project(0.0, PHI_BOUNDARY)?;
        let (_, y3) = z3.piece_project(0.0, PHI_BOUNDARY)?;
        let dy0 = y3 - y1;
        let zones = [
            Zone::mollweide(-D100, dy0, -D100),
            Zone::mollweide(D30, dy0, D30),
            z3,
            sinusoidal(D30),
            sinusoidal(-D160),
            sinusoidal(-D60),
            sinusoidal(D20),
            sinusoidal(D140),
            Zone::mollweide(-D160, -dy0, -D160),
            Zone::mollweide(-D60, -dy0, -D60),
            Zone::mollweide(D20, -dy0, D20),
            Zone::mollweide(D140, -dy0, D140),
        ];
        Ok(Self { zones, dy0 })
    }

    /// The zone of a geographic point, or of a plane point, counted from 0.
    fn zone_of(&self, x: f64, y: f64) -> usize {
        if y >= PHI_BOUNDARY {
            if x <= -D40 { 0 } else { 1 }
        } else if y >= 0.0 {
            if x <= -D40 { 2 } else { 3 }
        } else {
            let west = if y >= -PHI_BOUNDARY { 4 } else { 8 };
            let offset = if x <= -D100 {
                0
            } else if x <= -D20 {
                1
            } else if x <= D80 {
                2
            } else {
                3
            };
            west + offset
        }
    }
}

impl Projection for InterruptedGoodeHomolosine {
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
            1 => within(lam, -D180, -D40) || (within(lam, -D40, -D10) && within(phi, D60, D90)),
            2 => {
                within(lam, -D40, D180)
                    || (within(lam, -D180, -D160) && within(phi, D50, D90))
                    || (within(lam, -D50, -D40) && within(phi, D60, D90))
            }
            3 => within(lam, -D180, -D40),
            4 => within(lam, -D40, D180),
            5 | 9 => within(lam, -D180, -D100),
            6 | 10 => within(lam, -D100, -D20),
            7 | 11 => within(lam, -D20, D80),
            8 | 12 => within(lam, D80, D180),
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
        InterruptedGoodeHomolosine::new().map_err(|_| OperationError::InvalidDefinition {
            problem: "cannot join the zones",
        })?;
    spherical_setup(frame, projection)
}
