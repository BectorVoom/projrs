// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Writes conversions and transformations.

use std::sync::Arc;

use super::{ProjJsonExport, ProjJsonOptions, ProjJsonWriter, has_id};
use crate::CoreError;
use crate::conversion::ProjBasedOperation;
use crate::conversion::{
    ConcatenatedOperation, Conversion, CoordinateOperation, OperationMethod,
    OperationParameterValue, ParameterValue, Transformation,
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
    /// Returns [`CoreError::CannotExport`] for an inverse that cannot be
    /// written, or a chain that holds one.
    pub fn to_projjson(&self, options: &ProjJsonOptions) -> Result<String, CoreError> {
        if !self.has_projjson() {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
        let mut writer = ProjJsonWriter::new(options);
        writer.operation(self);
        Ok(writer.text)
    }

    fn has_projjson(&self) -> bool {
        match self {
            Self::Conversion(_)
            | Self::Transformation(_)
            | Self::PointMotion(_)
            | Self::ProjBased(_) => true,
            Self::Concatenated(chain) => chain.operations().iter().all(Self::has_projjson),
            Self::Inverse(_) => self.written_inverse().is_some(),
        }
    }
}

impl ProjJsonWriter<'_> {
    /// Writes an operation that [`CoordinateOperation::has_projjson`].
    fn operation(&mut self, operation: &CoordinateOperation) {
        match operation {
            CoordinateOperation::Conversion(operation) => {
                operation.conversion().write_projjson(self);
            }
            CoordinateOperation::Transformation(operation) => operation.write_projjson(self),
            CoordinateOperation::PointMotion(operation) => {
                PointMotion(operation).write_projjson(self);
            }
            CoordinateOperation::Concatenated(operation) => operation.write_projjson(self),
            CoordinateOperation::Inverse(_) => {
                if let Some(inverse) = operation.written_inverse() {
                    self.operation(&inverse);
                }
            }
            CoordinateOperation::ProjBased(operation) => operation.write_projjson(self),
        }
    }
}

/// Upstream's `PROJBasedOperation::_exportToJSON`. It writes no identifiers,
/// accuracy, or uses.
impl ProjJsonExport for ProjBasedOperation {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let transformation = self.as_transformation();
        let conversion = self.as_conversion();
        let kind = if transformation.is_some() {
            "Transformation"
        } else {
            "Conversion"
        };
        let properties = conversion.properties();
        w.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            if let Some(transformation) = &transformation {
                w.crs_with_id("source_crs", transformation.source_crs());
                w.crs_with_id("target_crs", transformation.target_crs());
            }
            w.method(conversion.method());
            w.parameters(&[]);
        });
    }
}

/// Upstream's `ConcatenatedOperation::_exportToJSON`.
impl ProjJsonExport for ConcatenatedOperation {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("ConcatenatedOperation"), has_id(properties), |w| {
            w.name_member(properties);
            w.crs_with_id("source_crs", self.source_crs());
            w.crs_with_id("target_crs", self.target_crs());
            w.key("steps");
            w.array(|w| {
                for operation in self.operations() {
                    w.allows_next_id = true;
                    w.operation(operation);
                }
            });
            if let Some(accuracy) = self.accuracies().first() {
                w.text_member("accuracy", accuracy.value());
            }
            w.ending(properties, self.domains());
        });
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
