// Upstream: PROJ/src/projections/omerc.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use projrs_core::float_math::{asin, atan, atan2, cos, exp, ln, pow, sin, tan};
use projrs_core::latitude::{clamped_asin, exp_neg_isometric, latitude_from_exp_neg_isometric};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use projrs_core::normalize_longitude;

use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the setup angles, in radians.
const SETUP_TOLERANCE: f64 = 1e-7;
/// Tolerance of the forward domain check.
const DOMAIN_TOLERANCE: f64 = 1e-10;

/// Oblique Mercator projection (`omerc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObliqueMercator {
    a: f64,
    b: f64,
    quotient: f64,
    eccentricity: f64,
    ar_b: f64,
    br_a: f64,
    r_b: f64,
    sin_gamma: f64,
    cos_gamma: f64,
    sin_rot: f64,
    cos_rot: f64,
    v_pole_north: f64,
    v_pole_south: f64,
    u_0: f64,
    no_rotation: bool,
}

impl ObliqueMercator {
    /// Creates the projection from an azimuth of the center line.
    ///
    /// Either `alpha` (azimuth of the center line at the center) or `gamma`
    /// (azimuth at the latitude of origin) must be given. Angles are in
    /// radians. Returns the projection and its central meridian.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::fn_params_excessive_bools)] // Upstream takes both `no_off` and `no_rot`.
    pub fn from_azimuth(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
        alpha: Option<f64>,
        gamma: Option<f64>,
        central_meridian: f64,
        no_offset: bool,
        no_rotation: bool,
    ) -> Result<(Self, f64), OperationError> {
        if (origin_latitude.abs() - FRAC_PI_2).abs() <= SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_0",
                value: origin_latitude,
                requirement: "must not be a pole",
            });
        }
        let (b, a, quotient, d, base) = conformal_factors(ellipsoid, origin_latitude, scale);
        let (alpha, gamma_0, rotation) = match (alpha, gamma) {
            (Some(alpha), gamma) => {
                let gamma_0 = saturating_asin(sin(alpha) / d);
                (alpha, gamma_0, gamma.unwrap_or(alpha))
            }
            (None, Some(gamma)) => {
                let alpha =
                    clamped_asin(d * sin(gamma)).map_err(|_| OperationError::InvalidParameter {
                        parameter: "gamma",
                        value: gamma,
                        requirement: "must be within range",
                    })?;
                (alpha, gamma, gamma)
            }
            (None, None) => {
                return Err(OperationError::MissingParameter { parameter: "alpha" });
            }
        };
        // Upstream uses the factor before the `tsfn` multiplication here,
        // not the quotient itself.
        let central =
            central_meridian - saturating_asin(0.5 * (base - 1.0 / base) * tan(gamma_0)) / b;
        let offset = center_offset(a, b, d, alpha, origin_latitude, no_offset);
        Ok((
            Self::new(
                a,
                b,
                quotient,
                ellipsoid.eccentricity(),
                gamma_0,
                rotation,
                offset,
                no_rotation,
            ),
            central,
        ))
    }

    /// Creates the projection from two points on the center line.
    ///
    /// Longitudes and latitudes are in radians. Returns the projection and
    /// its central meridian.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    #[allow(clippy::too_many_arguments)]
    pub fn from_two_points(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
        first_longitude: f64,
        first_latitude: f64,
        second_longitude: f64,
        second_latitude: f64,
        no_rotation: bool,
    ) -> Result<(Self, f64), OperationError> {
        if first_latitude.abs() > FRAC_PI_2 - SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "must be less than 90°",
            });
        }
        if second_latitude.abs() > FRAC_PI_2 - SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_2",
                value: second_latitude,
                requirement: "must be less than 90°",
            });
        }
        if (first_latitude - second_latitude).abs() <= SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "must differ from lat_2",
            });
        }
        if first_latitude.abs() <= SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_latitude,
                requirement: "must differ from 0",
            });
        }
        if (origin_latitude.abs() - FRAC_PI_2).abs() <= SETUP_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_0",
                value: origin_latitude,
                requirement: "must not be a pole",
            });
        }
        let e = ellipsoid.eccentricity();
        let (b, a, quotient, d, _) = conformal_factors(ellipsoid, origin_latitude, scale);
        let h = pow(exp_neg_isometric(first_latitude, sin(first_latitude), e), b);
        let l = pow(
            exp_neg_isometric(second_latitude, sin(second_latitude), e),
            b,
        );
        let p = (l - h) / (l + h);
        if p == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "es",
                value: ellipsoid.eccentricity_squared(),
                requirement: "must not be one",
            });
        }
        let mut second = second_longitude;
        if first_longitude - second < -PI {
            second -= TAU;
        } else if first_longitude - second > PI {
            second += TAU;
        }
        let square = quotient * quotient;
        let central = normalize_longitude(
            0.5 * (first_longitude + second)
                - atan(
                    (square - l * h) / (square + l * h) * tan(0.5 * b * (first_longitude - second))
                        / p,
                ) / b,
        );
        let ratio = quotient / h;
        let denom = ratio - 1.0 / ratio;
        if denom == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "es",
                value: ellipsoid.eccentricity_squared(),
                requirement: "must not be one",
            });
        }
        let gamma_0 = atan(2.0 * sin(b * normalize_longitude(first_longitude - central)) / denom);
        let alpha = saturating_asin(d * sin(gamma_0));
        let offset = center_offset(a, b, d, alpha, origin_latitude, false);
        Ok((
            Self::new(a, b, quotient, e, gamma_0, alpha, offset, no_rotation),
            central,
        ))
    }

    /// Assembles the projection from the conformal factors.
    #[allow(clippy::too_many_arguments)]
    fn new(
        a: f64,
        b: f64,
        quotient: f64,
        eccentricity: f64,
        gamma_0: f64,
        rotation: f64,
        offset: f64,
        no_rotation: bool,
    ) -> Self {
        let r_b = 1.0 / b;
        let ar_b = a * r_b;
        Self {
            a,
            b,
            quotient,
            eccentricity,
            ar_b,
            br_a: 1.0 / ar_b,
            r_b,
            sin_gamma: sin(gamma_0),
            cos_gamma: cos(gamma_0),
            sin_rot: sin(rotation),
            cos_rot: cos(rotation),
            v_pole_north: ar_b * ln(tan(FRAC_PI_4 - 0.5 * gamma_0)),
            v_pole_south: ar_b * ln(tan(FRAC_PI_4 + 0.5 * gamma_0)),
            u_0: offset,
            no_rotation,
        }
    }
}

