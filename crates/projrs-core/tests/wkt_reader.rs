//! Reading WKT: texts that upstream's unit tests build, the positions of
//! errors, warnings, and round trips.

#![allow(clippy::panic, clippy::unwrap_used)]

mod crs_samples;

use crs_samples::*;
use projrs_core::conversion::{ParameterValue, Transformation};
use projrs_core::coordinate_system::{Axis, CoordinateSystem, RangeMeaning};
use projrs_core::crs::{BoundCrs, Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::object::Criterion;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktDialect, WktExport, WktObject, WktOptions, WktReader, WktVersion};
use projrs_core::{Outcome, ParseError, ParseErrorKind};

const WGS84: &str = r#"["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563,
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]],
            ID["EPSG",7030]],
        ID["EPSG",6326]],
    PRIMEM["Greenwich",0,
        ANGLEUNIT["degree",0.0174532925199433,
            ID["EPSG",9122]],
        ID["EPSG",8901]],
    CS[ellipsoidal,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
    ID["EPSG",4326]]"#;

fn read(text: &str) -> Result<Outcome<WktObject>, ParseError> {
    WktReader::new().read(text)
}

#[track_caller]
fn read_crs(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

#[track_caller]
fn read_bound(text: &str) -> BoundCrs {
    let Crs::Bound(crs) = read_crs(text) else {
        panic!("not a bound CRS");
    };
    crs
}

#[track_caller]
fn read_transformation(text: &str) -> Transformation {
    let WktObject::Transformation(transformation) = read(text).unwrap().value else {
        panic!("not a transformation");
    };
    transformation
}

fn wkt(object: &impl WktExport, version: WktVersion) -> String {
    object.to_wkt(&WktOptions::new(version)).unwrap()
}

fn compact(text: &str) -> String {
    text.replace([' ', '\n'], "")
}

/// Checks texts that all start in the same way.
#[track_caller]
fn check_endings(start: &str, valid: &[&str], invalid: &[&str]) {
    for ending in valid {
        let result = read(&format!("{start}{ending}"));
        assert!(result.is_ok(), "{ending}: {result:?}");
    }
    for ending in invalid {
        assert!(read(&format!("{start}{ending}")).is_err(), "{ending}");
    }
}

// Upstream: test_io.cpp wkt_parse.wkt2_GEODCRS_EPSG_4326
// Upstream: test_io.cpp wkt_parse.wkt2_long_GEODETICCRS_EPSG_4326
// Upstream: test_io.cpp wkt_parse.wkt2_2019_GEOGCRS_EPSG_4326
// Upstream: test_io.cpp wkt_parse.wkt2_2019_long_GEOGRAPHICCRS_EPSG_4326
#[test]
fn keywords_have_long_forms() {
    for keyword in ["GEODCRS", "GEODETICCRS", "GEOGCRS", "GEOGRAPHICCRS"] {
        let crs = read_crs(&format!("{keyword}{WGS84}"));
        assert_eq!(crs, GeodeticCrs::epsg_4326().into(), "{keyword}");
    }
}

// Upstream: test_io.cpp wkt_parse.cs_with_AXISMINVAL_AXISMAXVAL_RANGEMEANING
#[test]
fn axes_have_ranges() {
    let text = r#"PROJCRS["dummy",
    BASEGEOGCRS["WGS 84",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1,
                    ID["EPSG",9001]]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8901]]],
    CONVERSION["dummy",
        METHOD["dummy"],
        PARAMETER["dummy",1]],
    CS[Cartesian,2],
        AXIS["latitude",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433],
            AXISMINVALUE[0],
            AXISMAXVALUE[360],
            RANGEMEANING[wrapAround]]]"#;
    let crs = read_crs(text);
    let range = |axis: &Axis| (axis.minimum(), axis.maximum(), axis.range_meaning());
    let axes = crs.coordinate_system().unwrap().axes();
    let expected = [
        (None, None, None),
        (Some(0.0), Some(360.0), Some(RangeMeaning::Wraparound)),
    ];
    assert_eq!(axes.iter().map(range).collect::<Vec<_>>(), expected);
    let expected = text.replace("wrapAround", "wraparound");
    assert_eq!(wkt(&crs, WktVersion::Wkt2_2019), expected);
}

/// A coordinate operation without some of its parts.
fn operation(version: WktVersion, without: &str, replacement: &str) -> String {
    let crs = |crs: GeodeticCrs| {
        let options = WktOptions::new(version).with_ids(false);
        crs.to_wkt(&options).unwrap()
    };
    let parts = [
        format!("SOURCECRS[{}]", crs(GeodeticCrs::epsg_4326())),
        format!("TARGETCRS[{}]", crs(GeodeticCrs::epsg_4807())),
        r#"METHOD["operationMethodName",ID["codeSpaceOperationMethod","codeOperationMethod"]]"#
            .to_owned(),
        r#"PARAMETERFILE["paramName","foo.bin"]"#.to_owned(),
        format!("INTERPOLATIONCRS[{}]", crs(GeodeticCrs::epsg_4979())),
        "OPERATIONACCURACY[0.1]".to_owned(),
        r#"ID["codeSpaceTransformation","codeTransformation"]"#.to_owned(),
        r#"REMARK["my remarks"]"#.to_owned(),
    ];
    let mut text = r#"COORDINATEOPERATION["transformationName""#.to_owned();
    if version == WktVersion::Wkt2_2019 {
        text += r#",VERSION["my version"]"#;
    }
    for part in parts {
        let is_left_out = !without.is_empty() && part.starts_with(without);
        let part = if is_left_out { replacement } else { &part };
        if !part.is_empty() {
            text.push(',');
            text += part;
        }
    }
    text.push(']');
    text
}

// Upstream: test_io.cpp wkt_parse.COORDINATEOPERATION
// Upstream: test_io.cpp wkt_parse.COORDINATEOPERATION_wkt2_2019
#[test]
fn transformations_are_read() {
    for version in [WktVersion::Wkt2_2015, WktVersion::Wkt2_2019] {
        let text = operation(version, "", "");
        let transformation = read_transformation(&text);
        let properties = transformation.properties();
        assert_eq!(properties.name(), "transformationName");
        let [id] = properties.identifiers() else {
            panic!("expected one identifier");
        };
        assert_eq!(id.code_space(), Some("codeSpaceTransformation"));
        assert_eq!(id.code(), "codeTransformation");
        let accuracies = transformation.accuracies().iter();
        let accuracies: Vec<_> = accuracies.map(|accuracy| accuracy.value()).collect();
        assert_eq!(accuracies, ["0.1"]);
        let name = |crs: &Crs| crs.properties().name().to_owned();
        assert_eq!(name(transformation.source_crs()), "WGS 84");
        assert_eq!(name(transformation.target_crs()), "NTF (Paris)");
        let interpolation = transformation.interpolation_crs().unwrap();
        assert_eq!(name(interpolation), "WGS 84");
        let method = transformation.method().properties().name();
        assert_eq!(method, "operationMethodName");
        assert_eq!(transformation.values().len(), 1);

        assert_eq!(compact(&wkt(&transformation, version)), compact(&text));
        if version == WktVersion::Wkt2_2019 {
            assert_eq!(transformation.version(), Some("my version"));
            assert!(!wkt(&transformation, WktVersion::Wkt2_2015).contains("VERSION"));
        }
    }
}

