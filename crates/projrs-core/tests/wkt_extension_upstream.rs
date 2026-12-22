//! Upstream tests of `EXTENSION` nodes in WKT 1.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::crs::Crs;
use projrs_core::object::Criterion;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn read_wkt(text: &str) -> Crs {
    match WktReader::new().read(text).unwrap().value {
        WktObject::Crs(crs) => crs,
        other => panic!("not a CRS: {other:?}"),
    }
}

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

fn wkt(crs: &Crs, version: WktVersion) -> String {
    crs.to_wkt(&WktOptions::new(version)).unwrap()
}

fn proj(crs: &Crs, convention: ProjConvention) -> String {
    crs.to_proj_string(&ProjStringOptions::new().with_convention(convention))
        .unwrap()
}

// Upstream: test_crs.cpp crs.WKT1_DATUM_EXTENSION_to_WKT1_and_PROJ_string
#[test]
fn wkt1_datum_extension_is_kept_and_written_as_proj_string() {
    let text = r#"PROJCS["unnamed",
    GEOGCS["International 1909 (Hayford)",
        DATUM["unknown",
            SPHEROID["intl",6378388,297],
            EXTENSION["PROJ4_GRIDS","nzgd2kgrid0005.gsb"]],
        PRIMEM["Greenwich",0],
        UNIT["degree",0.0174532925199433]],
    PROJECTION["New_Zealand_Map_Grid"],
    PARAMETER["latitude_of_origin",-41],
    PARAMETER["central_meridian",173],
    PARAMETER["false_easting",2510000],
    PARAMETER["false_northing",6023150],
    UNIT["Meter",1],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH]]"#;
    let crs = read_wkt(text);
    assert!(matches!(crs, Crs::Bound(_)));
    assert_eq!(wkt(&crs, WktVersion::Wkt1Gdal), text);
    assert_eq!(
        proj(&crs, ProjConvention::Proj5),
        "+proj=nzmg +lat_0=-41 +lon_0=173 +x_0=2510000 +y_0=6023150 \
         +ellps=intl +nadgrids=nzgd2kgrid0005.gsb +units=m +no_defs +type=crs"
    );
}

const VERTICAL: &str = r#"VERT_CS["EGM2008 geoid height",
    VERT_DATUM["EGM2008 geoid",2005,
        EXTENSION["PROJ4_GRIDS","egm08_25.gtx"],
        AUTHORITY["EPSG","1027"]],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Gravity-related height",UP],
    AUTHORITY["EPSG","3855"]]"#;

// Upstream: test_crs.cpp crs.WKT1_VERT_DATUM_EXTENSION_to_WKT1
#[test]
fn wkt1_vertical_datum_extension_is_written_back() {
    let crs = read_wkt(VERTICAL);
    assert!(matches!(crs, Crs::Bound(_)));
    assert_eq!(wkt(&crs, WktVersion::Wkt1Gdal), VERTICAL);
}

