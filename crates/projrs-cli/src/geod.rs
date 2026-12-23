// Upstream: PROJ/src/apps/geod.cpp
// Upstream: PROJ/src/apps/geod_set.cpp
// Upstream: PROJ/src/apps/geod_interface.cpp

//! The programs `geod` and `invgeod`: geodesics on an ellipsoid.

use std::fs::File;
use std::io::{self, BufRead, BufReader};

use projrs::projrs_core::geodesic::{Caps, Geodesic, GeodesicLine};
use projrs::projrs_core::sexagesimal::AngleFormat;
use projrs::projrs_core::{RAD_TO_DEG, normalize_longitude};
use projrs::projrs_ops::{Parameters, read_ellipsoid};
use projrs::{Context, DEG_TO_RAD};

use crate::Streams;
use crate::input::{atof, atoi, dmstor, read_line, strtod};
use crate::listings;
use crate::messages::{self, RELEASE, Reporter, Stop};
use crate::number_output::write_formatted;

/// The size of upstream's line buffer.
const LINE_SIZE: usize = 200;
/// The number of `+` parameters that upstream keeps.
const MAX_PARAMETERS: usize = 50;

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> io::Result<u8> {
    messages::finish(run(name, arguments, streams))
}

/// What the command line says.
struct Options {
    /// Write all values of a geodesic.
    is_full: bool,
    /// The first byte of a comment line.
    tag: u8,
    positive_azimuths: bool,
    is_inverse: bool,
    /// The format of angles in decimal degrees.
    angle_format: Option<String>,
    /// The format of distances.
    distance_format: String,
    angles: AngleFormat,
}

/// The two points, the azimuths, and the distance between them, as upstream
/// keeps them: angles in radians.
#[derive(Clone, Copy, Debug, Default)]
struct Line {
    phi1: f64,
    lam1: f64,
    phi2: f64,
    lam2: f64,
    azimuth: f64,
    back_azimuth: f64,
    distance: f64,
}

impl Line {
    /// The geodesic that starts at the first point with the azimuth.
    fn start(&self, geodesic: &Geodesic) -> GeodesicLine {
        GeodesicLine::new(
            geodesic,
            self.phi1 / DEG_TO_RAD,
            self.lam1 / DEG_TO_RAD,
            self.azimuth / DEG_TO_RAD,
            Caps::ALL,
        )
    }

    /// The second point, at the distance along the geodesic (`geod_for`).
    fn go(&mut self, start: &GeodesicLine) {
        let Some(end) = start.position(self.distance) else {
            return;
        };
        let mut azimuth = end.azimuth;
        // The back azimuth.
        azimuth += if azimuth >= 0.0 { -180.0 } else { 180.0 };
        self.phi2 = end.latitude * DEG_TO_RAD;
        self.lam2 = end.longitude * DEG_TO_RAD;
        self.back_azimuth = azimuth * DEG_TO_RAD;
    }

    /// The azimuths and the distance between the points (`geod_inv`).
    fn join(&mut self, geodesic: &Geodesic) {
        let result = geodesic.inverse(
            self.phi1 / DEG_TO_RAD,
            self.lam1 / DEG_TO_RAD,
            self.phi2 / DEG_TO_RAD,
            self.lam2 / DEG_TO_RAD,
        );
        let azimuth = result.azimuth2;
        // The back azimuth.
        let back = (azimuth + 180.0_f64.copysign(-azimuth)).copysign(-azimuth);
        self.azimuth = result.azimuth1 * DEG_TO_RAD;
        self.back_azimuth = back * DEG_TO_RAD;
        self.distance = result.distance;
    }
}

/// What the `+` parameters ask for.
struct Task {
    geodesic: Geodesic,
    /// Metres in one unit of the distances.
    to_meter: f64,
    line: Line,
    /// Points on an arc, or intermediate points of a line.
    arc: Option<Sequence>,
}

enum Sequence {
    /// Azimuths in steps.
    Arc { count: i32, step: f64 },
    /// The number of intervals of the line.
    Line { count: i32 },
}

