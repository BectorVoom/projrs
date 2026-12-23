// Upstream: PROJ/src/apps/proj.cpp
// Upstream: PROJ/src/pr_list.cpp

//! The program `proj`: map projections, and back with `invproj` or `-I`.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};

use projrs::projrs_core::RAD_TO_DEG;
use projrs::projrs_core::coordinate_system::{AxisDirection, CoordinateSystem};
use projrs::projrs_core::crs::{Crs, GeodeticCrs, ProjectedCrs};
use projrs::projrs_core::datum::{GeodeticDatum, PrimeMeridian};
use projrs::projrs_core::object::ObjectProperties;
use projrs::projrs_core::sexagesimal::AngleFormat;
use projrs::projrs_core::unit::{Measure, UnitOfMeasure};
use projrs::projrs_core::user_input::UserObject;
use projrs::{
    Context, ContextBuilder, Coord, CrsFactors, Direction, Factors, IoUnits, Operation,
    ProjOperation, TransformError, Transformer,
};

use crate::Streams;
use crate::definitions::join_parameters;
use crate::input::{atof, atoi, dmstor, read_line, strtod};
use crate::listings;
use crate::messages::{self, RELEASE, Reporter, Stop, error_text};
use crate::number_output::{fixed, general, is_valid_format, write_formatted};

/// The size of upstream's line buffer.
const LINE_SIZE: usize = 1000;

/// Keeps operations from reading `+towgs84` and similar parameters.
const WITHOUT_DATUM_SHIFT: &str = "break_cs2cs_recursion";

const NOT_ANGULAR_INPUT: &str =
    "can't initialize operations that take non-angular input coordinates. Try cct.";

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> io::Result<u8> {
    messages::finish(run(name, arguments, streams))
}

/// What the command line says.
struct Options {
    reverses_input: bool,
    reverses_output: bool,
    binary_input: bool,
    binary_output: bool,
    echoes: bool,
    tag: u8,
    is_inverse: bool,
    /// Scale of the plane coordinates that go in.
    prescale: Option<f64>,
    /// Scale of the plane coordinates that come out.
    postscale: Option<f64>,
    factors: bool,
    very_verbose: bool,
    monitor: bool,
    /// The number format of `-f` or `-d`.
    format: Option<String>,
    error_text: String,
    angles: AngleFormat,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            reverses_input: false,
            reverses_output: false,
            binary_input: false,
            binary_output: false,
            echoes: false,
            tag: b'#',
            is_inverse: false,
            prescale: None,
            postscale: None,
            factors: false,
            very_verbose: false,
            monitor: false,
            format: None,
            error_text: "*\t*".to_owned(),
            angles: AngleFormat::default(),
        }
    }
}

/// The command line after its options are read.
#[derive(Default)]
struct CommandLine {
    options: Options,
    /// The `+` parameters, without the `+`.
    parameters: Vec<String>,
    files: Vec<String>,
}

