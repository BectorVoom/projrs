// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! Makes an object from a text of the command line, as upstream's
//! `buildObject` does.

use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use projrs::projrs_core::catalog::{Catalog as _, NameCatalog, NameHit, NameSearch, NameType};
use projrs::projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs::projrs_core::crs::{Crs, CrsSource};
use projrs::projrs_core::metadata::is_equivalent_name;
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_core::wkt::{
    WktDialect, WktReader, upstream_error, upstream_grammar_error, upstream_warning,
};

use super::database::{Catalog, Session, message};
use super::options::{ObjectKind, Options};
use super::report::{Done, Report};

/// What a text should stand for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Any,
    /// A CRS, if the text is a name that several kinds of objects have.
    PreferredCrs,
    /// What `-k` says.
    Object(ObjectKind),
}

/// A text to read, and what to do with the object.
pub(super) struct Request<'a> {
    pub text: &'a str,
    pub epoch: &'a str,
    pub kind: Kind,
    /// What the messages call the text.
    pub context: &'a str,
    pub bound_to_wgs84: bool,
}

pub(super) fn build(
    session: &Session,
    options: &Options,
    request: &Request<'_>,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    let context = request.context;
    let mut text = match request.text.strip_prefix('@') {
        Some(path) => read_file(path, context, report)?,
        None => request.text.to_owned(),
    };
    if text.ends_with('\n') {
        text.pop();
    }
    if text.ends_with('\r') {
        text.pop();
    }
    let mut object = read(session, options, request, &mut text, report)?;

    if request.bound_to_wgs84
        && let UserObject::Crs(crs) = &object
    {
        let planner = session
            .planner()
            .intermediate_use(options.intermediate_use)
            .build();
        match planner.bound_to_wgs84(crs) {
            Ok(bound) => object = UserObject::Crs(bound),
            Err(error) => return report.fail(&format!("buildObject failed: {error}")),
        }
    }

    let source = session
        .catalog
        .as_ref()
        .map(|catalog| catalog as &dyn CrsSource);
    if options.promotes_to_3d {
        let promoted = match &object {
            UserObject::Crs(crs) => crs.promote_to_3d(None, source).map(UserObject::Crs),
            UserObject::CoordinateMetadata(metadata) => metadata
                .promote_to_3d(None, source)
                .map(UserObject::CoordinateMetadata),
            _ => Ok(object),
        };
        object = match promoted {
            Ok(object) => object,
            Err(error) => return report.fail(&format!("buildObject failed: {error}")),
        };
    }
    if options.normalizes_axis_order
        && let UserObject::Crs(crs) = &object
    {
        object = match crs.normalize_axis_order() {
            Ok(crs) => UserObject::Crs(crs),
            Err(error) => return report.fail(&format!("buildObject failed: {error}")),
        };
    }

    if !request.epoch.is_empty() {
        let UserObject::Crs(crs) = object else {
            return report.fail(&format!("{context}: applying epoch to a non-CRS object"));
        };
        object = with_epoch(session, crs, request.epoch, report)?;
    }
    Ok(object)
}

fn with_epoch(
    session: &Session,
    crs: Crs,
    epoch: &str,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    // As `std::stod`, which also reads a number with text after it.
    let Some(epoch) = leading_number(epoch) else {
        return report.fail("outputOperations() failed with: stod");
    };
    let takes_epoch = session
        .catalog
        .as_ref()
        .is_some_and(|catalog| catalog.takes_epoch(&crs).unwrap_or(false));
    match CoordinateMetadata::create_with_epoch_allowing_point_motion(crs, epoch, takes_epoch) {
        Ok(metadata) => Ok(UserObject::CoordinateMetadata(metadata)),
        Err(error) => report.fail(&format!("outputOperations() failed with: {error}")),
    }
}

fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim_start();
    (1..=text.len())
        .rev()
        .find_map(|end| text.get(..end)?.parse().ok())
}

fn read_file(path: &str, context: &str, report: &mut Report<'_, '_>) -> Result<String, Done> {
    const LIMIT: u64 = 1000 * 1000;
    let Ok(file) = File::open(path) else {
        return report.fail(&format!("{context}: cannot open {path}"));
    };
    let mut content = Vec::new();
    // A folder can be opened but not read. It then counts as an empty file.
    let _ = file.take(LIMIT + 1).read_to_end(&mut content);
    if content.len() as u64 > LIMIT {
        return report.fail(&format!("{context}: too big file"));
    }
    Ok(String::from_utf8_lossy(&content).into_owned())
}

