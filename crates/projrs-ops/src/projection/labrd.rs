// Upstream: PROJ/src/projections/labrd.cpp
use std::f64::consts::FRAC_PI_4;

use projrs_core::float_math::{atan, cos, exp, ln, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_value};
use crate::step::Setup;

const CONVERGENCE: f64 = 1e-10;
const MAX_ITERATIONS: usize = 20;

/// Laborde projection for Madagascar (`labrd`). The names of the fields are those of
/// upstream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laborde {
    k_rg: f64,
    p0s: f64,
    a: f64,
    c: f64,
    ca: f64,
    cb: f64,
    cc: f64,
    cd: f64,
    eccentricity: f64,
    one_minus_es: f64,
    origin_latitude: f64,
    scale: f64,
}

impl Laborde {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if the latitude of origin is zero.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        azimuth: f64,
        scale: f64,
    ) -> Result<Self, OperationError> {
        let phi0 = origin_latitude;
        if phi0 == 0.0 {
            return Err(invalid_value("lat_0", phi0, "must not be zero"));
        }
        let e = ellipsoid.eccentricity();
        let one_minus_es = ellipsoid.one_minus_eccentricity_squared();
        let sinp = sin(phi0);
        let t = 1.0 - ellipsoid.eccentricity_squared() * sinp * sinp;
        let n = 1.0 / t.sqrt();
        let r = one_minus_es * n / t;
        let k_rg = scale * (n * r).sqrt();
        let p0s = atan((r / n).sqrt() * tan(phi0));
        let a = sinp / sin(p0s);
        let t = e * sinp;
        let c = 0.5 * e * a * ln((1.0 + t) / (1.0 - t))
            + -a * ln(tan(FRAC_PI_4 + 0.5 * phi0))
            + ln(tan(FRAC_PI_4 + 0.5 * p0s));
        let t = azimuth + azimuth;
        let cb = 1.0 / (12.0 * k_rg * k_rg);
        let ca = (1.0 - cos(t)) * cb;
        let cb = cb * sin(t);
        Ok(Self {
            k_rg,
            p0s,
            a,
            c,
            ca,
            cb,
            cc: 3.0 * (ca * ca - cb * cb),
            cd: 6.0 * ca * cb,
            eccentricity: e,
            one_minus_es,
            origin_latitude,
            scale,
        })
    }

    /// Latitude on the sphere that the projection uses.
    fn sphere_latitude(&self, latitude: f64) -> f64 {
        let e = self.eccentricity;
        let v1 = self.a * ln(tan(FRAC_PI_4 + 0.5 * latitude));
        let t = e * sin(latitude);
        let v2 = 0.5 * e * self.a * ln((1.0 + t) / (1.0 - t));
        2.0 * (atan(exp(v1 - v2 + self.c)) - FRAC_PI_4)
    }
}

impl Projection for Laborde {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let a = self.a;
        let ps = self.sphere_latitude(latitude);
        let i1 = ps - self.p0s;
        let cosps = cos(ps);
        let cosps2 = cosps * cosps;
        let sinps = sin(ps);
        let sinps2 = sinps * sinps;
        let i4 = a * cosps;
        let i2 = 0.5 * a * i4 * sinps;
        let i3 = i2 * a * a * (5.0 * cosps2 - sinps2) / 12.0;
        let i6 = i4 * a * a;
        let i5 = i6 * (cosps2 - sinps2) / 6.0;
        let i6 = i6 * (a * a * (5.0 * cosps2 * cosps2 + sinps2 * (sinps2 - 18.0 * cosps2)) / 120.0);
        let t = longitude * longitude;
        let x = self.k_rg * longitude * (i4 + t * (i5 + t * i6));
        let y = self.k_rg * (i1 + t * (i2 + t * i3));
        let x2 = x * x;
        let y2 = y * y;
        let v1 = 3.0 * x * y2 - x * x2;
        let v2 = y * y2 - 3.0 * x2 * y;
        Ok((
            x + (self.ca * v1 + self.cb * v2),
            y + (self.ca * v2 - self.cb * v1),
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x2 = x * x;
        let y2 = y * y;
        let v1 = 3.0 * x * y2 - x * x2;
        let v2 = y * y2 - 3.0 * x2 * y;
        let v3 = x * (5.0 * y2 * y2 + x2 * (-10.0 * y2 + x2));
        let v4 = y * (5.0 * x2 * x2 + y2 * (-10.0 * x2 + y2));
        let x = x + (-self.ca * v1 - self.cb * v2 + self.cc * v3 + self.cd * v4);
        let y = y + (self.cb * v1 - self.ca * v2 - self.cd * v3 + self.cc * v4);
        let ps = self.p0s + y / self.k_rg;
        let mut pe = ps + self.origin_latitude - self.p0s;
        // The last value counts, also if it has not converged.
        for _ in 0..MAX_ITERATIONS {
            let change = ps - self.sphere_latitude(pe);
            pe += change;
            if change.abs() < CONVERGENCE {
                break;
            }
        }
        let t = self.eccentricity * sin(pe);
        let t = 1.0 - t * t;
        let re = self.one_minus_es / (t * t.sqrt());
        let t = tan(ps);
        let t2 = t * t;
        let s = self.k_rg * self.k_rg;
        let d = re * self.scale * self.k_rg;
        let i7 = t / (2.0 * d);
        let i8 = t * (5.0 + 3.0 * t2) / (24.0 * d * s);
        let d = cos(ps) * self.k_rg * self.a;
        let i9 = 1.0 / d;
        let d = d * s;
        let i10 = (1.0 + 2.0 * t2) / (6.0 * d);
        let i11 = (5.0 + t2 * (28.0 + 24.0 * t2)) / (120.0 * d * s);
        let x2 = x * x;
        Ok((x * (i9 + x2 * (-i10 + x2 * i11)), pe + x2 * (-i7 + i8 * x2)))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let azimuth = parameters.angle("azi")?.unwrap_or(0.0);
    let origin = frame.origin_latitude;
    let projection = Laborde::new(&frame.ellipsoid, origin, azimuth, frame.scale)?;
    Ok(relative_setup(projection))
}
