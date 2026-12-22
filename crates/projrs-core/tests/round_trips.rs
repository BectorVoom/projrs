//! Random CRSs that are written, read, and written again: the second text must
//! equal the first, and the reread CRS must be equivalent to the first one.
//!
//! The environment variable `PROPTEST_CASES` sets the number of cases for each
//! format, see `docs/design/phase1.md` section 8.

#![allow(clippy::panic)]

mod crs_generator;
mod crs_round_trip;

use crs_generator::crs::any_crs;
use crs_round_trip::{limits, losses, run};
use projrs_core::crs::Crs;
use projrs_core::object::Criterion;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions, ProjJsonReader};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use proptest::prelude::*;
use proptest::test_runner::TestCaseResult;

/// Reads the text of a CRS and writes it again. `normal` leaves out what
/// upstream loses on the way; its second argument is the other text. Returns the reread CRS.
fn rewrite(
    first: &str,
    normal: fn(&str, &str) -> String,
    write: impl Fn(&Crs) -> Result<String, String>,
    read: impl Fn(&str) -> Result<Crs, String>,
) -> Result<Crs, TestCaseError> {
    let fail = |step: &str, error: String| TestCaseError::fail(format!("{step}: {error}\n{first}"));
    let again = read(first).map_err(|error| fail("read", error))?;
    let second = write(&again).map_err(|error| fail("write again", error))?;
    if first != second {
        let (a, b) = (normal(first, &second), normal(&second, first));
        prop_assert!(losses::is_close(&a, &b), "{}\n{}", first, second);
    }
    Ok(again)
}

fn check_equivalent(crs: &Crs, again: &Crs, text: &str) -> TestCaseResult {
    let is_same = again.is_equivalent_to(crs, Criterion::Equivalent, None);
    prop_assert!(is_same, "not equivalent\n{}\n{:?}", text, again);
    Ok(())
}

fn same(text: &str, _: &str) -> String {
    text.to_owned()
}

fn read_wkt(text: &str, is_strict: bool) -> Result<Crs, String> {
    let reader = WktReader::new().with_strict(is_strict);
    let outcome = reader.read_crs(text).map_err(|error| error.to_string())?;
    Ok(outcome.value)
}

fn write_wkt(crs: &Crs, version: WktVersion) -> Result<String, String> {
    let options = WktOptions::new(version);
    crs.to_wkt(&options).map_err(|error| error.to_string())
}

fn wkt2(version: WktVersion) {
    run::check(any_crs(), |crs| {
        // Some CRSs have no form in WKT 2:2015.
        let Ok(first) = write_wkt(&crs, version) else {
            prop_assert_eq!(version, WktVersion::Wkt2_2015);
            return Ok(());
        };
        let again = rewrite(
            &first,
            same,
            |crs| write_wkt(crs, version),
            |text| {
                read_wkt(text, true).or_else(|error| {
                    if limits::is_outside_grammar(&crs, text) {
                        read_wkt(text, false)
                    } else {
                        Err(error)
                    }
                })
            },
        )?;
        if version == WktVersion::Wkt2_2015 && limits::loses_temporal(&crs) {
            return Ok(());
        }
        check_equivalent(&crs, &again, &first)
    });
}

#[test]
fn wkt2_2019() {
    wkt2(WktVersion::Wkt2_2019);
}

#[test]
fn wkt2_2015() {
    wkt2(WktVersion::Wkt2_2015);
}

#[test]
fn projjson() {
    let write = |crs: &Crs| Ok(crs.to_projjson(&ProjJsonOptions::new()));
    let read = |text: &str| {
        let outcome = ProjJsonReader::new().read_crs(text);
        outcome.map(|o| o.value).map_err(|error| error.to_string())
    };
    run::check(any_crs(), |crs| {
        if !limits::holds_projjson(&crs) {
            return Ok(());
        }
        let first = crs.to_projjson(&ProjJsonOptions::new());
        let again = rewrite(&first, losses::projjson, write, read)?;
        check_equivalent(&crs, &again, &first)
    });
}

fn proj_string(convention: ProjConvention) {
    let options = ProjStringOptions::new().with_convention(convention);
    let write = |crs: &Crs| {
        crs.to_proj_string(&options)
            .map_err(|error| error.to_string())
    };
    let read = |text: &str| {
        let outcome = ProjStringReader::new().read(text);
        outcome.map(|o| o.value).map_err(|error| error.to_string())
    };
    run::check(any_crs(), |crs| {
        let Ok(first) = write(&crs) else {
            return Ok(());
        };
        if limits::is_unreadable_proj_string(&first) {
            return Ok(());
        }
        rewrite(&first, losses::proj_string, write, read)?;
        Ok(())
    });
}

#[test]
fn proj4_string() {
    proj_string(ProjConvention::Proj4);
}

#[test]
fn proj5_string() {
    proj_string(ProjConvention::Proj5);
}

fn wkt1(version: WktVersion) {
    let read = |text: &str| read_wkt(text, true).or_else(|_| read_wkt(text, false));
    run::check(any_crs(), |crs| {
        let Ok(first) = write_wkt(&crs, version) else {
            return Ok(());
        };
        if limits::is_unreadable_wkt1(&first) && read(&first).is_err() {
            return Ok(());
        }
        if version == WktVersion::Wkt1Gdal && limits::is_taken_for_esri(&first) {
            return read(&first)
                .map(drop)
                .map_err(|error| TestCaseError::fail(format!("{error}\n{first}")));
        }
        rewrite(&first, losses::wkt1, |crs| write_wkt(crs, version), read)?;
        Ok(())
    });
}

#[test]
fn wkt1_gdal() {
    wkt1(WktVersion::Wkt1Gdal);
}

#[test]
fn wkt1_esri() {
    wkt1(WktVersion::Wkt1Esri);
}
