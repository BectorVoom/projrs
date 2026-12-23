// Upstream: PROJ/src/factors.cpp
// Upstream: PROJ/src/deriv.cpp

//! Scale and distortion of an operation at a point.
//!
//! The derivatives are numeric, as in `pj_deriv`: the kernel runs at the four
//! corners around the point. Axis changes need nothing extra, since they are
//! outside the kernel.

use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{asin, atan2, cos, hypot, sin};
use projrs_core::{Coord, TransformError};

use crate::frame::normalize_longitude;
use crate::operation::ProjOperation;
use crate::step::{Action, scaled_latitude};

/// How far a latitude may exceed 90 degrees, in radians.
const LATITUDE_LIMIT: f64 = 1e-12;

/// Largest accepted longitude, in radians.
const MAX_LONGITUDE: f64 = 10.0;

/// Default step of the numeric derivatives, in radians.
const DEFAULT_STEP: f64 = 1e-5;

/// Cartographic characteristics of an operation at a point, as `PJ_FACTORS`.
/// Angles are in radians; scales are dimensionless.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// Scale along the meridian.
    pub meridional_scale: f64,
    /// Scale along the parallel.
    pub parallel_scale: f64,
    /// Areal scale.
    pub areal_scale: f64,
    /// Angular distortion.
    pub angular_distortion: f64,
    /// Angle between the meridian and the parallel.
    pub meridian_parallel_angle: f64,
    /// Bearing of grid north.
    pub meridian_convergence: f64,
    /// Semi-major axis of the distortion ellipse.
    pub tissot_semimajor: f64,
    /// Semi-minor axis of the distortion ellipse.
    pub tissot_semiminor: f64,
    /// Rate of easting with longitude.
    pub dx_dlam: f64,
    /// Rate of easting with latitude.
    pub dx_dphi: f64,
    /// Rate of northing with longitude.
    pub dy_dlam: f64,
    /// Rate of northing with latitude.
    pub dy_dphi: f64,
}

impl ProjOperation {
    /// Measures the operation at a geographic point in radians.
    ///
    /// # Errors
    /// Returns [`TransformError::InvalidCoordinate`] if the point is not a
    /// valid longitude and latitude, or if the derivatives fail there.
    pub fn factors(&self, point: Coord) -> Result<Factors, TransformError> {
        self.measure(point, 1.0 / self.step().frame.to_metre)
    }

    /// As [`Self::factors`], for a pipeline whose output has another unit than
    /// the metre. Other operations know their unit, so they ignore it.
    ///
    /// # Errors
    /// As [`Self::factors`].
    pub fn factors_with_output_unit(
        &self,
        point: Coord,
        metres_per_unit: f64,
    ) -> Result<Factors, TransformError> {
        self.measure(point, metres_per_unit)
    }