/// Reads the options. Some of them end the program.
fn read_command_line(
    reporter: &Reporter,
    arguments: &[String],
    streams: &mut Streams<'_>,
) -> Result<CommandLine, Stop> {
    let mut line = CommandLine::default();
    line.options.is_inverse =
        reporter.program.starts_with("inv") || reporter.program.starts_with("lt-inv");
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        let Some(letters) = argument.strip_prefix('-') else {
            match argument.strip_prefix('+') {
                Some(parameter) => line.parameters.push(parameter.to_owned()),
                None => line.files.push(argument.clone()),
            }
            continue;
        };
        if letters.is_empty() || letters.ends_with('-') {
            line.files.push("-".to_owned());
        }
        let options = &mut line.options;
        // Whether the next letter is the value of the one before.
        let mut is_value = false;
        for (at, letter) in letters.char_indices() {
            if std::mem::take(&mut is_value) {
                continue;
            }
            let rest = letters.get(at + letter.len_utf8()..).unwrap_or_default();
            let mut value = |streams: &mut Streams<'_>| {
                arguments.next().ok_or_else(|| {
                    let text = format!("missing argument for -{letter}");
                    reporter.fail(streams, 1, &text)
                })
            };
            match letter {
                'b' => {
                    options.binary_input = true;
                    options.binary_output = true;
                }
                'v' => options.monitor = true,
                'i' => options.binary_input = true,
                'o' => options.binary_output = true,
                'I' => options.is_inverse = true,
                'E' => options.echoes = true,
                'V' => {
                    options.very_verbose = true;
                    options.monitor = true;
                }
                'S' => options.factors = true,
                't' => match rest.bytes().next() {
                    Some(tag) => {
                        options.tag = tag;
                        is_value = true;
                    }
                    None => return Err(reporter.fail(streams, 1, "missing -t col. 1 tag")),
                },
                'l' => {
                    list(reporter, rest, streams)?;
                    return Err(Stop::Exit(0));
                }
                'e' => options.error_text.clone_from(value(streams)?),
                'm' => {
                    let text = value(streams)?;
                    let inverted = text.strip_prefix("1/").or_else(|| text.strip_prefix("1:"));
                    let mut scale = atof(inverted.unwrap_or(text));
                    if scale == 0.0 {
                        return Err(reporter.fail(streams, 1, "invalid scale argument"));
                    }
                    if inverted.is_some() {
                        scale = 1.0 / scale;
                    }
                    options.postscale = Some(scale);
                }
                'W' | 'w' => match rest.chars().next().and_then(|c| c.to_digit(10)) {
                    Some(digit) => {
                        let format = u8::try_from(digit).ok();
                        let format = format.and_then(|d| AngleFormat::new(d, letter == 'W'));
                        options.angles = format.unwrap_or(options.angles);
                        is_value = true;
                    }
                    None => {
                        let text = "-W argument missing or non-digit";
                        return Err(reporter.fail(streams, 1, text));
                    }
                },
                'f' => options.format = Some(value(streams)?.clone()),
                'd' => {
                    let decimals = atoi(value(streams)?);
                    // Upstream's buffer holds 15 characters.
                    let mut format = format!("%.{decimals}f");
                    format.truncate(15);
                    options.format = Some(format);
                    break;
                }
                'r' => options.reverses_input = true,
                's' => options.reverses_output = true,
                other => {
                    let text = format!("invalid option: -{other}");
                    return Err(reporter.fail(streams, 1, &text));
                }
            }
        }
    }
    Ok(line)
}

/// `-l`, and what follows it.
fn list(reporter: &Reporter, what: &str, streams: &mut Streams<'_>) -> Result<(), Stop> {
    match what.bytes().next() {
        None | Some(b'p' | b'P') => {
            let is_long = what.starts_with('P');
            listings::write_operations(streams.output, is_long, listings::NOT_ON_A_PLANE)?;
        }
        Some(b'=') => {
            listings::write_operation(streams.output, what.get(1..).unwrap_or_default())?;
        }
        Some(b'e') => listings::write_ellipsoids(streams.output)?,
        Some(b'u') => listings::write_units(streams.output, &Context::from_env())?,
        Some(_) => {
            let letter = what.chars().next().unwrap_or_default();
            let text = format!("invalid list option: l{letter}");
            return Err(reporter.fail(streams, 1, &text));
        }
    }
    Ok(())
}

/// What projects the points.
enum Projector {
    /// The operation of the `+` parameters.
    Operation(Box<ProjOperation>),
    /// From the geographic CRS of a projected CRS to it.
    Crs(Box<Transformer>),
}

/// What measures the distortion.
enum Measurement {
    Operation,
    Crs(Option<Box<CrsFactors>>),
}

struct Projection {
    projector: Projector,
    measure: Measurement,
    /// The CRS has northing before easting.
    swaps_axes: bool,
}

impl Projection {
    fn operation(&self) -> Option<&ProjOperation> {
        match &self.projector {
            Projector::Operation(operation) => Some(operation),
            Projector::Crs(_) => None,
        }
    }

    fn input_units(&self) -> IoUnits {
        self.operation()
            .map_or(IoUnits::Radians, ProjOperation::input_units)
    }

    fn output_units(&self) -> IoUnits {
        self.operation()
            .map_or(IoUnits::Projected, ProjOperation::output_units)
    }

