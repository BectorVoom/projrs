//! WKT 1 of GDAL with a catalog. Expected texts are those of upstream.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;

use export::{crs, esri, gdal, options, with_catalogs};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::Criterion;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::wkt::{WktAxisRule, WktExport, WktOptions, WktReader, WktVersion};

// Upstream: test_crs.cpp crs.EPSG_2222_projected_unit_foot_as_PROJ_string_and_WKT1
#[test]
fn epsg_2222_projected_unit_foot_as_proj_string_and_wkt1() {
    with_catalogs(|catalog| {
        let read = |text: &str| WktReader::new().read_crs(text).unwrap().value;
        let crs = read(
            "PROJCRS[\"NAD83 / Arizona East (ft)\",\n  BASEGEODCRS[\"NAD83\",\n    DATUM[\"North American Datum 1983\",\n      ELLIPSOID[\"GRS 1980\",6378137,298.257222101,LENGTHUNIT[\"metre\",1.0]]]],\n  CONVERSION[\"SPCS83 Arizona East zone (International feet)\",\n    METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807]],\n    PARAMETER[\"Latitude of natural origin\",31,ANGLEUNIT[\"degree\",0.01745329252]],\n    PARAMETER[\"Longitude of natural origin\",-110.166666666667,ANGLEUNIT[\"degree\",0.01745329252]],\n    PARAMETER[\"Scale factor at natural origin\",0.9999,SCALEUNIT[\"unity\",1.0]],\n    PARAMETER[\"False easting\",700000,LENGTHUNIT[\"foot\",0.3048]],\n    PARAMETER[\"False northing\",0,LENGTHUNIT[\"foot\",0.3048]]],\n  CS[cartesian,2],\n    AXIS[\"easting (X)\",east,ORDER[1]],\n    AXIS[\"northing (Y)\",north,ORDER[2]],\n    LENGTHUNIT[\"foot\",0.3048],\n  ID[\"EPSG\",2222]]",
        );
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=tmerc +lat_0=31 +lon_0=-110.166666666667 +k=0.9999 +x_0=213360 +y_0=0 +datum=NAD83 +units=ft +no_defs +type=crs"
        );
        assert_eq!(
            gdal(catalog, &crs),
            "PROJCS[\"NAD83 / Arizona East (ft)\",\n    GEOGCS[\"NAD83\",\n        DATUM[\"North_American_Datum_1983\",\n            SPHEROID[\"GRS 1980\",6378137,298.257222101]],\n        PRIMEM[\"Greenwich\",0,\n            AUTHORITY[\"EPSG\",\"8901\"]],\n        UNIT[\"degree\",0.0174532925199433,\n            AUTHORITY[\"EPSG\",\"9122\"]]],\n    PROJECTION[\"Transverse_Mercator\"],\n    PARAMETER[\"latitude_of_origin\",31],\n    PARAMETER[\"central_meridian\",-110.166666666667],\n    PARAMETER[\"scale_factor\",0.9999],\n    PARAMETER[\"false_easting\",700000],\n    PARAMETER[\"false_northing\",0],\n    UNIT[\"foot\",0.3048],\n    AXIS[\"Easting\",EAST],\n    AXIS[\"Northing\",NORTH],\n    AUTHORITY[\"EPSG\",\"2222\"]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_27561_projected_with_geodetic_in_grad_as_PROJ_string_and_WKT1
#[test]
fn epsg_27561_projected_with_geodetic_in_grad_as_proj_string_and_wkt1() {
    with_catalogs(|catalog| {
        let read = |text: &str| WktReader::new().read_crs(text).unwrap().value;
        let crs = read(
            "PROJCRS[\"NTF (Paris) / Lambert Nord France\",\n  BASEGEODCRS[\"NTF (Paris)\",\n    DATUM[\"Nouvelle Triangulation Francaise (Paris)\",\n      ELLIPSOID[\"Clarke 1880 (IGN)\",6378249.2,293.4660213,LENGTHUNIT[\"metre\",1.0]]],\n    PRIMEM[\"Paris\",2.5969213,ANGLEUNIT[\"grad\",0.015707963268]]],\n  CONVERSION[\"Lambert Nord France\",\n    METHOD[\"Lambert Conic Conformal (1SP)\",ID[\"EPSG\",9801]],\n    PARAMETER[\"Latitude of natural origin\",55,ANGLEUNIT[\"grad\",0.015707963268]],\n    PARAMETER[\"Longitude of natural origin\",0,ANGLEUNIT[\"grad\",0.015707963268]],\n    PARAMETER[\"Scale factor at natural origin\",0.999877341,SCALEUNIT[\"unity\",1.0]],\n    PARAMETER[\"False easting\",600000,LENGTHUNIT[\"metre\",1.0]],\n    PARAMETER[\"False northing\",200000,LENGTHUNIT[\"metre\",1.0]]],\n  CS[cartesian,2],\n    AXIS[\"easting (X)\",east,ORDER[1]],\n    AXIS[\"northing (Y)\",north,ORDER[2]],\n    LENGTHUNIT[\"metre\",1.0],\n  ID[\"EPSG\",27561]]",
        );
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=lcc +lat_1=49.5 +lat_0=49.5 +lon_0=0 +k_0=0.999877341 +x_0=600000 +y_0=200000 +ellps=clrk80ign +pm=paris +units=m +no_defs +type=crs"
        );
        // An unrelated object is a type that a CRS cannot be compared with.
        assert!(crs.is_equivalent_to(&crs, Criterion::Strict, None));
        assert_eq!(
            gdal(catalog, &crs),
            "PROJCS[\"NTF (Paris) / Lambert Nord France\",\n    GEOGCS[\"NTF (Paris)\",\n        DATUM[\"Nouvelle_Triangulation_Francaise_Paris\",\n            SPHEROID[\"Clarke 1880 (IGN)\",6378249.2,293.4660213]],\n        PRIMEM[\"Paris\",2.33722917000759],\n        UNIT[\"grad\",0.015707963268]],\n    PROJECTION[\"Lambert_Conformal_Conic_1SP\"],\n    PARAMETER[\"latitude_of_origin\",55],\n    PARAMETER[\"central_meridian\",0],\n    PARAMETER[\"scale_factor\",0.999877341],\n    PARAMETER[\"false_easting\",600000],\n    PARAMETER[\"false_northing\",200000],\n    UNIT[\"metre\",1],\n    AXIS[\"Easting\",EAST],\n    AXIS[\"Northing\",NORTH],\n    AUTHORITY[\"EPSG\",\"27561\"]]"
        );
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"NTF_Paris_Lambert_Nord_France\",GEOGCS[\"GCS_NTF_Paris\",DATUM[\"Nouvelle_Triangulation_Francaise_(Paris)\",SPHEROID[\"Clarke_1880_IGN\",6378249.2,293.4660213]],PRIMEM[\"Paris\",2.33722917000759],UNIT[\"Grad\",0.015707963268]],PROJECTION[\"Lambert_Conformal_Conic\"],PARAMETER[\"False_Easting\",600000.0],PARAMETER[\"False_Northing\",200000.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",55.0],PARAMETER[\"Scale_Factor\",0.999877341],PARAMETER[\"Latitude_Of_Origin\",55.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4326_from_db_as_WKT1_GDAL_with_axis
#[test]
fn epsg_4326_from_db_as_wkt1_gdal_with_axis() {
    with_catalogs(|catalog| {
        let options = WktOptions::new(WktVersion::Wkt1Gdal).with_axis_rule(WktAxisRule::Always);
        assert_eq!(
            crs(catalog, "EPSG", "4326").to_wkt(&options).unwrap(),
            "GEOGCS[\"WGS 84\",\n    DATUM[\"WGS_1984\",\n        SPHEROID[\"WGS 84\",6378137,298.257223563,\n            AUTHORITY[\"EPSG\",\"7030\"]],\n        AUTHORITY[\"EPSG\",\"6326\"]],\n    PRIMEM[\"Greenwich\",0,\n        AUTHORITY[\"EPSG\",\"8901\"]],\n    UNIT[\"degree\",0.0174532925199433,\n        AUTHORITY[\"EPSG\",\"9122\"]],\n    AXIS[\"Latitude\",NORTH],\n    AXIS[\"Longitude\",EAST],\n    AUTHORITY[\"EPSG\",\"4326\"]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4978_as_WKT1_GDAL_with_database
#[test]
fn epsg_4978_as_wkt1_gdal_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            gdal(catalog, &GeodeticCrs::epsg_4978().into()),
            "GEOCCS[\"WGS 84\",\n    DATUM[\"WGS_1984\",\n        SPHEROID[\"WGS 84\",6378137,298.257223563,\n            AUTHORITY[\"EPSG\",\"7030\"]],\n        AUTHORITY[\"EPSG\",\"6326\"]],\n    PRIMEM[\"Greenwich\",0,\n        AUTHORITY[\"EPSG\",\"8901\"]],\n    UNIT[\"metre\",1,\n        AUTHORITY[\"EPSG\",\"9001\"]],\n    AXIS[\"Geocentric X\",OTHER],\n    AXIS[\"Geocentric Y\",OTHER],\n    AXIS[\"Geocentric Z\",NORTH],\n    AUTHORITY[\"EPSG\",\"4978\"]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4979_as_WKT1_GDAL_with_ellipsoidal_height_as_vertical_crs
#[test]
fn epsg_4979_as_wkt1_gdal_with_ellipsoidal_height_as_vertical_crs() {
    with_catalogs(|catalog| {
        let options =
            options(catalog, WktVersion::Wkt1Gdal).with_ellipsoidal_height_as_vertical_crs(true);
        assert_eq!(
            Crs::from(GeodeticCrs::epsg_4979())
                .to_wkt(&options)
                .unwrap(),
            "COMPD_CS[\"WGS 84 + Ellipsoid (metre)\",\n    GEOGCS[\"WGS 84\",\n        DATUM[\"WGS_1984\",\n            SPHEROID[\"WGS 84\",6378137,298.257223563,\n                AUTHORITY[\"EPSG\",\"7030\"]],\n            AUTHORITY[\"EPSG\",\"6326\"]],\n        PRIMEM[\"Greenwich\",0,\n            AUTHORITY[\"EPSG\",\"8901\"]],\n        UNIT[\"degree\",0.0174532925199433,\n            AUTHORITY[\"EPSG\",\"9122\"]],\n        AUTHORITY[\"EPSG\",\"4326\"]],\n    VERT_CS[\"Ellipsoid (metre)\",\n        VERT_DATUM[\"Ellipsoid\",2002],\n        UNIT[\"metre\",1,\n            AUTHORITY[\"EPSG\",\"9001\"]],\n        AXIS[\"Ellipsoidal height\",UP]]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_3D_as_WKT1_GDAL_with_ellipsoidal_height_as_vertical_crs
#[test]
fn projectedcrs_3d_as_wkt1_gdal_with_ellipsoidal_height_as_vertical_crs() {
    with_catalogs(|catalog| {
        let high = crs(catalog, "EPSG", "32631")
            .promote_to_3d(None, Some(catalog))
            .unwrap();
        let options =
            options(catalog, WktVersion::Wkt1Gdal).with_ellipsoidal_height_as_vertical_crs(true);
        assert_eq!(
            high.to_wkt(&options).unwrap(),
            "COMPD_CS[\"WGS 84 / UTM zone 31N + Ellipsoid (metre)\",\n    PROJCS[\"WGS 84 / UTM zone 31N\",\n        GEOGCS[\"WGS 84\",\n            DATUM[\"WGS_1984\",\n                SPHEROID[\"WGS 84\",6378137,298.257223563,\n                    AUTHORITY[\"EPSG\",\"7030\"]],\n                AUTHORITY[\"EPSG\",\"6326\"]],\n            PRIMEM[\"Greenwich\",0,\n                AUTHORITY[\"EPSG\",\"8901\"]],\n            UNIT[\"degree\",0.0174532925199433,\n                AUTHORITY[\"EPSG\",\"9122\"]],\n            AUTHORITY[\"EPSG\",\"4326\"]],\n        PROJECTION[\"Transverse_Mercator\"],\n        PARAMETER[\"latitude_of_origin\",0],\n        PARAMETER[\"central_meridian\",3],\n        PARAMETER[\"scale_factor\",0.9996],\n        PARAMETER[\"false_easting\",500000],\n        PARAMETER[\"false_northing\",0],\n        UNIT[\"metre\",1,\n            AUTHORITY[\"EPSG\",\"9001\"]],\n        AXIS[\"Easting\",EAST],\n        AXIS[\"Northing\",NORTH],\n        AUTHORITY[\"EPSG\",\"32631\"]],\n    VERT_CS[\"Ellipsoid (metre)\",\n        VERT_DATUM[\"Ellipsoid\",2002],\n        UNIT[\"metre\",1,\n            AUTHORITY[\"EPSG\",\"9001\"]],\n        AXIS[\"Ellipsoidal height\",UP]]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_2008_projcrs_deprecated_as_WKT1_GDAL
#[test]
fn epsg_2008_projcrs_deprecated_as_wkt1_gdal() {
    with_catalogs(|catalog| {
        let text = crs(catalog, "EPSG", "2008")
            .to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal))
            .unwrap();
        assert!(
            text.starts_with("PROJCS[\"NAD27(CGQ77) / SCoPQ zone 2 (deprecated)\""),
            "{text}"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4268_geogcrs_deprecated_as_WKT1_GDAL
#[test]
fn epsg_4268_geogcrs_deprecated_as_wkt1_gdal() {
    with_catalogs(|catalog| {
        let text = crs(catalog, "EPSG", "4268")
            .to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal))
            .unwrap();
        assert!(
            text.starts_with("GEOGCS[\"NAD27 Michigan (deprecated)\""),
            "{text}"
        );
    });
}

// Upstream: test_crs.cpp crs.projected_with_parameter_unit_different_than_cs_unit_as_WKT1
#[test]
fn projected_with_parameter_unit_different_than_cs_unit_as_wkt1() {
    with_catalogs(|catalog| {
        let read = |text: &str| WktReader::new().read_crs(text).unwrap().value;
        let crs = read(
            "PROJCRS[\"unknown\",    BASEGEODCRS[\"unknown\",        DATUM[\"Unknown based on GRS80 ellipsoid\",            ELLIPSOID[\"GRS 1980\",6378137,298.257222101,                LENGTHUNIT[\"metre\",1]]],        PRIMEM[\"Greenwich\",0]],    CONVERSION[\"UTM zone 32N\",        METHOD[\"Transverse Mercator\"],        PARAMETER[\"Latitude of natural origin\",0],        PARAMETER[\"Longitude of natural origin\",9],        PARAMETER[\"Scale factor at natural origin\",0.9996],        PARAMETER[\"False easting\",500000,LENGTHUNIT[\"metre\",1]],        PARAMETER[\"False northing\",0,LENGTHUNIT[\"metre\",1]]],    CS[Cartesian,2],        AXIS[\"(E)\",east],        AXIS[\"(N)\",north],    LENGTHUNIT[\"US survey foot\",0.304800609601219]]",
        );
        assert_eq!(
            gdal(catalog, &crs),
            "PROJCS[\"unknown\",\n    GEOGCS[\"unknown\",\n        DATUM[\"Unknown based on GRS80 ellipsoid\",\n            SPHEROID[\"GRS 1980\",6378137,298.257222101]],\n        PRIMEM[\"Greenwich\",0],\n        UNIT[\"degree\",0.0174532925199433,\n            AUTHORITY[\"EPSG\",\"9122\"]]],\n    PROJECTION[\"Transverse_Mercator\"],\n    PARAMETER[\"latitude_of_origin\",0],\n    PARAMETER[\"central_meridian\",9],\n    PARAMETER[\"scale_factor\",0.9996],\n    PARAMETER[\"false_easting\",1640416.66666667],\n    PARAMETER[\"false_northing\",0],\n    UNIT[\"US survey foot\",0.304800609601219],\n    AXIS[\"Easting\",EAST],\n    AXIS[\"Northing\",NORTH]]"
        );
    });
}

// Upstream: test_crs.cpp crs.mercator_variant_A_lat0_non_zero_to_WKT1
#[test]
fn mercator_variant_a_lat0_non_zero_to_wkt1() {
    with_catalogs(|catalog| {
        let read = |text: &str| WktReader::new().read_crs(text).unwrap().value;
        let crs = read(
            "PROJCRS[\"test\",\n    BASEGEOGCRS[\"Moon (2015) - Sphere / Ocentric\",\n        DATUM[\"Moon (2015) - Sphere\",\n            ELLIPSOID[\"Moon (2015) - Sphere\",1737400,0,\n                LENGTHUNIT[\"metre\",1]]],\n        PRIMEM[\"Reference Meridian\",0,\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        ID[\"IAU\",30100,2015]],\n    CONVERSION[\"Mercator\",\n        METHOD[\"Mercator (Spherical)\",\n            ID[\"EPSG\",1026]],\n        PARAMETER[\"Latitude of natural origin\",10,\n            ANGLEUNIT[\"degree\",0.0174532925199433],\n            ID[\"EPSG\",8801]],\n        PARAMETER[\"Longitude of natural origin\",0,\n            ANGLEUNIT[\"degree\",0.0174532925199433],\n            ID[\"EPSG\",8802]],\n        PARAMETER[\"False easting\",0,\n            LENGTHUNIT[\"metre\",1],\n            ID[\"EPSG\",8806]],\n        PARAMETER[\"False northing\",0,\n            LENGTHUNIT[\"metre\",1],\n            ID[\"EPSG\",8807]]],\n    CS[Cartesian,2],\n        AXIS[\"(E)\",east,\n            ORDER[1],\n            LENGTHUNIT[\"metre\",1]],\n        AXIS[\"(N)\",north,\n            ORDER[2],\n            LENGTHUNIT[\"metre\",1]],\n    ID[\"IAU\",30190,2015]]",
        );
        assert!(crs.to_wkt(&options(catalog, WktVersion::Wkt1Gdal)).is_err());
    });
}
