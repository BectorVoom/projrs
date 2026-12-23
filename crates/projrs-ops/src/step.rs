// Upstream: PROJ/src/fwd.cpp
// Upstream: PROJ/src/inv.cpp
// Upstream: PROJ/src/internal.cpp
// Upstream: PROJ/src/conversions/geoc.cpp

//! One operation with the changes to its input and output that all share:
//! units, offsets, the central meridian, and datum shifts.

use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::float_math::{atan, tan};
use projrs_core::{Coord, IoUnits, TransformError};

use crate::OperationError;
use crate::conversion::Cartesian;
use projrs_core::normalize_longitude;

use crate::frame::Frame;
use crate::pipeline::{Mask, Stacks};

/// How far a latitude may exceed 90° through rounding, in radians.
const LATITUDE_TOLERANCE: f64 = 1e-12;

/// Largest accepted longitude, in radians.
const MAX_LONGITUDE: f64 = 10.0;

/// The mathematical part of an operation.
///
/// An operation on the plane keeps `z` and `t`, and one in space keeps `t`.
pub trait Kernel: Send + Sync + std::fmt::Debug {
    /// Calculates the forward direction.
    ///
    /// # Errors
    /// Returns an error if the point cannot be transformed.
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError>;

    /// Calculates the inverse direction.
    ///
    /// # Errors
    /// Returns [`TransformError::NoInverse`] if there is no inverse, or another
    /// error if the point cannot be transformed.
    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError>;

    /// Whether [`Kernel::inverse`] is available.
    fn has_inverse(&self) -> bool {
        true
    }

    /// Whether [`Kernel::forward`] is available.
    fn has_forward(&self) -> bool {
        true
    }
}

/// Units of the input or output of a [`Kernel`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Units {
    /// The kernel does not depend on units.
    Any,
    /// Longitude and latitude in radians.
    Radians,
    /// Longitude and latitude in degrees.
    Degrees,
    /// Projected coordinates relative to the semi-major axis (`CLASSIC`).
    Relative,
    /// Projected coordinates in metres.
    Projected,
    /// Geocentric coordinates in metres.
    Cartesian,
}

impl From<Units> for IoUnits {
    fn from(units: Units) -> Self {
        match units {
            Units::Any => Self::Any,
            Units::Radians => Self::Radians,
            Units::Degrees => Self::Degrees,
            Units::Relative | Units::Projected => Self::Projected,
            Units::Cartesian => Self::Cartesian,
        }
    }
}

/// What a step does.
#[derive(Debug)]
pub enum Action {
    /// Calculates new coordinates.
    Calculate(Box<dyn Kernel>),
    /// Saves components on the stacks of the pipeline.
    Push(Mask),
    /// Takes components from the stacks of the pipeline.
    Pop(Mask),
}

/// What the constructor of an operation returns.
#[derive(Debug)]
pub struct Setup {
    /// What the step does.
    pub action: Action,
    /// Units that the action reads in the forward direction.
    pub input: Units,
    /// Units that the action writes in the forward direction.
    pub output: Units,
    /// The input gets no checks, offsets, or datum shift.
    pub skips_preparation: bool,
    /// The output gets no offsets, units, or datum shift.
    pub skips_finish: bool,
    /// The output is converted to geocentric coordinates (`geocent`).
    pub is_geocentric: bool,
}

impl Setup {
    /// Creates a setup that uses all shared changes.
    #[must_use]
    pub fn new(kernel: impl Kernel + 'static, input: Units, output: Units) -> Self {
        Self::with_action(Action::Calculate(Box::new(kernel)), input, output)
    }

    /// Creates a setup for any action.
    pub(crate) const fn with_action(action: Action, input: Units, output: Units) -> Self {
        Self {
            action,
            input,
            output,
            skips_preparation: false,
            skips_finish: false,
            is_geocentric: false,
        }
    }

