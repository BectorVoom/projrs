//! Tests for identifiers, names, and extents.

#![allow(clippy::unwrap_used)]

use projrs_core::metadata::{
    Extent, GeographicBoundingBox, Identifier, TemporalExtent, VerticalExtent, canonicalize_name,
    is_closely_equivalent_name, is_equivalent_name,
};
use projrs_core::unit::UnitOfMeasure;

fn bounds(west: f64, south: f64, east: f64, north: f64) -> GeographicBoundingBox {
    GeographicBoundingBox::new(west, south, east, north).unwrap()
}

// Upstream: test_metadata.cpp metadata.Identifier_isEquivalentName
#[test]
fn equivalent_names() {
    for (a, b) in [
        ("", ""),
        ("x", "X"),
        ("Central_Meridian", "Central_- ()/Meridian"),
        ("á", "a"),
        ("ä", "á"),
        (
            "Unknown based on International 1924 (Hayford 1909, 1910) ellipsoid",
            "Unknown_based_on_International_1924_Hayford_1909_1910_ellipsoid",
        ),
        ("foo + ", "foo + "),
        ("foo + bar", "foobar"),
        ("foo_IntlFeet", "foo_Feet"),
    ] {
        assert!(is_equivalent_name(a, b), "{a} {b}");
        assert!(is_equivalent_name(b, a), "{b} {a}");
    }
    for (a, b) in [("x", ""), ("x", "y"), ("foo_IntlFeet_bar", "foo_Feet_bar")] {
        assert!(!is_equivalent_name(a, b), "{a} {b}");
        assert!(!is_equivalent_name(b, a), "{b} {a}");
    }
    assert_eq!(canonicalize_name("WGS 84 / UTM zone 31N"), "wgs84utm31n");
}

#[test]
fn identifiers_keep_their_parts() {
    let id = Identifier::new("EPSG", "4326").with_version("13.111");
    assert_eq!(id.code_space(), Some("EPSG"));
    assert_eq!(id.code(), "4326");
    assert_eq!(id.version(), Some("13.111"));
    assert_eq!(id.uri(), None);
}

// Upstream: test_metadata.cpp metadata.extent
#[test]
fn boxes_across_the_antimeridian() {
    let world = bounds(-180.0, -90.0, 180.0, 90.0);
    let zealand = bounds(155.0, -60.0, -170.0, -25.0);
    let france = bounds(-5.0, 40.0, 12.0, 51.0);
    assert!(world.contains(&zealand) && !zealand.contains(&world));
    assert!(!zealand.intersects(&france) && !france.intersects(&zealand));
    assert_eq!(zealand.intersection(&france), None);
    assert_eq!(world.intersection(&zealand), Some(zealand.clone()));
    let shifted = bounds(165.0, -60.0, -160.0, -25.0);
    assert_eq!(
        zealand.intersection(&shifted),
        Some(bounds(165.0, -60.0, -170.0, -25.0))
    );
    let east = bounds(-179.0, -90.0, 150.0, 90.0);
    assert_eq!(
        zealand.intersection(&east),
        Some(bounds(-179.0, -60.0, -170.0, -25.0))
    );
}

// Upstream: test_metadata.cpp metadata.extent_edge_cases
#[test]
fn unusual_boxes() {
    assert!(GeographicBoundingBox::new(f64::NAN, -90.0, 180.0, 90.0).is_err());
    assert!(GeographicBoundingBox::new(-180.0, -90.0, 180.0, f64::NAN).is_err());
    assert!(GeographicBoundingBox::new(-100.0, 10.0, 100.0, 0.0).is_err());
    let small = bounds(0.0, 1.0, 2.0, 3.0);
    for other in [
        bounds(200.0, -80.0, -100.0, 80.0),
        bounds(100.0, -80.0, -200.0, 80.0),
    ] {
        assert!(!small.intersects(&other) && !other.intersects(&small));
        assert_eq!(small.intersection(&other), None);
        assert_eq!(other.intersection(&small), None);
    }
    let point = bounds(1.0, 2.0, 1.0, 2.0);
    let around = bounds(-10.0, -10.0, 10.0, 10.0);
    assert!(around.contains(&point) && !point.contains(&around));
    assert!(around.intersection(&point).is_some() && point.intersection(&around).is_some());
}

