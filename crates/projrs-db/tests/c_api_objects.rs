//! Objects from the catalog, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

mod found;
mod proj_db;

use found::{check_first, id_of};
use proj_db::{Rows, catalogs};
use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::{Datum, EllipsoidDefinition};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::search::{NameQuery, ObjectType};

type Database = ObjectCatalog<Rows>;

fn crs(catalog: &Database, authority: &str, code: &str) -> Crs {
    catalog.crs(&AuthorityCode::new(authority, code)).unwrap()
}

fn epsg(catalog: &Database, code: &str) -> Crs {
    crs(catalog, "EPSG", code)
}

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

fn code_of(crs: &Crs) -> Option<&str> {
    Some(crs.properties().identifiers().first()?.code())
}

// Upstream: test_c_api.cpp CApi.proj_create_from_database
// Partial: the id and definition of proj_pj_info for the two coordinate
// operations (lines 1094 to 1098 and 1112 to 1128) are PROJ strings of
// operations, which come with Phase 2.
#[test]
fn objects_by_code() {
    for catalog in catalogs() {
        assert!(catalog.crs(&AuthorityCode::new("EPSG", "-1")).is_err());
        let wgs84 = epsg(&catalog, "4326");
        assert!(!wgs84.properties().is_deprecated());
        assert!(matches!(&wgs84, Crs::Geodetic(crs) if crs.is_geographic()));
        assert_eq!(wgs84.coordinate_system().unwrap().axes().len(), 2);
        assert_eq!(code_of(&wgs84), Some("4326"));
        assert!(matches!(epsg(&catalog, "6871"), Crs::Compound(_)));
        assert!(matches!(epsg(&catalog, "6715"), Crs::Engineering(_)));
        assert!(catalog.ellipsoid("EPSG", "7030").is_ok());
        assert!(catalog.prime_meridian("EPSG", "8903").is_ok());
        assert!(matches!(
            catalog.datum("EPSG", "6326").unwrap(),
            Datum::Geodetic(datum) if !datum.is_dynamic()
        ));
        assert!(
            catalog
                .datum_ensemble("EPSG", "6326", "geodetic_datum")
                .is_ok()
        );
        let datum = catalog.geodetic_datum("EPSG", "1061").unwrap();
        assert!(datum.is_dynamic());
        assert_eq!(datum.frame_reference_epoch().unwrap().value(), 2005.0);
        let datum = catalog.vertical_datum("EPSG", "5208").unwrap();
        assert!(datum.is_dynamic());
        assert_eq!(datum.frame_reference_epoch().unwrap().value(), 2000.0);
        let error = catalog
            .crs(&AuthorityCode::new("EPSG", "i_do_not_exist"))
            .unwrap_err();
        assert_eq!(error.to_string(), "no CRS found for EPSG:i_do_not_exist");
        let CatalogError::NotFound { id, .. } = error else {
            panic!("another error: {error}");
        };
        assert_eq!((id.authority(), id.code()), ("EPSG", "i_do_not_exist"));
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_celestial_body_name
// A coordinate operation has no celestial body in Rust: it has no such method.
#[test]
fn the_body_of_each_object() {
    for catalog in catalogs() {
        for code in ["4326", "32631", "3855", "9518"] {
            assert_eq!(epsg(&catalog, code).celestial_body(), "Earth", "{code}");
        }
        let datum = catalog.geodetic_datum("EPSG", "6267").unwrap();
        assert_eq!(datum.ellipsoid().celestial_body(), "Earth");
        let ensemble = catalog
            .datum_ensemble("EPSG", "6326", "geodetic_datum")
            .unwrap();
        let Datum::Geodetic(member) = &ensemble.members()[0] else {
            panic!("not geodetic");
        };
        assert_eq!(member.ellipsoid().celestial_body(), "Earth");
        // A vertical datum is always on the Earth.
        let datum = catalog.datum("EPSG", "1027").unwrap();
        assert_eq!(datum.celestial_body(), Some("Earth"));
        let body = |authority, code| {
            let ellipsoid: EllipsoidDefinition = catalog.ellipsoid(authority, code).unwrap();
            ellipsoid.celestial_body().to_owned()
        };
        assert_eq!(body("EPSG", "7030"), "Earth");
        assert_eq!(body("ESRI", "107903"), "Moon");
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_non_deprecated
#[test]
fn replacements_of_a_deprecated_crs() {
    for catalog in catalogs() {
        let replacements = epsg(&catalog, "4226").replacements(&catalog);
        assert_eq!(replacements.len(), 2);
    }
}

// Upstream: test_c_api.cpp CApi.proj_query_geodetic_crs_from_datum
#[test]
fn geodetic_crss_of_a_datum() {
    let datum = AuthorityCode::new("EPSG", "6326");
    for catalog in catalogs() {
        let all = catalog.search("").geodetic_ids_from_datum(&datum, "");
        assert!(all.unwrap().len() >= 3);
        let search = catalog.search("EPSG");
        let found = search.geodetic_ids_from_datum(&datum, "geographic 2D");
        assert_eq!(found.unwrap().len(), 1);
    }
}

// Upstream: test_c_api.cpp CApi.proj_uom_get_info_from_database
#[test]
fn units_by_code() {
    for catalog in catalogs() {
        assert!(catalog.unit_of_measure("auth", "code").is_err());
        let metre = catalog.unit_of_measure("EPSG", "9001").unwrap();
        assert_eq!(metre.name(), "metre");
        assert_eq!(metre.conversion_to_si(), 1.0);
        assert_eq!(metre.kind(), UnitKind::Linear);
        let degree = catalog.unit_of_measure("EPSG", "9102").unwrap();
        assert_eq!(degree.name(), "degree");
        let factor = UnitOfMeasure::DEGREE.conversion_to_si();
        assert!((degree.conversion_to_si() - factor).abs() <= 1e-10);
        assert_eq!(degree.kind(), UnitKind::Angular);
    }
}

// Upstream: test_c_api.cpp CApi.proj_grid_get_info_from_database
#[test]
fn grids_by_name() {
    let missing = |_: &str| None;
    for catalog in catalogs() {
        let search = catalog.search("");
        assert_eq!(search.grid("xxx", &missing).unwrap(), None);
        for name in [
            "au_icsm_GDA94_GDA2020_conformal.tif",
            "GDA94_GDA2020_conformal.gsb",
        ] {
            let grid = search.grid(name, &missing).unwrap().unwrap();
            assert_eq!(grid.full_name, None);
            assert_eq!(grid.package_name, "");
            assert_eq!(
                grid.url,
                "https://cdn.proj.org/au_icsm_GDA94_GDA2020_conformal.tif"
            );
            assert!(grid.direct_download);
            assert!(grid.open_license);
            assert!(!grid.is_available);
        }
    }
}

#[test]
fn a_grid_that_is_on_hand() {
    for catalog in catalogs() {
        let search = catalog.search("");
        let null = search.grid("null", &|_| None).unwrap().unwrap();
        assert!(null.is_available && null.open_license);
        // The old name of a grid also finds the file with the new name.
        let new = "au_icsm_GDA94_GDA2020_conformal.tif";
        let find = |name: &str| (name == new).then(|| format!("/grids/{name}").into());
        let grid = search
            .grid("GDA94_GDA2020_conformal.gsb", &find)
            .unwrap()
            .unwrap();
        assert!(grid.is_available);
        assert_eq!(grid.full_name.unwrap().file_name().unwrap(), new);
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_domain_count
#[test]
fn the_domains_of_a_crs() {
    for catalog in catalogs() {
        let crs = epsg(&catalog, "6316");
        let domains = crs.domains();
        assert_eq!(domains.len(), 2);
        let area = |index: usize| {
            let extent = domains[index].domain_of_validity().unwrap();
            extent.description().unwrap()
        };
        assert_eq!(
            area(0),
            "Bosnia and Herzegovina - east of 19°30'E; Kosovo; Montenegro - east of \
             19°30'E; Serbia - between 19°30'E and 22°30'E."
        );
        assert_eq!(
            domains[0].scope(),
            Some("Cadastre, engineering survey, topographic mapping (large and medium scale).")
        );
        assert_eq!(area(1), "North Macedonia.");
        assert_eq!(domains[1].scope(), Some("Cadastre."));
        assert!(domains.get(2).is_none());
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_area_of_use
#[test]
fn the_area_of_use() {
    for catalog in catalogs() {
        let crs = epsg(&catalog, "4326");
        let extent = crs.domains()[0].domain_of_validity().unwrap();
        let area = &extent.geographic_elements()[0];
        assert_eq!(area.west(), -180.0);
        assert_eq!(area.south(), -90.0);
        assert_eq!(area.east(), 180.0);
        assert_eq!(area.north(), 90.0);
        assert_eq!(extent.description(), Some("World."));
        let operation = |code| catalog.coordinate_operation("EPSG", code, false).unwrap();
        let conversion = operation("16031");
        assert!(matches!(conversion, CoordinateOperation::Conversion(_)));
        assert_eq!(conversion.properties().name(), "UTM zone 31N");
        assert!(conversion.accuracies().is_empty());
        let transformation = operation("1024");
        assert!(matches!(
            transformation,
            CoordinateOperation::Transformation(_)
        ));
        assert_eq!(transformation.properties().name(), "MGI to ETRS89 (4)");
        assert_eq!(transformation.accuracies()[0].value(), "1.0");
    }
    assert!(read_proj("+proj=longlat +type=crs").domains().is_empty());
}

// Upstream: test_c_api.cpp CApi.proj_get_remarks
#[test]
fn remarks_of_operations() {
    for catalog in catalogs() {
        let transformation = catalog.coordinate_operation("EPSG", "8048", false).unwrap();
        let remarks = transformation.properties().remarks().to_owned();
        assert!(
            remarks.starts_with("Scale difference in ppb where 1/billion = 1E-9."),
            "{remarks}"
        );
        let conversion = catalog.conversion("EPSG", "3811").unwrap();
        assert_eq!(conversion.properties().remarks(), "Replaces Lambert 2005.");
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_scope
// Partial: the operation `+proj=noop` (lines 4757-4761) comes with the
// operations of Phase 2.
#[test]
fn scope_of_operations() {
    for catalog in catalogs() {
        let transformation = catalog.coordinate_operation("EPSG", "8048", false).unwrap();
        assert_eq!(
            transformation.domains()[0].scope(),
            Some("Transformation of GDA94 coordinates that have been derived through GNSS CORS.")
        );
        let conversion = catalog.conversion("EPSG", "3811").unwrap();
        assert_eq!(
            conversion.domains()[0].scope(),
            Some("Engineering survey, topographic mapping.")
        );
    }
}

// Upstream: test_c_api.cpp CApi.proj_cs_get_axis_info
// The object that is not a CRS is a coordinate operation: it has no axes in Rust.
#[test]
fn the_axes_of_a_crs() {
    for catalog in catalogs() {
        let crs = epsg(&catalog, "4326");
        let system: &CoordinateSystem = crs.coordinate_system().unwrap();
        assert_eq!(system.kind(), CoordinateSystemKind::Ellipsoidal);
        assert_eq!(system.axes().len(), 2);
        let axis = &system.axes()[0];
        assert_eq!(axis.properties().name(), "Geodetic latitude");
        assert_eq!(axis.abbreviation(), "Lat");
        assert_eq!(axis.direction().name(), "north");
        assert_eq!(axis.unit().conversion_to_si(), 0.017453292519943295);
        assert_eq!(axis.unit().name(), "degree");
        assert_eq!(axis.unit().code_space(), "EPSG");
        assert_eq!(axis.unit().code(), "9122");
    }
}

// Upstream: test_c_api.cpp CApi.conversion
#[test]
fn the_parameters_of_a_conversion() {
    for catalog in catalogs() {
        let Crs::Projected(crs) = epsg(&catalog, "32631") else {
            panic!("not projected");
        };
        let conversion = crs.conversion();
        let method = conversion.method().properties();
        assert_eq!(method.name(), "Transverse Mercator");
        assert_eq!(method.identifiers()[0].code_space(), Some("EPSG"));
        assert_eq!(method.identifiers()[0].code(), "9807");
        let values = conversion.values();
        assert_eq!(values.len(), 5);
        assert!(conversion.value_by_name("foo").is_none());
        let easting = &values[3];
        let properties = easting.parameter.properties();
        assert_eq!(properties.name(), "False easting");
        assert_eq!(properties.identifiers()[0].code_space(), Some("EPSG"));
        assert_eq!(properties.identifiers()[0].code(), "8806");
        let measure = conversion.measure(8806).unwrap();
        assert_eq!(measure.value(), 500000.0);
        let unit = measure.unit();
        assert_eq!(unit.conversion_to_si(), 1.0);
        assert_eq!(unit.name(), "metre");
        assert_eq!((unit.code_space(), unit.code()), ("EPSG", "9001"));
        assert_eq!(unit.kind(), UnitKind::Linear);
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_codes_from_database
// Temporal and parametric objects and bound CRSs have no `ObjectType`, so the
// compiler refuses what upstream answers with an empty list.
#[test]
fn codes_of_each_type() {
    use ObjectType as T;
    let types = [
        T::Ellipsoid,
        T::PrimeMeridian,
        T::GeodeticDatum,
        T::DynamicGeodeticDatum,
        T::VerticalDatum,
        T::DynamicVerticalDatum,
        T::DatumEnsemble,
        T::EngineeringDatum,
        T::Crs,
        T::GeodeticCrs,
        T::GeocentricCrs,
        T::GeographicCrs,
        T::Geographic2dCrs,
        T::Geographic3dCrs,
        T::VerticalCrs,
        T::ProjectedCrs,
        T::CompoundCrs,
        T::EngineeringCrs,
        T::Conversion,
        T::Transformation,
        T::ConcatenatedOperation,
        T::CoordinateOperation,
    ];
    for catalog in catalogs() {
        for kind in types {
            let codes = catalog.search("EPSG").authority_codes(kind, true).unwrap();
            let first = codes.iter().next();
            assert!(first.is_some(), "{kind:?}");
            let code = first.unwrap();
            if kind == T::DynamicGeodeticDatum {
                assert!(catalog.geodetic_datum("EPSG", code).unwrap().is_dynamic());
            }
            if kind == T::DynamicVerticalDatum {
                assert!(catalog.vertical_datum("EPSG", code).unwrap().is_dynamic());
            }
        }
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_from_name
#[test]
fn objects_of_a_name() {
    for catalog in catalogs() {
        let found = |authority, query: &NameQuery<'_>| {
            let search = catalog.search(authority);
            search.objects_by_name("WGS 84", query).unwrap().len()
        };
        let exact = NameQuery::default();
        assert_eq!(found("", &exact), 5);
        assert_eq!(found("xx", &exact), 0);
        let types = &[ObjectType::GeodeticCrs, ObjectType::ProjectedCrs];
        let ten = NameQuery {
            types,
            approximate: true,
            limit: Some(10),
            ..NameQuery::default()
        };
        assert_eq!(found("", &ten), 10);
    }
}

// Upstream: test_c_api.cpp CApi.proj_is_equivalent_to_with_ctx
#[test]
fn a_crs_from_wkt_is_the_same_as_the_catalog_one() {
    let text = "GEOGCRS[\"GDA2020\",DATUM[\"GDA2020\",\
        ELLIPSOID[\"GRS_1980\",6378137,298.257222101,LENGTHUNIT[\"metre\",1]]],\
        PRIMEM[\"Greenwich\",0,ANGLEUNIT[\"Degree\",0.0174532925199433]],\
        CS[ellipsoidal,2],\
        AXIS[\"geodetic latitude (Lat)\",north,ORDER[1],\
        ANGLEUNIT[\"degree\",0.0174532925199433]],\
        AXIS[\"geodetic longitude (Lon)\",east,ORDER[2],\
        ANGLEUNIT[\"degree\",0.0174532925199433]]]";
    let read = WktReader::new().read_crs(text).unwrap().value;
    for catalog in catalogs() {
        let from_catalog = epsg(&catalog, "7844");
        assert!(from_catalog.is_equivalent_to(
            &read,
            projrs_core::object::Criterion::Equivalent,
            Some(&catalog)
        ));
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_is_dynamic
#[test]
fn dynamic_crss() {
    let cases = [
        ("9990", true),
        ("4258", false),
        ("5613", true),
        ("3855", false),
        ("6871", false),
        ("5628", true),
    ];
    for catalog in catalogs() {
        for (code, expected) in cases {
            assert_eq!(epsg(&catalog, code).is_dynamic(false), expected, "{code}");
        }
    }
}

// Upstream: test_c_api.cpp CApi.proj_normalize_for_visualization_on_crs
#[test]
fn longitude_first() {
    for catalog in catalogs() {
        let normalized = epsg(&catalog, "4326").normalize_axis_order().unwrap();
        assert_eq!(code_of(&normalized), None);
        let system = normalized.coordinate_system().unwrap();
        assert_eq!(system.axes()[0].properties().name(), "Geodetic longitude");
    }
}

// Upstream: test_c_api.cpp CApi.proj_identify
// An ellipsoid cannot be identified: only a CRS has the method.
#[test]
fn the_catalog_entries_of_a_crs() {
    let text = WktReader::new()
        .read_crs(
            &GeodeticCrs::epsg_4807()
                .to_wkt(&WktOptions::new(WktVersion::Wkt2_2015))
                .unwrap(),
        )
        .unwrap()
        .value;
    let proj = read_proj("+proj=longlat +datum=WGS84 +no_defs +type=crs");
    for catalog in catalogs() {
        let all = AuthorityCatalog::all(&catalog);
        let epsg_only = AuthorityCatalog::new(&catalog, "EPSG");
        let all = Some(&all as &dyn IdentifyCatalog);
        let epsg_only = Some(&epsg_only as &dyn IdentifyCatalog);
        assert_eq!(text.identify(all).unwrap().len(), 1);
        let found = text.identify(epsg_only).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].confidence, 100);
        assert_eq!(proj.identify(all).unwrap().len(), 4);
        let utm = crs(&catalog, "IGNF", "ETRS89UTM28");
        let found = utm.identify(epsg_only).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(id_of(&found[0]), ("EPSG", "25828"));
        check_first(&found, "EPSG", "25828", 70);
    }
}
