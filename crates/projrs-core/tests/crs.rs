//! Rules of CRSs. The expected names and remarks come from upstream.

#![allow(clippy::panic, clippy::unwrap_used)]

mod crs_samples;

use std::sync::Arc;

use crs_samples::*;
use projrs_core::CoreError;
use projrs_core::conversion::Conversion;
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{
    BoundCrs, CompoundCrs, Crs, CrsKind, CrsSource, DatumRef, DerivedProjectedCrs, EngineeringCrs,
    GeodeticCrs, ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, PrimeMeridian,
    VerticalDatum,
};
use projrs_core::metadata::{Extent, Identifier, PositionalAccuracy};
use projrs_core::object::{AliasSource, Criterion, ObjectDomain, ObjectProperties};
use projrs_core::unit::UnitOfMeasure;

use AxisDirection::{Down, East, North, South, Up, West};
use CoordinateSystemKind::{Cartesian, Vertical};
use Criterion::{Equivalent, EquivalentExceptAxisOrder, Strict};

const TOWGS84: [f64; 7] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];

fn is_same(a: &Crs, b: &Crs, criterion: Criterion) -> bool {
    let result = a.is_equivalent_to(b, criterion, None);
    assert_eq!(b.is_equivalent_to(a, criterion, None), result);
    result
}

fn name(crs: &Crs) -> &str {
    crs.properties().name()
}

fn remarks(crs: &Crs) -> &str {
    crs.properties().remarks()
}

fn directions(crs: &Crs) -> Vec<AxisDirection> {
    let axes = crs.coordinate_system().unwrap().axes();
    axes.iter().map(Axis::direction).collect()
}

fn lat_long() -> CoordinateSystem {
    CoordinateSystem::latitude_longitude(DEGREE)
}

fn geographic(datum: impl Into<DatumRef<GeodeticDatum>>) -> GeodeticCrs {
    GeodeticCrs::new(named("test"), datum, lat_long()).unwrap()
}

/// Every kind of CRS.
fn samples() -> Vec<Crs> {
    vec![
        GeodeticCrs::epsg_4326().into(),
        projected().into(),
        derived_projected().into(),
        vertical().into(),
        temporal().into(),
        engineering().into(),
        parametric().into(),
        compound().into(),
        BoundCrs::from_towgs84(projected(), &TOWGS84)
            .unwrap()
            .into(),
    ]
}

/// A small database.
struct Source(Vec<GeodeticCrs>);

impl AliasSource for Source {
    fn datum_name(&self, _: &Identifier) -> Option<String> {
        None
    }

    fn datum_aliases(&self, _: &Identifier) -> Vec<String> {
        Vec::new()
    }

    fn datum_aliases_by_name(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}

impl CrsSource for Source {
    fn geographic_crs(&self, authority: &str, name: &str, axes: usize) -> Option<GeodeticCrs> {
        let mut found = self.0.iter().filter(|crs| {
            crs.properties().name() == name && crs.coordinate_system().axes().len() == axes
        });
        found.next().filter(|_| authority == "EPSG").cloned()
    }

