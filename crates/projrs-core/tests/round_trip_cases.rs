// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/datum.cpp

//! Cases that the random round trips of `round_trips.rs` found.
//!
//! The expected texts are what upstream's library writes for the same input.

#![allow(clippy::expect_used)]

use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

fn rewrite(text: &str, version: WktVersion) -> String {
    let crs = WktReader::new().read_crs(text).expect("a CRS").value;
    let options = WktOptions::new(version).with_multi_line(false);
    crs.to_wkt(&options).expect("a text")
}

/// WKT 2:2015 has no ensembles. The datum that stands for one keeps only the
/// authority and the code of its identifier.
#[test]
fn datum_of_an_ensemble_keeps_authority_and_code_only() {
    let text = r#"VERTCRS["v",ENSEMBLE["e",MEMBER["a"],MEMBER["b"],ENSEMBLEACCURACY[1],ID["EPSG",157101,474.233,CITATION["c"],URI["urn:u"]]],CS[vertical,1],AXIS["gravity-related height (H)",up,LENGTHUNIT["metre",1]]]"#;
    let written = rewrite(text, WktVersion::Wkt2_2015);
    assert!(
        written.contains(r#"VDATUM["e",ID["EPSG",157101]]"#),
        "{written}"
    );
}

/// A method with its own axes gets them when a `BASEPROJCRS` has no
/// coordinate system, as a `PROJCRS` without one does.
#[test]
fn base_of_a_derived_projected_crs_gets_the_axes_of_its_method() {
    let text = r#"DERIVEDPROJCRS["d",BASEPROJCRS["p",BASEGEOGCRS["g",DATUM["datum",ELLIPSOID["e",6378137,298.25,LENGTHUNIT["metre",1]]]],CONVERSION["c",METHOD["Transverse Mercator (South Orientated)",ID["EPSG",9808]],PARAMETER["Latitude of natural origin",0],PARAMETER["Longitude of natural origin",29],PARAMETER["Scale factor at natural origin",1],PARAMETER["False easting",10,LENGTHUNIT["foot",0.3048]],PARAMETER["False northing",0,LENGTHUNIT["foot",0.3048]]]],DERIVINGCONVERSION["r",METHOD["m"]],CS[Cartesian,2],AXIS["(E)",east],AXIS["(N)",north],LENGTHUNIT["metre",1]]"#;
    let written = rewrite(text, WktVersion::Wkt2_2019);
    // A base with feet would have a coordinate system here.
    let axes = r#"LENGTHUNIT["foot",0.3048]]]],DERIVINGCONVERSION["#;
    assert!(written.contains(axes), "{written}");
}
