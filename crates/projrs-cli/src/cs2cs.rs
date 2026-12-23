// Upstream: PROJ/src/apps/cs2cs.cpp

//! The program `cs2cs`: transforms points from one CRS to another.

mod areas;
mod command_line;

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};

use projrs::projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs::projrs_core::crs::{Crs, CrsSource};
use projrs::projrs_core::metadata::is_equivalent_name;
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_core::{DEG_TO_RAD, RAD_TO_DEG};
use projrs::projrs_ops::OperationError;
use projrs::{
    Context, ContextBuilder, Coord, Direction, Error, PlannedOperation, ProjOperation,
    TransformError, Transformer, TransformerBuilder, with_crs_type,
};

use self::command_line::{CommandLine, read_command_line};
use crate::Streams;
use crate::input::{dmstor, read_line, strtod};
use crate::messages::{self, RELEASE, Reporter, Stop, error_text};
use crate::number_output::{fixed, is_valid_format, write_formatted};

/// The size of upstream's line buffer.
const LINE_SIZE: usize = 1000;

const USAGE: &str =
    "              [[--area name_or_code] | [--bbox west_long,south_lat,east_long,north_lat]]
              [--authority {name}] [--3d]
              [--accuracy {accuracy}] [--only-best[=yes|=no]] [--no-ballpark]
              [--s_epoch {epoch}] [--t_epoch {epoch}]
              [+opt[=arg] ...] [+to +opt[=arg] ...] [file ...]
";

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> io::Result<u8> {
    messages::finish(run(name, arguments, streams))
}

/// What the program knows about the CRS of one side.
#[derive(Clone, Copy, Debug, Default)]
struct Side {
    /// The coordinates are longitude and latitude.
    is_angular: bool,
    /// Radians in one unit of these angles.
    to_radians: f64,
    /// The latitude comes first.
    is_latitude_first: bool,
}

/// A CRS with the epoch of its coordinates.
struct Definition {
    crs: Crs,
    epoch: Option<f64>,
    /// The text described the epoch as well.
    is_metadata: bool,
}

/// What stands on one side of the command line.
enum Object {
    Definition(Box<Definition>),
    /// Something that is no CRS.
    Other,
}

