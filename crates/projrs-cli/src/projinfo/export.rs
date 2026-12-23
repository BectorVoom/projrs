// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! Writes one object in the formats of the command line.

use std::collections::BTreeSet;

use projrs::projrs_core::CoreError;
use projrs::projrs_core::catalog::{Catalog as _, ObjectKind};
use projrs::projrs_core::conversion::CoordinateOperation;
use projrs::projrs_core::crs::Crs;
use projrs::projrs_core::object::ObjectProperties;
use projrs::projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs::projrs_core::projjson::{ProjJsonExport, ProjJsonOptions};
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use projrs::projrs_ops::planner::grid_names;

use super::database::{Catalog, Session};
use super::export_errors;
use super::insert_sql;
use super::object_input::crs_source;
use super::options::{Options, Output};
use super::report::{Done, Report};

/// The name and identifiers of an object that has them.
fn identified(object: &UserObject) -> Option<ObjectProperties> {
    Some(match object {
        UserObject::Crs(crs) => crs.properties().clone(),
        UserObject::Datum(datum) => datum.properties().clone(),
        UserObject::DatumEnsemble(ensemble) => ensemble.properties().clone(),
        UserObject::Ellipsoid(ellipsoid) => ellipsoid.properties().clone(),
        UserObject::PrimeMeridian(meridian) => meridian.properties().clone(),
        UserObject::Conversion(conversion) => conversion.properties().clone(),
        UserObject::Transformation(transformation) => transformation.properties().clone(),
        UserObject::Operation(operation) => operation.properties(),
        UserObject::CoordinateSystem(_) | UserObject::Axis(_) => ObjectProperties::default(),
        UserObject::CoordinateMetadata(_) | UserObject::Identifier(_) => return None,
    })
}

/// The object as a coordinate operation.
fn operation(object: &UserObject) -> Option<CoordinateOperation> {
    match object {
        UserObject::Transformation(transformation) => {
            Some(CoordinateOperation::Transformation(transformation.clone()))
        }
        UserObject::Operation(operation) => Some(operation.clone()),
        _ => None,
    }
}

/// The PROJ string, or `None` if the object has no such form.
fn proj_text(
    session: &Session,
    options: &Options,
    object: &UserObject,
) -> Option<(bool, Result<String, String>)> {
    let multi_line = |is_crs: bool| {
        ProjStringOptions::new().with_multi_line(!options.output.single_line && !is_crs)
    };
    let written = match object {
        UserObject::Crs(crs) => {
            if !matches!(
                crs,
                Crs::Geodetic(_)
                    | Crs::Vertical(_)
                    | Crs::Projected(_)
                    | Crs::Compound(_)
                    | Crs::Bound(_)
            ) {
                return None;
            }
            let planner = session
                .planner()
                .intermediate_use(options.intermediate_use)
                .build();
            let text = planner
                .bound_to_wgs84(crs)
                .map_err(|error| error.to_string())
                .and_then(|bound| {
                    let text = bound.to_proj_string(&multi_line(true));
                    text.map_err(|error| error.to_string())
                });
            return Some((true, text));
        }
        UserObject::Ellipsoid(ellipsoid) => ellipsoid.to_proj_string(&multi_line(false)),
        UserObject::PrimeMeridian(meridian) => meridian.to_proj_string(&multi_line(false)),
        UserObject::Conversion(conversion) => conversion.to_proj_string(&multi_line(false)),
        UserObject::Transformation(transformation) => {
            transformation.to_proj_string(&multi_line(false))
        }
        UserObject::Operation(operation) => operation.to_proj_string(&multi_line(false)),
        _ => return None,
    };
    let written = written.map_err(|error| {
        let unwritable = operation(object).and_then(|operation| unimplemented_step(&operation));
        match unwritable {
            Some(name) => format!("Unimplemented {name}"),
            None => error.to_string(),
        }
    });
    Some((false, written))
}

/// The name of the first transformation that has no PROJ string, which is what
/// upstream's message says.
fn unimplemented_step(operation: &CoordinateOperation) -> Option<String> {
    match operation {
        CoordinateOperation::Transformation(transformation) => transformation
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
            .then(|| transformation.properties().name().to_owned()),
        CoordinateOperation::Concatenated(concatenated) => concatenated
            .operations()
            .iter()
            .find_map(unimplemented_step),
        CoordinateOperation::Inverse(forward) => unimplemented_step(forward),
        _ => None,
    }
}

