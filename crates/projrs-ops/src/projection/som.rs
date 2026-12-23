// Upstream: PROJ/src/projections/som.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use projrs_core::float_math::{atan, cos, exp, ln, sin, tan};
use projrs_core::latitude::clamped_asin;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance of the forward and inverse walks.
const TOLERANCE: f64 = 1e-7;
/// Floor of the cosine of the inclination.
const MIN_COS_INCLINATION: f64 = 1e-9;
/// Half of pi over two (1.5 pi).
const THREE_HALF_PI: f64 = 4.71238898038469;
/// Two and a half pi.
const FIVE_HALF_PI: f64 = 7.853981633974483;

/// Space Oblique Mercator (`som`, `misrsom`, `lsat`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceObliqueMercator {
    a2: f64,
    a4: f64,
    b: f64,
    c1: f64,
    c3: f64,
    q: f64,
    t: f64,
    u: f64,
    w: f64,
    p22: f64,
    sin_inclination: f64,
    cos_inclination: f64,
    xj: f64,
    range_min: f64,
    range_max: f64,
    eccentricity_squared: f64,
    one_minus_es: f64,
}

impl SpaceObliqueMercator {
    /// Creates the projection. Angles are in radians.
    fn new(ellipsoid: &Ellipsoid, inclination: f64, period: f64, range_min: f64) -> Self {
        let es = ellipsoid.eccentricity_squared();
        let one_minus_es = 1.0 - es;
        let per_es = 1.0 / one_minus_es;
        let sin_inclination = sin(inclination);
        let mut cos_inclination = cos(inclination);
        if cos_inclination.abs() < MIN_COS_INCLINATION {
            cos_inclination = MIN_COS_INCLINATION;
        }
        let esc = es * cos_inclination * cos_inclination;
        let ess = es * sin_inclination * sin_inclination;
        let mut w = (1.0 - esc) * per_es;
        w = w * w - 1.0;
        let mut projection = Self {
            a2: 0.0,
            a4: 0.0,
            b: 0.0,
            c1: 0.0,
            c3: 0.0,
            q: ess * per_es,
            t: ess * (2.0 - es) * per_es * per_es,
            u: esc * per_es,
            w,
            p22: period,
            sin_inclination,
            cos_inclination,
            xj: one_minus_es * one_minus_es * one_minus_es,
            range_min,
            range_max: range_min + 2.0 * PI,
            eccentricity_squared: es,
            one_minus_es,
        };
        projection.series(0.0, 1.0);
        for lam in [9.0_f64, 27.0, 45.0, 63.0, 81.0] {
            projection.series(lam.to_radians(), 4.0);
        }
        for lam in [18.0_f64, 36.0, 54.0, 72.0] {
            projection.series(lam.to_radians(), 2.0);
        }
        projection.series(FRAC_PI_2, 1.0);
        projection.a2 /= 30.0;
        projection.a4 /= 60.0;
        projection.b /= 30.0;
        projection.c1 /= 15.0;
        projection.c3 /= 45.0;
        projection
    }

    /// Adds one term of the series setup.
    fn series(&mut self, lam: f64, mult: f64) {
        let sin_lam = sin(lam);
        let squared = sin_lam * sin_lam;
        let s = self.p22
            * self.sin_inclination
            * cos(lam)
            * ((1.0 + self.t * squared) / ((1.0 + self.w * squared) * (1.0 + self.q * squared)))
                .sqrt();
        let d_1 = 1.0 + self.q * squared;
        let h = ((1.0 + self.q * squared) / (1.0 + self.w * squared)).sqrt()
            * ((1.0 + self.w * squared) / (d_1 * d_1) - self.p22 * self.cos_inclination);
        let sq = (self.xj * self.xj + s * s).sqrt();
        let fc = mult * (h * self.xj - s * s) / sq;
        self.b += fc;
        self.a2 += fc * cos(lam + lam);
        self.a4 += fc * cos(lam * 4.0);
        let fc = mult * s * (h + self.xj) / sq;
        self.c1 += fc * cos(lam);
        self.c3 += fc * cos(lam * 3.0);
    }
}

