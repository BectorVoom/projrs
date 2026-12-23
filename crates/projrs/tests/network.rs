//! Files from a server, used through a context.
//!
//! No test connects to another computer: a client in this file plays the server.

// Upstream: PROJ/test/unit/test_network.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::float_cmp)]

mod database;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use database::database;
use projrs::{
    Backend, BackendChoice, ComputeSettings, Context, ContextBuilder, Coord, DEG_TO_RAD, Direction,
    Error, Fallback, FallbackReason, GridCacheSettings, NetworkClient, NetworkError, RemoteHandle,
    TransformError, Transformer,
};
use rusqlite::Connection;
use tempfile::TempDir;

use Direction::{Forward, Inverse};

/// The files of the server, with a version each.
#[derive(Default)]
struct Files {
    files: HashMap<String, (Vec<u8>, u32)>,
    /// Address, first byte, and size of all requests.
    requests: Vec<(String, u64, u64)>,
    /// The server gives no more bytes at once.
    largest: Option<u64>,
}

#[derive(Clone, Default)]
struct Server(Arc<Mutex<Files>>);

struct Handle {
    server: Server,
    url: String,
    headers: HashMap<&'static str, String>,
}

impl Server {
    fn put(&self, url: &str, content: Vec<u8>, version: u32) {
        let mut files = self.0.lock().unwrap();
        files.files.insert(url.to_owned(), (content, version));
    }

    /// Returns the requests since the last call.
    fn requests(&self) -> Vec<(String, u64, u64)> {
        std::mem::take(&mut self.0.lock().unwrap().requests)
    }
}

impl RemoteHandle for Handle {
    fn read_range(&mut self, offset: u64, size: u64) -> Result<Vec<u8>, NetworkError> {
        let mut files = self.server.0.lock().unwrap();
        files.requests.push((self.url.clone(), offset, size));
        let files = &*files;
        let (content, version) = files.files.get(&self.url).ok_or(NetworkError::Open {
            url: self.url.clone(),
            reason: "HTTP error 404".to_owned(),
        })?;
        let size = files.largest.map_or(size, |largest| size.min(largest));
        let end = content.len().min((offset + size) as usize);
        self.headers = HashMap::from([
            (
                "Content-Range",
                format!("bytes {offset}-{}/{}", end - 1, content.len()),
            ),
            ("ETag", version.to_string()),
        ]);
        Ok(content[offset as usize..end].to_vec())
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers.get(name).cloned()
    }
}

impl NetworkClient for Server {
    fn open(
        &self,
        url: &str,
        offset: u64,
        size: u64,
    ) -> Result<(Box<dyn RemoteHandle>, Vec<u8>), NetworkError> {
        let mut handle = Handle {
            server: self.clone(),
            url: url.to_owned(),
            headers: HashMap::new(),
        };
        let content = handle.read_range(offset, size)?;
        Ok((Box::new(handle), content))
    }
}

/// A GTX file from 10 to 12 degrees, with one value at all nodes.
fn grid(value: f32) -> Vec<u8> {
    let mut content = Vec::new();
    for number in [10.0, 10.0, 0.5, 0.000_01_f64] {
        content.extend(number.to_be_bytes());
    }
    // Large enough for several requests of a whole download.
    let (rows, columns) = (5_u32, 200_001_u32);
    content.extend(rows.to_be_bytes());
    content.extend(columns.to_be_bytes());
    for _ in 0..rows * columns {
        content.extend(value.to_be_bytes());
    }
    content
}

/// A context with a folder for downloads, which is also a search path.
struct Place {
    folder: TempDir,
    server: Server,
}

impl Place {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            server: Server::default(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join("downloads").join(name)
    }

    fn builder(&self) -> ContextBuilder {
        Context::builder()
            .search_paths(vec![self.path("")])
            .user_writable_directory(Some(self.path("")))
            .database_path(database("network"))
            .network(true)
            .network_endpoint("https://foo")
            .network_client(Arc::new(self.server.clone()))
    }

