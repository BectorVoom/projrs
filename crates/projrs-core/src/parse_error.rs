//! Errors from reading text formats.

use std::fmt;

use thiserror::Error;

use crate::CoreError;

/// The text format that failed to parse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextFormat {
    /// Well-known text (WKT).
    Wkt,
    /// A PROJ string.
    ProjString,
    /// PROJJSON.
    ProjJson,
}

impl fmt::Display for TextFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Wkt => "WKT",
            Self::ProjString => "PROJ string",
            Self::ProjJson => "PROJJSON",
        })
    }
}

/// Why a text format could not be read.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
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
    /// The keyword does not name an object that can be read.
    #[error("unknown keyword")]
    UnknownKeyword,
    /// A node has too few children.
    #[error("not enough children")]
    NotEnoughChildren,
    /// A node has a wrong number of children.
    #[error("wrong number of children")]
    WrongChildCount,
    /// A node has no child of a necessary kind.
    #[error("missing {keyword} node")]
    MissingNode {
        /// The keyword of the missing node.
        keyword: &'static str,
    },
    /// A node holds something that does not fit there.
    #[error("unexpected content")]
    UnexpectedContent,
    /// A text is not a number.
    #[error("not a number")]
    InvalidNumber,
    /// A text is none of the allowed values.
    #[error("not an allowed value")]
    InvalidValue,
    /// The number of an axis differs from its place.
    #[error("the axes are not in order")]
    WrongAxisOrder,
    /// The coordinate system announces another number of axes.
    #[error("wrong number of axes")]
    WrongAxisCount,
    /// The kind of the coordinate system does not fit the CRS.
    #[error("the coordinate system does not fit the CRS")]
    UnsuitableCoordinateSystem,
    /// No unit is given.
    #[error("missing unit")]
    MissingUnit,
    /// The axes of a Cartesian coordinate system have different units.
    #[error("the axes have different units")]
    DifferentAxisUnits,
    /// The definition gives no scale factor.
    #[error("missing scale factor")]
    MissingScaleFactor,
    /// More text follows the object.
    #[error("unexpected text after the end")]
    TrailingText,
    /// A datum ensemble has no members.
    #[error("the datum ensemble has no members")]
    EmptyEnsemble,
    /// The text is not JSON.
    #[error("invalid JSON")]
    InvalidJson,
    /// A JSON object has no member with a necessary key.
    #[error("missing \"{key}\" key")]
    MissingKey {
        /// The key.
        key: &'static str,
    },
    /// The value of a JSON member has a wrong type.
    #[error("the value of \"{key}\" has a wrong type")]
    WrongType {
        /// The key.
        key: &'static str,
    },
    /// The `type` of a JSON object is not known.
    #[error("unknown value of \"type\"")]
    UnknownType,
    /// An entry of `usages` is empty.
    #[error("an entry of \"usages\" is empty")]
    EmptyUsage,
    /// The parts of an object do not fit together.
    #[error("{0}")]
    Object(CoreError),
}

/// A value, with the problems that were found and could be ignored.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome<T> {
    /// The value.
    pub value: T,
    /// The problems.
    pub warnings: Vec<ParseError>,
}

/// A failure to read a text.
#[derive(Clone, Debug, Error, PartialEq)]
pub struct ParseError {
    format: TextFormat,
    position: usize,
    kind: ParseErrorKind,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} parse error", self.format)?;
        if self.format != TextFormat::ProjJson || self.kind == ParseErrorKind::InvalidJson {
            write!(f, " at byte {}", self.position)?;
        }
        write!(f, ": {}", self.kind)
    }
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

    /// The byte position where reading stopped. For PROJJSON, it is 0 unless the
    /// text is not JSON.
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
