// Upstream: PROJ/src/iso19111/crs.cpp

//! Adds a height above the ellipsoid to a CRS, or removes it.

use std::sync::Arc;

use super::change::promoted_remarks;
use super::{BoundCrs, Common, Crs, CrsSource, GeodeticCrs, ProjectedCrs};
use crate::CoreError;
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::object::{AliasSource, Criterion, ObjectDomain, ObjectProperties};
use crate::unit::UnitOfMeasure;

type Source<'a> = Option<&'a dyn CrsSource>;

fn aliases(source: Source<'_>) -> Option<&dyn AliasSource> {
    source.map(|source| source as &dyn AliasSource)
}

impl Crs {
    /// Returns the CRS with a height above the ellipsoid.
    ///
    /// A CRS that has a height, or that cannot have one, stays the same. If
    /// `source` has the 3D form of a geographic CRS, it is used. Without
    /// `new_name`, the name stays the same.
    ///
    /// # Errors
    /// Returns an error if the axes of the new CRS do not fit together.
    pub fn promote_to_3d(
        &self,
        new_name: Option<&str>,
        source: Option<&dyn CrsSource>,
    ) -> Result<Self, CoreError> {
        // The coordinates of a bound CRS are those of its base.
        let crs = match self {
            Self::Bound(bound) => bound.base(),
            _ => self,
        };
        let axis = match crs {
            Self::Projected(crs) => default_height(crs.coordinate_system()),
            Self::DerivedProjected(crs)
                if crs.coordinate_system().kind() == CoordinateSystemKind::Cartesian =>
            {
                default_height(crs.coordinate_system())
            }
            Self::Engineering(crs) => Axis::new(
                ObjectProperties::new("Up"),
                "Z",
                AxisDirection::Up,
                first_unit(crs.coordinate_system()),
            ),
            _ => ellipsoidal_height(UnitOfMeasure::METRE),
        };
        self.promote_with_axis(new_name, source, &axis)
    }

    /// As [`Self::promote_to_3d`], with a given height axis.
    pub(super) fn promote_with_axis(
        &self,
        new_name: Option<&str>,
        source: Source<'_>,
        axis: &Axis,
    ) -> Result<Self, CoreError> {
        Ok(match self {
            Self::Geodetic(crs) => crs.promote(new_name, source, axis)?.into(),
            Self::Projected(crs) => crs.promote(new_name, source, axis)?.into(),
            Self::DerivedProjected(crs) => match crs.coordinate_system().axes() {
                [first, second] => {
                    let system = system_3d(CoordinateSystemKind::Cartesian, first, second, axis)?;
                    let base = crs.base();
                    let base =
                        base.promote(None, source, &default_height(base.coordinate_system()))?;
                    crs.with_parts(promoted(&crs.common, new_name), Arc::new(base), system)
                        .into()
                }
                _ => self.clone(),
            },
            Self::Engineering(crs) => match crs.coordinate_system().axes() {
                [first, second] => {
                    let system = system_3d(CoordinateSystemKind::Cartesian, first, second, axis)?;
                    crs.with_parts(promoted(&crs.common, new_name), system)
                        .into()
                }
                _ => self.clone(),
            },
            Self::Bound(crs) => {
                let base = crs.base().promote_with_axis(new_name, source, axis)?;
                if crs.transformation().towgs84_parameters().is_none() {
                    return Ok(crs.with_base(base).into());
                }
                let hub = crs.hub().promote_to_3d(None, source)?;
                let transformation = crs.transformation().promote_to_3d(source)?;
                let common = promoted(&crs.common, new_name);
                let mut bound = BoundCrs::new(common.properties, base, hub, transformation);
                bound.common.domains = common.domains;
                bound.into()
            }
            Self::Vertical(_) | Self::Temporal(_) | Self::Parametric(_) | Self::Compound(_) => {
                self.clone()
            }
        })
    }

