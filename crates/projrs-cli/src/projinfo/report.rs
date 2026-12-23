// Upstream: PROJ/src/apps/projinfo_lib.cpp

//! Where the texts of `projinfo` go.

use std::fmt;
use std::io::Write;

use crate::Streams;

/// Why the program ends before its end.
pub(super) enum Done {
    /// The message is written, and the exit code is 1.
    Failed,
    /// A stream failed.
    Stream(std::io::Error),
}

impl From<std::io::Error> for Done {
    fn from(error: std::io::Error) -> Self {
        Self::Stream(error)
    }
}

/// The streams of the program. A message on standard error comes after what
/// was written before it, as with `std::cerr`, which flushes `std::cout`.
pub(super) struct Report<'a, 'b> {
    streams: &'a mut Streams<'b>,
}

impl<'a, 'b> Report<'a, 'b> {
    pub(super) const fn new(streams: &'a mut Streams<'b>) -> Self {
        Self { streams }
    }

    /// Standard output.
    pub(super) fn out(&mut self) -> &mut dyn Write {
        &mut *self.streams.output
    }

    /// Writes one line to standard error.
    pub(super) fn warn(&mut self, message: fmt::Arguments<'_>) -> std::io::Result<()> {
        self.streams.output.flush()?;
        writeln!(self.streams.errors, "{message}")
    }

    /// Writes a text to standard error as it is.
    pub(super) fn warn_text(&mut self, text: &str) -> std::io::Result<()> {
        self.streams.output.flush()?;
        write!(self.streams.errors, "{text}")
    }

    /// Writes one line to standard error, and ends with exit code 1.
    pub(super) fn fail<T>(&mut self, message: &str) -> Result<T, Done> {
        self.warn(format_args!("{message}"))?;
        Err(Done::Failed)
    }
}