    fn measure(&self, point: Coord, pipeline_scale: f64) -> Result<Factors, TransformError> {
        let step = self.step();
        let Action::Calculate(kernel) = &step.setup.action else {
            return Err(TransformError::OutsideDomain);
        };
        if point.x == f64::INFINITY {
            return Err(TransformError::InvalidCoordinate);
        }
        let frame = &step.frame;
        let (mut lam, mut phi) = (point.x, point.y);
        if (phi.abs() - FRAC_PI_2) > LATITUDE_LIMIT {
            return Err(TransformError::InvalidCoordinate);
        }
        if lam.abs() > MAX_LONGITUDE {
            return Err(TransformError::InvalidCoordinate);
        }
        let mut step_size = DEFAULT_STEP;
        if frame.has_geocentric_latitude {
            let factor = 1.0 / frame.ellipsoid.one_minus_eccentricity_squared();
            phi = scaled_latitude(phi, factor);
        }
        if phi.abs() > FRAC_PI_2 - step_size {
            phi = if phi < 0.0 {
                -(FRAC_PI_2 - step_size)
            } else {
                FRAC_PI_2 - step_size
            };
        }
        // A pipeline removes the central meridian itself, so it is kept here.
        // The prime meridian stays, as in `pj_factors`.
        let is_pipeline = step.name == "pipeline";
        if !is_pipeline {
            lam -= frame.central_meridian;
            if !frame.keeps_longitude_range {
                lam = normalize_longitude(lam);
            }
        }
        let run = |lam: f64, phi: f64| {
            let output = kernel
                .forward(Coord::new(lam, phi, point.z, point.t))
                .map_err(|_| TransformError::InvalidCoordinate)?;
            if output.x == f64::INFINITY {
                return Err(TransformError::InvalidCoordinate);
            }
            Ok(output)
        };
        // Central differences at the four corners, as in `pj_deriv`.
        let mut lam_side = lam + step_size;
        let mut phi_side = phi + step_size;
        if phi_side.abs() > FRAC_PI_2 {
            return Err(TransformError::InvalidCoordinate);
        }
        step_size += step_size;
        let first = run(lam_side, phi_side)?;
        let (mut dx_dlam, mut dy_dphi, mut dx_dphi, mut dy_dlam) =
            (first.x, first.y, first.x, first.y);
        phi_side -= step_size;
        if phi_side.abs() > FRAC_PI_2 {
            return Err(TransformError::InvalidCoordinate);
        }
        let second = run(lam_side, phi_side)?;
        dx_dlam += second.x;
        dy_dphi -= second.y;
        dx_dphi -= second.x;
        dy_dlam += second.y;
        lam_side -= step_size;
        let third = run(lam_side, phi_side)?;
        dx_dlam -= third.x;
        dy_dphi -= third.y;
        dx_dphi -= third.x;
        dy_dlam -= third.y;
        phi_side += step_size;
        let fourth = run(lam_side, phi_side)?;
        dx_dlam -= fourth.x;
        dy_dphi += fourth.y;
        dx_dphi += fourth.x;
        dy_dlam -= fourth.y;
        step_size += step_size;
        dx_dlam /= step_size;
        dy_dphi /= step_size;
        dx_dphi /= step_size;
        dy_dlam /= step_size;
        if is_pipeline {
            let undo = 1.0 / frame.ellipsoid.semi_major() * pipeline_scale;
            dx_dlam *= undo;
            dx_dphi *= undo;
            dy_dlam *= undo;
            dy_dphi *= undo;
        }
        let ellipsoid = &frame.ellipsoid;
        let cosphi = cos(phi);
        let mut meridian = hypot(dx_dphi, dy_dphi);
        let mut parallel = hypot(dx_dlam, dy_dlam) / cosphi;
        let es = ellipsoid.eccentricity_squared();
        let radius = if es != 0.0 {
            let sine = sin(phi);
            let curve = 1.0 - es * sine * sine;
            let root = curve.sqrt();
            let one_es = ellipsoid.one_minus_eccentricity_squared();
            meridian *= curve * root / one_es;
            parallel *= root;
            curve * curve / one_es
        } else {
            1.0
        };
        let convergence = -atan2(dx_dphi, dy_dphi);
        let areal = (dy_dphi * dx_dlam - dx_dphi * dy_dlam) * radius / cosphi;
        let angle = clamped_asin(areal / (meridian * parallel));
        let sum = parallel * parallel + meridian * meridian;
        let major = (sum + 2.0 * areal).sqrt();
        let rest = sum - 2.0 * areal;
        let minor = if rest > 0.0 { rest.sqrt() } else { 0.0 };
        let (major, minor) = (0.5 * (major + minor), 0.5 * (major - minor));
        let distortion = 2.0 * clamped_asin((major - minor) / (major + minor));
        Ok(Factors {
            meridional_scale: meridian,
            parallel_scale: parallel,
            areal_scale: areal,
            angular_distortion: distortion,
            meridian_parallel_angle: angle,
            meridian_convergence: convergence,
            tissot_semimajor: major,
            tissot_semiminor: minor,
            dx_dlam,
            dx_dphi,
            dy_dlam,
            dy_dphi,
        })
    }
}

/// Arcsine clamped to right angles, as `aasin` clamps its input.
fn clamped_asin(value: f64) -> f64 {
    if value.abs() >= 1.0 {
        FRAC_PI_2.copysign(value)
    } else {
        asin(value)
    }
}
