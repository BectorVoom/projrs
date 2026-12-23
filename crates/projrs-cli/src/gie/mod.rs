// Upstream: PROJ/src/apps/gie.cpp

//! The program `gie`, the "Geospatial Integrity Investigation Environment". It runs
//! files with operations, points, and expected results.
//!
//! Three things differ from upstream: `-o` creates its file (upstream opens it for
//! reading, so nothing can be written), a strict section does not change how the next
//! file is read, and the exit code is at most 255, so that 256 failures are not 0.

pub mod compare;
pub mod reader;
mod runner;

use std::io::Write;

use crate::Streams;
use crate::options::{Options, Syntax};
use reader::ERROR_NAMES;
use runner::Runner;

const SYNTAX: Syntax = Syntax {
    flags: "hlvq",
    keys: "o",
    long_flags: &["v=verbose", "q=quiet", "h=help", "l=list", "version"],
    long_keys: &["o=output"],
};

const BORDER: &str =
    "-------------------------------------------------------------------------------";

const USAGE: &str = "\
--------------------------------------------------------------------------------
Usage: {name} [-options]... infile...
--------------------------------------------------------------------------------
Options:
--------------------------------------------------------------------------------
    -h                Help: print this usage information
    -o /path/to/file  Specify output file name
    -v                Verbose: Provide non-essential informational output.
                      Repeat -v for more verbosity (e.g. -vv)
    -q                Quiet: Opposite of verbose. In quiet mode not even errors
                      are reported. Only interaction is through the return code
                      (0 on success, non-zero indicates number of FAILED tests)
    -l                List the PROJ internal system error codes
--------------------------------------------------------------------------------
Long Options:
--------------------------------------------------------------------------------
    --output          Alias for -o
    --verbose         Alias for -v
    --help            Alias for -h
    --list            Alias for -l
    --version         Print version number
--------------------------------------------------------------------------------
Examples:
--------------------------------------------------------------------------------
1. Run all tests in file \"corner-cases.gie\", providing much extra information
       gie -vvvv corner-cases.gie
2. Run all tests in files \"foo\" and \"bar\", providing info on failures only
       gie foo bar
--------------------------------------------------------------------------------
";

/// The text of an error code.
///
/// Upstream: `proj_errno_string`.
fn error_text(code: i32) -> String {
    let text = match code {
        // Upstream prints the null pointer of "no error".
        0 => "(null)",
        1025 => "Invalid PROJ string syntax",
        1026 => "Missing argument",
        1027 => "Invalid value for an argument",
        1028 => "Mutually exclusive arguments",
        1029 => "File not found or invalid",
        2049 => "Invalid coordinate",
        2050 => "Point outside of projection domain",
        2051 => "No operation matching criteria found for coordinate",
        2052 => "Coordinate to transform falls outside grid",
        2053 => "Coordinate to transform falls into a grid cell that evaluates to nodata",
        2054 => "Iterative method fails to converge on coordinate to transform",
        2055 => "Coordinate to transform lacks time",
        4097 => "API misuse",
        4098 => "No inverse operation",
        4099 => "Network error when accessing a remote resource",
        code if code > 0 && code & 1024 != 0 => {
            "Unspecified error related to coordinate operation initialization"
        }
        code if code > 0 && code & 2048 != 0 => {
            "Unspecified error related to coordinate transformation"
        }
        code => return format!("Unknown error (code {code})"),
    };
    text.to_owned()
}

/// The name of an error code in a `.gie` file.
fn error_name(code: i32) -> &'static str {
    let known = ERROR_NAMES.iter().find(|(_, known)| *known == code);
    known.map_or("unknown", |(name, _)| name)
}

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(name: &str, arguments: &[String], streams: &mut Streams<'_>) -> std::io::Result<u8> {
    let options = match Options::parse(&SYNTAX, arguments) {
        Ok(options) => options,
        Err(problem) => {
            writeln!(streams.errors, "{problem}")?;
            return Ok(1);
        }
    };
    if options.count("h") > 0 || arguments.is_empty() {
        write!(streams.output, "{}", USAGE.replace("{name}", name))?;
        return Ok(0);
    }
    if options.count("version") > 0 {
        writeln!(streams.output, "{name}: {}", crate::RELEASE)?;
        return Ok(0);
    }
    let verbosity = if options.count("q") > 0 {
        -1
    } else {
        i32::try_from(options.count("v")).unwrap_or(0) + 1
    };
    let mut file;
    let output: &mut dyn Write = match options.value("o") {
        None => &mut *streams.output,
        Some(path) => {
            let Ok(created) = std::fs::File::create(path) else {
                writeln!(streams.errors, "{name}: Cannot open '{path}' for output")?;
                return Ok(1);
            };
            file = std::io::BufWriter::new(created);
            &mut file
        }
    };
    if options.count("l") > 0 {
        for (name, code) in ERROR_NAMES {
            writeln!(output, "{name:>25}  ({code:02}):  {}", error_text(*code))?;
        }
        output.flush()?;
        return Ok(0);
    }
    if options.files.is_empty() {
        if verbosity == -1 {
            return Ok(255);
        }
        writeln!(output, "Nothing to do")?;
        output.flush()?;
        return Ok(0);
    }
    let mut texts = Vec::new();
    for path in &options.files {
        let Ok(content) = std::fs::read(path) else {
            let problem = format!("Cannot open specified input file '{path}' - bye!");
            writeln!(streams.errors, "{BORDER}\n{problem}")?;
            return Ok(1);
        };
        texts.push(String::from_utf8_lossy(&content).into_owned());
    }
    let mut runner = Runner::new(verbosity, output, &mut *streams.errors);
    for (path, text) in options.files.iter().zip(&texts) {
        runner.run_file(path, text)?;
    }
    let failed = runner.finish(options.files.len())?;
    Ok(u8::try_from(failed).unwrap_or(u8::MAX))
}