/// The object of the text, without the changes that the options ask for.
fn read(
    session: &Session,
    options: &Options,
    request: &Request<'_>,
    text: &mut String,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    let kind = request.kind;
    let tokens: Vec<&str> = text.split(':').collect();
    if let [authority, code] = tokens[..] {
        let urn_type = match kind {
            Kind::Object(ObjectKind::Operation) => Some("coordinateOperation"),
            Kind::Object(ObjectKind::Ellipsoid) => Some("ellipsoid"),
            Kind::Object(ObjectKind::Datum) => Some("datum"),
            Kind::Object(ObjectKind::Ensemble) => Some("ensemble"),
            _ => None,
        };
        if let Some(urn_type) = urn_type {
            let urn = format!("urn:ogc:def:{urn_type}:{authority}::{code}");
            return from_user_input(session, &urn, text, request.context, report);
        }
    }
    // Convenience to be able to use C escaped strings.
    if text.len() > 2 && text.starts_with('"') && text.ends_with('"') && text.contains("\\\"") {
        *text = un_c_ify(text);
    }
    if WktDialect::guess(text).is_some() {
        return from_wkt(session, options, text, request.context, report);
    }
    match (&session.catalog, kind) {
        (Some(catalog), Kind::Object(object_kind)) if !text.contains(':') => {
            let types = match object_kind {
                ObjectKind::Operation => [NameType::CoordinateOperation],
                ObjectKind::Ellipsoid => [NameType::Ellipsoid],
                ObjectKind::Datum => [NameType::Datum],
                ObjectKind::Ensemble => [NameType::DatumEnsemble],
                ObjectKind::Crs => [NameType::Crs],
            };
            from_name(catalog, text, &types, request.context, report)
        }
        _ => {
            let object = from_user_input(session, text, text, request.context, report)?;
            match &session.catalog {
                Some(catalog)
                    if kind == Kind::PreferredCrs && !matches!(object, UserObject::Crs(_)) =>
                {
                    preferred_crs(catalog, text, object, request.context, report)
                }
                _ => Ok(object),
            }
        }
    }
}

fn parsing_failed<T>(
    context: &str,
    text: &str,
    reason: &str,
    report: &mut Report<'_, '_>,
) -> Result<T, Done> {
    report.fail(&format!("{context}: parsing of '{text}' failed: {reason}"))
}

fn from_user_input(
    session: &Session,
    input: &str,
    text: &str,
    context: &str,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    match session.context.create_from_user_input(input) {
        Ok(object) => Ok(object),
        Err(error) => parsing_failed(context, text, &message(&error), report),
    }
}

fn from_wkt(
    session: &Session,
    options: &Options,
    text: &str,
    context: &str,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    let mut reader = WktReader::new().with_strict(false);
    if let Some(catalog) = &session.catalog {
        reader = reader.with_catalog(catalog);
    }
    let read = match reader.read_with_report(text) {
        Ok(read) => read,
        Err(error) => {
            return parsing_failed(context, text, &upstream_error(text, &error), report);
        }
    };
    if !options.output.quiet {
        let warnings = read.warnings.iter();
        for warning in warnings.filter_map(|problem| upstream_warning(text, problem)) {
            report.warn(format_args!("Warning: {warning}"))?;
        }
        if !read.grammar_errors.is_empty()
            && let Some(error) = upstream_grammar_error(text)
        {
            report.warn(format_args!("Grammar error: {error}"))?;
        }
    }
    Ok(read.value.into())
}

fn object_of(catalog: &Catalog, hit: &NameHit) -> Result<UserObject, String> {
    use projrs::projrs_core::catalog::ObjectKind as Stored;
    let id = &hit.id;
    let object = match hit.kind {
        None => NameCatalog::coordinate_operation(catalog, id, true).map(UserObject::from),
        Some(Stored::Conversion) => NameCatalog::conversion(catalog, id)
            .map(|conversion| UserObject::Conversion((*conversion).clone())),
        Some(Stored::Ellipsoid) => NameCatalog::ellipsoid(catalog, id).map(UserObject::Ellipsoid),
        Some(Stored::PrimeMeridian) => {
            NameCatalog::prime_meridian(catalog, id).map(UserObject::PrimeMeridian)
        }
        Some(Stored::GeodeticDatum | Stored::VerticalDatum | Stored::EngineeringDatum) => {
            NameCatalog::datum(catalog, id).map(UserObject::Datum)
        }
        Some(Stored::DatumEnsemble) => NameCatalog::datum_ensemble(catalog, id)
            .map(|ensemble| UserObject::DatumEnsemble((*ensemble).clone())),
        Some(_) => catalog.crs(id).map(UserObject::Crs),
    };
    object.map_err(|error| super::database::catalog_message(&error))
}