    /// Returns the CRS without a height.
    ///
    /// A compound CRS becomes its first component. A CRS without a height stays
    /// the same. If `source` has the 2D form of a geographic CRS, it is used.
    /// Without `new_name`, the name stays the same.
    ///
    /// # Errors
    /// Returns an error if the axes of the new CRS do not fit together.
    pub fn demote_to_2d(
        &self,
        new_name: Option<&str>,
        source: Option<&dyn CrsSource>,
    ) -> Result<Self, CoreError> {
        Ok(match self {
            Self::Geodetic(crs) => crs.demote(new_name, source)?.into(),
            Self::Projected(crs) => crs.demote(new_name, source)?.into(),
            Self::DerivedProjected(crs) => match crs.coordinate_system().axes() {
                [first, second, _] => {
                    let system = system_2d(CoordinateSystemKind::Cartesian, first, second)?;
                    let base = crs.base().demote(None, source)?;
                    crs.with_parts(demoted(&crs.common, new_name), Arc::new(base), system)
                        .into()
                }
                _ => self.clone(),
            },
            Self::Engineering(crs) => match crs.coordinate_system().axes() {
                [first, second, _] => {
                    let system = system_2d(CoordinateSystemKind::Cartesian, first, second)?;
                    crs.with_parts(demoted(&crs.common, new_name), system)
                        .into()
                }
                _ => self.clone(),
            },
            Self::Bound(crs) => {
                let base = crs.base().demote_to_2d(new_name, source)?;
                if crs.transformation().towgs84_parameters().is_none() {
                    return Ok(crs.with_base(base).into());
                }
                BoundCrs::new(
                    ObjectProperties::default(),
                    base,
                    crs.hub().demote_to_2d(None, source)?,
                    crs.transformation().demote_to_2d(source)?,
                )
                .into()
            }
            Self::Compound(crs) => match crs.components().first() {
                Some(first) => Self::clone(first),
                None => self.clone(),
            },
            Self::Vertical(_) | Self::Temporal(_) | Self::Parametric(_) => self.clone(),
        })
    }
}

impl GeodeticCrs {
    fn promote(
        &self,
        new_name: Option<&str>,
        source: Source<'_>,
        axis: &Axis,
    ) -> Result<Self, CoreError> {
        let [first, second] = self.coordinate_system().axes() else {
            return Ok(self.clone());
        };
        if !self.is_geographic() {
            return Ok(self.clone());
        }
        if self.base().is_none()
            && let Some(found) = self.find_with_axes(source, 3)
            && matches!(
                found.coordinate_system().axes(),
                [_, _, height] if height.is_equivalent_to(axis, Criterion::Equivalent)
            )
            && self.is_2d_part_of(&found, aliases(source))
        {
            return Ok(found);
        }
        let system = system_3d(CoordinateSystemKind::Ellipsoidal, first, second, axis)?;
        let common = promoted(&self.common, new_name);
        Ok(match self.base() {
            Some(base) => {
                let base = base.promote(None, source, &ellipsoidal_height(UnitOfMeasure::METRE))?;
                self.with_base(common, base, system)
            }
            None => self.with_parts(common, system),
        })
    }

    /// Looks for the CRS of the same name with another number of axes. EPSG gives
    /// the 2D and the 3D form the same name.
    fn find_with_axes(&self, source: Source<'_>, axes: usize) -> Option<Self> {
        let [id] = self.properties().identifiers() else {
            return None;
        };
        source?.geographic_crs(id.code_space()?, self.properties().name(), axes)
    }

    fn demote(&self, new_name: Option<&str>, source: Source<'_>) -> Result<Self, CoreError> {
        match (self.base(), self.coordinate_system().axes()) {
            (Some(base), [first, second, _]) if self.is_geographic() => {
                let system = system_2d(CoordinateSystemKind::Ellipsoidal, first, second)?;
                let base = base.demote(None, source)?;
                Ok(self.with_base(demoted(&self.common, new_name), base, system))
            }
            _ => Ok(self.demote_geographic(new_name, source)),
        }
    }

