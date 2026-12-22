// Upstream: PROJ/src/projections/aeqd.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::float_math::{atan2, cos, hypot, sin, tan};
use projrs_core::geodesic::Geodesic;
use projrs_core::latitude::{MeridianDistance, clamped_asin};
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the center and domain checks.
const CENTER_TOLERANCE: f64 = 1e-10;
/// Tolerance of the spherical antipode check.
const ANTIPODE_TOLERANCE: f64 = 1e-14;

/// Orientation of the Azimuthal Equidistant projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    NorthPole,
    SouthPole,
    Equatorial,
    Oblique,
}

/// Form of the Azimuthal Equidistant projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Spherical,
    Ellipsoidal,
    Guam,
}

/// Azimuthal Equidistant projection (`aeqd`).
#[derive(Clone, Copy, Debug)]
pub struct AzimuthalEquidistant {
    mode: Mode,
    form: Form,
    meridian: MeridianDistance,
    geodesic: Geodesic,
    origin: f64,
    sin_origin: f64,
    cos_origin: f64,
    polar_distance: f64,
    guam_origin: f64,
    eccentricity: f64,
    eccentricity_squared: f64,
}

impl AzimuthalEquidistant {
    /// Creates the projection. Angles are in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, guam: bool) -> Self {
        let mode = if (origin_latitude.abs() - FRAC_PI_2).abs() < CENTER_TOLERANCE {
            if origin_latitude < 0.0 {
                Mode::SouthPole
            } else {
                Mode::NorthPole
            }
        } else if origin_latitude.abs() < CENTER_TOLERANCE {
            Mode::Equatorial
        } else {
            Mode::Oblique
        };
        let (sin_origin, cos_origin) = match mode {
            Mode::SouthPole => (-1.0, 0.0),
            Mode::NorthPole => (1.0, 0.0),
            Mode::Equatorial => (0.0, 1.0),
            Mode::Oblique => (sin(origin_latitude), cos(origin_latitude)),
        };
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        let form = if ellipsoid.eccentricity_squared() == 0.0 {
            Form::Spherical
        } else if guam {
            Form::Guam
        } else {
            Form::Ellipsoidal
        };
        let (polar_distance, guam_origin) = match form {
            Form::Ellipsoidal => match mode {
                Mode::NorthPole => (meridian.distance(FRAC_PI_2, 1.0, 0.0), 0.0),
                Mode::SouthPole => (meridian.distance(-FRAC_PI_2, -1.0, 0.0), 0.0),
                Mode::Equatorial | Mode::Oblique => (0.0, 0.0),
            },
            Form::Guam => (
                0.0,
                meridian.distance(origin_latitude, sin_origin, cos_origin),
            ),
            Form::Spherical => (0.0, 0.0),
        };
        Self {
            mode,
            form,
            meridian,
            geodesic: Geodesic::new(1.0, ellipsoid.flattening()),
            origin: origin_latitude,
            sin_origin,
            cos_origin,
            polar_distance,
            guam_origin,
            eccentricity: ellipsoid.eccentricity(),
            eccentricity_squared: ellipsoid.eccentricity_squared(),
        }
    }

    /// Forward of the Guam form.
    fn forward_guam(&self, longitude: f64, latitude: f64) -> (f64, f64) {
        let cosphi = cos(latitude);
        let sinphi = sin(latitude);
        let t = 1.0 / (1.0 - self.eccentricity_squared * sinphi * sinphi).sqrt();
        (
            longitude * cosphi * t,
            self.meridian.distance(latitude, sinphi, cosphi) - self.guam_origin
                + 0.5 * longitude * longitude * cosphi * sinphi * t,
        )
    }

    /// Inverse of the Guam form.
    fn inverse_guam(&self, x: f64, y: f64) -> (f64, f64) {
        let half_square = 0.5 * x * x;
        let mut phi = self.origin;
        let mut t = 0.0;
        for _ in 0..3 {
            t = self.eccentricity * sin(phi);
            t = (1.0 - t * t).sqrt();
            phi = self
                .meridian
                .latitude(self.guam_origin + y - half_square * tan(phi) * t);
        }
        (x * t / cos(phi), phi)
    }

    /// Forward on the ellipsoid.
    fn forward_ellipsoidal(
        &self,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        match self.mode {
            Mode::NorthPole | Mode::SouthPole => {
                let coslam = if self.mode == Mode::NorthPole {
                    -cos(longitude)
                } else {
                    cos(longitude)
                };
                let rho = (self.polar_distance
                    - self
                        .meridian
                        .distance(latitude, sin(latitude), cos(latitude)))
                .abs();
                Ok((rho * sin(longitude), rho * coslam))
            }
            Mode::Equatorial | Mode::Oblique => {
                if longitude.abs() < CENTER_TOLERANCE
                    && (latitude - self.origin).abs() < CENTER_TOLERANCE
                {
                    return Ok((0.0, 0.0));
                }
                // The solver runs on the unit ellipsoid, so the distance is
                // already relative to the semi-major axis.
                let line = self.geodesic.inverse(
                    self.origin / DEG_TO_RAD,
                    0.0,
                    latitude / DEG_TO_RAD,
                    longitude / DEG_TO_RAD,
                );
                let azimuth = line.azimuth1 * DEG_TO_RAD;
                Ok((line.distance * sin(azimuth), line.distance * cos(azimuth)))
            }
        }
    }

    /// Inverse on the ellipsoid.
    fn inverse_ellipsoidal(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let distance = hypot(x, y);
        if distance < CENTER_TOLERANCE {
            return Ok((0.0, self.origin));
        }
        if matches!(self.mode, Mode::Oblique | Mode::Equatorial) {
            let azimuth = atan2(x, y) / DEG_TO_RAD;
            let end = self
                .geodesic
                .direct(self.origin / DEG_TO_RAD, 0.0, azimuth, distance);
            Ok((end.longitude * DEG_TO_RAD, end.latitude * DEG_TO_RAD))
        } else {
            let phi = self.meridian.latitude(if self.mode == Mode::NorthPole {
                self.polar_distance - distance
            } else {
                self.polar_distance + distance
            });
            let lam = atan2(x, if self.mode == Mode::NorthPole { -y } else { y });
            Ok((lam, phi))
        }
    }

    /// Forward on the sphere.
    fn forward_spherical(
        &self,
        longitude: f64,
        latitude: f64,
    ) -> Result<(f64, f64), TransformError> {
        if matches!(self.mode, Mode::Equatorial | Mode::Oblique) {
            let cosphi = cos(latitude);
            let sinphi = sin(latitude);
            let coslam = cos(longitude);
            let sinlam = sin(longitude);
            let cosphi_coslam = cosphi * coslam;
            // Deriving `sin(c)` with `hypot` and `c` with `atan2` keeps the
            // forward accurate near the antipode and near the center.
            let cosc = self.sin_origin * sinphi + self.cos_origin * cosphi_coslam;
            let t = self.cos_origin * sinphi - self.sin_origin * cosphi_coslam;
            let sinc = hypot(cosphi * sinlam, t);
            if cosc < ANTIPODE_TOLERANCE - 1.0 {
                return Err(TransformError::OutsideDomain);
            }
            // `c / sin(c)`, with limit 1 at the projection center.
            let k = if sinc == 0.0 {
                1.0
            } else {
                atan2(sinc, cosc) / sinc
            };
            Ok((k * cosphi * sinlam, k * t))
        } else {
            let coslam = cos(longitude);
            let sinlam = sin(longitude);
            let (mut phi, mut coslam) = (latitude, coslam);
            if self.mode == Mode::NorthPole {
                phi = -phi;
                coslam = -coslam;
            }
            if (phi - FRAC_PI_2).abs() < CENTER_TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            let y = FRAC_PI_2 + phi;
            Ok((y * sinlam, y * coslam))
        }
    }

    /// Inverse on the sphere.
    fn inverse_spherical(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut radius = hypot(x, y);
        if radius > PI {
            if radius - CENTER_TOLERANCE > PI {
                return Err(TransformError::OutsideDomain);
            }
            radius = PI;
        } else if radius < CENTER_TOLERANCE {
            return Ok((0.0, self.origin));
        }
        if matches!(self.mode, Mode::Oblique | Mode::Equatorial) {
            let sinc = sin(radius);
            let cosc = cos(radius);
            let (mut x, mut y) = (x, y);
            let phi = if self.mode == Mode::Equatorial {
                clamped_asin(y * sinc / radius)?
            } else {
                clamped_asin(cosc * self.sin_origin + y * sinc * self.cos_origin / radius)?
            };
            if self.mode == Mode::Equatorial {
                x *= sinc;
                y = cosc * radius;
            } else {
                y = (cosc - self.sin_origin * sin(phi)) * radius;
                x *= sinc * self.cos_origin;
            }
            Ok((if y == 0.0 { 0.0 } else { atan2(x, y) }, phi))
        } else if self.mode == Mode::NorthPole {
            Ok((atan2(x, -y), FRAC_PI_2 - radius))
        } else {
            Ok((atan2(x, y), radius - FRAC_PI_2))
        }
    }
}

impl Projection for AzimuthalEquidistant {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        match self.form {
            Form::Guam => Ok(self.forward_guam(longitude, latitude)),
            Form::Spherical => self.forward_spherical(longitude, latitude),
            Form::Ellipsoidal => self.forward_ellipsoidal(longitude, latitude),
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match self.form {
            Form::Guam => Ok(self.inverse_guam(x, y)),
            Form::Spherical => self.inverse_spherical(x, y),
            Form::Ellipsoidal => self.inverse_ellipsoidal(x, y),
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(AzimuthalEquidistant::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        parameters.flag("guam")?,
    )))
}
