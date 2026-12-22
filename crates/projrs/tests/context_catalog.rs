//! A `Context` opens the catalog and gives objects and searches from it.

#![cfg(feature = "sqlite")]
#![allow(clippy::panic, clippy::unwrap_used)]

mod database;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use database::database;
use projrs::{Context, Error};
use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::crs::Crs;
use projrs_core::parse_error::ParseErrorKind;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::user_input::{UserInputError, UserObject};
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::row::RowSource;

/// A folder that holds only the compact catalog.
fn compact_folder() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = database("context-catalog").with_file_name("compact");
        let lock =
            std::fs::File::create(database("context-catalog").with_file_name("lock")).unwrap();
        lock.lock().unwrap();
        if !folder.exists() {
            let temporary = database("context-catalog").with_file_name("compact.part");
            std::fs::create_dir_all(&temporary).unwrap();
            std::fs::copy(
                database("context-catalog").with_file_name("projrs.catalog"),
                temporary.join("projrs.catalog"),
            )
            .unwrap();
            std::fs::rename(temporary, &folder).unwrap();
        }
        folder
    })
}

fn sqlite_context() -> Context {
    Context::builder()
        .database_path(database("context-catalog").clone())
        .build()
}

fn compact_context() -> Context {
    Context::builder()
        .search_paths(vec![compact_folder().to_owned()])
        .build()
}

fn contexts() -> [Context; 2] {
    [sqlite_context(), compact_context()]
}

fn code(authority: &str, code: &str) -> AuthorityCode {
    AuthorityCode::new(authority, code)
}

#[test]
fn compact_context_uses_the_compact_file() {
    let path = compact_context().database_path().unwrap().unwrap();
    assert_eq!(path, compact_folder().join("projrs.catalog"));
    let found = compact_context().rows().unwrap();
    let catalog = ObjectCatalog::new(found);
    assert!(catalog.crs(&code("EPSG", "4326")).is_ok());
}

#[test]
fn catalog_reads_crss() {
    for context in contexts() {
        let catalog = context.catalog().unwrap();
        let Crs::Geodetic(crs) = catalog.crs(&code("EPSG", "4326")).unwrap() else {
            unreachable!("EPSG:4326 is geodetic");
        };
        assert_eq!(crs.properties().name(), "WGS 84");
        let Crs::Projected(crs) = catalog.crs(&code("EPSG", "32632")).unwrap() else {
            unreachable!("EPSG:32632 is projected");
        };
        assert_eq!(crs.properties().name(), "WGS 84 / UTM zone 32N");
    }
}

#[test]
fn catalog_reports_a_missing_code() {
    for context in contexts() {
        let catalog = context.catalog().unwrap();
        assert!(catalog.crs(&code("EPSG", "1")).is_err());
    }
}

#[test]
fn rows_work_with_a_catalog_of_their_own() {
    for context in contexts() {
        let rows: Arc<dyn RowSource> = context.rows().unwrap();
        let catalog = ObjectCatalog::new(rows);
        let Crs::Projected(crs) = catalog.crs(&code("EPSG", "32632")).unwrap() else {
            unreachable!("EPSG:32632 is projected");
        };
        assert_eq!(crs.properties().name(), "WGS 84 / UTM zone 32N");
    }
}

#[test]
fn catalog_searches_the_same_rows() {
    for context in contexts() {
        let catalog = context.catalog().unwrap();
        let version = catalog.search("").metadata("EPSG.VERSION").unwrap();
        assert!(version.is_some_and(|version| version.starts_with('v')));
    }
}

/// The same two contexts with the PROJ4 init rules set.
fn contexts_with_rules(rules: bool) -> [Context; 2] {
    let builder = || Context::builder().use_proj4_init_rules(Some(rules));
    [
        builder()
            .database_path(database("context-catalog").clone())
            .build(),
        builder()
            .search_paths(vec![compact_folder().to_owned()])
            .build(),
    ]
}

fn has_rules(context: &Context) -> bool {
    context.settings().resolve_proj4_init_rules(false)
}

