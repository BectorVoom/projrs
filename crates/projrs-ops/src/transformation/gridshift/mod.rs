// Upstream: PROJ/src/transformations/gridshift.cpp
// Upstream: PROJ/src/grids.cpp

//! `gridshift`: offsets of positions and heights that generic grids hold.

mod interpolation;
mod types;

use std::sync::{Arc, OnceLock};

use projrs_core::{Coord, TransformError, normalize_longitude};
use projrs_grids::{FoundGrid, Generic, Grid, GridList, GridSet};

use crate::OperationError;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Kernel, Setup, Units};
use crate::transformation::grid_shift::{open_grids, required_grids};
use interpolation::{Interpolation, Shifted, interpolate};
use types::{GridType, GridTypes};

/// The inverse stops after this many steps.
const MAX_ITERATIONS: usize = 10;

/// The inverse stops when a step is smaller.
const PRECISION: f64 = 1e-12;

/// Margin for the choice of the turn of a longitude, in cells.
const EDGE_TOLERANCE: f64 = 1e-5;

/// `Err` holds a grid whose file has changed.
type Attempt<T> = Result<Result<T, TransformError>, FoundGrid<Generic>>;

/// Shifts coordinates by the offsets of one or two kinds of grids.
#[derive(Debug)]
struct GridShift {
    grids: GridList<Generic>,
    /// Filled when the operation is created, or for the first point.
    types: OnceLock<Result<GridTypes, TransformError>>,
    settings: Settings,
}

/// What the parameters say about the use of the grids.
#[derive(Clone, Copy, Debug)]
struct Settings {
    /// `+interpolation`. Without it, each grid says what it needs.
    interpolation: Option<Interpolation>,
    /// `+no_z_transform`.
    skips_height: bool,
}

/// One application of the grids of a type.
#[derive(Clone, Copy)]
struct Pass {
    kind: GridType,
    is_vertical_only: bool,
    is_forward: bool,
}

impl GridShift {
    fn types(&self) -> Result<GridTypes, TransformError> {
        *self.types.get_or_init(|| {
            let sets = self.grids.sets()?;
            GridTypes::read(&sets).map_err(TransformError::from)
        })
    }

    fn find(
        &self,
        kind: GridType,
        coord: Coord,
    ) -> Result<Option<FoundGrid<Generic>>, TransformError> {
        let found = self
            .grids
            .find_in(|set| grid_of_type(set, kind, coord.x, coord.y))?;
        Ok(found)
    }

    /// The pass with the positions, or with the only kind of grid. Also returns
    /// whether a grid with all offsets was used.
    fn main_pass(
        &self,
        types: &GridTypes,
        coord: Coord,
        is_forward: bool,
    ) -> Attempt<(Coord, bool)> {
        let mut pass = Pass {
            kind: types.main,
            is_vertical_only: !types.shifts_positions(),
            is_forward,
        };
        let is_geographic_3d = types.main == GridType::Geographic3d;
        let mut found = match self.find(pass.kind, coord) {
            Ok(found) => found,
            Err(error) => return Ok(Err(error)),
        };
        let has_all_offsets = is_geographic_3d && found.is_some();
        // Places without a grid of all offsets can have one for the positions.
        // Upstream also keeps this type for all later points.
        if found.is_none() && is_geographic_3d && types.has_horizontal {
            pass.kind = GridType::Horizontal;
            found = match self.find(pass.kind, coord) {
                Ok(found) => found,
                Err(error) => return Ok(Err(error)),
            };
        }
        let Some(found) = found else {
            return Ok(Err(TransformError::OutsideGrid));
        };
        if found.grid.is_null() {
            return Ok(Ok((coord, has_all_offsets)));
        }
        let shifted = self.apply_grid(found, pass, coord)?;
        Ok(shifted.map(|shifted| (shifted, has_all_offsets)))
    }

    /// The pass with the heights, if they are in grids of their own.
    fn height_pass(&self, kind: GridType, coord: Coord, is_forward: bool) -> Attempt<Coord> {
        let pass = Pass {
            kind,
            is_vertical_only: true,
            is_forward,
        };
        match self.find(kind, coord) {
            Ok(Some(found)) if found.grid.is_null() => Ok(Ok(coord)),
            Ok(Some(found)) => self.apply_grid(found, pass, coord),
            Ok(None) => Ok(Err(TransformError::OutsideGrid)),
            Err(error) => Ok(Err(error)),
        }
    }

