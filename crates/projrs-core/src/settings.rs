// Upstream: PROJ/src/ctx.cpp
// Upstream: PROJ/src/filemanager.cpp
// Upstream: PROJ/data/proj.ini

//! Settings, search paths, and the files that are found through them.
//!
//! Nothing here reads the environment; see `Context::from_env` of the facade.
//! Files are read only through the [`FileSystem`] of the settings. [`ini_entries`]
//! reads `proj.ini`, which has settings for the network and for operations.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::file_system::{Access, File, FileFinder, FileSystem, Handle, StdFileSystem};
use crate::network_settings::NetworkSettings;

/// Settings of a context: search paths, files, and legacy PROJ4 rules.
///
/// The search paths are tried in order whenever a catalog or another resource
/// file is opened. An empty list means the default paths of the facade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    search_paths: Vec<PathBuf>,
    use_proj4_init_rules: Option<bool>,
    user_writable_directory: Option<PathBuf>,
    file_system: Option<Handle<dyn FileSystem>>,
    file_finder: Option<Handle<dyn FileFinder>>,
    network: NetworkSettings,
}

impl Settings {
    /// Empty settings: default search paths and the legacy rule of the caller.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What may be loaded from a server.
    #[must_use]
    pub const fn network(&self) -> &NetworkSettings {
        &self.network
    }

    /// Changes what may be loaded from a server.
    pub const fn network_mut(&mut self) -> &mut NetworkSettings {
        &mut self.network
    }

    /// The files that are read. [`StdFileSystem`] if none was set.
    #[must_use]
    pub fn file_system(&self) -> &dyn FileSystem {
        match &self.file_system {
            Some(files) => &*files.0,
            None => &StdFileSystem,
        }
    }

    /// Whether other files than those of the operating system are set.
    #[must_use]
    pub const fn has_custom_file_system(&self) -> bool {
        self.file_system.is_some()
    }

    /// Replaces the files, as upstream's `proj_context_set_fileapi`.
    ///
    /// `None` restores the files of the operating system.
    pub fn set_file_system(&mut self, files: Option<Arc<dyn FileSystem>>) {
        self.file_system = files.map(Handle);
    }

    /// Sets the finder of resource files, as upstream's
    /// `proj_context_set_file_finder`. `None` removes it.
    pub fn set_file_finder(&mut self, finder: Option<Arc<dyn FileFinder>>) {
        self.file_finder = finder.map(Handle);
    }

    /// The path that the finder gives for a short file name.
    ///
    /// A path from the finder replaces the search paths for that name, also if
    /// there is no file at that path (`pj_open_lib_internal`).
    #[must_use]
    pub fn find_file(&self, name: &str) -> Option<PathBuf> {
        self.file_finder.as_ref()?.0.find(name)
    }

    /// The content of the resource file `name`, or `None` if it cannot be read.
    ///
    /// The file is searched as in [`Self::open_file`].
    #[must_use]
    pub fn read_file(&self, name: &str) -> Option<Vec<u8>> {
        let files = self.file_system();
        self.first_file(name, |path| files.read(path))
            .map(|(_, content)| content)
    }

    /// Opens the resource file `name` and returns its path too, or `None` if it cannot
    /// be opened.
    ///
    /// A path (absolute, or starting with `./` or `../`) is used as it is.
    /// Otherwise the finder is asked, and then the search paths are tried in
    /// order, as upstream's `pj_open_lib_internal` does. `~` is not expanded.
    #[must_use]
    pub fn open_file(&self, name: &str) -> Option<(PathBuf, Box<dyn File>)> {
        let files = self.file_system();
        self.first_file(name, |path| files.open(path, Access::Read))
    }

    fn first_file<T>(
        &self,
        name: &str,
        read: impl Fn(&Path) -> io::Result<T>,
    ) -> Option<(PathBuf, T)> {
        let try_path = |path: PathBuf| read(&path).ok().map(|content| (path, content));
        if is_path(name) {
            return try_path(PathBuf::from(name));
        }
        if let Some(path) = self.find_file(name) {
            return try_path(path);
        }
        self.search_paths
            .iter()
            .find_map(|folder| try_path(folder.join(name)))
    }

    /// The paths that are tried in order when a file is opened.
    #[must_use]
    pub fn search_paths(&self) -> &[PathBuf] {
        &self.search_paths
    }

    /// Replaces the search paths, as upstream's `proj_context_set_search_paths`.
    pub fn set_search_paths(&mut self, paths: Vec<PathBuf>) {
        self.search_paths = paths;
    }

    /// Adds one search path at the end.
    pub fn push_search_path(&mut self, path: PathBuf) {
        self.search_paths.push(path);
    }

