// Upstream: PROJ/src/projections/vandg.cpp

use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{acos, asin, cos, tan};

use super::{Projection, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

const TOL: f64 = 1e-10;
const THIRD: f64 = 0.3333333333333333;
const C2_27: f64 = 0.07407407407407407;
const PI4_3: f64 = 4.188790204786391;
const PISQ: f64 = 9.869604401089358;
const TPISQ: f64 = 19.739208802178716;
const HPISQ: f64 = 4.934802200544679;

/// van der Grinten (I) projection (`vandg`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VanDerGrinten {
    /// Whether longitudes beyond 180° stay as they are (`+over`).
    pub is_over: bool,
}

impl Projection for VanDerGrinten {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let mut p2 = (latitude / FRAC_PI_2).abs();
        if (p2 - TOL) > 1.0 {
            return Err(TransformError::OutsideDomain);
        }
        let is_beyond = self.is_over && longitude.abs() > PI;
        let sign = if is_beyond { -1.0 } else { 1.0 };
        if p2 > 1.0 {
            p2 = 1.0;
        }
        if latitude.abs() <= TOL {
            Ok((longitude, 0.0))
        } else if longitude.abs() <= TOL || (p2 - 1.0).abs() < TOL {
            let mut y = PI * tan(0.5 * asin(p2));
            if latitude < 0.0 {
                y = -y;
            }
            Ok((0.0, y))
        } else {
            let al = 0.5 * sign * (PI / longitude - longitude / PI).abs();
            let al2 = al * al;
            let mut g = (1.0 - p2 * p2).sqrt();
            g = g / (p2 + g - 1.0);
            let g2 = g * g;
            let mut p2v = g * (2.0 / p2 - 1.0);
            p2v = p2v * p2v;
            let mut x = g - p2v;
            g = p2v + al2;
            x = PI * (al * x + (al2 * x * x - g * (g2 - p2v)).sqrt()).abs() / g;
            if longitude < 0.0 {
                x = -x;
            }
            let mut y = (x / PI).abs();
            y = 1.0 - y * (y + 2.0 * al);
            if y < -TOL {
                return Err(TransformError::OutsideDomain);
            }
            if y < 0.0 {
                y = 0.0;
            } else {
                y = y.sqrt() * if latitude < 0.0 { -PI } else { PI };
            }
            Ok((x, y))
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x2 = x * x;
        let ay = y.abs();
        if ay < TOL {
            let t = x2 * x2 + TPISQ * (x2 + HPISQ);
            let lam = if x.abs() <= TOL {
                0.0
            } else {
                0.5 * (x2 - PISQ + t.sqrt()) / x
            };
            return Ok((lam, 0.0));
        }
        let y2 = y * y;
        let r = x2 + y2;
        let r2 = r * r;
        let c1 = -PI * ay * (r + PISQ);
        let c3 = r2 + (2.0 * PI) * (ay * r + PI * (y2 + PI * (ay + FRAC_PI_2)));
        let mut c2 = c1 + PISQ * (r - 3.0 * y2);
        let c0 = PI * ay;
        c2 /= c3;
        let al = c1 / c3 - THIRD * c2 * c2;
        let m = 2.0 * (-THIRD * al).sqrt();
        let mut d = C2_27 * c2 * c2 * c2 + (c0 * c0 - THIRD * c2 * c1) / c3;
        let al_mul_m = al * m;
        if al_mul_m.abs() < 1e-16 {
            return Err(TransformError::OutsideDomain);
        }
        d = 3.0 * d / al_mul_m;
        let t = d.abs();
        if (t - TOL) <= 1.0 {
            let mut d = if t > 1.0 {
                if d > 0.0 { 0.0 } else { PI }
            } else {
                acos(d)
            };
            if r > PISQ {
                d = (2.0 * PI) - d;
            }
            let mut phi = PI * (m * cos(d * THIRD + PI4_3) - THIRD * c2);
            if y < 0.0 {
                phi = -phi;
            }
            let t = r2 + TPISQ * (x2 - y2 + HPISQ);
            let lam = if x.abs() <= TOL {
                0.0
            } else {
                0.5 * (r - PISQ + if t <= 0.0 { 0.0 } else { t.sqrt() }) / x
            };
            Ok((lam, phi))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    spherical_setup(
        frame,
        VanDerGrinten {
            is_over: frame.keeps_longitude_range,
        },
    )
}