    /// Leaves out all shared changes.
    #[must_use]
    pub fn without_shared_changes(mut self) -> Self {
        self.skips_preparation = true;
        self.skips_finish = true;
        self
    }
}

/// The changes for old parameters such as `+axis` and `+towgs84`.
#[derive(Debug, Default)]
pub(crate) struct Extras {
    /// Changes the order of the output axes.
    pub(crate) axis_swap: Option<Box<dyn Kernel>>,
    /// The datum shift to WGS 84.
    pub(crate) datum_shift: Option<DatumShift>,
    /// The datum shift of `+nadgrids`. It replaces `datum_shift`.
    pub(crate) grid_shift: Option<Box<dyn Kernel>>,
    /// The shift of the height of `+geoidgrids`.
    pub(crate) geoid_shift: Option<Box<dyn Kernel>>,
    /// Converts between geographic and geocentric coordinates (`geocent`).
    pub(crate) geocentric: Option<Cartesian>,
}

/// A datum shift through geocentric coordinates.
#[derive(Debug)]
pub(crate) struct DatumShift {
    pub(crate) local: Cartesian,
    /// `None` leaves out this conversion.
    pub(crate) wgs84: Option<Cartesian>,
    /// `None` if only the ellipsoid changes.
    pub(crate) helmert: Option<Box<dyn Kernel>>,
}

impl DatumShift {
    fn leave_wgs84(&self, coord: Coord) -> Result<Coord, TransformError> {
        let mut coord = match &self.wgs84 {
            Some(wgs84) => run(wgs84, true, coord)?,
            None => coord,
        };
        if let Some(helmert) = &self.helmert {
            coord = run(helmert.as_ref(), false, coord)?;
        }
        run(&self.local, false, coord)
    }

    fn enter_wgs84(&self, coord: Coord) -> Result<Coord, TransformError> {
        let mut coord = run(&self.local, true, coord)?;
        if let Some(helmert) = &self.helmert {
            coord = run(helmert.as_ref(), true, coord)?;
        }
        match &self.wgs84 {
            Some(wgs84) => run(wgs84, false, coord),
            None => Ok(coord),
        }
    }
}

/// Runs a kernel without the shared changes, as `proj_trans` does.
fn run(kernel: &dyn Kernel, is_forward: bool, coord: Coord) -> Result<Coord, TransformError> {
    if coord.has_nan() {
        return Ok(Coord::NAN);
    }
    let result = if is_forward {
        kernel.forward(coord)?
    } else {
        kernel.inverse(coord)?
    };
    finite_x(result)
}

/// An infinite `x` marks a failed point.
fn finite_x(coord: Coord) -> Result<Coord, TransformError> {
    if coord.x == f64::INFINITY {
        Err(TransformError::OutsideDomain)
    } else {
        Ok(coord)
    }
}

/// A complete operation: an action in its frame.
#[derive(Debug)]
pub(crate) struct Step {
    pub(crate) name: &'static str,
    pub(crate) frame: Frame,
    pub(crate) setup: Setup,
    pub(crate) extras: Extras,
}

impl Step {
    pub(crate) fn has_direction(&self, is_forward: bool) -> bool {
        match &self.setup.action {
            Action::Calculate(kernel) if is_forward => kernel.has_forward(),
            Action::Calculate(kernel) => kernel.has_inverse(),
            Action::Push(_) | Action::Pop(_) => true,
        }
    }

    /// Fails if a direction does not exist.
    pub(crate) fn require_direction(&self, is_forward: bool) -> Result<(), OperationError> {
        if self.has_direction(is_forward) {
            Ok(())
        } else if is_forward {
            Err(OperationError::InvalidDefinition {
                problem: "a step has no forward direction",
            })
        } else {
            Err(OperationError::NoInverse { name: self.name })
        }
    }

