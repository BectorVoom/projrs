//! Finding catalog entries with a catalog. Expected values come from upstream.

// Upstream: PROJ/test/unit/test_crs.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp
// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/factory.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod found;
mod proj_db;

use found::check;
use proj_db::{Rows, catalogs, changed};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, VerticalCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum, PrimeMeridian};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::metadata::Identifier;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value};

fn view<'a>(
    catalog: &'a projrs_db::object_builder::ObjectCatalog<Rows>,
    authority: &'a str,
) -> AuthorityCatalog<'a, Rows> {
    AuthorityCatalog::new(catalog, authority)
}

fn all<'a>(
    catalog: &'a projrs_db::object_builder::ObjectCatalog<Rows>,
) -> AuthorityCatalog<'a, Rows> {
    AuthorityCatalog::all(catalog)
}

fn geodetic(name: &str, datum: GeodeticDatum, system: CoordinateSystem) -> GeodeticCrs {
    GeodeticCrs::new(ObjectProperties::new(name), datum, system).unwrap()
}

fn lat_lon() -> CoordinateSystem {
    CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE)
}

fn datum_6326() -> GeodeticDatum {
    GeodeticDatum::epsg_6326()
}

// Upstream: test_crs.cpp crs.geodeticcrs_identify_db
#[test]
fn geodetic_crs_with_a_catalog() {
    for catalog in catalogs() {
        let factory = view(&catalog, "EPSG");
        let factory = Some(&factory as &dyn IdentifyCatalog);
        {
            // No match.
            let datum = GeodeticDatum::new(
                ObjectProperties::new(""),
                EllipsoidDefinition::flattened(
                    ObjectProperties::new(""),
                    Measure::new(6378137.0, UnitOfMeasure::METRE),
                    10.0,
                    "",
                ),
                PrimeMeridian::greenwich(),
            );
            let crs = geodetic("", datum, lat_lon());
            assert!(crs.identify(None).unwrap().is_empty());
        }
        {
            // By datum code.
            let crs = geodetic(
                "",
                datum_6326(),
                CoordinateSystem::geocentric(UnitOfMeasure::METRE),
            );
            check(&crs.identify(factory).unwrap(), 4978, 70);
        }
        {
            // By datum code, with an insignificant name.
            let crs = geodetic("unnamed", datum_6326(), lat_lon());
            check(&crs.identify(factory).unwrap(), 4326, 70);
        }
        {
            // By datum code as a fallback.
            let crs = geodetic("foobar", datum_6326(), lat_lon());
            check(&crs.identify(factory).unwrap(), 4326, 70);
        }
        {
            // Exact match, with an identifier.
            let found = GeodeticCrs::epsg_4326().identify(factory).unwrap();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
            assert_eq!(found[0].confidence, 100);
        }
        {
            // Exact match, without an identifier.
            let crs = geodetic("WGS 84", datum_6326(), lat_lon());
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].crs, Crs::Geodetic(GeodeticCrs::epsg_4326()));
            assert_eq!(found[0].confidence, 100);
        }
        {
            // Exact match, without an identifier.
            let crs = geodetic(
                "NTF (Paris)",
                catalog
                    .geodetic_datum("EPSG", "6807")
                    .unwrap()
                    .as_ref()
                    .clone(),
                CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD),
            );
            check(&crs.identify(factory).unwrap(), 4807, 100);
        }
        {
            // Exact match, with an identifier.
            let crs = catalog.geodetic_crs("EPSG", "4807").unwrap();
            check(&crs.identify(factory).unwrap(), 4807, 100);
        }
        {
            // An identifier that does not exist stops the search.
            let crs = geodetic(
                "NTF (Paris)",
                catalog
                    .geodetic_datum("EPSG", "6807")
                    .unwrap()
                    .as_ref()
                    .clone(),
                CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD),
            );
            let crs = GeodeticCrs::new(
                ObjectProperties::new("NTF (Paris)").with_id(Identifier::new("EPSG", 1)),
                crs.datum().clone(),
                crs.coordinate_system().clone(),
            )
            .unwrap();
            assert!(crs.identify(factory).unwrap().is_empty());
        }
        {
            // An identifier that does not match gives 25.
            let crs = GeodeticCrs::new(
                ObjectProperties::new("NTF (Paris)").with_id(Identifier::new("EPSG", 4326)),
                catalog
                    .geodetic_datum("EPSG", "6807")
                    .unwrap()
                    .as_ref()
                    .clone(),
                CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD),
            )
            .unwrap();
            check(&crs.identify(factory).unwrap(), 4326, 25);
        }
        {
            // An equivalent name gives 90.
            let crs = geodetic("WGS84", datum_6326(), lat_lon());
            check(&crs.identify(factory).unwrap(), 4326, 90);
        }
        {
            // Longitude and latitude are swapped.
            let crs = geodetic(
                "WGS 84",
                datum_6326(),
                CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
            );
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 3);
            assert_eq!(found[0].crs.properties().epsg_code(), Some(4326));
            assert_eq!(found[0].confidence, 25);
        }
        {
            // By ellipsoid code.
            let datum = GeodeticDatum::new(
                ObjectProperties::new(""),
                EllipsoidDefinition::wgs84(),
                PrimeMeridian::greenwich(),
            );
            let crs = geodetic("", datum, lat_lon());
            let found = crs.identify(factory).unwrap();
            assert!(found.len() > 1, "{found:?}");
            check(&found[0..1], 4326, 60);
        }
        {
            // By ellipsoid code as a fallback.
            let datum = GeodeticDatum::new(
                ObjectProperties::new(""),
                EllipsoidDefinition::wgs84(),
                PrimeMeridian::greenwich(),
            );
            let crs = geodetic("unnamed", datum, lat_lon());
            let found = crs.identify(factory).unwrap();
            assert!(found.len() > 1, "{found:?}");
            check(&found[0..1], 4326, 60);
        }
        {
            // By name, without any code.
            let wkt = "GEODCRS[\"GCS_Datum_Lisboa_Bessel\",\n    DATUM[\"D_Datum_Lisboa_Bessel\",\n        ELLIPSOID[\"Bessel 1841\",6377397.155,299.1528128,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"degree\",0.0174532925199433]],\n    CS[ellipsoidal,2],\n        AXIS[\"geodetic latitude (Lat)\",north,\n            ORDER[1],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        AXIS[\"geodetic longitude (Lon)\",east,\n            ORDER[2],\n            ANGLEUNIT[\"degree\",0.0174532925199433]]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            let [id] = &found[0].crs.properties().identifiers() else {
                panic!("no identifier");
            };
            assert_eq!(id.code_space(), Some("ESRI"));
            assert_eq!(id.code(), "104105");
            assert_eq!(found[0].confidence, 100);
        }
        {
            // An identifier that does not exist stops the search.
            let datum = GeodeticDatum::new(
                ObjectProperties::new(""),
                EllipsoidDefinition::flattened(
                    ObjectProperties::new(""),
                    Measure::new(6378137.0, UnitOfMeasure::METRE),
                    10.0,
                    "",
                ),
                PrimeMeridian::greenwich(),
            );
            let crs = GeodeticCrs::new(
                ObjectProperties::new("foobar").with_id(Identifier::new("EPSG", "i_dont_exist")),
                datum,
                lat_lon(),
            )
            .unwrap();
            assert!(crs.identify(factory).unwrap().is_empty());
        }
        {
            // A PROJ string with an ellipsoid that is only close to GRS80.
            let crs = ProjStringReader::new()
                .read("+proj=longlat +a=6378521.049 +rf=298.257222100883 +axis=neu +type=crs")
                .unwrap()
                .value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 5, "{found:?}");
        }
        {
            // A PROJ string with a datum.
            let crs = ProjStringReader::new()
                .read("+proj=longlat +datum=WGS84 +type=crs")
                .unwrap()
                .value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(4326));
            assert_eq!(found[0].confidence, 70);
        }
        {
            // A PROJ string with only an ellipsoid.
            let crs = ProjStringReader::new()
                .read("+proj=longlat +ellps=GRS80 +type=crs")
                .unwrap()
                .value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let found = crs.identify(factory).unwrap();
            let gda2020 = found
                .iter()
                .find(|pair| pair.crs.properties().epsg_code() == Some(7844));
            assert!(gda2020.is_some(), "{found:?}");
            assert_eq!(gda2020.unwrap().confidence, 60);
        }
        {
            // Identify by code, but the datum name is an alias of the
            // official one.
            let wkt = "GEOGCRS[\"GDA2020\",\n    DATUM[\"GDA2020\",\n        ELLIPSOID[\"GRS_1980\",6378137,298.257222101,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"Degree\",0.0174532925199433]],\n    CS[ellipsoidal,2],\n        AXIS[\"geodetic latitude (Lat)\",north,\n            ORDER[1],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        AXIS[\"geodetic longitude (Lon)\",east,\n            ORDER[2],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n    ID[\"EPSG\",7844]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(7844));
            assert_eq!(found[0].confidence, 100);
            assert!(Crs::Geodetic(crs.clone()).is_equivalent_to(
                &found[0].crs,
                Criterion::Equivalent,
                Some(&all as &dyn IdentifyCatalog)
            ));
            assert!(found[0].crs.is_equivalent_to(
                &crs.clone().into(),
                Criterion::Equivalent,
                Some(&all as &dyn IdentifyCatalog)
            ));
        }
        {
            // The datum name is an alias of the official one.
            let wkt = "GEOGCRS[\"GDA2020\",\n    DATUM[\"GDA2020\",\n        ELLIPSOID[\"GRS_1980\",6378137,298.257222101,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"Degree\",0.0174532925199433]],\n    CS[ellipsoidal,2],\n        AXIS[\"geodetic latitude (Lat)\",north,\n            ORDER[1],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        AXIS[\"geodetic longitude (Lon)\",east,\n            ORDER[2],\n            ANGLEUNIT[\"degree\",0.0174532925199433]]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(7844));
            assert_eq!(found[0].confidence, 100);
            assert!(Crs::Geodetic(crs.clone()).is_equivalent_to(
                &found[0].crs,
                Criterion::Equivalent,
                Some(&all as &dyn IdentifyCatalog)
            ));
            assert!(found[0].crs.is_equivalent_to(
                &crs.clone().into(),
                Criterion::Equivalent,
                Some(&all as &dyn IdentifyCatalog)
            ));
        }
        {
            // An ESRI name for GDA2020.
            let wkt = "GEOGCS[\"GDA2020\",DATUM[\"D_GDA2020\",\
                SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],\
                PRIMEM[\"Greenwich\",0.0],\
                UNIT[\"Degree\",0.017453292519943295]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(7844));
            assert_eq!(found[0].confidence, 100);
        }
        {
            // A datum ensemble.
            let wkt = "GEOGCRS[\"WGS 84\",  ENSEMBLE[\"World Geodetic System 1984 ensemble\",     MEMBER[\"World Geodetic System 1984 (Transit)\",       ID[\"EPSG\",1166]],     MEMBER[\"World Geodetic System 1984 (G730)\",       ID[\"EPSG\",1152]],     MEMBER[\"World Geodetic System 1984 (G873)\",       ID[\"EPSG\",1153]],     MEMBER[\"World Geodetic System 1984 (G1150)\",       ID[\"EPSG\",1154]],     MEMBER[\"World Geodetic System 1984 (G1674)\",       ID[\"EPSG\",1155]],     MEMBER[\"World Geodetic System 1984 (G1762)\",       ID[\"EPSG\",1156]],     ELLIPSOID[\"WGS 84\",6378137,298.257223563,      LENGTHUNIT[\"metre\",1,ID[\"EPSG\",9001]],      ID[\"EPSG\",7030]],     ENSEMBLEACCURACY[2]],  PRIMEM[\"Greenwich\",0,    ANGLEUNIT[\"degree\",0.0174532925199433,ID[\"EPSG\",9102]],    ID[\"EPSG\",8901]],  CS[ellipsoidal,2,    ID[\"EPSG\",6422]],    AXIS[\"Geodetic latitude (Lat)\",north,    ORDER[1]],    AXIS[\"Geodetic longitude (Lon)\",east,    ORDER[2]],  ANGLEUNIT[\"degree (supplier to define representation)\",0.0174532925199433,ID[\"EPSG\",9122]]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(4326));
            assert_eq!(found[0].confidence, 100);
        }
        {
            // A datum ensemble with an insignificant CRS name.
            let wkt = "GEOGCRS[\"unknown\",  ENSEMBLE[\"World Geodetic System 1984 ensemble\",     MEMBER[\"World Geodetic System 1984 (Transit)\",       ID[\"EPSG\",1166]],     MEMBER[\"World Geodetic System 1984 (G730)\",       ID[\"EPSG\",1152]],     MEMBER[\"World Geodetic System 1984 (G873)\",       ID[\"EPSG\",1153]],     MEMBER[\"World Geodetic System 1984 (G1150)\",       ID[\"EPSG\",1154]],     MEMBER[\"World Geodetic System 1984 (G1674)\",       ID[\"EPSG\",1155]],     MEMBER[\"World Geodetic System 1984 (G1762)\",       ID[\"EPSG\",1156]],     ELLIPSOID[\"WGS 84\",6378137,298.257223563,      LENGTHUNIT[\"metre\",1,ID[\"EPSG\",9001]],      ID[\"EPSG\",7030]],     ENSEMBLEACCURACY[2]],  PRIMEM[\"Greenwich\",0,    ANGLEUNIT[\"degree\",0.0174532925199433,ID[\"EPSG\",9102]],    ID[\"EPSG\",8901]],  CS[ellipsoidal,2,    ID[\"EPSG\",6422]],    AXIS[\"Geodetic latitude (Lat)\",north,    ORDER[1]],    AXIS[\"Geodetic longitude (Lon)\",east,    ORDER[2]],  ANGLEUNIT[\"degree (supplier to define representation)\",0.0174532925199433,ID[\"EPSG\",9122]]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Geodetic(crs) = crs else {
                panic!("not a geodetic CRS");
            };
            let all = all(&catalog);
            let found = crs.identify(Some(&all as &dyn IdentifyCatalog)).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(4326));
            assert_eq!(found[0].confidence, 70);
        }
    }
}

