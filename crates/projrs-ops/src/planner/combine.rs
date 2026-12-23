// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Puts a horizontal and a vertical operation into one PROJ pipeline.

use std::sync::Arc;

use projrs_core::conversion::{
    CoordinateOperation, ParameterValue, ProjBasedOperation, Transformation,
};
use projrs_core::crs::Crs;
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::number_format::format_number;
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions, ProjStringWriter};

use super::PlannerError;
use super::make::NULL_GEOGRAPHIC;
use super::measures::{Area, common_area, extent_of, steps, sum_of_accuracies};

/// Geocentric translations, and Helmert transformations of 7 and 15
/// parameters.
const TRANSLATIONS: [i32; 3] = [1031, 9603, 1035];
const HELMERT: [i32; 16] = [
    1032, 1132, 9607, 1133, 1140, 1038, 1149, 1033, 9606, 1037, 1053, 1054, 1055, 1056, 1057, 1058,
];

/// The transformation of an operation, also of an inverted one.
pub(super) fn as_transformation(operation: &CoordinateOperation) -> Option<&Transformation> {
    match operation {
        CoordinateOperation::Transformation(transformation) => Some(transformation),
        CoordinateOperation::Inverse(forward) => as_transformation(forward),
        _ => None,
    }
}

fn is_null_offset(operation: &CoordinateOperation) -> bool {
    let name = operation.properties().name().to_owned();
    name.starts_with(NULL_GEOGRAPHIC) && !name.contains(" + ")
}

/// Upstream's `getRemarks`.
fn remarks_of(operations: &[CoordinateOperation]) -> String {
    let mut parts = Vec::new();
    for operation in operations {
        let properties = operation.properties();
        if properties.remarks().is_empty() {
            continue;
        }
        let name = properties.name();
        let name = name.strip_prefix("Inverse of ").unwrap_or(name);
        let id = properties.identifiers().first().map(|id| {
            let mut authority = id.code_space().unwrap_or("");
            for prefix in ["INVERSE(", "DERIVED_FROM("] {
                if let Some(inner) = authority
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.strip_suffix(')'))
                {
                    authority = inner;
                }
            }
            format!(" ({authority}:{})", id.code())
        });
        parts.push(format!(
            "For {name}{}: {}",
            id.unwrap_or_default(),
            properties.remarks()
        ));
    }
    parts.join("\n")
}

struct Parts {
    name: String,
    remarks: String,
    domain: Option<ObjectDomain>,
    accuracy: f64,
    ballpark: bool,
    constituents: Vec<CoordinateOperation>,
}

fn proj_based(
    writer: ProjStringWriter,
    parts: Parts,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    let mut properties = ObjectProperties::new(parts.name);
    if !parts.remarks.is_empty() {
        properties = properties.with_remarks(parts.remarks);
    }
    let mut operation = ProjBasedOperation::from_writer(
        properties,
        writer,
        Arc::clone(source),
        Arc::clone(target),
    )?
    .with_constituents(parts.constituents);
    if let Some(domain) = parts.domain {
        operation = operation.with_domain(domain);
    }
    if parts.accuracy >= 0.0 {
        operation = operation.with_accuracy(PositionalAccuracy::new(format_number(parts.accuracy)));
    }
    let mut operation = CoordinateOperation::ProjBased(operation);
    operation.set_ballpark_transformation(parts.ballpark);
    Ok(operation)
}

fn writer() -> ProjStringWriter {
    ProjStringWriter::new(&ProjStringOptions::new())
}

fn inverse_order(writer: &mut ProjStringWriter, crs: &Crs) {
    writer.start_inversion();
    order(writer, crs);
    writer.stop_inversion();
}

/// The unit and axis steps of a geographic or projected CRS.
fn order(writer: &mut ProjStringWriter, crs: &Crs) {
    match crs {
        Crs::Geodetic(crs) if crs.is_geographic() => writer.add_geographic_units_and_order(crs),
        Crs::Projected(crs) => writer.add_projected_units_and_order(crs),
        _ => {}
    }
}

fn write_vertical(
    writer: &mut ProjStringWriter,
    vertical: &CoordinateOperation,
) -> Result<(), PlannerError> {
    writer.push_omit_horizontal();
    let written = vertical.write_proj_string(writer);
    writer.pop_omit_horizontal();
    Ok(written?)
}

