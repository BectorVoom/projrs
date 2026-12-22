// Upstream: PROJ/src/iso19111/crs.cpp

//! Writes [`Crs`] and its parts as PROJ strings.

use super::conversion::write_conversion;
use super::{ProjStringExport, ProjStringOptions, ProjStringWriter};
use crate::crs::{
    BoundCrs, CompoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, ProjectedCrs, VerticalCrs,
};
use crate::datum::GeodeticDatum;
use crate::error::{CoreError, ExportProblem};
use crate::object::Criterion;

/// Finishes a CRS with `+no_defs` and `+type=crs` where they are missing.
fn finish_crs(writer: &mut ProjStringWriter) {
    if writer.add_no_defs() && !writer.has_param("no_defs") {
        writer.add_flag("no_defs");
    }
    if !writer.has_param("type") {
        writer.add_value("type", "crs");
    }
    writer.set_crs_export(false);
}

/// Writes a CRS with the final `+no_defs` and `+type=crs`.
fn export_crs(
    write: impl FnOnce(&mut ProjStringWriter) -> Result<(), CoreError>,
    options: &ProjStringOptions,
) -> Result<String, CoreError> {
    let mut writer = ProjStringWriter::new(options);
    writer.set_crs_export(true);
    write(&mut writer)?;
    finish_crs(&mut writer);
    Ok(writer.finish())
}

/// Writes any CRS part with the final `+no_defs` and `+type=crs`.
fn export_crs_part(
    value: &impl ProjStringExport,
    options: &ProjStringOptions,
) -> Result<String, CoreError> {
    export_crs(|writer| value.write_proj_string(writer), options)
}

/// Writes one CRS without the final `+no_defs` and `+type=crs`.
fn write_crs_inner(crs: &Crs, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    match crs {
        Crs::Geodetic(inner) => inner.write_proj_string(writer),
        Crs::Projected(inner) => inner.write_proj_string(writer),
        Crs::Vertical(inner) => inner.write_proj_string(writer),
        Crs::Compound(inner) => inner.write_proj_string(writer),
        Crs::Bound(inner) => inner.write_proj_string(writer),
        _ => Err(ExportProblem::UnsupportedCrs.into()),
    }
}

// Writes a whole CRS. The parts add neither `+no_defs` nor `+type=crs`.
impl ProjStringExport for Crs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        writer.set_crs_export(true);
        write_crs_inner(self, writer)?;
        finish_crs(writer);
        Ok(())
    }
}

impl ProjStringExport for GeodeticCrs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        write_geodetic(self, writer)
    }

    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        export_crs_part(self, options)
    }
}

impl ProjStringExport for ProjectedCrs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        if !self.proj_extension().is_empty() {
            ingest_extension(self.proj_extension(), writer)?;
            return Ok(());
        }
        let base = Crs::Geodetic(self.base().as_ref().clone());
        let target = Crs::Projected(self.clone());
        write_conversion(self.conversion(), writer, Some(&base), Some(&target))?;
        Ok(())
    }

    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        export_crs_part(self, options)
    }
}

impl ProjStringExport for DerivedProjectedCrs {
    fn write_proj_string(&self, _writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        Err(ExportProblem::UnsupportedCrs.into())
    }
}

impl ProjStringExport for VerticalCrs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        if self.base().is_some() {
            return Err(ExportProblem::UnsupportedCrs.into());
        }
        if !writer.vertical_grids().is_empty() {
            let grids = writer.vertical_grids().to_owned();
            writer.add_value("geoidgrids", &grids);
            if !writer.geoid_crs().is_empty() {
                let geoid = writer.geoid_crs().to_owned();
                writer.add_value("geoid_crs", &geoid);
            }
        }
        if let Some(unit) = self
            .coordinate_system()
            .axes()
            .first()
            .map(|axis| axis.unit())
        {
            if let Some(name) = unit.proj_name() {
                writer.add_value("vunits", name);
            } else {
                writer.add_value(
                    "vto_meter",
                    &crate::proj_string::format_parameter(unit.conversion_to_si()),
                );
            }
        }
        Ok(())
    }

    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        export_crs_part(self, options)
    }
}

