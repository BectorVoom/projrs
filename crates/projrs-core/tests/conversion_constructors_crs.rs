// Upstream: PROJ/test/unit/test_operation.cpp

//! The parts of upstream's conversion tests that use a whole CRS.

#![allow(clippy::unwrap_used)]

use projrs_core::conversion::Conversion;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

fn degree(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metre(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn proj(object: &impl ProjStringExport) -> String {
    object.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn wkt1(crs: &ProjectedCrs) -> String {
    let options = WktOptions::new(WktVersion::Wkt1Gdal);
    Crs::from(crs.clone()).to_wkt(&options).unwrap()
}

fn read(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

/// A CRS on WGS 84, in metres.
fn projected(name: &str, conversion: Conversion) -> ProjectedCrs {
    ProjectedCrs::new(
        ObjectProperties::new(name),
        GeodeticCrs::epsg_4326(),
        conversion,
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap()
}

// Upstream: test_operation.cpp operation.lcc1sp_variant_b_export
#[test]
fn lcc1sp_variant_b() {
    let conversion = Conversion::lambert_conic_conformal_1sp_variant_b(
        ObjectProperties::new(""),
        degree(1.0),
        Measure::new(2.0, UnitOfMeasure::SCALE_UNITY),
        degree(3.0),
        degree(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert!(conversion.validate_parameters().is_empty());
    assert_eq!(
        proj(&conversion),
        r#"+proj=lcc +lat_1=1 +k_0=2 +lat_0=3 +lon_0=4 +x_0=5 +y_0=6"#
    );
}

// Upstream: test_operation.cpp operation.tmerc_south_oriented_export
#[test]
fn tmerc_south_oriented() {
    let crs = read(
        r#"PROJCRS["Hartebeesthoek94 / Lo29",  BASEGEODCRS["Hartebeesthoek94",    DATUM["Hartebeesthoek94",      ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1.0]]]],  CONVERSION["South African Survey Grid zone 29",    METHOD["Transverse Mercator (South Orientated)",ID["EPSG",9808]],    PARAMETER["Latitude of natural origin",0,ANGLEUNIT["degree",0.01745329252]],    PARAMETER["Longitude of natural origin",29,ANGLEUNIT["degree",0.01745329252]],    PARAMETER["Scale factor at natural origin",1,SCALEUNIT["unity",1.0]],    PARAMETER["False easting",0,LENGTHUNIT["metre",1.0]],    PARAMETER["False northing",0,LENGTHUNIT["metre",1.0]]],  CS[cartesian,2],    AXIS["westing (Y)",west,ORDER[1]],    AXIS["southing (X)",south,ORDER[2]],    LENGTHUNIT["metre",1.0],  ID["EPSG",2053]]"#,
    );
    assert_eq!(
        proj(&crs),
        r#"+proj=tmerc +axis=wsu +lat_0=0 +lon_0=29 +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs"#
    );
}

// Upstream: test_operation.cpp operation.bonne_export
#[test]
fn bonne() {
    let crs = read(
        r#"PROJCS["unnamed",GEOGCS["unnamed ellipse",    DATUM["unknown",        SPHEROID["unnamed",6378137,298.257223563]],    PRIMEM["Greenwich",0],    UNIT["degree",0.0174532925199433]],PROJECTION["Bonne"],PARAMETER["standard_parallel_1",1],PARAMETER["central_meridian",2],PARAMETER["false_easting",3],PARAMETER["false_northing",4],UNIT["metre",1]]"#,
    );
    assert_eq!(
        proj(&crs),
        r#"+proj=bonne +lat_1=1 +lon_0=2 +x_0=3 +y_0=4 +ellps=WGS84 +units=m +no_defs +type=crs"#
    );
}

// Upstream: test_operation.cpp operation.geostationary_satellite_sweep_x_export
#[test]
fn geostationary_satellite_sweep_x() {
    let conversion = Conversion::geostationary_satellite_sweep_x(
        ObjectProperties::new(""),
        degree(1.0),
        metre(2.0),
        metre(3.0),
        metre(4.0),
    );
    let text = wkt1(&projected("", conversion.unwrap()));
    for part in [
        r#"PROJECTION["Geostationary_Satellite"]"#,
        r#"EXTENSION["PROJ4","+proj=geos +sweep=x +lon_0=1 +h=2 +x_0=3 +y_0=4 +datum=WGS84 +units=m +no_defs"]]"#,
    ] {
        assert!(text.contains(part), "{text}");
    }
}

// Upstream: test_operation.cpp operation.webmerc_export
#[test]
fn webmerc() {
    let conversion = Conversion::popular_visualisation_pseudo_mercator(
        ObjectProperties::new(""),
        degree(0.0),
        degree(2.0),
        metre(3.0),
        metre(4.0),
    );
    let crs = projected("Pseudo-Mercator", conversion.unwrap());
    assert_eq!(
        wkt1(&crs),
        r#"PROJCS["Pseudo-Mercator",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]],
    PROJECTION["Mercator_1SP"],
    PARAMETER["central_meridian",2],
    PARAMETER["scale_factor",1],
    PARAMETER["false_easting",3],
    PARAMETER["false_northing",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    EXTENSION["PROJ4","+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=2 +x_0=3 +y_0=4 +k=1 +units=m +nadgrids=@null +wktext +no_defs"]]"#
    );
    assert_eq!(
        proj(&Crs::from(crs)),
        r#"+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=2 +x_0=3 +y_0=4 +k=1 +units=m +nadgrids=@null +wktext +no_defs +type=crs"#
    );
}
