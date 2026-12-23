// Upstream: PROJ/src/projections/latlong.cpp
// Upstream: PROJ/src/conversions/noop.cpp
// Upstream: PROJ/src/conversions/set.cpp

//! Operations without a calculation of their own.

use projrs_core::device_program::Program;
use projrs_core::{Coord, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, NoProgram, Setup, Units};

/// Keeps the coordinate (`noop`, `longlat`).
#[derive(Clone, Copy, Debug)]
struct Unchanged;

impl Kernel for Unchanged {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(coord)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(coord)
    }

    fn write_program(&self, _: bool, _: &mut Program) -> Result<(), NoProgram> {
        Ok(())
    }
}

/// Replaces components with fixed values, in both directions (`set`).
#[derive(Clone, Copy, Debug)]
struct Replace([Option<f64>; 4]);

impl Kernel for Replace {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let [x, y, z, t] = self.0;
        Ok(Coord {
            x: x.unwrap_or(coord.x),
            y: y.unwrap_or(coord.y),
            z: z.unwrap_or(coord.z),
            t: t.unwrap_or(coord.t),
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.forward(coord)
    }
}

pub(super) fn create_longlat(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    frame.false_easting = 0.0;
    frame.false_northing = 0.0;
    Ok(Setup::new(Unchanged, Units::Radians, Units::Radians))
}

pub(super) fn create_noop(_: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    Ok(Setup::new(Unchanged, Units::Any, Units::Any))
}

pub(super) fn create_set(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let values = ["v_1", "v_2", "v_3", "v_4"].map(|key| parameters.number(key));
    Ok(Setup::new(Replace(values), Units::Any, Units::Any))
}
