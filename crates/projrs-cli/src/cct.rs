// Upstream: PROJ/src/apps/cct.cpp

//! The program `cct`: transforms points with one coordinate operation.

use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};

use projrs::projrs_core::conversion::{ConversionOperation, CoordinateOperation};
use projrs::projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs::projrs_core::user_input::UserObject;
use projrs::{Context, Coord, IoUnits, Operation, ProjOperation};

use crate::Streams;
use crate::definitions::join_parameters;
use crate::input::{atoi, is_space, read_chunk};
use crate::messages::{self, RELEASE, Stop, error_text};
use crate::number_output::fixed;
use crate::numbers::{read_number, to_degrees, to_radians};
use crate::options::{Options, Syntax};

const USAGE: &str = include_str!("cct_usage.txt");

/// The size of upstream's line buffer.
const LINE_SIZE: usize = 9999;

const SYNTAX: Syntax = Syntax {
    flags: "hvI",
    keys: "cdozts",
    long_flags: &["v=verbose", "h=help", "I=inverse", "version"],
    long_keys: &[
        "o=output",
        "c=columns",
        "d=decimals",
        "z=height",
        "t=time",
        "s=skip-lines",
    ],
};

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> io::Result<u8> {
    messages::finish(run(name, arguments, streams))
}

/// How records are read and written.
struct Settings {
    /// The input columns of x, y, z, and t, counted from 1.
    columns: [i32; 4],
    /// The number of coordinates that are read.
    fields: i32,
    has_columns: bool,
    fixed_z: Option<f64>,
    fixed_t: Option<f64>,
    angle_decimals: i32,
    distance_decimals: i32,
    skipped_lines: i32,
}

/// The operation, and the direction in which it runs.
struct Transformation {
    operation: ProjOperation,
    is_inverse: bool,
}

impl Transformation {
    fn units(&self) -> [IoUnits; 2] {
        let units = [self.operation.input_units(), self.operation.output_units()];
        if self.is_inverse {
            [units[1], units[0]]
        } else {
            units
        }
    }

    /// The transformed point, or the text of the error.
    fn apply(&self, point: Coord) -> Result<Coord, String> {
        let result = if self.is_inverse {
            self.operation.inverse(point)
        } else {
            self.operation.forward(point)
        };
        // Upstream sets no error for a missing value in the forward direction.
        let missing = [point.x, point.y, point.z].contains(&f64::INFINITY);
        let code = match result {
            Ok(result) if result.x != f64::INFINITY => return Ok(result),
            Ok(_) => 0,
            Err(error) => error.upstream_code(),
        };
        let code = match (missing, self.is_inverse) {
            (true, false) => 0,
            (true, true) => 2050,
            (false, _) => code,
        };
        Err(error_text(code))
    }
}

