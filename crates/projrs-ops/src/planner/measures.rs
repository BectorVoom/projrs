// Upstream: PROJ/src/iso19111/operation/oputils.cpp
// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The area, accuracy, grids, and PROJ string of an operation.

use std::collections::BTreeSet;

pub(super) use projrs_core::conversion::join::{
    Area, accuracy, area_of, common_area, sum_of_accuracies,
};
use projrs_core::conversion::{CoordinateOperation, ParameterValue};
use projrs_core::crs::Crs;
use projrs_core::float_math;
use projrs_core::metadata::Extent;
use projrs_core::proj_string::ProjString;
use projrs_core::proj_string::writer::ProjStringExport;
use projrs_core::proj_string::writer::{ProjStringOptions, ProjStringWriter};
use projrs_core::unit::UnitOfMeasure;

/// Whether an operation is a conversion, maybe used backwards.
pub(super) fn is_conversion(operation: &CoordinateOperation) -> bool {
    operation.is_conversion()
}

/// The steps of a concatenated operation.
pub(super) fn steps(operation: &CoordinateOperation) -> Option<&[CoordinateOperation]> {
    operation.steps()
}

/// The PROJ string, or `None` if the operation has none.
pub(super) fn proj_string(operation: &CoordinateOperation) -> Option<String> {
    operation.to_proj_string(&ProjStringOptions::new()).ok()
}

/// The number of steps that a PROJ string has when it is written again.
pub(super) fn proj_writer(text: &str) -> Option<ProjStringWriter> {
    let string = ProjString::parse(text).ok()?;
    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    writer.ingest(&string);
    Some(writer)
}

pub(super) fn extent_of(operation: &CoordinateOperation) -> Option<Extent> {
    area_of(operation).known()
}

/// The area of use of a CRS.
pub(super) fn crs_extent(crs: &Crs) -> Option<Extent> {
    if let Some(domain) = crs.domains().first() {
        return domain.domain_of_validity().cloned();
    }
    match crs {
        Crs::Bound(bound) => crs_extent(bound.base()),
        _ => None,
    }
}

/// As [`crs_extent`], with the common area of the parts of a compound CRS. The
/// second value says whether that was needed.
pub(super) fn crs_extent_or_parts(crs: &Crs) -> (Option<Extent>, bool) {
    if let Some(extent) = crs_extent(crs) {
        return (Some(extent), false);
    }
    let Crs::Compound(compound) = crs else {
        return (None, false);
    };
    let mut common: Option<Extent> = None;
    for component in compound.components() {
        if let Some(extent) = crs_extent(component) {
            common = match common {
                Some(common) => common.intersection(&extent),
                None => Some(extent),
            };
        }
    }
    (common, true)
}

/// A number for the size of an area.
pub(super) fn pseudo_area(extent: Option<&Extent>) -> f64 {
    let Some(area) = extent.and_then(|extent| extent.geographic_elements().first()) else {
        return 0.0;
    };
    let east = if area.west() > area.east() {
        area.east() + 360.0
    } else {
        area.east()
    };
    let sine = |degrees: f64| float_math::sin(degrees * UnitOfMeasure::DEGREE.conversion_to_si());
    (east - area.west()) * (sine(area.north()) - sine(area.south()))
}

/// The names of the grid files that an operation reads.
#[must_use]
pub fn grid_names(operation: &CoordinateOperation) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    add_grid_names(operation, &mut names);
    names
}

fn add_grid_names(operation: &CoordinateOperation, names: &mut BTreeSet<String>) {
    let values = match operation {
        CoordinateOperation::Conversion(operation) => operation.conversion().values(),
        CoordinateOperation::Transformation(operation)
        | CoordinateOperation::PointMotion(operation) => operation.values(),
        CoordinateOperation::Concatenated(chain) => {
            for step in chain.operations() {
                add_grid_names(step, names);
            }
            return;
        }
        CoordinateOperation::Inverse(forward) => return add_grid_names(forward, names),
        CoordinateOperation::ProjBased(operation) => {
            if let Some(writer) = proj_writer(operation.proj_string()) {
                names.extend(writer.used_grid_names());
            }
            return;
        }
        _ => return,
    };
    for value in values {
        if let ParameterValue::FileName(files) = &value.value {
            names.extend(files.split(',').map(str::to_owned));
        }
    }
}

/// See [`CoordinateOperation::requires_input_time`].
#[must_use]
pub fn requires_input_time(operation: &CoordinateOperation) -> bool {
    operation.requires_input_time()
}