/// The conformal factors `B`, `A`, `E`, and `D`, plus the factor that
/// `E` multiplies (`F + D` upstream), needed for the central meridian.
fn conformal_factors(
    ellipsoid: &Ellipsoid,
    origin_latitude: f64,
    scale: f64,
) -> (f64, f64, f64, f64, f64) {
    let e = ellipsoid.eccentricity();
    let es = ellipsoid.eccentricity_squared();
    let one_es = ellipsoid.one_minus_eccentricity_squared();
    if origin_latitude.abs() > DOMAIN_TOLERANCE {
        let sin = sin(origin_latitude);
        let cos = cos(origin_latitude);
        let con = 1.0 - es * sin * sin;
        let cos_square = cos * cos;
        let b = (1.0 + es * cos_square * cos_square / one_es).sqrt();
        let a = b * scale * one_es.sqrt() / con;
        let d = b * one_es.sqrt() / (cos * con.sqrt());
        let mut f = d * d - 1.0;
        if f <= 0.0 {
            f = 0.0;
        } else {
            f = f.sqrt();
            if origin_latitude < 0.0 {
                f = -f;
            }
        }
        let base = f + d;
        let quotient = base * pow(exp_neg_isometric(origin_latitude, sin, e), b);
        (b, a, quotient, d, base)
    } else {
        (1.0 / one_es.sqrt(), scale, 1.0, 1.0, 1.0)
    }
}

/// The offset of the center (`u_0`).
fn center_offset(a: f64, b: f64, d: f64, alpha: f64, origin_latitude: f64, no_offset: bool) -> f64 {
    if no_offset {
        0.0
    } else {
        let offset = (a * (1.0 / b) * atan((d * d - 1.0).sqrt() / cos(alpha))).abs();
        if origin_latitude < 0.0 {
            -offset
        } else {
            offset
        }
    }
}