    /// Transforms a point (`pj_fwd4d` and `pj_inv4d`).
    pub(crate) fn transform(
        &self,
        is_forward: bool,
        coord: Coord,
        stacks: &mut Stacks,
    ) -> Result<Coord, TransformError> {
        if !self.has_direction(is_forward) {
            return Err(TransformError::NoInverse);
        }
        let (skips_first, skips_last) = (self.setup.skips_preparation, self.setup.skips_finish);
        let mut coord = coord;
        if !skips_first {
            coord = if is_forward {
                self.prepare_forward(coord)?
            } else {
                self.prepare_inverse(coord)?
            };
        }
        coord = finite_x(self.act(is_forward, finite_x(coord)?, stacks)?)?;
        if !skips_last {
            coord = if is_forward {
                self.finish_forward(coord)?
            } else {
                self.finish_inverse(coord)?
            };
        }
        Ok(coord)
    }

    fn act(
        &self,
        is_forward: bool,
        coord: Coord,
        stacks: &mut Stacks,
    ) -> Result<Coord, TransformError> {
        match &self.setup.action {
            Action::Calculate(kernel) if is_forward => kernel.forward(coord),
            Action::Calculate(kernel) => kernel.inverse(coord),
            Action::Push(mask) if is_forward => Ok(stacks.push(*mask, coord)),
            Action::Pop(mask) if !is_forward => Ok(stacks.push(*mask, coord)),
            Action::Push(mask) | Action::Pop(mask) => Ok(stacks.pop(*mask, coord)),
        }
    }

