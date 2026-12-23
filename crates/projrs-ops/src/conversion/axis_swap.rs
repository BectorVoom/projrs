// Upstream: PROJ/src/conversions/axisswap.cpp

//! Changes of the order and direction of axes.

use projrs_core::device_program::{OpCode, Program};
use projrs_core::number_format::leading_integer;
use projrs_core::{Coord, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Kernel, NoProgram, Setup, Units};

/// The source of an output axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Source {
    /// Index of the input component.
    index: usize,
    is_negative: bool,
}

/// Changes the order and the signs of the components (`axisswap`).
///
/// Components without a place in the order stay as they are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AxisSwap([Source; 4]);

impl AxisSwap {
    /// Reads an order such as `2,-1`: the numbers of the input axes, with a `-`
    /// for the opposite direction.
    ///
    /// # Errors
    /// Returns an error if the order is not a permutation of its first axes.
    pub fn from_order(order: &str) -> Result<Self, OperationError> {
        let error = || invalid_text("order", order);
        if !order.bytes().all(|byte| b"1234-,".contains(&byte)) {
            return Err(error());
        }
        let mut sources = Vec::with_capacity(4);
        let list = order.strip_suffix(',').unwrap_or(order);
        for axis in list.split(',').take(4) {
            let axis = leading_integer(axis).ok_or_else(error)?;
            let index = usize::try_from(axis.unsigned_abs()).map_err(|_| error())?;
            sources.push(Source {
                index: index.checked_sub(1).ok_or_else(error)?,
                is_negative: axis < 0,
            });
        }
        Self::from_sources(&sources).ok_or_else(error)
    }

    /// Reads directions such as `neu`: `e` or `w`, `n` or `s`, `u` or `d`.
    ///
    /// # Errors
    /// Returns an error if a direction is unknown or an axis comes twice.
    pub fn from_directions(directions: &str) -> Result<Self, OperationError> {
        let sources: Option<Vec<_>> = directions
            .bytes()
            .map(|letter| {
                let position = b"ewnsud".iter().position(|known| *known == letter)?;
                Some(Source {
                    index: position / 2,
                    is_negative: position % 2 == 1,
                })
            })
            .collect();
        sources
            .filter(|sources| sources.len() == 3)
            .and_then(|sources| Self::from_sources(&sources))
            .ok_or_else(|| invalid_text("axis", directions))
    }

    /// Completes a list of two to four sources that use only the first axes.
    fn from_sources(given: &[Source]) -> Option<Self> {
        let is_complete = (0..given.len()).all(|index| given.iter().any(|s| s.index == index));
        if !(2..=4).contains(&given.len()) || !is_complete {
            return None;
        }
        let mut sources = [0, 1, 2, 3].map(|index| Source {
            index,
            is_negative: false,
        });
        for (source, given) in sources.iter_mut().zip(given) {
            *source = *given;
        }
        Some(Self(sources))
    }
}

impl Kernel for AxisSwap {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let input = [coord.x, coord.y, coord.z, coord.t];
        let [x, y, z, t] = self.0.map(|source| {
            let value = input.get(source.index).copied().unwrap_or(f64::INFINITY);
            if source.is_negative { -value } else { value }
        });
        Ok(Coord { x, y, z, t })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let mut output = [f64::INFINITY; 4];
        for (source, value) in self.0.iter().zip([coord.x, coord.y, coord.z, coord.t]) {
            if let Some(target) = output.get_mut(source.index) {
                *target = if source.is_negative { -value } else { value };
            }
        }
        let [x, y, z, t] = output;
        Ok(Coord { x, y, z, t })
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        let mut sources = [0; 4];
        for (number, (target, source)) in (1i8..).zip(self.0.iter().enumerate()) {
            let sign = if source.is_negative { -1 } else { 1 };
            // The inverse takes each value back to where it came from.
            let (place, axis) = if is_forward {
                (target, i8::try_from(source.index + 1).unwrap_or(i8::MAX))
            } else {
                (source.index, number)
            };
            let entry = sources.get_mut(place).ok_or_else(NoProgram::default)?;
            *entry = sign * axis;
        }
        program.push(OpCode::SwapAxes(sources), &[]);
        Ok(())
    }
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let swap = match (parameters.text("order"), parameters.text("axis")) {
        (Some(order), None) => AxisSwap::from_order(order)?,
        (None, Some(directions)) => AxisSwap::from_directions(directions)?,
        _ => {
            return Err(OperationError::ExclusiveParameters {
                first: "order",
                second: "axis",
            });
        }
    };
    let units = if parameters.has("angularunits") {
        Units::Radians
    } else {
        Units::Any
    };
    Ok(Setup::new(swap, units, units).without_shared_changes())
}
