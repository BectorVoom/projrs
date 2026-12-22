//! Tests for CRSs that read and write text, ported from upstream.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, VerticalCrs};
use projrs_core::datum::{Datum, DatumEnsemble, VerticalDatum};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};

fn read(text: &str) -> Crs {
    WktReader::new().read_crs(text).unwrap().value
}

fn write(crs: &Crs, version: WktVersion) -> String {
    crs.to_wkt(&WktOptions::new(version)).unwrap()
}

// Upstream: test_crs.cpp crs.usage
#[test]
fn usage_is_written_as_usage() {
    let crs = read(
        "GEODETICCRS[\"JGD2000\",DATUM[\"Japanese Geodetic Datum 2000\",  ELLIPSOID[\"GRS 1980\",6378137,298.257222101]],CS[Cartesian,3],  AXIS[\"(X)\",geocentricX],  AXIS[\"(Y)\",geocentricY],  AXIS[\"(Z)\",geocentricZ],  LENGTHUNIT[\"metre\",1.0],USAGE[SCOPE[\"scope\"],AREA[\"area.\"]]]",
    );
    assert_eq!(
        write(&crs, WktVersion::Wkt2_2019),
        "GEODCRS[\"JGD2000\",\n    DATUM[\"Japanese Geodetic Datum 2000\",\n        ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n            LENGTHUNIT[\"metre\",1,\n                ID[\"EPSG\",9001]]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"degree\",0.0174532925199433],\n        ID[\"EPSG\",8901]],\n    CS[Cartesian,3],\n        AXIS[\"(X)\",geocentricX,\n            ORDER[1],\n            LENGTHUNIT[\"metre\",1]],\n        AXIS[\"(Y)\",geocentricY,\n            ORDER[2],\n            LENGTHUNIT[\"metre\",1]],\n        AXIS[\"(Z)\",geocentricZ,\n            ORDER[3],\n            LENGTHUNIT[\"metre\",1]],\n    USAGE[\n        SCOPE[\"scope\"],\n        AREA[\"area.\"]]]"
    );
}

// Upstream: test_crs.cpp crs.boundCRS_with_usage
#[test]
fn bound_crs_keeps_its_usage() {
    let text = "BOUNDCRS[\n    SOURCECRS[\n        PROJCRS[\"Monte Mario / Italy zone 2\",\n            BASEGEOGCRS[\"Monte Mario\",\n                DATUM[\"Monte Mario\",\n                    ELLIPSOID[\"International 1924\",6378388,297,\n                        LENGTHUNIT[\"metre\",1]]],\n                PRIMEM[\"Greenwich\",0,\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                ID[\"EPSG\",4265]],\n            CONVERSION[\"unnamed\",\n                METHOD[\"Transverse Mercator\",\n                    ID[\"EPSG\",9807]],\n                PARAMETER[\"Latitude of natural origin\",0,\n                    ANGLEUNIT[\"degree\",0.0174532925199433],\n                    ID[\"EPSG\",8801]],\n                PARAMETER[\"Longitude of natural origin\",15,\n                    ANGLEUNIT[\"degree\",0.0174532925199433],\n                    ID[\"EPSG\",8802]],\n                PARAMETER[\"Scale factor at natural origin\",0.9996,\n                    SCALEUNIT[\"unity\",1],\n                    ID[\"EPSG\",8805]],\n                PARAMETER[\"False easting\",2520000,\n                    LENGTHUNIT[\"metre\",1],\n                    ID[\"EPSG\",8806]],\n                PARAMETER[\"False northing\",0,\n                    LENGTHUNIT[\"metre\",1],\n                    ID[\"EPSG\",8807]]],\n            CS[Cartesian,2],\n                AXIS[\"x\",east,\n                    ORDER[1],\n                    LENGTHUNIT[\"metre\",1]],\n                AXIS[\"y\",north,\n                    ORDER[2],\n                    LENGTHUNIT[\"metre\",1]],\n            ID[\"EPSG\",3004]]],\n    TARGETCRS[\n        GEOGCRS[\"WGS 84\",\n            DATUM[\"World Geodetic System 1984\",\n                ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]],\n            CS[ellipsoidal,2],\n                AXIS[\"geodetic latitude (Lat)\",north,\n                    ORDER[1],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"geodetic longitude (Lon)\",east,\n                    ORDER[2],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n            ID[\"EPSG\",4326]]],\n    ABRIDGEDTRANSFORMATION[\"Transformation from Monte Mario to WGS84\",\n        METHOD[\"Position Vector transformation (geog2D domain)\",\n            ID[\"EPSG\",9606]],\n        PARAMETER[\"X-axis translation\",-50.2,\n            ID[\"EPSG\",8605]],\n        PARAMETER[\"Y-axis translation\",-50.4,\n            ID[\"EPSG\",8606]],\n        PARAMETER[\"Z-axis translation\",84.8,\n            ID[\"EPSG\",8607]],\n        PARAMETER[\"X-axis rotation\",-0.69,\n            ID[\"EPSG\",8608]],\n        PARAMETER[\"Y-axis rotation\",-2.012,\n            ID[\"EPSG\",8609]],\n        PARAMETER[\"Z-axis rotation\",0.459,\n            ID[\"EPSG\",8610]],\n        PARAMETER[\"Scale difference\",0.99997192,\n            ID[\"EPSG\",8611]]],\n    USAGE[\n        SCOPE[\"unknown\"],\n        AREA[\"Italy - Sicily onshore\"],\n        BBOX[36.59,12.36,38.35,15.71]]]";
    let crs = read(text);
    assert!(matches!(crs, Crs::Bound(_)));
    assert_eq!(crs.properties().name(), "Monte Mario / Italy zone 2");
    assert_eq!(write(&crs, WktVersion::Wkt2_2019), text);
}

