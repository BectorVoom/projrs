//! Finding catalog entries for compound and bound CRSs. Expected values come
//! from upstream.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod found;
mod proj_db;

use std::sync::Arc;

use found::check;
use proj_db::{Rows, catalogs};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs};
use projrs_core::identification::{Found, IdentifyCatalog};
use projrs_core::metadata::Identifier;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use projrs_ops::planner::OperationPlanner;

fn view<'a>(
    catalog: &'a projrs_db::object_builder::ObjectCatalog<Rows>,
    authority: &'a str,
) -> AuthorityCatalog<'a, Rows> {
    AuthorityCatalog::new(catalog, authority)
}

// Upstream: test_crs.cpp crs.compoundCRS_identify_db
#[test]
fn compound_crs_with_a_catalog() {
    for catalog in catalogs() {
        let factory = view(&catalog, "EPSG");
        let factory = Some(&factory as &dyn IdentifyCatalog);
        let source = catalog.compound_crs("EPSG", "8769").unwrap();
        let compound = |name: &str, code: Option<(&str, &str)>| {
            let mut properties = ObjectProperties::new(name);
            if let Some((space, code)) = code {
                properties = properties.with_id(Identifier::new(space, code));
            }
            CompoundCrs::new(properties, source.components().to_vec()).unwrap()
        };
        {
            // By code, and without a catalog.
            check(&source.identify(factory).unwrap(), 8769, 100);
            assert!(source.identify(None).unwrap().is_empty());
        }
        {
            // An identifier that does not exist stops the search.
            let crs = compound(source.properties().name(), Some(("EPSG", "1")));
            assert!(crs.identify(factory).unwrap().is_empty());
        }
        {
            // An identifier that does not match gives 25.
            let crs = compound(source.properties().name(), Some(("EPSG", "8770")));
            check(&crs.identify(factory).unwrap(), 8770, 25);
        }
        {
            // An exact name gives 100, through any kind.
            let crs = Crs::Compound(compound(source.properties().name(), None));
            check(&crs.identify(factory).unwrap(), 8769, 100);
        }
        {
            // An equivalent name gives 90.
            let crs = compound("NAD83_Ohio_North_ftUS_NAVD88_height_ftUS", None);
            check(&crs.identify(factory).unwrap(), 8769, 90);
        }
        {
            // A name that matches another entry gives 25.
            let other = catalog.compound_crs("EPSG", "8770").unwrap();
            let crs = CompoundCrs::new(
                ObjectProperties::new("NAD83_Ohio_North_ftUS_NAVD88_height_ftUS"),
                other.components().to_vec(),
            )
            .unwrap();
            check(&crs.identify(factory).unwrap(), 8769, 25);
        }
        {
            // A name that only matches loosely gives 70.
            let crs = compound("unrelated name", None);
            check(&crs.identify(factory).unwrap(), 8769, 70);
        }
        {
            // A compound PROJ string. Upstream only checks for no error.
            let crs = ProjStringReader::new()
                .read("+proj=tmerc +lat_0=0 +lon_0=72.05 +k=1 +x_0=3500000 +y_0=-5811057.63 +ellps=krass +towgs84=23.57,-140.95,-79.8,0,-0.35,-0.79,-0.22 +geoidgrids=egm08_25.gtx +units=m +no_defs +type=crs")
                .unwrap()
                .value;
            let Crs::Compound(crs) = crs else {
                panic!("not a compound CRS");
            };
            crs.identify(factory).unwrap();
        }
        {
            // An Esri export of EPSG:7405 that is read back.
            let source = catalog.compound_crs("EPSG", "7405").unwrap();
            let wkt = Crs::Compound((*source).clone())
                .to_wkt(
                    &WktOptions::new(WktVersion::Wkt1Esri).with_source(Arc::new(catalog.clone())),
                )
                .unwrap();
            let crs = WktReader::new()
                .with_catalog(&catalog)
                .read_crs(&wkt)
                .unwrap()
                .value;
            let Crs::Compound(crs) = crs else {
                panic!("not a compound CRS");
            };
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(7405));
            assert_eq!(found[0].confidence, 100);
        }
        {
            // Only the parts are known, not the composition. The input is
            // EPSG:4326+5703, written as Esri WKT and read back.
            let horizontal = catalog.geodetic_crs("EPSG", "4326").unwrap();
            let vertical = catalog.vertical_crs("EPSG", "5703").unwrap();
            let source = CompoundCrs::from_components(vec![
                Arc::new(Crs::Geodetic((*horizontal).clone())),
                Arc::new(Crs::Vertical((*vertical).clone())),
            ])
            .unwrap();
            let wkt = Crs::Compound(source)
                .to_wkt(
                    &WktOptions::new(WktVersion::Wkt1Esri).with_source(Arc::new(catalog.clone())),
                )
                .unwrap();
            let crs = WktReader::new()
                .with_catalog(&catalog)
                .read_crs(&wkt)
                .unwrap()
                .value;
            let Crs::Compound(crs) = crs else {
                panic!("not a compound CRS");
            };
            let found = crs.identify(factory).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].crs.properties().epsg_code().is_none());
            assert_eq!(found[0].confidence, 100);
            let Crs::Compound(found) = &found[0].crs else {
                panic!("not a compound CRS");
            };
            assert_eq!(found.components()[0].properties().epsg_code(), Some(4326));
            assert_eq!(found.components()[1].properties().epsg_code(), Some(5703));
        }
    }
}

