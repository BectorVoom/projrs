// Upstream: PROJ/src/ctx.cpp
// Upstream: PROJ/src/filemanager.cpp

//! A context: settings, catalog search, and shared caches.
//!
//! A [`Context`] is cheap to clone: clones share the same lookup result.
//! Only [`Context::from_env`] reads the environment; every other constructor
//! takes plain values.
//!
//! The search follows `docs/design/phase1.md` section 5.3, modeled by
//! `docs/design/quint/catalog_lookup.qnt`. An explicit database path is used
//! alone. Otherwise a path that the file finder gives comes first, then each
//! search path in order; in one path, `proj.db` comes before `projrs.catalog`
//! when the `sqlite` feature is on. The first file that exists is used. A
//! damaged file, or one that cannot be reached, is an error rather than a
//! reason to continue. Without any file, the feature `embedded-db` gives the
//! catalog that is compiled into the binary, and otherwise the result is
//! [`Error::CatalogUnavailable`].
//!
//! The search runs once, at the first lookup. Clones share the result, even if
//! files change afterwards.
//!
//! The opened rows can be used through [`Context::catalog`], which builds
//! objects and gives name/area searches from the same rows.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use projrs_core::crs::Crs;
use projrs_core::file_system::{FileFinder, FileSystem};
use projrs_core::parse_error::Outcome as Parsed;
use projrs_core::proj_string::ProjString;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::settings::Settings;
use projrs_core::user_input::{UserInputError, UserInputReader, UserObject};
use projrs_db::DatabaseError;
use projrs_db::compact::CompactRows;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::row::{RowSource, TableId, Value};

#[cfg(feature = "sqlite")]
use projrs_db::sqlite::SqliteRows;

use crate::Error;

/// The catalog file tried first in one search path, with `sqlite`.
#[cfg(feature = "sqlite")]
const PROJ_DB: &str = "proj.db";
/// The catalog file tried when there is no `proj.db`, or without `sqlite`.
const COMPACT_CATALOG: &str = "projrs.catalog";

/// Builds a [`Context`] from plain values.
#[derive(Default)]
pub struct ContextBuilder {
    settings: Settings,
    only_best_default: bool,
    database_path: Option<PathBuf>,
    #[cfg(feature = "sqlite")]
    auxiliary_paths: Vec<PathBuf>,
    #[cfg(feature = "sqlite")]
    sqlite_vfs: Option<String>,
    #[cfg(feature = "embedded-db")]
    embedded: Option<Arc<dyn RowSource>>,
}

impl fmt::Debug for ContextBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ContextBuilder")
            .field("settings", &self.settings)
            .field("database_path", &self.database_path)
            .finish_non_exhaustive()
    }
}