    fn has_inverse(&self) -> bool {
        match &self.projector {
            Projector::Operation(operation) => operation.has_inverse(),
            Projector::Crs(transformer) => transformer.operations().all(|one| {
                let definition = one.definition().unwrap_or_default();
                ProjOperation::new(definition).map_or(true, |run| run.has_inverse())
            }),
        }
    }

    fn apply(&self, is_inverse: bool, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let point = Coord::new(x, y, 0.0, 0.0);
        let result = match (&self.projector, is_inverse) {
            (Projector::Operation(operation), false) => operation.forward(point),
            (Projector::Operation(operation), true) => operation.inverse(point),
            (Projector::Crs(transformer), false) => {
                transformer.transform(Direction::Forward, point)
            }
            (Projector::Crs(transformer), true) => transformer.transform(Direction::Inverse, point),
        }?;
        Ok((result.x, result.y))
    }

    fn factors(&self, lam: f64, phi: f64) -> Option<Factors> {
        let point = Coord::new(lam, phi, 0.0, 0.0);
        match &self.measure {
            Measurement::Operation => self.operation()?.factors(point).ok(),
            Measurement::Crs(factors) => factors.as_ref()?.at(point).ok(),
        }
    }

    /// The name of the operation for messages.
    fn name(&self) -> &str {
        self.operation().map_or("proj", ProjOperation::name)
    }
}

