// Upstream: PROJ/src/apps/gie.cpp
// Upstream: PROJ/src/trans.cpp

//! What the commands of a `.gie` file do.

use std::io::{Result, Write};

use projrs::projrs_core::IoUnits;
use projrs::projrs_core::crs::Crs;
use projrs::projrs_core::user_input::{UserInputError, UserObject};
use projrs::{
    Context, ContextBuilder, Coord, Direction, Error, ProjOperation, TransformError, Transformer,
};
use projrs::{Ellipsoid, Operation};

use super::compare::{convert_angles, read_tolerance, surface_distance};
use super::reader::{GieCommand, column, errno_from_name, parse_document, read_coord};
use super::{BORDER, error_name, error_text};
use crate::numbers::{read_number, to_radians};

/// An error code that no operation reports.
const DO_NOT_SKIP: i32 = 5555;
const DEFAULT_TOLERANCE: f64 = 0.0005;
/// Largest accepted difference in time, in years.
const TIME_TOLERANCE: f64 = 1e-4;
/// The axes of an operation without `axis`.
const DEFAULT_AXES: &str = "enut";

/// What transforms the points.
struct Subject {
    /// The operation of a PROJ string, or the first one between two CRSs. Upstream
    /// takes the units and the ellipsoid from it.
    operation: ProjOperation,
    transformer: Option<Transformer>,
    axes: String,
    is_inverted: bool,
}

impl Subject {
    fn new(context: &Context, definition: &str) -> std::result::Result<Self, i32> {
        let operation = ProjOperation::with_resources(definition, context);
        let words = || {
            definition
                .split_whitespace()
                .map(|word| word.trim_start_matches('+'))
        };
        Ok(Self {
            operation: operation.map_err(|error| error.upstream_code())?,
            transformer: None,
            axes: words()
                .find_map(|word| word.strip_prefix("axis="))
                .unwrap_or(DEFAULT_AXES)
                .to_owned(),
            is_inverted: words().any(|word| word == "inv"),
        })
    }

    fn units(&self, direction: Direction) -> IoUnits {
        match direction {
            Direction::Forward => self.operation.input_units(),
            Direction::Inverse => self.operation.output_units(),
        }
    }

    fn input_is(&self, units: IoUnits, direction: Direction) -> bool {
        self.units(direction) == units
    }

    fn output_is(&self, units: IoUnits, direction: Direction) -> bool {
        self.units(direction.opposite()) == units
    }

    fn ellipsoid(&self) -> &Ellipsoid {
        self.operation.ellipsoid()
    }

    /// Input in the units that the operation reads.
    fn input(&self, direction: Direction, values: [f64; 4]) -> Coord {
        to_coord(if self.input_is(IoUnits::Radians, direction) {
            self.to_radians(direction, values)
        } else {
            values
        })
    }

    fn to_radians(&self, direction: Direction, values: [f64; 4]) -> [f64; 4] {
        let axes = match direction {
            Direction::Forward => DEFAULT_AXES,
            Direction::Inverse => &self.axes,
        };
        convert_angles(values, axes, true)
    }

    fn to_degrees(&self, direction: Direction, values: [f64; 4]) -> [f64; 4] {
        let axes = match direction {
            Direction::Forward => &self.axes,
            Direction::Inverse => DEFAULT_AXES,
        };
        convert_angles(values, axes, false)
    }

    /// Transforms a point. An error gives infinite coordinates and its code.
    fn transform(&self, direction: Direction, coord: Coord) -> (Coord, i32) {
        let result = match (&self.transformer, direction) {
            (Some(transformer), _) => transformer.transform(direction, coord),
            (None, Direction::Forward) => self.operation.forward(coord),
            (None, Direction::Inverse) => self.operation.inverse(coord),
        };
        match result {
            Ok(coord) => (coord, 0),
            // Upstream passes on such a point without an error code.
            Err(TransformError::InvalidCoordinate)
                if direction == Direction::Forward && self.is_infinite(coord) =>
            {
                (Coord::ERROR, 0)
            }
            Err(error) => (Coord::ERROR, error.upstream_code()),
        }
    }

