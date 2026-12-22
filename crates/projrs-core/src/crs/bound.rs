// Upstream: PROJ/src/iso19111/crs.cpp

use std::sync::Arc;

use super::{Common, Crs, GeodeticCrs, VerticalCrs};
use crate::CoreError;
use crate::conversion::Transformation;
use crate::coordinate_system::{AxisDirection, CoordinateSystem};
use crate::datum::{GeodeticDatum, PrimeMeridian};
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::UnitOfMeasure;

/// A CRS together with its transformation to a hub, which is usually WGS 84.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundCrs {
    pub(super) common: Common,
    base: Arc<Crs>,
    hub: Arc<Crs>,
    transformation: Arc<Transformation>,
}

impl BoundCrs {
    /// Creates a bound CRS. Without a name in `properties`, it is named after
    /// its base.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        base: impl Into<Arc<Crs>>,
        hub: impl Into<Arc<Crs>>,
        transformation: impl Into<Arc<Transformation>>,
    ) -> Self {
        let base = base.into();
        let properties = if properties.name().is_empty() {
            properties.with_name(base.properties().name())
        } else {
            properties
        };
        Self {
            common: Common::new(properties),
            base,
            hub: hub.into(),
            transformation: transformation.into(),
        }
    }

    /// Creates a bound CRS from the values of `TOWGS84` in WKT 1. See
    /// [`Transformation::from_towgs84`].
    ///
    /// # Errors
    /// Returns an error if the number of values is wrong, or if the base contains
    /// no geodetic CRS.
    pub fn from_towgs84(base: impl Into<Arc<Crs>>, parameters: &[f64]) -> Result<Self, CoreError> {
        let base = base.into();
        let transformation = Transformation::from_towgs84(&base, parameters)?;
        let hub = Arc::clone(transformation.target_crs());
        Ok(Self::new(
            ObjectProperties::default(),
            base,
            hub,
            transformation,
        ))
    }

    /// Creates a bound CRS from a grid for the transformation to WGS 84.
    ///
    /// Such grids always use the meridian of Greenwich, so the transformation
    /// gets another source CRS if the base has a different one.
    #[must_use]
    pub fn from_nadgrids(base: impl Into<Arc<Crs>>, file_name: &str) -> Self {
        let base = base.into();
        let source = match base.geographic_crs() {
            Some(crs) if crs.prime_meridian().longitude().si_value() != 0.0 => {
                let system = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
                Arc::new(with_greenwich(crs, system).into())
            }
            Some(crs) => Arc::new(crs.clone().into()),
            None => Arc::clone(&base),
        };
        let name = format!("{} to WGS84", source.properties().name());
        let hub: Arc<Crs> = GeodeticCrs::epsg_4326().into();
        let transformation = Transformation::ntv2(
            ObjectProperties::new(name),
            source,
            Arc::clone(&hub),
            file_name,
        );
        Self::new(ObjectProperties::default(), base, hub, transformation)
    }

    common_methods!();

    /// The CRS of the coordinates.
    #[must_use]
    pub const fn base(&self) -> &Arc<Crs> {
        &self.base
    }

    /// The base CRS, which remembers this bound CRS. See
    /// [`Crs::canonical_bound_crs`].
    #[must_use]
    pub fn base_with_bound_crs(&self) -> Crs {
        let mut base = Crs::clone(&self.base);
        base.common_mut().canonical_bound = Some(Arc::new(self.clone()));
        base
    }

    /// The CRS that the transformation leads to.
    #[must_use]
    pub const fn hub(&self) -> &Arc<Crs> {
        &self.hub
    }

    /// The transformation to the hub.
    #[must_use]
    pub const fn transformation(&self) -> &Arc<Transformation> {
        &self.transformation
    }

    /// Returns whether the hub has a name. Case does not matter.
    pub(crate) fn is_hub_named(&self, name: &str) -> bool {
        self.hub.properties().name().eq_ignore_ascii_case(name)
    }

    /// The grid with the height of the geoid, if the hub is WGS 84 or
    /// `geographic`, the horizontal part of the same compound CRS.
    pub(crate) fn vertical_grids(&self, geographic: Option<&GeodeticCrs>) -> Option<&str> {
        self.vertical_grids_named(geographic.map(|crs| crs.properties().name()))
    }

    /// The grid with the height of the geoid, if the hub is WGS 84 or the
    /// horizontal part of the same compound CRS, given by name.
    pub(crate) fn vertical_grids_named(&self, geographic_name: Option<&str>) -> Option<&str> {
        let is_known_hub = self.is_hub_named("WGS 84")
            || geographic_name.is_some_and(|name| self.is_hub_named(name));
        if is_known_hub && matches!(*self.base, Crs::Vertical(_)) {
            self.transformation.geoid_grids()
        } else {
            None
        }
    }

    /// The same hub and transformation for another base. The result is named
    /// after it.
    pub(super) fn with_base(&self, base: Crs) -> Self {
        Self::new(
            ObjectProperties::default(),
            base,
            Arc::clone(&self.hub),
            Arc::clone(&self.transformation),
        )
    }
}

fn with_greenwich(crs: &GeodeticCrs, coordinate_system: CoordinateSystem) -> GeodeticCrs {
    let name =
        |name: &str| ObjectProperties::new(format!("{name} (with Greenwich prime meridian)"));
    let datum = crs.single_datum();
    GeodeticCrs::known(
        name(crs.properties().name()),
        GeodeticDatum::new(
            name(datum.properties().name()),
            datum.ellipsoid().clone(),
            PrimeMeridian::greenwich(),
        ),
        coordinate_system,
    )
}

/// The CRS from which the transformation of a bound CRS starts: a geographic CRS
/// with the meridian of Greenwich, or a height in metres.
pub(crate) fn transformation_source(base: &Crs, hub: &Crs) -> Result<Crs, CoreError> {
    if !matches!(hub, Crs::Geodetic(crs) if crs.is_geographic()) {
        return Ok(base.clone());
    }
    if let Some(crs) = base.geographic_crs() {
        let is_greenwich = crs.prime_meridian().longitude().si_value() == 0.0;
        return Ok(if is_greenwich || crs.datum().as_datum().is_none() {
            crs.clone().into()
        } else {
            with_greenwich(crs, crs.coordinate_system().clone()).into()
        });
    }
    let Crs::Vertical(vertical) = base else {
        return Err(CoreError::NoGeodeticCrs { crs: base.kind() });
    };
    let is_metre_up = vertical
        .coordinate_system()
        .axes()
        .first()
        .is_some_and(|axis| {
            *axis.unit() == UnitOfMeasure::METRE && axis.direction() == AxisDirection::Up
        });
    if is_metre_up {
        return Ok(base.clone());
    }
    let name = vertical.properties().name();
    let name = name.strip_suffix(" (ftUS)").unwrap_or(name);
    let name = name.strip_suffix(" depth").unwrap_or(name);
    let suffix = if name.ends_with(" height") {
        ""
    } else {
        " height"
    };
    VerticalCrs::new(
        ObjectProperties::new(format!("{name}{suffix}")),
        vertical.datum().clone(),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .map(Crs::from)
}
