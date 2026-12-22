//! Upstream's tests for CRSs from WKT, checked by their parts and exports.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::CoreError;
use projrs_core::conversion::OperationMethod;
use projrs_core::coordinate_system::AxisDirection;
use projrs_core::crs::{Crs, CrsKind};
use projrs_core::object::Criterion;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

fn read(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

fn wkt(crs: &Crs) -> String {
    crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2015)).unwrap()
}

fn wkt_2019(crs: &Crs) -> String {
    crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019)).unwrap()
}

fn proj(crs: &Crs, convention: ProjConvention) -> String {
    let options = ProjStringOptions::new().with_convention(convention);
    crs.to_proj_string(&options).unwrap()
}

fn proj4(crs: &Crs) -> String {
    proj(crs, ProjConvention::Proj4)
}

fn proj5(crs: &Crs) -> String {
    proj(crs, ProjConvention::Proj5)
}

#[track_caller]
fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "{text}\ndoes not contain\n{part}");
}

#[track_caller]
fn is_kind(crs: &Crs, kind: CrsKind) {
    assert_eq!(crs.kind(), kind);
}

fn method(crs: &Crs) -> &OperationMethod {
    match crs {
        Crs::Projected(crs) => crs.conversion().method(),
        _ => panic!("not a projected CRS"),
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_Spherical_Cross_Track_Height
#[test]
fn spherical_cross_track_height() {
    let crs = read(
        r#"PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Spherical_Cross_Track_Height"],
    PARAMETER["peg_point_latitude",1],
    PARAMETER["peg_point_longitude",2],
    PARAMETER["peg_point_heading",3],
    PARAMETER["peg_point_height",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=sch +plat_0=1 +plon_0=2 +phdg_0=3 +h_0=4 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt1_krovak_north_oriented
#[test]
fn wkt1_krovak_north_oriented() {
    let crs = read(
        r#"PROJCS["S-JTSK / Krovak East North",    GEOGCS["S-JTSK",        DATUM["System_Jednotne_Trigonometricke_Site_Katastralni",            SPHEROID["Bessel 1841",6377397.155,299.1528128,                AUTHORITY["EPSG","7004"]],            AUTHORITY["EPSG","6156"]],        PRIMEM["Greenwich",0,            AUTHORITY["EPSG","8901"]],        UNIT["degree",0.0174532925199433,            AUTHORITY["EPSG","9122"]],        AUTHORITY["EPSG","4156"]],    PROJECTION["Krovak"],    PARAMETER["latitude_of_center",49.5],    PARAMETER["longitude_of_center",24.83333333333333],    PARAMETER["azimuth",30.2881397527778],    PARAMETER["pseudo_standard_parallel_1",78.5],    PARAMETER["scale_factor",0.9999],    PARAMETER["false_easting",0],    PARAMETER["false_northing",0],    UNIT["metre",1,        AUTHORITY["EPSG","9001"]],    AXIS["X",EAST],    AXIS["Y",NORTH],    AUTHORITY["EPSG","5514"]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        method(&crs).properties().name(),
        "Krovak (North Orientated)"
    );
    assert_eq!(
        wkt(&crs),
        r#"PROJCRS["S-JTSK / Krovak East North",
    BASEGEODCRS["S-JTSK",
        DATUM["System_Jednotne_Trigonometricke_Site_Katastralni",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Krovak (North Orientated)",
            ID["EPSG",1041]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397527778,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["x",east,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["y",north,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    ID["EPSG",5514]]"#
    );
    assert_eq!(
        proj5(&crs),
        "+proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt1_krovak_south_west
#[test]
fn wkt1_krovak_south_west() {
    let crs = read(
        r#"PROJCS["S-JTSK / Krovak",    GEOGCS["S-JTSK",        DATUM["System_Jednotne_Trigonometricke_Site_Katastralni",            SPHEROID["Bessel 1841",6377397.155,299.1528128,                AUTHORITY["EPSG","7004"]],            AUTHORITY["EPSG","6156"]],        PRIMEM["Greenwich",0,            AUTHORITY["EPSG","8901"]],        UNIT["degree",0.0174532925199433,            AUTHORITY["EPSG","9122"]],        AUTHORITY["EPSG","4156"]],    PROJECTION["Krovak"],    PARAMETER["latitude_of_center",49.5],    PARAMETER["longitude_of_center",24.83333333333333],    PARAMETER["azimuth",30.2881397527778],    PARAMETER["pseudo_standard_parallel_1",78.5],    PARAMETER["scale_factor",0.9999],    PARAMETER["false_easting",0],    PARAMETER["false_northing",0],    UNIT["metre",1,        AUTHORITY["EPSG","9001"]],    AXIS["X",SOUTH],    AXIS["Y",WEST],    AUTHORITY["EPSG","5513"]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).properties().name(), "Krovak");
    assert_eq!(
        wkt(&crs),
        r#"PROJCRS["S-JTSK / Krovak",
    BASEGEODCRS["S-JTSK",
        DATUM["System_Jednotne_Trigonometricke_Site_Katastralni",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Krovak",
            ID["EPSG",9819]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397527778,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["x",south,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["y",west,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    ID["EPSG",5513]]"#
    );
    let expected = "+proj=krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +units=m +no_defs +type=crs";
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(expected);
    is_kind(&crs, CrsKind::Projected);
    let text = wkt(&crs);
    contains(&text, r#"METHOD["Krovak""#);
    contains(
        &text,
        r#"PARAMETER["Latitude of pseudo standard parallel",78.5,"#,
    );
    contains(
        &text,
        r#"PARAMETER["Co-latitude of cone axis",30.2881397527778,"#,
    );
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(
        "+type=crs +proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel +step +proj=axisswap +order=-2,-1",
    );
    is_kind(&crs, CrsKind::Projected);
    contains(&wkt(&crs), r#"METHOD["Krovak""#);
}

// Upstream: test_io.cpp wkt_parse.wkt2_krovak_modified_east_north
#[test]
fn wkt2_krovak_modified_east_north() {
    let input = r#"PROJCRS["S-JTSK/05 / Modified Krovak East North",
    BASEGEOGCRS["S-JTSK/05",
        DATUM["System of the Unified Trigonometrical Cadastral Network/05",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",5228]],
    CONVERSION["Modified Krovak East North (Greenwich)",
        METHOD["Krovak Modified (North Orientated)",
            ID["EPSG",1043]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397222222,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",5000000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",5000000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["easting (X)",east,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["northing (Y)",north,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    USAGE[
        SCOPE["GIS."],
        AREA["Czechia."],
        BBOX[48.58,12.09,51.06,18.86]],
    ID["EPSG",5516]]"#;
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        method(&crs).properties().name(),
        "Krovak Modified (North Orientated)"
    );
    assert_eq!(wkt_2019(&crs), input);
    let expected = "+proj=mod_krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397222222 +k=0.9999 +x_0=5000000 +y_0=5000000 +ellps=bessel +units=m +no_defs +type=crs";
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(expected);
    is_kind(&crs, CrsKind::Projected);
    let text = wkt(&crs);
    contains(&text, r#"METHOD["Krovak Modified (North Orientated)""#);
    contains(
        &text,
        r#"PARAMETER["Latitude of pseudo standard parallel",78.5,"#,
    );
    contains(
        &text,
        r#"PARAMETER["Co-latitude of cone axis",30.2881397222222,"#,
    );
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(
        "+type=crs +proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=mod_krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397222222 +k=0.9999 +x_0=5000000 +y_0=5000000 +ellps=bessel",
    );
    is_kind(&crs, CrsKind::Projected);
    contains(&wkt(&crs), r#"METHOD["Krovak Modified (North Orientated)""#);
}

// Upstream: test_io.cpp wkt_parse.wkt2_krovak_modified_south_west
#[test]
fn wkt2_krovak_modified_south_west() {
    let input = r#"PROJCRS["S-JTSK/05 / Modified Krovak",
    BASEGEOGCRS["S-JTSK/05",
        DATUM["System of the Unified Trigonometrical Cadastral Network/05",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",5228]],
    CONVERSION["Modified Krovak (Greenwich)",
        METHOD["Krovak Modified",
            ID["EPSG",1042]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397222222,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",5000000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",5000000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["southing (X)",south,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["westing (Y)",west,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    USAGE[
        SCOPE["Engineering survey, topographic mapping."],
        AREA["Czechia."],
        BBOX[48.58,12.09,51.06,18.86]],
    ID["EPSG",5515]]"#;
    let crs = read(input);
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(method(&crs).properties().name(), "Krovak Modified");
    assert_eq!(wkt_2019(&crs), input);
    let expected = "+proj=mod_krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397222222 +k=0.9999 +x_0=5000000 +y_0=5000000 +ellps=bessel +units=m +no_defs +type=crs";
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(expected);
    is_kind(&crs, CrsKind::Projected);
    let text = wkt(&crs);
    contains(&text, r#"METHOD["Krovak Modified""#);
    contains(
        &text,
        r#"PARAMETER["Latitude of pseudo standard parallel",78.5,"#,
    );
    contains(
        &text,
        r#"PARAMETER["Co-latitude of cone axis",30.2881397222222,"#,
    );
    assert_eq!(proj5(&crs), expected);
    let crs = read_proj(
        "+type=crs +proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=mod_krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397222222 +k=0.9999 +x_0=5000000 +y_0=5000000 +ellps=bessel +step +proj=axisswap +order=-2,-1",
    );
    is_kind(&crs, CrsKind::Projected);
    contains(&wkt(&crs), r#"METHOD["Krovak Modified""#);
}

// Upstream: test_io.cpp wkt_parse.wkt1_polar_stereographic_latitude_of_origin_70
#[test]
fn wkt1_polar_stereographic_latitude_of_origin_70() {
    let crs = read(
        r#"PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Polar_Stereographic"],
    PARAMETER["latitude_of_origin",70],
    PARAMETER["central_meridian",2],
    PARAMETER["false_easting",3],
    PARAMETER["false_northing",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=stere +lat_0=90 +lat_ts=70 +lon_0=2 +x_0=3 +y_0=4 +datum=WGS84 +units=m +no_defs +type=crs"
    );
    let axes = crs.coordinate_system().unwrap().axes();
    assert_eq!(axes[0].properties().name(), "Easting");
    assert_eq!(axes[0].direction(), AxisDirection::South);
    assert_eq!(axes[1].properties().name(), "Northing");
    assert_eq!(axes[1].direction(), AxisDirection::South);
}

// Upstream: test_io.cpp wkt_parse.wkt1_polar_stereographic_latitude_of_origin_90
#[test]
fn wkt1_polar_stereographic_latitude_of_origin_90() {
    let crs = read(
        r#"PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Polar_Stereographic"],
    PARAMETER["latitude_of_origin",90],
    PARAMETER["central_meridian",2],
    PARAMETER["false_easting",3],
    PARAMETER["false_northing",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=stere +lat_0=90 +lat_ts=90 +lon_0=2 +x_0=3 +y_0=4 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt1_polar_stereographic_latitude_of_origin_90_scale_factor_1
#[test]
fn wkt1_polar_stereographic_latitude_of_origin_90_scale_factor_1() {
    let crs = read(
        r#"PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Polar_Stereographic"],
    PARAMETER["latitude_of_origin",90],
    PARAMETER["central_meridian",2],
    PARAMETER["scale_factor",1],
    PARAMETER["false_easting",3],
    PARAMETER["false_northing",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=stere +lat_0=90 +lat_ts=90 +lon_0=2 +x_0=3 +y_0=4 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt1_polar_stereographic_scale_factor
#[test]
fn wkt1_polar_stereographic_scale_factor() {
    let crs = read(
        r#"PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Polar_Stereographic"],
    PARAMETER["latitude_of_origin",90],
    PARAMETER["central_meridian",2],
    PARAMETER["scale_factor",0.99],
    PARAMETER["false_easting",3],
    PARAMETER["false_northing",4],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=stere +lat_0=90 +lon_0=2 +k=0.99 +x_0=3 +y_0=4 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt2_2019_eqdc_non_epsg
#[test]
fn wkt2_2019_eqdc_non_epsg() {
    let crs = read(
        r#"PROJCRS["unknown",
    BASEGEOGCRS["unknown",
        DATUM["World Geodetic System 1984",
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6326]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8901]]],
    CONVERSION["unknown",
        METHOD["Equidistant Conic"],
        PARAMETER["Latitude of natural origin",1,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",2,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Latitude of 1st standard parallel",3,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8823]],
        PARAMETER["Latitude of 2nd standard parallel",4,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8824]],
        PARAMETER["False easting",5,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",6,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=eqdc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_io.cpp wkt_parse.wkt2_2019_projected_3D
#[test]
fn wkt2_2019_projected_3d() {
    let crs = read(
        r#"PROJCRS["WGS 84 (G1762) / UTM zone 31N 3D",    BASEGEOGCRS["WGS 84",        DATUM["World Geodetic System of 1984 (G1762)",        ELLIPSOID["WGS 84",6378137,298.257223563,           LENGTHUNIT["metre",1.0]]]],    CONVERSION["Some conversion 3D",        METHOD["Transverse Mercator (3D)"],        PARAMETER["Latitude of origin",0.0,            ANGLEUNIT["degree",0.0174532925199433]],        PARAMETER["Longitude of origin",3.0,            ANGLEUNIT["degree",0.0174532925199433]],        PARAMETER["Scale factor",1,SCALEUNIT["unity",1.0]],        PARAMETER["False easting",0.0,           LENGTHUNIT["metre",1.0]],        PARAMETER["False northing",0.0,LENGTHUNIT["metre",1.0]]],        CS[Cartesian,3],            AXIS["(E)",east,ORDER[1]],            AXIS["(N)",north,ORDER[2]],            AXIS["ellipsoidal height (h)",up,ORDER[3]],            LENGTHUNIT["metre",1.0]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=tmerc +lat_0=0 +lon_0=3 +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m +no_defs +type=crs"
    );
    assert!(matches!(
        crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2015)),
        Err(CoreError::CannotExport { .. })
    ));
    assert!(crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019)).is_ok());
}

// Upstream: test_io.cpp wkt_parse.wkt2_2019_projected_utm_3D
#[test]
fn wkt2_2019_projected_utm_3d() {
    let crs = read(
        r#"PROJCRS["WGS 84 (G1762) / UTM zone 31N 3D",    BASEGEOGCRS["WGS 84",        DATUM["World Geodetic System of 1984 (G1762)",        ELLIPSOID["WGS 84",6378137,298.257223563,           LENGTHUNIT["metre",1.0]]]],    CONVERSION["UTM zone 31N 3D",        METHOD["Transverse Mercator (3D)"],        PARAMETER["Latitude of origin",0.0,            ANGLEUNIT["degree",0.0174532925199433]],        PARAMETER["Longitude of origin",3.0,            ANGLEUNIT["degree",0.0174532925199433]],        PARAMETER["Scale factor",0.9996,SCALEUNIT["unity",1.0]],        PARAMETER["False easting",500000.0,           LENGTHUNIT["metre",1.0]],        PARAMETER["False northing",0.0,LENGTHUNIT["metre",1.0]]],        CS[Cartesian,3],            AXIS["(E)",east,ORDER[1]],            AXIS["(N)",north,ORDER[2]],            AXIS["ellipsoidal height (h)",up,ORDER[3]],            LENGTHUNIT["metre",1.0]]"#,
    );
    is_kind(&crs, CrsKind::Projected);
    assert_eq!(
        proj4(&crs),
        "+proj=utm +zone=31 +ellps=WGS84 +units=m +no_defs +type=crs"
    );
    assert!(matches!(
        crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2015)),
        Err(CoreError::CannotExport { .. })
    ));
    assert!(crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019)).is_ok());
}

// Partial: the operations to and from the base CRS are checked in Phase 2.
// Upstream: test_io.cpp wkt_parse.DerivedGeographicCRS_GDAL_PROJ4_EXSTENSION_hack
#[test]
fn derived_geographic_crs_from_an_extension() {
    let wkt = r#"PROJCS["unnamed",   GEOGCS["unknown",       DATUM["unnamed",           SPHEROID["Spheroid",6367470,594.313048347956]],       PRIMEM["Greenwich",0],       UNIT["degree",0.0174532925199433,           AUTHORITY["EPSG","9122"]]],   PROJECTION["Rotated_pole"],       EXTENSION["PROJ4","+proj=ob_tran +o_proj=longlat +lon_0=18 +o_lon_p=0 +o_lat_p=39.25 +a=6367470 +b=6367470 +to_meter=0.0174532925199 +wktext"]]"#;
    let crs = WktReader::new()
        .with_strict(false)
        .read_crs(wkt)
        .unwrap()
        .value;
    let other = read_proj(
        "+proj=ob_tran +o_proj=longlat +lon_0=18 +o_lon_p=0 +o_lat_p=39.25 +a=6367470 +b=6367470 +to_meter=0.0174532925199 +wktext +type=crs",
    );
    for crs in [&crs, &other] {
        is_kind(crs, CrsKind::Geodetic);
        let geodetic = crs.geodetic_crs().unwrap();
        assert!(geodetic.base().is_some() && geodetic.is_geographic());
    }
    assert!(crs.is_equivalent_to(&other, Criterion::Equivalent, None));
}
