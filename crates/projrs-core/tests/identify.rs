//! Finding catalog entries without a catalog. Expected values come from upstream.

// Upstream: PROJ/test/unit/test_crs.cpp
// Upstream: PROJ/src/iso19111/crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::Conversion;
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{Crs, GeodeticCrs, ParametricCrs, ProjectedCrs};
use projrs_core::datum::{GeodeticDatum, ParametricDatum};
use projrs_core::identification::{has_code_for, has_id_for};
use projrs_core::metadata::Identifier;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_core::wkt::WktReader;

fn geodetic(name: &str, datum: GeodeticDatum, system: CoordinateSystem) -> GeodeticCrs {
    GeodeticCrs::new(ObjectProperties::new(name), datum, system).unwrap()
}

fn lat_lon() -> CoordinateSystem {
    CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE)
}

fn projected(name: &str, base: GeodeticCrs, zone: u32, north: bool) -> ProjectedCrs {
    let conversion = Conversion::utm(ObjectProperties::new(""), zone, north).unwrap();
    ProjectedCrs::new(
        ObjectProperties::new(name),
        Arc::new(base),
        Arc::new(conversion),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap()
}

fn code_of(crs: &Crs) -> Option<i32> {
    crs.properties().epsg_code()
}

// Upstream: test_crs.cpp crs.geodeticcrs_identify_no_db
#[test]
fn geodetic_crs_without_a_catalog() {
    {
        let crs = geodetic(
            "",
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::geocentric(UnitOfMeasure::METRE),
        );
        assert!(crs.identify(None).unwrap().is_empty());
    }
    {
        let found = GeodeticCrs::epsg_4326().identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 100);
    }
    {
        // Through the method of any kind.
        let crs = Crs::Geodetic(GeodeticCrs::epsg_4326());
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 100);
    }
    {
        let crs = geodetic("WGS 84", GeodeticDatum::epsg_6326(), lat_lon());
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 100);
    }
    {
        let crs = geodetic("WGS84", GeodeticDatum::epsg_6326(), lat_lon());
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 90);
    }
    {
        // Longitude and latitude are swapped.
        let crs = geodetic(
            "WGS 84",
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
        );
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 25);
    }
    {
        // The axes of WKT 1 are implicit.
        let wkt = "GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",\
            6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.0174532925199433]]";
        let crs = WktReader::new().read_crs(wkt).unwrap().value;
        let Crs::Geodetic(crs) = crs else {
            panic!("not a geodetic CRS: {crs:?}");
        };
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
        assert_eq!(found[0].confidence, 100);
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_no_db
#[test]
fn projected_crs_without_a_catalog() {
    {
        // WGS 84 / UTM, without a name.
        let crs = projected("", GeodeticCrs::epsg_4326(), 1, true);
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(code_of(&found[0].crs), Some(32601));
        assert_eq!(found[0].confidence, 70);
    }
    {
        // WGS 84 / UTM zone 60S, with the exact name, through any kind.
        let crs = Crs::Projected(projected(
            "WGS 84 / UTM zone 60S",
            GeodeticCrs::epsg_4326(),
            60,
            false,
        ));
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(code_of(&found[0].crs), Some(32760));
        assert_eq!(found[0].confidence, 100);
    }
    {
        // NAD27 / UTM, with an equivalent name.
        let crs = projected("NAD27_UTM_zone_11N", GeodeticCrs::epsg_4267(), 11, true);
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(code_of(&found[0].crs), Some(26711));
        assert_eq!(found[0].confidence, 90);
    }
    {
        // NAD83 / UTM, without a name.
        let crs = projected("", GeodeticCrs::epsg_4269(), 11, true);
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(code_of(&found[0].crs), Some(26911));
        assert_eq!(found[0].confidence, 70);
    }
    {
        // The axis order of a PROJ string means nothing.
        let crs = ProjStringReader::new()
            .read("+proj=utm +zone=31 +datum=WGS84 +type=crs")
            .unwrap()
            .value;
        let Crs::Projected(crs) = &crs else {
            panic!("not a projected CRS: {crs:?}");
        };
        let found = crs.identify(None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(code_of(&found[0].crs), Some(32631));
        assert_eq!(found[0].confidence, 70);
        assert!(found[0].crs.is_equivalent_to(
            &crs.clone().into(),
            Criterion::EquivalentExceptAxisOrder,
            None,
        ));
    }
}

// Upstream: test_crs.cpp crs.default_identify_method
#[test]
fn other_kinds_have_no_entries() {
    let axis = Axis::new(
        ObjectProperties::new("pressure"),
        "hPa",
        AxisDirection::Up,
        UnitOfMeasure::new("HectoPascal", 100.0, UnitKind::Parametric),
    );
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Parametric,
        ObjectProperties::new("parametric"),
        vec![axis],
    )
    .unwrap();
    let crs = ParametricCrs::new(
        ObjectProperties::new("Parametric CRS"),
        ParametricDatum::new(ObjectProperties::new("Parametric datum")),
        system,
    )
    .unwrap();
    assert!(Crs::Parametric(crs).identify(None).unwrap().is_empty());
}

#[test]
fn identifiers_match_an_authority() {
    let properties = ObjectProperties::new("WGS 84").with_id(Identifier::new("EPSG", "4326"));
    assert!(has_code_for(&properties, ""));
    assert!(has_code_for(&properties, "EPSG"));
    assert!(!has_code_for(&properties, "ESRI"));
    assert!(!has_code_for(&ObjectProperties::new("WGS 84"), "EPSG"));

    let id = Identifier::new("Esri", "54034");
    assert!(has_id_for(&id, ""));
    assert!(!has_id_for(&id, "ESRI"));
}
