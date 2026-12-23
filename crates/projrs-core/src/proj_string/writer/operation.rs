// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp
// Upstream: PROJ/src/iso19111/operation/projbasedoperation.cpp

//! Writes a [`CoordinateOperation`] as a PROJ string.

use super::conversion::write_conversion;
use super::shift::{write_epoch_set, write_point_motion};
use super::units::{write_angular_unit_convert_and_axis_swap, write_unit_convert_and_axis_swap};
use super::{ProjStringExport, ProjStringWriter};
use crate::conversion::{CoordinateOperation, Epochs};
use crate::crs::{GeodeticCrs, ProjectedCrs};
use crate::error::{CoreError, ExportProblem};
use crate::proj_string::ProjString;

impl ProjStringExport for CoordinateOperation {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        match self {
            Self::Conversion(operation) => {
                let source = self.source_crs().map(AsRef::as_ref);
                let target = self.target_crs().map(AsRef::as_ref);
                write_conversion(operation.conversion(), writer, source, target)?;
            }
            Self::Transformation(operation) => {
                operation.write_proj_string(writer)?;
            }
            Self::PointMotion(operation) => {
                write_point_motion(operation, writer)?;
            }
            Self::ProjBased(operation) if operation.steps().is_some() => {
                // Upstream wraps the parsed operation in the epochs.
                let (source_year, target_year) = self.epoch_years();
                if source_year > 0.0 {
                    write_epoch_set(writer, source_year);
                }
                writer.add_raw_steps(operation.steps().unwrap_or_default());
                if target_year > 0.0 {
                    write_epoch_set(writer, target_year);
                }
            }
            Self::ProjBased(operation) => {
                let parsed = ProjString::parse(operation.proj_string())
                    .map_err(|_| ExportProblem::UnsupportedConversion)?;
                writer.ingest(&parsed);
            }
            Self::Concatenated(operation) => {
                // Upstream wraps the steps in the epochs.
                let (source_year, target_year) = self.epoch_years();
                if source_year > 0.0 {
                    write_epoch_set(writer, source_year);
                }
                for step in operation.operations() {
                    step.write_proj_string(writer)?;
                }
                if target_year > 0.0 {
                    write_epoch_set(writer, target_year);
                }
            }
            Self::Inverse(forward) => {
                writer.start_inversion();
                let result = forward.write_proj_string(writer);
                writer.stop_inversion();
                result?;
            }
        }
        Ok(())
    }
}

impl CoordinateOperation {
    /// The rounded coordinate epochs, with a missing one filled in from the
    /// other. Zero means there is no epoch.
    fn epoch_years(&self) -> (f64, f64) {
        Epochs::new(self.source_epoch(), self.target_epoch()).years()
    }
}

impl ProjStringWriter {
    /// Upstream's `addAngularUnitConvertAndAxisSwap` of a geodetic CRS.
    pub fn add_geographic_units_and_order(&mut self, crs: &GeodeticCrs) {
        write_angular_unit_convert_and_axis_swap(crs, self);
    }

    /// Upstream's `addUnitConvertAndAxisSwap` of a projected CRS.
    pub fn add_projected_units_and_order(&mut self, crs: &ProjectedCrs) {
        write_unit_convert_and_axis_swap(crs.coordinate_system(), false, self);
    }
}