#[test]
fn extents_combine_all_parts() {
    let vertical = VerticalExtent::new(-10.0, 100.0, UnitOfMeasure::METRE);
    let temporal = TemporalExtent::new("2000-01-01", "2010-01-01");
    let extent = Extent::new(
        Some("Somewhere".to_owned()),
        vec![bounds(0.0, 0.0, 10.0, 10.0)],
        vec![vertical],
        vec![temporal],
    );
    assert_eq!(extent.description(), Some("Somewhere"));
    assert_eq!(extent.geographic_elements().len(), 1);
    assert_eq!(extent.vertical_elements()[0].maximum(), 100.0);
    assert_eq!(extent.temporal_elements()[0].start(), "2000-01-01");
    assert!(Extent::world().contains(&Extent::from_bounds(0.0, 0.0, 10.0, 10.0).unwrap()));
}

#[test]
fn unusual_names() {
    // The expected values are those of upstream.
    for (a, b, is_equivalent, canonical) in [
        ("áäěèéëíôöç", "aaeeeeiooc", true, "aaeeeeiooc"),
        ("31South", "31 S", true, "31s"),
        ("x height", "x", true, "x"),
        ("Zone", "", false, "zone"),
        ("Height x", "x", false, "heightx"),
        ("1984", "191984", false, "1984"),
        ("311984", "3184", false, "311984"),
        ("a_IntlFeet", "a feet", false, "afeet"),
        ("", " + ", false, ""),
    ] {
        assert_eq!(is_equivalent_name(a, b), is_equivalent, "{a} {b}");
        assert_eq!(is_equivalent_name(b, a), is_equivalent, "{a} {b}");
        assert_eq!(canonicalize_name(a), canonical);
    }
}

#[test]
fn heights_are_compared_in_metres() {
    let metres = |minimum, maximum| VerticalExtent::new(minimum, maximum, UnitOfMeasure::METRE);
    let feet = VerticalExtent::new(0.0, 100.0, UnitOfMeasure::FOOT);
    assert_eq!((feet.minimum(), feet.maximum()), (0.0, 100.0));
    assert_eq!(feet.unit(), &UnitOfMeasure::FOOT);
    for (other, contains, intersects) in [
        (metres(1.0, 30.0), true, true),
        (metres(1.0, 31.0), false, true),
        (metres(30.0, 50.0), false, true),
        (metres(31.0, 50.0), false, false),
        (metres(-5.0, -1.0), false, false),
    ] {
        assert_eq!(feet.contains(&other), contains, "{other:?}");
        assert_eq!(feet.intersects(&other), intersects, "{other:?}");
        assert_eq!(other.intersects(&feet), intersects, "{other:?}");
    }
}

#[test]
fn times_are_compared() {
    let extent = TemporalExtent::new("2000", "2010");
    assert_eq!((extent.start(), extent.stop()), ("2000", "2010"));
    for (start, stop, contains, intersects) in [
        ("2001", "2009", true, true),
        ("2005", "2015", false, true),
        ("2011", "2012", false, false),
        ("1990", "1999", false, false),
    ] {
        let other = TemporalExtent::new(start, stop);
        assert_eq!(extent.contains(&other), contains, "{other:?}");
        assert_eq!(extent.intersects(&other), intersects, "{other:?}");
        assert_eq!(other.intersects(&extent), intersects, "{other:?}");
    }
}

#[test]
fn code_spaces_have_constants() {
    assert_eq!((Identifier::EPSG, Identifier::OGC), ("EPSG", "OGC"));
}

#[test]
fn close_names_keep_words_for_zones_and_directions() {
    for (a, b) in [("WGS_1984", "wgs84"), ("A (b) / C", "a-b c")] {
        assert!(is_closely_equivalent_name(a, b), "{a} {b}");
    }
    for (a, b) in [
        ("UTM zone 31", "UTM 31"),
        ("EGM96 height", "EGM96"),
        ("UTM 31 North", "UTM 31N"),
    ] {
        assert!(is_equivalent_name(a, b), "{a} {b}");
        assert!(!is_closely_equivalent_name(a, b), "{a} {b}");
    }
}
