//! A database that fails is an error when a text is read, not a missing name.

#![allow(clippy::unwrap_used)]

mod proj_db;

use projrs_core::ParseErrorKind;
use projrs_core::catalog::CatalogError;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::projjson::ProjJsonReader;
use projrs_core::user_input::{UserInputError, UserInputReader};
use projrs_core::wkt::WktReader;
use projrs_db::DatabaseError;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value};

/// Rows that can never be read.
struct Broken;

fn failure() -> DatabaseError {
    DatabaseError::Open {
        path: "broken".into(),
        source: "the disk is gone".into(),
    }
}

impl RowSource for Broken {
    fn row(&self, _: TableId, _: &[Value]) -> Result<Option<Row>, DatabaseError> {
        Err(failure())
    }

    fn rows_by(&self, _: IndexId, _: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        Err(failure())
    }

    fn scan(&self, _: TableId) -> Result<Vec<Row>, DatabaseError> {
        Err(failure())
    }
}

const WKT: &str = "GEOGCS[\"GCS_Foo\",DATUM[\"D_Foo\",SPHEROID[\"Bar\",6378137,298.25]],\
                   PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.0174532925199433]]";

#[test]
fn readers_report_it() {
    let catalog = ObjectCatalog::new(Broken);
    let error = WktReader::new()
        .with_catalog(&catalog)
        .read(WKT)
        .unwrap_err();
    assert_eq!(error.kind(), ParseErrorKind::CatalogFailed);

    let json = "{\"type\":\"Ellipsoid\",\"name\":\"a\",\"semi_major_axis\":1,\
                \"inverse_flattening\":300}";
    let error = ProjJsonReader::new()
        .with_catalog(&catalog)
        .read(json)
        .unwrap_err();
    assert_eq!(error.kind(), ParseErrorKind::CatalogFailed);

    let text = "+proj=longlat +ellps=WGS84 +towgs84=1,2,3,4,5,6,7 +type=crs";
    let error = ProjStringReader::new()
        .with_catalog(&catalog)
        .read(text)
        .unwrap_err();
    assert_eq!(error.kind(), ParseErrorKind::CatalogFailed);
}

#[test]
fn user_input_reports_it() {
    let catalog = ObjectCatalog::new(Broken);
    let reader = UserInputReader::new().with_catalog(&catalog);
    for text in [
        "EPSG:4326",
        "EPSG:4326+3855",
        "urn:ogc:def:crs:EPSG::4326",
        "urn:ogc:def:datum:EPSG::6326",
        "http://www.opengis.net/def/crs/EPSG/0/4326",
        "WGS 84",
        "WGS 84 + EGM96 height",
        "ITRF2014@2025",
    ] {
        let result = reader.read(text);
        assert!(
            matches!(
                result,
                Err(UserInputError::Catalog(CatalogError::Source(_)))
            ),
            "{text}: {result:?}"
        );
    }
}
