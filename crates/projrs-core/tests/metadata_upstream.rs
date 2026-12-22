//! Tests for identifiers and extents, ported from upstream.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::metadata::{Citation, Extent, GeographicBoundingBox, Identifier};

type Bounds = (f64, f64, f64, f64);

fn extent((west, south, east, north): Bounds) -> Extent {
    Extent::from_bounds(west, south, east, north).unwrap()
}

/// Checks both extents and both bounding boxes, in both orders.
fn check(a: Bounds, b: Bounds, contains: (bool, bool), common: Option<Bounds>) {
    let (first, second) = (extent(a), extent(b));
    let (first_box, second_box) = (
        &first.geographic_elements()[0],
        &second.geographic_elements()[0],
    );
    let case = format!("{a:?} {b:?}");
    assert_eq!(first.contains(&second), contains.0, "{case}");
    assert_eq!(second.contains(&first), contains.1, "{case}");
    assert_eq!(first_box.contains(second_box), contains.0, "{case}");
    assert_eq!(second_box.contains(first_box), contains.1, "{case}");
    for (x, y) in [(&first, &second), (&second, &first)] {
        assert_eq!(x.intersects(y), common.is_some(), "{case}");
        let result = x.intersection(y);
        let expected = common.map(extent);
        assert_eq!(
            result.as_ref().map(Extent::geographic_elements),
            expected.as_ref().map(Extent::geographic_elements),
            "{case}"
        );
    }
    let expected = common.map(|(w, s, e, n)| GeographicBoundingBox::new(w, s, e, n).unwrap());
    assert_eq!(first_box.intersection(second_box), expected, "{case}");
    assert_eq!(second_box.intersection(first_box), expected, "{case}");
}

// Upstream: test_metadata.cpp metadata.extent
#[test]
fn extents_are_compared() {
    let world = (-180.0, -90.0, 180.0, 90.0);
    let france = (-5.0, 40.0, 12.0, 51.0);
    let zealand = (155.0, -60.0, -170.0, -25.0);
    let zealand_west = (155.0, -60.0, 180.0, -25.0);
    let zealand_east = (-180.0, -60.0, -170.0, -25.0);
    let smaller = (160.0, -55.0, -175.0, -30.0);
    let nearly_world = (-179.0, -90.0, 179.0, 90.0);
    assert_ne!(extent(world), extent((-180.0, -90.0, 0.0, 90.0)));
    assert!(Extent::default().contains(&extent(world)));

    for same in [world, france, zealand] {
        check(same, same, (true, true), Some(same));
    }
    let west = (-180.0, -90.0, 0.0, 90.0);
    check(world, west, (true, false), Some(west));
    check(world, france, (true, false), Some(france));
    check(
        france,
        (0.0, 45.0, 17.0, 56.0),
        (false, false),
        Some((0.0, 45.0, 12.0, 51.0)),
    );
    check(
        (-30.0, 25.0, 30.0, 70.0),
        france,
        (true, false),
        Some(france),
    );
    check(world, zealand, (true, false), Some(zealand));
    check(zealand, france, (false, false), None);
    check(zealand, (155.0, 10.0, -170.0, 30.0), (false, false), None);
    check(zealand, zealand_west, (true, false), Some(zealand_west));
    check(zealand, zealand_east, (true, false), Some(zealand_east));
    check(zealand, smaller, (true, false), Some(smaller));
    let overlap = (155.0, -60.0, 175.0, -25.0);
    check(
        zealand,
        (150.0, -60.0, 175.0, -25.0),
        (false, false),
        Some(overlap),
    );
    let overlap = (165.0, -55.0, -175.0, -30.0);
    check(
        smaller,
        (165.0, -60.0, -170.0, -25.0),
        (false, false),
        Some(overlap),
    );
    let overlap = (165.0, -60.0, -170.0, -25.0);
    check(
        zealand,
        (165.0, -60.0, -160.0, -25.0),
        (false, false),
        Some(overlap),
    );
    let overlap = (155.0, -60.0, 179.0, -25.0);
    check(zealand, nearly_world, (false, false), Some(overlap));
    let overlap = (-179.0, -60.0, -170.0, -25.0);
    check(
        zealand,
        (-179.0, -90.0, 150.0, 90.0),
        (false, false),
        Some(overlap),
    );
    check(
        (0.0, -90.0, 180.0, 90.0),
        zealand,
        (false, false),
        Some(zealand_west),
    );
    check(
        (-180.0, -90.0, 156.0, 90.0),
        zealand,
        (false, false),
        Some(zealand_east),
    );
}

