// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! `--list-crs`.

use projrs::projrs_core::metadata::Extent;
use projrs::projrs_db::search::{CrsFilter, ObjectType};
use projrs::projrs_ops::planner::SpatialCriterion;

use super::areas;
use super::database::Session;
use super::options::{Options, usage_error};
use super::report::{Done, Report};

pub(super) fn list(
    session: &Session,
    options: &Options,
    filter: &str,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let mut allows_deprecated = false;
    let mut types = Vec::new();
    let words = (!filter.is_empty()).then(|| filter.split(','));
    for word in words.into_iter().flatten() {
        match word.to_ascii_lowercase().as_str() {
            "allow_deprecated" => allows_deprecated = true,
            "geodetic" => types.extend([
                ObjectType::Geographic2dCrs,
                ObjectType::Geographic3dCrs,
                ObjectType::GeocentricCrs,
            ]),
            "geocentric" => types.push(ObjectType::GeocentricCrs),
            "geographic" => {
                types.extend([ObjectType::Geographic2dCrs, ObjectType::Geographic3dCrs]);
            }
            "geographic_2d" => types.push(ObjectType::Geographic2dCrs),
            "geographic_3d" => types.push(ObjectType::Geographic3dCrs),
            "vertical" => types.push(ObjectType::VerticalCrs),
            "projected" => types.push(ObjectType::ProjectedCrs),
            "compound" => types.push(ObjectType::CompoundCrs),
            "engineering" => types.push(ObjectType::EngineeringCrs),
            _ => {
                return usage_error(
                    report,
                    &format!("Unrecognized value for option --list-crs: {word}"),
                );
            }
        }
    }

    // If the name has several areas, the names of the areas of the CRSs are
    // searched instead.
    let area_text = options.area.to_ascii_lowercase();
    let bbox = areas::filter(session, options, false, report)?;
    let criterion = options.spatial_criterion.unwrap_or_default();
    let Some(catalog) = &session.catalog else {
        return Err(Done::Failed);
    };
    let authorities = if options.output.allowed_authorities.is_empty() {
        vec![String::new()]
    } else {
        options.output.allowed_authorities.clone()
    };
    let crs_filter = CrsFilter {
        allow_deprecated: allows_deprecated,
        ..CrsFilter::default()
    };
    for authority in &authorities {
        let list = match catalog.search(authority).crs_list(&crs_filter) {
            Ok(list) => list,
            Err(error) => return report.fail(&format!("ERROR: list-crs failed with: {error}")),
        };
        for crs in list {
            if !types.is_empty() && !types.contains(&crs.kind) {
                continue;
            }
            if let Some(bbox) = &bbox {
                let Some([west, south, east, north]) = crs.bounds else {
                    continue;
                };
                let extent = match Extent::from_bounds(west, south, east, north) {
                    Ok(extent) => extent,
                    Err(error) => {
                        return report.fail(&format!("ERROR: list-crs failed with: {error}"));
                    }
                };
                let is_wanted = match criterion {
                    SpatialCriterion::StrictContainment => bbox.contains(&extent),
                    SpatialCriterion::PartialIntersection => bbox.intersects(&extent),
                };
                if !is_wanted {
                    continue;
                }
            } else if !area_text.is_empty() && !crs.area.to_ascii_lowercase().contains(&area_text) {
                continue;
            }
            let deprecated = if crs.is_deprecated {
                " [deprecated]"
            } else {
                ""
            };
            writeln!(
                report.out(),
                "{}:{} \"{}\"{deprecated}",
                crs.id.authority(),
                crs.id.code(),
                crs.name
            )?;
        }
    }
    Ok(())
}
