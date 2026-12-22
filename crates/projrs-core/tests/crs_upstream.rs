//! Tests for CRSs, ported from upstream.

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

mod crs_samples;

use std::sync::Arc;

use crs_samples::*;
use projrs_core::CoreError;
use projrs_core::conversion::ParameterValue;
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian, VerticalDatum,
};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::Criterion;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

use Criterion::{Equivalent, EquivalentExceptAxisOrder, Strict};

const TOWGS84: [f64; 7] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];

fn is_same(a: impl Into<Crs>, b: impl Into<Crs>, criterion: Criterion) -> bool {
    a.into().is_equivalent_to(&b.into(), criterion, None)
}

fn units(crs: &Crs) -> Vec<(String, f64)> {
    let axes = crs.coordinate_system().unwrap().axes().iter();
    axes.map(|axis| {
        let unit = axis.unit();
        (unit.name().to_owned(), unit.conversion_to_si())
    })
    .collect()
}

fn directions(crs: &Crs) -> Vec<AxisDirection> {
    let axes = crs.coordinate_system().unwrap().axes();
    axes.iter().map(Axis::direction).collect()
}

fn promote(crs: &Crs) -> Crs {
    crs.promote_to_3d(None, None).unwrap()
}

fn demote(crs: &Crs) -> Crs {
    crs.demote_to_2d(None, None).unwrap()
}

// Upstream: test_crs.cpp crs.EPSG_4326_get_components
#[test]
fn wgs84_has_the_known_parts() {
    let crs = GeodeticCrs::epsg_4326();
    let id = |properties: &projrs_core::object::ObjectProperties| {
        let [id] = properties.identifiers() else {
            panic!("expected one identifier");
        };
        (id.code_space().unwrap().to_owned(), id.code().to_owned())
    };
    assert_eq!(id(crs.properties()), ("EPSG".into(), "4326".into()));
    assert_eq!(crs.properties().name(), "WGS 84");
    let datum = crs.datum().as_datum().unwrap();
    assert_eq!(id(datum.properties()), ("EPSG".into(), "6326".into()));
    assert_eq!(datum.properties().name(), "World Geodetic System 1984");
    let ellipsoid = crs.ellipsoid();
    assert_eq!(ellipsoid.semi_major_axis(), &metres(6_378_137.0));
    assert_eq!(ellipsoid.inverse_flattening(), Some(298.257_223_563));
    assert_eq!(id(ellipsoid.properties()), ("EPSG".into(), "7030".into()));
    assert_eq!(ellipsoid.properties().name(), "WGS 84");
    assert_eq!(crs.prime_meridian(), &PrimeMeridian::greenwich());
}

// Upstream: test_crs.cpp crs.GeographicCRS_isEquivalentTo
#[test]
fn geographic_crs_compare() {
    let wgs84 = GeodeticCrs::epsg_4326;
    for criterion in [Strict, Equivalent, EquivalentExceptAxisOrder] {
        assert!(is_same(wgs84(), wgs84(), criterion));
        assert!(!is_same(wgs84(), vertical(), criterion));
        assert!(!is_same(wgs84(), GeodeticCrs::epsg_4979(), criterion));
    }
    let crs84 = GeodeticCrs::ogc_crs84;
    assert!(!is_same(wgs84(), crs84(), Equivalent));
    assert!(is_same(wgs84(), crs84(), EquivalentExceptAxisOrder));
    assert!(is_same(crs84(), wgs84(), EquivalentExceptAxisOrder));

    let unnamed = |datum: GeodeticDatum| {
        let system = CoordinateSystem::latitude_longitude(DEGREE);
        GeodeticCrs::new(named(""), datum, system).unwrap()
    };
    let unnamed_datum = GeodeticDatum::new(
        named(""),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    );
    assert!(!is_same(
        unnamed(GeodeticDatum::epsg_6326()),
        wgs84(),
        Strict
    ));
    assert!(!is_same(
        unnamed(GeodeticDatum::epsg_6326()),
        unnamed(unnamed_datum),
        Strict
    ));
}

