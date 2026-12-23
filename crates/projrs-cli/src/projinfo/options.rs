// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! The command line.

use projrs::projrs_core::catalog::AuthorityCode;
use projrs::projrs_ops::planner::{ExtentUse, GridUse, IntermediateUse, SpatialCriterion};

use super::report::{Done, Report};

/// The formats to write, and how.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // One flag for each option.
pub(super) struct Output {
    pub quiet: bool,
    pub proj: bool,
    pub wkt2_2019: bool,
    pub wkt2_2019_simplified: bool,
    pub wkt2_2015: bool,
    pub wkt2_2015_simplified: bool,
    pub wkt1_gdal: bool,
    pub wkt1_esri: bool,
    pub projjson: bool,
    pub sql: bool,
    /// Whether `-o all` was given.
    pub all: bool,
    pub c_ify: bool,
    pub single_line: bool,
    pub lax: bool,
    pub allows_ellipsoidal_height: bool,
    /// The authority and code of `--output-id`.
    pub id: Option<(String, String)>,
    pub allowed_authorities: Vec<String>,
}

impl Output {
    pub(super) fn format_count(&self) -> usize {
        [
            self.proj,
            self.wkt2_2019,
            self.wkt2_2019_simplified,
            self.wkt2_2015,
            self.wkt2_2015_simplified,
            self.wkt1_gdal,
            self.wkt1_esri,
            self.projjson,
            self.sql,
        ]
        .into_iter()
        .filter(|&is_set| is_set)
        .count()
    }

    /// Applies one word of `-o`. Returns `false` if it is unknown.
    fn set_format(&mut self, word: &str) -> bool {
        let lower = word.to_ascii_lowercase();
        let (name, is_set) = match lower.strip_prefix('-') {
            Some(name) => (name, false),
            None => (lower.as_str(), true),
        };
        // `WKT2_2019`, `WKT2-2019`, and `WKT2:2019` are the same.
        let name = name.replacen(['-', ':'], "_", 1);
        match name.as_str() {
            "all" if is_set => {
                self.all = true;
                self.proj = true;
                self.wkt2_2019 = true;
                self.wkt2_2015 = true;
                self.wkt1_gdal = true;
                self.wkt1_esri = true;
                self.projjson = true;
                self.sql = true;
            }
            "default" if is_set => {
                self.proj = true;
                self.wkt2_2019 = true;
                self.wkt2_2015 = false;
                self.wkt1_gdal = false;
            }
            "proj" => self.proj = is_set,
            "wkt_all" => {
                self.wkt2_2019 = is_set;
                self.wkt2_2015 = is_set;
                self.wkt1_gdal = is_set;
            }
            "wkt2_2019" | "wkt2_2018" => self.wkt2_2019 = is_set,
            "wkt2_2019_simplified" | "wkt2_2018_simplified" if is_set => {
                self.wkt2_2019_simplified = true;
            }
            "wkt2_2015" => self.wkt2_2015 = is_set,
            "wkt2_2015_simplified" if is_set => self.wkt2_2015_simplified = true,
            "wkt1_gdal" => self.wkt1_gdal = is_set,
            "wkt1_esri" => self.wkt1_esri = is_set,
            "projjson" => self.projjson = is_set,
            "sql" => self.sql = is_set,
            _ => return false,
        }
        true
    }
}

/// What `-k` says a text stands for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ObjectKind {
    Crs,
    Operation,
    Ellipsoid,
    Datum,
    Ensemble,
}

#[allow(clippy::struct_excessive_bools)] // One flag for each option.
pub(super) struct Options {
    pub positional: Vec<String>,
    pub source: String,
    pub source_epoch: String,
    pub target: String,
    pub target_epoch: String,
    pub has_output_switch: bool,
    pub output: Output,
    pub kind: Option<ObjectKind>,
    pub is_summary: bool,
    pub bbox: String,
    pub area: String,
    /// `None` if `--spatial-test` was not given.
    pub spatial_criterion: Option<SpatialCriterion>,
    pub extent_use: ExtentUse,
    pub bound_to_wgs84: bool,
    /// `None` means that the network settings decide.
    pub grid_use: Option<GridUse>,
    pub intermediate_use: IntermediateUse,
    pub intermediates: Vec<AuthorityCode>,
    pub uses_proj_grid_names: bool,
    pub main_database: String,
    pub auxiliary_databases: Vec<String>,
    pub guesses_dialect: bool,
    pub authority: String,
    pub identifies: bool,
    pub shows_superseded: bool,
    pub allows_ballpark: bool,
    pub promotes_to_3d: bool,
    pub normalizes_axis_order: bool,
    pub accuracy: f64,
    pub dumps_structure: bool,
    /// The filter of `--list-crs`.
    pub list_crs: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            positional: Vec::new(),
            source: String::new(),
            source_epoch: String::new(),
            target: String::new(),
            target_epoch: String::new(),
            has_output_switch: false,
            output: Output::default(),
            kind: None,
            is_summary: false,
            bbox: String::new(),
            area: String::new(),
            spatial_criterion: None,
            extent_use: ExtentUse::Smallest,
            bound_to_wgs84: false,
            grid_use: None,
            intermediate_use: IntermediateUse::IfNoDirect,
            intermediates: Vec::new(),
            uses_proj_grid_names: true,
            main_database: String::new(),
            auxiliary_databases: Vec::new(),
            guesses_dialect: false,
            authority: String::new(),
            identifies: false,
            shows_superseded: false,
            allows_ballpark: true,
            promotes_to_3d: false,
            normalizes_axis_order: false,
            accuracy: -1.0,
            dumps_structure: false,
            list_crs: None,
        }
    }
}