// Upstream: test_crs.cpp crs.scope_area_bbox_remark
#[test]
fn scope_area_and_remark_are_kept() {
    let crs = read(
        "GEODETICCRS[\"JGD2000\",DATUM[\"Japanese Geodetic Datum 2000\",  ELLIPSOID[\"GRS 1980\",6378137,298.257222101]],CS[Cartesian,3],  AXIS[\"(X)\",geocentricX],  AXIS[\"(Y)\",geocentricY],  AXIS[\"(Z)\",geocentricZ],  LENGTHUNIT[\"metre\",1.0],SCOPE[\"Geodesy, topographic mapping and cadastre\"],AREA[\"Japan\"],BBOX[17.09,122.38,46.05,157.64],VERTICALEXTENT[-10000,10000],TIMEEXTENT[2002-04-01,2011-10-21],ID[\"EPSG\",4946],\nREMARK[\"some_remark\"]]",
    );
    let Crs::Geodetic(geodetic) = &crs else {
        panic!("expected a geodetic CRS");
    };
    let [domain] = geodetic.domains() else {
        panic!("expected one domain");
    };
    assert_eq!(
        domain.scope(),
        Some("Geodesy, topographic mapping and cadastre")
    );
    let extent = domain.domain_of_validity().unwrap();
    assert_eq!(extent.description(), Some("Japan"));
    let [bounds] = extent.geographic_elements() else {
        panic!("expected one bounding box");
    };
    assert_eq!(bounds.south(), 17.09);
    assert_eq!(bounds.west(), 122.38);
    assert_eq!(bounds.north(), 46.05);
    assert_eq!(bounds.east(), 157.64);
    let [vertical] = extent.vertical_elements() else {
        panic!("expected one vertical extent");
    };
    assert_eq!(vertical.minimum(), -10000.0);
    assert_eq!(vertical.maximum(), 10000.0);
    assert_eq!(vertical.unit(), &UnitOfMeasure::METRE);
    let [temporal] = extent.temporal_elements() else {
        panic!("expected one temporal extent");
    };
    assert_eq!(temporal.start(), "2002-04-01");
    assert_eq!(temporal.stop(), "2011-10-21");
    // Upstream writes with its default options, WKT 2 of 2015.
    assert_eq!(
        write(&crs, WktVersion::Wkt2_2015),
        "GEODCRS[\"JGD2000\",\n    DATUM[\"Japanese Geodetic Datum 2000\",\n        ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"degree\",0.0174532925199433]],\n    CS[Cartesian,3],\n        AXIS[\"(X)\",geocentricX,\n            ORDER[1],\n            LENGTHUNIT[\"metre\",1]],\n        AXIS[\"(Y)\",geocentricY,\n            ORDER[2],\n            LENGTHUNIT[\"metre\",1]],\n        AXIS[\"(Z)\",geocentricZ,\n            ORDER[3],\n            LENGTHUNIT[\"metre\",1]],\n    SCOPE[\"Geodesy, topographic mapping and cadastre\"],\n    AREA[\"Japan\"],\n    BBOX[17.09,122.38,46.05,157.64],\n    VERTICALEXTENT[-10000,10000,\n        LENGTHUNIT[\"metre\",1]],\n    TIMEEXTENT[2002-04-01,2011-10-21],\n    ID[\"EPSG\",4946],\n    REMARK[\"some_remark\"]]"
    );
}

