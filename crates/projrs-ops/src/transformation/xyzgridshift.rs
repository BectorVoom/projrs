// Upstream: PROJ/src/transformations/xyzgridshift.cpp

//! `xyzgridshift`: geocentric translations that a grid holds.

use projrs_core::{Coord, TransformError};
use projrs_grids::{Generic, GridList};

use crate::OperationError;
use crate::conversion::Cartesian;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Kernel, Setup, Units};
use crate::transformation::grid_shift::{open_grids, required_grids};

/// The iteration stops after this many steps, whether it is good enough or not.
const MAX_ITERATIONS: usize = 10;

/// Adds geocentric translations that depend on the geographic position.
#[derive(Debug)]
struct GeocentricGridShift {
    grids: GridList<Generic>,
    cartesian: Cartesian,
    /// Whether the grid is in the coordinates of the input (`+grid_ref`).
    is_referenced_by_input: bool,
    multiplier: f64,
}

impl GeocentricGridShift {
    /// The translation at a geocentric point (`get_grid_values`).
    fn translation(&self, point: Coord) -> Result<[f64; 3], TransformError> {
        let geodetic = self.cartesian.inverse(point)?;
        let place = [geodetic.x, geodetic.y];
        self.grids.retry_after_change(|| {
            let found = match self.grids.find(place[0], place[1]) {
                Ok(Some(found)) => found,
                Ok(None) => return Ok(Err(TransformError::OutsideGrid)),
                Err(error) => return Ok(Err(error.into())),
            };
            let Some(values) = found.grid.values() else {
                return Ok(Ok([0.0; 3]));
            };
            let count = values.sample_count();
            if count < 3 {
                return Ok(Err(TransformError::UnusableGrid));
            }
            let mut samples = [0, 1, 2];
            for sample in 0..count {
                match values.description(sample) {
                    "x_translation" => samples[0] = sample,
                    "y_translation" => samples[1] = sample,
                    "z_translation" => samples[2] = sample,
                    _ => {}
                }
            }
            let unit = values.unit(samples[0]);
            if !unit.is_empty() && unit != "metre" {
                return Ok(Err(TransformError::UnusableGrid));
            }
            let translation = found.grid.three_samples(place, samples);
            if found.grid.has_changed() {
                return Err(found);
            }
            Ok(translation.map(|values| values.map(|value| value * self.multiplier)))
        })
    }

    /// For a grid that is referenced where the point is.
    fn direct(&self, point: Coord, factor: f64) -> Result<Coord, TransformError> {
        let [dx, dy, dz] = self.translation(point)?;
        Ok(Coord {
            x: point.x + factor * dx,
            y: point.y + factor * dy,
            z: point.z + factor * dz,
            ..point
        })
    }

    /// For a grid that is referenced where the point goes to.
    fn iterative(&self, start: Coord, factor: f64) -> Result<Coord, TransformError> {
        let mut point = start;
        for _ in 0..MAX_ITERATIONS {
            let [mut dx, mut dy, mut dz] = self.translation(point)?;
            dx *= factor;
            dy *= factor;
            dz *= factor;
            let error_x = (point.x - start.x) - dx;
            let error_y = (point.y - start.y) - dy;
            let error_z = (point.z - start.z) - dz;
            let error = error_x * error_x + error_y * error_y + error_z * error_z;
            point.x = start.x + dx;
            point.y = start.y + dy;
            point.z = start.z + dz;
            if error < 1e-10 {
                break;
            }
        }
        Ok(point)
    }
}

impl Kernel for GeocentricGridShift {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        if self.is_referenced_by_input {
            self.direct(coord, 1.0)
        } else {
            self.iterative(coord, 1.0)
        }
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        if self.is_referenced_by_input {
            self.iterative(coord, -1.0)
        } else {
            self.direct(coord, -1.0)
        }
    }
}

pub(crate) fn create(
    parameters: &Parameters,
    frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let is_referenced_by_input = match parameters.text("grid_ref") {
        None | Some("input_crs") => true,
        Some("output_crs") => false,
        Some(text) => return Err(invalid_text("grid_ref", text)),
    };
    let names = required_grids(parameters)?;
    let shift = GeocentricGridShift {
        cartesian: Cartesian::new(&frame.ellipsoid),
        is_referenced_by_input,
        multiplier: parameters.number("multiplier").unwrap_or(1.0),
        grids: open_grids(names, resources)?,
    };
    Ok(Setup::new(shift, Units::Cartesian, Units::Cartesian))
}
