// Upstream: PROJ/src/transformations/defmodel.cpp

//! `defmodel`: deformation models, which a JSON file describes.

pub mod evaluator;
pub mod file;
mod grid;
pub mod time;

use projrs_core::crs::Crs;
use projrs_core::user_input::UserObject;
use projrs_core::{Coord, TransformError};
use projrs_grids::read_whole;

use crate::OperationError;
use crate::frame::Frame;
use crate::operation::Resources;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};
use evaluator::Evaluator;
use file::MasterFile;
use grid::FileGrids;

/// Larger master files are refused.
const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug)]
struct DeformationModel {
    evaluator: Evaluator,
    grids: FileGrids,
}

impl DeformationModel {
    fn run(&self, coord: Coord, is_forward: bool) -> Result<Coord, TransformError> {
        if coord.t == f64::INFINITY {
            return Err(TransformError::MissingTime);
        }
        let point = [coord.x, coord.y, coord.z];
        let [x, y, z] = if is_forward {
            self.evaluator.forward(&self.grids, point, coord.t)?
        } else {
            self.evaluator.inverse(&self.grids, point, coord.t)?
        };
        Ok(Coord { x, y, z, ..coord })
    }
}

impl Kernel for DeformationModel {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.run(coord, true)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.run(coord, false)
    }
}

/// Whether the definition CRS has longitudes and latitudes. A text that cannot be
/// read counts as geographic, as upstream does.
fn is_geographic(definition: &str, resources: &dyn Resources) -> bool {
    match resources.read_definition(definition) {
        Some(UserObject::Crs(Crs::Geodetic(crs))) => crs.is_geographic(),
        Some(_) => false,
        None => true,
    }
}

pub(crate) fn create(
    parameters: &Parameters,
    frame: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let name = parameters
        .text("model")
        .ok_or(OperationError::MissingParameter { parameter: "model" })?;
    let invalid = |problem| OperationError::InvalidModel {
        file: name.to_owned(),
        problem,
    };
    let files = resources.grid_files();
    let file = files.open(name)?;
    let content = read_whole(file.as_ref(), MAX_FILE_BYTES)?;
    let model = MasterFile::parse(&content).map_err(invalid)?;
    let is_geographic = is_geographic(&model.definition_crs, resources);
    let grids = FileGrids::new(&model, &files);
    let evaluator = Evaluator::new(model, &frame.ellipsoid, is_geographic).map_err(invalid)?;
    let units = if is_geographic {
        Units::Radians
    } else {
        Units::Projected
    };
    Ok(Setup::new(
        DeformationModel { evaluator, grids },
        units,
        units,
    ))
}
