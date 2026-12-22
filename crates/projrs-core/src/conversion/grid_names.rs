// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Replaces the grid file names of an authority with the names of the files
//! that PROJ distributes.

use std::sync::Arc;

use super::{
    CoordinateOperation, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterValue, Transformation, codes,
};
use crate::CoreError;
use crate::crs::Crs;
use crate::object::ObjectProperties;

/// What PROJ uses instead of a grid file of an authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GridAlternative {
    /// The name of the file.
    pub name: String,
    /// The format, such as `GTiff`.
    pub format: String,
    /// Whether the file gives the opposite direction.
    pub is_inverse: bool,
}

const NADCON5_2D: i32 = 1074;
const NADCON5_3D: i32 = 1075;
const NTV1: i32 = 9614;
const VERTCON: i32 = 9658;
/// Geocentric translations from a grid and from velocities.
const TRANSLATIONS_AND_VELOCITIES: i32 = 1142;
const GEOCENTRIC_TRANSLATION_FILE: i32 = 8727;
const VELOCITY_FILE: i32 = 1050;
const NORTH_VELOCITY_FILE: i32 = 1072;
const VERTICAL_OFFSET_FILE: i32 = 8732;
const GEOID_DIFFERENCE_FILE: i32 = 1063;
const TIN_FILE: i32 = 1064;
/// Vertical grids with the methods of one file of offsets.
const VERTICAL_GRID_METHODS: [i32; 9] = [1071, 1080, 1084, 1085, 1101, 1112, 1126, 1129, VERTCON];
const THREE_DIFFERENCES_FILE: &str = "Latitude, longitude and ellipsoidal height difference file";

/// Returns a transformation with the grid names that PROJ uses. It is
/// unchanged if no other names are known. `find` gives the alternative of a
/// grid file, if there is one.
///
/// # Errors
/// Returns an error if the source cannot be read, or if PROJ cannot use a file
/// that gives the opposite direction.
pub fn substitute_grid_names<E: From<CoreError>>(
    transformation: Transformation,
    find: &impl Fn(&str) -> Result<Option<GridAlternative>, E>,
) -> Result<CoordinateOperation, E> {
    let found = horizontal(&transformation, find)?;
    if let Some(found) = found {
        return Ok(found);
    }
    let code = transformation.method().epsg_code().unwrap_or(0);
    // The NKG methods keep their other parameters.
    if matches!(code, 1143 | 1144) {
        return keep_parameters(transformation, &[VELOCITY_FILE], find);
    }
    if code == TRANSLATIONS_AND_VELOCITIES {
        let files = [GEOCENTRIC_TRANSLATION_FILE, VELOCITY_FILE];
        return keep_parameters(transformation, &files, find);
    }
    if let Some((parameter, may_invert)) = file_parameter(&transformation, code)
        && let Some(file) = file_name(&transformation, parameter)
        && let Some(found) = find(file)?
    {
        let is_same = file == found.name;
        // A vertical offset file may give the opposite direction.
        if found.is_inverse && (!may_invert || is_same) {
            return Err(not_supported().into());
        }
        if is_same {
            return Ok(CoordinateOperation::Transformation(transformation));
        }
        let values = known_value(parameter, found.name).into_iter().collect();
        let method = similar_method(transformation.method());
        return Ok(replaced(&transformation, method, values, found.is_inverse));
    }
    Ok(CoordinateOperation::Transformation(transformation))
}

/// Returns a point motion with the grid names that PROJ uses.
///
/// # Errors
/// Returns an error if the source cannot be read.
pub fn substitute_velocity_grid<E>(
    motion: Transformation,
    find: &impl Fn(&str) -> Result<Option<GridAlternative>, E>,
) -> Result<CoordinateOperation, E> {
    let parameter = match motion.method().epsg_code() {
        Some(1139) => NORTH_VELOCITY_FILE,
        Some(1070 | 1141) => VELOCITY_FILE,
        _ => return Ok(CoordinateOperation::PointMotion(motion)),
    };
    let Some(file) = file_name(&motion, parameter) else {
        return Ok(CoordinateOperation::PointMotion(motion));
    };
    match find(file)? {
        Some(found) if found.name != file => {
            let values = known_value(parameter, found.name).into_iter().collect();
            let method = similar_method(motion.method());
            let replaced = replaced(&motion, method, values, false);
            Ok(match replaced {
                CoordinateOperation::Transformation(motion) => {
                    CoordinateOperation::PointMotion(motion)
                }
                other => other,
            })
        }
        _ => Ok(CoordinateOperation::PointMotion(motion)),
    }
}

