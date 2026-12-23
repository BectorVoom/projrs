// Upstream: PROJ/src/iso19111/crs.cpp

//! Coordinate reference systems (CRSs).
//!
//! Each kind of CRS is a struct, and [`Crs`] holds any of them. CRSs are values:
//! functions that change one return a new CRS. Large parts are shared with
//! [`Arc`], so copies are cheap.

macro_rules! common_methods {
    () => {
        /// The name and identifiers.
        #[must_use]
        pub const fn properties(&self) -> &ObjectProperties {
            &self.common.properties
        }

        #[allow(dead_code)] // Not every kind of CRS needs it.
        pub(crate) const fn common(&self) -> &Common {
            &self.common
        }

        /// What the CRS is used for, and where.
        #[must_use]
        pub fn domains(&self) -> &[ObjectDomain] {
            &self.common.domains
        }

        /// Adds a use of the CRS.
        #[must_use]
        pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
            self.common.domains.push(domain);
            self
        }

        /// The PROJ string that the CRS was made from. It is empty unless the
        /// string has parts that the other properties cannot hold.
        #[must_use]
        pub fn proj_extension(&self) -> &str {
            &self.common.proj_extension
        }

        /// Sets the PROJ string that the CRS was made from, and adds it to the
        /// remarks.
        #[must_use]
        pub fn with_proj_extension(mut self, text: &str) -> Self {
            self.common.set_proj_extension(text);
            self
        }
    };
}

macro_rules! coordinate_system_method {
    () => {
        /// The axes.
        #[must_use]
        pub const fn coordinate_system(&self) -> &CoordinateSystem {
            &self.coordinate_system
        }
    };
}

mod axis_order;
mod bound;
mod build;
mod change;
mod compound;
mod dimension;
mod equivalence;
mod geodetic;
mod other;
mod projected;
mod source;
mod vertical;

use std::sync::Arc;

pub use bound::BoundCrs;
pub(crate) use bound::transformation_source;
pub use compound::CompoundCrs;
pub use geodetic::GeodeticCrs;
pub use other::{EngineeringCrs, ParametricCrs, TemporalCrs};
pub use projected::{DerivedProjectedCrs, ProjectedCrs};
pub use source::{CrsSource, NamedKind};
pub use vertical::VerticalCrs;

use crate::CoreError;
use crate::conversion::{Conversion, ConversionOperation, CoordinateOperation};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::datum::{DatumEnsemble, GeodeticDatum, VerticalDatum};
use crate::object::{ObjectDomain, ObjectProperties};

/// What [`CoordinateSystemKind`]s a CRS allows.
type AllowedSystems = fn(CoordinateSystemKind) -> bool;

/// The kind of a CRS.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CrsKind {
    /// Geographic, geocentric, or spherical.
    Geodetic,
    /// A map projection.
    Projected,
    /// Derived from a projected CRS.
    DerivedProjected,
    /// Heights or depths.
    Vertical,
    /// Time.
    Temporal,
    /// Local coordinates.
    Engineering,
    /// A quantity that stands for a height.
    Parametric,
    /// Several CRSs together.
    Compound,
    /// A CRS with its transformation to a hub.
    Bound,
}

impl CrsKind {
    /// The name for messages, such as `projected CRS`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Geodetic => "geodetic CRS",
            Self::Projected => "projected CRS",
            Self::DerivedProjected => "derived projected CRS",
            Self::Vertical => "vertical CRS",
            Self::Temporal => "temporal CRS",
            Self::Engineering => "engineering CRS",
            Self::Parametric => "parametric CRS",
            Self::Compound => "compound CRS",
            Self::Bound => "bound CRS",
        }
    }
}

/// A CRS of any kind.
#[allow(clippy::large_enum_variant)] // Parents share CRSs, so the size matters little.
#[derive(Clone, Debug, PartialEq)]
pub enum Crs {
    /// Geographic, geocentric, or spherical.
    Geodetic(GeodeticCrs),
    /// A map projection.
    Projected(ProjectedCrs),
    /// Derived from a projected CRS.
    DerivedProjected(DerivedProjectedCrs),
    /// Heights or depths.
    Vertical(VerticalCrs),
    /// Time.
    Temporal(TemporalCrs),
    /// Local coordinates.
    Engineering(EngineeringCrs),
    /// A quantity that stands for a height.
    Parametric(ParametricCrs),
    /// Several CRSs together.
    Compound(CompoundCrs),
    /// A CRS with its transformation to a hub.
    Bound(BoundCrs),
}

