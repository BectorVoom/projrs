//! Every current EPSG CRS gives the reference WKT2:2019 and PROJJSON.
//!
//! The hashes in `tests/data/reference/crs/` come from upstream. Each CRS is
//! built from rows and written again; a difference means the builder or a
//! writer drifted from upstream, and is reported, never hidden.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use std::collections::BTreeMap;
use std::path::PathBuf;

use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use sha2::{Digest, Sha256};

use proj_db::{compact, sqlite};

/// The reference hashes by code: WKT2:2019 and PROJJSON.
fn reference() -> BTreeMap<String, (String, String)> {
    let directory =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/reference/crs");
    let mut out = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(&directory).unwrap().collect();
    files.sort_by_key(|entry| entry.as_ref().unwrap().file_name());
    for entry in files {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for line in text.lines().skip(1) {
            let mut fields = line.split(' ');
            let (Some(code), Some(wkt), Some(json)) = (fields.next(), fields.next(), fields.next())
            else {
                panic!("bad reference line: {line}");
            };
            out.insert(code.to_owned(), (wkt.to_owned(), json.to_owned()));
        }
    }
    assert!(out.len() > 9000, "{}", out.len());
    out
}

fn hash(text: &str) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(text.as_bytes()) {
        use std::fmt::Write as _;
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

/// Checks every reference CRS with a catalog. Differences are reported with
/// their codes, not hidden.
fn check_all(catalog: &impl Catalog, source: &str) {
    let wkt_options = WktOptions::new(WktVersion::Wkt2_2019);
    let json_options = ProjJsonOptions::new();
    let mut missing = Vec::new();
    let mut wkt_differ = Vec::new();
    let mut json_differ = Vec::new();
    let mut both_differ = Vec::new();
    let expected = reference();
    for (code, (wkt_hash, json_hash)) in &expected {
        let id = AuthorityCode::new("EPSG", code);
        let crs = match catalog.crs(&id) {
            Ok(crs) => crs,
            Err(error) => {
                missing.push(format!("{code}: {error}"));
                continue;
            }
        };
        let wkt = crs.to_wkt(&wkt_options).unwrap();
        let json = crs.to_projjson(&json_options);
        let wkt_same = hash(&wkt) == *wkt_hash;
        let json_same = hash(&json) == *json_hash;
        match (wkt_same, json_same) {
            (true, true) => {}
            (false, true) => wkt_differ.push(code.clone()),
            (true, false) => json_differ.push(code.clone()),
            (false, false) => both_differ.push(code.clone()),
        }
    }
    let mut report = String::new();
    use std::fmt::Write as _;
    if !missing.is_empty() {
        writeln!(
            report,
            "{} missing: {:?}",
            missing.len(),
            &missing[..missing.len().min(10)]
        )
        .unwrap();
    }
    if !wkt_differ.is_empty() {
        writeln!(
            report,
            "{} WKT differ: {:?}",
            wkt_differ.len(),
            &wkt_differ[..wkt_differ.len().min(20)]
        )
        .unwrap();
    }
    if !json_differ.is_empty() {
        writeln!(
            report,
            "{} PROJJSON differ: {:?}",
            json_differ.len(),
            &json_differ[..json_differ.len().min(20)]
        )
        .unwrap();
    }
    if !both_differ.is_empty() {
        writeln!(
            report,
            "{} both differ: {:?}",
            both_differ.len(),
            &both_differ[..both_differ.len().min(20)]
        )
        .unwrap();
    }
    assert!(
        missing.is_empty()
            && wkt_differ.is_empty()
            && json_differ.is_empty()
            && both_differ.is_empty(),
        "{source}: {} of {} differ\n{report}",
        missing.len() + wkt_differ.len() + json_differ.len() + both_differ.len(),
        expected.len(),
    );
}

#[test]
fn every_epsg_crs_matches_with_sqlite_rows() {
    check_all(&sqlite(), "SqliteRows");
}

#[test]
fn every_epsg_crs_matches_with_compact_rows() {
    check_all(&compact(), "CompactRows");
}

#[test]
fn esri_text_definitions_read_as_wkt() {
    // ESRI projected CRSs hold a WKT1 text definition, which the WKT reader
    // reads.
    let crs = sqlite().projected_crs("ESRI", "53001").unwrap();
    assert_eq!(crs.properties().name(), "Sphere_Plate_Carree");
    let same = compact().projected_crs("ESRI", "53001").unwrap();
    assert_eq!(crs, same);
}