    /// Changes the database of the cache.
    fn change_database(&self, sql: &str) {
        let connection = Connection::open(self.path("projrs_cache.db")).unwrap();
        connection.execute(sql, []).unwrap();
    }
}

/// The height 0 after the shift of a grid.
fn shifted(context: &Context, grid: &str) -> Result<f64, Error> {
    let definition = format!("+proj=vgridshift +grids={grid} +multiplier=1");
    let transformer = Transformer::from_operation(context, &definition)?;
    let place = Coord::new(11.0 * DEG_TO_RAD, 11.0 * DEG_TO_RAD, 0.0, 0.0);
    Ok(transformer.transform(Forward, place)?.z)
}

// Upstream: test_network.cpp networking.basic
#[test]
fn files_are_loaded_only_if_that_is_allowed() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    place.server.put("https://bar/other.gtx", grid(8.0), 1);
    let context = place.builder().network(false).build();
    assert!(shifted(&context, "my.gtx").is_err());
    assert!(shifted(&context, "https://foo/my.gtx").is_err());
    assert!(!context.grid_record("my.gtx").unwrap().is_available);
    assert!(
        context
            .download_file("my.gtx", false, &mut |_| true)
            .is_err()
    );
    assert!(place.server.requests().is_empty());

    let context = place.builder().build();
    assert_eq!(shifted(&context, "my.gtx").unwrap(), 7.0);
    assert_eq!(shifted(&context, "https://foo/my.gtx").unwrap(), 7.0);
    assert_eq!(shifted(&context, "https://bar/other.gtx").unwrap(), 8.0);
    // Only parts of the files were loaded.
    let size: u64 = place
        .server
        .requests()
        .iter()
        .map(|(_, _, size)| size)
        .sum();
    assert!(size < grid(0.0).len() as u64);
}

// Upstream: test_network.cpp networking.curl_invalid_resource
#[test]
fn a_file_that_the_server_lacks() {
    let place = Place::new();
    let context = place.builder().build();
    let error = shifted(&context, "https://foo/nothing.gtx").unwrap_err();
    assert!(matches!(
        error,
        Error::Transform(TransformError::NetworkFailure)
    ));
    // A missing file that may be missing is no error.
    let definition = "+proj=vgridshift +grids=@https://foo/nothing.gtx";
    let transformer = Transformer::from_operation(&context, definition).unwrap();
    assert!(
        transformer
            .transform(Forward, Coord::new(0.0, 0.0, 1.0, 0.0))
            .is_ok()
    );
}

// Upstream: test_network.cpp networking.network_endpoint_api_and_not_reachable_gridshift
// Upstream: test_network.cpp networking.network_endpoint_api_and_not_reachable_xyzgridshift
// Upstream: test_network.cpp networking.network_endpoint_api_and_not_reachable_hgridshift
// Upstream: test_network.cpp networking.network_endpoint_api_and_not_reachable_vgridshift
#[test]
fn a_server_without_the_grid_is_an_error_of_the_point() {
    let folder = Place::new();
    let context = folder.builder().build();
    for (source, target, place, name) in [
        (
            "EPSG:4269",
            "EPSG:4152",
            [40.0, -80.0],
            "NAD83 to NAD83(HARN) (47)",
        ),
        (
            "EPSG:4275",
            "EPSG:4171",
            [49.0, 2.0],
            "NTF to ETRS89-FRA [RGF93 v1] (1)",
        ),
        ("EPSG:4312", "EPSG:4258", [48.0, 15.0], "MGI to ETRS89 (8)"),
        (
            "EPSG:5342",
            "EPSG:9521",
            [-40.0, -60.0],
            "POSGAR 2007 to SRVN16 height (1)",
        ),
    ] {
        let transformer = Transformer::new(&context, source, target).unwrap();
        let coord = Coord::new(place[0], place[1], 0.0, f64::INFINITY);
        for direction in [Forward, Forward, Inverse] {
            let result = transformer.transform(direction, coord);
            assert_eq!(
                result.unwrap_err(),
                TransformError::NetworkFailure,
                "{name}"
            );
            let best = transformer.best_operation(direction, coord).unwrap();
            assert_eq!(best.name(), name);
        }
    }
}