impl ContextBuilder {
    /// Empty settings, no explicit database, default lookup.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The search paths, tried in order. Empty by default: no paths.
    #[must_use]
    pub fn search_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.settings.set_search_paths(paths);
        self
    }

    /// The files that are read, as upstream's `proj_context_set_fileapi`.
    /// The files of the operating system by default.
    ///
    /// `SQLite` opens `proj.db`, the explicit database, and the auxiliary ones
    /// itself. The file system only says whether `proj.db` and the explicit
    /// database exist. To give `SQLite` other files too, register a VFS and
    /// name it with `sqlite_vfs`.
    #[must_use]
    pub fn file_system(mut self, files: Arc<dyn FileSystem>) -> Self {
        self.settings.set_file_system(Some(files));
        self
    }

    /// Gives the paths of resource files from their short names, as upstream's
    /// `proj_context_set_file_finder`.
    ///
    /// It is asked for `proj.db`, `projrs.catalog`, and init files, before the
    /// search paths. A path that it gives replaces the search paths for that
    /// name.
    #[must_use]
    pub fn file_finder(mut self, finder: Arc<dyn FileFinder>) -> Self {
        self.settings.set_file_finder(Some(finder));
        self
    }

    /// One database file used alone, instead of the search paths.
    ///
    /// With `sqlite` it is opened as `proj.db`, with the auxiliary databases.
    /// Without `sqlite` it is opened as a compact catalog.
    #[must_use]
    pub fn database_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.database_path = Some(path.into());
        self
    }

    /// More databases that are added to the explicit one, as upstream's
    /// `proj_context_set_database_path` does with its auxiliary list.
    #[cfg(feature = "sqlite")]
    #[must_use]
    pub fn auxiliary_database_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.auxiliary_paths = paths;
        self
    }

    /// The name of a custom SQLite VFS, as upstream's
    /// `proj_context_set_sqlite3_vfs_name`.
    ///
    /// The VFS must be registered in SQLite. A compact catalog does not use it.
    #[cfg(feature = "sqlite")]
    #[must_use]
    pub fn sqlite_vfs(mut self, name: impl Into<String>) -> Self {
        self.sqlite_vfs = Some(name.into());
        self
    }

    /// Other rows instead of the catalog that is compiled into the binary.
    /// They are used when no file is found.
    #[cfg(feature = "embedded-db")]
    #[must_use]
    pub fn embedded_rows(mut self, rows: Arc<dyn RowSource>) -> Self {
        self.embedded = Some(rows);
        self
    }

    /// Whether `+init=epsg:...` and `+over` keep their PROJ4 meaning.
    #[must_use]
    pub fn use_proj4_init_rules(mut self, use_rules: Option<bool>) -> Self {
        self.settings.set_use_proj4_init_rules(use_rules);
        self
    }

    /// Whether only the best operation for a point can be used, if a
    /// [`crate::TransformerBuilder`] does not say it. Off by default, as in the
    /// `proj.ini` that comes with upstream.
    #[must_use]
    pub fn only_best_default(mut self, only_best: bool) -> Self {
        self.only_best_default = only_best;
        self
    }

    /// The folder for downloaded resources, as upstream's
    /// `proj_context_set_user_writable_directory`.
    ///
    /// `None` restores the default from the environment.
    #[must_use]
    pub fn user_writable_directory(mut self, path: Option<PathBuf>) -> Self {
        self.settings.set_user_writable_directory(path);
        self
    }

    /// The plain settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Builds the context. Nothing is opened yet: the search runs at the
    /// first lookup.
    #[must_use]
    pub fn build(self) -> Context {
        Context {
            shared: Arc::new(Shared {
                settings: self.settings,
                only_best_default: self.only_best_default,
                explicit: self.database_path,
                #[cfg(feature = "sqlite")]
                auxiliary: self.auxiliary_paths,
                #[cfg(feature = "sqlite")]
                vfs: self.sqlite_vfs,
                #[cfg(feature = "embedded-db")]
                embedded: self.embedded,
                slot: OnceLock::new(),
                catalog: OnceLock::new(),
            }),
        }
    }
}

/// A context: settings and one shared catalog lookup.
///
/// Cloning is cheap and shares the lookup result. All methods work on any
/// clone, from any thread.
#[derive(Clone)]
pub struct Context {
    shared: Arc<Shared>,
}

impl fmt::Debug for Context {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Context")
            .field("settings", &self.shared.settings)
            .field("explicit", &self.shared.explicit)
            .finish_non_exhaustive()
    }
}

struct Shared {
    settings: Settings,
    only_best_default: bool,
    explicit: Option<PathBuf>,
    #[cfg(feature = "sqlite")]
    auxiliary: Vec<PathBuf>,
    #[cfg(feature = "sqlite")]
    vfs: Option<String>,
    #[cfg(feature = "embedded-db")]
    embedded: Option<Arc<dyn RowSource>>,
    slot: OnceLock<Outcome>,
    catalog: OnceLock<ObjectCatalog<Arc<dyn RowSource>>>,
}

/// The stored answer of the first lookup.
#[derive(Clone)]
enum Outcome {
    Found(Opened, Found),
    Failed(Failure),
}

