// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp
// Upstream: PROJ/src/iso19111/operation/projbasedoperation.cpp
// Upstream: PROJ/src/iso19111/internal.cpp

//! The epochs of a coordinate operation, as decimal years.
//!
//! Upstream keeps them as `optional<DataEpoch>` on every operation. A point
//! motion also reads them from its name, which ends in
//! ` from epoch <source> to epoch <target>`.

use super::{Conversion, ParameterValue, Transformation, codes};
use crate::CoreError;
use crate::coordinate_metadata::rounded_epoch;
use crate::error::ExportProblem;
use crate::number_format::format_number;

/// The epochs of the coordinates that an operation reads and gives, as decimal
/// years.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Epochs {
    pub(crate) source: Option<f64>,
    pub(crate) target: Option<f64>,
}

impl Epochs {
    pub(crate) const NONE: Self = Self {
        source: None,
        target: None,
    };

    /// The epochs as decimal years, if either is known.
    pub(crate) const fn new(source: Option<f64>, target: Option<f64>) -> Self {
        Self { source, target }
    }

    /// The epochs of the inverse.
    pub(crate) const fn swapped(self) -> Self {
        Self {
            source: self.target,
            target: self.source,
        }
    }

    /// The rounded years, with a missing one filled in from the other, as
    /// upstream's PROJ string exports do. Zero means there is no epoch.
    pub(crate) fn years(self) -> (f64, f64) {
        let mut source = self.source.map_or(0.0, rounded_epoch);
        let mut target = self.target.map_or(0.0, rounded_epoch);
        if source > 0.0 && target == 0.0 {
            target = source;
        } else if target > 0.0 && source == 0.0 {
            source = target;
        }
        (source, target)
    }
}

/// The start of the epochs in the name of a point motion.
const FROM_EPOCH: &str = " from epoch ";

/// The middle of the epochs in the name of a point motion.
const TO_EPOCH: &str = " to epoch ";

/// Reads the epochs from the end of a name, as upstream's `create` does. Both
/// are missing when the name has no such end.
pub(crate) fn epochs_from_name(name: &str) -> (Option<f64>, Option<f64>) {
    let Some(start) = name.find(FROM_EPOCH) else {
        return (None, None);
    };
    let rest = &name[start + FROM_EPOCH.len()..];
    let Some(middle) = rest.find(TO_EPOCH) else {
        return (None, None);
    };
    let source = leading_number(&rest[..middle]);
    let target = leading_number(&rest[middle + TO_EPOCH.len()..]);
    match (source, target) {
        (Some(source), Some(target)) => (Some(source), Some(target)),
        _ => (None, None),
    }
}

/// The number at the start of a text.
fn leading_number(text: &str) -> Option<f64> {
    let is_part = |next: char| next.is_ascii_digit() || matches!(next, '.' | '+' | '-');
    let end = text.find(|next| !is_part(next)).unwrap_or(text.len());
    text.get(..end)?.parse().ok()
}

/// The name of a point motion between two epochs, as upstream's
/// `cloneWithEpochs` writes it: the whole name with the epochs added.
pub(crate) fn point_motion_name(name: &str, source: f64, target: f64) -> String {
    let mut named = name.to_owned();
    named.push_str(FROM_EPOCH);
    named.push_str(&format_number(rounded_epoch(source)));
    named.push_str(TO_EPOCH);
    named.push_str(&format_number(rounded_epoch(target)));
    named
}

/// The name of the inverse of a point motion, as upstream's `inverse` writes
/// it: the name without the old epochs, with the swapped ones added.
pub(crate) fn inverse_point_motion_name(name: &str, source: f64, target: f64) -> String {
    let base = name.find(FROM_EPOCH).map_or(name, |at| &name[..at]);
    point_motion_name(base, source, target)
}

/// The inverse of a point motion, as upstream's `PointMotionOperation::inverse`
/// makes it: a copy with the epochs swapped and the name rewritten. Without a
/// source epoch, a plain copy.
pub(crate) fn point_motion_inverse(motion: &Transformation) -> Transformation {
    let mut inverse = motion.clone();
    if let Some(source) = motion.epochs().source {
        let target = motion.epochs().target;
        inverse.set_epochs(Epochs {
            source: target,
            target: Some(source),
        });
        // Upstream reads a missing epoch as zero here.
        let source_year = target.map_or(0.0, rounded_epoch);
        let target_year = rounded_epoch(source);
        let named = inverse_point_motion_name(motion.properties().name(), source_year, target_year);
        *inverse.properties_mut() = motion.properties().clone().with_name(named);
    }
    inverse
}

/// EPSG codes of the methods of a point motion.
pub(crate) const POINT_MOTION_METHODS: [i32; 3] = [
    codes::METHOD_POINT_MOTION_BY_GRID_CANADA_NTV2_VEL,
    codes::METHOD_POINT_MOTION_GEOG3D_NEU_NTV2_VEL,
    codes::METHOD_POINT_MOTION_GEOCEN_NEU_GRAVSOFT,
];

/// Whether the method moves points over time with a velocity grid.
pub(crate) fn is_point_motion_method(code: Option<i32>) -> bool {
    code.is_some_and(|code| POINT_MOTION_METHODS.contains(&code))
}

/// The file with the velocities of a point motion, if the method is known and
/// the parameter is a file. The geocentric method names another file.
pub(crate) fn velocity_grid_file(conversion: &Conversion) -> Option<String> {
    let method = conversion.method().epsg_code()?;
    if !is_point_motion_method(Some(method)) {
        return None;
    }
    let code = if method == codes::METHOD_POINT_MOTION_GEOCEN_NEU_GRAVSOFT {
        codes::PARAMETER_POINT_MOTION_VELOCITY_NORTH_GRID_FILE
    } else {
        codes::PARAMETER_POINT_MOTION_VELOCITY_GRID_FILE
    };
    match conversion.value(code)? {
        ParameterValue::FileName(name) if !name.is_empty() => Some(name.clone()),
        _ => None,
    }
}

/// The error when a point motion has no source epoch, as upstream reports it.
pub(crate) fn missing_source_epoch() -> CoreError {
    CoreError::InvalidOperation {
        reason: "a point motion needs a source coordinate epoch",
    }
}

/// The error when a point motion has no target epoch, as upstream reports it.
pub(crate) fn missing_target_epoch() -> CoreError {
    CoreError::InvalidOperation {
        reason: "a point motion needs a target coordinate epoch",
    }
}

/// The error when a point motion has no velocity grid, as upstream reports it.
pub(crate) fn missing_velocity_grid() -> CoreError {
    CoreError::InvalidOperation {
        reason: "a point motion needs a velocity grid file parameter",
    }
}

/// The error when a point motion is written as an old PROJ string.
pub(crate) fn proj4_point_motion() -> CoreError {
    ExportProblem::UnsupportedConversion.into()
}