// Upstream: test_network.cpp networking.do_not_attempt_network_access_known_available_network_on
#[test]
fn searching_for_operations_loads_nothing() {
    let place = Place::new();
    let context = place.builder().build();
    let transformer = Transformer::new(&context, "EPSG:4326", "EPSG:4267").unwrap();
    assert!(transformer.operations().len() >= 10);
    assert_eq!(place.server.requests(), []);
}

// Upstream: test_network.cpp networking.pyproj_issue_1192
#[test]
fn operations_have_names_with_and_without_the_network() {
    let place = Place::new();
    for is_enabled in [true, false] {
        let context = place.builder().network(is_enabled).build();
        let transformer = Transformer::new(&context, "EPSG:4326", "EPSG:2964").unwrap();
        assert!(
            transformer
                .operations()
                .all(|operation| !operation.name().is_empty())
        );
    }
}

// Upstream: test_network.cpp networking.proj_coordoperation_get_grid_used
#[test]
fn a_record_of_a_grid_that_only_the_server_knows() {
    let place = Place::new();
    place.server.put("https://foo/unknown.gtx", grid(7.0), 1);
    let context = place.builder().build();
    for _ in 0..2 {
        let record = context.grid_record("unknown.gtx").unwrap();
        assert_eq!((record.full_name, record.is_available), (None, true));
        assert_eq!(record.url, "https://foo/unknown.gtx");
    }
    // The facts about the file do not need all of it.
    let info = context.grid_info("unknown.gtx").unwrap();
    assert_eq!((info.path, info.format), (None, "gtx"));
    assert_eq!((info.width, info.height), (200_001, 5));
}

// Upstream: test_network.cpp networking.cache_basic
// Upstream: test_network.cpp networking.proj_grid_cache_clear
#[test]
fn parts_are_kept_on_disk() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    assert_eq!(shifted(&place.builder().build(), "my.gtx").unwrap(), 7.0);
    assert!(!place.server.requests().is_empty());
    let context = place.builder().build();
    assert_eq!(shifted(&context, "my.gtx").unwrap(), 7.0);
    assert_eq!(place.server.requests(), []);

    context.clear_download_cache().unwrap();
    assert!(!place.path("projrs_cache.db").exists());
    assert_eq!(shifted(&place.builder().build(), "my.gtx").unwrap(), 7.0);
    assert!(!place.server.requests().is_empty());

    // Without the cache there is no file.
    context.clear_download_cache().unwrap();
    let cache = GridCacheSettings {
        is_enabled: false,
        ..GridCacheSettings::default()
    };
    let context = place.builder().download_cache(cache).build();
    assert_eq!(shifted(&context, "my.gtx").unwrap(), 7.0);
    assert!(!place.path("projrs_cache.db").exists());
}

// Upstream: test_network.cpp networking.cache_ttl
#[test]
fn a_new_version_replaces_the_old_parts() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    let context = place.builder().build();
    assert_eq!(shifted(&context, "my.gtx").unwrap(), 7.0);
    place.server.put("https://foo/my.gtx", grid(8.0), 2);
    // The time is not over yet.
    assert_eq!(shifted(&place.builder().build(), "my.gtx").unwrap(), 7.0);
    place.change_database("UPDATE properties SET lastChecked = 0");
    assert_eq!(shifted(&place.builder().build(), "my.gtx").unwrap(), 8.0);
}

