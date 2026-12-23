// Upstream: PROJ/src/apps/cs2cs.cpp

//! The command line of `cs2cs`.

use projrs::AreaOfInterest;
use projrs::projrs_core::number_format::parse_number;
use projrs::projrs_core::sexagesimal::AngleFormat;

use crate::Streams;
use crate::input::atoi;
use crate::listings;
use crate::messages::{Reporter, Stop};

/// What the command line says.
pub(super) struct CommandLine {
    pub(super) source: String,
    pub(super) target: String,
    pub(super) files: Vec<String>,
    pub(super) reverses_input: bool,
    pub(super) reverses_output: bool,
    pub(super) echoes: bool,
    pub(super) tag: u8,
    pub(super) is_inverse: bool,
    pub(super) monitor: bool,
    /// The number format of `-f` or `-d`.
    pub(super) format: Option<String>,
    pub(super) error_text: String,
    pub(super) angles: AngleFormat,
    /// The level of `-d`.
    pub(super) log_level: Option<i32>,
    pub(super) area: Option<String>,
    pub(super) bbox: Option<AreaOfInterest>,
    pub(super) authority: Option<String>,
    pub(super) accuracy: Option<f64>,
    pub(super) allows_ballpark: bool,
    pub(super) only_best: Option<bool>,
    pub(super) promotes_to_3d: bool,
    pub(super) source_epoch: Option<String>,
    pub(super) target_epoch: Option<String>,
}

/// A number of an option, as `c_locale_stod` reads it.
pub(super) fn number(text: &str) -> Option<f64> {
    parse_number(text)
}

/// Reads the options.
pub(super) fn read_command_line(
    reporter: &Reporter,
    arguments: &[String],
    streams: &mut Streams<'_>,
) -> Result<CommandLine, Stop> {
    let mut line = CommandLine {
        source: String::new(),
        target: String::new(),
        files: Vec::new(),
        reverses_input: false,
        reverses_output: false,
        echoes: false,
        tag: b'#',
        is_inverse: reporter.program.starts_with("inv"),
        monitor: false,
        format: None,
        error_text: "*\t*".to_owned(),
        angles: AngleFormat::default(),
        log_level: None,
        area: None,
        bbox: None,
        authority: None,
        accuracy: None,
        allows_ballpark: true,
        only_best: None,
        promotes_to_3d: false,
        source_epoch: None,
        target_epoch: None,
    };
    // With a `+` anywhere, the CRSs are lists of parameters around `+to`.
    let is_parameter_style = arguments.iter().any(|argument| argument.starts_with('+'));
    let mut has_to = false;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        let mut value = |streams: &mut Streams<'_>| {
            arguments.next().ok_or_else(|| {
                let text = format!("missing argument for {argument}");
                reporter.fail(streams, 1, &text)
            })
        };
        match argument.as_str() {
            "--area" => line.area = Some(value(streams)?.clone()).filter(|a| !a.is_empty()),
            "--bbox" => line.bbox = Some(bbox(value(streams)?, streams)?),
            "--accuracy" => {
                let Some(accuracy) = number(value(streams)?) else {
                    writeln!(
                        streams.errors,
                        "Invalid value for option --accuracy: non double value"
                    )?;
                    return Err(Stop::Exit(1));
                };
                line.accuracy = Some(accuracy);
            }
            "--authority" => line.authority = Some(value(streams)?.clone()),
            "--no-ballpark" => line.allows_ballpark = false,
            "--only-best" | "--only-best=yes" => line.only_best = Some(true),
            "--only-best=no" => line.only_best = Some(false),
            "--3d" => line.promotes_to_3d = true,
            "--s_epoch" => {
                line.source_epoch = Some(value(streams)?.clone()).filter(|e| !e.is_empty());
            }
            "--t_epoch" => {
                line.target_epoch = Some(value(streams)?.clone()).filter(|e| !e.is_empty());
            }
            _ if argument.starts_with('-') => {
                read_letters(reporter, argument, &mut arguments, &mut line, streams)?;
            }
            _ if !is_parameter_style => {
                if line.source.is_empty() {
                    line.source.clone_from(argument);
                } else if line.target.is_empty() {
                    line.target.clone_from(argument);
                } else {
                    line.files.push(argument.clone());
                }
            }
            "+to" => has_to = true,
            _ if argument.starts_with('+') => {
                let side = if has_to {
                    &mut line.target
                } else {
                    &mut line.source
                };
                if !side.is_empty() {
                    side.push(' ');
                }
                side.push_str(argument);
            }
            _ if !has_to => line.source.clone_from(argument),
            _ if line.target.is_empty() => line.target.clone_from(argument),
            _ => line.files.push(argument.clone()),
        }
    }
    Ok(line)
}