impl ProjStringExport for CompoundCrs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        let components = self.components();
        let first = components.first();
        let base_name = first
            .and_then(|first| first.geographic_crs())
            .map(|geodetic| geodetic.properties().name().to_owned());
        writer.set_base_geographic(base_name.as_deref());
        for component in components {
            match component.as_ref() {
                Crs::Geodetic(inner) => inner.write_proj_string(writer)?,
                Crs::Projected(inner) => inner.write_proj_string(writer)?,
                Crs::Vertical(inner) => inner.write_proj_string(writer)?,
                Crs::Compound(inner) => inner.write_proj_string(writer)?,
                Crs::Bound(inner) => inner.write_proj_string(writer)?,
                _ => {}
            }
        }
        writer.set_base_geographic(None);
        Ok(())
    }

    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        export_crs_part(self, options)
    }
}

impl ProjStringExport for BoundCrs {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        write_bound(self, writer)
    }

    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        export_crs_part(self, options)
    }
}

/// Writes an extension string and notes that `+no_defs` stays out.
fn ingest_extension(text: &str, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    let text = text.replace(" +type=crs", "");
    let parsed =
        crate::proj_string::ProjString::parse(&text).map_err(|_| ExportProblem::UnsupportedCrs)?;
    writer.ingest(&parsed);
    writer.set_add_no_defs(false);
    Ok(())
}

/// Writes a geodetic CRS.
fn write_geodetic(geodetic: &GeodeticCrs, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    if !geodetic.proj_extension().is_empty() {
        ingest_extension(geodetic.proj_extension(), writer)?;
        return Ok(());
    }
    if let Some(conversion) = geodetic.conversion() {
        if !geodetic.is_geographic() {
            return Err(ExportProblem::UnsupportedCrs.into());
        }
        return write_derived_geographic(conversion, geodetic, writer);
    }
    if geodetic.is_geocentric() {
        if !writer.is_crs_export() {
            writer.add_step("cart");
        } else {
            writer.add_step("geocent");
        }
        write_datum_info(geodetic, writer)?;
        super::units::write_geocentric_unit_conversion(geodetic, writer)?;
    } else if geodetic.is_spherical_planetocentric() {
        if !writer.is_crs_export() {
            if !writer.omit_longlat()
                || geodetic.prime_meridian().longitude().si_value() != 0.0
                || !geodetic.ellipsoid().is_sphere()
                || !writer.towgs84().is_empty()
                || !writer.horizontal_grids().is_empty()
            {
                writer.add_step("geoc");
                write_datum_info(geodetic, writer)?;
            }
            super::units::write_angular_unit_convert_and_axis_swap(geodetic, writer);
        } else {
            return Err(ExportProblem::UnsupportedCrs.into());
        }
    } else if geodetic.is_geographic() {
        write_geographic(geodetic, writer)?;
    } else {
        return Err(ExportProblem::UnsupportedCrs.into());
    }
    Ok(())
}