// Upstream: test_crs.cpp crs.verticalCRS_identify_db
#[test]
fn vertical_crs_with_a_catalog() {
    for catalog in catalogs() {
        let factory = view(&catalog, "EPSG");
        let factory = Some(&factory as &dyn IdentifyCatalog);
        let source = catalog.vertical_crs("EPSG", "7651").unwrap();
        let vertical = |name: &str, code: Option<(&str, &str)>| {
            let mut properties = ObjectProperties::new(name);
            if let Some((space, code)) = code {
                properties = properties.with_id(Identifier::new(space, code));
            }
            VerticalCrs::new(
                properties,
                source.datum().clone(),
                source.coordinate_system().clone(),
            )
            .unwrap()
        };
        {
            // By code, and without a catalog.
            check(&source.identify(factory).unwrap(), 7651, 100);
            assert!(source.identify(None).unwrap().is_empty());
        }
        {
            // An identifier that does not exist stops the search.
            let crs = vertical(source.properties().name(), Some(("EPSG", "1")));
            assert!(crs.identify(factory).unwrap().is_empty());
        }
        {
            // An identifier that does not match gives 25.
            let crs = vertical(source.properties().name(), Some(("EPSG", "7652")));
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(7652));
            assert_eq!(found[0].confidence, 25);
        }
        {
            // An exact name gives 100, through any kind.
            let crs = Crs::Vertical(vertical(source.properties().name(), None));
            let found = crs.identify(factory).unwrap();
            check(&found, 7651, 100);
        }
        {
            // An equivalent name gives 90.
            let crs = vertical("Kumul_34_height", None);
            check(&crs.identify(factory).unwrap(), 7651, 90);
        }
        {
            // A name that matches another entry gives 25.
            let other = catalog.vertical_crs("EPSG", "7652").unwrap();
            let crs = VerticalCrs::new(
                ObjectProperties::new("Kumul_34_height"),
                other.datum().clone(),
                other.coordinate_system().clone(),
            )
            .unwrap();
            check(&crs.identify(factory).unwrap(), 7651, 25);
        }
        {
            // No name matches.
            let crs = vertical("no match", None);
            assert!(crs.identify(factory).unwrap().is_empty());
        }
    }
}

