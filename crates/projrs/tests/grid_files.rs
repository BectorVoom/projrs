//! Finding and using grid files through a context.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod database;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use database::database;
use projrs::{Context, ContextBuilder, Coord, DEG_TO_RAD, Direction, GridExtent, Transformer};
use projrs_core::network_settings::NetworkSettings;
use rusqlite::Connection;
use tempfile::TempDir;

/// A context that finds the grids of upstream's tests.
fn builder() -> ContextBuilder {
    Context::builder()
        .file_finder(Arc::new(|name: &str| projrs_test_support::data_file(name)))
        .database_path(database("grid_files"))
}

/// A small GTX file with the value 7 at all nodes, from 10 to 12 degrees.
fn write_grid(path: &Path) {
    let mut content = Vec::new();
    for number in [10.0, 10.0, 1.0, 1.0_f64] {
        content.extend(number.to_be_bytes());
    }
    content.extend([0, 0, 0, 3, 0, 0, 0, 3]);
    for _ in 0..9 {
        content.extend(7.0_f32.to_be_bytes());
    }
    std::fs::write(path, content).unwrap();
}

/// The height 0 after the shift of a grid.
fn shifted(context: &Context, grid: &str) -> Result<f64, projrs::Error> {
    let definition = format!("+proj=vgridshift +grids={grid} +multiplier=1");
    let transformer = Transformer::from_operation(context, &definition)?;
    let place = Coord::new(11.0 * DEG_TO_RAD, 11.0 * DEG_TO_RAD, 0.0, 0.0);
    Ok(transformer.transform(Direction::Forward, place)?.z)
}

// Upstream: test_c_api.cpp CApi.proj_coordoperation_get_grid_used
// Upstream: test_operation.cpp operation.transformation_height_to_PROJ_string
#[test]
fn a_record_has_the_address_on_the_server_of_the_settings() {
    let context = builder().network_endpoint("https://example.com").build();
    let record = context.grid_record("ca_nrc_ntv1_can.tif").unwrap();
    assert_eq!(record.package_name, "");
    assert_eq!(record.url, "https://example.com/ca_nrc_ntv1_can.tif");
    assert!(record.direct_download && record.open_license);

    let record = builder()
        .build()
        .grid_record("us_nga_egm08_25.tif")
        .unwrap();
    assert_eq!(record.package_name, "");
    assert_eq!(record.url, "https://cdn.proj.org/us_nga_egm08_25.tif");
    assert!(record.direct_download && record.open_license);
    assert_eq!((record.is_available, record.full_name), (false, None));
}

// Upstream: test_c_api.cpp CApi.proj_coordoperation_get_grid_used_fullname_caching
#[test]
fn a_record_has_the_path_each_time() {
    let context = builder().build();
    for _ in 0..2 {
        let record = context.grid_record("tests/test_vgrid_int16.tif").unwrap();
        assert!(record.is_available);
        let path = record.full_name.unwrap();
        assert!(path.ends_with("tests/test_vgrid_int16.tif"));
    }
}

/// A context with one row about a grid, and the folder with its files.
fn with_alternative(new_name: &str, old_name: &str) -> (TempDir, Context) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("own.db");
    std::fs::copy(database("grid_files"), &path).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO grid_alternatives(original_grid_name, proj_grid_name, \
             old_proj_grid_name, proj_grid_format, proj_method, inverse_direction, \
             package_name, url, direct_download, open_license, directory) VALUES ( \
             'NOT-YET-IN-GRID-TRANSFORMATION-original', ?1, ?2, 'NTv2', 'hgridshift', 0, \
             NULL, 'url', 1, 1, NULL)",
            [new_name, old_name],
        )
        .unwrap();
    let context = Context::builder()
        .search_paths(vec![folder.path().to_owned()])
        .database_path(path)
        .build();
    (folder, context)
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.lookForGridInfo
#[test]
fn a_record_of_a_grid_that_is_not_here() {
    let (_folder, context) = with_alternative("PROJ_fake_grid", "old_PROJ_fake_grid");
    let record = context.grid_record("PROJ_fake_grid").unwrap();
    assert_eq!((record.full_name, record.is_available), (None, false));
    assert_eq!(
        (record.package_name.as_str(), record.url.as_str()),
        ("", "url")
    );
    assert!(record.direct_download && record.open_license);
}