    /// Whether `+init=epsg:...` and `+over` keep their PROJ4 meaning.
    ///
    /// `None` leaves the choice to the caller, as upstream does with its
    /// `from_legacy_code_path` argument.
    #[must_use]
    pub const fn use_proj4_init_rules(&self) -> Option<bool> {
        self.use_proj4_init_rules
    }

    /// Sets whether `+init=epsg:...` and `+over` keep their PROJ4 meaning.
    pub const fn set_use_proj4_init_rules(&mut self, use_rules: Option<bool>) {
        self.use_proj4_init_rules = use_rules;
    }

    /// Resolves the PROJ4 rules: the setting wins, otherwise the legacy path
    /// of the caller decides, as upstream's
    /// `proj_context_get_use_proj4_init_rules`.
    #[must_use]
    pub const fn resolve_proj4_init_rules(&self, from_legacy_code_path: bool) -> bool {
        match self.use_proj4_init_rules {
            Some(use_rules) => use_rules,
            None => from_legacy_code_path,
        }
    }

    /// The folder for downloaded resources, if one was set.
    ///
    /// `None` means the default from the environment; see
    /// [`Settings::resolve_user_writable_directory`].
    #[must_use]
    pub const fn user_writable_directory(&self) -> Option<&PathBuf> {
        self.user_writable_directory.as_ref()
    }

    /// Sets the folder for downloaded resources, as upstream's
    /// `proj_context_set_user_writable_directory`.
    ///
    /// `None` restores the default from the environment.
    pub fn set_user_writable_directory(&mut self, path: Option<PathBuf>) {
        self.user_writable_directory = path;
    }

    /// The folder for downloaded resources: the explicit setting, or the
    /// default from the environment.
    ///
    /// `get` reads the variables; `Context::from_env` passes
    /// [`std::env::var_os`](std::env::var_os).
    #[must_use]
    pub fn resolve_user_writable_directory(
        &self,
        get: &dyn Fn(&str) -> Option<OsString>,
    ) -> PathBuf {
        self.user_writable_directory
            .clone()
            .unwrap_or_else(|| default_user_writable_directory(get))
    }
}

/// Whether a file name says where the file is, so that it is not searched.
#[must_use]
pub fn is_path(name: &str) -> bool {
    ["/", "./", "../"]
        .iter()
        .any(|start| name.starts_with(start))
        || Path::new(name).is_absolute()
}

/// The separator of a path list such as `PROJ_DATA`: `;` on Windows and `:`
/// elsewhere, as upstream's file search does.
#[cfg(windows)]
const PATH_LIST_SEPARATOR: char = ';';
/// The separator of a path list such as `PROJ_DATA`: `;` on Windows and `:`
/// elsewhere, as upstream's file search does.
#[cfg(not(windows))]
const PATH_LIST_SEPARATOR: char = ':';

