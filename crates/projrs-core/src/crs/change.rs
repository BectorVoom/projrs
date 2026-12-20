// Upstream: PROJ/src/iso19111/crs.cpp

//! Makes a CRS with a changed name, base, or unit.

use std::sync::Arc;

use super::{BoundCrs, Common, CompoundCrs, Crs, GeodeticCrs, ProjectedCrs};
use crate::CoreError;
use crate::coordinate_system::CoordinateSystemKind;
use crate::metadata::Identifier;
use crate::object::ObjectProperties;
use crate::unit::UnitOfMeasure;

const DEPRECATED_SUFFIX: &str = " (deprecated)";
const PROMOTED_PREFIX: &str = "Promoted to 3D from ";

impl Crs {
    /// Returns the CRS with another name. The ending ` (deprecated)` is not part
    /// of the name, but marks the CRS as deprecated.
    #[must_use]
    pub fn with_name(&self, name: &str) -> Self {
        self.map_properties(|properties| match name.strip_suffix(DEPRECATED_SUFFIX) {
            Some(name) => properties.with_name(name).with_deprecated(true),
            None => properties.with_name(name),
        })
    }

    /// Returns the CRS with another identifier, which replaces all others.
    #[must_use]
    pub fn with_id(&self, id: Identifier) -> Self {
        self.map_properties(|properties| properties.replace_id(id))
    }

    fn map_properties(&self, change: impl FnOnce(ObjectProperties) -> ObjectProperties) -> Self {
        let mut crs = self.clone();
        let common = crs.common_mut();
        common.properties = change(std::mem::take(&mut common.properties));
        crs
    }

    /// Returns the CRS with another geodetic CRS inside.
    ///
    /// # Errors
    /// Returns an error if the new CRS does not fit into a compound CRS.
    pub fn with_geodetic_crs(&self, geodetic: &Arc<GeodeticCrs>) -> Result<Self, CoreError> {
        let common = || self.common().without_details();
        Ok(match self {
            Self::Geodetic(_) => Self::Geodetic(GeodeticCrs::clone(geodetic)),
            Self::Projected(crs) => with_base(crs, common(), geodetic).into(),
            Self::DerivedProjected(crs) => {
                let base = with_base(crs.base(), crs.base().common.without_details(), geodetic);
                crs.with_parts(common(), Arc::new(base), crs.coordinate_system().clone())
                    .into()
            }
            Self::Compound(crs) => {
                let components = crs
                    .components()
                    .iter()
                    .map(|crs| crs.with_geodetic_crs(geodetic).map(Arc::new))
                    .collect::<Result<_, _>>()?;
                CompoundCrs::new(common().properties, components)?.into()
            }
            _ => self.clone(),
        })
    }

    /// Returns the CRS with another unit on all axes that measure a length.
    ///
    /// # Errors
    /// Returns an error if the components of a compound CRS no longer fit.
    pub fn with_linear_unit(&self, unit: &UnitOfMeasure) -> Result<Self, CoreError> {
        let common = || self.common().without_details();
        Ok(match self {
            Self::Projected(crs) => crs
                .with_parts(
                    common(),
                    Arc::clone(crs.base()),
                    crs.coordinate_system().with_unit(unit),
                )
                .into(),
            Self::Geodetic(crs) if crs.is_geocentric() => crs
                .with_parts(common(), crs.coordinate_system().with_unit(unit))
                .into(),
            Self::Geodetic(crs)
                if crs.is_geographic() && crs.coordinate_system().axes().len() == 3 =>
            {
                crs.with_parts(common(), crs.coordinate_system().with_linear_unit(unit))
                    .into()
            }
            Self::Vertical(crs) => crs
                .with_parts(common(), crs.coordinate_system().with_unit(unit))
                .into(),
            Self::Engineering(crs)
                if matches!(
                    crs.coordinate_system().kind(),
                    CoordinateSystemKind::Cartesian | CoordinateSystemKind::Vertical
                ) =>
            {
                crs.with_parts(common(), crs.coordinate_system().with_unit(unit))
                    .into()
            }
            Self::DerivedProjected(crs) => {
                let system = crs.coordinate_system();
                let system = if system.kind() == CoordinateSystemKind::Cartesian {
                    system.with_unit(unit)
                } else {
                    system.clone()
                };
                crs.with_parts(common(), Arc::clone(crs.base()), system)
                    .into()
            }
            Self::Compound(crs) => {
                let components = crs
                    .components()
                    .iter()
                    .map(|crs| crs.with_linear_unit(unit).map(Arc::new))
                    .collect::<Result<_, _>>()?;
                CompoundCrs::new(common().properties, components)?.into()
            }
            Self::Bound(crs) => BoundCrs::new(
                common().properties,
                crs.base().with_linear_unit(unit)?,
                Arc::clone(crs.hub()),
                Arc::clone(crs.transformation()),
            )
            .into(),
            _ => self.clone(),
        })
    }

    /// The authority that defined the CRS, or the 2D CRS that it was made from.
    #[must_use]
    pub fn originating_authority(&self) -> Option<&str> {
        match self.properties().identifiers() {
            [id] => id.code_space(),
            [] => {
                let source = self.properties().remarks().strip_prefix(PROMOTED_PREFIX)?;
                source.split_once(':').map(|(authority, _)| authority)
            }
            _ => None,
        }
    }

    /// Allows a form of WKT 1 for this 3D CRS that the standard does not have.
    pub(super) fn allow_nonconformant_wkt1(&mut self) {
        self.mark_base(|common| common.allows_nonconformant_wkt1 = true);
    }

    /// Remembers the compound CRS that this 3D CRS was made from.
    pub(super) fn attach_original_compound(&mut self, compound: &Arc<CompoundCrs>) {
        self.mark_base(|common| common.original_compound = Some(Arc::clone(compound)));
    }

    /// Changes the CRS, or the base if it is bound.
    fn mark_base(&mut self, change: impl Fn(&mut Common)) {
        if let Self::Bound(bound) = self {
            let mut base = Self::clone(bound.base());
            base.mark_base(change);
            *bound = bound.with_base(base);
        } else {
            change(self.common_mut());
        }
    }
}

/// The text that tells where a 3D CRS comes from.
pub(super) fn promoted_remarks(properties: &ObjectProperties) -> String {
    remarks_about_origin(PROMOTED_PREFIX, properties)
}

/// The remarks after `prefix` and the identifier. Without exactly one identifier,
/// the remarks stay the same.
pub(super) fn remarks_about_origin(prefix: &str, properties: &ObjectProperties) -> String {
    let remarks = properties.remarks();
    let [id] = properties.identifiers() else {
        return remarks.to_owned();
    };
    let separator = if remarks.is_empty() { "" } else { ". " };
    format!(
        "{prefix}{}:{}{separator}{remarks}",
        id.code_space().unwrap_or_default(),
        id.code()
    )
}

fn with_base(crs: &ProjectedCrs, common: Common, base: &Arc<GeodeticCrs>) -> ProjectedCrs {
    crs.with_parts(common, Arc::clone(base), crs.coordinate_system().clone())
}