/// What the command line asks for.
pub(super) enum Command {
    Run(Box<Options>),
    Help,
    SearchPaths,
    RemoteData,
}

/// A number as upstream's `c_locale_stod` reads it.
pub(super) fn number(text: &str) -> Option<f64> {
    text.trim_start().parse().ok()
}

/// Writes a message and the usage to standard error.
pub(super) fn usage_error<T>(report: &mut Report<'_, '_>, message: &str) -> Result<T, Done> {
    report.warn(format_args!("{message}"))?;
    usage(report, true)?;
    Err(Done::Failed)
}

pub(super) fn usage(report: &mut Report<'_, '_>, is_error: bool) -> std::io::Result<()> {
    const USAGE: &str = "\
usage: projinfo [-o formats] [-k crs|operation|datum|ensemble|ellipsoid] [--summary] [-q]
                ([--area name_or_code] | [--bbox west_long,south_lat,east_long,north_lat]) \n\
\x20               [--spatial-test contains|intersects]
                [--crs-extent-use none|both|intersection|smallest]
                [--grid-check none|discard_missing|sort|known_available] \n\
\x20               [--pivot-crs always|if_no_direct_transformation|never|{auth:code[,auth:code]*}]
                [--show-superseded] [--hide-ballpark] [--accuracy {accuracy}]
                [--allow-ellipsoidal-height-as-vertical-crs]
                [--boundcrs-to-wgs84]
                [--authority name]
                [--main-db-path path] [--aux-db-path path]*
                [--identify] [--3d]
                [--output-id AUTH:CODE]
                [--c-ify] [--single-line]
                --searchpaths | --remote-data |
                --list-crs [list-crs-filter] |
                --dump-db-structure [{object_definition} | {object_reference}] |
                {object_definition} | {object_reference} |
                (-s {srs_def} [--s_epoch {epoch}] -t {srs_def} [--t_epoch {epoch}]) |
                ({srs_def} {srs_def})

-o: formats is a comma separated combination of: all,default,PROJ,WKT_ALL,WKT2:2015,WKT2:2019,WKT1:GDAL,WKT1:ESRI,PROJJSON,SQL
    Except 'all' and 'default', other format can be preceded by '-' to disable them

list-crs-filter is a comma separated combination of: allow_deprecated,geodetic,geocentric,
geographic,geographic_2d,geographic_3d,vertical,projected,compound

{object_definition} might be a PROJ string, a WKT string, a AUTHORITY:CODE, or urn:ogc:def:OBJECT_TYPE:AUTHORITY::CODE
";
    if is_error {
        report.warn_text(USAGE)
    } else {
        write!(report.out(), "{USAGE}")
    }
}

/// Reads the arguments. The first one that is wrong ends the program.
#[allow(clippy::too_many_lines)] // One arm for each option, as upstream has.
pub(super) fn parse(arguments: &[String], report: &mut Report<'_, '_>) -> Result<Command, Done> {
    let mut options = Options::default();
    let mut rest = arguments.iter().peekable();
    while let Some(argument) = rest.next() {
        let argument = argument.as_str();
        // An option that needs a value and has none is an unknown option.
        let takes_value = matches!(
            argument,
            "-o" | "--bbox"
                | "--accuracy"
                | "--area"
                | "-k"
                | "-s"
                | "--source-crs"
                | "--s_epoch"
                | "-t"
                | "--target-crs"
                | "--t_epoch"
                | "--spatial-test"
                | "--crs-extent-use"
                | "--grid-check"
                | "--pivot-crs"
                | "--main-db-path"
                | "--aux-db-path"
                | "--authority"
                | "--output-id"
        );
        let value = if takes_value { rest.next() } else { None };
        if let Some(value) = value {
            set_value(&mut options, argument, value, report)?;
            continue;
        }
        let lower = argument.to_ascii_lowercase();
        match argument {
            "-?" | "--help" => return Ok(Command::Help),
            "-q" | "--quiet" => options.output.quiet = true,
            "--c-ify" => options.output.c_ify = true,
            "--single-line" => options.output.single_line = true,
            "--summary" => options.is_summary = true,
            "--guess-dialect" => options.guesses_dialect = true,
            "--identify" => options.identifies = true,
            "--show-superseded" => options.shows_superseded = true,
            "--lax" => options.output.lax = true,
            "--allow-ellipsoidal-height-as-vertical-crs" => {
                options.output.allows_ellipsoidal_height = true;
            }
            "--hide-ballpark" => options.allows_ballpark = false,
            "--dump-db-structure" => options.dumps_structure = true,
            "--list-crs" => {
                let filter = rest.next_if(|next| !next.starts_with('-'));
                options.list_crs = Some(filter.cloned().unwrap_or_default());
            }
            _ => match lower.as_str() {
                "--boundcrs-to-wgs84" => options.bound_to_wgs84 = true,
                "--no-proj-grid-alternatives" => options.uses_proj_grid_names = false,
                "--3d" => options.promotes_to_3d = true,
                // Undocumented upstream.
                "--normalize-axis-order" => options.normalizes_axis_order = true,
                "--searchpaths" => return Ok(Command::SearchPaths),
                "--remote-data" => return Ok(Command::RemoteData),
                _ if argument.starts_with('-') => {
                    return usage_error(report, &format!("Unrecognized option: {argument}"));
                }
                _ => options.positional.push(argument.to_owned()),
            },
        }
    }
    Ok(Command::Run(Box::new(options)))
}