/// Runs the same code for every kind of CRS.
macro_rules! for_any_crs {
    ($crs:expr, $inner:ident => $body:expr) => {
        match $crs {
            Crs::Geodetic($inner) => $body,
            Crs::Projected($inner) => $body,
            Crs::DerivedProjected($inner) => $body,
            Crs::Vertical($inner) => $body,
            Crs::Temporal($inner) => $body,
            Crs::Engineering($inner) => $body,
            Crs::Parametric($inner) => $body,
            Crs::Compound($inner) => $body,
            Crs::Bound($inner) => $body,
        }
    };
}

macro_rules! into_crs {
    ($($kind:ident($type:ty),)*) => {
        $(
            impl From<$type> for Crs {
                fn from(crs: $type) -> Self {
                    Self::$kind(crs)
                }
            }

            impl From<$type> for Arc<Crs> {
                fn from(crs: $type) -> Self {
                    Self::new(crs.into())
                }
            }
        )*
    };
}

into_crs! {
    Geodetic(GeodeticCrs),
    Projected(ProjectedCrs),
    DerivedProjected(DerivedProjectedCrs),
    Vertical(VerticalCrs),
    Temporal(TemporalCrs),
    Engineering(EngineeringCrs),
    Parametric(ParametricCrs),
    Compound(CompoundCrs),
    Bound(BoundCrs),
}

impl Crs {
    fn common(&self) -> &Common {
        for_any_crs!(self, crs => &crs.common)
    }

    fn common_mut(&mut self) -> &mut Common {
        for_any_crs!(self, crs => &mut crs.common)
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> CrsKind {
        match self {
            Self::Geodetic(_) => CrsKind::Geodetic,
            Self::Projected(_) => CrsKind::Projected,
            Self::DerivedProjected(_) => CrsKind::DerivedProjected,
            Self::Vertical(_) => CrsKind::Vertical,
            Self::Temporal(_) => CrsKind::Temporal,
            Self::Engineering(_) => CrsKind::Engineering,
            Self::Parametric(_) => CrsKind::Parametric,
            Self::Compound(_) => CrsKind::Compound,
            Self::Bound(_) => CrsKind::Bound,
        }
    }

    /// The name and identifiers.
    #[must_use]
    pub fn properties(&self) -> &ObjectProperties {
        &self.common().properties
    }

    /// What the CRS is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        &self.common().domains
    }

    /// The PROJ string that the CRS was made from. It is empty unless the string
    /// has parts that the other properties cannot hold.
    #[must_use]
    pub fn proj_extension(&self) -> &str {
        &self.common().proj_extension
    }

    /// Returns whether the definition did not give the axes.
    pub(crate) fn has_implicit_axes(&self) -> bool {
        for_any_crs!(self, crs => crs.common.has_implicit_axes)
    }

    /// The axes. Compound and bound CRSs have none of their own.
    #[must_use]
    pub const fn coordinate_system(&self) -> Option<&CoordinateSystem> {
        match self {
            Self::Geodetic(crs) => Some(crs.coordinate_system()),
            Self::Projected(crs) => Some(crs.coordinate_system()),
            Self::DerivedProjected(crs) => Some(crs.coordinate_system()),
            Self::Vertical(crs) => Some(crs.coordinate_system()),
            Self::Temporal(crs) => Some(crs.coordinate_system()),
            Self::Engineering(crs) => Some(crs.coordinate_system()),
            Self::Parametric(crs) => Some(crs.coordinate_system()),
            Self::Compound(_) | Self::Bound(_) => None,
        }
    }

    /// The bound CRS that this CRS was taken from with
    /// [`BoundCrs::base_with_bound_crs`].
    #[must_use]
    pub fn canonical_bound_crs(&self) -> Option<&Arc<BoundCrs>> {
        self.common().canonical_bound.as_ref()
    }

