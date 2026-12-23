// Upstream: PROJ/src/info.cpp
// Upstream: PROJ/src/grids.cpp

//! Facts about the library, init files, and grid files.

use std::path::PathBuf;

use projrs_core::proj_string::init_file_words;
use projrs_grids::{Extent, GridError, GridKind, Horizontal, Vertical};

use crate::{Context, Error};

/// The version of upstream PROJ that this library is ported from.
pub const PROJ_VERSION: &str = "9.10.0";

/// Where the definitions of an init file come from.
///
/// Upstream: `PJ_INIT_INFO`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InitInfo {
    /// The authority of the definitions, such as `EPSG`.
    pub origin: Option<String>,
    /// The version of the definitions.
    pub version: Option<String>,
    /// The date of the last change.
    pub last_update: Option<String>,
}

impl Context {
    /// Describes the init file `name`, or returns `None` if it does not exist.
    ///
    /// The section `<metadata>` of the file has the facts. Without a file,
    /// `epsg`, `EPSG`, and `IGNF` mean the catalog.
    ///
    /// Upstream: `proj_init_info`.
    ///
    /// # Errors
    /// Returns an error if the catalog is needed but cannot be read.
    pub fn init_info(&self, name: &str) -> Result<Option<InitInfo>, Error> {
        if let Some(content) = self.settings().read_file(name) {
            let content = String::from_utf8_lossy(&content);
            let words = init_file_words(&content, "metadata").unwrap_or_default();
            return Ok(Some(InitInfo {
                origin: value(&words, "origin"),
                version: value(&words, "version"),
                last_update: value(&words, "lastupdate"),
            }));
        }
        let authority = match name {
            "epsg" | "EPSG" => "EPSG",
            "IGNF" => "IGNF",
            _ => return Ok(None),
        };
        Ok(Some(InitInfo {
            origin: Some(authority.to_owned()),
            version: self.database_info(&format!("{authority}.VERSION"))?,
            last_update: self.database_info(&format!("{authority}.DATE"))?,
        }))
    }
}

/// Facts about a grid file.
///
/// Upstream: `PJ_GRID_INFO`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GridFileInfo {
    /// The path, or `None` for a file on a server and for the grid `null`.
    pub path: Option<PathBuf>,
    /// The format: `gtx`, `ntv1`, `ntv2`, `ctable2`, `gtiff`, or `null`.
    pub format: &'static str,
    /// The number of columns of the first grid.
    pub width: usize,
    /// The number of rows of the first grid.
    pub height: usize,
    /// The area of the first grid.
    pub extent: Extent,
}

impl Context {
    /// Opens a grid file and describes its first grid.
    ///
    /// Upstream: `proj_grid_info`.
    ///
    /// # Errors
    /// Returns an error if the file is missing or is neither a grid with shifts of the
    /// height nor one with shifts of longitude and latitude.
    pub fn grid_info(&self, name: &str) -> Result<GridFileInfo, GridError> {
        self.describe_grid::<Vertical>(name)
            .or_else(|_| self.describe_grid::<Horizontal>(name))
    }

    fn describe_grid<K: GridKind>(&self, name: &str) -> Result<GridFileInfo, GridError> {
        let set = K::open(self, name)?;
        let grid = set.grids().first().ok_or(GridError::NotFound {
            name: name.to_owned(),
        })?;
        Ok(GridFileInfo {
            path: self.find_grid(name),
            format: set.format(),
            width: grid.width(),
            height: grid.height(),
            extent: *grid.extent(),
        })
    }
}

/// The value of the first parameter with a name, without its quotes.
fn value(words: &[String], name: &str) -> Option<String> {
    let value = words.iter().find_map(|word| {
        let (key, value) = word.split_once('=')?;
        (key == name).then_some(value)
    })?;
    let quoted = value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'));
    Some(quoted.map_or_else(|| value.to_owned(), |inner| inner.replace("\"\"", "\"")))
}