// Upstream: test_factory.cpp FactoryWithTmpDatabase.lookForGridInfo_from_old_name_with_new_grid_available
#[test]
fn a_grid_is_found_under_its_other_name() {
    let (folder, context) = with_alternative("new_name.tif", "old_name.gtx");
    let path = folder.path().join("new_name.tif");
    write_grid(&path);
    let record = context.grid_record("old_name.gtx").unwrap();
    assert_eq!((record.full_name, record.is_available), (Some(path), true));
    let (folder, context) = with_alternative("new_name.tif", "old_name.gtx");
    write_grid(&folder.path().join("old_name.gtx"));
    assert_eq!(shifted(&context, "new_name.tif").unwrap(), 7.0);
}

#[test]
fn a_missing_grid_is_an_error() {
    let context = builder().build();
    assert!(shifted(&context, "nowhere.gtx").is_err());
    assert!(shifted(&context, "https://example.com/nowhere.gtx").is_err());
    assert!(!context.grid_record("nowhere.gtx").unwrap().is_available);
    assert!(context.grid_info("nowhere.gtx").is_err());
}

#[cfg(feature = "mmap")]
#[test]
fn mapped_files_give_the_same_values() {
    let folder = tempfile::tempdir().unwrap();
    write_grid(&folder.path().join("seven.gtx"));
    // An empty file cannot be a grid, however it is read.
    std::fs::write(folder.path().join("empty.gtx"), []).unwrap();
    for is_mapped in [false, true] {
        let context = Context::builder()
            .search_paths(vec![folder.path().to_owned()])
            .mmap_grids(is_mapped)
            .build();
        assert_eq!(shifted(&context, "seven.gtx").unwrap(), 7.0);
        assert!(shifted(&context, "empty.gtx").is_err());
    }
}

// Upstream: PROJ/src/info.cpp proj_grid_info
#[test]
fn facts_about_a_grid_file() {
    let context = builder().build();
    let heights = context.grid_info("egm96_15.gtx").unwrap();
    assert_eq!(heights.format, "gtx");
    let shifts = context.grid_info("conus").unwrap();
    assert_eq!(shifts.format, "ctable2");
    assert_eq!((shifts.width, shifts.height), (273, 121));
    assert!(shifts.path.unwrap().ends_with("tests/conus"));
    let null = context.grid_info("null").unwrap();
    assert_eq!((null.path, null.format), (None, "null"));
    assert_eq!(null.extent, GridExtent::world());
}

/// The settings after reading a `proj.ini` with this content.
fn read_ini(content: &str) -> NetworkSettings {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("proj.ini"), content).unwrap();
    let builder = Context::builder().search_paths(vec![folder.path().to_owned()]);
    builder.read_ini_file().settings().network().clone()
}

// Upstream: PROJ/src/filemanager.cpp pj_load_ini
#[test]
fn settings_from_the_ini_file() {
    let defaults = NetworkSettings::default();
    assert_eq!(read_ini(""), defaults);
    assert_eq!(read_ini("[general]\n; network = on\n"), defaults);

    let read = read_ini(
        "[general]\nnetwork = YES\ncdn_endpoint = https://example.com\n\
         cache_enabled = off\ncache_size_MB = 7\ncache_ttl_sec = 60\n\
         ca_bundle_path = /tmp/ca.pem\n",
    );
    assert!(read.is_enabled);
    assert_eq!(read.endpoint, "https://example.com");
    assert_eq!(read.ca_bundle, Some(PathBuf::from("/tmp/ca.pem")));
    assert!(!read.cache.is_enabled);
    assert_eq!(read.cache.max_bytes, Some(7 * 1024 * 1024));

    // A size of 0 or less means no limit.
    assert_eq!(read_ini("cache_size_MB = 0\n").cache.max_bytes, None);
}
