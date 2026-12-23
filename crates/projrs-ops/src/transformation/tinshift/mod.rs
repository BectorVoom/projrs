// Upstream: PROJ/src/transformations/tinshift.cpp

//! `tinshift`: shifts that triangles give, from a JSON or GeoPackage file.

mod evaluator;
mod file;
mod quadtree;

use projrs_grids::read_whole;

use crate::OperationError;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::Parameters;
use crate::step::{Setup, Units};

use self::evaluator::TinShift;
use self::file::Triangulation;

/// Larger files are refused, so that they cannot fill the memory.
const MAX_FILE_SIZE: usize = 100 * 1024 * 1024;

pub(crate) fn create(
    parameters: &Parameters,
    _frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let filename = parameters
        .text("file")
        .ok_or(OperationError::MissingParameter { parameter: "file" })?;

    let files = resources.grid_files();
    let file = files.open(filename)?;
    let content = read_whole(file.as_ref(), MAX_FILE_SIZE)?;
    let invalid = |problem| OperationError::InvalidModel {
        file: filename.to_owned(),
        problem,
    };
    let parsed = if filename.ends_with(".gpkg") || filename.ends_with(".GPKG") {
        let tables = resources.read_geopackage(&content).map_err(invalid)?;
        Triangulation::from_tables(&tables).map_err(invalid)?
    } else {
        let text = std::str::from_utf8(&content).map_err(|error| invalid(error.to_string()))?;
        Triangulation::from_json(text).map_err(invalid)?
    };
    Ok(Setup::new(TinShift::new(parsed), Units::Any, Units::Any))
}
