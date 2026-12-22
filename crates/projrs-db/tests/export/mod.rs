//! Writing objects with a catalog, over both row sources.

#![allow(dead_code, clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::crs::Crs;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use projrs_db::object_builder::ObjectCatalog;

use crate::proj_db::{Rows, catalogs};

pub type Objects = ObjectCatalog<Rows>;

/// Runs a check with each row source.
pub fn with_catalogs(check: impl Fn(&Objects)) {
    for catalog in &catalogs() {
        check(catalog);
    }
}

pub fn crs(catalog: &Objects, authority: &str, code: &str) -> Crs {
    catalog.crs(&AuthorityCode::new(authority, code)).unwrap()
}

/// The options of a version, with the catalog.
pub fn options(catalog: &Objects, version: WktVersion) -> WktOptions {
    WktOptions::new(version).with_source(Arc::new(catalog.clone()))
}

pub fn esri(catalog: &Objects, crs: &Crs) -> String {
    crs.to_wkt(&options(catalog, WktVersion::Wkt1Esri)).unwrap()
}

pub fn gdal(catalog: &Objects, crs: &Crs) -> String {
    crs.to_wkt(&options(catalog, WktVersion::Wkt1Gdal)).unwrap()
}

pub fn from_proj_string(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}
