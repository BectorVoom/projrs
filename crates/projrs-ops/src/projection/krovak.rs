// Upstream: PROJ/src/projections/krovak.cpp

//! The names of the variables follow B. Veverka, "Krovak's projection and its use for
//! the Czech Republic and the Slovak Republic".

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use projrs_core::float_math::{asin, atan, atan2, cos, pow, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_value};
use crate::step::Setup;

/// Azimuth of the centre line, as 90° minus `ad`.
const UQ: f64 = 1.04216856380474;
/// Latitude of the pseudo standard parallel, 78°30' N.
const S0: f64 = 1.37008346281555;
/// Convergence of the latitude.
const TOLERANCE: f64 = 1e-15;
const MAX_ITERATIONS: usize = 100;
/// Semi-major axis and squared eccentricity of the Bessel ellipsoid, which is always
/// used.
const BESSEL: (f64, f64) = (6_377_397.155, 0.006674372230614);
/// 49°30' N, the usual latitude of origin.
const DEFAULT_LATITUDE: f64 = 0.863937979737193;
/// 42°30' E of Ferro, the usual central meridian, and the longitude of Ferro.
const DEFAULT_LONGITUDE: (f64, f64) = (0.7417649320975901, 0.308341501185665);
const DEFAULT_SCALE: f64 = 0.9999;

/// The form of the Krovak projection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum KrovakForm {
    /// `krovak`.
    #[default]
    Original,
    /// `mod_krovak`, with a correction polynomial.
    Modified,
}

/// Krovak projection (`krovak`), and its modified form (`mod_krovak`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Krovak {
    alpha: f64,
    k: f64,
    n: f64,
    rho0: f64,
    ad: f64,
    eccentricity: f64,
    semi_major: f64,
    central_meridian: f64,
    false_easting: f64,
    false_northing: f64,
    form: KrovakForm,
    has_czech_axes: bool,
}

impl Krovak {
    /// Creates the projection for a frame. With `has_czech_axes`, the coordinates are
    /// westing and southing instead of easting and northing.
    ///
    /// # Errors
    /// Returns an error if the latitude of origin is -90°.
    pub fn new(
        frame: &Frame,
        form: KrovakForm,
        has_czech_axes: bool,
    ) -> Result<Self, OperationError> {
        let es = frame.ellipsoid.eccentricity_squared();
        let e = frame.ellipsoid.eccentricity();
        let phi0 = frame.origin_latitude;
        let alpha = (1.0 + (es * pow(cos(phi0), 4.0)) / (1.0 - es)).sqrt();
        let u0 = asin(sin(phi0) / alpha);
        let g = pow(
            (1.0 + e * sin(phi0)) / (1.0 - e * sin(phi0)),
            alpha * e / 2.0,
        );
        let tan_half = tan(phi0 / 2.0 + FRAC_PI_4);
        if tan_half == 0.0 {
            return Err(invalid_value("lat_0", phi0, "must not be -90°"));
        }
        let n0 = (1.0 - es).sqrt() / (1.0 - es * pow(sin(phi0), 2.0));
        Ok(Self {
            alpha,
            k: tan(u0 / 2.0 + FRAC_PI_4) / pow(tan_half, alpha) * g,
            n: sin(S0),
            rho0: frame.scale * n0 / tan(S0),
            ad: FRAC_PI_2 - UQ,
            eccentricity: e,
            semi_major: frame.ellipsoid.semi_major(),
            central_meridian: frame.central_meridian,
            false_easting: frame.false_easting,
            false_northing: frame.false_northing,
            form,
            has_czech_axes,
        })
    }

    /// Changes between westing and southing, and easting and northing. The false origin
    /// is added later, with the sign for easting and northing.
    fn reverse_axes(&self, x: f64, y: f64) -> (f64, f64) {
        (
            -x - 2.0 * self.false_easting / self.semi_major,
            -y - 2.0 * self.false_northing / self.semi_major,
        )
    }

    /// The correction of the modified form, for a southing and a westing.
    fn correction(&self, southing: f64, westing: f64) -> (f64, f64) {
        const X0: f64 = 1089000.0;
        const Y0: f64 = 654000.0;
        const C1: f64 = 2.946529277E-02;
        const C2: f64 = 2.515965696E-02;
        const C3: f64 = 1.193845912E-07;
        const C4: f64 = -4.668270147E-07;
        const C5: f64 = 9.233980362E-12;
        const C6: f64 = 1.523735715E-12;
        const C7: f64 = 1.696780024E-18;
        const C8: f64 = 4.408314235E-18;
        const C9: f64 = -8.331083518E-24;
        const C10: f64 = -3.689471323E-24;

        let xr = southing * self.semi_major - X0;
        let yr = westing * self.semi_major - Y0;
        let xr2 = xr * xr;
        let yr2 = yr * yr;
        let xr4 = xr2 * xr2;
        let yr4 = yr2 * yr2;
        let dx = C1 + C3 * xr - C4 * yr - 2.0 * C6 * xr * yr
            + C5 * (xr2 - yr2)
            + C7 * xr * (xr2 - 3.0 * yr2)
            - C8 * yr * (3.0 * xr2 - yr2)
            + 4.0 * C9 * xr * yr * (xr2 - yr2)
            + C10 * (xr4 + yr4 - 6.0 * xr2 * yr2);
        let dy = C2
            + C3 * yr
            + C4 * xr
            + 2.0 * C5 * xr * yr
            + C6 * (xr2 - yr2)
            + C8 * xr * (xr2 - 3.0 * yr2)
            + C7 * yr * (3.0 * xr2 - yr2)
            - 4.0 * C10 * xr * yr * (xr2 - yr2)
            + C9 * (xr4 + yr4 - 6.0 * xr2 * yr2);
        (dx / self.semi_major, dy / self.semi_major)
    }
}