    /// The conversion that derives this CRS from its base, or the transformation
    /// of a bound CRS to its hub.
    ///
    /// Upstream: `proj_crs_get_coordoperation`.
    #[must_use]
    pub fn coordinate_operation(&self) -> Option<CoordinateOperation> {
        let derived = |base: Self, conversion: &Conversion| {
            let operation = ConversionOperation::new(conversion.clone());
            CoordinateOperation::Conversion(
                operation.with_crs(Arc::new(base), Arc::new(self.clone())),
            )
        };
        Some(match self {
            Self::Projected(crs) => derived((**crs.base()).clone().into(), crs.conversion()),
            Self::DerivedProjected(crs) => derived((**crs.base()).clone().into(), crs.conversion()),
            Self::Geodetic(crs) => derived((**crs.base()?).clone().into(), crs.conversion()?),
            Self::Vertical(crs) => derived((**crs.base()?).clone().into(), crs.conversion()?),
            Self::Bound(crs) => {
                CoordinateOperation::Transformation((**crs.transformation()).clone())
            }
            _ => return None,
        })
    }

    /// The first geodetic CRS inside this one: the CRS itself, the base of a
    /// projection, or part of a compound or bound CRS.
    #[must_use]
    pub fn geodetic_crs(&self) -> Option<&GeodeticCrs> {
        match self {
            Self::Geodetic(crs) => Some(crs),
            Self::Projected(crs) => Some(crs.base()),
            Self::DerivedProjected(crs) => Some(crs.base().base()),
            Self::Compound(crs) => crs.components().iter().find_map(|crs| crs.geodetic_crs()),
            Self::Bound(crs) => crs.base().geodetic_crs(),
            Self::Vertical(_) | Self::Temporal(_) | Self::Engineering(_) | Self::Parametric(_) => {
                None
            }
        }
    }

    /// As [`Self::geodetic_crs`], but only if the result is geographic.
    #[must_use]
    pub fn geographic_crs(&self) -> Option<&GeodeticCrs> {
        self.geodetic_crs().filter(|crs| crs.is_geographic())
    }

    /// The first vertical CRS inside this one.
    #[must_use]
    pub fn vertical_crs(&self) -> Option<&VerticalCrs> {
        match self {
            Self::Vertical(crs) => Some(crs),
            Self::Compound(crs) => crs.components().iter().find_map(|crs| crs.vertical_crs()),
            Self::Bound(crs) => crs.base().vertical_crs(),
            _ => None,
        }
    }

    /// Returns whether coordinates of fixed points change with time.
    ///
    /// Many data sets use WGS 84 as if it were static, so
    /// `treats_wgs84_as_dynamic` decides what it counts as.
    #[must_use]
    pub fn is_dynamic(&self, treats_wgs84_as_dynamic: bool) -> bool {
        if let Some(crs) = self.geodetic_crs() {
            let (is_dynamic, name, wgs84) = match crs.datum() {
                DatumRef::Datum(datum) => (
                    datum.is_dynamic(),
                    datum.properties().name(),
                    "World Geodetic System 1984",
                ),
                DatumRef::Ensemble(ensemble) => (
                    false,
                    ensemble.properties().name(),
                    "World Geodetic System 1984 ensemble",
                ),
            };
            if is_dynamic || treats_wgs84_as_dynamic && name == wgs84 {
                return true;
            }
        }
        self.vertical_crs()
            .is_some_and(|crs| matches!(crs.datum(), DatumRef::Datum(datum) if datum.is_dynamic()))
    }

    /// The CRSs that replace this one, if it is deprecated.
    #[must_use]
    pub fn replacements(&self, source: &dyn CrsSource) -> Vec<Self> {
        match (self.kind(), self.properties().identifiers().first()) {
            (
                kind @ (CrsKind::Geodetic
                | CrsKind::Projected
                | CrsKind::Vertical
                | CrsKind::Compound),
                Some(id),
            ) => source.replacements(kind, id),
            _ => Vec::new(),
        }
    }
}

/// Properties that all CRSs have.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Common {
    properties: ObjectProperties,
    domains: Vec<ObjectDomain>,
    proj_extension: String,
    /// The definition did not give the axes.
    has_implicit_axes: bool,
    /// The PROJ string has `+over`: longitudes are not wrapped.
    has_over: bool,
    /// WKT 1 may describe a 3D CRS in a way that its standard does not allow.
    pub(crate) allows_nonconformant_wkt1: bool,
    /// The compound CRS that was merged into this 3D CRS.
    pub(crate) original_compound: Option<Arc<CompoundCrs>>,
    canonical_bound: Option<Arc<BoundCrs>>,
}

