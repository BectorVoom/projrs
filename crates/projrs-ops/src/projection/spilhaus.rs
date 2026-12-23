// Upstream: PROJ/src/projections/spilhaus.cpp
use std::f64::consts::{PI, TAU};

use projrs_core::float_math::{asinh, atan, atan2, atanh, cos, sin, sinh, tan};
use projrs_core::latitude::{atan2_or_zero, clamped_asin, tan_latitude_from_sinh_isometric};
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::{Adams, Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Default center and angles in degrees, from
/// <https://github.com/OSGeo/PROJ/issues/1851>.
const DEFAULT_LONGITUDE: f64 = 66.949_701_98;
const DEFAULT_LATITUDE: f64 = -49.563_716_78;
const DEFAULT_AZIMUTH: f64 = 40.178_234_82;
const DEFAULT_ROTATION: f64 = 45.0;

/// Spilhaus projection (`spilhaus`): the oceans in an oblique Adams world in a
/// square II.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spilhaus {
    cos_alpha: f64,
    sin_alpha: f64,
    beta: f64,
    lambda_0: f64,
    conformal_distortion: f64,
    cos_rotation: f64,
    sin_rotation: f64,
    scale: f64,
    eccentricity: f64,
}

/// The conformal latitude (`pj_conformal_lat`).
fn conformal_latitude(phi: f64, e: f64) -> f64 {
    if e == 0.0 {
        return phi;
    }
    let sphi = sin(phi);
    let cphi = cos(phi);
    atan(sinh(asinh(sphi / cphi) - e * atanh(e * sphi)))
}

impl Spilhaus {
    /// Creates the projection from the latitude of the center, the azimuth and
    /// rotation in radians, and the scale factor.
    #[must_use]
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        azimuth: f64,
        rotation: f64,
        scale: f64,
    ) -> Self {
        let phi0 = origin_latitude;
        let e = ellipsoid.eccentricity();
        let es = ellipsoid.eccentricity_squared();
        let center = conformal_latitude(phi0, e);
        let sin_alpha = -cos(center) * cos(azimuth);
        Self {
            cos_rotation: cos(rotation),
            sin_rotation: sin(rotation),
            sin_alpha,
            cos_alpha: (1.0 - sin_alpha * sin_alpha).sqrt(),
            lambda_0: atan2(tan(azimuth), -sin(center)),
            beta: PI + atan2(-sin(azimuth), -tan(center)),
            conformal_distortion: cos(phi0)
                / (1.0 - es * sin(phi0) * sin(phi0)).sqrt()
                / cos(center),
            scale,
            eccentricity: e,
        }
    }
}

impl Projection for Spilhaus {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi_c = conformal_latitude(latitude, self.eccentricity);
        let cosphi_c = cos(phi_c);
        let sinphi_c = sin(phi_c);
        let coslam = cos(longitude - self.lambda_0);
        let sinlam = sin(longitude - self.lambda_0);

        // Snyder, formulas 5-7 and 5-8b.
        let phi = clamped_asin(self.sin_alpha * sinphi_c - self.cos_alpha * cosphi_c * coslam)?;
        let mut lam = self.beta
            + atan2(
                cosphi_c * sinlam,
                self.sin_alpha * cosphi_c * coslam + self.cos_alpha * sinphi_c,
            );
        while lam > PI {
            lam -= TAU;
        }
        while lam < -PI {
            lam += TAU;
        }

        let (x, y) = Adams::world_2().project(lam, phi)?;
        let factor = self.conformal_distortion * self.scale;
        Ok((
            -(x * self.cos_rotation + y * self.sin_rotation) * factor,
            -(x * -self.sin_rotation + y * self.cos_rotation) * factor,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let factor = 1.0 / (self.conformal_distortion * self.scale);
        let adams_x = -(x * self.cos_rotation + y * -self.sin_rotation) * factor;
        let adams_y = -(x * self.sin_rotation + y * self.cos_rotation) * factor;
        let (lam, phi) = Adams::world_2().unproject(adams_x, adams_y)?;

        let cosphi_s = cos(phi);
        let sinphi_s = sin(phi);
        let coslam_s = cos(lam - self.beta);
        let sinlam_s = sin(lam - self.beta);

        // The conformal latitude.
        let chi = clamped_asin(self.sin_alpha * sinphi_s + self.cos_alpha * cosphi_s * coslam_s)?;
        let lam = self.lambda_0
            + atan2_or_zero(
                cosphi_s * sinlam_s,
                self.sin_alpha * cosphi_s * coslam_s - self.cos_alpha * sinphi_s,
            );
        let phi = if self.eccentricity == 0.0 {
            chi
        } else {
            atan(tan_latitude_from_sinh_isometric(
                tan(chi),
                self.eccentricity,
            )?)
        };
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    if !parameters.has("lon_0") {
        frame.central_meridian = DEFAULT_LONGITUDE * DEG_TO_RAD;
    }
    if !parameters.has("lat_0") {
        frame.origin_latitude = DEFAULT_LATITUDE * DEG_TO_RAD;
    }
    let azimuth = parameters
        .angle("azi")?
        .unwrap_or(DEFAULT_AZIMUTH * DEG_TO_RAD);
    let rotation = parameters
        .angle("rot")?
        .unwrap_or(DEFAULT_ROTATION * DEG_TO_RAD);
    Ok(relative_setup(Spilhaus::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        azimuth,
        rotation,
        frame.scale,
    )))
}
