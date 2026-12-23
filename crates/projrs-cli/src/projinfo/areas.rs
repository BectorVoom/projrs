// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The area of `--bbox` or `--area`.

use projrs::projrs_core::metadata::Extent;

use super::database::{Catalog, Session, catalog_message};
use super::options::{Options, number, usage_error};
use super::report::{Done, Report};

/// The area that the options name, or `None` if they name none.
///
/// With `needs_one`, a name of several areas is an error.
pub(super) fn filter(
    session: &Session,
    options: &Options,
    needs_one: bool,
    report: &mut Report<'_, '_>,
) -> Result<Option<Extent>, Done> {
    if !options.bbox.is_empty() {
        return from_bbox(&options.bbox, report).map(Some);
    }
    if options.area.is_empty() {
        return Ok(None);
    }
    let Some(catalog) = &session.catalog else {
        return Err(Done::Failed);
    };
    from_name(catalog, &options.area, needs_one, report)
}

fn from_bbox(text: &str, report: &mut Report<'_, '_>) -> Result<Extent, Done> {
    let words: Vec<&str> = text.split(',').collect();
    let [west, south, east, north] = words[..] else {
        return usage_error(
            report,
            &format!("Incorrect number of values for option --bbox: {text}"),
        );
    };
    let (Some(west), Some(south), Some(east), Some(north)) =
        (number(west), number(south), number(east), number(north))
    else {
        return usage_error(
            report,
            &format!("Invalid value for option --bbox: {text}, non double value"),
        );
    };
    const MARGIN: f64 = 10.0;
    let is_narrow = west.abs() <= 90.0 && east.abs() <= 90.0;
    if south < -90.0 - MARGIN && is_narrow {
        report.warn(format_args!(
            "Warning: suspicious south latitude: {}",
            general(south)
        ))?;
    }
    if north > 90.0 + MARGIN && is_narrow {
        report.warn(format_args!(
            "Warning: suspicious north latitude: {}",
            general(north)
        ))?;
    }
    match Extent::from_bounds(west, south, east, north) {
        Ok(extent) => Ok(extent),
        Err(error) => usage_error(
            report,
            &format!("Invalid value for option --bbox: {text}, {error}"),
        ),
    }
}

/// A number as a C++ stream writes it: at most 6 digits.
fn general(value: f64) -> String {
    let scientific = format!("{value:.5e}");
    let Some((digits, exponent)) = scientific.split_once('e') else {
        return value.to_string();
    };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let trim = |text: &str| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    if !(-4..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim(digits), exponent.unsigned_abs());
    }
    let decimals = usize::try_from(5 - exponent).unwrap_or(0);
    trim(&format!("{value:.decimals$}"))
}

fn extent(
    catalog: &Catalog,
    authority: &str,
    code: &str,
    report: &mut Report<'_, '_>,
) -> Result<Extent, Done> {
    match catalog.extent(authority, code) {
        Ok(extent) => Ok(extent),
        Err(error) => report.fail(&format!(
            "Area of use retrieval failed: {}",
            catalog_message(&error)
        )),
    }
}

fn from_name(
    catalog: &Catalog,
    area: &str,
    needs_one: bool,
    report: &mut Report<'_, '_>,
) -> Result<Option<Extent>, Done> {
    if !area.contains(' ')
        && let Some((authority, code)) = area.split_once(':')
        && !code.contains(':')
    {
        return extent(catalog, authority, code, report).map(Some);
    }
    let search = |is_approximate: bool, report: &mut Report<'_, '_>| match catalog
        .search("")
        .areas_by_name(area, is_approximate)
    {
        Ok(found) => Ok(found),
        Err(error) => report.fail(&format!("Area of use retrieval failed: {error}")),
    };
    let mut found = search(false, report)?;
    if found.len() != 1 {
        found = search(true, report)?;
    }
    match found.as_slice() {
        [only] => extent(catalog, only.authority(), only.code(), report).map(Some),
        [] => report.fail("No area of use matching provided name"),
        _ if needs_one => {
            report.warn(format_args!(
                "Several candidates area of use matching provided name :"
            ))?;
            for id in &found {
                let extent = extent(catalog, id.authority(), id.code(), report)?;
                report.warn(format_args!(
                    "  {}:{} : {}",
                    id.authority(),
                    id.code(),
                    extent.description().unwrap_or_default()
                ))?;
            }
            Err(Done::Failed)
        }
        _ => Ok(None),
    }
}
