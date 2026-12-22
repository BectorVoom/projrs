// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp
// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp

//! The operations that the planner makes itself.

use std::sync::Arc;

use projrs_core::conversion::{
    ConcatenatedOperation, Conversion, ConversionOperation, CoordinateOperation, HelmertConvention,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    ProjBasedOperation, Transformation, codes, operation_name,
};
use projrs_core::crs::Crs;
use projrs_core::metadata::{Extent, Identifier, PositionalAccuracy};
use projrs_core::number_format::format_number;
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};

use super::PlannerError;
use super::measures::{Area, common_area, proj_string, steps, sum_of_accuracies};

pub(super) const BALLPARK_GEOCENTRIC: &str = "Ballpark geocentric translation";
pub(super) const BALLPARK_GEOGRAPHIC: &str = "Ballpark geographic offset";
pub(super) const NULL_GEOGRAPHIC: &str = "Null geographic offset";
pub(super) const NULL_GEOCENTRIC: &str = "Null geocentric translation";
const AXIS_ORDER_2D: i32 = 9843;
const AXIS_ORDER_3D: i32 = 9844;
const LONGITUDE_ROTATION: i32 = 9601;
const LATITUDE_OFFSET: i32 = 8601;
const LONGITUDE_OFFSET: i32 = 8602;
const VERTICAL_OFFSET: i32 = 8603;

pub(super) fn everywhere() -> ObjectDomain {
    ObjectDomain::new(None, Some(Extent::world()))
}

fn method(code: i32) -> Result<OperationMethod, PlannerError> {
    OperationMethod::from_code(code).ok_or(PlannerError::Unsupported("an unknown method"))
}

fn value(code: i32, measure: Measure) -> Result<OperationParameterValue, PlannerError> {
    let parameter = OperationParameter::from_code(code)
        .ok_or(PlannerError::Unsupported("an unknown parameter"))?;
    Ok(OperationParameterValue {
        parameter,
        value: ParameterValue::Measure(measure),
    })
}

fn conversion(conversion: Conversion, source: &Arc<Crs>, target: &Arc<Crs>) -> CoordinateOperation {
    CoordinateOperation::Conversion(
        ConversionOperation::new(conversion).with_crs(Arc::clone(source), Arc::clone(target)),
    )
}

/// An offset of 0 between two geographic CRSs, for a datum change that is not
/// known or not needed.
pub(super) fn geographic_offset(
    name: String,
    extent: Extent,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    is_same_datum: bool,
) -> Result<CoordinateOperation, PlannerError> {
    let has_height = [source, target].iter().any(|crs| {
        crs.coordinate_system()
            .is_some_and(|cs| cs.axes().len() == 3)
    });
    let zero = Measure::new(0.0, UnitOfMeasure::DEGREE);
    let mut values = vec![
        value(LATITUDE_OFFSET, zero.clone())?,
        value(LONGITUDE_OFFSET, zero)?,
    ];
    let code = if has_height {
        values.push(value(
            VERTICAL_OFFSET,
            Measure::new(0.0, UnitOfMeasure::METRE),
        )?);
        codes::METHOD_GEOGRAPHIC3D_OFFSETS
    } else {
        codes::METHOD_GEOGRAPHIC2D_OFFSETS
    };
    let mut operation = Transformation::new(
        ObjectProperties::new(name),
        Arc::clone(source),
        Arc::clone(target),
        method(code)?,
        values,
    )
    .with_domain(ObjectDomain::new(None, Some(extent)));
    if is_same_datum {
        operation = operation.with_accuracy(PositionalAccuracy::new("0"));
    }
    Ok(CoordinateOperation::Transformation(operation))
}