fn domain_of(extent: Option<projrs_core::metadata::Extent>) -> Option<ObjectDomain> {
    extent.map(|extent| ObjectDomain::new(None, Some(extent)))
}

fn computed_name(operations: &[CoordinateOperation]) -> String {
    let names: Vec<String> = operations
        .iter()
        .map(|operation| operation.properties().name().to_owned())
        .collect();
    names.join(" + ")
}

/// Upstream's `createHorizVerticalPROJBased`.
pub(super) fn horizontal_then_vertical(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    horizontal: &CoordinateOperation,
    vertical: &CoordinateOperation,
    check_extent: bool,
) -> Result<CoordinateOperation, PlannerError> {
    if !matches!(&**target, Crs::Geodetic(crs) if crs.is_geographic()) {
        return Err(PlannerError::Unsupported(
            "a height without a geographic target",
        ));
    }
    let mut writer = writer();
    horizontal.write_proj_string(&mut writer)?;
    inverse_order(&mut writer, target);
    write_vertical(&mut writer, vertical)?;
    writer.push_omit_z_unit();
    order(&mut writer, target);
    writer.pop_omit_z_unit();

    if is_null_offset(horizontal) {
        let properties = vertical.properties();
        let mut accuracy = sum_of_accuracies(std::slice::from_ref(vertical));
        if vertical.accuracies().is_empty()
            && matches!(vertical, CoordinateOperation::Conversion(_))
        {
            accuracy = 0.0;
        }
        let parts = Parts {
            name: properties.name().to_owned(),
            remarks: properties.remarks().to_owned(),
            domain: domain_of(extent_of(vertical)),
            accuracy,
            ballpark: vertical.has_ballpark_transformation(),
            constituents: vec![vertical.clone()],
        };
        return proj_based(writer, parts, source, target);
    }
    let both = [horizontal.clone(), vertical.clone()];
    let extent = match common_area(&both) {
        Area::Disjoint if check_extent => return Err(PlannerError::EmptyIntersection),
        area => area.known(),
    };
    let parts = Parts {
        name: computed_name(&both),
        remarks: remarks_of(&both),
        domain: domain_of(extent),
        accuracy: sum_of_accuracies(&both),
        ballpark: horizontal.has_ballpark_transformation()
            || vertical.has_ballpark_transformation(),
        constituents: both.to_vec(),
    };
    proj_based(writer, parts, source, target)
}

/// Whether the horizontal coordinates must be kept around a change to the
/// interpolation CRS and back.
fn saves_horizontal(
    to_interpolation: &CoordinateOperation,
    from_interpolation: &CoordinateOperation,
) -> Result<bool, PlannerError> {
    let Some(transformation) = as_transformation(to_interpolation) else {
        return Ok(false);
    };
    let (Some(source), Some(target)) = (
        to_interpolation.source_crs(),
        from_interpolation.target_crs(),
    ) else {
        return Ok(false);
    };
    if !source.is_equivalent_to(
        &target.demote_to_2d(None, None)?,
        Criterion::Equivalent,
        None,
    ) {
        return Ok(false);
    }
    let Some(code) = transformation.method().epsg_code() else {
        return Ok(false);
    };
    let is_translation = TRANSLATIONS.contains(&code)
        && transformation.values().iter().any(|value| {
            matches!(value.parameter.epsg_code(), Some(8605..=8607))
                && matches!(&value.value, ParameterValue::Measure(m) if m.si_value() != 0.0)
        });
    Ok(is_translation || HELMERT.contains(&code))
}

