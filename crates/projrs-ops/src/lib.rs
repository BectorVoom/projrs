//! Coordinate operations: projections now, with conversions, transformations,
//! pipelines, and planning to follow in Phase 2.

#![deny(unsafe_code)]

mod error;
pub mod projection;

pub use error::OperationError;
