// Upstream: PROJ/src/projections/laea.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::device_program::{Aspect, ProjectionKind};
use projrs_core::float_math::{asin, atan2, cos, hypot, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the origin and domain checks.
const POLE_TOLERANCE: f64 = 1e-10;

/// Orientation of the Lambert Azimuthal Equal Area projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    NorthPole,
    SouthPole,
    Equatorial,
    Oblique,
}

/// Lambert Azimuthal Equal Area projection (`laea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LambertAzimuthalEqualArea {
    mode: Mode,
    authalic: AuthalicCoefficients,
    quotient_at_pole: f64,
    scaled_radius: f64,
    distance_factor: f64,
    x_factor: f64,
    y_factor: f64,
    sin_origin: f64,
    cos_origin: f64,
    sin_beta: f64,
    cos_beta: f64,
    origin: f64,
    eccentricity_squared: f64,
}

impl LambertAzimuthalEqualArea {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if the origin is out of range.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64) -> Result<Self, OperationError> {
        if origin_latitude.abs() > FRAC_PI_2 + POLE_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_0",
                value: origin_latitude,
                requirement: "must not exceed 90°",
            });
        }
        let mode = if (origin_latitude.abs() - FRAC_PI_2).abs() < POLE_TOLERANCE {
            if origin_latitude < 0.0 {
                Mode::SouthPole
            } else {
                Mode::NorthPole
            }
        } else if origin_latitude.abs() < POLE_TOLERANCE {
            Mode::Equatorial
        } else {
            Mode::Oblique
        };
        let authalic = AuthalicCoefficients::new(ellipsoid);
        let e = authalic.eccentricity();
        let one_es = authalic.one_minus_eccentricity_squared();
        let quotient_at_pole = AuthalicCoefficients::quotient(1.0, e, one_es);
        let sin_origin = sin(origin_latitude);
        let cos_origin = cos(origin_latitude);
        let (scaled_radius, distance_factor, x_factor, y_factor, sin_beta, cos_beta) = match mode {
            Mode::NorthPole | Mode::SouthPole => (0.0, 1.0, 0.0, 0.0, 0.0, 0.0),
            Mode::Equatorial => {
                let scaled_radius = (0.5 * quotient_at_pole).sqrt();
                (
                    scaled_radius,
                    1.0 / scaled_radius,
                    1.0,
                    0.5 * quotient_at_pole,
                    0.0,
                    0.0,
                )
            }
            Mode::Oblique => {
                let scaled_radius = (0.5 * quotient_at_pole).sqrt();
                let authalic_latitude = authalic.latitude(origin_latitude, sin_origin, cos_origin);
                let distance_factor = cos_origin
                    / ((1.0 - ellipsoid.eccentricity_squared() * sin_origin * sin_origin).sqrt()
                        * scaled_radius
                        * cos(authalic_latitude));
                let x_factor = scaled_radius * distance_factor;
                let y_factor = scaled_radius / distance_factor;
                (
                    scaled_radius,
                    distance_factor,
                    x_factor,
                    y_factor,
                    sin(authalic_latitude),
                    cos(authalic_latitude),
                )
            }
        };
        Ok(Self {
            mode,
            authalic,
            quotient_at_pole,
            scaled_radius,
            distance_factor,
            x_factor,
            y_factor,
            sin_origin,
            cos_origin,
            sin_beta,
            cos_beta,
            origin: origin_latitude,
            eccentricity_squared: ellipsoid.eccentricity_squared(),
        })
    }

    /// Forward on the ellipsoid.
    fn forward_ellipsoidal(
        &self,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        let coslam = cos(longitude);
        let sinlam = sin(longitude);
        let sinphi = sin(latitude);
        let cosphi = cos(latitude);
        let authalic_latitude = self.authalic.latitude(latitude, sinphi, cosphi);
        let q = sin(authalic_latitude) * self.quotient_at_pole;
        let (sinb, cosb) = match self.mode {
            Mode::Oblique | Mode::Equatorial => (sin(authalic_latitude), cos(authalic_latitude)),
            _ => (0.0, 0.0),
        };
        let (mut b, q) = match self.mode {
            Mode::Oblique => (
                1.0 + self.sin_beta * sinb + self.cos_beta * cosb * coslam,
                q,
            ),
            Mode::Equatorial => (1.0 + cosb * coslam, q),
            Mode::NorthPole => (FRAC_PI_2 + latitude, self.quotient_at_pole - q),
            Mode::SouthPole => (latitude - FRAC_PI_2, self.quotient_at_pole + q),
        };
        if b.abs() < POLE_TOLERANCE {
            return Err(TransformError::OutsideDomain);
        }
        match self.mode {
            Mode::Oblique => {
                b = (2.0 / b).sqrt();
                Ok((
                    self.x_factor * b * cosb * sinlam,
                    self.y_factor * b * (self.cos_beta * sinb - self.sin_beta * cosb * coslam),
                ))
            }
            Mode::Equatorial => {
                b = (2.0 / (1.0 + cosb * coslam)).sqrt();
                Ok((self.x_factor * b * cosb * sinlam, b * sinb * self.y_factor))
            }
            Mode::NorthPole | Mode::SouthPole => {
                if q >= 1e-15 {
                    b = q.sqrt();
                    Ok((
                        b * sinlam,
                        coslam * (if self.mode == Mode::SouthPole { b } else { -b }),
                    ))
                } else {
                    Ok((0.0, 0.0))
                }
            }
        }
    }

    /// Forward on the sphere.
    fn forward_spherical(
        &self,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        let sinphi = sin(latitude);
        let cosphi = cos(latitude);
        let coslam = cos(longitude);
        match self.mode {
            Mode::Equatorial => {
                let y = 1.0 + cosphi * coslam;
                if y <= POLE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                let y = (2.0 / y).sqrt();
                Ok((y * cosphi * sin(longitude), y * sinphi))
            }
            Mode::Oblique => {
                let y = 1.0 + self.sin_origin * sinphi + self.cos_origin * cosphi * coslam;
                if y <= POLE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                let y = (2.0 / y).sqrt();
                Ok((
                    y * cosphi * sin(longitude),
                    y * (self.cos_origin * sinphi - self.sin_origin * cosphi * coslam),
                ))
            }
            mode => {
                let (phi, coslam) = match mode {
                    Mode::NorthPole => (latitude, -coslam),
                    _ => (latitude, coslam),
                };
                if (phi + self.origin).abs() < POLE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                let y = FRAC_PI_2 * 0.5 - phi * 0.5;
                let y = 2.0
                    * (if mode == Mode::SouthPole {
                        cos(y)
                    } else {
                        sin(y)
                    });
                Ok((y * sin(longitude), y * coslam))
            }
        }
    }

    /// Inverse on the ellipsoid.
    fn inverse_ellipsoidal(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (x, y, ab) = match self.mode {
            Mode::Equatorial | Mode::Oblique => {
                let x = x / self.distance_factor;
                let y = y * self.distance_factor;
                let rho = hypot(x, y);
                if rho < POLE_TOLERANCE {
                    return Ok((0.0, self.origin));
                }
                let argument = 0.5 * rho / self.scaled_radius;
                if argument > 1.0 {
                    return Err(TransformError::OutsideDomain);
                }
                let angle = 2.0 * asin(argument);
                let sin_angle = sin(angle);
                let cos_angle = cos(angle);
                let x = x * sin_angle;
                if self.mode == Mode::Oblique {
                    let ab = cos_angle * self.sin_beta + y * sin_angle * self.cos_beta / rho;
                    let y = rho * self.cos_beta * cos_angle - y * self.sin_beta * sin_angle;
                    (x, y, ab)
                } else {
                    (x, rho * cos_angle, y * sin_angle / rho)
                }
            }
            mode => {
                let (x, y) = match mode {
                    Mode::NorthPole => (x, -y),
                    _ => (x, y),
                };
                let q = x * x + y * y;
                if q == 0.0 {
                    return Ok((0.0, self.origin));
                }
                let mut ab = 1.0 - q / self.quotient_at_pole;
                if mode == Mode::SouthPole {
                    ab = -ab;
                }
                (x, y, ab)
            }
        };
        Ok((atan2(x, y), self.authalic.inverse(asin(ab))))
    }

    /// Inverse on the sphere.
    fn inverse_spherical(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let rh = hypot(x, y);
        let mut phi = rh * 0.5;
        if phi > 1.0 {
            return Err(TransformError::OutsideDomain);
        }
        phi = 2.0 * asin(phi);
        let (sinz, cosz) = match self.mode {
            Mode::Oblique | Mode::Equatorial => (sin(phi), cos(phi)),
            _ => (0.0, 0.0),
        };
        let (mut x, mut y, mut phi) = (x, y, phi);
        match self.mode {
            Mode::Equatorial => {
                phi = if rh.abs() <= POLE_TOLERANCE {
                    0.0
                } else {
                    asin(y * sinz / rh)
                };
                x *= sinz;
                y = cosz * rh;
            }
            Mode::Oblique => {
                phi = if rh.abs() <= POLE_TOLERANCE {
                    self.origin
                } else {
                    asin(cosz * self.sin_origin + y * sinz * self.cos_origin / rh)
                };
                x *= sinz * self.cos_origin;
                y = (cosz - sin(phi) * self.sin_origin) * rh;
            }
            Mode::NorthPole => {
                y = -y;
                phi = FRAC_PI_2 - phi;
            }
            Mode::SouthPole => {
                phi -= FRAC_PI_2;
            }
        }
        let lam = if y == 0.0 && matches!(self.mode, Mode::Equatorial | Mode::Oblique) {
            0.0
        } else {
            atan2(x, y)
        };
        Ok((lam, phi))
    }
}

