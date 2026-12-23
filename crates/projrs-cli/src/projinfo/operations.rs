// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The operations between two CRSs.

use projrs::projrs_core::conversion::CoordinateOperation;
use projrs::projrs_core::crs::{Crs, CrsSource};
use projrs::projrs_core::metadata::{Extent, is_equivalent_name};
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_ops::planner::{GridUse, SpatialCriterion, grid_names, requires_input_time};

use super::database::Session;
use super::export::{self, NO_GRID_CHECK};
use super::object_input::{self, Kind, Request};
use super::options::Options;
use super::report::{Done, Report};

/// The source or the target.
struct End {
    crs: Crs,
    epoch: Option<f64>,
}

fn end(
    session: &Session,
    options: &Options,
    [text, epoch]: [&str; 2],
    role: &str,
    report: &mut Report<'_, '_>,
) -> Result<End, Done> {
    let request = Request {
        text,
        epoch,
        kind: Kind::PreferredCrs,
        context: &format!("{role} CRS"),
        bound_to_wgs84: false,
    };
    match object_input::build(session, options, &request, report)? {
        UserObject::Crs(crs) => Ok(End { crs, epoch: None }),
        UserObject::CoordinateMetadata(metadata) => Ok(End {
            crs: metadata.crs().clone(),
            epoch: metadata.epoch(),
        }),
        _ => report.fail(&format!(
            "{role} CRS string is not a CRS or a CoordinateMetadata"
        )),
    }
}

fn is_3d(crs: &Crs) -> bool {
    match crs {
        Crs::Compound(_) => true,
        Crs::Geodetic(crs) => crs.coordinate_system().axes().len() == 3,
        Crs::Projected(crs) => crs.coordinate_system().axes().len() == 3,
        _ => false,
    }
}

/// The 3D form of a CRS that was given by its name, if the catalog has one.
fn promoted_by_name(session: &Session, crs: &Crs, text: &str) -> Option<Crs> {
    let source = session.catalog.as_ref()? as &dyn CrsSource;
    if crs.properties().identifiers().is_empty()
        || !is_equivalent_name(text, crs.properties().name())
    {
        return None;
    }
    let promoted = crs.promote_to_3d(None, Some(source)).ok()?;
    (!promoted.properties().identifiers().is_empty()).then_some(promoted)
}

/// Writes the operations. As upstream, a CRS that cannot be read does not
/// change the exit code.
pub(super) fn output(
    session: &Session,
    options: &Options,
    bbox: Option<Extent>,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    match write(session, options, bbox, report) {
        // These two are the exceptions of upstream.
        Err(Done::Failed) if options.source_epoch.is_empty() && options.target_epoch.is_empty() => {
            Ok(())
        }
        other => other,
    }
}