// Upstream: test_network.cpp networking.simul_file_change_while_opened
#[test]
fn a_file_that_changes_while_it_is_used() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    let context = place.builder().build();
    let definition = "+proj=vgridshift +grids=my.gtx +multiplier=1";
    let transformer = Transformer::from_operation(&context, definition).unwrap();
    let at = |latitude: f64| {
        let coord = Coord::new(11.0 * DEG_TO_RAD, latitude * DEG_TO_RAD, 0.0, 0.0);
        transformer.transform(Forward, coord).unwrap().z
    };
    assert_eq!(at(10.2), 7.0);
    place.server.put("https://foo/my.gtx", grid(8.0), 2);
    assert_eq!(at(11.7), 8.0);
    assert_eq!(at(10.2), 8.0);
}

// Upstream: test_network.cpp networking.download_whole_files
// Upstream: test_network.cpp networking.file_api
#[test]
fn whole_files() {
    let place = Place::new();
    let content = grid(7.0);
    place.server.put("https://foo/my.gtx", content.clone(), 1);
    let context = place.builder().build();
    let offline = place.builder().network(false).build();
    assert!(!offline.grid_record("my.gtx").unwrap().is_available);
    assert!(context.is_download_needed("my.gtx", false).unwrap());
    assert!(context.grid_record("my.gtx").unwrap().full_name.is_none());

    let mut parts = Vec::new();
    let mut note = |part| {
        parts.push(part);
        true
    };
    let path = context.download_file("my.gtx", false, &mut note).unwrap();
    assert_eq!(path, place.path("my.gtx"));
    assert_eq!(std::fs::read(&path).unwrap(), content);
    // The file has almost 4 MiB.
    assert_eq!((parts.len(), parts[3]), (4, 1.0));
    assert!(parts.is_sorted());
    // The context sees the file now, and needs no server for it.
    assert_eq!(
        context.grid_record("my.gtx").unwrap().full_name,
        Some(path.clone())
    );
    let offline = place.builder().network(false).build();
    assert_eq!(shifted(&offline, "my.gtx").unwrap(), 7.0);

    // While the file is new, the server is not asked.
    place.server.requests();
    assert!(!context.is_download_needed("my.gtx", false).unwrap());
    place.change_database("UPDATE downloaded_file_properties SET lastChecked = 0");
    assert!(!context.is_download_needed("my.gtx", true).unwrap());
    assert_eq!(place.server.requests(), []);
    // Then it says that nothing has changed, and that is remembered.
    assert!(!context.is_download_needed("my.gtx", false).unwrap());
    assert_eq!(place.server.requests().len(), 1);
    assert!(!context.is_download_needed("my.gtx", false).unwrap());
    assert_eq!(place.server.requests(), []);

    // A new version is loaded, but a stopped download changes nothing.
    place.server.put("https://foo/my.gtx", grid(8.0), 2);
    place.change_database("UPDATE downloaded_file_properties SET lastChecked = 0");
    assert!(context.is_download_needed("my.gtx", false).unwrap());
    let stopped = context.download_file("my.gtx", false, &mut |part| part < 0.5);
    assert!(matches!(stopped, Err(Error::Download { .. })));
    assert_eq!(std::fs::read(&path).unwrap(), content);
    context
        .download_file("my.gtx", false, &mut |_| true)
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), grid(8.0));
    // Nothing else is left in the folder.
    let names = std::fs::read_dir(place.path("")).unwrap();
    let mut names: Vec<_> = names.map(|entry| entry.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["my.gtx", "projrs_cache.db"]);
}

#[test]
fn addresses_that_cannot_be_downloaded() {
    let place = Place::new();
    let context = place.builder().build();
    place.server.put("https://foo/a\\b", grid(7.0), 1);
    place.server.put("https://foo/C:b", grid(7.0), 1);
    for name in [
        "nothing.gtx",
        "https://foo/",
        "https://foo/..",
        "https://foo/a\\b",
        "https://foo/C:b",
        "/tmp/my.gtx",
        "../my.gtx",
    ] {
        let result = context.download_file(name, false, &mut |_| true);
        assert!(matches!(result, Err(Error::Download { .. })), "{name}");
    }
    assert!(!place.folder.path().join("my.gtx").exists());
}

