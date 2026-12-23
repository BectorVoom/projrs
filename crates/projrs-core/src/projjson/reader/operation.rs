// Upstream: PROJ/src/iso19111/io.cpp

//! Reads conversions and transformations.

use std::sync::Arc;

use serde_json::Value;

use super::member::{
    Details, Object, details, details_without_name, integer, measure, object, objects, optional,
    properties, text,
};
use super::{ProjJsonObject, Read, State, checked, error};
use crate::ParseErrorKind;
use crate::catalog::lookup::Lookup;
use crate::conversion::{
    ConcatenatedOperation, Conversion, ConversionOperation, CoordinateOperation, Epochs,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue, Transformation,
    epochs_from_name, fix_steps, is_crs_code_parameter,
};
use crate::crs::{BoundCrs, Crs};
use crate::metadata::PositionalAccuracy;

fn method(json: &Object) -> Read<OperationMethod> {
    Ok(OperationMethod::new(properties(object(json, "method")?)?))
}

/// Reads the parameters of a conversion.
fn conversion_values(json: &Object) -> Read<Vec<OperationParameterValue>> {
    let read = |json: &Object| {
        let properties = properties(json)?;
        let value = if is_crs_code_parameter(&properties) {
            ParameterValue::Integer(integer(json, "value")?)
        } else {
            ParameterValue::Measure(measure(json)?)
        };
        Ok(OperationParameterValue {
            parameter: OperationParameter::new(properties),
            value,
        })
    };
    objects(json, "parameters")?.into_iter().map(read).collect()
}

/// Reads the parameters of a transformation, which may be files.
fn transformation_values(json: &Object) -> Read<Vec<OperationParameterValue>> {
    let read = |json: &Object| {
        let properties = properties(json)?;
        let value = match json.get("value") {
            Some(Value::String(name)) => ParameterValue::FileName(name.clone()),
            _ => ParameterValue::Measure(measure(json)?),
        };
        Ok(OperationParameterValue {
            parameter: OperationParameter::new(properties),
            value,
        })
    };
    objects(json, "parameters")?.into_iter().map(read).collect()
}

pub(super) fn conversion(json: &Object, lookup: Option<&Lookup<'_>>) -> Read<Conversion> {
    let method = method(json)?;
    let details = details(json)?;
    let mut values = if json.contains_key("parameters") {
        conversion_values(json)?
    } else {
        Vec::new()
    };
    let interpolation = lookup.and_then(|lookup| lookup.take_interpolation_crs(&mut values));
    let mut conversion = Conversion::new(details.properties, method, values);
    if let Some(crs) = interpolation {
        conversion = conversion.with_interpolation_crs(Arc::new(crs));
    }
    let add = Conversion::with_domain;
    Ok(Details::add_domains(details.domains, conversion, add))
}

