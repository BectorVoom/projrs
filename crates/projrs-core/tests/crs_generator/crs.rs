//! Random CRSs of every kind.

use std::sync::Arc;

use projrs_core::conversion::{HelmertConvention, Transformation};
use projrs_core::coordinate_system::{
    Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind as Kind,
};
use projrs_core::crs::{
    BoundCrs, CompoundCrs, Crs, DatumRef, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs,
    ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use projrs_core::datum::{GeodeticDatum, VerticalDatum};
use projrs_core::object::{ObjectDomain, ObjectProperties};
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use proptest::option;
use proptest::prelude::*;

use super::values::*;
use super::{conversion, datum, system};

/// Adds the uses to a CRS.
macro_rules! with_uses {
    ($crs:expr, $domains:expr) => {
        $domains
            .into_iter()
            .fold($crs, |crs, domain: ObjectDomain| crs.with_domain(domain))
    };
}

fn geodetic_datum() -> Gen<DatumRef<GeodeticDatum>> {
    prop_oneof![
        6 => datum::geodetic_datum().prop_map(DatumRef::from),
        1 => datum::geodetic_ensemble().prop_map(DatumRef::from),
    ]
    .boxed()
}

fn vertical_datum() -> Gen<DatumRef<VerticalDatum>> {
    prop_oneof![
        6 => datum::vertical_datum().prop_map(DatumRef::from),
        1 => datum::vertical_ensemble().prop_map(DatumRef::from),
    ]
    .boxed()
}

fn geodetic_on(system: Gen<CoordinateSystem>) -> Gen<GeodeticCrs> {
    (properties(), geodetic_datum(), system, domains())
        .prop_filter_map("a geodetic CRS", |(properties, datum, system, domains)| {
            let crs = GeodeticCrs::new(properties, datum, system).ok()?;
            Some(with_uses!(crs, domains))
        })
        .boxed()
}

/// A geographic CRS with latitude and longitude.
pub fn geographic_2d() -> Gen<GeodeticCrs> {
    geodetic_on(system::ellipsoidal(false))
}

/// A geographic CRS with an ellipsoidal height.
pub fn geographic_3d() -> Gen<GeodeticCrs> {
    geodetic_on(system::ellipsoidal(true))
}

/// A geocentric CRS.
pub fn geocentric() -> Gen<GeodeticCrs> {
    geodetic_on(system::geocentric())
}

/// A planetocentric CRS.
pub fn planetocentric() -> Gen<GeodeticCrs> {
    geodetic_on(system::spherical())
}

fn projected_on(base: Gen<GeodeticCrs>) -> Gen<ProjectedCrs> {
    (
        properties(),
        base,
        conversion::projection(),
        system::map_plane(),
        domains(),
    )
        .prop_filter_map(
            "a projected CRS",
            |(properties, base, conversion, system, domains)| {
                // A 3D base goes with a height axis.
                let system = if base.coordinate_system().axes().len() == 3 {
                    system::with_height(system)
                } else {
                    system
                };
                let crs = ProjectedCrs::new(properties, base, conversion, system).ok()?;
                Some(with_uses!(crs, domains))
            },
        )
        .boxed()
}

// WKT 2 gives the base of a CRS no axes. A base CRS therefore has the ones that
// readers assume.

/// The same CRS with latitude and longitude in the unit of its meridian.
fn as_base(crs: &GeodeticCrs, has_height: bool) -> Option<GeodeticCrs> {
    let unit = crs.prime_meridian().longitude().unit().clone();
    let system = if has_height {
        CoordinateSystem::latitude_longitude_height(unit, UnitOfMeasure::METRE)
    } else {
        CoordinateSystem::latitude_longitude(unit)
    };
    let base = GeodeticCrs::new(crs.properties().clone(), crs.datum().clone(), system).ok()?;
    Some(with_uses!(base, Vec::new()))
}

fn base_2d() -> Gen<GeodeticCrs> {
    geographic_2d()
        .prop_filter_map("a base", |crs| as_base(&crs, false))
        .boxed()
}

/// A projected CRS, sometimes 3D.
///
/// A geocentric base is left out: WKT 2 and upstream's reader give the base of
/// a projected CRS no axes, so it is read as a geographic one.
pub fn projected() -> Gen<ProjectedCrs> {
    projected_on(prop_oneof![9 => base_2d(), 1 => promoted_base()].boxed())
}

/// A 3D base that WKT 2 can hold. The text gives it no axes, and upstream's
/// reader drops its identifiers when it adds the height again.
fn promoted_base() -> Gen<GeodeticCrs> {
    geographic_3d()
        .prop_filter_map("a base without identifiers", |crs| {
            as_base(&crs, true).filter(|base| base.properties().identifiers().is_empty())
        })
        .boxed()
}

/// A geographic or geocentric CRS that is derived from another one.
///
/// WKT 2 gives the base no axes, so a base has as many axes as the CRS. A 3D
/// base has no identifiers, because upstream's reader drops them.
pub fn derived_geodetic() -> Gen<GeodeticCrs> {
    let base_3d = promoted_base();
    let parts = prop_oneof![
        4 => (base_2d(), system::ellipsoidal(false), conversion::deriving()),
        1 => (base_3d, system::ellipsoidal(true), conversion::deriving()),
        1 => (base_2d(), system::geocentric(), conversion::unknown()),
    ];
    (properties(), parts, domains())
        .prop_filter_map(
            "a derived geodetic CRS",
            |(properties, (base, system, conversion), domains)| {
                let crs = GeodeticCrs::derived(properties, base, conversion, system).ok()?;
                Some(with_uses!(crs, domains))
            },
        )
        .boxed()
}

/// Returns whether WKT 2 can hold the base of a derived projected CRS.
///
/// It writes no axes for the base if its first unit is the metre, or if it has
/// an identifier: readers take east and north in metres, or look the CRS up.
fn holds_base_axes(base: &ProjectedCrs) -> bool {
    let axes = base.coordinate_system().axes();
    let is_metre = axes.first().is_some_and(|a| a.unit().name() == "metre");
    let is_usual = matches!(axes, [a, b, ..]
        if a.direction() == AxisDirection::East && b.direction() == AxisDirection::North
            && a.properties().name() == "Easting" && b.properties().name() == "Northing");
    // Some methods have their own axes, which readers take for a base without
    // any: then the base has east and north only if they are written.
    let has_own_axes = matches!(
        base.conversion().method().epsg_code(),
        Some(9819 | 9808 | 9810 | 9820 | 9829)
    );
    if is_metre {
        if has_own_axes {
            return false;
        }
        // Readers take the unit of the lengths of the conversion if all have the
        // same one.
        let mut units = base
            .conversion()
            .values()
            .iter()
            .filter_map(|value| value.value.as_measure())
            .map(|measure| measure.unit())
            .filter(|unit| unit.kind() == UnitKind::Linear);
        let first = units.next();
        let guessed = first.filter(|first| units.all(|unit| unit == *first));
        is_usual && guessed.is_none_or(|unit| unit.name() == "metre")
    } else {
        base.properties().identifiers().is_empty()
    }
}

/// A CRS that is derived from a projected one.
pub fn derived_projected() -> Gen<DerivedProjectedCrs> {
    let system = prop_oneof![
        3 => system::map_plane(),
        1 => system::engineering().prop_filter("two axes", |system| system.axes().len() == 2),
    ];
    // As for derived geographic CRSs, the base is 2D like the CRS.
    let base = projected_on(base_2d());
    (
        properties(),
        base.prop_filter("a base that WKT 2 can hold", holds_base_axes),
        conversion::deriving(),
        system,
        domains(),
    )
        .prop_map(|(properties, base, conversion, system, domains)| {
            let crs = DerivedProjectedCrs::new(properties, base, conversion, system);
            with_uses!(crs, domains)
        })
        .boxed()
}

/// A vertical CRS that is not derived.
pub fn plain_vertical() -> Gen<VerticalCrs> {
    (
        properties(),
        vertical_datum(),
        system::vertical(),
        domains(),
    )
        .prop_filter_map("a vertical CRS", |(properties, datum, system, domains)| {
            let crs = VerticalCrs::new(properties, datum, system).ok()?;
            Some(with_uses!(crs, domains))
        })
        .boxed()
}

/// A vertical CRS, sometimes derived.
pub fn vertical() -> Gen<VerticalCrs> {
    let base = (properties(), vertical_datum()).prop_filter_map("a base", |(properties, datum)| {
        let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
        VerticalCrs::new(properties, datum, system).ok()
    });
    let derived = (
        properties(),
        base,
        conversion::deriving(),
        system::vertical(),
        domains(),
    )
        .prop_filter_map(
            "a derived vertical CRS",
            |(properties, base, conversion, system, domains)| {
                let crs = VerticalCrs::derived(properties, base, conversion, system).ok()?;
                Some(with_uses!(crs, domains))
            },
        );
    prop_oneof![6 => plain_vertical(), 1 => derived].boxed()
}

/// The axis that readers assume for the base of a derived temporal or
/// parametric CRS.
fn assumed_axis(
    kind: Kind,
    name: &str,
    direction: AxisDirection,
    unit: UnitKind,
) -> Option<CoordinateSystem> {
    let unit = UnitOfMeasure::new("unknown", 1.0, unit);
    let axis = Axis::new(ObjectProperties::new(name), "", direction, unit);
    CoordinateSystem::new(kind, ObjectProperties::default(), vec![axis]).ok()
}

/// A temporal CRS, sometimes derived.
pub fn temporal() -> Gen<TemporalCrs> {
    (
        (properties(), properties()),
        datum::temporal_datum(),
        system::temporal(),
        option::weighted(0.2, conversion::deriving()),
        domains(),
    )
        .prop_filter_map(
            "a temporal CRS",
            |((properties, base), datum, system, derived, domains)| {
                let crs = match derived {
                    None => TemporalCrs::new(properties, datum, system).ok()?,
                    Some(conversion) => {
                        let assumed = assumed_axis(
                            Kind::TemporalDateTime,
                            "unknown temporal",
                            AxisDirection::Future,
                            UnitKind::Time,
                        )?;
                        let base = TemporalCrs::new(base, datum, assumed).ok()?;
                        TemporalCrs::derived(properties, base, conversion, system).ok()?
                    }
                };
                Some(with_uses!(crs, domains))
            },
        )
        .boxed()
}

/// An engineering CRS, sometimes derived.
pub fn engineering() -> Gen<EngineeringCrs> {
    (
        (properties(), properties()),
        datum::engineering_datum(),
        system::engineering(),
        option::weighted(0.2, (conversion::deriving(), system::engineering())),
        domains(),
    )
        .prop_map(|((properties, base), datum, system, derived, domains)| {
            let crs = match derived {
                None => EngineeringCrs::new(properties, datum, system),
                Some((conversion, other)) => {
                    let assumed = CoordinateSystem::easting_northing(UnitOfMeasure::METRE);
                    let base = EngineeringCrs::new(base, datum, assumed);
                    EngineeringCrs::derived(properties, base, conversion, other)
                }
            };
            with_uses!(crs, domains)
        })
        .boxed()
}

/// A parametric CRS, sometimes derived.
pub fn parametric() -> Gen<ParametricCrs> {
    (
        (properties(), properties()),
        datum::parametric_datum(),
        system::parametric(),
        option::weighted(0.2, conversion::deriving()),
        domains(),
    )
        .prop_filter_map(
            "a parametric CRS",
            |((properties, base), datum, system, derived, domains)| {
                let crs = match derived {
                    None => ParametricCrs::new(properties, datum, system).ok()?,
                    Some(conversion) => {
                        let assumed = assumed_axis(
                            Kind::Parametric,
                            "unknown parametric",
                            AxisDirection::Unspecified,
                            UnitKind::Parametric,
                        )?;
                        let base = ParametricCrs::new(base, datum, assumed).ok()?;
                        ParametricCrs::derived(properties, base, conversion, system).ok()?
                    }
                };
                Some(with_uses!(crs, domains))
            },
        )
        .boxed()
}

/// A CRS with its axes on the ground: the first component of most compounds.
pub fn horizontal() -> Gen<Crs> {
    prop_oneof![
        3 => geographic_2d().prop_map(Crs::from),
        4 => projected().prop_map(Crs::from),
        1 => derived_geodetic().prop_map(Crs::from),
        1 => engineering().prop_map(Crs::from),
    ]
    .boxed()
}

/// A compound CRS.
pub fn compound() -> Gen<CompoundCrs> {
    let third = option::weighted(0.15, temporal());
    let pair = prop_oneof![
        6 => (horizontal(), vertical().prop_map(Crs::from)),
        1 => (horizontal(), temporal().prop_map(Crs::from)),
        1 => (vertical().prop_map(Crs::from), temporal().prop_map(Crs::from)),
        1 => (horizontal(), parametric().prop_map(Crs::from)),
    ];
    (properties(), pair, third, domains())
        .prop_filter_map(
            "a compound CRS",
            |(properties, (first, second), third, domains)| {
                let mut components = vec![Arc::new(first), Arc::new(second)];
                if let Some(third) = third {
                    components.push(Arc::new(third.into()));
                }
                let crs = CompoundCrs::new(properties, components).ok()?;
                Some(with_uses!(crs, domains))
            },
        )
        .boxed()
}

/// A scale difference in parts per million.
///
/// `ABRIDGEDTRANSFORMATION` holds it as `1 + s * 1e-6` with 15 digits, so a tiny
/// difference loses its digits.
fn scale_difference() -> Gen<f64> {
    number(-30.0, 30.0)
        .prop_map(|s| {
            let s = (s * 100.0).round() / 100.0;
            if s.abs() < 1.0 { 0.0 } else { s }
        })
        .boxed()
}

/// The values of `TOWGS84`.
pub fn towgs84() -> Gen<Vec<f64>> {
    let shift = || number(-1000.0, 1000.0);
    let turn = || number(-30.0, 30.0);
    prop_oneof![
        (shift(), shift(), shift()).prop_map(|(x, y, z)| vec![x, y, z]),
        (
            shift(),
            shift(),
            shift(),
            turn(),
            turn(),
            turn(),
            scale_difference()
        )
            .prop_map(|(x, y, z, rx, ry, rz, s)| vec![x, y, z, rx, ry, rz, s]),
    ]
    .boxed()
}

/// A geographic or projected CRS bound to WGS 84, as WKT 1 and PROJ strings
/// make it.
pub fn bound_to_wgs84() -> Gen<BoundCrs> {
    let base = prop_oneof![
        geographic_2d().prop_map(Crs::from),
        projected().prop_map(Crs::from),
    ];
    let to_hub = prop_oneof![
        4 => towgs84().prop_map(Ok),
        1 => conversion::grid_name().prop_map(Err),
    ];
    (base, to_hub)
        .prop_filter_map("a bound CRS", |(base, to_hub)| match to_hub {
            // Without its own CRS, `ABRIDGEDTRANSFORMATION` gets the meridian
            // of Greenwich from readers, and `TOWGS84` does not write one.
            Ok(values) => {
                let is_at_greenwich = base
                    .geographic_crs()
                    .is_some_and(|crs| crs.prime_meridian().longitude().si_value() == 0.0);
                BoundCrs::from_towgs84(base, &values)
                    .ok()
                    .filter(|_| is_at_greenwich)
            }
            Err(grid) => Some(BoundCrs::from_nadgrids(base, &grid)),
        })
        .boxed()
}

/// A bound CRS with any hub.
///
/// `ABRIDGEDTRANSFORMATION` gives no units and no source CRS. Readers know the
/// units of the Helmert parameters and of files, and take the source from the
/// base. So the transformation is one of these, and the base has the meridian of
/// Greenwich, or heights in metres.
pub fn bound_to_any() -> Gen<BoundCrs> {
    let base = prop_oneof![
        3 => geographic_2d().prop_map(Crs::from),
        3 => projected().prop_map(Crs::from),
        1 => plain_vertical().prop_map(Crs::from),
    ]
    .prop_filter_map("a base that is the source", |base| {
        let source = match base.geographic_crs() {
            Some(crs) if crs.prime_meridian().longitude().si_value() == 0.0 => {
                Crs::from(crs.clone())
            }
            Some(_) => return None,
            None => {
                let axes = base.coordinate_system()?.axes();
                let is_metre_up = axes.first().is_some_and(|axis| {
                    axis.unit().name() == "metre" && axis.direction() == AxisDirection::Up
                });
                is_metre_up.then(|| base.clone())?
            }
        };
        Some((base, source))
    });
    let hub = prop_oneof![geographic_2d(), geographic_3d(), geocentric()];
    let convention = prop::sample::select(vec![
        HelmertConvention::Translation,
        HelmertConvention::PositionVector,
        HelmertConvention::CoordinateFrame,
    ]);
    let shift = || number(-1000.0, 1000.0);
    let parameters = [
        shift(),
        shift(),
        shift(),
        number(-30.0, 30.0),
        number(-30.0, 30.0),
        number(-30.0, 30.0),
        scale_difference(),
    ];
    (
        base,
        hub,
        convention,
        parameters,
        option::weighted(0.3, conversion::grid_name()),
        part_properties(),
    )
        .prop_filter_map(
            "a transformation",
            |((base, source), hub, convention, parameters, grid, properties)| {
                let hub: Arc<Crs> = hub.into();
                let source = Arc::new(source);
                let transformation = match grid {
                    Some(grid) => Transformation::ntv2(properties, source, Arc::clone(&hub), grid),
                    None => {
                        // The method depends on the kind of the CRSs.
                        let wgs84 = Arc::new(Crs::from(GeodeticCrs::epsg_4326()));
                        let helmert = Transformation::helmert(
                            properties,
                            Arc::clone(&wgs84),
                            wgs84,
                            convention,
                            &parameters,
                        )
                        .ok()?;
                        Transformation::new(
                            helmert.properties().clone(),
                            source,
                            Arc::clone(&hub),
                            helmert.method().clone(),
                            helmert.values().to_vec(),
                        )
                    }
                };
                Some(BoundCrs::new(
                    ObjectProperties::default(),
                    base,
                    hub,
                    transformation,
                ))
            },
        )
        .boxed()
}

/// A bound CRS.
pub fn bound() -> Gen<BoundCrs> {
    prop_oneof![bound_to_wgs84(), bound_to_any()].boxed()
}

/// A CRS of any kind.
pub fn any_crs() -> Gen<Crs> {
    prop_oneof![
        3 => geographic_2d().prop_map(Crs::from),
        1 => geographic_3d().prop_map(Crs::from),
        1 => geocentric().prop_map(Crs::from),
        1 => planetocentric().prop_map(Crs::from),
        6 => projected().prop_map(Crs::from),
        2 => derived_geodetic().prop_map(Crs::from),
        1 => derived_projected().prop_map(Crs::from),
        2 => vertical().prop_map(Crs::from),
        1 => temporal().prop_map(Crs::from),
        2 => engineering().prop_map(Crs::from),
        1 => parametric().prop_map(Crs::from),
        3 => compound().prop_map(Crs::from),
        3 => bound().prop_map(Crs::from),
    ]
    .boxed()
}
