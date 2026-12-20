// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! Describes a projection with another method that gives the same coordinates.

use std::f64::consts::{FRAC_PI_2, PI};

use super::{Conversion, codes};
use crate::datum::EllipsoidDefinition;
use crate::float_math::{acos, asin, cos, ln, pow, sin};
use crate::latitude::{exp_neg_isometric, parallel_radius};
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitOfMeasure};

/// Scales up to this much above 1 count as 1.
const SCALE_TOLERANCE: f64 = 1e-10;

impl Conversion {
    /// Returns the same conversion with another method, if there is one.
    ///
    /// This works between the two variants of Mercator, and between Lambert
    /// conformal conic with one and with two standard parallels. `code` is the
    /// EPSG code of the new method.
    #[must_use]
    pub fn to_method(&self, code: i32, ellipsoid: &EllipsoidDefinition) -> Option<Self> {
        use codes::{
            METHOD_LAMBERT_CONIC_CONFORMAL_1SP as CONIC_1SP,
            METHOD_LAMBERT_CONIC_CONFORMAL_2SP as CONIC_2SP,
            METHOD_MERCATOR_VARIANT_A as MERCATOR_A, METHOD_MERCATOR_VARIANT_B as MERCATOR_B,
        };
        let current = self.method().epsg_code()?;
        if current == code {
            return Some(self.clone());
        }
        let e2 = ellipsoid.squared_eccentricity();
        if e2 < 0.0 {
            return None;
        }
        match (current, code) {
            (MERCATOR_A, MERCATOR_B) => self.mercator_b(e2),
            (MERCATOR_B, MERCATOR_A) => self.mercator_a(e2),
            (CONIC_1SP, CONIC_2SP) => self.conic_with_two_parallels(e2, ellipsoid),
            (CONIC_2SP, CONIC_1SP) => self.conic_with_one_parallel(e2, ellipsoid),
            _ => None,
        }
    }

    /// The value of a parameter. A missing parameter counts as 0 without a unit.
    fn measure_or_zero(&self, code: i32) -> Measure {
        self.measure(code)
            .cloned()
            .unwrap_or_else(|| Measure::new(0.0, UnitOfMeasure::NONE))
    }

    fn si_value(&self, code: i32) -> f64 {
        self.measure(code).map_or(0.0, Measure::si_value)
    }

    fn mercator_b(&self, e2: f64) -> Option<Self> {
        if self.si_value(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN) != 0.0 {
            return None;
        }
        let k0 = self.scale()?;
        let parallel = if k0 >= 1.0 {
            0.0
        } else {
            acos(((1.0 - e2) / ((1.0 / (k0 * k0)) - e2)).sqrt())
        };
        let parallel = Measure::new(parallel, UnitOfMeasure::RADIAN);
        Self::from_method_code(
            ObjectProperties::default(),
            codes::METHOD_MERCATOR_VARIANT_B,
            vec![
                degrees(parallel.convert_to(&UnitOfMeasure::DEGREE)),
                self.measure_or_zero(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN),
                self.measure_or_zero(codes::PARAMETER_FALSE_EASTING),
                self.measure_or_zero(codes::PARAMETER_FALSE_NORTHING),
            ],
        )
        .ok()
    }

    fn mercator_a(&self, e2: f64) -> Option<Self> {
        let parallel = between_poles(self.si_value(codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL))?;
        Self::from_method_code(
            ObjectProperties::default(),
            codes::METHOD_MERCATOR_VARIANT_A,
            vec![
                degrees(0.0),
                self.measure_or_zero(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN),
                Measure::new(msfn(parallel, e2), UnitOfMeasure::SCALE_UNITY),
                self.measure_or_zero(codes::PARAMETER_FALSE_EASTING),
                self.measure_or_zero(codes::PARAMETER_FALSE_NORTHING),
            ],
        )
        .ok()
    }

    /// The scale factor, if it is above 0 and at most 1.
    fn scale(&self) -> Option<f64> {
        let k0 = self.si_value(codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN);
        (k0 > 0.0 && k0 <= 1.0 + SCALE_TOLERANCE).then_some(k0)
    }

    // The names follow EPSG Guidance Note 7-2, "Lambert Conic Conformal", and
    // Snyder, pages 106 to 109.
    #[allow(clippy::many_single_char_names)]
    fn conic_with_two_parallels(&self, e2: f64, ellipsoid: &EllipsoidDefinition) -> Option<Self> {
        let origin = self.measure_or_zero(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN);
        let phi0 = between_poles(origin.si_value())?;
        let k0 = self.scale()?;
        let ec = e2.sqrt();
        let m0 = msfn(phi0, e2);
        let t0 = tsfn(phi0, ec);
        let n = sin(phi0);
        if n.abs() < 1e-10 {
            return None;
        }
        let easting = self.measure_or_zero(codes::PARAMETER_FALSE_EASTING);
        let create = |origin: Measure, first: Measure, second: Measure, northing: Measure| {
            let longitude = self.measure_or_zero(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN);
            Self::from_method_code(
                ObjectProperties::default(),
                codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP,
                vec![origin, longitude, first, second, easting.clone(), northing],
            )
            .ok()
        };
        if (k0 - 1.0).abs() <= SCALE_TOLERANCE {
            return create(
                origin.clone(),
                origin.clone(),
                origin,
                self.measure_or_zero(codes::PARAMETER_FALSE_NORTHING),
            );
        }

        let k = k0 * m0 / pow(t0, n);
        let phi1 = asin(find_parallel_sin(n, Side::North, k, ec));
        let phi2 = asin(find_parallel_sin(n, Side::South, k, ec));
        let first = degrees(round_if_close(radians_to_degrees(phi1)));
        let second = degrees(round_if_close(radians_to_degrees(phi2)));

        // National systems use a round latitude and false northing. Find them
        // again if the latitude is close to a half degree, as for EPSG:2154.
        let northing = self.si_value(codes::PARAMETER_FALSE_NORTHING);
        let origin_degrees = origin.convert_to(&UnitOfMeasure::DEGREE);
        if (origin_degrees * 2.0 - (origin_degrees * 2.0 + 0.5).floor()).abs() < 0.2 {
            let rounded_origin = (origin_degrees * 2.0 + 0.5).floor() / 2.0;
            let m1 = msfn(phi1, e2);
            let t1 = tsfn(phi1, ec);
            let f = m1 / (n * pow(t1, n));
            let a = ellipsoid.semi_major_axis().si_value();
            let t_rounded = tsfn(rounded_origin / 180.0 * PI, ec);
            let correction = a * f * (pow(t_rounded, n) - pow(t0, n));
            let corrected = northing - correction;
            let rounded = (corrected + 0.5).floor();
            if (corrected - rounded).abs() < 1e-8 {
                return create(degrees(rounded_origin), first, second, metres(rounded));
            }
        }
        create(origin, first, second, metres(northing))
    }

