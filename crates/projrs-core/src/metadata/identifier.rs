// Upstream: PROJ/src/iso19111/metadata.cpp

/// A reference to a publication.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct Citation {
    title: Option<String>,
}

impl Citation {
    /// Creates a citation from its title.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
        }
    }

    /// The title.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
}

/// A code that identifies an object, such as `4326` in the code space `EPSG`.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct Identifier {
    code: String,
    code_space: Option<String>,
    version: Option<String>,
    authority: Option<Citation>,
    description: Option<String>,
    uri: Option<String>,
}

impl Identifier {
    /// The code space of the EPSG dataset.
    pub const EPSG: &str = "EPSG";
    /// The code space of the Open Geospatial Consortium.
    pub const OGC: &str = "OGC";

    /// Creates an identifier in a code space.
    #[must_use]
    pub fn new(code_space: impl Into<String>, code: impl ToString) -> Self {
        Self {
            code_space: Some(code_space.into()),
            ..Self::from_code(code)
        }
    }

    /// Creates an identifier without a code space.
    #[must_use]
    pub fn from_code(code: impl ToString) -> Self {
        Self {
            code: code.to_string(),
            ..Self::default()
        }
    }

    /// Sets the version of the code space.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Sets the publication that defines the code.
    #[must_use]
    pub fn with_authority(mut self, authority: Citation) -> Self {
        self.authority = Some(authority);
        self
    }

    /// Sets the description.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the URI.
    #[must_use]
    pub fn with_uri(mut self, uri: impl Into<String>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    /// The code.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The code space, such as `EPSG`.
    #[must_use]
    pub fn code_space(&self) -> Option<&str> {
        self.code_space.as_deref()
    }

    /// The version of the code space.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The publication that defines the code.
    #[must_use]
    pub fn authority(&self) -> Option<&Citation> {
        self.authority.as_ref()
    }

    /// The description.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The URI.
    #[must_use]
    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }
}

/// An accuracy in metres, as the text that the source gives.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct PositionalAccuracy {
    value: String,
}

impl PositionalAccuracy {
    /// Creates an accuracy.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }

    /// The accuracy in metres.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}
