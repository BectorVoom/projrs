//! Tests for datums, ported from upstream, and for the rules around aliases.

#![allow(clippy::unwrap_used)]

use projrs_core::datum::{
    CelestialBodySource, Datum, DatumEnsemble, EARTH, EllipsoidDefinition, EngineeringDatum,
    GeodeticDatum, ParametricDatum, PrimeMeridian, RealizationMethod, TemporalDatum, VerticalDatum,
    guess_celestial_body,
};
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{AliasSource, Criterion, DateTime, ObjectDomain, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

use Criterion::{Equivalent, Strict};

const MINOR: f64 = 6_356_752.314_245_18;

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn year(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::YEAR)
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn datum(name: &str) -> GeodeticDatum {
    GeodeticDatum::new(
        named(name),
        EllipsoidDefinition::wgs84(),
        PrimeMeridian::greenwich(),
    )
}

fn flattened(a: f64, inverse_flattening: f64) -> EllipsoidDefinition {
    EllipsoidDefinition::flattened(named(""), metres(a), inverse_flattening, "Earth")
}

fn two_axis(a: f64, b: f64) -> EllipsoidDefinition {
    EllipsoidDefinition::two_axis(named(""), metres(a), metres(b), "Earth")
}

// Upstream: test_datum.cpp datum.ellipsoid_from_sphere
// Upstream: test_datum.cpp datum.ellipsoid_from_inverse_flattening
// Upstream: test_datum.cpp datum.ellipsoid_from_semi_minor_axis
#[test]
fn ellipsoids_are_compared() {
    let sphere = EllipsoidDefinition::sphere(named(""), metres(6_378_137.0), "Earth");
    let flat = flattened(6_378_137.0, 298.257_223_563);
    let axes = two_axis(6_378_137.0, MINOR);
    for ellipsoid in [&sphere, &flat, &axes] {
        assert!(ellipsoid.is_equivalent_to(ellipsoid, Strict));
    }
    let text = |ellipsoid: &EllipsoidDefinition| {
        let options = ProjStringOptions::new();
        ellipsoid.to_proj_string(&options).unwrap()
    };
    assert_eq!(text(&sphere), "+R=6378137");
    assert_eq!(text(&flat), "+ellps=WGS84");
    assert_eq!(text(&axes), "+ellps=WGS84");
    assert!((flat.computed_semi_minor_axis().value() - MINOR).abs() < 1e-8);
    assert_eq!(axes.semi_minor_axis(), Some(&metres(MINOR)));
    assert_eq!(axes.computed_semi_minor_axis(), metres(MINOR));
    assert_eq!(axes.inverse_flattening(), None);
    assert_eq!(axes.semi_major_axis(), &metres(6_378_137.0));
    assert!((axes.computed_inverse_flattening() - 298.257_223_563).abs() < 1e-10);
    assert!(!axes.is_sphere() && !flat.is_sphere());
    for (a, b) in [(&flat, &axes), (&axes, &flat)] {
        assert!(!a.is_equivalent_to(b, Strict));
        assert!(a.is_equivalent_to(b, Equivalent));
    }
    for other in [&sphere, &EllipsoidDefinition::grs1980()] {
        assert!(!flat.is_equivalent_to(other, Equivalent));
        assert!(!other.is_equivalent_to(&flat, Equivalent));
    }
    assert!(!axes.is_equivalent_to(&two_axis(6_378_137.0, MINOR + 1.0), Equivalent));
    assert!(!flat.is_equivalent_to(&flattened(6_378_138.0, 298.257_223_563), Equivalent));
    assert!(two_axis(5.0, 5.0).is_sphere());
    assert_eq!(two_axis(5.0, 5.0).computed_inverse_flattening(), 0.0);
    let expected = 0.006_694_379_990_14;
    assert!((flat.squared_eccentricity() - expected).abs() < 1e-14);
    assert!((axes.shape().unwrap().eccentricity_squared() - expected).abs() < 1e-14);
    assert_eq!(sphere.squared_eccentricity(), 0.0);
}

#[test]
fn clarke_1880_has_several_definitions() {
    let modified = |a, inverse_flattening| {
        let name = named("Clarke 1880 mod.");
        EllipsoidDefinition::flattened(name, metres(a), inverse_flattening, "Earth")
    };
    let reference = modified(6_378_249.145, 293.4663);
    let other = flattened(6_378_249.145, 293.465);
    assert!(reference.is_equivalent_to(&other, Equivalent));
    assert!(other.is_equivalent_to(&reference, Equivalent));
    assert!(!reference.is_equivalent_to(&modified(6_378_249.145, 293.465), Strict));
    assert!(!reference.is_equivalent_to(&flattened(6_378_249.145, 293.46), Equivalent));
    assert!(!reference.is_equivalent_to(&flattened(6_378_250.0, 293.4663), Equivalent));
}

// Upstream: test_datum.cpp datum.ellipsoid_to_PROJString
// Upstream: test_datum.cpp datum.prime_meridian_to_PROJString
// Partial: the PROJ strings around the names
#[test]
fn known_shapes_have_names_in_proj_strings() {
    let name = |ellipsoid: &EllipsoidDefinition| ellipsoid.proj_name();
    assert_eq!(
        name(&EllipsoidDefinition::wgs84()),
        Some(("WGS84", "WGS 84"))
    );
    assert_eq!(
        name(&EllipsoidDefinition::grs1980()),
        Some(("GRS80", "GRS 1980"))
    );
    assert_eq!(
        name(&two_axis(6_378_137.0, MINOR)),
        Some(("WGS84", "WGS 84"))
    );
    assert_eq!(
        name(&EllipsoidDefinition::clarke_1866()),
        Some(("clrk66", "Clarke 1866"))
    );
    assert_eq!(
        name(&two_axis(6_370_997.0, 6_370_997.0)).unwrap().0,
        "sphere"
    );
    let kilometre = UnitOfMeasure::new("km", 1000.0, UnitKind::Linear);
    let small = Measure::new(10.0, kilometre.clone());
    assert_eq!(
        name(&EllipsoidDefinition::flattened(
            named(""),
            small,
            0.5,
            "Earth"
        )),
        None
    );
    let a = Measure::new(6378.137, kilometre);
    let in_kilometres = EllipsoidDefinition::flattened(named(""), a, 298.257_223_563, "Earth");
    assert_eq!(name(&in_kilometres).unwrap().0, "WGS84");

    let id = Identifier::new("X", 1);
    let unknown = EllipsoidDefinition::flattened(
        named("unknown").with_id(id.clone()),
        metres(6_378_137.0),
        298.257_222_101,
        "Earth",
    );
    let identified = unknown.identify();
    assert_eq!(identified.properties().name(), "GRS 1980");
    assert_eq!(identified.properties().identifiers(), [id]);
    assert_eq!(flattened(1.0, 2.0).identify().properties().name(), "");
    let nameless = flattened(6_378_137.0, 298.257_223_563);
    assert_eq!(nameless.identify().properties().name(), "WGS 84");
    let own_name = EllipsoidDefinition::flattened(named("x"), metres(6_378_137.0), 298.25, "Earth");
    assert_eq!(own_name.identify(), own_name);

    let meridian = |value, unit| PrimeMeridian::new(named(""), Measure::new(value, unit));
    assert_eq!(PrimeMeridian::greenwich().proj_name(), Some("greenwich"));
    assert_eq!(PrimeMeridian::paris().proj_name(), Some("paris"));
    assert_eq!(
        meridian(-17.0 - 2.0 / 3.0, UnitOfMeasure::DEGREE).proj_name(),
        Some("ferro")
    );
    assert_eq!(meridian(3.5, UnitOfMeasure::DEGREE).proj_name(), None);
    assert_eq!(meridian(1e-6, UnitOfMeasure::DEGREE).proj_name(), None);
    assert_eq!(meridian(100.0, UnitOfMeasure::GRAD).proj_name(), None);
}

#[test]
fn prime_meridians_are_compared() {
    let paris = PrimeMeridian::paris();
    let near = |value| PrimeMeridian::new(named("PARIS"), Measure::new(value, UnitOfMeasure::GRAD));
    assert!(paris.is_equivalent_to(&near(2.596_921_31), Equivalent));
    assert!(!paris.is_equivalent_to(&near(2.596_921_31), Strict));
    assert!(!paris.is_equivalent_to(&near(2.5970), Equivalent));
    assert!(
        !PrimeMeridian::greenwich()
            .is_equivalent_to(&PrimeMeridian::reference_meridian(), Equivalent)
    );
}

// Upstream: test_datum.cpp datum.datum_with_ANCHOR
// Upstream: test_datum.cpp datum.datum_with_ANCHOREPOCH
// Partial: the WKT
#[test]
fn anchors_count_in_strict_comparisons() {
    let plain = datum("x");
    let anchored = datum("x").with_anchor("My anchor");
    assert_eq!(
        (anchored.anchor(), anchored.anchor_epoch()),
        (Some("My anchor"), None)
    );
    let dated = datum("x").with_publication_date(DateTime::new("1984-01-01"));
    assert_eq!(
        dated.publication_date().map(DateTime::as_str),
        Some("1984-01-01")
    );
    for other in [&anchored, &dated] {
        assert!(!plain.is_equivalent_to(other, Strict, None));
        assert!(plain.is_equivalent_to(other, Equivalent, None));
    }
    // As in upstream, the epoch is never compared.
    let epoch = datum("x").with_anchor_epoch(year(2002.5));
    assert_eq!(epoch.anchor_epoch(), Some(&year(2002.5)));
    assert!(plain.is_equivalent_to(&epoch, Strict, None));
}

fn check_both(a: &str, b: &str, criterion: Criterion, aliases: Option<&dyn AliasSource>) -> bool {
    let result = datum(a).is_equivalent_to(&datum(b), criterion, aliases);
    assert_eq!(
        datum(b).is_equivalent_to(&datum(a), criterion, aliases),
        result,
        "{a} {b}"
    );
    result
}

// Upstream: test_datum.cpp datum.unknown_datum
// Upstream: test_datum.cpp datum.compare_with_D_prefixing
#[test]
fn unknown_and_esri_names() {
    assert!(!check_both("my_datum", "unknown", Strict, None));
    assert!(check_both("my_datum", "unknown", Equivalent, None));
    assert!(!check_both("my_datum", "D_my_datum", Strict, None));
    assert!(check_both("my_datum", "D_my_datum", Equivalent, None));
    assert!(check_both("My Datum", "d_my_datum", Equivalent, None));
    assert!(!check_both("my_datum", "D_other_datum", Equivalent, None));
    assert!(!check_both("D_my_datum", "D_other_datum", Equivalent, None));
}

/// Knows X:1, with the official name `Official`, and X:3, which can be found only
/// by its identifier.
struct TwoDatums;

impl AliasSource for TwoDatums {
    fn datum_name(&self, id: &Identifier) -> Option<String> {
        match id.code() {
            "1" => Some("Official".to_owned()),
            "3" => Some("Second".to_owned()),
            _ => None,
        }
    }

    fn datum_aliases(&self, id: &Identifier) -> Vec<String> {
        match id.code() {
            "1" => vec!["Alias A".to_owned(), "Alias B".to_owned()],
            "3" => vec!["Alias C".to_owned()],
            _ => vec![],
        }
    }

    fn datum_aliases_by_name(&self, name: &str) -> Vec<String> {
        let aliases = ["Alias A", "Alias B", "Unknown based on A ellipsoid"];
        if name == "Official" {
            aliases.map(str::to_owned).into()
        } else {
            vec![]
        }
    }
}

#[test]
fn aliases_come_from_a_database() {
    let aliases: Option<&dyn AliasSource> = Some(&TwoDatums);
    assert!(check_both("Official", "alias_a", Equivalent, aliases));
    assert!(check_both("D_Official", "Alias A", Equivalent, aliases));
    assert!(!check_both("Official", "Alias A", Equivalent, None));
    assert!(!check_both("Official", "Alias A", Strict, aliases));
    // Two aliases alone do not show that the datum is the same one.
    assert!(!check_both("Alias A", "Alias B", Equivalent, aliases));
    let with_id = |name: &str, code| {
        GeodeticDatum::new(
            named(name).with_id(Identifier::new("X", code)),
            EllipsoidDefinition::wgs84(),
            PrimeMeridian::greenwich(),
        )
    };
    for (code, expected) in [(1, true), (2, false)] {
        let a = with_id("Alias A", code);
        assert_eq!(
            a.is_equivalent_to(&datum("Alias B"), Equivalent, aliases),
            expected
        );
        assert_eq!(
            datum("Alias B").is_equivalent_to(&a, Equivalent, aliases),
            expected
        );
        assert!(!a.is_equivalent_to(&datum("Other"), Equivalent, aliases));
    }
    let third = with_id("Alias C", 3);
    assert!(third.is_equivalent_to(&datum("Second"), Equivalent, aliases));
    assert!(!third.is_equivalent_to(&datum("Official"), Equivalent, aliases));
    // Aliases do not count for names that upstream makes up.
    assert!(!check_both(
        "Official",
        "Unknown based on A ellipsoid",
        Equivalent,
        aliases
    ));
    let made_up = "Unknown based on Alias A ellipsoid";
    assert!(!check_both(made_up, "Alias A", Equivalent, aliases));
}

// Upstream: test_datum.cpp datum.dynamic_geodetic_reference_frame
// Upstream: test_datum.cpp datum.dynamic_vertical_reference_frame
// Partial: the WKT
#[test]
fn dynamic_datums_are_compared() {
    let model = || Some("My model".to_owned());
    let dynamic = |epoch, model| datum("test").with_frame_reference_epoch(year(epoch), model);
    let first = dynamic(2018.5, model());
    assert!(first.is_equivalent_to(&first, Strict, None));
    for (static_datum, equivalent) in [(datum("test"), true), (datum("test2"), false)] {
        for (a, b) in [(&first, &static_datum), (&static_datum, &first)] {
            assert!(!a.is_equivalent_to(b, Strict, None));
            assert_eq!(a.is_equivalent_to(b, Equivalent, None), equivalent);
        }
    }
    assert!(!first.is_equivalent_to(&dynamic(2019.5, model()), Equivalent, None));
    assert!(!first.is_equivalent_to(&dynamic(2018.5, None), Equivalent, None));
    assert!(first.is_equivalent_to(&dynamic(2018.5, Some("MY_MODEL".into())), Equivalent, None));

    let plain = || VerticalDatum::new(named("test")).with_anchor("My anchor");
    let dynamic = plain().with_frame_reference_epoch(year(2018.5), model());
    assert!(dynamic.is_dynamic() && dynamic.is_equivalent_to(&dynamic, Strict));
    for (a, b) in [(&dynamic, &plain()), (&plain(), &dynamic)] {
        assert!(!a.is_equivalent_to(b, Strict));
        assert!(a.is_equivalent_to(b, Equivalent));
        assert!(!a.is_equivalent_to(&VerticalDatum::new(named("test2")), Equivalent));
    }
    let levelling = plain().with_realization_method(RealizationMethod::Levelling);
    assert_eq!(
        levelling.realization_method(),
        Some(RealizationMethod::Levelling)
    );
    assert!(!levelling.is_equivalent_to(&plain(), Equivalent));
    assert_eq!(plain().wkt1_type(), "2005");
    assert_eq!(plain().with_wkt1_type("2002").wkt1_type(), "2002");
}

#[test]
fn other_kinds_of_datums_are_compared() {
    let temporal = |origin: &str, calendar: &str| {
        Datum::Temporal(TemporalDatum::new(
            named("t"),
            DateTime::new(origin),
            calendar,
        ))
    };
    let gregorian = TemporalDatum::PROLEPTIC_GREGORIAN;
    let engineering = |name: &str| Datum::Engineering(EngineeringDatum::new(named(name)));
    let parametric = |name: &str| Datum::Parametric(ParametricDatum::new(named(name)));
    let compare = |a: &Datum, b: &Datum, criterion| {
        let result = a.is_equivalent_to(b, criterion, None);
        assert_eq!(b.is_equivalent_to(a, criterion, None), result);
        result
    };
    let first = temporal("0000-01-01", gregorian);
    assert!(compare(&first, &first, Strict));
    assert!(!compare(
        &first,
        &temporal("0001-01-01", gregorian),
        Equivalent
    ));
    assert!(!compare(
        &first,
        &temporal("0000-01-01", "other"),
        Equivalent
    ));
    assert!(compare(
        &engineering(""),
        &engineering("Unknown engineering datum"),
        Equivalent
    ));
    assert!(!compare(
        &engineering(""),
        &engineering("Unknown engineering datum"),
        Strict
    ));
    assert!(!compare(&engineering(""), &engineering("x"), Equivalent));
    assert!(compare(&parametric("x"), &parametric("X"), Strict));
    assert!(!compare(&parametric("x"), &parametric("y"), Equivalent));
    assert!(!compare(&parametric("t"), &first, Equivalent));
}

// Upstream: test_datum.cpp datum.datum_ensemble
// Upstream: test_datum.cpp datum.datum_ensemble_vertical
// Partial: the WKT
#[test]
fn ensembles_stand_for_one_datum() {
    let ensemble = |name: &str, members| {
        let id = Identifier::new("EPSG", 6326);
        let properties = named(name)
            .with_id(id)
            .with_deprecated(true)
            .with_remarks("lost");
        DatumEnsemble::new(properties, members, PositionalAccuracy::new("2"))
            .unwrap()
            .with_domain(ObjectDomain::new(Some("scope".to_owned()), None))
    };
    let members = || vec![Datum::Geodetic(datum("a")), Datum::Geodetic(datum("b"))];
    for (name, expected) in [
        (
            "World Geodetic System 1984 ensemble",
            "World Geodetic System 1984",
        ),
        ("Greenland Reference 1996 ensemble", "Greenland 1996"),
        ("other ensemble", "other ensemble"),
    ] {
        let ensemble = ensemble(name, members());
        let single = ensemble.as_datum();
        let properties = single.properties();
        assert_eq!(
            (properties.name(), properties.epsg_code()),
            (expected, Some(6326))
        );
        assert!(properties.is_deprecated() && properties.remarks().is_empty());
        let Datum::Geodetic(single) = single else {
            unreachable!()
        };
        assert_eq!(single.domains(), ensemble.domains());
        assert_eq!(single.ellipsoid(), &EllipsoidDefinition::wgs84());
    }
    let vertical = |name: &str| Datum::Vertical(VerticalDatum::new(named(name)));
    let single = ensemble("heights", vec![vertical("vdatum1"), vertical("vdatum2")]).as_datum();
    assert!(matches!(&single, Datum::Vertical(datum) if datum.domains().len() == 1));
    let time = || Datum::Parametric(ParametricDatum::new(named("p")));
    let accuracy = PositionalAccuracy::new("2");
    assert!(DatumEnsemble::new(named("x"), vec![time(), time()], accuracy).is_err());
}

struct Bodies;

impl CelestialBodySource for Bodies {
    fn ellipsoid_by_name(&self, name: &str) -> Option<EllipsoidDefinition> {
        matches!(name, "" | "Moon sphere")
            .then(|| EllipsoidDefinition::sphere(named(name), metres(1_737_400.0), "Moon"))
    }

    fn body_by_radius(&self, radius: f64, max_relative_difference: f64) -> Option<String> {
        ((radius - 1_740_000.0).abs() < max_relative_difference * radius)
            .then(|| "By radius".into())
    }
}

#[test]
fn celestial_bodies_are_guessed() {
    let bodies: Option<&dyn CelestialBodySource> = Some(&Bodies);
    assert_eq!(guess_celestial_body(6_378_137.0, "", None), "Earth");
    assert_eq!(guess_celestial_body(6_330_500.0, "", None), "Earth");
    assert_eq!(
        guess_celestial_body(6_330_000.0, "", None),
        "Non-Earth body"
    );
    assert_eq!(
        guess_celestial_body(1_737_400.0, "Moon sphere", bodies),
        "Moon"
    );
    assert_eq!(guess_celestial_body(1_737_400.0, "", bodies), "By radius");
    assert_eq!(
        guess_celestial_body(1.0, "Moon sphere", bodies),
        "Non-Earth body"
    );
}

#[test]
fn datums_have_their_parts() {
    let nad83 = GeodeticDatum::epsg_6269();
    assert_eq!(nad83.properties().epsg_code(), Some(6269));
    assert_eq!(nad83.ellipsoid().semi_major_axis(), &metres(6_378_137.0));
    assert_eq!(nad83.ellipsoid().celestial_body(), EARTH);
    assert_eq!(nad83.prime_meridian(), &PrimeMeridian::greenwich());
    let vertical = |method| VerticalDatum::new(named("x")).with_realization_method(method);
    let geoid = vertical(RealizationMethod::Geoid);
    assert!(geoid.is_equivalent_to(&geoid, Strict));
    assert!(!geoid.is_equivalent_to(&vertical(RealizationMethod::Tidal), Equivalent));
}
