// Upstream: PROJ/src/iso19111/crs.cpp

//! Finds out whether two CRSs give the same coordinates.

use super::{
    BoundCrs, Common, CompoundCrs, Crs, DatumRef, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs,
    ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use crate::coordinate_system::{
    Axis, AxisDirection, AxisOrder, CoordinateSystem, CoordinateSystemKind,
};
use crate::datum::{Datum, GeodeticDatum, ParametricDatum, TemporalDatum, VerticalDatum};
use crate::object::{AliasSource, Criterion};

type Aliases<'a> = Option<&'a dyn AliasSource>;

/// `GeoPackage` uses this name for coordinates without a known datum.
const UNDEFINED_GEOGRAPHIC: &str = "Undefined geographic SRS";

/// Axis order only matters for geographic CRSs.
fn without_axis_order(criterion: Criterion) -> Criterion {
    match criterion {
        Criterion::EquivalentExceptAxisOrder => Criterion::Equivalent,
        _ => criterion,
    }
}

fn has_same_name(a: &Common, b: &Common, criterion: Criterion) -> bool {
    criterion != Criterion::Strict || a.properties.is_equivalent_to(&b.properties, criterion)
}

trait CompareDatum {
    fn is_same(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool;
}

impl CompareDatum for GeodeticDatum {
    fn is_same(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        self.is_equivalent_to(other, criterion, aliases)
    }
}

impl CompareDatum for VerticalDatum {
    fn is_same(&self, other: &Self, criterion: Criterion, _: Aliases<'_>) -> bool {
        self.is_equivalent_to(other, criterion)
    }
}

impl CompareDatum for TemporalDatum {
    fn is_same(&self, other: &Self, criterion: Criterion, _: Aliases<'_>) -> bool {
        self.is_equivalent_to(other, criterion)
    }
}

impl CompareDatum for ParametricDatum {
    fn is_same(&self, other: &Self, criterion: Criterion, _: Aliases<'_>) -> bool {
        self.is_equivalent_to(other, criterion)
    }
}

/// Types that can stand in an ensemble.
trait FromDatum: CompareDatum {
    fn from_datum(datum: &Datum) -> Option<&Self>;
}

impl FromDatum for GeodeticDatum {
    fn from_datum(datum: &Datum) -> Option<&Self> {
        match datum {
            Datum::Geodetic(datum) => Some(datum),
            _ => None,
        }
    }
}

impl FromDatum for VerticalDatum {
    fn from_datum(datum: &Datum) -> Option<&Self> {
        match datum {
            Datum::Vertical(datum) => Some(datum),
            _ => None,
        }
    }
}

impl<D: FromDatum> CompareDatum for DatumRef<D> {
    fn is_same(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        match (self, other) {
            (Self::Datum(a), Self::Datum(b)) => return a.is_same(b, criterion, aliases),
            (Self::Ensemble(a), Self::Ensemble(b)) => {
                if !a.is_equivalent_to(b, criterion) {
                    return false;
                }
            }
            _ if criterion == Criterion::Strict => return false,
            _ => {}
        }
        // Also accepts an ensemble and the single datum that it stands for.
        criterion == Criterion::Strict
            || with_single(self, |a| {
                with_single(other, |b| a.is_same(b, criterion, aliases))
            })
    }
}

/// Runs `check` with the datum, or with one that stands for the ensemble.
fn with_single<D: FromDatum>(datum: &DatumRef<D>, check: impl FnOnce(&D) -> bool) -> bool {
    match datum {
        DatumRef::Datum(datum) => check(datum),
        DatumRef::Ensemble(ensemble) => D::from_datum(&ensemble.as_datum()).is_some_and(check),
    }
}

/// The parts that all CRSs with axes have.
struct Parts<'a, D> {
    common: &'a Common,
    datum: &'a D,
    system: &'a CoordinateSystem,
}

impl<D: CompareDatum> Parts<'_, D> {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        has_same_name(self.common, other.common, criterion)
            && self.datum.is_same(other.datum, criterion, aliases)
            && self.system.is_equivalent_to(other.system, criterion)
            // Upstream does not compare two extensions with each other.
            && self.common.proj_extension.is_empty() == other.common.proj_extension.is_empty()
    }
}

macro_rules! parts {
    ($crs:expr, $datum:expr) => {
        Parts {
            common: &$crs.common,
            datum: $datum,
            system: $crs.coordinate_system(),
        }
    };
}