/// An opened catalog.
#[derive(Clone)]
enum Opened {
    #[cfg(feature = "sqlite")]
    Sqlite(Arc<SqliteRows>),
    Other(Arc<dyn RowSource>),
}

impl Opened {
    fn rows(&self) -> Arc<dyn RowSource> {
        match self {
            #[cfg(feature = "sqlite")]
            Self::Sqlite(rows) => Arc::clone(rows) as Arc<dyn RowSource>,
            Self::Other(rows) => Arc::clone(rows),
        }
    }
}

/// Where the opened catalog comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    /// The file, or `None` for the embedded copy.
    path: Option<PathBuf>,
}

/// Why a lookup failed. The original error is kept behind an `Arc`, so every
/// clone reports the same failure and a caller can still tell a damaged file
/// from an unsupported layout through the source chain.
#[derive(Clone, Debug)]
enum Failure {
    /// The explicit path does not exist.
    ExplicitMissing { path: PathBuf },
    /// A file exists but cannot be used, or cannot be reached.
    Broken {
        path: PathBuf,
        error: Arc<DatabaseError>,
    },
    /// No file exists, and there is no embedded copy.
    #[cfg(not(feature = "embedded-db"))]
    Unavailable,
}

impl Failure {
    fn into_error(self) -> Error {
        match self {
            Self::ExplicitMissing { path } => Error::Database(DatabaseError::Open {
                path: path.clone(),
                source: format!("explicit catalog path {} does not exist", path.display()).into(),
            }),
            Self::Broken { path, error } => Error::Database(DatabaseError::Open {
                path,
                source: SharedError(error).into(),
            }),
            #[cfg(not(feature = "embedded-db"))]
            Self::Unavailable => Error::CatalogUnavailable,
        }
    }
}

/// A database error shared between the clones of a [`Context`].
///
/// Its source is the original error, so walking the source chain reaches a
/// `DatabaseError` that tells a damaged file from an unsupported layout.
#[derive(Debug)]
struct SharedError(Arc<DatabaseError>);

impl fmt::Display for SharedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::error::Error for SharedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&*self.0)
    }
}

/// Whether a candidate catalog file stops the search.
enum Presence {
    /// The file exists: open it.
    Yes,
    /// The file does not exist: try the next candidate.
    No,
    /// The file cannot be reached: stop the search as a damaged file does.
    Broken(DatabaseError),
}

/// Checks one candidate catalog file.
///
/// An error of `exists` is not a missing file: that would send the search on to
/// a later file. It stops the search as a damaged file does.
fn check_exists(files: &dyn FileSystem, path: &Path) -> Presence {
    match files.exists(path) {
        Ok(true) => Presence::Yes,
        Ok(false) => Presence::No,
        Err(source) => Presence::Broken(DatabaseError::Open {
            path: path.to_owned(),
            source: source.into(),
        }),
    }
}

/// The catalog files, in the order in which one folder is tried.
const CATALOG_FILES: &[&str] = &[
    #[cfg(feature = "sqlite")]
    PROJ_DB,
    COMPACT_CATALOG,
];

impl Shared {
    fn lookup(&self) -> Outcome {
        if let Some(path) = &self.explicit {
            return self.open_explicit(path);
        }
        // A path from the finder comes first, and replaces the search paths for
        // that name.
        let mut in_search_paths = Vec::new();
        for name in CATALOG_FILES {
            match self.settings.find_file(name) {
                Some(path) => {
                    if let Some(outcome) = self.try_candidate(name, &path) {
                        return outcome;
                    }
                }
                None => in_search_paths.push(*name),
            }
        }
        for dir in self.settings.search_paths() {
            for name in &in_search_paths {
                if let Some(outcome) = self.try_candidate(name, &dir.join(name)) {
                    return outcome;
                }
            }
        }
        #[cfg(feature = "embedded-db")]
        {
            self.open_embedded()
        }
        #[cfg(not(feature = "embedded-db"))]
        {
            Outcome::Failed(Failure::Unavailable)
        }
    }

