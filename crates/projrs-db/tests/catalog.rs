//! Catalog objects from rows, ported from upstream's factory tests.
//!
//! Each test runs with both row sources. Upstream compares most parts with
//! `isEquivalentTo`; `assert_eq` here is stricter.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError, ObjectKind};
use projrs_core::coordinate_system::{AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{BoundCrs, Crs, CrsKind, DatumRef, GeodeticCrs};
use projrs_core::datum::{Datum, EllipsoidDefinition};
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_db::object_builder::ObjectValue;
use projrs_db::row::RowSource;

use proj_db::catalogs;

type Catalogs = projrs_db::object_builder::ObjectCatalog<proj_db::Rows>;

fn id(code: &str) -> AuthorityCode {
    AuthorityCode::new("EPSG", code)
}

#[track_caller]
fn not_found<T: std::fmt::Debug>(result: Result<T, CatalogError>) {
    assert!(
        matches!(result, Err(CatalogError::NotFound { .. })),
        "{result:?}"
    );
}

#[track_caller]
fn check_id(properties: &ObjectProperties, code: &str, name: &str) {
    let [id] = properties.identifiers() else {
        panic!("{:?}", properties.identifiers());
    };
    assert_eq!((id.code_space(), id.code()), (Some("EPSG"), code));
    assert_eq!(properties.name(), name);
}

/// The first usage has the extent with a code.
#[track_caller]
fn check_extent<R: RowSource>(
    catalog: &projrs_db::object_builder::ObjectCatalog<R>,
    domains: &[ObjectDomain],
    code: &str,
) {
    let extent = domains[0].domain_of_validity().unwrap();
    assert_eq!(extent, &catalog.extent("EPSG", code).unwrap());
}

#[track_caller]
fn check_axes(system: &CoordinateSystem, expected: &[(&str, &str, AxisDirection, UnitOfMeasure)]) {
    let axes: Vec<_> = system
        .axes()
        .iter()
        .map(|axis| {
            (
                axis.properties().name(),
                axis.abbreviation(),
                axis.direction(),
                axis.unit().clone(),
            )
        })
        .collect();
    assert_eq!(axes, expected);
}

const LATITUDE: (&str, &str, AxisDirection, UnitOfMeasure) = (
    "Geodetic latitude",
    "Lat",
    AxisDirection::North,
    UnitOfMeasure::DEGREE,
);
const LONGITUDE: (&str, &str, AxisDirection, UnitOfMeasure) = (
    "Geodetic longitude",
    "Lon",
    AxisDirection::East,
    UnitOfMeasure::DEGREE,
);

// Upstream: test_factory.cpp factory.AuthorityFactory_createObject
#[test]
fn object_by_code_alone() {
    for catalog in catalogs() {
        not_found(catalog.object("EPSG", "-1"));
        // An extent and a CRS.
        let error = catalog.object("EPSG", "4326").unwrap_err();
        assert!(
            error
                .to_string()
                .ends_with("more than one object matches: extent, geodetic_crs"),
            "{error}"
        );
    }
}

#[track_caller]
fn check_unit(catalog: &Catalogs, code: &str, name: &str, kind: UnitKind, factor: f64) {
    let unit = catalog.unit_of_measure("EPSG", code).unwrap();
    assert_eq!(unit.name(), name);
    assert_eq!(unit.kind(), kind);
    assert_eq!(unit.conversion_to_si(), factor);
    assert_eq!((unit.code_space(), unit.code()), ("EPSG", code));
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_linear
#[test]
fn linear_unit() {
    for catalog in catalogs() {
        not_found(catalog.unit_of_measure("EPSG", "-1"));
        check_unit(&catalog, "9001", "metre", UnitKind::Linear, 1.0);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_linear_us_survey_foot
#[test]
fn us_survey_foot() {
    for catalog in catalogs() {
        let unit = catalog.unit_of_measure("EPSG", "9003").unwrap();
        assert_eq!(unit.conversion_to_si(), 12.0 / 39.37);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_angular
#[test]
fn angular_unit() {
    let factor = UnitOfMeasure::DEGREE.conversion_to_si();
    for catalog in catalogs() {
        check_unit(&catalog, "9102", "degree", UnitKind::Angular, factor);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_angular_9107
#[test]
fn degree_minute_second_unit() {
    let factor = UnitOfMeasure::DEGREE.conversion_to_si();
    for catalog in catalogs() {
        let name = "degree minute second";
        check_unit(&catalog, "9107", name, UnitKind::Angular, factor);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_scale
#[test]
fn scale_unit() {
    for catalog in catalogs() {
        check_unit(&catalog, "1028", "parts per billion", UnitKind::Scale, 1e-9);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createUnitOfMeasure_time
#[test]
fn time_unit() {
    for catalog in catalogs() {
        check_unit(&catalog, "1029", "year", UnitKind::Time, 31_556_925.445);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createPrimeMeridian
#[test]
fn prime_meridian() {
    for catalog in catalogs() {
        not_found(catalog.prime_meridian("EPSG", "-1"));
        let object = catalog.object("ESRI", "108900").unwrap();
        assert!(
            matches!(object, ObjectValue::PrimeMeridian(_)),
            "{object:?}"
        );
        let meridian = catalog.prime_meridian("EPSG", "8903").unwrap();
        check_id(meridian.properties(), "8903", "Paris");
        assert_eq!(meridian.longitude().value(), 2.5969213);
        assert_eq!(meridian.longitude().unit(), &UnitOfMeasure::GRAD);
    }
}

#[track_caller]
fn check_ellipsoid(ellipsoid: &EllipsoidDefinition, semi_major: f64) {
    assert_eq!(ellipsoid.semi_major_axis().value(), semi_major);
    assert_eq!(ellipsoid.semi_major_axis().unit(), &UnitOfMeasure::METRE);
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createEllipsoid
#[test]
fn ellipsoid() {
    for catalog in catalogs() {
        not_found(catalog.ellipsoid("EPSG", "-1"));
        let ellipsoid = catalog.ellipsoid("EPSG", "7030").unwrap();
        check_id(ellipsoid.properties(), "7030", "WGS 84");
        check_ellipsoid(&ellipsoid, 6_378_137.0);
        assert_eq!(ellipsoid.inverse_flattening(), Some(298.257223563));
        assert_eq!(ellipsoid.celestial_body(), "Earth");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createEllipsoid_sphere
#[test]
fn sphere_ellipsoid() {
    for catalog in catalogs() {
        let ellipsoid = catalog.ellipsoid("EPSG", "7035").unwrap();
        assert!(ellipsoid.is_sphere());
        check_ellipsoid(&ellipsoid, 6_371_000.0);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createEllipsoid_with_semi_minor_axis
#[test]
fn two_axis_ellipsoid() {
    for catalog in catalogs() {
        let ellipsoid = catalog.ellipsoid("EPSG", "7011").unwrap();
        check_ellipsoid(&ellipsoid, 6_378_249.2);
        let semi_minor = ellipsoid.semi_minor_axis().unwrap();
        assert_eq!(semi_minor.value(), 6_356_515.0);
        assert_eq!(semi_minor.unit(), &UnitOfMeasure::METRE);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createExtent
#[test]
fn extent_with_box() {
    for catalog in catalogs() {
        not_found(catalog.extent("EPSG", "-1"));
        let extent = catalog.extent("EPSG", "1262").unwrap();
        assert_eq!(extent.description(), Some("World."));
        let [limits] = extent.geographic_elements() else {
            panic!("{extent:?}");
        };
        assert_eq!((limits.west(), limits.east()), (-180.0, 180.0));
        assert_eq!((limits.south(), limits.north()), (-90.0, 90.0));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createExtent_no_bbox
#[test]
fn extent_without_box() {
    for catalog in catalogs() {
        let extent = catalog.extent("EPSG", "1361").unwrap();
        assert_eq!(extent.description(), Some("Sudan - south."));
        assert!(extent.geographic_elements().is_empty());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticDatum
#[test]
fn geodetic_datum() {
    for catalog in catalogs() {
        not_found(catalog.geodetic_datum("EPSG", "-1"));
        let datum = catalog.geodetic_datum("EPSG", "6326").unwrap();
        assert!(!datum.is_dynamic());
        check_id(datum.properties(), "6326", "World Geodetic System 1984");
        assert_eq!(
            datum.ellipsoid(),
            &catalog.ellipsoid("EPSG", "7030").unwrap()
        );
        assert_eq!(
            datum.prime_meridian(),
            &catalog.prime_meridian("EPSG", "8901").unwrap()
        );
        assert_eq!(datum.domains().len(), 1);
        check_extent(&catalog, datum.domains(), "1262");
        assert!(datum.publication_date().is_none());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticDatum_with_publication_date
#[test]
fn geodetic_datum_with_publication_date() {
    for catalog in catalogs() {
        let datum = catalog.geodetic_datum("EPSG", "6269").unwrap();
        assert!(!datum.is_dynamic());
        assert_eq!(datum.publication_date().unwrap().as_str(), "1986-01-01");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createDynamicGeodeticDatum
#[test]
fn dynamic_geodetic_datum() {
    for catalog in catalogs() {
        let datum = catalog.geodetic_datum("EPSG", "1165").unwrap();
        assert!(datum.is_dynamic());
        let epoch = datum.frame_reference_epoch().unwrap();
        assert_eq!(epoch.value(), 2010.0);
        assert_eq!(epoch.unit(), &UnitOfMeasure::YEAR);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createVerticalDatum
#[test]
fn vertical_datum() {
    for catalog in catalogs() {
        not_found(catalog.vertical_datum("EPSG", "-1"));
        let datum = catalog.vertical_datum("EPSG", "1027").unwrap();
        check_id(datum.properties(), "1027", "EGM2008 geoid");
        check_extent(&catalog, datum.domains(), "1262");
        assert_eq!(datum.publication_date().unwrap().as_str(), "2008-01-01");
        assert!(datum.anchor_epoch().is_none());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createVerticalDatum_with_anchor_epoch
#[test]
fn vertical_datum_with_anchor_epoch() {
    for catalog in catalogs() {
        let datum = catalog.vertical_datum("EPSG", "1256").unwrap();
        let epoch = datum.anchor_epoch().unwrap();
        let years = epoch.convert_to(&UnitOfMeasure::YEAR);
        assert!((years - 2010.0).abs() < 1e-6, "{years}");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createEngineeringDatum
#[test]
fn engineering_datum() {
    for catalog in catalogs() {
        not_found(catalog.engineering_datum("EPSG", "-1"));
        let datum = catalog.engineering_datum("EPSG", "1134").unwrap();
        check_id(datum.properties(), "1134", "Christmas Island Datum 1985");
        check_extent(&catalog, datum.domains(), "4169");
        assert_eq!(datum.publication_date().unwrap().as_str(), "1985-01-01");
        assert!(datum.anchor_epoch().is_none());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createDatum
#[test]
fn datum_of_any_kind() {
    for catalog in catalogs() {
        not_found(catalog.datum("EPSG", "-1"));
        let geodetic = catalog.geodetic_datum("EPSG", "6326").unwrap();
        assert_eq!(
            catalog.datum("EPSG", "6326").unwrap(),
            Datum::Geodetic((*geodetic).clone())
        );
        let vertical = catalog.vertical_datum("EPSG", "1027").unwrap();
        assert_eq!(
            catalog.datum("EPSG", "1027").unwrap(),
            Datum::Vertical((*vertical).clone())
        );
        let engineering = catalog.engineering_datum("EPSG", "1134").unwrap();
        assert_eq!(
            catalog.datum("EPSG", "1134").unwrap(),
            Datum::Engineering((*engineering).clone())
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createDatumEnsembleGeodetic
#[test]
fn geodetic_datum_ensemble() {
    for catalog in catalogs() {
        not_found(catalog.datum_ensemble("EPSG", "-1", ""));
        not_found(catalog.datum_ensemble("EPSG", "6326", "vertical_datum"));
        let ensemble = catalog.datum_ensemble("EPSG", "6326", "").unwrap();
        let name = "World Geodetic System 1984 ensemble";
        check_id(ensemble.properties(), "6326", name);
        assert_eq!(ensemble.members().len(), 8);
        assert_eq!(ensemble.positional_accuracy().value(), "2.0");
        check_extent(&catalog, ensemble.domains(), "1262");
        // Upstream makes the datum with and without the database. Here the
        // catalog has the first way, and the ensemble the second.
        let datum = ensemble.as_datum();
        assert_eq!(datum.properties().name(), "World Geodetic System 1984");
        let expected = catalog.datum("EPSG", "6326").unwrap();
        assert!(datum.is_equivalent_to(&expected, Criterion::Strict, None));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createDatumEnsembleVertical
#[test]
fn vertical_datum_ensemble() {
    for catalog in catalogs() {
        not_found(catalog.datum_ensemble("EPSG", "1288", "geodetic_datum"));
        let ensemble = catalog.datum_ensemble("EPSG", "1288", "").unwrap();
        let name = "British Isles height ensemble";
        check_id(ensemble.properties(), "1288", name);
        assert_eq!(ensemble.members().len(), 9);
        assert_eq!(ensemble.positional_accuracy().value(), "0.4");
        check_extent(&catalog, ensemble.domains(), "4606");
        let datum = ensemble.as_datum();
        assert!(matches!(datum, Datum::Vertical(_)));
        let expected = catalog.datum("EPSG", "1288").unwrap();
        assert!(datum.is_equivalent_to(&expected, Criterion::Strict, None));
    }
}

#[track_caller]
fn system(catalog: &Catalogs, code: &str, kind: CoordinateSystemKind) -> CoordinateSystem {
    let system = catalog.coordinate_system("EPSG", code).unwrap();
    assert_eq!(system.kind(), kind);
    check_id(system.properties(), code, "");
    system
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateSystem_ellipsoidal_2_axis
#[test]
fn ellipsoidal_coordinate_system() {
    for catalog in catalogs() {
        not_found(catalog.coordinate_system("EPSG", "-1"));
        let system = system(&catalog, "6422", CoordinateSystemKind::Ellipsoidal);
        check_axes(&system, &[LATITUDE, LONGITUDE]);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateSystem_ellipsoidal_3_axis
#[test]
fn ellipsoidal_3d_coordinate_system() {
    let height = (
        "Ellipsoidal height",
        "h",
        AxisDirection::Up,
        UnitOfMeasure::METRE,
    );
    for catalog in catalogs() {
        let system = system(&catalog, "6423", CoordinateSystemKind::Ellipsoidal);
        check_axes(&system, &[LATITUDE, LONGITUDE, height.clone()]);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateSystem_geocentric
#[test]
fn geocentric_coordinate_system() {
    let axis =
        |name, abbreviation, direction| (name, abbreviation, direction, UnitOfMeasure::METRE);
    for catalog in catalogs() {
        let system = system(&catalog, "6500", CoordinateSystemKind::Cartesian);
        check_axes(
            &system,
            &[
                axis("Geocentric X", "X", AxisDirection::GeocentricX),
                axis("Geocentric Y", "Y", AxisDirection::GeocentricY),
                axis("Geocentric Z", "Z", AxisDirection::GeocentricZ),
            ],
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateSystem_vertical
#[test]
fn vertical_coordinate_system() {
    let height = (
        "Gravity-related height",
        "H",
        AxisDirection::Up,
        UnitOfMeasure::METRE,
    );
    for catalog in catalogs() {
        let system = system(&catalog, "6499", CoordinateSystemKind::Vertical);
        check_axes(&system, std::slice::from_ref(&height));
    }
}

/// A CRS named WGS 84, based on the ensemble.
#[track_caller]
fn check_wgs84(catalog: &Catalogs, code: &str, system: &str) {
    let crs = catalog.geodetic_crs("EPSG", code).unwrap();
    check_id(crs.properties(), code, "WGS 84");
    let ensemble = catalog.datum_ensemble("EPSG", "6326", "").unwrap();
    assert_eq!(crs.datum(), &DatumRef::Ensemble(ensemble));
    let system = catalog.coordinate_system("EPSG", system).unwrap();
    assert_eq!(crs.coordinate_system(), &system);
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticCRS_geographic2D
#[test]
fn geographic_2d_crs() {
    for catalog in catalogs() {
        not_found(catalog.geodetic_crs("EPSG", "-1"));
        check_wgs84(&catalog, "4326", "6422");
        let crs = catalog.geodetic_crs("EPSG", "4326").unwrap();
        assert!(crs.is_geographic());
        assert_eq!(crs.domains().len(), 1);
        check_extent(&catalog, crs.domains(), "1262");
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=longlat +datum=WGS84 +no_defs +type=crs"
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticCRS_geographic2D_area_no_bbox
#[test]
fn geographic_2d_area_without_box() {
    for catalog in catalogs() {
        let crs = catalog.geodetic_crs("EPSG", "4296").unwrap();
        check_extent(&catalog, crs.domains(), "1361");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticCRS_geographic3D
#[test]
fn geographic_3d_crs() {
    for catalog in catalogs() {
        check_wgs84(&catalog, "4979", "6423");
        let crs = catalog.geodetic_crs("EPSG", "4979").unwrap();
        assert!(crs.is_geographic());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticCRS_geocentric
#[test]
fn geocentric_crs() {
    for catalog in catalogs() {
        check_wgs84(&catalog, "4978", "6500");
        let crs = catalog.geodetic_crs("EPSG", "4978").unwrap();
        assert!(!crs.is_geographic());
        assert!(crs.is_geocentric());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeographicCRS
#[test]
fn geographic_crs_by_code() {
    for catalog in catalogs() {
        let crs = catalog.geographic_crs("EPSG", "4979").unwrap();
        check_id(crs.properties(), "4979", "WGS 84");
        assert!(crs.is_geographic());
        // Geocentric.
        assert!(catalog.geographic_crs("EPSG", "4978").is_err());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createVerticalCRS
#[test]
fn vertical_crs() {
    for catalog in catalogs() {
        not_found(catalog.vertical_crs("EPSG", "-1"));
        let crs = catalog.vertical_crs("EPSG", "3855").unwrap();
        check_id(crs.properties(), "3855", "EGM2008 height");
        let datum = catalog.vertical_datum("EPSG", "1027").unwrap();
        assert_eq!(crs.datum(), &DatumRef::Datum(datum));
        let system = catalog.coordinate_system("EPSG", "6499").unwrap();
        assert_eq!(crs.coordinate_system(), &system);
        check_extent(&catalog, crs.domains(), "1262");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createVerticalCRS_with_datum_ensemble
#[test]
fn vertical_crs_with_ensemble() {
    for catalog in catalogs() {
        not_found(catalog.vertical_crs("EPSG", "-1"));
        let crs = catalog.vertical_crs("EPSG", "9451").unwrap();
        let ensemble = catalog.datum_ensemble("EPSG", "1288", "").unwrap();
        assert_eq!(crs.datum(), &DatumRef::Ensemble(ensemble));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createEngineeringCRS
#[test]
fn engineering_crs() {
    for catalog in catalogs() {
        not_found(catalog.engineering_crs("EPSG", "-1"));
        let crs = catalog.engineering_crs("EPSG", "6715").unwrap();
        check_id(crs.properties(), "6715", "Christmas Island Grid 1985");
        let datum = catalog.engineering_datum("EPSG", "1134").unwrap();
        assert_eq!(crs.datum(), &datum);
        let system = catalog.coordinate_system("EPSG", "4400").unwrap();
        assert_eq!(crs.coordinate_system(), &system);
        check_extent(&catalog, crs.domains(), "4169");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createConversion
#[test]
fn conversion() {
    for catalog in catalogs() {
        not_found(catalog.conversion("EPSG", "-1"));
        let conversion = catalog.conversion("EPSG", "16031").unwrap();
        check_id(conversion.properties(), "16031", "UTM zone 31N");
        let method = conversion.method();
        check_id(method.properties(), "9807", "Transverse Mercator");
        assert_eq!(conversion.values().len(), 5);
        for (index, code, name, expected) in [
            (0, 8801, "Latitude of natural origin", 0.0),
            (1, 8802, "Longitude of natural origin", 3.0),
        ] {
            let parameter = &conversion.values()[index];
            assert_eq!(parameter.parameter.epsg_code(), Some(code));
            assert_eq!(parameter.parameter.properties().name(), name);
            let value = parameter.value.as_measure().unwrap();
            assert_eq!(value.unit(), &UnitOfMeasure::DEGREE);
            assert_eq!(value.value(), expected);
        }
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_test_uom_9110
#[test]
fn values_in_degrees_minutes_seconds_are_decimal() {
    for catalog in catalogs() {
        let crs = catalog.projected_crs("EPSG", "2172").unwrap();
        for (code, expected) in [(8801, 53.0019444444444), (8802, 21.5027777777778)] {
            let angle = crs.conversion().measure(code).unwrap();
            assert_eq!(angle.unit(), &UnitOfMeasure::DEGREE);
            // Equal units may have different codes. Upstream has this one.
            assert_eq!(angle.unit().code(), "9122");
            assert!((angle.value() - expected).abs() < 1e-13, "{angle:?}");
        }
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=sterea +lat_0=53.0019444444444 +lon_0=21.5027777777778 \
             +k=0.9998 +x_0=4603000 +y_0=5806000 +ellps=krass +units=m \
             +no_defs +type=crs"
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createProjectedCRS
#[test]
fn projected_crs() {
    for catalog in catalogs() {
        not_found(catalog.projected_crs("EPSG", "-1"));
        let crs = catalog.projected_crs("EPSG", "32631").unwrap();
        check_id(crs.properties(), "32631", "WGS 84 / UTM zone 31N");
        assert_eq!(crs.base(), &catalog.geodetic_crs("EPSG", "4326").unwrap());
        let system = catalog.coordinate_system("EPSG", "4400").unwrap();
        assert_eq!(crs.coordinate_system(), &system);
        let conversion = catalog.conversion("EPSG", "16031").unwrap();
        assert_eq!(crs.conversion(), &conversion);
        check_extent(&catalog, crs.domains(), "2060");
    }
}

#[track_caller]
fn check_polar_axes(catalog: &Catalogs, code: &str, direction: AxisDirection, meridians: [f64; 2]) {
    let crs = catalog.projected_crs("EPSG", code).unwrap();
    let axes: Vec<_> = crs
        .coordinate_system()
        .axes()
        .iter()
        .map(|axis| {
            let meridian = axis.meridian().unwrap();
            (
                axis.direction(),
                meridian.convert_to(&UnitOfMeasure::DEGREE),
            )
        })
        .collect();
    assert_eq!(axes, meridians.map(|meridian| (direction, meridian)));
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createProjectedCRS_south_pole
#[test]
fn south_pole_axes_have_meridians() {
    for catalog in catalogs() {
        not_found(catalog.projected_crs("EPSG", "-1"));
        check_polar_axes(&catalog, "32761", AxisDirection::North, [0.0, 90.0]);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createProjectedCRS_north_pole
#[test]
fn north_pole_axes_have_meridians() {
    for catalog in catalogs() {
        check_polar_axes(&catalog, "32661", AxisDirection::South, [180.0, 90.0]);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCompoundCRS
#[test]
fn compound_crs() {
    for catalog in catalogs() {
        not_found(catalog.compound_crs("EPSG", "-1"));
        let crs = catalog.compound_crs("EPSG", "6871").unwrap();
        let name = "WGS 84 / Pseudo-Mercator +  EGM2008 geoid height";
        check_id(crs.properties(), "6871", name);
        let [horizontal, vertical] = crs.components() else {
            panic!("{crs:?}");
        };
        let projected = catalog.projected_crs("EPSG", "3857").unwrap();
        assert_eq!(**horizontal, Crs::Projected((*projected).clone()));
        let height = catalog.vertical_crs("EPSG", "3855").unwrap();
        assert_eq!(**vertical, Crs::Vertical((*height).clone()));
        check_extent(&catalog, crs.domains(), "1262");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateReferenceSystem
#[test]
fn crs_of_any_kind() {
    for catalog in catalogs() {
        not_found(catalog.crs(&id("-1")));
        for (code, kind) in [
            ("4326", CrsKind::Geodetic),
            ("4979", CrsKind::Geodetic),
            ("4978", CrsKind::Geodetic),
            ("32631", CrsKind::Projected),
            ("3855", CrsKind::Vertical),
            ("6871", CrsKind::Compound),
        ] {
            let crs = catalog.crs(&id(code)).unwrap();
            assert_eq!(crs.kind(), kind, "{code}");
            if let Crs::Geodetic(crs) = &crs {
                assert_eq!(crs.is_geographic(), code != "4978");
            }
        }
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_IAU_2015
#[test]
fn iau_crs() {
    for catalog in catalogs() {
        let get = |code: &str, name: &str| {
            let crs = catalog.geodetic_crs("IAU_2015", code).unwrap();
            assert_eq!(crs.properties().name(), name);
            let semi_major = crs.ellipsoid().semi_major_axis().value();
            assert!((semi_major - 2_440_530.0).abs() < 1e-6);
            crs
        };
        let semi_minor = |crs: &projrs_core::crs::GeodeticCrs| {
            assert!(!crs.ellipsoid().is_sphere());
            let value = crs.ellipsoid().computed_semi_minor_axis().value();
            assert!((value - 2_438_260.0).abs() < 1e-6, "{value}");
        };
        let crs = get("19900", "Mercury (2015) - Sphere / Ocentric");
        assert!(crs.is_geographic());
        assert!(crs.ellipsoid().is_sphere());
        check_axes(crs.coordinate_system(), &[LATITUDE, LONGITUDE]);

        let crs = get("19901", "Mercury (2015) / Ographic");
        assert!(crs.is_geographic());
        semi_minor(&crs);
        let mut longitude = LONGITUDE;
        longitude.2 = AxisDirection::West;
        check_axes(crs.coordinate_system(), &[LATITUDE, longitude]);

        let crs = get("19902", "Mercury (2015) / Ocentric");
        assert!(!crs.is_geographic());
        semi_minor(&crs);
        let system = crs.coordinate_system();
        assert_eq!(system.kind(), CoordinateSystemKind::Spherical);
        let axis =
            |name, abbreviation, direction| (name, abbreviation, direction, UnitOfMeasure::DEGREE);
        check_axes(
            system,
            &[
                axis("Planetocentric latitude", "U", AxisDirection::North),
                axis("Planetocentric longitude", "V", AxisDirection::East),
            ],
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createGeodeticCRS_after_ensemble_as_datum
#[test]
fn crs_keeps_ensemble_after_datum_lookup() {
    for catalog in catalogs() {
        let datum = catalog.geodetic_datum("EPSG", "6258").unwrap();
        assert_eq!(
            datum.properties().name(),
            "European Terrestrial Reference System 1989"
        );
        let crs = catalog.geodetic_crs("EPSG", "4258").unwrap();
        let DatumRef::Ensemble(ensemble) = crs.datum() else {
            panic!("not an ensemble");
        };
        assert_eq!(
            ensemble.properties().name(),
            "European Terrestrial Reference System 1989 ensemble"
        );
        let projected = catalog.projected_crs("EPSG", "25832").unwrap();
        assert_eq!(projected.base(), &crs);
        // The datum is still there once the ensemble is stored.
        assert_eq!(catalog.geodetic_datum("EPSG", "6258").unwrap(), datum);
        assert_eq!(catalog.geodetic_crs("EPSG", "4258").unwrap(), crs);
    }
}

// Upstream: test_factory.cpp factory.getMetadata
#[test]
fn metadata() {
    for catalog in catalogs() {
        assert_eq!(catalog.metadata("i_do_not_exist").unwrap(), None);
        let version = catalog.metadata("IGNF.VERSION").unwrap();
        assert_eq!(version.as_deref(), Some("3.1.0"));
    }
}

// Upstream: test_crs.cpp crs.getNonDeprecated
#[test]
fn replacements_of_deprecated_crs() {
    for catalog in catalogs() {
        for (kind, code, count) in [
            (ObjectKind::GeodeticCrs, "4326", 0),
            (ObjectKind::GeodeticCrs, "4226", 2),
            (ObjectKind::ProjectedCrs, "26591", 1),
            (ObjectKind::VerticalCrs, "5704", 1),
            (ObjectKind::CompoundCrs, "7401", 1),
        ] {
            let found = catalog.non_deprecated(kind, &id(code)).unwrap();
            assert_eq!(found.len(), count, "{code}");
            let crs = catalog.crs(&id(code)).unwrap();
            assert_eq!(crs.replacements(&catalog).len(), count, "{code}");
        }
        let old = catalog.geodetic_crs("EPSG", "4226").unwrap();
        let (datum, system) = (old.datum().clone(), old.coordinate_system().clone());
        let no_id = GeodeticCrs::new(ObjectProperties::new(""), datum, system).unwrap();
        assert!(Crs::Geodetic(no_id).replacements(&catalog).is_empty());
        let base = Crs::Geodetic((*old).clone());
        let bound = BoundCrs::from_towgs84(base, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap();
        assert!(Crs::Bound(bound).replacements(&catalog).is_empty());
    }
}