fn find(
    catalog: &Catalog,
    text: &str,
    types: &[NameType],
    is_approximate: bool,
    limit: usize,
) -> Result<Vec<NameHit>, String> {
    let search = NameSearch {
        name: text,
        types,
        is_approximate,
        limit: Some(limit),
    };
    catalog
        .find_by_name("", &search)
        .map_err(|error| super::database::catalog_message(&error))
}

/// The names of several objects, as far as the message has room for them.
fn several_matches(hits: &[NameHit]) -> String {
    let mut message = "several objects matching this name: ".to_owned();
    for (index, hit) in hits.iter().enumerate() {
        if message.len() > 200 {
            message.push_str(", ...");
            break;
        }
        if index > 0 {
            message.push_str(", ");
        }
        message.push_str(&hit.name);
    }
    message
}

/// The object of a kind that has a name.
fn from_name(
    catalog: &Catalog,
    text: &str,
    types: &[NameType],
    context: &str,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    for is_approximate in [false, true] {
        let hits = match find(catalog, text, types, is_approximate, 10) {
            Ok(hits) => hits,
            Err(reason) => return parsing_failed(context, text, &reason, report),
        };
        let chosen = match hits.as_slice() {
            [only] => Some(only),
            _ => hits.iter().find(|hit| is_equivalent_name(&hit.name, text)),
        };
        if let Some(hit) = chosen {
            return match object_of(catalog, hit) {
                Ok(object) => Ok(object),
                Err(reason) => parsing_failed(context, text, &reason, report),
            };
        }
        if hits.len() > 1 {
            return report.fail(&format!("{context}: {}", several_matches(&hits)));
        }
    }
    // Upstream has no object here and fails on it.
    parsing_failed(context, text, "unrecognized format / unknown name", report)
}

/// The CRS with a name that stands for another kind of object too.
fn preferred_crs(
    catalog: &Catalog,
    text: &str,
    object: UserObject,
    context: &str,
    report: &mut Report<'_, '_>,
) -> Result<UserObject, Done> {
    let types = [NameType::Crs];
    let search = |is_approximate| find(catalog, text, &types, is_approximate, 2);
    let mut hits = match search(false) {
        Ok(hits) => hits,
        Err(reason) => return parsing_failed(context, text, &reason, report),
    };
    let mut is_approximate = false;
    if hits.is_empty() {
        is_approximate = true;
        hits = match search(true) {
            Ok(hits) => hits,
            Err(reason) => return parsing_failed(context, text, &reason, report),
        };
    }
    let chosen = match hits.as_slice() {
        [only] => only,
        _ if is_approximate => {
            let mut equivalent = hits
                .iter()
                .filter(|hit| is_equivalent_name(&hit.name, text));
            match (equivalent.next(), equivalent.next()) {
                (Some(_), Some(_)) => {
                    return report.fail(&format!("{context}: {}", several_matches(&hits)));
                }
                (Some(hit), None) => hit,
                (None, _) => return Ok(object),
            }
        }
        _ => return Ok(object),
    };
    match object_of(catalog, chosen) {
        Ok(object) => Ok(object),
        Err(reason) => parsing_failed(context, text, &reason, report),
    }
}

/// The content of a C string literal.
fn un_c_ify(text: &str) -> String {
    const QUOTE: &str = "{ESCAPED_DOUBLE_QUOTE}";
    let inner = text
        .get(1..text.len().saturating_sub(1))
        .unwrap_or_default();
    inner
        .replace("\\\"", QUOTE)
        .replace("\\n\"", "")
        .replace('"', "")
        .replace(QUOTE, "\"")
}

/// The source of names and authorities that writers of texts use.
pub(super) fn crs_source(session: &Session) -> Option<Arc<dyn CrsSource>> {
    let catalog = session.catalog.clone()?;
    Some(Arc::new(catalog))
}