fn run(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> Result<u8, Stop> {
    messages::warn_about_proj_lib(streams.errors)?;
    let mut reporter = Reporter::new(name);
    if arguments.is_empty() {
        writeln!(
            streams.errors,
            "{RELEASE}\nusage: {name} [-afFIlptwW [args]] [+opt[=arg] ...] [file ...]"
        )?;
        return Ok(0);
    }
    let mut options = Options {
        is_full: false,
        tag: b'#',
        positive_azimuths: false,
        is_inverse: name.starts_with("inv") || name.starts_with("lt-inv"),
        angle_format: None,
        distance_format: "%.3f".to_owned(),
        angles: AngleFormat::default(),
    };
    let mut parameters: Vec<&str> = Vec::new();
    let mut files: Vec<&str> = Vec::new();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if let Some(letters) = argument.strip_prefix('-') {
            if letters.is_empty() || letters.ends_with('-') {
                files.push("-");
            }
            read_letters(&reporter, letters, &mut arguments, &mut options, streams)?;
        } else if let Some(parameter) = argument.strip_prefix('+') {
            if parameters.len() >= MAX_PARAMETERS {
                return Err(reporter.fail(streams, 1, "overflowed + argument table"));
            }
            parameters.push(parameter);
        } else {
            files.push(argument);
        }
    }

    let mut task = read_task(&reporter, &parameters, streams)?;
    if task.arc.is_some() && !files.is_empty() {
        let text = "files specified for arc/geodesic mode";
        return Err(reporter.fail(streams, 1, text));
    }
    if let Some(sequence) = &task.arc {
        write_sequence(&options, &mut task.line, &task.geodesic, sequence, streams)?;
        return Ok(0);
    }
    if files.is_empty() {
        files.push("-");
    }
    for path in files {
        reporter.line = 0;
        if path.starts_with('-') {
            reporter.file = Some("<stdin>".to_owned());
            process(&options, &mut reporter, &mut task, None, streams)?;
        } else {
            match File::open(path) {
                Ok(file) => {
                    reporter.file = Some(path.to_owned());
                    let mut file = BufReader::new(file);
                    process(&options, &mut reporter, &mut task, Some(&mut file), streams)?;
                }
                Err(error) => {
                    let text = format!("input file: {path}");
                    reporter.warn_system(streams, &error, &text)?;
                    continue;
                }
            }
        }
        reporter.file = None;
    }
    Ok(0)
}

/// Options of one letter. Several can stand together.
fn read_letters<'a>(
    reporter: &Reporter,
    letters: &str,
    arguments: &mut impl Iterator<Item = &'a String>,
    options: &mut Options,
    streams: &mut Streams<'_>,
) -> Result<(), Stop> {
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
            'a' => options.is_full = true,
            'I' => options.is_inverse = true,
            't' => match rest.bytes().next() {
                Some(tag) => {
                    options.tag = tag;
                    is_value = true;
                }
                None => return Err(reporter.fail(streams, 1, "missing -t col. 1 tag")),
            },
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
            'f' => options.angle_format = Some(value(streams)?.clone()),
            'F' => options.distance_format.clone_from(value(streams)?),
            'l' => {
                match rest.bytes().next() {
                    None | Some(b'e') => listings::write_ellipsoids(streams.output)?,
                    Some(b'u') => listings::write_units(streams.output, &Context::from_env())?,
                    Some(_) => {
                        let other = rest.chars().next().unwrap_or_default();
                        let text = format!("invalid list option: l{other}");
                        return Err(reporter.fail(streams, 1, &text));
                    }
                }
                return Err(Stop::Exit(0));
            }
            'p' => options.positive_azimuths = true,
            other => {
                let text = format!("invalid option: -{other}");
                return Err(reporter.fail(streams, 1, &text));
            }
        }
    }
    Ok(())
}

