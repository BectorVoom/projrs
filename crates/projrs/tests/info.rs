// Upstream: PROJ/test/unit/gie_self_tests.cpp

//! The version, and facts about init files.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use projrs::{Context, PROJ_VERSION};

#[test]
fn the_version_is_the_one_of_upstream() {
    let context = Context::builder()
        .database_path(database::database("info").clone())
        .build();
    let version = context.database_info("PROJ.VERSION").unwrap();
    assert_eq!(version.as_deref(), Some(PROJ_VERSION));
}

// Upstream: gie_self_tests.cpp gie.info_functions
#[test]
fn facts_about_init_files() {
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("init_info");
    std::fs::create_dir_all(&folder).unwrap();
    let metadata = "<metadata> +version=1.2 +origin=\"My office\" +lastupdate=2024-05-06 <>\n";
    std::fs::write(folder.join("mine"), metadata).unwrap();
    std::fs::write(folder.join("plain"), "<1> +proj=merc <>\n").unwrap();
    let context = Context::builder()
        .database_path(database::database("info").clone())
        .search_paths(vec![folder])
        .build();

    assert_eq!(context.init_info("unknowninit").unwrap(), None);
    for (name, origin) in [("epsg", "EPSG"), ("EPSG", "EPSG"), ("IGNF", "IGNF")] {
        let info = context.init_info(name).unwrap().unwrap();
        assert_eq!(info.origin.as_deref(), Some(origin));
        assert!(
            info.version.is_some() && info.last_update.is_some(),
            "{info:?}"
        );
    }
    let info = context.init_info("mine").unwrap().unwrap();
    assert_eq!(info.origin.as_deref(), Some("My office"));
    assert_eq!(info.version.as_deref(), Some("1.2"));
    assert_eq!(info.last_update.as_deref(), Some("2024-05-06"));
    let info = context.init_info("plain").unwrap().unwrap();
    assert_eq!(
        (info.origin, info.version, info.last_update),
        (None, None, None)
    );
}