    /// Returns the CRS without a height. The result is never a derived CRS.
    pub(super) fn demote_geographic(&self, new_name: Option<&str>, source: Source<'_>) -> Self {
        let [first, second, _] = self.coordinate_system().axes() else {
            return self.clone();
        };
        if !self.is_geographic() {
            return self.clone();
        }
        if let Some(found) = self.find_with_axes(source, 2)
            && found.is_2d_part_of(self, aliases(source))
        {
            return found;
        }
        match system_2d(CoordinateSystemKind::Ellipsoidal, first, second) {
            Ok(system) => self.with_parts(demoted(&self.common, new_name), system),
            Err(_) => self.clone(),
        }
    }
}

impl ProjectedCrs {
    fn promote(
        &self,
        new_name: Option<&str>,
        source: Source<'_>,
        axis: &Axis,
    ) -> Result<Self, CoreError> {
        let [first, second] = self.coordinate_system().axes() else {
            return Ok(self.clone());
        };
        let height = ellipsoidal_height(UnitOfMeasure::METRE);
        let base = self.base().promote(None, source, &height)?;
        let system = system_3d(CoordinateSystemKind::Cartesian, first, second, axis)?;
        Ok(self.with_parts(promoted(&self.common, new_name), Arc::new(base), system))
    }

    fn demote(&self, new_name: Option<&str>, source: Source<'_>) -> Result<Self, CoreError> {
        let [first, second, _] = self.coordinate_system().axes() else {
            return Ok(self.clone());
        };
        // As upstream, this turns a derived base into one that is not derived.
        let base = self.base().demote_geographic(None, source);
        let system = system_2d(CoordinateSystemKind::Cartesian, first, second)?;
        Ok(self.with_parts(demoted(&self.common, new_name), Arc::new(base), system))
    }
}

fn first_unit(system: &CoordinateSystem) -> UnitOfMeasure {
    system
        .axes()
        .first()
        .map_or(UnitOfMeasure::METRE, |axis| axis.unit().clone())
}

/// A height in the unit of the horizontal axes.
fn default_height(system: &CoordinateSystem) -> Axis {
    ellipsoidal_height(first_unit(system))
}

fn ellipsoidal_height(unit: UnitOfMeasure) -> Axis {
    Axis::new(
        ObjectProperties::new("Ellipsoidal height"),
        "h",
        AxisDirection::Up,
        unit,
    )
}

fn system_3d(
    kind: CoordinateSystemKind,
    first: &Axis,
    second: &Axis,
    height: &Axis,
) -> Result<CoordinateSystem, CoreError> {
    let axes = vec![first.clone(), second.clone(), height.clone()];
    CoordinateSystem::new(kind, ObjectProperties::default(), axes)
}

fn system_2d(
    kind: CoordinateSystemKind,
    first: &Axis,
    second: &Axis,
) -> Result<CoordinateSystem, CoreError> {
    let axes = vec![first.clone(), second.clone()];
    CoordinateSystem::new(kind, ObjectProperties::default(), axes)
}

fn chosen_name<'a>(common: &'a Common, new_name: Option<&'a str>) -> &'a str {
    new_name
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| common.properties.name())
}

/// The properties of a CRS with an added height. The area stays the same, but the
/// scope might promise too much.
fn promoted(common: &Common, new_name: Option<&str>) -> Common {
    let domains = common
        .domains
        .iter()
        .filter_map(|domain| {
            let extent = domain.domain_of_validity()?.clone();
            Some(ObjectDomain::new(None, Some(extent)))
        })
        .collect();
    let properties = ObjectProperties::new(chosen_name(common, new_name))
        .with_remarks(promoted_remarks(&common.properties));
    Common::with_domains(properties, domains)
}

fn demoted(common: &Common, new_name: Option<&str>) -> Common {
    Common::named(chosen_name(common, new_name))
}