    /// Upstream: the checks for `HUGE_VAL` in `fwd_prepare`.
    fn is_infinite(&self, coord: Coord) -> bool {
        let Coord { x, y, z, .. } = coord;
        let is_angular = self.input_is(IoUnits::Radians, Direction::Forward);
        y == f64::INFINITY || !is_angular && [x, z].contains(&f64::INFINITY)
    }

    /// The distance to the start after going there and back.
    ///
    /// Upstream: `proj_roundtrip`.
    fn round_trip(&self, direction: Direction, count: u32, start: Coord) -> f64 {
        let step = |direction, coord| self.transform(direction, coord).0;
        let mut coord = step(direction, start);
        for _ in 1..count {
            coord = step(direction, step(direction.opposite(), coord));
        }
        coord = step(direction.opposite(), coord);
        let is_nan = [coord.x, coord.y, coord.z, coord.t]
            .iter()
            .all(|x| x.is_nan());
        if start.has_nan() && is_nan {
            0.0
        } else if self.input_is(IoUnits::Radians, direction) {
            surface_distance(&start, &coord, self.ellipsoid())
        } else {
            start.distance_xyz(&coord)
        }
    }
}

const fn to_coord([x, y, z, t]: [f64; 4]) -> Coord {
    Coord::new(x, y, z, t)
}

/// The number of units in upstream's `pj_io_units`.
const fn unit_number(units: IoUnits) -> i32 {
    match units {
        IoUnits::Projected => 2,
        IoUnits::Cartesian => 3,
        IoUnits::Radians => 4,
        IoUnits::Degrees => 5,
        _ => 0,
    }
}

/// The code that upstream has after it could not create something. A CRS that is not in
/// the catalog leaves none.
fn error_code(error: &Error) -> i32 {
    match error {
        Error::Operation(error) => error.upstream_code(),
        Error::Transform(error) => error.upstream_code(),
        Error::UserInput(UserInputError::Catalog(_)) => 0,
        Error::Parse(_) | Error::UserInput(_) => 1025,
        _ => 0,
    }
}

/// Results of one operation, one file, or all files.
#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    succeeded: usize,
    failed: usize,
    skipped: usize,
}

/// Results by kind, for the summary with `-v`.
#[derive(Debug, Default)]
struct Kinds {
    failing_round_trips: usize,
    succeeding_round_trips: usize,
    failing_failures: usize,
    succeeding_failures: usize,
    comparisons: usize,
    succeeding_comparisons: usize,
}

/// How a check ended.
#[derive(Clone, Copy, Debug)]
enum Outcome {
    Success,
    Failure,
    Skipped,
}

/// The state of the program. It lasts over all files.
pub(super) struct Runner<'a> {
    output: &'a mut dyn Write,
    errors: &'a mut dyn Write,
    verbosity: i32,
    /// The contexts without and with the rules of PROJ4 for `+init`.
    contexts: [Option<Context>; 2],
    uses_proj4_rules: bool,
    file: String,
    lineno: usize,
    subject: Option<Subject>,
    operation: String,
    operation_lineno: usize,
    operation_count: usize,
    /// The CRSs of `crs_src` and `crs_dst`.
    crs: [String; 2],
    /// Whether the points of the target CRS have the latitude or the northing first.
    is_reversed: bool,
    direction: Direction,
    tolerance: f64,
    ignored: i32,
    error: i32,
    accepted: [f64; 4],
    /// Whether the operation is skipped because a grid is missing.
    skips_operation: bool,
    /// Whether everything else is skipped.
    skips_all: bool,
    of_operation: Counts,
    of_file: Counts,
    of_all: Counts,
    kinds: Kinds,
}

