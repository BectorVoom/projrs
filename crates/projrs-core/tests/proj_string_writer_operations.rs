//! Operation exports: a conversion with its source and target CRSs.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::conversion::{
    Conversion, MethodMapping, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterValue, codes,
};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, ProjectedCrs, VerticalCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum, PrimeMeridian};
use projrs_core::metadata::Identifier;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions, ProjStringWriter};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};
use projrs_core::wkt::{WktObject, WktReader};

fn deg(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metre(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn unity(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

fn named_param(name: &str, value: Measure) -> OperationParameterValue {
    OperationParameterValue {
        parameter: OperationParameter::new(ObjectProperties::new(name)),
        value: ParameterValue::Measure(value),
    }
}

fn named_method(name: &str) -> OperationMethod {
    OperationMethod::new(ObjectProperties::new(name))
}

fn coded_param(code: i32, value: Measure) -> OperationParameterValue {
    OperationParameterValue {
        parameter: OperationParameter::from_code(code).unwrap(),
        value: ParameterValue::Measure(value),
    }
}

fn project_utm() -> Crs {
    Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(Conversion::utm(ObjectProperties::new(""), 31, true).unwrap()),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    )
}

/// The text of a conversion with its source and target, and whether it wrote
/// an axis specification.
fn export_conversion(
    conversion: &Conversion,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> (String, bool) {
    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    let found = writer.add_conversion(conversion, source, target).unwrap();
    (writer.finish(), found)
}

fn operation_text(conversion: &Conversion, source: Option<&Crs>, target: Option<&Crs>) -> String {
    export_conversion(conversion, source, target).0
}

// Upstream: test_operation.cpp operation.createAxisOrderReversal
#[test]
fn axis_reversal_between_same_units_writes() {
    let source = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
        )
        .unwrap(),
    );
    let target = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
        )
        .unwrap(),
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_AXIS_ORDER_REVERSAL_2D).unwrap(),
        vec![],
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=axisswap +order=2,1"
    );
}

// Upstream: test_operation.cpp operation.createAxisOrderReversal
#[test]
fn axis_reversal_between_units_converts() {
    let source = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::longitude_latitude(UnitOfMeasure::RADIAN),
        )
        .unwrap(),
    );
    let target = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
        )
        .unwrap(),
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_AXIS_ORDER_REVERSAL_2D).unwrap(),
        vec![],
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=rad +xy_out=deg"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_as_PROJ_string
// Partial: the operation needs a search upstream; the same steps run here.
#[test]
fn utm_operation_writes_source_and_target() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let target = project_utm();
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84"
    );
}

fn bare(conversion: &Conversion) -> String {
    conversion
        .to_proj_string(&ProjStringOptions::new())
        .unwrap()
}

fn mapped(name: &str, values: Vec<Measure>) -> Conversion {
    let mapping = MethodMapping::from_wkt2_name(name).unwrap();
    Conversion::from_mapping(ObjectProperties::new(""), mapping, values).unwrap()
}