fn run(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> Result<u8, Stop> {
    messages::warn_about_proj_lib(streams.errors)?;
    let options = match Options::parse(&SYNTAX, arguments) {
        Ok(options) => options,
        Err(message) => {
            writeln!(streams.errors, "{message}")?;
            return Ok(1);
        }
    };
    if options.count("h") > 0 || arguments.is_empty() {
        write!(streams.output, "{}", USAGE.replacen("%s", name, 1))?;
        return Ok(0);
    }
    let verbosity = options.count("v").min(3);
    if options.count("version") > 0 {
        writeln!(streams.output, "{name}: {RELEASE}")?;
        return Ok(0);
    }
    let mut file = match options.value("o") {
        None => None,
        Some(path) => {
            let Ok(file) = File::create(path) else {
                writeln!(streams.errors, "{name}: Cannot open '{path}' for output")?;
                return Ok(1);
            };
            Some(BufWriter::new(file))
        }
    };
    if verbosity >= 3 {
        writeln!(streams.errors, "{name}: Running in very verbose mode")?;
    }
    let Some(settings) = settings(name, &options, streams.errors)? else {
        return Ok(1);
    };

    let context = Context::from_env();
    let mut files = options.files.clone();
    let operation = if options.operation.is_empty() && !files.is_empty() {
        let text = files.remove(0);
        operation_of_text(name, &context, &text, streams.errors)?
    } else {
        operation_of_parameters(name, &context, &options.operation, streams.errors)?
    };

    if verbosity >= 3 {
        let definition = used_definition(&context, &options.operation);
        writeln!(
            streams.errors,
            "Final: {definition} argc={} pargc={}",
            arguments.len() + 1,
            options.operation.len()
        )?;
    }
    let is_inverse = options.count("I") > 0;
    if is_inverse && !operation.has_inverse() {
        writeln!(streams.errors, "Inverse operation not available")?;
        return Ok(1);
    }
    let transformation = Transformation {
        operation,
        is_inverse,
    };
    // Upstream names the file after the one that is read. After the last one
    // comes what was moved out of the way for the operation, if anything.
    let after_last = options.files.len() > files.len();
    let after_last = after_last.then(|| options.files.last().cloned()).flatten();

    let output: &mut dyn Write = match &mut file {
        Some(file) => file,
        None => &mut *streams.output,
    };
    let mut records = Records {
        name,
        settings,
        transformation,
        output,
        errors: &mut *streams.errors,
        is_standard_output: options.value("o").is_none(),
    };
    let mut has_error = false;
    if files.is_empty() {
        records.read(&mut *streams.input, "<stdin>")?;
    } else {
        for (index, path) in files.iter().enumerate() {
            let Ok(input) = File::open(path) else {
                writeln!(records.errors, "Cannot open file {path}")?;
                has_error = true;
                break;
            };
            let next = files.get(index + 1).or(after_last.as_ref());
            let shown = next.map_or("(null)", String::as_str);
            records.read(&mut BufReader::new(input), shown)?;
        }
    }
    records.output.flush()?;
    Ok(u8::from(has_error))
}

fn settings(name: &str, options: &Options, errors: &mut dyn Write) -> io::Result<Option<Settings>> {
    let mut settings = Settings {
        columns: [1, 2, 3, 4],
        fields: 4,
        has_columns: false,
        fixed_z: None,
        fixed_t: None,
        angle_decimals: 10,
        distance_decimals: 4,
        skipped_lines: 0,
    };
    let fixed_value = |text: &str| read_number(text).0;
    if let Some(text) = options.value("z") {
        settings.fixed_z = Some(fixed_value(text));
        settings.fields -= 1;
    }
    if let Some(text) = options.value("t") {
        settings.fixed_t = Some(fixed_value(text));
        settings.fields -= 1;
    }
    if let Some(text) = options.value("d") {
        settings.angle_decimals = atoi(text);
        settings.distance_decimals = atoi(text);
    }
    if let Some(text) = options.value("s") {
        settings.skipped_lines = atoi(text);
    }
    if let Some(text) = options.value("c") {
        settings.has_columns = true;
        settings.columns = [0; 4];
        let count = read_columns(text, &mut settings.columns);
        if count != settings.fields {
            writeln!(errors, "{name}: Too few input columns given: '{text}'")?;
            return Ok(None);
        }
    }
    Ok(Some(settings))
}

/// C's `sscanf` with `"%d,%d,%d,%d"`: the number of integers that are read.
fn read_columns(text: &str, columns: &mut [i32; 4]) -> i32 {
    let mut rest = text;
    let mut count = 0;
    for column in columns {
        if count > 0 {
            let Some(after) = rest.strip_prefix(',') else {
                break;
            };
            rest = after;
        }
        let number = rest.trim_ascii_start();
        let sign = usize::from(number.starts_with(['+', '-']));
        let digits = number.bytes().skip(sign).take_while(u8::is_ascii_digit);
        let length = digits.count();
        if length == 0 {
            break;
        }
        *column = atoi(number);
        rest = number.get(sign + length..).unwrap_or_default();
        count += 1;
    }
    count
}

fn operation_of_parameters(
    name: &str,
    context: &Context,
    parameters: &[String],
    errors: &mut dyn Write,
) -> Result<ProjOperation, Stop> {
    let definition = join_parameters(parameters);
    match ProjOperation::with_resources(&definition, context) {
        Ok(operation) => Ok(operation),
        Err(error) => {
            messages::log_operation_error(errors, &error)?;
            Err(bad_arguments(name, error.upstream_code(), errors))
        }
    }
}

fn bad_arguments(name: &str, code: i32, errors: &mut dyn Write) -> Stop {
    let text = error_text(code);
    let written = writeln!(
        errors,
        "{name}: Bad transformation arguments - ({text})\n    '{name} -h' for help"
    );
    written.map_or_else(Stop::Io, |()| Stop::Exit(1))
}

/// The operation that the first argument without `+` stands for: a code, a
/// name, a text with the definition, or `@` and the file that has it.
fn operation_of_text(
    name: &str,
    context: &Context,
    argument: &str,
    errors: &mut dyn Write,
) -> Result<ProjOperation, Stop> {
    const LARGEST: u64 = 100 * 1000;
    let mut text = argument.to_owned();
    if let Some(path) = argument.strip_prefix('@') {
        let Ok(file) = File::open(path) else {
            writeln!(errors, "cannot open {path}")?;
            return Err(Stop::Exit(1));
        };
        let mut content = Vec::new();
        file.take(LARGEST + 1).read_to_end(&mut content)?;
        if content.len() as u64 > LARGEST {
            writeln!(errors, "too big file {path}")?;
            return Err(Stop::Exit(1));
        }
        text = String::from_utf8_lossy(&content).into_owned();
    }

    if let Some((authority, code)) = text.split_once(':')
        && !authority.is_empty()
        && is_authority(context, authority)
    {
        let urn = format!("urn:ogc:def:coordinateOperation:{authority}::{code}");
        match context.create_from_user_input(&urn) {
            Ok(object) => {
                if let Some(operation) = as_operation(object) {
                    return runnable(name, context, &operation, errors);
                }
            }
            Err(_) => writeln!(
                errors,
                "proj_create_from_database: coordinate operation not found: {text}"
            )?,
        }
    }

    // A PROJ string that is not a CRS is run as it is.
    if text.contains("proj=") && !text.contains("type=crs") && !text.trim_start().starts_with('{') {
        return match ProjOperation::with_resources(&text, context) {
            Ok(operation) => Ok(operation),
            Err(error) => {
                messages::log_operation_error(errors, &error)?;
                Err(bad_arguments(name, error.upstream_code(), errors))
            }
        };
    }
    let object = match context.create_from_user_input(&text) {
        Ok(object) => object,
        Err(error) => {
            messages::log_create_error(errors, &error)?;
            return Err(bad_arguments(name, messages::error_code(&error), errors));
        }
    };
    let is_crs = matches!(
        object,
        UserObject::Crs(_) | UserObject::CoordinateMetadata(_)
    );
    let Some(operation) = as_operation(object) else {
        let but = if is_crs { ", but a CRS" } else { "" };
        writeln!(
            errors,
            "{name}: Input object is not a coordinate operation{but}."
        )?;
        return Err(Stop::Exit(1));
    };
    runnable(name, context, &operation, errors)
}

fn is_authority(context: &Context, name: &str) -> bool {
    let authorities = context.catalog().ok();
    let authorities = authorities.and_then(|catalog| catalog.search("").authorities().ok());
    authorities.is_some_and(|names| names.contains(name))
}

fn as_operation(object: UserObject) -> Option<CoordinateOperation> {
    match object {
        UserObject::Operation(operation) => Some(operation),
        UserObject::Transformation(operation) => {
            Some(CoordinateOperation::Transformation(operation))
        }
        UserObject::Conversion(conversion) => Some(CoordinateOperation::Conversion(
            ConversionOperation::new(conversion),
        )),
        _ => None,
    }
}

fn runnable(
    name: &str,
    context: &Context,
    operation: &CoordinateOperation,
    errors: &mut dyn Write,
) -> Result<ProjOperation, Stop> {
    let definition = match operation.to_proj_string(&ProjStringOptions::new()) {
        Ok(definition) => definition,
        Err(error) => {
            writeln!(errors, "proj_create: {error}")?;
            return Err(bad_arguments(name, 0, errors));
        }
    };
    match ProjOperation::with_resources(&definition, context) {
        Ok(operation) => Ok(operation),
        Err(error) => {
            messages::log_operation_error(errors, &error)?;
            Err(bad_arguments(name, error.upstream_code(), errors))
        }
    }
}

/// The parameters that the operation reads, as upstream writes them.
fn used_definition(context: &Context, parameters: &[String]) -> String {
    let definition = join_parameters(parameters);
    let usage = ProjOperation::parameter_usage(&definition, context).unwrap_or_default();
    let is_pipeline = usage.iter().any(|(word, _)| word == "proj=pipeline");
    let used = usage.into_iter().filter(|(_, used)| *used || is_pipeline);
    used.map(|(word, _)| word).collect::<Vec<_>>().join(" ")
}

/// The part of a line from its column `number` on, counted from 1.
fn column(line: &[u8], number: i32) -> &[u8] {
    let mut rest = line;
    if number <= 0 {
        return rest;
    }
    // A line has at most as many columns as bytes.
    let number = usize::try_from(number).map_or(0, |n| n.min(line.len() + 1));
    for index in 0..number {
        let spaces = rest.iter().take_while(|&&byte| is_space(byte)).count();
        rest = rest.get(spaces..).unwrap_or_default();
        if index + 1 == number {
            break;
        }
        let word = rest.iter().take_while(|&&byte| !is_space(byte)).count();
        rest = rest.get(word..).unwrap_or_default();
    }
    rest
}

/// The number at the start of a column. A column without one is infinite.
fn column_number(line: &[u8], number: i32) -> f64 {
    let text = column(line, number);
    let valid = match std::str::from_utf8(text) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(text.get(..error.valid_up_to()).unwrap_or_default())
            .unwrap_or_default(),
    };
    let (value, rest) = read_number(valid);
    if rest.len() == valid.len() {
        f64::INFINITY
    } else {
        value
    }
}

