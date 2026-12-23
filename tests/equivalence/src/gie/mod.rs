// Upstream: PROJ/src/apps/gie.cpp

//! Runs upstream `.gie` test files, as `gie.cpp` does.
//!
//! A block whose operation names a `+proj` that is not ported yet, or that
//! needs a grid, the network, or a CRS definition, is counted as waiting with
//! its reason. Every other block must pass.

mod block;
pub mod compare;

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use block::{run_all, run_file};
use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_core::triangulation::TriangleTables;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile};
use projrs_ops::{OperationError, Resources, operations};
use projrs_test_support::data_file;
/// Operations that may wait because they are not ported yet.
///
/// A block that waits for another reason fails the test. When an operation is
/// ported, its blocks run without a change here.
pub const WAITING_OPERATIONS: &[&str] = &[
    "adams_hemi",
    "adams_ws1",
    "adams_ws2",
    "affine",
    "airocean",
    "airy",
    "aitoff",
    "alsk",
    "apian",
    "august",
    "bacon",
    "bertin1953",
    "bipc",
    "boggs",
    "bonne",
    "calcofi",
    "cc",
    "ccon",
    "cea",
    "chamb",
    "collg",
    "comill",
    "crast",
    "denoy",
    "dsea",
    "eck1",
    "eck2",
    "eck3",
    "eck4",
    "eck5",
    "eck6",
    "eqdc",
    "euler",
    "fahey",
    "fouc",
    "fouc_s",
    "gall",
    "geogoffset",
    "geos",
    "gins8",
    "gn_sinu",
    "gnom",
    "goode",
    "gs48",
    "gs50",
    "gstmerc",
    "guyou",
    "hammer",
    "hatano",
    "healpix",
    "helmert",
    "hourglass",
    "igh",
    "igh_o",
    "imoll",
    "imoll_o",
    "imw_p",
    "interrupted",
    "isea",
    "ivea",
    "kav5",
    "kav7",
    "krovak",
    "labrd",
    "lagrng",
    "larr",
    "lask",
    "lcca",
    "lee_os",
    "loxim",
    "lsat",
    "mbt_fps",
    "mbt_s",
    "mbtfpp",
    "mbtfpq",
    "mbtfps",
    "mil_os",
    "mill",
    "misrsom",
    "mod_krovak",
    "moll",
    "molobadekas",
    "murd1",
    "murd2",
    "murd3",
    "natearth",
    "natearth2",
    "nell",
    "nell_h",
    "nicol",
    "nsper",
    "nzmg",
    "ob_tran",
    "ocea",
    "oea",
    "ortel",
    "ortho",
    "patterson",
    "pconic",
    "peirce_q",
    "poly",
    "putp1",
    "putp2",
    "putp3",
    "putp3p",
    "putp4p",
    "putp5",
    "putp5p",
    "putp6",
    "putp6p",
    "qsc",
    "qua_aut",
    "rhealpix",
    "robin",
    "rouss",
    "rpoly",
    "s2",
    "sinu",
    "som",
    "spilhaus",
    "tcc",
    "tcea",
    "times",
    "tissot",
    "tobmerc",
    "tpeqd",
    "tpers",
    "tsea",
    "unitconvert",
    "urm5",
    "urmfps",
    "vandg",
    "vandg2",
    "vandg3",
    "vandg4",
    "vitk1",
    "wag1",
    "wag2",
    "wag3",
    "wag4",
    "wag5",
    "wag6",
    "wag7",
    "weren",
    "wink1",
    "wink2",
    "wintri",
];

/// One block that was not run, with why.
#[derive(Clone, Debug)]
pub struct WaitingBlock {
    /// Line number of the `operation` command.
    pub lineno: usize,
    /// The operation that was not run.
    pub operation: String,
    /// Why the block waits, such as an operation name or `grid:name`.
    pub reason: String,
}

/// What running one `.gie` file found.
#[derive(Debug, Default)]
pub struct FileSummary {
    /// File name without directories.
    pub file: String,
    /// Passed `expect` and `roundtrip` checks.
    pub passed: usize,
    /// Skipped `expect` and `roundtrip` checks.
    pub skipped: usize,
    /// Blocks that were not run.
    pub waiting: Vec<WaitingBlock>,
    /// Failed checks, each with file, line, and detail.
    pub failures: Vec<String>,
}

/// Directory with the upstream `.gie` files.
#[must_use]
pub fn gie_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test/gie")
}

/// Directory with the upstream `.gigs` files.
#[must_use]
pub fn gigs_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test/gigs")
}

