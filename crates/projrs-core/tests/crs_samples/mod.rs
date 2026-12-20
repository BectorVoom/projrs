//! The CRSs that the upstream tests use.

#![allow(dead_code, clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{
    CompoundCrs, Crs, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs, ParametricCrs,
    ProjectedCrs, TemporalCrs, VerticalCrs,
};
use projrs_core::datum::{EngineeringDatum, ParametricDatum, TemporalDatum, VerticalDatum};
use projrs_core::metadata::Identifier;
use projrs_core::object::{DateTime, ObjectProperties};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

pub const METRE: UnitOfMeasure = UnitOfMeasure::METRE;
pub const DEGREE: UnitOfMeasure = UnitOfMeasure::DEGREE;

pub fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

pub fn epsg(name: &str, code: u32) -> ObjectProperties {
    named(name).with_id(Identifier::new(Identifier::EPSG, code))
}

pub fn degrees(value: f64) -> Measure {
    Measure::new(value, DEGREE)
}

pub fn metres(value: f64) -> Measure {
    Measure::new(value, METRE)
}

pub fn scale(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

pub fn my_unit() -> UnitOfMeasure {
    UnitOfMeasure::new("my unit", 2.0, UnitKind::Linear)
}

pub fn axis(name: &str, abbreviation: &str, direction: AxisDirection) -> Axis {
    Axis::new(named(name), abbreviation, direction, METRE)
}

pub fn system(kind: CoordinateSystemKind, axes: Vec<Axis>) -> CoordinateSystem {
    CoordinateSystem::new(kind, named(""), axes).unwrap()
}

pub fn utm(zone: u32) -> Conversion {
    Conversion::utm(named(""), zone, true).unwrap()
}

pub fn unimplemented_conversion() -> Conversion {
    let method = OperationMethod::new(named("PROJ unimplemented"));
    Conversion::new(named("unnamed"), method, Vec::new())
}

pub fn projected() -> ProjectedCrs {
    ProjectedCrs::new(
        epsg("WGS 84 / UTM zone 31N", 32631),
        GeodeticCrs::epsg_4326(),
        utm(31),
        CoordinateSystem::easting_northing(METRE),
    )
    .unwrap()
}

pub fn vertical() -> VerticalCrs {
    VerticalCrs::new(
        epsg("ODN height", 5701),
        VerticalDatum::new(epsg("Ordnance Datum Newlyn", 5101)),
        CoordinateSystem::gravity_related_height(METRE),
    )
    .unwrap()
}

pub fn compound() -> CompoundCrs {
    CompoundCrs::new(
        named("horizontal + vertical").with_id(Identifier::new("codespace", "code")),
        vec![projected().into(), vertical().into()],
    )
    .unwrap()
}

pub fn derived_projected() -> DerivedProjectedCrs {
    DerivedProjectedCrs::new(
        named("derived projectedCRS"),
        projected(),
        unimplemented_conversion(),
        CoordinateSystem::easting_northing(METRE),
    )
}

pub fn derived_projected_northing_easting() -> DerivedProjectedCrs {
    DerivedProjectedCrs::new(
        named("derived projectedCRS"),
        projected(),
        unimplemented_conversion(),
        CoordinateSystem::northing_easting(UnitOfMeasure::FOOT),
    )
}

pub fn derived_vertical() -> VerticalCrs {
    VerticalCrs::derived(
        named("Derived vertCRS"),
        vertical(),
        unimplemented_conversion(),
        CoordinateSystem::gravity_related_height(METRE),
    )
    .unwrap()
}

pub fn parameter(name: &str, value: Measure) -> OperationParameterValue {
    OperationParameterValue {
        parameter: OperationParameter::new(named(name)),
        value: ParameterValue::Measure(value),
    }
}

pub fn derived_geographic() -> GeodeticCrs {
    let conversion = Conversion::new(
        named("Atlantic pole"),
        OperationMethod::new(named("Pole rotation")),
        vec![
            parameter("Latitude of rotated pole", degrees(52.0)),
            parameter("Longitude of rotated pole", degrees(-30.0)),
            parameter("Axis rotation", degrees(-25.0)),
        ],
    );
    GeodeticCrs::derived(
        named("WMO Atlantic Pole"),
        GeodeticCrs::epsg_4326(),
        conversion,
        CoordinateSystem::latitude_longitude(DEGREE),
    )
    .unwrap()
}

pub fn derived_geocentric() -> GeodeticCrs {
    let method = OperationMethod::new(named("Some method"));
    GeodeticCrs::derived(
        named("Derived geodetic CRS"),
        GeodeticCrs::epsg_4326(),
        Conversion::new(named("Some conversion"), method, Vec::new()),
        CoordinateSystem::geocentric(METRE),
    )
    .unwrap()
}

pub fn date_time_system() -> CoordinateSystem {
    let time = Axis::new(
        named("Time"),
        "T",
        AxisDirection::Future,
        UnitOfMeasure::NONE,
    );
    system(CoordinateSystemKind::TemporalDateTime, vec![time])
}

pub fn temporal() -> TemporalCrs {
    let datum = TemporalDatum::new(
        named("Gregorian calendar"),
        DateTime::new("0000-01-01"),
        TemporalDatum::PROLEPTIC_GREGORIAN,
    );
    TemporalCrs::new(named("Temporal CRS"), datum, date_time_system()).unwrap()
}

pub fn derived_temporal() -> TemporalCrs {
    TemporalCrs::derived(
        named("Derived TemporalCRS"),
        temporal(),
        unimplemented_conversion(),
        date_time_system(),
    )
    .unwrap()
}

pub fn engineering() -> EngineeringCrs {
    engineering_with(CoordinateSystem::easting_northing(METRE))
}

pub fn engineering_with(system: CoordinateSystem) -> EngineeringCrs {
    let datum = EngineeringDatum::new(named("Engineering datum"));
    EngineeringCrs::new(named("Engineering CRS"), datum, system)
}

pub fn derived_engineering(system: CoordinateSystem) -> EngineeringCrs {
    EngineeringCrs::derived(
        named("Derived EngineeringCRS"),
        engineering(),
        unimplemented_conversion(),
        system,
    )
}

pub fn parametric_system() -> CoordinateSystem {
    let unit = UnitOfMeasure::new("HectoPascal", 100.0, UnitKind::Parametric);
    let pressure = Axis::new(named("pressure"), "hPa", AxisDirection::Up, unit);
    system(CoordinateSystemKind::Parametric, vec![pressure])
}

pub fn parametric() -> ParametricCrs {
    let datum = ParametricDatum::new(named("Parametric datum"));
    ParametricCrs::new(named("Parametric CRS"), datum, parametric_system()).unwrap()
}

pub fn derived_parametric() -> ParametricCrs {
    ParametricCrs::derived(
        named("Derived ParametricCRS"),
        parametric(),
        unimplemented_conversion(),
        parametric_system(),
    )
    .unwrap()
}

pub fn crs(value: impl Into<Crs>) -> Crs {
    value.into()
}

pub fn axis_count(crs: &Crs) -> usize {
    crs.coordinate_system().unwrap().axes().len()
}

pub fn as_projected(crs: &Crs) -> &ProjectedCrs {
    match crs {
        Crs::Projected(crs) => crs,
        _ => panic!("expected a projected CRS, got a {}", crs.kind().name()),
    }
}

pub fn shared(crs: impl Into<Crs>) -> Arc<Crs> {
    Arc::new(crs.into())
}