    fn replacements(&self, kind: CrsKind, id: &Identifier) -> Vec<Crs> {
        assert_eq!(id.code(), "32631");
        assert_eq!(kind, CrsKind::Projected);
        vec![GeodeticCrs::epsg_4326().into()]
    }
}

#[test]
fn kinds_differ() {
    let samples = samples();
    for (row, a) in samples.iter().enumerate() {
        for (column, b) in samples.iter().enumerate() {
            for criterion in [Strict, Equivalent, EquivalentExceptAxisOrder] {
                assert_eq!(is_same(a, b, criterion), row == column);
            }
        }
    }
    let names: Vec<_> = samples.iter().map(|crs| crs.kind().name()).collect();
    assert_eq!(
        names,
        [
            "geodetic CRS",
            "projected CRS",
            "derived projected CRS",
            "vertical CRS",
            "temporal CRS",
            "engineering CRS",
            "parametric CRS",
            "compound CRS",
            "bound CRS",
        ]
    );
}

#[test]
fn only_strict_comparison_needs_the_same_name() {
    for crs in samples() {
        let renamed = crs.with_name("Another name");
        assert!(!is_same(&crs, &renamed, Strict));
        assert!(is_same(&crs, &renamed, Equivalent));
    }
}

#[test]
fn coordinate_systems_must_fit() {
    let height = || CoordinateSystem::gravity_related_height(METRE);
    let plane = || CoordinateSystem::easting_northing(METRE);
    let wgs84 = || GeodeticDatum::epsg_6326();
    let error = |error: CoreError| error.to_string();
    assert_eq!(
        error(GeodeticCrs::new(named(""), wgs84(), height()).unwrap_err()),
        "a geodetic CRS cannot have a vertical coordinate system"
    );
    let base = GeodeticCrs::epsg_4326();
    GeodeticCrs::derived(named(""), base.clone(), utm(1), height()).unwrap_err();
    GeodeticCrs::new(named(""), wgs84(), plane()).unwrap();
    ProjectedCrs::new(named(""), base, utm(1), lat_long()).unwrap_err();
    let datum = || VerticalDatum::new(named(""));
    VerticalCrs::new(named(""), datum(), plane()).unwrap_err();
    VerticalCrs::derived(named(""), vertical(), utm(1), plane()).unwrap_err();
    let datum = temporal().datum().clone();
    TemporalCrs::new(named(""), datum, plane()).unwrap_err();
    TemporalCrs::derived(named(""), temporal(), utm(1), plane()).unwrap_err();
    let datum = parametric().datum().clone();
    ParametricCrs::new(named(""), datum, plane()).unwrap_err();
    ParametricCrs::derived(named(""), parametric(), utm(1), plane()).unwrap_err();
}

#[test]
fn derived_crs_keep_the_datum_of_their_base() {
    let derived = derived_geographic();
    let base = derived.base().unwrap();
    assert_eq!(derived.datum(), base.datum());
    assert_eq!(derived.single_datum(), base.single_datum());
    let conversion = derived.conversion().unwrap();
    assert_eq!(conversion.properties().name(), "Atlantic pole");
    assert_eq!(derived_vertical().datum(), vertical().datum());
    assert_eq!(derived_vertical().base().unwrap().as_ref(), &vertical());
    assert_eq!(derived_temporal().datum(), temporal().datum());
    assert_eq!(derived_temporal().base().unwrap().as_ref(), &temporal());
    assert_eq!(derived_parametric().datum(), parametric().datum());
    assert_eq!(derived_parametric().base().unwrap().as_ref(), &parametric());
    let derived = derived_engineering(CoordinateSystem::easting_northing(METRE));
    assert_eq!(derived.datum(), engineering().datum());
    for conversion in [
        derived_vertical().conversion(),
        derived_temporal().conversion(),
        derived_parametric().conversion(),
        derived.conversion(),
        Some(derived_projected().conversion()),
    ] {
        let method = conversion.unwrap().method().properties().name();
        assert_eq!(method, "PROJ unimplemented");
    }
}

#[test]
fn geographic_geocentric_and_spherical_crs_differ() {
    let kinds = |crs: &GeodeticCrs| {
        [
            crs.is_geographic(),
            crs.is_geocentric(),
            crs.is_spherical_planetocentric(),
        ]
    };
    assert_eq!(kinds(&GeodeticCrs::epsg_4326()), [true, false, false]);
    assert_eq!(kinds(&GeodeticCrs::epsg_4978()), [false, true, false]);

    let create = |kind, axes| {
        let axes = axes_with_unit(axes, &DEGREE);
        let system = CoordinateSystem::new(kind, named(""), axes).unwrap();
        GeodeticCrs::new(named(""), GeodeticDatum::epsg_6326(), system).unwrap()
    };
    let latitude = ("Planetocentric latitude", "U", North);
    let longitude = ("Planetocentric longitude", "V", East);
    let spherical = CoordinateSystemKind::Spherical;
    for axes in [[latitude, longitude], [longitude, latitude]] {
        assert_eq!(
            kinds(&create(spherical, axes.to_vec())),
            [false, false, true]
        );
    }
    let other = ("Geocentric latitude", "U", North);
    let crs = create(spherical, vec![other, longitude]);
    assert_eq!(kinds(&crs), [false, false, false]);

    let plane = CoordinateSystem::easting_northing(METRE);
    let crs = GeodeticCrs::new(named(""), GeodeticDatum::epsg_6326(), plane).unwrap();
    assert_eq!(kinds(&crs), [false, false, false]);
}

fn axes_with_unit(axes: Vec<(&str, &str, AxisDirection)>, unit: &UnitOfMeasure) -> Vec<Axis> {
    let create = |(name, abbreviation, direction)| {
        Axis::new(named(name), abbreviation, direction, unit.clone())
    };
    axes.into_iter().map(create).collect()
}

#[test]
fn known_crs_have_the_known_parts() {
    let ids = |crs: &GeodeticCrs| crs.properties().epsg_code();
    assert_eq!(ids(&GeodeticCrs::epsg_4267()), Some(4267));
    assert_eq!(ids(&GeodeticCrs::epsg_4269()), Some(4269));
    assert_eq!(ids(&GeodeticCrs::epsg_4979()), Some(4979));
    assert_eq!(ids(&GeodeticCrs::epsg_4978()), Some(4978));
    let crs84 = GeodeticCrs::ogc_crs84();
    assert_eq!(crs84.properties().name(), "WGS 84 (CRS84)");
    let id = &crs84.properties().identifiers()[0];
    assert_eq!((id.code_space(), id.code()), (Some("OGC"), "CRS84"));
    assert_eq!(directions(&crs84.into()), [East, North]);

    let paris = GeodeticCrs::epsg_4807();
    assert_eq!(ids(&paris), Some(4807));
    assert_eq!(paris.properties().name(), "NTF (Paris)");
    assert_eq!(paris.prime_meridian(), &PrimeMeridian::paris());
    let datum = paris.single_datum();
    assert_eq!(
        datum.properties().name(),
        "Nouvelle Triangulation Francaise (Paris)"
    );
    assert_eq!(datum.properties().epsg_code(), Some(6807));
    let ellipsoid = paris.ellipsoid();
    assert_eq!(ellipsoid.properties().epsg_code(), Some(7011));
    assert_eq!(ellipsoid.semi_major_axis(), &metres(6_378_249.2));
    assert_eq!(ellipsoid.inverse_flattening(), Some(293.466_021_293_626_9));
    let axes = paris.coordinate_system().axes();
    assert!(axes.iter().all(|axis| axis.unit() == &UnitOfMeasure::GRAD));
}

#[test]
fn crs_remember_settings_of_proj_strings() {
    let crs = GeodeticCrs::epsg_4326();
    assert!(!crs.has_over() && !crs.has_implicit_axes());
    assert!(crs.clone().with_over(true).has_over());
    assert!(crs.with_implicit_axes(true).has_implicit_axes());
    assert!(!projected().has_over());
    assert!(projected().with_over(true).has_over());
}

#[test]
fn proj_strings_are_kept_in_the_remarks() {
    let crs = GeodeticCrs::epsg_4326().with_proj_extension("+proj=longlat +geoidgrids=x");
    assert_eq!(crs.proj_extension(), "+proj=longlat +geoidgrids=x");
    assert_eq!(
        crs.properties().remarks(),
        "PROJ CRS string: +proj=longlat +geoidgrids=x"
    );
    let with_remarks = |text: &str| {
        let properties = named("test").with_remarks(text);
        GeodeticCrs::new(properties, GeodeticDatum::epsg_6326(), lat_long()).unwrap()
    };
    let crs = with_remarks("Some text").with_proj_extension("+proj=a");
    assert_eq!(
        crs.properties().remarks(),
        "PROJ CRS string: +proj=a. Some text"
    );
    let crs = with_remarks(crs.properties().remarks());
    assert_eq!(crs.proj_extension(), "+proj=a");
    // Remarks that have a string already stay the same.
    let crs = crs.with_proj_extension("+proj=b").with_proj_extension("");
    assert_eq!(crs.proj_extension(), "+proj=b");
    assert_eq!(
        crs.properties().remarks(),
        "PROJ CRS string: +proj=a. Some text"
    );
    assert_eq!(with_remarks("Some text").proj_extension(), "");

    // As upstream, two different strings count as equivalent.
    let with = |text: &str| crs_of(GeodeticCrs::epsg_4326().with_proj_extension(text));
    assert!(is_same(&with("+proj=a"), &with("+proj=b"), Equivalent));
    assert!(!is_same(
        &with("+proj=a"),
        &GeodeticCrs::epsg_4326().into(),
        Equivalent
    ));
    assert_eq!(with("+proj=a").proj_extension(), "+proj=a");
}

fn crs_of(value: impl Into<Crs>) -> Crs {
    value.into()
}

fn geodetic_member(name: &str) -> Datum {
    let ellipsoid = EllipsoidDefinition::wgs84();
    Datum::Geodetic(GeodeticDatum::new(
        named(name),
        ellipsoid,
        PrimeMeridian::greenwich(),
    ))
}

#[test]
fn ensembles_compare_like_the_datum_that_they_stand_for() {
    let ensemble = |name, members: [&str; 2]| {
        let members = members.map(geodetic_member).to_vec();
        DatumEnsemble::new(named(name), members, PositionalAccuracy::new("2")).unwrap()
    };
    let wgs84 = || ensemble("World Geodetic System 1984 ensemble", ["a", "b"]);
    let single = crs_of(geographic(GeodeticDatum::epsg_6326()));
    let both = crs_of(geographic(wgs84()));
    assert!(is_same(&single, &both, Equivalent));
    assert!(!is_same(&single, &both, Strict));
    assert!(is_same(&both, &both, Strict));
    let nad83 = crs_of(geographic(GeodeticDatum::epsg_6269()));
    assert!(!is_same(&nad83, &both, Equivalent));

    let Crs::Geodetic(crs) = &both else {
        panic!("expected a geodetic CRS");
    };
    let datum = crs.single_datum();
    assert_eq!(datum.properties().name(), "World Geodetic System 1984");
    assert!(crs.datum().as_datum().is_none());
    let crs = geographic(GeodeticDatum::epsg_6326());
    assert!(crs.datum().as_ensemble().is_none());

    let heights = |names: [&str; 2]| {
        let members = names.map(|name| Datum::Vertical(VerticalDatum::new(named(name))));
        let ensemble =
            DatumEnsemble::new(named("h"), members.to_vec(), PositionalAccuracy::new("2")).unwrap();
        let system = CoordinateSystem::gravity_related_height(METRE);
        crs_of(VerticalCrs::new(named("h"), ensemble, system).unwrap())
    };
    assert!(is_same(&heights(["a", "b"]), &heights(["a", "b"]), Strict));
    assert!(!is_same(
        &heights(["a", "b"]),
        &vertical().into(),
        Equivalent
    ));
}

#[test]
fn wgs84_ensemble_counts_as_dynamic_on_request() {
    let members = vec![geodetic_member("a"), geodetic_member("b")];
    for (name, expected) in [
        ("World Geodetic System 1984 ensemble", true),
        ("World Geodetic System 1984", false),
    ] {
        let accuracy = PositionalAccuracy::new("2");
        let ensemble = DatumEnsemble::new(named(name), members.clone(), accuracy).unwrap();
        let crs = crs_of(geographic(ensemble));
        assert!(!crs.is_dynamic(false));
        assert_eq!(crs.is_dynamic(true), expected);
    }
}

#[test]
fn undefined_geographic_crs_only_equals_itself() {
    let undefined =
        crs_of(geographic(GeodeticDatum::epsg_6326())).with_name("Undefined geographic SRS");
    assert!(is_same(&undefined, &undefined, Equivalent));
    assert!(!is_same(
        &undefined,
        &GeodeticCrs::epsg_4326().into(),
        Equivalent
    ));
}

#[test]
fn axis_order_can_be_ignored_for_geographic_crs() {
    let foot = UnitOfMeasure::FOOT;
    let create = |system| {
        crs_of(GeodeticCrs::new(named("test"), GeodeticDatum::epsg_6326(), system).unwrap())
    };
    let flat = [
        create(CoordinateSystem::latitude_longitude(DEGREE)),
        create(CoordinateSystem::longitude_latitude(DEGREE)),
    ];
    let high = [
        create(CoordinateSystem::latitude_longitude_height(
            DEGREE,
            foot.clone(),
        )),
        create(CoordinateSystem::longitude_latitude_height(DEGREE, foot)),
    ];
    for [a, b] in [&flat, &high] {
        assert!(!is_same(a, b, Strict));
        assert!(!is_same(a, b, Equivalent));
        assert!(is_same(a, b, EquivalentExceptAxisOrder));
    }
    assert!(!is_same(&flat[0], &high[0], EquivalentExceptAxisOrder));
    // Axes in metres stay different from axes in feet.
    let metre = create(CoordinateSystem::latitude_longitude_height(DEGREE, METRE));
    assert!(!is_same(&metre, &high[1], EquivalentExceptAxisOrder));

    // The order of eastings and northings always matters.
    let plane = |base: GeodeticCrs, system| {
        crs_of(ProjectedCrs::new(named("test"), base, utm(31), system).unwrap())
    };
    let usual = plane(
        GeodeticCrs::epsg_4326(),
        CoordinateSystem::easting_northing(METRE),
    );
    let swapped = plane(
        GeodeticCrs::epsg_4326(),
        CoordinateSystem::northing_easting(METRE),
    );
    assert!(!is_same(&usual, &swapped, EquivalentExceptAxisOrder));
    // The order in the base CRS can be ignored, or may be unknown.
    let base = GeodeticCrs::ogc_crs84();
    let easting = || CoordinateSystem::easting_northing(METRE);
    let other = plane(base.clone(), easting());
    assert!(!is_same(&usual, &other, Equivalent));
    assert!(is_same(&usual, &other, EquivalentExceptAxisOrder));
    let other = plane(base.with_implicit_axes(true), easting());
    assert!(is_same(&usual, &other, Equivalent));
    assert!(!is_same(&usual, &other, Strict));
}

#[test]
fn projected_crs_compare_all_parts() {
    let usual = crs_of(projected());
    let create = |base, conversion, system| {
        crs_of(ProjectedCrs::new(named("test"), base, conversion, system).unwrap())
    };
    let easting = || CoordinateSystem::easting_northing(METRE);
    let wgs84 = GeodeticCrs::epsg_4326;
    assert!(is_same(
        &usual,
        &create(wgs84(), utm(31), easting()),
        Equivalent
    ));
    for other in [
        create(wgs84(), utm(32), easting()),
        create(GeodeticCrs::epsg_4269(), utm(31), easting()),
        create(
            wgs84(),
            utm(31),
            CoordinateSystem::easting_northing(UnitOfMeasure::FOOT),
        ),
    ] {
        assert!(!is_same(&usual, &other, Equivalent));
    }

    let usual = crs_of(derived_projected());
    let create = |base: ProjectedCrs, conversion: Conversion, system| {
        crs_of(DerivedProjectedCrs::new(
            named("test"),
            base,
            conversion,
            system,
        ))
    };
    let conversion = unimplemented_conversion;
    let other_base =
        as_projected(&crs_of(projected()).with_linear_unit(&my_unit()).unwrap()).clone();
    assert!(is_same(
        &usual,
        &create(projected(), conversion(), easting()),
        Equivalent
    ));
    for other in [
        create(projected(), utm(31), easting()),
        create(other_base, conversion(), easting()),
        create(
            projected(),
            conversion(),
            CoordinateSystem::northing_easting(METRE),
        ),
    ] {
        assert!(!is_same(&usual, &other, Equivalent));
    }
}

/// Upstream accepts some derived CRSs, but only on the right side.
#[test]
fn derived_crs_compare_like_upstream() {
    let compare = |a: Crs, b: Crs| {
        let is_same = |a: &Crs, b: &Crs| a.is_equivalent_to(b, Equivalent, None);
        assert!(is_same(&a, &a) && is_same(&b, &b));
        (is_same(&a, &b), is_same(&b, &a))
    };
    assert_eq!(
        compare(vertical().into(), derived_vertical().into()),
        (false, false)
    );
    assert_eq!(
        compare(temporal().into(), derived_temporal().into()),
        (true, false)
    );
    assert_eq!(
        compare(parametric().into(), derived_parametric().into()),
        (true, false)
    );
    let derived = derived_engineering(CoordinateSystem::easting_northing(METRE));
    assert_eq!(
        compare(engineering().into(), derived.clone().into()),
        (true, false)
    );

    // The conversions and the bases count too.
    let easting = || CoordinateSystem::easting_northing(METRE);
    let other = EngineeringCrs::derived(named(""), engineering(), utm(1), easting());
    assert!(!is_same(&derived.into(), &other.into(), Equivalent));
    let height = || CoordinateSystem::gravity_related_height(METRE);
    let other = VerticalCrs::derived(named(""), vertical(), utm(1), height()).unwrap();
    assert!(!is_same(
        &derived_vertical().into(),
        &other.into(),
        Equivalent
    ));
    let other =
        GeodeticCrs::derived(named(""), GeodeticCrs::epsg_4326(), utm(1), lat_long()).unwrap();
    assert!(!is_same(
        &derived_geographic().into(),
        &other.into(),
        Equivalent
    ));
}

#[test]
fn engineering_crs_compare_datums_and_axes() {
    let usual = crs_of(engineering());
    let easting = || CoordinateSystem::easting_northing(METRE);
    let datum = EngineeringDatum::new(named("Another datum"));
    let other = EngineeringCrs::new(named("Engineering CRS"), datum, easting());
    assert!(!is_same(&usual, &other.into(), Equivalent));
    let northing = CoordinateSystem::northing_easting(METRE);
    assert!(!is_same(
        &usual,
        &engineering_with(northing).into(),
        Equivalent
    ));
    // X and Y are only the same as easting and northing without directions.
    let axes = vec![axis("X", "X", East), axis("Y", "Y", North)];
    let plain = crs_of(engineering_with(system(Cartesian, axes)));
    assert!(is_same(&usual, &plain, Equivalent));
    let axes = vec![axis("X", "X", South), axis("Y", "Y", West)];
    let other = crs_of(engineering_with(system(Cartesian, axes)));
    assert!(!is_same(&usual, &other, Equivalent));
}

#[test]
fn bound_crs_compare_all_parts() {
    let create =
        |base: Crs, parameters: &[f64]| crs_of(BoundCrs::from_towgs84(base, parameters).unwrap());
    let usual = create(projected().into(), &TOWGS84);
    assert!(is_same(
        &usual,
        &create(projected().into(), &TOWGS84),
        Strict
    ));
    let other = create(projected().into(), &[1.0, 2.0, 3.0]);
    assert!(!is_same(&usual, &other, Equivalent));
    let other = create(GeodeticCrs::epsg_4326().into(), &TOWGS84);
    assert!(!is_same(&usual, &other, Equivalent));
    let Crs::Bound(bound) = &usual else {
        panic!("expected a bound CRS");
    };
    let other = BoundCrs::new(
        ObjectProperties::default(),
        Arc::clone(bound.base()),
        GeodeticCrs::epsg_4269(),
        Arc::clone(bound.transformation()),
    );
    assert!(!is_same(&usual, &other.into(), Equivalent));
}

#[test]
fn bound_crs_are_named_after_their_base() {
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    assert_eq!(bound.properties().name(), "WGS 84 / UTM zone 31N");
    let transformation = bound.transformation();
    assert_eq!(
        transformation.properties().name(),
        "Transformation from WGS 84 to WGS84"
    );
    let named_bound = BoundCrs::new(
        named("Mine"),
        Arc::clone(bound.base()),
        Arc::clone(bound.hub()),
        Arc::clone(transformation),
    );
    assert_eq!(named_bound.properties().name(), "Mine");
    BoundCrs::from_towgs84(vertical(), &TOWGS84).unwrap_err();
}

#[test]
fn grids_for_nad_shifts_use_greenwich() {
    let bound = BoundCrs::from_nadgrids(projected(), "grid.gsb");
    let transformation = bound.transformation();
    assert_eq!(transformation.properties().name(), "WGS 84 to WGS84");
    let source = transformation.source_crs().as_ref();
    assert_eq!(source, &GeodeticCrs::epsg_4326().into());
    assert_eq!(bound.hub().as_ref(), &GeodeticCrs::epsg_4326().into());

    let bound = BoundCrs::from_nadgrids(GeodeticCrs::epsg_4807(), "grid.gsb");
    assert_eq!(bound.base().as_ref(), &GeodeticCrs::epsg_4807().into());
    let transformation = bound.transformation();
    let greenwich = "NTF (Paris) (with Greenwich prime meridian)";
    assert_eq!(
        transformation.properties().name(),
        format!("{greenwich} to WGS84")
    );
    let source = transformation.source_crs().geodetic_crs().unwrap();
    assert_eq!(source.properties().name(), greenwich);
    assert_eq!(source.prime_meridian(), &PrimeMeridian::greenwich());
    assert_eq!(source.ellipsoid(), GeodeticCrs::epsg_4807().ellipsoid());
    let datum = source.single_datum();
    assert_eq!(
        datum.properties().name(),
        "Nouvelle Triangulation Francaise (Paris) (with Greenwich prime meridian)"
    );
    assert_eq!(source.coordinate_system(), &lat_long());

    // Without a geographic CRS, the base itself is the source.
    let bound = BoundCrs::from_nadgrids(GeodeticCrs::epsg_4978(), "grid.gsb");
    let source = bound.transformation().source_crs().as_ref();
    assert_eq!(source, &GeodeticCrs::epsg_4978().into());
}

#[test]
fn crs_find_geodetic_and_vertical_parts() {
    let wgs84 = GeodeticCrs::epsg_4326();
    let bound = |base: Crs| crs_of(BoundCrs::from_towgs84(base, &TOWGS84).unwrap());
    for crs in [
        derived_projected().into(),
        compound().into(),
        bound(projected().into()),
        bound(compound().into()),
    ] {
        assert_eq!(Crs::geodetic_crs(&crs), Some(&wgs84));
    }
    for crs in [
        vertical().into(),
        temporal().into(),
        engineering().into(),
        parametric().into(),
    ] {
        assert_eq!(Crs::geodetic_crs(&crs), None);
    }
    let geocentric = crs_of(GeodeticCrs::epsg_4978());
    assert!(geocentric.geodetic_crs().is_some());
    assert!(geocentric.geographic_crs().is_none());
    assert_eq!(bound(compound().into()).vertical_crs(), Some(&vertical()));
    assert_eq!(crs_of(temporal()).vertical_crs(), None);
}

fn with_area(crs: GeodeticCrs) -> GeodeticCrs {
    crs.with_domain(ObjectDomain::new(
        Some("Horizontal component of 3D system.".to_owned()),
        Some(Extent::world()),
    ))
    .with_domain(ObjectDomain::new(Some("No area".to_owned()), None))
}

#[test]
fn promoted_crs_tell_where_they_come_from() {
    let flat = crs_of(with_area(GeodeticCrs::epsg_4326()));
    assert_eq!(flat.domains().len(), 2);
    let high = flat.promote_to_3d(None, None).unwrap();
    assert_eq!(name(&high), "WGS 84");
    assert_eq!(remarks(&high), "Promoted to 3D from EPSG:4326");
    assert!(high.properties().identifiers().is_empty());
    let [domain] = high.domains() else {
        panic!("expected one domain");
    };
    assert_eq!(domain.scope(), None);
    assert_eq!(domain.domain_of_validity(), Some(&Extent::world()));
    let height = &high.coordinate_system().unwrap().axes()[2];
    assert_eq!(height.properties().name(), "Ellipsoidal height");
    assert_eq!((height.abbreviation(), height.direction()), ("h", Up));

    let renamed = flat.promote_to_3d(Some("New name"), None).unwrap();
    assert_eq!(name(&renamed), "New name");
    assert_eq!(name(&flat.promote_to_3d(Some(""), None).unwrap()), "WGS 84");
    let low = high.demote_to_2d(Some("Flat"), None).unwrap();
    assert_eq!((name(&low), remarks(&low)), ("Flat", ""));
    assert!(low.domains().is_empty());

    let with_remarks = crs_of(
        GeodeticCrs::new(
            epsg("test", 1).with_remarks("Old text"),
            GeodeticDatum::epsg_6326(),
            lat_long(),
        )
        .unwrap(),
    );
    let high = with_remarks.promote_to_3d(None, None).unwrap();
    assert_eq!(remarks(&high), "Promoted to 3D from EPSG:1. Old text");
    let two_ids = crs_of(GeodeticCrs::ogc_crs84().with_proj_extension("+proj=x"));
    let without_id = two_ids.with_name("x").demote_to_2d(None, None).unwrap();
    assert_eq!(without_id, two_ids.with_name("x"));

    let high = derived_vertical().into();
    assert_eq!(Crs::promote_to_3d(&high, None, None).unwrap(), high);
    let geocentric = crs_of(GeodeticCrs::epsg_4978());
    assert_eq!(geocentric.demote_to_2d(None, None).unwrap(), geocentric);
}

#[test]
fn database_gives_the_other_form_of_a_geographic_crs() {
    let source = Source(vec![GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4979()]);
    let flat = crs_of(GeodeticCrs::epsg_4326());
    let high = crs_of(GeodeticCrs::epsg_4979());
    assert_eq!(flat.promote_to_3d(Some("x"), Some(&source)).unwrap(), high);
    assert_eq!(high.demote_to_2d(Some("x"), Some(&source)).unwrap(), flat);

    let promoted = crs_of(projected())
        .promote_to_3d(None, Some(&source))
        .unwrap();
    assert_eq!(promoted.geodetic_crs(), Some(&GeodeticCrs::epsg_4979()));
    let demoted = promoted.demote_to_2d(None, Some(&source)).unwrap();
    assert_eq!(demoted.geodetic_crs(), Some(&GeodeticCrs::epsg_4326()));

    // Another datum, or another unit for the height, does not fit.
    let other_datum = GeodeticCrs::new(
        epsg("WGS 84", 1),
        GeodeticDatum::epsg_6269(),
        CoordinateSystem::latitude_longitude_height(DEGREE, METRE),
    )
    .unwrap();
    let other_unit = GeodeticCrs::new(
        epsg("WGS 84", 2),
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::latitude_longitude_height(DEGREE, UnitOfMeasure::FOOT),
    )
    .unwrap();
    for other in [other_datum, other_unit] {
        let source = Source(vec![other]);
        let promoted = flat.promote_to_3d(None, Some(&source)).unwrap();
        assert_eq!(remarks(&promoted), "Promoted to 3D from EPSG:4326");
    }
    // Without exactly one identifier, the database is not asked.
    let no_id = crs_of(geographic(GeodeticDatum::epsg_6326())).with_name("WGS 84");
    let promoted = no_id.promote_to_3d(None, Some(&source)).unwrap();
    assert!(promoted.properties().identifiers().is_empty());
    assert_eq!(remarks(&promoted), "");
}

#[test]
fn demoted_projections_lose_the_derivation_of_their_base() {
    let easting = CoordinateSystem::easting_northing(METRE);
    let crs = crs_of(ProjectedCrs::new(named("x"), derived_geographic(), utm(1), easting).unwrap());
    let high = crs.promote_to_3d(None, None).unwrap();
    assert!(as_projected(&high).base().base().is_some());
    let low = high.demote_to_2d(None, None).unwrap();
    assert!(as_projected(&low).base().base().is_none());
}

#[test]
fn bound_crs_with_grids_keep_a_flat_transformation() {
    let bound = crs_of(BoundCrs::from_nadgrids(projected(), "grid.gsb"));
    let Crs::Bound(high) = bound.promote_to_3d(None, None).unwrap() else {
        panic!("expected a bound CRS");
    };
    assert_eq!(axis_count(high.base()), 3);
    assert_eq!(axis_count(high.hub()), 2);
    let Crs::Bound(low) = crs_of(high).demote_to_2d(None, None).unwrap() else {
        panic!("expected a bound CRS");
    };
    assert_eq!(axis_count(low.base()), 2);

    let bound = crs_of(
        BoundCrs::from_towgs84(projected(), &TOWGS84)
            .unwrap()
            .with_domain(ObjectDomain::new(None, Some(Extent::world()))),
    );
    let high = bound.promote_to_3d(Some("High"), None).unwrap();
    assert_eq!((name(&high), high.domains().len()), ("High", 1));
    let low = high.demote_to_2d(Some("Low"), None).unwrap();
    assert_eq!((name(&low), low.domains().len()), ("Low", 0));
}

#[test]
fn swapped_axes_change_the_name_and_remarks() {
    let crs = crs_of(with_area(GeodeticCrs::epsg_4326()));
    let reversed = crs.reverse_axis_order().unwrap();
    assert_eq!(name(&reversed), "WGS 84 (with axis order reversed)");
    assert_eq!(
        remarks(&reversed),
        "Axis order reversed compared to EPSG:4326"
    );
    assert_eq!(reversed.domains(), crs.domains());
    assert_eq!(directions(&reversed), [East, North]);
    assert!(!reversed.needs_axis_swap());

    let again = reversed.reverse_axis_order().unwrap();
    assert_eq!(name(&again), "WGS 84");
    assert_eq!(directions(&again), [North, East]);
    let normalized = again.normalize_axis_order().unwrap();
    assert_eq!(
        name(&normalized),
        "WGS 84 (with axis order normalized for visualization)"
    );
    // With an identifier, remarks about an earlier swap are dropped.
    let with_id = normalized.with_id(Identifier::new("X", 1));
    let again = with_id.reverse_axis_order().unwrap();
    assert_eq!((name(&again), remarks(&again)), ("WGS 84", ""));

    let both = crs_of(
        CompoundCrs::new(epsg("Both", 9), vec![crs.clone().into(), vertical().into()]).unwrap(),
    );
    assert!(both.needs_axis_swap());
    let Crs::Compound(reversed) = both.reverse_axis_order().unwrap() else {
        panic!("expected a compound CRS");
    };
    assert_eq!(
        reversed.properties().name(),
        "WGS 84 (with axis order reversed) + ODN height"
    );
    assert_eq!(
        reversed.properties().remarks(),
        "Axis order reversed compared to EPSG:9"
    );
    assert_eq!(reversed.components()[1].as_ref(), &vertical().into());

    let Crs::Geodetic(reversed) = crs_of(derived_geographic()).reverse_axis_order().unwrap() else {
        panic!("expected a geodetic CRS");
    };
    assert!(reversed.base().is_none());
}

#[test]
fn some_crs_have_no_axis_order() {
    let ordinal = CoordinateSystemKind::Ordinal;
    let axes = vec![axis("a", "a", North), axis("b", "b", East)];
    for crs in [
        GeodeticCrs::epsg_4978().into(),
        vertical().into(),
        temporal().into(),
        parametric().into(),
        engineering_with(system(ordinal, axes)).into(),
        BoundCrs::from_towgs84(projected(), &TOWGS84)
            .unwrap()
            .into(),
    ] {
        let error = Crs::reverse_axis_order(&crs).unwrap_err();
        assert_eq!(error, CoreError::NoAxisOrder { crs: crs.kind() });
        assert_eq!(crs.normalize_axis_order().unwrap(), crs);
    }
}

#[test]
fn polar_crs_put_the_easting_first() {
    let create = |first: (AxisDirection, f64), second: (AxisDirection, f64)| {
        let axis =
            |(direction, meridian)| axis("x", "x", direction).with_meridian(degrees(meridian));
        let system = system(Cartesian, vec![axis(first), axis(second)]);
        let base = GeodeticCrs::epsg_4326();
        crs_of(ProjectedCrs::new(named("polar"), base, utm(1), system).unwrap())
    };
    for (first, second, expected) in [
        ((South, 180.0), (South, 90.0), true),
        ((North, 0.0), (North, 90.0), true),
        ((North, 180.0), (North, -90.0), true),
        ((South, 90.0), (South, 180.0), false),
        ((North, 90.0), (North, 0.0), false),
        ((North, 0.0), (North, -90.0), false),
        ((South, 0.0), (South, 90.0), false),
    ] {
        let crs = create(first, second);
        assert_eq!(crs.needs_axis_swap(), expected);
        let normalized = crs.normalize_axis_order().unwrap();
        assert_eq!(normalized != crs, expected);
    }
    let axes = vec![axis("x", "x", South), axis("y", "y", South)];
    let base = GeodeticCrs::epsg_4326();
    let crs = ProjectedCrs::new(named("x"), base, utm(1), system(Cartesian, axes)).unwrap();
    assert!(!crs_of(crs).needs_axis_swap());
}

#[test]
fn crs_get_another_name_or_identifier() {
    let crs = crs_of(projected()).with_name("Old grid (deprecated)");
    assert_eq!(name(&crs), "Old grid");
    assert!(crs.properties().is_deprecated());
    assert_eq!(crs.properties().epsg_code(), Some(32631));
    assert!(crs.with_name("Other").properties().is_deprecated());

    let crs = crs.with_id(Identifier::new("Mine", 7));
    let [id] = crs.properties().identifiers() else {
        panic!("expected one identifier");
    };
    assert_eq!((id.code_space(), id.code()), (Some("Mine"), "7"));

    // Only the name and the deprecated flag stay when a part changes.
    let changed = crs.with_linear_unit(&my_unit()).unwrap();
    assert_eq!(name(&changed), "Old grid");
    assert!(changed.properties().is_deprecated());
    assert!(changed.properties().identifiers().is_empty());
}

#[test]
fn crs_know_their_authority() {
    let crs = crs_of(projected());
    assert_eq!(crs.originating_authority(), Some("EPSG"));
    let high = crs.promote_to_3d(None, None).unwrap();
    assert_eq!(high.originating_authority(), Some("EPSG"));
    assert_eq!(crs_of(engineering()).originating_authority(), None);
    let two = named("x")
        .with_id(Identifier::new("A", 1))
        .with_id(Identifier::new("B", 2));
    let two = GeodeticCrs::new(two, GeodeticDatum::epsg_6326(), lat_long()).unwrap();
    assert_eq!(crs_of(two).originating_authority(), None);
}

#[test]
fn deprecated_crs_have_replacements() {
    let source = Source(Vec::new());
    let found = crs_of(projected()).replacements(&source);
    assert_eq!(found, [GeodeticCrs::epsg_4326().into()]);
    assert!(crs_of(engineering()).replacements(&source).is_empty());
    let engineering = crs_of(engineering()).with_id(Identifier::new("A", 1));
    assert!(engineering.replacements(&source).is_empty());
}

#[test]
fn vertical_crs_know_their_geoid_models() {
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    let model = Arc::clone(bound.transformation());
    let crs = vertical().with_geoid_model(Arc::clone(&model));
    assert_eq!(crs.geoid_models(), [model]);
    assert!(vertical().geoid_models().is_empty());
}

fn pair(first: impl Into<Crs>, second: impl Into<Crs>) -> Result<CompoundCrs, CoreError> {
    CompoundCrs::new(named("pair"), vec![shared(first), shared(second)])
}

#[test]
fn compound_crs_check_their_first_two_parts() {
    let engineering_axes = |count: usize| {
        let axes = vec![
            axis("a", "a", North),
            axis("b", "b", East),
            axis("c", "c", Up),
        ];
        let axes = axes.into_iter().take(count).collect::<Vec<_>>();
        let kind = if count == 1 { Vertical } else { Cartesian };
        crs_of(engineering_with(system(kind, axes)))
    };
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    let wgs84 = GeodeticCrs::epsg_4326;

    pair(bound, vertical()).unwrap();
    pair(wgs84(), engineering_axes(1)).unwrap();
    pair(projected(), engineering_axes(1)).unwrap();
    pair(engineering_axes(2), vertical()).unwrap();
    for first in [
        wgs84().into(),
        GeodeticCrs::epsg_4978().into(),
        projected().into(),
        derived_projected().into(),
        vertical().into(),
        engineering_axes(3),
    ] {
        pair(Crs::clone(&first), temporal()).unwrap();
        pair(first, parametric()).unwrap();
    }

    pair(wgs84(), engineering_axes(2)).unwrap_err();
    pair(GeodeticCrs::epsg_4978(), vertical()).unwrap_err();
    pair(engineering_axes(3), vertical()).unwrap_err();
    pair(engineering_axes(2), engineering_axes(1)).unwrap_err();
    pair(vertical(), vertical()).unwrap_err();
    pair(temporal(), vertical()).unwrap_err();
    pair(temporal(), temporal()).unwrap_err();
    pair(compound(), temporal()).unwrap_err();
    let high = crs_of(projected()).promote_to_3d(None, None).unwrap();
    pair(high, vertical()).unwrap_err();

    let unnamed = crs_of(projected()).with_name("");
    let crs = CompoundCrs::from_components(vec![unnamed.into(), vertical().into()]).unwrap();
    assert_eq!(crs.properties().name(), "unnamed + ODN height");
}

/// A vertical CRS for heights above the ellipsoid.
fn ellipsoidal(wkt1_type: &str, direction: AxisDirection, unit: UnitOfMeasure) -> Crs {
    let datum = VerticalDatum::new(named("Ellipsoid")).with_wkt1_type(wkt1_type);
    let axis = Axis::new(named("Up"), "", direction, unit);
    let system = system(Vertical, vec![axis]);
    VerticalCrs::new(named("Ellipsoid height"), datum, system)
        .unwrap()
        .into()
}

#[test]
fn heights_above_the_ellipsoid_give_a_3d_crs() {
    let create = |first: Crs, second: Crs| {
        CompoundCrs::new_or_3d(named("Compound"), vec![first.into(), second.into()], None)
    };
    let usual = || ellipsoidal("2002", Up, METRE);
    let high = create(projected().into(), usual()).unwrap();
    assert_eq!(name(&high), "WGS 84 / UTM zone 31N");
    assert_eq!(directions(&high), [East, North, Up]);
    let foot = || ellipsoidal("2002", Up, UnitOfMeasure::FOOT);
    let wgs84 = GeodeticCrs::epsg_4326;
    for (first, height) in [
        (crs_of(wgs84()), foot()),
        (wgs84().into(), ellipsoidal("2002", Down, METRE)),
        (projected().into(), ellipsoidal("2002", Down, METRE)),
    ] {
        let expected = format!("{} (Ellipsoid height)", name(&first));
        let high = create(first, height.clone()).unwrap();
        assert_eq!(name(&high), expected);
        let axis = &high.coordinate_system().unwrap().axes()[2];
        let given = &height.coordinate_system().unwrap().axes()[0];
        assert_eq!(axis.direction(), given.direction());
        assert_eq!(axis.unit(), given.unit());
        assert_eq!(axis.abbreviation(), "h");
    }
    // All axes of a plane need the same unit.
    create(projected().into(), foot()).unwrap_err();
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    let Crs::Bound(high) = create(bound.into(), usual()).unwrap() else {
        panic!("expected a bound CRS");
    };
    assert_eq!(axis_count(high.base()), 3);

    let other = create(projected().into(), ellipsoidal("2005", Up, METRE)).unwrap();
    assert_eq!(
        (name(&other), other.kind()),
        ("Compound", CrsKind::Compound)
    );
}

#[test]
fn geographic_crs_can_stand_for_a_height() {
    let create = |first: Crs, second: GeodeticCrs| {
        CompoundCrs::new_or_3d(named("x"), vec![first.into(), second.into()], None)
    };
    let wgs84 = GeodeticCrs::epsg_4326;
    let Crs::Geodetic(base) = crs_of(wgs84()).promote_to_3d(None, None).unwrap() else {
        panic!("expected a geodetic CRS");
    };
    for first in [wgs84().into(), projected().into()] {
        let high = create(first, base.clone()).unwrap();
        assert_eq!(axis_count(&high), 3);
    }
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    assert!(matches!(
        create(bound.into(), base.clone()).unwrap(),
        Crs::Bound(_)
    ));
    let nad83 = crs_of(GeodeticCrs::epsg_4269());
    let error = create(nad83, base.clone()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the geographic CRS of the height differs from that of the horizontal part"
    );
    // A vertical CRS cannot come first.
    let error = create(vertical().into(), base).unwrap_err();
    assert!(matches!(error, CoreError::UnsuitableComponents { .. }));
}

#[test]
fn linear_units_only_change_lengths() {
    let change = |crs: &Crs| crs.with_linear_unit(&my_unit()).unwrap();
    let first_unit = |crs: &Crs| {
        let axes = crs.coordinate_system().unwrap().axes();
        axes[0].unit().clone()
    };
    let flat = crs_of(GeodeticCrs::epsg_4326());
    assert_eq!(change(&flat), flat);
    let ordinal = CoordinateSystemKind::Ordinal;
    let axes = vec![axis("a", "a", North), axis("b", "b", East)];
    let crs = crs_of(engineering_with(system(ordinal, axes)));
    assert_eq!(change(&crs), crs);
    let height = engineering_with(system(Vertical, vec![axis("h", "h", Up)]));
    assert_eq!(first_unit(&change(&height.into())), my_unit());

    // Any coordinate system fits a derived projected CRS.
    let crs = DerivedProjectedCrs::new(named("x"), projected(), utm(1), lat_long());
    assert_eq!(first_unit(&change(&crs.into())), DEGREE);
    let Crs::Vertical(changed) = change(&derived_vertical().into()) else {
        panic!("expected a vertical CRS");
    };
    assert!(changed.base().is_none());
}

#[test]
fn parameter_units_keep_the_axes() {
    let crs = projected().with_parameter_unit(&my_unit(), true);
    assert_eq!(crs.coordinate_system(), projected().coordinate_system());
    assert_eq!(crs.base(), projected().base());
    assert_eq!(crs.properties().name(), projected().properties().name());
    assert!(crs.properties().identifiers().is_empty());
}

#[test]
fn flat_part_needs_the_same_axes_and_a_geographic_crs() {
    let flat = GeodeticCrs::epsg_4326();
    let create = |kind, longitude| {
        let mut axes = axes_with_unit(
            vec![("Latitude", "lat", North), ("Longitude", "lon", longitude)],
            &DEGREE,
        );
        axes.push(axis("Height", "h", Up));
        let system = CoordinateSystem::new(kind, named(""), axes).unwrap();
        GeodeticCrs::new(named("x"), GeodeticDatum::epsg_6326(), system).unwrap()
    };
    let ellipsoidal = CoordinateSystemKind::Ellipsoidal;
    assert!(flat.is_2d_part_of(&create(ellipsoidal, East), None));
    assert!(!flat.is_2d_part_of(&create(ellipsoidal, West), None));
    let spherical = create(CoordinateSystemKind::Spherical, East);
    assert!(!flat.is_2d_part_of(&spherical, None));
}

#[test]
fn planetocentric_crs_cannot_be_combined_with_a_height() {
    let axes = vec![
        ("Planetocentric latitude", "U", North),
        ("Planetocentric longitude", "V", East),
    ];
    let axes = axes_with_unit(axes, &DEGREE);
    let system = system(CoordinateSystemKind::Spherical, axes);
    let crs = GeodeticCrs::new(named("x"), GeodeticDatum::epsg_6326(), system).unwrap();
    pair(crs, vertical()).unwrap_err();
}

#[test]
fn geographic_height_needs_the_same_name() {
    let high = crs_of(GeodeticCrs::epsg_4979());
    let create = |first: Crs| {
        let components = vec![first.into(), high.clone().into()];
        CompoundCrs::new_or_3d(named("x"), components, None)
    };
    let flat = high.demote_to_2d(None, None).unwrap();
    assert_eq!(axis_count(&create(flat.clone()).unwrap()), 3);
    let error = create(flat.with_name("Another name")).unwrap_err();
    assert_eq!(error, CoreError::DifferentGeographicCrs);
}

/// Ignoring the axis order is not stricter than the usual comparison.
#[test]
fn other_forms_of_a_conversion_are_equivalent_with_any_axis_order() {
    use projrs_core::conversion::codes::{
        METHOD_MERCATOR_VARIANT_A as A, METHOD_MERCATOR_VARIANT_B as B,
    };
    let values = vec![
        degrees(0.0),
        degrees(1.0),
        scale(0.9),
        metres(3.0),
        metres(4.0),
    ];
    let one = Conversion::from_method_code(named("x"), A, values).unwrap();
    let two = one.to_method(B, &EllipsoidDefinition::wgs84()).unwrap();
    let create = |conversion| {
        let system = CoordinateSystem::easting_northing(METRE);
        crs_of(ProjectedCrs::new(named("x"), GeodeticCrs::epsg_4326(), conversion, system).unwrap())
    };
    let (one, two) = (create(one), create(two));
    assert!(is_same(&one, &two, Equivalent));
    assert!(is_same(&one, &two, EquivalentExceptAxisOrder));
    assert!(!is_same(&one, &two, Strict));
}

/// As upstream, the members do not count.
#[test]
fn ensembles_compare_by_name() {
    let create = |name: &str, members: [&str; 2]| {
        let members = members.map(geodetic_member).to_vec();
        let accuracy = PositionalAccuracy::new("2");
        let ensemble = DatumEnsemble::new(named(name), members, accuracy).unwrap();
        crs_of(geographic(ensemble))
    };
    let usual = create("e", ["a", "b"]);
    assert!(is_same(&usual, &create("e", ["a", "c"]), Strict));
    assert!(!is_same(&usual, &create("f", ["a", "b"]), Strict));
}

#[test]
fn strict_comparison_sees_unspecified_axes() {
    let unspecified = |name| axis(name, name, AxisDirection::Unspecified);
    let axes = vec![unspecified("X"), unspecified("Y")];
    let plain = crs_of(engineering_with(system(Cartesian, axes)));
    assert!(is_same(&plain, &engineering().into(), Equivalent));
    assert!(!is_same(&plain, &engineering().into(), Strict));
}

#[test]
fn compound_crs_compare_the_number_of_parts() {
    let two = vec![shared(projected()), shared(vertical())];
    let mut three = two.clone();
    three.push(shared(temporal()));
    let create = |components| crs_of(CompoundCrs::new(named("x"), components).unwrap());
    assert!(!is_same(&create(two), &create(three), Equivalent));
}

#[test]
fn changed_vertical_crs_lose_their_geoid_models() {
    let bound = BoundCrs::from_towgs84(projected(), &TOWGS84).unwrap();
    let crs = vertical().with_geoid_model(Arc::clone(bound.transformation()));
    let Crs::Vertical(changed) = crs_of(crs).with_linear_unit(&my_unit()).unwrap() else {
        panic!("expected a vertical CRS");
    };
    assert!(changed.geoid_models().is_empty());
}

#[test]
fn database_is_only_used_for_the_same_crs() {
    // A derived CRS is never replaced.
    let derived = GeodeticCrs::derived(
        epsg("WGS 84", 4326),
        GeodeticCrs::epsg_4326(),
        utm(1),
        lat_long(),
    )
    .unwrap();
    let source = Source(vec![GeodeticCrs::epsg_4979()]);
    let Crs::Geodetic(high) = crs_of(derived).promote_to_3d(None, Some(&source)).unwrap() else {
        panic!("expected a geodetic CRS");
    };
    assert_eq!(high.base().unwrap().as_ref(), &GeodeticCrs::epsg_4979());

    // The 2D form must have the same datum.
    let other =
        GeodeticCrs::new(epsg("WGS 84", 1), GeodeticDatum::epsg_6269(), lat_long()).unwrap();
    let source = Source(vec![other]);
    let low = crs_of(GeodeticCrs::epsg_4979())
        .demote_to_2d(None, Some(&source))
        .unwrap();
    assert!(low.properties().identifiers().is_empty());

    // Two identifiers could mean different objects.
    let two = epsg("WGS 84", 4326).with_id(Identifier::new("B", 2));
    let two = GeodeticCrs::new(two, GeodeticDatum::epsg_6326(), lat_long()).unwrap();
    let source = Source(vec![GeodeticCrs::epsg_4979()]);
    let high = crs_of(two).promote_to_3d(None, Some(&source)).unwrap();
    assert!(high.properties().identifiers().is_empty());
}

#[test]
fn swapped_compound_crs_keep_their_area() {
    let components = vec![GeodeticCrs::epsg_4326().into(), vertical().into()];
    let domain = ObjectDomain::new(None, Some(Extent::world()));
    let crs = CompoundCrs::new(named("x"), components).unwrap();
    let crs = crs_of(crs.with_domain(domain));
    let swapped = crs.normalize_axis_order().unwrap();
    assert_ne!(swapped, crs);
    assert_eq!(swapped.domains(), crs.domains());
}

#[test]
fn planetocentric_crs_keep_their_axis_order() {
    let axes = vec![
        ("Planetocentric latitude", "U", North),
        ("Planetocentric longitude", "V", East),
    ];
    let axes = axes_with_unit(axes, &DEGREE);
    let system = system(CoordinateSystemKind::Spherical, axes);
    let crs = GeodeticCrs::new(named("x"), GeodeticDatum::epsg_6326(), system).unwrap();
    let crs = crs_of(crs);
    assert_eq!(crs.normalize_axis_order().unwrap(), crs);
}
