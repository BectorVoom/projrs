// Upstream: PROJ/src/iso19111/operation/oputils.cpp
// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The area, accuracy, grids, and PROJ string of an operation.

use std::collections::BTreeSet;

use projrs_core::conversion::{CoordinateOperation, OperationMethod, ParameterValue};
use projrs_core::crs::Crs;
use projrs_core::float_math;
use projrs_core::metadata::Extent;
use projrs_core::proj_string::ProjString;
use projrs_core::proj_string::writer::ProjStringExport;
use projrs_core::proj_string::writer::{ProjStringOptions, ProjStringWriter};
use projrs_core::unit::UnitOfMeasure;

/// Whether an operation is a conversion, maybe used backwards.
pub(super) fn is_conversion(operation: &CoordinateOperation) -> bool {
    match operation {
        CoordinateOperation::Conversion(_) => true,
        CoordinateOperation::Inverse(forward) => is_conversion(forward),
        _ => false,
    }
}

/// The steps of a concatenated operation.
pub(super) fn steps(operation: &CoordinateOperation) -> Option<&[CoordinateOperation]> {
    match operation {
        CoordinateOperation::Concatenated(chain) => Some(chain.operations()),
        _ => None,
    }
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

/// An area of use, or `Disjoint` if the areas of the steps have nothing in
/// common.
pub(super) enum Area {
    Unknown,
    Known(Extent),
    Disjoint,
}

impl Area {
    pub fn known(self) -> Option<Extent> {
        match self {
            Self::Known(extent) => Some(extent),
            _ => None,
        }
    }
}

/// Upstream's `getExtent` of an operation. A conversion is used everywhere.
pub(super) fn area_of(operation: &CoordinateOperation) -> Area {
    if is_conversion(operation) {
        return Area::Known(Extent::world());
    }
    if let Some(domain) = operation.domains().first() {
        return domain
            .domain_of_validity()
            .map_or(Area::Unknown, |extent| Area::Known(extent.clone()));
    }
    steps(operation).map_or(Area::Unknown, common_area)
}

pub(super) fn extent_of(operation: &CoordinateOperation) -> Option<Extent> {
    area_of(operation).known()
}

/// The common area of the steps.
pub(super) fn common_area(operations: &[CoordinateOperation]) -> Area {
    let mut common: Option<Extent> = None;
    for operation in operations {
        match area_of(operation) {
            Area::Disjoint => return Area::Disjoint,
            Area::Unknown => {}
            Area::Known(extent) => {
                common = match common {
                    None => Some(extent),
                    Some(common) => match common.intersection(&extent) {
                        Some(both) => Some(both),
                        None => return Area::Disjoint,
                    },
                }
            }
        }
    }
    common.map_or(Area::Unknown, Area::Known)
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

/// Upstream's `getAccuracy`: in metres, or -1 if it is not known.
pub(super) fn accuracy(operation: &CoordinateOperation) -> f64 {
    if is_conversion(operation) {
        return 0.0;
    }
    match operation.accuracies().first() {
        Some(accuracy) => accuracy.value().trim().parse().unwrap_or(-1.0),
        None => steps(operation).map_or(-1.0, sum_of_accuracies),
    }
}

/// The accuracy of operations that are used one after the other.
pub(super) fn sum_of_accuracies(operations: &[CoordinateOperation]) -> f64 {
    const ENSEMBLE_ETRS89: f64 = 0.1;
    let mut total = -1.0;
    let mut next = None;
    let mut rest = operations.iter().peekable();
    while let Some(operation) = rest.next() {
        let own = next.take().unwrap_or_else(|| accuracy(operation));
        if own < 0.0 {
            return -1.0;
        }
        if total < 0.0 {
            total = 0.0;
        }
        if own > 0.0
            && let Some(following) = rest.peek()
        {
            let other = accuracy(following);
            if other >= 0.0 {
                next = Some(other);
            }
            // Two changes between realizations of ETRS89 count once.
            if other > 0.0
                && own.max(other) <= ENSEMBLE_ETRS89
                && is_within_etrs89(operation, following)
                && [operation, following]
                    .iter()
                    .any(|step| proj_string(step).as_deref() == Some("+proj=noop"))
            {
                total += own.max(other);
                next = None;
                rest.next();
                continue;
            }
        }
        total += own;
    }
    total
}

fn is_within_etrs89(first: &CoordinateOperation, second: &CoordinateOperation) -> bool {
    let (Some(from), Some(middle), Some(to)) =
        (first.source_crs(), first.target_crs(), second.target_crs())
    else {
        return false;
    };
    let middle = middle.properties().name();
    (middle == "ETRS89" || middle.starts_with("ETRF"))
        && from.properties().name().starts_with("ETRS89-")
        && to.properties().name().starts_with("ETRS89-")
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

/// Whether an operation needs the epoch of each coordinate. Without one, a
/// time-dependent Helmert transformation uses its central epoch. An operation
/// that knows the epoch of its source coordinates does not need it.
#[must_use]
pub fn requires_input_time(operation: &CoordinateOperation) -> bool {
    operation.source_epoch().is_none() && is_time_using(operation)
}

/// Upstream's flag, before the source epoch of the operation is taken into
/// account. An inverse takes the flag of its forward operation.
fn is_time_using(operation: &CoordinateOperation) -> bool {
    match operation {
        CoordinateOperation::Transformation(operation)
        | CoordinateOperation::PointMotion(operation) => is_time_dependent(operation.method()),
        CoordinateOperation::Concatenated(operation) => {
            operation.operations().iter().any(requires_input_time)
        }
        CoordinateOperation::Inverse(forward) => is_time_using(forward),
        CoordinateOperation::ProjBased(operation) => {
            ProjString::parse(operation.proj_string()).is_ok_and(|text| steps_need_time(&text))
        }
        _ => false,
    }
}

/// Upstream's `PROJStringFormatter::requiresPerCoordinateInputTime`.
fn steps_need_time(text: &ProjString) -> bool {
    for step in &text.steps {
        let has = |key: &str| step.parameters.iter().any(|found| found.key == key);
        match step.name.as_str() {
            "set" if !step.is_inverted && has("v_4") => return false,
            "helmert" | "deformation" if has("t_epoch") => return true,
            "defmodel" => return true,
            _ => {}
        }
    }
    false
}

fn is_time_dependent(method: &OperationMethod) -> bool {
    let name = method.properties().name().to_ascii_lowercase();
    name.contains("time dependent")
        || name.contains("time-dependent")
        || matches!(method.epsg_code(), Some(1053..=1058))
}