impl Projection for LambertAzimuthalEqualArea {
    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        let aspect = match self.mode {
            Mode::NorthPole => Aspect::NorthPole,
            Mode::SouthPole => Aspect::SouthPole,
            Mode::Equatorial => Aspect::Equatorial,
            Mode::Oblique => Aspect::Oblique,
        };
        if self.eccentricity_squared == 0.0 {
            let parameters = vec![self.sin_origin, self.cos_origin, self.origin];
            return Some((ProjectionKind::AzimuthalEqualAreaSphere(aspect), parameters));
        }
        let (has_series, numbers) = self.authalic.parts();
        let mut parameters = vec![
            self.scaled_radius,
            self.distance_factor,
            self.x_factor,
            self.y_factor,
            self.sin_beta,
            self.cos_beta,
            self.origin,
        ];
        parameters.extend(numbers);
        Some((
            ProjectionKind::AzimuthalEqualArea { aspect, has_series },
            parameters,
        ))
    }

    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity_squared == 0.0 {
            self.forward_spherical(longitude, latitude)
        } else {
            self.forward_ellipsoidal(longitude, latitude)
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity_squared == 0.0 {
            self.inverse_spherical(x, y)
        } else {
            self.inverse_ellipsoidal(x, y)
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(LambertAzimuthalEqualArea::new(
        &frame.ellipsoid,
        frame.origin_latitude,
    )?))
}
