// Upstream: PROJ/src/projections/ortho.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::float_math::{acos, asin, atan2, cos, hypot, sin};
use projrs_core::normalize_longitude;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TOLERANCE: f64 = 1e-10;
/// How far a point may be outside of the ellipse at the rim of the map.
const RIM_TOLERANCE: f64 = 1e-11;
const CONVERGENCE: f64 = 1e-12;
const MAX_ITERATIONS: usize = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Aspect {
    NorthPole,
    SouthPole,
    Equator,
    Oblique,
}

/// Orthographic projection (`ortho`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orthographic {
    aspect: Aspect,
    origin_latitude: f64,
    sinph0: f64,
    cosph0: f64,
    /// Radius of curvature at the origin.
    nu0: f64,
    /// Offset and scale that make the rim of the map a circle.
    y_shift: f64,
    y_scale: f64,
    sin_alpha: f64,
    cos_alpha: f64,
    scale: f64,
    /// Semi-major axis over semi-minor axis.
    axis_ratio: f64,
    eccentricity_squared: f64,
}

impl Orthographic {
    /// Creates the projection. `alpha` turns the map. Angles are in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, alpha: f64, scale: f64) -> Self {
        let phi0 = origin_latitude;
        let es = ellipsoid.eccentricity_squared();
        let sinph0 = sin(phi0);
        let cosph0 = cos(phi0);
        let nu0 = 1.0 / (1.0 - es * sinph0 * sinph0).sqrt();
        Self {
            aspect: if (phi0.abs() - FRAC_PI_2).abs() <= TOLERANCE {
                if phi0 < 0.0 {
                    Aspect::SouthPole
                } else {
                    Aspect::NorthPole
                }
            } else if phi0.abs() > TOLERANCE {
                Aspect::Oblique
            } else {
                Aspect::Equator
            },
            origin_latitude,
            sinph0,
            cosph0,
            nu0,
            y_shift: es * nu0 * sinph0 * cosph0,
            y_scale: 1.0 / (1.0 - es * cosph0 * cosph0).sqrt(),
            sin_alpha: sin(alpha),
            cos_alpha: cos(alpha),
            scale,
            axis_ratio: ellipsoid.semi_major() / ellipsoid.semi_minor(),
            eccentricity_squared: es,
        }
    }

    fn project_sphere(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cosphi = cos(latitude);
        let coslam = cos(longitude);
        let sinphi = sin(latitude);
        let (is_hidden, y) = match self.aspect {
            Aspect::Equator => (cosphi * coslam < -TOLERANCE, sinphi),
            // The product of the normals at the point and at the center of the map.
            Aspect::Oblique => (
                self.sinph0 * sinphi + self.cosph0 * cosphi * coslam < -TOLERANCE,
                self.cosph0 * sinphi - self.sinph0 * cosphi * coslam,
            ),
            Aspect::NorthPole | Aspect::SouthPole => (
                (latitude - self.origin_latitude).abs() - TOLERANCE > FRAC_PI_2,
                cosphi
                    * if self.aspect == Aspect::NorthPole {
                        -coslam
                    } else {
                        coslam
                    },
            ),
        };
        if is_hidden {
            return Err(TransformError::OutsideDomain);
        }
        Ok((cosphi * sin(longitude), y))
    }

    /// The ellipsoidal formulas without rotation and scale (EPSG Guidance Note 7-2).
    fn project_ellipsoid(&self, [sinphi, cosphi, sinlam, coslam]: [f64; 4]) -> (f64, f64) {
        let es = self.eccentricity_squared;
        let nu = 1.0 / (1.0 - es * sinphi * sinphi).sqrt();
        (
            nu * cosphi * sinlam,
            nu * (sinphi * self.cosph0 - cosphi * self.sinph0 * coslam)
                + es * (self.nu0 * self.sinph0 - nu * sinphi) * self.cosph0,
        )
    }

    /// The spherical inverse without rotation and scale.
    fn unproject_sphere(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let rh = hypot(x, y);
        let mut sinc = rh;
        if sinc > 1.0 {
            if sinc - 1.0 > TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            sinc = 1.0;
        }
        let cosc = (1.0 - sinc * sinc).sqrt();
        if rh.abs() <= TOLERANCE {
            return Ok((0.0, self.origin_latitude));
        }
        let (sin_phi, x, y) = match self.aspect {
            Aspect::NorthPole => return Ok((atan2(x, -y), acos(sinc))),
            Aspect::SouthPole => return Ok((atan2(x, y), -acos(sinc))),
            Aspect::Equator => (y * sinc / rh, x * sinc, cosc * rh),
            Aspect::Oblique => {
                let sin_phi = cosc * self.sinph0 + y * sinc * self.cosph0 / rh;
                (
                    sin_phi,
                    x * (sinc * self.cosph0),
                    (cosc - self.sinph0 * sin_phi) * rh,
                )
            }
        };
        let latitude = if sin_phi.abs() >= 1.0 {
            FRAC_PI_2.copysign(sin_phi)
        } else {
            asin(sin_phi)
        };
        let longitude = if y != 0.0 || y.is_nan() {
            atan2(x, y)
        } else if x == 0.0 {
            0.0
        } else if x < 0.0 {
            -FRAC_PI_2
        } else {
            FRAC_PI_2
        };
        Ok((longitude, latitude))
    }

    fn unproject_ellipsoid(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match self.aspect {
            Aspect::NorthPole => self.unproject_pole(x, y, 1.0),
            Aspect::SouthPole => self.unproject_pole(x, y, -1.0),
            Aspect::Equator => self.unproject_equator(x, y),
            Aspect::Oblique => self.unproject_oblique(x, y),
        }
    }

    fn unproject_pole(&self, x: f64, y: f64, sign: f64) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let rh2 = x * x + y * y;
        let latitude = if rh2 >= 1.0 - 1e-15 {
            if rh2 - 1.0 > TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            0.0
        } else {
            acos((rh2 * (1.0 - es) / (1.0 - es * rh2)).sqrt()) * sign
        };
        Ok((atan2(x, y * -sign), latitude))
    }

    fn unproject_equator(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let sign = |value: f64| if value > 0.0 { 1.0 } else { -1.0 };
        let ellipse_y = y * self.axis_ratio;
        if x * x + ellipse_y * ellipse_y > 1.0 + RIM_TOLERANCE {
            return Err(TransformError::OutsideDomain);
        }
        let sinphi2 = if y == 0.0 {
            0.0
        } else {
            let ratio = (1.0 - es) / y;
            1.0 / (ratio * ratio + es)
        };
        if sinphi2 > 1.0 - RIM_TOLERANCE {
            return Ok((0.0, FRAC_PI_2 * sign(y)));
        }
        let latitude = asin(sinphi2.sqrt()) * sign(y);
        let sinlam = x * ((1.0 - es * sinphi2) / (1.0 - sinphi2)).sqrt();
        let longitude = if sinlam.abs() - 1.0 > -1e-15 {
            FRAC_PI_2 * sign(x)
        } else {
            asin(sinlam)
        };
        Ok((longitude, latitude))
    }

    fn unproject_oblique(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let es = self.eccentricity_squared;
        let circle_y = (y - self.y_shift) / self.y_scale;
        if x * x + circle_y * circle_y > 1.0 + RIM_TOLERANCE {
            return Err(TransformError::OutsideDomain);
        }
        let (mut longitude, mut latitude) = self.unproject_sphere(x, circle_y)?;
        for _ in 0..MAX_ITERATIONS {
            let cosphi = cos(latitude);
            let sinphi = sin(latitude);
            let coslam = cos(longitude);
            let sinlam = sin(longitude);
            let (new_x, new_y) = self.project_ellipsoid([sinphi, cosphi, sinlam, coslam]);
            let one_minus_es_sinphi2 = 1.0 - es * sinphi * sinphi;
            let nu = 1.0 / one_minus_es_sinphi2.sqrt();
            let rho = (1.0 - es) * nu / one_minus_es_sinphi2;
            let j11 = -rho * sinphi * sinlam;
            let j12 = nu * cosphi * coslam;
            let j21 = rho * (cosphi * self.cosph0 + sinphi * self.sinph0 * coslam);
            let j22 = nu * self.sinph0 * cosphi * sinlam;
            let d = j11 * j22 - j12 * j21;
            let dx = x - new_x;
            let dy = y - new_y;
            let dphi = (j22 * dx - j12 * dy) / d;
            let dlam = (-j21 * dx + j11 * dy) / d;
            latitude += dphi;
            if latitude > FRAC_PI_2 {
                latitude = FRAC_PI_2 - (latitude - FRAC_PI_2);
                longitude = normalize_longitude(longitude + PI);
            } else if latitude < -FRAC_PI_2 {
                latitude = -FRAC_PI_2 + (-FRAC_PI_2 - latitude);
                longitude = normalize_longitude(longitude + PI);
            }
            longitude += dlam;
            if dphi.abs() < CONVERGENCE && dlam.abs() < CONVERGENCE {
                return Ok((longitude, latitude));
            }
        }
        Err(TransformError::OutsideDomain)
    }
}

impl Projection for Orthographic {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (x, y) = if self.eccentricity_squared == 0.0 {
            self.project_sphere(longitude, latitude)?
        } else {
            let cosphi = cos(latitude);
            let sinphi = sin(latitude);
            let coslam = cos(longitude);
            let sinlam = sin(longitude);
            if self.sinph0 * sinphi + self.cosph0 * cosphi * coslam < -TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            self.project_ellipsoid([sinphi, cosphi, sinlam, coslam])
        };
        Ok((
            (x * self.cos_alpha - y * self.sin_alpha) * self.scale,
            (x * self.sin_alpha + y * self.cos_alpha) * self.scale,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (x, y) = (
            (self.cos_alpha * x + self.sin_alpha * y) / self.scale,
            (-self.sin_alpha * x + self.cos_alpha * y) / self.scale,
        );
        if self.eccentricity_squared == 0.0 {
            self.unproject_sphere(x, y)
        } else {
            self.unproject_ellipsoid(x, y)
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let alpha = parameters.angle("alpha")?.unwrap_or(0.0);
    let origin = frame.origin_latitude;
    let projection = Orthographic::new(&frame.ellipsoid, origin, alpha, frame.scale);
    Ok(relative_setup(projection))
}