    /// Applies the offsets of a grid (`grid_apply_internal`).
    fn apply_grid(
        &self,
        mut found: FoundGrid<Generic>,
        pass: Pass,
        coord: Coord,
    ) -> Attempt<Coord> {
        let mut normalized = normalize_to(&found.grid, coord);
        let first = interpolate(&found.grid, pass.kind, self.settings, normalized);
        if found.grid.has_changed() {
            return Err(found);
        }
        let Shifted {
            mut shift,
            is_biquadratic,
        } = match first {
            Ok(Some(shifted)) => shifted,
            Ok(None) => return Ok(Err(TransformError::OutsideGrid)),
            Err(error) => return Ok(Err(error)),
        };
        if pass.is_forward {
            return Ok(Ok(Coord {
                x: coord.x + shift[0],
                y: coord.y + shift[1],
                z: coord.z + shift[2],
                ..coord
            }));
        }
        if pass.is_vertical_only {
            let z = coord.z - shift[2];
            return Ok(Ok(Coord { z, ..coord }));
        }
        let mut guess = [normalized[0] - shift[0], normalized[1] - shift[1]];
        // NOAA's tools do not iterate, and with biquadratic interpolation the
        // iteration can fail where the window of nodes changes.
        if !is_biquadratic {
            let mut left = MAX_ITERATIONS;
            loop {
                let next = interpolate(&found.grid, pass.kind, self.settings, guess);
                if found.grid.has_changed() {
                    return Err(found);
                }
                let is_done = match next {
                    Err(error) => return Ok(Err(error)),
                    Ok(Some(next)) => {
                        shift = next.shift;
                        let difference = [
                            guess[0] + shift[0] - normalized[0],
                            guess[1] + shift[1] - normalized[1],
                        ];
                        guess[0] -= difference[0];
                        guess[1] -= difference[1];
                        let squared = difference[0] * difference[0] + difference[1] * difference[1];
                        // NaN also ends the loop.
                        !matches!(
                            squared.partial_cmp(&(PRECISION * PRECISION)),
                            Some(std::cmp::Ordering::Greater)
                        )
                    }
                    Ok(None) => {
                        // The guess is outside this grid, but another one may
                        // cover it.
                        let guessed = Coord {
                            x: guess[0],
                            y: guess[1],
                            ..coord
                        };
                        let other = match self.find(pass.kind, guessed) {
                            Ok(other) => other,
                            Err(error) => return Ok(Err(error)),
                        };
                        let Some(other) = other.filter(|other| {
                            !other.grid.is_null() && !Arc::ptr_eq(&other.grid, &found.grid)
                        }) else {
                            // At the edge of the grids, the last guess has to do,
                            // and the height stays.
                            shift[2] = 0.0;
                            break;
                        };
                        found = other;
                        normalized = normalize_to(&found.grid, coord);
                        false
                    }
                };
                left -= 1;
                // Upstream also fails if the last step was good enough.
                if left == 0 {
                    return Ok(Err(TransformError::GridNotConverged));
                }
                if is_done {
                    break;
                }
            }
        }
        let x = if found.grid.extent().is_geographic {
            normalize_longitude(guess[0])
        } else {
            guess[0]
        };
        Ok(Ok(Coord {
            x,
            y: guess[1],
            z: coord.z - shift[2],
            ..coord
        }))
    }

    fn apply(
        &self,
        types: &GridTypes,
        coord: Coord,
        is_forward: bool,
    ) -> Result<Coord, TransformError> {
        let (shifted, has_all_offsets) = self
            .grids
            .retry_after_change(|| self.main_pass(types, coord, is_forward))?;
        match types.auxiliary {
            Some(kind) if !has_all_offsets => self
                .grids
                .retry_after_change(|| self.height_pass(kind, shifted, is_forward)),
            _ => Ok(shifted),
        }
    }
}

/// The finest grid at a point in the first grid of a type that covers it.
fn grid_of_type(
    set: &GridSet<Generic>,
    kind: GridType,
    x: f64,
    y: f64,
) -> Option<&Arc<Grid<Generic>>> {
    let grid = set.grids().iter().find(|grid| {
        grid.is_null()
            || (GridType::of(grid) == Some(kind) && grid.extent().contains_point(x, y, 0.0))
    })?;
    Some(if grid.is_null() {
        grid
    } else {
        grid.finest_at(x, y)
    })
}

/// The position with the longitude in the turn of the grid (`normalizeX`).
fn normalize_to(grid: &Grid<Generic>, coord: Coord) -> [f64; 2] {
    let extent = grid.extent();
    let mut x = coord.x;
    if extent.is_geographic {
        let epsilon = (extent.step_x + extent.step_y) * EDGE_TOLERANCE;
        if x < extent.west - epsilon {
            x += std::f64::consts::TAU;
        } else if x > extent.east + epsilon {
            x -= std::f64::consts::TAU;
        }
    }
    [x, coord.y]
}

impl Kernel for GridShift {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let types = self.types()?;
        let mut shifted = self.apply(&types, coord, true)?;
        shifted.x += types.offset[0];
        shifted.y += types.offset[1];
        Ok(shifted)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let types = self.types()?;
        let mut coord = coord;
        coord.x -= types.offset[0];
        coord.y -= types.offset[1];
        self.apply(&types, coord, false)
    }
}

pub(crate) fn create(
    parameters: &Parameters,
    _frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let names = required_grids(parameters)?;
    let is_deferred = resources.defers_grids();
    let grids = open_grids(names, resources)?;
    let types = OnceLock::new();
    let mut is_projected = None;
    if !is_deferred {
        let read = GridTypes::read(&grids.sets()?)?;
        is_projected = Some(read.is_projected);
        // The lock is new, so this cannot fail.
        let _ = types.set(Ok(read));
    }
    let interpolation = match parameters.text("interpolation") {
        None => None,
        Some(text) => Some(
            Interpolation::from_name(text).ok_or_else(|| invalid_text("interpolation", text))?,
        ),
    };
    // `+coord_type` gives the units when the grids are not open yet.
    if let Some(coord_type) = parameters.text("coord_type") {
        let stated = match coord_type {
            "projected" => true,
            "geographic" => false,
            _ => return Err(WRONG_COORD_TYPE),
        };
        if is_projected.is_some_and(|known| known != stated) {
            return Err(WRONG_COORD_TYPE);
        }
        is_projected = Some(stated);
    }
    let units = match is_projected {
        Some(true) => Units::Projected,
        Some(false) => Units::Radians,
        None => Units::Any,
    };
    let shift = GridShift {
        grids,
        types,
        settings: Settings {
            interpolation,
            skips_height: parameters.has("no_z_transform"),
        },
    };
    Ok(Setup::new(shift, units, units))
}

/// Upstream reports a wrong `+coord_type` as a missing argument.
const WRONG_COORD_TYPE: OperationError = OperationError::MissingParameter {
    parameter: "coord_type",
};