impl<'a> Runner<'a> {
    pub(super) fn new(
        verbosity: i32,
        output: &'a mut dyn Write,
        errors: &'a mut dyn Write,
    ) -> Self {
        Self {
            output,
            errors,
            verbosity,
            contexts: [None, None],
            uses_proj4_rules: false,
            file: String::new(),
            lineno: 0,
            subject: None,
            operation: String::new(),
            operation_lineno: 0,
            operation_count: 0,
            crs: Default::default(),
            is_reversed: false,
            direction: Direction::Forward,
            tolerance: DEFAULT_TOLERANCE,
            ignored: DO_NOT_SKIP,
            error: 0,
            accepted: [0.0; 4],
            skips_operation: false,
            skips_all: false,
            of_operation: Counts::default(),
            of_file: Counts::default(),
            of_all: Counts::default(),
            kinds: Kinds::default(),
        }
    }

    fn context(&mut self) -> Context {
        let rules = self.uses_proj4_rules;
        let context = self.contexts[usize::from(rules)].get_or_insert_with(|| {
            ContextBuilder::from_env()
                .use_proj4_init_rules(Some(rules))
                .build()
        });
        context.clone()
    }

    pub(super) fn run_file(&mut self, path: &str, text: &str) -> Result<()> {
        if self.skips_all {
            return Ok(());
        }
        self.of_operation = Counts::default();
        self.of_file = Counts::default();
        let name = path.rsplit(['/', '\\']).next();
        self.file = name.unwrap_or(path).to_owned();
        if self.verbosity > 0 {
            writeln!(self.output, "{BORDER}\nReading file '{path}'")?;
        }
        let sections = parse_document(text);
        for section in &sections {
            for command in &section.commands {
                if self.skips_all {
                    break;
                }
                self.lineno = command.lineno;
                self.dispatch(command)?;
            }
            if let Some((lineno, line)) = &section.broken
                && !self.skips_all
            {
                self.count(Outcome::Failure);
                writeln!(self.output, "unsupported command line {lineno}: {line}")?;
            }
        }
        self.of_all.succeeded += self.of_file.succeeded;
        self.of_all.failed += self.of_file.failed;
        self.of_all.skipped += self.of_file.skipped;
        if self.verbosity > 0 {
            let Counts {
                succeeded,
                failed,
                skipped,
            } = self.of_file;
            let word = if failed > 0 { "FAILED!" } else { "failed." };
            writeln!(
                self.output,
                "{BORDER}\ntotal: {succeeded:2} tests succeeded, {skipped:2} tests skipped, \
                 {failed:2} tests {word}"
            )?;
        }
        if self.skips_all {
            return Ok(());
        }
        let missing = match sections.last() {
            None => "<gie>",
            Some(section) if section.is_closed => return Ok(()),
            Some(section) if section.strict => "</gie-strict>",
            Some(_) => "</gie>",
        };
        writeln!(self.output, "File '{path}':Missing '{missing}' cmnd - bye!")
    }

    /// Prints the summary, and returns the number of failures.
    pub(super) fn finish(&mut self, files: usize) -> Result<usize> {
        let Counts {
            succeeded,
            failed,
            skipped,
        } = self.of_all;
        if self.verbosity > 0 {
            if files > 1 {
                let total = succeeded + failed + skipped;
                writeln!(
                    self.output,
                    "{BORDER}\nGrand total: {total}. Success: {succeeded}, Skipped: {skipped}, \
                     Failure: {failed}"
                )?;
            }
            writeln!(self.output, "{BORDER}")?;
            if self.verbosity > 1 {
                let kinds = &self.kinds;
                writeln!(
                    self.output,
                    "Failing roundtrips: {:4},    Succeeding roundtrips: {:4}\n\
                     Failing failures:   {:4},    Succeeding failures:   {:4}\n\
                     Internal counters:                            {:04}({:04})\n{BORDER}",
                    kinds.failing_round_trips,
                    kinds.succeeding_round_trips,
                    kinds.failing_failures,
                    kinds.succeeding_failures,
                    kinds.comparisons,
                    kinds.succeeding_comparisons,
                )?;
            }
        } else if failed > 0 {
            write!(self.output, "Failures: {failed}")?;
        }
        self.output.flush()?;
        Ok(failed)
    }