fn read_crs(context: &Context, text: &str) -> Crs {
    context.read_proj_string(text).unwrap().value
}

fn proj_5(crs: &Crs) -> String {
    crs.to_proj_string(&ProjStringOptions::new()).unwrap()
}

// Upstream: test_c_api.cpp CApi.use_proj4_init_rules
#[test]
fn proj4_init_rules_allow_init_codes() {
    for context in contexts_with_rules(true) {
        assert!(has_rules(&context));

        let Crs::Projected(crs) = read_crs(&context, "+init=epsg:28992 +over") else {
            unreachable!("EPSG:28992 is projected");
        };
        let datum = crs.base().datum().as_datum().unwrap();
        assert_eq!(datum.properties().name(), "Amersfoort");
        assert_eq!(
            proj_5(&crs.into()),
            "+proj=sterea +lat_0=52.1561605555556 \
             +lon_0=5.38763888888889 +k=0.9999079 +x_0=155000 \
             +y_0=463000 +ellps=bessel +units=m +over \
             +no_defs +type=crs"
        );

        assert_eq!(
            proj_5(&read_crs(&context, "+init=epsg:3857 +over")),
            "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 \
             +y_0=0 +k=1 +units=m +nadgrids=@null +over +wktext \
             +no_defs +type=crs"
        );
    }
    for context in contexts_with_rules(false) {
        assert!(!has_rules(&context));
        let error = context.read_proj_string("+init=epsg:4326").unwrap_err();
        assert!(
            matches!(&error, Error::Parse(error)
                if error.kind() == ParseErrorKind::InitRulesDisabled),
            "{error}"
        );
    }
}

// Upstream: test_c_api.cpp CApi.use_proj4_init_rules_from_global_context
// Partial: there is no global context, so a new context cannot take the rules
// from one. Upstream has 2 expectations. They are checked on the builder.
#[test]
fn a_context_keeps_the_rules_of_its_builder() {
    let context = |rules| Context::builder().use_proj4_init_rules(Some(rules)).build();
    assert!(has_rules(&context(true)));
    assert!(!has_rules(&context(false)));
}

#[test]
fn a_string_without_init_needs_no_catalog() {
    let context = Context::builder().build();
    let crs = read_crs(&context, "+proj=longlat +datum=WGS84 +type=crs");
    assert!(matches!(crs, Crs::Geodetic(_)));
    let error = context.read_proj_string("+proj=nothing +type=crs");
    assert!(matches!(error, Err(Error::Parse(_))));

    // Upstream says here that no database was given. With `embedded-db`, there
    // always is one.
    let context = Context::builder().use_proj4_init_rules(Some(true)).build();
    if cfg!(feature = "embedded-db") {
        assert!(context.read_proj_string("+init=epsg:4326").is_ok());
        return;
    }
    let error = context.read_proj_string("+init=epsg:4326").unwrap_err();
    assert!(
        matches!(&error, Error::Parse(error)
            if error.kind() == ParseErrorKind::NeedsCatalogOrOperation),
        "{error}"
    );
}

#[test]
fn a_broken_catalog_is_an_error_for_init_codes() {
    let missing = database("context-catalog").with_file_name("missing.db");
    let context = Context::builder()
        .database_path(missing)
        .use_proj4_init_rules(Some(true))
        .build();
    let error = context.read_proj_string("+init=epsg:4326").unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error}");
}

// Upstream: test_c_api.cpp CApi.proj_context_set_sqlite3_vfs_name
#[test]
fn an_unknown_vfs_fails_and_the_default_one_works() {
    let builder = || Context::builder().database_path(database("context-catalog").clone());
    let context = builder().sqlite_vfs("dummy_vfs_name").build();
    assert!(context.catalog().is_err());
    let catalog = builder().build().catalog().unwrap();
    assert!(catalog.crs(&code("EPSG", "4326")).is_ok());
}