/// The WKT form, or `None` if the object has none.
fn wkt_text(object: &UserObject, options: &WktOptions) -> Option<Result<String, CoreError>> {
    Some(match object {
        UserObject::CoordinateMetadata(metadata) => metadata.to_wkt(options),
        UserObject::Crs(crs) => crs.to_wkt(options),
        UserObject::Datum(datum) => datum.to_wkt(options),
        UserObject::DatumEnsemble(ensemble) => ensemble.to_wkt(options),
        UserObject::Ellipsoid(ellipsoid) => ellipsoid.to_wkt(options),
        UserObject::PrimeMeridian(meridian) => meridian.to_wkt(options),
        UserObject::CoordinateSystem(system) => system.to_wkt(options),
        UserObject::Axis(axis) => axis.to_wkt(options),
        UserObject::Conversion(conversion) => conversion.to_wkt(options),
        UserObject::Transformation(transformation) => transformation.to_wkt(options),
        UserObject::Operation(operation) => operation.to_wkt(options),
        UserObject::Identifier(identifier) => identifier.to_wkt(options),
    })
}

fn json_text(object: &UserObject, options: &ProjJsonOptions) -> Result<String, CoreError> {
    Ok(match object {
        UserObject::CoordinateMetadata(metadata) => metadata.to_projjson(options),
        UserObject::Crs(crs) => crs.to_projjson(options),
        UserObject::Datum(datum) => datum.to_projjson(options),
        UserObject::DatumEnsemble(ensemble) => ensemble.to_projjson(options),
        UserObject::Ellipsoid(ellipsoid) => ellipsoid.to_projjson(options),
        UserObject::PrimeMeridian(meridian) => meridian.to_projjson(options),
        UserObject::CoordinateSystem(system) => system.to_projjson(options),
        UserObject::Axis(axis) => axis.to_projjson(options),
        UserObject::Conversion(conversion) => conversion.to_projjson(options),
        UserObject::Transformation(transformation) => transformation.to_projjson(options),
        UserObject::Operation(operation) => operation.to_projjson(options)?,
        UserObject::Identifier(identifier) => identifier.to_projjson(options),
    })
}

/// A C string literal with the text.
fn c_ify(text: &str) -> String {
    const QUOTE: &str = "{DOUBLE_QUOTE}";
    let text = text
        .replace('"', QUOTE)
        .replace('\n', "\\n\"\n\"")
        .replace(QUOTE, "\\\"");
    format!("\"{text}\"")
}

/// Puts an empty line between two formats.
struct Formats<'a> {
    output: &'a Output,
    has_written: bool,
}

impl Formats<'_> {
    fn head(&mut self, title: &str, report: &mut Report<'_, '_>) -> std::io::Result<()> {
        if self.has_written {
            writeln!(report.out())?;
        }
        if !self.output.quiet {
            writeln!(report.out(), "{title}:")?;
        }
        self.has_written = true;
        Ok(())
    }

    /// Writes one WKT or PROJJSON form, or why there is none.
    fn write(
        &mut self,
        name: &str,
        text: Result<String, String>,
        report: &mut Report<'_, '_>,
    ) -> std::io::Result<()> {
        match text {
            Ok(text) if self.output.c_ify => writeln!(report.out(), "{}", c_ify(&text)),
            Ok(text) => writeln!(report.out(), "{text}"),
            Err(error) => report.warn(format_args!("Error when exporting to {name}: {error}")),
        }
    }
}

fn deprecation(
    session: &Session,
    object: &UserObject,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    writeln!(report.out(), "Warning: object is deprecated")?;
    if let UserObject::Crs(crs) = object
        && let Some(catalog) = &session.catalog
        && let Some(alternatives) = non_deprecated(catalog, crs)
    {
        if !alternatives.is_empty() {
            writeln!(report.out(), "Alternative non-deprecated CRS:")?;
        }
        for alternative in alternatives {
            if let Some(id) = alternative.properties().identifiers().first() {
                let authority = id.code_space().unwrap_or_default();
                writeln!(report.out(), "  {authority}:{}", id.code())?;
            }
        }
    }
    writeln!(report.out())
}

/// The CRSs that replace a deprecated one, or `None` if they cannot be read.
fn non_deprecated(catalog: &Catalog, crs: &Crs) -> Option<Vec<Crs>> {
    let kind = match crs {
        Crs::Geodetic(_) => ObjectKind::GeodeticCrs,
        Crs::Projected(_) => ObjectKind::ProjectedCrs,
        Crs::Vertical(_) => ObjectKind::VerticalCrs,
        Crs::Compound(_) => ObjectKind::CompoundCrs,
        _ => return Some(Vec::new()),
    };
    let id = crs.properties().identifiers().first()?;
    let id = projrs::projrs_core::catalog::AuthorityCode::new(id.code_space()?, id.code());
    let ids = catalog.non_deprecated(kind, &id).ok()?;
    ids.iter().map(|id| catalog.crs(id).ok()).collect()
}