    /// The end of the search, or `None` if there is no file at `path`.
    fn try_candidate(&self, name: &str, path: &Path) -> Option<Outcome> {
        match check_exists(self.settings.file_system(), path) {
            Presence::No => None,
            Presence::Broken(error) => Some(broken(path, error)),
            Presence::Yes => {
                #[cfg(feature = "sqlite")]
                if name == PROJ_DB {
                    return Some(self.open_sqlite(path));
                }
                debug_assert_eq!(name, COMPACT_CATALOG);
                Some(self.open_compact(path))
            }
        }
    }

    #[cfg(feature = "embedded-db")]
    fn open_embedded(&self) -> Outcome {
        let found = Found { path: None };
        if let Some(rows) = &self.embedded {
            return Outcome::Found(Opened::Other(Arc::clone(rows)), found);
        }
        match CompactRows::from_bytes(projrs_data::CATALOG) {
            Ok(rows) => Outcome::Found(Opened::Other(Arc::new(rows)), found),
            // Only a program that was built with a wrong data file gets here.
            Err(error) => broken(Path::new("<embedded catalog>"), error),
        }
    }

    fn open_explicit(&self, path: &Path) -> Outcome {
        match check_exists(self.settings.file_system(), path) {
            Presence::Yes => {}
            Presence::No => {
                return Outcome::Failed(Failure::ExplicitMissing {
                    path: path.to_owned(),
                });
            }
            Presence::Broken(error) => return broken(path, error),
        }
        #[cfg(feature = "sqlite")]
        {
            self.open_sqlite(path)
        }
        #[cfg(not(feature = "sqlite"))]
        {
            self.open_compact(path)
        }
    }

    #[cfg(feature = "sqlite")]
    fn open_sqlite(&self, path: &Path) -> Outcome {
        match SqliteRows::open_with_vfs(path, &self.auxiliary, self.vfs.as_deref()) {
            Ok(rows) => Outcome::Found(
                Opened::Sqlite(Arc::new(rows)),
                Found {
                    path: Some(path.to_owned()),
                },
            ),
            Err(problem) => broken(path, problem),
        }
    }

    fn open_compact(&self, path: &Path) -> Outcome {
        let rows = self
            .settings
            .file_system()
            .read(path)
            .map_err(|source| DatabaseError::Open {
                path: path.to_owned(),
                source: source.into(),
            })
            .and_then(CompactRows::from_bytes);
        match rows {
            Ok(rows) => Outcome::Found(
                Opened::Other(Arc::new(rows)),
                Found {
                    path: Some(path.to_owned()),
                },
            ),
            Err(problem) => broken(path, problem),
        }
    }
}

/// The end of a search at a file that cannot be used.
fn broken(path: &Path, error: DatabaseError) -> Outcome {
    Outcome::Failed(Failure::Broken {
        path: path.to_owned(),
        error: Arc::new(error),
    })
}