// Upstream: test_operation.cpp operation.laborde_oblique_mercator_export
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn laborde_oblique_mercator_writes() {
    let conversion = mapped(
        "Laborde Oblique Mercator",
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            unity(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=labrd +lat_0=1 +lon_0=2 +azi=3 +k=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.eqearth_export
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn equal_earth_writes() {
    let conversion = mapped("Equal Earth", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(bare(&conversion), "+proj=eqearth +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.vertical_perspective_export
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn vertical_perspective_writes() {
    let conversion = mapped(
        "Vertical Perspective",
        vec![
            deg(1.0),
            deg(2.0),
            metre(3.0),
            metre(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=nsper +lat_0=1 +lon_0=2 +h=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.vertical_perspective_export_no_topocentric_height_and_false_easting_northing
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn vertical_perspective_without_height_writes() {
    let conversion = mapped(
        "Vertical Perspective",
        vec![
            deg(1.0),
            deg(2.0),
            metre(0.0),
            metre(4.0),
            metre(0.0),
            metre(0.0),
        ],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=nsper +lat_0=1 +lon_0=2 +h=4 +x_0=0 +y_0=0"
    );
}

// Upstream: test_operation.cpp operation.webmerc_export
// Partial: only the PROJ strings are checked, not the WKT.
#[test]
fn web_mercator_writes() {
    let conversion = mapped(
        "Popular Visualisation Pseudo Mercator",
        vec![deg(0.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=webmerc +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
    let crs = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new("Pseudo-Mercator"),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    // Upstream gets this from the operation between the two CRSs.
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&crs)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
         +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=webmerc \
         +lat_0=0 +lon_0=2 +x_0=3 +y_0=4 +ellps=WGS84"
    );
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=2 +x_0=3 \
         +y_0=4 +k=1 +units=m +nadgrids=@null +wktext +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.odd_mercator_1sp_with_non_null_latitude
#[test]
fn mercator_1sp_with_latitude_fails() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"unnamed\",\n\
             \x20 GEOGCS[\"WGS 84\",\n\
             \x20 \x20 DATUM[\"WGS_1984\",\n\
             \x20 \x20 \x20 SPHEROID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"7030\"]],\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"6326\"]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"8901\"]],\n\
             \x20 \x20 UNIT[\"degree\",0.0174532925199433,\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"9122\"]],\n\
             \x20 \x20 AUTHORITY[\"EPSG\",\"4326\"]],\n\
             \x20 PROJECTION[\"Mercator_1SP\"],\n\
             \x20 PARAMETER[\"latitude_of_origin\",30],\n\
             \x20 PARAMETER[\"central_meridian\",0],\n\
             \x20 PARAMETER[\"scale_factor\",0.99],\n\
             \x20 PARAMETER[\"false_easting\",0],\n\
             \x20 PARAMETER[\"false_northing\",0],\n\
             \x20 UNIT[\"metre\",1],\n\
             \x20 AXIS[\"Easting\",EAST],\n\
             \x20 AXIS[\"Northing\",NORTH]]",
        )
        .unwrap()
        .value;
    assert!(crs.to_proj_string(&ProjStringOptions::new()).is_err());
}

// Upstream: test_operation.cpp operation.export_of_seismic_bin_grid_I_eq_J_plus_90
#[test]
fn seismic_bin_grid_i_eq_j_plus_90_writes() {
    let wkt = "COORDINATEOPERATION[\"EPSG example of georeferencing I=J+90 local bin grid\",\n\
        \x20 VERSION[\"P6/11 I = J+90\"],\n\
        \x20 SOURCECRS[\n\
        \x20 \x20 PROJCRS[\"WGS 84 / UTM zone 31N\",\n\
        \x20 \x20 \x20 BASEGEOGCRS[\"WGS 84\",\n\
        \x20 \x20 \x20 \x20 DATUM[\"World Geodetic System 1984\",\n\
        \x20 \x20 \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n\
        \x20 \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]],\n\
        \x20 \x20 \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
        \x20 \x20 \x20 \x20 ID[\"EPSG\",4326]],\n\
        \x20 \x20 \x20 CONVERSION[\"UTM zone 31N\",\n\
        \x20 \x20 \x20 \x20 METHOD[\"Transverse Mercator\",\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",9807]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8801]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Longitude of natural origin\",3,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8802]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Scale factor at natural origin\",0.9996,\n\
        \x20 \x20 \x20 \x20 \x20 SCALEUNIT[\"unity\",1],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8805]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"False easting\",500000,\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8806]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"False northing\",0,\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8807]]],\n\
        \x20 \x20 \x20 CS[Cartesian,2],\n\
        \x20 \x20 \x20 \x20 AXIS[\"(E)\",east,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[1],\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
        \x20 \x20 \x20 \x20 AXIS[\"(N)\",north,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[2],\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
        \x20 \x20 \x20 ID[\"EPSG\",32631]]],\n\
        \x20 TARGETCRS[\n\
        \x20 \x20 ENGCRS[\"EPSG example I=J+90 local bin grid (integer values)\",\n\
        \x20 \x20 \x20 EDATUM[\"Bin grid origin\"],\n\
        \x20 \x20 \x20 CS[ordinal,2],\n\
        \x20 \x20 \x20 \x20 AXIS[\"bin grid I (I)\",columnPositive,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[1]],\n\
        \x20 \x20 \x20 \x20 AXIS[\"bin grid J (J)\",rowPositive,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[2]],\n\
        \x20 \x20 \x20 ID[\"EPSG\",32764]]],\n\
        \x20 METHOD[\"P6 I=J+90 seismic bin grid coordinate operation\",\n\
        \x20 \x20 ID[\"EPSG\",9666]],\n\
        \x20 PARAMETER[\"Bin grid origin I\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8733]],\n\
        \x20 PARAMETER[\"Bin grid origin J\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8734]],\n\
        \x20 PARAMETER[\"Bin grid origin Easting\",456781,\n\
        \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 ID[\"EPSG\",8735]],\n\
        \x20 PARAMETER[\"Bin grid origin Northing\",5836723,\n\
        \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 ID[\"EPSG\",8736]],\n\
        \x20 PARAMETER[\"Scale factor of bin grid\",0.99984,\n\
        \x20 \x20 SCALEUNIT[\"unity\",1],\n\
        \x20 \x20 ID[\"EPSG\",8737]],\n\
        \x20 PARAMETER[\"Bin width on I-axis\",25,\n\
        \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 ID[\"EPSG\",8738]],\n\
        \x20 PARAMETER[\"Bin width on J-axis\",12.5,\n\
        \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
        \x20 \x20 ID[\"EPSG\",8739]],\n\
        \x20 PARAMETER[\"Map grid bearing of bin grid J-axis\",20,\n\
        \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 ID[\"EPSG\",8740]],\n\
        \x20 PARAMETER[\"Bin node increment on I-axis\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8741]],\n\
        \x20 PARAMETER[\"Bin node increment on J-axis\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8742]],\n\
        \x20 ID[\"EPSG\",6918]]";
    let object = WktReader::new().read(wkt).unwrap().value;
    let WktObject::Transformation(transformation) = object else {
        panic!("expected a transformation");
    };
    assert_eq!(
        transformation
            .to_proj_string(&ProjStringOptions::new())
            .unwrap(),
        "+proj=affine +xoff=62692.7547606425 +s11=0.0375937198266086 +s12=-0.0136829950122287 +yoff=-451347.522624406 +s21=0.0273659900244574 +s22=0.0751874396532172"
    );
}

// Upstream: test_operation.cpp operation.adams_ws2_export
// Partial: the CRS is built directly, not from ESRI:54098 in a database.
#[test]
fn adams_square_ii_writes_spilhaus() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Adams_Square_II"),
        vec![
            named_param("Latitude_Of_Center", deg(0.0)),
            named_param("Longitude_Of_Center", deg(0.0)),
            named_param("Azimuth", deg(0.0)),
            named_param("Scale_Factor", unity(1.0)),
            named_param("XY_Plane_Rotation", deg(0.0)),
            named_param("False_Easting", metre(0.0)),
            named_param("False_Northing", metre(0.0)),
        ],
    );
    let crs = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=spilhaus +lat_0=0 +lon_0=0 +azi=0 +k_0=1.4142135623731 +rot=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.spilhaus_esri_export
// Partial: the CRS is built directly, not from ESRI:54099 in a database;
// the numbers are the ones of that CRS.
#[test]
fn spilhaus_ocean_map_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Adams_Square_II"),
        vec![
            named_param("Latitude_Of_Center", deg(-49.56371678)),
            named_param("Longitude_Of_Center", deg(66.94970198)),
            named_param("Azimuth", deg(40.17823482)),
            named_param("Scale_Factor", unity(1.0)),
            named_param("XY_Plane_Rotation", deg(45.0)),
            named_param("False_Easting", metre(0.0)),
            named_param("False_Northing", metre(0.0)),
        ],
    );
    let crs = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=spilhaus +lat_0=-49.56371678 +lon_0=66.94970198 +azi=40.17823482 +k_0=1.4142135623731 +rot=45 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.hyperbolic_cassini_soldner
// Partial: the CRS is built directly, not from EPSG:3139 in a database; the
// numbers are the ones of that CRS.
#[test]
fn hyperbolic_cassini_soldner_writes() {
    let ellipsoid = EllipsoidDefinition::two_axis(
        ObjectProperties::new(""),
        Measure::new(6_378_306.369_6, UnitOfMeasure::METRE),
        Measure::new(6_356_571.996, UnitOfMeasure::METRE),
        "Earth",
    );
    let datum = GeodeticDatum::new(
        ObjectProperties::new(""),
        ellipsoid,
        PrimeMeridian::greenwich(),
    );
    let source = GeodeticCrs::new(
        ObjectProperties::new(""),
        datum,
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap();
    let conversion = mapped(
        "Hyperbolic Cassini-Soldner",
        vec![
            deg(-16.25),
            deg(179.333333333333),
            metre(251_727.9155424),
            metre(334_519.953768),
        ],
    );
    let link = UnitOfMeasure::new("link", 0.201_168, UnitKind::Linear);
    let crs = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(source),
            std::sync::Arc::new(conversion),
            CoordinateSystem::easting_northing(link),
        )
        .unwrap(),
    );
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=cass +hyperbolic +lat_0=-16.25 +lon_0=179.333333333333 +x_0=251727.9155424 +y_0=334519.953768 +a=6378306.3696 +b=6356571.996 +units=link +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.export_of_seismic_bin_grid_I_eq_J_minus_90
#[test]
fn seismic_bin_grid_i_eq_j_minus_90_writes() {
    let wkt = "COORDINATEOPERATION[\"EPSG example of georeferencing I=J-90 local bin grid\",\n\
        \x20 VERSION[\"P6/11 I = J-90\"],\n\
        \x20 SOURCECRS[\n\
        \x20 \x20 PROJCRS[\"NAD27 / BLM 16N (US survey foot)\",\n\
        \x20 \x20 \x20 BASEGEOGCRS[\"NAD27\",\n\
        \x20 \x20 \x20 \x20 DATUM[\"North American Datum 1927\",\n\
        \x20 \x20 \x20 \x20 \x20 ELLIPSOID[\"Clarke 1866\",6378206.4,294.978698213,\n\
        \x20 \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]],\n\
        \x20 \x20 \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
        \x20 \x20 \x20 \x20 ID[\"EPSG\",4267]],\n\
        \x20 \x20 \x20 CONVERSION[\"BLM zone 16N (US survey foot)\",\n\
        \x20 \x20 \x20 \x20 METHOD[\"Transverse Mercator\",\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",9807]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8801]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Longitude of natural origin\",-87,\n\
        \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8802]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"Scale factor at natural origin\",0.9996,\n\
        \x20 \x20 \x20 \x20 \x20 SCALEUNIT[\"unity\",1],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8805]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"False easting\",1640416.67,\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8806]],\n\
        \x20 \x20 \x20 \x20 PARAMETER[\"False northing\",0,\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 \x20 \x20 \x20 ID[\"EPSG\",8807]]],\n\
        \x20 \x20 \x20 CS[Cartesian,2],\n\
        \x20 \x20 \x20 \x20 AXIS[\"(E)\",east,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[1],\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219]],\n\
        \x20 \x20 \x20 \x20 AXIS[\"(N)\",north,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[2],\n\
        \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219]],\n\
        \x20 \x20 \x20 ID[\"EPSG\",32066]]],\n\
        \x20 TARGETCRS[\n\
        \x20 \x20 ENGCRS[\"EPSG example I=J-90 local bin grid (integer values)\",\n\
        \x20 \x20 \x20 EDATUM[\"Bin grid origin\"],\n\
        \x20 \x20 \x20 CS[ordinal,2],\n\
        \x20 \x20 \x20 \x20 AXIS[\"bin grid I (I)\",columnNegative,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[1]],\n\
        \x20 \x20 \x20 \x20 AXIS[\"bin grid J (J)\",rowPositive,\n\
        \x20 \x20 \x20 \x20 \x20 ORDER[2]],\n\
        \x20 \x20 \x20 ID[\"EPSG\",32765]]],\n\
        \x20 METHOD[\"P6 I=J-90 seismic bin grid coordinate operation\",\n\
        \x20 \x20 ID[\"EPSG\",1049]],\n\
        \x20 PARAMETER[\"Bin grid origin I\",5000,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8733]],\n\
        \x20 PARAMETER[\"Bin grid origin J\",0,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8734]],\n\
        \x20 PARAMETER[\"Bin grid origin Easting\",871200,\n\
        \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 ID[\"EPSG\",8735]],\n\
        \x20 PARAMETER[\"Bin grid origin Northing\",10280160,\n\
        \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 ID[\"EPSG\",8736]],\n\
        \x20 PARAMETER[\"Scale factor of bin grid\",1,\n\
        \x20 \x20 SCALEUNIT[\"unity\",1],\n\
        \x20 \x20 ID[\"EPSG\",8737]],\n\
        \x20 PARAMETER[\"Bin width on I-axis\",82.5,\n\
        \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 ID[\"EPSG\",8738]],\n\
        \x20 PARAMETER[\"Bin width on J-axis\",41.25,\n\
        \x20 \x20 LENGTHUNIT[\"US survey foot\",0.304800609601219],\n\
        \x20 \x20 ID[\"EPSG\",8739]],\n\
        \x20 PARAMETER[\"Map grid bearing of bin grid J-axis\",340,\n\
        \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
        \x20 \x20 ID[\"EPSG\",8740]],\n\
        \x20 PARAMETER[\"Bin node increment on I-axis\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8741]],\n\
        \x20 PARAMETER[\"Bin node increment on J-axis\",1,\n\
        \x20 \x20 SCALEUNIT[\"bin\",1],\n\
        \x20 \x20 ID[\"EPSG\",8742]],\n\
        \x20 ID[\"EPSG\",6919]]";
    let object = WktReader::new().read(wkt).unwrap().value;
    let WktObject::Transformation(transformation) = object else {
        panic!("expected a transformation");
    };
    assert_eq!(
        transformation
            .to_proj_string(&ProjStringOptions::new())
            .unwrap(),
        "+proj=pipeline +step +proj=unitconvert +xy_in=us-ft +xy_out=m +step +proj=affine +xoff=57541.6000950241 +s11=-0.0373693924043851 +s12=-0.0136013465078097 +yoff=-226962.970754743 +s21=-0.0272026930156193 +s22=0.0747387848087701"
    );
}

// Upstream: test_operation.cpp operation.geographic_topocentric
// The operation between the two CRSs upstream is this conversion with them.
#[test]
fn geographic_topocentric_conversion_writes() {
    let target = WktReader::new()
        .read_crs(
            "PROJCRS[\"EPSG topocentric example A\",\n\
             \x20 BASEGEOGCRS[\"WGS 84\",\n\
             \x20 \x20 ENSEMBLE[\"World Geodetic System 1984 ensemble\",\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (Transit)\"],\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (G730)\"],\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (G873)\"],\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (G1150)\"],\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (G1674)\"],\n\
             \x20 \x20 \x20 MEMBER[\"World Geodetic System 1984 (G1762)\"],\n\
             \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 \x20 \x20 ENSEMBLEACCURACY[2.0]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
             \x20 \x20 ID[\"EPSG\",4979]],\n\
             \x20 CONVERSION[\"EPSG topocentric example A\",\n\
             \x20 \x20 METHOD[\"Geographic/topocentric conversions\",\n\
             \x20 \x20 \x20 ID[\"EPSG\",9837]],\n\
             \x20 \x20 PARAMETER[\"Latitude of topocentric origin\",55,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8834]],\n\
             \x20 \x20 PARAMETER[\"Longitude of topocentric origin\",5,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8835]],\n\
             \x20 \x20 PARAMETER[\"Ellipsoidal height of topocentric origin\",0,\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8836]]],\n\
             \x20 CS[Cartesian,3],\n\
             \x20 \x20 AXIS[\"topocentric East (U)\",east,\n\
             \x20 \x20 \x20 ORDER[1],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 \x20 AXIS[\"topocentric North (V)\",north,\n\
             \x20 \x20 \x20 ORDER[2],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 \x20 AXIS[\"topocentric height (W)\",up,\n\
             \x20 \x20 \x20 ORDER[3],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 USAGE[\n\
             \x20 \x20 SCOPE[\"Example only (fictitious).\"],\n\
             \x20 \x20 AREA[\"Description of the extent of the CRS.\"],\n\
             \x20 \x20 BBOX[-90,-180,90,180]],\n\
             \x20 ID[\"EPSG\",5819]]",
        )
        .unwrap()
        .value;
    let Crs::Projected(projected) = &target else {
        panic!("expected a projected CRS");
    };
    let source = Crs::Geodetic(GeodeticCrs::epsg_4979());
    assert_eq!(
        operation_text(projected.conversion(), Some(&source), Some(&target)),
        "+proj=pipeline \
         +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m \
         +step +proj=cart +ellps=WGS84 \
         +step +proj=topocentric +lat_0=55 +lon_0=5 +h_0=0 +ellps=WGS84"
    );
}

// Upstream: test_operation.cpp operation.tmerc_south_oriented_export
// Partial: only the PROJ string half is checked, not the WKT; the error half
// runs in south_oriented_tmerc_needs_zero_easting_northing.
#[test]
fn south_oriented_tmerc_writes_axis() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"Hartebeesthoek94 / Lo29\",\n\
             \x20 BASEGEODCRS[\"Hartebeesthoek94\",\n\
             \x20 \x20 DATUM[\"Hartebeesthoek94\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,LENGTHUNIT[\"metre\",1.0]]]],\n\
             \x20 CONVERSION[\"South African Survey Grid zone 29\",\n\
             \x20 \x20 METHOD[\"Transverse Mercator (South Orientated)\",ID[\"EPSG\",9808]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",29,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Scale factor at natural origin\",1,SCALEUNIT[\"unity\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False easting\",0,LENGTHUNIT[\"metre\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False northing\",0,LENGTHUNIT[\"metre\",1.0]]],\n\
             \x20 CS[cartesian,2],\n\
             \x20 \x20 AXIS[\"westing (Y)\",west,ORDER[1]],\n\
             \x20 \x20 AXIS[\"southing (X)\",south,ORDER[2]],\n\
             \x20 LENGTHUNIT[\"metre\",1.0],\n\
             \x20 ID[\"EPSG\",2053]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=tmerc +axis=wsu +lat_0=0 +lon_0=29 +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.tmerc_south_oriented_export_esri_102470
#[test]
fn south_oriented_tmerc_with_negative_scale_writes_axis() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"Cape_Lo15\",GEOGCS[\"GCS_Cape\",DATUM[\"D_Cape\",\n\
             \x20 SPHEROID[\"Clarke_1880_Arc\",6378249.145,293.4663077]],\n\
             \x20 PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],\n\
             \x20 PROJECTION[\"Transverse_Mercator\"],\n\
             \x20 PARAMETER[\"False_Easting\",0.0],\n\
             \x20 PARAMETER[\"False_Northing\",0.0],\n\
             \x20 PARAMETER[\"Central_Meridian\",15.0],\n\
             \x20 PARAMETER[\"Scale_Factor\",-1.0],\n\
             \x20 PARAMETER[\"Latitude_Of_Origin\",0.0],\n\
             \x20 UNIT[\"Meter\",1.0]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=tmerc +axis=wsu +lat_0=0 +lon_0=15 +k=1 +x_0=0 +y_0=0 +a=6378249.145 +rf=293.4663077 +units=m +no_defs +type=crs"
    );
}

// The approximate form can come from the method itself (C 3942), without
// asking for it in the options.
#[test]
fn approx_method_flag_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_TRANSVERSE_MERCATOR)
            .unwrap()
            .with_approx(true),
        vec![
            coded_param(8801, deg(1.0)),
            coded_param(8802, deg(2.0)),
            coded_param(8805, unity(3.0)),
            coded_param(8806, metre(4.0)),
            coded_param(8807, metre(5.0)),
        ],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=tmerc +approx +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
}

// The conversion name "Popular Visualisation Mercator" writes a web
// mercator step outside a CRS (C 4115).
#[test]
fn popular_visualisation_name_writes_webmerc() {
    let conversion = Conversion::new(
        ObjectProperties::new("Popular Visualisation Mercator"),
        named_method("Mercator"),
        vec![],
    );
    assert_eq!(bare(&conversion), "+proj=webmerc");
}

// A topocentric conversion in a CRS export fails (C 3804).
#[test]
fn topocentric_conversion_in_crs_fails() {
    for code in [
        codes::METHOD_GEOGRAPHIC_TOPOCENTRIC,
        codes::METHOD_GEOCENTRIC_TOPOCENTRIC,
    ] {
        let conversion = Conversion::new(
            ObjectProperties::new(""),
            OperationMethod::from_code(code).unwrap(),
            vec![],
        );
        let crs = Crs::Projected(
            ProjectedCrs::new(
                ObjectProperties::new(""),
                std::sync::Arc::new(GeodeticCrs::epsg_4326()),
                std::sync::Arc::new(conversion),
                CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
            )
            .unwrap(),
        );
        assert!(crs.to_proj_string(&ProjStringOptions::new()).is_err());
    }
}

// A change of vertical unit writes what the factor names (S 3264).
#[test]
fn vertical_unit_factor_writes() {
    let convert = |factor: f64| {
        let conversion = Conversion::new(
            ObjectProperties::new(""),
            OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT).unwrap(),
            vec![OperationParameterValue {
                parameter: OperationParameter::from_code(codes::PARAMETER_UNIT_CONVERSION_SCALAR)
                    .unwrap(),
                value: ParameterValue::Measure(unity(factor)),
            }],
        );
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .unwrap()
    };
    assert_eq!(convert(1.0), "+proj=noop");
    assert_eq!(convert(0.3048), "+proj=unitconvert +z_in=ft +z_out=m");
    assert_eq!(
        convert(0.3048 / 0.304_800_609_601_219),
        "+proj=unitconvert +z_in=ft +z_out=us-ft"
    );
    assert_eq!(convert(2.5), "+proj=affine +s33=2.5");
}

// Without a factor, a change of vertical unit needs two vertical CRSs
// (S 3240).
#[test]
fn vertical_unit_without_factor_and_crs_fails() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR).unwrap(),
        vec![],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// A bound source is skipped, unless it sits inside a compound CRS (C 3887).
#[test]
fn bound_source_writes_inside_compound_only() {
    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let bound = Crs::Bound(BoundCrs::from_nadgrids(
        std::sync::Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326())),
        "foo.gsb",
    ));
    let target = project_utm();
    assert_eq!(
        operation_text(&conversion, Some(&bound), Some(&target)),
        "+proj=utm +zone=31 +ellps=WGS84"
    );
    let vertical = Crs::Vertical(
        VerticalCrs::new(
            ObjectProperties::new(""),
            projrs_core::datum::VerticalDatum::new(ObjectProperties::new("")),
            CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    let compound = Crs::Compound(
        CompoundCrs::new(
            ObjectProperties::new(""),
            vec![std::sync::Arc::new(bound), std::sync::Arc::new(vertical)],
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&compound), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm +zone=31 +ellps=WGS84"
    );
}

// Upstream: test_operation.cpp operation.geocentric_topocentric
// Partial: the operation needs a search upstream; the conversion runs here
// with the target of that test, so the topocentric step and the ellipsoid
// match (C 4431, C 4422).
#[test]
fn geocentric_topocentric_conversion_writes() {
    let conversion = mapped(
        "Geocentric/topocentric conversions",
        vec![metre(3_771_793.97), metre(140_253.34), metre(5_124_304.35)],
    );
    let target = project_utm();
    assert_eq!(
        operation_text(&conversion, None, Some(&target)),
        "+proj=topocentric +X_0=3771793.97 +Y_0=140253.34 +Z_0=5124304.35 +ellps=WGS84"
    );
}

// Upstream: test_operation.cpp operation.odd_mercator_2sp_with_latitude_of_origin
#[test]
fn mercator_2sp_with_latitude_fails() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"unnamed\",\n\
             \x20 GEOGCS[\"WGS 84\",\n\
             \x20 \x20 DATUM[\"WGS_1984\",\n\
             \x20 \x20 \x20 SPHEROID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"7030\"]],\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"6326\"]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"8901\"]],\n\
             \x20 \x20 UNIT[\"degree\",0.0174532925199433,\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"9122\"]],\n\
             \x20 \x20 AUTHORITY[\"EPSG\",\"4326\"]],\n\
             \x20 PROJECTION[\"Mercator_2SP\"],\n\
             \x20 PARAMETER[\"standard_parallel_1\",30],\n\
             \x20 PARAMETER[\"latitude_of_origin\",40],\n\
             \x20 PARAMETER[\"central_meridian\",0],\n\
             \x20 PARAMETER[\"false_easting\",0],\n\
             \x20 PARAMETER[\"false_northing\",0],\n\
             \x20 UNIT[\"metre\",1],\n\
             \x20 AXIS[\"Easting\",EAST],\n\
             \x20 AXIS[\"Northing\",NORTH]]",
        )
        .unwrap()
        .value;
    assert!(crs.to_proj_string(&ProjStringOptions::new()).is_err());
}

// Upstream: test_crs.cpp crs.EPSG_32661_projected_north_pole_north_east
// Partial: the operation needs a search upstream; the same conversion runs
// here with its source and target, so the steps match.
#[test]
fn north_pole_stereographic_writes() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![
            Measure::new(90.0, UnitOfMeasure::DEGREE),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
            Measure::new(0.994, UnitOfMeasure::SCALE_UNITY),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::northing_easting(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 \
         +x_0=2000000 +y_0=2000000 +ellps=WGS84 +step +proj=axisswap +order=2,1"
    );
}

// Upstream: test_crs.cpp crs.EPSG_5041_projected_north_pole_east_north
// Partial: as above, with easting and northing axes.
#[test]
fn north_pole_east_north_stereographic_writes() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![
            Measure::new(90.0, UnitOfMeasure::DEGREE),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
            Measure::new(0.994, UnitOfMeasure::SCALE_UNITY),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=90 +lon_0=0 +k=0.994 \
         +x_0=2000000 +y_0=2000000 +ellps=WGS84"
    );
}

// Upstream: test_crs.cpp crs.EPSG_32761_projected_south_pole_north_east
// Partial: as above, for the south pole.
#[test]
fn south_pole_stereographic_writes() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![
            Measure::new(-90.0, UnitOfMeasure::DEGREE),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
            Measure::new(0.994, UnitOfMeasure::SCALE_UNITY),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::northing_easting(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 \
         +x_0=2000000 +y_0=2000000 +ellps=WGS84 +step +proj=axisswap +order=2,1"
    );
}

// Upstream: test_crs.cpp crs.EPSG_5042_projected_south_pole_east_north
// Partial: as above, with easting and northing axes.
#[test]
fn south_pole_east_north_stereographic_writes() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![
            Measure::new(-90.0, UnitOfMeasure::DEGREE),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
            Measure::new(0.994, UnitOfMeasure::SCALE_UNITY),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
            Measure::new(2_000_000.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(GeodeticCrs::epsg_4326()),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=0 +k=0.994 \
         +x_0=2000000 +y_0=2000000 +ellps=WGS84"
    );
}

// Upstream: test_crs.cpp crs.EPSG_5482_projected_south_pole_south_west
// Partial: as above, on the GRS 1980 ellipsoid.
#[test]
fn grs80_south_pole_stereographic_writes() {
    let grs80 = GeodeticCrs::new(
        ObjectProperties::new(""),
        GeodeticDatum::new(
            ObjectProperties::new(""),
            EllipsoidDefinition::grs1980(),
            PrimeMeridian::greenwich(),
        ),
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap();
    let source = Crs::Geodetic(grs80.clone());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![
            Measure::new(-90.0, UnitOfMeasure::DEGREE),
            Measure::new(180.0, UnitOfMeasure::DEGREE),
            Measure::new(0.994, UnitOfMeasure::SCALE_UNITY),
            Measure::new(5_000_000.0, UnitOfMeasure::METRE),
            Measure::new(1_000_000.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(grs80),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::northing_easting(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=stere +lat_0=-90 +lon_0=180 +k=0.994 \
         +x_0=5000000 +y_0=1000000 +ellps=GRS80 +step +proj=axisswap +order=2,1"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_Krovak_EPSG_5221_as_PROJ_string
// Partial: the database and the search are upstream's; the same conversion
// runs here with its source and target, so the steps match.
#[test]
fn krovak_ferro_east_north_writes() {
    let bessel = EllipsoidDefinition::flattened(
        ObjectProperties::new("Bessel 1841"),
        Measure::new(6_377_397.155, UnitOfMeasure::METRE),
        299.152_812_8,
        "Bessel",
    );
    let ferro = PrimeMeridian::new(
        ObjectProperties::new("Ferro"),
        Measure::new(-(17.0 + 40.0 / 60.0), UnitOfMeasure::DEGREE),
    );
    let base = GeodeticCrs::new(
        ObjectProperties::new(""),
        GeodeticDatum::new(ObjectProperties::new(""), bessel, ferro),
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap();
    let source = Crs::Geodetic(base.clone());
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_KROVAK_NORTH_ORIENTED,
        vec![
            Measure::new(49.5, UnitOfMeasure::DEGREE),
            Measure::new(42.5, UnitOfMeasure::DEGREE),
            Measure::new(30.288_139_752_777_8, UnitOfMeasure::DEGREE),
            Measure::new(78.5, UnitOfMeasure::DEGREE),
            Measure::new(0.9999, UnitOfMeasure::SCALE_UNITY),
            Measure::new(0.0, UnitOfMeasure::METRE),
            Measure::new(0.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let target = Crs::Projected(
        ProjectedCrs::new(
            ObjectProperties::new(""),
            std::sync::Arc::new(base),
            std::sync::Arc::new(conversion.clone()),
            CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +inv +proj=longlat +ellps=bessel +pm=ferro \
         +step +proj=krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 \
         +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +pm=ferro"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_Krovak_with_approximate_alpha_as_PROJ_string
// Partial: as above; the source CRS is read from the PROJ string upstream.
#[test]
fn krovak_approximate_alpha_writes() {
    let crs = projrs_core::proj_string::reader::ProjStringReader::new()
        .read(
            "+proj=krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.28813972222222 +k=0.9999 \
             +x_0=0 +y_0=0 +ellps=bessel +pm=ferro +units=m +no_defs +type=crs",
        )
        .unwrap()
        .value;
    let Crs::Projected(projected) = &crs else {
        panic!("expected a projected CRS");
    };
    let base = Crs::Geodetic(projected.base().as_ref().clone());
    assert_eq!(
        operation_text(projected.conversion(), Some(&base), Some(&crs)),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +inv \
         +proj=longlat +ellps=bessel +pm=ferro +step +proj=krovak +lat_0=49.5 \
         +lon_0=42.5 +alpha=30.2881397222222 +k=0.9999 +x_0=0 +y_0=0 \
         +ellps=bessel +pm=ferro"
    );
}

// Upstream: test_crs.cpp crs.geocentricCRS_non_meter_unit_as_PROJ_string
// Partial: the operation needs a search upstream; its pipeline half runs here
// with the source and target of that test.
#[test]
fn geocentric_kilometre_pipeline_writes() {
    let kilometre = UnitOfMeasure::new("kilometre", 1000.0, UnitKind::Linear);
    let target = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::geocentric(kilometre),
        )
        .unwrap(),
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_GEOGRAPHIC_GEOCENTRIC).unwrap(),
        vec![],
    );
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84 +step \
         +proj=unitconvert +xy_in=m +z_in=m +xy_out=km +z_out=km"
    );
}

// Upstream: test_crs.cpp crs.geocentricCRS_unsupported_unit_as_PROJ_string
// Partial: as above, with a unit that has no PROJ name.
#[test]
fn geocentric_odd_unit_pipeline_writes() {
    let odd = UnitOfMeasure::new("odd", 500.0, UnitKind::Linear);
    let target = Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::geocentric(odd),
        )
        .unwrap(),
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_GEOGRAPHIC_GEOCENTRIC).unwrap(),
        vec![],
    );
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84 +step \
         +proj=unitconvert +xy_in=m +z_in=m +xy_out=500 +z_out=500"
    );
}

// A `PROJ xxx` method still gets the target modifiers (C 4132).
#[test]
fn custom_method_keeps_target_modifiers() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::new(ObjectProperties::new("PROJ my_step")),
        vec![named_param("length", metre(2.0))],
    );
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let target = project_utm();
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=my_step +length=2 +ellps=WGS84"
    );
}

// The axis specification belongs to one conversion (C 4290).
#[test]
fn axis_specification_is_local_to_one_conversion() {
    let conversion = Conversion::from_method_code(
        ObjectProperties::new(""),
        codes::METHOD_KROVAK,
        vec![
            Measure::new(49.5, UnitOfMeasure::DEGREE),
            Measure::new(42.5, UnitOfMeasure::DEGREE),
            Measure::new(30.288_139_752_777_8, UnitOfMeasure::DEGREE),
            Measure::new(78.5, UnitOfMeasure::DEGREE),
            Measure::new(0.9999, UnitOfMeasure::SCALE_UNITY),
            Measure::new(0.0, UnitOfMeasure::METRE),
            Measure::new(0.0, UnitOfMeasure::METRE),
        ],
    )
    .unwrap();
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let target = project_utm();
    let (text, found) = export_conversion(&conversion, Some(&source), Some(&target));
    assert!(found);
    assert!(text.contains("+axis=swu"));
    let plain = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let (_, found) = export_conversion(&plain, Some(&source), Some(&target));
    assert!(!found);
}

// Only transverse Mercator takes `+approx` (C 3936).
#[test]
fn approx_option_leaves_other_methods_alone() {
    let options = ProjStringOptions::new().with_approx_tmerc(true);
    for (code, expected) in [
        (
            codes::METHOD_MERCATOR_VARIANT_A,
            "+proj=merc +lon_0=0 +k=1 +x_0=0 +y_0=0",
        ),
        (
            codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED,
            "+proj=tmerc +axis=wsu +lat_0=0 +lon_0=0 +k=1 +x_0=0 +y_0=0",
        ),
    ] {
        let conversion = Conversion::new(
            ObjectProperties::new(""),
            OperationMethod::from_code(code).unwrap(),
            vec![coded_param(8805, unity(1.0))],
        );
        assert_eq!(conversion.to_proj_string(&options).unwrap(), expected);
    }
}

// Upstream: test_operation.cpp operation.webmerc_import_from_GDAL_wkt1_EPSG_3785_deprecated
// Partial: only the PROJ string is checked, not the conversion WKT.
#[test]
fn web_mercator_wkt1_import_writes() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"Popular Visualisation CRS / Mercator (deprecated)\",    GEOGCS[\"Popular Visualisation CRS\",        DATUM[\"Popular_Visualisation_Datum\",            SPHEROID[\"Popular Visualisation Sphere\",6378137,0,                AUTHORITY[\"EPSG\",\"7059\"]],            TOWGS84[0,0,0,0,0,0,0],            AUTHORITY[\"EPSG\",\"6055\"]],        PRIMEM[\"Greenwich\",0,            AUTHORITY[\"EPSG\",\"8901\"]],        UNIT[\"degree\",0.0174532925199433,            AUTHORITY[\"EPSG\",\"9122\"]],        AUTHORITY[\"EPSG\",\"4055\"]],    PROJECTION[\"Mercator_1SP\"],    PARAMETER[\"central_meridian\",0],    PARAMETER[\"scale_factor\",1],    PARAMETER[\"false_easting\",0],    PARAMETER[\"false_northing\",0],    UNIT[\"metre\",1,        AUTHORITY[\"EPSG\",\"9001\"]],    AXIS[\"X\",EAST],    AXIS[\"Y\",NORTH],    EXTENSION[\"PROJ4\",\"+proj=merc +a=6378137 +b=6378137 +lat_ts=0.0 +lon_0=0.0 +x_0=0.0 +y_0=0 +k=1.0 +units=m +nadgrids=@null +wktext  +no_defs\"]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 \
         +y_0=0 +k=1 +units=m +nadgrids=@null +wktext +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.webmerc_import_from_WKT2_EPSG_3785_deprecated
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn web_mercator_wkt2_import_writes() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"Popular Visualisation CRS / Mercator\",\n\
             \x20 BASEGEODCRS[\"Popular Visualisation CRS\",\n\
             \x20 \x20 DATUM[\"Popular Visualisation Datum\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"Popular Visualisation Sphere\",6378137,0,\n\
             \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]]],\n\
             \x20 CONVERSION[\"Popular Visualisation Mercator\",\n\
             \x20 \x20 METHOD[\"Mercator (1SP) (Spherical)\",\n\
             \x20 \x20 \x20 ID[\"EPSG\",9841]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8801]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8802]],\n\
             \x20 \x20 PARAMETER[\"Scale factor at natural origin\",1,\n\
             \x20 \x20 \x20 SCALEUNIT[\"unity\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8805]],\n\
             \x20 \x20 PARAMETER[\"False easting\",0,\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8806]],\n\
             \x20 \x20 PARAMETER[\"False northing\",0,\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8807]]],\n\
             \x20 CS[Cartesian,2],\n\
             \x20 \x20 AXIS[\"easting (X)\",east,\n\
             \x20 \x20 \x20 ORDER[1],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 \x20 AXIS[\"northing (Y)\",north,\n\
             \x20 \x20 \x20 ORDER[2],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 \
         +y_0=0 +k=1 +units=m +nadgrids=@null +wktext +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.mercator_spherical_import
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn spherical_mercator_import_writes() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"unknown\",\n\
             \x20 BASEGEOGCRS[\"unknown\",\n\
             \x20 \x20 DATUM[\"World Geodetic System 1984\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]],\n\
             \x20 \x20 \x20 ID[\"EPSG\",6326]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8901]]],\n\
             \x20 CONVERSION[\"unknown\",\n\
             \x20 \x20 METHOD[\"Mercator (Spherical)\",\n\
             \x20 \x20 \x20 ID[\"EPSG\",1026]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8801]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",0,\n\
             \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8802]],\n\
             \x20 \x20 PARAMETER[\"False easting\",0,\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8806]],\n\
             \x20 \x20 PARAMETER[\"False northing\",0,\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1],\n\
             \x20 \x20 \x20 ID[\"EPSG\",8807]]],\n\
             \x20 CS[Cartesian,2],\n\
             \x20 \x20 AXIS[\"(E)\",east,\n\
             \x20 \x20 \x20 ORDER[1],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1,\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",9001]]],\n\
             \x20 \x20 AXIS[\"(N)\",north,\n\
             \x20 \x20 \x20 ORDER[2],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1,\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",9001]]]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=merc +R_C +lat_0=0 +lon_0=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