/// Splits a path list such as `PROJ_DATA` on the path separator.
///
/// Entries in double quotes lose the quotes, as upstream's file search does.
/// Empty entries are dropped: joining one with a file name would look in the
/// current folder, while upstream's `path + '/' + name` looks at `/name`
/// (filemanager.cpp 1561-1573). Dropping them keeps the search on the listed
/// folders.
#[must_use]
pub fn split_path_list(text: &str) -> Vec<PathBuf> {
    text.split(PATH_LIST_SEPARATOR)
        .map(strip_quotes)
        .filter(|entry| !entry.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Splits a path list given as an `OsStr`, such as an environment value.
///
/// Behaves like [`split_path_list`], but keeps values that are not Unicode:
/// splitting runs on bytes on Unix and on wide units on Windows, so a folder
/// whose name is not Unicode still works where the system allows it.
#[must_use]
pub fn split_path_list_os(value: &OsStr) -> Vec<PathBuf> {
    split_raw(value)
        .into_iter()
        .map(strip_raw_quotes)
        .filter(|entry| !entry.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// The raw entries of a path list, still quoted and possibly empty.
#[cfg(unix)]
fn split_raw(value: &OsStr) -> Vec<OsString> {
    use std::os::unix::ffi::OsStrExt;
    value
        .as_bytes()
        .split(|byte| *byte == PATH_LIST_SEPARATOR as u8)
        .map(|part| OsStr::from_bytes(part).to_owned())
        .collect()
}

/// The raw entries of a path list, still quoted and possibly empty.
#[cfg(windows)]
fn split_raw(value: &OsStr) -> Vec<OsString> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let mut entries = Vec::new();
    let mut current = Vec::new();
    for unit in value.encode_wide() {
        if unit == PATH_LIST_SEPARATOR as u16 {
            entries.push(OsString::from_wide(&current));
            current.clear();
        } else {
            current.push(unit);
        }
    }
    entries.push(OsString::from_wide(&current));
    entries
}

/// The raw entries of a path list, still quoted and possibly empty.
#[cfg(not(any(unix, windows)))]
fn split_raw(value: &OsStr) -> Vec<OsString> {
    std::env::split_paths(value)
        .map(|path| path.into_os_string())
        .collect()
}

/// Removes double quotes around a raw entry, as upstream's file search does.
#[cfg(unix)]
fn strip_raw_quotes(entry: OsString) -> OsString {
    use std::os::unix::ffi::OsStrExt;
    let bytes = entry.as_bytes();
    if bytes.len() >= 2 && bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"') {
        OsStr::from_bytes(&bytes[1..bytes.len() - 1]).to_owned()
    } else {
        entry
    }
}

/// Removes double quotes around a raw entry, as upstream's file search does.
#[cfg(windows)]
fn strip_raw_quotes(entry: OsString) -> OsString {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let units: Vec<u16> = entry.encode_wide().collect();
    let quote = u16::from(b'"');
    if units.len() >= 2 && units.first() == Some(&quote) && units.last() == Some(&quote) {
        OsString::from_wide(&units[1..units.len() - 1])
    } else {
        entry
    }
}

/// Removes double quotes around a raw entry, as upstream's file search does.
#[cfg(not(any(unix, windows)))]
fn strip_raw_quotes(entry: OsString) -> OsString {
    match entry.to_str() {
        Some(text) => PathBuf::from(strip_quotes(text)).into_os_string(),
        None => entry,
    }
}

/// Removes double quotes around a path, as upstream's file search does.
fn strip_quotes(entry: &str) -> &str {
    entry
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(entry)
}

/// The default folder for downloaded resources, from the environment.
///
/// This ports `proj_context_get_user_writable_directory` (filemanager.cpp
/// 1252-1322) without the part that creates folders: `get` is tried for
/// `PROJ_USER_WRITABLE_DIRECTORY` first, which is used as it is, then the system
/// folders below with `proj` appended. An explicit [`Settings::user_writable_directory`]
/// wins over all of them; see [`Settings::resolve_user_writable_directory`].
///
/// On Windows the folders are `LOCALAPPDATA` and then `TEMP`; elsewhere they
/// are `XDG_DATA_HOME` and then `HOME`, with `Library/Application Support` on
/// macOS. Values that are set but empty name no folder, so they are skipped:
/// joining an empty path would look in the current folder.
#[must_use]
pub fn default_user_writable_directory(get: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {
    if let Some(folder) = named_folder(get, "PROJ_USER_WRITABLE_DIRECTORY") {
        return folder;
    }
    #[cfg(windows)]
    {
        let folder = named_folder(get, "LOCALAPPDATA")
            .or_else(|| named_folder(get, "TEMP"))
            .unwrap_or_else(|| PathBuf::from("c:/users"));
        return folder.join("proj");
    }
    #[cfg(not(windows))]
    {
        if let Some(folder) = named_folder(get, "XDG_DATA_HOME") {
            return folder.join("proj");
        }
        if let Some(home) = named_folder(get, "HOME") {
            let mut folder = home;
            #[cfg(target_os = "macos")]
            folder.push("Library/Application Support");
            #[cfg(not(target_os = "macos"))]
            folder.push(".local/share");
            return folder.join("proj");
        }
        PathBuf::from("/tmp").join("proj")
    }
}

/// One folder from the environment, or `None` when it is not set or empty.
fn named_folder(get: &dyn Fn(&str) -> Option<OsString>, name: &str) -> Option<PathBuf> {
    get(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The `key = value` lines of a `proj.ini` text, in file order.
///
/// Keys and values lose spaces around them, as upstream's `pj_load_ini` does.
/// Lines without `=` are skipped. Comment lines that hold an `=` stay, as
/// upstream ignores them only later when no key matches.
#[must_use]
pub fn ini_entries(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut rest = text;
    loop {
        let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
        let line = &rest[..end];
        if let Some(equal) = line.find('=')
            && equal < line.len()
        {
            let key = line[..equal].trim_matches(' ');
            let value = line[equal + 1..].trim_matches(' ');
            entries.push((key.to_owned(), value.to_owned()));
        }
        let Some(after) = rest.get(end..) else {
            break;
        };
        let next = after.trim_start_matches(['\r', '\n']);
        if next.is_empty() {
            break;
        }
        rest = next;
    }
    entries
}
