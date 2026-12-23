// Upstream: PROJ/src/iso19111/operation/transformation.cpp
// Upstream: PROJ/src/iso19111/operation/projbasedoperation.cpp

//! The operations whose inverse is an operation of the same kind with other
//! values, not only the same data used backwards.

use super::epochs::Epochs;
use super::transformation::HELMERT_PARAMETERS;
use super::{
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    ProjBasedOperation, Transformation, codes,
};
use crate::metadata::PositionalAccuracy;
use crate::object::ObjectProperties;
use crate::proj_string::{ProjString, ProjStringOptions, ProjStringWriter};
use crate::unit::{Measure, UnitOfMeasure};

use std::sync::Arc;

const TRANSLATIONS: [i32; 3] = [8605, 8606, 8607];
const MOLODENSKY: [i32; 2] = [9604, 9605];
const MOLODENSKY_PARAMETERS: [i32; 5] = [8605, 8606, 8607, 8654, 8655];

/// The parameters of the inverse of a transformation with this method, if all
/// of them are offsets that change their sign.
fn negated_parameters(method: &OperationMethod) -> Option<(&'static [i32], bool)> {
    let name = method.properties().name().to_ascii_lowercase();
    let code = method.epsg_code().unwrap_or(0);
    let is_translation = name.contains("geocentric translations") && !name.contains("grid")
        || matches!(code, 1031 | 9603 | 1035);
    // With `true`, upstream takes the values in SI units.
    Some(if is_translation {
        (&TRANSLATIONS, true)
    } else if MOLODENSKY.contains(&code) {
        (&MOLODENSKY_PARAMETERS, true)
    } else {
        match code {
            9601 => (&[8602], false),
            9619 => (&[8601, 8602], false),
            9660 => (&[8601, 8602, 8603], false),
            9618 => (&[8601, 8602, 8604], false),
            9656 => (&[8728, 8729], false),
            9616 => (&[8603], false),
            _ => return None,
        }
    })
}

/// The inverse of a transformation, if upstream makes it a transformation of
/// its own. The properties are those of the inverse.
pub(super) fn inverse_transformation(
    forward: &Transformation,
    properties: ObjectProperties,
) -> Option<Transformation> {
    if let Some(original) = forward.forward() {
        return Some(original.clone());
    }
    let is_unit_change = forward.method().epsg_code() == Some(codes::METHOD_CHANGE_VERTICAL_UNIT);
    let (parameters, in_si_units): (&[i32], bool) = if is_unit_change {
        (&[], false)
    } else {
        negated_parameters(forward.method())?
    };
    let mut values = Vec::with_capacity(parameters.len());
    if is_unit_change {
        let factor = forward
            .operation()
            .measure(codes::PARAMETER_UNIT_CONVERSION_SCALAR)?
            .si_value();
        let inverted = if factor == 0.0 { 0.0 } else { 1.0 / factor };
        values.push(OperationParameterValue {
            parameter: OperationParameter::from_code(codes::PARAMETER_UNIT_CONVERSION_SCALAR)?,
            value: ParameterValue::Measure(Measure::new(inverted, UnitOfMeasure::SCALE_UNITY)),
        });
    }
    for &code in parameters {
        let measure = forward.operation().measure(code)?;
        let value = if in_si_units {
            let unit = match code {
                8655 => UnitOfMeasure::SCALE_UNITY,
                _ => UnitOfMeasure::METRE,
            };
            Measure::new(negate(measure.si_value()), unit)
        } else {
            Measure::new(negate(measure.value()), measure.unit().clone())
        };
        values.push(OperationParameterValue {
            parameter: OperationParameter::from_code(code)?,
            value: ParameterValue::Measure(value),
        });
    }
    let method = forward.method();
    let code = method.epsg_code();
    let named = code
        .and_then(OperationMethod::from_code)
        .unwrap_or_else(|| method.clone());
    let mut inverse = Transformation::new(
        properties,
        Arc::clone(forward.target_crs()),
        Arc::clone(forward.source_crs()),
        named,
        values,
    );
    // A longitude rotation is exact.
    if code == Some(9601) {
        inverse = inverse.with_accuracy(PositionalAccuracy::new("0"));
    } else {
        for accuracy in forward.accuracies() {
            inverse = inverse.with_accuracy(accuracy.clone());
        }
    }
    for domain in forward.domains() {
        inverse = inverse.with_domain(domain.clone());
    }
    inverse.set_ballpark(forward.ballpark());
    inverse.set_forward(forward.clone());
    Some(inverse)
}

