//! WKT of compound, bound, and derived CRSs that needs the catalog. Texts and
//! expected values come from upstream's `test_io.cpp`.

// Upstream: PROJ/test/unit/test_io.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;
mod read_text;

use export::{gdal, options};
use projrs_core::crs::Crs;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};
use read_text::{catalogs, crs, geodetic, projected, wkt};

#[track_caller]
fn written(crs: &Crs, version: WktVersion) -> String {
    crs.to_wkt(&WktOptions::new(version)).unwrap()
}

/// What upstream compares after it replaces the name of the height axis.
#[track_caller]
fn check_gdal(crs: &Crs, expected: &str) {
    let text = written(crs, WktVersion::Wkt1Gdal);
    assert_eq!(text.replace("ellipsoidal height", "Up"), expected);
}

// Upstream: test_io.cpp wkt_parse.BOUNDCRS_with_interpolation_as_parameter
#[test]
fn interpolation_crs_of_a_bound_crs() {
    let text = r#"BOUNDCRS[
    SOURCECRS[
        VERTCRS["unknown",
            VDATUM["unknown using geoidgrids=@foo.gtx"],
            CS[vertical,1],
                AXIS["gravity-related height (H)",up,
                    LENGTHUNIT["metre",1,
                        ID["EPSG",9001]]]]],
    TARGETCRS[
        GEOGCRS["WGS 84",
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
    ABRIDGEDTRANSFORMATION["unknown to WGS84 ellipsoidal height",
        METHOD["GravityRelatedHeight to Geographic3D"],
        PARAMETERFILE["Geoid (height correction) model file","@foo.gtx",
            ID["EPSG",8666]],
        PARAMETER["EPSG code for Interpolation CRS",7886]]]"#;
    let Crs::Bound(bound) = WktReader::new().read_crs(text).unwrap().value else {
        panic!("not a bound CRS");
    };
    assert!(bound.transformation().interpolation_crs().is_none());
    assert_eq!(bound.transformation().values().len(), 2);

    for catalog in catalogs() {
        let value = crs(wkt(&catalog, text));
        let Crs::Bound(bound) = &value else {
            panic!("not a bound CRS");
        };
        assert!(bound.transformation().interpolation_crs().is_some());
        assert_eq!(bound.transformation().values().len(), 1);
        let exported = written(&value, WktVersion::Wkt2_2019);
        let parameter = r#"PARAMETER["EPSG code for Interpolation CRS",7886,"#;
        assert!(exported.contains(parameter), "{exported}");
    }
}

// Upstream: test_io.cpp wkt_parse.COMPD_CS_horizontal_bound_geog_plus_vertical_ellipsoidal_height
#[test]
fn bound_geographic_crs_with_ellipsoidal_height() {
    for catalog in catalogs() {
        let text = r#"COMPD_CS["NAD83 + Ellipsoid (Meters)",
    GEOGCS["NAD83",
        DATUM["North_American_Datum_1983",
            SPHEROID["GRS 1980",6378137,298.257222101,
                AUTHORITY["EPSG","7019"]],
            TOWGS84[0,0,0,0,0,0,0],
            AUTHORITY["EPSG","6269"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4269"]],
    VERT_CS["Ellipsoid (Meters)",
        VERT_DATUM["Ellipsoid",2002],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Up",UP]]]"#;
        let value = crs(wkt(&catalog, text));
        let Crs::Bound(bound) = &value else {
            panic!("not a bound CRS");
        };
        let base = geodetic((**bound.base()).clone());
        assert_eq!(base.properties().name(), "NAD83");
        assert_eq!(base.coordinate_system().axes().len(), 3);
        check_gdal(&value, text);
    }
}

// Upstream: test_io.cpp wkt_parse.COMPD_CS_horizontal_geog_plus_vertical_ellipsoidal_height_non_metre
#[test]
fn geographic_crs_with_ellipsoidal_height_in_feet() {
    for catalog in catalogs() {
        let text = r#"COMPD_CS["NAD83 + Ellipsoid (US Feet)",
    GEOGCS["NAD83",
        DATUM["North_American_Datum_1983",
            SPHEROID["GRS 1980",6378137,298.257222101,
                AUTHORITY["EPSG","7019"]],
            AUTHORITY["EPSG","6269"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4269"]],
    VERT_CS["Ellipsoid (US Feet)",
        VERT_DATUM["Ellipsoid",2002],
        UNIT["US survey foot",0.304800609601219,
            AUTHORITY["EPSG","9003"]],
        AXIS["Up",UP]]]"#;
        let value = crs(wkt(&catalog, text));
        let geographic = geodetic(value.clone());
        assert_eq!(
            geographic.properties().name(),
            "NAD83 (Ellipsoid (US Feet))"
        );
        let axes = geographic.coordinate_system().axes();
        assert_eq!(axes.len(), 3);
        assert!((axes[2].unit().conversion_to_si() - 0.304_800_609_601_219).abs() < 1e-15);
        check_gdal(&value, text);
    }
}

// Upstream: test_io.cpp wkt_parse.COMPD_CS_horizontal_projected_plus_vertical_ellipsoidal_height
#[test]
fn projected_crs_with_ellipsoidal_height() {
    for catalog in catalogs() {
        let text = r#"COMPD_CS["WGS 84 / UTM zone 31N + Ellipsoid (Meters)",
    PROJCS["WGS 84 / UTM zone 31N",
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
        PROJECTION["Transverse_Mercator"],
        PARAMETER["latitude_of_origin",0],
        PARAMETER["central_meridian",3],
        PARAMETER["scale_factor",0.9996],
        PARAMETER["false_easting",500000],
        PARAMETER["false_northing",0],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Easting",EAST],
        AXIS["Northing",NORTH],
        AUTHORITY["EPSG","32631"]],
    VERT_CS["Ellipsoid (Meters)",
        VERT_DATUM["Ellipsoid",2002],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Up",UP]]]"#;
        let value = crs(wkt(&catalog, text));
        let crs = projected(value.clone());
        assert_eq!(crs.properties().name(), "WGS 84 / UTM zone 31N");
        assert_eq!(crs.coordinate_system().axes().len(), 3);
        check_gdal(&value, text);
    }
}

// Upstream: test_io.cpp wkt_parse.COMPD_CS_non_conformant_horizontal_TOWGS84_plus_horizontal_as_in_LAS
#[test]
fn two_horizontal_crs_as_in_las() {
    for catalog in catalogs() {
        let text = r#"COMPD_CS["WGS 84 + WGS 84",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            TOWGS84[0,0,0,0,0,0,0],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]],
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]]]"#;
        let value = crs(wkt(&catalog, text));
        let Crs::Bound(bound) = &value else {
            panic!("not a bound CRS");
        };
        let base = geodetic((**bound.base()).clone());
        assert_eq!(base.properties().name(), "WGS 84");
        assert_eq!(base.coordinate_system().axes().len(), 3);
        // Upstream finds EPSG:4326 of the 2D CRS in the database.
        assert_eq!(gdal(&catalog, &value), text);
    }
}

// Upstream: test_io.cpp wkt_parse.DerivedProjectedCRS_base_crs_cs_non_metre_from_conversion
#[test]
fn derived_projected_crs_with_base_axes_from_the_parameters() {
    let text = r#"DERIVEDPROJCRS["Ground for NAD83(2011) / Idaho West (ftUS)",
    BASEPROJCRS["foo",
        BASEGEOGCRS["NAD83(2011)",
            DATUM["NAD83 (National Spatial Reference System 2011)",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["SPCS83 Idaho West zone (US Survey feet)",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]],
            PARAMETER["Latitude of natural origin",41.6666666666667,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8801]],
            PARAMETER["Longitude of natural origin",-115.75,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8802]],
            PARAMETER["Scale factor at natural origin",0.999933333,
                SCALEUNIT["unity",1],
                ID["EPSG",8805]],
            PARAMETER["False easting",2624666.667,
                LENGTHUNIT["US survey foot",0.304800609601219],
                ID["EPSG",8806]],
            PARAMETER["False northing",0,
                LENGTHUNIT["US survey foot",0.304800609601219],
                ID["EPSG",8807]]]],
    DERIVINGCONVERSION["Grid to ground",
        METHOD["Similarity transformation",
            ID["EPSG",9621]],
        PARAMETER["Ordinate 1 of evaluation point in target CRS",1000,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8621]],
        PARAMETER["Ordinate 2 of evaluation point in target CRS",0,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8622]],
        PARAMETER["Scale factor for source CRS axes",1,
            SCALEUNIT["unity",1],
            ID["EPSG",1061]],
        PARAMETER["Rotation angle of source CRS axes",0,
            ANGLEUNIT["degree",0],
            ID["EPSG",8614]]],
    CS[Cartesian,2],
        AXIS["easting (X)",east,
            ORDER[1],
            LENGTHUNIT["US survey foot",0.304800609601219]],
        AXIS["northing (Y)",north,
            ORDER[2],
            LENGTHUNIT["US survey foot",0.304800609601219]]]"#;
    let expected = r#"DERIVEDPROJCRS["Ground for NAD83(2011) / Idaho West (ftUS)",
    BASEPROJCRS["foo",
        BASEGEOGCRS["NAD83(2011)",
            DATUM["NAD83 (National Spatial Reference System 2011)",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["SPCS83 Idaho West zone (US Survey feet)",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]],
            PARAMETER["Latitude of natural origin",41.6666666666667,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8801]],
            PARAMETER["Longitude of natural origin",-115.75,
                ANGLEUNIT["degree",0.0174532925199433],
                ID["EPSG",8802]],
            PARAMETER["Scale factor at natural origin",0.999933333,
                SCALEUNIT["unity",1],
                ID["EPSG",8805]],
            PARAMETER["False easting",2624666.667,
                LENGTHUNIT["US survey foot",0.304800609601219],
                ID["EPSG",8806]],
            PARAMETER["False northing",0,
                LENGTHUNIT["US survey foot",0.304800609601219],
                ID["EPSG",8807]]],
        CS[Cartesian,2],
            AXIS["(E)",east,
                ORDER[1],
                LENGTHUNIT["US survey foot",0.304800609601219]],
            AXIS["(N)",north,
                ORDER[2],
                LENGTHUNIT["US survey foot",0.304800609601219]]],
    DERIVINGCONVERSION["Grid to ground",
        METHOD["Similarity transformation",
            ID["EPSG",9621]],
        PARAMETER["Ordinate 1 of evaluation point in target CRS",1000,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8621]],
        PARAMETER["Ordinate 2 of evaluation point in target CRS",0,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8622]],
        PARAMETER["Scale factor for source CRS axes",1,
            SCALEUNIT["unity",1],
            ID["EPSG",1061]],
        PARAMETER["Rotation angle of source CRS axes",0,
            ANGLEUNIT["degree",0],
            ID["EPSG",8614]]],
    CS[Cartesian,2],
        AXIS["easting (X)",east,
            ORDER[1],
            LENGTHUNIT["US survey foot",0.304800609601219]],
        AXIS["northing (Y)",north,
            ORDER[2],
            LENGTHUNIT["US survey foot",0.304800609601219]]]"#;
    let value = WktReader::new().read_crs(text).unwrap().value;
    let Crs::DerivedProjected(derived) = &value else {
        panic!("not a derived projected CRS");
    };
    let axes = derived.base().coordinate_system().axes();
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0].unit(), &UnitOfMeasure::US_FOOT);
    assert_eq!(written(&value, WktVersion::Wkt2_2019), expected);
}

