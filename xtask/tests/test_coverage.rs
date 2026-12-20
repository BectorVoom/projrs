//! Tests for the list of upstream unit tests.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use xtask::rust_index::RustIndex;
use xtask::test_coverage::{TestCoverage, problems, upstream_tests};

#[test]
fn upstream_tests_are_found() {
    let source = "
TEST(crs, EPSG_4326_get_components) {
}
TEST_F(CApi,
       proj_create) {
}
TEST_P(param_test, works) {}
// TEST(crs, in_a_comment)
#define TEST(a, b)
EXPECT_TRUE(TEST(no, no));
";
    let names: Vec<_> = upstream_tests(source).into_iter().collect();
    assert_eq!(
        names,
        [
            "CApi.proj_create",
            "crs.EPSG_4326_get_components",
            "param_test.works"
        ]
    );
}

fn problems_for(item: &str) -> Vec<String> {
    let text = format!("[files.\"a.cpp\"]\n\"crs.a\" = {item}\n");
    let coverage: TestCoverage = toml::from_str(&text).unwrap();
    let declared = BTreeMap::from([("a.cpp".to_owned(), ["crs.a".to_owned()].into())]);
    let mut index = RustIndex::default();
    index
        .add_tests("#[test] fn first() { a(); } #[test] fn second() { a(); } #[test] fn empty() {}")
        .unwrap();
    problems(&coverage, 1, &declared, &index)
}

#[test]
fn rules_are_enforced() {
    for item in [
        "{ phase = 1, status = \"done\", tests = [\"first\", \"second\"] }",
        "{ phase = 2, status = \"planned\", reason = \"needs operations\" }",
        "{ phase = 1, status = \"dropped\", reason = \"tests C pointers\" }",
    ] {
        assert!(problems_for(item).is_empty(), "{item}");
    }
    for item in [
        "{ phase = 1, status = \"planned\" }",
        "{ phase = 2, status = \"planned\" }",
        "{ phase = 1, status = \"dropped\" }",
        "{ phase = 1, status = \"dropped\", reason = \" \" }",
        "{ phase = 1, status = \"done\" }",
        "{ phase = 1, status = \"done\", tests = [\"first\", \"missing\"] }",
        "{ phase = 1, status = \"done\", tests = [\"empty\"] }",
    ] {
        assert_eq!(problems_for(item).len(), 1, "{item}");
    }
}

#[test]
fn missing_and_stale_entries_are_reported() {
    let coverage: TestCoverage = toml::from_str(
        "[files.\"a.cpp\"]\n\"crs.old\" = { phase = 2, status = \"planned\", reason = \"x\" }",
    )
    .unwrap();
    let declared = BTreeMap::from([("a.cpp".to_owned(), ["crs.new".to_owned()].into())]);
    assert_eq!(
        problems(&coverage, 0, &declared, &RustIndex::default()).len(),
        2
    );
}