/// Upstream's `createApproximateInverseIfPossible` for 7 and 15 parameters: the
/// same method with negated parameters.
pub(super) fn approximate_inverse(
    forward: &Transformation,
    properties: ObjectProperties,
) -> Option<Transformation> {
    let has_rates = is_time_dependent_helmert(forward);
    if !has_rates {
        // Only the methods with 7 parameters have these values.
        if forward.method().epsg_code() == Some(9603) || forward.values().len() < 7 {
            return None;
        }
        forward.towgs84_parameters()?;
    }
    let mut values = Vec::with_capacity(HELMERT_PARAMETERS.len());
    let mut is_exact = true;
    let rates = if has_rates { &RATE_PARAMETERS[..] } else { &[] };
    for parameters in [&HELMERT_PARAMETERS[..], rates] {
        for (index, (code, unit)) in parameters.iter().enumerate() {
            let value = forward.operation().measure(*code)?.convert_to(unit);
            is_exact &= index < 3 || value == 0.0;
            values.push(OperationParameterValue {
                parameter: OperationParameter::from_code(*code)?,
                value: ParameterValue::Measure(Measure::new(negate(value), unit.clone())),
            });
        }
    }
    if has_rates {
        // The reference epoch stays.
        let code = codes::PARAMETER_REFERENCE_EPOCH;
        let year = forward.operation().measure(code)?;
        let year = year.convert_to(&UnitOfMeasure::YEAR);
        values.push(OperationParameterValue {
            parameter: OperationParameter::from_code(code)?,
            value: ParameterValue::Measure(Measure::new(year, UnitOfMeasure::YEAR)),
        });
    }
    let properties = if is_exact {
        properties
    } else {
        let name = format!("{} (approx. inversion)", properties.name());
        properties.with_name(name)
    };
    let mut inverse = Transformation::new(
        properties,
        Arc::clone(forward.target_crs()),
        Arc::clone(forward.source_crs()),
        forward.method().clone(),
        values,
    );
    for accuracy in forward.accuracies() {
        inverse = inverse.with_accuracy(accuracy.clone());
    }
    for domain in forward.domains() {
        inverse = inverse.with_domain(domain.clone());
    }
    Some(inverse)
}

const RATE_PARAMETERS: [(i32, UnitOfMeasure); 7] = [
    (1040, UnitOfMeasure::METRE_PER_YEAR),
    (1041, UnitOfMeasure::METRE_PER_YEAR),
    (1042, UnitOfMeasure::METRE_PER_YEAR),
    (1043, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1044, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1045, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1046, UnitOfMeasure::PPM_PER_YEAR),
];

/// Whether upstream takes a transformation as a Helmert with 15 parameters.
fn is_time_dependent_helmert(forward: &Transformation) -> bool {
    let method = forward.method();
    let name = method.properties().name().to_ascii_lowercase();
    let is_helmert = name.contains("position vector") || name.contains("coordinate frame");
    let is_timed = name.contains("time dependent") || name.contains("time-dependent");
    is_helmert && is_timed && forward.values().len() == 15
        || matches!(method.epsg_code(), Some(1053..=1058))
}

fn negate(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { -value }
}

/// The inverse of an operation that a PROJ string describes.
pub(super) fn inverse_proj_based(
    forward: &ProjBasedOperation,
    properties: ObjectProperties,
) -> Option<ProjBasedOperation> {
    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    writer.start_inversion();
    match &forward.steps {
        Some(steps) => writer.add_raw_steps(steps),
        None => writer.ingest(&ProjString::parse(&forward.text).ok()?),
    }
    writer.stop_inversion();
    let steps = forward.steps.as_ref().map(|_| writer.raw_steps().to_vec());
    Some(ProjBasedOperation {
        properties,
        domains: forward.domains.clone(),
        text: writer.finish(),
        steps,
        constituents: forward.constituents.clone(),
        has_inverse_constituents: !forward.has_inverse_constituents,
        source: forward.target.clone(),
        target: forward.source.clone(),
        interpolation: forward.interpolation.clone(),
        accuracies: forward.accuracies.clone(),
        version: None,
        ballpark: forward.ballpark,
        // Upstream makes the inverse without epochs.
        epochs: Epochs::NONE,
    })
}