/// A translation of 0 between two geocentric CRSs.
pub(super) fn geocentric_translation(
    kind: &str,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    accuracy: Option<&str>,
) -> Result<CoordinateOperation, PlannerError> {
    let name = format!(
        "{kind} from {} to {}",
        source.properties().name(),
        target.properties().name()
    );
    let mut operation = Transformation::helmert(
        ObjectProperties::new(name),
        Arc::clone(source),
        Arc::clone(target),
        HelmertConvention::Translation,
        &[0.0; 7],
    )?
    .with_domain(everywhere());
    if let Some(accuracy) = accuracy {
        operation = operation.with_accuracy(PositionalAccuracy::new(accuracy));
    }
    Ok(CoordinateOperation::Transformation(operation))
}

pub(super) fn geographic_geocentric(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    let properties = ObjectProperties::new(operation_name("Conversion", source, target));
    let made = Conversion::new(
        properties,
        method(codes::METHOD_GEOGRAPHIC_GEOCENTRIC)?,
        Vec::new(),
    );
    Ok(conversion(made, source, target))
}

pub(super) fn geocentric_latitude(source: &Arc<Crs>, target: &Arc<Crs>) -> CoordinateOperation {
    let properties = ObjectProperties::new(operation_name("Conversion", source, target));
    let method = OperationMethod::new(ObjectProperties::new(
        "Geographic latitude / Geocentric latitude",
    ));
    conversion(
        Conversion::new(properties, method, Vec::new()),
        source,
        target,
    )
}

pub(super) fn vertical_unit_change(
    name: String,
    factor: f64,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    let values = vec![value(
        codes::PARAMETER_UNIT_CONVERSION_SCALAR,
        Measure::new(factor, UnitOfMeasure::SCALE_UNITY),
    )?];
    let made = Conversion::new(
        ObjectProperties::new(name),
        method(codes::METHOD_CHANGE_VERTICAL_UNIT)?,
        values,
    );
    Ok(conversion(made, source, target))
}

pub(super) fn axis_order_change(
    has_height: bool,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    let (name, id, code) = if has_height {
        (
            "axis order change (geographic3D horizontal)",
            15499,
            AXIS_ORDER_3D,
        )
    } else {
        ("axis order change (2D)", 15498, AXIS_ORDER_2D)
    };
    let properties = ObjectProperties::new(name).with_id(Identifier::new(Identifier::EPSG, id));
    let made = Conversion::new(properties, method(code)?, Vec::new());
    Ok(conversion(made, source, target))
}

pub(super) fn longitude_rotation(
    name: String,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    offset: Measure,
) -> Result<CoordinateOperation, PlannerError> {
    let operation = Transformation::new(
        ObjectProperties::new(name),
        Arc::clone(source),
        Arc::clone(target),
        method(LONGITUDE_ROTATION)?,
        vec![value(LONGITUDE_OFFSET, offset)?],
    )
    .with_domain(everywhere())
    .with_accuracy(PositionalAccuracy::new("0"));
    Ok(CoordinateOperation::Transformation(operation))
}

/// Writes a CRS as steps of an operation, without the `+type=crs` of a CRS.
pub(super) fn write_steps(
    crs: &Crs,
    writer: &mut projrs_core::proj_string::writer::ProjStringWriter,
) -> Result<(), PlannerError> {
    use projrs_core::proj_string::writer::ProjStringExport;

    match crs {
        Crs::Geodetic(crs) => crs.write_proj_string(writer)?,
        Crs::Projected(crs) => crs.write_proj_string(writer)?,
        Crs::Vertical(crs) => crs.write_proj_string(writer)?,
        Crs::Compound(crs) => crs.write_proj_string(writer)?,
        Crs::Bound(crs) => crs.write_proj_string(writer)?,
        _ => return Err(PlannerError::Unsupported("a CRS without PROJ steps")),
    }
    Ok(())
}