fn run(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> Result<u8, Stop> {
    messages::warn_about_proj_lib(streams.errors)?;
    let mut reporter = Reporter::new(name);
    if arguments.is_empty() {
        writeln!(
            streams.errors,
            "{RELEASE}\nusage: {name} [-bdeEfiIlmorsStTvVwW [args]] [+opt[=arg] ...] [file ...]"
        )?;
        return Ok(0);
    }
    let mut line = read_command_line(&reporter, arguments, streams)?;
    let options = &mut line.options;
    if options
        .format
        .as_ref()
        .is_some_and(|format| !is_valid_format(format))
    {
        return Err(reporter.fail(streams, 3, "invalid format string"));
    }
    if options.is_inverse
        && let Some(scale) = options.postscale.take()
    {
        options.prescale = Some(1.0 / scale);
    }

    let context = ContextBuilder::from_env()
        .use_proj4_init_rules(Some(true))
        .build();
    let mut files = std::mem::take(&mut line.files);
    let projection = if line.parameters.is_empty() && !files.is_empty() {
        // The next argument is a CRS then, not a file.
        let crs = files.remove(0);
        projection_of_crs(&reporter, &context, &crs, streams)?
    } else {
        projection_of_parameters(&reporter, &context, &line.parameters, streams)?
    };
    if files.is_empty() {
        files.push("-".to_owned());
    }

    if projection.input_units() != IoUnits::Radians {
        return Err(reporter.fail(streams, 3, NOT_ANGULAR_INPUT));
    }
    if projection.output_units() == IoUnits::Radians {
        let text = "can't initialize operations that produce angular output coordinates";
        return Err(reporter.fail(streams, 3, text));
    }
    let options = &mut line.options;
    if options.is_inverse && !projection.has_inverse() {
        return Err(reporter.fail(streams, 3, "inverse projection not available"));
    }
    if options.monitor {
        write_parameters(&context, &projection, &line.parameters, streams.output)?;
        if options.very_verbose {
            write_figure(&projection, options.format.as_deref(), streams)?;
        }
    }
    if !options.is_inverse && options.format.is_none() {
        options.format = Some("%.2f".to_owned());
    }

    let mut program = Program {
        options: &line.options,
        projection: &projection,
        reporter: &mut reporter,
    };
    for path in &files {
        if path.starts_with('-') {
            program.reporter.file = Some("<stdin>".to_owned());
            program.reporter.line = 0;
            program.process(None, streams)?;
        } else {
            match File::open(path) {
                Ok(file) => {
                    program.reporter.file = Some(path.clone());
                    program.reporter.line = 0;
                    program.process(Some(&mut BufReader::new(file)), streams)?;
                }
                Err(error) => {
                    let text = format!("input file: {path}");
                    program.reporter.warn_system(streams, &error, &text)?;
                    continue;
                }
            }
        }
        program.reporter.file = None;
    }
    Ok(0)
}

fn projection_of_parameters(
    reporter: &Reporter,
    context: &Context,
    parameters: &[String],
    streams: &mut Streams<'_>,
) -> Result<Projection, Stop> {
    let mut parameters = parameters.to_vec();
    parameters.push(WITHOUT_DATUM_SHIFT.to_owned());
    let definition = join_parameters(&parameters);
    // Upstream makes a CRS from such a definition, for example from
    // `+init=epsg:32631`, and a CRS takes no angles.
    let words = ProjOperation::parameter_usage(&definition, context).unwrap_or_default();
    if words.iter().any(|(word, _)| word == "type=crs") {
        return Err(reporter.fail(streams, 3, NOT_ANGULAR_INPUT));
    }
    match ProjOperation::with_resources(&definition, context) {
        Ok(mut operation) => {
            operation.use_oblique_angles_as_plane();
            Ok(Projection {
                projector: Projector::Operation(Box::new(operation)),
                measure: Measurement::Operation,
                swaps_axes: false,
            })
        }
        Err(error) => {
            messages::log_operation_error(streams.errors, &error)?;
            let text = format!(
                "projection initialization failure\ncause: {}",
                error_text(error.upstream_code())
            );
            Err(reporter.fail(streams, 3, &text))
        }
    }
}

/// The geographic CRS of a projected one, with longitude before latitude in
/// radians from Greenwich.
fn longitude_latitude(base: &GeodeticCrs) -> Result<GeodeticCrs, projrs::Error> {
    let radians = CoordinateSystem::longitude_latitude(UnitOfMeasure::RADIAN);
    let name = ObjectProperties::new("unnamed crs");
    if base.prime_meridian().longitude().value() == 0.0 {
        return Ok(GeodeticCrs::new(name, base.datum().clone(), radians)?);
    }
    let greenwich = PrimeMeridian::new(
        ObjectProperties::new("reference prime meridian"),
        Measure::new(0.0, UnitOfMeasure::DEGREE),
    );
    let datum = GeodeticDatum::new(
        ObjectProperties::new("unnamed datum"),
        base.ellipsoid().clone(),
        greenwich,
    );
    Ok(GeodeticCrs::new(name, datum, radians)?)
}

/// Whether a CRS has its northing before its easting.
fn has_swapped_axes(crs: &ProjectedCrs) -> bool {
    let [first, second, ..] = crs.coordinate_system().axes() else {
        return false;
    };
    let is_meridional =
        |direction| matches!(direction, AxisDirection::North | AxisDirection::South);
    let starts = |name: &str, start: &str| {
        name.get(..start.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(start))
    };
    if first.direction() == second.direction() && is_meridional(first.direction()) {
        starts(first.properties().name(), "northing")
            && starts(second.properties().name(), "easting")
    } else {
        is_meridional(first.direction())
    }
}

/// The target as the planner knows it. A CRS without identifiers that the
/// database has under its name is replaced by the one of the database, which
/// names its axes.
fn planned_target(transformer: &Transformer) -> Option<&ProjectedCrs> {
    match &**transformer.operations().next()?.operation().target_crs()? {
        Crs::Projected(projected) => Some(projected),
        _ => None,
    }
}

fn projection_of_crs(
    reporter: &Reporter,
    context: &Context,
    text: &str,
    streams: &mut Streams<'_>,
) -> Result<Projection, Stop> {
    let object = match context.create_from_user_input(text) {
        Ok(object) => object,
        Err(error) => {
            messages::log_create_error(streams.errors, &error)?;
            return Err(reporter.fail(streams, 3, "CRS is not parseable"));
        }
    };
    let horizontal = match &object {
        UserObject::Crs(Crs::Compound(compound)) => {
            match compound.components().first().map(|crs| &**crs) {
                Some(Crs::Projected(projected)) => Some(projected),
                _ => None,
            }
        }
        UserObject::Crs(Crs::Projected(projected)) => Some(projected),
        _ => None,
    };
    let Some(projected) = horizontal else {
        return Err(reporter.fail(streams, 3, "CRS must be projected"));
    };
    let target = Crs::Projected(projected.clone());
    let transformer = longitude_latitude(projected.base())
        .and_then(|source| Transformer::builder(context).between_crs(&source.into(), &target));
    let transformer = match transformer {
        Ok(transformer) => transformer,
        Err(error) => {
            let text = format!(
                "projection initialization failure\ncause: {}",
                error_text(messages::error_code(&error))
            );
            return Err(reporter.fail(streams, 3, &text));
        }
    };
    let swaps_axes = has_swapped_axes(planned_target(&transformer).unwrap_or(projected));
    Ok(Projection {
        projector: Projector::Crs(Box::new(transformer)),
        measure: Measurement::Crs(CrsFactors::new(context, &target).ok().map(Box::new)),
        swaps_axes,
    })
}

/// The PROJ string of the projection, for `-v`.
fn definition(projection: &Projection, parameters: &[String]) -> String {
    match &projection.projector {
        Projector::Operation(_) => {
            let mut parameters = parameters.to_vec();
            parameters.push(WITHOUT_DATUM_SHIFT.to_owned());
            join_parameters(&parameters)
        }
        Projector::Crs(transformer) => {
            let first = transformer.operations().next();
            let definition = first.and_then(|one| one.definition());
            definition.unwrap_or_default().to_owned()
        }
    }
}

/// Upstream's `pj_pr_list`.
fn write_parameters(
    context: &Context,
    projection: &Projection,
    parameters: &[String],
    output: &mut dyn Write,
) -> io::Result<()> {
    let definition = definition(projection, parameters);
    let usage = ProjOperation::parameter_usage(&definition, context).unwrap_or_default();
    let name = usage
        .iter()
        .find_map(|(word, _)| word.strip_prefix("proj="))
        .unwrap_or_default();
    let is_pipeline = name == "pipeline";
    let description = listings::operation_text(name).unwrap_or_default();
    writeln!(output, "#{}", description.replace('\n', "\n#"))?;
    let used = |wanted: bool| {
        let words = usage.iter();
        words.filter(move |(_, used)| (*used || is_pipeline) == wanted)
    };
    write_words(output, used(true).map(|(word, _)| word.as_str()))?;
    if used(false).next().is_some() {
        writeln!(output, "#--- following specified but NOT used")?;
        write_words(output, used(false).map(|(word, _)| word.as_str()))?;
    }
    Ok(())
}

/// Parameters in lines of at most 72 characters.
fn write_words<'a>(output: &mut dyn Write, words: impl Iterator<Item = &'a str>) -> io::Result<()> {
    const WIDTH: usize = 72;
    write!(output, "#")?;
    let mut column = 1;
    for word in words {
        let length = word.len() + 1;
        if column + length > WIDTH {
            write!(output, "\n#")?;
            column = 2;
        }
        write!(output, " +{word}")?;
        column += length;
    }
    if column > 1 {
        writeln!(output)?;
    }
    Ok(())
}