// Upstream: test_crs.cpp crs.identical_after_import_from_proj4_and_wkt1_export
#[test]
fn wkt1_keeps_what_the_proj_string_says() {
    let crs = ProjStringReader::new()
        .read(
            "+proj=lcc +lat_0=25 +lon_0=-95 +lat_1=25 +lat_2=25 +a=6371229 +b=6371229 +units=m +no_defs +type=crs",
        )
        .unwrap()
        .value;
    let again = read(&write(&crs, WktVersion::Wkt1Gdal));
    assert_eq!(
        write(&crs, WktVersion::Wkt2_2019),
        write(&again, WktVersion::Wkt2_2019)
    );
}

// Upstream: test_crs.cpp crs.verticalCRS_datum_ensemble
#[test]
fn vertical_datum_ensemble_is_written_with_its_members() {
    let member = |name| Datum::Vertical(VerticalDatum::new(ObjectProperties::new(name)));
    let ensemble = DatumEnsemble::new(
        ObjectProperties::new(""),
        vec![member("vdatum1"), member("vdatum2")],
        PositionalAccuracy::new("100"),
    )
    .unwrap();
    let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
    let crs = VerticalCrs::new(ObjectProperties::new("unnamed"), ensemble, system).unwrap();
    // Upstream writes the CRS as if the node around it had an identifier, so
    // nothing inside gets one.
    let options = WktOptions::new(WktVersion::Wkt2_2019).with_ids(false);
    assert_eq!(
        Crs::from(crs).to_wkt(&options).unwrap(),
        "VERTCRS[\"unnamed\",\n    ENSEMBLE[\"unnamed\",\n        MEMBER[\"vdatum1\"],\n        MEMBER[\"vdatum2\"],\n        ENSEMBLEACCURACY[100]],\n    CS[vertical,1],\n        AXIS[\"gravity-related height (H)\",up,\n            LENGTHUNIT[\"metre\",1]]]"
    );
}

// Upstream: test_io.cpp proj_export.wkt2_hotine_oblique_mercator_without_rectified_grid_angle
#[test]
fn oblique_mercator_without_grid_angle_gets_none() {
    let crs = read(
        "PROJCRS[\"NAD_1983_Michigan_GeoRef_Meters\",\n    BASEGEOGCRS[\"NAD83(1986)\",\n        DATUM[\"North American Datum 1983\",\n            ELLIPSOID[\"GRS_1980\",6378137,298.257222101,\n                LENGTHUNIT[\"metre\",1]],\n            ID[\"EPSG\",6269]],\n        PRIMEM[\"Greenwich\",0,\n            ANGLEUNIT[\"Degree\",0.0174532925199433]]],\n    CONVERSION[\"unknown\",\n        METHOD[\"Hotine Oblique Mercator (variant A)\",\n            ID[\"EPSG\",9812]],\n        PARAMETER[\"False easting\",2546731.496,\n            LENGTHUNIT[\"Meter\",1],\n            ID[\"EPSG\",8806]],\n        PARAMETER[\"False northing\",-4354009.816,\n            LENGTHUNIT[\"Meter\",1],\n            ID[\"EPSG\",8807]],\n        PARAMETER[\"Latitude of projection centre\",                  45.3091666666667,\n            ANGLEUNIT[\"Degree\",0.0174532925199433],\n            ID[\"EPSG\",8811]],\n        PARAMETER[\"Longitude of projection centre\",-86,\n            ANGLEUNIT[\"Degree\",0.0174532925199433],\n            ID[\"EPSG\",8812]],\n        PARAMETER[\"Azimuth of initial line\",-22.74444,\n            ANGLEUNIT[\"Degree\",0.0174532925199433],\n            ID[\"EPSG\",8813]],\n        PARAMETER[\"Scale factor on initial line\",0.9996,\n            SCALEUNIT[\"unity\",1],\n            ID[\"EPSG\",8815]]],\n    CS[Cartesian,2],\n        AXIS[\"(E)\",east,\n            ORDER[1],\n            LENGTHUNIT[\"Meter\",1]],\n        AXIS[\"(N)\",north,\n            ORDER[2],\n            LENGTHUNIT[\"Meter\",1]]]",
    );
    let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
    assert_eq!(
        crs.to_proj_string(&options).unwrap(),
        "+proj=omerc +no_uoff +lat_0=45.3091666666667 +lonc=-86 +alpha=-22.74444 +k=0.9996 +x_0=2546731.496 +y_0=-4354009.816 +datum=NAD83 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.verticalCRS_down_as_WKT1_ESRI
#[test]
fn a_depth_is_written_for_esri_as_it_was_read() {
    let text = "VERTCS[\"Caspian\",VDATUM[\"Caspian_Sea\"],\
                PARAMETER[\"Vertical_Shift\",0.0],\
                PARAMETER[\"Direction\",-1.0],UNIT[\"Meter\",1.0]]";
    let crs = read(text);
    assert!(matches!(crs, Crs::Vertical(_)));
    assert_eq!(write(&crs, WktVersion::Wkt1Esri), text);
}
