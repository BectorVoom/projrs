// Upstream: PROJ/src/apps/projinfo.cpp
// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The program `projinfo`.

mod areas;
mod completion;
mod crs_list;
mod database;
mod export;
mod export_errors;
mod identification;
mod insert_sql;
mod object_input;
mod operations;
mod options;
mod report;

use projrs::Context;
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_core::wkt::WktDialect;

use crate::{RELEASE, Streams};
use database::Session;
use object_input::{Kind, Request};
use options::{Command, Options};
use report::{Done, Report};

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(_name: &str, arguments: &[String], streams: &mut Streams<'_>) -> std::io::Result<u8> {
    let mut report = Report::new(streams);
    if std::env::var_os("PROJ_LIB").is_some() && std::env::var_os("PROJ_DATA").is_none() {
        report.warn(format_args!(
            "DeprecationWarning: PROJ_LIB environment variable is deprecated, and will be removed \
             in a future release. You are encouraged to set PROJ_DATA instead."
        ))?;
    }
    match run(arguments, &mut report) {
        Ok(()) => Ok(0),
        Err(Done::Failed) => Ok(1),
        Err(Done::Stream(error)) => Err(error),
    }
}

fn run(arguments: &[String], report: &mut Report<'_, '_>) -> Result<(), Done> {
    if arguments.is_empty() {
        report.warn(format_args!("{RELEASE}"))?;
        options::usage(report, true)?;
        return Err(Done::Failed);
    }
    if let [first, _, rest @ ..] = arguments
        && first == "completion"
    {
        completion::suggest(rest, &Context::from_env(), report)?;
        return Ok(());
    }
    let options = match options::parse(arguments, report)? {
        Command::Run(options) => options,
        Command::Help => {
            options::usage(report, false)?;
            return Ok(());
        }
        Command::SearchPaths => {
            for path in Context::from_env().settings().search_paths() {
                writeln!(report.out(), "{}", path.display())?;
            }
            return Ok(());
        }
        Command::RemoteData => {
            remote_data(report)?;
            return Ok(());
        }
    };
    run_options(*options, report)
}

fn remote_data(report: &mut Report<'_, '_>) -> std::io::Result<()> {
    let out = report.out();
    if cfg!(not(feature = "network")) {
        writeln!(out, "Status: disabled\nReason: build without Curl support")?;
        return Ok(());
    }
    let context = Context::from_env();
    let network = context.settings().network();
    if network.is_enabled {
        writeln!(out, "Status: enabled\nURL: {}", network.endpoint)
    } else {
        writeln!(
            out,
            "Status: disabled\nReason: not enabled in proj.ini or PROJ_NETWORK=ON not specified"
        )
    }
}

fn run_options(mut options: Options, report: &mut Report<'_, '_>) -> Result<(), Done> {
    if !options.bbox.is_empty() && !options.area.is_empty() {
        return report.fail("ERROR: --bbox and --area are exclusive");
    }
    if options.dumps_structure && options.positional.len() == 1 && !options.has_output_switch {
        // Implicit settings in --output-db-structure mode + object
        options.has_output_switch = true;
        options.output.sql = true;
        options.output.quiet = true;
    }
    if options.output.sql && options.output.id.is_none() {
        if options.output.all {
            options.output.sql = false;
            report.warn(format_args!(
                "WARNING: SQL output disable since --output-id AUTH:CODE has not been specified."
            ))?;
        } else {
            return report.fail(
                "ERROR: --output-id AUTH:CODE must be specified when SQL output is enabled.",
            );
        }
    }

    let session = Session::open(&options, report)?;

    if options.dumps_structure {
        match session.context.database_structure() {
            Ok(statements) => {
                for statement in statements {
                    writeln!(report.out(), "{statement}")?;
                }
            }
            Err(error) => {
                return report.fail(&format!("ERROR: getDatabaseStructure() failed: {error}"));
            }
        }
    }

    if let Some(filter) = &options.list_crs {
        crs_list::list(&session, &options, filter, report)?;
    }

    let mut user_text = String::new();
    if options.source.is_empty() && options.target.is_empty() && options.positional.len() == 2 {
        let mut positional = std::mem::take(&mut options.positional).into_iter();
        options.source = positional.next().unwrap_or_default();
        options.target = positional.next().unwrap_or_default();
    } else if let [only] = options.positional.as_slice() {
        user_text.clone_from(only);
    } else if let Some(second) = options.positional.get(1) {
        return options::usage_error(report, &format!("Too many parameters: {second}"));
    }

    match (options.source.is_empty(), options.target.is_empty()) {
        (false, true) => {
            return options::usage_error(report, "Source CRS specified, but missing target CRS");
        }
        (true, false) => {
            return options::usage_error(report, "Target CRS specified, but missing source CRS");
        }
        (false, false) if !options.positional.is_empty() => {
            return options::usage_error(report, "Unused extra value");
        }
        (true, true) if options.positional.is_empty() => {
            if options.dumps_structure || options.list_crs.is_some() {
                return Ok(());
            }
            return options::usage_error(report, "Missing user string");
        }
        _ => {}
    }

    if !options.has_output_switch {
        options.output.proj = true;
        options.output.wkt2_2019 = true;
    }
    if options.output.quiet && options.output.format_count() != 1 {
        return options::usage_error(report, "-q can only be used with a single output format");
    }

    if user_text.is_empty() {
        let bbox = areas::filter(&session, &options, true, report)?;
        operations::output(&session, &options, bbox, report)
    } else {
        describe(&session, &options, &user_text, report)
    }
}

/// Writes the object that one text describes.
fn describe(
    session: &Session,
    options: &Options,
    text: &str,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let request = Request {
        text,
        epoch: "",
        kind: options.kind.map_or(Kind::Any, Kind::Object),
        context: "input string",
        bound_to_wgs84: options.bound_to_wgs84,
    };
    let object = object_input::build(session, options, &request, report)?;
    if options.guesses_dialect {
        let dialect = match WktDialect::guess(text) {
            Some(WktDialect::Wkt2_2019) => "WKT2_2019",
            Some(WktDialect::Wkt2_2015) => "WKT2_2015",
            Some(WktDialect::Wkt1Gdal) => "WKT1_GDAL",
            Some(WktDialect::Wkt1Esri) => "WKT1_ESRI",
            None => "Not WKT / unknown",
        };
        writeln!(report.out(), "Guessed WKT dialect: {dialect}")?;
    }
    export::output(session, options, &object, report)?;
    if options.identifies
        && let UserObject::Crs(crs) = &object
    {
        identification::output(session, options, crs, report)?;
    }
    Ok(())
}
