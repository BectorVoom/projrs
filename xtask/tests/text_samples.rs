//! Tests for finding WKT and PROJJSON in upstream's unit tests.

use xtask::text_samples::find_samples;

#[test]
fn literals_are_joined_and_named() {
    let source = r#"
TEST(wkt_parse, first) {
    auto wkt = "DATUM[\"a\\b\",\n" // "ID[1]"
               "    ELLIPSOID[\"b\",1,\x32]]";
    f('"', "not WKT", R"(ID["raw"])");
}
/* "ID[2]" */
static void other() {
    f("ID[\"y\",4]", "{}", "{\n  \"type\": \"Axis\"}");
}
TEST(wkt_parse,
     second) {
    g("ID[\"x\",3]", "DATUM[\"a\\b\",\n    ELLIPSOID[\"b\",1,2]]");
}
"#;
    let samples = find_samples(source);
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        samples,
        [
            (
                "DATUM[\"a\\b\",\n    ELLIPSOID[\"b\",1,2]]".to_owned(),
                names(&["wkt_parse.first", "wkt_parse.second"])
            ),
            ("ID[\"y\",4]".to_owned(), names(&["-"])),
            ("{\n  \"type\": \"Axis\"}".to_owned(), names(&["-"])),
            ("ID[\"x\",3]".to_owned(), names(&["wkt_parse.second"])),
        ]
    );
}
