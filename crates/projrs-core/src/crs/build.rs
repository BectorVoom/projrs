// Upstream: PROJ/src/iso19111/c_api.cpp
// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Making a CRS from the parts of another one.

use std::sync::Arc;

use super::{BoundCrs, CompoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, ProjectedCrs};
use crate::CoreError;
use crate::conversion::{Conversion, Transformation};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::object::ObjectProperties;
use crate::unit::UnitOfMeasure;

impl Crs {
    /// Returns whether the CRS is made from a base CRS with a conversion, as a
    /// projected CRS is.
    #[must_use]
    pub fn is_derived(&self) -> bool {
        match self {
            Self::Projected(_) | Self::DerivedProjected(_) => true,
            Self::Geodetic(crs) => crs.base().is_some(),
            Self::Vertical(crs) => crs.base().is_some(),
            Self::Temporal(crs) => crs.base().is_some(),
            Self::Engineering(crs) => crs.base().is_some(),
            Self::Parametric(crs) => crs.base().is_some(),
            Self::Compound(_) | Self::Bound(_) => false,
        }
    }

    /// The body that the CRS is on. It is the Earth if there is no geodetic CRS.
    #[must_use]
    pub fn celestial_body(&self) -> &str {
        self.geodetic_crs()
            .map_or("Earth", |crs| crs.ellipsoid().celestial_body())
    }

    /// Returns the CRS with another angle unit in its geographic CRS.
    ///
    /// The new geographic CRS keeps only the name of the old one.
    ///
    /// # Errors
    /// Returns [`CoreError::NoGeodeticCrs`] if there is no geographic CRS, and
    /// an error if the new CRS does not fit into a compound CRS.
    pub fn with_angular_unit(&self, unit: &UnitOfMeasure) -> Result<Self, CoreError> {
        let geographic = self
            .geographic_crs()
            .ok_or(CoreError::NoGeodeticCrs { crs: self.kind() })?;
        let altered = GeodeticCrs::new(
            ObjectProperties::from_name(geographic.properties().name()),
            geographic.datum().clone(),
            geographic.coordinate_system().with_angular_unit(unit),
        )?;
        self.with_geodetic_crs(&Arc::new(altered))
    }

    /// Adds a conversion after the projection of the CRS, for example an affine
    /// one. The vertical part of a compound CRS and the hub of a bound CRS stay.
    ///
    /// # Errors
    /// Returns [`CoreError::NotProjected`] if there is no projected CRS, and an
    /// error if the parts do not fit into a compound CRS.
    pub fn with_derived_conversion(
        &self,
        name: &str,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        if coordinate_system.kind() != CoordinateSystemKind::Cartesian {
            return Err(CoreError::UnsuitableCoordinateSystem {
                crs: super::CrsKind::DerivedProjected,
                system: coordinate_system.kind(),
            });
        }
        let (horizontal, vertical) = match self {
            Self::Compound(crs) => match crs.components() {
                [horizontal, vertical] => (horizontal.as_ref(), Some(vertical)),
                _ => (self, None),
            },
            _ => (self, None),
        };
        let (base, bound) = match horizontal {
            Self::Bound(bound) => (bound.base().as_ref(), Some(bound)),
            _ => (horizontal, None),
        };
        let Self::Projected(base) = base else {
            return Err(CoreError::NotProjected { crs: base.kind() });
        };
        let mut result = Self::from(DerivedProjectedCrs::new(
            ObjectProperties::from_name(name),
            base.clone(),
            conversion,
            coordinate_system,
        ));
        if let Some(bound) = bound {
            result = BoundCrs::new(
                ObjectProperties::default(),
                result,
                Arc::clone(bound.hub()),
                Arc::clone(bound.transformation()),
            )
            .into();
        }
        if let Some(vertical) = vertical {
            let name = format!(
                "{} + {}",
                result.properties().name(),
                vertical.properties().name()
            );
            result = CompoundCrs::new(
                ObjectProperties::from_name(&name),
                vec![Arc::new(result), Arc::clone(vertical)],
            )?
            .into();
        }
        Ok(result)
    }
}

impl ProjectedCrs {
    /// Returns the projection over a geographic 3D CRS, with the height axis of
    /// that CRS.
    ///
    /// [`Crs::promote_to_3d`] does the same if the 3D base is not at hand.
    ///
    /// # Errors
    /// Returns [`CoreError::NotGeographic3d`] if the base is not a geographic
    /// 3D CRS, and an error if the projection has fewer than 2 axes.
    pub fn with_3d_base(
        &self,
        name: &str,
        base: impl Into<Arc<GeodeticCrs>>,
    ) -> Result<Self, CoreError> {
        let base = base.into();
        let height = match base.coordinate_system().axes() {
            [_, _, height] if base.is_geographic() => height.clone(),
            _ => return Err(CoreError::NotGeographic3d),
        };
        let axes = self
            .coordinate_system()
            .axes()
            .iter()
            .take(2)
            .cloned()
            .chain([height])
            .collect();
        let system = CoordinateSystem::with_any_units(
            CoordinateSystemKind::Cartesian,
            ObjectProperties::default(),
            axes,
        )?;
        Self::new(
            ObjectProperties::from_name(name),
            base,
            Arc::clone(self.conversion()),
            system,
        )
    }
}

impl BoundCrs {
    /// Binds a vertical CRS to a geographic 3D CRS with a geoid grid.
    #[must_use]
    pub fn from_geoid_grid(
        base: impl Into<Arc<Crs>>,
        hub: impl Into<Arc<Crs>>,
        file_name: &str,
    ) -> Self {
        let (base, hub) = (base.into(), hub.into());
        let name = format!("unknown to {} ellipsoidal height", hub.properties().name());
        let transformation = Transformation::height_to_geographic_3d(
            ObjectProperties::new(name),
            Arc::clone(&base),
            Arc::clone(&hub),
            file_name,
        );
        Self::new(ObjectProperties::default(), base, hub, transformation)
    }
}