impl Projection for Krovak {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let e = self.eccentricity;
        let gfi = pow(
            (1.0 + e * sin(latitude)) / (1.0 - e * sin(latitude)),
            self.alpha * e / 2.0,
        );
        let u = 2.0
            * (atan(self.k * pow(tan(latitude / 2.0 + FRAC_PI_4), self.alpha) / gfi) - FRAC_PI_4);
        let deltav = -longitude * self.alpha;
        let s = asin(cos(self.ad) * sin(u) + sin(self.ad) * cos(u) * cos(deltav));
        let cos_s = cos(s);
        if cos_s < 1e-12 {
            return Ok((0.0, 0.0));
        }
        let d = asin(cos(u) * sin(deltav) / cos_s);
        let eps = self.n * d;
        let rho = self.rho0 * pow(tan(S0 / 2.0 + FRAC_PI_4), self.n)
            / pow(tan(s / 2.0 + FRAC_PI_4), self.n);
        let mut southing = rho * cos(eps);
        let mut westing = rho * sin(eps);
        if self.form == KrovakForm::Modified {
            let (dx, dy) = self.correction(southing, westing);
            southing -= dx;
            westing -= dy;
        }
        Ok(if self.has_czech_axes {
            (westing, southing)
        } else {
            self.reverse_axes(westing, southing)
        })
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let e = self.eccentricity;
        let (mut westing, mut southing) = if self.has_czech_axes {
            (x, y)
        } else {
            self.reverse_axes(x, y)
        };
        if self.form == KrovakForm::Modified {
            let (dx, dy) = self.correction(southing, westing);
            southing += dx;
            westing += dy;
        }
        let rho = (southing * southing + westing * westing).sqrt();
        let eps = atan2(westing, southing);
        let d = eps / sin(S0);
        let s = if rho == 0.0 {
            FRAC_PI_2
        } else {
            2.0 * (atan(pow(self.rho0 / rho, 1.0 / self.n) * tan(S0 / 2.0 + FRAC_PI_4)) - FRAC_PI_4)
        };
        let u = asin(cos(self.ad) * sin(s) - sin(self.ad) * cos(s) * cos(d));
        let deltav = asin(cos(s) * sin(d) / cos(u));
        // Upstream adds the central meridian and takes it away again.
        let longitude = self.central_meridian - deltav / self.alpha - self.central_meridian;
        let mut previous = u;
        for _ in 0..MAX_ITERATIONS {
            let latitude = 2.0
                * (atan(
                    pow(self.k, -1.0 / self.alpha)
                        * pow(tan(u / 2.0 + FRAC_PI_4), 1.0 / self.alpha)
                        * pow(
                            (1.0 + e * sin(previous)) / (1.0 - e * sin(previous)),
                            e / 2.0,
                        ),
                ) - FRAC_PI_4);
            if (previous - latitude).abs() < TOLERANCE {
                return Ok((longitude, latitude));
            }
            previous = latitude;
        }
        Err(TransformError::OutsideDomain)
    }
}

fn setup(
    parameters: &Parameters,
    frame: &mut Frame,
    form: KrovakForm,
) -> Result<Setup, OperationError> {
    frame.inverse_radius = Some(frame.ellipsoid.semi_major());
    frame.ellipsoid = Ellipsoid::from_eccentricity_squared(BESSEL.0, BESSEL.1)?;
    if !parameters.has("lat_0") {
        frame.origin_latitude = DEFAULT_LATITUDE;
    }
    if !parameters.has("lon_0") {
        frame.central_meridian = DEFAULT_LONGITUDE.0 - DEFAULT_LONGITUDE.1;
    }
    if !parameters.has("k") && !parameters.has("k_0") {
        frame.scale = DEFAULT_SCALE;
    }
    let has_czech_axes = parameters.has("czech");
    Ok(relative_setup(Krovak::new(frame, form, has_czech_axes)?))
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(parameters, frame, KrovakForm::Original)
}

pub(super) fn create_modified(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    setup(parameters, frame, KrovakForm::Modified)
}
