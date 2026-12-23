// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The words that a shell can offer for the next argument.

use projrs::Context;
use projrs::projrs_core::catalog::{NameCatalog, NameSearch, NameType};
use projrs::projrs_core::crs::Crs;
use projrs::projrs_db::search::{CrsFilter, CrsInfo, ObjectType};

use super::database::Catalog;
use super::report::Report;

const OPTIONS: [&str; 31] = [
    "-o",
    "-k",
    "--summary",
    "-q",
    "--area",
    "--bbox",
    "--spatial-test",
    "--crs-extent-use",
    "--grid-check",
    "--pivot-crs",
    "--show-superseded",
    "--hide-ballpark",
    "--accuracy",
    "--allow-ellipsoidal-height-as-vertical-crs",
    "--boundcrs-to-wgs84",
    "--authority",
    "--main-db-path",
    "--aux-db-path",
    "--identify",
    "--3d",
    "--output-id",
    "--c-ify",
    "--single-line",
    "--searchpaths",
    "--remote-data",
    "--list-crs",
    "--dump-db-structure",
    "-s",
    "--s_epoch",
    "-t",
    "--t_epoch",
];

fn authorities(catalog: Option<&Catalog>) -> Option<Vec<String>> {
    let found = catalog?.search("").authorities().ok()?;
    Some(found.into_iter().collect())
}

fn crs_list(catalog: &Catalog, authority: &str) -> Vec<CrsInfo> {
    let filter = CrsFilter {
        allow_deprecated: true,
        ..CrsFilter::default()
    };
    let list = catalog.search(authority).crs_list(&filter);
    list.unwrap_or_default()
}

fn escaped(text: &str) -> String {
    text.replace(' ', "\\ ")
}

/// Writes the words with spaces between them.
fn words(words: &[String], report: &mut Report<'_, '_>) -> std::io::Result<()> {
    write!(report.out(), "{}", words.join(" "))
}

fn line(text: &str, report: &mut Report<'_, '_>) -> std::io::Result<()> {
    writeln!(report.out(), "{text}")
}

/// The answer to `projinfo completion projinfo <arguments>`.
pub(super) fn suggest(
    arguments: &[String],
    context: &Context,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    if arguments.iter().any(String::is_empty) {
        return Ok(());
    }
    let catalog = context.catalog().ok();
    let catalog = catalog.as_ref();
    let authority_words = |start: &str| {
        authorities(catalog).map(|names| {
            let names = names.into_iter().filter(|name| name.starts_with(start));
            names.map(|name| format!("{name}:")).collect::<Vec<_>>()
        })
    };
    let Some(last) = arguments.last() else {
        if let Some(names) = authority_words("") {
            line(&names.join(" "), report)?;
        }
        return Ok(());
    };
    let mut has_words = false;
    if let [only] = arguments
        && !only.starts_with('-')
        && !only.contains(':')
        && let Some(names) = authority_words(only)
    {
        has_words = !names.is_empty();
        words(&names, report)?;
    }

    let before_last = arguments.iter().rev().nth(1);
    let is_option = |option: &str| last == option || before_last.is_some_and(|one| one == option);
    if is_option("-k") {
        return line("crs operation datum ensemble ellipsoid", report);
    }
    if is_option("-o") {
        let formats = if last.starts_with("WKT1:") {
            "GDAL ESRI"
        } else if last.starts_with("WKT2:") {
            "2019 2015"
        } else {
            "all PROJ WKT2:2019 WKT2:2015 WKT1:GDAL WKT1:ESRI PROJJSON SQL"
        };
        return line(formats, report);
    }
    if is_option("--spatial-test") {
        return line("contains intersects", report);
    }
    if is_option("--crs-extent-use") {
        return line("none both intersection smallest", report);
    }
    if is_option("--grid-check") {
        return line("none discard_missing sort known_available", report);
    }
    if is_option("--pivot-crs") {
        if last.ends_with(':') {
            return Ok(());
        }
        write!(report.out(), "always if_no_direct_transformation never")?;
        if let Some(names) = authorities(catalog) {
            for name in names {
                write!(report.out(), " {name}:")?;
            }
            writeln!(report.out())?;
        }
        return Ok(());
    }
    if last.starts_with('-') {
        if OPTIONS.contains(&last.as_str()) {
            return Ok(());
        }
        // `authority_words` wrote nothing before an option.
        return line(&OPTIONS.join(" "), report);
    }
    let Some(catalog) = catalog else {
        return Ok(());
    };
    if let Some((authority, start)) = last.split_once(':') {
        return codes(catalog, authority, start, has_words, report);
    }
    names(catalog, arguments, last, has_words, report)
}