fn run(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> Result<u8, Stop> {
    messages::warn_about_proj_lib(streams.errors)?;
    let reporter = Reporter::new(name);
    if arguments.is_empty() {
        write!(
            streams.errors,
            "{RELEASE}\nusage: {name} [-dDeEfIlrstvwW [args]]\n{USAGE}"
        )?;
        return Ok(0);
    }
    let line = read_command_line(&reporter, arguments, streams)?;
    let context = context();
    program(reporter, &context, line, streams)
}

/// The context of the environment. `+init=epsg:` keeps its old meaning unless a
/// variable says otherwise.
fn context() -> Context {
    let builder = ContextBuilder::from_env();
    let rules = builder.settings().use_proj4_init_rules();
    builder
        .use_proj4_init_rules(Some(rules.unwrap_or(true)))
        .build()
}

fn program(
    mut reporter: Reporter,
    context: &Context,
    mut line: CommandLine,
    streams: &mut Streams<'_>,
) -> Result<u8, Stop> {
    if line.files.is_empty() {
        line.files.push("-".to_owned());
    }
    if line
        .format
        .as_ref()
        .is_some_and(|format| !is_valid_format(format))
    {
        return Err(reporter.fail(streams, 3, "invalid format string"));
    }
    if line.bbox.is_some() && line.area.is_some() {
        writeln!(streams.errors, "ERROR: --bbox and --area are exclusive")?;
        return Ok(1);
    }
    let mut area = line.bbox.clone();
    if let Some(name) = &line.area {
        area = Some(areas::find(context, name, streams.errors)?);
    }
    if line.is_inverse {
        std::mem::swap(&mut line.source, &mut line.target);
    }
    if line.source.is_empty() && line.target.is_empty() {
        let text = "missing source and target coordinate systems";
        return Err(reporter.fail(streams, 3, text));
    }

    let mut read = |text: &str| -> io::Result<Option<Object>> {
        if text.is_empty() {
            return Ok(None);
        }
        read_object(context, text, streams.errors)
    };
    let source = read(&line.source)?;
    let target = read(&line.target)?;
    let (source, target) = complete(&reporter, source, target, streams)?;
    let (Object::Definition(mut source), source_side) = source else {
        let text = "cannot initialize transformation\ncause: (null)";
        return Err(reporter.fail(streams, 3, text));
    };
    let (Object::Definition(mut target), target_side) = target else {
        let text = "cannot initialize transformation\ncause: (null)";
        return Err(reporter.fail(streams, 3, text));
    };

    promote(context, &line, &mut source, &mut target);
    let mut dynamic = [false; 2];
    let sides = [
        (&mut source, &line.source_epoch, "source"),
        (&mut target, &line.target_epoch, "target"),
    ];
    for ((definition, epoch, side), is_dynamic) in sides.into_iter().zip(&mut dynamic) {
        match epoch {
            Some(text) => {
                let epoch = command_line::number(text);
                let Some(epoch) = epoch else {
                    return Err(reporter.fail(streams, 3, "non double value"));
                };
                let Some(epoch) = accepted_epoch(context, &definition.crs, epoch) else {
                    writeln!(
                        streams.errors,
                        "proj_coordinate_metadata_create: Coordinate epoch should not be \
                         provided for a static CRS"
                    )?;
                    let text = format!("cannot instantiate {side} coordinate system");
                    return Err(reporter.fail(streams, 3, &text));
                };
                definition.epoch = Some(epoch);
                definition.is_metadata = true;
            }
            None => *is_dynamic = !definition.is_metadata && definition.crs.is_dynamic(false),
        }
    }

    let builder = builder(context, &line, area);
    let only_best = line
        .only_best
        .unwrap_or_else(|| context.is_only_best_default());
    // What upstream's library logs for debugging.
    let debug_level = line.log_level.unwrap_or_else(debug_level);
    let is_debugging = line.only_best.is_none() && !only_best && debug_level >= 2;
    let found = builder.between_crs_at((&source.crs, source.epoch), (&target.crs, target.epoch));
    let unusable = (is_debugging || only_best && found.is_err())
        .then(|| unusable_operation(context, &builder, &source.crs, &target.crs))
        .flatten();
    if let Some((operation, grids)) = &unusable {
        let text = if only_best {
            String::new()
        } else {
            " This might become an error in a future PROJ major release. Set the ONLY_BEST \
             option to YES or NO. This warning will no longer be emitted (for the current \
             transformation instance)."
                .to_owned()
        };
        write_grid_warning(streams.errors, operation, grids, &text)?;
    }
    let transformer = match found {
        Ok(transformer) => transformer,
        Err(error) => {
            let code = if unusable.is_some() {
                1029
            } else {
                messages::error_code(&error)
            };
            if !matches!(error, Error::NoOperation) {
                messages::log_create_error(streams.errors, &error)?;
            }
            let text = format!(
                "cannot initialize transformation\ncause: {}",
                error_text(code)
            );
            return Err(reporter.fail(streams, 3, &text));
        }
    };

    if line.monitor {
        let tag = char::from(line.tag);
        writeln!(streams.output, "{tag} ---- From Coordinate System ----")?;
        writeln!(streams.output, "{}", line.source)?;
        writeln!(streams.output, "{tag} ---- To Coordinate System ----")?;
        writeln!(streams.output, "{}", line.target)?;
    }
    if !target_side.is_angular && line.format.is_none() {
        line.format = Some("%.2f".to_owned());
    }

    let mut records = Records {
        context,
        line: &line,
        transformer: &transformer,
        source: source_side,
        target: target_side,
        dynamic,
        only_best,
        is_debugging,
        // Upstream keeps the operation that cannot run beside its substitute.
        has_several: transformer.operations().len() > 1 || unusable.is_some(),
        last_operation: None,
    };
    for path in &line.files {
        if path.starts_with('-') {
            reporter.file = Some("<stdin>".to_owned());
            records.process(None, streams)?;
        } else {
            match File::open(path) {
                Ok(file) => records.process(Some(&mut BufReader::new(file)), streams)?,
                Err(error) => {
                    reporter.line = 0;
                    let text = format!("input file: {path}");
                    reporter.warn_system(streams, &error, &text)?;
                }
            }
        }
        reporter.file = None;
    }
    Ok(0)
}

/// The level that `PROJ_DEBUG` sets.
fn debug_level() -> i32 {
    let value = std::env::var("PROJ_DEBUG").unwrap_or_default();
    crate::input::atoi(&value)
}

/// Reads the text of one side. `None` if it cannot be read.
fn read_object(
    context: &Context,
    text: &str,
    errors: &mut dyn Write,
) -> io::Result<Option<Object>> {
    let definition = |crs, epoch, is_metadata| {
        Object::Definition(Box::new(Definition {
            crs,
            epoch,
            is_metadata,
        }))
    };
    if let Some(error) = parameter_error(context, text) {
        messages::log_operation_error(errors, &error)?;
        return Ok(None);
    }
    Ok(match context.create_from_user_input(&with_crs_type(text)) {
        Ok(UserObject::Crs(crs)) => Some(definition(crs, None, false)),
        Ok(UserObject::CoordinateMetadata(metadata)) => {
            Some(definition(metadata.crs().clone(), metadata.epoch(), true))
        }
        Ok(_) => Some(Object::Other),
        Err(error) => {
            messages::log_create_error(errors, &error)?;
            None
        }
    })
}

/// Upstream refuses a PROJ string whose projection cannot be set up with its
/// parameters. Missing files do not count here.
fn parameter_error(context: &Context, text: &str) -> Option<OperationError> {
    if !text.starts_with("+proj=") && !text.starts_with("proj=") {
        return None;
    }
    let error = ProjOperation::with_resources(text, context).err()?;
    matches!(error.upstream_code(), 1026..=1028).then_some(error)
}

/// What the program needs to know about a CRS (`instantiate_crs`).
fn side(object: &Object) -> Side {
    let Object::Definition(definition) = object else {
        return Side::default();
    };
    if definition.is_metadata {
        return Side::default();
    }
    let crs = match &definition.crs {
        Crs::Bound(bound) => bound.base(),
        crs => crs,
    };
    let Crs::Geodetic(geodetic) = crs else {
        return Side::default();
    };
    let Some(axis) = geodetic.coordinate_system().axes().first() else {
        return Side::default();
    };
    let name = axis.properties().name().to_ascii_lowercase();
    let is_latitude_first = name.contains("latitude");
    Side {
        is_angular: is_latitude_first || name.contains("longitude"),
        to_radians: axis.unit().conversion_to_si(),
        is_latitude_first,
    }
}

/// The geographic CRS of a projected CRS, for a side that is not given.
fn geographic_base(object: &Object) -> Option<(Object, Side)> {
    let Object::Definition(definition) = object else {
        return None;
    };
    let crs = match &definition.crs {
        Crs::Bound(bound) => bound.base(),
        crs => crs,
    };
    let Crs::Projected(projected) = crs else {
        return None;
    };
    let base = projected.base();
    if definition.is_metadata || !base.is_geographic() {
        return None;
    }
    let base = Object::Definition(Box::new(Definition {
        crs: Crs::Geodetic(base.as_ref().clone()),
        epoch: None,
        is_metadata: false,
    }));
    let mut base_side = side(&base);
    base_side.is_angular = true;
    Some((base, base_side))
}

type Ends = ((Object, Side), (Object, Side));

/// Both sides. One that is missing is the geographic CRS of the other one.
fn complete(
    reporter: &Reporter,
    source: Option<Object>,
    target: Option<Object>,
    streams: &mut Streams<'_>,
) -> Result<Ends, Stop> {
    let with_side = |object: Object| {
        let side = side(&object);
        (object, side)
    };
    match (source.map(with_side), target.map(with_side)) {
        (Some(source), Some(target)) => Ok((source, target)),
        (Some(source), None) => match geographic_base(&source.0) {
            Some(target) => Ok((source, target)),
            None => {
                let text = "missing target CRS and source CRS is not a projected CRS";
                Err(reporter.fail(streams, 3, text))
            }
        },
        (None, target) => {
            let base = target
                .as_ref()
                .and_then(|target| geographic_base(&target.0));
            match (base, target) {
                (Some(mut source), Some(target)) => {
                    source.1.is_angular = true;
                    Ok((source, target))
                }
                _ => {
                    let text = "missing source CRS and target CRS is not a projected CRS";
                    Err(reporter.fail(streams, 3, text))
                }
            }
        }
    }
}

fn is_3d(crs: &Crs) -> bool {
    match crs {
        Crs::Compound(_) => true,
        Crs::Geodetic(_) | Crs::Projected(_) | Crs::DerivedProjected(_) => crs
            .coordinate_system()
            .is_some_and(|system| system.axes().len() == 3),
        _ => false,
    }
}

fn has_id(crs: &Crs) -> bool {
    !crs.properties().identifiers().is_empty()
}

/// Adds the height to the CRSs: with `--3d`, or to one that was given by its
/// name if the other one has a height.
fn promote(
    context: &Context,
    line: &CommandLine,
    source: &mut Definition,
    target: &mut Definition,
) {
    let catalog = context.catalog().ok();
    let database = catalog.as_ref().map(|catalog| catalog as &dyn CrsSource);
    let promoted = |definition: &Definition| {
        if definition.is_metadata {
            return None;
        }
        definition.crs.promote_to_3d(None, database).ok()
    };
    if line.promotes_to_3d {
        for definition in [source, target] {
            if let Some(crs) = promoted(definition) {
                definition.crs = crs;
            }
        }
        return;
    }
    let (flat, text) = match (is_3d(&source.crs), is_3d(&target.crs)) {
        (false, true) => (source, &line.source),
        (true, false) => (target, &line.target),
        _ => return,
    };
    if has_id(&flat.crs)
        && is_equivalent_name(text, flat.crs.properties().name())
        && let Some(crs) = promoted(flat)
        && has_id(&crs)
    {
        flat.crs = crs;
    }
}

/// The epoch of `--s_epoch` or `--t_epoch`, if the CRS can have one.
fn accepted_epoch(context: &Context, crs: &Crs, epoch: f64) -> Option<f64> {
    let takes_epoch = context.catalog().ok().is_some_and(|catalog| {
        use projrs::projrs_core::catalog::NameCatalog;
        catalog.takes_epoch(crs).unwrap_or(false)
    });
    let metadata = CoordinateMetadata::create_with_epoch_allowing_point_motion(
        crs.clone(),
        epoch,
        takes_epoch,
    );
    metadata.ok()?.epoch()
}

fn builder(
    context: &Context,
    line: &CommandLine,
    area: Option<projrs::AreaOfInterest>,
) -> TransformerBuilder {
    let mut builder = Transformer::builder(context).allow_ballpark(line.allows_ballpark);
    if let Some(area) = area {
        builder = builder.area_of_interest(area);
    }
    if let Some(authority) = &line.authority {
        builder = builder.authority(authority);
    }
    if let Some(accuracy) = line.accuracy.filter(|accuracy| *accuracy >= 0.0) {
        builder = builder.desired_accuracy(accuracy);
    }
    if let Some(only_best) = line.only_best {
        builder = builder.only_best(only_best);
    }
    builder
}

/// The only operation between the CRSs and its missing grids, if it cannot run.
fn unusable_operation(
    context: &Context,
    builder: &TransformerBuilder,
    source: &Crs,
    target: &Crs,
) -> Option<(String, Vec<String>)> {
    let operations = builder.planned_operations(source, target).ok()?;
    let [only] = operations.as_slice() else {
        return None;
    };
    (!only.is_usable()).then(|| (only.name(), only.missing_grids(context)))
}

/// Upstream's `pj_warn_about_missing_grid`.
fn write_grid_warning(
    errors: &mut dyn Write,
    operation: &str,
    grids: &[String],
    more: &str,
) -> io::Result<()> {
    write!(
        errors,
        "Attempt to use coordinate operation {operation} failed."
    )?;
    for grid in grids {
        write!(
            errors,
            " Grid {grid} is not available. Consult https://proj.org/resource_files.html \
             for guidance."
        )?;
    }
    writeln!(errors, "{more}")
}

struct Records<'a> {
    context: &'a Context,
    line: &'a CommandLine,
    transformer: &'a Transformer,
    source: Side,
    target: Side,
    /// Whether the source and the target CRS are dynamic and have no epoch.
    dynamic: [bool; 2],
    only_best: bool,
    is_debugging: bool,
    /// Upstream chooses between operations for each point.
    has_several: bool,
    /// The operation of the last point, to log a change.
    last_operation: Option<*const PlannedOperation>,
}

