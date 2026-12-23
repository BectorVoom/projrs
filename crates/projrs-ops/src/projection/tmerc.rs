// Upstream: PROJ/src/projections/tmerc.cpp
use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::device_program::ProjectionKind;
use projrs_core::float_math::{asinh, atan2, cos, exp, hypot, sin, sinh, tan};
use projrs_core::latitude::{
    LatitudeConversion, LatitudeSeries, MeridianDistance, SERIES_ORDER, rectifying_radius,
};
use projrs_core::{Ellipsoid, TransformError};

use super::{
    Projection, needs_eccentricity, relative_setup, validate_origin_latitude, validate_scale,
};
use crate::OperationError;
use projrs_core::normalize_longitude;

use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::Setup;

/// Largest easting of the Poder/Engsager series, about 150° of longitude.
const MAX_NORMALIZED_EASTING: f64 = 2.623_395_162_778;

/// Algorithm for the ellipsoidal transverse Mercator projection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TransverseMercatorAlgorithm {
    /// Evenden/Snyder series. Fast, but accurate only near the central meridian.
    EvendenSnyder,
    /// Poder/Engsager series. Accurate far from the central meridian.
    #[default]
    PoderEngsager,
    /// Evenden/Snyder within about 3° of the central meridian, Poder/Engsager
    /// elsewhere. Falls back to Poder/Engsager for unusual parameters.
    Auto,
}

/// Transverse Mercator projection (`tmerc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransverseMercator(Variant);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Variant {
    Spherical(Spherical),
    Approximate(EvendenSnyder),
    Exact(PoderEngsager),
    Auto(EvendenSnyder, PoderEngsager),
}

impl TransverseMercator {
    /// Creates the projection. A sphere always uses the closed formulas.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        scale: f64,
        algorithm: TransverseMercatorAlgorithm,
    ) -> Result<Self, OperationError> {
        use TransverseMercatorAlgorithm as Algorithm;
        let scale = validate_scale(scale)?;
        let origin_latitude = validate_origin_latitude(origin_latitude)?;
        if ellipsoid.is_sphere() {
            return Ok(Self(Variant::Spherical(Spherical {
                origin_latitude,
                scale,
            })));
        }
        let approximate = || EvendenSnyder::new(ellipsoid, origin_latitude, scale);
        let exact = || PoderEngsager::new(ellipsoid, origin_latitude, scale);
        // The criterion for `Auto` is only valid for common parameters.
        let is_auto_valid = ellipsoid.eccentricity_squared() <= 0.1
            && origin_latitude == 0.0
            && (scale - 1.0).abs() <= 0.01;
        Ok(Self(match algorithm {
            Algorithm::EvendenSnyder => Variant::Approximate(approximate()),
            Algorithm::Auto if is_auto_valid => Variant::Auto(approximate(), exact()),
            Algorithm::Auto | Algorithm::PoderEngsager => Variant::Exact(exact()),
        }))
    }
}

