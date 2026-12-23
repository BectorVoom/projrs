// Upstream: PROJ/src/projections/stere.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::device_program::{Aspect, ProjectionKind};
use projrs_core::float_math::{asin, atan, atan2, cos, hypot, pow, sin, tan};
use projrs_core::latitude::exp_neg_isometric;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, needs_eccentricity, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance that decides the mode.
const MODE_TOLERANCE: f64 = 1e-10;
/// Tolerance of the polar forward check on the sphere.
const POLE_TOLERANCE: f64 = 1e-8;
/// Most iterations of the ellipsoidal inverse.
const MAX_ITERATIONS: usize = 8;
/// Convergence of the ellipsoidal inverse.
const CONVERGENCE: f64 = 1e-10;

/// Orientation of the Stereographic projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    SouthPole,
    NorthPole,
    Oblique,
    Equatorial,
}

/// Stereographic projection (`stere`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stereographic {
    mode: Mode,
    scale: f64,
    sin_center: f64,
    cos_center: f64,
    origin: f64,
    eccentricity: f64,
}

impl Stereographic {
    /// Creates the projection. Angles are in radians.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
        true_scale_latitude: f64,
    ) -> Self {
        let e = ellipsoid.eccentricity();
        let es = ellipsoid.eccentricity_squared();
        let origin = origin_latitude.abs();
        let mode = if (origin - FRAC_PI_2).abs() < MODE_TOLERANCE {
            if origin_latitude < 0.0 {
                Mode::SouthPole
            } else {
                Mode::NorthPole
            }
        } else if origin > MODE_TOLERANCE {
            Mode::Oblique
        } else {
            Mode::Equatorial
        };
        let true_scale = true_scale_latitude.abs();
        if es != 0.0 {
            match mode {
                Mode::NorthPole | Mode::SouthPole => {
                    let scale = if (true_scale - FRAC_PI_2).abs() < MODE_TOLERANCE {
                        2.0 * scale / (pow(1.0 + e, 1.0 + e) * pow(1.0 - e, 1.0 - e)).sqrt()
                    } else {
                        let sin = sin(true_scale);
                        let scale = cos(true_scale) / exp_neg_isometric(true_scale, sin, e);
                        let scaled = sin * e;
                        scale / (1.0 - scaled * scaled).sqrt()
                    };
                    Self {
                        mode,
                        scale,
                        sin_center: 0.0,
                        cos_center: 0.0,
                        origin: origin_latitude,
                        eccentricity: e,
                    }
                }
                Mode::Oblique | Mode::Equatorial => {
                    let sin_origin = sin(origin_latitude);
                    let x =
                        2.0 * atan(conformal_factor(origin_latitude, sin_origin, e)) - FRAC_PI_2;
                    let scaled = sin_origin * e;
                    let scale = 2.0 * scale * cos(origin_latitude) / (1.0 - scaled * scaled).sqrt();
                    Self {
                        mode,
                        scale,
                        sin_center: sin(x),
                        cos_center: cos(x),
                        origin: origin_latitude,
                        eccentricity: e,
                    }
                }
            }
        } else {
            match mode {
                Mode::Oblique => Self {
                    mode,
                    scale: 2.0 * scale,
                    sin_center: sin(origin_latitude),
                    cos_center: cos(origin_latitude),
                    origin: origin_latitude,
                    eccentricity: 0.0,
                },
                Mode::Equatorial => Self {
                    mode,
                    scale: 2.0 * scale,
                    sin_center: 0.0,
                    cos_center: 0.0,
                    origin: origin_latitude,
                    eccentricity: 0.0,
                },
                Mode::NorthPole | Mode::SouthPole => Self {
                    mode,
                    scale: if (true_scale - FRAC_PI_2).abs() >= MODE_TOLERANCE {
                        cos(true_scale) / tan(FRAC_PI_4 - 0.5 * true_scale)
                    } else {
                        2.0 * scale
                    },
                    sin_center: 0.0,
                    cos_center: 0.0,
                    origin: origin_latitude,
                    eccentricity: 0.0,
                },
            }
        }
    }

    /// Creates the Universal Polar Stereographic projection (`ups`).
    ///
    /// # Errors
    /// Returns an error on a sphere, as upstream does.
    pub fn universal_polar(ellipsoid: &Ellipsoid, south: bool) -> Result<Self, OperationError> {
        if ellipsoid.is_sphere() {
            return Err(needs_eccentricity());
        }
        Ok(Self::new(
            ellipsoid,
            if south { -FRAC_PI_2 } else { FRAC_PI_2 },
            0.994,
            FRAC_PI_2,
        ))
    }

    /// Forward on the ellipsoid.
    fn forward_ellipsoidal(
        &self,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        let e = self.eccentricity;
        let coslam = cos(longitude);
        let sinlam = sin(longitude);
        let sinphi = sin(latitude);
        let (mut sinx, mut cosx) = (0.0, 0.0);
        if matches!(self.mode, Mode::Oblique | Mode::Equatorial) {
            let x = 2.0 * atan(conformal_factor(latitude, sinphi, e)) - FRAC_PI_2;
            sinx = sin(x);
            cosx = cos(x);
        }
        let (x, y) = match self.mode {
            Mode::Oblique => {
                let denom = self.cos_center
                    * (1.0 + self.sin_center * sinx + self.cos_center * cosx * coslam);
                if denom == 0.0 {
                    return Err(TransformError::OutsideDomain);
                }
                let a = self.scale / denom;
                (
                    a * cosx,
                    a * (self.cos_center * sinx - self.sin_center * cosx * coslam),
                )
            }
            Mode::Equatorial => {
                if 1.0 + cosx * coslam == 0.0 {
                    (0.0, f64::INFINITY)
                } else {
                    let a = self.scale / (1.0 + cosx * coslam);
                    (a * cosx, a * sinx)
                }
            }
            mode => {
                let (phi, coslam, sinphi) = match mode {
                    Mode::SouthPole => (-latitude, -coslam, -sinphi),
                    _ => (latitude, coslam, sinphi),
                };
                let x = if (phi - FRAC_PI_2).abs() < 1e-15 {
                    0.0
                } else {
                    self.scale * exp_neg_isometric(phi, sinphi, e)
                };
                (x, -x * coslam)
            }
        };
        Ok((x * sinlam, y))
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
        let sinlam = sin(longitude);
        match self.mode {
            Mode::Equatorial => {
                let mut y = 1.0 + cosphi * coslam;
                if y <= MODE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                y = self.scale / y;
                Ok((y * cosphi * sinlam, y * sinphi))
            }
            Mode::Oblique => {
                let mut y = 1.0 + self.sin_center * sinphi + self.cos_center * cosphi * coslam;
                if y <= MODE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                y = self.scale / y;
                Ok((
                    y * cosphi * sinlam,
                    y * (self.cos_center * sinphi - self.sin_center * cosphi * coslam),
                ))
            }
            mode => {
                let (phi, coslam) = match mode {
                    Mode::NorthPole => (-latitude, -coslam),
                    _ => (latitude, coslam),
                };
                if (phi - FRAC_PI_2).abs() < POLE_TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                let y = self.scale * tan(FRAC_PI_4 + 0.5 * phi);
                Ok((sinlam * y, y * coslam))
            }
        }
    }

    /// Inverse on the ellipsoid.
    fn inverse_ellipsoidal(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let e = self.eccentricity;
        let rho = hypot(x, y);
        let (mut xx, mut yy) = (x, y);
        let (tp, mut phi_l, halfpi, halfe) = match self.mode {
            Mode::Oblique | Mode::Equatorial => {
                let tp = 2.0 * atan2(rho * self.cos_center, self.scale);
                let cosphi = cos(tp);
                let sinphi = sin(tp);
                let phi_l = if rho == 0.0 {
                    asin(cosphi * self.sin_center)
                } else {
                    asin(cosphi * self.sin_center + (yy * sinphi * self.cos_center / rho))
                };
                let tp = tan(0.5 * (FRAC_PI_2 + phi_l));
                xx *= sinphi;
                yy = rho * self.cos_center * cosphi - yy * self.sin_center * sinphi;
                (tp, phi_l, FRAC_PI_2, 0.5 * e)
            }
            Mode::NorthPole => {
                yy = -yy;
                let tp = -rho / self.scale;
                (tp, FRAC_PI_2 - 2.0 * atan(tp), -FRAC_PI_2, -0.5 * e)
            }
            Mode::SouthPole => {
                let tp = -rho / self.scale;
                (tp, FRAC_PI_2 - 2.0 * atan(tp), -FRAC_PI_2, -0.5 * e)
            }
        };
        for _ in 0..MAX_ITERATIONS {
            let sinphi = e * sin(phi_l);
            let phi = 2.0 * atan(tp * pow((1.0 + sinphi) / (1.0 - sinphi), halfe)) - halfpi;
            if (phi_l - phi).abs() < CONVERGENCE {
                let phi = if self.mode == Mode::SouthPole {
                    -phi
                } else {
                    phi
                };
                let lam = if xx == 0.0 && yy == 0.0 {
                    0.0
                } else {
                    atan2(xx, yy)
                };
                return Ok((lam, phi));
            }
            phi_l = phi;
        }
        Err(TransformError::OutsideDomain)
    }

    /// Inverse on the sphere.
    fn inverse_spherical(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let rh = hypot(x, y);
        let c = 2.0 * atan(rh / self.scale);
        let sinc = sin(c);
        let cosc = cos(c);
        match self.mode {
            Mode::Equatorial => {
                // Upstream takes the plain arc sine here, so out-of-range
                // and non-finite inputs propagate instead of failing.
                let phi = if rh.abs() <= MODE_TOLERANCE {
                    0.0
                } else {
                    asin(y * sinc / rh)
                };
                let lam = if cosc != 0.0 || x != 0.0 {
                    atan2(x * sinc, cosc * rh)
                } else {
                    0.0
                };
                Ok((lam, phi))
            }
            Mode::Oblique => {
                // Upstream takes the plain arc sine here, so out-of-range
                // and non-finite inputs propagate instead of failing.
                let phi = if rh.abs() <= MODE_TOLERANCE {
                    self.origin
                } else {
                    asin(cosc * self.sin_center + y * sinc * self.cos_center / rh)
                };
                let c = cosc - self.sin_center * sin(phi);
                let lam = if c != 0.0 || x != 0.0 {
                    atan2(x * sinc * self.cos_center, c * rh)
                } else {
                    0.0
                };
                Ok((lam, phi))
            }
            Mode::NorthPole => {
                let y = -y;
                let phi = if rh.abs() <= MODE_TOLERANCE {
                    self.origin
                } else {
                    asin(cosc)
                };
                let lam = if x == 0.0 && y == 0.0 {
                    0.0
                } else {
                    atan2(x, y)
                };
                Ok((lam, phi))
            }
            Mode::SouthPole => {
                let phi = if rh.abs() <= MODE_TOLERANCE {
                    self.origin
                } else {
                    asin(-cosc)
                };
                let lam = if x == 0.0 && y == 0.0 {
                    0.0
                } else {
                    atan2(x, y)
                };
                Ok((lam, phi))
            }
        }
    }
}