/// The codes of an authority that start in a way, with their names.
fn codes(
    catalog: &Catalog,
    authority: &str,
    start: &str,
    has_words: bool,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    let found: Vec<CrsInfo> = crs_list(catalog, authority)
        .into_iter()
        .filter(|crs| !crs.is_deprecated && crs.id.code().starts_with(start))
        .collect();
    let found: Vec<String> = match found.as_slice() {
        // A single code comes without its name.
        [only] => vec![escaped(only.id.code())],
        _ => found
            .iter()
            .map(|crs| escaped(&format!("{} -- {}", crs.id.code(), crs.name)))
            .collect(),
    };
    if has_words && !found.is_empty() {
        write!(report.out(), " ")?;
    }
    words(&found, report)?;
    writeln!(report.out())
}

/// The names of CRSs that start in the way of the last argument.
fn names(
    catalog: &Catalog,
    arguments: &[String],
    last: &str,
    mut has_words: bool,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    // A name in quotes can come in several arguments.
    let mut start = last.to_owned();
    for (index, argument) in arguments.iter().enumerate().rev() {
        if argument.len() >= 2 && argument.ends_with('"') {
            break;
        }
        if argument.len() >= 2 && argument.starts_with('"') {
            let rest = arguments.get(index..).unwrap_or_default().join(" ");
            rest.get(1..).unwrap_or_default().clone_into(&mut start);
            break;
        }
    }

    for authority in ["EPSG", ""] {
        for crs in crs_list(catalog, authority) {
            if crs.is_deprecated || !crs.name.starts_with(&start) {
                continue;
            }
            let mut name = crs.name.as_str();
            // The shell replaces only the word after `+` or `/`.
            if let Some(sign @ ('+' | '/')) = last.chars().next()
                && last.len() == 1
                && let Some((_, after)) = name.split_once(sign)
                && let Some(after) = after.strip_prefix(' ')
            {
                name = after;
            }
            let space = if has_words { " " } else { "" };
            write!(report.out(), "{space}{}", escaped(name))?;
            has_words = true;
        }
        if has_words {
            writeln!(report.out())?;
            break;
        }
    }

    // For `NAD83(HARN) / California Albers +`, offer vertical CRSs.
    if !has_words && let Some((horizontal, _)) = start.split_once(" +") {
        vertical_names(catalog, horizontal, report)?;
    }
    Ok(())
}

/// The vertical CRSs that fit the area of a horizontal CRS with a name.
fn vertical_names(
    catalog: &Catalog,
    horizontal: &str,
    report: &mut Report<'_, '_>,
) -> std::io::Result<()> {
    let search = NameSearch {
        name: horizontal,
        types: &[NameType::Crs],
        is_approximate: true,
        limit: None,
    };
    let Ok(hits) = catalog.find_by_name("", &search) else {
        return Ok(());
    };
    // Upstream looks only for geographic 2D, projected, and engineering CRSs.
    let found = hits.iter().find_map(|hit| {
        let crs = projrs::projrs_core::catalog::Catalog::crs(catalog, &hit.id).ok()?;
        let is_horizontal = match &crs {
            Crs::Geodetic(geodetic) => {
                geodetic.is_geographic() && geodetic.coordinate_system().axes().len() == 2
            }
            Crs::Projected(_) | Crs::Engineering(_) => true,
            _ => false,
        };
        is_horizontal.then_some(crs)
    });
    let Some(crs) = found else {
        return Ok(());
    };
    let [domain] = crs.domains() else {
        return Ok(());
    };
    let Some(extent) = domain
        .domain_of_validity()
        .filter(|extent| extent.geographic_elements().len() == 1)
    else {
        return Ok(());
    };
    let authority = crs.properties().identifiers().first();
    let authority = authority.and_then(|id| id.code_space()).unwrap_or_default();
    let region = |area: &str| {
        let end = area.find(" -").unwrap_or(area.len());
        area.get(..end).unwrap_or(area).to_owned()
    };
    let wanted = region(extent.description().unwrap_or_default());
    let list = crs_list(catalog, authority);
    for is_world in [false, true] {
        let mut names = Vec::new();
        for info in &list {
            if info.is_deprecated
                || info.bounds.is_none()
                || info.kind != ObjectType::VerticalCrs
                || info.name.starts_with("EPSG example")
            {
                continue;
            }
            let area = region(&info.area);
            let is_wanted = if is_world {
                area == "World."
            } else {
                !wanted.is_empty() && area == wanted
            };
            if is_wanted {
                names.push(escaped(&info.name));
            }
        }
        if !names.is_empty() {
            words(&names, report)?;
            writeln!(report.out())?;
            break;
        }
    }
    Ok(())
}