/// Upstream's `createHorizVerticalHorizPROJBased`.
pub(super) fn horizontal_around_vertical(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    to_interpolation: &CoordinateOperation,
    vertical: &CoordinateOperation,
    from_interpolation: &CoordinateOperation,
    interpolation: &Crs,
    check_extent: bool,
) -> Result<CoordinateOperation, PlannerError> {
    let keep = saves_horizontal(to_interpolation, from_interpolation)?;
    let mut writer = writer();
    let horizontal = |writer: &mut ProjStringWriter, step: &str| {
        writer.add_step(step);
        writer.add_flag("v_1");
        writer.add_flag("v_2");
    };
    if keep {
        horizontal(&mut writer, "push");
    }
    writer.push_omit_z_unit();
    let written = to_interpolation.write_proj_string(&mut writer);
    inverse_order(&mut writer, interpolation);
    writer.pop_omit_z_unit();
    written?;
    write_vertical(&mut writer, vertical)?;
    writer.push_omit_z_unit();
    order(&mut writer, interpolation);
    let written = from_interpolation.write_proj_string(&mut writer);
    writer.pop_omit_z_unit();
    written?;
    if keep {
        horizontal(&mut writer, "pop");
    }

    let mut operations = Vec::new();
    if !is_null_offset(to_interpolation) {
        operations.push(to_interpolation.clone());
    }
    operations.push(vertical.clone());
    if !is_null_offset(from_interpolation) {
        operations.push(from_interpolation.clone());
    }
    let is_there_and_back = operations.len() == 3
        && from_interpolation
            .inverse()?
            .is_equivalent_to(to_interpolation, Criterion::Equivalent);
    let (name, remarks) = if is_there_and_back {
        let first = to_interpolation.properties().name().to_owned();
        let used = if first.starts_with("Inverse of") {
            from_interpolation.properties().name().to_owned()
        } else {
            first
        };
        (
            format!("{} using {used}", vertical.properties().name()),
            remarks_of(&[to_interpolation.clone(), vertical.clone()]),
        )
    } else {
        (computed_name(&operations), remarks_of(&operations))
    };
    let extent = match common_area(&operations) {
        Area::Disjoint if check_extent => return Err(PlannerError::EmptyIntersection),
        area => area.known(),
    };
    let parts = Parts {
        name,
        remarks,
        domain: domain_of(extent),
        accuracy: sum_of_accuracies(&operations),
        ballpark: operations
            .iter()
            .any(CoordinateOperation::has_ballpark_transformation),
        constituents: operations,
    };
    proj_based(writer, parts, source, target)
}

/// Upstream's `createHorizNullVerticalPROJBased`.
pub(super) fn horizontal_without_vertical(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    horizontal: &CoordinateOperation,
    vertical: &CoordinateOperation,
) -> Result<CoordinateOperation, PlannerError> {
    let mut writer = writer();
    horizontal.write_proj_string(&mut writer)?;
    let both = [horizontal.clone(), vertical.clone()];
    let parts = Parts {
        name: computed_name(&both),
        remarks: remarks_of(&both),
        domain: domain_of(common_area(&both).known()),
        accuracy: -1.0,
        ballpark: true,
        constituents: both.to_vec(),
    };
    proj_based(writer, parts, source, target)
}

/// The steps of a chain, or the operation itself.
pub(super) fn parts_of(operation: &CoordinateOperation) -> &[CoordinateOperation] {
    steps(operation).unwrap_or(std::slice::from_ref(operation))
}

fn without_form(name: &str) -> String {
    [
        " (2D)",
        " (geographic3D horizontal)",
        " (geog2D)",
        " (geog3D)",
    ]
    .iter()
    .fold(name.to_owned(), |name, form| name.replace(form, ""))
}

/// Upstream's `useCompatibleTransformationsForSameSourceTarget`.
pub(super) fn use_the_same_transformations(
    a: &CoordinateOperation,
    b: &CoordinateOperation,
) -> Result<bool, PlannerError> {
    let ends = |operation: &CoordinateOperation| {
        let name = |crs: Option<&Arc<Crs>>| crs.map(|crs| crs.properties().name().to_owned());
        as_transformation(operation)
            .and_then(|_| Some((name(operation.source_crs())?, name(operation.target_crs())?)))
            .filter(|(from, to)| from != "unknown" && to != "unknown")
    };
    for first in parts_of(a) {
        let Some((from, to)) = ends(first) else {
            continue;
        };
        let name = without_form(first.properties().name());
        for second in parts_of(b) {
            let Some((other_from, other_to)) = ends(second) else {
                continue;
            };
            let both_null = name.starts_with(NULL_GEOGRAPHIC)
                && second.properties().name().starts_with(NULL_GEOGRAPHIC);
            if from == other_from && to == other_to {
                if !both_null && name != without_form(second.properties().name()) {
                    return Ok(false);
                }
            } else if from == other_to
                && to == other_from
                && !both_null
                && name != without_form(second.inverse()?.properties().name())
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
