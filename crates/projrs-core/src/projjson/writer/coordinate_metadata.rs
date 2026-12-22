// Upstream: PROJ/src/iso19111/io.cpp

//! Writes coordinate metadata as PROJJSON.

use super::{ProjJsonExport, ProjJsonWriter};
use crate::coordinate_metadata::CoordinateMetadata;

impl ProjJsonExport for CoordinateMetadata {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        w.object(Some("CoordinateMetadata"), false, |w| {
            w.key("crs");
            self.crs().write_projjson(w);
            if let Some(epoch) = self.epoch() {
                w.number_member("coordinateEpoch", epoch);
            }
        });
    }
}
