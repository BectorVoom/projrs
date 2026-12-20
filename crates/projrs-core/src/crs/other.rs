// Upstream: PROJ/src/iso19111/crs.cpp

//! CRSs for time, local coordinates, and quantities such as pressure.

use std::sync::Arc;

use super::{Common, CrsKind, Derivation, check_system};
use crate::CoreError;
use crate::conversion::Conversion;
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::datum::{EngineeringDatum, ParametricDatum, TemporalDatum};
use crate::object::{ObjectDomain, ObjectProperties};

macro_rules! derivation_methods {
    () => {
        /// The CRS that this one is derived from.
        #[must_use]
        pub fn base(&self) -> Option<&Arc<Self>> {
            self.derivation.as_ref().map(|derivation| &derivation.base)
        }

        /// The conversion from the base CRS.
        #[must_use]
        pub fn conversion(&self) -> Option<&Arc<Conversion>> {
            self.derivation
                .as_ref()
                .map(|derivation| &derivation.conversion)
        }
    };
}

/// A CRS for time.
#[derive(Clone, Debug, PartialEq)]
pub struct TemporalCrs {
    pub(super) common: Common,
    datum: Arc<TemporalDatum>,
    coordinate_system: CoordinateSystem,
    derivation: Option<Derivation<TemporalCrs>>,
}

impl TemporalCrs {
    /// Creates a CRS.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not for time.
    pub fn new(
        properties: ObjectProperties,
        datum: impl Into<Arc<TemporalDatum>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        check_system(CrsKind::Temporal, &coordinate_system, |kind| {
            matches!(
                kind,
                CoordinateSystemKind::TemporalDateTime
                    | CoordinateSystemKind::TemporalCount
                    | CoordinateSystemKind::TemporalMeasure
            )
        })?;
        Ok(Self {
            common: Common::new(properties),
            datum: datum.into(),
            coordinate_system,
            derivation: None,
        })
    }

    /// Creates a CRS that is derived from another one.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not for time.
    pub fn derived(
        properties: ObjectProperties,
        base: impl Into<Arc<Self>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        let base = base.into();
        let crs = Self::new(properties, Arc::clone(&base.datum), coordinate_system)?;
        Ok(Self {
            derivation: Some(Derivation::new(base, conversion)),
            ..crs
        })
    }

    common_methods!();
    coordinate_system_method!();
    derivation_methods!();

    /// The datum.
    #[must_use]
    pub const fn datum(&self) -> &Arc<TemporalDatum> {
        &self.datum
    }
}

/// A CRS for local coordinates, such as those of a building site.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineeringCrs {
    pub(super) common: Common,
    datum: Arc<EngineeringDatum>,
    coordinate_system: CoordinateSystem,
    derivation: Option<Derivation<EngineeringCrs>>,
}

impl EngineeringCrs {
    /// Creates a CRS. Any coordinate system is possible.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        datum: impl Into<Arc<EngineeringDatum>>,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        Self {
            common: Common::new(properties),
            datum: datum.into(),
            coordinate_system,
            derivation: None,
        }
    }

    /// Creates a CRS that is derived from another one.
    #[must_use]
    pub fn derived(
        properties: ObjectProperties,
        base: impl Into<Arc<Self>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        let base = base.into();
        Self {
            derivation: Some(Derivation::new(Arc::clone(&base), conversion)),
            ..Self::new(properties, Arc::clone(&base.datum), coordinate_system)
        }
    }

    common_methods!();
    coordinate_system_method!();
    derivation_methods!();

    /// The datum.
    #[must_use]
    pub const fn datum(&self) -> &Arc<EngineeringDatum> {
        &self.datum
    }

    /// A CRS with the same datum that is not derived.
    pub(super) fn with_parts(&self, common: Common, coordinate_system: CoordinateSystem) -> Self {
        Self {
            common,
            datum: Arc::clone(&self.datum),
            coordinate_system,
            derivation: None,
        }
    }

    /// The same derivation with other axes.
    pub(super) fn with_axes(&self, common: Common, coordinate_system: CoordinateSystem) -> Self {
        Self {
            derivation: self.derivation.clone(),
            ..self.with_parts(common, coordinate_system)
        }
    }
}

/// A CRS for a quantity that stands for a height, such as pressure.
#[derive(Clone, Debug, PartialEq)]
pub struct ParametricCrs {
    pub(super) common: Common,
    datum: Arc<ParametricDatum>,
    coordinate_system: CoordinateSystem,
    derivation: Option<Derivation<ParametricCrs>>,
}

impl ParametricCrs {
    /// Creates a CRS.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not parametric.
    pub fn new(
        properties: ObjectProperties,
        datum: impl Into<Arc<ParametricDatum>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        check_system(CrsKind::Parametric, &coordinate_system, |kind| {
            kind == CoordinateSystemKind::Parametric
        })?;
        Ok(Self {
            common: Common::new(properties),
            datum: datum.into(),
            coordinate_system,
            derivation: None,
        })
    }

    /// Creates a CRS that is derived from another one.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not parametric.
    pub fn derived(
        properties: ObjectProperties,
        base: impl Into<Arc<Self>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        let base = base.into();
        let crs = Self::new(properties, Arc::clone(&base.datum), coordinate_system)?;
        Ok(Self {
            derivation: Some(Derivation::new(base, conversion)),
            ..crs
        })
    }

    common_methods!();
    coordinate_system_method!();
    derivation_methods!();

    /// The datum.
    #[must_use]
    pub const fn datum(&self) -> &Arc<ParametricDatum> {
        &self.datum
    }
}
