// Upstream: PROJ/src/iso19111/crs.cpp

use std::sync::Arc;

use super::{Common, Crs, CrsSource, DatumRef, ProjectedCrs};
use crate::CoreError;
use crate::coordinate_system::{Axis, AxisDirection};
use crate::object::{Criterion, ObjectDomain, ObjectProperties};
use crate::unit::UnitOfMeasure;

/// The WKT 1 type of a vertical datum whose heights refer to the ellipsoid.
const ELLIPSOIDAL_HEIGHTS: &str = "2002";

/// Several CRSs together, such as a map projection and a height.
#[derive(Clone, Debug, PartialEq)]
pub struct CompoundCrs {
    pub(super) common: Common,
    components: Vec<Arc<Crs>>,
}

impl CompoundCrs {
    /// Creates a compound CRS.
    ///
    /// # Errors
    /// Returns an error if there are fewer than two components, or if the first
    /// two do not fit together.
    pub fn new(properties: ObjectProperties, components: Vec<Arc<Crs>>) -> Result<Self, CoreError> {
        check_components(&components)?;
        Ok(Self {
            common: Common::new(properties),
            components,
        })
    }

    /// Creates a compound CRS that is named after its components.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn from_components(components: Vec<Arc<Crs>>) -> Result<Self, CoreError> {
        let names: Vec<_> = components
            .iter()
            .map(|crs| match crs.properties().name() {
                "" => "unnamed",
                name => name,
            })
            .collect();
        Self::new(ObjectProperties::new(names.join(" + ")), components)
    }

    /// Creates a compound CRS, or a 3D CRS if the second component only adds a
    /// height above the ellipsoid.
    ///
    /// Definitions in WKT 1 write a 3D CRS this way.
    ///
    /// # Errors
    /// Returns an error if the components do not fit together.
    pub fn new_or_3d(
        properties: ObjectProperties,
        components: Vec<Arc<Crs>>,
        source: Option<&dyn CrsSource>,
    ) -> Result<Crs, CoreError> {
        if let [horizontal, height] = components.as_slice() {
            if let Some(crs) = merge_geographic_height(horizontal, height, source)? {
                return Ok(crs);
            }
            if let Some(crs) = merge_ellipsoidal_height(&properties, horizontal, height, source)? {
                return Ok(crs);
            }
        }
        Ok(Self::new(properties, components)?.into())
    }

    common_methods!();

    /// The components. There are at least two.
    #[must_use]
    pub fn components(&self) -> &[Arc<Crs>] {
        &self.components
    }
}

/// The CRS without its transformation to a hub.
fn without_bound(crs: &Crs) -> &Crs {
    match crs {
        Crs::Bound(bound) => bound.base(),
        _ => crs,
    }
}

/// Allows the combinations of OGC 18-005r5, section 9.2.
fn check_components(components: &[Arc<Crs>]) -> Result<(), CoreError> {
    let [first, second, ..] = components else {
        return Err(CoreError::TooFewComponents {
            count: components.len(),
        });
    };
    let first = without_bound(first);
    let second = without_bound(second);
    let axes = |crs: &Crs| {
        crs.coordinate_system()
            .map_or(0, |system| system.axes().len())
    };
    let is_height = match second {
        Crs::Vertical(_) => true,
        Crs::Engineering(_) => axes(second) == 1,
        _ => false,
    };
    let is_spatial = match first {
        Crs::Geodetic(geodetic) => {
            if geodetic.is_geographic() && axes(first) == 2 && is_height {
                return Ok(());
            }
            true
        }
        Crs::Projected(_) | Crs::DerivedProjected(_) => {
            if axes(first) == 2 && is_height {
                return Ok(());
            }
            true
        }
        Crs::Engineering(_) => {
            if axes(first) <= 2 && matches!(second, Crs::Vertical(_)) {
                return Ok(());
            }
            true
        }
        Crs::Vertical(_) => true,
        _ => false,
    };
    if is_spatial && matches!(second, Crs::Temporal(_) | Crs::Parametric(_)) {
        return Ok(());
    }
    Err(CoreError::UnsuitableComponents {
        first: first.kind(),
        second: second.kind(),
    })
}

/// Handles a geographic CRS in the place of the vertical one.
fn merge_geographic_height(
    horizontal: &Crs,
    height: &Crs,
    source: Option<&dyn CrsSource>,
) -> Result<Option<Crs>, CoreError> {
    let Crs::Geodetic(height) = height else {
        return Ok(None);
    };
    let base = match without_bound(horizontal) {
        Crs::Geodetic(crs) => crs,
        Crs::Projected(crs) => ProjectedCrs::base(crs),
        _ => return Ok(None),
    };
    let is_projected = matches!(without_bound(horizontal), Crs::Projected(_));
    if !height.is_geographic() || !is_projected && !base.is_geographic() {
        return Ok(None);
    }
    let height_2d = height.demote_geographic(None, source);
    if !base.is_equivalent_to(&height_2d, Criterion::Strict, None) {
        return Err(CoreError::DifferentGeographicCrs);
    }
    let mut crs = horizontal.promote_to_3d(None, source)?;
    crs.allow_nonconformant_wkt1();
    Ok(Some(crs))
}

/// Handles a vertical CRS whose heights refer to the ellipsoid.
fn merge_ellipsoidal_height(
    properties: &ObjectProperties,
    horizontal: &Arc<Crs>,
    height: &Arc<Crs>,
    source: Option<&dyn CrsSource>,
) -> Result<Option<Crs>, CoreError> {
    let Crs::Vertical(vertical) = &**height else {
        return Ok(None);
    };
    let (DatumRef::Datum(datum), [axis]) = (vertical.datum(), vertical.coordinate_system().axes())
    else {
        return Ok(None);
    };
    if datum.wkt1_type() != ELLIPSOIDAL_HEIGHTS {
        return Ok(None);
    }
    let mut name = horizontal.properties().name().to_owned();
    let is_usual_axis = axis.unit().is_equivalent_to(&UnitOfMeasure::METRE)
        && axis.direction() == AxisDirection::Up;
    if !is_usual_axis {
        name = format!("{name} ({})", vertical.properties().name());
    }
    let new_axis = Axis::new(
        ObjectProperties::new("Ellipsoidal height"),
        "h",
        axis.direction(),
        axis.unit().clone(),
    );
    let mut crs = horizontal.promote_with_axis(Some(&name), source, &new_axis)?;
    let first = match &**horizontal {
        Crs::Bound(bound) => bound.base(),
        _ => horizontal,
    };
    let original = CompoundCrs::new(
        properties.clone(),
        vec![Arc::clone(first), Arc::clone(height)],
    )?;
    crs.attach_original_compound(&Arc::new(original));
    Ok(Some(crs))
}