/// The base axes come from the CRS that the catalog knows.
fn check_base_from_catalog(text: &str, check: impl Fn(&read_text::Catalog, &Crs)) {
    for catalog in catalogs() {
        let value = crs(wkt(&catalog, text));
        let Crs::DerivedProjected(derived) = &value else {
            panic!("not a derived projected CRS");
        };
        let axes = derived.base().coordinate_system().axes();
        assert_eq!(axes.len(), 2);
        assert_eq!(axes[0].unit(), &UnitOfMeasure::US_FOOT);
        check(&catalog, &value);
    }
}

// Upstream: test_io.cpp wkt_parse.DerivedProjectedCRS_base_crs_cs_non_metre_from_conversion_context_from_baseprojcrs_name
#[test]
fn derived_projected_crs_with_base_axes_by_name() {
    let text = r#"DERIVEDPROJCRS["Ground for NAD83(2011) / Idaho West (ftUS)",
    BASEPROJCRS["NAD83(2011) / Idaho West (ftUS)",
        BASEGEOGCRS["NAD83(2011)",
            DATUM["NAD83 (National Spatial Reference System 2011)",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["incomplete conversion",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]]]],
    DERIVINGCONVERSION["Grid to ground",
        METHOD["Similarity transformation",
            ID["EPSG",9621]],
        PARAMETER["Ordinate 1 of evaluation point in target CRS",1000,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8621]],
        PARAMETER["Ordinate 2 of evaluation point in target CRS",0,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8622]],
        PARAMETER["Scale factor for source CRS axes",1,
            SCALEUNIT["unity",1],
            ID["EPSG",1061]],
        PARAMETER["Rotation angle of source CRS axes",0,
            ANGLEUNIT["degree",0],
            ID["EPSG",8614]]],
    CS[Cartesian,2],
        AXIS["easting (X)",east,
            ORDER[1],
            LENGTHUNIT["US survey foot",0.304800609601219]],
        AXIS["northing (Y)",north,
            ORDER[2],
            LENGTHUNIT["US survey foot",0.304800609601219]]]"#;
    check_base_from_catalog(text, |catalog, value| {
        // The database has the axes of the base CRS, so they are left out.
        let options = options(catalog, WktVersion::Wkt2_2019);
        assert_eq!(value.to_wkt(&options).unwrap(), text);
    });
}

