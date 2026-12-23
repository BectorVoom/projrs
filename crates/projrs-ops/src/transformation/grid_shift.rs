// Upstream: PROJ/src/transformations/hgridshift.cpp
// Upstream: PROJ/src/transformations/vgridshift.cpp
// Upstream: PROJ/src/param.cpp

//! `hgridshift` and `vgridshift`: shifts that a grid holds.

use std::time::{SystemTime, UNIX_EPOCH};

use projrs_core::{Coord, TransformError};
use projrs_grids::{GridError, GridKind, GridList, Horizontal, Vertical};

use crate::OperationError;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

/// Opens the grids of a `+grids` parameter, or leaves that to the first point.
pub(crate) fn open_grids<K: GridKind>(
    names: &str,
    resources: &dyn Resources,
) -> Result<GridList<K>, GridError> {
    let files = resources.grid_files();
    if resources.defers_grids() {
        Ok(GridList::deferred(files, names))
    } else {
        GridList::open(files, names)
    }
}

/// Limits a shift to coordinates from before an event such as an earthquake.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TimeLimit {
    /// `+t_final`, or 0.
    pub(crate) end: f64,
    /// `+t_epoch`, or 0.
    pub(crate) event: f64,
}

impl TimeLimit {
    pub(crate) fn read(parameters: &Parameters) -> Self {
        let end = if parameters.text("t_final") == Some("now") {
            current_year()
        } else {
            parameters.number("t_final").unwrap_or(0.0)
        };
        Self {
            end,
            event: parameters.number("t_epoch").unwrap_or(0.0),
        }
    }

    /// Whether the shift applies to a coordinate with this time.
    pub(crate) fn includes(self, time: f64) -> bool {
        // Without both values, there is no limit.
        self.end == 0.0 || self.event == 0.0 || time < self.event && self.end > self.event
    }
}

/// The current time as a decimal year. Upstream uses the local time, not UTC.
fn current_year() -> f64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let mut days = seconds / 86_400;
    let mut year = 1970;
    loop {
        let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = if is_leap { 366 } else { 365 };
        if days < length {
            return f64::from(year) + days as f64 / length as f64;
        }
        days -= length;
        year += 1;
    }
}

/// Shifts longitudes and latitudes by the values of a grid.
#[derive(Debug)]
pub struct HorizontalGridShift {
    grids: GridList<Horizontal>,
    limit: TimeLimit,
}

impl HorizontalGridShift {
    /// Creates the shift from a list of grid files.
    ///
    /// # Errors
    /// Returns an error if a required grid cannot be opened.
    pub fn new(names: &str, resources: &dyn Resources) -> Result<Self, OperationError> {
        Ok(Self {
            grids: open_grids(names, resources)?,
            limit: TimeLimit::default(),
        })
    }

    fn apply(&self, coord: Coord, is_forward: bool) -> Result<Coord, TransformError> {
        // Without any grid, the operation changes nothing.
        if !self.limit.includes(coord.t) || self.grids.is_empty()? {
            return Ok(coord);
        }
        let [x, y] = self.grids.apply([coord.x, coord.y], is_forward)?;
        Ok(Coord { x, y, ..coord })
    }
}

impl Kernel for HorizontalGridShift {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.apply(coord, true)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.apply(coord, false)
    }
}

/// Shifts heights by the values of a grid.
#[derive(Debug)]
pub struct VerticalGridShift {
    grids: GridList<Vertical>,
    limit: TimeLimit,
    multiplier: f64,
    /// Whether the file has millimetres under its old name and metres under the new
    /// one (the VERTCON grids).
    may_have_metres: bool,
}

impl VerticalGridShift {
    /// Creates the shift from a list of geoid models. The forward direction gives
    /// heights above the geoid.
    ///
    /// # Errors
    /// Returns an error if a required grid cannot be opened.
    pub fn from_geoid(names: &str, resources: &dyn Resources) -> Result<Self, OperationError> {
        Self::new(names, -1.0, resources)
    }

    /// Creates the shift from a list of grid files. The forward direction adds the
    /// value of the grid times `multiplier`.
    ///
    /// # Errors
    /// Returns an error if a required grid cannot be opened.
    pub fn new(
        names: &str,
        multiplier: f64,
        resources: &dyn Resources,
    ) -> Result<Self, OperationError> {
        const VERTCON: [&str; 3] = ["vertconw.gtx", "vertconc.gtx", "vertcone.gtx"];
        #[allow(clippy::float_cmp)]
        let is_from_millimetres = multiplier == 0.001;
        Ok(Self {
            grids: open_grids(names, resources)?,
            limit: TimeLimit::default(),
            multiplier,
            may_have_metres: is_from_millimetres && VERTCON.contains(&names),
        })
    }

    fn multiplier(&self) -> Result<f64, GridError> {
        if self.may_have_metres {
            let sets = self.grids.sets()?;
            let first = sets.first().and_then(|set| set.grids().first());
            if first.is_some_and(|grid| grid.name().contains(".tif")) {
                return Ok(1.0);
            }
        }
        Ok(self.multiplier)
    }

    fn value_at(&self, coord: Coord) -> Result<f64, TransformError> {
        if !self.limit.includes(coord.t) || self.grids.is_empty()? {
            return Ok(0.0);
        }
        self.grids.value_at([coord.x, coord.y], self.multiplier()?)
    }
}

impl Kernel for VerticalGridShift {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let z = coord.z + self.value_at(coord)?;
        Ok(Coord { z, ..coord })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let z = coord.z - self.value_at(coord)?;
        Ok(Coord { z, ..coord })
    }
}

pub(crate) fn create_horizontal(
    parameters: &Parameters,
    _frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let names = required_grids(parameters)?;
    let shift = HorizontalGridShift {
        limit: TimeLimit::read(parameters),
        ..HorizontalGridShift::new(names, resources)?
    };
    Ok(Setup::new(shift, Units::Radians, Units::Radians))
}

pub(crate) fn create_vertical(
    parameters: &Parameters,
    _frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let names = required_grids(parameters)?;
    let multiplier = parameters.number("multiplier").unwrap_or(-1.0);
    let shift = VerticalGridShift {
        limit: TimeLimit::read(parameters),
        ..VerticalGridShift::new(names, multiplier, resources)?
    };
    Ok(Setup::new(shift, Units::Radians, Units::Radians))
}

/// The value of `+grids`.
pub(crate) fn required_grids(parameters: &Parameters) -> Result<&str, OperationError> {
    parameters
        .text("grids")
        .ok_or(OperationError::MissingParameter { parameter: "grids" })
}
