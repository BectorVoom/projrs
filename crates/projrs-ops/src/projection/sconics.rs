// Upstream: PROJ/src/projections/sconics.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::TransformError;
use projrs_core::float_math::{atan, atan2, cos, hypot, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the setup checks.
const EPSILON: f64 = 1e-10;
/// Tolerance of the `pconic` origin check.
const ORIGIN_EPSILON: f64 = 1e-10;

/// Which simple conic is computed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConicKind {
    /// Euler (`euler`).
    Euler,
    /// Murdoch I (`murd1`).
    Murdoch1,
    /// Murdoch II (`murd2`).
    Murdoch2,
    /// Murdoch III (`murd3`).
    Murdoch3,
    /// Perspective conic (`pconic`).
    Perspective,
    /// Tissot (`tissot`).
    Tissot,
    /// Vitkovsky I (`vitk1`).
    Vitkovsky1,
}

/// Simple conic projections (`euler`, `murd1`, `murd2`, `murd3`, `pconic`,
/// `tissot`, `vitk1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimpleConic {
    cone: f64,
    pole_radius: f64,
    origin_radius: f64,
    mean: f64,
    first: f64,
    second: f64,
    kind: ConicKind,
}

impl SimpleConic {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn new(
        origin_latitude: f64,
        first_parallel: Option<f64>,
        second_parallel: Option<f64>,
        kind: ConicKind,
    ) -> Result<Self, OperationError> {
        let (Some(first), Some(second)) = (first_parallel, second_parallel) else {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: 0.0,
                requirement: "lat_1 and lat_2 must both be given",
            });
        };
        let delta = 0.5 * (second - first);
        let mean = 0.5 * (second + first);
        // NaN fails the C++ comparisons, so it passes, as upstream.
        if delta.abs() < EPSILON || mean.abs() < EPSILON {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first,
                requirement: "|lat_1 - lat_2| and |lat_1 + lat_2| must exceed 0",
            });
        }
        let (cone, pole_radius, origin_radius, first_c, second_c) = match kind {
            ConicKind::Tissot => {
                let cone = sin(mean);
                let cos_delta = cos(delta);
                let pole = cone / cos_delta + cos_delta / cone;
                (
                    cone,
                    pole,
                    ((pole - 2.0 * sin(origin_latitude)) / cone).sqrt(),
                    0.0,
                    0.0,
                )
            }
            ConicKind::Murdoch1 => {
                let pole = sin(delta) / (delta * tan(mean)) + mean;
                (sin(mean), pole, pole - origin_latitude, 0.0, 0.0)
            }
            ConicKind::Murdoch2 => {
                let root = cos(delta).sqrt();
                let pole = root / tan(mean);
                (
                    sin(mean) * root,
                    pole,
                    pole + tan(mean - origin_latitude),
                    0.0,
                    0.0,
                )
            }
            ConicKind::Murdoch3 => {
                let pole = delta / (tan(mean) * tan(delta)) + mean;
                (
                    sin(mean) * sin(delta) * tan(delta) / (delta * delta),
                    pole,
                    pole - origin_latitude,
                    0.0,
                    0.0,
                )
            }
            ConicKind::Euler => {
                let cone = sin(mean) * sin(delta) / delta;
                let half = delta * 0.5;
                let pole = half / (tan(half) * tan(mean)) + mean;
                (cone, pole, pole - origin_latitude, 0.0, 0.0)
            }
            ConicKind::Perspective => {
                let offset = origin_latitude - mean;
                // NaN fails the comparison, so it passes, as upstream.
                if offset.abs() - ORIGIN_EPSILON >= FRAC_PI_2 {
                    return Err(OperationError::InvalidParameter {
                        parameter: "lat_0",
                        value: origin_latitude,
                        requirement: "|lat_0 - (lat_1 + lat_2) / 2| must be below 90 degrees",
                    });
                }
                let cone = sin(mean);
                let cos_delta = cos(delta);
                (
                    cone,
                    0.0,
                    cos_delta * (1.0 / tan(mean) - tan(offset)),
                    cos_delta,
                    1.0 / tan(mean),
                )
            }
            ConicKind::Vitkovsky1 => {
                let tan_delta = tan(delta);
                let cone = tan_delta * sin(mean) / delta;
                let pole = delta / (tan_delta * tan(mean)) + mean;
                (cone, pole, pole - origin_latitude, 0.0, 0.0)
            }
        };
        Ok(Self {
            cone,
            pole_radius,
            origin_radius,
            mean,
            first: first_c,
            second: second_c,
            kind,
        })
    }
}

impl Projection for SimpleConic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let radius = match self.kind {
            ConicKind::Murdoch2 => self.pole_radius + tan(self.mean - latitude),
            ConicKind::Perspective => self.first * (self.second - tan(latitude - self.mean)),
            _ => self.pole_radius - latitude,
        };
        let angle = longitude * self.cone;
        Ok((
            radius * sin(angle),
            self.origin_radius - radius * cos(angle),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let depth = self.origin_radius - y;
        let mut radius = hypot(x, depth);
        let (mut x, mut depth) = (x, depth);
        if self.cone < 0.0 {
            radius = -radius;
            x = -x;
            depth = -depth;
        }
        let longitude = atan2(x, depth) / self.cone;
        let latitude = match self.kind {
            ConicKind::Perspective => atan(self.second - radius / self.first) + self.mean,
            ConicKind::Murdoch2 => self.mean - atan(radius - self.pole_radius),
            _ => self.pole_radius - radius,
        };
        Ok((longitude, latitude))
    }
}

fn create_with(
    parameters: &Parameters,
    frame: &mut Frame,
    kind: ConicKind,
) -> Result<Setup, OperationError> {
    spherical_setup(
        frame,
        SimpleConic::new(
            frame.origin_latitude,
            parameters.angle("lat_1")?,
            parameters.angle("lat_2")?,
            kind,
        )?,
    )
}

pub(super) fn create_euler(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Euler)
}

pub(super) fn create_murd1(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Murdoch1)
}

pub(super) fn create_murd2(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Murdoch2)
}

pub(super) fn create_murd3(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Murdoch3)
}

pub(super) fn create_pconic(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Perspective)
}

pub(super) fn create_tissot(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Tissot)
}

pub(super) fn create_vitk1(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    create_with(parameters, frame, ConicKind::Vitkovsky1)
}