// Upstream: test_io.cpp wkt_parse.DerivedProjectedCRS_base_crs_cs_non_metre_from_conversion_context_from_baseprojcrs_id
#[test]
fn derived_projected_crs_with_base_axes_by_identifier() {
    let text = r#"DERIVEDPROJCRS["Ground for NAD83(2011) / Idaho West (ftUS)",
    BASEPROJCRS["foo",
        BASEGEOGCRS["NAD83(2011)",
            DATUM["NAD83 (National Spatial Reference System 2011)",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]]],
        CONVERSION["incomplete conversion",
            METHOD["Transverse Mercator",
                ID["EPSG",9807]]],
        ID["EPSG",6453]],
    DERIVINGCONVERSION["Grid to ground",
        METHOD["Similarity transformation",
            ID["EPSG",9621]],
        PARAMETER["Ordinate 1 of evaluation point in target CRS",1000,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8621]],
        PARAMETER["Ordinate 2 of evaluation point in target CRS",0,
            LENGTHUNIT["US survey foot",0.304800609601219],
            ID["EPSG",8622]],
        PARAMETER["Scale factor for source CRS axes",1,
            SCALEUNIT["unity",1],
            ID["EPSG",1061]],
        PARAMETER["Rotation angle of source CRS axes",0,
            ANGLEUNIT["degree",0],
            ID["EPSG",8614]]],
    CS[Cartesian,2],
        AXIS["easting (X)",east,
            ORDER[1],
            LENGTHUNIT["US survey foot",0.304800609601219]],
        AXIS["northing (Y)",north,
            ORDER[2],
            LENGTHUNIT["US survey foot",0.304800609601219]]]"#;
    check_base_from_catalog(text, |_, value| {
        assert_eq!(written(value, WktVersion::Wkt2_2019), text);
    });
}