const fn not_supported() -> CoreError {
    CoreError::InvalidOperation {
        reason: "the inverse direction of this grid is not supported",
    }
}

/// NTv1, NTv2, and NADCON grids.
fn horizontal<E: From<CoreError>>(
    transformation: &Transformation,
    find: &impl Fn(&str) -> Result<Option<GridAlternative>, E>,
) -> Result<Option<CoordinateOperation>, E> {
    let code = transformation.method().epsg_code().unwrap_or(0);
    let file = match code {
        NTV1 | codes::METHOD_NTV2 => file_name(
            transformation,
            codes::PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE,
        ),
        codes::METHOD_NADCON | NADCON5_2D | NADCON5_3D => {
            file_name(transformation, codes::PARAMETER_LONGITUDE_DIFFERENCE_FILE).and(file_name(
                transformation,
                codes::PARAMETER_LATITUDE_DIFFERENCE_FILE,
            ))
        }
        _ => None,
    };
    let Some(file) = file.filter(|file| !file.is_empty()) else {
        return Ok(None);
    };
    let Some(found) = find(file)? else {
        return Ok(None);
    };
    if file == found.name {
        if found.is_inverse {
            return Err(not_supported().into());
        }
        return Ok(Some(CoordinateOperation::Transformation(
            transformation.clone(),
        )));
    }
    let value = |parameter| {
        known_value(parameter, found.name.clone())
            .into_iter()
            .collect::<Vec<_>>()
    };
    let difference_file = codes::PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE;
    let (method, values) = match found.format.as_str() {
        "GTiff" => {
            let method = if matches!(code, NADCON5_2D | NADCON5_3D) {
                "GENERAL_SHIFT_GTIFF"
            } else {
                "HORIZONTAL_SHIFT_GTIFF"
            };
            let values = if code == NADCON5_3D {
                let parameter =
                    OperationParameter::new(ObjectProperties::new(THREE_DIFFERENCES_FILE));
                vec![OperationParameterValue {
                    parameter,
                    value: ParameterValue::FileName(found.name.clone()),
                }]
            } else {
                value(difference_file)
            };
            (named_method(method), values)
        }
        "NTv1" | "NTv2" => {
            let code = if found.format == "NTv1" {
                NTV1
            } else {
                codes::METHOD_NTV2
            };
            let method =
                OperationMethod::from_code(code).unwrap_or_else(|| named_method(&found.format));
            // These two have no interpolation CRS.
            return Ok(Some(replace(
                transformation,
                method,
                value(difference_file),
                found.is_inverse,
                None,
            )));
        }
        "CTable2" => (named_method("CTABLE2"), value(difference_file)),
        _ => return Ok(None),
    };
    Ok(Some(replaced(
        transformation,
        method,
        values,
        found.is_inverse,
    )))
}

/// The parameter with the grid file, and whether the file may be inverse.
fn file_parameter(transformation: &Transformation, code: i32) -> Option<(i32, bool)> {
    let method = transformation.method();
    let has = |parameter| file_name(transformation, parameter).is_some();
    let geoid = codes::PARAMETER_GEOID_CORRECTION_FILENAME;
    if super::transformation::is_geographic_3d_to_height(method, false) && has(geoid) {
        return Some((geoid, false));
    }
    Some(match code {
        // Geocentric translations from a grid of IGN.
        1087 => (GEOCENTRIC_TRANSLATION_FILE, false),
        // Offsets from velocity grids.
        1113 | 1114 => (VELOCITY_FILE, false),
        // A deformation model, and offsets by TIN interpolation.
        1079 => (VELOCITY_FILE, true),
        1137 | 1138 | 1145 => (TIN_FILE, true),
        _ if VERTICAL_GRID_METHODS.contains(&code) => {
            if has(VERTICAL_OFFSET_FILE) {
                (VERTICAL_OFFSET_FILE, true)
            } else {
                (GEOID_DIFFERENCE_FILE, true)
            }
        }
        _ => return None,
    })
}