/// Compares two CRSs that are derived from others, or returns `None` if only one
/// is derived or neither is.
macro_rules! compare_derived {
    ($a:expr, $b:expr, $criterion:expr, $aliases:expr) => {
        match ($a.base(), $b.base(), $a.conversion(), $b.conversion()) {
            (Some(base), Some(other_base), Some(conversion), Some(other_conversion)) => Some(
                base.is_equivalent_to(other_base, $criterion, $aliases)
                    && conversion
                        .is_equivalent_to(other_conversion, without_axis_order($criterion)),
            ),
            _ => None,
        }
    };
}

impl GeodeticCrs {
    /// Compares two CRSs. `aliases` helps to recognize different names of the
    /// same datum.
    #[must_use]
    pub fn is_equivalent_to(
        &self,
        other: &Self,
        criterion: Criterion,
        aliases: Option<&dyn AliasSource>,
    ) -> bool {
        if self.is_geographic() != other.is_geographic() {
            return false;
        }
        let standard = without_axis_order(criterion);
        let is_same = |system: &CoordinateSystem| {
            let parts = Parts {
                system,
                ..parts!(self, self.datum())
            };
            parts.is_equivalent_to(&parts!(other, other.datum()), standard, aliases)
        };
        match (self.base(), other.base()) {
            (Some(base), Some(other_base)) => {
                return is_same(self.coordinate_system())
                    && base.is_equivalent_to(other_base, criterion, aliases)
                    && match (self.conversion(), other.conversion()) {
                        (Some(a), Some(b)) => a.is_equivalent_on(
                            Some(base.ellipsoid()),
                            b,
                            Some(other_base.ellipsoid()),
                            standard,
                        ),
                        _ => false,
                    };
            }
            (None, None) => {}
            _ => return false,
        }
        if is_same(self.coordinate_system()) {
            let (name, other_name) = (self.properties().name(), other.properties().name());
            let is_undefined = name == UNDEFINED_GEOGRAPHIC || other_name == UNDEFINED_GEOGRAPHIC;
            return !self.is_geographic() || !is_undefined || name == other_name;
        }
        criterion == Criterion::EquivalentExceptAxisOrder
            && with_swapped_axes(self.coordinate_system()).is_some_and(|system| is_same(&system))
    }
}

/// Swaps latitude and longitude, if the axes have one of the usual orders.
fn with_swapped_axes(system: &CoordinateSystem) -> Option<CoordinateSystem> {
    let angular = system.axes().first()?.unit().clone();
    let linear = || Some(system.axes().get(2)?.unit().clone());
    Some(match system.axis_order() {
        AxisOrder::LongitudeLatitude => CoordinateSystem::latitude_longitude(angular),
        AxisOrder::LatitudeLongitude => CoordinateSystem::longitude_latitude(angular),
        AxisOrder::LongitudeLatitudeHeight => {
            CoordinateSystem::latitude_longitude_height(angular, linear()?)
        }
        AxisOrder::LatitudeLongitudeHeight => {
            CoordinateSystem::longitude_latitude_height(angular, linear()?)
        }
        AxisOrder::Other => return None,
    })
}

impl ProjectedCrs {
    /// Compares two CRSs. `aliases` helps to recognize different names of the
    /// same datum.
    #[must_use]
    pub fn is_equivalent_to(
        &self,
        other: &Self,
        criterion: Criterion,
        aliases: Option<&dyn AliasSource>,
    ) -> bool {
        let has_implicit_axes = self.base().has_implicit_axes() || other.base().has_implicit_axes();
        // If the axes of a base CRS were not given, their order means nothing.
        let criterion = if criterion == Criterion::Equivalent && has_implicit_axes {
            Criterion::EquivalentExceptAxisOrder
        } else {
            criterion
        };
        let standard = without_axis_order(criterion);
        parts!(self, self.base().datum()).is_equivalent_to(
            &parts!(other, other.base().datum()),
            standard,
            aliases,
        ) && self
            .base()
            .is_equivalent_to(other.base(), criterion, aliases)
            && self.conversion().is_equivalent_on(
                Some(self.base().ellipsoid()),
                other.conversion(),
                Some(other.base().ellipsoid()),
                standard,
            )
    }
}

impl DerivedProjectedCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        let standard = without_axis_order(criterion);
        parts!(self, self.base().base().datum()).is_equivalent_to(
            &parts!(other, other.base().base().datum()),
            standard,
            aliases,
        ) && self
            .base()
            .is_equivalent_to(other.base(), criterion, aliases)
            && self
                .conversion()
                .is_equivalent_to(other.conversion(), standard)
    }
}

