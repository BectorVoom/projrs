//! Batches of points: which backend transforms them, and how.
//!
//! [`choose_backend`] has all rules for the choice, and [`Engine`] follows them. [`transform_on_cpu`] runs a batch with the code for single points. With the
//! feature `gpu`, `Devices` finds the GPUs, and `Device` runs a
//! [`Program`](projrs_core::device_program::Program).

#![deny(unsafe_code)]

#[cfg(feature = "gpu")]
mod buffer;
mod cpu;
#[cfg(feature = "gpu")]
mod device;
mod dispatch;
mod engine;

pub use cpu::{CHUNK_POINTS, Threads, Transform, transform_on_cpu};
#[cfg(feature = "gpu")]
pub use device::{Device, DeviceError, DeviceInfo, DeviceKind, Devices};
pub use dispatch::{
    BatchFacts, Choice, ComputeError, FallbackReason, Unavailable, choose_backend, fall_back,
    may_use_gpu,
};
pub use engine::{BatchReport, Engine, Failures};
#[doc(hidden)]
pub use engine::{Gpus, run_batch};
