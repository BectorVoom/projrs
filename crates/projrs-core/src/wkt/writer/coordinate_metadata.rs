// Upstream: PROJ/src/iso19111/io.cpp

//! Writes coordinate metadata as WKT.

use super::{WktExport, WktWriter};
use crate::CoreError;
use crate::coordinate_metadata::CoordinateMetadata;

impl WktExport for CoordinateMetadata {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() || !w.is_2019() {
            return Err(crate::ExportProblem::NeedsWkt2_2019.into());
        }
        w.node("COORDINATEMETADATA", false, |w| {
            self.crs().write_wkt(w)?;
            if let Some(epoch) = self.epoch() {
                w.node("EPOCH", false, |w| {
                    w.number(epoch);
                    Ok(())
                })?;
            }
            Ok(())
        })
    }
}
