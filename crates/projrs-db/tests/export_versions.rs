//! A versioned authority, such as `IAU_2015`, is split with a catalog.

// Upstream: PROJ/test/unit/test_crs.cpp
// Upstream: PROJ/src/iso19111/metadata.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;

use export::{crs, options, with_catalogs};
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

// No upstream test: WKT 1 has no place for the version.
#[test]
fn iau_crs_writes_the_authority_alone_in_wkt1() {
    with_catalogs(|catalog| {
        let crs = crs(catalog, "IAU_2015", "30100");
        let text = crs.to_wkt(&options(catalog, WktVersion::Wkt1Gdal)).unwrap();
        assert!(text.ends_with("AUTHORITY[\"IAU\",\"30100\"]]"), "{text}");
    });
}

// No upstream test: without a catalog the name stays as it is.
#[test]
fn versioned_authority_stays_whole_without_a_catalog() {
    with_catalogs(|catalog| {
        let crs = crs(catalog, "IAU_2015", "30100");
        let write = |version| crs.to_wkt(&WktOptions::new(version)).unwrap();
        assert!(write(WktVersion::Wkt2_2019).contains("ID[\"IAU_2015\",30100]"));
        assert!(write(WktVersion::Wkt1Gdal).ends_with("AUTHORITY[\"IAU_2015\",\"30100\"]]"));
        let text = crs.to_projjson(&ProjJsonOptions::new());
        assert!(text.contains("\"authority\": \"IAU_2015\""), "{text}");
    });
}
