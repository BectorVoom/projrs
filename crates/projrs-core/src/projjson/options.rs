// Upstream: PROJ/src/iso19111/io.cpp

use std::sync::Arc;

use crate::crs::CrsSource;

/// How objects are written as PROJJSON.
#[derive(Clone)]
pub struct ProjJsonOptions {
    pub(super) is_multi_line: bool,
    pub(super) indentation: usize,
    pub(super) schema: String,
    pub(super) source: Option<Arc<dyn CrsSource>>,
}

impl std::fmt::Debug for ProjJsonOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjJsonOptions")
            .field("is_multi_line", &self.is_multi_line)
            .field("indentation", &self.indentation)
            .field("schema", &self.schema)
            .field("has_source", &self.source.is_some())
            .finish()
    }
}

/// Sources are equal only if they are the same one.
impl PartialEq for ProjJsonOptions {
    fn eq(&self, other: &Self) -> bool {
        let same_source = match (&self.source, &other.source) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_source
            && self.is_multi_line == other.is_multi_line
            && self.indentation == other.indentation
            && self.schema == other.schema
    }
}

impl Eq for ProjJsonOptions {}

impl Default for ProjJsonOptions {
    fn default() -> Self {
        Self {
            is_multi_line: true,
            indentation: 2,
            schema: Self::SCHEMA.to_owned(),
            source: None,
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

    /// Sets where to look up what the output needs: a versioned authority such
    /// as `IAU_2015` is then written as `IAU` with the version 2015.
    #[must_use]
    pub fn with_source(mut self, source: Arc<dyn CrsSource>) -> Self {
        self.source = Some(source);
        self
    }
}
