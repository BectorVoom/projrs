//! Errors from reading text formats.

use std::fmt;

use thiserror::Error;

/// The text format that failed to parse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextFormat {
    /// Well-known text (WKT).
    Wkt,
    /// A PROJ string.
    ProjString,
}

impl fmt::Display for TextFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Wkt => "WKT",
            Self::ProjString => "PROJ string",
        })
    }
}

/// Why a text format could not be read.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// More than 16 levels of nodes were nested.
    #[error("too many nesting levels")]
    TooManyNestingLevels,
    /// The input ended before any node started.
    #[error("whitespace only string")]
    WhitespaceOnly,
    /// A node was not followed by `[` or `(`.
    #[error("missing [")]
    MissingOpenBracket,
    /// A child node was not followed by `,` or a closing bracket.
    #[error("missing , or ]")]
    MissingCommaOrClose,
    /// A node with children had no closing bracket.
    #[error("missing ]")]
    MissingCloseBracket,
    /// A pipeline was started inside another pipeline.
    #[error("nested pipeline not supported")]
    NestedPipeline,
    /// `step` appeared before `proj=pipeline`.
    #[error("+step found outside pipeline")]
    StepOutsidePipeline,
}

/// A failure to read WKT or a PROJ string.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("{format} parse error at byte {position}: {kind}")]
pub struct ParseError {
    format: TextFormat,
    position: usize,
    kind: ParseErrorKind,
}

impl ParseError {
    /// Creates an error for `format` at byte `position` with `kind`.
    #[must_use]
    pub const fn new(format: TextFormat, position: usize, kind: ParseErrorKind) -> Self {
        Self {
            format,
            position,
            kind,
        }
    }

    /// Creates an error from reading WKT.
    pub(crate) const fn wkt(position: usize, kind: ParseErrorKind) -> Self {
        Self::new(TextFormat::Wkt, position, kind)
    }

    /// Creates an error from reading a PROJ string.
    pub(crate) const fn proj_string(position: usize, kind: ParseErrorKind) -> Self {
        Self::new(TextFormat::ProjString, position, kind)
    }

    /// The format that failed to parse.
    #[must_use]
    pub const fn format(&self) -> TextFormat {
        self.format
    }

    /// The byte position where reading stopped.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// What went wrong.
    #[must_use]
    pub const fn kind(&self) -> ParseErrorKind {
        self.kind
    }
}