fn write(
    session: &Session,
    options: &Options,
    bbox: Option<Extent>,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let mut source = end(
        session,
        options,
        [&options.source, &options.source_epoch],
        "source",
        report,
    )?;
    let mut target = end(
        session,
        options,
        [&options.target, &options.target_epoch],
        "target",
        report,
    )?;
    // For example `-s "WGS 84 + EGM96 height" -t "WGS 84"`.
    if source.epoch.is_none() && target.epoch.is_none() && !options.promotes_to_3d {
        if is_3d(&target.crs) && !is_3d(&source.crs) {
            if let Some(promoted) = promoted_by_name(session, &source.crs, &options.source) {
                source.crs = promoted;
            }
        } else if is_3d(&source.crs)
            && !is_3d(&target.crs)
            && let Some(promoted) = promoted_by_name(session, &target.crs, &options.target)
        {
            target.crs = promoted;
        }
    }

    let network = session.context.settings().network().is_enabled;
    let grid_use = options.grid_use.unwrap_or(if network {
        GridUse::KnownAvailable
    } else {
        GridUse::Sorting
    });
    let search = |criterion: SpatialCriterion| {
        let ignores_body = std::env::var("PROJ_IGNORE_CELESTIAL_BODY").is_ok_and(|value| {
            !["NO", "FALSE", "OFF"]
                .iter()
                .any(|no| value.eq_ignore_ascii_case(no))
        });
        let mut planner = session
            .planner()
            .spatial_criterion(criterion)
            .extent_use(options.extent_use)
            .grid_use(grid_use)
            .intermediate_use(options.intermediate_use)
            .intermediates(options.intermediates.clone())
            .use_proj_grid_names(options.uses_proj_grid_names)
            .discard_superseded(!options.shows_superseded)
            .allow_ballpark(options.allows_ballpark)
            .ignore_celestial_body(ignores_body);
        if !options.authority.is_empty() {
            planner = planner.authority(&options.authority);
        }
        if options.accuracy >= 0.0 {
            planner = planner.desired_accuracy(options.accuracy);
        }
        if let Some(area) = &bbox {
            planner = planner.area_of_interest(area.clone());
        }
        if let Some(epoch) = source.epoch {
            planner = planner.source_epoch(epoch);
        }
        if let Some(epoch) = target.epoch {
            planner = planner.target_epoch(epoch);
        }
        planner.build().operations(&source.crs, &target.crs)
    };
    let criterion = options.spatial_criterion.unwrap_or_default();
    let list = match search(criterion) {
        Ok(list) => list,
        Err(error) => {
            report.warn(format_args!("createOperations() failed with: {error}"))?;
            return Ok(());
        }
    };
    let mut wider_count = 0;
    let mut wider_is_better = false;
    if options.spatial_criterion.is_none()
        && let Ok(wider) = search(SpatialCriterion::PartialIntersection)
    {
        wider_count = wider.len();
        if let ([wider], [first]) = (wider.as_slice(), list.as_slice()) {
            wider_is_better = wider.properties().name() != first.properties().name();
        }
    }

    if options.output.quiet
        && let Some(first) = list.first()
    {
        return export::output(session, options, &first.clone().into(), report);
    }
    writeln!(report.out(), "Candidate operations found: {}", list.len())?;
    if wider_count > list.len() {
        writeln!(
            report.out(),
            "Note: using '--spatial-test intersects' would bring more results ({wider_count})"
        )?;
    } else if wider_is_better {
        writeln!(
            report.out(),
            "Note: using '--spatial-test intersects' would bring more relevant results."
        )?;
    }
    for (number, operation) in (1..).zip(&list) {
        if options.is_summary {
            summary(session, grid_use, operation, report)?;
            continue;
        }
        if number > 1 {
            writeln!(report.out())?;
        }
        writeln!(
            report.out(),
            "-------------------------------------\nOperation No. {number}:\n"
        )?;
        summary(session, grid_use, operation, report)?;
        writeln!(report.out())?;
        export::output(session, options, &operation.clone().into(), report)?;
    }
    Ok(())
}

/// One line about an operation.
fn summary(
    session: &Session,
    grid_use: GridUse,
    operation: &CoordinateOperation,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    let properties = operation.properties();
    let out = report.out();
    match properties.identifiers().first() {
        Some(id) => write!(out, "{}:{}", id.code_space().unwrap_or_default(), id.code())?,
        None => write!(out, "unknown id")?,
    }
    let name = properties.name();
    let name = if name.is_empty() {
        "unknown name"
    } else {
        name
    };
    write!(out, ", {name}, ")?;
    match operation.accuracies().first() {
        Some(accuracy) => write!(out, "{} m", accuracy.value())?,
        None if operation.as_conversion().is_some() => write!(out, "0 m")?,
        None => write!(out, "unknown accuracy")?,
    }
    let area = operation
        .domains()
        .first()
        .and_then(|domain| domain.domain_of_validity())
        .and_then(Extent::description);
    write!(out, ", {}", area.unwrap_or("unknown domain of validity"))?;
    if operation.has_ballpark_transformation() {
        write!(out, ", has ballpark transformation")?;
    }
    if session.catalog.is_some() && std::env::var_os(NO_GRID_CHECK).is_none() {
        for name in grid_names(operation) {
            let Ok(record) = session.context.grid_record(&name) else {
                break;
            };
            if !record.is_available {
                write!(out, ", at least one grid missing")?;
                if grid_use == GridUse::KnownAvailable && !record.package_name.is_empty() {
                    write!(out, " on the system, but available on CDN")?;
                }
                break;
            }
        }
    }
    if requires_input_time(operation) {
        write!(out, ", time-dependent operation")?;
    }
    writeln!(out)
}
