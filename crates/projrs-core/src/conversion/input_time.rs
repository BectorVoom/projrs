// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp

//! Whether an operation needs the time of each coordinate.

use super::{CoordinateOperation, OperationMethod, Transformation};
use crate::proj_string::ProjString;

impl Transformation {
    /// Whether the method changes with time, so that each coordinate has its
    /// own result.
    #[must_use]
    pub fn requires_input_time(&self) -> bool {
        is_time_dependent(self.method())
    }
}

impl CoordinateOperation {
    /// Whether an operation needs the epoch of each coordinate. Without one, a
    /// time-dependent Helmert transformation uses its central epoch. An
    /// operation that knows the epoch of its source coordinates does not need
    /// it.
    ///
    /// Upstream: `requiresPerCoordinateInputTime`.
    #[must_use]
    pub fn requires_input_time(&self) -> bool {
        self.source_epoch().is_none() && is_time_using(self)
    }
}

/// Upstream's flag, before the source epoch of the operation is taken into
/// account. An inverse takes the flag of its forward operation.
fn is_time_using(operation: &CoordinateOperation) -> bool {
    match operation {
        CoordinateOperation::Transformation(operation)
        | CoordinateOperation::PointMotion(operation) => is_time_dependent(operation.method()),
        CoordinateOperation::Concatenated(operation) => operation
            .operations()
            .iter()
            .any(CoordinateOperation::requires_input_time),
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