    #[allow(clippy::many_single_char_names)]
    fn conic_with_one_parallel(&self, e2: f64, ellipsoid: &EllipsoidDefinition) -> Option<Self> {
        let phi_f = between_poles(self.si_value(codes::PARAMETER_LATITUDE_FALSE_ORIGIN))?;
        let phi1 = between_poles(self.si_value(codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL))?;
        let phi2 = between_poles(self.si_value(codes::PARAMETER_LATITUDE_2ND_STD_PARALLEL))?;
        let ec = e2.sqrt();
        let m1 = msfn(phi1, e2);
        let m2 = msfn(phi2, e2);
        let t1 = tsfn(phi1, ec);
        let t2 = tsfn(phi2, ec);
        let n_denominator = ln(t1) - ln(t2);
        let n = if n_denominator.abs() < 1e-10 {
            sin(phi1)
        } else {
            (ln(m1) - ln(m2)) / n_denominator
        };
        if n.abs() < 1e-10 {
            return None;
        }
        let f = m1 / (n * pow(t1, n));
        let phi0 = asin(n);
        let m0 = msfn(phi0, e2);
        let t0 = tsfn(phi0, ec);
        let f0 = m0 / (n * pow(t0, n));
        let k0 = f / f0;
        let a = ellipsoid.semi_major_axis().si_value();
        let t_f = tsfn(phi_f, ec);
        let correction = a * f * (pow(t_f, n) - pow(t0, n));
        let correction = if correction.abs() > 1e-8 {
            correction
        } else {
            0.0
        };
        Self::from_method_code(
            ObjectProperties::default(),
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP,
            vec![
                degrees(round_if_close(radians_to_degrees(phi0))),
                self.measure_or_zero(codes::PARAMETER_LONGITUDE_FALSE_ORIGIN),
                Measure::new(k0, UnitOfMeasure::SCALE_UNITY),
                self.measure_or_zero(codes::PARAMETER_EASTING_FALSE_ORIGIN),
                metres(self.si_value(codes::PARAMETER_NORTHING_FALSE_ORIGIN) + correction),
            ],
        )
        .ok()
    }
}

fn degrees(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn radians_to_degrees(value: f64) -> f64 {
    value / PI * 180.0
}

/// The latitude, if it is not at or beyond a pole.
fn between_poles(latitude: f64) -> Option<f64> {
    (latitude.abs() < FRAC_PI_2).then_some(latitude)
}

/// Rounds to a thousandth of a degree if the value is very close to one.
fn round_if_close(degrees: f64) -> f64 {
    let rounded = (degrees * 1000.0 + 0.5).floor();
    if (degrees * 1000.0 - rounded).abs() < 1e-8 {
        rounded / 1000.0
    } else {
        degrees
    }
}

fn msfn(phi: f64, e2: f64) -> f64 {
    parallel_radius(sin(phi), cos(phi), e2)
}

fn tsfn(phi: f64, ec: f64) -> f64 {
    exp_neg_isometric(phi, sin(phi), ec)
}

/// Is zero where `sin_phi` is the sine of a standard parallel.
fn parallel_error(sin_phi: f64, k: f64, ec: f64, n: f64) -> f64 {
    let x = sin_phi;
    let ecx = ec * x;
    (1.0 - x * x) / (1.0 - ecx * ecx)
        - k * k
            * pow(
                (1.0 - x) / (1.0 + x) * pow((1.0 + ecx) / (1.0 - ecx), ec),
                n,
            )
}

#[derive(Clone, Copy)]
enum Side {
    North,
    South,
}

/// Finds the sine of one standard parallel by halving the interval.
///
/// The error is positive at the origin and changes its sign once on each side.
fn find_parallel_sin(sin_phi0: f64, side: Side, k: f64, ec: f64) -> f64 {
    let (mut a, mut b, mut is_positive_at_a) = match side {
        Side::North => (sin_phi0, 1.0, true),
        Side::South => (-1.0, sin_phi0, false),
    };
    for _ in 0..100 {
        let c = (a + b) / 2.0;
        let error = parallel_error(c, k, ec, sin_phi0);
        if error == 0.0 || (b - a) < 1e-18 {
            return c;
        }
        if (error > 0.0 && is_positive_at_a) || (error < 0.0 && !is_positive_at_a) {
            a = c;
            is_positive_at_a = error > 0.0;
        } else {
            b = c;
        }
    }
    (a + b) / 2.0
}
