// Upstream: PROJ/src/projections/rouss.cpp
use projrs_core::float_math::{cos, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::meridian_series::MeridianSeries;
use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Roussilhe Stereographic projection (`rouss`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roussilhe {
    meridian: MeridianSeries,
    origin_distance: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    a4: f64,
    a5: f64,
    a6: f64,
    b1: f64,
    b2: f64,
    b3: f64,
    b4: f64,
    b5: f64,
    b6: f64,
    b7: f64,
    b8: f64,
    c1: f64,
    c2: f64,
    c3: f64,
    c4: f64,
    c5: f64,
    c6: f64,
    c7: f64,
    c8: f64,
    d1: f64,
    d2: f64,
    d3: f64,
    d4: f64,
    d5: f64,
    d6: f64,
    d7: f64,
    d8: f64,
    d9: f64,
    d10: f64,
    d11: f64,
    scale: f64,
    eccentricity_squared: f64,
}

impl Roussilhe {
    /// Creates the projection. Angles are in radians.
    pub fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, scale: f64) -> Self {
        let meridian = MeridianSeries::new(ellipsoid.eccentricity_squared());
        let sin_origin = sin(origin_latitude);
        let origin_distance = meridian.distance(origin_latitude, sin_origin, cos(origin_latitude));
        let es = ellipsoid.eccentricity_squared();
        let squared = es * sin_origin * sin_origin;
        let normal = 1.0 / (1.0 - squared).sqrt();
        let ratio_2 = (1.0 - squared) * (1.0 - squared) / (1.0 - es);
        let ratio_4 = ratio_2 * ratio_2;
        let tan_origin = tan(origin_latitude);
        let tan_2 = tan_origin * tan_origin;
        let c1 = ratio_2 / 4.0;
        let c2 = ratio_2 * (2.0 * tan_2 - 1.0 - 2.0 * squared) / 12.0;
        Self {
            meridian,
            origin_distance,
            a1: c1,
            a2: c2,
            a3: ratio_2 * tan_origin * (1.0 + 4.0 * tan_2) / (12.0 * normal),
            a4: ratio_4 / 24.0,
            a5: ratio_4 * (-1.0 + tan_2 * (11.0 + 12.0 * tan_2)) / 24.0,
            a6: ratio_4 * (-2.0 + tan_2 * (11.0 - 2.0 * tan_2)) / 240.0,
            b1: tan_origin / (2.0 * normal),
            b2: ratio_2 / 12.0,
            b3: ratio_2 * (1.0 + 2.0 * tan_2 - 2.0 * squared) / 4.0,
            b4: ratio_2 * tan_origin * (2.0 - tan_2) / (24.0 * normal),
            b5: ratio_2 * tan_origin * (5.0 + 4.0 * tan_2) / (8.0 * normal),
            b6: ratio_4 * (-2.0 + tan_2 * (-5.0 + 6.0 * tan_2)) / 48.0,
            b7: ratio_4 * (5.0 + tan_2 * (19.0 + 12.0 * tan_2)) / 24.0,
            b8: ratio_4 / 120.0,
            c1,
            c2,
            c3: ratio_2 * tan_origin * (1.0 + tan_2) / (3.0 * normal),
            c4: ratio_4 * (-3.0 + tan_2 * (34.0 + 22.0 * tan_2)) / 240.0,
            c5: ratio_4 * (4.0 + tan_2 * (13.0 + 12.0 * tan_2)) / 24.0,
            c6: ratio_4 / 16.0,
            c7: ratio_4 * tan_origin * (11.0 + tan_2 * (33.0 + tan_2 * 16.0)) / (48.0 * normal),
            c8: ratio_4 * tan_origin * (1.0 + tan_2 * 4.0) / (36.0 * normal),
            d1: tan_origin / (2.0 * normal),
            d2: ratio_2 / 12.0,
            d3: ratio_2 * (2.0 * tan_2 + 1.0 - 2.0 * squared) / 4.0,
            d4: ratio_2 * tan_origin * (1.0 + tan_2) / (8.0 * normal),
            d5: ratio_2 * tan_origin * (1.0 + tan_2 * 2.0) / (4.0 * normal),
            d6: ratio_4 * (1.0 + tan_2 * (6.0 + tan_2 * 6.0)) / 16.0,
            d7: ratio_4 * tan_2 * (3.0 + tan_2 * 4.0) / 8.0,
            d8: ratio_4 / 80.0,
            d9: ratio_4 * tan_origin * (-21.0 + tan_2 * (178.0 - tan_2 * 26.0)) / 720.0,
            d10: ratio_4 * tan_origin * (29.0 + tan_2 * (86.0 + tan_2 * 48.0)) / (96.0 * normal),
            d11: ratio_4 * tan_origin * (37.0 + tan_2 * 44.0) / (96.0 * normal),
            scale,
            eccentricity_squared: es,
        }
    }
}

impl Projection for Roussilhe {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cos_phi = cos(latitude);
        let sin_phi = sin(latitude);
        let es = self.eccentricity_squared;
        let s = self.meridian.distance(latitude, sin_phi, cos_phi) - self.origin_distance;
        let s2 = s * s;
        let al = longitude * cos_phi / (1.0 - es * sin_phi * sin_phi).sqrt();
        let al2 = al * al;
        let x = self.scale
            * al
            * (1.0 + s2 * (self.a1 + s2 * self.a4)
                - al2 * (self.a2 + s * self.a3 + s2 * self.a5 + al2 * self.a6));
        let y = self.scale
            * (al2 * (self.b1 + al2 * self.b4)
                + s * (1.0
                    + al2 * (self.b3 - al2 * self.b6)
                    + s2 * (self.b2 + s2 * self.b8)
                    + s * al2 * (self.b5 + s * self.b7)));
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let x = x / self.scale;
        let y = y / self.scale;
        let x2 = x * x;
        let y2 = y * y;
        let al = x
            * (1.0 - self.c1 * y2
                + x2 * (self.c2 + self.c3 * y - self.c4 * x2 + self.c5 * y2 - self.c7 * x2 * y)
                + y2 * (self.c6 * y2 - self.c8 * x2 * y));
        let s = self.origin_distance
            + y * (1.0 + y2 * (-self.d2 + self.d8 * y2))
            + x2 * (-self.d1
                + y * (-self.d3 + y * (-self.d5 + y * (-self.d7 + y * self.d11)))
                + x2 * (self.d4 + y * (self.d6 + y * self.d10) - x2 * self.d9));
        let latitude = self.meridian.latitude(s)?;
        let sin_phi = sin(latitude);
        let es = self.eccentricity_squared;
        let longitude = al * (1.0 - es * sin_phi * sin_phi).sqrt() / cos(latitude);
        Ok((longitude, latitude))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let _ = parameters;
    Ok(relative_setup(Roussilhe::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        frame.scale,
    )))
}