struct Records<'a> {
    name: &'a str,
    settings: Settings,
    transformation: Transformation,
    output: &'a mut dyn Write,
    errors: &'a mut dyn Write,
    is_standard_output: bool,
}

impl Records<'_> {
    /// Reads all records of one input. `shown` is its name in messages.
    fn read(&mut self, input: &mut dyn BufRead, shown: &str) -> io::Result<()> {
        let mut number = 0_usize;
        while let Some(mut line) = read_chunk(input, LINE_SIZE)? {
            // Upstream leaves out a last line without a newline.
            if !line.ends_with(b"\n") && line.len() + 1 < LINE_SIZE {
                break;
            }
            if let Some(end) = line.iter().position(|&byte| byte == 0) {
                line.truncate(end);
            }
            let mut record = line.as_slice();
            if number == 0 {
                record = record.strip_prefix(b"\xef\xbb\xbf").unwrap_or(record);
            }
            self.record(record, number, shown)?;
            number += 1;
        }
        Ok(())
    }

    fn record(&mut self, line: &[u8], number: usize, shown: &str) -> io::Result<()> {
        let settings = &mut self.settings;
        let columns = settings.columns;
        let point = Coord {
            x: column_number(line, columns[0]),
            y: column_number(line, columns[1]),
            z: settings
                .fixed_z
                .unwrap_or_else(|| column_number(line, columns[2])),
            t: settings
                .fixed_t
                .unwrap_or_else(|| column_number(line, columns[3])),
        };
        if settings.skipped_lines > 0 {
            settings.skipped_lines -= 1;
            return Ok(());
        }
        // Blank lines and comments are copied.
        if matches!(column(line, 1).first(), None | Some(b'#')) {
            return self.output.write_all(line);
        }
        if point.x == f64::INFINITY {
            write!(self.output, "# Record {number} UNREADABLE: ")?;
            self.output.write_all(line)?;
            writeln!(self.output)?;
            return writeln!(
                self.errors,
                "{}: Could not parse file '{shown}' line {}",
                self.name,
                number + 1
            );
        }
        let [input, output] = self.transformation.units();
        let mut point = point;
        if input == IoUnits::Radians {
            point.x = to_radians(point.x);
            point.y = to_radians(point.y);
        }
        // The range of the angles is checked before anything else.
        let is_out_of_range = !self.transformation.is_inverse
            && input == IoUnits::Radians
            && messages::log_range(
                self.errors,
                self.transformation.operation.name(),
                point.x,
                point.y,
            )?;
        let transformed = if is_out_of_range {
            Err(error_text(2049))
        } else {
            self.transformation.apply(point)
        };
        let mut result = match transformed {
            Ok(result) => result,
            Err(problem) => {
                write!(self.output, "# Record {number} TRANSFORMATION ERROR: ")?;
                self.output.write_all(line)?;
                return writeln!(self.output, " ({problem})");
            }
        };

        let settings = &self.settings;
        let last = if settings.has_columns {
            settings.columns.iter().copied().max().unwrap_or(0).max(0)
        } else {
            settings.fields
        };
        let comment = column(line, last.saturating_add(1));
        let comment = comment
            .get(..comment.len().saturating_sub(1))
            .unwrap_or_default();

        let (width, decimals) = if matches!(output, IoUnits::Radians | IoUnits::Degrees) {
            if output == IoUnits::Radians {
                result.x = to_degrees(result.x);
                result.y = to_degrees(result.y);
            }
            (14, settings.angle_decimals)
        } else {
            (13, settings.distance_decimals)
        };
        write!(
            self.output,
            "{:>width$}  {:>width$}  {:>12}  {:>12}",
            fixed(result.x, decimals),
            fixed(result.y, decimals),
            fixed(result.z, settings.distance_decimals),
            fixed(result.t, 4),
        )?;
        if !comment.is_empty() {
            self.output.write_all(b" ")?;
            self.output.write_all(comment)?;
        }
        writeln!(self.output)?;
        if self.is_standard_output {
            self.output.flush()?;
        }
        Ok(())
    }
}
