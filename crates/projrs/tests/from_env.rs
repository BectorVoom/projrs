//! Tests for building a context from made-up environment variables.
//!
//! The rules follow `PROJ/src/filemanager.cpp` and `PROJ/src/ctx.cpp`. The
//! real environment is never touched: every test passes its own values.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use projrs::testing::builder_from_env;
use projrs_core::settings::Settings;
use tempfile::TempDir;

/// Made-up variables: `get` reads from this map, never the real environment.
fn vars(entries: &[(&str, &str)]) -> HashMap<OsString, OsString> {
    entries
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

fn get(map: &HashMap<OsString, OsString>) -> impl Fn(&str) -> Option<OsString> + '_ {
    move |name| map.get(OsStr::new(name)).cloned()
}

fn place() -> TempDir {
    TempDir::new().unwrap()
}

/// The writable folder of a builder, as an absolute path.
fn with_writable(map: &mut HashMap<OsString, OsString>) -> TempDir {
    let writable = place();
    map.insert(
        OsString::from("PROJ_USER_WRITABLE_DIRECTORY"),
        writable.path().as_os_str().to_owned(),
    );
    writable
}

// `PROJ_DATA` is used when set; `PROJ_LIB` is ignored (filemanager.cpp
// 1112-1125).
#[test]
fn proj_data_is_used_and_proj_lib_ignored() {
    let data = place();
    let legacy = place();
    let mut map = vars(&[
        ("PROJ_DATA", data.path().to_str().unwrap()),
        ("PROJ_LIB", legacy.path().to_str().unwrap()),
    ]);
    let writable = with_writable(&mut map);

    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), data.path().to_owned(),]
    );
}

// A `PROJ_DATA` that is set but empty does not fall back to `PROJ_LIB`
// (filemanager.cpp 1112-1125).
#[test]
fn an_empty_proj_data_does_not_fall_back_to_proj_lib() {
    let legacy = place();
    let mut map = vars(&[
        ("PROJ_DATA", ""),
        ("PROJ_LIB", legacy.path().to_str().unwrap()),
    ]);
    let writable = with_writable(&mut map);

    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned()]
    );
}

// `PROJ_LIB` is used only when `PROJ_DATA` is not set at all.
#[test]
fn proj_lib_is_used_when_proj_data_is_missing() {
    let legacy = place();
    let mut map = vars(&[("PROJ_LIB", legacy.path().to_str().unwrap())]);
    let writable = with_writable(&mut map);

    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), legacy.path().to_owned(),]
    );
}

// The user writable folder comes first, unless skipped (filemanager.cpp
// 1718-1759 and 1605-1650).
#[test]
fn the_user_writable_folder_comes_first_unless_skipped() {
    let data = place();
    let mut map = vars(&[("PROJ_DATA", data.path().to_str().unwrap())]);
    let writable = with_writable(&mut map);

    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), data.path().to_owned(),]
    );

    // A value that is set but empty does not skip it.
    map.insert(
        OsString::from("PROJ_SKIP_READ_USER_WRITABLE_DIRECTORY"),
        OsString::from(""),
    );
    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), data.path().to_owned(),]
    );

    map.insert(
        OsString::from("PROJ_SKIP_READ_USER_WRITABLE_DIRECTORY"),
        OsString::from("yes"),
    );
    let builder = builder_from_env(&get(&map), None);
    assert_eq!(builder.settings().search_paths(), [data.path().to_owned()]);
}

// The explicit setting wins; otherwise the environment decides.
#[test]
fn user_writable_directory_comes_from_the_environment() {
    let mut settings = Settings::new();
    settings.set_user_writable_directory(Some(PathBuf::from("/explicit")));
    let map = vars(&[("PROJ_USER_WRITABLE_DIRECTORY", "/env")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/explicit")
    );

    let settings = Settings::new();
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/env")
    );
}