    fn count(&mut self, outcome: Outcome) {
        for counts in [&mut self.of_operation, &mut self.of_file] {
            match outcome {
                Outcome::Success => counts.succeeded += 1,
                Outcome::Failure => counts.failed += 1,
                Outcome::Skipped => counts.skipped += 1,
            }
        }
        // Only the first check sees why an operation could not be created.
        if !matches!(outcome, Outcome::Skipped) {
            self.error = 0;
        }
    }

    fn dispatch(&mut self, command: &GieCommand) -> Result<()> {
        let args = command.args.as_str();
        match command.tag.as_str() {
            "operation" => return self.start_operation(args),
            "crs_src" => return self.set_crs(0, args),
            "crs_dst" => return self.set_crs(1, args),
            tag if self.skips_operation => {
                if tag == "expect" {
                    self.count(Outcome::Skipped);
                }
            }
            "accept" => {
                let (values, count) = read_coord(args);
                self.accepted = if count > 1 {
                    values
                } else {
                    [f64::INFINITY; 4]
                };
                if self.verbosity > 3 {
                    writeln!(self.output, "#  {args}")?;
                }
            }
            "expect" => return self.expect(args),
            "roundtrip" => return self.round_trip(args),
            "banner" => return self.banner(args),
            "verbose" if self.verbosity >= 0 => {
                self.verbosity = if args.is_empty() {
                    self.verbosity + 1
                } else {
                    read_number(args).0 as i32
                };
            }
            "direction" => match args.chars().next() {
                Some('F' | 'f') => self.direction = Direction::Forward,
                Some('I' | 'i' | 'R' | 'r') => self.direction = Direction::Inverse,
                _ => {}
            },
            "tolerance" => {
                let tolerance = read_tolerance(args);
                self.tolerance = if tolerance == f64::INFINITY {
                    DEFAULT_TOLERANCE
                } else {
                    tolerance
                };
            }
            "ignore" => self.ignored = errno_from_name(column(args, 1)),
            "require_grid" => {
                let name = column(args, 1);
                if self.context().grid_info(name).is_err() {
                    if self.verbosity > 1 {
                        writeln!(self.output, "Test skipped because of missing grid {name}")?;
                    }
                    self.skips_operation = true;
                }
            }
            "echo" => writeln!(self.output, "{args}")?,
            "skip" => self.skips_all = true,
            "use_proj4_init_rules" => self.uses_proj4_rules = args == "true",
            _ => {}
        }
        Ok(())
    }

    fn banner(&mut self, text: &str) -> Result<()> {
        let dots = if text.len() > 70 { "..." } else { "" };
        writeln!(self.output, "{BORDER}\n{text:<70.70}{dots}")
    }

    /// Resets what belongs to one operation.
    fn start(&mut self, banner: &str) -> Result<()> {
        self.operation_count += 1;
        self.operation_lineno = self.lineno;
        if self.verbosity > 1 {
            let counts = self.of_operation;
            if self.operation_count > 1 && counts.succeeded + counts.failed > 0 {
                let word = if counts.failed > 0 {
                    "FAILED!"
                } else {
                    "failed."
                };
                writeln!(
                    self.output,
                    "{BORDER}\n     {} tests succeeded,  {} tests skipped, {} tests {word}",
                    counts.succeeded, counts.skipped, counts.failed
                )?;
            }
            self.banner(banner)?;
        }
        self.of_operation = Counts::default();
        self.skips_operation = false;
        self.direction = Direction::Forward;
        self.tolerance = DEFAULT_TOLERANCE;
        self.ignored = DO_NOT_SKIP;
        self.error = 0;
        self.subject = None;
        Ok(())
    }

