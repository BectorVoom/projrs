// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Writes any coordinate operation.

use std::mem::replace;

use super::{WktExport, WktWriter, Written};
use crate::CoreError;
use crate::conversion::{ConcatenatedOperation, CoordinateOperation, ProjBasedOperation};
use crate::error::ExportProblem;

impl WktExport for CoordinateOperation {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        match self {
            Self::Conversion(operation) => operation.conversion().write_wkt(w),
            Self::Transformation(operation) => operation.write_wkt(w),
            // Upstream: `PointMotionOperation::_exportToWKT`.
            Self::PointMotion(operation) => super::conversion::write_point_motion(operation, w),
            Self::Concatenated(operation) => operation.write_wkt(w),
            Self::ProjBased(operation) => operation.write_wkt(w),
            Self::Inverse(_) => match self.written_inverse() {
                Some(inverse) => inverse.write_wkt(w),
                None => Err(ExportProblem::UnsupportedConversion.into()),
            },
        }
    }
}

/// Upstream's `PROJBasedOperation::_exportToWKT`: with two CRSs it is a
/// transformation, otherwise a conversion.
impl WktExport for ProjBasedOperation {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Written {
        match self.as_transformation() {
            Some(transformation) => transformation.write_wkt(w),
            None => self.as_conversion().write_wkt(w),
        }
    }
}

impl WktExport for ConcatenatedOperation {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Written {
        if !w.is_wkt2() || !w.is_2019() {
            return Err(ExportProblem::NeedsWkt2_2019.into());
        }
        let properties = self.properties();
        let has_id = !properties.identifiers().is_empty();
        w.node("CONCATENATEDOPERATION", has_id, |w| {
            w.quoted(properties.name());
            if let Some(version) = self.version() {
                w.text_node("VERSION", version)?;
            }
            let omits_usage = w.omits_usage || !self.domains().is_empty();
            let old = replace(&mut w.omits_usage, omits_usage);
            w.end_point("SOURCECRS", self.source_crs())?;
            w.end_point("TARGETCRS", self.target_crs())?;
            w.omits_usage = old;
            let old = replace(&mut w.omits_usage, omits_usage);
            for operation in self.operations() {
                w.step(operation)?;
            }
            w.omits_usage = old;
            if let Some(accuracy) = self.accuracies().first() {
                w.node("OPERATIONACCURACY", false, |w| {
                    w.raw(accuracy.value());
                    Ok(())
                })?;
            }
            w.ending(properties, self.domains())
        })
    }
}

impl WktWriter<'_> {
    fn step(&mut self, operation: &CoordinateOperation) -> Written {
        self.node("STEP", false, |w| {
            let old = w.has_id;
            if w.writes_base_id() && !operation.properties().identifiers().is_empty() {
                // The step gets its identifier although the chain has one.
                w.has_id = false;
            }
            operation.write_wkt(w)?;
            w.has_id = old;
            Ok(())
        })
    }
}