/// Writes a derived geographic CRS, which holds an oblique rotation, with its
/// source and target so that the datum follows the conversion.
fn write_derived_geographic(
    conversion: &crate::conversion::Conversion,
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let name = conversion.method().properties().name();
    let is_oblique = [
        "PROJ ob_tran o_proj=longlat",
        "PROJ ob_tran o_proj=lonlat",
        "PROJ ob_tran o_proj=latlon",
        "PROJ ob_tran o_proj=latlong",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || name.eq_ignore_ascii_case("Pole rotation (GRIB convention)")
        || name.eq_ignore_ascii_case("Pole rotation (netCDF CF convention)");
    if !is_oblique {
        return Err(ExportProblem::UnsupportedCrs.into());
    }
    let Some(base) = geodetic.base() else {
        return Err(ExportProblem::UnsupportedCrs.into());
    };
    let source = Crs::Geodetic(base.as_ref().clone());
    let target = Crs::Geodetic(geodetic.clone());
    write_conversion(conversion, writer, Some(&source), Some(&target))?;
    Ok(())
}

/// Writes a geographic CRS.
fn write_geographic(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let prime_meridian = geodetic.prime_meridian().longitude().si_value();
    if !writer.omit_longlat()
        || prime_meridian != 0.0
        || !writer.towgs84().is_empty()
        || !writer.horizontal_grids().is_empty()
    {
        writer.add_step("longlat");
        if writer.legacy_context()
            && writer.towgs84().is_empty()
            && writer.horizontal_grids().is_empty()
        {
            let datum = geodetic.single_datum();
            if datum.is_equivalent_to(&GeodeticDatum::epsg_6326(), Criterion::Equivalent, None) {
                writer.add_value("ellps", "WGS84");
            } else if datum.is_equivalent_to(
                &GeodeticDatum::epsg_6269(),
                Criterion::Equivalent,
                None,
            ) {
                writer.add_value("ellps", "GRS80");
            } else {
                write_datum_info(geodetic, writer)?;
            }
        } else {
            write_datum_info(geodetic, writer)?;
        }
    }
    if !writer.is_crs_export() {
        super::units::write_angular_unit_convert_and_axis_swap(geodetic, writer);
    }
    if geodetic.has_over() {
        writer.add_flag("over");
    }
    Ok(())
}

/// Writes the datum of a geodetic CRS, then `+towgs84` and `+nadgrids`.
pub(super) fn write_datum_info(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let towgs84 = writer.towgs84().to_owned();
    let grids = writer.horizontal_grids().to_owned();
    let mut written = false;
    if writer.is_crs_export()
        && towgs84.is_empty()
        && grids.is_empty()
        && geodetic.single_datum().properties().name() != "unknown"
    {
        let datum = geodetic.single_datum();
        if datum.is_equivalent_to(&GeodeticDatum::epsg_6326(), Criterion::Equivalent, None) {
            writer.add_value("datum", "WGS84");
            written = true;
        } else if datum.is_equivalent_to(&GeodeticDatum::epsg_6267(), Criterion::Equivalent, None) {
            writer.add_value("datum", "NAD27");
            written = true;
        } else if datum.is_equivalent_to(&GeodeticDatum::epsg_6269(), Criterion::Equivalent, None) {
            if writer.legacy_context() {
                writer.add_value("ellps", "GRS80");
            } else {
                writer.add_value("datum", "NAD83");
            }
            written = true;
        }
    }
    if !written {
        geodetic.ellipsoid().write_proj_string(writer)?;
        geodetic.prime_meridian().write_proj_string(writer)?;
    }
    if !towgs84.is_empty() {
        writer.add_numbers("towgs84", &towgs84);
    }
    if !grids.is_empty() {
        writer.add_value("nadgrids", &grids);
    }
    Ok(())
}

/// Writes a bound CRS.
fn write_bound(bound: &BoundCrs, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    let base: &Crs = bound.base();
    let is_exportable = matches!(
        base,
        Crs::Geodetic(_) | Crs::Projected(_) | Crs::Vertical(_) | Crs::Compound(_) | Crs::Bound(_)
    );
    if !is_exportable {
        return Err(ExportProblem::UnsupportedCrs.into());
    }
    if let Some(grids) = bound.vertical_grids_named(writer.base_geographic()) {
        let geoid = if bound.is_hub_named("WGS 84") {
            "WGS84"
        } else {
            "horizontal_crs"
        };
        writer.set_vertical_grids(grids, geoid);
        write_crs_inner(base, writer)?;
        writer.set_vertical_grids("", "");
        return Ok(());
    }
    if bound.is_hub_named("WGS 84")
        && let Some(grids) = bound.transformation().nadgrids()
    {
        writer.set_horizontal_grids(grids);
        write_crs_inner(base, writer)?;
        writer.set_horizontal_grids("");
        return Ok(());
    }
    if is_towgs84_compatible(bound) {
        let Some(params) = bound.transformation().towgs84_parameters() else {
            return Err(ExportProblem::UnsupportedCrs.into());
        };
        writer.set_towgs84(&params);
    }
    write_crs_inner(base, writer)?;
    writer.set_towgs84(&[]);
    Ok(())
}

/// Returns whether the hub is a geodetic CRS named "WGS 84", in any case.
fn is_towgs84_compatible(bound: &BoundCrs) -> bool {
    bound.hub().geodetic_crs().is_some() && bound.is_hub_named("WGS 84")
}