impl Projection for SpaceObliqueMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        // Upstream clamps the same way; NaN stays NaN either way.
        let latitude = latitude.clamp(-FRAC_PI_2, FRAC_PI_2);
        let mut lampp = if latitude >= 0.0 {
            FRAC_PI_2
        } else {
            THREE_HALF_PI
        };
        let tan_latitude = tan(latitude);
        let mut lamt: f64;
        let mut lamdp: f64;
        let mut l: i32;
        let mut nn = 0;
        loop {
            let mut sav = lampp;
            let lamtp = longitude + self.p22 * lampp;
            let cl = cos(lamtp);
            let fac = if cl < 0.0 {
                lampp + sin(lampp) * FRAC_PI_2
            } else {
                lampp - sin(lampp) * FRAC_PI_2
            };
            l = 50;
            loop {
                lamt = longitude + self.p22 * sav;
                let c = cos(lamt);
                if c.abs() < TOLERANCE {
                    lamt -= TOLERANCE;
                }
                let xlam = (self.one_minus_es * tan_latitude * self.sin_inclination
                    + sin(lamt) * self.cos_inclination)
                    / c;
                lamdp = atan(xlam) + fac;
                if (sav.abs() - lamdp.abs()).abs() < TOLERANCE {
                    break;
                }
                sav = lamdp;
                if l == 0 {
                    // The counter runs out, as upstream's `for` does.
                    l = -1;
                    break;
                }
                l -= 1;
            }
            nn += 1;
            if l == 0 || nn >= 3 || (lamdp > self.range_min && lamdp < self.range_max) {
                break;
            }
            if lamdp <= self.range_min {
                lampp = FIVE_HALF_PI;
            } else if lamdp >= self.range_max {
                lampp = FRAC_PI_2;
            }
        }
        if l == 0 {
            // Upstream returns HUGE_VAL without an error; report the domain
            // error instead.
            return Err(TransformError::OutsideDomain);
        }
        let sin_phi = sin(latitude);
        let rotated = clamped_asin(
            (self.one_minus_es * self.cos_inclination * sin_phi
                - self.sin_inclination * cos(latitude) * sin(lamt))
                / (1.0 - self.eccentricity_squared * sin_phi * sin_phi).sqrt(),
        )?;
        let tan_rotated = ln(tan(FRAC_PI_4 + 0.5 * rotated));
        let sin_dp = sin(lamdp);
        let squared = sin_dp * sin_dp;
        let s = self.p22
            * self.sin_inclination
            * cos(lamdp)
            * ((1.0 + self.t * squared) / ((1.0 + self.w * squared) * (1.0 + self.q * squared)))
                .sqrt();
        let d = (self.xj * self.xj + s * s).sqrt();
        let x = self.b * lamdp + self.a2 * sin(2.0 * lamdp) + self.a4 * sin(lamdp * 4.0)
            - tan_rotated * s / d;
        let y = self.c1 * sin_dp + self.c3 * sin(lamdp * 3.0) + tan_rotated * self.xj / d;
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut lamdp = x / self.b;
        let mut nn = 50;
        let mut s: f64;
        loop {
            let sav = lamdp;
            let sin_dp = sin(lamdp);
            let squared = sin_dp * sin_dp;
            s = self.p22
                * self.sin_inclination
                * cos(lamdp)
                * ((1.0 + self.t * squared)
                    / ((1.0 + self.w * squared) * (1.0 + self.q * squared)))
                    .sqrt();
            lamdp = x + y * s / self.xj
                - self.a2 * sin(2.0 * lamdp)
                - self.a4 * sin(lamdp * 4.0)
                - s / self.xj * (self.c1 * sin(lamdp) + self.c3 * sin(lamdp * 3.0));
            lamdp /= self.b;
            // NaN fails the comparison, so the walk ends, as upstream.
            if (lamdp - sav).abs() < TOLERANCE {
                break;
            }
            nn -= 1;
            if nn == 0 {
                break;
            }
        }
        let sin_dp = sin(lamdp);
        let fac = exp((1.0 + s * s / self.xj / self.xj).sqrt()
            * (y - self.c1 * sin_dp - self.c3 * sin(lamdp * 3.0)));
        let rotated = 2.0 * (atan(fac) - FRAC_PI_4);
        let squared = sin_dp * sin_dp;
        if cos(lamdp).abs() < TOLERANCE {
            lamdp -= TOLERANCE;
        }
        let sin_rotated = sin(rotated);
        let squared_rotated = sin_rotated * sin_rotated;
        let denom = 1.0 - squared_rotated * (1.0 + self.u);
        if denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let per_es = 1.0 / self.one_minus_es;
        let mut lamt = atan(
            ((1.0 - squared_rotated * per_es) * tan(lamdp) * self.cos_inclination
                - sin_rotated
                    * self.sin_inclination
                    * ((1.0 + self.q * squared) * (1.0 - squared_rotated)
                        - squared_rotated * self.u)
                        .sqrt()
                    / cos(lamdp))
                / denom,
        );
        let sign_lam = if lamt >= 0.0 { 1.0 } else { -1.0 };
        let sign_cos = if cos(lamdp) >= 0.0 { 1.0 } else { -1.0 };
        lamt -= FRAC_PI_2 * (1.0 - sign_cos) * sign_lam;
        let longitude = lamt - self.p22 * lamdp;
        let latitude = if self.sin_inclination.abs() < TOLERANCE {
            clamped_asin(
                sin_rotated
                    / (self.one_minus_es * self.one_minus_es
                        + self.eccentricity_squared * squared_rotated)
                        .sqrt(),
            )?
        } else {
            atan(
                (tan(lamdp) * cos(lamt) - self.cos_inclination * sin(lamt))
                    / (self.one_minus_es * self.sin_inclination),
            )
        };
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let ascending = parameters.angle("asc_lon")?.unwrap_or(0.0);
    if ascending < -2.0 * PI || ascending > 2.0 * PI {
        return Err(OperationError::InvalidParameter {
            parameter: "asc_lon",
            value: ascending,
            requirement: "must be within [-2pi, 2pi]",
        });
    }
    let inclination = parameters.angle("inc_angle")?.unwrap_or(0.0);
    if inclination < 0.0 || inclination > PI {
        return Err(OperationError::InvalidParameter {
            parameter: "inc_angle",
            value: inclination,
            requirement: "must be within [0, pi]",
        });
    }
    let period = parameters.number("ps_rev").unwrap_or(0.0);
    if period < 0.0 {
        return Err(OperationError::InvalidParameter {
            parameter: "ps_rev",
            value: period,
            requirement: "must not be negative",
        });
    }
    frame.central_meridian = ascending;
    Ok(relative_setup(SpaceObliqueMercator::new(
        &frame.ellipsoid,
        inclination,
        period,
        0.0,
    )))
}