// Upstream: test_io.cpp wkt_parse.DerivedVerticalCRS_EPSG_code_for_horizontal_CRS
#[test]
fn horizontal_crs_of_a_derived_vertical_crs() {
    for catalog in catalogs() {
        let text = r#"VERTCRS["Derived vertCRS",
    BASEVERTCRS["ODN height",
        VDATUM["Ordnance Datum Newlyn",
            ID["EPSG",5101]]],
    DERIVINGCONVERSION["Conv Vertical Offset and Slope",
        METHOD["Vertical Offset and Slope",
            ID["EPSG",1046]],
        PARAMETER["Ordinate 1 of evaluation point",40.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8617]],
        PARAMETER["EPSG code for Horizontal CRS",4277,
            ID["EPSG",1037]]],
    CS[vertical,1],
        AXIS["gravity-related height (H)",up,
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#;
        let value = crs(wkt(&catalog, text));
        let Crs::Vertical(vertical) = &value else {
            panic!("not a vertical CRS");
        };
        let conversion = vertical.conversion().unwrap();
        assert_eq!(conversion.values().len(), 1);
        assert!(conversion.interpolation_crs().is_some());
        assert_eq!(written(&value, WktVersion::Wkt2_2019), text);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt2_2019_projected_with_base_geocentric
#[test]
fn projected_crs_with_a_geocentric_base_from_the_catalog() {
    for catalog in catalogs() {
        let text = r#"PROJCRS["EPSG topocentric example B",
    BASEGEODCRS["WGS 84",
        ENSEMBLE["World Geodetic System 1984 ensemble",
            MEMBER["World Geodetic System 1984 (Transit)"],
            MEMBER["World Geodetic System 1984 (G730)"],
            MEMBER["World Geodetic System 1984 (G873)"],
            MEMBER["World Geodetic System 1984 (G1150)"],
            MEMBER["World Geodetic System 1984 (G1674)"],
            MEMBER["World Geodetic System 1984 (G1762)"],
            ELLIPSOID["WGS 84",6378137,298.257223563,
                LENGTHUNIT["metre",1]],
            ENSEMBLEACCURACY[2.0]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4978]],
    CONVERSION["EPSG topocentric example B",
        METHOD["Geocentric/topocentric conversions",
            ID["EPSG",9836]],
        PARAMETER["Geocentric X of topocentric origin",3771793.97,
            LENGTHUNIT["metre",1],
            ID["EPSG",8837]],
        PARAMETER["Geocentric Y of topocentric origin",140253.34,
            LENGTHUNIT["metre",1],
            ID["EPSG",8838]],
        PARAMETER["Geocentric Z of topocentric origin",5124304.35,
            LENGTHUNIT["metre",1],
            ID["EPSG",8839]]],
    CS[Cartesian,3],
        AXIS["topocentric East (U)",east,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["topocentric North (V)",north,
            ORDER[2],
            LENGTHUNIT["metre",1]],
        AXIS["topocentric height (W)",up,
            ORDER[3],
            LENGTHUNIT["metre",1]],
    USAGE[
        SCOPE["Example only (fictitious)."],
        AREA["Description of the extent of the CRS."],
        BBOX[-90,-180,90,180]],
    ID["EPSG",5820]]"#;
        let crs = projected(crs(wkt(&catalog, text)));
        assert!(crs.base().is_geocentric());
    }
}

// Upstream: test_io.cpp wkt_parse.COORDINATEOPERATION_with_interpolation_as_parameter
#[test]
fn interpolation_crs_of_a_transformation() {
    let text = include_str!("data/interpolation_parameter.wkt");
    let transformation = |reader: WktReader<'_>| match reader.read(text).unwrap().value {
        WktObject::Transformation(transformation) => transformation,
        other => panic!("{other:?}"),
    };
    let read = transformation(WktReader::new());
    assert!(read.interpolation_crs().is_none());
    assert_eq!(read.values().len(), 2);

    // A catalog resolves the interpolation CRS EPSG:7886.
    for catalog in catalogs() {
        let read = transformation(WktReader::new().with_catalog(&catalog));
        assert!(read.interpolation_crs().is_some());
        assert_eq!(read.values().len(), 1);
    }
}
