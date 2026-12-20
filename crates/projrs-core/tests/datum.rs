//! Tests for ellipsoids, prime meridians, datums, and ensembles.

#![allow(clippy::unwrap_used)]

use projrs_core::CoreError;
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian, TemporalDatum,
    VerticalDatum,
};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::{Criterion, DateTime, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

// Upstream: test_datum.cpp datum.ellipsoid_from_sphere
// Upstream: test_datum.cpp datum.ellipsoid_non_earth
#[test]
fn sphere() {
    let sphere = EllipsoidDefinition::sphere(named(""), metres(6_378_137.0), "Earth");
    assert!(sphere.is_sphere());
    assert_eq!(sphere.inverse_flattening(), None);
    assert_eq!(sphere.semi_minor_axis(), None);
    assert_eq!(sphere.computed_semi_minor_axis(), metres(6_378_137.0));
    assert_eq!(sphere.computed_inverse_flattening(), 0.0);
    assert_eq!(sphere.celestial_body(), "Earth");
}

// Upstream: test_datum.cpp datum.ellipsoid_from_inverse_flattening
// Upstream: test_datum.cpp datum.ellipsoid_from_null_inverse_flattening
#[test]
fn flattened_sphere() {
    let a = metres(6_378_137.0);
    let wgs84 = EllipsoidDefinition::flattened(named("x"), a.clone(), 298.257_223_563, "Earth");
    assert_eq!(wgs84.inverse_flattening(), Some(298.257_223_563));
    assert_eq!(wgs84.semi_minor_axis(), None);
    assert!((wgs84.computed_semi_minor_axis().value() - 6_356_752.314_245_18).abs() < 1e-8);
    assert_eq!(wgs84.shape().unwrap().semi_major(), 6_378_137.0);
    let two_axis =
        EllipsoidDefinition::two_axis(named("x"), a.clone(), metres(6_356_752.314_245_18), "Earth");
    assert!(!wgs84.is_equivalent_to(&two_axis, Criterion::Strict));
    assert!(wgs84.is_equivalent_to(&two_axis, Criterion::Equivalent));
    assert!((two_axis.computed_inverse_flattening() - 298.257_223_563).abs() < 1e-10);
    assert!(
        !EllipsoidDefinition::wgs84()
            .is_equivalent_to(&EllipsoidDefinition::grs1980(), Criterion::Equivalent)
    );
    assert!(EllipsoidDefinition::flattened(named("x"), a, 0.0, "Earth").is_sphere());
}

#[test]
fn well_known_objects_have_upstream_identifiers() {
    let id = |properties: &ObjectProperties| properties.epsg_code();
    assert_eq!(
        id(EllipsoidDefinition::clarke_1866().properties()),
        Some(7008)
    );
    assert_eq!(id(EllipsoidDefinition::wgs84().properties()), Some(7030));
    assert_eq!(id(EllipsoidDefinition::grs1980().properties()), Some(7019));
    assert_eq!(id(PrimeMeridian::greenwich().properties()), Some(8901));
    assert_eq!(id(PrimeMeridian::paris().properties()), Some(8903));
    assert_eq!(
        PrimeMeridian::paris().longitude().unit(),
        &UnitOfMeasure::GRAD
    );
    assert_eq!(id(GeodeticDatum::epsg_6326().properties()), Some(6326));
    assert_eq!(
        GeodeticDatum::epsg_6267().ellipsoid().properties().name(),
        "Clarke 1866"
    );
}

// Upstream: test_datum.cpp datum.datum_ensemble_exceptions
#[test]
fn ensembles_need_matching_members() {
    let accuracy = || PositionalAccuracy::new("100");
    let wgs84 = || Datum::Geodetic(GeodeticDatum::epsg_6326());
    let vertical = || Datum::Vertical(VerticalDatum::new(named("vdatum1")));
    let paris = Datum::Geodetic(GeodeticDatum::new(
        named("other datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::paris(),
    ));
    for members in [
        vec![],
        vec![wgs84()],
        vec![wgs84(), vertical()],
        vec![vertical(), wgs84()],
        vec![wgs84(), Datum::Geodetic(GeodeticDatum::epsg_6267())],
        vec![wgs84(), paris],
    ] {
        let result = DatumEnsemble::new(named("test"), members, accuracy());
        assert!(matches!(
            result,
            Err(CoreError::InvalidDatumEnsemble { .. })
        ));
    }
    let other = Datum::Geodetic(GeodeticDatum::new(
        named("other datum"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    ));
    let ensemble = DatumEnsemble::new(named("test"), vec![wgs84(), other], accuracy()).unwrap();
    assert_eq!(ensemble.members().len(), 2);
    assert_eq!(ensemble.positional_accuracy().value(), "100");
}

#[test]
fn dynamic_datums_have_an_epoch() {
    let epoch = Measure::new(2018.5, UnitOfMeasure::YEAR);
    let datum = GeodeticDatum::epsg_6326();
    assert!(!datum.is_dynamic());
    let datum = datum.with_frame_reference_epoch(epoch.clone(), Some("my model".to_owned()));
    assert!(datum.is_dynamic());
    assert_eq!(datum.frame_reference_epoch(), Some(&epoch));
    assert_eq!(datum.deformation_model_name(), Some("my model"));
}

#[test]
fn date_times_are_checked_loosely() {
    assert!(DateTime::new("0001-01-01").is_iso_8601());
    assert!(!DateTime::new("unix epoch").is_iso_8601());
    assert!(!DateTime::new("2000-01-01 12:00").is_iso_8601());
    assert!(!DateTime::new("").is_iso_8601());
    let datum = TemporalDatum::new(named("t"), DateTime::new("0001-01-01"), "my calendar");
    assert_eq!(datum.calendar(), "my calendar");
}
