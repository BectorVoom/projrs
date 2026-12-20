// Upstream: PROJ/src/iso19111/io.cpp

/// How objects are written as PROJJSON.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjJsonOptions {
    pub(super) is_multi_line: bool,
    pub(super) indentation: usize,
    pub(super) schema: String,
}

impl Default for ProjJsonOptions {
    fn default() -> Self {
        Self {
            is_multi_line: true,
            indentation: 2,
            schema: Self::SCHEMA.to_owned(),
        }
    }
}

impl ProjJsonOptions {
    /// The address of the schema that the text follows.
    pub const SCHEMA: &str = "https://proj.org/schemas/v0.7/projjson.schema.json";

    /// Creates the usual options: several lines, two spaces for each level, and
    /// [`Self::SCHEMA`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether the text has several lines.
    #[must_use]
    pub const fn with_multi_line(mut self, is_multi_line: bool) -> Self {
        self.is_multi_line = is_multi_line;
        self
    }

    /// Sets the number of spaces for each level.
    #[must_use]
    pub const fn with_indentation(mut self, indentation: usize) -> Self {
        self.indentation = indentation;
        self
    }

    /// Sets the value of `$schema`. An empty text leaves it out.
    #[must_use]
    pub fn with_schema(mut self, schema: impl Into<String>) -> Self {
        self.schema = schema.into();
        self
    }
}
