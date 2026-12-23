//! CubeCL kernels for batches of points, and the f64 functions that they need.
//!
//! [`KernelPlan`] turns a [`Program`](projrs_core::device_program::Program) into the
//! constants of one kernel, and [`run_program`] is that kernel. This crate does not
//! know any device; `projrs-compute` starts the kernels.
//!
//! Rules for kernels (`docs/design/phase4.md` section 3):
//!
//! - Every multiply-add is an explicit `fma`.
//! - NaN and infinities are found with [`bits`], because compilers for GPUs may
//!   assume that neither exists.
//! - A result that is NaN means that the CPU has to transform the batch.

#![deny(unsafe_code)]
// The macro `cube` creates public items without documentation.
#![allow(missing_docs)]

pub mod bits;
mod conversion;
mod function;
mod grid;
mod helmert;
mod latitude;
mod plan;
mod point;
mod program;
mod projection;
pub mod status;
pub mod transcendental;

pub use function::{Function, run_function};
pub use plan::{KernelPlan, Shape};
pub use program::run_program;