    fn prepare_forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        if self.setup.input != Units::Radians {
            if [coord.x, coord.y, coord.z].contains(&f64::INFINITY) {
                return Err(TransformError::InvalidCoordinate);
            }
            if self.setup.input == Units::Cartesian
                && let Some(shift) = &self.extras.datum_shift
                && let Some(helmert) = &shift.helmert
            {
                return run(helmert.as_ref(), false, coord);
            }
            return Ok(coord);
        }
        let frame = &self.frame;
        let mut coord = Coord {
            y: checked_latitude(coord.y)?,
            ..coord
        };
        if coord.x.abs() > PI {
            if coord.x.abs() > MAX_LONGITUDE {
                return Err(TransformError::InvalidCoordinate);
            }
            coord.x = self.in_range(coord.x);
        }
        if coord.z == f64::INFINITY {
            return Err(TransformError::InvalidCoordinate);
        }
        if frame.has_geocentric_latitude {
            let factor = 1.0 / frame.ellipsoid.one_minus_eccentricity_squared();
            coord.y = scaled_latitude(coord.y, factor);
        }
        if let Some(shift) = &self.extras.grid_shift {
            coord = run(shift.as_ref(), false, coord)?;
        } else if let Some(shift) = &self.extras.datum_shift {
            coord = shift.leave_wgs84(coord)?;
        }
        if let Some(shift) = &self.extras.geoid_shift {
            coord = run(shift.as_ref(), true, coord)?;
        }
        coord.x = self.in_range((coord.x - frame.prime_meridian) - frame.central_meridian);
        Ok(coord)
    }

    fn finish_forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let frame = &self.frame;
        let per_metre = 1.0 / frame.to_metre;
        let vertical_per_metre = 1.0 / frame.vertical_to_metre;
        let mut coord = coord;
        match self.setup.output {
            Units::Cartesian => {
                if let Some(geocentric) = &self.extras.geocentric {
                    coord = run(geocentric, true, coord)?;
                }
                coord.x *= per_metre;
                coord.y *= per_metre;
                coord.z *= per_metre;
            }
            Units::Relative | Units::Projected => {
                if self.setup.output == Units::Relative {
                    coord.x *= frame.ellipsoid.semi_major();
                    coord.y *= frame.ellipsoid.semi_major();
                }
                coord.x = per_metre * (coord.x + frame.false_easting);
                coord.y = per_metre * (coord.y + frame.false_northing);
                coord.z = vertical_per_metre * (coord.z + frame.height_offset);
            }
            Units::Radians => {
                coord.z = vertical_per_metre * (coord.z + frame.height_offset);
                if let Some(center) = frame.longitude_center {
                    coord.x = center + normalize_longitude(coord.x - center);
                }
            }
            Units::Any | Units::Degrees => {}
        }
        match &self.extras.axis_swap {
            Some(swap) => run(swap.as_ref(), true, coord),
            None => Ok(coord),
        }
    }

    fn prepare_inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        if [coord.x, coord.y, coord.z].contains(&f64::INFINITY) {
            return Err(TransformError::OutsideDomain);
        }
        let frame = &self.frame;
        let mut coord = coord;
        // A datum shift needs a time, and upstream takes 0 here, not the epoch.
        if coord.t == f64::INFINITY
            && let Some(shift) = &self.extras.datum_shift
            && shift.helmert.is_some()
        {
            coord.t = 0.0;
        }
        if let Some(swap) = &self.extras.axis_swap {
            coord = run(swap.as_ref(), false, coord)?;
        }
        match self.setup.output {
            Units::Cartesian => {
                coord.x *= frame.to_metre;
                coord.y *= frame.to_metre;
                coord.z *= frame.to_metre;
                if let Some(geocentric) = &self.extras.geocentric {
                    coord = run(geocentric, false, coord)?;
                }
            }
            Units::Relative | Units::Projected => {
                coord.x = frame.to_metre * coord.x - frame.false_easting;
                coord.y = frame.to_metre * coord.y - frame.false_northing;
                coord.z = frame.vertical_to_metre * coord.z - frame.height_offset;
                if self.setup.output == Units::Relative {
                    // Multiply by the reciprocal, as upstream does, to keep its
                    // rounding.
                    let per_axis = 1.0 / frame.ellipsoid.semi_major();
                    coord.x *= per_axis;
                    coord.y *= per_axis;
                }
            }
            Units::Radians => {
                coord.z = frame.vertical_to_metre * coord.z - frame.height_offset;
            }
            Units::Any | Units::Degrees => {}
        }
        Ok(coord)
    }

    fn finish_inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        if self.setup.input != Units::Radians {
            return Ok(coord);
        }
        let frame = &self.frame;
        let mut coord = coord;
        coord.x = self.in_range(coord.x + frame.prime_meridian + frame.central_meridian);
        if let Some(shift) = &self.extras.geoid_shift {
            coord = run(shift.as_ref(), false, coord)?;
        }
        if let Some(shift) = &self.extras.grid_shift {
            coord = run(shift.as_ref(), true, coord)?;
        } else if let Some(shift) = &self.extras.datum_shift {
            coord = shift.enter_wgs84(coord)?;
        }
        if frame.has_geocentric_latitude {
            let factor = frame.ellipsoid.one_minus_eccentricity_squared();
            coord.y = scaled_latitude(coord.y, factor);
        }
        Ok(coord)
    }

    fn in_range(&self, longitude: f64) -> f64 {
        if self.frame.keeps_longitude_range {
            longitude
        } else {
            normalize_longitude(longitude)
        }
    }
}

/// Changes between geographic and geocentric latitude
/// (`pj_geocentric_latitude`). Close to a pole, both are the same.
pub(crate) fn scaled_latitude(latitude: f64, factor: f64) -> f64 {
    let limit = FRAC_PI_2 - 1e-9;
    if latitude > limit || latitude < -limit {
        latitude
    } else {
        atan(factor * tan(latitude))
    }
}

fn checked_latitude(latitude: f64) -> Result<f64, TransformError> {
    if latitude.abs() - FRAC_PI_2 > LATITUDE_TOLERANCE {
        Err(TransformError::InvalidCoordinate)
    } else if latitude.abs() > FRAC_PI_2 {
        Ok(FRAC_PI_2.copysign(latitude))
    } else {
        Ok(latitude)
    }
}