impl Common {
    const EXTENSION_PREFIX: &str = "PROJ CRS string: ";
    const EXTENSION_SUFFIX: &str = ". ";

    fn new(properties: ObjectProperties) -> Self {
        let proj_extension = match properties.remarks().split_once(Self::EXTENSION_PREFIX) {
            Some((_, text)) => text
                .split_once(Self::EXTENSION_SUFFIX)
                .map_or(text, |(extension, _)| extension)
                .to_owned(),
            None => String::new(),
        };
        Self {
            properties,
            domains: Vec::new(),
            proj_extension,
            has_implicit_axes: false,
            has_over: false,
            allows_nonconformant_wkt1: false,
            original_compound: None,
            canonical_bound: None,
        }
    }

    fn with_domains(properties: ObjectProperties, domains: Vec<ObjectDomain>) -> Self {
        Self {
            domains,
            ..Self::new(properties)
        }
    }

    /// Only a name, for a CRS that was made from another one.
    fn named(name: &str) -> Self {
        Self::new(ObjectProperties::new(name))
    }

    /// The name and the deprecated flag, for a CRS with changed parts.
    fn without_details(&self) -> Self {
        Self::new(
            ObjectProperties::new(self.properties.name())
                .with_deprecated(self.properties.is_deprecated()),
        )
    }

    fn set_proj_extension(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let remarks = self.properties.remarks();
        if !remarks.contains(Self::EXTENSION_PREFIX) {
            let mut new_remarks = format!("{}{text}", Self::EXTENSION_PREFIX);
            if !remarks.is_empty() {
                new_remarks.push_str(Self::EXTENSION_SUFFIX);
                new_remarks.push_str(remarks);
            }
            self.properties = self.properties.clone().with_remarks(new_remarks);
        }
        text.clone_into(&mut self.proj_extension);
    }
}

/// How a CRS was derived from another one.
#[derive(Clone, Debug, PartialEq)]
struct Derivation<B> {
    base: Arc<B>,
    conversion: Arc<Conversion>,
}

impl<B> Derivation<B> {
    fn new(base: Arc<B>, conversion: impl Into<Arc<Conversion>>) -> Self {
        Self {
            base,
            conversion: conversion.into(),
        }
    }
}

/// A datum, or an ensemble of similar datums.
#[derive(Clone, Debug, PartialEq)]
pub enum DatumRef<D> {
    /// A single datum.
    Datum(Arc<D>),
    /// An ensemble.
    Ensemble(Arc<DatumEnsemble>),
}

impl<D> DatumRef<D> {
    /// The datum, if it is a single one.
    #[must_use]
    pub const fn as_datum(&self) -> Option<&Arc<D>> {
        match self {
            Self::Datum(datum) => Some(datum),
            Self::Ensemble(_) => None,
        }
    }

    /// The ensemble, if it is one.
    #[must_use]
    pub const fn as_ensemble(&self) -> Option<&Arc<DatumEnsemble>> {
        match self {
            Self::Datum(_) => None,
            Self::Ensemble(ensemble) => Some(ensemble),
        }
    }
}

impl<D> From<Arc<D>> for DatumRef<D> {
    fn from(datum: Arc<D>) -> Self {
        Self::Datum(datum)
    }
}

impl<D> From<DatumEnsemble> for DatumRef<D> {
    fn from(ensemble: DatumEnsemble) -> Self {
        Self::Ensemble(Arc::new(ensemble))
    }
}

impl From<GeodeticDatum> for DatumRef<GeodeticDatum> {
    fn from(datum: GeodeticDatum) -> Self {
        Self::Datum(Arc::new(datum))
    }
}

impl From<VerticalDatum> for DatumRef<VerticalDatum> {
    fn from(datum: VerticalDatum) -> Self {
        Self::Datum(Arc::new(datum))
    }
}

fn check_system(
    crs: CrsKind,
    system: &CoordinateSystem,
    is_allowed: AllowedSystems,
) -> Result<(), CoreError> {
    let system = system.kind();
    if is_allowed(system) {
        Ok(())
    } else {
        Err(CoreError::UnsuitableCoordinateSystem { crs, system })
    }
}
