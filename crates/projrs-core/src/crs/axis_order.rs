// Upstream: PROJ/src/iso19111/crs.cpp

//! Puts the axis that points east first, as most software for maps expects.

use std::sync::Arc;

use super::change::remarks_about_origin;
use super::{Common, CompoundCrs, Crs};
use crate::CoreError;
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::object::ObjectProperties;
use crate::unit::UnitOfMeasure;

const NORMALIZED: &str = " (with axis order normalized for visualization)";
const REVERSED: &str = " (with axis order reversed)";
const REVERSED_REMARKS: &str = "Axis order reversed compared to ";

impl Crs {
    /// Returns whether [`Self::normalize_axis_order`] would swap the first two
    /// axes.
    #[must_use]
    pub fn needs_axis_swap(&self) -> bool {
        let has_order = match self {
            Self::Compound(crs) => {
                return crs
                    .components()
                    .first()
                    .is_some_and(|crs| crs.needs_axis_swap());
            }
            Self::Geodetic(crs) => crs.is_geographic(),
            Self::Projected(_) | Self::DerivedProjected(_) => true,
            Self::Engineering(crs) => {
                crs.coordinate_system().kind() == CoordinateSystemKind::Cartesian
            }
            _ => false,
        };
        has_order
            && matches!(
                self.coordinate_system().map(CoordinateSystem::axes),
                Some([first, second, ..]) if is_northing_first(first, second)
            )
    }

    /// Returns the CRS with longitude before latitude, or easting before
    /// northing.
    ///
    /// # Errors
    /// Returns an error if the axes of the new CRS do not fit together.
    pub fn normalize_axis_order(&self) -> Result<Self, CoreError> {
        match self {
            Self::Bound(crs) => Ok(crs.with_base(crs.base().normalize_axis_order()?).into()),
            _ if self.needs_axis_swap() => self.swap_axes(NORMALIZED),
            _ => Ok(self.clone()),
        }
    }

    /// Returns the CRS with its first two axes swapped.
    ///
    /// # Errors
    /// Returns an error if the CRS has no horizontal axes.
    pub fn reverse_axis_order(&self) -> Result<Self, CoreError> {
        self.swap_axes(REVERSED)
    }

    /// Swaps the first two axes, also if they are in the usual order already.
    /// The name tells that the order is normalized.
    pub(crate) fn swap_axes_for_visualization(&self) -> Result<Self, CoreError> {
        self.swap_axes(NORMALIZED)
    }

    fn swap_axes(&self, suffix: &str) -> Result<Self, CoreError> {
        let common = self.common();
        let error = CoreError::NoAxisOrder { crs: self.kind() };
        Ok(match self {
            Self::Compound(crs) => {
                let [first, others @ ..] = crs.components() else {
                    return Err(error);
                };
                let mut components = vec![Arc::new(first.swap_axes(suffix)?)];
                components.extend(others.iter().cloned());
                let names: Vec<_> = components
                    .iter()
                    .map(|crs| crs.properties().name())
                    .collect();
                let common = swapped_common(common, names.join(" + "));
                let mut crs = CompoundCrs::new(common.properties, components)?;
                crs.common.domains = common.domains;
                crs.into()
            }
            Self::Geodetic(crs) if crs.is_geographic() => crs
                .with_parts(swapped(common, suffix), swap(crs.coordinate_system())?)
                .into(),
            Self::Projected(crs) => crs
                .with_parts(
                    swapped(common, suffix),
                    Arc::clone(crs.base()),
                    swap(crs.coordinate_system())?,
                )
                .into(),
            Self::DerivedProjected(crs) => {
                let system = swap(&crs.coordinate_system().as_cartesian()?)?;
                crs.with_parts(swapped(common, suffix), Arc::clone(crs.base()), system)
                    .into()
            }
            Self::Engineering(crs)
                if crs.coordinate_system().kind() == CoordinateSystemKind::Cartesian =>
            {
                crs.with_axes(swapped(common, suffix), swap(crs.coordinate_system())?)
                    .into()
            }
            _ => return Err(error),
        })
    }
}

impl CoordinateSystem {
    /// The same axes in a Cartesian system.
    fn as_cartesian(&self) -> Result<Self, CoreError> {
        Self::new(
            CoordinateSystemKind::Cartesian,
            ObjectProperties::default(),
            self.axes().to_vec(),
        )
    }
}

fn swap(system: &CoordinateSystem) -> Result<CoordinateSystem, CoreError> {
    let mut axes = system.axes().to_vec();
    if let [first, second, ..] = axes.as_mut_slice() {
        std::mem::swap(first, second);
    }
    CoordinateSystem::new(system.kind(), ObjectProperties::default(), axes)
}

fn is_northing_first(first: &Axis, second: &Axis) -> bool {
    use AxisDirection::{East, North, South};
    let follow_meridians = |a: f64, b: f64| {
        let is_at = |axis: &Axis, degrees: f64| {
            axis.meridian().is_some_and(|meridian| {
                (meridian.convert_to(&UnitOfMeasure::DEGREE) - degrees).abs() < 1e-10
            })
        };
        is_at(first, a) && is_at(second, b)
    };
    match (first.direction(), second.direction()) {
        (North, East) => true,
        // EPSG:32661, "WGS 84 / UPS North (N,E)"
        (South, South) => follow_meridians(180.0, 90.0),
        // EPSG:32761, "WGS 84 / UPS South (N,E)", and EPSG:5482, "RSRGD2000 /
        // RSPS2000"
        (North, North) => follow_meridians(0.0, 90.0) || follow_meridians(180.0, -90.0),
        _ => false,
    }
}

/// Swapping the axes twice gives the original name.
fn swapped(common: &Common, suffix: &str) -> Common {
    let name = common.properties.name();
    let name = match name
        .strip_suffix(NORMALIZED)
        .or_else(|| name.strip_suffix(REVERSED))
    {
        Some(original) => original.to_owned(),
        None => format!("{name}{suffix}"),
    };
    swapped_common(common, name)
}

fn swapped_common(common: &Common, name: String) -> Common {
    let old = &common.properties;
    // Upstream drops remarks that already tell about a swap.
    let is_repeated = old.identifiers().len() == 1 && old.remarks().starts_with(REVERSED_REMARKS);
    let remarks = if is_repeated {
        String::new()
    } else {
        remarks_about_origin(REVERSED_REMARKS, old)
    };
    Common::with_domains(
        ObjectProperties::new(name).with_remarks(remarks),
        common.domains.clone(),
    )
}