/// Upstream's `geod_set`.
fn read_task(reporter: &Reporter, words: &[&str], streams: &mut Streams<'_>) -> Result<Task, Stop> {
    if words.is_empty() {
        return Err(reporter.fail(streams, 1, "no arguments in initialization list"));
    }
    let parameters = Parameters::from_words(words.iter().copied());
    let Ok(ellipsoid) = read_ellipsoid(&parameters) else {
        return Err(reporter.fail(streams, 1, "ellipsoid setup failure"));
    };
    // The first value of a parameter counts.
    let value = |key: &str| {
        words.iter().find_map(|word| {
            let (name, value) = word.split_once('=').unwrap_or((word, ""));
            (name == key).then_some(value)
        })
    };
    let angle = |key: &str| value(key).map_or(0.0, |text| dmstor(text.as_bytes()).0);
    let number = |key: &str| value(key).map_or(0.0, atof);
    let count = |key: &str| value(key).map_or(0, atoi);

    let mut to_meter = 1.0;
    if let Some(unit) = value("units") {
        let units = listings::linear_units(&Context::from_env());
        let found = units.iter().rev().find(|(name, ..)| name == unit);
        let Some(&(_, factor, _)) = found else {
            let text = format!("{unit} unknown unit conversion id");
            return Err(reporter.fail(streams, 1, &text));
        };
        to_meter = factor;
    }
    let es = ellipsoid.eccentricity_squared();
    let flattening = es / (1.0 + (1.0 - es).sqrt());
    let geodesic = Geodesic::new(ellipsoid.semi_major(), flattening);

    let mut task = Task {
        geodesic,
        to_meter,
        line: Line::default(),
        arc: None,
    };
    if value("lat_1").is_none() {
        return Ok(task);
    }
    let line = &mut task.line;
    line.phi1 = angle("lat_1");
    line.lam1 = angle("lon_1");
    if value("lat_2").is_some() {
        line.phi2 = angle("lat_2");
        line.lam2 = angle("lon_2");
        line.join(&task.geodesic);
    } else if number("S") != 0.0 {
        line.distance = number("S");
        line.azimuth = angle("A");
        let start = line.start(&task.geodesic);
        line.go(&start);
    } else {
        return Err(reporter.fail(streams, 1, "incomplete geodesic/arc info"));
    }
    let arc_points = count("n_A");
    let interval = number("del_S").abs();
    if arc_points > 0 {
        let step = angle("del_A");
        if step == 0.0 {
            return Err(reporter.fail(streams, 1, "del azimuth == 0"));
        }
        task.arc = Some(Sequence::Arc {
            count: arc_points,
            step,
        });
    } else if interval != 0.0 {
        #[expect(clippy::cast_possible_truncation, reason = "upstream casts to int")]
        let intervals = (line.distance / interval + 0.5) as i32;
        // Without a whole interval, the input is read as usual.
        task.arc = (intervals > 0).then_some(Sequence::Line { count: intervals });
    } else {
        let intervals = count("n_S");
        if intervals <= 0 {
            return Err(reporter.fail(streams, 1, "no interval divisor selected"));
        }
        task.arc = Some(Sequence::Line { count: intervals });
    }
    Ok(task)
}

/// Writes a latitude and a longitude.
fn write_position(
    options: &Options,
    phi: f64,
    lam: f64,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    if let Some(format) = &options.angle_format {
        write_formatted(streams.output, streams.errors, format, phi * RAD_TO_DEG)?;
        streams.output.write_all(b"\t")?;
        write_formatted(streams.output, streams.errors, format, lam * RAD_TO_DEG)
    } else {
        let latitude = options.angles.format(phi, Some(('N', 'S')));
        let longitude = options.angles.format(lam, Some(('E', 'W')));
        write!(streams.output, "{latitude}\t{longitude}")
    }
}

