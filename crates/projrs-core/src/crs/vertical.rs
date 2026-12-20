// Upstream: PROJ/src/iso19111/crs.cpp

use std::sync::Arc;

use super::{Common, CrsKind, DatumRef, Derivation, check_system};
use crate::CoreError;
use crate::conversion::{Conversion, Transformation};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::datum::{Datum, VerticalDatum};
use crate::object::{ObjectDomain, ObjectProperties};

/// A CRS for heights or depths.
#[derive(Clone, Debug, PartialEq)]
pub struct VerticalCrs {
    pub(super) common: Common,
    datum: DatumRef<VerticalDatum>,
    coordinate_system: CoordinateSystem,
    geoid_models: Vec<Arc<Transformation>>,
    derivation: Option<Derivation<VerticalCrs>>,
}

impl VerticalCrs {
    /// Creates a CRS from a datum or a datum ensemble.
    ///
    /// # Errors
    /// Returns an error if the ensemble contains no vertical datums, or if the
    /// coordinate system is not vertical.
    pub fn new(
        properties: ObjectProperties,
        datum: impl Into<DatumRef<VerticalDatum>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        let datum = datum.into();
        if let DatumRef::Ensemble(ensemble) = &datum
            && !matches!(ensemble.members().first(), Some(Datum::Vertical(_)))
        {
            return Err(CoreError::UnsuitableDatumEnsemble {
                crs: CrsKind::Vertical,
            });
        }
        check(&coordinate_system)?;
        Ok(Self {
            common: Common::new(properties),
            datum,
            coordinate_system,
            geoid_models: Vec::new(),
            derivation: None,
        })
    }

    /// Creates a CRS that is derived from another one.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not vertical.
    pub fn derived(
        properties: ObjectProperties,
        base: impl Into<Arc<Self>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        check(&coordinate_system)?;
        let base = base.into();
        Ok(Self {
            derivation: Some(Derivation::new(Arc::clone(&base), conversion)),
            ..base.with_parts(Common::new(properties), coordinate_system)
        })
    }

    common_methods!();
    coordinate_system_method!();

    /// The datum or the datum ensemble.
    #[must_use]
    pub const fn datum(&self) -> &DatumRef<VerticalDatum> {
        &self.datum
    }

    /// The models that give the height of the geoid above the ellipsoid.
    #[must_use]
    pub fn geoid_models(&self) -> &[Arc<Transformation>] {
        &self.geoid_models
    }

    /// Adds a geoid model.
    #[must_use]
    pub fn with_geoid_model(mut self, model: impl Into<Arc<Transformation>>) -> Self {
        self.geoid_models.push(model.into());
        self
    }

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

    /// A CRS with the same datum that is not derived and has no geoid model.
    pub(super) fn with_parts(&self, common: Common, coordinate_system: CoordinateSystem) -> Self {
        Self {
            common,
            datum: self.datum.clone(),
            coordinate_system,
            geoid_models: Vec::new(),
            derivation: None,
        }
    }
}

fn check(system: &CoordinateSystem) -> Result<(), CoreError> {
    check_system(CrsKind::Vertical, system, |kind| {
        kind == CoordinateSystemKind::Vertical
    })
}