/// Clamped arcsine (`aasin`) that stays silent, as the unchecked uses do.
fn saturating_asin(value: f64) -> f64 {
    if value >= 1.0 {
        FRAC_PI_2
    } else if value <= -1.0 {
        -FRAC_PI_2
    } else {
        asin(value)
    }
}

impl Projection for ObliqueMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let (mut u, v);
        if (latitude.abs() - FRAC_PI_2).abs() > DOMAIN_TOLERANCE {
            let w = self.quotient
                / pow(
                    exp_neg_isometric(latitude, sin(latitude), self.eccentricity),
                    self.b,
                );
            let s = 0.5 * (w - 1.0 / w);
            let t = 0.5 * (w + 1.0 / w);
            let angle = sin(self.b * longitude);
            let test = (s * self.sin_gamma - angle * self.cos_gamma) / t;
            if (test.abs() - 1.0).abs() < DOMAIN_TOLERANCE {
                return Err(TransformError::OutsideDomain);
            }
            v = 0.5 * self.ar_b * ln((1.0 - test) / (1.0 + test));
            let temp = cos(self.b * longitude);
            if temp.abs() < SETUP_TOLERANCE {
                u = self.a * longitude;
            } else {
                u = self.ar_b * atan2(s * self.cos_gamma + angle * self.sin_gamma, temp);
            }
        } else {
            v = if latitude > 0.0 {
                self.v_pole_north
            } else {
                self.v_pole_south
            };
            u = self.ar_b * latitude;
        }
        if self.no_rotation {
            Ok((u, v))
        } else {
            u -= self.u_0;
            Ok((
                v * self.cos_rot + u * self.sin_rot,
                u * self.cos_rot - v * self.sin_rot,
            ))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (u, v) = if self.no_rotation {
            (x, y)
        } else {
            (
                y * self.cos_rot + x * self.sin_rot + self.u_0,
                x * self.cos_rot - y * self.sin_rot,
            )
        };
        let q = exp(-self.br_a * v);
        if q == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let s = 0.5 * (q - 1.0 / q);
        let t = 0.5 * (q + 1.0 / q);
        let angle = sin(self.br_a * u);
        let up = (angle * self.cos_gamma + s * self.sin_gamma) / t;
        if (up.abs() - 1.0).abs() < DOMAIN_TOLERANCE {
            Ok((0.0, if up < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 }))
        } else {
            let phi = self.quotient / ((1.0 + up) / (1.0 - up)).sqrt();
            let phi = latitude_from_exp_neg_isometric(pow(phi, self.r_b), self.eccentricity)?;
            Ok((
                -self.r_b
                    * atan2(
                        s * self.cos_gamma - angle * self.sin_gamma,
                        cos(self.br_a * u),
                    ),
                phi,
            ))
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let no_rotation = parameters.flag("no_rot")?;
    let alpha = parameters.angle("alpha")?;
    let gamma = parameters.angle("gamma")?;
    if alpha.is_some() || gamma.is_some() {
        let central = parameters.angle("lonc")?.unwrap_or(0.0);
        let no_offset = parameters.has("no_off") || parameters.has("no_uoff");
        let (projection, central) = ObliqueMercator::from_azimuth(
            &frame.ellipsoid,
            frame.origin_latitude,
            frame.scale,
            alpha,
            gamma,
            central,
            no_offset,
            no_rotation,
        )?;
        frame.central_meridian = central;
        Ok(relative_setup(projection))
    } else {
        let first_longitude = parameters.angle("lon_1")?.unwrap_or(0.0);
        let first_latitude = parameters.angle("lat_1")?.unwrap_or(0.0);
        let second_longitude = parameters.angle("lon_2")?.unwrap_or(0.0);
        let second_latitude = parameters.angle("lat_2")?.unwrap_or(0.0);
        let (projection, central) = ObliqueMercator::from_two_points(
            &frame.ellipsoid,
            frame.origin_latitude,
            frame.scale,
            first_longitude,
            first_latitude,
            second_longitude,
            second_latitude,
            no_rotation,
        )?;
        frame.central_meridian = central;
        Ok(relative_setup(projection))
    }
}