impl Records<'_> {
    /// Processes a file, or standard input.
    fn process(
        &mut self,
        file: Option<&mut dyn BufRead>,
        streams: &mut Streams<'_>,
    ) -> io::Result<()> {
        let Streams {
            input,
            output,
            errors,
        } = streams;
        let reader: &mut dyn BufRead = match file {
            Some(file) => file,
            None => &mut **input,
        };
        let mut number = 0_u64;
        while let Some(line) = read_line(reader, LINE_SIZE)? {
            number += 1;
            let mut start = 0;
            if number == 1 && line.starts_with(b"\xef\xbb\xbf") {
                start = 3;
            }
            if line.get(start) == Some(&self.line.tag) {
                output.write_all(&line)?;
                continue;
            }
            self.record(&line, start, &mut **output, &mut **errors)?;
            output.flush()?;
        }
        Ok(())
    }

    fn record(
        &mut self,
        line: &[u8],
        start: usize,
        output: &mut dyn Write,
        errors: &mut dyn Write,
    ) -> io::Result<()> {
        let options = self.line;
        let is_dms = self.source.is_angular && (self.source.to_radians - DEG_TO_RAD).abs() < 1e-10;
        let mut at = start;
        let mut read = |as_angle: bool| {
            let text = line.get(at..).unwrap_or_default();
            let (value, length) = if as_angle { dmstor(text) } else { strtod(text) };
            at += length;
            value
        };
        let first = read(is_dms);
        let second = read(is_dms);
        let (mut u, v) = if options.reverses_input {
            (second, first)
        } else {
            (first, second)
        };
        let mut z = read(false);

        // A time is read, but stays part of the rest of the line.
        let after_height = line.get(at..).unwrap_or_default();
        let (time, length) = strtod(after_height);
        let t = if length == 0 {
            let [source, target] = self.dynamic;
            let which = if source { "source" } else { "destination" };
            if source || target {
                writeln!(
                    errors,
                    "Input coordinates lack a coordinate epoch, whereas the {which} CRS is \
                     dynamic. Results might be inaccurate."
                )?;
            }
            f64::INFINITY
        } else {
            time
        };
        if v == f64::INFINITY {
            u = f64::INFINITY;
        }
        if at == line.len() {
            at = at.saturating_sub(1);
        }
        if options.echoes {
            output.write_all(line.get(start..at).unwrap_or_default())?;
            output.write_all(b"\t")?;
        }

        let mut v = v;
        if u != f64::INFINITY {
            if is_dms {
                u /= self.source.to_radians;
                v /= self.source.to_radians;
            }
            let point = Coord::new(u, v, z, t);
            match self.transform(point, errors)? {
                Some(result) => (u, v, z) = (result.x, result.y, result.z),
                None => (u, v, z) = (f64::INFINITY, f64::INFINITY, f64::INFINITY),
            }
        }

        self.write_point(u, v, output, errors)?;
        output.write_all(b" ")?;
        match &options.format {
            Some(format) => write_formatted(output, errors, format, z)?,
            None => write!(output, "{}", fixed(z, 3))?,
        }
        output.write_all(line.get(at..).unwrap_or_default())
    }

    /// Transforms a point, and writes what upstream's library would log.
    fn transform(&mut self, point: Coord, errors: &mut dyn Write) -> io::Result<Option<Coord>> {
        let transformer = self.transformer;
        let result: Result<_, TransformError> =
            transformer.transform_with_operation(Direction::Forward, point);
        let has_several = self.has_several;
        match result {
            Ok((result, operation)) if result.x != f64::INFINITY => {
                let used = Some(std::ptr::from_ref(operation));
                if self.is_debugging && has_several && self.last_operation != used {
                    writeln!(errors, "Using coordinate operation {}", operation.name())?;
                }
                self.last_operation = used;
                Ok(Some(result))
            }
            _ => {
                let best = transformer.best_operation(Direction::Forward, point);
                if self.only_best
                    && has_several
                    && let Some(best) = best
                {
                    let grids = best.missing_grids(self.context);
                    write_grid_warning(errors, &best.name(), &grids, "")?;
                }
                Ok(None)
            }
        }
    }

    fn write_point(
        &self,
        mut u: f64,
        mut v: f64,
        output: &mut dyn Write,
        errors: &mut dyn Write,
    ) -> io::Result<()> {
        let options = self.line;
        let target = self.target;
        if u == f64::INFINITY {
            return output.write_all(options.error_text.as_bytes());
        }
        let Some(format) = options.format.as_deref() else {
            // Degrees, minutes, and seconds.
            u *= target.to_radians;
            v *= target.to_radians;
            let angles = options.angles;
            let (first, second) = if target.is_latitude_first {
                if options.reverses_output {
                    (
                        angles.format(v, Some(('E', 'W'))),
                        angles.format(u, Some(('N', 'S'))),
                    )
                } else {
                    (
                        angles.format(u, Some(('N', 'S'))),
                        angles.format(v, Some(('E', 'W'))),
                    )
                }
            } else if options.reverses_output {
                (
                    angles.format(v, Some(('N', 'S'))),
                    angles.format(u, Some(('E', 'W'))),
                )
            } else {
                (
                    angles.format(u, Some(('E', 'W'))),
                    angles.format(v, Some(('N', 'S'))),
                )
            };
            return write!(output, "{first}\t{second}");
        };
        if target.is_angular {
            u *= target.to_radians * RAD_TO_DEG;
            v *= target.to_radians * RAD_TO_DEG;
        }
        let [first, second] = if options.reverses_output {
            [v, u]
        } else {
            [u, v]
        };
        write_formatted(output, errors, format, first)?;
        output.write_all(b"\t")?;
        write_formatted(output, errors, format, second)
    }
}
