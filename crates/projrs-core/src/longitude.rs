// Upstream: PROJ/src/adjlon.cpp

use std::f64::consts::{PI, TAU};

/// Brings a longitude in radians into the range from -π to π (`adjlon`).
#[must_use]
pub fn normalize_longitude(longitude: f64) -> f64 {
    // The margin avoids sign changes at the antimeridian.
    if longitude.abs() < PI + 1e-12 {
        return longitude;
    }
    let shifted = longitude + PI;
    shifted - TAU * (shifted / TAU).floor() - PI
}
