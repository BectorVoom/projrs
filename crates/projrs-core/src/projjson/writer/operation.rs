// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Writes conversions and transformations.

use std::sync::Arc;

use super::{ProjJsonExport, ProjJsonOptions, ProjJsonWriter, has_id};
use crate::CoreError;
use crate::conversion::{
    Conversion, CoordinateOperation, OperationMethod, OperationParameterValue, ParameterValue,
    Transformation,
};
use crate::crs::Crs;
use crate::error::ExportProblem;
use crate::unit::UnitOfMeasure;

impl ProjJsonWriter<'_> {
    fn method(&mut self, method: &OperationMethod) {
        self.allows_next_id = true;
        self.untyped_member("method", method);
    }

    fn parameters(&mut self, values: &[OperationParameterValue]) {
        self.key("parameters");
        self.array(|w| {
            for value in values {
                w.allows_next_id = true;
                w.omits_next_type = true;
                value.write_projjson(w);
            }
        });
    }

    fn crs_with_id(&mut self, key: &str, crs: &Crs) {
        self.key(key);
        self.allows_next_id = true;
        crs.write_projjson(self);
    }
}

impl ProjJsonExport for OperationMethod {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("OperationMethod"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            w.ids_if_needed(properties);
        });
    }
}

impl ProjJsonExport for OperationParameterValue {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.parameter.properties();
        w.object(Some("ParameterValue"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            match &self.value {
                ParameterValue::Measure(measure) => {
                    w.number_member("value", measure.value());
                    w.key("unit");
                    let unit = measure.unit();
                    let usual = [
                        UnitOfMeasure::METRE,
                        UnitOfMeasure::DEGREE,
                        UnitOfMeasure::SCALE_UNITY,
                    ];
                    if usual.contains(unit) {
                        w.string(unit.name());
                    } else {
                        unit.write_projjson(w);
                    }
                }
                ParameterValue::FileName(name) => w.text_member("value", name),
                ParameterValue::Integer(value) => {
                    w.key("value");
                    w.raw(&value.to_string());
                }
                // PROJJSON has no place for these.
                ParameterValue::Text(_) | ParameterValue::Boolean(_) => {}
            }
            w.ids_if_needed(properties);
        });
    }
}

impl ProjJsonExport for Conversion {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("Conversion"), has_id(properties), |w| {
            w.name_member(properties);
            w.method(self.method());
            let crs = self.interpolation_crs().map(Arc::as_ref);
            let extra = self.interpolation_parameter(crs);
            if !self.values().is_empty() || extra.is_some() {
                let mut values = self.values().to_vec();
                values.extend(extra);
                w.parameters(&values);
            }
            w.ids_if_needed(properties);
        });
    }
}

impl CoordinateOperation {
    /// Writes the operation as PROJJSON.
    ///
    /// # Errors
    /// Returns [`CoreError::CannotExport`] for a chain of operations, an
    /// inverse, or an operation from a PROJ string. They cannot be written yet.
    pub fn to_projjson(&self, options: &ProjJsonOptions) -> Result<String, CoreError> {
        Ok(match self {
            Self::Conversion(operation) => operation.conversion().to_projjson(options),
            Self::Transformation(operation) => operation.to_projjson(options),
            Self::PointMotion(operation) => PointMotion(operation).to_projjson(options),
            Self::Concatenated(_) | Self::ProjBased(_) | Self::Inverse(_) => {
                return Err(ExportProblem::UnsupportedConversion.into());
            }
        })
    }
}

/// Upstream's `PointMotionOperation::_exportToJSON`.
struct PointMotion<'a>(&'a Transformation);

impl ProjJsonExport for PointMotion<'_> {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let operation = self.0;
        let properties = operation.properties();
        w.object(Some("PointMotionOperation"), has_id(properties), |w| {
            w.name_member(properties);
            w.crs_with_id("source_crs", operation.source_crs());
            w.method(operation.method());
            w.parameters(operation.values());
            if let Some(accuracy) = operation.accuracies().first() {
                w.text_member("accuracy", accuracy.value());
            }
            w.ending(properties, operation.domains());
        });
    }
}

impl ProjJsonExport for Transformation {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        let is_abridged = w.is_abridged;
        let kind = if is_abridged {
            "AbridgedTransformation"
        } else {
            "Transformation"
        };
        w.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            if !is_abridged {
                w.crs_with_id("source_crs", self.source_crs());
                w.crs_with_id("target_crs", self.target_crs());
                if let Some(crs) = self.interpolation_crs() {
                    w.crs_with_id("interpolation_crs", crs);
                }
            } else if w.writes_abridged_source {
                w.crs_with_id("source_crs", self.source_crs());
            }
            w.method(self.method());
            w.parameters(self.values());
            if is_abridged {
                w.ids_if_needed(properties);
                return;
            }
            if let Some(accuracy) = self.accuracies().first() {
                w.text_member("accuracy", accuracy.value());
            }
            w.ending(properties, self.domains());
        });
    }
}
