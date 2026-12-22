//! Tests for plain settings and path lists.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::ffi::OsStr;
use std::path::PathBuf;

use projrs_core::settings::{Settings, ini_entries, split_path_list, split_path_list_os};

// Upstream: test_c_api.cpp CApi.use_proj4_init_rules
// Partial: upstream also parses `+init` and `+over` through the database;
// this checks the setting.
#[test]
fn proj4_init_rules_default_to_the_legacy_path() {
    let settings = Settings::new();
    assert_eq!(settings.use_proj4_init_rules(), None);
    assert!(settings.resolve_proj4_init_rules(true));
    assert!(!settings.resolve_proj4_init_rules(false));

    let mut settings = Settings::new();
    settings.set_use_proj4_init_rules(Some(true));
    assert!(settings.resolve_proj4_init_rules(false));
    settings.set_use_proj4_init_rules(Some(false));
    assert!(!settings.resolve_proj4_init_rules(true));
}

/// The separator of a path list on this system: `;` on Windows, `:` elsewhere.
#[cfg(windows)]
const LIST_SEPARATOR: char = ';';
/// The separator of a path list on this system: `;` on Windows, `:` elsewhere.
#[cfg(not(windows))]
const LIST_SEPARATOR: char = ':';

/// Joins entries with the separator of this system.
fn joined(entries: &[&str]) -> String {
    entries.join(&LIST_SEPARATOR.to_string())
}

// Upstream: filemanager.cpp pj_open_lib_internal, splitting PROJ_DATA
#[test]
fn path_lists_split_on_the_separator() {
    // Empty lists stay empty, quoted or not.
    assert!(split_path_list("").is_empty());
    assert!(split_path_list(&LIST_SEPARATOR.to_string()).is_empty());
    assert!(split_path_list(&joined(&["\"\""])).is_empty());
    // Empty entries are dropped: joining one with a file name would look in
    // the current folder, while upstream looks at `/name`.
    assert_eq!(
        split_path_list(&joined(&["a", "", "b"])),
        [PathBuf::from("a"), PathBuf::from("b")]
    );
    assert_eq!(
        split_path_list(&joined(&["\"a\"", "b"])),
        [PathBuf::from("a"), PathBuf::from("b")]
    );
    // Quotes are only stripped in pairs.
    assert_eq!(
        split_path_list(&joined(&["\"a", "b"])),
        [PathBuf::from("\"a"), PathBuf::from("b")]
    );
    assert_eq!(
        split_path_list(&joined(&["\"\"", "a"])),
        [PathBuf::from("a")]
    );
}

// Values that are not Unicode still work as paths.
#[cfg(unix)]
#[test]
fn path_lists_keep_values_that_are_not_unicode() {
    use std::os::unix::ffi::OsStrExt;
    let value = OsStr::from_bytes(b"/tmp/\xff/bad");
    assert_eq!(split_path_list_os(value), [PathBuf::from(value)]);
    let two = OsStr::from_bytes(b"a\xff:b");
    assert_eq!(
        split_path_list_os(two),
        [
            PathBuf::from(OsStr::from_bytes(b"a\xff")),
            PathBuf::from("b")
        ]
    );
}

// Upstream: filemanager.cpp pj_load_ini, trimming around keys and values
#[test]
fn ini_lines_lose_spaces_around_keys_and_values() {
    let entries = ini_entries(
        "[general]\n\
         ; comment\n\
         network = off\n\
         cache_size_MB = 300\n\
         tmerc_default_algo = poder_engsager\n",
    );
    assert_eq!(
        entries,
        [
            ("network".to_owned(), "off".to_owned()),
            ("cache_size_MB".to_owned(), "300".to_owned()),
            ("tmerc_default_algo".to_owned(), "poder_engsager".to_owned()),
        ]
    );
}

// Upstream: filemanager.cpp pj_load_ini, reading PROJ/data/proj.ini
#[test]
fn the_bundled_ini_parses() {
    let entries = ini_entries(include_str!("../../../PROJ/data/proj.ini"));
    for (key, value) in entries {
        assert!(!key.is_empty(), "empty key for {value}");
    }
}

#[test]
fn search_paths_start_empty_and_grow() {
    let mut settings = Settings::new();
    assert!(settings.search_paths().is_empty());
    settings.push_search_path(PathBuf::from("/a"));
    settings.set_search_paths(vec![PathBuf::from("/b"), PathBuf::from("/c")]);
    assert_eq!(
        settings.search_paths(),
        [PathBuf::from("/b"), PathBuf::from("/c")]
    );
    let mut expected = Settings::new();
    expected.set_search_paths(vec![PathBuf::from("/b"), PathBuf::from("/c")]);
    assert_eq!(settings, expected);
}
