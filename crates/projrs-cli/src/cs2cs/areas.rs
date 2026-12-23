// Upstream: PROJ/src/apps/cs2cs.cpp

//! `--area`: an area of use of the catalog, by its code or name.

use std::io::Write;

use projrs::{AreaOfInterest, Context};

use crate::messages::Stop;

/// The area that a code such as `EPSG:1262` or a name stands for.
pub(super) fn find(
    context: &Context,
    name: &str,
    errors: &mut dyn Write,
) -> Result<AreaOfInterest, Stop> {
    let catalog = match context.catalog() {
        Ok(catalog) => catalog,
        Err(error) => {
            writeln!(errors, "ERROR: Cannot create database connection: {error}")?;
            return Err(Stop::Exit(1));
        }
    };
    let mut extent = None;
    if !name.contains(' ')
        && let [authority, code] = name.split(':').collect::<Vec<_>>().as_slice()
    {
        extent = Some(catalog.extent(authority, code));
    }
    let extent = match extent {
        Some(extent) => extent,
        None => {
            let search = catalog.search("");
            let mut found = search.areas_by_name(name, false);
            if found.as_ref().is_ok_and(|found| found.len() != 1) {
                found = search.areas_by_name(name, true);
            }
            let found = match found {
                Ok(found) => found,
                Err(error) => {
                    writeln!(errors, "Area of use retrieval failed: {error}")?;
                    return Err(Stop::Exit(1));
                }
            };
            match found.as_slice() {
                [id] => catalog.extent(id.authority(), id.code()),
                [] => {
                    writeln!(errors, "No area of use matching provided name")?;
                    return Err(Stop::Exit(1));
                }
                candidates => {
                    writeln!(
                        errors,
                        "Several candidates area of use matching provided name :"
                    )?;
                    for id in candidates {
                        let extent = catalog.extent(id.authority(), id.code()).ok();
                        let description = extent.as_ref().and_then(|e| e.description());
                        writeln!(
                            errors,
                            "  {}:{} : {}",
                            id.authority(),
                            id.code(),
                            description.unwrap_or_default()
                        )?;
                    }
                    return Err(Stop::Exit(1));
                }
            }
        }
    };
    let extent = match extent {
        Ok(extent) => extent,
        Err(error) => {
            writeln!(errors, "Area of use retrieval failed: {error}")?;
            return Err(Stop::Exit(1));
        }
    };
    // Only an area with one box is used.
    let bounds = match extent.geographic_elements() {
        [bounds] => bounds,
        _ => {
            writeln!(errors, "Area of use retrieval failed: no bounding box")?;
            return Err(Stop::Exit(1));
        }
    };
    let area = AreaOfInterest::new(bounds.west(), bounds.south(), bounds.east(), bounds.north());
    // With the name, operations for exactly this area come first.
    let area = area.map(|area| match extent.description() {
        Some(name) => area.with_name(name),
        None => area,
    });
    area.map_err(|error| {
        let written = writeln!(errors, "Area of use retrieval failed: {error}");
        written.map_or_else(Stop::Io, |()| Stop::Exit(1))
    })
}