fn set_value(
    options: &mut Options,
    argument: &str,
    value: &str,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    let lower = value.to_ascii_lowercase();
    let unrecognized = |option: &str| format!("Unrecognized value for option {option}: {value}");
    match argument {
        "-o" => {
            options.has_output_switch = true;
            for format in value.split(',') {
                if !options.output.set_format(format) {
                    return usage_error(
                        report,
                        &format!("Unrecognized value for option -o: {format}"),
                    );
                }
            }
        }
        "--bbox" => value.clone_into(&mut options.bbox),
        "--accuracy" => match number(value) {
            Some(accuracy) => options.accuracy = accuracy,
            None => {
                return usage_error(
                    report,
                    "Invalid value for option --accuracy: non double value",
                );
            }
        },
        "--area" => value.clone_into(&mut options.area),
        "-k" => {
            options.kind = Some(match lower.as_str() {
                "crs" | "srs" => ObjectKind::Crs,
                "operation" => ObjectKind::Operation,
                "ellipsoid" => ObjectKind::Ellipsoid,
                "datum" => ObjectKind::Datum,
                "ensemble" => ObjectKind::Ensemble,
                _ => return usage_error(report, &unrecognized("-k")),
            });
        }
        "-s" | "--source-crs" => value.clone_into(&mut options.source),
        "--s_epoch" => value.clone_into(&mut options.source_epoch),
        "-t" | "--target-crs" => value.clone_into(&mut options.target),
        "--t_epoch" => value.clone_into(&mut options.target_epoch),
        "--spatial-test" => {
            options.spatial_criterion = Some(match lower.as_str() {
                "contains" => SpatialCriterion::StrictContainment,
                "intersects" => SpatialCriterion::PartialIntersection,
                _ => return usage_error(report, &unrecognized("--spatial-test")),
            });
        }
        "--crs-extent-use" => {
            options.extent_use = match lower.as_str() {
                "none" => ExtentUse::None,
                "both" => ExtentUse::Both,
                "intersection" => ExtentUse::Intersection,
                "smallest" => ExtentUse::Smallest,
                _ => return usage_error(report, &unrecognized("--crs-extent-use")),
            };
        }
        "--grid-check" => {
            options.grid_use = Some(match lower.as_str() {
                "none" => GridUse::Ignore,
                "discard_missing" => GridUse::DiscardMissing,
                "sort" => GridUse::Sorting,
                "known_available" => GridUse::KnownAvailable,
                _ => return usage_error(report, &unrecognized("--grid-check")),
            });
        }
        "--pivot-crs" => match lower.as_str() {
            "always" => options.intermediate_use = IntermediateUse::Always,
            "if_no_direct_transformation" => options.intermediate_use = IntermediateUse::IfNoDirect,
            "never" => options.intermediate_use = IntermediateUse::Never,
            _ => {
                for pivot in value.split(',') {
                    let Some((authority, code)) = pivot
                        .split_once(':')
                        .filter(|(_, code)| !code.contains(':'))
                    else {
                        // Upstream names the wrong option here.
                        return usage_error(report, &unrecognized("--grid-check"));
                    };
                    options
                        .intermediates
                        .push(AuthorityCode::new(authority, code));
                }
            }
        },
        "--main-db-path" => value.clone_into(&mut options.main_database),
        "--aux-db-path" => options.auxiliary_databases.push(value.to_owned()),
        "--authority" => {
            value.clone_into(&mut options.authority);
            options.output.allowed_authorities = value.split(',').map(str::to_owned).collect();
        }
        "--output-id" => {
            let Some((authority, code)) = value
                .split_once(':')
                .filter(|(_, code)| !code.contains(':'))
            else {
                return usage_error(report, "Invalid value for option --output-id");
            };
            options.output.id = Some((authority.to_owned(), code.to_owned()));
        }
        _ => {}
    }
    Ok(())
}