    fn start_operation(&mut self, text: &str) -> Result<()> {
        text.clone_into(&mut self.operation);
        self.start(text)?;
        self.is_reversed = false;
        match create(&self.context(), text) {
            Ok(subject) => self.subject = Some(subject),
            Err(code) => self.error = code,
        }
        Ok(())
    }

    fn set_crs(&mut self, index: usize, text: &str) -> Result<()> {
        text.clone_into(&mut self.crs[index]);
        if self.crs.iter().any(String::is_empty) {
            return Ok(());
        }
        let [source, target] = std::mem::take(&mut self.crs);
        self.start(&format!("{source:<36.36} -> {target:<36.36}"))?;
        let context = self.context();
        self.is_reversed = match context.create_from_user_input(&target) {
            Ok(UserObject::Crs(crs)) => self.has_northing_first(&crs)?,
            _ => {
                writeln!(self.errors, "Cannot instantiate crs_dst = {target}")?;
                false
            }
        };
        match create_between(&context, &source, &target) {
            Ok(subject) => self.subject = Some(subject),
            Err(code) => self.error = code,
        }
        Ok(())
    }

    /// Upstream: `isLatOrNorthingFirst`.
    fn has_northing_first(&mut self, crs: &Crs) -> Result<bool> {
        if let Crs::Compound(crs) = crs {
            return match crs.components().first() {
                Some(crs) => self.has_northing_first(crs),
                None => Ok(false),
            };
        }
        let axis = match crs {
            Crs::Geodetic(_) | Crs::Projected(_) => crs
                .coordinate_system()
                .and_then(|system| system.axes().first()),
            _ => None,
        };
        let Some(axis) = axis else {
            writeln!(self.errors, "gie: unsupported kind of crs_dst")?;
            return Ok(false);
        };
        let unit = axis.unit().name();
        if unit != "degree" && unit != "metre" {
            writeln!(self.errors, "gie: unsupported unit {unit} of crs_dst")?;
            return Ok(false);
        }
        let name = axis.properties().name().to_lowercase();
        Ok(name.contains("latitude") || name.contains("northing"))
    }

    /// Prints where a check failed.
    fn report(&mut self) -> Result<()> {
        writeln!(self.output, "     -----")?;
        self.report_line()
    }

    fn report_line(&mut self) -> Result<()> {
        let (file, lineno) = (&self.file, self.lineno);
        writeln!(self.output, "     FAILURE in {file}({lineno}):")
    }

    fn round_trip(&mut self, args: &str) -> Result<()> {
        let Some(subject) = &self.subject else {
            self.count(if self.ignored == self.error {
                Outcome::Skipped
            } else {
                Outcome::Failure
            });
            return Ok(());
        };
        let (count, rest) = read_number(args);
        let count = if rest.len() == args.len() {
            100
        } else if (1.0..=1_000_000.0).contains(&count) {
            count as u32
        } else {
            writeln!(self.output, "Invalid number of roundtrips: {count:.6}")?;
            self.kinds.failing_round_trips += 1;
            self.count(Outcome::Failure);
            return Ok(());
        };
        let tolerance = match read_tolerance(rest) {
            f64::INFINITY => self.tolerance,
            tolerance => tolerance,
        };
        let start = subject.input(self.direction, self.accepted);
        let distance = subject.round_trip(self.direction, count, start);
        if distance.is_nan() && tolerance.is_nan() || distance <= tolerance {
            self.kinds.succeeding_round_trips += 1;
            self.count(Outcome::Success);
            return Ok(());
        }
        if self.verbosity > -1 {
            if self.of_operation.failed == 0 {
                if self.verbosity < 2 {
                    self.banner(&self.operation.clone())?;
                }
                writeln!(self.output, "{BORDER}")?;
                self.report_line()?;
            } else {
                self.report()?;
            }
            writeln!(
                self.output,
                "     roundtrip deviation: {:.6} mm, expected: {:.6} mm",
                1000.0 * distance,
                1000.0 * tolerance
            )?;
        }
        self.kinds.failing_round_trips += 1;
        self.count(Outcome::Failure);
        Ok(())
    }

