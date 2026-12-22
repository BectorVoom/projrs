//! PROJ strings with `+init=epsg:` and `+init=IGNF:`, with both row sources.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::Crs;
use projrs_core::object::Criterion;
use projrs_core::parse_error::ParseErrorKind;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::settings::Settings;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

use proj_db::catalogs;

fn rules() -> Settings {
    let mut settings = Settings::default();
    settings.set_use_proj4_init_rules(Some(true));
    settings
}

fn read(catalog: &dyn Catalog, text: &str) -> Crs {
    let settings = rules();
    let reader = ProjStringReader::new()
        .with_settings(&settings)
        .with_catalog(catalog);
    reader.read(text).unwrap().value
}

fn error(catalog: &dyn Catalog, text: &str) -> ParseErrorKind {
    let settings = rules();
    let reader = ProjStringReader::new()
        .with_settings(&settings)
        .with_catalog(catalog);
    reader.read(text).unwrap_err().kind()
}

fn proj(crs: &Crs) -> String {
    crs.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn has_axes(crs: &Crs, expected: &CoordinateSystem) -> bool {
    crs.coordinate_system()
        .is_some_and(|system| system.is_equivalent_to(expected, Criterion::Equivalent))
}

// Upstream: test_io.cpp io.projparse_init
// Partial: the two operations, `+init=ITRF2000:ITRF2005` and the pipeline,
// need coordinate operations (Phase 2). Upstream has 14 expectations in 7
// blocks, and these two blocks have 4 of them.
#[test]
fn init_codes_are_read_with_the_axis_order_of_proj4() {
    let degree = CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE);
    let metre = CoordinateSystem::easting_northing(UnitOfMeasure::METRE);
    for catalog in catalogs() {
        let without_rules = ProjStringReader::new().with_catalog(&catalog);
        assert_eq!(
            without_rules
                .read("init=epsg:4326 +type=crs")
                .unwrap_err()
                .kind(),
            ParseErrorKind::InitRulesDisabled
        );

        let crs = read(&catalog, "init=epsg:4326");
        assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        assert!(has_axes(&crs, &degree));

        let crs = read(&catalog, "+init=epsg:4326 +no_defs +type=crs +wktext");
        assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        let wkt = crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2015)).unwrap();
        assert!(wkt.starts_with("GEODCRS[\"WGS 84\""), "{wkt}");

        let crs = read(&catalog, "init=epsg:3040 +type=crs");
        assert!(matches!(crs, Crs::Projected(_)));
        assert!(has_axes(&crs, &metre));

        let crs = read(&catalog, "+title=mytitle +init=epsg:4326 +over");
        assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        assert_eq!(crs.properties().name(), "mytitle");
        assert_eq!(
            proj(&crs),
            "+proj=longlat +datum=WGS84 +over +no_defs +type=crs"
        );
    }
}

#[test]
fn a_plain_code_keeps_only_the_name_and_the_area() {
    for catalog in catalogs() {
        let stored = catalog.crs(&AuthorityCode::new("EPSG", "4326")).unwrap();
        for text in ["+init=epsg:4326", "+init=EPSG:4326"] {
            let crs = read(&catalog, text);
            assert_eq!(crs.properties().name(), "WGS 84");
            assert!(crs.properties().identifiers().is_empty());
            let [domain] = crs.domains() else {
                panic!("{:?}", crs.domains());
            };
            assert_eq!(domain.scope(), None);
            assert_eq!(
                domain.domain_of_validity(),
                stored.domains()[0].domain_of_validity()
            );
        }

        let crs = read(&catalog, "+init=epsg:4979");
        assert!(has_axes(
            &crs,
            &CoordinateSystem::longitude_latitude_height(
                UnitOfMeasure::DEGREE,
                UnitOfMeasure::METRE
            )
        ));

        let crs = read(&catalog, "+init=IGNF:LAMB93");
        assert!(matches!(crs, Crs::Projected(_)));
        assert!(has_axes(
            &crs,
            &CoordinateSystem::easting_northing(UnitOfMeasure::METRE)
        ));
    }
}

#[test]
fn other_kinds_stay_as_they_are() {
    for catalog in catalogs() {
        // Geocentric, vertical, compound, and south oriented.
        for code in ["4978", "5703", "7405", "22275"] {
            let stored = catalog.crs(&AuthorityCode::new("EPSG", code)).unwrap();
            let crs = read(&catalog, &format!("+title=other +init=epsg:{code} +over"));
            assert_eq!(crs, stored, "{code}");
        }
        let crs = read(&catalog, "+init=epsg:102100");
        let stored = catalog.crs(&AuthorityCode::new("ESRI", "102100")).unwrap();
        assert_eq!(crs.properties().name(), stored.properties().name());
    }
}

#[test]
fn further_parameters_replace_those_of_the_code() {
    for catalog in catalogs() {
        let crs = read(&catalog, "+init=epsg:32631 +zone=32 +type=crs");
        assert_eq!(
            proj(&crs),
            "+proj=utm +zone=32 +datum=WGS84 +units=m +no_defs +type=crs"
        );
        let crs = read(&catalog, "+title=a b +init=epsg:4326 +ellps=GRS80");
        assert_eq!(crs.properties().name(), "a b");
    }
}

#[test]
fn a_type_other_than_crs_asks_for_an_operation() {
    for catalog in catalogs() {
        assert_eq!(
            error(&catalog, "+init=epsg:4326 +type=other"),
            ParseErrorKind::NeedsCatalogOrOperation
        );
    }
}

#[test]
fn codes_that_are_not_there_are_errors() {
    for catalog in catalogs() {
        for text in [
            "+init=epsg:1",
            "+init=epsg:",
            "+init=epsg:4326:1",
            "+init=IGNF:nothing",
        ] {
            assert_eq!(
                error(&catalog, text),
                ParseErrorKind::InitCodeNotFound,
                "{text}"
            );
        }
        // Without a file, other names have nothing to expand.
        for text in ["+init=ESRI:102100", "+init=ITRF2000:ITRF2005", "+init=x"] {
            assert_eq!(
                error(&catalog, text),
                ParseErrorKind::CannotExpandInit,
                "{text}"
            );
        }
        for text in [
            "+init=epsg:4326 +inv",
            "proj=pipeline step init=epsg:4326 step proj=longlat ellps=WGS84",
        ] {
            assert_eq!(
                error(&catalog, text),
                ParseErrorKind::NeedsCatalogOrOperation,
                "{text}"
            );
        }
    }
}

#[test]
fn a_broken_row_is_an_error() {
    let changed = proj_db::changed(
        "UPDATE geodetic_crs SET datum_code = 'none' \
         WHERE auth_name = 'EPSG' AND code = '4326'",
    );
    for catalog in changed {
        assert_eq!(
            error(&catalog, "+init=epsg:4326"),
            ParseErrorKind::CatalogFailed
        );
    }
}