#[test]
fn a_download_never_mixes_versions_or_leaves_gaps() {
    let place = Place::new();
    let context = place.builder().build();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    let mut change = |_| {
        place.server.put("https://foo/my.gtx", grid(8.0), 2);
        true
    };
    let changed = context.download_file("my.gtx", false, &mut change);
    let mut give_less = |_| {
        place.server.0.lock().unwrap().largest = Some(1000);
        true
    };
    let short = context.download_file("my.gtx", false, &mut give_less);
    for result in [changed, short] {
        assert!(matches!(result, Err(Error::Download { .. })), "{result:?}");
    }
    assert!(!place.path("my.gtx").exists());
}

// Upstream: test_network.cpp networking.network_endpoint_env_variable
#[test]
fn settings_from_the_environment() {
    let from = |variables: &[(&str, &str)]| {
        let variables: HashMap<_, _> = variables.iter().copied().collect();
        let get = |name: &str| variables.get(name).map(OsString::from);
        let builder = projrs::testing::builder_from_env(&get, None);
        builder.settings().network().clone()
    };
    let defaults = from(&[]);
    assert!(!defaults.is_enabled);
    assert_eq!(defaults.endpoint, "https://cdn.proj.org");
    assert_eq!(
        defaults.cache.time_to_live,
        Some(Duration::from_secs(86400))
    );
    let set = from(&[
        ("PROJ_NETWORK", "ON"),
        ("PROJ_NETWORK_ENDPOINT", "http://0.0.0.0/"),
        ("CURL_CA_BUNDLE", "second.pem"),
        ("PROJ_CURL_CA_BUNDLE", "first.pem"),
    ]);
    assert!(set.is_enabled);
    assert_eq!(set.endpoint, "http://0.0.0.0/");
    assert_eq!(set.ca_bundle, Some(PathBuf::from("first.pem")));
    // Empty values do not count.
    assert_eq!(
        from(&[("PROJ_NETWORK", ""), ("PROJ_NETWORK_ENDPOINT", "")]),
        defaults
    );
}

// Upstream: test_network.cpp networking.custom
// Upstream: test_network.cpp networking.getfilesize
// Upstream: test_network.cpp networking.curl_hgridshift
// Upstream: test_network.cpp networking.curl_vgridshift
// Upstream: test_network.cpp networking.curl_vgridshift_vertcon
#[test]
fn geotiff_files_from_the_server_give_the_same_as_local_ones() {
    let place = Place::new();
    let context = place.builder().build();
    let folder = projrs_test_support::data_file("tests/test_hgrid.tif").unwrap();
    let local = Context::builder()
        .search_paths(vec![folder.parent().unwrap().to_owned()])
        .database_path(database("network"))
        .network(false)
        .build();
    for (operation, name, longitude, latitude) in [
        ("hgridshift", "test_hgrid_with_subgrid.tif", -115.54, 51.17),
        ("hgridshift", "test_hgrid_tiled_separate.tif", 4.5, 52.5),
        ("vgridshift", "fr_ign_RAGTBT2016.tif", -61.5, 16.2),
        ("xyzgridshift", "subset_of_gr3df97a.tif", 4.9, 44.1),
        ("gridshift", "test_hydroid_height.tif", 2.0, 49.0),
    ] {
        let path = projrs_test_support::data_file(&format!("tests/{name}")).unwrap();
        place.server.put(
            &format!("https://foo/{name}"),
            std::fs::read(path).unwrap(),
            1,
        );
        let definition = format!("+proj={operation} +grids={name} +ellps=GRS80");
        let mut coord = Coord::new(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD, 0.0, 0.0);
        if operation == "xyzgridshift" {
            coord = Coord::new(4_581_000.0, 393_000.0, 4_409_000.0, 0.0);
        }
        let shift = |context: &Context| {
            let transformer = Transformer::from_operation(context, &definition).unwrap();
            transformer.transform(Forward, coord).unwrap()
        };
        let expected = shift(&local);
        assert_ne!(expected, coord, "{name}");
        assert_eq!(shift(&context), expected, "{name}");
        assert!(!place.server.requests().is_empty(), "{name}");
    }
}