/// The ellipsoid, for `-V`.
fn write_figure(
    projection: &Projection,
    format: Option<&str>,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    let ellipsoid = match &projection.projector {
        Projector::Operation(operation) => Some(*operation.ellipsoid()),
        Projector::Crs(transformer) => {
            let first = transformer.operations().next();
            let definition = first.and_then(|one| one.definition()).unwrap_or_default();
            let operation = ProjOperation::new(definition).ok();
            operation.map(|operation| *operation.ellipsoid())
        }
    };
    let Some(ellipsoid) = ellipsoid else {
        return Ok(());
    };
    let format = format.unwrap_or("%.3f");
    write!(streams.output, "#Final Earth figure: ")?;
    let es = ellipsoid.eccentricity_squared();
    if es != 0.0 {
        write!(streams.output, "ellipsoid\n#  Major axis (a): ")?;
        write_formatted(
            streams.output,
            streams.errors,
            format,
            ellipsoid.semi_major(),
        )?;
        let inverse_flattening = 1.0 / (1.0 - (1.0 - es).sqrt());
        writeln!(
            streams.output,
            "\n#  1/flattening: {}",
            fixed(inverse_flattening, 6)
        )?;
        writeln!(streams.output, "#  squared eccentricity: {}", fixed(es, 12))
    } else {
        write!(streams.output, "sphere\n#  Radius: ")?;
        write_formatted(
            streams.output,
            streams.errors,
            format,
            ellipsoid.semi_major(),
        )?;
        writeln!(streams.output)
    }
}