/// Upstream's `do_arc` and `do_geod`.
fn write_sequence(
    options: &Options,
    line: &mut Line,
    geodesic: &Geodesic,
    sequence: &Sequence,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    match *sequence {
        Sequence::Arc { count, step } => {
            write_position(options, line.phi2, line.lam2, streams)?;
            writeln!(streams.output)?;
            for _ in 0..count {
                line.azimuth = normalize_longitude(line.azimuth + step);
                let start = line.start(geodesic);
                line.go(&start);
                write_position(options, line.phi2, line.lam2, streams)?;
                writeln!(streams.output)?;
            }
        }
        Sequence::Line { count } => {
            let (last_phi, last_lam) = (line.phi2, line.lam2);
            write_position(options, line.phi1, line.lam1, streams)?;
            writeln!(streams.output)?;
            let start = line.start(geodesic);
            let step = line.distance / f64::from(count);
            line.distance = step;
            for _ in 1..count {
                line.go(&start);
                write_position(options, line.phi2, line.lam2, streams)?;
                writeln!(streams.output)?;
                line.distance += step;
            }
            write_position(options, last_phi, last_lam, streams)?;
            writeln!(streams.output)?;
        }
    }
    Ok(())
}

/// Processes a file, or standard input.
fn process(
    options: &Options,
    reporter: &mut Reporter,
    task: &mut Task,
    mut file: Option<&mut dyn BufRead>,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    loop {
        reporter.line += 1;
        let line = match &mut file {
            Some(file) => read_line(*file, LINE_SIZE)?,
            None => read_line(streams.input, LINE_SIZE)?,
        };
        let Some(text) = line else {
            return Ok(());
        };
        if text.first() == Some(&options.tag) {
            streams.output.write_all(&text)?;
            continue;
        }
        let mut at = 0;
        let mut read = |as_angle: bool| {
            let rest = text.get(at..).unwrap_or_default();
            let (value, length) = if as_angle { dmstor(rest) } else { strtod(rest) };
            at += length;
            value
        };
        let geodesic = &task.geodesic;
        let points = &mut task.line;
        points.phi1 = read(true);
        points.lam1 = read(true);
        if options.is_inverse {
            points.phi2 = read(true);
            points.lam2 = read(true);
            points.join(geodesic);
        } else {
            points.azimuth = read(true);
            points.distance = read(false) * task.to_meter;
            let start = points.start(geodesic);
            points.go(&start);
        }
        // The newline was read as part of the last number.
        if at == text.len() {
            at = at.saturating_sub(1);
        }
        if options.positive_azimuths {
            if points.azimuth < 0.0 {
                points.azimuth += std::f64::consts::TAU;
            }
            if points.back_azimuth < 0.0 {
                points.back_azimuth += std::f64::consts::TAU;
            }
        }
        write_result(options, points, task.to_meter, streams)?;
        streams
            .output
            .write_all(text.get(at..).unwrap_or_default())?;
        streams.output.flush()?;
    }
}

fn write_result(
    options: &Options,
    line: &Line,
    to_meter: f64,
    streams: &mut Streams<'_>,
) -> io::Result<()> {
    let has_both = options.is_full || options.is_inverse;
    if options.is_full {
        write_position(options, line.phi1, line.lam1, streams)?;
        streams.output.write_all(b"\t")?;
        write_position(options, line.phi2, line.lam2, streams)?;
        streams.output.write_all(b"\t")?;
    }
    let write_azimuth = |azimuth: f64, streams: &mut Streams<'_>| match &options.angle_format {
        Some(format) => {
            write_formatted(streams.output, streams.errors, format, azimuth * RAD_TO_DEG)
        }
        None => write!(streams.output, "{}", options.angles.format(azimuth, None)),
    };
    if !has_both {
        write_position(options, line.phi2, line.lam2, streams)?;
        streams.output.write_all(b"\t")?;
        return write_azimuth(line.back_azimuth, streams);
    }
    write_azimuth(line.azimuth, streams)?;
    streams.output.write_all(b"\t")?;
    write_azimuth(line.back_azimuth, streams)?;
    streams.output.write_all(b"\t")?;
    write_formatted(
        streams.output,
        streams.errors,
        &options.distance_format,
        line.distance * (1.0 / to_meter),
    )
}