// Upstream: test_io.cpp wkt_parse.invalid_COORDINATEOPERATION
#[test]
fn transformations_need_their_parts() {
    let is_valid = |without, replacement| {
        read(&operation(WktVersion::Wkt2_2015, without, replacement)).is_ok()
    };
    assert!(is_valid("INTERPOLATIONCRS", ""));
    assert!(!is_valid("SOURCECRS", ""));
    assert!(!is_valid("SOURCECRS", "SOURCECRS[FOO]"));
    assert!(!is_valid("TARGETCRS", ""));
    assert!(!is_valid("TARGETCRS", "TARGETCRS[FOO]"));
    assert!(!is_valid("METHOD", ""));
    assert!(!is_valid("METHOD", "METHOD[]"));
}

fn my_projected_crs() -> Crs {
    let base = GeodeticCrs::new(
        named("my GEOGCRS"),
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::latitude_longitude(DEGREE),
    )
    .unwrap();
    let system = CoordinateSystem::easting_northing(METRE);
    ProjectedCrs::new(named("my PROJCRS"), base, utm(31), system)
        .unwrap()
        .into()
}

/// A bound CRS with the given transformation.
fn bound(transformation: &str) -> String {
    let source = wkt(&my_projected_crs(), WktVersion::Wkt2_2015);
    let target = wkt(&GeodeticCrs::epsg_4326(), WktVersion::Wkt2_2015);
    format!("BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}]{transformation}]")
}

#[track_caller]
fn check_towgs84(crs: &BoundCrs, names: (&str, &str), expected: [f64; 7]) {
    assert_eq!(crs.base().properties().name(), names.0);
    assert_eq!(crs.hub().properties().name(), "WGS 84");
    let transformation = crs.transformation();
    assert_eq!(transformation.source_crs().properties().name(), names.1);
    let values = transformation.towgs84_parameters().unwrap();
    for (value, expected) in values.iter().zip(expected) {
        assert!((value - expected).abs() <= 1e-10, "{values:?}");
    }
}

// Upstream: test_io.cpp wkt_parse.BOUNDCRS_transformation_from_names
// Upstream: test_io.cpp wkt_parse.BOUNDCRS_transformation_from_codes
#[test]
fn transformations_of_bound_crs_are_found_by_name_or_code() {
    let by_name = r#",ABRIDGEDTRANSFORMATION["Transformation to WGS84",
        METHOD["Coordinate Frame"],
        PARAMETER["X-axis translation",1],
        PARAMETER["Y-axis translation",2],
        PARAMETER["Z-axis translation",3],
        PARAMETER["X-axis rotation",-4],
        PARAMETER["Y-axis rotation",-5],
        PARAMETER["Z-axis rotation",-6],
        PARAMETER["Scale difference",1.000007]]"#;
    let by_code = r#",ABRIDGEDTRANSFORMATION["Transformation to WGS84",
        METHOD["bla",ID["EPSG",1032]],
        PARAMETER["tx",1,ID["EPSG",8605]],
        PARAMETER["ty",2,ID["EPSG",8606]],
        PARAMETER["tz",3,ID["EPSG",8607]],
        PARAMETER["rotx",-4,ID["EPSG",8608]],
        PARAMETER["roty",-5,ID["EPSG",8609]],
        PARAMETER["rotz",-6,ID["EPSG",8610]],
        PARAMETER["scale",1.000007,ID["EPSG",8611]]]"#;
    for transformation in [by_name, by_code] {
        check_towgs84(
            &read_bound(&bound(transformation)),
            ("my PROJCRS", "my GEOGCRS"),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        );
    }
}