    fn expect(&mut self, args: &str) -> Result<()> {
        if self.ignored == self.error {
            self.count(Outcome::Skipped);
            return Ok(());
        }
        if args.starts_with("failure") {
            let code = column(args, 2)
                .starts_with("errno")
                .then(|| errno_from_name(column(args, 3)));
            return self.expect_failure(code);
        }
        let Some(subject) = &self.subject else {
            self.banner(&self.operation.clone())?;
            let code = self.error;
            writeln!(
                self.output,
                "{BORDER}\nInvalid operation definition in line no. {}:\n       {} (errno={}/{code})",
                self.operation_lineno,
                error_text(code),
                error_name(code),
            )?;
            self.kinds.failing_failures += 1;
            self.count(Outcome::Failure);
            return Ok(());
        };
        let direction = self.direction;
        let angular = [
            subject.input_is(IoUnits::Radians, direction),
            subject.output_is(IoUnits::Radians, direction),
        ];
        if self.verbosity > 3 {
            let text = |is_true, yes, no| if is_true { yes } else { no };
            writeln!(
                self.output,
                "{}\n{}\n{}\n{}\nleft: {}   right:  {}",
                text(subject.is_inverted, "INVERTED", "NOT INVERTED"),
                text(direction == Direction::Forward, "forward", "reverse"),
                text(angular[0], "angular in", "linear in"),
                text(angular[1], "angular out", "linear out"),
                unit_number(subject.operation.input_units()),
                unit_number(subject.operation.output_units()),
            )?;
        }
        self.kinds.comparisons += 1;
        let (values, dimensions) = read_coord(args);
        if dimensions < 2 || values[0] == f64::INFINITY {
            self.count(Outcome::Failure);
            if self.verbosity > -1 {
                self.report()?;
                writeln!(self.output, "     Too few args: {args}")?;
            }
            return Ok(());
        }
        let expected = if angular[1] {
            subject.to_radians(direction, values)
        } else {
            values
        };
        let input = subject.input(direction, self.accepted);
        let (coord, _) = subject.transform(direction, input);
        let mut result = [coord.x, coord.y, coord.z, coord.t];
        for value in result.iter_mut().skip(dimensions.max(2)) {
            *value = 0.0;
        }
        let shown = if angular[1] {
            subject.to_degrees(direction, result)
        } else {
            result
        };
        if self.verbosity > 3 {
            let input = [input.x, input.y, input.z, input.t];
            for (name, [x, y, z, t]) in [
                ("EXPECTS", expected),
                ("ACCEPTS", input),
                ("GOT    ", result),
            ] {
                writeln!(self.output, "{name}  {x:.12}  {y:.12}  {z:.12}  {t:.12}")?;
            }
        }
        let years = (expected[3] - result[3]).abs();
        let is_degrees = subject.output_is(IoUnits::Degrees, direction);
        let [expected, result] = [expected, result].map(|mut values| {
            if is_degrees {
                values[0] = to_radians(values[0]);
                values[1] = to_radians(values[1]);
            }
            if self.is_reversed && !angular[1] {
                values.swap(0, 1);
            }
            to_coord(values)
        });
        let distance = if result.x.is_nan() && expected.x.is_nan() {
            0.0
        } else if angular[1] || is_degrees {
            surface_distance(&expected, &result, subject.ellipsoid())
        } else {
            expected.distance_xyz(&result)
        };
        let [x, y, z, t] = shown;
        // NaN is no success.
        let is_close = distance <= self.tolerance;
        if is_close && !(dimensions == 4 && years > TIME_TOLERANCE) {
            self.kinds.succeeding_comparisons += 1;
            self.count(Outcome::Success);
            return Ok(());
        }
        self.count(Outcome::Failure);
        if self.verbosity < 0 {
            return Ok(());
        }
        self.report()?;
        writeln!(self.output, "     expected: {args}")?;
        write!(self.output, "     got:      {x:.12}   {y:.12}")?;
        if is_close {
            return writeln!(
                self.output,
                "   {z:.9}   {t:.9}\n     deviation:  {years:.4} year, {TIME_TOLERANCE:.4} \
                 maximum allowed"
            );
        }
        if t != 0.0 || z != 0.0 {
            write!(self.output, "   {z:.9}")?;
        }
        if t != 0.0 {
            write!(self.output, "   {t:.9}")?;
        }
        let distance = if distance > 1e6 {
            999_999.999_999
        } else {
            distance
        };
        writeln!(
            self.output,
            "\n     deviation:  {:.6} mm,  expected:  {:.6} mm",
            1000.0 * distance,
            1000.0 * self.tolerance
        )
    }

