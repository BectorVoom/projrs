//! Tests for the properties of named objects.

use projrs_core::metadata::{Extent, Identifier};
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};

// Upstream: test_common.cpp common.identifiedobject_empty
// Upstream: test_common.cpp common.identifiedobject
// Upstream: test_common.cpp common.identifiedobject_identifier_array_of_identifier
// Upstream: test_common.cpp common.identifiedobject_alias_array_of_string
#[test]
fn properties_are_kept() {
    let empty = ObjectProperties::default();
    assert_eq!(
        (empty.name(), empty.remarks(), empty.is_deprecated()),
        ("", "", false)
    );
    assert!(empty.identifiers().is_empty() && empty.aliases().is_empty());

    let object = ObjectProperties::new("name")
        .with_id(Identifier::from_code("identifier_code1"))
        .with_id(Identifier::from_code("identifier_code2"))
        .with_alias("alias1")
        .with_alias("alias2")
        .with_remarks("remarks")
        .with_deprecated(true);
    let codes: Vec<_> = object.identifiers().iter().map(Identifier::code).collect();
    assert_eq!(codes, ["identifier_code1", "identifier_code2"]);
    assert_eq!(object.aliases(), ["alias1", "alias2"]);
    assert_eq!(
        (object.name(), object.remarks(), object.is_deprecated()),
        ("name", "remarks", true)
    );
    assert_eq!(
        object.clone().with_name("other").aliases(),
        object.aliases()
    );
}

#[test]
fn the_epsg_code_is_found_among_others() {
    let object = ObjectProperties::new("x")
        .with_id(Identifier::from_code("1"))
        .with_id(Identifier::new("OGC", "2"))
        .with_id(Identifier::new("epsg", 3));
    assert_eq!(object.epsg_code(), Some(3));
    assert_eq!(ObjectProperties::new("x").epsg_code(), None);
}

#[test]
fn names_are_compared_by_criterion() {
    let compare = |a: &str, b: &str, criterion| {
        ObjectProperties::new(a).is_equivalent_to(&ObjectProperties::new(b), criterion)
    };
    assert!(compare("WGS 84", "wgs 84", Criterion::Strict));
    assert!(!compare("WGS 84", "WGS_1984", Criterion::Strict));
    assert!(compare("WGS 84", "WGS_1984", Criterion::Equivalent));
    assert!(compare("unknown", "unnamed", Criterion::Equivalent));
    assert!(compare(
        "unnamed",
        "unknown",
        Criterion::EquivalentExceptAxisOrder
    ));
    assert!(!compare("unnamed", "unknown", Criterion::Strict));
    assert!(!compare("unnamed", "WGS 84", Criterion::Equivalent));
}

#[test]
fn domains_have_a_scope_and_an_extent() {
    let domain = ObjectDomain::new(Some("Geodesy.".to_owned()), Some(Extent::world()));
    assert_eq!(domain.scope(), Some("Geodesy."));
    assert_eq!(domain.domain_of_validity(), Some(&Extent::world()));
    assert_ne!(domain, ObjectDomain::new(Some("Geodesy.".to_owned()), None));
}