// Upstream: test_c_api.cpp CApi.proj_identify
// Partial: the call with an ellipsoid (test_c_api.cpp 2428-2440) is left out.
// Upstream expects no result; here `identify` is a method of `Crs`, so an
// ellipsoid cannot be passed.
#[test]
fn identify_like_the_c_api() {
    for catalog in catalogs() {
        let epsg = view(&catalog, "EPSG");
        let epsg = Some(&epsg as &dyn IdentifyCatalog);
        let anonymous = all(&catalog);
        let anonymous = Some(&anonymous as &dyn IdentifyCatalog);
        {
            // EPSG:4807 as WKT, with and without an authority.
            let entry = catalog.geodetic_crs("EPSG", "4807").unwrap();
            let wkt = Crs::Geodetic((*entry).clone())
                .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
                .unwrap();
            let crs = WktReader::new().read_crs(&wkt).unwrap().value;
            check(&crs.identify(anonymous).unwrap(), 4807, 100);
            check(&crs.identify(epsg).unwrap(), 4807, 100);
        }
        {
            // A PROJ string with a datum, without an authority.
            let crs = ProjStringReader::new()
                .read("+proj=longlat +datum=WGS84 +no_defs +type=crs")
                .unwrap()
                .value;
            let found = crs.identify(anonymous).unwrap();
            assert_eq!(found.len(), 4, "{found:?}");
        }
        {
            // An IGNF entry found through EPSG.
            let crs = catalog.projected_crs("IGNF", "ETRS89UTM28").unwrap();
            let found = crs.identify(epsg).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(25828));
            assert_eq!(found[0].confidence, 70);
        }
    }
}

