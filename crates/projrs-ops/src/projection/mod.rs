//! Map projections.

mod frame;
mod lcc;
mod merc;
mod tmerc;

pub use frame::{MapProjection, Projection, ProjectionFrame};
pub use lcc::LambertConformalConic;
pub use merc::{Mercator, MercatorScale};
pub use tmerc::{TransverseMercator, TransverseMercatorAlgorithm};

use crate::OperationError;

/// Checks a scale factor, as upstream does for `k_0`.
fn validate_scale(value: f64) -> Result<f64, OperationError> {
    if value > 0.0 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "k_0",
            value,
            requirement: "must be positive",
        })
    }
}

/// Checks the latitude of origin, as upstream does for `lat_0`.
fn validate_origin_latitude(value: f64) -> Result<f64, OperationError> {
    if value.abs() <= std::f64::consts::FRAC_PI_2 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "lat_0",
            value,
            requirement: "must be between -90° and 90°",
        })
    }
}
