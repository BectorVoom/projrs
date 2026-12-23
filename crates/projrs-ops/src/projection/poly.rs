// Upstream: PROJ/src/projections/poly.cpp
use projrs_core::float_math::{asin, cos, sin, tan};
use projrs_core::latitude::{MeridianDistance, parallel_radius};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Latitudes closer to the equator have their own formula.
const EQUATOR_TOLERANCE: f64 = 1e-10;
const SPHERE_CONVERGENCE: f64 = 1e-10;
const SPHERE_ITERATIONS: usize = 10;
const ELLIPSOID_CONVERGENCE: f64 = 1e-12;
const ELLIPSOID_ITERATIONS: usize = 20;

/// American polyconic projection (`poly`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polyconic {
    /// `None` on a sphere.
    meridian: Option<MeridianDistance>,
    /// The meridian distance of the latitude of origin, or its negative on a sphere.
    origin_distance: f64,
    origin_latitude: f64,
    eccentricity_squared: f64,
}

impl Polyconic {
    /// Creates the projection. The latitude is in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64) -> Self {
        let phi0 = origin_latitude;
        let meridian =
            (!ellipsoid.is_sphere()).then(|| MeridianDistance::new(ellipsoid.third_flattening()));
        Self {
            origin_distance: match &meridian {
                Some(meridian) => meridian.distance(phi0, sin(phi0), cos(phi0)),
                None => -phi0,
            },
            meridian,
            origin_latitude,
            eccentricity_squared: ellipsoid.eccentricity_squared(),
        }
    }

    fn unproject_ellipsoid(
        &self,
        meridian: &MeridianDistance,
        x: f64,
        y: f64,
    ) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let y = y + self.origin_distance;
        if y.abs() <= EQUATOR_TOLERANCE {
            return Ok((x, 0.0));
        }
        let r = y * y + x * x;
        let mut phi = y;
        for _ in 0..ELLIPSOID_ITERATIONS {
            let sp = sin(phi);
            let cp = cos(phi);
            let s2ph = sp * cp;
            if cp.abs() < ELLIPSOID_CONVERGENCE {
                return Err(TransformError::OutsideDomain);
            }
            let mlp = (1.0 - es * sp * sp).sqrt();
            let c = sp * mlp / cp;
            let ml = meridian.distance(phi, sp, cp);
            let mlb = ml * ml + r;
            let mlp = (1.0 - es) / (mlp * mlp * mlp);
            let change = (ml + ml + c * mlb - 2.0 * y * (c * ml + 1.0))
                / (es * s2ph * (mlb - 2.0 * y * ml) / c + 2.0 * (y - ml) * (c * mlp - 1.0 / s2ph)
                    - mlp
                    - mlp);
            phi += change;
            if change.abs() <= ELLIPSOID_CONVERGENCE {
                let c = sin(phi);
                return Ok((
                    asin(x * tan(phi) * (1.0 - es * c * c).sqrt()) / sin(phi),
                    phi,
                ));
            }
        }
        Err(TransformError::OutsideDomain)
    }

    fn unproject_sphere(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = self.origin_latitude + y;
        if y.abs() <= EQUATOR_TOLERANCE {
            return Ok((x, 0.0));
        }
        let mut phi = y;
        let b = x * x + y * y;
        for _ in 0..SPHERE_ITERATIONS {
            let tp = tan(phi);
            let change =
                (y * (phi * tp + 1.0) - phi - 0.5 * (phi * phi + b) * tp) / ((phi - y) / tp - 1.0);
            phi -= change;
            // NaN ends the loop, too.
            let goes_on = change.abs() > SPHERE_CONVERGENCE;
            if !goes_on {
                return Ok((asin(x * tan(phi)) / sin(phi), phi));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

impl Projection for Polyconic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let is_equator = latitude.abs() <= EQUATOR_TOLERANCE;
        let Some(meridian) = &self.meridian else {
            if is_equator {
                return Ok((longitude, self.origin_distance));
            }
            let cot = 1.0 / tan(latitude);
            let e = longitude * sin(latitude);
            return Ok((
                sin(e) * cot,
                latitude - self.origin_latitude + cot * (1.0 - cos(e)),
            ));
        };
        if is_equator {
            return Ok((longitude, -self.origin_distance));
        }
        let sp = sin(latitude);
        let cp = cos(latitude);
        let ms = if cp.abs() > EQUATOR_TOLERANCE {
            parallel_radius(sp, cp, self.eccentricity_squared) / sp
        } else {
            0.0
        };
        let lam = longitude * sp;
        Ok((
            ms * sin(lam),
            (meridian.distance(latitude, sp, cp) - self.origin_distance) + ms * (1.0 - cos(lam)),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match &self.meridian {
            Some(meridian) => self.unproject_ellipsoid(meridian, x, y),
            None => self.unproject_sphere(x, y),
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let projection = Polyconic::new(&frame.ellipsoid, frame.origin_latitude);
    Ok(relative_setup(projection))
}
