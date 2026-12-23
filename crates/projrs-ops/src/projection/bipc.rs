// Upstream: PROJ/src/projections/bipc.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{acos, asin, atan, atan2, cos, hypot, pow, sin, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the pole check and the inverse walk.
const EPSILON: f64 = 1e-10;
/// Tolerance of the out-of-range checks.
const RANGE_TOLERANCE: f64 = 1.000000001;
/// Most inverse iterations.
const MAX_ITERATIONS: i32 = 10;
/// Central meridian offset of the projection.
const LAMBDA_B: f64 = -0.3489497672625068;
/// Cone constant.
const CONE: f64 = 0.6305584488127469;
/// Scale factor.
const SCALE: f64 = 1.8972474256746104;
/// Azimuth of the first part.
const AZIMUTH_A: f64 = 0.8165004367468637;
/// Azimuth of the second part.
const AZIMUTH_B: f64 = 1.8226184385618593;
/// Series constant.
const SERIES_T: f64 = 1.27246578267089;
/// Vertical offset.
const RHO_C: f64 = 1.2070912152156872;
/// Cosine of the skew angle.
const COS_SKEW: f64 = 0.6969152303867837;
/// Sine of the skew angle.
const SIN_SKEW: f64 = 0.7171535133114361;
/// Cosine and sine of 45 degrees: one ulp above `FRAC_1_SQRT_2`, as upstream.
#[allow(clippy::approx_constant)]
const COS_45: f64 = 0.7071067811865476;
#[allow(clippy::approx_constant)]
const SIN_45: f64 = 0.7071067811865476;
/// Cosine and sine of the second center.
const COS_20: f64 = 0.9396926207859084;
const SIN_20: f64 = -0.3420201433256687;
/// Meridian offsets.
const OFFSET_110: f64 = 1.9198621771937625;
const OFFSET_104: f64 = 1.8151424220741028;

/// Bipolar conic of the western hemisphere (`bipc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarConic {
    no_skew: bool,
}

impl BipolarConic {
    /// Creates the projection.
    pub fn new(no_skew: bool) -> Self {
        Self { no_skew }
    }
}

impl Projection for BipolarConic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cos_phi = cos(latitude);
        let sin_phi = sin(latitude);
        let cos_dlam = cos(LAMBDA_B - longitude);
        let sin_dlam = sin(LAMBDA_B - longitude);
        let (azimuth, tphi) = if (latitude.abs() - FRAC_PI_2).abs() < EPSILON {
            (if latitude < 0.0 { PI } else { 0.0 }, f64::INFINITY)
        } else {
            let tphi = sin_phi / cos_phi;
            (atan2(sin_dlam, COS_45 * (tphi - cos_dlam)), tphi)
        };
        let upper = azimuth > AZIMUTH_B;
        let (azimuth, vertical) = if upper {
            let sum = longitude + OFFSET_110;
            let cos_sum = cos(sum);
            let sin_sum = sin(sum);
            let mut z = SIN_20 * sin_phi + COS_20 * cos_phi * cos_sum;
            if z.abs() > 1.0 {
                if z.abs() > RANGE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                z = if z < 0.0 { -1.0 } else { 1.0 };
            } else {
                z = acos(z);
            }
            let azimuth = if tphi != f64::INFINITY {
                atan2(sin_sum, COS_20 * tphi - SIN_20 * cos_sum)
            } else {
                azimuth
            };
            (azimuth, (AZIMUTH_A, z, RHO_C))
        } else {
            let mut z = SIN_45 * (sin_phi + cos_phi * cos_dlam);
            if z.abs() > 1.0 {
                if z.abs() > RANGE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                z = if z < 0.0 { -1.0 } else { 1.0 };
            } else {
                z = acos(z);
            }
            (azimuth, (AZIMUTH_B, z, -RHO_C))
        };
        let (azimuth, z, mut y) = (azimuth, vertical.1, vertical.2);
        let part_azimuth = vertical.0;
        // NaN fails the C++ comparison, so it continues, as upstream does.
        if z < 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let mut radius = SCALE * pow(tan(0.5 * z), CONE);
        let mut angle = 0.5 * (OFFSET_104 - z);
        if angle < 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        // Without the tangent of `angle`, which the inverse has: so does upstream.
        angle = (pow(tan(0.5 * z), CONE) + pow(angle, CONE)) / SERIES_T;
        if angle.abs() > 1.0 {
            if angle.abs() > RANGE_TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            angle = if angle < 0.0 { -1.0 } else { 1.0 };
        } else {
            angle = acos(angle);
        }
        let t = CONE * (part_azimuth - azimuth);
        if t.abs() < angle {
            radius /= cos(angle + if upper { t } else { -t });
        }
        let mut x = radius * sin(t);
        y += if upper { -radius } else { radius } * cos(t);
        if self.no_skew {
            let rotated = x;
            x = -x * COS_SKEW - y * SIN_SKEW;
            y = -y * COS_SKEW + rotated * SIN_SKEW;
        }
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (mut x, mut y) = (x, y);
        if self.no_skew {
            let rotated = x;
            x = -x * COS_SKEW + y * SIN_SKEW;
            y = -y * COS_SKEW - rotated * SIN_SKEW;
        }
        let (neg, s, c, part_azimuth) = if x < 0.0 {
            y = RHO_C - y;
            (true, SIN_20, COS_20, AZIMUTH_A)
        } else {
            y += RHO_C;
            (false, SIN_45, COS_45, AZIMUTH_B)
        };
        let mut radius = hypot(x, y);
        let (rp, mut rl) = (radius, radius);
        let azimuth = atan2(x, y);
        let abs_azimuth = azimuth.abs();
        let mut z: f64;
        let mut iterations = MAX_ITERATIONS;
        loop {
            z = 2.0 * atan(pow(radius / SCALE, 1.0 / CONE));
            let angle =
                acos((pow(tan(0.5 * z), CONE) + pow(tan(0.5 * (OFFSET_104 - z)), CONE)) / SERIES_T);
            if abs_azimuth < angle {
                radius = rp * cos(angle + if neg { azimuth } else { -azimuth });
            }
            // NaN fails the comparison, so the walk runs on, as upstream.
            if (rl - radius).abs() < EPSILON {
                break;
            }
            rl = radius;
            iterations -= 1;
            if iterations == 0 {
                return Err(TransformError::OutsideDomain);
            }
        }
        let azimuth = part_azimuth - azimuth / CONE;
        let latitude = asin(s * cos(z) + c * sin(z) * cos(azimuth));
        let longitude = atan2(sin(azimuth), c / tan(z) - s * cos(azimuth));
        Ok(if neg {
            (longitude - OFFSET_110, latitude)
        } else {
            (LAMBDA_B - longitude, latitude)
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(frame, BipolarConic::new(parameters.flag("ns")?))
}