/// Builds a context builder from the environment.
///
/// This holds the rules of [`Context::from_env`], with the variables given
/// through `get` (`name -> value`) instead of the real environment, so tests
/// can use made-up values. `program_dir` is the folder of the program, used
/// for the `share/proj` folder next to it.
#[must_use]
pub fn builder_from_env(
    get: &dyn Fn(&str) -> Option<OsString>,
    program_dir: Option<&Path>,
) -> ContextBuilder {
    use projrs_core::settings::{default_user_writable_directory, split_path_list_os};

    let mut builder = ContextBuilder::new();
    // The user writable folder comes first, unless skipped (filemanager.cpp
    // 1718-1728). It is also kept as the setting for later phases.
    let writable = default_user_writable_directory(get);
    let mut paths = Vec::new();
    if get("PROJ_SKIP_READ_USER_WRITABLE_DIRECTORY").is_none_or(|value| value.is_empty()) {
        paths.push(writable.clone());
    }
    builder = builder.user_writable_directory(Some(writable));
    // PROJ_LIB counts only if PROJ_DATA is not set at all; a PROJ_DATA that is
    // set but empty does not fall back to it (filemanager.cpp 1112-1125).
    let listed = get("PROJ_DATA")
        .or_else(|| get("PROJ_LIB"))
        .map(|list| split_path_list_os(&list))
        .unwrap_or_default();
    if listed.is_empty() {
        // The share/proj folder next to the program is used only if it exists
        // and no folder is listed (filemanager.cpp 1743-1755).
        if let Some(program_dir) = program_dir {
            let share = program_dir.join("../share/proj");
            if share.exists() {
                paths.push(share);
            }
        }
    } else {
        paths.extend(listed);
    }
    builder = builder.search_paths(paths);
    // Another value is ignored (ctx.cpp 360-385).
    if let Some(rules) = get("PROJ_USE_PROJ4_INIT_RULES")
        && let Some(text) = rules.to_str()
    {
        let lower = text.to_ascii_lowercase();
        if ["yes", "on", "true"].contains(&lower.as_str()) {
            builder = builder.use_proj4_init_rules(Some(true));
        } else if ["no", "off", "false"].contains(&lower.as_str()) {
            builder = builder.use_proj4_init_rules(Some(false));
        }
    }
    // Any other value means no (filemanager.cpp 2025-2032).
    if let Some(only_best) = get("PROJ_ONLY_BEST_DEFAULT")
        && let Some(text) = only_best.to_str()
    {
        let yes = ["on", "yes", "true"];
        let only_best = yes.iter().any(|yes| text.eq_ignore_ascii_case(yes));
        builder = builder.only_best_default(only_best);
    }
    #[cfg(feature = "sqlite")]
    if let Some(aux) = get("PROJ_AUX_DB") {
        // Auxiliary databases, used when no auxiliary paths were given
        // (factory.cpp 2993-3004). A builder from the environment never has
        // any, so the variable always applies.
        builder = builder.auxiliary_database_paths(split_path_list_os(&aux));
    }
    builder
}

impl Context {
    /// Builds a context from plain values. Nothing is opened yet.
    #[must_use]
    pub fn builder() -> ContextBuilder {
        ContextBuilder::new()
    }