// Upstream: test_crs.cpp crs.boundCRS_identify_db
#[test]
fn bound_crs_with_a_catalog() {
    for catalog in catalogs() {
        let epsg = view(&catalog, "EPSG");
        let planner = OperationPlanner::builder()
            .catalog(Arc::new(catalog.clone()))
            .authority("EPSG")
            .build();
        let identify = |crs: &BoundCrs| {
            // Without the planner, no transformation of the catalog is found.
            for found in crs.identify(Some(&epsg)).unwrap() {
                assert!(found.confidence <= 70);
                assert_eq!(bound_of(&found).transformation(), crs.transformation());
            }
            planner.identify_bound(crs, &epsg).unwrap()
        };
        {
            // A null transformation on a projected CRS.
            let crs = ProjStringReader::new()
                .read("+proj=tmerc +lat_0=-37.76111111111111 +lon_0=176.4661111111111 +k=1 +x_0=400000 +y_0=800000 +ellps=GRS80 +towgs84=0,0,0,0,0,0,0 +units=m +type=crs")
                .unwrap()
                .value;
            let Crs::Bound(crs) = crs else {
                panic!("not a bound CRS: {crs:?}");
            };
            let found = identify(&crs);
            assert_eq!(found.len(), 1, "{found:?}");
            let bound = bound_of(&found[0]);
            assert_eq!(bound.base().properties().epsg_code(), Some(2106));
            assert_eq!(
                bound.transformation().properties().name(),
                "NZGD2000 to WGS 84 (1)"
            );
            assert_eq!(found[0].confidence, 70);
        }
        {
            // The code is of an entry in another unit.
            let wkt = "PROJCS[\"NAD83 / Ohio North\",GEOGCS[\"NAD83\",\
                DATUM[\"North_American_Datum_1983\",SPHEROID[\"GRS 1980\",\
                6378137,298.257222101,AUTHORITY[\"EPSG\",\"7019\"]],\
                TOWGS84[0,0,0,0,0,0,0],AUTHORITY[\"EPSG\",\"6269\"]],\
                PRIMEM[\"Greenwich\",0,AUTHORITY[\"EPSG\",\"8901\"]],\
                UNIT[\"degree\",0.0174532925199433, AUTHORITY[\"EPSG\",\"9122\"]],\
                AUTHORITY[\"EPSG\",\"4269\"]],\
                PROJECTION[\"Lambert_Conformal_Conic_2SP\"],\
                PARAMETER[\"standard_parallel_1\",41.7],\
                PARAMETER[\"standard_parallel_2\",40.43333333333333],\
                PARAMETER[\"latitude_of_origin\",39.66666666666666],\
                PARAMETER[\"central_meridian\",-82.5],\
                PARAMETER[\"false_easting\",1968503.937007874],\
                PARAMETER[\"false_northing\",0],\
                UNIT[\"International Foot\",0.3048,AUTHORITY[\"EPSG\",\"9002\"]],\
                AXIS[\"X\",EAST],AXIS[\"Y\",NORTH],AUTHORITY[\"EPSG\",\"32122\"]\
                ]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Bound(crs) = crs else {
                panic!("not a bound CRS: {crs:?}");
            };
            let found = identify(&crs);
            assert_eq!(found.len(), 1, "{found:?}");
            let bound = bound_of(&found[0]);
            assert_eq!(bound.base().properties().epsg_code(), Some(32122));
            assert_eq!(bound.transformation().method().epsg_code(), Some(9603));
            assert_eq!(found[0].confidence, 25);
        }
        {
            // A PROJ string with +towgs84.
            let crs = ProjStringReader::new()
                .read("+proj=utm +zone=48 +a=6377276.345 +b=6356075.41314024 +towgs84=198,881,317,0,0,0,0 +units=m +no_defs +type=crs")
                .unwrap()
                .value;
            let Crs::Bound(crs) = crs else {
                panic!("not a bound CRS: {crs:?}");
            };
            let found = identify(&crs);
            assert_eq!(found.len(), 1, "{found:?}");
            let bound = bound_of(&found[0]);
            assert_eq!(bound.base().properties().epsg_code(), Some(3148));
            assert_eq!(found[0].confidence, 70);
        }
        {
            // A WKT with the datum of WGS 84 and a null transformation.
            let wkt = "GEOGCS[\"WGS84 Coordinate System\",DATUM[\"WGS 1984\",\
                SPHEROID[\"WGS 1984\",6378137,298.257223563],\
                TOWGS84[0,0,0,0,0,0,0],AUTHORITY[\"EPSG\",\"6326\"]],\
                PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],\
                AUTHORITY[\"EPSG\",\"4326\"]]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Bound(crs) = crs else {
                panic!("not a bound CRS: {crs:?}");
            };
            let found = identify(&crs);
            assert_eq!(found.len(), 1, "{found:?}");
            let bound = bound_of(&found[0]);
            assert_eq!(bound.base().properties().epsg_code(), Some(4326));
            assert_eq!(found[0].confidence, 100);
            assert_eq!(bound.transformation().method().epsg_code(), Some(9606));
        }
        {
            // The transformation from NTF (Paris) has two steps upstream.
            let wkt = "PROJCS[\"NTF (Paris) / Lambert zone II\",\
                GEOGCS[\"NTF (Paris)\",\
                DATUM[\"Nouvelle_Triangulation_Francaise_Paris\",\
                SPHEROID[\"Clarke 1880 (IGN)\",6378249.2,293.4660212936269,\
                AUTHORITY[\"EPSG\",\"7011\"]],TOWGS84[-168,-60,320,0,0,0,0],\
                AUTHORITY[\"EPSG\",\"6807\"]],PRIMEM[\"Paris\",2.33722917,\
                AUTHORITY[\"EPSG\",\"8903\"]],UNIT[\"grad\",0.01570796326794897,\
                AUTHORITY[\"EPSG\",\"9105\"]],AUTHORITY[\"EPSG\",\"4807\"]],\
                PROJECTION[\"Lambert_Conformal_Conic_1SP\"],\
                PARAMETER[\"latitude_of_origin\",52],\
                PARAMETER[\"central_meridian\",0],\
                PARAMETER[\"scale_factor\",0.99987742],\
                PARAMETER[\"false_easting\",600000],\
                PARAMETER[\"false_northing\",2200000],\
                UNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]],\
                AXIS[\"X\",EAST],AXIS[\"Y\",NORTH],AUTHORITY[\"EPSG\",\"27572\"]\
                ]";
            let crs = WktReader::new().read_crs(wkt).unwrap().value;
            let Crs::Bound(crs) = crs else {
                panic!("not a bound CRS: {crs:?}");
            };
            let found = identify(&crs);
            assert_eq!(found.len(), 1, "{found:?}");
            let bound = bound_of(&found[0]);
            assert_eq!(bound.base().properties().epsg_code(), Some(27572));
            assert_eq!(
                bound.transformation().properties().name(),
                "NTF to WGS 84 (1)"
            );
            assert_eq!(found[0].confidence, 100);
        }
    }
}

fn bound_of(found: &Found) -> &BoundCrs {
    let Crs::Bound(bound) = &found.crs else {
        panic!("not a bound CRS: {found:?}");
    };
    bound
}

#[test]
fn bound_crs_without_a_catalog() {
    let crs = ProjStringReader::new()
        .read("+proj=longlat +a=6378137 +rf=298.257223563 +towgs84=0,0,0,0,0,0,0 +type=crs")
        .unwrap()
        .value;
    let Crs::Bound(crs) = crs else {
        panic!("not a bound CRS");
    };
    assert!(crs.identify(None).unwrap().is_empty());
}