pub(super) fn output(
    session: &Session,
    options: &Options,
    object: &UserObject,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let output = &options.output;
    let properties = identified(object);
    if !output.quiet
        && properties
            .as_ref()
            .is_some_and(ObjectProperties::is_deprecated)
    {
        deprecation(session, object, report)?;
    }

    let mut formats = Formats {
        output,
        has_written: false,
    };
    if output.proj
        && let Some((is_crs, text)) = proj_text(session, options, object)
    {
        if !output.quiet {
            let title = if is_crs {
                "PROJ.4 string"
            } else {
                "PROJ string"
            };
            writeln!(report.out(), "{title}:")?;
        }
        match text {
            Ok(text) => writeln!(report.out(), "{text}")?,
            Err(error) => {
                report.warn(format_args!("Error when exporting to PROJ string: {error}"))?
            }
        }
        formats.has_written = true;
    }

    write_wkt(session, options, object, &mut formats, report)?;

    if output.projjson {
        formats.head("PROJJSON", report)?;
        let mut json = ProjJsonOptions::new().with_multi_line(!output.single_line);
        if let Some(source) = crs_source(session) {
            json = json.with_source(source);
        }
        let text = json_text(object, &json).map_err(|error| error.to_string());
        formats.write("PROJJSON", text, report)?;
    }

    if properties.is_some() && session.catalog.is_some() && output.sql {
        if formats.has_written {
            writeln!(report.out())?;
        }
        if !output.quiet {
            writeln!(report.out(), "SQL:")?;
        }
        insert_sql::output(session, output, object, report)?;
    }

    if !output.quiet && session.catalog.is_some() && std::env::var_os(NO_GRID_CHECK).is_none() {
        missing_grids(session, object, report)?;
    }
    Ok(())
}

fn write_wkt(
    session: &Session,
    options: &Options,
    object: &UserObject,
    formats: &mut Formats<'_>,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let output = &options.output;
    // Upstream writes no WKT 1 for a conversion.
    let is_conversion = match object {
        UserObject::Conversion(_) => true,
        UserObject::Operation(operation) => operation.as_conversion().is_some(),
        _ => false,
    };
    let versions = [
        (output.wkt2_2015, WktVersion::Wkt2_2015, "WKT2:2015"),
        (
            output.wkt2_2015_simplified,
            WktVersion::Wkt2_2015Simplified,
            "WKT2:2015_SIMPLIFIED",
        ),
        (output.wkt2_2019, WktVersion::Wkt2_2019, "WKT2:2019"),
        (
            output.wkt2_2019_simplified,
            WktVersion::Wkt2_2019Simplified,
            "WKT2:2019_SIMPLIFIED",
        ),
        (
            output.wkt1_gdal && !is_conversion,
            WktVersion::Wkt1Gdal,
            "WKT1:GDAL",
        ),
        (
            output.wkt1_esri && !is_conversion,
            WktVersion::Wkt1Esri,
            "WKT1:ESRI",
        ),
    ];
    for (is_wanted, version, name) in versions {
        if !is_wanted {
            continue;
        }
        let mut wkt = WktOptions::new(version).with_strict(!output.lax);
        if output.single_line {
            wkt = wkt.with_multi_line(false);
        }
        if version == WktVersion::Wkt1Gdal {
            wkt = wkt.with_ellipsoidal_height_as_vertical_crs(output.allows_ellipsoidal_height);
        }
        if let Some(source) = crs_source(session) {
            wkt = wkt.with_source(source);
        }
        let Some(text) = wkt_text(object, &wkt) else {
            continue;
        };
        formats.head(&format!("{name} string"), report)?;
        let is_wkt1 = matches!(version, WktVersion::Wkt1Gdal | WktVersion::Wkt1Esri);
        let is_written = text.is_ok();
        let text = text.map_err(|error| export_errors::wkt(object, version, &error));
        formats.write(name, text, report)?;
        // Upstream has an empty line after WKT 1.
        if is_wkt1 && is_written {
            writeln!(report.out())?;
        }
    }
    Ok(())
}

/// The variable that stops all looks for grid files.
pub(super) const NO_GRID_CHECK: &str = "PROJINFO_NO_GRID_CHECK";

fn missing_grids(
    session: &Session,
    object: &UserObject,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let Some(operation) = operation(object) else {
        return Ok(());
    };
    let names: BTreeSet<String> = grid_names(&operation);
    let mut is_first = true;
    for name in names {
        let record = match session.context.grid_record(&name) {
            Ok(record) => record,
            Err(error) => {
                report.warn(format_args!("Error in gridsNeeded(): {error}"))?;
                return Ok(());
            }
        };
        if record.is_available {
            continue;
        }
        let out = report.out();
        if is_first {
            writeln!(out)?;
            is_first = false;
        }
        write!(out, "Grid {name} needed but not found on the system.")?;
        if !record.package_name.is_empty() {
            write!(
                out,
                " Can be obtained from the {} package",
                record.package_name
            )?;
            if !record.url.is_empty() {
                write!(out, " at {}", record.url)?;
            }
            write!(out, ", or on CDN")?;
        } else if !record.url.is_empty() {
            write!(out, " Can be obtained at {}", record.url)?;
        }
        writeln!(out)?;
    }
    Ok(())
}
