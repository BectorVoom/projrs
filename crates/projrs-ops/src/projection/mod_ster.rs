// Upstream: PROJ/src/projections/mod_ster.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{atan, atan2, cos, hypot, pow, sin, tan};
use projrs_core::latitude::clamped_asin;
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::complex_polynomial::{Complex, evaluate, evaluate_with_derivative};
use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Convergence of the inverse walks.
const CONVERGENCE: f64 = 1e-12;
/// Most inverse iterations.
const MAX_ITERATIONS: usize = 20;

/// Miller Oblated Stereographic coefficients.
const MILLER: &[Complex] = &[(0.9245, 0.0), (0.0, 0.0), (0.01943, 0.0)];
/// Lee Oblated Stereographic coefficients.
const LEE: &[Complex] = &[(0.721316, 0.0), (0.0, 0.0), (-0.0088162, -0.00617325)];
/// 48 United States coefficients.
const GS48: &[Complex] = &[
    (0.98879, 0.0),
    (0.0, 0.0),
    (-0.050909, 0.0),
    (0.0, 0.0),
    (0.075528, 0.0),
];
/// Alaska coefficients on the ellipsoid.
const ALASKA_ELLIPSOID: &[Complex] = &[
    (0.9945303, 0.0),
    (0.0052083, -0.0027404),
    (0.0072721, 0.0048181),
    (-0.0151089, -0.1932526),
    (0.0642675, -0.1381226),
    (0.3582802, -0.2884586),
];
/// Alaska coefficients on the sphere.
const ALASKA_SPHERE: &[Complex] = &[
    (0.9972523, 0.0),
    (0.0052513, -0.0041175),
    (0.0074606, 0.0048125),
    (-0.0153783, -0.1968253),
    (0.0636871, -0.1408027),
    (0.3660976, -0.2937382),
];
/// 50 United States coefficients on the ellipsoid.
const GS50_ELLIPSOID: &[Complex] = &[
    (0.9827497, 0.0),
    (0.0210669, 0.0053804),
    (-0.1031415, -0.0571664),
    (-0.0323337, -0.0322847),
    (0.0502303, 0.1211983),
    (0.0251805, 0.0895678),
    (-0.0012315, -0.1416121),
    (0.0072202, -0.1317091),
    (-0.0194029, 0.0759677),
    (-0.0210072, 0.0834037),
];
/// 50 United States coefficients on the sphere.
const GS50_SPHERE: &[Complex] = &[
    (0.9842990, 0.0),
    (0.0211642, 0.0037608),
    (-0.1036018, -0.0575102),
    (-0.0329095, -0.0320119),
    (0.0499471, 0.1223335),
    (0.0260460, 0.0899805),
    (0.0007388, -0.1435792),
    (0.0075848, -0.1334108),
    (-0.0216473, 0.0776645),
    (-0.0225161, 0.0853673),
];

/// Modified Stereographic projections (`mil_os`, `lee_os`, `gs48`, `alsk`,
/// `gs50`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModifiedStereographic {
    coefficients: &'static [Complex],
    sin_center: f64,
    cos_center: f64,
    center_latitude: f64,
    eccentricity: f64,
}

impl ModifiedStereographic {
    /// Creates the projection. The latitude is in radians.
    ///
    /// The eccentricity is that of the given ellipsoid also if the map is for a
    /// sphere: upstream then sets `es` to zero, but not `e`, which the formulas use.
    fn new(
        coefficients: &'static [Complex],
        center_latitude: f64,
        eccentricity: f64,
        is_sphere: bool,
    ) -> Self {
        let (sin_center, cos_center) = if !is_sphere {
            let scaled = eccentricity * sin(center_latitude);
            let conformal =
                2.0 * atan(
                    tan((FRAC_PI_2 + center_latitude) * 0.5)
                        * pow((1.0 - scaled) / (1.0 + scaled), eccentricity * 0.5),
                ) - FRAC_PI_2;
            (sin(conformal), cos(conformal))
        } else {
            // Upstream uses the latitude itself on the sphere.
            (sin(center_latitude), cos(center_latitude))
        };
        Self {
            coefficients,
            sin_center,
            cos_center,
            center_latitude,
            eccentricity,
        }
    }
}

