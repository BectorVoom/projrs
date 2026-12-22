//! Round trips for latitude conversions.

#![allow(clippy::unwrap_used)]

use projrs_core::Ellipsoid;
use projrs_core::float_math::{asin, asinh, atan, atanh, cos, sin, sinh, tan};
use projrs_core::latitude::{
    AuthalicCoefficients, LatitudeConversion as Conversion, LatitudeSeries, MeridianDistance,
    exp_neg_isometric, latitude_from_exp_neg_isometric, tan_latitude_from_sinh_isometric,
};
use proptest::prelude::*;

/// Third flattenings of real ellipsoids, up to a flattening of about 1/150.
const THIRD_FLATTENING: std::ops::Range<f64> = 0.0..0.0033;
const ECCENTRICITY: std::ops::Range<f64> = 0.0..0.12;

proptest! {
    #[test]
    fn series_are_inverse_to_each_other(n in THIRD_FLATTENING, latitude in -1.57..1.57_f64) {
        for (there, back) in [
            (Conversion::GeographicToConformal, Conversion::ConformalToGeographic),
            (Conversion::GeographicToRectifying, Conversion::RectifyingToGeographic),
            (Conversion::ConformalToRectifying, Conversion::RectifyingToConformal),
        ] {
            let converted = LatitudeSeries::new(there, n).convert(latitude);
            let result = LatitudeSeries::new(back, n).convert(converted);
            prop_assert!((result - latitude).abs() < 1e-14, "{there:?}: {result}");
        }
    }

    #[test]
    fn conformal_series_matches_closed_formula(e in ECCENTRICITY, latitude in -1.57..1.57_f64) {
        let root = (1.0 - e * e).sqrt();
        let n = (1.0 - root) / (1.0 + root);
        let series = LatitudeSeries::new(Conversion::GeographicToConformal, n);
        let exact = atan(sinh(asinh(tan(latitude)) - e * atanh(e * sin(latitude))));
        prop_assert!((series.convert(latitude) - exact).abs() < 1e-14);
    }

    #[test]
    fn isometric_latitude_round_trips(e in ECCENTRICITY, latitude in -1.5..1.5_f64) {
        let t = exp_neg_isometric(latitude, sin(latitude), e);
        prop_assert!((latitude_from_exp_neg_isometric(t, e).unwrap() - latitude).abs() < 1e-14);
    }

    #[test]
    fn meridian_distance_round_trips(n in THIRD_FLATTENING, latitude in -1.57..1.57_f64) {
        let meridian = MeridianDistance::new(n);
        let distance = meridian.distance(latitude, sin(latitude), cos(latitude));
        prop_assert!((meridian.latitude(distance) - latitude).abs() < 1e-14);
    }
}

#[test]
fn authalic_series_matches_closed_formula() {
    for ellipsoid in [
        Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap(),
        Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_222_101).unwrap(),
    ] {
        let authalic = AuthalicCoefficients::new(&ellipsoid);
        let quotient_at_pole = AuthalicCoefficients::quotient(
            1.0,
            authalic.eccentricity(),
            authalic.one_minus_eccentricity_squared(),
        );
        for degrees in [-80, -45, -10, 0, 10, 45, 80] {
            let latitude = f64::from(degrees).to_radians();
            let beta = authalic.latitude(latitude, sin(latitude), cos(latitude));
            let exact = asin(
                AuthalicCoefficients::quotient(
                    sin(latitude),
                    authalic.eccentricity(),
                    authalic.one_minus_eccentricity_squared(),
                ) / quotient_at_pole,
            );
            assert!((beta - exact).abs() < 1e-13, "{degrees}: {beta} vs {exact}");
            let round = authalic.inverse(beta);
            assert!((round - latitude).abs() < 1e-13, "{degrees}: {round}");
        }
    }
}

#[test]
fn non_finite_input_passes_through_the_iteration() {
    let infinite = tan_latitude_from_sinh_isometric(f64::INFINITY, 0.08).unwrap();
    assert_eq!(infinite, f64::INFINITY);
    assert!(
        tan_latitude_from_sinh_isometric(f64::NAN, 0.08)
            .unwrap()
            .is_nan()
    );
}
