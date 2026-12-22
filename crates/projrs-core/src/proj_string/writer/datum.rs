// Upstream: PROJ/src/iso19111/datum.cpp

//! Writes [`EllipsoidDefinition`] and [`PrimeMeridian`] as PROJ strings.

use super::{ProjStringExport, ProjStringWriter};
use crate::CoreError;
use crate::datum::{EllipsoidDefinition, PrimeMeridian};
use crate::proj_string::format_parameter;

impl ProjStringExport for EllipsoidDefinition {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        if let Some((name, _)) = self.proj_name() {
            writer.add_value("ellps", name);
            return Ok(());
        }
        let semi_major = self.semi_major_axis().si_value();
        if self.is_sphere() {
            writer.add_value("R", &format_parameter(semi_major));
            return Ok(());
        }
        writer.add_value("a", &format_parameter(semi_major));
        if self.inverse_flattening().is_some() {
            writer.add_value("rf", &format_parameter(self.computed_inverse_flattening()));
        } else {
            writer.add_value(
                "b",
                &format_parameter(self.computed_semi_minor_axis().si_value()),
            );
        }
        Ok(())
    }
}

impl ProjStringExport for PrimeMeridian {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        if self.longitude().si_value() != 0.0 {
            if let Some(name) = self.proj_name() {
                writer.add_value("pm", name);
                return Ok(());
            }
            writer.add_number(
                "pm",
                self.longitude()
                    .convert_to(&crate::unit::UnitOfMeasure::DEGREE),
            );
        }
        Ok(())
    }
}