// A failing catalog is reported, not shown as no match.
#[test]
fn failing_rows_are_an_error() {
    struct Failing;
    impl RowSource for Failing {
        fn row(
            &self,
            table: TableId,
            _key: &[Value],
        ) -> Result<Option<Row>, projrs_db::DatabaseError> {
            Err(projrs_db::DatabaseError::Query {
                table,
                source: Box::new(std::io::Error::other("broken")),
            })
        }
        fn rows_by(
            &self,
            index: IndexId,
            key: &[Value],
        ) -> Result<Vec<Row>, projrs_db::DatabaseError> {
            let _ = (index, key);
            Err(projrs_db::DatabaseError::Query {
                table: TableId::GeodeticCrs,
                source: Box::new(std::io::Error::other("broken")),
            })
        }
        fn scan(&self, table: TableId) -> Result<Vec<Row>, projrs_db::DatabaseError> {
            Err(projrs_db::DatabaseError::Query {
                table,
                source: Box::new(std::io::Error::other("broken")),
            })
        }
    }
    let catalog = projrs_db::object_builder::ObjectCatalog::new(Failing);
    let view = AuthorityCatalog::all(&catalog);
    let crs = geodetic("foobar", datum_6326(), lat_lon());
    assert!(crs.identify(Some(&view as &dyn IdentifyCatalog)).is_err());
    // A failing catalog is also reported for a bound CRS, not shown as
    // no match: the error from the base search travels through.
    {
        let crs = ProjStringReader::new()
            .read("+proj=longlat +a=6378137 +rf=298.257223563 +towgs84=0,0,0,0,0,0,0 +type=crs")
            .unwrap()
            .value;
        let Crs::Bound(crs) = crs else {
            panic!("not a bound CRS");
        };
        assert!(crs.identify(Some(&view as &dyn IdentifyCatalog)).is_err());
    }
}

// A broken entry is skipped, while the rest still works.
#[test]
fn broken_entries_are_skipped() {
    for catalog in
        changed("UPDATE geodetic_crs SET type = 'bogus' WHERE auth_name = 'EPSG' AND code = 4326")
    {
        let factory = view(&catalog, "EPSG");
        let factory = Some(&factory as &dyn IdentifyCatalog);
        // EPSG:4326 no longer builds, so this identifier is skipped.
        let crs = GeodeticCrs::new(
            ObjectProperties::new("NTF (Paris)").with_id(Identifier::new("EPSG", 4326)),
            catalog.geodetic_datum("EPSG", "6807").unwrap(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD),
        )
        .unwrap();
        assert!(crs.identify(factory).unwrap().is_empty());
        // Other entries still work.
        let crs = catalog.geodetic_crs("EPSG", "4807").unwrap();
        check(&crs.identify(factory).unwrap(), 4807, 100);
    }
}