impl Projection for Stereographic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity == 0.0 {
            self.forward_spherical(longitude, latitude)
        } else {
            self.forward_ellipsoidal(longitude, latitude)
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if self.eccentricity == 0.0 {
            self.inverse_spherical(x, y)
        } else {
            self.inverse_ellipsoidal(x, y)
        }
    }

    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        let aspect = match self.mode {
            Mode::NorthPole => Aspect::NorthPole,
            Mode::SouthPole => Aspect::SouthPole,
            Mode::Oblique => Aspect::Oblique,
            Mode::Equatorial => Aspect::Equatorial,
        };
        let kind = if self.eccentricity == 0.0 {
            ProjectionKind::StereographicSphere(aspect)
        } else {
            ProjectionKind::Stereographic(aspect)
        };
        let parameters = vec![
            self.scale,
            self.sin_center,
            self.cos_center,
            self.origin,
            self.eccentricity,
        ];
        Some((kind, parameters))
    }
}

/// The `ssfn_` factor of the setup.
fn conformal_factor(latitude: f64, sinphi: f64, eccentricity: f64) -> f64 {
    let scaled = sinphi * eccentricity;
    tan(0.5 * (FRAC_PI_2 + latitude)) * pow((1.0 - scaled) / (1.0 + scaled), 0.5 * eccentricity)
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let true_scale = parameters.angle("lat_ts")?.unwrap_or(FRAC_PI_2);
    Ok(relative_setup(Stereographic::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
        true_scale,
    )))
}

pub(super) fn create_ups(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    if frame.ellipsoid.is_sphere() {
        return Err(needs_eccentricity());
    }
    frame.origin_latitude = if parameters.flag("south")? {
        -FRAC_PI_2
    } else {
        FRAC_PI_2
    };
    frame.scale = 0.994;
    frame.false_easting = 2_000_000.0;
    frame.false_northing = 2_000_000.0;
    frame.central_meridian = 0.0;
    Ok(relative_setup(Stereographic::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
        FRAC_PI_2,
    )))
}