// Upstream: test_c_api.cpp CApi.proj_context_set_database_path_null
#[test]
fn a_context_without_auxiliary_databases_reads_a_crs() {
    for context in contexts() {
        let catalog = context.catalog().unwrap();
        assert!(catalog.crs(&code("EPSG", "4326")).is_ok());
    }
}

// Upstream: test_c_api.cpp CApi.proj_context_set_database_path_error_1
// Upstream: test_c_api.cpp CApi.proj_context_set_database_path_error_2
// A context cannot change. A wrong path gives an error at the first lookup,
// and another context still reads the database.
#[test]
fn a_wrong_database_path_is_an_error() {
    let missing = PathBuf::from("i_do_not_exist.db");
    let context = Context::builder().database_path(missing.clone()).build();
    assert!(context.catalog().is_err());
    let context = Context::builder()
        .database_path(database("context-catalog").clone())
        .auxiliary_database_paths(vec![missing])
        .build();
    assert!(context.catalog().is_err());
    let catalog = sqlite_context().catalog().unwrap();
    assert!(catalog.crs(&code("EPSG", "4326")).is_ok());
}

// Upstream: test_c_api.cpp CApi.concurrent_context
// `proj_create` with an authority code is a catalog lookup here.
#[test]
fn contexts_work_on_several_threads() {
    let _ = (database("context-catalog"), compact_folder());
    let threads: Vec<_> = (0..4)
        .map(|thread| {
            std::thread::spawn(move || {
                for number in 0..60 {
                    let context = if thread % 2 == 0 {
                        sqlite_context()
                    } else {
                        compact_context()
                    };
                    let catalog = context.catalog().unwrap();
                    assert!(catalog.crs(&code("EPSG", "4326")).is_ok());
                    let utm = (32600 + number).to_string();
                    assert!(catalog.crs(&code("EPSG", &utm)).is_ok(), "{utm}");
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

#[test]
fn user_input_reads_codes_and_names() {
    for context in contexts() {
        for text in ["EPSG:4326", "WGS 84", "urn:ogc:def:crs:EPSG::4326"] {
            let object = context.create_from_user_input(text).unwrap();
            let UserObject::Crs(crs) = object else {
                panic!("{text}: not a CRS");
            };
            assert_eq!(crs.properties().name(), "WGS 84");
        }
        assert!(matches!(
            context.create_from_user_input("no such thing"),
            Err(Error::UserInput(UserInputError::Unrecognized))
        ));
    }
}

#[test]
fn operations_expand_init_names() {
    use projrs::{Operation, ProjOperation};

    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("own"),
        "# Comment\n<utm32> +proj=utm +zone=32\n  +ellps=GRS80 <>\n",
    )
    .unwrap();
    let context = |use_rules| {
        Context::builder()
            .database_path(database("context-catalog").clone())
            .search_paths(vec![folder.path().to_owned()])
            .use_proj4_init_rules(Some(use_rules))
            .build()
    };
    let point = projrs::Coord::from_xy(12_f64.to_radians(), 55_f64.to_radians());
    let run = |context: &Context, definition: &str| {
        ProjOperation::with_resources(definition, context)
            .map(|operation| operation.forward(point).unwrap())
    };
    let expected = ProjOperation::new("+proj=utm +zone=32 +ellps=GRS80");
    let expected = expected.unwrap().forward(point).unwrap();

    let without_rules = context(false);
    assert_eq!(run(&without_rules, "+init=own:utm32").unwrap(), expected);
    assert!(run(&without_rules, "+init=own:other").is_err());
    assert!(run(&without_rules, "+init=missing:utm32").is_err());
    // Codes of the catalog need the rules of PROJ 4.
    assert!(run(&without_rules, "+init=epsg:25832").is_err());
    let with_rules = context(true);
    assert_eq!(run(&with_rules, "+init=epsg:25832").unwrap(), expected);
    assert!(run(&with_rules, "+init=epsg:0").is_err());
    // Upstream only knows this name in small letters.
    assert!(run(&with_rules, "+init=EPSG:25832").is_err());
}