fn wgs84_ensemble() -> DatumEnsemble {
    let member = || Datum::Geodetic(GeodeticDatum::epsg_6326());
    let accuracy = PositionalAccuracy::new("100");
    DatumEnsemble::new(named("unnamed"), vec![member(), member()], accuracy).unwrap()
}

// Upstream: test_crs.cpp crs.GeographicCRS_datum_ensemble
// Partial: the WKT
#[test]
fn geographic_crs_uses_the_first_datum_of_an_ensemble() {
    let system = CoordinateSystem::latitude_longitude(DEGREE);
    let crs = GeodeticCrs::new(named("unnamed"), wgs84_ensemble(), system).unwrap();
    assert!(crs.datum().as_datum().is_none());
    assert_eq!(crs.datum().as_ensemble().unwrap().members().len(), 2);
    assert_eq!(crs.ellipsoid(), &EllipsoidDefinition::wgs84());
}

// Upstream: test_crs.cpp crs.GeographicCRS_ensemble_exception_in_create
// Upstream: test_crs.cpp crs.VerticalCRS_ensemble_exception_in_create
#[test]
fn ensembles_must_fit_the_crs() {
    // `DatumRef` makes it impossible to give no datum, or two.
    let member = |name| Datum::Vertical(VerticalDatum::new(named(name)));
    let heights = DatumEnsemble::new(
        named(""),
        vec![member("vdatum1"), member("vdatum2")],
        PositionalAccuracy::new("100"),
    )
    .unwrap();
    let system = CoordinateSystem::latitude_longitude(DEGREE);
    let error = GeodeticCrs::new(named(""), heights.clone(), system).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a geodetic CRS cannot use this datum ensemble"
    );

    let system = CoordinateSystem::gravity_related_height(METRE);
    assert!(VerticalCrs::new(named(""), heights, system.clone()).is_ok());
    let error = VerticalCrs::new(named(""), wgs84_ensemble(), system).unwrap_err();
    assert!(matches!(error, CoreError::UnsuitableDatumEnsemble { .. }));
}

// Upstream: test_crs.cpp crs.geodetic_crs_both_datum_datum_ensemble_null
// Upstream: test_crs.cpp crs.geodetic_crs_both_datum_datum_ensemble_non_null
#[test]
fn geocentric_crs_takes_a_datum_or_an_ensemble() {
    // `DatumRef` makes it impossible to give no datum, or two.
    let system = || CoordinateSystem::geocentric(METRE);
    let datum = GeodeticDatum::epsg_6326();
    assert!(GeodeticCrs::new(named(""), datum, system()).is_ok());
    assert!(GeodeticCrs::new(named(""), wgs84_ensemble(), system()).is_ok());
}

// Upstream: test_crs.cpp crs.GeographicCRS_is2DPartOf3D
#[test]
fn geographic_2d_is_part_of_3d() {
    let (flat, high) = (GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4979());
    assert!(flat.is_2d_part_of(&high, None));
    assert!(!flat.is_2d_part_of(&flat, None));
    assert!(!high.is_2d_part_of(&flat, None));
    assert!(!high.is_2d_part_of(&high, None));
    assert!(!GeodeticCrs::epsg_4269().is_2d_part_of(&high, None));
}

// Upstream: test_crs.cpp crs.projectedCRS_derivingConversion
// Upstream: test_crs.cpp crs.projectedCRS_shallowClone
// The PROJ string of the base: proj_string_writer_crs.rs,
// `geocentric_base_of_a_projected_crs_writes`.
#[test]
fn projected_crs_owns_its_base() {
    // Conversions hold no link back to their CRS, so a copy cannot break one.
    let crs = projected();
    assert!(is_same(crs.clone(), crs.clone(), Strict));
    assert!(!is_same(crs.clone(), vertical(), Strict));
    assert_eq!(crs.conversion().properties().name(), "UTM zone 31N");
    assert_eq!(crs.conversion().properties().epsg_code(), Some(16031));

    let geocentric = Arc::new(
        GeodeticCrs::new(
            epsg("WGS 84", 4328),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::geocentric(METRE),
        )
        .unwrap(),
    );
    let crs = projrs_core::crs::ProjectedCrs::new(
        named(""),
        Arc::clone(&geocentric),
        utm(31),
        CoordinateSystem::easting_northing(METRE),
    )
    .unwrap();
    drop(geocentric);
    assert!(crs.clone().base().is_geocentric());
}