/// All `.gie` and `.gigs` files, sorted by name. Files ending in `.failing`
/// are upstream's known failures and are left out.
#[must_use]
pub fn gie_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for directory in [gie_directory(), gigs_directory()] {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if (name.ends_with(".gie") || name.ends_with(".gigs")) && path.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Files that `+init=` and `+grids=` read: `PROJ/data` and `PROJ/test`.
#[derive(Clone, Debug, Default)]
pub(crate) struct GieResources {
    roots: Vec<PathBuf>,
    cache: Arc<BlockCache>,
}

/// Whether a grid is in this repository.
fn has_grid(name: &str) -> bool {
    name == "null" || data_file(name).is_some()
}

impl GridFiles for GieResources {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        if let Some(path) = data_file(name)
            && let Ok(file) = StdFileSystem.open(&path, Access::Read)
        {
            return Ok(Arc::new(LocalFile::new(name.to_owned(), file)));
        }
        Err(GridError::NotFound {
            name: name.to_owned(),
        })
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

impl GieResources {
    pub(crate) fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ");
        Self {
            roots: vec![root.join("data"), root.join("test")],
            cache: Arc::default(),
        }
    }
}

impl Resources for GieResources {
    fn read_definition(&self, text: &str) -> Option<UserObject> {
        // These tests have no database. Only the kind of the CRS matters here.
        let text = match text {
            "EPSG:2193" => "+proj=tmerc +lon_0=173 +k=0.9996 +ellps=GRS80 +type=crs",
            text => text,
        };
        UserInputReader::new().read(text).ok()
    }

    fn read_geopackage(&self, content: &[u8]) -> Result<TriangleTables, String> {
        projrs_db::geopackage::read_triangulation(content).map_err(|error| error.to_string())
    }

    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }

    fn init_words(&self, name: &str) -> Result<Vec<String>, OperationError> {
        let missing = || OperationError::ResourceNotFound {
            name: name.to_owned(),
        };
        let (file, section) = name.split_once(':').ok_or_else(missing)?;
        for root in &self.roots {
            let path = root.join(file);
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(words) = projrs_core::proj_string::init_file_words(&content, section) {
                return Ok(words);
            }
        }
        Err(missing())
    }
}
/// The first grid that a datum shifts with, if any.
pub(crate) fn datum_grids(id: &str) -> Option<&str> {
    let datum = projrs_core::datum::PROJ_DATUMS
        .iter()
        .find(|datum| datum.id == id)?;
    for key in ["nadgrids=", "geoidgrids="] {
        if let Some(names) = datum.definition.split(key).nth(1) {
            let names = names.split_whitespace().next().unwrap_or_default();
            if let Some(name) = names
                .split(',')
                .map(|name| name.trim_start_matches('@'))
                .find(|name| !name.is_empty() && !has_grid(name))
            {
                return Some(name);
            }
        }
    }
    None
}

/// Why a block waits without running, or `None` if it should run.
pub(crate) fn static_waiting_reason(definition: &str) -> Option<String> {
    // A URN names a coordinate operation of the database, which needs the
    // transformer of a later phase.
    let trimmed = definition.trim_start();
    if !definition.contains('=')
        && trimmed
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("urn:"))
    {
        return Some("crs:".to_owned() + trimmed);
    }
    for word in definition.split_whitespace() {
        if let Some(name) = word.strip_prefix("proj=")
            && name != "pipeline"
            && operations().all(|known| known.name != name)
        {
            return Some(name.to_owned());
        }
        if word.starts_with("init=") {
            let target = word.trim_start_matches("init=");
            if target.starts_with("epsg:") || target.starts_with("IGNF:") {
                return Some("crs:".to_owned() + target);
            }
        }
        if word.starts_with("nadgrids=") || word.starts_with("geoidgrids=") {
            let names = word.split_once('=').map_or("", |(_, names)| names);
            if let Some(name) = names
                .split(',')
                .map(|name| name.trim_start_matches('@'))
                .find(|name| !name.is_empty() && !has_grid(name))
            {
                return Some("grid:".to_owned() + name);
            }
            continue;
        }
        if let Some(id) = word.strip_prefix("datum=") {
            if let Some(grids) = datum_grids(id) {
                return Some("grid:".to_owned() + grids);
            }
            continue;
        }
        if word.contains("file=fi_nls_") || word.contains("http://") || word.contains("https://") {
            return Some("network".to_owned());
        }
    }
    None
}
/// Checks the waiting blocks of a summary.
///
/// A block that waits for an operation outside [`WAITING_OPERATIONS`], or for
/// a grid, a CRS, or the network without such a need, is unexpected.
#[must_use]
pub fn unexpected_waits(summary: &FileSummary) -> Vec<String> {
    let mut problems = Vec::new();
    for waiting in &summary.waiting {
        if WAITING_OPERATIONS.contains(&waiting.reason.as_str()) {
            continue;
        }
        if waiting.reason.starts_with("grid:")
            || waiting.reason.starts_with("crs:")
            || waiting.reason == "network"
            || waiting.reason == "crs"
        {
            continue;
        }
        problems.push(format!(
            "{}:{}: unexpected wait for `{}` in `{}`",
            summary.file, waiting.lineno, waiting.reason, waiting.operation
        ));
    }
    problems
}
