// Upstream: PROJ/src/iso19111/common.cpp

//! Properties that all named objects have, and how objects are compared.

use crate::metadata::{Extent, Identifier, is_equivalent_name};
use crate::unit::{Measure, UnitOfMeasure};

/// The relative difference up to which two measures count as equivalent.
const MAX_RELATIVE_ERROR: f64 = 1e-10;

/// How exactly two objects must agree.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Criterion {
    /// All properties are the same.
    Strict,
    /// Both objects give the same results. Names may be written differently.
    Equivalent,
    /// As `Equivalent`, but latitude and longitude may be swapped.
    EquivalentExceptAxisOrder,
}

impl Criterion {
    pub(crate) fn are_equivalent(self, a: &Measure, b: &Measure) -> bool {
        self.are_equivalent_within(a, b, MAX_RELATIVE_ERROR)
    }

    pub(crate) fn are_equivalent_within(self, a: &Measure, b: &Measure, error: f64) -> bool {
        match self {
            Self::Strict => a == b,
            _ => a.is_equivalent_to(b, error),
        }
    }

    pub(crate) fn are_equivalent_units(self, a: &UnitOfMeasure, b: &UnitOfMeasure) -> bool {
        match self {
            Self::Strict => a == b,
            _ => a.is_equivalent_to(b),
        }
    }
}

/// Other names of geodetic datums, usually from a database.
///
/// Comparisons use it to find out that two names mean the same datum.
pub trait AliasSource: Send + Sync {
    /// The official name of a datum, or `None` if it is unknown.
    fn datum_name(&self, id: &Identifier) -> Option<String>;

    /// The aliases of the datum with an identifier.
    fn datum_aliases(&self, id: &Identifier) -> Vec<String>;

    /// The aliases of the datum with a name.
    fn datum_aliases_by_name(&self, name: &str) -> Vec<String>;
}

/// The name, identifiers, and notes of an object.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct ObjectProperties {
    name: String,
    identifiers: Vec<Identifier>,
    aliases: Vec<String>,
    remarks: String,
    is_deprecated: bool,
}

impl ObjectProperties {
    /// Creates properties from a name. The name may be empty.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Creates properties from a name and an EPSG code.
    pub(crate) fn epsg(name: &str, code: u32) -> Self {
        Self::new(name).with_id(Identifier::new(Identifier::EPSG, code))
    }

    /// Creates properties from a name that may end with ` (deprecated)`. The
    /// ending is not part of the name. It marks the object as deprecated.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.strip_suffix(" (deprecated)") {
            Some(name) => Self::new(name).with_deprecated(true),
            None => Self::new(name),
        }
    }

    /// Adds an identifier.
    #[must_use]
    pub fn with_id(mut self, id: Identifier) -> Self {
        self.identifiers.push(id);
        self
    }

    /// Removes all identifiers and sets a new one.
    pub(crate) fn replace_id(mut self, id: Identifier) -> Self {
        self.identifiers = vec![id];
        self
    }

    /// Removes all identifiers.
    pub(crate) fn without_ids(mut self) -> Self {
        self.identifiers.clear();
        self
    }

    /// Adds another name.
    #[must_use]
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Sets the remarks.
    #[must_use]
    pub fn with_remarks(mut self, remarks: impl Into<String>) -> Self {
        self.remarks = remarks.into();
        self
    }

    /// Sets whether the object is deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }

    /// Replaces the name and keeps everything else.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The identifiers.
    #[must_use]
    pub fn identifiers(&self) -> &[Identifier] {
        &self.identifiers
    }

    /// The other names.
    #[must_use]
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// The remarks, or an empty text.
    #[must_use]
    pub fn remarks(&self) -> &str {
        &self.remarks
    }

    /// Whether the object is deprecated.
    #[must_use]
    pub const fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }

    /// The EPSG code, if the object has one.
    #[must_use]
    pub fn epsg_code(&self) -> Option<i32> {
        let id = self.identifiers.iter().find(|id| {
            id.code_space()
                .is_some_and(|space| space.eq_ignore_ascii_case(Identifier::EPSG))
        })?;
        id.code().parse().ok()
    }

    /// Compares the names. Identifiers and notes do not count.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.is_equivalent_or(other, criterion, || false)
    }

    /// As [`Self::is_equivalent_to`], but `is_alias` can decide that different
    /// names mean the same object.
    pub(crate) fn is_equivalent_or(
        &self,
        other: &Self,
        criterion: Criterion,
        is_alias: impl FnOnce() -> bool,
    ) -> bool {
        if criterion == Criterion::Strict {
            return self.name.eq_ignore_ascii_case(&other.name);
        }
        is_equivalent_name(&self.name, &other.name)
            || is_alias()
            || matches!(
                (self.name.as_str(), other.name.as_str()),
                ("unknown", "unnamed") | ("unnamed", "unknown")
            )
    }
}

/// What an object is used for, and where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectDomain {
    scope: Option<String>,
    domain_of_validity: Option<Extent>,
}

impl ObjectDomain {
    /// Creates a domain.
    #[must_use]
    pub fn new(scope: Option<String>, domain_of_validity: Option<Extent>) -> Self {
        Self {
            scope,
            domain_of_validity,
        }
    }

    /// What the object is used for.
    #[must_use]
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    /// Where the object can be used.
    #[must_use]
    pub fn domain_of_validity(&self) -> Option<&Extent> {
        self.domain_of_validity.as_ref()
    }
}

/// A date or time, as the text that the source gives.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DateTime(String);

impl DateTime {
    /// Creates a date or time from any text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns whether the text looks like ISO 8601: it starts with a digit and
    /// has no space.
    #[must_use]
    pub fn is_iso_8601(&self) -> bool {
        self.0.starts_with(|first: char| first.is_ascii_digit()) && !self.0.contains(' ')
    }
}
