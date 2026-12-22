//! `+init=` with init files in the search paths.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::path::PathBuf;

use projrs_core::parse_error::ParseErrorKind;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::settings::Settings;

const FILE: &str = "# A comment
<metadata> +version=1 <>
<4326> +proj=longlat +datum=WGS84 +no_defs <>
# UTM
<utm> +proj=utm  +zone = 31 # zone
    ; +ellps=GRS80
    <>
<open> +proj=utm +zone=32 +ellps=GRS80
<nested> +init=epsg:4326 <>
<empty><>
";

/// Settings that find `FILE` under the names `epsg` and `other`.
fn folder(test: &str, rules: bool) -> Settings {
    // One folder for each test, because tests run at the same time.
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("init-files")
        .join(test);
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["epsg", "other"] {
        std::fs::write(folder.join(name), FILE).unwrap();
    }
    let mut settings = Settings::default();
    settings.set_search_paths(vec![PathBuf::from("/nowhere"), folder]);
    settings.set_use_proj4_init_rules(Some(rules));
    settings
}

fn check(settings: &Settings, text: &str, same_as: &str) {
    let reader = ProjStringReader::new().with_settings(settings);
    let expected = ProjStringReader::new().read(same_as).unwrap();
    assert_eq!(reader.read(text).unwrap(), expected, "{text}");
}

fn error(settings: &Settings, text: &str) -> ParseErrorKind {
    let reader = ProjStringReader::new().with_settings(settings);
    reader.read(text).unwrap_err().kind()
}

#[test]
fn an_init_file_comes_before_the_catalog() {
    let settings = folder("an_init_file_comes_before_the_catalog", true);
    check(
        &settings,
        "+init=epsg:4326 +type=crs",
        "+proj=longlat +datum=WGS84 +no_defs +type=crs",
    );
    // As upstream, the definition of a file needs `+type=crs`.
    assert_eq!(
        error(&settings, "+init=epsg:4326"),
        ParseErrorKind::NeedsCatalogOrOperation
    );
}

#[test]
fn sections_are_read_to_the_next_mark() {
    let settings = folder("sections_are_read_to_the_next_mark", false);
    check(
        &settings,
        "+init=other:utm +type=crs",
        "+proj=utm +zone=31 +ellps=GRS80 +type=crs",
    );
    check(
        &settings,
        "+title=my grid +init=other:open +type=crs",
        "title=\"my grid\" +proj=utm +zone=32 +ellps=GRS80 +type=crs",
    );
    // The definition comes first, so it wins over the string.
    check(
        &settings,
        "+init=other:utm +zone=40 +type=crs",
        "+proj=utm +zone=31 +ellps=GRS80 +type=crs",
    );
}

#[test]
fn codes_in_a_file_still_need_the_rules() {
    let settings = folder("codes_in_a_file_still_need_the_rules", false);
    assert_eq!(
        error(&settings, "+init=epsg:4326 +type=crs"),
        ParseErrorKind::InitRulesDisabled
    );
}

#[test]
fn definitions_that_cannot_be_expanded_are_errors() {
    let settings = folder("definitions_that_cannot_be_expanded_are_errors", true);
    for text in [
        "+init=other:none +type=crs",
        "+init=other:empty +type=crs",
        "+init=none:4326 +type=crs",
        "+init=other +type=crs",
    ] {
        assert_eq!(
            error(&settings, text),
            ParseErrorKind::CannotExpandInit,
            "{text}"
        );
    }
    assert_eq!(
        error(&settings, "+init=other:nested +type=crs"),
        ParseErrorKind::NeedsCatalogOrOperation
    );
}

#[test]
fn a_reader_without_rules_refuses_codes() {
    for text in ["+init=epsg:4326", "+init=ignf:LAMB93 +type=crs"] {
        assert_eq!(
            error(&Settings::default(), text),
            ParseErrorKind::InitRulesDisabled
        );
    }
    let mut settings = Settings::default();
    settings.set_use_proj4_init_rules(Some(true));
    // Upstream says here that no database was given.
    assert_eq!(
        error(&settings, "+init=epsg:4326"),
        ParseErrorKind::NeedsCatalogOrOperation
    );
}