#[test]
fn settings_of_the_cache() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    let file = place.folder.path().join("own/cache.db");
    let builder = |max_bytes, seconds| {
        place.builder().download_cache(GridCacheSettings {
            is_enabled: true,
            file: Some(file.clone()),
            max_bytes,
            time_to_live: Some(Duration::from_secs(seconds)),
        })
    };
    assert_eq!(
        shifted(&builder(Some(2 * 16384), 3600).build(), "my.gtx").unwrap(),
        7.0
    );
    assert!(!place.path("projrs_cache.db").exists());
    let count = || {
        let connection = Connection::open(&file).unwrap();
        let sql = "SELECT count(*) FROM chunk_data";
        connection
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count(), 2);
    assert_eq!(
        shifted(&builder(None, 3600).build(), "my.gtx").unwrap(),
        7.0
    );
    // Ten minutes ago is too long for the second context only.
    let connection = Connection::open(&file).unwrap();
    let sql = "UPDATE properties SET lastChecked = lastChecked - 600";
    connection.execute(sql, []).unwrap();
    drop(connection);
    place.server.put("https://foo/my.gtx", grid(8.0), 2);
    assert_eq!(
        shifted(&builder(None, 3600).build(), "my.gtx").unwrap(),
        7.0
    );
    assert_eq!(shifted(&builder(None, 60).build(), "my.gtx").unwrap(), 8.0);
}

#[cfg(feature = "network")]
#[test]
fn a_wrong_ca_bundle_is_an_error() {
    let place = Place::new();
    let missing = place.folder.path().join("missing.pem");
    let context = Context::builder()
        .user_writable_directory(Some(place.path("")))
        .database_path(database("network"))
        .network(true)
        .ca_bundle(Some(missing))
        .build();
    // Without the bundle, no server is asked.
    let result = context.download_file("https://127.0.0.1:1/my.gtx", false, &mut |_| true);
    let Err(Error::Download { problem, .. }) = result else {
        panic!("{result:?}");
    };
    assert!(problem.contains("missing.pem"), "{problem}");
}

/// A GPU needs all values of a grid, but a batch must not load a whole remote file.
#[test]
fn remote_grids_stay_on_the_cpu() {
    let place = Place::new();
    place.server.put("https://foo/my.gtx", grid(7.0), 1);
    let settings = ComputeSettings {
        backend: BackendChoice::Named(Backend::Wgpu),
        fallback: Some(Fallback::Cpu),
        ..ComputeSettings::default()
    };
    let context = place.builder().compute(settings).build();
    for name in ["https://foo/my.gtx", "my.gtx"] {
        let definition = format!("+proj=vgridshift +grids={name} +multiplier=1");
        let transformer = Transformer::from_operation(&context, &definition).unwrap();
        let mut points = [Coord::new(11.0 * DEG_TO_RAD, 11.0 * DEG_TO_RAD, 0.0, 0.0)];
        let expected = transformer.transform(Forward, points[0]).unwrap();
        let report = transformer.transform_batch(Forward, &mut points);
        let report = report.unwrap();
        assert_eq!(
            (report.backend, points[0]),
            (Backend::Cpu, expected),
            "{name}"
        );
        // Without a GPU in the library, nobody asks for the grids.
        if cfg!(any(feature = "vulkan", feature = "cuda", feature = "rocm")) {
            let reason = report.fallback;
            assert!(
                matches!(reason, Some(FallbackReason::Grids { .. })),
                "{name}: {reason:?}"
            );
        }
    }
}
