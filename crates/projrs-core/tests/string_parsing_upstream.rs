//! Ported upstream cases for WKT and PROJ string parsing.

#![allow(clippy::unwrap_used)]

use projrs_core::proj_string::{Parameter, ProjString, Step};
use projrs_core::wkt::WktNode;

// Upstream: test_io.cpp io.wkt_parsing
#[test]
fn wkt_parsing_extra_cases() {
    let node = WktNode::parse("MYNODE[]").unwrap();
    assert_eq!(node.value(), "MYNODE");
    assert!(node.children().is_empty());
    assert_eq!(node.to_string(), "MYNODE");

    let node = WktNode::parse("MYNODE[  \"x\"   ]").unwrap();
    assert_eq!(node.value(), "MYNODE");
    assert_eq!(node.children()[0].value(), "\"x\"");

    let node = WktNode::parse("A[B[y]]").unwrap();
    assert_eq!(node.value(), "A");
    assert_eq!(node.children()[0].value(), "B");
    assert_eq!(node.children()[0].children()[0].value(), "y");
    assert_eq!(node.to_string(), "A[B[y]]");

    let mut nested = String::new();
    for _ in 0..17 {
        nested = format!("A[{nested}]");
    }
    assert!(WktNode::parse(&nested).is_err());
    assert_eq!(
        WktNode::parse("MYNODE[] trailing").unwrap().to_string(),
        "MYNODE"
    );
}

// Upstream: test_io.cpp io.projparse_longlat_title
// Upstream: test_io.cpp io.projparse_init
// Partial: only the syntax-level layer is ported; operation and CRS
// construction belong to later work.
#[test]
fn proj_string_titles_and_init_steps() {
    let string = ProjString::parse(
        "+title=Ile d'Amsterdam 1963 +proj=longlat \
         +towgs84=109.7530,-528.1330,-362.2440 \
         +a=6378388.0000 +rf=297.0000000000000 +units=m \
         +no_defs +type=crs",
    )
    .unwrap();
    assert_eq!(string.title, "Ile d'Amsterdam 1963");
    assert_eq!(string.steps[0].name, "longlat");

    let string = ProjString::parse("+title=mytitle +init=epsg:4326 +over").unwrap();
    assert_eq!(string.title, "mytitle");
    assert_eq!(string.steps[0].name, "epsg:4326");
    assert!(string.steps[0].is_init);
    assert_eq!(
        string.steps[0].parameters,
        [Parameter {
            key: "over".to_owned(),
            value: None,
        }]
    );

    let string =
        ProjString::parse("proj=pipeline step init=epsg:4326 step proj=longlat ellps=WGS84")
            .unwrap();
    assert_eq!(
        string.steps,
        [
            Step {
                name: "epsg:4326".to_owned(),
                is_init: true,
                is_inverted: false,
                parameters: Vec::new(),
            },
            Step {
                name: "longlat".to_owned(),
                is_init: false,
                is_inverted: false,
                parameters: vec![Parameter {
                    key: "ellps".to_owned(),
                    value: Some("WGS84".to_owned()),
                }],
            },
        ]
    );
}

// Upstream: test_io.cpp io.projparse_errors
// Partial: only pipeline syntax errors are checked here; the remaining cases
// in this upstream test require operation or CRS validation.
#[test]
fn proj_string_errors() {
    assert!(ProjString::parse("proj=pipeline step proj=pipeline").is_err());
    assert!(ProjString::parse("+proj=pipeline +step +proj=pipeline").is_err());
    assert!(ProjString::parse("+step +proj=pipeline").is_err());
}

// Upstream: gie_self_tests.cpp gie.info_functions
// Partial: only the pj_shrink normalization of the stored definition is
// checked; proj_pj_info itself needs the operation layer.
#[test]
fn shrink_normalizes_definition() {
    let semicolons = ProjString::parse("+proj=utm; +zone=32; +ellps=GRS80").unwrap();
    let expected = ProjString::parse("+proj=utm +zone=32 +ellps=GRS80").unwrap();
    assert_eq!(semicolons, expected);

    let with_comment = ProjString::parse("+proj=utm +zone=32 # ignored +ellps=GRS80").unwrap();
    let expected = ProjString::parse("+proj=utm +zone=32").unwrap();
    assert_eq!(with_comment, expected);

    let empty_values = ProjString::parse("+proj=utm +south +a=").unwrap();
    assert_eq!(empty_values.steps[0].parameters[0].value, None);
    assert_eq!(
        empty_values.steps[0].parameters[1].value.as_deref(),
        Some("")
    );
}

// The expected results of the next two tests are the output of upstream's
// `WKTNode::createFrom` and `pj_trim_argv` for the same text.
#[test]
fn unusual_wkt_matches_upstream() {
    for (text, value, written) in [
        ("R[\"\"\"\"]", "\"\"\"", "R[\"\"\"\"]"),
        ("R[,)", "", "R[]"),
        ("R[,]", "", "R[]"),
    ] {
        let node = WktNode::parse(text).unwrap();
        assert_eq!(node.children().len(), 1, "{text}");
        assert_eq!(node.children()[0].value(), value, "{text}");
        assert_eq!(node.to_string(), written, "{text}");
    }
    // Plain and printed quotes do not close each other.
    for text in ["A[\"”)", "R[\"”]", "[“\"]", "R[“\"]"] {
        assert!(WktNode::parse(text).is_err(), "{text}");
    }
}

#[test]
fn unusual_tokens_match_upstream() {
    for (text, key, value) in [
        ("b+", "b+", None),
        ("=+", "", Some("+")),
        ("a\u{b},", "a,", None),
        ("\";,", "\",", None),
        ("b\t,", "b,", None),
        ("b;", "b", None),
        ("\";", "\"", None),
        ("=\"", "", Some("\"")),
        // Only plus signs after a space are removed.
        ("a=1.23e+08", "a", Some("1.23e+08")),
    ] {
        let string = ProjString::parse(text).unwrap();
        let expected = Parameter {
            key: key.to_owned(),
            value: value.map(str::to_owned),
        };
        assert_eq!(string.global_parameters, [expected], "{text:?}");
    }
}

#[test]
fn names_and_titles_follow_the_upstream_order_of_rules() {
    // With `init`, a `proj` is an ordinary parameter, also when it comes first.
    let string = ProjString::parse("+proj=longlat +init=epsg:4326").unwrap();
    assert_eq!(string.steps[0].name, "epsg:4326");
    assert_eq!(string.steps[0].parameters[0].key, "proj");

    // A title counts only before the pipeline starts.
    let string = ProjString::parse("+title=a +proj=pipeline +title=b +step +proj=cart").unwrap();
    assert_eq!(string.title, "a");
    assert_eq!(string.global_parameters[0].key, "title");
}