    /// Checks that the operation cannot be created or cannot transform the point, with
    /// the error `expected` if there is one.
    fn expect_failure(&mut self, expected: Option<i32>) -> Result<()> {
        let expected = expected.filter(|code| *code != 0);
        let (is_created, code, has_failed) = match &self.subject {
            None => (false, self.error, true),
            Some(subject) => {
                let input = subject.input(self.direction, self.accepted);
                let (coord, code) = subject.transform(self.direction, input);
                (true, code, coord.x == f64::INFINITY)
            }
        };
        if expected.map_or(has_failed, |expected| expected == code) {
            self.kinds.succeeding_failures += 1;
            self.count(Outcome::Success);
            return Ok(());
        }
        self.kinds.failing_failures += 1;
        self.count(Outcome::Failure);
        match expected {
            Some(expected) if is_created => {
                self.banner(&self.operation.clone())?;
                writeln!(
                    self.output,
                    "{BORDER}\nerrno={} ({code}), expected={expected} at line {}",
                    error_name(code),
                    self.lineno
                )
            }
            Some(expected) if self.verbosity >= 0 => {
                self.report()?;
                writeln!(
                    self.output,
                    "     got errno {} ({code}): {}\n     expected {} ({expected}):  {}",
                    error_name(code),
                    error_text(code),
                    error_name(expected),
                    error_text(expected),
                )
            }
            Some(_) => Ok(()),
            None => {
                self.banner(&self.operation.clone())?;
                writeln!(
                    self.output,
                    "{BORDER}\nFailed to fail. Operation definition in line no. {}",
                    self.operation_lineno
                )
            }
        }
    }
}

/// Creates the operation of a text, or returns upstream's error code.
///
/// Upstream: `proj_create`.
fn create(context: &Context, text: &str) -> std::result::Result<Subject, i32> {
    if text.contains("proj=") || text.contains("init=") {
        return Subject::new(context, text);
    }
    let transformer = Transformer::from_operation(context, text);
    let transformer = transformer.map_err(|error| error_code(&error))?;
    let definition = transformer.operations().next();
    let definition = definition.and_then(|operation| operation.definition());
    Subject::new(context, definition.ok_or(0)?)
}

/// Creates the operations between two CRSs, or returns upstream's error code.
///
/// Upstream: `proj_create_crs_to_crs`.
fn create_between(
    context: &Context,
    source: &str,
    target: &str,
) -> std::result::Result<Subject, i32> {
    let transformer = Transformer::new(context, source, target);
    let transformer = transformer.map_err(|error| error_code(&error))?;
    let definition = transformer.operations().next();
    let definition = definition.and_then(|operation| operation.definition());
    let mut subject = Subject::new(context, definition.ok_or(0)?)?;
    subject.transformer = Some(transformer);
    Ok(subject)
}
