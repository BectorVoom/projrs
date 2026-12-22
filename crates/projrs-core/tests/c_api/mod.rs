//! The objects that upstream's C API tests share.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    Transformation,
};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{
    BoundCrs, CompoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, ProjectedCrs, VerticalCrs,
};
use projrs_core::datum::VerticalDatum;
use projrs_core::metadata::Identifier;
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

pub fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

pub fn epsg(name: &str, code: u32) -> ObjectProperties {
    named(name).with_id(Identifier::new("EPSG", code))
}

/// WKT in the version that upstream's tests take as input.
pub fn wkt(object: &impl WktExport) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2015))
        .unwrap()
}

/// WKT as `PJ_WKT2_2019` writes it.
pub fn wkt_2019(object: &impl WktExport) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}

pub fn read(text: &str) -> WktObject {
    WktReader::new().read(text).unwrap().value
}

pub fn read_crs(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

/// Writes the object and reads it again, as upstream's tests do.
pub fn reread(object: &impl WktExport) -> Crs {
    read_crs(&wkt(object))
}

pub fn bound_crs() -> BoundCrs {
    let base: Arc<Crs> = Arc::new(GeodeticCrs::epsg_4807().into());
    let hub: Arc<Crs> = Arc::new(GeodeticCrs::epsg_4326().into());
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("foo")),
        value: ParameterValue::Measure(Measure::new(1.0, UnitOfMeasure::SCALE_UNITY)),
    };
    let transformation = Transformation::new(
        ObjectProperties::default(),
        Arc::clone(&base),
        Arc::clone(&hub),
        OperationMethod::new(ObjectProperties::default()),
        vec![value],
    );
    BoundCrs::new(ObjectProperties::default(), base, hub, transformation)
}

pub fn projected_crs() -> ProjectedCrs {
    ProjectedCrs::new(
        epsg("WGS 84 / UTM zone 31N", 32631),
        GeodeticCrs::epsg_4326(),
        Conversion::utm(ObjectProperties::default(), 31, true).unwrap(),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap()
}

pub fn derived_projected_crs() -> DerivedProjectedCrs {
    let conversion = Conversion::new(
        named("unnamed"),
        OperationMethod::new(named("PROJ unimplemented")),
        Vec::new(),
    );
    DerivedProjectedCrs::new(
        named("derived projectedCRS"),
        projected_crs(),
        conversion,
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
}

pub fn vertical_crs() -> VerticalCrs {
    VerticalCrs::new(
        epsg("ODN height", 5701),
        VerticalDatum::new(epsg("Ordnance Datum Newlyn", 5101)),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap()
}

pub fn compound_crs() -> CompoundCrs {
    let id = Identifier::new("codespace", "code");
    CompoundCrs::new(
        named("horizontal + vertical").with_id(id),
        vec![
            Arc::new(projected_crs().into()),
            Arc::new(vertical_crs().into()),
        ],
    )
    .unwrap()
}