/// Replaces the grid files and keeps all other parameters. All files must be
/// known.
fn keep_parameters<E: From<CoreError>>(
    transformation: Transformation,
    files: &[i32],
    find: &impl Fn(&str) -> Result<Option<GridAlternative>, E>,
) -> Result<CoordinateOperation, E> {
    let mut found = Vec::with_capacity(files.len());
    let mut is_same = true;
    let mut is_inverse = false;
    for &parameter in files {
        let Some(file) = file_name(&transformation, parameter) else {
            return Ok(CoordinateOperation::Transformation(transformation));
        };
        let Some(alternative) = find(file)? else {
            return Ok(CoordinateOperation::Transformation(transformation));
        };
        is_same &= file == alternative.name;
        // Upstream keeps the direction of the last lookup.
        is_inverse = alternative.is_inverse;
        found.push((parameter, alternative.name));
    }
    if is_inverse {
        return Err(not_supported().into());
    }
    if is_same {
        return Ok(CoordinateOperation::Transformation(transformation));
    }
    let values = transformation
        .values()
        .iter()
        .map(|entry| {
            let new = found
                .iter()
                .find(|(parameter, _)| entry.parameter.epsg_code() == Some(*parameter));
            match new {
                Some((_, name)) => OperationParameterValue {
                    parameter: entry.parameter.clone(),
                    value: ParameterValue::FileName(name.clone()),
                },
                None => entry.clone(),
            }
        })
        .collect();
    let method = similar_method(transformation.method());
    Ok(replaced(&transformation, method, values, false))
}

fn file_name(transformation: &Transformation, parameter: i32) -> Option<&str> {
    match transformation.value(parameter) {
        Some(ParameterValue::FileName(name)) => Some(name),
        _ => None,
    }
}

fn known_value(code: i32, file: String) -> Option<OperationParameterValue> {
    Some(OperationParameterValue {
        parameter: OperationParameter::from_code(code)?,
        value: ParameterValue::FileName(file),
    })
}

fn named_method(name: &str) -> OperationMethod {
    OperationMethod::new(ObjectProperties::new(name))
}

/// The name and identifiers of a method.
fn similar_method(method: &OperationMethod) -> OperationMethod {
    let properties = method.properties();
    let mut similar = ObjectProperties::new(properties.name());
    for id in properties.identifiers() {
        similar = similar.with_id(id.clone());
    }
    OperationMethod::new(similar)
}

fn replaced(
    old: &Transformation,
    method: OperationMethod,
    values: Vec<OperationParameterValue>,
    is_inverse: bool,
) -> CoordinateOperation {
    let interpolation = old.interpolation_crs().map(Arc::clone);
    replace(old, method, values, is_inverse, interpolation)
}

/// A transformation like `old` with another grid. If the grid is inverse, it
/// is the inverse of a transformation in the other direction.
fn replace(
    old: &Transformation,
    method: OperationMethod,
    values: Vec<OperationParameterValue>,
    is_inverse: bool,
    interpolation: Option<Arc<Crs>>,
) -> CoordinateOperation {
    let forward = old.properties();
    let (source, target) = if is_inverse {
        (old.target_crs(), old.source_crs())
    } else {
        (old.source_crs(), old.target_crs())
    };
    // The names and identifiers tell where the object comes from.
    let name = if is_inverse {
        format!("Inverse of {}", forward.name())
    } else {
        forward.name().to_owned()
    };
    let mut properties = ObjectProperties::new(name).with_remarks(forward.remarks());
    for id in forward.identifiers() {
        let space = id.code_space().unwrap_or("");
        let space = if is_inverse {
            format!("INVERSE(DERIVED_FROM({space}))")
        } else {
            format!("DERIVED_FROM({space})")
        };
        properties = properties.with_id(crate::metadata::Identifier::new(space, id.code()));
    }
    let mut new = Transformation::new(
        properties,
        Arc::clone(source),
        Arc::clone(target),
        method,
        values,
    );
    for domain in old.domains() {
        new = new.with_domain(domain.clone());
    }
    for accuracy in old.accuracies() {
        new = new.with_accuracy(accuracy.clone());
    }
    if let Some(crs) = interpolation {
        new = new.with_interpolation_crs(crs);
    }
    let new = CoordinateOperation::Transformation(new);
    if is_inverse {
        CoordinateOperation::Inverse(Box::new(new))
    } else {
        new
    }
}