impl Projection for ModifiedStereographic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let sin_lon = sin(longitude);
        let cos_lon = cos(longitude);
        let scaled = self.eccentricity * sin(latitude);
        let conformal =
            2.0 * atan(
                tan((FRAC_PI_2 + latitude) * 0.5)
                    * pow((1.0 - scaled) / (1.0 + scaled), self.eccentricity * 0.5),
            ) - FRAC_PI_2;
        let sin_conformal = sin(conformal);
        let cos_conformal = cos(conformal);
        let denom =
            1.0 + self.sin_center * sin_conformal + self.cos_center * cos_conformal * cos_lon;
        if denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let factor = 2.0 / denom;
        let (x, y) = evaluate(
            (
                factor * cos_conformal * sin_lon,
                factor
                    * (self.cos_center * sin_conformal - self.sin_center * cos_conformal * cos_lon),
            ),
            self.coefficients,
        );
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (mut real, mut imag) = (x, y);
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            let (value, slope) = evaluate_with_derivative((real, imag), self.coefficients);
            let dx = value.0 - x;
            let dy = value.1 - y;
            let denom = slope.0 * slope.0 + slope.1 * slope.1;
            let step_r = -(dx * slope.0 + dy * slope.1) / denom;
            let step_i = -(dy * slope.0 - dx * slope.1) / denom;
            real += step_r;
            imag += step_i;
            if step_r.abs() + step_i.abs() <= CONVERGENCE {
                converged = true;
                break;
            }
        }
        // Upstream returns HUGE_VAL when the walk does not converge; report
        // the domain error instead.
        if !converged {
            return Err(TransformError::OutsideDomain);
        }
        let radius = hypot(real, imag);
        let z = 2.0 * atan(0.5 * radius);
        let sin_z = sin(z);
        let cos_z = cos(z);
        if radius.abs() <= CONVERGENCE {
            // The input was the origin; upstream returns the center so that
            // the shared changes add the central meridian back.
            return Ok((0.0, self.center_latitude));
        }
        let conformal =
            clamped_asin(cos_z * self.sin_center + imag * sin_z * self.cos_center / radius)?;
        let mut latitude = conformal;
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            let scaled = self.eccentricity * sin(latitude);
            let step =
                2.0 * atan(
                    tan((FRAC_PI_2 + conformal) * 0.5)
                        * pow((1.0 + scaled) / (1.0 - scaled), self.eccentricity * 0.5),
                ) - FRAC_PI_2
                    - latitude;
            latitude += step;
            if step.abs() <= CONVERGENCE {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err(TransformError::OutsideDomain);
        }
        let longitude = atan2(
            real * sin_z,
            radius * self.cos_center * cos_z - imag * self.sin_center * sin_z,
        );
        Ok((longitude, latitude))
    }
}

/// Radius of the sphere that some of the maps are for.
const SPHERE_RADIUS: f64 = 6_370_997.0;

/// Sets up a map with its center `(lon, lat)` in degrees.
fn create_map(
    frame: &mut Frame,
    center: (f64, f64),
    coefficients: &'static [Complex],
    is_sphere: bool,
) -> Setup {
    frame.central_meridian = DEG_TO_RAD * center.0;
    frame.origin_latitude = DEG_TO_RAD * center.1;
    relative_setup(ModifiedStereographic::new(
        coefficients,
        frame.origin_latitude,
        frame.ellipsoid.eccentricity(),
        is_sphere,
    ))
}

/// Sets up a map that has coefficients for one sphere and one ellipsoid.
fn create_fixed(
    frame: &mut Frame,
    center: (f64, f64),
    ellipsoid_coefficients: &'static [Complex],
    sphere_coefficients: &'static [Complex],
) -> Result<Setup, OperationError> {
    // Upstream changes `a`, but not `ra`, which the inverse uses.
    frame.inverse_radius = Some(frame.ellipsoid.semi_major());
    let is_sphere = frame.ellipsoid.is_sphere();
    let coefficients = if is_sphere {
        frame.ellipsoid = Ellipsoid::sphere(SPHERE_RADIUS)?;
        sphere_coefficients
    } else {
        frame.ellipsoid = Ellipsoid::from_eccentricity_squared(6_378_206.4, 0.006_768_66)?;
        ellipsoid_coefficients
    };
    Ok(create_map(frame, center, coefficients, is_sphere))
}

pub(super) fn create_mil_os(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let setup = create_map(frame, (20.0, 18.0), MILLER, true);
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    Ok(setup)
}

pub(super) fn create_lee_os(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let setup = create_map(frame, (-165.0, -10.0), LEE, true);
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    Ok(setup)
}

pub(super) fn create_gs48(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let setup = create_map(frame, (-96.0, 39.0), GS48, true);
    frame.inverse_radius = Some(frame.ellipsoid.semi_major());
    frame.ellipsoid = Ellipsoid::sphere(SPHERE_RADIUS)?;
    Ok(setup)
}

pub(super) fn create_alsk(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    create_fixed(frame, (-152.0, 64.0), ALASKA_ELLIPSOID, ALASKA_SPHERE)
}

pub(super) fn create_gs50(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    create_fixed(frame, (-120.0, 45.0), GS50_ELLIPSOID, GS50_SPHERE)
}
