// Upstream: PROJ/src/projections/chamb.cpp
use projrs_core::float_math::{atan2, cos, sin};
use projrs_core::latitude::{clamped_acos, clamped_asin, clamped_sqrt};
use projrs_core::{TransformError, normalize_longitude};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Mean of the three arc intercepts.
const THIRD: f64 = 0.3333333333333333;
/// Zero-length tolerance of the control vectors.
const TOLERANCE: f64 = 1e-9;

/// A control point with its triangulation values.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Control {
    latitude: f64,
    longitude: f64,
    cos_latitude: f64,
    sin_latitude: f64,
    distance: f64,
    azimuth: f64,
    x: f64,
    y: f64,
}

/// Distance and azimuth from one point to another.
fn vector(
    delta_latitude: f64,
    first_cos: f64,
    first_sin: f64,
    second_cos: f64,
    second_sin: f64,
    delta_longitude: f64,
) -> Result<(f64, f64), TransformError> {
    let cos_dlam = cos(delta_longitude);
    let distance = if delta_latitude.abs() > 1.0 || delta_longitude.abs() > 1.0 {
        clamped_acos(first_sin * second_sin + first_cos * second_cos * cos_dlam)?
    } else {
        // More accurate for smaller distances.
        let half_dphi = sin(0.5 * delta_latitude);
        let half_dlam = sin(0.5 * delta_longitude);
        2.0 * clamped_asin(clamped_sqrt(
            half_dphi * half_dphi + first_cos * second_cos * half_dlam * half_dlam,
        ))?
    };
    if distance.abs() > TOLERANCE {
        Ok((
            distance,
            atan2(
                second_cos * sin(delta_longitude),
                first_cos * second_sin - first_sin * second_cos * cos_dlam,
            ),
        ))
    } else {
        Ok((0.0, 0.0))
    }
}

/// Angle opposite a side by the law of cosines.
fn opposite_angle(first: f64, second: f64, opposite: f64) -> Result<f64, TransformError> {
    clamped_acos(0.5 * (first * first + second * second - opposite * opposite) / (first * second))
}

/// Chamberlin Trimetric projection (`chamb`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chamberlin {
    controls: [Control; 3],
    center: (f64, f64),
    beta_1: f64,
    beta_2: f64,
}

impl Chamberlin {
    /// Creates the projection from three control points.
    ///
    /// Longitudes are relative to the central meridian, latitudes and
    /// longitudes in radians.
    ///
    /// # Errors
    /// Returns an error if two control points coincide.
    pub fn new(points: [(f64, f64); 3]) -> Result<Self, OperationError> {
        let mut controls = [Control {
            latitude: 0.0,
            longitude: 0.0,
            cos_latitude: 1.0,
            sin_latitude: 0.0,
            distance: 0.0,
            azimuth: 0.0,
            x: 0.0,
            y: 0.0,
        }; 3];
        for (index, &(latitude, longitude)) in points.iter().enumerate() {
            controls[index] = Control {
                latitude,
                longitude,
                cos_latitude: cos(latitude),
                sin_latitude: sin(latitude),
                distance: 0.0,
                azimuth: 0.0,
                x: 0.0,
                y: 0.0,
            };
        }
        for index in 0..3 {
            let next = if index == 2 { 0 } else { index + 1 };
            let (distance, azimuth) = vector(
                controls[next].latitude - controls[index].latitude,
                controls[index].cos_latitude,
                controls[index].sin_latitude,
                controls[next].cos_latitude,
                controls[next].sin_latitude,
                controls[next].longitude - controls[index].longitude,
            )
            .map_err(|_| OperationError::InvalidParameter {
                parameter: "lat_1",
                value: 0.0,
                requirement: "control points must be distinct",
            })?;
            if distance == 0.0 {
                return Err(OperationError::InvalidParameter {
                    parameter: "lat_1",
                    value: 0.0,
                    requirement: "control points must be distinct",
                });
            }
            controls[index].distance = distance;
            controls[index].azimuth = azimuth;
        }
        let beta_0 = opposite_angle(
            controls[0].distance,
            controls[2].distance,
            controls[1].distance,
        )
        .map_err(|_| OperationError::InvalidParameter {
            parameter: "lat_1",
            value: 0.0,
            requirement: "control points must be distinct",
        })?;
        let beta_1 = opposite_angle(
            controls[0].distance,
            controls[1].distance,
            controls[2].distance,
        )
        .map_err(|_| OperationError::InvalidParameter {
            parameter: "lat_1",
            value: 0.0,
            requirement: "control points must be distinct",
        })?;
        let beta_2 = std::f64::consts::PI - beta_0;
        controls[0].y = controls[2].distance * sin(beta_0);
        controls[1].y = controls[0].y;
        let center_y = 2.0 * controls[0].y;
        controls[2].y = 0.0;
        controls[1].x = 0.5 * controls[0].distance;
        controls[0].x = -controls[1].x;
        controls[2].x = controls[0].x + controls[2].distance * cos(beta_0);
        let center_x = controls[2].x;
        Ok(Self {
            controls,
            center: (center_x, center_y),
            beta_1,
            beta_2,
        })
    }
}

impl Projection for Chamberlin {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_latitude = sin(latitude);
        let cos_latitude = cos(latitude);
        let mut vectors = [(0.0, 0.0); 3];
        for (index, control) in self.controls.iter().enumerate() {
            let (distance, mut azimuth) = vector(
                latitude - control.latitude,
                control.cos_latitude,
                control.sin_latitude,
                cos_latitude,
                sin_latitude,
                longitude - control.longitude,
            )?;
            if distance == 0.0 {
                // The point is a control point.
                return Ok((control.x, control.y));
            }
            azimuth = normalize_longitude(azimuth - control.azimuth);
            vectors[index] = (distance, azimuth);
        }
        let (mut x, mut y) = self.center;
        for (index, &(distance, azimuth)) in vectors.iter().enumerate() {
            let next = if index == 2 { 0 } else { index + 1 };
            let mut angle =
                opposite_angle(self.controls[index].distance, distance, vectors[next].0)?;
            if azimuth < 0.0 {
                angle = -angle;
            }
            if index == 0 {
                x += distance * cos(angle);
                y -= distance * sin(angle);
            } else if index == 1 {
                let shifted = self.beta_1 - angle;
                x -= distance * cos(shifted);
                y -= distance * sin(shifted);
            } else {
                let shifted = self.beta_2 - angle;
                x += distance * cos(shifted);
                y += distance * sin(shifted);
            }
        }
        Ok((x * THIRD, y * THIRD))
    }

    fn unproject(&self, _x: f64, _y: f64) -> Result<(f64, f64), TransformError> {
        Err(TransformError::NoInverse)
    }

    fn has_inverse(&self) -> bool {
        false
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    // Upstream reads `lat_1` etc. with `pj_param`, which gives 0 when the
    // parameter is missing; only coincident points fail.
    let point = |latitude: Option<f64>, longitude: Option<f64>| {
        (
            latitude.unwrap_or(0.0),
            normalize_longitude(longitude.unwrap_or(0.0) - frame.central_meridian),
        )
    };
    let points = [
        point(parameters.angle("lat_1")?, parameters.angle("lon_1")?),
        point(parameters.angle("lat_2")?, parameters.angle("lon_2")?),
        point(parameters.angle("lat_3")?, parameters.angle("lon_3")?),
    ];
    spherical_setup(frame, Chamberlin::new(points)?)
}