// `XDG_DATA_HOME`, then `HOME`, then `/tmp` (filemanager.cpp 1298-1316).
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn user_writable_directory_defaults_on_unix() {
    let settings = Settings::new();
    let map = vars(&[("XDG_DATA_HOME", "/xdg"), ("HOME", "/home/user")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/xdg").join("proj")
    );

    let map = vars(&[("HOME", "/home/user")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/home/user/.local/share").join("proj")
    );

    // A value that is set but empty names no folder, so it is skipped.
    let map = vars(&[("XDG_DATA_HOME", ""), ("HOME", "/home/user")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/home/user/.local/share").join("proj")
    );

    let map = vars(&[]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/tmp").join("proj")
    );
}

// `HOME` with the macOS folder (filemanager.cpp 1305-1306).
#[cfg(target_os = "macos")]
#[test]
fn user_writable_directory_defaults_on_macos() {
    let settings = Settings::new();
    let map = vars(&[("HOME", "/Users/someone")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("/Users/someone/Library/Application Support").join("proj")
    );
}

// `LOCALAPPDATA`, then `TEMP` (filemanager.cpp 1288-1297).
#[cfg(windows)]
#[test]
fn user_writable_directory_defaults_on_windows() {
    let settings = Settings::new();
    let map = vars(&[("LOCALAPPDATA", "C:/Users/someone/AppData/Local")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("C:/Users/someone/AppData/Local").join("proj")
    );

    let map = vars(&[("TEMP", "C:/Temp")]);
    assert_eq!(
        settings.resolve_user_writable_directory(&get(&map)),
        PathBuf::from("C:/Temp").join("proj")
    );
}

// The `share/proj` folder next to the program is used only if it exists.
#[test]
fn the_share_proj_folder_is_used_only_when_it_exists() {
    let root = place();
    let bin = root.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let mut map = vars(&[]);
    let writable = with_writable(&mut map);

    let builder = builder_from_env(&get(&map), Some(&bin));
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned()]
    );

    std::fs::create_dir_all(root.path().join("share/proj")).unwrap();
    let builder = builder_from_env(&get(&map), Some(&bin));
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), bin.join("../share/proj"),]
    );

    // Folders listed in PROJ_DATA replace it (filemanager.cpp 1743-1755).
    let data = place();
    map.insert(
        OsString::from("PROJ_DATA"),
        data.path().as_os_str().to_owned(),
    );
    let builder = builder_from_env(&get(&map), Some(&bin));
    assert_eq!(
        builder.settings().search_paths(),
        [writable.path().to_owned(), data.path().to_owned()]
    );
}

// `PROJ_AUX_DB` lists auxiliary databases (factory.cpp 2993-3004).
#[cfg(feature = "sqlite")]
#[test]
fn proj_aux_db_lists_auxiliary_databases() {
    let dir = place();
    std::fs::copy("tests/data/mini-proj.db", dir.path().join("proj.db")).unwrap();
    let aux = dir.path().join("aux.db");
    std::fs::copy("tests/data/mini-aux.db", &aux).unwrap();
    let map = vars(&[
        ("PROJ_DATA", dir.path().to_str().unwrap()),
        ("PROJ_AUX_DB", aux.to_str().unwrap()),
    ]);

    let context = builder_from_env(&get(&map), None).build();
    assert_eq!(
        context.database_info("EPSG.VERSION").unwrap(),
        Some("13.111".to_owned())
    );
    assert_eq!(
        context.database_info("AUX.KEY").unwrap(),
        Some("aux-yes".to_owned())
    );

    // Without the variable, the auxiliary rows are missing.
    let map = vars(&[("PROJ_DATA", dir.path().to_str().unwrap())]);
    let context = builder_from_env(&get(&map), None).build();
    assert_eq!(context.database_info("AUX.KEY").unwrap(), None);
}

// `PROJ_USE_PROJ4_INIT_RULES`: `yes`, `on`, and `true` turn the rules on;
// `no`, `off`, and `false` turn them off; another value is ignored (ctx.cpp
// 360-385).
#[test]
fn proj_use_proj4_init_rules_ignores_other_values() {
    for (value, expected) in [
        ("yes", Some(true)),
        ("YES", Some(true)),
        ("on", Some(true)),
        ("true", Some(true)),
        ("no", Some(false)),
        ("OFF", Some(false)),
        ("false", Some(false)),
    ] {
        let map = vars(&[("PROJ_USE_PROJ4_INIT_RULES", value)]);
        let builder = builder_from_env(&get(&map), None);
        assert_eq!(
            builder.settings().use_proj4_init_rules(),
            expected,
            "for {value}"
        );
    }
    for value in ["sometimes", ""] {
        let map = vars(&[("PROJ_USE_PROJ4_INIT_RULES", value)]);
        let builder = builder_from_env(&get(&map), None);
        assert_eq!(
            builder.settings().use_proj4_init_rules(),
            None,
            "for {value}"
        );
    }
    let map = vars(&[]);
    let builder = builder_from_env(&get(&map), None);
    assert_eq!(builder.settings().use_proj4_init_rules(), None);
}

// Values that are not Unicode still work as paths where the system allows it.
#[cfg(unix)]
#[test]
fn values_that_are_not_unicode_work_as_paths() {
    use std::os::unix::ffi::OsStrExt;
    let data = OsStr::from_bytes(b"/nonexistent-\xff-dir");
    let mut map = HashMap::new();
    map.insert(OsString::from("PROJ_DATA"), data.to_owned());
    map.insert(
        OsString::from("PROJ_USER_WRITABLE_DIRECTORY"),
        OsString::from("/w"),
    );

    let builder = builder_from_env(&get(&map), None);
    assert_eq!(
        builder.settings().search_paths(),
        [PathBuf::from("/w"), PathBuf::from(data)]
    );
}

#[test]
fn the_builder_of_the_environment_can_be_changed() {
    let context = projrs::Context::from_env();
    let built = projrs::ContextBuilder::from_env().build();
    assert_eq!(built.settings(), context.settings());

    let changed = projrs::ContextBuilder::from_env()
        .network_endpoint("http://example.org")
        .build();
    assert_eq!(changed.settings().network().endpoint, "http://example.org");
    assert_eq!(
        changed.settings().search_paths(),
        context.settings().search_paths()
    );
}