    /// Builds a context from the environment.
    ///
    /// This is the only place that reads the environment. See
    /// [`builder_from_env`] for the rules.
    #[must_use]
    pub fn from_env() -> Self {
        let program_dir = std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(Path::to_path_buf));
        builder_from_env(&|name| std::env::var_os(name), program_dir.as_deref()).build()
    }

    /// The plain settings this context was built with.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.shared.settings
    }

    /// Whether only the best operation for a point can be used by default.
    #[must_use]
    pub fn is_only_best_default(&self) -> bool {
        self.shared.only_best_default
    }

    fn outcome(&self) -> &Outcome {
        self.shared.slot.get_or_init(|| self.shared.lookup())
    }

    fn opened(&self) -> Result<Opened, Error> {
        match self.outcome() {
            Outcome::Found(opened, _) => Ok(opened.clone()),
            Outcome::Failed(failure) => Err(failure.clone().into_error()),
        }
    }

    /// The opened catalog rows. The search runs once, at the first call, and
    /// clones share the result.
    ///
    /// # Errors
    /// Returns the lookup failure: a damaged file, a missing explicit path,
    /// or [`Error::CatalogUnavailable`] when nothing is found.
    pub fn rows(&self) -> Result<Arc<dyn RowSource>, Error> {
        Ok(self.opened()?.rows())
    }

    /// The catalog, built over the opened rows. All calls and all clones of
    /// this context share the objects that were already read.
    ///
    /// This gives access to objects (CRS, datum, metadata) and to searches
    /// through [`projrs_db::object_builder::ObjectCatalog::search`].
    ///
    /// # Errors
    /// As [`Self::rows`].
    pub fn catalog(&self) -> Result<ObjectCatalog<Arc<dyn RowSource>>, Error> {
        let rows = self.rows()?;
        let catalog = self.shared.catalog.get_or_init(|| ObjectCatalog::new(rows));
        Ok(catalog.clone())
    }

    /// Reads a PROJ string as a CRS, with the settings and the catalog of this
    /// context.
    ///
    /// The catalog is only opened for a string with `+init=`.
    ///
    /// # Errors
    /// As [`ProjStringReader::read`], and as [`Self::rows`] if a catalog file
    /// is there but cannot be used.
    pub fn read_proj_string(&self, text: &str) -> Result<Parsed<Crs>, Error> {
        let reader = ProjStringReader::new().with_settings(self.settings());
        if !ProjString::parse(text)?
            .steps
            .iter()
            .any(|step| step.is_init)
        {
            return Ok(reader.read(text)?);
        }
        match self.catalog() {
            Ok(catalog) => Ok(reader.with_catalog(&catalog).read(text)?),
            Err(Error::CatalogUnavailable) => Ok(reader.read(text)?),
            Err(problem) => Err(problem),
        }
    }

    /// Reads any text that names or describes an object: WKT, PROJJSON, a PROJ
    /// string, a code, a URN, a URL, or a name. See
    /// [`projrs_core::user_input`].
    ///
    /// As upstream, the catalog is not opened for a PROJ string without
    /// `+init=`.
    ///
    /// # Errors
    /// As [`UserInputReader::read`], and as [`Self::rows`] if a catalog file
    /// is there but cannot be used. A text that needs a catalog gives
    /// [`Error::CatalogUnavailable`] when none is found.
    pub fn create_from_user_input(&self, text: &str) -> Result<UserObject, Error> {
        let reader = UserInputReader::new().with_settings(self.settings());
        let needs_catalog = !text.contains("proj=") || text.contains("init=");
        if !needs_catalog {
            return Ok(reader.read(text)?);
        }
        match self.catalog() {
            Ok(catalog) => Ok(reader.with_catalog(&catalog).read(text)?),
            Err(Error::CatalogUnavailable) => reader.read(text).map_err(|error| match error {
                UserInputError::NoCatalog => Error::CatalogUnavailable,
                other => other.into(),
            }),
            Err(problem) => Err(problem),
        }
    }

    /// The path of the catalog file, or `None` for the embedded copy.
    ///
    /// # Errors
    /// As [`Self::rows`].
    pub fn database_path(&self) -> Result<Option<PathBuf>, Error> {
        match self.outcome() {
            Outcome::Found(_, found) => Ok(found.path.clone()),
            Outcome::Failed(failure) => Err(failure.clone().into_error()),
        }
    }

    /// One value of the catalog `metadata` table, such as `EPSG.VERSION`.
    ///
    /// A missing key is `None`, not an error.
    ///
    /// # Errors
    /// As [`Self::rows`].
    pub fn database_info(&self, key: &str) -> Result<Option<String>, Error> {
        let rows = self.rows()?;
        match rows.row(TableId::Metadata, &[Value::text(key)])? {
            Some(row) => Ok(match row.value(1) {
                Value::Text(text) => Some(text.to_string()),
                _ => None,
            }),
            None => Ok(None),
        }
    }

    /// The SQL statements that create the catalog tables.
    ///
    /// Only `proj.db` catalogs have them: a compact catalog is not SQL.
    ///
    /// # Errors
    /// As [`Self::rows`], and when the catalog is not `proj.db`.
    pub fn database_structure(&self) -> Result<Vec<String>, Error> {
        match self.opened()? {
            #[cfg(feature = "sqlite")]
            Opened::Sqlite(rows) => Ok(rows.structure()?),
            Opened::Other(_) => Err(Error::Database(DatabaseError::Structure {
                source: "a compact catalog holds no SQL statements"
                    .to_owned()
                    .into(),
            })),
        }
    }
}
