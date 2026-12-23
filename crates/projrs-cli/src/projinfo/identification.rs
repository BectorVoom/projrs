// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The catalog entries that a CRS can be.

use projrs::projrs_core::crs::Crs;
use projrs::projrs_core::identification::{Found, IdentifyCatalog};
use projrs::projrs_core::metadata::Identifier;
use projrs::projrs_db::identify::AuthorityCatalog;

use super::database::Session;
use super::options::Options;
use super::report::{Done, Report};

fn identify(session: &Session, authority: &str, crs: &Crs) -> Result<Vec<Found>, String> {
    let catalog = session
        .catalog
        .as_ref()
        .map(|catalog| AuthorityCatalog::new(catalog, authority));
    let catalog = catalog
        .as_ref()
        .map(|catalog| catalog as &dyn IdentifyCatalog);
    // The catalog has the transformations of bound CRSs, which the CRS alone
    // does not know.
    if let (Crs::Bound(bound), Some(catalog)) = (crs, catalog) {
        let planner = session.planner().authority(authority).build();
        return planner
            .identify_bound(bound, catalog)
            .map_err(|error| error.to_string());
    }
    crs.identify(catalog).map_err(|error| error.to_string())
}

fn first_id(crs: &Crs) -> Option<(&str, &str)> {
    let id: &Identifier = crs.properties().identifiers().first()?;
    Some((id.code_space().unwrap_or_default(), id.code()))
}

/// How the line of a result names its CRS.
fn label(crs: &Crs) -> String {
    if let Some((authority, code)) = first_id(crs) {
        return format!("{authority}:{code}");
    }
    if let Crs::Bound(bound) = crs
        && let Some((authority, code)) = first_id(bound.base())
    {
        return format!("BoundCRS of {authority}:{code}");
    }
    if let Crs::Compound(compound) = crs
        && let [first, second] = compound.components()
        && let (Some((authority, horizontal)), Some((other, vertical))) =
            (first_id(first), first_id(second))
        && authority == other
    {
        return format!("{authority}:{horizontal}+{vertical}");
    }
    "un-identified CRS".to_owned()
}

pub(super) fn output(
    session: &Session,
    options: &Options,
    crs: &Crs,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    match identify(session, &options.authority, crs) {
        Ok(found) => {
            writeln!(
                report.out(),
                "\nIdentification match count: {}",
                found.len()
            )?;
            for entry in found {
                let label = label(&entry.crs);
                writeln!(report.out(), "{label}: {} %", entry.confidence)?;
            }
        }
        Err(error) => report.warn(format_args!("Identification failed: {error}"))?,
    }
    Ok(())
}