impl Projection for TransverseMercator {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        match &self.0 {
            Variant::Spherical(spherical) => spherical.project(longitude, latitude),
            Variant::Approximate(approximate) => approximate.project(longitude, latitude),
            Variant::Exact(exact) => exact.project(longitude, latitude),
            Variant::Auto(approximate, exact) => {
                if longitude.abs() > 3.0 * projrs_core::DEG_TO_RAD {
                    exact.project(longitude, latitude)
                } else {
                    approximate.project(longitude, latitude)
                }
            }
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match &self.0 {
            Variant::Spherical(spherical) => spherical.unproject(x, y),
            Variant::Approximate(approximate) => Ok(approximate.unproject(x, y)),
            Variant::Exact(exact) => exact.unproject(x, y),
            Variant::Auto(approximate, exact) => {
                // A parabola close to the meridian 3° from the centre.
                if x.abs() > 0.053 - 0.022 * y * y {
                    exact.unproject(x, y)
                } else {
                    Ok(approximate.unproject(x, y))
                }
            }
        }
    }

    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        use ProjectionKind as Kind;
        Some(match &self.0 {
            Variant::Spherical(spherical) => (
                Kind::TransverseMercatorSphere,
                vec![spherical.origin_latitude, spherical.scale],
            ),
            Variant::Approximate(approximate) => (
                Kind::TransverseMercatorApproximate,
                approximate.device_parameters(),
            ),
            Variant::Exact(exact) => (Kind::TransverseMercatorExact, exact.device_parameters()),
            Variant::Auto(approximate, exact) => (
                Kind::TransverseMercatorAuto,
                [approximate.device_parameters(), exact.device_parameters()].concat(),
            ),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spherical {
    origin_latitude: f64,
    scale: f64,
}

impl Spherical {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let cos_latitude = cos(latitude);
        let b = cos_latitude * sin(longitude);
        if (b.abs() - 1.0).abs() <= 1e-10 {
            return Err(TransformError::OutsideDomain);
        }
        let x = self.scale * asinh(sin(longitude) / hypot(tan(latitude), cos(longitude)));
        let y = atan2(sin(latitude), cos_latitude * cos(longitude));
        Ok((x, self.scale * (y - self.origin_latitude)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let g = sinh(x / self.scale);
        if g.is_infinite() {
            return Err(TransformError::OutsideDomain);
        }
        let d = self.origin_latitude + y / self.scale;
        let cos_d = cos(d);
        Ok((atan2(g, cos_d), atan2(sin(d), hypot(g, cos_d))))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct EvendenSnyder {
    scale: f64,
    eccentricity_squared: f64,
    second_eccentricity_squared: f64,
    meridian: MeridianDistance,
    origin_distance: f64,
}

// Coefficients of the Evenden/Snyder series.
const FC2: f64 = 0.5;
const FC3: f64 = 1.0 / 6.0;
const FC4: f64 = 1.0 / 12.0;
const FC5: f64 = 0.05;
const FC6: f64 = 1.0 / 30.0;
const FC7: f64 = 1.0 / 42.0;
const FC8: f64 = 1.0 / 56.0;

impl EvendenSnyder {
    fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, scale: f64) -> Self {
        let es = ellipsoid.eccentricity_squared();
        let meridian = MeridianDistance::new(ellipsoid.third_flattening());
        Self {
            scale,
            eccentricity_squared: es,
            second_eccentricity_squared: es / (1.0 - es),
            meridian,
            origin_distance: meridian.distance(
                origin_latitude,
                sin(origin_latitude),
                cos(origin_latitude),
            ),
        }
    }

    fn device_parameters(&self) -> Vec<f64> {
        let (radius, to_rectifying, to_geographic) = self.meridian.parts();
        let mut parameters = vec![
            self.scale,
            self.eccentricity_squared,
            self.second_eccentricity_squared,
            self.origin_distance,
            radius,
        ];
        parameters.extend(to_rectifying.coefficients());
        parameters.extend(to_geographic.coefficients());
        parameters
    }

    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        // The series is meaningless beyond 90° from the central meridian.
        if !(-FRAC_PI_2..=FRAC_PI_2).contains(&longitude) {
            return Err(TransformError::OutsideDomain);
        }
        let (sin_phi, cos_phi) = (sin(latitude), cos(latitude));
        let mut t = if cos_phi.abs() > 1e-10 {
            sin_phi / cos_phi
        } else {
            0.0
        };
        t *= t;
        let mut al = cos_phi * longitude;
        let als = al * al;
        al /= (1.0 - self.eccentricity_squared * sin_phi * sin_phi).sqrt();
        let n = self.second_eccentricity_squared * cos_phi * cos_phi;

        let x7 = FC7 * als * (61.0 + t * (t * (179.0 - t) - 479.0));
        let x5 = FC5 * als * (5.0 + t * (t - 18.0) + n * (14.0 - 58.0 * t) + x7);
        let x = self.scale * al * (1.0 + FC3 * als * (1.0 - t + n + x5));

        let y8 = FC8 * als * (1385.0 + t * (t * (543.0 - t) - 3111.0));
        let y6 = FC6 * als * (61.0 + t * (t - 58.0) + n * (270.0 - 330.0 * t) + y8);
        let y4 = FC4 * als * (5.0 - t + n * (9.0 + 4.0 * n) + y6);
        let y = self.scale
            * (self.meridian.distance(latitude, sin_phi, cos_phi) - self.origin_distance
                + sin_phi * al * longitude * FC2 * (1.0 + y4));
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> (f64, f64) {
        let es = self.eccentricity_squared;
        let phi = self
            .meridian
            .latitude(self.origin_distance + y / self.scale);
        if phi.abs() >= FRAC_PI_2 {
            return (0.0, if y < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 });
        }
        let (sin_phi, cos_phi) = (sin(phi), cos(phi));
        let mut t = if cos_phi.abs() > 1e-10 {
            sin_phi / cos_phi
        } else {
            0.0
        };
        let n = self.second_eccentricity_squared * cos_phi * cos_phi;
        let mut con = 1.0 - es * sin_phi * sin_phi;
        let d = x * con.sqrt() / self.scale;
        con *= t;
        t *= t;
        let ds = d * d;

        let p8 = ds * FC8 * (1385.0 + t * (3633.0 + t * (4095.0 + 1575.0 * t)));
        let p6 = ds * FC6 * (61.0 + t * (90.0 - 252.0 * n + 45.0 * t) + 46.0 * n - p8);
        let p4 = ds * FC4 * (5.0 + t * (3.0 - 9.0 * n) + n * (1.0 - 4.0 * n) - p6);
        let latitude = phi - (con * ds / (1.0 - es)) * FC2 * (1.0 - p4);

        let l7 = ds * FC7 * (61.0 + t * (662.0 + t * (1320.0 + 720.0 * t)));
        let l5 = ds * FC5 * (5.0 + t * (28.0 + 24.0 * t + 8.0 * n) + 6.0 * n - l7);
        let l3 = ds * FC3 * (1.0 + 2.0 * t + n - l5);
        (d * (1.0 - l3) / cos_phi, latitude)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PoderEngsager {
    meridian_scale: f64,
    origin_northing: f64,
    conformal_to_geographic: LatitudeSeries,
    geographic_to_conformal: LatitudeSeries,
    rectifying_to_conformal: LatitudeSeries,
    conformal_to_rectifying: LatitudeSeries,
}

impl PoderEngsager {
    fn new(ellipsoid: &Ellipsoid, origin_latitude: f64, scale: f64) -> Self {
        use LatitudeConversion as C;
        let n = ellipsoid.third_flattening();
        let geographic_to_conformal = LatitudeSeries::new(C::GeographicToConformal, n);
        let conformal_to_rectifying = LatitudeSeries::new(C::ConformalToRectifying, n);
        let meridian_scale = scale * rectifying_radius(n);
        let origin = geographic_to_conformal.convert(origin_latitude);
        Self {
            meridian_scale,
            origin_northing: -meridian_scale * conformal_to_rectifying.convert(origin),
            conformal_to_geographic: LatitudeSeries::new(C::ConformalToGeographic, n),
            geographic_to_conformal,
            rectifying_to_conformal: LatitudeSeries::new(C::RectifyingToConformal, n),
            conformal_to_rectifying,
        }
    }

    fn device_parameters(&self) -> Vec<f64> {
        let mut parameters = vec![self.meridian_scale, self.origin_northing];
        for series in [
            &self.conformal_to_geographic,
            &self.geographic_to_conformal,
            &self.rectifying_to_conformal,
            &self.conformal_to_rectifying,
        ] {
            parameters.extend(series.coefficients());
        }
        parameters
    }

    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let conformal = self.geographic_to_conformal.convert(latitude);
        let (sin_cn, cos_cn) = (sin(conformal), cos(conformal));
        let (sin_ce, cos_ce) = (sin(longitude), cos(longitude));
        let cos_cn_cos_ce = cos_cn * cos_ce;
        let mut northing = atan2(sin_cn, cos_cn_cos_ce);

        let inv_denom = 1.0 / hypot(sin_cn, cos_cn_cos_ce);
        let tan_ce = sin_ce * cos_cn * inv_denom;
        let mut easting = asinh(tan_ce);

        // Sines and cosines of twice the angles, from the values above.
        let two_inv_denom = 2.0 * inv_denom;
        let two_inv_denom_square = two_inv_denom * inv_denom;
        let r = cos_cn_cos_ce * two_inv_denom_square;
        let (d_northing, d_easting) = complex_clenshaw(
            self.conformal_to_rectifying.coefficients(),
            [sin_cn * r, cos_cn_cos_ce * r - 1.0],
            [tan_ce * two_inv_denom, two_inv_denom_square - 1.0],
        );
        northing += d_northing;
        easting += d_easting;
        if is_within_easting_limit(easting) {
            Ok((
                self.meridian_scale * easting,
                self.meridian_scale * northing + self.origin_northing,
            ))
        } else {
            Err(TransformError::OutsideDomain)
        }
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut northing = (y - self.origin_northing) / self.meridian_scale;
        let mut easting = x / self.meridian_scale;
        if !is_within_easting_limit(easting) {
            return Err(TransformError::OutsideDomain);
        }
        let exp_double = exp(2.0 * easting);
        let half_inv_exp = 0.5 / exp_double;
        let (d_northing, d_easting) = complex_clenshaw(
            self.rectifying_to_conformal.coefficients(),
            [sin(2.0 * northing), cos(2.0 * northing)],
            [
                0.5 * exp_double - half_inv_exp,
                0.5 * exp_double + half_inv_exp,
            ],
        );
        northing += d_northing;
        easting += d_easting;

        let (sin_cn, cos_cn) = (sin(northing), cos(northing));
        let sinh_ce = sinh(easting);
        let longitude = atan2(sinh_ce, cos_cn);
        let modulus = hypot(sinh_ce, cos_cn);
        let radius = hypot(sin_cn, modulus);
        let conformal = atan2(sin_cn, modulus);
        let latitude = self.conformal_to_geographic.convert_with_sin_cos(
            conformal,
            sin_cn / radius,
            modulus / radius,
        );
        Ok((longitude, latitude))
    }
}

/// False for NaN, as upstream's comparison is.
fn is_within_easting_limit(easting: f64) -> bool {
    easting.abs() <= MAX_NORMALIZED_EASTING
}

/// Clenshaw summation of a sine series with a complex argument (`clenS`).
///
/// Takes `[sin, cos]` of the real part and `[sinh, cosh]` of the imaginary part,
/// and returns the real and imaginary parts of the sum.
fn complex_clenshaw(
    coefficients: &[f64; SERIES_ORDER],
    [sin_r, cos_r]: [f64; 2],
    [sinh_i, cosh_i]: [f64; 2],
) -> (f64, f64) {
    let r = 2.0 * cos_r * cosh_i;
    let i = -2.0 * sin_r * sinh_i;
    let (mut hr, mut hr1, mut hi, mut hi1) = (0.0, 0.0, 0.0, 0.0);
    for coefficient in coefficients.iter().rev() {
        let (hr2, hi2) = (hr1, hi1);
        hr1 = hr;
        hi1 = hi;
        hr = -hr2 + r * hr1 - i * hi1 + coefficient;
        hi = -hi2 + i * hr1 + r * hi1;
    }
    let r = sin_r * cosh_i;
    let i = cos_r * sinh_i;
    (r * hr - i * hi, r * hi + i * hr)
}

/// Reads the algorithm.
///
/// Upstream takes the default from `proj.ini`; here it is always the exact one.
fn algorithm(parameters: &Parameters) -> Result<TransverseMercatorAlgorithm, OperationError> {
    use TransverseMercatorAlgorithm as Algorithm;
    if parameters.flag("approx")? {
        return Ok(Algorithm::EvendenSnyder);
    }
    match parameters.text("algo") {
        None => Ok(Algorithm::default()),
        Some("evenden_snyder") => Ok(Algorithm::EvendenSnyder),
        Some("poder_engsager") => Ok(Algorithm::PoderEngsager),
        Some("auto") => Ok(Algorithm::Auto),
        Some(text) => Err(invalid_text("algo", text)),
    }
}

fn setup(frame: &Frame, algorithm: TransverseMercatorAlgorithm) -> Result<Setup, OperationError> {
    let origin = frame.origin_latitude;
    let projection = TransverseMercator::new(&frame.ellipsoid, origin, frame.scale, algorithm)?;
    Ok(relative_setup(projection))
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, algorithm(parameters)?)
}

pub(super) fn create_etmerc(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    if frame.ellipsoid.is_sphere() {
        return Err(needs_eccentricity());
    }
    setup(frame, TransverseMercatorAlgorithm::PoderEngsager)
}

pub(super) fn create_utm(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    if frame.ellipsoid.is_sphere() {
        return Err(needs_eccentricity());
    }
    let central_meridian = frame.central_meridian;
    if !(-1000.0..=1000.0).contains(&central_meridian) {
        return Err(OperationError::InvalidParameter {
            parameter: "lon_0",
            value: central_meridian,
            requirement: "must be between -1000 and 1000",
        });
    }
    frame.false_northing = if parameters.flag("south")? {
        10_000_000.0
    } else {
        0.0
    };
    frame.false_easting = 500_000.0;
    // Counted from 0 here.
    let zone = match parameters.integer("zone")? {
        Some(zone @ 1..=60) => f64::from(zone - 1),
        Some(zone) => {
            return Err(OperationError::InvalidParameter {
                parameter: "zone",
                value: f64::from(zone),
                requirement: "must be between 1 and 60",
            });
        }
        None => ((normalize_longitude(central_meridian) + PI) * 30.0 / PI)
            .floor()
            .clamp(0.0, 59.0),
    };
    frame.central_meridian = (zone + 0.5) * PI / 30.0 - PI;
    frame.scale = 0.9996;
    frame.origin_latitude = 0.0;
    setup(frame, algorithm(parameters)?)
}