struct Program<'a> {
    options: &'a Options,
    projection: &'a Projection,
    reporter: &'a mut Reporter,
}

/// A point that is read, and the rest of its line.
struct Input {
    u: f64,
    v: f64,
    /// The line, and where what follows the coordinates starts.
    line: Vec<u8>,
    rest: usize,
}

impl Program<'_> {
    /// Processes a file, or standard input.
    fn process(
        &mut self,
        file: Option<&mut dyn BufRead>,
        streams: &mut Streams<'_>,
    ) -> Result<(), Stop> {
        let Streams {
            input,
            output,
            errors,
        } = streams;
        let mut empty = io::empty();
        let (reader, mut streams): (&mut dyn BufRead, Streams<'_>) = (
            match file {
                Some(file) => file,
                None => &mut **input,
            },
            Streams {
                input: &mut empty,
                output: &mut **output,
                errors: &mut **errors,
            },
        );
        if self.options.very_verbose {
            self.process_verbosely(reader, &mut streams)
        } else {
            Ok(self.process_lines(reader, &mut streams)?)
        }
    }

    /// Reads the two numbers of a line.
    fn parse(&self, line: Vec<u8>) -> Input {
        let read = |at: &mut usize| {
            let text = line.get(*at..).unwrap_or_default();
            let (value, length) = if self.options.is_inverse {
                strtod(text)
            } else {
                dmstor(text)
            };
            *at += length;
            value
        };
        let mut rest = 0;
        let first = read(&mut rest);
        let second = read(&mut rest);
        let (mut u, v) = if self.options.reverses_input {
            (second, first)
        } else {
            (first, second)
        };
        if v == f64::INFINITY {
            u = f64::INFINITY;
        }
        // The newline was read as part of the last number.
        if rest == line.len() {
            rest = rest.saturating_sub(1);
        }
        Input { u, v, line, rest }
    }

    fn process_lines(
        &mut self,
        reader: &mut dyn BufRead,
        streams: &mut Streams<'_>,
    ) -> io::Result<()> {
        let options = self.options;
        loop {
            self.reporter.line += 1;
            let point = if options.binary_input {
                let Some((u, v)) = read_binary(reader)? else {
                    return Ok(());
                };
                Input {
                    u,
                    v,
                    line: b"\n".to_vec(),
                    rest: 0,
                }
            } else {
                let Some(line) = read_line(reader, LINE_SIZE)? else {
                    return Ok(());
                };
                if line.first() == Some(&options.tag) {
                    if !options.binary_output {
                        streams.output.write_all(&line)?;
                    }
                    continue;
                }
                let point = self.parse(line);
                if !options.binary_output && options.echoes {
                    let echo = point.line.get(..point.rest).unwrap_or_default();
                    streams.output.write_all(echo)?;
                    streams.output.write_all(b"\t")?;
                }
                point
            };

            let (mut u, mut v) = (point.u, point.v);
            let mut factors = None;
            if u != f64::INFINITY {
                let (lam, phi) = (u, v);
                if let Some(scale) = options.prescale {
                    u *= scale;
                    v *= scale;
                }
                if options.factors && !options.is_inverse {
                    factors = self.factors_with_log(lam, phi, streams.errors)?;
                }
                (u, v) = match self.projection.apply(options.is_inverse, u, v) {
                    Ok(result) => result,
                    Err(_) => {
                        if !options.is_inverse {
                            messages::log_range(streams.errors, self.projection.name(), u, v)?;
                        }
                        (f64::INFINITY, f64::INFINITY)
                    }
                };
                // Upstream measures at the point as it was read, also for the
                // inverse.
                if options.factors && options.is_inverse {
                    factors = self.factors_with_log(lam, phi, streams.errors)?;
                }
                if let Some(scale) = options.postscale
                    && u != f64::INFINITY
                {
                    u *= scale;
                    v *= scale;
                }
            }

            if options.binary_output {
                streams.output.write_all(&u.to_ne_bytes())?;
                streams.output.write_all(&v.to_ne_bytes())?;
                continue;
            }
            self.write_point(u, v, streams)?;
            if options.factors {
                write_scales(factors, streams.output)?;
            }
            if options.binary_input {
                streams.output.write_all(b"\n")?;
            } else {
                let rest = point.line.get(point.rest..).unwrap_or_default();
                streams.output.write_all(rest)?;
            }
            streams.output.flush()?;
        }
    }

    fn factors_with_log(
        &self,
        lam: f64,
        phi: f64,
        errors: &mut dyn Write,
    ) -> io::Result<Option<Factors>> {
        let factors = self.projection.factors(lam, phi);
        if factors.is_none() {
            messages::log_range(errors, self.projection.name(), lam, phi)?;
        }
        Ok(factors)
    }

    fn write_point(&self, mut u: f64, mut v: f64, streams: &mut Streams<'_>) -> io::Result<()> {
        let options = self.options;
        if u == f64::INFINITY {
            return streams.output.write_all(options.error_text.as_bytes());
        }
        let Some(format) = options.format.as_deref() else {
            // Degrees, minutes, and seconds of the inverse.
            let longitude = options.angles.format(u, Some(('E', 'W')));
            let latitude = options.angles.format(v, Some(('N', 'S')));
            let [first, second] = if options.reverses_output {
                [latitude, longitude]
            } else {
                [longitude, latitude]
            };
            return write!(streams.output, "{first}\t{second}");
        };
        // The inverse gives angles.
        if options.is_inverse {
            u *= RAD_TO_DEG;
            v *= RAD_TO_DEG;
        }
        let [first, second] = if options.reverses_output {
            [v, u]
        } else {
            [u, v]
        };
        write_formatted(streams.output, streams.errors, format, first)?;
        streams.output.write_all(b"\t")?;
        write_formatted(streams.output, streams.errors, format, second)
    }

    /// `-V`.
    fn process_verbosely(
        &mut self,
        reader: &mut dyn BufRead,
        streams: &mut Streams<'_>,
    ) -> Result<(), Stop> {
        let options = self.options;
        let format = options.format.as_deref().unwrap_or("%.3f");
        if options.binary_input || options.binary_output {
            let text = "binary I/O not available in -V option";
            return Err(self.reporter.fail(streams, 1, text));
        }
        loop {
            self.reporter.line += 1;
            let Some(line) = read_line(reader, LINE_SIZE)? else {
                return Ok(());
            };
            if line.first() == Some(&options.tag) {
                streams.output.write_all(&line)?;
                continue;
            }
            // A line can ask for the inverse.
            let marked = matches!(line.first(), Some(b'I' | b'i'));
            let is_inverse = marked || options.is_inverse;
            let mut at = usize::from(marked);
            if is_inverse && !self.projection.has_inverse() {
                let text = "inverse for this projection not avail.\n";
                self.reporter.warn(streams, text)?;
                continue;
            }
            let mut read = |is_angle: bool| {
                let text = line.get(at..).unwrap_or_default();
                let (value, length) = if is_angle { dmstor(text) } else { strtod(text) };
                at += length;
                value
            };
            let mut first = read(!is_inverse);
            let mut second = read(!is_inverse);
            if first == f64::INFINITY || second == f64::INFINITY {
                let text = "lon-lat input conversion failure\n";
                self.reporter.warn(streams, text)?;
                continue;
            }
            if is_inverse && let Some(scale) = options.prescale {
                first *= scale;
                second *= scale;
            }
            if options.reverses_input {
                std::mem::swap(&mut first, &mut second);
            }
            let result = self.projection.apply(is_inverse, first, second);
            let (other_first, other_second) = match result {
                Ok(result) => result,
                Err(error) => {
                    let text = error_text(error.upstream_code());
                    self.reporter.warn(streams, &text)?;
                    continue;
                }
            };
            let ((lam, phi), (mut x, mut y)) = if is_inverse {
                ((other_first, other_second), (first, second))
            } else {
                ((first, second), (other_first, other_second))
            };
            if !is_inverse && let Some(scale) = options.postscale {
                x *= scale;
                y *= scale;
            }
            if at == line.len() {
                at = at.saturating_sub(1);
            }
            let Some(factors) = self.projection.factors(lam, phi) else {
                self.reporter
                    .warn(streams, "failed to compute factors\n\n")?;
                continue;
            };
            let rest = line.get(at..).unwrap_or_default();
            if rest.first() != Some(&b'\n') {
                streams.output.write_all(rest)?;
            }
            write_report(self, format, (lam, phi), (x, y), &factors, streams)?;
            streams.output.flush()?;
        }
    }
}