// Upstream: test_crs.cpp crs.compoundCRS_valid
#[test]
fn compound_crs_accepts_usual_combinations() {
    let combinations: [[Arc<Crs>; 2]; 4] = [
        [GeodeticCrs::epsg_4326().into(), vertical().into()],
        [projected().into(), vertical().into()],
        [derived_projected().into(), vertical().into()],
        [derived_projected().into(), derived_vertical().into()],
    ];
    for components in combinations {
        CompoundCrs::new(named(""), components.into()).unwrap();
    }
}

// Upstream: test_crs.cpp crs.compoundCRS_invalid
#[test]
fn compound_crs_rejects_other_combinations() {
    let error = |components| {
        CompoundCrs::new(named(""), components)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        error(vec![]),
        "a compound CRS needs at least 2 components, not 0"
    );
    assert_eq!(
        error(vec![projected().into()]),
        "a compound CRS needs at least 2 components, not 1"
    );
    let wgs84 = || GeodeticCrs::epsg_4326().into();
    assert_eq!(
        error(vec![wgs84(), wgs84()]),
        "a compound CRS cannot combine a geodetic CRS and a geodetic CRS"
    );
    let high = GeodeticCrs::epsg_4979().into();
    assert_eq!(
        error(vec![high, vertical().into()]),
        "a compound CRS cannot combine a geodetic CRS and a vertical CRS"
    );
}

// Upstream: test_crs.cpp crs.compoundCRS_isEquivalentTo
#[test]
fn compound_crs_compare() {
    assert!(is_same(compound(), compound(), Strict));
    assert!(!is_same(compound(), vertical(), Strict));
    let other = CompoundCrs::new(
        named(""),
        vec![GeodeticCrs::epsg_4326().into(), vertical().into()],
    )
    .unwrap();
    assert!(!is_same(compound(), other.clone(), Strict));
    assert!(!is_same(compound(), other, Equivalent));
}

// Upstream: test_crs.cpp crs.compoundCRS_no_name_provided
#[test]
fn compound_crs_is_named_after_its_components() {
    let crs = CompoundCrs::from_components(vec![projected().into(), vertical().into()]).unwrap();
    assert_eq!(
        crs.properties().name(),
        "WGS 84 / UTM zone 31N + ODN height"
    );
}

// Upstream: test_crs.cpp crs.boundCRS_crs_link
// Partial: createBoundCRSToWGS84IfPossible (test_crs.cpp, the third block) comes
// with the operation search of Phase 2.
#[test]
fn base_crs_remembers_its_bound_crs() {
    let nad27 = shared(GeodeticCrs::epsg_4267());
    let bound = BoundCrs::from_towgs84(Arc::clone(&nad27), &TOWGS84).unwrap();
    assert!(Arc::ptr_eq(bound.base(), &nad27));
    assert!(bound.base().canonical_bound_crs().is_none());
    assert!(is_same(
        Crs::clone(bound.base()),
        GeodeticCrs::epsg_4267(),
        Strict
    ));

    let base = bound.base_with_bound_crs();
    assert!(is_same(base.clone(), GeodeticCrs::epsg_4267(), Strict));
    let remembered = Arc::clone(base.canonical_bound_crs().unwrap());
    assert!(is_same(BoundCrs::clone(&remembered), bound.clone(), Strict));

    // Nothing keeps the base alive after the bound CRS is gone.
    let weak = Arc::downgrade(&nad27);
    drop((nad27, bound, base, remembered));
    assert_eq!(weak.strong_count(), 0);
}

