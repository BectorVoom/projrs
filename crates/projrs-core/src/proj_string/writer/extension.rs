// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! The PROJ string that WKT 1 of GDAL keeps in `EXTENSION["PROJ4", ...]`.

use super::conversion::{write_conversion, write_custom};
use super::{ProjStringOptions, ProjStringWriter};
use crate::CoreError;
use crate::conversion::codes;
use crate::crs::{Crs, ProjectedCrs};
use crate::proj_string::web_mercator::web_mercator_text;

const SWEEP_X: &str = "Geostationary Satellite (Sweep X)";

/// Returns the string for a projected CRS that WKT 1 cannot describe alone, or
/// `None` if it needs none.
pub(crate) fn wkt1_extension(crs: &ProjectedCrs) -> Result<Option<String>, CoreError> {
    let conversion = crs.conversion();
    let method = conversion.method();
    let method_name = method.properties().name();

    if method.is_approx() {
        return conversion_text(crs, true).map(Some);
    }
    if method.epsg_code() == Some(codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR)
        || conversion.properties().name() == "Popular Visualisation Mercator"
    {
        return Ok(web_mercator_text(crs));
    }
    if method_name.starts_with("PROJ ") {
        let base = crs.base();
        if !base.is_geographic() {
            return Ok(None);
        }
        let mut writer = crs_writer(false);
        write_custom(conversion, &mut writer, method_name, Some(base))?;
        writer.add_flag("wktext");
        writer.add_flag("no_defs");
        return Ok(Some(writer.finish()));
    }
    if method_name == SWEEP_X {
        return conversion_text(crs, false).map(Some);
    }
    Ok(None)
}

fn crs_writer(approx_tmerc: bool) -> ProjStringWriter {
    let options = ProjStringOptions::new().with_approx_tmerc(approx_tmerc);
    let mut writer = ProjStringWriter::new(&options);
    writer.set_crs_export(true);
    writer
}

/// Writes the conversion of a CRS, with `+no_defs` at the end.
fn conversion_text(crs: &ProjectedCrs, approx_tmerc: bool) -> Result<String, CoreError> {
    let base = Crs::Geodetic(crs.base().as_ref().clone());
    let target = Crs::Projected(crs.clone());
    let mut writer = crs_writer(approx_tmerc);
    write_conversion(crs.conversion(), &mut writer, Some(&base), Some(&target))?;
    writer.add_flag("no_defs");
    Ok(writer.finish())
}