impl VerticalCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        parts!(self, self.datum()).is_equivalent_to(
            &parts!(other, other.datum()),
            criterion,
            aliases,
        ) && compare_derived!(self, other, criterion, aliases)
            .unwrap_or(self.base().is_none() && other.base().is_none())
    }
}

// Upstream accepts a derived CRS on the right side of a CRS that is not derived,
// but only for the kinds below.

impl TemporalCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        parts!(self, &**self.datum()).is_equivalent_to(
            &parts!(other, &**other.datum()),
            criterion,
            aliases,
        ) && compare_derived!(self, other, criterion, aliases).unwrap_or(self.base().is_none())
    }
}

impl ParametricCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        parts!(self, &**self.datum()).is_equivalent_to(
            &parts!(other, &**other.datum()),
            criterion,
            aliases,
        ) && compare_derived!(self, other, criterion, aliases).unwrap_or(self.base().is_none())
    }
}

impl EngineeringCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        if !has_same_name(&self.common, &other.common, criterion)
            || !self.datum().is_equivalent_to(other.datum(), criterion)
        {
            return false;
        }
        let (system, other_system) = (self.coordinate_system(), other.coordinate_system());
        let is_same_system = system.is_equivalent_to(other_system, criterion);
        match (
            self.base(),
            other.base(),
            self.conversion(),
            other.conversion(),
        ) {
            (None, ..) => {
                is_same_system
                    || criterion != Criterion::Strict && are_plain_axes(system, other_system)
            }
            (Some(base), Some(other_base), Some(a), Some(b)) => {
                is_same_system
                    && self.proj_extension().is_empty() == other.proj_extension().is_empty()
                    && base.is_equivalent_to(other_base, criterion)
                    && a.is_equivalent_to(b, without_axis_order(criterion))
            }
            _ => false,
        }
    }
}

/// `GeoPackage` and `GeoTIFF` describe a plane without a datum in different ways:
/// as X and Y without a direction, and as easting and northing.
fn are_plain_axes(a: &CoordinateSystem, b: &CoordinateSystem) -> bool {
    let ([a1, a2], [b1, b2]) = (a.axes(), b.axes()) else {
        return false;
    };
    let is_unspecified = |axis: &Axis| axis.direction() == AxisDirection::Unspecified;
    let are_xy_and_en = |x: &Axis, y: &Axis, easting: &Axis, northing: &Axis| {
        x.properties().name() == "X"
            && y.properties().name() == "Y"
            && easting.properties().name() == "Easting"
            && northing.properties().name() == "Northing"
    };
    a.kind() == CoordinateSystemKind::Cartesian
        && b.kind() == CoordinateSystemKind::Cartesian
        && (is_unspecified(a1) && is_unspecified(a2) || is_unspecified(b1) && is_unspecified(b2))
        && (are_xy_and_en(a1, a2, b1, b2) || are_xy_and_en(b1, b2, a1, a2))
}

impl CompoundCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        has_same_name(&self.common, &other.common, criterion)
            && self.components().len() == other.components().len()
            && self
                .components()
                .iter()
                .zip(other.components())
                .all(|(a, b)| a.is_equivalent_to(b, criterion, aliases))
    }
}

impl BoundCrs {
    fn is_equivalent_to(&self, other: &Self, criterion: Criterion, aliases: Aliases<'_>) -> bool {
        has_same_name(&self.common, &other.common, criterion)
            && self
                .base()
                .is_equivalent_to(other.base(), criterion, aliases)
            && self.hub().is_equivalent_to(other.hub(), criterion, aliases)
            && self
                .transformation()
                .is_equivalent_to(other.transformation(), without_axis_order(criterion))
    }
}

impl Crs {
    /// Compares two CRSs. CRSs of different kinds are never equivalent.
    ///
    /// `aliases` helps to recognize different names of the same datum.
    #[must_use]
    pub fn is_equivalent_to(
        &self,
        other: &Self,
        criterion: Criterion,
        aliases: Option<&dyn AliasSource>,
    ) -> bool {
        match (self, other) {
            (Self::Geodetic(a), Self::Geodetic(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Projected(a), Self::Projected(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::DerivedProjected(a), Self::DerivedProjected(b)) => {
                a.is_equivalent_to(b, criterion, aliases)
            }
            (Self::Vertical(a), Self::Vertical(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Temporal(a), Self::Temporal(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Engineering(a), Self::Engineering(b)) => a.is_equivalent_to(b, criterion),
            (Self::Parametric(a), Self::Parametric(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Compound(a), Self::Compound(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Bound(a), Self::Bound(b)) => a.is_equivalent_to(b, criterion, aliases),
            _ => false,
        }
    }
}