impl State<'_> {
    pub(super) fn transformation(&mut self, json: &Object) -> Read<Transformation> {
        let source = self.crs(object(json, "source_crs")?)?;
        let target = self.crs(object(json, "target_crs")?)?;
        let method = method(json)?;
        let mut values = transformation_values(json)?;
        let details = details(json)?;
        let interpolation = match optional(json, "interpolation_crs", object)? {
            Some(crs) => Some(self.crs(crs)?),
            None => None,
        };
        let interpolation = interpolation.or_else(|| {
            self.lookup
                .and_then(|lookup| lookup.take_interpolation_crs(&mut values))
        });
        let mut transformation = Transformation::new(
            details.properties,
            source.into(),
            target.into(),
            method,
            values,
        );
        if let Some(crs) = interpolation {
            transformation = transformation.with_interpolation_crs(Arc::new(crs));
        }
        if let Some(accuracy) = optional(json, "accuracy", text)? {
            transformation = transformation.with_accuracy(PositionalAccuracy::new(accuracy));
        }
        let add = Transformation::with_domain;
        Ok(Details::add_domains(details.domains, transformation, add))
    }

    /// Reads a point motion: a transformation whose source and target CRS are
    /// the same. The epochs stay empty here; upstream reads them from the name
    /// when the name has them.
    pub(super) fn point_motion(&mut self, json: &Object) -> Read<Transformation> {
        let source = Arc::new(self.crs(object(json, "source_crs")?)?);
        let method = method(json)?;
        let values = transformation_values(json)?;
        let details = details(json)?;
        let (source_epoch, target_epoch) = epochs_from_name(details.properties.name());
        let mut transformation = Transformation::new(
            details.properties,
            Arc::clone(&source),
            source,
            method,
            values,
        )
        .with_epochs(Epochs::new(source_epoch, target_epoch));
        if let Some(accuracy) = optional(json, "accuracy", text)? {
            transformation = transformation.with_accuracy(PositionalAccuracy::new(accuracy));
        }
        let add = Transformation::with_domain;
        Ok(Details::add_domains(details.domains, transformation, add))
    }

    /// Reads a chain of operations, and gives its steps their CRSs and
    /// directions.
    pub(super) fn concatenated(&mut self, json: &Object) -> Read<ConcatenatedOperation> {
        let source = Arc::new(self.crs(object(json, "source_crs")?)?);
        let target = Arc::new(self.crs(object(json, "target_crs")?)?);
        let mut steps = Vec::new();
        for step in objects(json, "steps")? {
            steps.push(match self.object(step)? {
                ProjJsonObject::Conversion(conversion) => {
                    CoordinateOperation::Conversion(ConversionOperation::new(conversion))
                }
                ProjJsonObject::InverseConversion(operation) => operation,
                ProjJsonObject::Transformation(operation) => {
                    CoordinateOperation::Transformation(operation)
                }
                ProjJsonObject::PointMotion(operation) => {
                    CoordinateOperation::PointMotion(operation)
                }
                ProjJsonObject::ConcatenatedOperation(chain) => {
                    CoordinateOperation::Concatenated(chain)
                }
                _ => return Err(error(ParseErrorKind::UnexpectedContent)),
            });
        }
        checked(fix_steps(&source, &target, &mut steps, true))?;
        let accuracies = optional(json, "accuracy", text)?
            .map(PositionalAccuracy::new)
            .into_iter()
            .collect();
        let details = details(json)?;
        let chain = ConcatenatedOperation::new(details.properties, steps, accuracies);
        let chain = checked(chain)?;
        let add = ConcatenatedOperation::with_domain;
        Ok(Details::add_domains(details.domains, chain, add))
    }

    pub(super) fn bound_crs(&mut self, json: &Object) -> Read<BoundCrs> {
        let base: Arc<Crs> = Arc::new(self.crs(object(json, "source_crs")?)?);
        let hub: Arc<Crs> = Arc::new(self.crs(object(json, "target_crs")?)?);
        let abridged = object(json, "transformation")?;
        let method = method(abridged)?;
        let mut values = transformation_values(abridged)?;
        let interpolation = self
            .lookup
            .and_then(|lookup| lookup.take_interpolation_crs(&mut values));
        let source = match optional(abridged, "source_crs", object)? {
            Some(crs) => Some(self.crs(crs)?),
            None => None,
        };
        let Details {
            properties,
            domains,
        } = details(abridged)?;
        let transformation = match source {
            Some(source) => {
                Transformation::new(properties, source.into(), Arc::clone(&hub), method, values)
            }
            None => checked(Transformation::to_hub(
                properties,
                &base,
                Arc::clone(&hub),
                method,
                values,
            ))?,
        };
        let add = Transformation::with_domain;
        let mut transformation = Details::add_domains(domains, transformation, add);
        if let Some(crs) = interpolation {
            transformation = transformation.with_interpolation_crs(Arc::new(crs));
        }
        let details = details_without_name(json)?;
        let crs = BoundCrs::new(details.properties, base, hub, transformation);
        let add = BoundCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }
}