/// Everything about one point.
fn write_report(
    program: &Program<'_>,
    format: &str,
    (lam, phi): (f64, f64),
    (x, y): (f64, f64),
    factors: &Factors,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    let angles = program.options.angles;
    let output = &mut *streams.output;
    writeln!(
        output,
        "Longitude: {} [ {} ]",
        angles.format(lam, Some(('E', 'W'))),
        general(lam * RAD_TO_DEG, 11)
    )?;
    writeln!(
        output,
        "Latitude:  {} [ {} ]",
        angles.format(phi, Some(('N', 'S'))),
        general(phi * RAD_TO_DEG, 11)
    )?;
    let [first, second] = if program.projection.swaps_axes {
        ["Northing (y):  ", "Easting (x):   "]
    } else {
        ["Easting (x):   ", "Northing (y):  "]
    };
    for (label, value) in [(first, x), (second, y)] {
        write!(output, "{label}")?;
        write_formatted(output, streams.errors, format, value)?;
        writeln!(output)?;
    }
    for (label, scale) in [
        ("Meridian scale (h) : ", factors.meridional_scale),
        ("Parallel scale (k) : ", factors.parallel_scale),
        ("Areal scale (s):     ", factors.areal_scale),
    ] {
        writeln!(
            output,
            "{label}{}  ( {} % error )",
            fixed(scale, 8),
            general((scale - 1.0) * 100.0, 4)
        )?;
    }
    writeln!(
        output,
        "Angular distortion (w): {}",
        fixed(factors.angular_distortion * RAD_TO_DEG, 3)
    )?;
    writeln!(
        output,
        "Meridian/Parallel angle: {}",
        fixed(factors.meridian_parallel_angle * RAD_TO_DEG, 5)
    )?;
    writeln!(
        output,
        "Convergence : {} [ {} ]",
        angles.format(factors.meridian_convergence, None),
        fixed(factors.meridian_convergence * RAD_TO_DEG, 8)
    )?;
    writeln!(
        output,
        "Max-min (Tissot axis a-b) scale error: {} {}\n",
        fixed(factors.tissot_semimajor, 5),
        fixed(factors.tissot_semiminor, 5)
    )
}

/// `-S`.
fn write_scales(factors: Option<Factors>, output: &mut dyn Write) -> io::Result<()> {
    let Some(factors) = factors else {
        return write!(output, "\t<* * * * * *>");
    };
    let values = [
        factors.meridional_scale,
        factors.parallel_scale,
        factors.areal_scale,
        factors.angular_distortion * RAD_TO_DEG,
        factors.tissot_semimajor,
        factors.tissot_semiminor,
    ];
    let values: Vec<_> = values.iter().map(|&value| general(value, 6)).collect();
    write!(output, "\t<{}>", values.join(" "))
}

/// A point of 16 bytes. `None` at the end of the input.
fn read_binary(reader: &mut dyn BufRead) -> io::Result<Option<(f64, f64)>> {
    let mut bytes = [[0_u8; 8]; 2];
    for part in &mut bytes {
        match reader.read_exact(part) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    let [u, v] = bytes;
    Ok(Some((f64::from_ne_bytes(u), f64::from_ne_bytes(v))))
}