// Upstream: test_io.cpp wkt_parse.invalid_BOUNDCRS
#[test]
fn bound_crs_need_their_parts() {
    let transformation = r#",ABRIDGEDTRANSFORMATION["foo",METHOD["bar"],PARAMETER["foo",1.0]]"#;
    let source = wkt(&my_projected_crs(), WktVersion::Wkt2_2015);
    let target = wkt(&GeodeticCrs::epsg_4326(), WktVersion::Wkt2_2015);
    assert!(read(&bound(transformation)).is_ok());
    for text in [
        format!("BOUNDCRS[TARGETCRS[{target}]{transformation}]"),
        format!("BOUNDCRS[SOURCECRS[foo],TARGETCRS[{target}]{transformation}]"),
        format!("BOUNDCRS[SOURCECRS[{source}]{transformation}]"),
        format!("BOUNDCRS[SOURCECRS[{source}],TARGETCRS[\"foo\"]{transformation}]"),
        bound(""),
        bound(r#",ABRIDGEDTRANSFORMATION["foo"],PARAMETER["foo",1.0]"#),
        bound(r#",ABRIDGEDTRANSFORMATION["foo",METHOD[],PARAMETER["foo",1.0]]"#),
    ] {
        assert!(read(&text).is_err(), "{text}");
    }
}

// Upstream: test_io.cpp wkt_parse.geogcs_TOWGS84_3terms
// Upstream: test_io.cpp wkt_parse.projcs_TOWGS84_7terms
#[test]
fn towgs84_makes_a_bound_crs() {
    let geographic = |towgs84| {
        format!(
            r#"GEOGCS["my GEOGCRS",
    DATUM["WGS_1984",
        SPHEROID["WGS 84",6378137,298.257223563],
        TOWGS84[{towgs84}]],
    PRIMEM["Greenwich",0],
    UNIT["degree",0.0174532925199433]]"#
        )
    };
    let crs = read_bound(&geographic("1,2,3"));
    let names = ("my GEOGCRS", "my GEOGCRS");
    check_towgs84(&crs, names, [1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0]);

    let crs = read_bound(&format!(
        r#"PROJCS["my PROJCRS",{},
    PROJECTION["Transverse_Mercator"],
    PARAMETER["latitude_of_origin",0],
    PARAMETER["central_meridian",3],
    PARAMETER["scale_factor",0.9996],
    PARAMETER["false_easting",500000],
    PARAMETER["false_northing",0],
    UNIT["metre",1]]"#,
        geographic("1,2,3,4,5,6,7")
    ));
    let names = ("my PROJCRS", "my GEOGCRS");
    check_towgs84(&crs, names, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
}

// Upstream: test_io.cpp wkt_parse.invalid_UNIT
#[test]
fn units_need_a_factor() {
    check_endings(
        r#"GEODCRS["x",DATUM["x",SPHEROID["x",1,0.5]],CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude",east],"#,
        &[r#"UNIT["degree",0.0174532925199433]]"#],
        &[
            r#"UNIT["x"]]]"#,
            r#"UNIT["x","invalid"]]]"#,
            r#"UNIT["x",1,ID["x"]]]]"#,
            // Without the extra brackets of upstream's test.
            r#"UNIT["x"]]"#,
            r#"UNIT["x","invalid"]]"#,
            r#"UNIT["x",1,ID["x"]]]"#,
        ],
    );
}

// Upstream: test_io.cpp wkt_parse.invalid_CS_of_GEODCRS
#[test]
fn coordinate_systems_need_matching_axes() {
    let degree = r#"UNIT["degree",0.0174532925199433]"#;
    let axes = |before: &str| format!("{before}{degree}]");
    check_endings(
        r#"GEODCRS["x",DATUM["x",SPHEROID["x",1,0.5]]"#,
        &[&axes(
            r#",CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude",east],"#,
        )],
        &[
            "]",
            ",CS[x]]",
            ",CS[x,2]]",
            ",CS[ellipsoidal,0]]",
            r#",CS[ellipsoidal,"x"]]"#,
            r#",CS[invalid,2],AXIS["latitude",north],AXIS["longitude",east]]"#,
            &axes(r#",CS[Cartesian,2],AXIS["latitude",north],AXIS["longitude",east],"#),
            &axes(r#",CS[ellipsoidal,2],AXIS["latitude",north],"#),
            &axes(r#",CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude"],"#),
            &axes(r#",CS[ellipsoidal,2],AXIS["latitude",north,ORDER[]],AXIS["longitude",east],"#),
            &axes(
                r#",CS[ellipsoidal,2],AXIS["latitude",north,ORDER["x"]],AXIS["longitude",east],"#,
            ),
            &axes(r#",CS[ellipsoidal,2],AXIS["latitude",north,ORDER[2]],AXIS["longitude",east],"#),
            r#",CS[vertical,1],AXIS["gravity-related height (H)",up],UNIT["metre",1]]"#,
        ],
    );
}

// Upstream: test_io.cpp wkt_parse.invalid_DYNAMIC
#[test]
fn dynamic_datums_need_an_epoch() {
    let text = |dynamic| {
        format!(
            r#"GEOGCRS["WGS 84 (G1762)",{dynamic},TRF["World Geodetic System 1984 (G1762)",ELLIPSOID["WGS 84",6378137,298.257223563]],CS[ellipsoidal,3],AXIS["(lat)",north,ANGLEUNIT["degree",0.0174532925199433]],AXIS["(lon)",east,ANGLEUNIT["degree",0.0174532925199433]],AXIS["ellipsoidal height (h)",up,LENGTHUNIT["metre",1.0]]]"#
        )
    };
    assert!(read(&text("DYNAMIC[FRAMEEPOCH[2015]]")).is_ok());
    for dynamic in [
        "DYNAMIC[]",
        "DYNAMIC[FRAMEEPOCH[]]",
        r#"DYNAMIC[FRAMEEPOCH["invalid"]]"#,
    ] {
        assert!(read(&text(dynamic)).is_err(), "{dynamic}");
    }
}

// Upstream: test_io.cpp wkt_parse.invalid_PROJCRS
#[test]
fn projected_crs_need_their_parts() {
    assert!(read(r#"PROJCRS["WGS 84 / UTM zone 31N"]"#).is_err());
    let system = r#"CS[Cartesian,2],AXIS["(E)",east],AXIS["(N)",north],UNIT["metre",1]]"#;
    check_endings(
        r#"PROJCRS["WGS 84 / UTM zone 31N",BASEGEOGCRS["WGS 84",DATUM["WGS_1984",ELLIPSOID["WGS 84",6378137,298.257223563]],UNIT["degree",0.0174532925199433]]"#,
        &[&format!(r#",CONVERSION["x",METHOD["y"]],{system}"#)],
        &[
            "]",
            r#",CONVERSION["x"]]"#,
            r#",CONVERSION["x",METHOD[]]]"#,
            r#",CONVERSION["x",METHOD["y"],PARAMETER["z"]]]"#,
            r#",CONVERSION["x",METHOD["y"],PARAMETER["z","foo"]]]"#,
            r#",CONVERSION["x",METHOD["y"]]]"#,
            r#",CONVERSION["x",METHOD["y"]],CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude",east]]"#,
            r#",CONVERSION["x",METHOD["y"]],CS[Cartesian,2],AXIS["easting (X)",south,MERIDIAN[90]],AXIS["northing (Y)",south]]"#,
            r#",CONVERSION["x",METHOD["y"]],CS[Cartesian,2],AXIS["easting (X)",south,MERIDIAN["x",UNIT["degree",0.0174532925199433]]],AXIS["northing (Y)",south]]"#,
            // Only one part is wrong.
            &format!(r#",CONVERSION["x"],{system}"#),
            &format!(r#",CONVERSION["x",METHOD[]],{system}"#),
            &format!(r#",CONVERSION["x",METHOD["y"],PARAMETER["z"]],{system}"#),
            &format!(r#",CONVERSION["x",METHOD["y"],PARAMETER["z","foo"]],{system}"#),
        ],
    );
}

// Upstream: test_io.cpp wkt_parse.invalid_PROJCS
#[test]
fn projected_crs_of_wkt1_need_their_parts() {
    check_endings(
        r#"PROJCS["WGS 84 / UTM zone 31N",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["x",0],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AXIS["latitude",NORTH],
        AXIS["longitude",EAST],
        AUTHORITY["EPSG","4326"]]"#,
        &[r#",PROJECTION["x"],PARAMETER["z",1],UNIT["metre",1]]"#],
        &[
            "]",
            r#",PROJECTION[],UNIT["metre",1]]"#,
            r#",PROJECTION["x"],PARAMETER["z"],UNIT["metre",1]]"#,
            r#",PROJECTION["x"],PARAMETER["z",1]]"#,
        ],
    );
}

/// Names and parameters in WKT of Esri, then in WKT 2.
const ESRI_PROJECTIONS: &str = "\
Plate_Carree | False_Easting=1, False_Northing=2, Central_Meridian=3 | Equidistant Cylindrical | Latitude of 1st standard parallel=0, Longitude of natural origin=3, False easting=1, False northing=2
Equidistant_Cylindrical | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Equidistant Cylindrical | Latitude of 1st standard parallel=4, Longitude of natural origin=3, False easting=1, False northing=2
Miller_Cylindrical | False_Easting=1, False_Northing=2, Central_Meridian=3 | Miller Cylindrical | Longitude of natural origin=3, False easting=1, False northing=2
Mercator | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Mercator (variant B) | Latitude of 1st standard parallel=4, Longitude of natural origin=3, False easting=1, False northing=2
Gauss_Kruger | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Transverse Mercator | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Transverse_Mercator | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Transverse Mercator | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Transverse_Mercator_Complex | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Transverse Mercator | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Albers | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Standard_Parallel_2=5, Latitude_Of_Origin=6 | Albers Equal Area | Latitude of false origin=6, Longitude of false origin=3, Latitude of 1st standard parallel=4, Latitude of 2nd standard parallel=5, Easting at false origin=1, Northing at false origin=2
Sinusoidal | False_Easting=1, False_Northing=2, Central_Meridian=3 | Sinusoidal | Longitude of natural origin=3, False easting=1, False northing=2
Mollweide | False_Easting=1, False_Northing=2, Central_Meridian=3 | Mollweide | Longitude of natural origin=3, False easting=1, False northing=2
Eckert_I | False_Easting=1, False_Northing=2, Central_Meridian=3 | Eckert I | Longitude of natural origin=3, False easting=1, False northing=2
Gall_Stereographic | False_Easting=1, False_Northing=2, Central_Meridian=3 | Gall Stereographic | Longitude of natural origin=3, False easting=1, False northing=2
Patterson | False_Easting=1, False_Northing=2, Central_Meridian=3 | Patterson | Longitude of natural origin=3, False easting=1, False northing=2
Natural_Earth | False_Easting=1, False_Northing=2, Central_Meridian=3 | Natural Earth | Longitude of natural origin=3, False easting=1, False northing=2
Natural_Earth_II | False_Easting=1, False_Northing=2, Central_Meridian=3 | Natural Earth II | Longitude of natural origin=3, False easting=1, False northing=2
Compact_Miller | False_Easting=1, False_Northing=2, Central_Meridian=3 | Compact Miller | Longitude of natural origin=3, False easting=1, False northing=2
Times | False_Easting=1, False_Northing=2, Central_Meridian=3 | Times | Longitude of natural origin=3, False easting=1, False northing=2
Flat_Polar_Quartic | False_Easting=1, False_Northing=2, Central_Meridian=3 | Flat Polar Quartic | Longitude of natural origin=3, False easting=1, False northing=2
Behrmann | False_Easting=1, False_Northing=2, Central_Meridian=3 | Lambert Cylindrical Equal Area | Latitude of 1st standard parallel=30, Longitude of natural origin=3, False easting=1, False northing=2
Winkel_I | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Winkel I | Longitude of natural origin=3, Latitude of 1st standard parallel=4, False easting=1, False northing=2
Winkel_II | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Winkel II | Longitude of natural origin=3, Latitude of 1st standard parallel=4, False easting=1, False northing=2
Lambert_Conformal_Conic | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Scale_Factor=5, Latitude_Of_Origin=4 | Lambert Conic Conformal (1SP) | Latitude of natural origin=4, Longitude of natural origin=3, Scale factor at natural origin=5, False easting=1, False northing=2
Lambert_Conformal_Conic | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Standard_Parallel_2=5, Latitude_Of_Origin=6 | Lambert Conic Conformal (2SP) | Latitude of false origin=6, Longitude of false origin=3, Latitude of 1st standard parallel=4, Latitude of 2nd standard parallel=5, Easting at false origin=1, Northing at false origin=2
Lambert_Conformal_Conic | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Standard_Parallel_2=5, Scale_Factor=1.0, Latitude_Of_Origin=6 | Lambert Conic Conformal (2SP) | Latitude of false origin=6, Longitude of false origin=3, Latitude of 1st standard parallel=4, Latitude of 2nd standard parallel=5, Easting at false origin=1, Northing at false origin=2
Polyconic | False_Easting=1, False_Northing=2, Central_Meridian=3, Latitude_Of_Origin=4 | American Polyconic | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Quartic_Authalic | False_Easting=1, False_Northing=2, Central_Meridian=3 | Quartic Authalic | Longitude of natural origin=3, False easting=1, False northing=2
Loximuthal | False_Easting=1, False_Northing=2, Central_Meridian=3, Central_Parallel=4 | Loximuthal | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Bonne | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Bonne | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Hotine_Oblique_Mercator_Two_Point_Natural_Origin | False_Easting=1, False_Northing=2, Latitude_Of_1st_Point=3, Latitude_Of_2nd_Point=4, Scale_Factor=5, Longitude_Of_1st_Point=6, Longitude_Of_2nd_Point=7, Latitude_Of_Center=8 | Hotine Oblique Mercator Two Point Natural Origin | Latitude of projection centre=8, Latitude of 1st point=3, Longitude of 1st point=6, Latitude of 2nd point=4, Longitude of 2nd point=7, Scale factor at projection centre=5, Easting at projection centre=1, Northing at projection centre=2
Stereographic | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Stereographic | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Stereographic | False_Easting=1, False_Northing=2, longitude_of_center=3, Scale_Factor=4, latitude_of_center=5 | Stereographic | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Stereographic | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=90 | Polar Stereographic (variant A) | Latitude of natural origin=90, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Stereographic | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=-90 | Polar Stereographic (variant A) | Latitude of natural origin=-90, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Equidistant_Conic | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Standard_Parallel_2=5, Latitude_Of_Origin=6 | Equidistant Conic | Latitude of false origin=6, Longitude of false origin=3, Latitude of 1st standard parallel=4, Latitude of 2nd standard parallel=5, Easting at false origin=1, Northing at false origin=2
Cassini | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=1, Latitude_Of_Origin=4 | Cassini-Soldner | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Van_der_Grinten_I | False_Easting=1, False_Northing=2, Central_Meridian=3 | Van Der Grinten | Longitude of natural origin=3, False easting=1, False northing=2
Robinson | False_Easting=1, False_Northing=2, Central_Meridian=3 | Robinson | Longitude of natural origin=3, False easting=1, False northing=2
Two_Point_Equidistant | False_Easting=1, False_Northing=2, Latitude_Of_1st_Point=3, Latitude_Of_2nd_Point=4, Longitude_Of_1st_Point=5, Longitude_Of_2nd_Point=6 | Two Point Equidistant | Latitude of 1st point=3, Longitude of 1st point=5, Latitude of 2nd point=4, Longitude of 2nd point=6, False easting=1, False northing=2
Azimuthal_Equidistant | False_Easting=1, False_Northing=2, Central_Meridian=3, Latitude_Of_Origin=4 | Azimuthal Equidistant | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Lambert_Azimuthal_Equal_Area | False_Easting=1, False_Northing=2, Central_Meridian=3, Latitude_Of_Origin=4 | Lambert Azimuthal Equal Area | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Cylindrical_Equal_Area | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Lambert Cylindrical Equal Area | Latitude of 1st standard parallel=4, Longitude of natural origin=3, False easting=1, False northing=2
Hotine_Oblique_Mercator_Azimuth_Natural_Origin | False_Easting=1, False_Northing=2, Scale_Factor=3, Azimuth=4, Longitude_Of_Center=5, Latitude_Of_Center=6 | Hotine Oblique Mercator (variant A) | Latitude of projection centre=6, Longitude of projection centre=5, Azimuth at projection centre=4, Angle from Rectified to Skew Grid=4, Scale factor at projection centre=3, False easting=1, False northing=2
Hotine_Oblique_Mercator_Azimuth_Center | False_Easting=1, False_Northing=2, Scale_Factor=3, Azimuth=4, Longitude_Of_Center=5, Latitude_Of_Center=6 | Hotine Oblique Mercator (variant B) | Latitude of projection centre=6, Longitude of projection centre=5, Azimuth at projection centre=4, Angle from Rectified to Skew Grid=4, Scale factor at projection centre=3, Easting at projection centre=1, Northing at projection centre=2
Double_Stereographic | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Oblique Stereographic | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Krovak | False_Easting=1, False_Northing=2, Pseudo_Standard_Parallel_1=3, Scale_Factor=4, Azimuth=5, Longitude_Of_Center=6, Latitude_Of_Center=7, X_Scale=1, Y_Scale=1, XY_Plane_Rotation=0 | Krovak | Latitude of projection centre=7, Longitude of origin=6, Co-latitude of cone axis=5, Latitude of pseudo standard parallel=3, Scale factor on pseudo standard parallel=4, False easting=1, False northing=2
Krovak | False_Easting=1, False_Northing=2, Pseudo_Standard_Parallel_1=3, Scale_Factor=4, Azimuth=5, Longitude_Of_Center=6, Latitude_Of_Center=7, X_Scale=-1, Y_Scale=1, XY_Plane_Rotation=90 | Krovak (North Orientated) | Latitude of projection centre=7, Longitude of origin=6, Co-latitude of cone axis=5, Latitude of pseudo standard parallel=3, Scale factor on pseudo standard parallel=4, False easting=1, False northing=2
New_Zealand_Map_Grid | False_Easting=1, False_Northing=2, Longitude_Of_Origin=3, Latitude_Of_Origin=4 | New Zealand Map Grid | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Orthographic | False_Easting=1, False_Northing=2, Longitude_Of_Center=3, Latitude_Of_Center=4 | Orthographic (Spherical) | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Local | False_Easting=1, False_Northing=2, Scale_Factor=1.25, Azimuth=15, Longitude_Of_Center=3, Latitude_Of_Center=4 | Local Orthographic | Latitude of projection centre=4, Longitude of projection centre=3, Azimuth at projection centre=15, Scale factor at projection centre=1.25, Easting at projection centre=1, Northing at projection centre=2
Winkel_Tripel | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Winkel Tripel | Longitude of natural origin=3, Latitude of 1st standard parallel=4, False easting=1, False northing=2
Aitoff | False_Easting=1, False_Northing=2, Central_Meridian=3 | Aitoff | Longitude of natural origin=3, False easting=1, False northing=2
Craster_Parabolic | False_Easting=1, False_Northing=2, Central_Meridian=3 | Craster Parabolic | Longitude of natural origin=3, False easting=1, False northing=2
Gnomonic | False_Easting=1, False_Northing=2, Longitude_Of_Center=3, Latitude_Of_Center=4 | Gnomonic | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Stereographic_North_Pole | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Polar Stereographic (variant B) | Latitude of standard parallel=4, Longitude of origin=3, False easting=1, False northing=2
Stereographic_South_Pole | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=-4 | Polar Stereographic (variant B) | Latitude of standard parallel=-4, Longitude of origin=3, False easting=1, False northing=2
Rectified_Skew_Orthomorphic_Natural_Origin | False_Easting=1, False_Northing=2, Scale_Factor=3, Azimuth=4, Longitude_Of_Center=5, Latitude_Of_Center=6, XY_Plane_Rotation=7 | Hotine Oblique Mercator (variant A) | Latitude of projection centre=6, Longitude of projection centre=5, Azimuth at projection centre=4, Angle from Rectified to Skew Grid=7, Scale factor at projection centre=3, False easting=1, False northing=2
Rectified_Skew_Orthomorphic_Center | False_Easting=1, False_Northing=2, Scale_Factor=3, Azimuth=4, Longitude_Of_Center=5, Latitude_Of_Center=6, XY_Plane_Rotation=7 | Hotine Oblique Mercator (variant B) | Latitude of projection centre=6, Longitude of projection centre=5, Azimuth at projection centre=4, Angle from Rectified to Skew Grid=7, Scale factor at projection centre=3, Easting at projection centre=1, Northing at projection centre=2
Goode_Homolosine | False_Easting=1, False_Northing=2, Central_Meridian=3, Option=0.0 | Goode Homolosine | Longitude of natural origin=3, False easting=1, False northing=2
Goode_Homolosine | False_Easting=1, False_Northing=2, Central_Meridian=3, Option=1.0 | Interrupted Goode Homolosine | Longitude of natural origin=3, False easting=1, False northing=2
Goode_Homolosine | False_Easting=1, False_Northing=2, Central_Meridian=3, Option=2.0 | Interrupted Goode Homolosine Ocean | Longitude of natural origin=3, False easting=1, False northing=2
Equidistant_Cylindrical_Ellipsoidal | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4 | Equidistant Cylindrical | Latitude of 1st standard parallel=4, Longitude of natural origin=3, False easting=1, False northing=2
Laborde_Oblique_Mercator | False_Easting=1, False_Northing=2, Scale_Factor=3, Azimuth=4, Longitude_Of_Center=5, Latitude_Of_Center=6 | Laborde Oblique Mercator | Latitude of projection centre=6, Longitude of projection centre=5, Azimuth at projection centre=4, Scale factor at projection centre=3, False easting=1, False northing=2
Mercator_Variant_A | False_Easting=1, False_Northing=2, Scale_Factor=3, Central_Meridian=4 | Mercator (variant A) | Longitude of natural origin=4, Scale factor at natural origin=3, False easting=1, False northing=2
Mercator_Variant_C | False_Easting=1, False_Northing=2, Standard_Parallel_1=3, Central_Meridian=4 | Mercator (variant B) | Latitude of 1st standard parallel=3, Longitude of natural origin=4, False easting=1, False northing=2
Transverse_Cylindrical_Equal_Area | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5 | Transverse Cylindrical Equal Area | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Gnomonic_Ellipsoidal | False_Easting=1, False_Northing=2, Longitude_Of_Center=3, Latitude_Of_Center=4 | Gnomonic | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Wagner_IV | False_Easting=1, False_Northing=2, Central_Meridian=3, Latitude_Of_Center=0 | Wagner IV | Longitude of natural origin=3, False easting=1, False northing=2
Wagner_V | False_Easting=1, False_Northing=2, Central_Meridian=3 | Wagner V | Longitude of natural origin=3, False easting=1, False northing=2
Wagner_VII | False_Easting=1, False_Northing=2, Central_Meridian=3 | Wagner VII | Longitude of natural origin=3, False easting=1, False northing=2
Geostationary_Satellite | False_Easting=1, False_Northing=2, Longitude_Of_Center=3, Height=4, Option=0.0 | Geostationary Satellite (Sweep Y) | Longitude of natural origin=3, Satellite Height=4, False easting=1, False northing=2
Mercator_Auxiliary_Sphere | False_Easting=1, False_Northing=2, Central_Meridian=3, Standard_Parallel_1=4, Auxiliary_Sphere_Type=0 | Popular Visualisation Pseudo Mercator | Latitude of natural origin=4, Longitude of natural origin=3, False easting=1, False northing=2
Vertical_Near_Side_Perspective | False_Easting=1, False_Northing=2, Longitude_Of_Center=3, Latitude_Of_Center=4, Height=5 | Vertical Perspective | Latitude of topocentric origin=4, Longitude of topocentric origin=3, Viewpoint height=5, False easting=1, False northing=2
Equal_Earth | False_Easting=1, False_Northing=2, Central_Meridian=3 | Equal Earth | Longitude of natural origin=3, False easting=1, False northing=2
Peirce_Quincuncial | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5, Option=0 | Peirce Quincuncial (Square) | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Peirce_Quincuncial | False_Easting=1, False_Northing=2, Central_Meridian=3, Scale_Factor=4, Latitude_Of_Origin=5, Option=1 | Peirce Quincuncial (Diamond) | Latitude of natural origin=5, Longitude of natural origin=3, Scale factor at natural origin=4, False easting=1, False northing=2
Unknown_Method | False_Easting=1, False_Northing=2, Longitude_Of_Origin=3, Latitude_Of_Origin=4 | Unknown_Method | False_Easting=1, False_Northing=2, Longitude_Of_Origin=3, Latitude_Of_Origin=4
";

// Upstream: test_io.cpp wkt_parse.esri_projcs
#[test]
fn projections_of_esri_are_read() {
    for line in ESRI_PROJECTIONS.lines() {
        let fields: Vec<_> = line.split(" | ").collect();
        let [esri_name, esri_parameters, name, parameters] = fields[..] else {
            panic!("{line}");
        };
        let mut text = format!(
            "PROJCS[\"{}\",GEOGCS[\"unnamed\",DATUM[\"unnamed\",SPHEROID[\"unnamed\",\
             6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],\
             UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"{esri_name}\"],",
            if esri_name == "Plate_Carree" {
                "Plate Carree"
            } else {
                "unnamed"
            }
        );
        for parameter in esri_parameters.split(", ") {
            let (name, value) = parameter.split_once('=').unwrap();
            text += &format!("PARAMETER[\"{name}\",{value}],");
        }
        text += "UNIT[\"Meter\",1.0]]";

        let crs = read_crs(&text);
        let conversion = as_projected(&crs).conversion();
        assert_eq!(conversion.method().properties().name(), name);
        let values = conversion.values().iter();
        let values: Vec<_> = values
            .map(|value| {
                let ParameterValue::Measure(measure) = &value.value else {
                    panic!("{esri_name}: not a number");
                };
                let name = value.parameter.properties().name().to_owned();
                (name, measure.value())
            })
            .collect();
        let expected: Vec<(String, f64)> = parameters
            .split(", ")
            .map(|parameter| {
                let (name, value) = parameter.split_once('=').unwrap();
                (name.to_owned(), value.parse().unwrap())
            })
            .collect();
        assert_eq!(values, expected, "{esri_name}");

        let written = match esri_name {
            "Transverse_Mercator_Complex" => "Transverse_Mercator",
            "Equidistant_Cylindrical_Ellipsoidal" => "Equidistant_Cylindrical",
            "Mercator_Variant_C" => "Mercator",
            "Gnomonic_Ellipsoidal" => "Gnomonic",
            other => other,
        };
        let start = format!("PROJECTION[\"{written}");
        assert!(wkt(&crs, WktVersion::Wkt1Esri).contains(&start), "{start}");
    }
}

// Upstream: test_io.cpp crs.projected_angular_unit_from_primem
#[test]
fn the_unit_of_the_prime_meridian_is_used_for_the_base_crs() {
    let crs = read_crs(
        r#"PROJCRS["NTF (Paris) / Lambert Nord France",
  BASEGEODCRS["NTF (Paris)",
    DATUM["Nouvelle Triangulation Francaise (Paris)",
      ELLIPSOID["Clarke 1880 (IGN)",6378249.2,293.4660213,LENGTHUNIT["metre",1.0]]],
    PRIMEM["Paris",2.5969213,ANGLEUNIT["grad",0.015707963268]]],
  CONVERSION["Lambert Nord France",
    METHOD["Lambert Conic Conformal (1SP)",ID["EPSG",9801]],
    PARAMETER["Latitude of natural origin",55,ANGLEUNIT["grad",0.015707963268]],
    PARAMETER["Longitude of natural origin",0,ANGLEUNIT["grad",0.015707963268]],
    PARAMETER["Scale factor at natural origin",0.999877341,SCALEUNIT["unity",1.0]],
    PARAMETER["False easting",600000,LENGTHUNIT["metre",1.0]],
    PARAMETER["False northing",200000,LENGTHUNIT["metre",1.0]]],
  CS[cartesian,2],
    AXIS["easting (X)",east,ORDER[1]],
    AXIS["northing (Y)",north,ORDER[2]],
    LENGTHUNIT["metre",1.0],
  ID["EPSG",27561]]"#,
    );
    let axes = as_projected(&crs).base().coordinate_system().axes();
    assert_eq!(axes[0].unit().name(), "grad");
}

// Upstream: test_io.cpp io.guessDialect
// Upstream: test_c_api.cpp CApi.proj_context_guess_wkt_dialect
#[test]
fn dialects_are_guessed() {
    let wkt2 = |keyword| {
        format!(
            r#"{keyword}["WGS 84",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563]],
    CS[ellipsoidal,2],
        AXIS["geodetic latitude (Lat)",north],
        AXIS["geodetic longitude (Lon)",east],
        UNIT["degree",0.0174532925199433]]"#
        )
    };
    let temporal = r#"TIMECRS["Temporal CRS",
    TDATUM["Gregorian calendar",
        CALENDAR["proleptic Gregorian"],
        TIMEORIGIN[0000-01-01]],
    CS[TemporalDateTime,1],
        AXIS["time (T)",future]]"#;
    let esri = r#"GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]]"#;
    let gdal = r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]]"#;
    let with_axes = gdal.replace(
        "0.0174532925199433]]",
        "0.0174532925199433],AXIS[\"Lat\",NORTH],AXIS[\"Lon\",EAST]]",
    );
    for (text, expected) in [
        (r#"LOCAL_CS["foo"]"#, Some(WktDialect::Wkt1Gdal)),
        // Without axes and identifiers, the text could come from Esri.
        (gdal, Some(WktDialect::Wkt1Esri)),
        (&with_axes, Some(WktDialect::Wkt1Gdal)),
        (esri, Some(WktDialect::Wkt1Esri)),
        (&wkt2("GEOGCRS"), Some(WktDialect::Wkt2_2019)),
        (temporal, Some(WktDialect::Wkt2_2019)),
        (&wkt2("GEODCRS"), Some(WktDialect::Wkt2_2015)),
        ("foo", None),
        ("ID74", None),
        ("", None),
    ] {
        assert_eq!(WktDialect::guess(text), expected, "{text}");
    }
}

/// The text that an error points to.
fn place(text: &str) -> (&str, ParseErrorKind) {
    let error = read(text).unwrap_err();
    (&text[error.position()..], error.kind())
}

#[test]
fn errors_point_to_the_problem() {
    assert_eq!(place(" FOO[1]"), ("FOO[1]", ParseErrorKind::UnknownKeyword));
    assert_eq!(
        place(r#"ELLIPSOID["x",one,2]"#),
        ("one,2]", ParseErrorKind::InvalidNumber)
    );
    assert_eq!(
        place(r#"ELLIPSOID["é",1]"#),
        (r#"ELLIPSOID["é",1]"#, ParseErrorKind::NotEnoughChildren)
    );
    assert_eq!(
        place(r#"ELLIPSOID["x",1,0.5] more"#),
        (" more", ParseErrorKind::TrailingText)
    );
    let (text, kind) = place(r#"GEODCRS["x",CS[ellipsoidal,2]]"#);
    assert!(text.starts_with("GEODCRS"));
    assert!(matches!(kind, ParseErrorKind::MissingNode { .. }));
}

#[test]
fn small_problems_are_warnings_unless_the_reader_is_strict() {
    let read = |text: &str| {
        let outcome = WktReader::new().with_strict(false).read(text).unwrap();
        let warnings = outcome.warnings.iter().map(ParseError::kind);
        warnings.collect::<Vec<_>>()
    };
    let ellipsoid = r#"ELLIPSOID["x",1,0.5]"#;
    assert_eq!(read(ellipsoid), []);
    let more = format!("{ellipsoid} more");
    assert_eq!(read(&more), [ParseErrorKind::TrailingText]);

    let epoch = format!(r#"DATUM["x",{ellipsoid},ANCHOREPOCH[2002.5,invalid]]"#);
    assert_eq!(read(&epoch), [ParseErrorKind::WrongChildCount]);
    assert!(WktReader::new().read(&epoch).is_err());
    assert_eq!(read("VDATUM[]"), [ParseErrorKind::NotEnoughChildren]);

    let mercator = r#"PROJCS["unnamed",GEOGCS["WGS 84",DATUM["unknown",SPHEROID["WGS84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Mercator_1SP"],PARAMETER["central_meridian",0],PARAMETER["false_easting",0],PARAMETER["false_northing",0],UNIT["Meter",1],AXIS["Easting",EAST],AXIS["Northing",NORTH]]"#;
    assert_eq!(read(mercator), [ParseErrorKind::MissingScaleFactor]);
    assert!(WktReader::new().read(mercator).is_err());
}

#[test]
fn only_crs_are_read_as_crs() {
    let error = WktReader::new().read_crs(r#"ELLIPSOID["x",1,0.5]"#);
    let error = error.unwrap_err();
    assert_eq!(error.kind(), ParseErrorKind::UnexpectedContent);
}

#[test]
fn objects_are_the_same_after_writing_and_reading() {
    let crs: Vec<Crs> = vec![
        GeodeticCrs::epsg_4326().into(),
        GeodeticCrs::epsg_4979().into(),
        GeodeticCrs::epsg_4978().into(),
        GeodeticCrs::epsg_4807().into(),
        projected().into(),
        vertical().into(),
        compound().into(),
        derived_projected().into(),
        derived_geographic().into(),
        temporal().into(),
        derived_temporal().into(),
        engineering().into(),
        parametric().into(),
        derived_parametric().into(),
        BoundCrs::from_towgs84(shared(projected()), &[1.0, 2.0, 3.0])
            .unwrap()
            .into(),
    ];
    for crs in crs {
        for version in [WktVersion::Wkt2_2019, WktVersion::Wkt2_2019Simplified] {
            let text = wkt(&crs, version);
            // Upstream writes some simplified texts that its own strict reader
            // refuses: a `UNIT` where the grammar wants another keyword.
            let is_refused = version == WktVersion::Wkt2_2019Simplified
                && [
                    derived_projected().into(),
                    temporal().into(),
                    derived_temporal().into(),
                ]
                .contains(&crs);
            let report = WktReader::new()
                .with_strict(false)
                .read_with_report(&text)
                .unwrap();
            assert_eq!(report.warnings, [], "{text}");
            assert_eq!(report.grammar_errors.is_empty(), !is_refused, "{text}");
            let WktObject::Crs(copy) = report.value else {
                panic!("not a CRS: {text}");
            };
            assert_eq!(wkt(&copy, version), text);
            // The simplified form leaves out units of parameters, and no form has
            // the axes of a parametric CRS that another one is derived from.
            let has_all = version == WktVersion::Wkt2_2019 && crs != derived_parametric().into();
            if has_all {
                assert!(
                    copy.is_equivalent_to(&crs, Criterion::Equivalent, None),
                    "{text}"
                );
            }
        }
    }
}

/// All keywords that upstream knows.
const KEYWORDS: &str = "\
    ABRIDGEDTRANSFORMATION ANCHOR ANCHOREPOCH ANGLEUNIT AREA AUTHORITY AXIS \
    AXISMAXVALUE AXISMINVALUE BASEENGCRS BASEGEODCRS BASEGEOGCRS BASEPARAMCRS \
    BASEPROJCRS BASETIMECRS BASEVERTCRS BBOX BOUNDCRS CALENDAR CITATION COMPD_CS \
    COMPOUNDCRS CONCATENATEDOPERATION CONVERSION COORDINATEMETADATA \
    COORDINATEOPERATION DATUM DERIVEDPROJCRS DERIVINGCONVERSION DYNAMIC EDATUM \
    ELLIPSOID ENGCRS ENGINEERINGCRS ENGINEERINGDATUM ENSEMBLE ENSEMBLEACCURACY EPOCH \
    EXTENSION FRAMEEPOCH GEOCCS GEODCRS GEODETICCRS GEODETICDATUM GEOGCRS GEOGCS \
    GEOGRAPHICCRS GEOIDMODEL ID INTERPOLATIONCRS LENGTHUNIT LINUNIT LOCAL_CS \
    LOCAL_DATUM MEMBER MERIDIAN METHOD MODEL OPERATIONACCURACY ORDER PARAMETER \
    PARAMETERFILE PARAMETRICCRS PARAMETRICDATUM PARAMETRICUNIT PDATUM \
    POINTMOTIONOPERATION PRIMEM PRIMEMERIDIAN PROJCRS PROJCS PROJECTEDCRS PROJECTION \
    RANGEMEANING REMARK SCALEUNIT SCOPE SOURCECRS SPHEROID STEP TARGETCRS TDATUM \
    TEMPORALQUANTITY TIMECRS TIMEDATUM TIMEEXTENT TIMEORIGIN TIMEUNIT TOWGS84 TRF \
    UNIT URI USAGE VDATUM VELOCITYGRID VERSION VERTCRS VERTCS VERTICALCRS \
    VERTICALDATUM VERTICALEXTENT VERT_CS VERT_DATUM VRF \
    ";

#[test]
fn every_keyword_starts_wkt() {
    for keyword in KEYWORDS.split_ascii_whitespace() {
        let dialect = |text: String| WktDialect::guess(&text);
        assert!(dialect(format!("{keyword} [1]")).is_some(), "{keyword}");
        assert!(dialect(format!("{}[1]", keyword.to_lowercase())).is_some());
        let is_wkt1 = matches!(
            keyword,
            "GEOCCS" | "GEOGCS" | "COMPD_CS" | "PROJCS" | "VERT_CS" | "LOCAL_CS" | "VERTCS"
        );
        let name_only = dialect(format!("{keyword} and more"));
        assert_eq!(name_only.is_some(), is_wkt1, "{keyword}");
    }
}

#[test]
fn every_new_keyword_shows_the_version_from_2019() {
    for keyword in [
        "GEOGCRS",
        "CONCATENATEDOPERATION",
        "USAGE",
        "DYNAMIC",
        "FRAMEEPOCH",
        "MODEL",
        "VELOCITYGRID",
        "ENSEMBLE",
        "DERIVEDPROJCRS",
        "BASEPROJCRS",
        "GEOGRAPHICCRS",
        "TRF",
        "VRF",
        "POINTMOTIONOPERATION",
    ] {
        let text = format!("X[{keyword}[\"a\"]]");
        assert_eq!(
            WktDialect::guess(&text),
            Some(WktDialect::Wkt2_2019),
            "{keyword}"
        );
    }
}

#[test]
fn long_keyword_of_the_prime_meridian_is_read() {
    let text = r#"GEODCRS["a",DATUM["b",ELLIPSOID["c",6378137,298]],PRIMEMERIDIAN["d",5],
        CS[ellipsoidal,2],AXIS["latitude",north],AXIS["longitude",east],ANGLEUNIT["degree",0.0174532925199433]]"#;
    let crs = read_crs(text);
    let meridian = crs.geodetic_crs().unwrap().prime_meridian();
    assert_eq!(meridian.properties().name(), "d");
    assert_eq!(meridian.longitude().value().to_string(), "5");
}

#[test]
fn single_axis_is_written_with_its_unit() {
    let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
    let options = WktOptions::new(WktVersion::Wkt2_2019).with_multi_line(false);
    let text = system.axes()[0].to_wkt(&options).unwrap();
    assert!(text.contains(r#"LENGTHUNIT["metre",1"#), "{text}");
}

#[test]
fn strict_reader_refuses_small_problems_of_wkt1() {
    let height = |keyword: &str, rest: &str| format!(r#"{keyword}["a",VDATUM["b",2005]{rest}]"#);
    let missing_unit = ParseErrorKind::MissingUnit;
    for keyword in ["VERT_CS", "VERTCS"] {
        let text = height(keyword, r#",AXIS["Up",UP]"#);
        assert_eq!(read(&text).unwrap_err().kind(), missing_unit, "{text}");
        let outcome = WktReader::new().with_strict(false).read_crs(&text).unwrap();
        assert_eq!(outcome.warnings.len(), 1);
        let system = outcome.value.coordinate_system().unwrap().clone();
        assert_eq!(system.axes()[0].unit(), &UnitOfMeasure::METRE);
    }
    let text = height("VERT_CS", r#",UNIT["metre",1],AXIS["Up",UNKNOWN]"#);
    assert_eq!(
        read(&text).unwrap_err().kind(),
        ParseErrorKind::InvalidValue
    );
}
