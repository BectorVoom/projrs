//! Checks of identification results.

#![allow(dead_code, clippy::panic)]

use projrs_core::identification::Found;

/// The only result is an EPSG entry with a confidence.
#[track_caller]
pub fn check(found: &[Found], code: i32, confidence: u8) {
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].crs.properties().epsg_code(), Some(code));
    assert_eq!(found[0].confidence, confidence);
}

/// The authority and code of the first identifier of a result.
#[track_caller]
pub fn id_of(found: &Found) -> (&str, &str) {
    let Some(id) = found.crs.properties().identifiers().first() else {
        panic!("no identifier: {found:?}");
    };
    (id.code_space().unwrap_or_default(), id.code())
}

/// The first result has an identifier and a confidence.
#[track_caller]
pub fn check_first(found: &[Found], authority: &str, code: &str, confidence: u8) {
    assert!(!found.is_empty(), "no result");
    assert_eq!(id_of(&found[0]), (authority, code));
    assert_eq!(found[0].confidence, confidence);
}

/// One of the results has a code, and it has a confidence.
#[track_caller]
pub fn check_among(found: &[Found], code: &str, confidence: u8) {
    let Some(wanted) = found.iter().find(|pair| id_of(pair).1 == code) else {
        panic!("{code} is missing: {found:?}");
    };
    assert_eq!(wanted.confidence, confidence);
}
