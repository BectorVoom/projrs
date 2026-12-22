//! Reading texts with the catalog, with each row source.

#![allow(dead_code, unused_imports, clippy::panic, clippy::unwrap_used)]

use projrs_core::ParseError;
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs, ProjectedCrs};
use projrs_core::wkt::{WktObject, WktReader};
use projrs_db::object_builder::ObjectCatalog;

use crate::proj_db::Rows;
pub use crate::proj_db::catalogs;

pub type Catalog = ObjectCatalog<Rows>;

/// Reads WKT strictly, with a catalog.
#[track_caller]
pub fn wkt(catalog: &Catalog, text: &str) -> WktObject {
    match try_wkt(catalog, text) {
        Ok(object) => object,
        Err(error) => panic!("{error}"),
    }
}

pub fn try_wkt(catalog: &Catalog, text: &str) -> Result<WktObject, ParseError> {
    let reader = WktReader::new().with_catalog(catalog);
    Ok(reader.read(text)?.value)
}

#[track_caller]
pub fn crs(object: WktObject) -> Crs {
    match object {
        WktObject::Crs(crs) => crs,
        other => panic!("not a CRS: {other:?}"),
    }
}

#[track_caller]
pub fn geodetic(crs: Crs) -> GeodeticCrs {
    match crs {
        Crs::Geodetic(crs) => crs,
        other => panic!("not a geodetic CRS: {other:?}"),
    }
}

#[track_caller]
pub fn projected(crs: Crs) -> ProjectedCrs {
    match crs {
        Crs::Projected(crs) => crs,
        other => panic!("not a projected CRS: {other:?}"),
    }
}

/// The name of the datum or ensemble of a geodetic CRS.
pub fn datum_name(crs: &GeodeticCrs) -> &str {
    match crs.datum() {
        DatumRef::Datum(datum) => datum.properties().name(),
        DatumRef::Ensemble(ensemble) => ensemble.properties().name(),
    }
}

/// The identifiers of the datum or ensemble of a geodetic CRS.
pub fn datum_ids(crs: &GeodeticCrs) -> Vec<(&str, &str)> {
    let properties = match crs.datum() {
        DatumRef::Datum(datum) => datum.properties(),
        DatumRef::Ensemble(ensemble) => ensemble.properties(),
    };
    let ids = properties.identifiers().iter();
    ids.map(|id| (id.code_space().unwrap_or_default(), id.code()))
        .collect()
}