/// A CRS with planetocentric latitude and longitude on WGS 84.
fn planetocentric() -> Crs {
    let axis = |name: &str, direction| {
        Axis::new(
            ObjectProperties::new(name),
            "",
            direction,
            UnitOfMeasure::DEGREE,
        )
    };
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Spherical,
        ObjectProperties::new(""),
        vec![
            axis("Planetocentric latitude", AxisDirection::North),
            axis("Planetocentric longitude", AxisDirection::East),
        ],
    )
    .unwrap();
    Crs::Geodetic(
        GeodeticCrs::new(
            ObjectProperties::new(""),
            GeodeticDatum::epsg_6326(),
            system,
        )
        .unwrap(),
    )
}

// A geocentric latitude conversion inverts the source and writes the target
// (C 3815).
#[test]
fn geocentric_latitude_conversion_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Geographic latitude / Geocentric latitude"),
        vec![],
    );
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let target = planetocentric();
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +proj=geoc +ellps=WGS84 +step \
         +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// A planetocentric source is undone like a geographic one (C 3887).
#[test]
fn planetocentric_source_is_inverted() {
    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let source = planetocentric();
    let target = project_utm();
    assert_eq!(
        operation_text(&conversion, Some(&source), Some(&target)),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert \
         +xy_in=deg +xy_out=rad +step +inv +proj=geoc +ellps=WGS84 +step \
         +proj=utm +zone=31 +ellps=WGS84"
    );
}