/// Options of one letter. Several can stand together.
fn read_letters<'a>(
    reporter: &Reporter,
    argument: &str,
    arguments: &mut impl Iterator<Item = &'a String>,
    line: &mut CommandLine,
    streams: &mut Streams<'_>,
) -> Result<(), Stop> {
    let letters = argument.strip_prefix('-').unwrap_or_default();
    if letters.is_empty() || letters.ends_with('-') {
        line.files.push("-".to_owned());
    }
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
            'v' => line.monitor = true,
            'I' => line.is_inverse = true,
            'E' => line.echoes = true,
            't' => match rest.bytes().next() {
                Some(tag) => {
                    line.tag = tag;
                    is_value = true;
                }
                None => return Err(reporter.fail(streams, 1, "missing -t col. 1 tag")),
            },
            'l' => {
                list(reporter, rest, streams)?;
                return Err(Stop::Exit(0));
            }
            'e' => line.error_text.clone_from(value(streams)?),
            'W' | 'w' => {
                let mut following = rest.bytes();
                let digit = following.next().filter(|byte| (b'0'..=b'8').contains(byte));
                let digit = digit.filter(|_| !following.next().is_some_and(|b| b.is_ascii_digit()));
                let format = digit.and_then(|d| AngleFormat::new(d - b'0', letter == 'W'));
                let Some(format) = format else {
                    let text = "-W argument missing or not in range [0,8]";
                    return Err(reporter.fail(streams, 1, text));
                };
                line.angles = format;
                is_value = true;
            }
            'f' => line.format = Some(value(streams)?.clone()),
            'r' => line.reverses_input = true,
            's' => line.reverses_output = true,
            'D' => line.log_level = Some(atoi(value(streams)?)),
            'd' => {
                let decimals = atoi(value(streams)?);
                // Upstream's buffer holds 15 characters.
                let mut format = format!("%.{decimals}f");
                format.truncate(15);
                line.format = Some(format);
                break;
            }
            other => {
                let text = format!("invalid option: -{other}");
                return Err(reporter.fail(streams, 1, &text));
            }
        }
    }
    Ok(())
}

/// `-l`, and what follows it.
fn list(reporter: &Reporter, what: &str, streams: &mut Streams<'_>) -> Result<(), Stop> {
    match what.bytes().next() {
        None | Some(b'p' | b'P') => {
            listings::write_operations(streams.output, what.starts_with('P'), &[])?;
        }
        Some(b'=') => {
            listings::write_operation(streams.output, what.get(1..).unwrap_or_default())?;
        }
        Some(b'e') => listings::write_ellipsoids(streams.output)?,
        Some(b'u') => listings::write_units(streams.output, &super::context())?,
        Some(b'm') => listings::write_prime_meridians(streams.output, streams.errors)?,
        Some(_) => {
            let letter = what.chars().next().unwrap_or_default();
            let text = format!("invalid list option: l{letter}");
            return Err(reporter.fail(streams, 1, &text));
        }
    }
    Ok(())
}

/// `--bbox west,south,east,north`.
fn bbox(text: &str, streams: &mut Streams<'_>) -> Result<AreaOfInterest, Stop> {
    let parts: Vec<_> = text.split(',').collect();
    let [west, south, east, north] = parts.as_slice() else {
        writeln!(
            streams.errors,
            "Incorrect number of values for option --bbox: {text}"
        )?;
        return Err(Stop::Exit(1));
    };
    let values = [west, south, east, north].map(|part| number(part));
    let [Some(west), Some(south), Some(east), Some(north)] = values else {
        writeln!(
            streams.errors,
            "Invalid value for option --bbox: {text}, non double value"
        )?;
        return Err(Stop::Exit(1));
    };
    // Latitudes and longitudes may be swapped.
    let margin = 10.0;
    let is_narrow = west.abs() <= 90.0 && east.abs() <= 90.0;
    if south < -90.0 - margin && is_narrow {
        writeln!(
            streams.errors,
            "Warning: suspicious south latitude: {south}"
        )?;
    }
    if north > 90.0 + margin && is_narrow {
        writeln!(
            streams.errors,
            "Warning: suspicious north latitude: {north}"
        )?;
    }
    match AreaOfInterest::new(west, south, east, north) {
        Ok(area) => Ok(area),
        Err(error) => {
            writeln!(
                streams.errors,
                "Invalid value for option --bbox: {text}, {error}"
            )?;
            Err(Stop::Exit(1))
        }
    }
}
