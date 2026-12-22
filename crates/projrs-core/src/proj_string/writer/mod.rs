// Upstream: PROJ/src/iso19111/io.cpp

//! Writes objects as PROJ strings.
//!
//! [`ProjStringWriter`] is the formatter: steps are added to it, and
//! [`ProjStringWriter::finish`] returns the text with all simplifications
//! applied. [`ProjStringExport::to_proj_string`] writes one object.

mod conversion;
mod crs;
mod datum;
mod extension;
mod formatter;
mod generic;
mod helmert;
mod linked;
mod mapped;
mod operation;
mod shift;
mod shorten;
mod simplify;
mod units;

pub(crate) use extension::wkt1_extension;
pub use formatter::ProjStringWriter;
pub(crate) use formatter::WriterStep;

use crate::CoreError;

/// The PROJ string form to write.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum ProjConvention {
    /// The form of PROJ 4, with `+datum` and `+nadgrids`.
    Proj4,
    /// The form of PROJ 5 and later, the default.
    #[default]
    Proj5,
}

/// How objects are written as PROJ strings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjStringOptions {
    pub(crate) convention: ProjConvention,
    pub(crate) approx_tmerc: bool,
    pub(crate) multi_line: bool,
    pub(crate) indentation: usize,
    pub(crate) line_length: usize,
}

impl ProjStringOptions {
    /// The usual options: the form of PROJ 5, one line, at most 80 columns.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            convention: ProjConvention::Proj5,
            approx_tmerc: false,
            multi_line: false,
            indentation: 2,
            line_length: 80,
        }
    }

    /// Sets whether the text uses the form of PROJ 4 or PROJ 5.
    #[must_use]
    pub const fn with_convention(mut self, convention: ProjConvention) -> Self {
        self.convention = convention;
        self
    }

    /// Sets whether transverse Mercator uses the approximate form.
    #[must_use]
    pub const fn with_approx_tmerc(mut self, approx_tmerc: bool) -> Self {
        self.approx_tmerc = approx_tmerc;
        self
    }

    /// Sets whether each step starts on its own line.
    #[must_use]
    pub const fn with_multi_line(mut self, multi_line: bool) -> Self {
        self.multi_line = multi_line;
        self
    }

    /// Sets the number of spaces for each level. The default is 2.
    #[must_use]
    pub const fn with_indentation(mut self, indentation: usize) -> Self {
        self.indentation = indentation;
        self
    }

    /// Sets the longest line when the text has several lines. 0 leaves the
    /// length alone. The default is 80.
    #[must_use]
    pub const fn with_line_length(mut self, line_length: usize) -> Self {
        self.line_length = line_length;
        self
    }
}

impl Default for ProjStringOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Objects that can be written as a PROJ string.
pub trait ProjStringExport {
    /// Adds the object to a text.
    #[doc(hidden)]
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError>;

    /// Writes the object as a PROJ string.
    ///
    /// # Errors
    /// Returns [`CoreError::CannotExport`] if no PROJ string holds the object.
    fn to_proj_string(&self, options: &ProjStringOptions) -> Result<String, CoreError> {
        let mut writer = ProjStringWriter::new(options);
        self.write_proj_string(&mut writer)?;
        Ok(writer.finish())
    }
}
