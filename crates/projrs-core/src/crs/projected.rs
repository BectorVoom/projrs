// Upstream: PROJ/src/iso19111/crs.cpp

use std::sync::Arc;

use super::{Common, CrsKind, GeodeticCrs, check_system};
use crate::CoreError;
use crate::conversion::Conversion;
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::UnitOfMeasure;

/// A geodetic CRS drawn on a plane with a map projection.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedCrs {
    pub(super) common: Common,
    base: Arc<GeodeticCrs>,
    conversion: Arc<Conversion>,
    coordinate_system: CoordinateSystem,
}

impl ProjectedCrs {
    /// Creates a CRS from its base and the map projection.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not Cartesian.
    pub fn new(
        properties: ObjectProperties,
        base: impl Into<Arc<GeodeticCrs>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        check_system(CrsKind::Projected, &coordinate_system, |kind| {
            kind == CoordinateSystemKind::Cartesian
        })?;
        Ok(Self {
            common: Common::new(properties),
            base: base.into(),
            conversion: conversion.into(),
            coordinate_system,
        })
    }

    common_methods!();
    coordinate_system_method!();

    /// The CRS that is projected.
    #[must_use]
    pub const fn base(&self) -> &Arc<GeodeticCrs> {
        &self.base
    }

    /// The map projection.
    #[must_use]
    pub const fn conversion(&self) -> &Arc<Conversion> {
        &self.conversion
    }

    /// Returns whether longitudes are not wrapped (`+over` in PROJ strings).
    #[must_use]
    pub const fn has_over(&self) -> bool {
        self.common.has_over
    }

    /// Sets whether longitudes are not wrapped.
    #[must_use]
    pub const fn with_over(mut self, has_over: bool) -> Self {
        self.common.has_over = has_over;
        self
    }

    /// Sets whether the definition did not give the axes.
    #[must_use]
    pub const fn with_implicit_axes(mut self, has_implicit_axes: bool) -> Self {
        self.common.has_implicit_axes = has_implicit_axes;
        self
    }

    /// Returns the CRS with another unit for the lengths in the projection. See
    /// [`Conversion::with_linear_unit`].
    #[must_use]
    pub fn with_parameter_unit(&self, unit: &UnitOfMeasure, converts_values: bool) -> Self {
        Self {
            common: self.common.without_details(),
            conversion: Arc::new(self.conversion.with_linear_unit(unit, converts_values)),
            ..self.clone()
        }
    }

    /// The caller makes sure that the coordinate system is Cartesian.
    pub(super) fn with_parts(
        &self,
        common: Common,
        base: Arc<GeodeticCrs>,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        Self {
            common,
            base,
            conversion: Arc::clone(&self.conversion),
            coordinate_system,
        }
    }
}

/// A CRS that is derived from a projected one, such as a local grid.
#[derive(Clone, Debug, PartialEq)]
pub struct DerivedProjectedCrs {
    pub(super) common: Common,
    base: Arc<ProjectedCrs>,
    conversion: Arc<Conversion>,
    coordinate_system: CoordinateSystem,
}

impl DerivedProjectedCrs {
    /// Creates a CRS from its base and a conversion. Any coordinate system is
    /// possible.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        base: impl Into<Arc<ProjectedCrs>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        Self {
            common: Common::new(properties),
            base: base.into(),
            conversion: conversion.into(),
            coordinate_system,
        }
    }

    common_methods!();
    coordinate_system_method!();

    /// The projected CRS that this one is derived from.
    #[must_use]
    pub const fn base(&self) -> &Arc<ProjectedCrs> {
        &self.base
    }

    /// The conversion from the base CRS.
    #[must_use]
    pub const fn conversion(&self) -> &Arc<Conversion> {
        &self.conversion
    }

    pub(super) fn with_parts(
        &self,
        common: Common,
        base: Arc<ProjectedCrs>,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        Self {
            common,
            base,
            conversion: Arc::clone(&self.conversion),
            coordinate_system,
        }
    }
}
