// Upstream: PROJ/src/apps/emess.cpp
// Upstream: PROJ/src/strerrno.cpp
// Upstream: PROJ/src/release.cpp

//! The messages that the programs write, and how a program ends early.

use std::io::{self, Write};

use projrs::projrs_ops::OperationError;

use crate::Streams;

pub(crate) use crate::RELEASE;

/// Why a program stops before its end.
#[derive(Debug)]
pub(crate) enum Stop {
    /// The program ends with this exit code. Its message is written.
    Exit(u8),
    /// A stream failed.
    Io(io::Error),
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The exit code of a program whose work gave `result`.
pub(crate) fn finish(result: Result<u8, Stop>) -> io::Result<u8> {
    match result {
        Ok(code) | Err(Stop::Exit(code)) => Ok(code),
        Err(Stop::Io(error)) => Err(error),
    }
}

/// What `emess` puts in front of a message: the program, and the place in its
/// input.
#[derive(Debug)]
pub(crate) struct Reporter {
    pub(crate) program: String,
    /// The file that is read, if any.
    pub(crate) file: Option<String>,
    /// The number of the line, or 0.
    pub(crate) line: u64,
}

impl Reporter {
    pub(crate) fn new(program: &str) -> Self {
        Self {
            program: program.to_owned(),
            file: None,
            line: 0,
        }
    }

    fn write(
        &self,
        errors: &mut dyn Write,
        system: Option<&io::Error>,
        text: &str,
    ) -> io::Result<()> {
        // For tests, upstream can leave out its name.
        let is_hidden = std::env::var_os("PROJ_DISPLAY_PROGRAM_NAME").is_some_and(|v| v == "NO");
        if !is_hidden {
            write!(errors, "{RELEASE}\n<{}>: ", self.program)?;
        }
        match &self.file {
            Some(file) if self.line > 0 => {
                writeln!(errors, "while processing file: {file}, line {}", self.line)?
            }
            Some(file) => writeln!(errors, "while processing file: {file}")?,
            None => writeln!(errors)?,
        }
        if let Some(error) = system {
            let (number, message) = system_message(error);
            writeln!(errors, "Sys errno: {number}: {message}")?;
        }
        errors.write_all(text.as_bytes())
    }

    /// Writes a message about something that does not end the program.
    pub(crate) fn warn(&self, streams: &mut Streams<'_>, text: &str) -> io::Result<()> {
        self.write(streams.errors, None, text)?;
        writeln!(streams.errors)
    }

    /// Writes a message about a failed call of the system.
    pub(crate) fn warn_system(
        &self,
        streams: &mut Streams<'_>,
        error: &io::Error,
        text: &str,
    ) -> io::Result<()> {
        self.write(streams.errors, Some(error), text)?;
        writeln!(streams.errors)
    }

    /// Writes a message, and returns how the program ends with it.
    pub(crate) fn fail(&self, streams: &mut Streams<'_>, code: u8, text: &str) -> Stop {
        let written = self
            .write(streams.errors, None, text)
            .and_then(|()| writeln!(streams.errors, "\nprogram abnormally terminated"));
        match written {
            Ok(()) => Stop::Exit(code),
            Err(error) => Stop::Io(error),
        }
    }
}

/// Writes upstream's warning about the old variable `PROJ_LIB`.
pub(crate) fn warn_about_proj_lib(errors: &mut dyn Write) -> io::Result<()> {
    if std::env::var_os("PROJ_LIB").is_some() && std::env::var_os("PROJ_DATA").is_none() {
        writeln!(
            errors,
            "DeprecationWarning: PROJ_LIB environment variable is deprecated, and will be \
             removed in a future release. You are encouraged to set PROJ_DATA instead."
        )?;
    }
    Ok(())
}

/// The text of an error number (`proj_errno_string`). 0 has none, and C prints
/// `(null)` for it.
pub(crate) fn error_text(code: i32) -> String {
    let text = match code {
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
        _ if code > 0 && code & 1024 != 0 => {
            "Unspecified error related to coordinate operation initialization"
        }
        _ if code > 0 && code & 2048 != 0 => {
            "Unspecified error related to coordinate transformation"
        }
        _ => return format!("Unknown error (code {code})"),
    };
    text.to_owned()
}

/// Writes what the library of upstream logs if an operation cannot be created.
/// The description after the number is that of this library.
pub(crate) fn log_operation_error(
    errors: &mut dyn Write,
    error: &OperationError,
) -> io::Result<()> {
    let code = error.upstream_code();
    writeln!(
        errors,
        "proj_create: Error {code} ({}): {error}",
        error_text(code)
    )
}

/// Writes what the library of upstream logs for an angle that is out of range,
/// and returns whether it is.
pub(crate) fn log_range(
    errors: &mut dyn Write,
    operation: &str,
    lam: f64,
    phi: f64,
) -> io::Result<bool> {
    if lam == f64::INFINITY || phi == f64::INFINITY {
        return Ok(false);
    }
    let coordinate = if phi.abs() - std::f64::consts::FRAC_PI_2 > 1e-12 {
        "latitude"
    } else if lam.abs() > 10.0 {
        "longitude"
    } else {
        return Ok(false);
    };
    writeln!(errors, "{operation}: Invalid {coordinate}")?;
    Ok(true)
}

/// As [`log_operation_error`], for a text that is read.
pub(crate) fn log_create_error(errors: &mut dyn Write, error: &projrs::Error) -> io::Result<()> {
    match error {
        projrs::Error::Operation(error) => log_operation_error(errors, error),
        projrs::Error::UserInput(_) | projrs::Error::Parse(_) => {
            writeln!(errors, "proj_create: unrecognized format / unknown name")
        }
        error => writeln!(errors, "proj_create: {error}"),
    }
}

/// The error number of upstream for an error of the facade.
pub(crate) fn error_code(error: &projrs::Error) -> i32 {
    match error {
        projrs::Error::Operation(error) => error.upstream_code(),
        projrs::Error::Transform(error) => error.upstream_code(),
        projrs::Error::Grid(error) => error.upstream_code(),
        projrs::Error::UserInput(_) | projrs::Error::Parse(_) => 1025,
        _ => 0,
    }
}

/// The number and the text of the C library for an error of the system. Windows has
/// other ones for its own calls, so the common errors are named here.
fn system_message(error: &io::Error) -> (i32, String) {
    match error.kind() {
        io::ErrorKind::NotFound => (2, "No such file or directory".to_owned()),
        io::ErrorKind::PermissionDenied if cfg!(windows) => (13, "Permission denied".to_owned()),
        _ => {
            let message = error.to_string();
            let message = message.split(" (os error").next().unwrap_or_default();
            (error.raw_os_error().unwrap_or(0), message.to_owned())
        }
    }
}