/// Upstream's `createGeodToGeodPROJBased`: over geocentric coordinates,
/// without a datum change.
pub(super) fn geodetic_to_geodetic(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    use projrs_core::proj_string::writer::{ProjStringOptions, ProjStringWriter};

    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    writer.start_inversion();
    write_steps(source, &mut writer)?;
    writer.stop_inversion();
    write_steps(target, &mut writer)?;
    let name = format!(
        "Transformation from {} to {}",
        source.properties().name(),
        target.properties().name()
    );
    let operation = ProjBasedOperation::from_writer(
        ObjectProperties::new(name),
        writer,
        Arc::clone(source),
        Arc::clone(target),
    )?
    .with_domain(everywhere());
    Ok(CoordinateOperation::ProjBased(operation))
}

/// Gives an operation other CRSs.
pub(super) fn with_crs(
    operation: &CoordinateOperation,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> CoordinateOperation {
    let mut operation = operation.clone();
    operation.set_crs(Arc::clone(source), Arc::clone(target));
    operation
}

fn is_inverse_pair(
    first: &CoordinateOperation,
    second: &CoordinateOperation,
) -> Result<bool, PlannerError> {
    if !first.is_equivalent_to(&second.inverse()?, Criterion::Equivalent) {
        return Ok(false);
    }
    Ok(match (first.source_crs(), second.target_crs()) {
        (Some(from), Some(to)) => from.is_equivalent_to(to, Criterion::Equivalent, None),
        _ => false,
    })
}

/// Upstream's `ConcatenatedOperation::createComputeMetadata`. A single step is
/// returned as it is, and a step that undoes the one before it is left out.
pub(super) fn concatenate(
    parts: Vec<CoordinateOperation>,
    check_extent: bool,
) -> Result<CoordinateOperation, PlannerError> {
    if parts.len() == 1
        && let Some(only) = parts.first()
    {
        return Ok(only.clone());
    }
    let is_ballpark = parts
        .iter()
        .any(CoordinateOperation::has_ballpark_transformation);
    let mut flat = Vec::with_capacity(parts.len());
    for part in parts {
        match steps(&part) {
            Some(inner) => flat.extend_from_slice(inner),
            None => flat.push(part),
        }
    }
    if flat.len() > 2 {
        loop {
            let mut pair = None;
            for (i, both) in flat.windows(2).enumerate() {
                if let [first, second] = both
                    && is_inverse_pair(first, second)?
                {
                    pair = Some(i);
                    break;
                }
            }
            let Some(at) = pair else {
                break;
            };
            flat.drain(at..at + 2);
            if flat.len() <= 2 {
                break;
            }
        }
    }
    if flat.len() == 1
        && let Some(only) = flat.first()
    {
        return Ok(only.clone());
    }
    let extent = match common_area(&flat) {
        Area::Disjoint if check_extent => return Err(PlannerError::EmptyIntersection),
        area => area.known(),
    };
    let accuracy = sum_of_accuracies(&flat);
    let accuracies = if accuracy >= 0.0 {
        vec![PositionalAccuracy::new(format_number(accuracy))]
    } else {
        Vec::new()
    };
    let mut chain = ConcatenatedOperation::new(ObjectProperties::default(), flat, accuracies)?
        .with_computed_name();
    if let Some(extent) = extent {
        chain = chain.with_domain(ObjectDomain::new(None, Some(extent)));
    }
    let mut operation = CoordinateOperation::Concatenated(chain);
    operation.set_ballpark_transformation(is_ballpark);
    Ok(operation)
}

/// Whether the name is one of a change that does nothing.
pub(super) fn is_null_transformation(name: &str) -> bool {
    !name.contains(" + ")
        && [
            BALLPARK_GEOCENTRIC,
            BALLPARK_GEOGRAPHIC,
            NULL_GEOGRAPHIC,
            NULL_GEOCENTRIC,
        ]
        .iter()
        .any(|start| name.starts_with(start))
}

/// Whether an operation has a PROJ string.
pub(super) fn is_exportable(operation: &CoordinateOperation) -> bool {
    proj_string(operation).is_some()
}