pub(super) fn create_misrsom(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let path = parameters.integer("path")?.unwrap_or(0);
    if path <= 0 || path > 233 {
        return Err(OperationError::InvalidParameter {
            parameter: "path",
            value: path as f64,
            requirement: "must be within [1, 233]",
        });
    }
    frame.central_meridian = 129.3056_f64.to_radians() - 2.0 * PI / 233.0 * path as f64;
    Ok(relative_setup(SpaceObliqueMercator::new(
        &frame.ellipsoid,
        98.30382_f64.to_radians(),
        98.88 / 1440.0,
        0.0,
    )))
}

pub(super) fn create_lsat(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let land = parameters.integer("lsat")?.unwrap_or(0);
    if land <= 0 || land > 5 {
        return Err(OperationError::InvalidParameter {
            parameter: "lsat",
            value: land as f64,
            requirement: "must be within [1, 5]",
        });
    }
    let limit = if land <= 3 { 251 } else { 233 };
    let path = parameters.integer("path")?.unwrap_or(0);
    if path <= 0 || path > limit {
        return Err(OperationError::InvalidParameter {
            parameter: "path",
            value: path as f64,
            requirement: "must be within range",
        });
    }
    let (ascending, period, inclination) = if land <= 3 {
        (
            128.87_f64.to_radians() - 2.0 * PI / 251.0 * path as f64,
            103.2669323,
            99.092_f64.to_radians(),
        )
    } else {
        (
            129.3_f64.to_radians() - 2.0 * PI / 233.0 * path as f64,
            98.8841202,
            98.2_f64.to_radians(),
        )
    };
    frame.central_meridian = ascending;
    Ok(relative_setup(SpaceObliqueMercator::new(
        &frame.ellipsoid,
        inclination,
        period / 1440.0,
        PI * (1.0 / 248.0 + 0.5161290322580645),
    )))
}