// Upstream: test_crs.cpp crs.extractGeographicCRS
// Upstream: test_crs.cpp crs.extractVerticalCRS
#[test]
fn crs_finds_the_crs_inside() {
    let wgs84 = GeodeticCrs::epsg_4326();
    let with_height =
        CompoundCrs::new(named(""), vec![wgs84.clone().into(), vertical().into()]).unwrap();
    assert_eq!(crs(wgs84.clone()).geographic_crs(), Some(&wgs84));
    assert_eq!(crs(projected()).geographic_crs(), Some(&wgs84));
    assert_eq!(crs(with_height).geographic_crs(), Some(&wgs84));

    assert_eq!(crs(wgs84).vertical_crs(), None);
    assert_eq!(crs(compound()).vertical_crs(), Some(&vertical()));
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_basic
// Upstream: test_crs.cpp crs.derivedGeodeticCRS_basic
// Upstream: test_crs.cpp crs.derivedVerticalCRS_basic
#[test]
fn derived_crs_differ_from_their_base() {
    let check = |derived: Crs, base: Crs| {
        assert!(derived.is_equivalent_to(&derived, Strict, None));
        assert!(!derived.is_equivalent_to(&base, Equivalent, None));
        assert!(!base.is_equivalent_to(&derived, Equivalent, None));
    };
    for derived in [derived_geographic(), derived_geocentric()] {
        let base = GeodeticCrs::clone(derived.base().unwrap());
        check(derived.into(), base.into());
    }
    let derived = derived_vertical();
    let base = VerticalCrs::clone(derived.base().unwrap());
    check(derived.into(), base.into());
}

// Upstream: test_crs.cpp crs.engineeringCRS_unknown_equivalence
#[test]
fn planes_without_a_datum_are_equivalent() {
    let read = |text| WktReader::new().read_crs(text).unwrap().value;
    let first = read(
        "ENGCRS[\"Undefined Cartesian SRS with unknown unit\",\n    EDATUM[\"\"],\n    CS[Cartesian,2],\n        AXIS[\"(E)\",east,\n            ORDER[1],\n            LENGTHUNIT[\"metre\",1,\n                ID[\"EPSG\",9001]]],\n        AXIS[\"(N)\",north,\n            ORDER[2],\n            LENGTHUNIT[\"metre\",1,\n                ID[\"EPSG\",9001]]]]",
    );
    let second = read(
        "ENGCRS[\"Undefined Cartesian SRS with unknown unit\",\n    EDATUM[\"Unknown engineering datum\"],\n    CS[Cartesian,2],\n        AXIS[\"x\",unspecified,\n            ORDER[1],\n            LENGTHUNIT[\"metre\",1,\n                ID[\"EPSG\",9001]]],\n        AXIS[\"y\",unspecified,\n            ORDER[2],\n            LENGTHUNIT[\"metre\",1,\n                ID[\"EPSG\",9001]]]]",
    );
    assert!(first.is_equivalent_to(&second, Equivalent, None));
    assert!(second.is_equivalent_to(&first, Equivalent, None));
    assert!(!first.is_equivalent_to(&second, Strict, None));
}

// Upstream: test_crs.cpp crs.crs_stripVerticalComponent
#[test]
fn crs_lose_their_height() {
    let flat = demote(&GeodeticCrs::epsg_4979().into());
    assert!(flat.geographic_crs().is_some());
    assert_eq!(axis_count(&flat), 2);
    assert!(is_same(
        demote(&GeodeticCrs::epsg_4326().into()),
        GeodeticCrs::epsg_4326(),
        Strict
    ));

    let axes = vec![
        axis("Easting", "E", AxisDirection::East),
        axis("Northing", "N", AxisDirection::North),
        axis("Height", "z", AxisDirection::Up),
    ];
    let projected_3d = projrs_core::crs::ProjectedCrs::new(
        named(""),
        GeodeticCrs::epsg_4326(),
        utm(31),
        system(CoordinateSystemKind::Cartesian, axes),
    )
    .unwrap();
    let flat = demote(&projected_3d.into());
    assert_eq!(as_projected(&flat).coordinate_system().axes().len(), 2);

    let derived_3d = promote(&derived_projected().into());
    assert!(matches!(derived_3d, Crs::DerivedProjected(_)));
    assert_eq!(axis_count(&derived_3d), 3);
    let flat = demote(&derived_3d);
    assert!(matches!(flat, Crs::DerivedProjected(_)));
    assert_eq!(axis_count(&flat), 2);
}

// Upstream: test_crs.cpp crs.crs_alterGeodeticCRS
#[test]
fn crs_get_another_geodetic_crs() {
    let high = Arc::new(GeodeticCrs::epsg_4979());
    let change = |crs: Crs| crs.with_geodetic_crs(&high).unwrap();
    for crs in [
        GeodeticCrs::epsg_4326().into(),
        projected().into(),
        compound().into(),
        derived_projected().into(),
    ] {
        let changed = change(crs);
        assert_eq!(changed.geographic_crs(), Some(&*high));
    }
    assert_eq!(change(vertical().into()), vertical().into());
}

// Upstream: test_crs.cpp crs.crs_alterCSLinearUnit
#[test]
fn crs_get_another_linear_unit() {
    let change = |crs: Crs| crs.with_linear_unit(&my_unit()).unwrap();
    let new = || ("my unit".to_owned(), 2.0);
    for crs in [
        projected().into(),
        derived_projected().into(),
        derived_projected_northing_easting().into(),
        GeodeticCrs::epsg_4978().into(),
        vertical().into(),
        engineering().into(),
    ] {
        let changed = change(Crs::clone(&crs));
        assert_eq!(units(&changed), vec![new(); axis_count(&crs)]);
        assert_eq!(directions(&changed), directions(&crs));
        assert_eq!(changed.kind(), crs.kind());
    }

    let high = change(GeodeticCrs::epsg_4979().into());
    let degree = || {
        let unit = UnitOfMeasure::DEGREE;
        (unit.name().to_owned(), unit.conversion_to_si())
    };
    assert_eq!(units(&high), [degree(), degree(), new()]);

    let Crs::Compound(changed) = change(compound().into()) else {
        panic!("expected a compound CRS");
    };
    for component in changed.components() {
        assert_eq!(units(component).first(), Some(&new()));
    }

    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    let Crs::Bound(changed) = change(bound.into()) else {
        panic!("expected a bound CRS");
    };
    assert_eq!(units(changed.base()), [new(), new()]);

    assert_eq!(change(parametric().into()), parametric().into());

    let local = WktReader::new()
        .read_crs("LOCAL_CS[\"foo\"]")
        .unwrap()
        .value;
    let options = WktOptions::new(WktVersion::Wkt1Gdal).with_multi_line(false);
    assert_eq!(
        change(local).to_wkt(&options).unwrap(),
        "LOCAL_CS[\"foo\",UNIT[\"my unit\",2],AXIS[\"Easting\",EAST],AXIS[\"Northing\",NORTH]]"
    );
}

// Upstream: test_crs.cpp crs.alterParametersLinearUnit
#[test]
fn projection_parameters_get_another_unit() {
    const LONGITUDE: i32 = 8802;
    const FALSE_EASTING: i32 = 8806;
    let value = |converts_values, code| {
        let crs = projected().with_parameter_unit(&my_unit(), converts_values);
        crs.conversion().value(code).cloned().unwrap()
    };
    let my = |value| ParameterValue::Measure(Measure::new(value, my_unit()));
    assert_eq!(value(false, FALSE_EASTING), my(500_000.0));
    assert_eq!(value(true, FALSE_EASTING), my(250_000.0));
    assert_eq!(
        value(false, LONGITUDE),
        ParameterValue::Measure(degrees(3.0))
    );
}

// Upstream: test_crs.cpp crs.promoteTo3D_and_demoteTo2D
// With a catalog: projrs-db, `crs_gain_and_lose_a_height_with_a_catalog`.
#[test]
fn crs_gain_and_lose_a_height() {
    let samples: [Crs; 5] = [
        GeodeticCrs::epsg_4326().into(),
        projected().into(),
        derived_geographic().into(),
        derived_projected().into(),
        engineering().into(),
    ];
    for flat in samples {
        let high = promote(&flat);
        assert_eq!(high.kind(), flat.kind());
        assert_eq!(axis_count(&high), 3);
        assert_eq!(promote(&high), high);
        let base_axes = high
            .geodetic_crs()
            .map(|crs| crs.coordinate_system().axes().len());
        assert!(matches!(base_axes, None | Some(3)));

        let again = demote(&high);
        assert_eq!(axis_count(&again), 2);
        assert!(again.is_equivalent_to(&flat, Equivalent, None));
        assert_eq!(demote(&again), again);
    }
    let Crs::Geodetic(high) = promote(&derived_geographic().into()) else {
        panic!("expected a geodetic CRS");
    };
    let base = high.base().unwrap();
    assert_eq!(base.coordinate_system().axes().len(), 3);

    assert_eq!(demote(&compound().into()), projected().into());

    let foot = UnitOfMeasure::FOOT;
    let local = engineering_with(CoordinateSystem::northing_easting(foot.clone()));
    let high = promote(&local.into());
    let up = &high.coordinate_system().unwrap().axes()[2];
    assert_eq!(up.properties().name(), "Up");
    assert_eq!(up.abbreviation(), "Z");
    assert_eq!(up.unit(), &foot);
    assert_eq!(
        directions(&high),
        [AxisDirection::North, AxisDirection::East, AxisDirection::Up]
    );

    let read = |text: &str| WktReader::new().read_crs(text).unwrap().value;
    let local = read(
        "LOCAL_CS[\"Engineering CRS (ft)\",\n    LOCAL_DATUM[\"Engineering datum\",12345],\n    UNIT[\"foot\",0.3048],\n    AXIS[\"Northing\",NORTH],\n    AXIS[\"Easting\",EAST]]",
    );
    let high = promote(&local);
    assert!(matches!(high, Crs::Engineering(_)));
    let axes = high.coordinate_system().unwrap().axes();
    assert_eq!(axes.len(), 3);
    assert_eq!(axes[2].unit().conversion_to_si(), 0.3048);
    assert_eq!(
        directions(&high),
        [AxisDirection::North, AxisDirection::East, AxisDirection::Up]
    );
    assert_eq!(axes[2].properties().name(), "Up");
    assert_eq!(axes[2].abbreviation(), "Z");
    let flat = demote(&high);
    assert_eq!(axis_count(&flat), 2);
    assert!(flat.is_equivalent_to(&local, Equivalent, None));
    assert!(demote(&flat).is_equivalent_to(&flat, Equivalent, None));

    // The 3D aspect of the base survives a trip through WKT 2.
    for flat in [projected().into(), derived_projected().into()] {
        let options = WktOptions::new(WktVersion::Wkt2_2019);
        let again = read(&promote(&flat).to_wkt(&options).unwrap());
        assert_eq!(again.kind(), flat.kind());
        assert_eq!(axis_count(&again), 3);
        let base = again.geodetic_crs().unwrap();
        assert_eq!(base.coordinate_system().axes().len(), 3);
    }
}

// Upstream: test_crs.cpp crs.promoteTo3D_and_demoteTo2D_bound_feetUS
// With the WKT of upstream and a catalog: projrs-db,
// `bound_crs_in_us_feet_gain_and_lose_a_height`.
#[test]
fn bound_crs_gain_and_lose_a_height() {
    let check = |bound: &Crs, axes: usize| {
        let Crs::Bound(bound) = bound else {
            panic!("expected a bound CRS");
        };
        let transformation = bound.transformation();
        for crs in [
            bound.base(),
            bound.hub(),
            transformation.source_crs(),
            transformation.target_crs(),
        ] {
            assert_eq!(axis_count(crs), axes);
        }
        let axes = bound.base().coordinate_system().unwrap().axes();
        assert!(axes.iter().all(|axis| axis.unit() == axes[0].unit()));
    };
    for unit in [METRE, UnitOfMeasure::US_FOOT] {
        let base = crs(projected()).with_linear_unit(&unit).unwrap();
        let bound = BoundCrs::from_towgs84(base, &TOWGS84).unwrap().into();
        check(&bound, 2);
        let high = promote(&bound);
        check(&high, 3);
        check(&demote(&high), 2);
    }
}

// Upstream: test_crs.cpp crs.normalizeForVisualization_derivedprojected
#[test]
fn derived_projected_crs_puts_easting_first() {
    use AxisDirection::{East, North, Up};
    let flat = crs(derived_projected_northing_easting());
    assert_eq!(directions(&flat), [North, East]);
    let normalized = flat.normalize_axis_order().unwrap();
    assert_eq!(directions(&normalized), [East, North]);
    let normalized = promote(&flat).normalize_axis_order().unwrap();
    assert_eq!(directions(&normalized), [East, North, Up]);
}

// Upstream: test_crs.cpp crs.normalizeForVisualization_bound
// Partial: the operations
#[test]
fn bound_crs_puts_longitude_first() {
    use AxisDirection::{East, North};
    let bound = BoundCrs::from_towgs84(GeodeticCrs::epsg_4807(), &[-168.0, -60.0, 320.0]).unwrap();
    let Crs::Bound(normalized) = crs(bound).normalize_axis_order().unwrap() else {
        panic!("expected a bound CRS");
    };
    assert_eq!(directions(normalized.base()), [East, North]);
}

// Upstream: test_crs.cpp crs.engineeringCRS_normalizeForVisualization
// The CRSs from the database: projrs-db, `engineering_grids_put_easting_first`.
#[test]
fn engineering_crs_puts_easting_first() {
    use AxisDirection::{East, North, Up, West};
    use CoordinateSystemKind::{Cartesian, Ordinal};
    let north = || axis("Northing", "N", North);
    let east = || axis("Easting", "E", East);
    let normalize = |crs: &Crs| crs.normalize_axis_order().unwrap();

    let grid = crs(engineering_with(system(Cartesian, vec![north(), east()])));
    let normalized = normalize(&grid);
    assert_eq!(
        normalized.properties().name(),
        "Engineering CRS (with axis order normalized for visualization)"
    );
    assert_eq!(directions(&normalized), [East, North]);
    assert_eq!(normalize(&normalized), normalized);

    for axes in [
        vec![east(), north()],
        vec![north(), axis("Westing", "W", West)],
    ] {
        let same = crs(engineering_with(system(Cartesian, axes)));
        assert_eq!(normalize(&same), same);
    }

    let axes = vec![north(), east(), axis("Height", "H", Up)];
    let high = crs(engineering_with(system(Cartesian, axes)));
    assert_eq!(directions(&normalize(&high)), [East, North, Up]);

    let ordinal = crs(engineering_with(system(Ordinal, vec![north(), east()])));
    assert_eq!(normalize(&ordinal), ordinal);

    let derived = derived_engineering(CoordinateSystem::northing_easting(METRE));
    let Crs::Engineering(normalized) = normalize(&derived.clone().into()) else {
        panic!("expected an engineering CRS");
    };
    assert_eq!(directions(&normalized.clone().into()), [East, North]);
    assert_eq!(normalized.base(), derived.base());
    assert_eq!(
        normalized.conversion().unwrap().properties().name(),
        "unnamed"
    );

    let both = CompoundCrs::new(named("Compound"), vec![grid.into(), vertical().into()]).unwrap();
    let Crs::Compound(normalized) = normalize(&both.into()) else {
        panic!("expected a compound CRS");
    };
    assert_eq!(directions(&normalized.components()[0]), [East, North]);
}

// Upstream: test_crs.cpp crs.is_dynamic
// The CRS from the database: projrs-db, `wgs84_from_a_catalog_is_not_dynamic`.
#[test]
fn crs_with_moving_datums_are_dynamic() {
    let wgs84 = crs(GeodeticCrs::epsg_4326());
    assert!(!wgs84.is_dynamic(false));
    assert!(wgs84.is_dynamic(true));
    assert!(!crs(GeodeticCrs::epsg_4269()).is_dynamic(true));
    assert!(!crs(vertical()).is_dynamic(false));
    assert!(!crs(compound()).is_dynamic(false));

    let epoch = || Measure::new(2018.5, UnitOfMeasure::YEAR);
    let model = || Some("My model".to_owned());
    let datum = GeodeticDatum::new(
        named("test"),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    )
    .with_frame_reference_epoch(epoch(), model());
    let system = CoordinateSystem::latitude_longitude(DEGREE);
    let moving = GeodeticCrs::new(named(""), datum, system).unwrap();
    assert!(crs(moving).is_dynamic(false));

    let datum = VerticalDatum::new(named("test")).with_frame_reference_epoch(epoch(), model());
    let system = CoordinateSystem::gravity_related_height(METRE);
    let moving = VerticalCrs::new(named(""), datum, system).unwrap();
    assert!(crs(moving).is_dynamic(false));
}