/// A parameter known only by its EPSG code.
fn epsg_param(code: i32, value: Measure) -> OperationParameterValue {
    let properties = ObjectProperties::new("").with_id(Identifier::new(Identifier::EPSG, code));
    OperationParameterValue {
        parameter: OperationParameter::new(properties),
        value: ParameterValue::Measure(value),
    }
}

// A similarity transformation writes an affine step (S 3372). `-M * sin(0)`
// is negative zero, which upstream writes without a sign (internal.cpp 370).
#[test]
fn similarity_writes_affine() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_SIMILARITY_TRANSFORMATION).unwrap(),
        vec![
            epsg_param(8621, metre(3.0)),
            epsg_param(8622, metre(4.0)),
            epsg_param(1061, unity(2.0)),
            epsg_param(8614, deg(0.0)),
        ],
    );
    assert_eq!(
        bare(&conversion),
        "+proj=affine +xoff=3 +s11=2 +s12=0 +yoff=4 +s21=0 +s22=2"
    );
}

// The 3D affine method is known by its name (S 3333).
#[test]
fn affine_3d_writes_all_terms() {
    let names = ["A3", "B3", "C0", "C1", "C2", "C3"];
    let mut values: Vec<_> = [8623, 8624, 8625, 8639, 8640, 8641]
        .into_iter()
        .zip(1..)
        .map(|(code, value)| coded_param(code, unity(f64::from(value))))
        .collect();
    values.extend(
        names
            .into_iter()
            .zip(7..)
            .map(|(name, value)| named_param(name, unity(f64::from(value)))),
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("3D Affine parametric transformation"),
        values,
    );
    assert_eq!(
        bare(&conversion),
        "+proj=affine +xoff=1 +s11=2 +s12=3 +s13=7 +yoff=4 +s21=5 +s22=6 +s23=8 \
         +zoff=9 +s31=10 +s32=11 +s33=12"
    );
}

// A height depth reversal swaps the sign of the third axis (S 3579).
#[test]
fn height_depth_reversal_writes_axisswap() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_HEIGHT_DEPTH_REVERSAL).unwrap(),
        vec![],
    );
    assert_eq!(bare(&conversion), "+proj=axisswap +order=1,2,-3");
}
