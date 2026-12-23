// Upstream: PROJ/src/filemanager.cpp
// Upstream: PROJ/src/ctx.cpp
// Upstream: PROJ/data/proj.ini

//! Settings for files that are loaded from a server.

use std::path::PathBuf;
use std::time::Duration;

/// Where files are loaded from, and what is kept of them.
///
/// The default has the values of the `proj.ini` that comes with upstream, so nothing
/// is loaded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkSettings {
    /// Whether anything may be loaded.
    pub is_enabled: bool,
    /// The address of the server that has the grids of PROJ.
    pub endpoint: String,
    /// A file with certificates of authorities that are trusted. Without it, a list
    /// that comes with the library is used.
    pub ca_bundle: Option<PathBuf>,
    /// What is kept on disk.
    pub cache: GridCacheSettings,
}

/// What is kept on disk of the files that were loaded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GridCacheSettings {
    /// Whether anything is kept.
    pub is_enabled: bool,
    /// The file of the cache. Without it, `projrs_cache.db` in the folder for
    /// downloaded resources.
    pub file: Option<PathBuf>,
    /// The largest size in bytes. `None` is no limit.
    pub max_bytes: Option<u64>,
    /// How long a file counts as unchanged before the server is asked again. `None`
    /// means that it is never asked.
    pub time_to_live: Option<Duration>,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            is_enabled: false,
            endpoint: "https://cdn.proj.org".to_owned(),
            ca_bundle: None,
            cache: GridCacheSettings::default(),
        }
    }
}

impl Default for GridCacheSettings {
    fn default() -> Self {
        Self {
            is_enabled: true,
            file: None,
            max_bytes: Some(300 * MEGABYTE),
            time_to_live: Some(Duration::from_secs(86_400)),
        }
    }
}

const MEGABYTE: u64 = 1024 * 1024;

/// Whether a text of a setting means yes, as upstream reads it.
#[must_use]
pub fn is_yes(text: &str) -> bool {
    ["on", "yes", "true"]
        .iter()
        .any(|yes| text.eq_ignore_ascii_case(yes))
}

impl NetworkSettings {
    /// Takes over one line of `proj.ini`. Other keys change nothing.
    pub fn set_ini_value(&mut self, key: &str, value: &str) {
        match key {
            "network" => self.is_enabled = is_yes(value),
            "cdn_endpoint" => value.clone_into(&mut self.endpoint),
            "ca_bundle_path" => {
                self.ca_bundle = Some(value).filter(|path| !path.is_empty()).map(Into::into);
            }
            "cache_enabled" => self.cache.is_enabled = is_yes(value),
            "cache_size_MB" => {
                let size = u64::try_from(leading_integer(value)).unwrap_or(0);
                self.cache.max_bytes = (size > 0).then_some(size.saturating_mul(MEGABYTE));
            }
            "cache_ttl_sec" => {
                let seconds = u64::try_from(leading_integer(value)).unwrap_or(0);
                self.cache.time_to_live = (seconds > 0).then(|| Duration::from_secs(seconds));
            }
            _ => {}
        }
    }
}

/// The number at the start of a text, or 0, as C reads it with `atoi`.
fn leading_integer(text: &str) -> i64 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let number = digits[..end].parse().unwrap_or(0);
    if text.starts_with('-') {
        -number
    } else {
        number
    }
}
