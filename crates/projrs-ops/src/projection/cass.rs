// Upstream: PROJ/src/projections/cass.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::float_math::{asin, atan2, cos, sin, sin_cos, tan};
use projrs_core::latitude::MeridianDistance;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Series constants of the forward.
const C1: f64 = 0.166_666_666_666_666_66;
const C2: f64 = 0.008_333_333_333_333_333;
const C3: f64 = 0.041_666_666_666_666_664;
const C4: f64 = 0.333_333_333_333_333_3;
const C5: f64 = 0.066_666_666_666_666_67;
/// Tolerance of the inverse refinement, relative to the semi-major axis.
const REFINE_TOLERANCE: f64 = 1e-12;
/// Most refinement iterations.
const MAX_REFINEMENTS: usize = 15;

/// Cassini projection (`cass`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cassini {
    meridian: MeridianDistance,
    origin: f64,
    origin_distance: f64,
    hyperbolic: bool,
    eccentricity_squared: f64,
}

impl Cassini {
    /// Creates the projection. Angles are in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, hyperbolic: bool) -> Self {
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let (sin, cos) = sin_cos(origin_latitude);
        Self {
            origin_distance: meridian.distance(origin_latitude, sin, cos),
            origin: origin_latitude,
            meridian,
            hyperbolic,
            eccentricity_squared: ellipsoid.eccentricity_squared(),
        }
    }

    /// Forward on the ellipsoid, without domain checks.
    fn forward_raw(&self, longitude: f64, latitude: f64) -> (f64, f64) {
        let es = self.eccentricity_squared;
        let sinphi = sin(latitude);
        let cosphi = cos(latitude);
        let m = self.meridian.distance(latitude, sinphi, cosphi);
        let nu_square = 1.0 / (1.0 - es * sinphi * sinphi);
        let nu = nu_square.sqrt();
        let tanphi = tan(latitude);
        let t = tanphi * tanphi;
        let a = longitude * cosphi;
        let c = es * (cosphi * cosphi) / (1.0 - es);
        let a2 = a * a;
        let x = nu * a * (1.0 - a2 * t * (C1 + (8.0 - t + 8.0 * c) * a2 * C2));
        let mut y =
            m - self.origin_distance + nu * tanphi * a2 * (0.5 + (5.0 - t + 6.0 * c) * a2 * C3);
        if self.hyperbolic {
            let rho = nu_square * (1.0 - es) * nu;
            y -= y * y * y / (6.0 * rho * nu);
        }
        (x, y)
    }

    /// Refines the series inverse with the forward (`pj_generic_inverse_2d`).
    ///
    /// The inputs and `forward_raw` are relative to the semi-major axis, as
    /// upstream's `fwd` is, so its thresholds apply unchanged.
    fn refine(
        &self,
        x: f64,
        y: f64,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        let tolerance = REFINE_TOLERANCE;
        let refresh = 1e-6;
        let (mut lam, mut phi) = (longitude, latitude);
        let (mut lam_x, mut lam_y, mut phi_x, mut phi_y) = (0.0, 0.0, 0.0, 0.0);
        for index in 0..MAX_REFINEMENTS {
            let (approx_x, approx_y) = self.forward_raw(lam, phi);
            let dx = approx_x - x;
            let dy = approx_y - y;
            if dx.abs() < tolerance && dy.abs() < tolerance {
                return Ok((lam, phi));
            }
            if index == 0 || dx.abs() > refresh || dy.abs() > refresh {
                let dlam = if lam > 0.0 { -1e-6 } else { 1e-6 };
                let (shifted_x, shifted_y) = self.forward_raw(lam + dlam, phi);
                let dx_dlam = (shifted_x - approx_x) / dlam;
                let dy_dlam = (shifted_y - approx_y) / dlam;
                let dphi = if phi > 0.0 { -1e-6 } else { 1e-6 };
                let (shifted_x, shifted_y) = self.forward_raw(lam, phi + dphi);
                let dx_dphi = (shifted_x - approx_x) / dphi;
                let dy_dphi = (shifted_y - approx_y) / dphi;
                let det = dx_dlam * dy_dphi - dx_dphi * dy_dlam;
                if det != 0.0 {
                    lam_x = dy_dphi / det;
                    lam_y = -dx_dphi / det;
                    phi_x = -dy_dlam / det;
                    phi_y = dx_dlam / det;
                }
            }
            let delta_lam = (dx * lam_x + dy * lam_y).clamp(-0.3, 0.3);
            lam = (lam - delta_lam).clamp(-PI, PI);
            let delta_phi = (dx * phi_x + dy * phi_y).clamp(-0.3, 0.3);
            phi = (phi - delta_phi).clamp(-FRAC_PI_2, FRAC_PI_2);
        }
        Err(TransformError::OutsideDomain)
    }
}

impl Projection for Cassini {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity_squared == 0.0 {
            Ok((
                asin(cos(latitude) * sin(longitude)),
                atan2(tan(latitude), cos(longitude)) - self.origin,
            ))
        } else {
            Ok(self.forward_raw(longitude, latitude))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity_squared == 0.0 {
            let sum = y + self.origin;
            Ok((atan2(tan(x), cos(sum)), asin(sin(sum) * cos(x))))
        } else {
            let es = self.eccentricity_squared;
            let phi1 = self.meridian.latitude(self.origin_distance + y);
            let tanphi1 = tan(phi1);
            let t1 = tanphi1 * tanphi1;
            let sinphi1 = sin(phi1);
            let nu1_square = 1.0 / (1.0 - es * sinphi1 * sinphi1);
            let nu1 = nu1_square.sqrt();
            let rho1 = nu1_square * (1.0 - es) * nu1;
            let d = x / nu1;
            let d2 = d * d;
            let phi = phi1 - (nu1 * tanphi1 / rho1) * d2 * (0.5 - (1.0 + 3.0 * t1) * d2 * C3);
            let lam = d * (1.0 + t1 * d2 * (-C4 + (1.0 + 3.0 * t1) * d2 * C5)) / cos(phi1);
            self.refine(x, y, lam, phi)
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(Cassini::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        parameters.has("hyperbolic"),
    )))
}