// Upstream: test_metadata.cpp metadata.extent_edge_cases
#[test]
fn unusual_extents() {
    let nan = f64::NAN;
    for (west, south, east, north) in [
        (nan, -90.0, 180.0, 90.0),
        (-180.0, nan, 180.0, 90.0),
        (-180.0, -90.0, nan, 90.0),
        (-180.0, -90.0, 180.0, nan),
        (-100.0, 10.0, 100.0, 0.0),
    ] {
        assert!(Extent::from_bounds(west, south, east, north).is_err());
    }
    let small = (0.0, 1.0, 2.0, 3.0);
    check(small, (200.0, -80.0, -100.0, 80.0), (false, false), None);
    check(small, (100.0, -80.0, -200.0, 80.0), (false, false), None);

    // Such a box has no width from west to east, but still meets a strip around
    // the world.
    let strip = (-180.0, 0.0, 180.0, 1.0);
    let reversed = (200.0, -60.0, 180.0, 1.0);
    check(
        reversed,
        strip,
        (false, false),
        Some((200.0, 0.0, 180.0, 1.0)),
    );

    let world = (-180.0, -90.0, 180.0, 90.0);
    let around = (-10.0, -10.0, 10.0, 10.0);
    for (outer, thin) in [
        (around, (1.0, 2.0, 1.0, 2.0)),
        (world, (-180.0, 2.0, -180.0, 3.0)),
        (world, (180.0, 2.0, 180.0, 3.0)),
        (world, (2.0, 90.0, 3.0, 90.0)),
        (world, (2.0, -90.0, 3.0, -90.0)),
    ] {
        check(outer, thin, (true, false), Some(thin));
    }
}

// Upstream: test_metadata.cpp metadata.citation
// Upstream: test_metadata.cpp metadata.identifier_empty
// Upstream: test_metadata.cpp metadata.identifier_properties
// Upstream: test_metadata.cpp metadata.identifier_code_integer
// Upstream: test_metadata.cpp metadata.identifier_code_string
// Upstream: test_metadata.cpp metadata.identifier_authority_citation
#[test]
fn identifiers_have_optional_parts() {
    let id = Identifier::default();
    assert_eq!((id.code(), id.code_space(), id.version()), ("", None, None));
    assert_eq!(
        (id.authority(), id.description(), id.uri()),
        (None, None, None)
    );

    let id = Identifier::new("codespace", "my code")
        .with_authority(Citation::new("authority"))
        .with_version("version")
        .with_description("description")
        .with_uri("uri");
    assert_eq!(id.authority().and_then(Citation::title), Some("authority"));
    assert_eq!(id.code(), "my code");
    assert_eq!(id.code_space(), Some("codespace"));
    assert_eq!(id.version(), Some("version"));
    assert_eq!(id.description(), Some("description"));
    assert_eq!(id.uri(), Some("uri"));
    assert_eq!(Identifier::from_code(1234), Identifier::from_code("1234"));
}

// Upstream: test_metadata.cpp metadata.id
#[test]
fn an_identifier_is_read_and_written() {
    let text = "ID[\"EPSG\",4946,1.5,\n    CITATION[\"my citation\"],\n    URI[\"urn:ogc:def:crs:EPSG::4946\"]]";
    let read = projrs_core::wkt::WktReader::new().read(text).unwrap().value;
    let projrs_core::wkt::WktObject::Identifier(id) = read else {
        panic!("expected an identifier");
    };
    let title = id.authority().and_then(|authority| authority.title());
    assert_eq!(title, Some("my citation"));
    assert_eq!(id.code_space(), Some("EPSG"));
    assert_eq!(id.code(), "4946");
    assert_eq!(id.version(), Some("1.5"));
    assert_eq!(id.uri(), Some("urn:ogc:def:crs:EPSG::4946"));
    let options = projrs_core::wkt::WktOptions::new(projrs_core::wkt::WktVersion::Wkt2_2015);
    let written = projrs_core::wkt::WktExport::to_wkt(&id, &options).unwrap();
    assert_eq!(written, text);
}
