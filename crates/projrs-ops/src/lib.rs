//! Coordinate operations: projections, conversions, transformations, and
//! pipelines.
//!
//! [`ProjOperation`] creates any of them from a PROJ string.

#![deny(unsafe_code)]

pub mod conversion;
mod error;
pub mod factors;
mod frame;
mod operation;
mod parameters;
mod pipeline;
pub mod planner;
pub mod projection;
mod registry;
mod step;
pub mod transformation;

pub use error::OperationError;
pub use factors::Factors;
pub use frame::{Frame, read_ellipsoid};
pub use operation::{NoResources, ProjOperation, Resources};
pub use parameters::Parameters;
pub use pipeline::Mask;
pub use registry::{RegisteredOperation, operations};
pub use step::{Action, Kernel, NoProgram, Setup, Units};