// Upstream: test_crs.cpp crs.WKT1_VERT_DATUM_EXTENSION_to_WKT2
#[test]
fn wkt1_vertical_datum_extension_is_written_as_wkt2() {
    let crs = read_wkt(&VERTICAL.replace("Gravity-related height", "Up"));
    assert!(matches!(crs, Crs::Bound(_)));
    let expected = r#"BOUNDCRS[
    SOURCECRS[
        VERTCRS["EGM2008 geoid height",
            VDATUM["EGM2008 geoid"],
            CS[vertical,1],
                AXIS["up",up,
                    LENGTHUNIT["metre",1]],
            ID["EPSG",3855]]],
    TARGETCRS[
        GEODCRS["WGS 84",
            DATUM["World Geodetic System 1984",
                ELLIPSOID["WGS 84",6378137,298.257223563,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[ellipsoidal,3],
                AXIS["latitude",north,
                    ORDER[1],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["longitude",east,
                    ORDER[2],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["ellipsoidal height",up,
                    ORDER[3],
                    LENGTHUNIT["metre",1]],
            ID["EPSG",4979]]],
    ABRIDGEDTRANSFORMATION["EGM2008 geoid height to WGS 84 ellipsoidal height",
        METHOD["GravityRelatedHeight to Geographic3D"],
        PARAMETERFILE["Geoid (height correction) model file","egm08_25.gtx",
            ID["EPSG",8666]]]]"#;
    assert_eq!(wkt(&crs, WktVersion::Wkt2_2015), expected);
}

// Upstream: test_crs.cpp crs.projected_is_equivalent_to_with_proj4_extension
#[test]
fn proj4_extensions_take_part_in_equivalence() {
    let omerc = |parameters: &str| {
        read_proj(&format!(
            "+proj=omerc +lat_0=50 {parameters} +a=6378144.0 +b=6356759.0 +lon_0=8.0 +type=crs"
        ))
    };
    let same =
        |first: &Crs, second: &Crs| first.is_equivalent_to(second, Criterion::Equivalent, None);
    let first = omerc("+alpha=50.0 +no_rot");
    assert!(matches!(first, Crs::Projected(_)));

    let from_wkt = read_wkt(&wkt(&first, WktVersion::Wkt2_2019));
    assert!(same(&first, &from_wkt));
    assert!(matches!(from_wkt, Crs::Projected(_)));

    let reordered = omerc("+no_rot +alpha=50.0");
    assert!(matches!(reordered, Crs::Projected(_)));
    assert!(same(&first, &reordered));

    let without_rotation = omerc("+alpha=50.0");
    assert!(matches!(without_rotation, Crs::Projected(_)));
    assert!(!same(&first, &without_rotation));
    assert!(!same(&without_rotation, &first));

    let different = omerc("+alpha=49.0 +no_rot");
    assert!(matches!(different, Crs::Projected(_)));
    assert!(!same(&first, &different));
}

// Upstream: test_io.cpp io.EXTENSION_PROJ4
#[test]
fn proj_string_is_preserved_in_remarks() {
    let text = "+proj=utm +datum=NAD27 +zone=11 +over +type=crs";
    let crs = read_proj(text);
    assert!(matches!(crs, Crs::Projected(_)));
    assert_eq!(
        crs.properties().remarks(),
        "PROJ CRS string: +proj=utm +datum=NAD27 +zone=11 +over"
    );

    let second = read_wkt(&wkt(&crs, WktVersion::Wkt2_2015));
    assert!(matches!(second, Crs::Projected(_)));
    assert_eq!(proj(&second, ProjConvention::Proj5), text);

    let third = read_wkt(
        r#"PROJCRS["unknown",
    BASEGEOGCRS["unknown",
        DATUM["North American Datum 1927",
            ELLIPSOID["Clarke 1866",6378206.4,294.978698213898,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6267]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8901]]],
    CONVERSION["UTM zone 11N",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",-117,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",0.9996,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",500000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]],
        ID["EPSG",16011]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
    REMARK["Prefix. PROJ CRS string: +proj=utm +datum=NAD27 +zone=11 +over. Suffix"]]"#,
    );
    assert!(matches!(third, Crs::Projected(_)));
    assert_eq!(
        third.properties().remarks(),
        "Prefix. PROJ CRS string: +proj=utm +datum=NAD27 +zone=11 +over. Suffix"
    );
    assert_eq!(proj(&third, ProjConvention::Proj5), text);
}

/// Checks a WKT 1 text with `EXTENSION["PROJ4", ...]` and returns the CRS.
fn check_extension(text: &str, proj_text: &str) -> Crs {
    let crs = read_wkt(text);
    assert_eq!(wkt(&crs, WktVersion::Wkt1Gdal), text);
    assert_eq!(proj(&crs, ProjConvention::Proj4), proj_text);
    assert!(!wkt(&crs, WktVersion::Wkt2_2015).contains("EXTENSION"));
    crs
}

// Upstream: test_io.cpp wkt_parse.wkt1_geocentric_with_PROJ4_extension
#[test]
fn wkt1_geocentric_keeps_its_proj4_extension() {
    let crs = check_extension(
        r#"GEOCCS["WGS 84",
    DATUM["unknown",
        SPHEROID["WGS84",6378137,298.257223563]],
    PRIMEM["Greenwich",0],
    UNIT["Meter",1],
    AXIS["Geocentric X",OTHER],
    AXIS["Geocentric Y",OTHER],
    AXIS["Geocentric Z",NORTH],
    EXTENSION["PROJ4","+proj=geocent +foo=bar +wktext"]]"#,
        "+proj=geocent +foo=bar +wktext +type=crs",
    );
    assert!(matches!(crs, Crs::Geodetic(crs) if crs.is_geocentric()));
}

// Upstream: test_io.cpp wkt_parse.wkt1_geographic_with_PROJ4_extension
#[test]
fn wkt1_geographic_keeps_its_proj4_extension() {
    let crs = check_extension(
        r#"GEOGCS["WGS 84",
    DATUM["unknown",
        SPHEROID["WGS84",6378137,298.257223563]],
    PRIMEM["Greenwich",0],
    UNIT["degree",0.0174532925199433],
    EXTENSION["PROJ4","+proj=longlat +foo=bar +wktext"]]"#,
        "+proj=longlat +foo=bar +wktext +type=crs",
    );
    assert!(!wkt(&crs, WktVersion::Wkt1Esri).contains("EXTENSION"));
    assert!(matches!(crs, Crs::Geodetic(crs) if crs.is_geographic()));
}

// Upstream: test_io.cpp wkt_parse.wkt1_projected_with_PROJ4_extension
#[test]
fn wkt1_projected_keeps_its_proj4_extension() {
    let crs = check_extension(
        r#"PROJCS["unnamed",
    GEOGCS["WGS 84",
        DATUM["unknown",
            SPHEROID["WGS84",6378137,298.257223563]],
        PRIMEM["Greenwich",0],
        UNIT["degree",0.0174532925199433]],
    PROJECTION["Mercator_1SP"],
    PARAMETER["central_meridian",0],
    PARAMETER["scale_factor",1],
    PARAMETER["false_easting",0],
    PARAMETER["false_northing",0],
    UNIT["Meter",1],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    EXTENSION["PROJ4","+proj=merc +wktext"]]"#,
        "+proj=merc +wktext +type=crs",
    );
    assert!(!wkt(&crs, WktVersion::Wkt1Esri).contains("EXTENSION"));
    assert!(matches!(crs, Crs::Projected(_)));
}
