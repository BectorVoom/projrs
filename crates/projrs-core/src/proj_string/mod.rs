// Upstream: PROJ/src/iso19111/io.cpp

//! Reading a PROJ string into its steps and parameters.

mod steps;

/// A parsed PROJ string.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjString {
    /// The title given by `+title=`, or the empty string when there is none.
    pub title: String,
    /// Parameters not attached to any step.
    pub global_parameters: Vec<Parameter>,
    /// The steps in the order that upstream keeps them.
    pub steps: Vec<Step>,
}

impl ProjString {
    /// Reads `text` as a PROJ string.
    ///
    /// The leading `+` of parameters is optional, as it is in upstream.
    ///
    /// # Errors
    /// Returns an error with the byte position of a malformed pipeline.
    pub fn parse(text: &str) -> Result<Self, crate::ParseError> {
        steps::parse(text)
    }
}

/// One step of a PROJ string.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Step {
    /// The operation name from `+proj=` or `+init=`.
    pub name: String,
    /// Whether the name came from `+init=`.
    pub is_init: bool,
    /// Whether the step is inverted.
    pub is_inverted: bool,
    /// Parameters that belong to this step.
    pub parameters: Vec<Parameter>,
}

/// One parameter of a PROJ string.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameter {
    /// The text before the first `=`.
    pub key: String,
    /// The text after the first `=`, or `None` when the parameter has no `=`.
    pub value: Option<String>,
}
