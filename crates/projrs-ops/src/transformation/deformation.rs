// Upstream: PROJ/src/transformations/deformation.cpp
// Upstream: PROJ/src/grids.cpp

//! `deformation`: movement of geocentric points with velocities from grids.

use std::sync::Arc;

use projrs_core::float_math::{cos, hypot, sin};
use projrs_core::{Coord, TransformError};
use projrs_grids::{Generic, GridList, Horizontal, Vertical};

use crate::OperationError;
use crate::conversion::Cartesian;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

/// The inverse stops when a step is smaller, in metres.
const PRECISION: f64 = 1e-8;

/// The inverse stops after this many steps.
const MAX_ITERATIONS: usize = 10;

/// Where the velocities are, in millimetres per year.
#[derive(Debug)]
enum Model {
    /// `+grids`: east, north, and up in one grid.
    Combined(GridList<Generic>),
    /// `+xy_grids` and `+z_grids`.
    Separate {
        horizontal: GridList<Horizontal>,
        vertical: GridList<Vertical>,
    },
}

/// The time over which the velocities act.
#[derive(Clone, Copy, Debug)]
enum Span {
    /// `+dt`, in years.
    Fixed(f64),
    /// From `+t_epoch` to the time of the point.
    Since(f64),
}

#[derive(Debug)]
struct Deformation {
    model: Model,
    cartesian: Cartesian,
    span: Span,
}

impl Deformation {
    /// East, north, and up at a position, in metres per year.
    fn velocity(&self, place: [f64; 2]) -> Result<[f64; 3], TransformError> {
        match &self.model {
            Model::Combined(grids) => combined_velocity(grids, place),
            Model::Separate {
                horizontal,
                vertical,
            } => {
                let positions = horizontal.shift_at(place);
                // Upstream reads the heights even if the positions failed, and
                // reports the last failure.
                let up = vertical.value_at(place, 1.0)?;
                let [east, north] = positions?;
                Ok([east / 1000.0, north / 1000.0, up / 1000.0])
            }
        }
    }

    /// The velocity at a geocentric point, as a geocentric vector
    /// (`pj_deformation_get_grid_shift`).
    fn shift(&self, point: Coord) -> Result<[f64; 3], TransformError> {
        let geodetic = self.cartesian.inverse(point)?;
        let [east, north, up] = self.velocity([geodetic.x, geodetic.y])?;
        let sp = sin(geodetic.y);
        let cp = cos(geodetic.y);
        let sl = sin(geodetic.x);
        let cl = cos(geodetic.x);
        Ok([
            -sp * cl * north - sl * east + cp * cl * up,
            -sp * sl * north + cl * east + cp * sl * up,
            cp * north + sp * up,
        ])
    }

    fn duration(&self, coord: Coord) -> Result<f64, TransformError> {
        match self.span {
            Span::Fixed(years) => Ok(years),
            Span::Since(_) if coord.t == f64::INFINITY => Err(TransformError::MissingTime),
            Span::Since(epoch) => Ok(coord.t - epoch),
        }
    }
}

/// The velocity from a grid with all three components.
fn combined_velocity(
    grids: &GridList<Generic>,
    place: [f64; 2],
) -> Result<[f64; 3], TransformError> {
    grids.retry_after_change(|| {
        let found = match grids.find(place[0], place[1]) {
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
                "east_velocity" => samples[0] = sample,
                "north_velocity" => samples[1] = sample,
                "up_velocity" => samples[2] = sample,
                _ => {}
            }
        }
        let unit = values.unit(samples[0]);
        if !unit.is_empty() && unit != "millimetres per year" {
            return Ok(Err(TransformError::UnusableGrid));
        }
        let velocity = found.grid.three_samples(place, samples);
        if found.grid.has_changed() {
            return Err(found);
        }
        Ok(velocity.map(|values| values.map(|value| value / 1000.0)))
    })
}

impl Kernel for Deformation {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let dt = self.duration(coord)?;
        let [dx, dy, dz] = self.shift(coord)?;
        Ok(Coord {
            x: coord.x + dt * dx,
            y: coord.y + dt * dy,
            z: coord.z + dt * dz,
            ..coord
        })
    }

    /// Upstream adds the difference in each step where it should take it away, and
    /// starts with the wrong sign for z. The results are kept.
    fn inverse(&self, input: Coord) -> Result<Coord, TransformError> {
        let dt = self.duration(input)?;
        let mut delta = self.shift(input)?;
        // The height change is that at the input.
        let z0 = delta[2];
        let mut out = Coord {
            x: input.x - dt * delta[0],
            y: input.y - dt * delta[1],
            z: input.z + dt * delta[2],
            ..input
        };
        for _ in 0..MAX_ITERATIONS {
            delta = match self.shift(out) {
                Ok(delta) => delta,
                // With one grid for all, upstream stops here and keeps the result.
                Err(TransformError::OutsideGrid) if matches!(self.model, Model::Combined(_)) => {
                    break;
                }
                Err(error) => return Err(error),
            };
            let dif_x = out.x + dt * delta[0] - input.x;
            let dif_y = out.y + dt * delta[1] - input.y;
            let dif_z = out.z - dt * delta[2] - input.z;
            out.x += dif_x;
            out.y += dif_y;
            out.z += dif_z;
            // NaN also ends the loop.
            if !matches!(
                hypot(dif_x, dif_y).partial_cmp(&PRECISION),
                Some(std::cmp::Ordering::Greater)
            ) {
                break;
            }
        }
        out.z = input.z - dt * z0;
        Ok(out)
    }
}

/// The grids. They are opened here even if other operations wait for the first
/// point, as upstream does.
fn open_model(parameters: &Parameters, resources: &dyn Resources) -> Result<Model, OperationError> {
    let missing = |parameter| OperationError::MissingParameter { parameter };
    let files = resources.grid_files();
    if let Some(names) = parameters.text("grids") {
        return Ok(Model::Combined(GridList::open(files, names)?));
    }
    let (horizontal, vertical) = match (parameters.text("xy_grids"), parameters.text("z_grids")) {
        (Some(horizontal), Some(vertical)) => (horizontal, vertical),
        (Some(_), None) => return Err(missing("z_grids")),
        (None, Some(_)) => return Err(missing("xy_grids")),
        (None, None) => return Err(missing("grids")),
    };
    Ok(Model::Separate {
        horizontal: GridList::open(Arc::clone(&files), horizontal)?,
        vertical: GridList::open(files, vertical)?,
    })
}

pub(crate) fn create(
    parameters: &Parameters,
    frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let model = open_model(parameters, resources)?;
    // Upstream takes an infinite value as not given.
    let given = |key| {
        let value = parameters.number(key);
        value.filter(|value| *value != f64::INFINITY)
    };
    let dt = given("dt");
    if parameters.has("t_obs") {
        // Deprecated in favour of `+dt`.
        return Err(OperationError::MissingParameter { parameter: "dt" });
    }
    let span = match (dt, given("t_epoch")) {
        (Some(years), None) => Span::Fixed(years),
        (None, Some(epoch)) => Span::Since(epoch),
        (None, None) => {
            return Err(OperationError::MissingParameter {
                parameter: "t_epoch",
            });
        }
        (Some(_), Some(_)) => {
            return Err(OperationError::ExclusiveParameters {
                first: "dt",
                second: "t_epoch",
            });
        }
    };
    let deformation = Deformation {
        model,
        cartesian: Cartesian::new(&frame.ellipsoid),
        span,
    };
    Ok(Setup::new(deformation, Units::Cartesian, Units::Cartesian))
}
